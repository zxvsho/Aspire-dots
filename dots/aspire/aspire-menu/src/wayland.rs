//! Conexión Wayland, superficie layer-shell y bucle de eventos.
//! La superficie tiene ancho fijo (320px) y alto dinámico según el contenido.

use std::num::NonZeroU32;
use std::os::unix::io::AsRawFd;
use std::time::{Duration, Instant};

use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, FrameCallbackData};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::{
    wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface,
};
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::registry_handlers;
use smithay_client_toolkit::seat::keyboard::{
    KeyEvent, KeyboardHandler, Modifiers, RawModifiers, RepeatInfo,
};
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure, SurfaceKind,
};
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry};
use tiny_skia::PixmapMut;

use crate::input::{self, Action};
use crate::layer_shell;
use crate::menu;
use crate::renderer;
use crate::text::TextEngine;
use crate::theme;
use crate::ui::{self, Hit, UiState};

const BTN_LEFT: u32 = 0x110;

pub fn run() -> Result<(), String> {
    let started = Instant::now();
    let conn = Connection::connect_to_env().map_err(|error| {
        format!(
            "No se pudo conectar al compositor Wayland.\n  {error}\n  \
             Comprueba que estás en una sesión Wayland con WAYLAND_DISPLAY definido."
        )
    })?;
    let (globals, mut event_queue) = registry_queue_init(&conn)
        .map_err(|error| format!("No se pudo leer el registro de Wayland: {error}"))?;
    let qh = event_queue.handle();

    let has_layer_shell = globals.contents().with_list(|list| {
        list.iter()
            .any(|global| global.interface == "zwlr_layer_shell_v1")
    });
    if !has_layer_shell {
        return Err(
            "El compositor no ofrece zwlr_layer_shell_v1 (wlr-layer-shell).\n\
             Este menú necesita un compositor compatible, como MangoWC, Sway o Hyprland.\n\
             Sin ese protocolo no se puede crear el menú global."
                .to_string(),
        );
    }

    let compositor = CompositorState::bind(&globals, &qh)
        .map_err(|error| format!("wl_compositor no está disponible: {error}"))?;
    let layer_shell = LayerShell::bind(&globals, &qh)
        .map_err(|error| format!("No se pudo usar zwlr_layer_shell_v1: {error}"))?;
    let shm =
        Shm::bind(&globals, &qh).map_err(|error| format!("wl_shm no está disponible: {error}"))?;

    let tree = menu::MenuTree::load(None).map_err(|e| format!("No pude cargar menu.toml: {e}"))?;
    // Cargar la paleta una vez al arrancar (el vigilante la refrescará en vivo).
    theme::reload_theme_colors();
    let initial = UiState::new(tree);
    let initial_height = initial.height as u32;

    let pool_size = (theme::SURFACE_W as usize) * (theme::SURFACE_H_MAX as usize) * 4;
    let pool = SlotPool::new(pool_size, &shm)
        .map_err(|error| format!("No se pudo crear el pool de memoria compartida: {error}"))?;

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell::create(&qh, surface, &layer_shell, initial_height);

    let mut app = App {
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        shm,
        pool,
        layer,
        width: theme::SURFACE_W,
        height: initial_height,
        exit: false,
        dirty: false,
        keyboard: None,
        pointer: None,
        modifiers: Modifiers::default(),
        text: TextEngine::new(),
        ui: initial,
        started: Some(started),
        qh,
        height_anim: None,
        repeat: None,
        repeat_info: RepeatInfo::Repeat {
            rate: NonZeroU32::new(25).unwrap(),
            delay: 600,
        },
        color_watch: setup_color_watch(),
    };

    loop {
        // Un único punto de espera: despierta ante eventos Wayland, cambios
        // del tema (inotify) o el temporizador de repetición de tecla.
        wait_for_events(&mut event_queue, &mut app)?;

        app.fire_repeat_if_due();

        if app.dirty && !app.exit {
            app.dirty = false;
            app.draw()?;
        }

        if app.exit {
            break;
        }
    }

    // Liberar recursos de forma explícita antes de cerrar la conexión.
    if let Some(keyboard) = app.keyboard.take() {
        keyboard.release();
    }
    if let Some(pointer) = app.pointer.take() {
        pointer.release();
    }
    if let Some(fd) = app.color_watch.take() {
        unsafe { libc::close(fd) };
    }
    if let SurfaceKind::Wlr(wlr) = app.layer.kind() {
        wlr.destroy();
    }
    drop(app);
    let _ = conn.flush();

    Ok(())
}

/// Configura un vigilante inotify del directorio del tema para recargar los
/// colores en vivo cuando aspire-core reescribe la paleta.
///
/// Vigila ambos:
/// - `~/.config/theme-engine/` (por si reescriben `colors.rasi` ahí o
///   re-apuntan el symlink `current`),
/// - el directorio `current` resuelto (los colores suelen vivir dentro de
///   `.rendered-*` y se reescriben ahí).
///
/// Devuelve el fd inotify o `None` si no se pudo vigilar nada.
fn setup_color_watch() -> Option<i32> {
    let home = std::env::var_os("HOME")?;
    let theme_dir = std::path::Path::new(&home).join(".config/theme-engine");
    if !theme_dir.is_dir() {
        return None;
    }
    let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    if fd < 0 {
        return None;
    }

    let mut watched = 0;
    let watch_path = |path: &std::path::Path| -> bool {
        use std::os::unix::ffi::OsStrExt;
        match std::ffi::CString::new(path.as_os_str().as_bytes()) {
            Ok(cstr) => {
                let wd = unsafe {
                    libc::inotify_add_watch(
                        fd,
                        cstr.as_ptr(),
                        libc::IN_MODIFY
                            | libc::IN_CLOSE_WRITE
                            | libc::IN_MOVED_TO
                            | libc::IN_MOVED_FROM
                            | libc::IN_CREATE
                            | libc::IN_DELETE_SELF
                            | libc::IN_MOVE_SELF
                            | libc::IN_ATTRIB,
                    )
                };
                wd >= 0
            }
            Err(_) => false,
        }
    };

    if watch_path(&theme_dir) {
        watched += 1;
    }
    // El symlink `current` apunta a `.rendered-*/colors.rasi`: vigilar también
    // el directorio resuelto, porque las reescrituras atómicas ocurren ahí.
    if let Ok(target) = std::fs::canonicalize(theme_dir.join("current")) {
        if target.is_dir() && watch_path(&target) {
            watched += 1;
        }
    }

    if watched == 0 {
        unsafe { libc::close(fd) };
        return None;
    }
    Some(fd)
}

impl App {
    /// Drena el vigilante del tema: relee la paleta y re-arma los watches
    /// (`current` puede re-apuntar a otro directorio `.rendered-*`).
    /// Devuelve `true` si los colores cambiaron.
    fn drain_color_watch(&mut self) -> bool {
        let Some(fd) = self.color_watch.take() else {
            return false;
        };
        let mut buf = [0u8; 8192];
        loop {
            let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n <= 0 {
                break; // EAGAIN (no hay más), o EINTR/error: salimos igualmente
            }
        }
        unsafe { libc::close(fd) };
        self.color_watch = setup_color_watch();
        theme::reload_theme_colors()
    }
}

/// Espera a que llegue un evento Wayland o un cambio del tema, con `poll`
/// sobre el socket de conexión y el fd inotify. Comparte el único `poll`
/// para mantener el CPU en 0 en reposo; la repetición de tecla aporta el
/// único *timeout* posible. Drenado el trabajo pendiente antes de esperar.
///
/// Con el bucle a mano podemos vigilar también el tema sin introducir
/// dependencias de bucle de eventos (calloop) ni *polling* periódico.
fn wait_for_events(
    event_queue: &mut smithay_client_toolkit::reexports::client::EventQueue<App>,
    app: &mut App,
) -> Result<(), String> {
    // Drenar lo pendiente (y encolar la escritura) antes de esperar.
    event_queue
        .dispatch_pending(app)
        .map_err(|error| format!("Error en el bucle de eventos Wayland: {error}"))?;
    event_queue
        .flush()
        .map_err(|error| format!("No se pudo vaciar la conexión Wayland: {error}"))?;

    // Repetición de tecla: único timeout posible del poll.
    let timeout = app
        .next_timer_deadline()
        .map(|d| {
            d.saturating_duration_since(Instant::now())
                .as_millis()
                .min(i32::MAX as u128) as i32
        })
        .unwrap_or(-1);

    let Some(guard) = event_queue.prepare_read() else {
        // Había eventos ya encolados internamente: los despachamos ya.
        let _ = event_queue.dispatch_pending(app);
        if app.drain_color_watch() {
            app.dirty = true;
        }
        return Ok(());
    };

    let wfd = guard.connection_fd().as_raw_fd();
    let mut pfds = [
        libc::pollfd {
            fd: wfd,
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: app.color_watch.unwrap_or(-1),
            events: libc::POLLIN | libc::POLLERR | libc::POLLHUP,
            revents: 0,
        },
    ];
    let nfds = if app.color_watch.is_some() { 2 } else { 1 };

    let ret = unsafe { libc::poll(pfds.as_mut_ptr(), nfds as libc::nfds_t, timeout) };
    if ret > 0 {
        if pfds[0].revents & libc::POLLIN != 0 {
            // Hay datos en el socket: leer y despachar.
            let _ = guard.read();
            event_queue
                .dispatch_pending(app)
                .map_err(|error| format!("Error en el bucle de eventos Wayland: {error}"))?;
        }
        if pfds[1].fd >= 0
            && (pfds[1].revents & (libc::POLLIN | libc::POLLERR | libc::POLLHUP)) != 0
        {
            if app.drain_color_watch() {
                app.dirty = true;
            }
        }
    }
    // ret == 0: venció el plazo (tocará repetir la tecla).
    // ret < 0 (EINTR): el bucle reevalúa los temporizadores.
    Ok(())
}

/// Ejecuta `cmd` en `bash -c` con `setsid` (desacoplado de esta sesión),
/// como hace el menú real: `~` y el resto de la línea los expande bash.
fn spawn_action(cmd: &str) {
    let _ = std::process::Command::new("setsid")
        .arg("bash")
        .arg("-c")
        .arg(cmd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Animación leve de alto (160 ms, ease-out cúbico, igual que `ANIM_SECS`
/// del menú real). Solo existe mientras el alto está en transición; fuera
/// de la animación no hay *frame callbacks* ni trabajo por frame.
struct HeightAnim {
    from: f32,
    to: f32,
    start: Instant,
}

const ANIM_DURATION: Duration = Duration::from_millis(160);

/// Repetición de tecla estilo Wayland: el compositor envía `repeat_info`
/// (rate/delay) y el cliente implementa el temporizador. SCTK solo lo hace
/// con calloop (que no usamos), así que aquí hay una implementación propia
/// con el bucle de eventos basado en `poll`.
struct KeyRepeat {
    /// Evento de la tecla presionada (se usa para re-traducir con los
    /// modificadores vigentes en cada disparo).
    event: KeyEvent,
    /// Código en bruto de la tecla (para soltarla).
    raw_code: u32,
    /// Momento del próximo disparo.
    next_fire: Instant,
}

/// Intervalo entre repeticiones según `repeat_info` del compositor.
/// `None` si la repetición está deshabilitada o no hay info.
fn repeat_gap(info: &RepeatInfo) -> Option<Duration> {
    match info {
        RepeatInfo::Disable => None,
        RepeatInfo::Repeat { rate, .. } if rate.get() == 0 => None,
        RepeatInfo::Repeat { rate, .. } => {
            Some(Duration::from_micros(1_000_000 / rate.get() as u64))
        }
    }
}

fn repeat_delay(info: &RepeatInfo) -> Duration {
    match info {
        RepeatInfo::Disable => Duration::ZERO,
        RepeatInfo::Repeat { delay, .. } => Duration::from_millis(*delay as u64),
    }
}

impl App {
    /// Armar la repetición de la tecla recién presionada (si la acción es
    /// repetible: navegación, texto y borrado).
    fn arm_repeat(&mut self, event: KeyEvent) {
        let action = input::translate(&event, &self.modifiers);
        if !matches!(
            action,
            Action::MoveSelection(_) | Action::Backspace | Action::Text(_)
        ) {
            return;
        }
        if repeat_gap(&self.repeat_info).is_none() {
            return;
        }
        self.repeat = Some(KeyRepeat {
            raw_code: event.raw_code,
            event,
            next_fire: Instant::now() + repeat_delay(&self.repeat_info),
        });
    }

    /// Si toca repetir, aplicar la acción y reprogramar el disparo.
    fn fire_repeat_if_due(&mut self) {
        let now = Instant::now();
        let Some(rep) = self.repeat.as_ref() else {
            return;
        };
        if now < rep.next_fire {
            return;
        }
        let Some(gap) = repeat_gap(&self.repeat_info) else {
            self.repeat = None;
            return;
        };
        let event = rep.event.clone();
        // Reprogramar conservando el ritmo de disparo aunque lleguemos tarde.
        if let Some(rep) = &mut self.repeat {
            rep.next_fire = now + gap;
        }
        let action = input::translate(&event, &self.modifiers);
        self.apply_action(action);
    }

    /// Instante objetivo de cualquier temporizador del bucle
    /// (animación de alto o repetición de tecla).
    fn next_timer_deadline(&self) -> Option<Instant> {
        self.repeat.as_ref().map(|rep| rep.next_fire)
    }
}

impl HeightAnim {
    fn sample(&self, now: Instant) -> f32 {
        let t = (now - self.start).as_secs_f32() / ANIM_DURATION.as_secs_f32();
        let t = t.clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        self.from + (self.to - self.from) * eased
    }

    fn done(&self, now: Instant) -> bool {
        now - self.start >= ANIM_DURATION
    }
}

struct App {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    pool: SlotPool,
    layer: LayerSurface,
    width: u32,
    height: u32,
    exit: bool,
    dirty: bool,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    modifiers: Modifiers,
    text: TextEngine,
    ui: UiState,
    /// Instant de arranque (para ASPIRE_MENU_DEBUG_TIMING).
    started: Option<Instant>,
    /// Handle del bucle de eventos (para pedir *frame callbacks* durante la
    /// animación de redimensionado).
    qh: QueueHandle<App>,
    /// Animación de alto en curso (None fuera de ella).
    height_anim: Option<HeightAnim>,
    /// Tecla mantenida presionada (auto-repetición).
    repeat: Option<KeyRepeat>,
    /// `repeat_info` del compositor (rate/delay). Por defecto, los valores
    /// habituales de wlroots/MangoWC por si el compositor no lo envía.
    repeat_info: RepeatInfo,
    /// Vigilante inotify del tema para recargar los colores
    /// en vivo sin reiniciar. `None` si el tema no se pudo vigilar.
    color_watch: Option<i32>,
}

impl App {
    fn draw(&mut self) -> Result<(), String> {
        // Avanzar la animación de alto si hay una en curso.
        if let Some(anim) = &self.height_anim {
            let now = Instant::now();
            if anim.done(now) {
                self.height = anim.to.max(1.0).round() as u32;
                self.layer.set_size(theme::SURFACE_W, self.height);
                self.height_anim = None;
            } else {
                self.height = anim
                    .sample(now)
                    .round()
                    .clamp(1.0, theme::SURFACE_H_MAX as f32) as u32;
                self.layer.set_size(theme::SURFACE_W, self.height);
            }
        }

        let width = self.width.max(1);
        let height = self.height.max(1);
        let stride = width as i32 * 4;

        let (buffer, canvas) = self
            .pool
            .create_buffer(
                width as i32,
                height as i32,
                stride,
                wl_shm::Format::Argb8888,
            )
            .map_err(|error| format!("No se pudo crear el buffer compartido: {error}"))?;

        {
            let mut pixmap = PixmapMut::from_bytes(canvas, width, height)
                .ok_or_else(|| "No se pudo crear el lienzo de tiny-skia".to_string())?;
            ui::draw(&mut pixmap, &mut self.text, &self.ui);
        }

        // tiny-skia usa RGBA; ARGB8888 en little-endian espera BGRA.
        renderer::swizzle_rb(canvas);

        // Mientras la animación de alto sigue en curso, pedir el *frame
        // callback* ANTES del commit: la petición surte efecto en ese
        // commit y el compositor avisa cuando es buen momento para el
        // siguiente paso. Fuera de la animación no se pide ninguno.
        if self.height_anim.is_some() {
            let surface = self.layer.wl_surface().clone();
            surface.frame(&self.qh, FrameCallbackData(surface.clone()));
        }

        let surface = self.layer.wl_surface();
        surface.damage_buffer(0, 0, width as i32, height as i32);
        buffer
            .attach_to(surface)
            .map_err(|error| format!("No se pudo adjuntar el buffer a la superficie: {error}"))?;
        self.layer.commit();

        if let Some(started) = self.started.take() {
            if std::env::var_os("ASPIRE_MENU_DEBUG_TIMING").is_some() {
                eprintln!(
                    "aspire-menu: primer frame en {:.1} ms",
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
        }

        Ok(())
    }

    fn apply_action(&mut self, action: Action) {
        let changed = match action {
            Action::Exit => {
                self.exit = true;
                true
            }
            Action::MoveSelection(delta) => self.ui.move_selection(delta),
            Action::First => self.ui.select_first(),
            Action::Last => self.ui.select_last(),
            Action::Backspace => self.ui.backspace(),
            Action::Clear => self.ui.clear_query(),
            Action::GoBack => self.ui.go_back(),
            Action::Activate => {
                self.activate_current();
                true
            }
            Action::Text(ch) => self.ui.push_char(ch),
            Action::None => false,
        };

        // Las búsquedas/limpias/retrocesos también cambian la altura.
        self.request_resize_if_needed();

        if changed {
            self.dirty = true;
        }
    }

    /// Activación compartida por teclado y ratón (mismo comportamiento).
    /// La activación puede cambiar el nivel (submenús) o el modo (Engine),
    /// lo que altera el número de filas: pide el nuevo tamaño.
    fn activate_current(&mut self) {
        if let Some(cmd) = self.ui.activate() {
            match cmd.trim() {
                // Acciones internas del menú real (`[actions]` con
                // `type = "internal"`): no ejecutan ningún comando externo.
                "quit" => {
                    self.exit = true;
                }
                "reload" => {
                    // Releer menu.toml y reconstruir la UI (mantiene el menú abierto).
                    match menu::MenuTree::load(None) {
                        Ok(tree) => {
                            self.ui = UiState::new(tree);
                            self.dirty = true;
                        }
                        Err(error) => eprintln!("aspire-menu: no pude recargar: {error}"),
                    }
                }
                _ => {
                    spawn_action(&cmd);
                    self.exit = true;
                }
            }
        }
        self.request_resize_if_needed();
    }

    /// Si el contenido cambió de alto (búsqueda, submenú, Engine...),
    /// arranca (o re-orienta) la animación leve de redimensionado hacia
    /// el nuevo tamaño. `set_size` es double-buffered: se aplica con el
    /// siguiente commit de `draw`.
    fn request_resize_if_needed(&mut self) {
        let desired = self.ui.height.max(1.0).round() as u32;
        // Objetivo actual: el destino de la animación en curso o el alto ya
        // pedido. Así retargeting de teclas no reinicia la animación sin querer.
        let target = self
            .height_anim
            .as_ref()
            .map(|anim| anim.to)
            .unwrap_or(self.height as f32);
        if (desired as f32 - target).abs() < 0.5 {
            return;
        }
        self.height_anim = Some(HeightAnim {
            from: self.height as f32,
            to: desired as f32,
            start: Instant::now(),
        });
        // Garantizar que `draw` se ejecuta aunque nada más cambie.
        self.dirty = true;
    }

    fn update_hover(&mut self, x: f64, y: f64) {
        let hovered = match ui::hit_test(&self.ui, x, y) {
            Hit::Row(index) => Some(index),
            Hit::None => None,
        };

        if self.ui.hover != hovered {
            self.ui.hover = hovered;
            self.dirty = true;
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_factor: i32,
    ) {
        // No se usa: el menú dibuja a escala 1.
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
        // No se usa.
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        // Solo se usan frame callbacks durante la animación de alto:
        // marcar dirty hace que el bucle vuelva a `draw`, que avanza
        // la animación un paso y pide el siguiente callback.
        if self.height_anim.is_some() {
            self.dirty = true;
        }
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
        // No se usa.
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
        // No se usa.
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        // No se usa.
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        // No se usa.
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        // No se usa.
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        let desired = self.ui.height.max(1.0).round() as u32;
        let width = NonZeroU32::new(configure.new_size.0).map_or(theme::SURFACE_W, NonZeroU32::get);
        // 0 = el compositor elige; usar la altura deseada por el contenido.
        let height = NonZeroU32::new(configure.new_size.1).map_or(desired, NonZeroU32::get);

        // Sin bucles configure→set_size: solo adoptamos lo que diga el
        // compositor; el contenido pide tamaño en `apply_action`.
        self.width = width;
        self.height = height;
        self.dirty = true;
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            match self.seat_state.get_keyboard(qh, &seat, None) {
                Ok(keyboard) => self.keyboard = Some(keyboard),
                Err(error) => eprintln!("aspire-menu: no se pudo crear el teclado: {error}"),
            }
        }

        if capability == Capability::Pointer && self.pointer.is_none() {
            match self.seat_state.get_pointer(qh, &seat) {
                Ok(pointer) => self.pointer = Some(pointer),
                Err(error) => eprintln!("aspire-menu: no se pudo crear el puntero: {error}"),
            }
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard {
            if let Some(keyboard) = self.keyboard.take() {
                keyboard.release();
            }
        }
        if capability == Capability::Pointer {
            if let Some(pointer) = self.pointer.take() {
                pointer.release();
            }
        }
    }

    fn remove_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {
    }
}

impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _surface: &wl_surface::WlSurface,
        _serial: u32,
        _raw: &[u32],
        _keysyms: &[smithay_client_toolkit::seat::keyboard::Keysym],
    ) {
        // No se usa.
    }

    fn leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _surface: &wl_surface::WlSurface,
        _serial: u32,
    ) {
        // Sin foco: ninguna tecla se repite.
        self.repeat = None;
    }

    fn press_key(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        event: KeyEvent,
    ) {
        let action = input::translate(&event, &self.modifiers);
        self.apply_action(action);
        // En compositores con wl_keyboard v10 el propio compositor emite
        // los eventos "repeated"; no duplicamos el temporizador local.
        if keyboard.version() >= 10 {
            return;
        }
        self.arm_repeat(event);
    }

    fn repeat_key(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        event: KeyEvent,
    ) {
        // El compositor repite por su cuenta (wl_keyboard v10): cancelar el
        // temporizador local para no duplicar disparos.
        if let Some(rep) = &self.repeat {
            if rep.raw_code == event.raw_code {
                self.repeat = None;
            }
        }
        let action = input::translate(&event, &self.modifiers);
        self.apply_action(action);
    }

    fn release_key(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        event: KeyEvent,
    ) {
        // La tecla solta detiene su propia repetición.
        if let Some(rep) = &self.repeat {
            if rep.raw_code == event.raw_code {
                self.repeat = None;
            }
        }
    }

    fn update_modifiers(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        modifiers: Modifiers,
        _raw_modifiers: RawModifiers,
        _layout: u32,
    ) {
        self.modifiers = modifiers;
    }

    fn update_repeat_info(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        info: RepeatInfo,
    ) {
        self.repeat_info = info;
    }
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            if &event.surface != self.layer.wl_surface() {
                continue;
            }

            match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    self.update_hover(event.position.0, event.position.1);
                }
                PointerEventKind::Leave { .. } => {
                    if self.ui.hover.is_some() {
                        self.ui.hover = None;
                        self.dirty = true;
                    }
                }
                PointerEventKind::Press { button, .. } => {
                    if button != BTN_LEFT {
                        continue;
                    }
                    match ui::hit_test(&self.ui, event.position.0, event.position.1) {
                        Hit::Row(index) => {
                            self.ui.current = index;
                            // Mismo comportamiento que Enter: ejecuta la
                            // acción (y cierra) o entra al nivel, pidiendo
                            // el nuevo tamaño al compositor.
                            self.activate_current();
                            self.dirty = true;
                        }
                        Hit::None => {}
                    }
                }
                PointerEventKind::Release { .. } => {}
                PointerEventKind::Axis { vertical, .. } => {
                    if vertical.is_none() {
                        continue;
                    }
                    let delta = if vertical.absolute > 0.0 || vertical.value120 > 0 {
                        1
                    } else {
                        -1
                    };
                    if self.ui.move_selection(delta) {
                        self.dirty = true;
                    }
                }
            }
        }
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_registry!(App);
delegate_dispatch2!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }

    registry_handlers![OutputState, SeatState];
}

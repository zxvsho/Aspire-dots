//! Conexión Wayland, superficie layer-shell y bucle de eventos.
//!
//! Superficie fija 880×520 (sin anclas: el compositor la centra), capa
//! Overlay, teclado exclusivo. Sin animaciones ni frame callbacks: el
//! búfer solo se crea cuando el estado cambia (teclado, ratón, tema).

use std::num::NonZeroU32;
use std::os::unix::io::AsRawFd;
use std::time::{Duration, Instant};

use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState};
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
use smithay_client_toolkit::shell::wlr_layer::{
    LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure, SurfaceKind,
};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry};
use tiny_skia::PixmapMut;

use crate::clipboard;
use crate::input::{self, Action};
use crate::theme;
use crate::ui::{self, AppState, ClickRow, Hit};
use aspire_graph::text::TextEngine;
use aspire_graph::theme_watch::ThemeWatch;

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

    let has_layer_shell = globals
        .contents()
        .with_list(|list| list.iter().any(|global| global.interface == "zwlr_layer_shell_v1"));
    if !has_layer_shell {
        return Err(
            "El compositor no ofrece zwlr_layer_shell_v1 (wlr-layer-shell).\n\
             Aspire-clip necesita un compositor compatible, como MangoWC, Sway o Hyprland."
                .to_string(),
        );
    }

    let compositor = CompositorState::bind(&globals, &qh)
        .map_err(|error| format!("wl_compositor no está disponible: {error}"))?;
    let layer_shell = LayerShell::bind(&globals, &qh)
        .map_err(|error| format!("No se pudo usar zwlr_layer_shell_v1: {error}"))?;
    let shm = Shm::bind(&globals, &qh)
        .map_err(|error| format!("wl_shm no está disponible: {error}"))?;

    // Portapapeles: el historial lo mantiene cliphist en un proceso aparte
    // (vigilante wl-paste en el autostart del compositor). Aquí solo lo leemos.
    let history = clipboard::load_history();
    // Cargar la paleta una vez al arrancar (el vigilante la refrescará en vivo).
    theme::reload_theme_colors();
    let initial = AppState::new(history);

    let pool_size = theme::WIN_W as usize * theme::WIN_H as usize * 4;
    let pool = SlotPool::new(pool_size, &shm)
        .map_err(|error| format!("No se pudo crear el pool de memoria compartida: {error}"))?;

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(
        &qh,
        surface,
        smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        // Mismo namespace que la versión GTK4: así la regla del compositor
        // (`layer_rule=no_blur:1,layer_name:aspire-clip`) aplica igual.
        Some("aspire-clip"),
        None,
    );
    layer.set_keyboard_interactivity(
        smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity::Exclusive,
    );
    layer.set_size(theme::WIN_W, theme::WIN_H);
    layer.set_exclusive_zone(0);
    // El primer commit sin búfer es obligatorio para que el compositor envíe
    // el configure inicial.
    layer.commit();

    let mut app = App {
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        shm,
        pool,
        layer,
        exit: false,
        dirty: false,
        keyboard: None,
        pointer: None,
        modifiers: Modifiers::default(),
        text: TextEngine::new(),
        ui: initial,
        started: Some(started),
        repeat: None,
        repeat_info: RepeatInfo::Repeat {
            rate: NonZeroU32::new(25).unwrap(),
            delay: 600,
        },
        color_watch: ThemeWatch::setup(),
    };

    loop {
        // Único punto de espera: eventos Wayland, cambios del tema (inotify)
        // o el temporizador de repetición de tecla.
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
    if let SurfaceKind::Wlr(wlr) = app.layer.kind() {
        wlr.destroy();
    }
    drop(app);
    let _ = conn.flush();

    Ok(())
}

/// Tecla mantenida presionada (auto-repetición local).
struct KeyRepeat {
    /// Evento de la tecla presionada (se re-traduce en cada disparo).
    event: KeyEvent,
    /// Código en bruto de la tecla (para soltarla).
    raw_code: u32,
    /// Momento del próximo disparo.
    next_fire: Instant,
}

/// Intervalo entre repeticiones según `repeat_info` del compositor.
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

struct App {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    pool: SlotPool,
    layer: LayerSurface,
    exit: bool,
    dirty: bool,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    modifiers: Modifiers,
    text: TextEngine,
    ui: AppState,
    /// Instant de arranque (para ASPIRE_CLIP_DEBUG_TIMING).
    started: Option<Instant>,
    /// Tecla mantenida presionada (auto-repetición).
    repeat: Option<KeyRepeat>,
    /// Ajustes de repetición anunciados por el compositor.
    repeat_info: RepeatInfo,
    /// Vigilante inotify de la paleta del theme-engine.
    color_watch: Option<ThemeWatch>,
}

impl App {
    /// Crea un búfer, dibuja la UI y lo adjunta a la superficie.
    fn draw(&mut self) -> Result<(), String> {
        let width = theme::WIN_W as i32;
        let height = theme::WIN_H as i32;
        let stride = width * 4;

        let (buffer, canvas) = self
            .pool
            .create_buffer(width, height, stride, wl_shm::Format::Argb8888)
            .map_err(|error| format!("No se pudo crear el buffer compartido: {error}"))?;

        {
            let mut pixmap = PixmapMut::from_bytes(canvas, theme::WIN_W, theme::WIN_H)
                .ok_or_else(|| "No se pudo crear el lienzo de tiny-skia".to_string())?;
            ui::draw(&mut pixmap, &mut self.text, &mut self.ui);
        }

        // tiny-skia usa RGBA; ARGB8888 en little-endian espera BGRA.
        aspire_graph::draw::swizzle_rb(canvas);

        let surface = self.layer.wl_surface();
        surface.damage_buffer(0, 0, width, height);
        buffer
            .attach_to(surface)
            .map_err(|error| format!("No se pudo adjuntar el buffer a la superficie: {error}"))?;
        self.layer.commit();

        if let Some(started) = self.started.take() {
            if std::env::var_os("ASPIRE_CLIP_DEBUG_TIMING").is_some() {
                eprintln!(
                    "aspire-clip: primer frame en {:.1} ms",
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
        }

        Ok(())
    }

    /// Copia la selección actual al portapapeles con `wl-copy` y cierra.
    /// Igual que la versión GTK4: cierra aunque la copia falle.
    fn activate(&mut self) {
        if let Some(item) = self.ui.copy_target() {
            let _ = clipboard::copy_item(&item);
        }
        self.exit = true;
    }

    fn apply_action(&mut self, action: Action) {
        let changed = match action {
            Action::Exit => {
                self.exit = true;
                true
            }
            Action::MoveSelection(delta) => self.ui.move_selection(delta),
            Action::Backspace => {
                self.ui.backspace();
                true
            }
            Action::DeleteWord => {
                self.ui.delete_word();
                true
            }
            Action::Clear => {
                self.ui.clear_query();
                true
            }
            Action::Activate => {
                self.activate();
                true
            }
            Action::Text(ch) => {
                self.ui.push_char(ch);
                true
            }
            Action::None => false,
        };

        if changed {
            self.dirty = true;
        }
    }

    /// Arma la repetición de la tecla recién presionada (navegación,
    /// borrado y texto son repetibles; salir/copiar no).
    fn arm_repeat(&mut self, event: KeyEvent) {
        let action = input::translate(&event, &self.modifiers);
        if !matches!(
            action,
            Action::MoveSelection(_) | Action::Backspace | Action::DeleteWord | Action::Text(_)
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

    /// Si toca repetir, aplica la acción y reprograma el disparo.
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
        if let Some(rep) = &mut self.repeat {
            rep.next_fire = now + gap;
        }
        let action = input::translate(&event, &self.modifiers);
        self.apply_action(action);
    }

    /// Instante objetivo del temporizador del bucle (repetición de tecla).
    fn next_timer_deadline(&self) -> Option<Instant> {
        self.repeat.as_ref().map(|rep| rep.next_fire)
    }

    /// Drena el vigilante del tema: relee la paleta y re-arma los watches.
    /// Devuelve `true` si los colores cambiaron.
    fn drain_color_watch(&mut self) -> bool {
        let Some(watch) = self.color_watch.as_mut() else {
            return false;
        };
        watch.drain_and_rearm();
        theme::reload_theme_colors()
    }
}


/// Espera eventos de Wayland o un cambio del tema con `poll(2)` sobre el
/// socket de conexión y el fd inotify. Comparte el único `poll` para
/// mantener el CPU en 0 en reposo; la repetición de tecla aporta el único
/// *timeout* posible.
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

    let timeout = app
        .next_timer_deadline()
        .map(|d| {
            d.saturating_duration_since(Instant::now())
                .as_millis()
                .min(i32::MAX as u128) as i32
        })
        .unwrap_or(-1);

    let Some(guard) = event_queue.prepare_read() else {
        // Había eventos ya encolados internamente: despacharlos ya.
        let _ = event_queue.dispatch_pending(app);
        if app.drain_color_watch() {
            app.dirty = true;
        }
        return Ok(());
    };

    let wfd = guard.connection_fd().as_raw_fd();
    let watch_fd = app.color_watch.as_ref().map_or(-1, ThemeWatch::fd);
    let mut pfds = [
        libc::pollfd { fd: wfd, events: libc::POLLIN, revents: 0 },
        libc::pollfd {
            fd: watch_fd,
            events: libc::POLLIN | libc::POLLERR | libc::POLLHUP,
            revents: 0,
        },
    ];
    let nfds = if watch_fd >= 0 { 2 } else { 1 };

    let ret = unsafe { libc::poll(pfds.as_mut_ptr(), nfds as libc::nfds_t, timeout) };
    if ret > 0 {
        if pfds[0].revents & libc::POLLIN != 0 {
            let _ = guard.read();
            event_queue
                .dispatch_pending(app)
                .map_err(|error| format!("Error en el bucle de eventos Wayland: {error}"))?;
        }
        if watch_fd >= 0 && (pfds[1].revents & (libc::POLLIN | libc::POLLERR | libc::POLLHUP)) != 0 {
            if app.drain_color_watch() {
                app.dirty = true;
            }
        }
    }
    // ret == 0: venció el plazo (tocará repetir la tecla).
    // ret < 0 (EINTR): el bucle reevalúa los temporizadores.
    Ok(())
}

impl LayerShellHandler for App {
    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        let _ = configure; // Tamaño fijo: no hay nada que reajustar.
        // El primer configure es el momento de pintar el primer frame.
        self.dirty = true;
    }

    fn closed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
    ) {
        self.exit = true;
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
        // No se usa: aspire-clip dibuja a escala 1.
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
        // Sin frame callbacks: solo se pinta a petición.
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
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

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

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
                Err(error) => eprintln!("aspire-clip: no pude obtener el teclado: {error}"),
            }
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            match self.seat_state.get_pointer(qh, &seat) {
                Ok(pointer) => self.pointer = Some(pointer),
                Err(error) => eprintln!("aspire-clip: no pude obtener el puntero: {error}"),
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

    fn remove_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {}

    fn new_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {}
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
        // En compositores con wl_keyboard v10 el compositor emite los
        // eventos "repeated"; no duplicamos el temporizador local.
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
        // La tecla suelta detiene su propia repetición.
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
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {}
                PointerEventKind::Leave { .. } => {}
                PointerEventKind::Press { button, .. } => {
                    if button != BTN_LEFT {
                        continue;
                    }
                    if let Hit::Row(index) = ui::AppState::hit_test(&self.ui, event.position.0, event.position.1) {
                        match self.ui.click_row(index) {
                            // La fila ya era la seleccionada: copiar y cerrar.
                            ClickRow::Activate => self.activate(),
                            ClickRow::Selected => self.dirty = true,
                            ClickRow::Miss => {}
                        }
                    }
                }
                PointerEventKind::Release { .. } => {}
                PointerEventKind::Axis { vertical, .. } => {
                    // Dirección dominante (value120 preferido; absolute como
                    // respaldo para ratones con rueda suave).
                    let unit = if vertical.value120 != 0 {
                        vertical.value120 as f32 / 120.0
                    } else if vertical.absolute != 0.0 {
                        vertical.absolute as f32 / 10.0
                    } else {
                        continue;
                    };
                    // Sobre el panel izquierdo desplaza la lista; sobre el
                    // derecho, hace zoom si la selección es una imagen o
                    // desplaza la vista previa de texto.
                    let over_left = event.position.0 < theme::LEFT_W as f64;
                    let changed = if over_left {
                        self.ui.scroll_list(unit * theme::ROW_H)
                    } else {
                        self.ui.scroll_preview(unit * 60.0)
                    };
                    if changed {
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

use crate::ui::{self, Action, Gallery, HEIGHT, WIDTH};
use aspire_graph::text::TextEngine;
use aspire_graph::theme_watch::ThemeWatch;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::{
    channel, generic::Generic, EventLoop, Interest, Mode, PostAction,
};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::{
    wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface,
};
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{
    KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers,
};
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::{
    KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use std::error::Error;
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::sync::mpsc;
use tiny_skia::{FilterQuality, Pixmap, PixmapMut, PixmapPaint, Transform};

const BTN_LEFT: u32 = 0x110;

pub fn run() -> Result<(), Box<dyn Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init(&connection)?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh)?;
    let shell = LayerShell::bind(&globals, &qh)
        .map_err(|err| format!("El compositor necesita wlr-layer-shell: {err}"))?;
    let shm = Shm::bind(&globals, &qh)?;
    let pool = SlotPool::new((WIDTH * HEIGHT * 4) as usize, &shm)?;

    let layer = shell.create_layer_surface(
        &qh,
        compositor.create_surface(&qh),
        Layer::Overlay,
        Some("aspire-themes"),
        None,
    );
    layer.set_size(WIDTH, HEIGHT);
    layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    layer.set_exclusive_zone(0);
    layer.commit();

    let mut event_loop = EventLoop::<App>::try_new()?;
    let handle = event_loop.handle();
    WaylandSource::new(connection.clone(), queue).insert(handle.clone())?;
    let (results, receiver) = channel::channel();
    handle.insert_source(receiver, |event, _, app| {
        if let channel::Event::Msg(message) = event {
            app.worker_finished(message);
        }
    })?;
    let watch = ThemeWatch::setup();
    if let Some(watch) = &watch {
        let fd = watch.as_fd().try_clone_to_owned()?;
        handle.insert_source(
            Generic::new(fd, Interest::READ, Mode::Level),
            |_, _, app| {
                if let Some(watch) = &mut app.theme_watch {
                    watch.drain_and_rearm();
                    app.gallery.reload_theme();
                    app.dirty = true;
                }
                Ok(PostAction::Continue)
            },
        )?;
    }
    let (preview_tx, preview_rx) = mpsc::channel::<(u64, PathBuf)>();
    let preview_results = results.clone();
    std::thread::Builder::new()
        .name("theme-preview".into())
        .spawn(move || {
            while let Ok(first) = preview_rx.recv() {
                // At most one image is decoded at once; rapid navigation replaces queued previews.
                let (generation, path) = preview_rx.try_iter().last().unwrap_or(first);
                let image = ui::decode_preview(&path);
                if preview_results
                    .send(WorkerResult::Preview(generation, image))
                    .is_err()
                {
                    break;
                }
            }
        })?;

    let mut app = App {
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        keyboard: None,
        pointer: None,
        shm,
        pool,
        layer,
        size: (WIDTH, HEIGHT),
        scale: 1,
        configured: false,
        dirty: false,
        closed: false,
        gallery: Gallery::new(),
        text: TextEngine::new(),
        canvas: Pixmap::new(WIDTH, HEIGHT).ok_or("No se pudo reservar el lienzo de tiny-skia")?,
        theme_watch: watch,
        preview_tx,
        generation: 0,
        results,
    };
    app.load_preview();
    while !app.closed {
        event_loop.dispatch(None, &mut app)?;
        if app.configured && app.dirty && !app.closed {
            app.draw()?;
            app.dirty = false;
        }
    }
    drop(app);
    connection.flush()?;
    Ok(())
}

enum WorkerResult {
    Preview(u64, Option<Pixmap>),
    Applied(Result<(), String>),
}

struct App {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    shm: Shm,
    pool: SlotPool,
    layer: LayerSurface,
    size: (u32, u32),
    scale: i32,
    configured: bool,
    dirty: bool,
    closed: bool,
    gallery: Gallery,
    text: TextEngine,
    canvas: Pixmap,
    theme_watch: Option<ThemeWatch>,
    preview_tx: mpsc::Sender<(u64, PathBuf)>,
    generation: u64,
    results: channel::Sender<WorkerResult>,
}

impl App {
    fn load_preview(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.gallery.preview = None;
        self.gallery.preview_pending = self
            .gallery
            .wallpaper
            .clone()
            .is_some_and(|path| self.preview_tx.send((self.generation, path)).is_ok());
        self.dirty = true;
    }

    fn worker_finished(&mut self, result: WorkerResult) {
        match result {
            WorkerResult::Preview(generation, image) if generation == self.generation => {
                self.gallery.preview = image;
                self.gallery.preview_pending = false;
                self.dirty = true;
            }
            WorkerResult::Preview(..) => {}
            WorkerResult::Applied(Ok(())) => self.closed = true,
            WorkerResult::Applied(Err(error)) => {
                self.gallery.busy = false;
                self.gallery.status = error;
                self.gallery.reload_theme();
                self.dirty = true;
            }
        }
    }

    fn action(&mut self, action: Action) {
        if self.gallery.busy {
            return;
        }
        let changed = match action {
            Action::Move(delta) => self.gallery.move_selection(delta),
            Action::Select(index) => self.gallery.select(index),
            Action::Next => self.gallery.next_wallpaper(),
            Action::Close => {
                self.closed = true;
                false
            }
            Action::Apply => {
                self.apply();
                false
            }
        };
        if changed {
            self.load_preview();
        }
    }

    fn apply(&mut self) {
        let Some(package) = self.gallery.package_to_apply() else {
            return;
        };
        let wallpaper = self.gallery.wallpaper.clone();
        let sender = self.results.clone();
        self.gallery.busy = true;
        self.gallery.status = "APLICANDO TEMA...".into();
        self.dirty = true;
        let worker = std::thread::Builder::new()
            .name("theme-apply".into())
            .spawn(move || {
                let result = aspire_core::themes::apply_package_with_wallpaper(
                    &package,
                    wallpaper.as_deref(),
                )
                .map_err(|err| format!("{err:#}"));
                let _ = sender.send(WorkerResult::Applied(result));
            });
        if let Err(err) = worker {
            self.worker_finished(WorkerResult::Applied(Err(err.to_string())));
        }
    }

    fn layout(&self) -> (f32, f32, f32) {
        let (width, height) = (self.size.0 as f32, self.size.1 as f32);
        let fit = (width / WIDTH as f32).min(height / HEIGHT as f32).min(1.0);
        (
            fit,
            (width - WIDTH as f32 * fit) / 2.0,
            (height - HEIGHT as f32 * fit) / 2.0,
        )
    }

    fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        let (fit, x, y) = self.layout();
        let (width, height) = (
            self.size.0 * self.scale as u32,
            self.size.1 * self.scale as u32,
        );
        let (buffer, bytes) = self.pool.create_buffer(
            width as i32,
            height as i32,
            (width * 4) as i32,
            wl_shm::Format::Argb8888,
        )?;
        ui::draw(&mut self.canvas.as_mut(), &mut self.text, &self.gallery);
        let mut target = PixmapMut::from_bytes(bytes, width, height)
            .ok_or("No se pudo preparar el búfer gráfico")?;
        let scale = self.scale as f32;
        let factor = fit * scale;
        target.fill(tiny_skia::Color::TRANSPARENT);
        let paint = PixmapPaint {
            quality: if fit == 1.0 {
                FilterQuality::Nearest
            } else {
                FilterQuality::Bilinear
            },
            ..Default::default()
        };
        target.draw_pixmap(
            0,
            0,
            self.canvas.as_ref(),
            &paint,
            Transform::from_scale(factor, factor).post_translate(x * scale, y * scale),
            None,
        );
        #[cfg(target_endian = "little")]
        aspire_graph::draw::swizzle_rb(bytes);
        #[cfg(target_endian = "big")]
        for pixel in bytes.chunks_exact_mut(4) {
            pixel.rotate_right(1);
        }
        let surface = self.layer.wl_surface();
        surface.set_buffer_scale(self.scale);
        surface.damage_buffer(0, 0, width as i32, height as i32);
        buffer.attach_to(surface)?;
        self.layer.commit();
        Ok(())
    }
}

impl LayerShellHandler for App {
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let (width, height) = configure.new_size;
        self.size = (
            if width == 0 { WIDTH } else { width },
            if height == 0 { HEIGHT } else { height },
        );
        self.configured = true;
        self.dirty = true;
    }

    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.closed = true;
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        factor: i32,
    ) {
        self.scale = factor.max(1);
        self.dirty = true;
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Keyboard if self.keyboard.is_none() => {
                self.keyboard = self.seats.get_keyboard(qh, &seat, None).ok();
            }
            Capability::Pointer if self.pointer.is_none() => {
                self.pointer = self.seats.get_pointer(qh, &seat).ok();
            }
            _ => {}
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Keyboard => {
                if let Some(keyboard) = self
                    .keyboard
                    .take()
                    .filter(|keyboard| keyboard.version() >= 3)
                {
                    keyboard.release();
                }
            }
            Capability::Pointer => {
                if let Some(pointer) = self.pointer.take().filter(|pointer| pointer.version() >= 3)
                {
                    pointer.release();
                }
            }
            _ => {}
        }
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        let action = match event.keysym {
            Keysym::Up => Action::Move(-1),
            Keysym::Down => Action::Move(1),
            Keysym::Page_Up => Action::Move(-8),
            Keysym::Page_Down => Action::Move(8),
            Keysym::Return | Keysym::KP_Enter => Action::Apply,
            Keysym::n | Keysym::N => Action::Next,
            Keysym::Escape => Action::Close,
            _ => return,
        };
        self.action(action);
    }

    fn repeat_key(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        keyboard: &wl_keyboard::WlKeyboard,
        serial: u32,
        event: KeyEvent,
    ) {
        if matches!(event.keysym, Keysym::Up | Keysym::Down) {
            self.press_key(conn, qh, keyboard, serial, event);
        }
    }
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        let (fit, x, y) = self.layout();
        for event in events {
            if &event.surface != self.layer.wl_surface() {
                continue;
            }
            let position = (
                (event.position.0 - f64::from(x)) / f64::from(fit),
                (event.position.1 - f64::from(y)) / f64::from(fit),
            );
            let action = match event.kind {
                PointerEventKind::Press {
                    button: BTN_LEFT, ..
                } => self.gallery.hit_test(position.0, position.1),
                PointerEventKind::Axis { vertical, .. } if vertical.value120 != 0 => {
                    Some(Action::Move(vertical.value120.signum() as isize))
                }
                PointerEventKind::Axis { vertical, .. } if vertical.absolute != 0.0 => {
                    Some(Action::Move(vertical.absolute.signum() as isize))
                }
                _ => None,
            };
            if let Some(action) = action {
                self.action(action);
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
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

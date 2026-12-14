use aspire_core::colors;
use aspire_core::theme_engine::{Palette, Rgb};
use aspire_core::themes::{self, ThemePackage};
use aspire_graph::draw::{fill_rect, stroke_round_rect};
use aspire_graph::text::TextEngine;
use cosmic_text::{Align, Weight};
use image::GenericImageView;
use std::path::{Path, PathBuf};
use tiny_skia::{Color, Pixmap, PixmapMut, PixmapPaint, Transform};

pub const WIDTH: u32 = 880;
pub const HEIGHT: u32 = 526;
const VISIBLE_ROWS: usize = 8;
const ROW_HEIGHT: f32 = 38.0;
const LIST_TOP: f32 = 112.0;
const PREVIEW: Rect = Rect(272.0, 140.0, 592.0, 268.0);
const NEXT: Rect = Rect(562.0, 482.0, 131.0, 30.0);
const APPLY: Rect = Rect(702.0, 482.0, 156.0, 30.0);

pub enum Action {
    Move(isize),
    Select(usize),
    Next,
    Apply,
    Close,
}

struct Entry {
    package: ThemePackage,
    wallpapers: Vec<PathBuf>,
}

pub struct Gallery {
    entries: Vec<Entry>,
    selected: usize,
    first_row: usize,
    active: Option<String>,
    chrome: Chrome,
    pub wallpaper: Option<PathBuf>,
    palette: Option<Palette>,
    pub preview: Option<Pixmap>,
    pub preview_pending: bool,
    pub status: String,
    pub busy: bool,
}

impl Gallery {
    pub fn new() -> Self {
        let entries: Vec<_> = themes::discover_themes()
            .into_iter()
            .map(|package| Entry {
                wallpapers: themes::theme_wallpapers(&package),
                package,
            })
            .collect();
        let active = active_theme();
        let selected = entries
            .iter()
            .position(|entry| Some(&entry.package.id) == active.as_ref())
            .unwrap_or_default();
        let mut state = Self {
            entries,
            selected,
            first_row: selected.saturating_sub(VISIBLE_ROWS - 1),
            active,
            chrome: Chrome::load(),
            wallpaper: None,
            palette: None,
            preview: None,
            preview_pending: false,
            status: String::new(),
            busy: false,
        };
        state.load_selection();
        state
    }

    pub fn reload_theme(&mut self) {
        self.chrome = Chrome::load();
        self.active = active_theme();
    }

    pub fn package_to_apply(&self) -> Option<ThemePackage> {
        self.palette.as_ref()?;
        Some(self.entries.get(self.selected)?.package.clone())
    }

    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.entries.len() || index == self.selected {
            return false;
        }
        self.selected = index;
        self.first_row = self
            .first_row
            .clamp(index.saturating_sub(VISIBLE_ROWS - 1), index);
        self.load_selection();
        true
    }

    pub fn move_selection(&mut self, delta: isize) -> bool {
        let index = self
            .selected
            .saturating_add_signed(delta)
            .min(self.entries.len().saturating_sub(1));
        self.select(index)
    }

    pub fn next_wallpaper(&mut self) -> bool {
        let Some(entry) = self.entries.get(self.selected) else {
            return false;
        };
        if entry.wallpapers.len() < 2 {
            return false;
        }
        let next = entry
            .wallpapers
            .iter()
            .position(|path| Some(path) == self.wallpaper.as_ref())
            .map_or(0, |index| (index + 1) % entry.wallpapers.len());
        self.wallpaper = Some(entry.wallpapers[next].clone());
        true
    }

    fn load_selection(&mut self) {
        let Some(entry) = self.entries.get(self.selected) else {
            return;
        };
        self.wallpaper = themes::pick_theme_wallpaper(&entry.package);
        match themes::preview_palette(&entry.package) {
            Ok(palette) => {
                self.palette = Some(palette);
                self.status.clear();
            }
            Err(error) => {
                self.palette = None;
                self.status = error.to_string();
            }
        }
    }

    pub fn hit_test(&self, x: f64, y: f64) -> Option<Action> {
        let (x, y) = (x as f32, y as f32);
        if APPLY.contains(x, y) {
            return Some(Action::Apply);
        }
        if NEXT.contains(x, y) {
            return Some(Action::Next);
        }
        (0..VISIBLE_ROWS)
            .find(|&row| row_rect(row).contains(x, y))
            .map(|row| Action::Select(self.first_row + row))
    }
}

fn active_theme() -> Option<String> {
    aspire_core::state::tinty_theme().map(|theme| themes::normalize_theme_id(&theme))
}

pub fn decode_preview(path: &Path) -> Option<Pixmap> {
    let image = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let (width, height) = image.dimensions();
    let max_width = PREVIEW.2 as u32 * 2;
    let max_height = PREVIEW.3 as u32 * 2;
    let scale = (max_width as f32 / width.max(1) as f32)
        .min(max_height as f32 / height.max(1) as f32)
        .min(1.0);
    // Lanczos conserva los bordes nítidos al reducir; `thumbnail` los suaviza.
    let image = if scale < 1.0 {
        image.resize_exact(
            ((width as f32 * scale).round() as u32).max(1),
            ((height as f32 * scale).round() as u32).max(1),
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        image
    };
    let image = image.into_rgba8();
    let (width, height) = image.dimensions();
    let mut pixels = image.into_raw();
    for pixel in pixels.chunks_exact_mut(4) {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
    Pixmap::from_vec(pixels, tiny_skia::IntSize::from_wh(width, height)?)
}

struct Chrome {
    base: Rgb,
    panel: Rgb,
    panel_hi: Rgb,
    text: Rgb,
    muted: Rgb,
    rule: Rgb,
    accent: Rgb,
    accent_soft: Rgb,
    on_accent: Rgb,
    urgent: Rgb,
    shadow: Rgb,
}

impl Chrome {
    fn load() -> Self {
        let colors = colors::load_theme_colors();
        let pick = |color: Option<colors::RgbColor>, fallback| {
            color.map_or(fallback, |rgb| Rgb {
                r: rgb.r,
                g: rgb.g,
                b: rgb.b,
            })
        };
        let base = pick(colors.background, rgb(0x00172e));
        let panel = pick(colors.background_alt, rgb(0x001123));
        let text = pick(colors.foreground, rgb(0xf6dcac));
        let accent = pick(colors.selected, rgb(0xfaa968));
        Self {
            base,
            panel,
            panel_hi: panel.mix(text, 92),
            text,
            muted: text.mix(base, 68),
            rule: text.mix(base, 22),
            accent,
            accent_soft: accent.mix(panel, 22),
            on_accent: pick(colors.selectedtext, base),
            urgent: pick(colors.urgent, rgb(0xf85525)),
            shadow: base.mix(rgb(0x000000), 55),
        }
    }
}

fn rgb(hex: u32) -> Rgb {
    Rgb {
        r: (hex >> 16) as u8,
        g: (hex >> 8) as u8,
        b: hex as u8,
    }
}

fn color(rgb: Rgb) -> Color {
    Color::from_rgba8(rgb.r, rgb.g, rgb.b, 255)
}

#[derive(Clone, Copy)]
struct Rect(f32, f32, f32, f32);

impl Rect {
    fn fill(self, pixmap: &mut PixmapMut<'_>, rgb: Rgb) {
        fill_rect(pixmap, self.0, self.1, self.2, self.3, color(rgb));
    }

    fn outline(self, pixmap: &mut PixmapMut<'_>, rgb: Rgb) {
        stroke_round_rect(pixmap, self.0, self.1, self.2, self.3, 0.0, 1.0, color(rgb));
    }

    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
}

fn row_rect(row: usize) -> Rect {
    Rect(24.0, LIST_TOP + row as f32 * ROW_HEIGHT, 224.0, 34.0)
}

struct Screen<'a, 'p> {
    canvas: &'a mut PixmapMut<'p>,
    text: &'a mut TextEngine,
}

impl Screen<'_, '_> {
    fn label(&mut self, bounds: Rect, value: &str, size: f32, weight: Weight, ink: Rgb) {
        self.label_at(bounds, value, size, weight, ink, Align::Left);
    }

    fn label_center(&mut self, bounds: Rect, value: &str, size: f32, weight: Weight, ink: Rgb) {
        self.label_at(bounds, value, size, weight, ink, Align::Center);
    }

    fn label_at(
        &mut self,
        bounds: Rect,
        value: &str,
        size: f32,
        weight: Weight,
        ink: Rgb,
        align: Align,
    ) {
        let Rect(x, y, width, height) = bounds;
        let value = if align == Align::Left {
            self.text.fit_tail(value, size, weight, width)
        } else {
            value.to_string()
        };
        self.text.draw(
            self.canvas,
            &value,
            x,
            y,
            size,
            weight,
            (ink.r, ink.g, ink.b, 255),
            Some(width),
            align,
            Some((x as i32, y as i32, (x + width) as i32, (y + height) as i32)),
        );
    }

    fn button(&mut self, bounds: Rect, label: &str, bg: Rgb, fg: Rgb, border: Rgb, shadow: Rgb) {
        Rect(bounds.0 + 2.0, bounds.1 + 2.0, bounds.2, bounds.3).fill(self.canvas, shadow);
        bounds.fill(self.canvas, bg);
        bounds.outline(self.canvas, border);
        self.label_center(
            Rect(bounds.0 + 8.0, bounds.1 + 7.0, bounds.2 - 16.0, 18.0),
            label,
            13.0,
            Weight::BOLD,
            fg,
        );
    }
}

fn brackets(pixmap: &mut PixmapMut<'_>, rect: Rect, rgb: Rgb) {
    let Rect(x, y, width, height) = rect;
    let len = 16.0;
    let thickness = 2.0;
    for (left, top) in [
        (x, y),
        (x + width - len, y),
        (x, y + height - thickness),
        (x + width - len, y + height - thickness),
    ] {
        Rect(left, top, len, thickness).fill(pixmap, rgb);
    }
    for (left, top) in [
        (x, y),
        (x + width - thickness, y),
        (x, y + height - len),
        (x + width - thickness, y + height - len),
    ] {
        Rect(left, top, thickness, len).fill(pixmap, rgb);
    }
}

pub fn draw(canvas: &mut PixmapMut<'_>, text: &mut TextEngine, state: &Gallery) {
    let c = &state.chrome;
    canvas.fill(color(c.base));

    // Marco exterior y banda superior de acento.
    Rect(0.5, 0.5, WIDTH as f32 - 1.0, HEIGHT as f32 - 1.0).outline(canvas, c.rule);
    Rect(0.0, 0.0, WIDTH as f32, 3.0).fill(canvas, c.accent);
    for index in 0..22 {
        Rect(16.0 + index as f32 * 40.0, 521.0, 24.0, 2.0).fill(canvas, c.accent);
    }

    // Cabecera.
    Rect(0.0, 3.0, WIDTH as f32, 61.0).fill(canvas, c.panel);
    Rect(0.0, 64.0, WIDTH as f32, 1.0).fill(canvas, c.accent);
    Rect(16.0, 16.0, 4.0, 32.0).fill(canvas, c.accent);

    let mut screen = Screen { canvas, text };
    screen.label(
        Rect(28.0, 12.0, 300.0, 32.0),
        "ASPIRE",
        25.0,
        Weight::BOLD,
        c.text,
    );
    screen.label(
        Rect(30.0, 41.0, 300.0, 14.0),
        "THEME DECK  /  BASE24",
        10.0,
        Weight::BOLD,
        c.accent,
    );
    screen.label_center(
        Rect(600.0, 17.0, 170.0, 15.0),
        &format!("{:02} TEMAS", state.entries.len()),
        11.0,
        Weight::BOLD,
        c.muted,
    );
    for index in 0..8 {
        Rect(792.0 + index as f32 * 8.0, 19.0, 5.0, 13.0)
            .fill(screen.canvas, if index < 3 { c.accent } else { c.rule });
    }
    screen.label_center(
        Rect(600.0, 36.0, 170.0, 14.0),
        "RETRO / MINIMAL",
        10.0,
        Weight::NORMAL,
        c.muted,
    );

    // Catálogo.
    Rect(16.0, 76.0, 240.0, 400.0).fill(screen.canvas, c.panel);
    Rect(16.0, 76.0, 240.0, 400.0).outline(screen.canvas, c.rule);
    Rect(16.0, 76.0, 240.0, 28.0).fill(screen.canvas, c.panel_hi);
    screen.label(
        Rect(26.0, 82.0, 150.0, 16.0),
        "CATÁLOGO",
        11.0,
        Weight::BOLD,
        c.text,
    );
    screen.label_center(
        Rect(206.0, 82.0, 40.0, 16.0),
        &format!("{:02}", state.entries.len()),
        11.0,
        Weight::BOLD,
        c.accent,
    );

    for (row, entry) in state
        .entries
        .iter()
        .skip(state.first_row)
        .take(VISIBLE_ROWS)
        .enumerate()
    {
        let index = state.first_row + row;
        let rect = row_rect(row);
        let selected = index == state.selected;
        let is_active = Some(entry.package.id.as_str()) == state.active.as_deref();
        if selected {
            rect.fill(screen.canvas, c.accent);
            Rect(rect.0, rect.1, 3.0, rect.3).fill(screen.canvas, c.on_accent);
        } else if row % 2 == 0 {
            rect.fill(screen.canvas, c.panel_hi);
        }
        let ink = if selected { c.on_accent } else { c.text };
        let soft = if selected { c.on_accent } else { c.muted };
        screen.label(
            Rect(rect.0 + 8.0, rect.1 + 9.0, 26.0, 16.0),
            &format!("{:02}", index + 1),
            10.0,
            Weight::BOLD,
            soft,
        );
        screen.label(
            Rect(rect.0 + 38.0, rect.1 + 7.0, rect.2 - 78.0, 20.0),
            &entry.package.manifest.name,
            13.0,
            Weight::BOLD,
            ink,
        );
        if is_active {
            Rect(rect.0 + rect.2 - 16.0, rect.1 + 14.0, 6.0, 6.0)
                .fill(screen.canvas, if selected { c.on_accent } else { c.accent });
        }
    }
    screen.label(
        Rect(26.0, 444.0, 224.0, 18.0),
        "↑ ↓ ELEGIR     ESC SALIR",
        10.0,
        Weight::NORMAL,
        c.muted,
    );

    // Detalle del tema.
    let entry = state.entries.get(state.selected);
    let title = entry.map_or("Sin temas instalados", |entry| {
        entry.package.manifest.name.as_str()
    });
    let active =
        entry.is_some_and(|entry| Some(entry.package.id.as_str()) == state.active.as_deref());
    Rect(264.0, 80.0, 3.0, 26.0).fill(screen.canvas, c.accent);
    screen.label(
        Rect(276.0, 76.0, if active { 496.0 } else { 580.0 }, 34.0),
        title,
        25.0,
        Weight::BOLD,
        c.text,
    );
    if active {
        let badge = Rect(780.0, 80.0, 84.0, 24.0);
        badge.fill(screen.canvas, c.accent_soft);
        badge.outline(screen.canvas, c.accent);
        screen.label_center(
            Rect(badge.0, badge.1 + 5.0, badge.2, 14.0),
            "ACTIVO",
            11.0,
            Weight::BOLD,
            c.accent,
        );
    }
    let filename = state
        .wallpaper
        .as_deref()
        .and_then(Path::file_name)
        .map_or_else(
            || "Conserva el fondo actual".into(),
            |name| name.to_string_lossy(),
        );
    let system = entry
        .map(|entry| entry.package.manifest.system.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("base24");
    screen.label(
        Rect(276.0, 116.0, 588.0, 18.0),
        &format!("{}  /  {filename}", system.to_uppercase()),
        11.0,
        Weight::NORMAL,
        c.muted,
    );

    // Vista previa con esquinas retro.
    PREVIEW.fill(screen.canvas, c.panel);
    if let Some(image) = &state.preview {
        let Rect(x, y, width, height) = PREVIEW;
        let scale =
            ((width - 2.0) / image.width() as f32).min((height - 2.0) / image.height() as f32);
        let left = x + (width - image.width() as f32 * scale) / 2.0;
        let top = y + (height - image.height() as f32 * scale) / 2.0;
        let paint = PixmapPaint {
            quality: tiny_skia::FilterQuality::Bilinear,
            ..Default::default()
        };
        screen.canvas.draw_pixmap(
            0,
            0,
            image.as_ref(),
            &paint,
            Transform::from_scale(scale, scale).post_translate(left, top),
            None,
        );
    } else {
        let placeholder = if state.preview_pending {
            "CARGANDO IMAGEN…"
        } else {
            "SIN VISTA PREVIA"
        };
        screen.label_center(
            Rect(PREVIEW.0, PREVIEW.1 + 120.0, PREVIEW.2, 24.0),
            placeholder,
            15.0,
            Weight::BOLD,
            if state.preview_pending {
                c.accent
            } else {
                c.muted
            },
        );
    }
    PREVIEW.outline(screen.canvas, c.rule);
    brackets(screen.canvas, PREVIEW, c.accent);

    // Paleta: 8 roles + 16 ANSI = 24 muestras en dos filas.
    screen.label(
        Rect(272.0, 414.0, 160.0, 16.0),
        "PALETA",
        11.0,
        Weight::BOLD,
        c.accent,
    );
    screen.label_center(
        Rect(780.0, 414.0, 84.0, 16.0),
        "24 ROLES",
        10.0,
        Weight::NORMAL,
        c.muted,
    );
    let samples: Vec<Rgb> = state
        .palette
        .as_ref()
        .map(|palette| {
            let mut samples = vec![
                palette.background,
                palette.background_alt,
                palette.foreground,
                palette.selected,
                palette.selectedtext,
                palette.active,
                palette.urgent,
                palette.focus,
            ];
            samples.extend(palette.ansi.iter().flatten().copied());
            samples
        })
        .unwrap_or_default();
    for slot in 0..24 {
        let column = slot % 12;
        let row = slot / 12;
        let swatch = Rect(
            272.0 + column as f32 * 49.5,
            434.0 + row as f32 * 22.0,
            47.5,
            19.0,
        );
        match samples.get(slot) {
            Some(sample) => {
                swatch.fill(screen.canvas, *sample);
                swatch.outline(screen.canvas, c.base);
            }
            None => {
                swatch.fill(screen.canvas, c.panel_hi);
                swatch.outline(screen.canvas, c.rule);
            }
        }
    }

    // Estado y acciones.
    let message = if state.status.is_empty() {
        "N · OTRO FONDO      ENTER · APLICAR"
    } else {
        &state.status
    };
    let ink = if state.status.is_empty() || state.busy {
        c.muted
    } else {
        c.urgent
    };
    screen.label(
        Rect(24.0, 489.0, 520.0, 18.0),
        message,
        11.0,
        Weight::NORMAL,
        ink,
    );
    let can_next = !state.busy && entry.is_some_and(|entry| entry.wallpapers.len() > 1);
    screen.button(
        NEXT,
        "N  OTRO FONDO",
        c.panel,
        if can_next { c.text } else { c.rule },
        c.rule,
        c.shadow,
    );
    let can_apply = !state.busy && state.palette.is_some();
    let (bg, fg) = if can_apply {
        (c.accent, c.on_accent)
    } else {
        (c.panel, c.rule)
    };
    screen.button(APPLY, "APLICAR TEMA", bg, fg, c.rule, c.shadow);
}

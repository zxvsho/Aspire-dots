//! Colores, medidas y fuentes del menú.
//!
//! Los colores se leen de `~/.config/theme-engine/colors.rasi` (vía el enlace
//! simbólico `current`) con fallbacks en duradero. La superficie es fija de
//! 320 px de ancho y alto dinámico según el contenido.

use tiny_skia::Color;

/// Color RGBA de 8 bits por canal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self(r, g, b, a)
    }

    pub fn color(self) -> Color {
        Color::from_rgba8(self.0, self.1, self.2, self.3)
    }

    fn mix(self, other: Self, t: u8) -> Self {
        let t = t as u16;
        let inv = 255u16 - t;
        let blend = |a: u8, b: u8| -> u8 { (((a as u16) * inv + (b as u16) * t) / 255) as u8 };
        Self(
            blend(self.0, other.0),
            blend(self.1, other.1),
            blend(self.2, other.2),
            blend(self.3, other.3),
        )
    }

    /// Color ligeramente más oscuro para el extremo inferior del degradado.
    pub fn darken_for_gradient(self) -> Self {
        self.mix(Self::new(0, 0, 0, self.3), 48)
    }
}

// ---------------------------------------------------------------------------
// Superficie
// ---------------------------------------------------------------------------

/// Ancho fijo del menú (px lógicos).
pub const SURFACE_W: u32 = 320;

/// Altura máxima permitida por seguridad; el alto real es dinámico.
pub const SURFACE_H_MAX: u32 = 720;

pub const PAD: f32 = 14.0;

pub const HEADER_H: f32 = 50.0;

pub const ROW_H: f32 = 46.0;
pub const ROW_PAD_Y: f32 = 10.0; // padding arriba/abajo de la lista
pub const LIST_BOTTOM_PAD: f32 = 16.0;

pub const PANEL_RADIUS: f32 = 0.0;

// ---------------------------------------------------------------------------
// Paleta (colores del tema real, con fallbacks)
// ---------------------------------------------------------------------------

/// Colores leídos de `colors.rasi`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeColors {
    pub background: Rgba,
    pub background_alt: Rgba,
    pub foreground: Rgba,
    pub selected: Rgba,
    pub selectedtext: Rgba,
    pub active: Rgba,
    pub urgent: Rgba,
}

impl ThemeColors {
    /// Paleta clara por defecto (la usada si falta `colors.rasi`).
    const DEFAULT: Self = Self {
        background: Rgba(0x33, 0x3c, 0x43, 0xFF),
        background_alt: Rgba(0x3a, 0x46, 0x4c, 0xFF),
        foreground: Rgba(0xd3, 0xc6, 0xaa, 0xFF),
        selected: Rgba(0x9d, 0xa9, 0xa0, 0xFF),
        selectedtext: Rgba(0x00, 0x00, 0x00, 0xFF),
        active: Rgba(0xd3, 0xc6, 0xaa, 0xFF),
        urgent: Rgba(0xe6, 0x7e, 0x80, 0xFF),
    };
}

impl Default for ThemeColors {
    fn default() -> Self {
        Self::DEFAULT
    }
}

static COLORS: std::sync::Mutex<ThemeColors> =
    std::sync::Mutex::new(ThemeColors::DEFAULT);

/// Colores actuales del tema (copia). Baratos de obtener.
pub fn theme_colors() -> ThemeColors {
    COLORS.lock().map(|c| *c).unwrap_or(ThemeColors::DEFAULT)
}

/// Relee los colores de `colors.rasi` (vía `current`) y los actualiza si
/// cambiaron. Devuelve `true` si hubo cambio. Pensada para llamarse una vez
/// al arranque y luego desde el vigilante inotify de la paleta.
pub fn reload_theme_colors() -> bool {
    let mut next = ThemeColors::DEFAULT;
    if let Some(home) = std::env::var_os("HOME") {
        let theme_dir = std::path::Path::new(&home).join(".config/theme-engine");
        let candidates = [
            theme_dir.join("current/colors.rasi"),
            theme_dir.join("colors.rasi"),
        ];
        if let Some(text) = candidates
            .iter()
            .find_map(|p| std::fs::read_to_string(p).ok())
        {
            next.background = parse_color(&text, "background").unwrap_or(next.background);
            next.background_alt =
                parse_color(&text, "background-alt").unwrap_or(next.background_alt);
            next.foreground = parse_color(&text, "foreground").unwrap_or(next.foreground);
            next.selected = parse_color(&text, "selected").unwrap_or(next.selected);
            next.selectedtext =
                parse_color(&text, "selectedtext").unwrap_or(next.selectedtext);
            next.active = parse_color(&text, "active").unwrap_or(next.active);
            next.urgent = parse_color(&text, "urgent").unwrap_or(next.urgent);
        }
    }

    let mut guard = match COLORS.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if *guard == next {
        return false;
    }
    *guard = next;
    true
}

/// Parsea un valor hex `#RRGGBB` o `#RRGGBBAA` de una clave en el rasi.
fn parse_color(text: &str, key: &str) -> Option<Rgba> {
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix(key) else { continue };
        let rest = rest.trim_start().strip_prefix(':')?;
        let value = rest.trim().trim_end_matches(';').trim();
        let hex = value.strip_prefix('#')?;
        let bytes: Option<Vec<u8>> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok())
            .collect();
        let bytes = bytes?;
        if bytes.len() == 3 {
            return Some(Rgba::new(bytes[0], bytes[1], bytes[2], 0xFF));
        } else if bytes.len() == 4 {
            return Some(Rgba::new(bytes[0], bytes[1], bytes[2], bytes[3]));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Tipografía
// ---------------------------------------------------------------------------

/// Familia de fuente del menú real.
pub const FONT_FAMILY: &str = "JetBrainsMono Nerd Font";

/// Rutas candidatas de la fuente Nerd Font (la primera que exista gana).
/// Se cargan todas las necesarias para regular/bold.
pub const FONT_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf",
    "/usr/share/fonts/TTF/JetBrainsMonoNerdFontMono-Regular.ttf",
    "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Bold.ttf",
    "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Medium.ttf",
    "/usr/share/fonts/TTF/JetBrainsMonoNerdFontMono-Bold.ttf",
    "/usr/share/fonts/TTF/JetBrainsMonoNerdFontMono-Medium.ttf",
];

pub const FONT_ENTRY: f32 = 17.0;
pub const FONT_ICON: f32 = 16.0;
pub const FONT_LABEL: f32 = 16.0;
pub const FONT_PATH: f32 = 11.0;

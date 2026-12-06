//! Colores, medidas y fuente de aspire-clip.
//!
//! Los colores salen de `~/.config/theme-engine/current/colors.rasi` vía
//! `aspire-core` (el mismo lector que usa todo el ecosistema). El vigilante
//! inotify (`aspire-graph::theme_watch`) los recarga en vivo al aplicar el
//! esquema Tinty desde Aspire BG.

use aspire_graph::Rgba;

// ---------------------------------------------------------------------------
// Superficie (fija)
// ---------------------------------------------------------------------------

/// Ancho fijo de la ventana (px).
pub const WIN_W: u32 = 880;
/// Alto fijo de la ventana (px).
pub const WIN_H: u32 = 520;
/// Ancho del panel izquierdo (buscador + lista).
pub const LEFT_W: i32 = 438;
/// Separador vertical de 1 px entre paneles.
pub const SEP_X: i32 = 438;
/// X del panel derecho (vista previa).
pub const RIGHT_X: i32 = 439;

/// Alto del buscador (incluye su línea inferior de 1 px).
pub const SEARCH_H: f32 = 50.0;
/// Padding superior de la lista tras el buscador.
pub const LIST_PAD_TOP: f32 = 10.0;
/// Padding inferior de la lista.
pub const LIST_PAD_BOTTOM: f32 = 16.0;
/// Alto de cada fila de la lista.
pub const ROW_H: f32 = 40.0;
/// X/ancho de las filas dentro del panel izquierdo.
pub const ROW_X: f32 = 14.0;
pub const ROW_W: f32 = 410.0;

/// Primer píxel utilizable de la lista (bajo el buscador).
pub const LIST_TOP: f32 = SEARCH_H + 1.0 + LIST_PAD_TOP;
/// Último píxel utilizable de la lista (sobre el padding inferior).
pub const LIST_BOTTOM: f32 = WIN_H as f32 - 1.0 - LIST_PAD_BOTTOM;

/// Vista previa: caja del texto (margen de 20 px, monoespaciada).
pub const PREVIEW_TEXT_X: f32 = RIGHT_X as f32 + 20.0;
pub const PREVIEW_TEXT_W: f32 = WIN_W as f32 - PREVIEW_TEXT_X - 20.0;
/// Caja máxima para decodificar imágenes (cae por debajo del panel).
pub const PREVIEW_MAX_W: u32 = 437;
pub const PREVIEW_MAX_H: u32 = 516;

/// Recorte del panel de vista previa (no debe sangrar al resto).
pub const PREVIEW_CLIP: (i32, i32, i32, i32) = (RIGHT_X, 1, WIN_W as i32, WIN_H as i32 - 1);
/// Recorte del buscador (alto del área de búsqueda).
pub const SEARCH_CLIP: (i32, i32, i32, i32) = (0, 1, LEFT_W, SEARCH_H as i32);
/// Recorte del panel de lista.
pub const LIST_CLIP: (i32, i32, i32, i32) = (0, SEARCH_H as i32 + 1, LEFT_W, WIN_H as i32 - 1);

// ---------------------------------------------------------------------------
// Tipografía
// ---------------------------------------------------------------------------

pub const FONT_ENTRY: f32 = 17.0;
pub const FONT_ROW: f32 = 15.0;
pub const FONT_PREVIEW: f32 = 15.0;
pub const FONT_HINT: f32 = 13.0;

// ---------------------------------------------------------------------------
// Paleta (colores del tema real, con fallbacks del ecosistema)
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
    /// Paleta de reserva (la del ecosistema Aspire si falta `colors.rasi`).
    const DEFAULT: Self = Self {
        background: Rgba(0x33, 0x3c, 0x43, 0xFF),
        background_alt: Rgba(0x3a, 0x46, 0x4c, 0xFF),
        foreground: Rgba(0xd3, 0xc6, 0xaa, 0xFF),
        selected: Rgba(0x9d, 0xa9, 0xa0, 0xFF),
        selectedtext: Rgba(0x00, 0x00, 0x00, 0xFF),
        active: Rgba(0xd3, 0xc6, 0xaa, 0xFF),
        urgent: Rgba(0xe6, 0x7e, 0x80, 0xFF),
    };

    fn from_core(c: &aspire_core::colors::ThemeColors) -> Self {
        let pick = |field: &Option<aspire_core::colors::RgbColor>, fallback: Rgba| {
            field.map(|rgb| Rgba(rgb.r, rgb.g, rgb.b, 0xFF)).unwrap_or(fallback)
        };
        Self {
            background: pick(&c.background, Self::DEFAULT.background),
            background_alt: pick(&c.background_alt, Self::DEFAULT.background_alt),
            foreground: pick(&c.foreground, Self::DEFAULT.foreground),
            selected: pick(&c.selected, Self::DEFAULT.selected),
            selectedtext: pick(&c.selectedtext, Self::DEFAULT.selectedtext),
            active: pick(&c.active, Self::DEFAULT.active),
            urgent: pick(&c.urgent, Self::DEFAULT.urgent),
        }
    }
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

/// Relee la paleta de `colors.rasi` y la actualiza si cambió.
/// Devuelve `true` si hubo cambios (para forzar repintado).
pub fn reload_theme_colors() -> bool {
    let next = ThemeColors::from_core(&aspire_core::colors::load_theme_colors());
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


//! Carga de fuentes y dibujo de texto con `cosmic-text`.
//!
//! Carga la fuente global si está configurada y usa JetBrainsMono Nerd Font
//! como alternativa para conservar los iconos del menú.

use cosmic_text::{
    Align, Attrs, Buffer, Color as CosmicColor, Family, FontSystem, Metrics, Shaping, SwashCache,
    Weight, Wrap,
};
use tiny_skia::PixmapMut;

use crate::theme;

/// Motor de texto persistente: `FontSystem` y caché de glifos se reutilizan.
pub struct TextEngine {
    font_system: FontSystem,
    cache: SwashCache,
}

impl TextEngine {
    pub fn new() -> Self {
        let mut db = fontdb::Database::new();
        if let Some(family) = aspire_graph::text::TextEngine::load_global_font(&mut db) {
            db.set_sans_serif_family(family);
            return Self {
                font_system: FontSystem::new_with_locale_and_db("es-ES".to_string(), db),
                cache: SwashCache::new(),
            };
        }
        let mut loaded = 0usize;

        for path in theme::FONT_CANDIDATES {
            if !std::path::Path::new(path).exists() {
                continue;
            }
            if db.load_font_file(path).is_ok() {
                loaded += 1;
            }
        }

        if loaded == 0 {
            eprintln!(
                "aspire-menu: no se encontró JetBrainsMono Nerd Font; \
                 se usará el escaneo de fuentes del sistema (arranque más lento)."
            );
            return Self {
                font_system: FontSystem::new(),
                cache: SwashCache::new(),
            };
        }

        // Preferir la familia "JetBrainsMono Nerd Font" (regular).
        let family = db
            .faces()
            .find_map(|face| {
                face.families
                    .iter()
                    .find_map(|(name, _)| (name == theme::FONT_FAMILY).then(|| name.clone()))
            })
            .unwrap_or_else(|| {
                db.faces()
                    .next()
                    .and_then(|face| face.families.first().map(|(name, _)| name.clone()))
                    .unwrap_or_else(|| theme::FONT_FAMILY.to_string())
            });

        db.set_sans_serif_family(family.clone());
        db.set_monospace_family(family);

        Self {
            font_system: FontSystem::new_with_locale_and_db("es-ES".to_string(), db),
            cache: SwashCache::new(),
        }
    }

    fn attrs(weight: Weight) -> Attrs<'static> {
        Attrs::new().family(Family::SansSerif).weight(weight)
    }

    /// Dibuja una línea de texto. `y` es el borde superior de la caja de línea.
    /// No parte el texto en varias líneas: el ancho disponible se gestiona
    /// recortando antes con `fit_head`/`fit_tail`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        pixmap: &mut PixmapMut<'_>,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        weight: Weight,
        color: (u8, u8, u8, u8),
        max_width: Option<f32>,
        align: Align,
    ) {
        if text.is_empty() {
            return;
        }

        let metrics = Metrics::new(size, size * 1.3);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_wrap(Wrap::None);
        buffer.set_size(max_width, None);

        let attrs = Self::attrs(weight);
        buffer.set_text(text, &attrs, Shaping::Basic, Some(align));

        let color = CosmicColor::rgba(color.0, color.1, color.2, color.3);
        let ox = x.round() as i32;
        let oy = y.round() as i32;

        buffer.draw(
            &mut self.font_system,
            &mut self.cache,
            color,
            |gx, gy, gw, gh, glyph_color| {
                crate::renderer::blend_rect(pixmap, ox + gx, oy + gy, gw, gh, glyph_color);
            },
        );
    }

    /// Ancho de una línea de texto en píxeles.
    pub fn width(&mut self, text: &str, size: f32, weight: Weight) -> f32 {
        if text.is_empty() {
            return 0.0;
        }

        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(size, size * 1.3));
        buffer.set_size(None, None);
        let attrs = Self::attrs(weight);
        buffer.set_text(text, &attrs, Shaping::Basic, None);
        buffer.shape_until_scroll(&mut self.font_system, false);

        buffer.layout_runs().next().map_or(0.0, |run| run.line_w)
    }

    /// Recorta el final del texto para que quepa, mostrando el inicio.
    pub fn fit_head(&mut self, text: &str, size: f32, weight: Weight, max_width: f32) -> String {
        if max_width <= 0.0 {
            return String::new();
        }
        if self.width(text, size, weight) <= max_width {
            return text.to_string();
        }

        let chars: Vec<char> = text.chars().collect();
        for end in (1..chars.len()).rev() {
            let mut candidate: String = chars[..end].iter().collect();
            candidate.push('…');
            if self.width(&candidate, size, weight) <= max_width {
                return candidate;
            }
        }
        "…".to_string()
    }

    /// Recorta el inicio del texto para que quepa, mostrando el final.
    pub fn fit_tail(&mut self, text: &str, size: f32, weight: Weight, max_width: f32) -> String {
        if max_width <= 0.0 {
            return String::new();
        }
        if self.width(text, size, weight) <= max_width {
            return text.to_string();
        }

        let chars: Vec<char> = text.chars().collect();
        for start in 0..chars.len() {
            let mut candidate = String::with_capacity(chars.len() - start + 3);
            candidate.push('…');
            candidate.extend(chars[start..].iter().copied());
            if self.width(&candidate, size, weight) <= max_width {
                return candidate;
            }
        }
        "…".to_string()
    }
}

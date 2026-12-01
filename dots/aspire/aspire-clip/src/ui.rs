//! Estado e interfaz de aspire-clip.
//!
//! Ventana fija 880×520: buscador arriba a la izquierda, lista de entradas
//! debajo y vista previa (texto o imagen) a la derecha. Sin animaciones:
//! solo se repinta cuando el estado cambia.

use tiny_skia::{Paint, PixmapMut, Transform};
use image;

use aspire_graph::text::TextEngine;
use aspire_graph::Rgba;
use cosmic_text::Weight;

use crate::clipboard::{self, Decoded, History, Item, PreviewCache};
use crate::theme::{self, ThemeColors};

/// Rectángulo de interacción de una fila en pantalla.
const LIST_VIEW_H: f32 = theme::LIST_BOTTOM - theme::LIST_TOP; // 442.0
const PREVIEW_TEXT_TOP: f32 = 17.0;
const PREVIEW_VIEW_H: f32 = theme::WIN_H as f32 - PREVIEW_TEXT_TOP - 8.0;

/// Resultado de un clic sobre la lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// Clic sobre una fila (índice dentro de `shown`).
    Row(usize),
    /// Fuera de cualquier fila.
    None,
}

/// Resultado de un clic dentro de la lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickRow {
    /// El punto no corresponde a ninguna fila.
    Miss,
    /// Se seleccionó otra fila (hay que repintar).
    Selected,
    /// La fila clicada ya era la seleccionada (activar/copiar).
    Activate,
}

pub struct AppState {
    /// Historial tal y como lo lee el backend (para diagnósticos).
    pub history: History,
    all: Vec<Item>,
    shown: Vec<Item>,
    pub query: String,
    pub current: usize,
    /// Desplazamiento vertical de la lista, en píxeles.
    pub list_scroll: f32,
    /// Desplazamiento vertical de la vista previa de texto, en píxeles.
    pub preview_scroll: f32,
    /// Zoom de la vista previa de imagen (1.0 = ajustar al panel).
    pub image_zoom: f32,
    /// Imagen original decodificada para zoom con calidad.
    pub image_original: Option<(u64, image::DynamicImage)>,
    /// Pixmap escalado al zoom actual (caché).
    pub image_zoomed: Option<(u64, i32, tiny_skia::Pixmap)>,
    cache: PreviewCache,
}

impl AppState {
    pub fn new(history: History) -> Self {
        let all = match &history {
            History::Ok(items) => items.clone(),
            History::Missing | History::Failed(_) => Vec::new(),
        };
        let shown = all.clone();
        Self {
            history,
            all,
            shown,
            query: String::new(),
            current: 0,
            list_scroll: 0.0,
            preview_scroll: 0.0,
            image_zoom: 1.0,
            image_original: None,
            image_zoomed: None,
            cache: PreviewCache::default(),
        }
    }

    pub fn current_item(&self) -> Option<&Item> {
        self.shown.get(self.current)
    }

    /// Item clonado listo para copiar (el caller ejecuta el backend).
    pub fn copy_target(&self) -> Option<Item> {
        self.current_item().cloned()
    }

    fn refresh_shown(&mut self) {
        let q = self.query.trim().to_lowercase();
        self.shown = if q.is_empty() {
            self.all.clone()
        } else {
            self.all
                .iter()
                .filter(|it| it.summary.to_lowercase().contains(&q))
                .cloned()
                .collect()
        };
        self.current = 0;
        self.list_scroll = 0.0;
        self.preview_scroll = 0.0;
        self.image_zoom = 1.0;
        self.image_original = None;
        self.image_zoomed = None;
    }

    pub fn push_char(&mut self, ch: char) {
        self.query.push(ch);
        self.refresh_shown();
    }

    pub fn backspace(&mut self) {
        self.query.pop();
        self.refresh_shown();
    }

    /// Borra la palabra anterior (Ctrl+Backspace).
    pub fn delete_word(&mut self) {
        while self.query.ends_with(char::is_whitespace) {
            self.query.pop();
        }
        while let Some(ch) = self.query.chars().last() {
            if ch.is_whitespace() {
                break;
            }
            self.query.pop();
        }
        self.refresh_shown();
    }

    /// Limpia la búsqueda (Ctrl+h).
    pub fn clear_query(&mut self) {
        if !self.query.is_empty() {
            self.query.clear();
            self.refresh_shown();
        }
    }

    /// Mueve la selección con wrap-around. Devuelve true si cambió.
    pub fn move_selection(&mut self, delta: isize) -> bool {
        let n = self.shown.len() as isize;
        if n == 0 {
            return false;
        }
        let next = (self.current as isize + delta).rem_euclid(n) as usize;
        self.current = next;
        self.preview_scroll = 0.0;
        self.image_zoom = 1.0;
        self.image_original = None;
        self.image_zoomed = None;
        self.ensure_visible();
        true
    }

    /// Clic en una fila: selecciona; si ya era la actual, pide activación.
    pub fn click_row(&mut self, index: usize) -> ClickRow {
        if index >= self.shown.len() {
            return ClickRow::Miss;
        }
        if index == self.current {
            return ClickRow::Activate;
        }
        self.current = index;
        self.preview_scroll = 0.0;
        self.image_zoom = 1.0;
        self.image_original = None;
        self.image_zoomed = None;
        ClickRow::Selected
    }

    /// Ajuste de scroll para que la fila actual quede visible.
    fn ensure_visible(&mut self) {
        let top = self.current as f32 * theme::ROW_H;
        let bottom = top + theme::ROW_H;
        if top < self.list_scroll {
            self.list_scroll = top;
        } else if bottom > self.list_scroll + LIST_VIEW_H {
            self.list_scroll = bottom - LIST_VIEW_H;
        }
    }

    pub fn max_list_scroll(&self) -> f32 {
        (self.shown.len() as f32 * theme::ROW_H - LIST_VIEW_H).max(0.0)
    }

    /// Desplaza la lista con la rueda. Devuelve true si hubo cambio.
    pub fn scroll_list(&mut self, delta: f32) -> bool {
        let max = self.max_list_scroll();
        let next = (self.list_scroll + delta).clamp(0.0, max);
        let changed = (next - self.list_scroll).abs() > f32::EPSILON;
        self.list_scroll = next;
        changed
    }

    /// Desplaza la vista previa (el tope superior se calcula al pintar).
    pub fn scroll_preview(&mut self, delta: f32) -> bool {
        let next = (self.preview_scroll + delta).max(0.0);
        let changed = (next - self.preview_scroll).abs() > f32::EPSILON;
        self.preview_scroll = next;
        changed
    }

    /// Ajusta el zoom de la imagen seleccionada. Devuelve true si cambió.
    pub fn zoom_image(&mut self, factor: f32) -> bool {
        let next = (self.image_zoom * factor).clamp(1.0, 4.0);
        let changed = (next - self.image_zoom).abs() > f32::EPSILON;
        self.image_zoom = next;
        if changed {
            self.image_zoomed = None;
        }
        changed
    }

    /// Hit-test para el ratón: fila bajo el punto o fuera.
    pub fn hit_test(&self, x: f64, y: f64) -> Hit {
        if x < theme::ROW_X as f64 || x >= (theme::ROW_X + theme::ROW_W) as f64 {
            return Hit::None;
        }
        let top = theme::SEARCH_H as f64 + 1.0;
        if y < top || y >= theme::WIN_H as f64 - 1.0 {
            return Hit::None;
        }
        let row = ((y - theme::LIST_TOP as f64) + self.list_scroll as f64) / theme::ROW_H as f64;
        let index = row.floor();
        if index < 0.0 {
            return Hit::None;
        }
        let index = index as usize;
        if index < self.shown.len() {
            Hit::Row(index)
        } else {
            Hit::None
        }
    }
}

// ---------------------------------------------------------------------------
// Dibujo
// ---------------------------------------------------------------------------

fn fill_rect(pixmap: &mut PixmapMut<'_>, x: f32, y: f32, w: f32, h: f32, color: tiny_skia::Color) {
    let Some(rect) = tiny_skia::Rect::from_xywh(x, y, w, h) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color);
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

fn stroke_border(pixmap: &mut PixmapMut<'_>, color: tiny_skia::Color) {
    let w = theme::WIN_W as f32;
    let h = theme::WIN_H as f32;
    fill_rect(pixmap, 0.0, 0.0, w, 1.0, color);
    fill_rect(pixmap, 0.0, h - 1.0, w, 1.0, color);
    fill_rect(pixmap, 0.0, 0.0, 1.0, h, color);
    fill_rect(pixmap, w - 1.0, 0.0, 1.0, h, color);
}

/// Pinta un bloque de líneas dentro de la lista (vacío / diagnóstico).
#[allow(clippy::too_many_arguments)]
fn draw_lines(
    pixmap: &mut PixmapMut<'_>,
    text: &mut TextEngine,
    lines: &[(&str, Rgba)],
    y0: f32,
) {
    let mut y = y0;
    for (line, color) in lines {
        text.draw(
            pixmap,
            line,
            theme::ROW_X + 12.0,
            y,
            theme::FONT_HINT,
            Weight::NORMAL,
            (color.0, color.1, color.2, color.3),
            None,
            cosmic_text::Align::Left,
            Some(theme::LIST_CLIP),
        );
        y += 20.0;
    }
}

/// Pinta el frame completo. Muta `state.preview_scroll` para acotarlo.
pub fn draw(pixmap: &mut PixmapMut<'_>, text: &mut TextEngine, state: &mut AppState) {
    let colors: ThemeColors = theme::theme_colors();
    let bg = colors.background.color();
    let alt = colors.background_alt.color();
    let fg = colors.foreground;
    let fg_rgb = (fg.0, fg.1, fg.2, fg.3);
    let fg_muted = fg.with_alpha(0.65);
    let sel = colors.selected.color();
    let seltext_rgb = {
        let c = colors.selectedtext;
        (c.0, c.1, c.2, c.3)
    };

    fill_rect(pixmap, 0.0, 0.0, theme::WIN_W as f32, theme::WIN_H as f32, bg);
    stroke_border(pixmap, sel);

    // --- Buscador (izquierda arriba) ---
    let caret_x = 20.0 + text.width(&state.query, theme::FONT_ENTRY, Weight::NORMAL);
    if state.query.is_empty() {
        let ph = fg.with_alpha(0.9);
        text.draw(
            pixmap, "Search...", 20.0, 16.0, theme::FONT_ENTRY, Weight::NORMAL,
            (ph.0, ph.1, ph.2, ph.3), None, cosmic_text::Align::Left,
            Some(theme::SEARCH_CLIP),
        );
    } else {
        text.draw(
            pixmap, &state.query, 20.0, 16.0, theme::FONT_ENTRY, Weight::NORMAL,
            fg_rgb, None, cosmic_text::Align::Left, Some(theme::SEARCH_CLIP),
        );
    }
    // Cursor del buscador.
    fill_rect(pixmap, caret_x + 1.0, 15.0, 2.0, 19.0, tiny_skia::Color::from_rgba8(fg.0, fg.1, fg.2, fg.3));
    // Línea inferior del buscador.
    fill_rect(pixmap, 0.0, theme::SEARCH_H, theme::LEFT_W as f32, 1.0, alt);

    // --- Separador entre paneles ---
    fill_rect(pixmap, theme::SEP_X as f32, 0.0, 1.0, theme::WIN_H as f32, alt);

    // --- Lista o diagnósticos ---
    if state.shown.is_empty() {
        let urgent = Rgba(colors.urgent.0, colors.urgent.1, colors.urgent.2, colors.urgent.3);
        let lines: Vec<(String, Rgba)> = match &state.history {
            History::Missing => vec![
                ("cliphist no está instalado".to_string(), urgent),
                (String::new(), fg_muted),
                ("El historial lo mantiene wl-paste --watch.".to_string(), fg_muted),
                ("Lanza el vigilante en tu autostart:".to_string(), fg_muted),
                (String::new(), fg_muted),
                ("wl-paste --type text --watch cliphist store &".to_string(), fg_muted),
                ("wl-paste --type image --watch cliphist store &".to_string(), fg_muted),
            ],
            History::Failed(detail) => vec![
                ("cliphist no respondió correctamente".to_string(), urgent),
                (format!("{detail}"), fg_muted),
            ],
            History::Ok(_) if state.query.is_empty() => vec![
                ("El historial está vacío".to_string(), fg_muted),
                (String::new(), fg_muted),
                ("Copia algo y vuelve a abrir el portapapeles.".to_string(), fg_muted),
            ],
            History::Ok(_) => vec![
                (format!("Sin resultados para «{}»", state.query), fg_muted),
            ],
        };
        let refs: Vec<(&str, Rgba)> = lines.iter().map(|(s, c)| (s.as_str(), *c)).collect();
        draw_lines(pixmap, text, &refs, theme::LIST_TOP + 8.0);
    } else {
        for (i, item) in state.shown.iter().enumerate() {
            let y = theme::LIST_TOP - state.list_scroll + i as f32 * theme::ROW_H;
            if y + theme::ROW_H < theme::SEARCH_H + 1.0 || y > theme::WIN_H as f32 {
                continue; // Fuera de la vista: no pintar.
            }
            let selected = i == state.current;
            if selected {
                fill_rect(
                    pixmap, theme::ROW_X, y, theme::ROW_W, theme::ROW_H,
                    colors.selected.color(),
                );
            }
            let row_rgb = if selected { seltext_rgb } else { fg_rgb };
            text.draw(
                pixmap, &item.summary,
                theme::ROW_X + 12.0,
                y + (theme::ROW_H - theme::FONT_ROW * 1.3) / 2.0,
                theme::FONT_ROW, Weight::NORMAL,
                row_rgb,
                Some(theme::ROW_W - 24.0),
                cosmic_text::Align::Left,
                Some(theme::LIST_CLIP),
            );
        }
        // Scrollbar fino cuando hay overflow.
        let max_scroll = state.max_list_scroll();
        if max_scroll > 0.0 {
            let total = state.shown.len() as f32 * theme::ROW_H;
            let thumb = (LIST_VIEW_H * LIST_VIEW_H / total).max(28.0);
            let y = theme::LIST_TOP + (state.list_scroll / max_scroll) * (LIST_VIEW_H - thumb);
            let bar = fg.with_alpha(0.4);
            fill_rect(pixmap, theme::LEFT_W as f32 - 5.0, y, 3.0, thumb, tiny_skia::Color::from_rgba8(bar.0, bar.1, bar.2, bar.3));
        }
    }

    // --- Vista previa (derecha) ---
    let selected_item = state.current_item().cloned();
    if let Some(item) = selected_item {
        match state.cache.get_or_insert_with(&item, |it| {
            clipboard::decode_preview(it, theme::PREVIEW_MAX_W, theme::PREVIEW_MAX_H)
        }) {
            Some(Decoded::Text(content)) => {
                let content_h = text.paragraph_height(content, theme::FONT_PREVIEW, theme::PREVIEW_TEXT_W);
                let max_scroll = (content_h - PREVIEW_VIEW_H).max(0.0);
                if state.preview_scroll > max_scroll {
                    state.preview_scroll = max_scroll;
                }
                text.draw_paragraph(
                    pixmap, content,
                    theme::PREVIEW_TEXT_X, PREVIEW_TEXT_TOP,
                    theme::FONT_PREVIEW, Weight::NORMAL, theme::PREVIEW_TEXT_W,
                    fg_rgb, state.preview_scroll, Some(theme::PREVIEW_CLIP),
                );
            }
            Some(Decoded::Image(pixmap_img)) => {
                let panel_w = (theme::WIN_W as i32 - 1 - theme::RIGHT_X) as u32;
                let panel_h = (theme::WIN_H as i32 - 2) as u32;
                let zoom = state.image_zoom;
                if (zoom - 1.0).abs() < f32::EPSILON {
                    let w = pixmap_img.width() as i32;
                    let h = pixmap_img.height() as i32;
                    let x = theme::RIGHT_X + (panel_w as i32 - w) / 2;
                    let y = 1 + (panel_h as i32 - h) / 2;
                    let mut paint = tiny_skia::PixmapPaint::default();
                    paint.opacity = 1.0;
                    pixmap.draw_pixmap(x, y, pixmap_img.as_ref(), &paint, Transform::identity(), None);
                } else {
                    // Cargar la imagen original si no está cacheada.
                    if state.image_original.as_ref().map(|(id, _)| *id) != Some(item.id) {
                        state.image_original =
                            clipboard::decode_original(&item).map(|img| (item.id, img));
                        state.image_zoomed = None;
                    }
                    let zoom_key = (state.image_zoom * 10.0) as i32;
                    // Escalar desde el original si no hay caché para este zoom.
                    if state
                        .image_zoomed
                        .as_ref()
                        .map(|(id, z, _)| *id != item.id || *z != zoom_key)
                        .unwrap_or(true)
                    {
                        if let Some((_, original)) = state.image_original.as_ref() {
                            let orig_w = original.width() as f32;
                            let orig_h = original.height() as f32;
                            let target_w = (panel_w as f32 * zoom).min(orig_w) as u32;
                            let target_h = (panel_h as f32 * zoom).min(orig_h) as u32;
                            let scaled = original.resize_exact(
                                target_w.max(1),
                                target_h.max(1),
                                image::imageops::FilterType::Lanczos3,
                            );
                            if let Some(pm) = crate::clipboard::into_pixmap_public(scaled) {
                                state.image_zoomed = Some((item.id, zoom_key, pm));
                            }
                        }
                    }
                    if let Some((_, _, zoomed)) = state.image_zoomed.as_ref() {
                        let w = zoomed.width() as i32;
                        let h = zoomed.height() as i32;
                        let x = theme::RIGHT_X + (panel_w as i32 - w) / 2;
                        let y = 1 + (panel_h as i32 - h) / 2;
                        let mut paint = tiny_skia::PixmapPaint::default();
                        paint.opacity = 1.0;
                        pixmap.draw_pixmap(x, y, zoomed.as_ref(), &paint, Transform::identity(), None);
                    }
                }
            }
            None => {
                let msg = fg.with_alpha(0.6);
                text.draw(
                    pixmap, "No se pudo decodificar la entrada.",
                    theme::PREVIEW_TEXT_X, PREVIEW_TEXT_TOP,
                    theme::FONT_PREVIEW, Weight::NORMAL,
                    (msg.0, msg.1, msg.2, msg.3), None, cosmic_text::Align::Left,
                    Some(theme::PREVIEW_CLIP),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::{History, Item};

    fn item(id: u64, summary: &str) -> Item {
        Item {
            id,
            summary: summary.to_string(),
            is_image: false,
            mime: "text/plain".to_string(),
        }
    }

    fn state_with(items: Vec<Item>) -> AppState {
        AppState::new(History::Ok(items))
    }

    #[test]
    fn filtro_subcadena_insensible_a_mayusculas() {
        let mut s = state_with(vec![
            item(1, "hola mundo"),
            item(2, "ADIOS"),
            item(3, "hola de nuevo"),
        ]);
        for ch in "HOLA".chars() {
            s.push_char(ch);
        }
        let shown = s.shown.clone();
        let ids: Vec<u64> = shown.iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![1, 3]);
        assert_eq!(s.current, 0);
    }

    #[test]
    fn navegacion_envuelve_extremos() {
        let mut s = state_with(vec![item(1, "a"), item(2, "b"), item(3, "c")]);
        s.move_selection(-1);
        assert_eq!(s.current, 2);
        s.move_selection(1);
        assert_eq!(s.current, 0);
        s.move_selection(2);
        assert_eq!(s.current, 2);
    }

    #[test]
    fn borrar_palabra_elimina_la_ultima_palabra() {
        let mut s = state_with(vec![]);
        for ch in "hola mundo  foo".chars() {
            s.push_char(ch);
        }
        s.delete_word();
        assert_eq!(s.query, "hola mundo  ");
        s.delete_word();
        assert_eq!(s.query, "hola ");
    }

    #[test]
    fn clear_query_restaura_toda_la_lista() {
        let mut s = state_with(vec![item(1, "abc"), item(2, "xyz")]);
        for ch in "abc".chars() {
            s.push_char(ch);
        }
        assert_eq!(s.shown.len(), 1);
        s.clear_query();
        assert_eq!(s.query, "");
        assert_eq!(s.shown.len(), 2);
    }

    #[test]
    fn hit_test_respeta_el_scroll() {
        // 30 filas ⇒ overflow (30*40 = 1200 > 442).
        let items: Vec<Item> = (0..30).map(|i| item(i, "fila")).collect();
        let mut s = state_with(items);
        // Sin scroll: la fila 0 vive en y ≈ LIST_TOP.
        assert_eq!(s.hit_test(30.0, theme::LIST_TOP as f64 + 5.0), Hit::Row(0));
        // Con scroll a 80 px (2 filas), la fila 0 ya no está visible:
        // el punto corresponde a la fila 2.
        s.list_scroll = 80.0;
        assert_eq!(s.hit_test(30.0, theme::LIST_TOP as f64 + 5.0), Hit::Row(2));
        // Clic fuera del panel izquierdo: nada.
        assert_eq!(s.hit_test(600.0, 100.0), Hit::None);
    }

    #[test]
    fn scroll_de_lista_se_acota() {
        let items: Vec<Item> = (0..30).map(|i| item(i, "fila")).collect();
        let mut s = state_with(items);
        s.scroll_list(10000.0);
        assert_eq!(s.list_scroll, s.max_list_scroll());
        s.scroll_list(-10000.0);
        assert_eq!(s.list_scroll, 0.0);
    }

    #[test]
    fn clic_en_fila_actual_pide_activacion() {
        let mut s = state_with(vec![item(1, "a"), item(2, "b")]);
        assert_eq!(s.click_row(1), ClickRow::Selected);
        assert_eq!(s.current, 1);
        assert_eq!(s.click_row(1), ClickRow::Activate);
    }
}

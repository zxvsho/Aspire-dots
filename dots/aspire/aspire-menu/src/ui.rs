//! Estado, distribución e interacción de la interfaz.
//!
//! Portado del `aspire-menu` GTK4 original (ya retirado del dotfile); el
//! comportamiento y el aspecto son los mismos.
//!
//! Layout (px lógicos, ancho fijo 320, alto dinámico):
//! - Cabecera (50 px): búsqueda / prompt.
//! - Lista: padding 10/14/16/14, filas de 46 px.
//!   Cada fila: icono 24px, etiqueta, ruta (derecha, 11px, 60% opacidad), indicador.

use cosmic_text::{Align, Weight};
use tiny_skia::{PixmapMut};

use crate::menu::{ActionType, AppState, MenuItem, MenuTree, parent_path};
use crate::renderer;
use crate::text::TextEngine;
use crate::theme;

// ---------------------------------------------------------------------------
// Estado de la UI
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct UiState {
    pub app: AppState,
    pub query: String,
    pub engine: bool,
    pub current: usize,
    pub items: Vec<MenuItem>,
    pub height: f32,
    pub list_height: f32,
    pub hover: Option<usize>,
}

impl UiState {
    pub fn new(tree: MenuTree) -> Self {
        let mut app = AppState::new(tree);
        app.update_filtered_items();
        let items = app.get_display_items().to_vec();
        let (height, list_height) = Self::measure(&items);
        Self {
            app,
            query: String::new(),
            engine: false,
            current: 0,
            items,
            height,
            list_height,
            hover: None,
        }
    }

    /// Altura total de la superficie y alto de la lista.
    /// Igual que el menú real: 50px de cabecera + padding superior 10px +
    /// filas de 46px + padding inferior 16px.
    fn measure(items: &[MenuItem]) -> (f32, f32) {
        let rows = items.len() as f32 * theme::ROW_H;
        let list_h = theme::ROW_PAD_Y + rows + theme::LIST_BOTTOM_PAD;
        let total = theme::HEADER_H + list_h;
        (total, list_h)
    }

    pub fn refresh(&mut self) {
        self.items = self.visible_items();
        self.current = 0;
        let (h, lh) = Self::measure(&self.items);
        self.height = h;
        self.list_height = lh;
    }

    /// Items visibles según query/engine (portado de `menu_logic::visible`).
    pub fn visible_items(&mut self) -> Vec<MenuItem> {
        let q = self.query.to_lowercase();
        let level = self.app.current_level.clone();
        if self.engine {
            return engine_items(&level)
                .into_iter()
                .filter(|i| q.is_empty() || i.label.to_lowercase().contains(&q))
                .collect();
        }
        if self.query.is_empty() {
            self.app.search_mode = false;
            self.app.search_query.clear();
            self.app.update_filtered_items();
            return self.app.get_display_items().to_vec();
        }
        self.app.search_mode = true;
        self.app.search_query = self.query.clone();
        self.app.update_filtered_items();
        let mut items = self.app.get_display_items().to_vec();
        // Opciones de Engine solo desde root o style.
        if level == "root" || level == "style" {
            for e in engine_items(&level) {
                if e.label.to_lowercase().contains(&q)
                    && !items.iter().any(|i| i.label == e.label)
                {
                    items.push(e);
                }
            }
        }
        items.truncate(9);
        items
    }

    pub fn prompt(&self) -> String {
        if self.engine {
            "Engine".to_string()
        } else {
            self.app.current_prompt()
        }
    }

    pub fn move_selection(&mut self, delta: isize) -> bool {
        let n = self.items.len() as isize;
        if n == 0 {
            return false;
        }
        let next = (self.current as isize + delta).rem_euclid(n) as usize;
        if next == self.current {
            return false;
        }
        self.current = next;
        self.hover = None;
        true
    }

    pub fn select_first(&mut self) -> bool {
        if self.current == 0 {
            return false;
        }
        self.current = 0;
        self.hover = None;
        true
    }

    pub fn select_last(&mut self) -> bool {
        if self.items.is_empty() {
            return false;
        }
        let last = self.items.len() - 1;
        if self.current == last {
            return false;
        }
        self.current = last;
        self.hover = None;
        true
    }

    pub fn push_char(&mut self, ch: char) -> bool {
        if self.query.chars().count() >= 64 {
            return false;
        }
        self.query.push(ch);
        self.current = 0;
        self.hover = None;
        self.refresh();
        true
    }

    pub fn backspace(&mut self) -> bool {
        if self.query.pop().is_none() {
            return false;
        }
        self.current = 0;
        self.hover = None;
        self.refresh();
        true
    }

    pub fn clear_query(&mut self) -> bool {
        if self.query.is_empty() {
            return false;
        }
        self.query.clear();
        self.current = 0;
        self.hover = None;
        self.refresh();
        true
    }

    /// Retrocede: borra query, sale de engine o sube de nivel.
    pub fn go_back(&mut self) -> bool {
        if !self.query.is_empty() {
            self.query.clear();
            self.current = 0;
            self.hover = None;
            self.refresh();
            return true;
        }
        if self.engine {
            self.engine = false;
            self.current = 0;
            self.hover = None;
            self.refresh();
            return true;
        }
        if self.app.go_back() {
            self.current = 0;
            self.hover = None;
            self.refresh();
            return true;
        }
        false
    }

    /// Activa el item actual. Devuelve `Some(cmd)` si hay que ejecutar un script.
    pub fn activate(&mut self) -> Option<String> {
        let item = self.items.get(self.current)?.clone();

        if self.engine || item.id == "matugen" || item.id == "tinty" {
            // El motor de color vive en aspire-bg.
            let cmd = format!("~/.local/bin/aspire-bg --set-engine {}", item.id);
            return Some(cmd);
        }

        if item.label == "Engine" {
            self.engine = true;
            self.query.clear();
            self.current = 0;
            self.hover = None;
            self.refresh();
            return None;
        }

        match item.action_type {
            ActionType::Submenu => {
                // El nivel destino viene del `target` del TOML (el menú
                // real hace lo mismo); no se deriva de la etiqueta.
                let target = item.target.clone();
                if self.app.go_to(&target) {
                    self.query.clear();
                    self.current = 0;
                    self.hover = None;
                    self.refresh();
                }
                None
            }
            ActionType::Action => {
                let cmd = item.script_path.clone();
                Some(cmd.unwrap_or_default())
            }
            ActionType::Toggle => {
                // Los toggles del menú real no hacen nada al pulsarlos
                // (el estado viene de archivos externos). Los reflejamos
                // localmente para mostrar el ✓.
                self.app.toggle(item.id.clone(), "on".into());
                self.refresh();
                None
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Items virtuales de Engine (portados de menu_logic.rs)
// ---------------------------------------------------------------------------

fn engine_items(level: &str) -> Vec<MenuItem> {
    let active = active_engine();
    let base = if level == "style" {
        "Engine".to_string()
    } else {
        "Style › Engine".to_string()
    };
    let mk = |id: &str, label: &str, icon: &str| MenuItem {
        id: id.into(),
        label: label.into(),
        icon: icon.into(),
        path: format!("{} › {}", base, label),
        action_type: ActionType::Action,
        script_path: None,
        is_submenu: false,
        is_active: active == id,
        level: "engine".into(),
        target: "".into(),
    };
    vec![
        mk("matugen", "Dynamic Color", " "),
        mk("tinty", "Theme Managers", " "),
    ]
}

fn active_engine() -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/miguel".into());
    std::fs::read_to_string(format!("{home}/.config/color-engine/active"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "matugen".into())
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

pub fn surface_w() -> f32 {
    theme::SURFACE_W as f32
}

pub fn header_rect() -> RectF {
    RectF {
        x: 0.0,
        y: 0.0,
        w: surface_w(),
        h: theme::HEADER_H,
    }
}

pub fn row_rect(index: usize) -> RectF {
    RectF {
        x: theme::PAD,
        y: theme::HEADER_H + theme::ROW_PAD_Y + index as f32 * theme::ROW_H,
        w: surface_w() - theme::PAD * 2.0,
        h: theme::ROW_H,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Row(usize),
    None,
}

pub fn hit_test(state: &UiState, x: f64, y: f64) -> Hit {
    let (x, y) = (x as f32, y as f32);
    for (i, _) in state.items.iter().enumerate() {
        if row_rect(i).contains(x, y) {
            return Hit::Row(i);
        }
    }
    Hit::None
}

// ---------------------------------------------------------------------------
// Dibujo
// ---------------------------------------------------------------------------

fn rgba(c: theme::Rgba) -> (u8, u8, u8, u8) {
    (c.0, c.1, c.2, c.3)
}

fn line_top(height: f32, font_size: f32) -> f32 {
    (height - font_size * 1.3) / 2.0
}

pub fn draw(pixmap: &mut PixmapMut<'_>, text: &mut TextEngine, state: &UiState) {
    let width = pixmap.width() as f32;
    let height = pixmap.height() as f32;
    let colors = theme::theme_colors();

    // Tarjeta de fondo.
    renderer::fill_round_rect(
        pixmap,
        0.0,
        0.0,
        width,
        height,
        theme::PANEL_RADIUS,
        colors.background.color(),
    );
    renderer::stroke_round_rect(
        pixmap,
        0.5,
        0.5,
        width - 1.0,
        height - 1.0,
        theme::PANEL_RADIUS,
        1.0,
        colors.selected.color(),
    );

    draw_header(pixmap, text, state, &colors);
    draw_list(pixmap, text, state, &colors);
}

fn draw_header(
    pixmap: &mut PixmapMut<'_>,
    text: &mut TextEngine,
    state: &UiState,
    colors: &theme::ThemeColors,
) {
    let header = header_rect();
    // Borde inferior de la cabecera.
    renderer::fill_rect(
        pixmap,
        header.x,
        header.bottom() - 1.0,
        header.w,
        1.0,
        colors.background_alt.color(),
    );

    let prompt = state.prompt();
    let max_w = header.w - 40.0;
    let top = line_top(header.h, theme::FONT_ENTRY);

    if state.query.is_empty() {
        // Placeholder: prompt actual.
        text.draw(
            pixmap,
            &prompt,
            20.0,
            top,
            theme::FONT_ENTRY,
            Weight::NORMAL,
            rgba(colors.foreground),
            Some(max_w),
            Align::Left,
        );
    } else {
        let fitted = text.fit_tail(&state.query, theme::FONT_ENTRY, Weight::NORMAL, max_w);
        text.draw(
            pixmap,
            &fitted,
            20.0,
            top,
            theme::FONT_ENTRY,
            Weight::NORMAL,
            rgba(colors.foreground),
            Some(max_w),
            Align::Left,
        );
        // Caret simple.
        let qw = text.width(&fitted, theme::FONT_ENTRY, Weight::NORMAL);
        renderer::fill_rect(
            pixmap,
            20.0 + qw + 2.0,
            header.y + 12.0,
            2.0,
            header.h - 24.0,
            colors.foreground.color(),
        );
    }
}

fn draw_list(
    pixmap: &mut PixmapMut<'_>,
    text: &mut TextEngine,
    state: &UiState,
    colors: &theme::ThemeColors,
) {
    let query_empty = state.query.is_empty();
    let at_root = !state.engine && query_empty && state.app.level_stack.len() == 1;

    // Sin resultados: la lista se colapsa a su padding (como en el menú real).
    if state.items.is_empty() {
        return;
    }

    for (i, item) in state.items.iter().enumerate() {
        let row = row_rect(i);
        let selected = i == state.current;
        let hovered = state.hover == Some(i);

        if selected {
            renderer::fill_round_rect(
                pixmap,
                row.x,
                row.y,
                row.w,
                row.h,
                0.0,
                colors.selected.color(),
            );
        } else if hovered {
            renderer::fill_round_rect(
                pixmap,
                row.x,
                row.y,
                row.w,
                row.h,
                0.0,
                colors.background_alt.color(),
            );
        }

        let fg = if selected {
            colors.selectedtext
        } else {
            colors.foreground
        };

        // Icono (24 px de ancho).
        let icon_x = row.x + 12.0;
        text.draw(
            pixmap,
            &item.icon,
            icon_x,
            row.y + line_top(row.h, theme::FONT_ICON),
            theme::FONT_ICON,
            Weight::NORMAL,
            rgba(fg),
            Some(24.0),
            Align::Center,
        );

        // Etiqueta.
        let label_x = icon_x + 24.0 + 10.0;
        let label_w = row.w - (label_x - row.x) - 60.0;
        text.draw(
            pixmap,
            &item.label,
            label_x,
            row.y + line_top(row.h, theme::FONT_LABEL),
            theme::FONT_LABEL,
            Weight::NORMAL,
            rgba(fg),
            Some(label_w),
            Align::Left,
        );

        // Ruta (solo en modo búsqueda).
        if !query_empty {
            let path = parent_path(&state.app, item);
            if !path.is_empty() {
                let path_w = text.width(&path, theme::FONT_PATH, Weight::NORMAL);
                let ind_w = if item.is_active || (item.is_submenu || at_root) {
                    16.0
                } else {
                    0.0
                };
                let path_x = row.right() - 12.0 - ind_w - 10.0 - path_w;
                text.draw(
                    pixmap,
                    &path,
                    path_x,
                    row.y + line_top(row.h, theme::FONT_PATH),
                    theme::FONT_PATH,
                    Weight::NORMAL,
                    rgba(with_alpha(colors.foreground, 0.6)),
                    Some(path_w + 4.0),
                    Align::Left,
                );
            }
        }

        // Indicador: ✓ activo, › submenú (o root), vacío si no.
        let mark = if item.is_active {
            "✓"
        } else if item.is_submenu || at_root {
            "›"
        } else {
            ""
        };
        if !mark.is_empty() {
            text.draw(
                pixmap,
                mark,
                row.right() - 12.0 - 16.0,
                row.y + line_top(row.h, theme::FONT_ICON),
                theme::FONT_ICON,
                Weight::NORMAL,
                rgba(fg),
                Some(16.0),
                Align::Right,
            );
        }
    }
}

fn with_alpha(c: theme::Rgba, a: f32) -> theme::Rgba {
    theme::Rgba::new(c.0, c.1, c.2, (c.3 as f32 * a) as u8)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuTree;

    fn test_tree() -> MenuTree {
        let toml = r#"
[metadata]
version = "1.0"
default_level = "root"

[levels.root]
prompt = "Go"
data = "root"
parent = ""
items = [
  { type = "action", label = "Apps", icon = "󰀻", action = "apps_launcher" },
  { type = "submenu", label = "Settings", icon = "󰒓", target = "settings" },
  { type = "submenu", label = "Menu Bar", icon = "󰕰", target = "menubar" },
]

[levels.menubar]
prompt = "Menu Bar"
data = "menubar"
parent = "root"
items = [
  { type = "action", label = "Selector", icon = "󰕮", action = "settings_monitors" },
]

[levels.settings]
prompt = "Settings"
data = "settings"
parent = "root"
items = [
  { type = "action", label = "Monitors", icon = "󰍹", action = "settings_monitors" },
]

[actions]
apps_launcher = { type = "spawn", cmd = "echo apps" }
settings_monitors = { type = "spawn", cmd = "echo monitors" }
"#;
        toml::from_str(toml).unwrap()
    }

    #[test]
    fn carga_arbol_y_muestra_root() {
        let tree = test_tree();
        let ui = UiState::new(tree);
        assert_eq!(ui.items.len(), 3);
        assert_eq!(ui.items[0].label, "Apps");
        assert_eq!(ui.prompt(), "Go");
    }

    #[test]
    fn navega_a_submenu_y_vuelve() {
        let tree = test_tree();
        let mut ui = UiState::new(tree);
        ui.current = 1; // Settings
        assert!(ui.activate().is_none());
        assert_eq!(ui.prompt(), "Settings");
        assert_eq!(ui.items.len(), 1);
        assert!(ui.go_back());
        assert_eq!(ui.prompt(), "Go");
    }

    #[test]
    fn submenu_usa_target_del_toml_no_la_etiqueta() {
        // Regresión: "Menu Bar" con target "menubar" (la etiqueta con
        // espacios no debe derivarse a "menu_bar").
        let tree = test_tree();
        let mut ui = UiState::new(tree);
        ui.current = 2; // Menu Bar → menubar
        assert!(ui.activate().is_none());
        assert_eq!(ui.prompt(), "Menu Bar");
        assert_eq!(ui.items.len(), 1);
        assert_eq!(ui.items[0].label, "Selector");
    }

    #[test]
    fn buscar_filtra_y_muestra_ruta() {
        let tree = test_tree();
        let mut ui = UiState::new(tree);
        for ch in "mon".chars() {
            ui.push_char(ch);
        }
        assert_eq!(ui.items.len(), 1);
        assert_eq!(ui.items[0].label, "Monitors");
        assert!(ui.go_back());
        assert_eq!(ui.items.len(), 3);
    }

    #[test]
    fn activar_accion_devuelve_comando() {
        let tree = test_tree();
        let mut ui = UiState::new(tree);
        ui.current = 0; // Apps
        let cmd = ui.activate();
        assert_eq!(cmd.as_deref(), Some("echo apps"));
    }

    #[test]
    fn la_altura_se_encoge_y_crece_con_el_contenido() {
        let tree = test_tree();
        let mut ui = UiState::new(tree);
        let h_root = ui.height;

        // Submenú con 1 item: la ventana se encoge.
        ui.current = 1; // Settings
        assert!(ui.activate().is_none());
        assert!(ui.height < h_root);
        assert_eq!(ui.items.len(), 1);

        // Volver: la ventana vuelve a crecer.
        assert!(ui.go_back());
        assert_eq!(ui.height, h_root);

        // Búsqueda sin resultados: lista colapsa (solo cabecera + padding).
        for ch in "zzzz".chars() {
            ui.push_char(ch);
        }
        assert!(ui.items.is_empty());
        assert_eq!(ui.height, theme::HEADER_H + theme::ROW_PAD_Y + theme::LIST_BOTTOM_PAD);

        // Borrar la búsqueda: vuelve a la altura raíz.
        assert!(ui.clear_query());
        assert_eq!(ui.height, h_root);
    }

    #[test]
    fn engine_cambia_la_altura() {
        let tree = test_tree();
        let mut ui = UiState::new(tree);
        ui.items.push(MenuItem {
            id: "engine".into(),
            label: "Engine".into(),
            icon: " ".into(),
            path: "Style › Engine".into(),
            action_type: ActionType::Submenu,
            script_path: None,
            is_submenu: true,
            is_active: false,
            level: "style".into(),
            target: String::new(),
        });
        ui.current = ui.items.len() - 1;
        ui.activate();
        // El modo Engine muestra exactamente 2 items.
        assert_eq!(ui.items.len(), 2);
        assert_eq!(
            ui.height,
            theme::HEADER_H + theme::ROW_PAD_Y + 2.0 * theme::ROW_H + theme::LIST_BOTTOM_PAD
        );
    }

    #[test]
    fn engine_se_activa_por_nombre() {
        let tree = test_tree();
        let mut ui = UiState::new(tree);
        // Simula el item "Engine" como si fuera un submenu.
        ui.items.push(MenuItem {
            id: "engine".into(),
            label: "Engine".into(),
            icon: " ".into(),
            path: "Style › Engine".into(),
            action_type: ActionType::Submenu,
            script_path: None,
            is_submenu: true,
            is_active: false,
            level: "style".into(),
            target: String::new(),
        });
        ui.current = ui.items.len() - 1;
        ui.activate();
        assert!(ui.engine);
        assert_eq!(ui.prompt(), "Engine");
    }
}

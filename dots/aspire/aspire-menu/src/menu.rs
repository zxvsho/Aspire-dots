//! Modelo y lógica de menú.
//!
//! Portado del `aspire-menu` GTK4 original (retirado); la estructura del
//! TOML y la navegación son las mismas.
//!
//! - Parsea `menu.toml` (niveles, items, acciones).
//! - Navegación: root → submenu → acción.
//! - Búsqueda difusa (fuzzy) con ranking simple.
//! - Toggle states persistidos en `~/.config/color-engine/active` etc.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

// -----------------------------------------------------------------------------
// Parsing del menu.toml
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuTree {
    pub levels: HashMap<String, LevelConfig>,
    pub actions: HashMap<String, ActionConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelConfig {
    pub prompt: String,
    pub data: String,
    pub parent: String,
    pub items: Vec<MenuItemConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuItemConfig {
    #[serde(rename = "type")]
    pub item_type: String,
    pub label: String,
    pub icon: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub state_key: String,
    #[serde(default)]
    pub state_on: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionConfig {
    #[serde(rename = "type")]
    pub action_type: String,
    pub cmd: String,
}

impl MenuTree {
    /// Carga desde `menu.toml`. Con `None` usa `ASPIRE_MENU_CONFIG` o
    /// `$HOME/.config/rofi-menu/menu.toml` (como el menú real).
    pub fn load(path: Option<&str>) -> Result<Self, String> {
        let path = path.map(PathBuf::from).unwrap_or_else(|| {
            if let Some(p) = std::env::var_os("ASPIRE_MENU_CONFIG") {
                return PathBuf::from(p);
            }
            let home = std::env::var_os("HOME").map(PathBuf::from);
            home.map(|h| h.join(".config/rofi-menu/menu.toml"))
                .unwrap_or_else(|| PathBuf::from(".config/rofi-menu/menu.toml"))
        });
        let content = std::fs::read_to_string(&path)
            .map_err(|e| format!("No se pudo leer {}: {}", path.display(), e))?;
        toml::from_str(&content).map_err(|e| format!("Error parseando {}: {}", path.display(), e))
    }

    pub fn get_level(&self, name: &str) -> Option<&LevelConfig> {
        self.levels.get(name)
    }

    pub fn get_action(&self, name: &str) -> Option<&ActionConfig> {
        self.actions.get(name)
    }
}

// -----------------------------------------------------------------------------
// Estado de la aplicación
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionType {
    Submenu,
    Action,
    Toggle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub path: String,
    pub action_type: ActionType,
    pub script_path: Option<String>,
    pub is_submenu: bool,
    pub is_active: bool,
    pub level: String,
    /// Nivel destino para `type = "submenu"` (del `target` del TOML).
    pub target: String,
}

#[derive(Debug, Clone, Default)]
struct ToggleStates {
    states: HashMap<String, String>,
}

impl ToggleStates {
    fn is_on(&self, key: &str, on_value: &str) -> bool {
        self.states.get(key) == Some(&on_value.to_string())
    }

    fn toggle(&mut self, key: String, on_value: String) {
        if self.is_on(&key, &on_value) {
            self.states.remove(&key);
        } else {
            self.states.insert(key, on_value);
        }
    }

    fn load_from_files() -> Self {
        let mut state = Self::default();
        let home = std::env::var("HOME").ok().map(PathBuf::from);
        let Some(home) = home else { return state };

        // motor de color
        if let Ok(content) = std::fs::read_to_string(home.join(".config/color-engine/active")) {
            let engine = content.trim();
            if !engine.is_empty() {
                state.states.insert("color_engine".into(), engine.into());
            }
        }
        // launcher
        if let Ok(content) = std::fs::read_to_string(home.join(".config/rofi/launcher_activo")) {
            let launcher = content.trim();
            if !launcher.is_empty() {
                state.states.insert("launcher".into(), launcher.into());
            }
        }
        // powermenu
        if let Ok(content) = std::fs::read_to_string(home.join(".config/rofi/powermenu_activo")) {
            let pm = content.trim();
            if !pm.is_empty() {
                state.states.insert("powermenu".into(), pm.into());
            }
        }
        // bg_engine
        if let Ok(content) = std::fs::read_to_string(home.join(".config/bg-engine/active")) {
            let engine = content.trim();
            if !engine.is_empty() {
                state.states.insert("bg_engine".into(), engine.into());
            }
        }
        state
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub tree: MenuTree,
    pub current_level: String,
    pub search_query: String,
    pub search_mode: bool,
    pub filtered_items: Vec<MenuItem>,
    pub level_stack: Vec<String>,
    toggle_states: ToggleStates,
}

impl AppState {
    pub fn new(tree: MenuTree) -> Self {
        Self {
            tree,
            current_level: "root".to_string(),
            search_query: String::new(),
            search_mode: false,
            filtered_items: Vec::new(),
            level_stack: Vec::new(),
            toggle_states: ToggleStates::load_from_files(),
        }
    }

    pub fn current_prompt(&self) -> String {
        self.tree
            .get_level(&self.current_level)
            .map(|l| l.prompt.clone())
            .unwrap_or_else(|| "Go".to_string())
    }

    pub fn go_to(&mut self, level: &str) -> bool {
        if self.tree.get_level(level).is_some() {
            self.level_stack.push(self.current_level.clone());
            self.current_level = level.to_string();
            self.search_query.clear();
            self.search_mode = false;
            self.update_filtered_items();
            true
        } else {
            false
        }
    }

    pub fn go_back(&mut self) -> bool {
        if !self.search_query.is_empty() {
            self.search_query.clear();
            self.search_mode = false;
            self.update_filtered_items();
            true
        } else if !self.level_stack.is_empty() {
            self.current_level = self.level_stack.pop().unwrap();
            self.search_query.clear();
            self.search_mode = false;
            self.update_filtered_items();
            true
        } else {
            false
        }
    }

    /// Actualiza `filtered_items` según `search_query` y `search_mode`.
    pub fn update_filtered_items(&mut self) {
        if self.search_mode && !self.search_query.is_empty() {
            let query = self.search_query.to_lowercase();
            let rank = |item: &MenuItem| -> Option<u8> {
                let label = item.label.to_lowercase();
                if label.starts_with(&query) {
                    Some(0)
                } else if label.contains(&query) {
                    Some(1)
                } else {
                    None
                }
            };

            // Items del nivel actual que coinciden con la query.
            let own: Vec<MenuItem> = self
                .get_level_items()
                .into_iter()
                .filter(|item| item.label.to_lowercase().contains(&query))
                .collect();
            let candidates = if own.is_empty() {
                self.flatten_tree()
            } else {
                own
            };

            let mut matches: Vec<(u8, MenuItem)> = candidates
                .into_iter()
                .filter_map(|item| rank(&item).map(|r| (r, item)))
                .collect();
            matches.sort_by_key(|(rank, _)| *rank);
            // El menú real no limita aquí; el límite visible (9) se aplica al mostrar.
            self.filtered_items = matches.into_iter().map(|(_, item)| item).collect();
        } else {
            self.filtered_items = self.get_level_items();
        }
    }

    fn get_level_items(&self) -> Vec<MenuItem> {
        if let Some(level) = self.tree.get_level(&self.current_level) {
            level
                .items
                .iter()
                .enumerate()
                .map(|(idx, item)| {
                    let is_active = if item.item_type == "toggle" {
                        self.toggle_states.is_on(&item.state_key, &item.state_on)
                    } else {
                        false
                    };

                    MenuItem {
                        id: format!("{}:{}", self.current_level, idx),
                        label: item.label.clone(),
                        icon: item.icon.clone(),
                        path: format!("{} › {}", self.current_prompt(), item.label),
                        action_type: match item.item_type.as_str() {
                            "submenu" => ActionType::Submenu,
                            "action" => ActionType::Action,
                            "toggle" => ActionType::Toggle,
                            _ => ActionType::Action,
                        },
                        script_path: self.tree.get_action(&item.action).map(|a| a.cmd.clone()),
                        target: item.target.clone(),
                        is_submenu: item.item_type == "submenu",
                        is_active,
                        level: self.current_level.clone(),
                    }
                })
                .collect()
        } else {
            Vec::new()
        }
    }

    fn flatten_tree(&self) -> Vec<MenuItem> {
        let mut items = Vec::new();
        self.collect_flat(&self.current_level, String::new(), &mut items);
        items
    }

    fn collect_flat(&self, level_name: &str, prefix: String, items: &mut Vec<MenuItem>) {
        if let Some(level) = self.tree.get_level(level_name) {
            let new_prefix = if prefix.is_empty() {
                level.prompt.clone()
            } else {
                format!("{} › {}", prefix, level.prompt)
            };

            for (idx, item) in level.items.iter().enumerate() {
                let path = format!("{} › {}", new_prefix, item.label);
                let is_active = if item.item_type == "toggle" {
                    self.toggle_states.is_on(&item.state_key, &item.state_on)
                } else {
                    false
                };

                items.push(MenuItem {
                    id: format!("{}:{}", level_name, idx),
                    label: item.label.clone(),
                    icon: item.icon.clone(),
                    path: path.clone(),
                    action_type: match item.item_type.as_str() {
                        "submenu" => ActionType::Submenu,
                        "action" => ActionType::Action,
                        "toggle" => ActionType::Toggle,
                        _ => ActionType::Action,
                    },
                    script_path: self.tree.get_action(&item.action).map(|a| a.cmd.clone()),
                    target: item.target.clone(),
                    is_submenu: item.item_type == "submenu",
                    is_active,
                    level: level_name.to_string(),
                });

                if item.item_type == "submenu" {
                    let target_prompt = self.tree.get_level(&item.target).map(|l| l.prompt.as_str());
                    let child_prefix = if target_prompt == Some(item.label.as_str()) {
                        new_prefix.clone()
                    } else {
                        path.clone()
                    };
                    self.collect_flat(&item.target, child_prefix, items);
                }
            }
        }
    }

    pub fn get_display_items(&self) -> &[MenuItem] {
        if self.search_mode && !self.search_query.is_empty() {
            &self.filtered_items
        } else {
            // No guardamos los items del nivel actual en un campo, los generamos
            // al vuelo; por simplicidad los devolvemos de `filtered_items`
            // que se sincroniza en update_filtered_items cuando no hay búsqueda.
            &self.filtered_items
        }
    }



    pub fn toggle(&mut self, key: String, on_value: String) {
        self.toggle_states.toggle(key, on_value);
        self.update_filtered_items(); // refresca is_active del toggle
    }
}

// -----------------------------------------------------------------------------
// Helpers de búsqueda y rutas (portados de menu_logic.rs)
// -----------------------------------------------------------------------------

/// Ruta del padre relativa al nivel actual (para mostrar como "hint" en la fila).
pub fn parent_path(state: &AppState, item: &MenuItem) -> String {
    let prefix = format!("{} › ", state.current_prompt());
    let p = item
        .path
        .strip_prefix(prefix.as_str())
        .unwrap_or(&item.path);
    let p = p.strip_suffix(item.label.as_str()).unwrap_or(p);
    p.trim_end_matches([' ', '›']).to_string()
}
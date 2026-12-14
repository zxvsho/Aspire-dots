//! Modelo y lógica de menú.
//!
//! Portado del `aspire-menu` GTK4 original (retirado); la estructura del
//! TOML y la navegación son las mismas.
//!
//! - Parsea `menu.toml` (niveles, items, acciones).
//! - Navegación: root → submenu → acción.
//! - Búsqueda difusa (fuzzy) con ranking simple.
//! - Toggle states persistidos en `~/.config/color-engine/active` etc.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

// -----------------------------------------------------------------------------
// Parsing del menu.toml
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuTree {
    pub levels: HashMap<String, LevelConfig>,
    #[serde(default)]
    pub actions: HashMap<String, ActionConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelConfig {
    pub prompt: String,
    #[serde(default)]
    pub data: String,
    #[serde(default)]
    pub parent: String,
    #[serde(default)]
    pub items: Vec<MenuItemConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuItemConfig {
    #[serde(rename = "type")]
    pub item_type: String,
    pub label: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub state_key: String,
    #[serde(default)]
    pub state_on: String,
    /// Comando que decide si una acción está activa (0 = activa, o su salida
    /// comparada con `state_on`). Se evalúa al abrir el menú.
    #[serde(default)]
    pub state_cmd: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionConfig {
    #[serde(rename = "type")]
    pub action_type: String,
    pub cmd: String,
}

impl MenuTree {
    /// Carga desde `menu.toml`. Con `None` usa `ASPIRE_MENU_CONFIG` o
    /// `$HOME/.dots/aspire/aspire-menu/menu.toml`; acepta la ruta antigua como respaldo.
    pub fn load(path: Option<&str>) -> Result<Self, String> {
        let path = path.map(PathBuf::from).unwrap_or_else(|| {
            if let Some(p) = std::env::var_os("ASPIRE_MENU_CONFIG") {
                return PathBuf::from(p);
            }
            let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into()));
            let current = home.join(".dots/aspire/aspire-menu/menu.toml");
            let config = std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));
            let legacy = config.join("rofi-menu/menu.toml");
            if !current.exists() && legacy.is_file() {
                legacy
            } else {
                current
            }
        });
        let content = std::fs::read_to_string(&path)
            .map_err(|e| format!("No se pudo leer {}: {}", path.display(), e))?;
        let mut tree: Self =
            toml::from_str(&content).map_err(|e| format!("{}: {e}", path.display()))?;
        tree.validate()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if tree.actions.contains_key("tools_battery_limit") && !acer_battery_available() {
            tree.actions.remove("tools_battery_limit");
            for level in tree.levels.values_mut() {
                level.items.retain(|item| {
                    item.item_type != "action" || item.action != "tools_battery_limit"
                });
            }
        }
        Ok(tree)
    }

    fn validate(&self) -> Result<(), String> {
        if !self.levels.contains_key("root") {
            return Err("falta el nivel [levels.root]".into());
        }
        for (name, action) in &self.actions {
            match action.action_type.as_str() {
                "spawn" if !action.cmd.trim().is_empty() => {}
                "internal" if matches!(action.cmd.trim(), "reload" | "quit") => {}
                _ => {
                    return Err(format!(
                        "actions.{name}: usa spawn con un comando, o internal con reload/quit"
                    ));
                }
            }
        }
        for (name, level) in &self.levels {
            if !level.parent.is_empty() && !self.levels.contains_key(&level.parent) {
                return Err(format!(
                    "levels.{name}: no existe el padre «{}»",
                    level.parent
                ));
            }
            for item in &level.items {
                let location = format!("levels.{name} → {}", item.label);
                match item.item_type.as_str() {
                    "submenu" if !self.levels.contains_key(&item.target) => {
                        return Err(format!("{location}: no existe [levels.{}]", item.target));
                    }
                    "action" if !self.actions.contains_key(&item.action) => {
                        return Err(format!("{location}: no existe actions.{}", item.action));
                    }
                    "submenu" | "action" | "toggle" => {}
                    other => return Err(format!("{location}: tipo desconocido «{other}»")),
                }
            }
        }
        let mut visiting = HashSet::new();
        let mut checked = HashSet::new();
        for name in self.levels.keys() {
            self.check_submenus(name, &mut visiting, &mut checked)?;
        }
        Ok(())
    }

    fn check_submenus<'a>(
        &'a self,
        name: &'a str,
        visiting: &mut HashSet<&'a str>,
        checked: &mut HashSet<&'a str>,
    ) -> Result<(), String> {
        if checked.contains(name) {
            return Ok(());
        }
        if !visiting.insert(name) {
            return Err(format!("levels.{name}: los submenús forman un ciclo"));
        }
        for item in &self.levels[name].items {
            if item.item_type == "submenu" {
                self.check_submenus(&item.target, visiting, checked)?;
            }
        }
        visiting.remove(name);
        checked.insert(name);
        Ok(())
    }

    pub fn get_level(&self, name: &str) -> Option<&LevelConfig> {
        self.levels.get(name)
    }

    pub fn get_action(&self, name: &str) -> Option<&ActionConfig> {
        self.actions.get(name)
    }
}

fn acer_battery_available() -> bool {
    let state = std::env::var_os("XDG_STATE_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")));
    if state.is_some_and(|dir| dir.join("aspire/hide-acer-battery").exists()) {
        return false;
    }

    [
        "/sys/bus/wmi/drivers/acer-wmi-battery/health_mode",
        "/sys/module/acer_battery_wmi/drivers/platform:acer_battery_wmi/acer_battery_wmi/acer_battery/health_mode",
    ]
    .iter()
    .any(|path| std::fs::read_to_string(path).is_ok_and(|value| matches!(value.trim(), "0" | "1")))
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
    /// Estado externo de las acciones, evaluado al abrir el menú.
    item_active: HashMap<String, bool>,
}

/// Ejecuta `state_cmd` una vez: vale 0 si el estado está activo, o si su
/// salida coincide con `expected` cuando se indica.
fn external_state_active(cmd: &str, expected: &str) -> bool {
    let output = std::process::Command::new("bash")
        .arg("-c")
        .arg(cmd)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    let Ok(output) = output else { return false };
    if expected.is_empty() {
        output.status.success()
    } else {
        String::from_utf8_lossy(&output.stdout).trim() == expected.trim()
    }
}

impl AppState {
    pub fn new(tree: MenuTree) -> Self {
        let mut item_active = HashMap::new();
        for (name, level) in &tree.levels {
            for (index, item) in level.items.iter().enumerate() {
                if !item.state_cmd.is_empty() {
                    item_active.insert(
                        format!("{name}:{index}"),
                        external_state_active(&item.state_cmd, &item.state_on),
                    );
                }
            }
        }
        Self {
            tree,
            current_level: "root".to_string(),
            search_query: String::new(),
            search_mode: false,
            filtered_items: Vec::new(),
            level_stack: Vec::new(),
            toggle_states: ToggleStates::load_from_files(),
            item_active,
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
                        self.item_active
                            .get(&format!("{}:{}", self.current_level, idx))
                            .copied()
                            .unwrap_or(false)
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
                    self.item_active
                        .get(&format!("{level_name}:{idx}"))
                        .copied()
                        .unwrap_or(false)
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
                    let target_prompt =
                        self.tree.get_level(&item.target).map(|l| l.prompt.as_str());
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

#[cfg(test)]
mod tests {
    use super::external_state_active;

    #[test]
    fn external_state_uses_exit_code_or_output() {
        assert!(external_state_active("exit 0", ""));
        assert!(!external_state_active("exit 1", ""));
        assert!(external_state_active("printf 'on\n'", "on"));
        assert!(!external_state_active("printf 'off\n'", "on"));
    }
}

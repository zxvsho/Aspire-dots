//! Paquetes de tema (`aspire-themes`): descubrimiento, resolución de capas,
//! aplicación y reversión. Lógica compartida por `aspire-themes`, `aspire-bg`
//! y el menú; nadie reimplementa nada.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;

use crate::transaction::Transaction;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ThemeFont {
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ThemeIcons {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ThemeManifest {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub system: String,
    #[serde(default)]
    pub tinty_id: Option<String>,
    pub font: Option<ThemeFont>,
    pub icons: Option<ThemeIcons>,
    pub default_wallpaper: Option<String>,
    #[serde(default)]
    pub wallpaper: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ThemePackage {
    pub id: String,
    pub root: PathBuf,
    pub manifest: ThemeManifest,
}

fn home() -> Result<PathBuf> {
    dirs::home_dir().context("no se pudo obtener HOME")
}

pub fn themes_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(h) = home() {
        roots.push(h.join(".dots/assets/themes"));
        roots.push(h.join(".local/share/aspire/themes"));
    }
    roots
}

/// Descubre paquetes en ambas raíces. Si un id está repetido, gana el del
/// usuario (la segunda raíz).
pub fn discover_themes() -> Vec<ThemePackage> {
    let roots = themes_roots();
    let mut by_id: std::collections::BTreeMap<String, ThemePackage> =
        std::collections::BTreeMap::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(id) = path
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_string)
            else {
                continue;
            };
            let manifest_path = path.join("theme.toml");
            let Ok(text) = fs::read_to_string(&manifest_path) else {
                continue;
            };
            let Ok(manifest): Result<ThemeManifest, _> = toml::from_str(&text) else {
                continue;
            };
            by_id.insert(
                id.clone(),
                ThemePackage {
                    id,
                    root: path,
                    manifest,
                },
            );
        }
    }
    by_id.into_values().collect()
}

pub fn find_theme(id: &str) -> Option<ThemePackage> {
    discover_themes().into_iter().find(|p| p.id == id)
}

/// Resuelve la ruta del esquema de color para un paquete.
/// Prioridad: `scheme.yaml` del paquete; si no existe, `tinty_id` en
/// `~/.local/share/tinted-theming/tinty/scheme-repos/schemes/<sistema>/<nombre>.yaml`.
pub fn resolve_scheme_path(pkg: &ThemePackage) -> Option<PathBuf> {
    let local = pkg.root.join("scheme.yaml");
    if local.is_file() {
        return Some(local);
    }
    let tinty_id = pkg.manifest.tinty_id.as_ref()?;
    let system = if pkg.manifest.system.is_empty() {
        "base24"
    } else {
        pkg.manifest.system.as_str()
    };
    let name = tinty_id
        .strip_prefix(&format!("{system}-"))
        .unwrap_or(tinty_id);
    let home = home().ok()?;
    let path = home
        .join(".local/share/tinted-theming/tinty/scheme-repos/schemes")
        .join(system)
        .join(format!("{name}.yaml"));
    if path.is_file() {
        Some(path)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Estado nuevo: font-global / icons-global (un tema nunca los sobrescribe)
// ---------------------------------------------------------------------------

pub fn font_global() -> Option<String> {
    crate::state::font_global()
}

pub fn save_font_global(value: &str) -> Result<()> {
    crate::state::save_font_global(value)
}

pub fn icons_global() -> Option<String> {
    crate::state::icons_global()
}

pub fn save_icons_global(value: &str) -> Result<()> {
    crate::state::save_icons_global(value)
}

// ---------------------------------------------------------------------------
// Aplicar / revertir
// ---------------------------------------------------------------------------

pub fn apply_package(pkg: &ThemePackage) -> Result<()> {
    use crate::theme_engine::{self, Engine};

    // ------------------------------------------------------------------
    // FASE 1: preflight. Todo lo que puede fallar se valida aquí, antes
    // de tocar ningún archivo. Así un `colors.toml` inválido o una fuente
    // que falta no deja el sistema a medio tema.
    // ------------------------------------------------------------------
    let system = if pkg.manifest.system.is_empty() {
        "base24".to_string()
    } else {
        pkg.manifest.system.clone()
    };
    let scheme_src = resolve_scheme_path(pkg);
    let scheme_name = format!("{system}-aspire-{}", pkg.id);
    let palette = build_palette(pkg, scheme_src.as_ref())?;
    let wallpaper = pick_theme_wallpaper(pkg);
    validate_theme_assets(pkg)?;

    // ------------------------------------------------------------------
    // FASE 2: snapshot barato (en memoria) de lo que se va a reescribir.
    // ------------------------------------------------------------------
    let mut tx = Transaction::new();
    snapshot_theme_state(&mut tx, pkg, &system, scheme_src.as_ref())?;

    // ------------------------------------------------------------------
    // FASE 3: aplicar. Si algo falla, se restaura el snapshot completo.
    // ------------------------------------------------------------------
    let result = (|| -> Result<()> {
        // 0. Revertir overrides del tema anterior (idempotente).
        revert_theme_assets();

        // 1. Si el motor es matugen, cambiarlo a tinty.
        if theme_engine::active_engine() == Engine::Matugen {
            theme_engine::set_active_engine(Engine::Tinty)?;
        }

        // 2. Enlazar scheme.yaml si existe (compatibilidad).
        if let Some(src) = &scheme_src {
            let custom_dir = home()?
                .join(".local/share/tinted-theming/tinty/custom-schemes")
                .join(&system);
            fs::create_dir_all(&custom_dir)
                .with_context(|| format!("no se pudo crear {}", custom_dir.display()))?;
            let dest = custom_dir.join(format!("aspire-{}.yaml", pkg.id));
            let _ = fs::remove_file(&dest);
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(src, &dest)
                    .with_context(|| format!("no se pudo enlazar {}", dest.display()))?;
            }
        }

        // 3. Guardar el esquema ANTES de renderizar: las plantillas del
        //    tema se resuelven a partir de `tinty-theme`.
        theme_engine::save_tinty_scheme(&scheme_name)?;
        palette.write_files(Engine::Tinty)?;
        if let Some(journal) =
            theme_engine::render_templates_deferred(&palette.template_tokens())?
        {
            tx.attach_render(journal);
        }
        theme_engine::write_tinty_terminals_from_palette(&palette)?;
        palette.apply_system_files()?;

        // 4. Fuente e iconos.
        crate::fonts::apply(pkg)?;
        crate::icons::apply(pkg)?;

        // 5. Fondo del tema (sin recolorear).
        if let Some(chosen) = &wallpaper {
            crate::wallpaper::set_wallpaper_swaybg(chosen, "fill")?;
            crate::state::save_last_wallpaper(chosen)?;
        }
        Ok(())
    })();

    match result {
        Ok(()) => {
            tx.commit();
            crate::reload::reload_all(&crate::reload::Ctx {
                palette: Some(&palette),
            });
            Ok(())
        }
        Err(error) => {
            let rollback = tx.rollback();
            crate::reload::reload_all(&crate::reload::Ctx { palette: None });
            // Si había un fondo aplicado, restaurar también el proceso.
            if let Some(previous) = crate::state::last_wallpaper() {
                let _ = crate::wallpaper::set_wallpaper_swaybg(&previous, "fill");
            }
            match rollback {
                Ok(()) => Err(error.context("se revirtió al tema anterior")),
                Err(rollback_error) => Err(error.context(format!(
                    "rollback incompleto: {rollback_error:#}"
                ))),
            }
        }
    }
}

/// Construye la paleta efectiva: colors.toml manda; el esquema solo
/// rellena lo que falte. No escribe nada.
fn build_palette(
    pkg: &ThemePackage,
    scheme_src: Option<&PathBuf>,
) -> Result<crate::theme_engine::Palette> {
    use crate::theme_engine;

    let mut palette: Option<theme_engine::Palette> = None;
    if let Some(src) = scheme_src {
        if let Ok(text) = fs::read_to_string(src) {
            let slots = theme_engine::parse_tinty_yaml_slots(&text);
            if !slots.is_empty() {
                palette = theme_engine::Palette::from_tinty_slots(&slots);
            }
        }
    }
    let colors_toml = pkg.root.join("colors.toml");
    if colors_toml.is_file() {
        let ct = theme_engine::palette_from_colors_toml(&colors_toml)?;
        let merged = if let Some(base) = palette {
            let mut ansi = base.ansi;
            for (i, color) in ansi.iter_mut().enumerate() {
                if ct.ansi[i].is_some() {
                    *color = ct.ansi[i];
                }
            }
            theme_engine::Palette {
                background: ct.background,
                background_alt: ct.background_alt,
                foreground: ct.foreground,
                selected: ct.selected,
                selectedtext: ct.selectedtext,
                active: ct.active,
                urgent: ct.urgent,
                focus: ct.focus,
                ansi,
            }
        } else {
            ct
        };
        palette = Some(merged);
    }
    palette.ok_or_else(|| anyhow::anyhow!("no se pudo resolver la paleta del tema"))
}

/// Elige (sin aplicar) el fondo que usará el tema.
fn pick_theme_wallpaper(pkg: &ThemePackage) -> Option<PathBuf> {
    let wallpapers_dir = pkg.root.join("wallpapers");
    let exts = [
        "png", "jpg", "jpeg", "webp", "bmp", "gif", "mp4", "m4v", "webm", "mkv", "mov", "avi",
        "ogv",
    ];
    let files: Vec<PathBuf> = fs::read_dir(&wallpapers_dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .filter(|p| {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    if name.starts_with('.') {
                        return false;
                    }
                    p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| exts.contains(&e.to_lowercase().as_str()))
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    if files.is_empty() {
        return None;
    }
    let pick_random = || {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as usize)
            .unwrap_or(0);
        files[nanos % files.len()].clone()
    };
    Some(match pkg.manifest.wallpaper.as_deref() {
        Some("random") => pick_random(),
        Some(name) => {
            let p = wallpapers_dir.join(name);
            if p.is_file() {
                p
            } else {
                pick_random()
            }
        }
        None => {
            if let Some(dw) = &pkg.manifest.default_wallpaper {
                let p = wallpapers_dir.join(dw);
                if p.is_file() {
                    p
                } else {
                    pick_random()
                }
            } else {
                pick_random()
            }
        }
    })
}

/// Comprueba que las fuentes/iconos incluidos existan antes de aplicar.
fn validate_theme_assets(pkg: &ThemePackage) -> Result<()> {
    if let Some(font) = &pkg.manifest.font {
        if font.source == "bundled" && !pkg.root.join("fonts").is_dir() {
            anyhow::bail!(
                "el tema {} declara una fuente incluida pero falta {}",
                pkg.id,
                pkg.root.join("fonts").display()
            );
        }
    }
    if let Some(icons) = &pkg.manifest.icons {
        if icons.source == "bundled" && !pkg.root.join("icons").is_dir() {
            anyhow::bail!(
                "el tema {} declara iconos incluidos pero falta {}",
                pkg.id,
                pkg.root.join("icons").display()
            );
        }
    }
    Ok(())
}

/// Guarda el estado que `apply_package` puede modificar.
fn snapshot_theme_state(
    tx: &mut Transaction,
    pkg: &ThemePackage,
    system: &str,
    scheme_src: Option<&PathBuf>,
) -> Result<()> {
    let home = home()?;
    let config = home.join(".config");
    for rel in [
        "theme-engine/colors.rasi",
        "theme-engine/colors.css",
        "theme-engine/current",
        "wob/wob.ini",
        "kitty/theme.conf",
        "alacritty/colors.toml",
        "foot/colors-dark.ini",
        "mako/config",
        "walker/themes/mango-theme/style.css",
        "mango/config.toml",
        "mango/config.conf",
        "gtk-3.0/settings.ini",
        "gtk-4.0/settings.ini",
        "rofi/colors/matugen-wallpaper.rasi",
    ] {
        tx.snapshot_file(config.join(rel));
    }

    let state = home.join(".config/color-engine");
    for name in [
        "active",
        "tinty-theme",
        "last-wallpaper",
        "font-global",
        "icons-global",
    ] {
        tx.snapshot_file(state.join(name));
    }

    // Enlaces del tema anterior y del nuevo.
    tx.snapshot_file(home.join(".local/share/fonts/aspire/theme"));
    for link in crate::icons::theme_symlinks() {
        tx.snapshot_file(link);
    }
    if let Some(icons) = &pkg.manifest.icons {
        tx.snapshot_file(home.join(".local/share/icons").join(&icons.name));
    }

    if scheme_src.is_some() {
        tx.snapshot_file(
            home.join(".local/share/tinted-theming/tinty/custom-schemes")
                .join(system)
                .join(format!("aspire-{}.yaml", pkg.id)),
        );
    }

    tx.snapshot_gsetting("org.gnome.desktop.interface", "font-name");
    tx.snapshot_gsetting("org.gnome.desktop.interface", "icon-theme");
    Ok(())
}

/// Limpia los overrides del tema (fuentes/iconos enlazados) sin tocar
/// font-global/icons-global.
pub fn revert_theme_assets() {
    crate::fonts::revert();
    crate::icons::revert();
}

/// Normaliza un id de tema a partir del valor guardado en tinty-theme.
/// Acepta "base24-dracula" y "base24-aspire-dracula"; devuelve "dracula".
pub fn normalize_theme_id(value: &str) -> String {
    let after_system = value.split_once('-').map(|x| x.1).unwrap_or(value);
    after_system
        .strip_prefix("aspire-")
        .unwrap_or(after_system)
        .to_string()
}

/// Aplica un tema por su id (normalizado). Si no hay paquete, cae a esquema tinty suelto.
pub fn apply_theme_by_id(id: &str) -> Result<()> {
    let normalized = normalize_theme_id(id);
    if let Some(pkg) = find_theme(&normalized) {
        apply_package(&pkg)
    } else {
        crate::theme_engine::apply_tinty_scheme(id).map(|_| ())
    }
}

/// Compatibilidad: aplica un paquete ya cargado.
pub fn apply_theme(pkg: &ThemePackage) -> Result<()> {
    apply_package(pkg)
}

/// Reaplica las elecciones globales (fuentes/iconos) tras pasar a matugen.
/// Limpia overrides y restaura el tema de iconos GTK a icons-global (o Papirus).
pub fn revert_to_global() {
    crate::fonts::revert();
    crate::icons::revert_to_global();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_nothing_on_missing_roots() {
        // No debe panicar aunque no existan las raíces.
        let _ = discover_themes();
    }

    #[test]
    fn font_global_roundtrip() {
        // Usar un HOME temporal para no tocar el real.
        let tmp = std::env::temp_dir().join("aspire-themes-test");
        let _ = std::fs::create_dir_all(&tmp);
        std::env::set_var("HOME", &tmp);
        save_font_global("JetBrainsMono Nerd Font").unwrap();
        assert_eq!(font_global().as_deref(), Some("JetBrainsMono Nerd Font"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}


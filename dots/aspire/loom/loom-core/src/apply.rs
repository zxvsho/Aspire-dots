//! Aplicación de esquemas e historial.
//!
//! Loom no reimplementa la publicación: convierte la paleta al modelo de
//! `aspire-core` y deja que sea ese crate el que escriba plantillas, MangoWM,
//! terminales y recargas. Todo pasa por un [`Publisher`] inyectable para poder
//! probar el flujo sin tocar el escritorio real.

use crate::color::Rgb;
use crate::error::{LoomError, Result};
use crate::lookup;
use crate::scheme::Scheme;
use crate::store::{HistoryEntry, HistoryOrigin, Store};
use crate::tinty::Tinty;
use aspire_core::color_settings::{self, ColorSettings};
use aspire_core::theme_engine::{self, Palette};
use std::path::Path;
use std::time::Duration;

/// Origen del tema que se va a aplicar.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// Esquema instalado en tinty, por id (`base16-…`).
    Tinty(String),
    /// Paleta candidata/editada que aún no vive en tinty.
    Palette(Scheme),
}

impl Source {
    pub fn name(&self) -> String {
        match self {
            Self::Tinty(id) => id.clone(),
            Self::Palette(scheme) => scheme.name.clone(),
        }
    }

    fn origin(&self) -> HistoryOrigin {
        match self {
            Self::Tinty(id) => HistoryOrigin::Tinty { id: id.clone() },
            Self::Palette(scheme) => HistoryOrigin::Palette {
                yaml: scheme.to_tinty_yaml(),
            },
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Tinty(_) => "tinty",
            Self::Palette(_) => "paleta",
        }
    }
}

/// Opciones de aplicación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub dry_run: bool,
    /// Añadir la aplicación al historial. Se desactiva al reaplicar el tema
    /// actual (no es un cambio de tema).
    pub record: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            dry_run: false,
            record: true,
        }
    }
}

/// Resultado de una aplicación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyReport {
    pub name: String,
    pub origin: &'static str,
    pub dry_run: bool,
    pub steps: Vec<String>,
}

/// Publica un tema en el escritorio. La implementación real delega en
/// `aspire-core`; los tests usan una implementación falsa.
pub trait Publisher {
    fn publish_tinty(&self, id: &str) -> Result<()>;
    fn publish_palette(&self, scheme: &Scheme) -> Result<()>;
}

/// Publicador real: `aspire-core` es el único que escribe el tema.
#[derive(Debug, Default, Clone, Copy)]
pub struct AspirePublisher;

impl Publisher for AspirePublisher {
    fn publish_tinty(&self, id: &str) -> Result<()> {
        theme_engine::apply_tinty_scheme(id)
            .map(|_| ())
            .map_err(|error| LoomError::Engine(error.to_string()))
    }

    fn publish_palette(&self, scheme: &Scheme) -> Result<()> {
        let palette = to_palette(scheme)?;
        theme_engine::apply_tinty_palette(&palette)
            .map(|_| ())
            .map_err(|error| LoomError::Engine(error.to_string()))
    }
}

fn to_palette(scheme: &Scheme) -> Result<Palette> {
    scheme.validate()?;
    Palette::from_tinty_slots(&scheme.hex_map())
        .ok_or_else(|| LoomError::InvalidPalette("Aspire no pudo construir la paleta".into()))
}

pub fn apply_wallpaper(path: &Path, dry_run: bool) -> Result<ApplyReport> {
    let path = path
        .canonicalize()
        .map_err(|error| LoomError::NotFound(format!("{}: {error}", path.display())))?;
    let name = path.to_str().filter(|_| path.is_file()).ok_or_else(|| {
        LoomError::Usage("Selecciona un archivo de imagen con una ruta UTF-8".into())
    })?;
    if !dry_run {
        let output = crate::process::run_command(
            "aspire-bg",
            &["--wallpaper", name, "--no-colors", "--no-post-command"],
            Duration::from_secs(20),
        )?;
        if !output.success() {
            return Err(LoomError::Engine(format!(
                "aspire-bg terminó con código {}: {}",
                output.status,
                output.stderr_tail(6)
            )));
        }
    }
    Ok(ApplyReport {
        name: name.into(),
        origin: "fondo",
        dry_run,
        steps: vec![format!(
            "{}: {name}",
            if dry_run {
                "simulado: aplicar fondo"
            } else {
                "fondo aplicado"
            }
        )],
    })
}

pub fn apply_borders(scheme: &Scheme, dry_run: bool) -> Result<ApplyReport> {
    let mut palette = to_palette(scheme)?;
    ColorSettings::load()
        .and_then(|settings| settings.apply_overrides(&mut palette))
        .map_err(engine_error)?;
    if !dry_run {
        theme_engine::apply_mango_borders(&palette).map_err(engine_error)?;
        let output = crate::process::run_command(
            "mmsg",
            &["dispatch", "reload_config"],
            Duration::from_secs(5),
        )?;
        if !output.success() {
            return Err(LoomError::Engine(format!(
                "Bordes guardados; MangoWM no recargó: {}",
                output.stderr_tail(6)
            )));
        }
    }
    Ok(ApplyReport {
        name: scheme.name.clone(),
        origin: "bordes",
        dry_run,
        steps: vec![if dry_run {
            "simulado: aplicar bordes de MangoWM"
        } else {
            "bordes de MangoWM aplicados"
        }
        .into()],
    })
}

/// Publica la paleta y sus bordes con Aspire, con un fondo opcional.
pub fn apply_desktop(
    source: &Source,
    options: Options,
    store: &Store,
    wallpaper: Option<&Path>,
) -> Result<ApplyReport> {
    let Some(wallpaper) = wallpaper else {
        return apply(source, options, store);
    };
    if options.dry_run {
        let mut report = apply(source, options, store)?;
        report.steps.extend(apply_wallpaper(wallpaper, true)?.steps);
        return Ok(report);
    }
    let _lock = crate::store::lock_file(&store.paths().data.join("desktop.lock"))?;
    apply_desktop_locked(source, options, store, wallpaper)
}

fn apply_desktop_locked(
    source: &Source,
    options: Options,
    store: &Store,
    wallpaper: &Path,
) -> Result<ApplyReport> {
    let scheme = match source {
        Source::Palette(scheme) => scheme.clone(),
        Source::Tinty(id) => Tinty::new().scheme(id)?,
    };
    to_palette(&scheme)?;
    let previous = theme_engine::last_wallpaper();
    let wallpaper_report = apply_wallpaper(wallpaper, false)?;
    let mut report = match apply_with(
        &AspirePublisher,
        source,
        Options {
            record: false,
            ..options
        },
        store,
    ) {
        Ok(report) => report,
        Err(error) => {
            let rollback = previous
                .as_deref()
                .map(|path| apply_wallpaper(path, false))
                .transpose();
            return Err(match rollback {
                Ok(Some(_)) => error,
                Ok(None) => LoomError::Engine(format!("Fondo aplicado; la paleta falló ({error}) y no había un fondo anterior registrado")),
                Err(rollback) => LoomError::Engine(format!("Falló la paleta ({error}) y la restauración del fondo ({rollback})")),
            });
        }
    };
    report.steps.extend(wallpaper_report.steps);
    if options.record {
        store.push_history(HistoryEntry {
            timestamp: Store::now(),
            name: source.name(),
            origin: HistoryOrigin::Desktop {
                yaml: scheme.to_tinty_yaml(),
                wallpaper: wallpaper_report.name.into(),
                previous_wallpaper: previous,
            },
        })?;
        report.steps.push("historial actualizado".into());
    }
    Ok(report)
}

/// Aplica un tema con el publicador real y lo registra en el historial.
pub fn apply(source: &Source, options: Options, store: &Store) -> Result<ApplyReport> {
    let _lock = (!options.dry_run)
        .then(|| crate::store::lock_file(&store.paths().data.join("desktop.lock")))
        .transpose()?;
    apply_with(&AspirePublisher, source, options, store)
}

/// Aplica un tema con un publicador inyectable.
pub fn apply_with(
    publisher: &dyn Publisher,
    source: &Source,
    options: Options,
    store: &Store,
) -> Result<ApplyReport> {
    if let Source::Palette(scheme) = source {
        scheme.validate()?;
    }

    let mut steps = Vec::new();
    if options.dry_run {
        steps.push(format!(
            "simulado: publicar {} `{}`",
            source.kind(),
            source.name()
        ));
    } else {
        match source {
            Source::Tinty(id) => publisher.publish_tinty(id)?,
            Source::Palette(scheme) => publisher.publish_palette(scheme)?,
        }
        steps.push(format!("publicado {} `{}`", source.kind(), source.name()));

        if options.record {
            store.push_history(HistoryEntry {
                timestamp: Store::now(),
                name: source.name(),
                origin: source.origin(),
            })?;
            steps.push("historial actualizado".to_string());
        }
    }

    Ok(ApplyReport {
        name: source.name(),
        origin: source.kind(),
        dry_run: options.dry_run,
        steps,
    })
}

/// Reaplica el tema activo (último aplicado o el actual de tinty) sin añadirlo
/// de nuevo al historial.
pub fn apply_current(tinty: &Tinty, options: Options, store: &Store) -> Result<ApplyReport> {
    apply_current_with(&AspirePublisher, tinty, options, store)
}

/// Como [`apply_current`] pero con un publicador inyectable.
pub fn apply_current_with(
    publisher: &dyn Publisher,
    tinty: &Tinty,
    options: Options,
    store: &Store,
) -> Result<ApplyReport> {
    let current = lookup::current(tinty, store)?.ok_or_else(|| {
        LoomError::NotFound(
            "no hay un tema activo; elige uno con `loom theme use <tema>`".to_string(),
        )
    })?;
    if options.dry_run {
        // Un dry-run debe detectar un esquema que ya no existe, sin escribir.
        current.theme.load(tinty)?;
    }
    let source = match current.theme {
        lookup::ThemeRef::Tinty(id) => Source::Tinty(id),
        lookup::ThemeRef::Own(scheme) => Source::Palette(scheme),
    };
    apply_with(publisher, &source, options, store)
}

/// Vuelve al tema anterior (`steps_back = 1`) reaplicándolo.
pub fn revert(steps_back: usize, store: &Store) -> Result<ApplyReport> {
    let _lock = crate::store::lock_file(&store.paths().data.join("desktop.lock"))?;
    let history = store.history();
    let target = store.revert_target(steps_back)?;
    let wallpaper = match &target.origin {
        HistoryOrigin::Desktop { wallpaper, .. } => Some(wallpaper.as_path()),
        _ => history
            .iter()
            .rev()
            .take(steps_back)
            .filter_map(|entry| match &entry.origin {
                HistoryOrigin::Desktop {
                    previous_wallpaper, ..
                } => Some(previous_wallpaper.as_deref()),
                _ => None,
            })
            .next_back()
            .flatten(),
    };
    if let Some(wallpaper) = wallpaper {
        let source = match lookup::ThemeRef::from_origin(&target.origin)? {
            lookup::ThemeRef::Tinty(id) => Source::Tinty(id),
            lookup::ThemeRef::Own(scheme) => Source::Palette(scheme),
        };
        return apply_desktop_locked(&source, Options::default(), store, wallpaper);
    }
    revert_with(&AspirePublisher, steps_back, store)
}

/// Como [`revert`] pero con un publicador inyectable.
pub fn revert_with(
    publisher: &dyn Publisher,
    steps_back: usize,
    store: &Store,
) -> Result<ApplyReport> {
    let target = store.revert_target(steps_back)?;
    let source = match target.origin {
        HistoryOrigin::Tinty { id } => Source::Tinty(id),
        HistoryOrigin::Palette { yaml } | HistoryOrigin::Desktop { yaml, .. } => {
            Source::Palette(Scheme::from_tinty_yaml(&yaml)?)
        }
    };
    apply_with(publisher, &source, Options::default(), store)
}

/// Overrides de rol activos en el motor de temas.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Overrides {
    pub semantic: Vec<(String, String)>,
    pub ansi: Vec<(String, String)>,
}

/// Lee los overrides que `aspire-core` aplicará en la próxima publicación.
pub fn color_overrides() -> Result<Overrides> {
    let settings = ColorSettings::load().map_err(engine_error)?;
    let overrides = settings.overrides;
    let mut semantic = Vec::new();
    for (role, value) in [
        ("background", overrides.background),
        ("background_alt", overrides.background_alt),
        ("foreground", overrides.foreground),
        ("selected", overrides.selected),
        ("selectedtext", overrides.selectedtext),
        ("active", overrides.active),
        ("urgent", overrides.urgent),
        ("focus", overrides.focus),
    ] {
        if let Some(value) = value {
            semantic.push((role.to_string(), value));
        }
    }
    let mut ansi = overrides
        .ansi
        .into_iter()
        .collect::<Vec<(String, String)>>();
    ansi.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(Overrides { semantic, ansi })
}

/// Fija un override de rol (`background`, `foreground`, `active`, `urgent`,
/// `selected`, `selectedtext`, `focus`, `color0`…`color15`).
pub fn set_color_override(role: &str, color: Rgb) -> Result<()> {
    color_settings::validate_role(role)
        .map_err(|error| LoomError::InvalidPalette(error.to_string()))?;
    let mut settings = ColorSettings::load().map_err(engine_error)?;
    let value = color.css_hex();
    match role {
        "background" => settings.overrides.background = Some(value),
        "background_alt" => settings.overrides.background_alt = Some(value),
        "foreground" => settings.overrides.foreground = Some(value),
        "selected" => settings.overrides.selected = Some(value),
        "selectedtext" => settings.overrides.selectedtext = Some(value),
        "active" => settings.overrides.active = Some(value),
        "urgent" => settings.overrides.urgent = Some(value),
        "focus" => settings.overrides.focus = Some(value),
        ansi if ansi.starts_with("color") => {
            settings.overrides.ansi.insert(ansi.to_string(), value);
        }
        other => {
            return Err(LoomError::InvalidPalette(format!(
                "rol desconocido: {other}"
            )));
        }
    }
    settings.save().map_err(engine_error)
}

pub use aspire_core::color_settings::ApplicationTargets;

pub fn application_targets() -> Result<ApplicationTargets> {
    ColorSettings::load()
        .map(|settings| settings.applications)
        .map_err(engine_error)
}

pub fn set_application_target(target: &str, enabled: bool) -> Result<()> {
    let mut settings = ColorSettings::load().map_err(engine_error)?;
    settings
        .applications
        .set(target, enabled)
        .map_err(|error| LoomError::Usage(error.to_string()))?;
    settings.save().map_err(engine_error)
}

pub fn template_overrides() -> Result<Vec<(String, [String; 16])>> {
    let settings = ColorSettings::load().map_err(engine_error)?;
    let outputs = theme_engine::template_outputs().map_err(engine_error)?;
    Ok(outputs
        .into_iter()
        .map(|name| {
            let overrides = settings.template_ansi.get(&name);
            let colors = std::array::from_fn(|index| {
                overrides
                    .and_then(|colors| colors.get(&format!("color{index}")))
                    .cloned()
                    .unwrap_or_default()
            });
            (name, colors)
        })
        .collect())
}

pub fn set_template_override(template: &str, index: usize, color: Option<Rgb>) -> Result<()> {
    if index >= 16
        || !theme_engine::template_outputs()
            .map_err(engine_error)?
            .iter()
            .any(|name| name == template)
    {
        return Err(LoomError::Usage(
            "Indica una plantilla de Aspire y un índice ANSI de 0 a 15".into(),
        ));
    }
    let mut settings = ColorSettings::load().map_err(engine_error)?;
    let key = format!("color{index}");
    if let Some(color) = color {
        settings
            .template_ansi
            .entry(template.into())
            .or_default()
            .insert(key, color.css_hex());
    } else if let Some(roles) = settings.template_ansi.get_mut(template) {
        roles.remove(&key);
        if roles.is_empty() {
            settings.template_ansi.remove(template);
        }
    }
    settings.save().map_err(engine_error)
}

fn engine_error(error: impl std::fmt::Display) -> LoomError {
    LoomError::Engine(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;
    use crate::scheme::{System, Variant};
    use crate::store::Paths;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct FakePublisher {
        calls: RefCell<Vec<String>>,
    }

    impl Publisher for FakePublisher {
        fn publish_tinty(&self, id: &str) -> Result<()> {
            self.calls.borrow_mut().push(format!("tinty:{id}"));
            Ok(())
        }

        fn publish_palette(&self, scheme: &Scheme) -> Result<()> {
            self.calls
                .borrow_mut()
                .push(format!("paleta:{}", scheme.slug));
            Ok(())
        }
    }

    fn scheme() -> Scheme {
        let mut colors = BTreeMap::new();
        for slot in System::Base16.slots() {
            colors.insert((*slot).to_string(), Rgb::new(0x10, 0x20, 0x30));
        }
        Scheme {
            name: "Candidata".to_string(),
            slug: "candidata".to_string(),
            author: "Loom".to_string(),
            description: String::new(),
            system: System::Base16,
            variant: Variant::Dark,
            colors,
        }
    }

    fn store() -> (tempfile::TempDir, Store) {
        let directory = tempfile::tempdir().expect("tempdir");
        let store = Store::with_paths(Paths::at(directory.path()));
        (directory, store)
    }

    #[test]
    fn applies_tinty_scheme_and_records_history() {
        let (directory, store) = store();
        let publisher = FakePublisher::default();
        let report = apply_with(
            &publisher,
            &Source::Tinty("base16-prueba".to_string()),
            Options::default(),
            &store,
        )
        .expect("aplicar");

        assert_eq!(report.origin, "tinty");
        assert_eq!(publisher.calls.borrow().as_slice(), ["tinty:base16-prueba"]);
        let history = store.history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].name, "base16-prueba");
        drop(directory);
    }

    #[test]
    fn applies_palette_and_stores_a_snapshot() {
        let (directory, store) = store();
        let publisher = FakePublisher::default();
        apply_with(
            &publisher,
            &Source::Palette(scheme()),
            Options::default(),
            &store,
        )
        .expect("aplicar paleta");

        assert_eq!(publisher.calls.borrow().as_slice(), ["paleta:candidata"]);
        let history = store.history();
        assert_eq!(history.len(), 1);
        assert!(matches!(history[0].origin, HistoryOrigin::Palette { .. }));
        drop(directory);
    }

    #[test]
    fn dry_run_does_not_publish_or_record() {
        let (directory, store) = store();
        let publisher = FakePublisher::default();
        let report = apply_with(
            &publisher,
            &Source::Tinty("base16-prueba".to_string()),
            Options {
                dry_run: true,
                record: true,
            },
            &store,
        )
        .expect("simular");

        assert!(report.dry_run);
        assert!(publisher.calls.borrow().is_empty());
        assert!(store.history().is_empty());
        drop(directory);
    }

    #[test]
    fn invalid_palette_is_rejected_before_publishing() {
        let (directory, store) = store();
        let publisher = FakePublisher::default();
        let mut invalid = scheme();
        invalid.colors.remove("base05");

        let error = apply_with(
            &publisher,
            &Source::Palette(invalid),
            Options::default(),
            &store,
        )
        .expect_err("debe fallar");
        assert!(matches!(error, LoomError::InvalidScheme(_)));
        assert!(publisher.calls.borrow().is_empty());
        assert!(store.history().is_empty());
        drop(directory);
    }

    #[test]
    fn revert_reapplies_the_previous_theme() {
        let (directory, store) = store();
        let publisher = FakePublisher::default();
        for id in ["base16-a", "base16-b"] {
            apply_with(
                &publisher,
                &Source::Tinty(id.to_string()),
                Options::default(),
                &store,
            )
            .expect("aplicar");
        }

        revert_with(&publisher, 1, &store).expect("revertir");
        assert_eq!(
            publisher.calls.borrow().as_slice(),
            ["tinty:base16-a", "tinty:base16-b", "tinty:base16-a"]
        );
        assert_eq!(store.history().len(), 3);
        drop(directory);
    }

    #[test]
    fn apply_current_republishes_without_recording() {
        let (directory, store) = store();
        let publisher = FakePublisher::default();
        for id in ["base16-a", "base16-b"] {
            store
                .push_history(HistoryEntry {
                    timestamp: 1,
                    name: id.to_string(),
                    origin: HistoryOrigin::Tinty { id: id.to_string() },
                })
                .expect("historial");
        }

        let tinty = Tinty::with_program("/bin/false");
        let report = apply_current_with(
            &publisher,
            &tinty,
            Options {
                dry_run: false,
                record: false,
            },
            &store,
        )
        .expect("reaplicar");

        assert_eq!(report.name, "base16-b");
        assert_eq!(publisher.calls.borrow().as_slice(), ["tinty:base16-b"]);
        assert_eq!(store.history().len(), 2);
        drop(directory);
    }

    #[test]
    fn revert_without_history_fails() {
        let (directory, store) = store();
        let publisher = FakePublisher::default();
        assert!(matches!(
            revert_with(&publisher, 1, &store),
            Err(LoomError::NotFound(_))
        ));
        drop(directory);
    }
}

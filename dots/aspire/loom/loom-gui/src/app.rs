use crate::catalog::{self, Catalog};
use crate::thumbnail;
use crate::{LoomTokens, MainWindow};
use loom_core::apply::{self, ApplicationTargets};
use loom_core::color::{contrast_ratio, Rgb};
use loom_core::extract::{
    self, adjust_scheme, AdjustOptions, Algorithm, Candidate, ExtractOptions, Mode, Practical,
    Style,
};
use loom_core::scheme::{Scheme, System, Variant, BASE24_SLOTS};
use loom_core::store::{loom_theme_slug, Favorites, Store};
use loom_core::wallhaven::{self, Client, Wallpaper};
use slint::{ComponentHandle, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const DEBOUNCE: Duration = Duration::from_millis(100);
const NEUTRAL: [i32; 12] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 100];
const PAGE_SIZE: usize = 12;

pub(crate) enum Action {
    Ui(i32),
    Search(String),
    HexEdit(String),
    Save(String),
    Channel(usize, i32),
    SelectLocal(usize),
    SelectTheme(usize),
    Favorite(bool, usize, bool),
    TemplateOverride(String, usize, bool),
    ThemeChanged(crate::theme::Chrome),
    WorkerDone(u64, WorkerEvent),
    FrameConsumed,
    Shutdown,
}

enum Work {
    WallSearch(wallhaven::Search, u32, Option<String>),
    WallThumb(usize, Wallpaper),
    WallOpen(Wallpaper),
    LoadCatalog,
    LoadFolder(PathBuf, u8),
    SortLocal(Vec<PathBuf>, u8),
    LoadThumbnails(Vec<(usize, PathBuf)>),
    SelectImage(PathBuf),
    OpenDialog(DialogKind),
    Adjust(Scheme, AdjustOptions),
    Extract(PathBuf, ExtractOptions),
    Output(Scheme, AdjustOptions, BTreeMap<String, Rgb>, Output),
    LoadTheme(String, bool),
    ToggleFavorite(Favorite),
    Wallpaper(PathBuf),
    Revert,
    Import(PathBuf),
    Settings(Option<SettingsEdit>),
}

enum SettingsEdit {
    Target(&'static str, bool),
    Template(String, usize, Option<Rgb>),
}

pub(crate) struct Settings {
    targets: ApplicationTargets,
    templates: Vec<(String, [String; 16])>,
}

enum Favorite {
    Theme(String),
    Wallpaper(PathBuf),
}

enum Output {
    Save(String),
    Export(PathBuf),
    Apply(Option<PathBuf>),
    Borders,
    Live,
}

#[derive(Clone, Copy)]
pub(crate) enum DialogKind {
    Folder,
    Image,
    Import,
    Export,
}

pub(crate) enum WorkerEvent {
    WallSearch(Result<wallhaven::Page, String>),
    WallThumb(usize, Option<SharedPixelBuffer<Rgb8Pixel>>),
    Catalog(Result<Catalog, String>),
    Folder(PathBuf, Result<Vec<PathBuf>, String>),
    SortedImages(Vec<PathBuf>),
    Thumbnails(Vec<(usize, Result<SharedPixelBuffer<Rgb8Pixel>, String>)>),
    Image(Result<(PathBuf, SharedPixelBuffer<Rgb8Pixel>, String), String>),
    Dialog(DialogKind, Result<Option<PathBuf>, String>),
    Adjust(Result<Scheme, String>),
    Extract(Result<Vec<Candidate>, String>),
    Saved(Result<Scheme, String>),
    Imported(Result<Scheme, String>),
    Exported(Result<PathBuf, String>),
    Applied(Result<String, String>),
    Theme(Result<Scheme, String>),
    Favorites(Result<(Favorites, bool), String>),
    Settings(Result<Settings, String>, bool),
}

struct Job {
    id: u64,
    work: Work,
}

struct WorkerPool {
    queue: Arc<(Mutex<Option<VecDeque<Job>>>, Condvar)>,
    threads: Vec<JoinHandle<()>>,
}

impl WorkerPool {
    fn new(result_tx: Sender<Action>) -> Self {
        let queue = Arc::new((Mutex::new(Some(VecDeque::<Job>::new())), Condvar::new()));
        let mut threads = Vec::new();
        for _ in 0..2 {
            let queue = queue.clone();
            let result_tx = result_tx.clone();
            threads.push(thread::spawn(move || {
                let client = Client::default();
                loop {
                    let mut guard = queue.0.lock().unwrap();
                    let job = loop {
                        let Some(jobs) = guard.as_mut() else { return };
                        if let Some(job) = jobs.pop_front() {
                            break job;
                        }
                        guard = queue.1.wait(guard).unwrap();
                    };
                    drop(guard);
                    let event = execute(job.work, &client);
                    if result_tx.send(Action::WorkerDone(job.id, event)).is_err() {
                        break;
                    }
                }
            }));
        }
        Self { queue, threads }
    }

    fn submit(&mut self, job: Job) -> bool {
        let mut guard = self.queue.0.lock().unwrap();
        let Some(jobs) = guard.as_mut() else {
            return false;
        };
        if matches!(
            job.work,
            Work::LoadThumbnails(_)
                | Work::SelectImage(_)
                | Work::Adjust(..)
                | Work::SortLocal(..)
                | Work::LoadTheme(..)
                | Work::WallThumb(..)
        ) {
            jobs.retain(|old| {
                std::mem::discriminant(&old.work) != std::mem::discriminant(&job.work)
            });
        }
        jobs.push_back(job);
        self.queue.1.notify_one();
        true
    }

    fn shutdown(self) {
        self.queue.0.lock().unwrap().take();
        self.queue.1.notify_all();
        for thread in self.threads {
            if thread.join().is_err() {
                eprintln!("[loom-gui] worker thread panicked");
            }
        }
    }
}

fn execute(work: Work, client: &Client) -> WorkerEvent {
    match work {
        Work::WallSearch(filters, page, seed) => {
            WorkerEvent::WallSearch(client.search(&filters, page, seed.as_deref()))
        }
        Work::WallThumb(i, item) => WorkerEvent::WallThumb(
            i,
            Store::new()
                .ok()
                .and_then(|store| client.image(&item, false, &store).ok())
                .and_then(|path| thumbnail::load(&path).ok()),
        ),
        Work::WallOpen(item) => WorkerEvent::Image(
            Store::new()
                .map_err(|e| e.to_string())
                .and_then(|store| client.image(&item, true, &store))
                .and_then(|path| {
                    thumbnail::preview(&path).map(|(image, meta)| (path, image, meta))
                }),
        ),
        Work::LoadCatalog => WorkerEvent::Catalog(catalog::load()),
        Work::LoadFolder(path, mode) => {
            let result = catalog::list_images(&path).map(|mut paths| {
                catalog::sort_images(&mut paths, mode);
                paths
            });
            WorkerEvent::Folder(path, result)
        }
        Work::SortLocal(mut paths, mode) => {
            catalog::sort_images(&mut paths, mode);
            WorkerEvent::SortedImages(paths)
        }
        Work::LoadThumbnails(paths) => WorkerEvent::Thumbnails(
            paths
                .into_iter()
                .map(|(index, path)| (index, thumbnail::load(&path)))
                .collect(),
        ),
        Work::SelectImage(path) => {
            let result = thumbnail::preview(&path).map(|(image, meta)| (path, image, meta));
            WorkerEvent::Image(result)
        }
        Work::OpenDialog(kind) => WorkerEvent::Dialog(kind, open_dialog(kind)),
        Work::Adjust(scheme, options) => {
            WorkerEvent::Adjust(adjust_scheme(&scheme, &options).map_err(|error| error.to_string()))
        }
        Work::Extract(path, options) => WorkerEvent::Extract(
            extract::extract_from_path(&path, options)
                .map(|result| result.candidates)
                .map_err(|error| error.to_string()),
        ),
        Work::Output(base, options, overrides, output) => {
            let scheme = adjust_scheme(&base, &options).map(|mut scheme| {
                scheme.colors.extend(overrides);
                scheme
            });
            match output {
                Output::Save(name) => WorkerEvent::Saved(
                    scheme
                        .and_then(|mut scheme| {
                            if !name.trim().is_empty() {
                                scheme.name = name.trim().to_string();
                            }
                            scheme.slug = loom_theme_slug(&scheme.name)?;
                            Store::new()?.create_theme(&scheme)?;
                            Ok(scheme)
                        })
                        .map_err(|error| error.to_string()),
                ),
                Output::Export(path) => WorkerEvent::Exported(
                    scheme
                        .and_then(|scheme| Store::export_candidate(&scheme, &path))
                        .map(|_| path)
                        .map_err(|error| error.to_string()),
                ),
                Output::Borders => WorkerEvent::Applied(
                    scheme
                        .and_then(|scheme| loom_core::apply::apply_borders(&scheme, false))
                        .map(|_| "Bordes de MangoWM aplicados".into())
                        .map_err(|error| error.to_string()),
                ),
                Output::Apply(_) | Output::Live => WorkerEvent::Applied(
                    scheme
                        .and_then(|scheme| {
                            let wallpaper = match &output {
                                Output::Apply(path) => path.as_deref(),
                                _ => None,
                            };
                            loom_core::apply::apply_desktop(
                                &loom_core::apply::Source::Palette(scheme),
                                loom_core::apply::Options {
                                    dry_run: false,
                                    record: !matches!(output, Output::Live),
                                },
                                &Store::new()?,
                                wallpaper,
                            )
                        })
                        .map(|report| {
                            format!(
                                "{}: {}",
                                if matches!(&output, Output::Apply(Some(_))) {
                                    "Tema y fondo aplicados"
                                } else {
                                    "Paleta aplicada"
                                },
                                report.name
                            )
                        })
                        .map_err(|error| error.to_string()),
                ),
            }
        }
        Work::LoadTheme(id, own) => WorkerEvent::Theme(
            if own {
                Store::new().and_then(|store| store.load_theme(&id))
            } else {
                loom_core::tinty::Tinty::new().scheme(&id)
            }
            .and_then(|scheme| extract::into_base24(scheme, Practical::Faithful))
            .map_err(|error| error.to_string()),
        ),
        Work::Import(path) => WorkerEvent::Imported(
            Store::new()
                .and_then(|store| store.import_theme(&path))
                .map_err(|error| error.to_string()),
        ),
        Work::ToggleFavorite(favorite) => WorkerEvent::Favorites(
            Store::new()
                .and_then(|store| {
                    let added = match favorite {
                        Favorite::Theme(id) => store.toggle_favorite_scheme(&id),
                        Favorite::Wallpaper(path) => store.toggle_favorite_wallpaper(&path),
                    }?;
                    Ok((store.favorites(), added))
                })
                .map_err(|error| error.to_string()),
        ),
        Work::Wallpaper(path) => WorkerEvent::Applied(
            loom_core::apply::apply_wallpaper(&path, false)
                .map(|_| "Fondo actualizado".into())
                .map_err(|error| error.to_string()),
        ),
        Work::Revert => WorkerEvent::Applied(
            Store::new()
                .and_then(|store| loom_core::apply::revert(1, &store))
                .map(|report| format!("Restaurado: {}", report.name))
                .map_err(|error| error.to_string()),
        ),
        Work::Settings(edit) => {
            let changed = edit.is_some();
            let result = (|| {
                match edit {
                    Some(SettingsEdit::Target(target, enabled)) => {
                        apply::set_application_target(target, enabled)?
                    }
                    Some(SettingsEdit::Template(output, index, color)) => {
                        apply::set_template_override(&output, index, color)?
                    }
                    None => {}
                }
                Ok(Settings {
                    targets: apply::application_targets()?,
                    templates: apply::template_overrides()?,
                })
            })();
            WorkerEvent::Settings(
                result.map_err(|error: loom_core::error::LoomError| error.to_string()),
                changed,
            )
        }
    }
}

fn open_dialog(kind: DialogKind) -> Result<Option<PathBuf>, String> {
    let mut args = vec!["--file-selection"];
    match kind {
        DialogKind::Folder => args.extend(["--directory", "--title=Seleccionar carpeta de fondos"]),
        DialogKind::Image => args.extend(["--title=Seleccionar imagen", "--file-filter=Imágenes | *.png *.jpg *.jpeg *.webp *.bmp *.gif *.PNG *.JPG *.JPEG *.WEBP *.BMP *.GIF"]),
        DialogKind::Import => args.extend(["--title=Importar tema YAML", "--file-filter=Temas YAML | *.yaml *.yml"]),
        DialogKind::Export => args.extend(["--save", "--title=Exportar paleta Base24", "--filename=paleta.yaml"]),
    }
    let output = loom_core::process::run_command("zenity", &args, Duration::from_secs(120))
        .map_err(|error| error.to_string())?;
    if output.status == 1 {
        return Ok(None);
    }
    if !output.success() {
        return Err(output.stderr_tail(8));
    }
    let selected = output.stdout.trim();
    if selected.is_empty() {
        return Ok(None);
    }
    Ok(Some(PathBuf::from(selected)))
}

struct AppState {
    wall_filters: wallhaven::Search,
    wall_query: String,
    wall_applied: wallhaven::Search,
    wall_page: Option<wallhaven::Page>,
    wall_images: Vec<Option<SharedPixelBuffer<Rgb8Pixel>>>,
    wall_search: Option<u64>,
    wall_thumb: Option<u64>,
    wall_error: String,
    action_count: i32,
    view: i32,
    selected_slot: usize,
    inspector_open: bool,
    live: bool,
    targets_visible: bool,
    loading: bool,
    dialog_open: bool,
    show_all_sliders: bool,
    status: String,
    tinty_version: String,
    query: String,
    theme_filter: u8,
    local_sort: u8,
    catalog: Option<Catalog>,
    filtered_themes: Vec<usize>,
    filtered_images: Vec<usize>,
    local_thumbnails: Vec<Option<SharedPixelBuffer<Rgb8Pixel>>>,
    thumbnails_loaded: bool,
    thumbnail_task: u64,
    local_task: u64,
    page: usize,
    selected_image: Option<(PathBuf, SharedPixelBuffer<Rgb8Pixel>, String)>,
    base_palette: Scheme,
    palette: Scheme,
    sliders: [i32; 12],
    options: ExtractOptions,
    candidates: Vec<Candidate>,
    selected_candidate: Option<usize>,
    overrides: BTreeMap<String, Rgb>,
    extract_task: Option<u64>,
    saving: bool,
    favorite_pending: bool,
    settings: Option<Settings>,
    settings_pending: bool,
    channel_space: usize,
    recent: Vec<Rgb>,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    palette_task: u64,
    revision: u64,
    image_task: u64,
    next_task: u64,
    chrome: crate::theme::Chrome,
}

#[derive(Clone, PartialEq)]
struct Edit {
    base: Scheme,
    overrides: BTreeMap<String, Rgb>,
    sliders: [i32; 12],
    candidate: Option<usize>,
}

impl AppState {
    fn new() -> Self {
        let palette = seed_palette();
        Self {
            wall_filters: wallhaven::Search {
                categories: 7,
                ..Default::default()
            },
            wall_applied: Default::default(),
            wall_query: String::new(),
            wall_page: None,
            wall_images: Vec::new(),
            wall_search: None,
            wall_thumb: None,
            wall_error: String::new(),
            action_count: 0,
            view: 0,
            selected_slot: 0,
            inspector_open: false,
            live: false,
            targets_visible: true,
            loading: true,
            dialog_open: false,
            show_all_sliders: false,
            status: String::from("Cargando temas y fondos…"),
            tinty_version: String::from("tinty no encontrado"),
            query: String::new(),
            theme_filter: 0,
            local_sort: 0,
            catalog: None,
            filtered_themes: Vec::new(),
            filtered_images: Vec::new(),
            local_thumbnails: Vec::new(),
            thumbnails_loaded: false,
            thumbnail_task: 0,
            local_task: 0,
            page: 0,
            selected_image: None,
            base_palette: palette.clone(),
            palette,
            sliders: NEUTRAL,
            options: ExtractOptions::default(),
            candidates: Vec::new(),
            selected_candidate: None,
            overrides: BTreeMap::new(),
            extract_task: None,
            saving: false,
            favorite_pending: false,
            settings: None,
            settings_pending: true,
            channel_space: 0,
            recent: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            palette_task: 0,
            revision: 0,
            image_task: 0,
            next_task: 0,
            chrome: crate::theme::from_colors(&Default::default()),
        }
    }

    fn task(&mut self, work: Work) -> Job {
        self.next_task = self.next_task.wrapping_add(1);
        Job {
            id: self.next_task,
            work,
        }
    }

    fn refresh_lists(&mut self) {
        self.page = 0;
        self.filtered_themes.clear();
        self.filtered_images.clear();
        let Some(catalog) = &self.catalog else {
            return;
        };
        let query = self.query.to_ascii_lowercase();
        for (index, theme) in catalog.themes.iter().enumerate() {
            let variant_matches = match self.theme_filter {
                1 => theme.variant == Variant::Dark,
                2 => theme.variant == Variant::Light,
                _ => true,
            };
            let text = format!("{} {} {}", theme.name, theme.id, theme.system).to_ascii_lowercase();
            if variant_matches && text.contains(&query) {
                self.filtered_themes.push(index);
            }
        }
        for (index, path) in catalog.local_paths.iter().enumerate() {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if name.contains(&query) {
                self.filtered_images.push(index);
            }
        }
    }

    fn slider_changed(&mut self, index: usize, value: i32) {
        self.remember();
        if let Some(slider) = self.sliders.get_mut(index) {
            *slider = if index == 11 {
                (value * 10).clamp(50, 200)
            } else {
                value.clamp(-100, 100)
            };
        }
    }

    fn adjust_options(&self) -> AdjustOptions {
        AdjustOptions {
            vibrance: self.sliders[0] as f32,
            saturation: self.sliders[1] as f32,
            contrast: self.sliders[2] as f32,
            lightness: self.sliders[3] as f32,
            shadows: self.sliders[4] as f32,
            highlights: self.sliders[5] as f32,
            hue: self.sliders[6] as f32,
            temperature: self.sliders[7] as f32,
            tint: self.sliders[8] as f32,
            black_point: self.sliders[9] as f32,
            white_point: self.sliders[10] as f32,
            gamma: Some(self.sliders[11] as f32 / 100.0),
        }
    }

    fn replace_palette(&mut self, scheme: Scheme) {
        self.revision = self.revision.wrapping_add(1);
        self.selected_slot = self.selected_slot.min(scheme.system.slots().len() - 1);
        self.base_palette = scheme.clone();
        self.palette = scheme;
        self.palette_task = 0;
        self.overrides.clear();
        self.sliders = NEUTRAL;
    }

    fn select_candidate(&mut self, index: usize) {
        if let Some(candidate) = self.candidates.get(index) {
            self.replace_palette(candidate.scheme.clone());
            self.selected_candidate = Some(index);
        }
    }

    fn selected_color(&self) -> Option<Rgb> {
        self.palette
            .get(self.palette.system.slots().get(self.selected_slot)?)
    }

    fn edit_selected(&mut self, color: Rgb) {
        if self.selected_color() == Some(color) {
            return;
        }
        self.remember();
        if let Some(&slot) = self.palette.system.slots().get(self.selected_slot) {
            self.overrides.insert(slot.into(), color);
            self.palette.colors.insert(slot.into(), color);
            self.recent.retain(|old| *old != color);
            self.recent.insert(0, color);
            self.recent.truncate(12);
            self.status = format!("{slot} · {}", color.css_hex());
        }
    }

    fn edit(&self) -> Edit {
        Edit {
            base: self.base_palette.clone(),
            overrides: self.overrides.clone(),
            sliders: self.sliders,
            candidate: self.selected_candidate,
        }
    }

    fn remember(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        let edit = self.edit();
        if self.undo.last() != Some(&edit) {
            if self.undo.len() == 128 {
                self.undo.remove(0);
            }
            self.undo.push(edit);
        }
        self.redo.clear();
    }

    fn restore(&mut self, redo: bool) -> bool {
        let edit = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        let Some(edit) = edit else { return false };
        let current = self.edit();
        if redo {
            self.undo.push(current);
        } else {
            self.redo.push(current);
        }
        self.replace_palette(edit.base);
        self.selected_candidate = edit.candidate;
        self.overrides = edit.overrides;
        self.sliders = edit.sliders;
        self.palette.colors.extend(self.overrides.clone());
        true
    }

    fn snapshot(&self) -> Snapshot {
        let colors = palette_colors(&self.palette);
        let hex = colors
            .iter()
            .map(|color| color.css_hex())
            .collect::<Vec<_>>();
        let background = self.palette.get("base00").unwrap_or(Rgb::new(0, 0, 0));
        let text = self
            .palette
            .get("base05")
            .unwrap_or(Rgb::new(255, 255, 255));
        let badges = colors
            .iter()
            .map(|color| {
                let ratio = contrast_ratio(*color, background);
                if ratio >= 7.0 {
                    String::from("AAA")
                } else if ratio >= 4.5 {
                    String::from("AA")
                } else {
                    String::from("FAIL")
                }
            })
            .collect();
        let text_colors = colors
            .iter()
            .map(|color| {
                let black = contrast_ratio(*color, Rgb::new(0, 0, 0));
                let white = contrast_ratio(*color, Rgb::new(255, 255, 255));
                if black >= white {
                    Rgb::new(0, 0, 0)
                } else {
                    Rgb::new(255, 255, 255)
                }
            })
            .collect();
        let selected = colors
            .get(self.selected_slot)
            .copied()
            .unwrap_or(background);
        let channel_text = channels(selected);
        let contrast_background = format!("{:.1}:1", contrast_ratio(selected, background));
        let contrast_foreground = format!("{:.1}:1", contrast_ratio(selected, text));
        let theme_cards = self
            .filtered_themes
            .iter()
            .skip(self.page * PAGE_SIZE)
            .take(if self.view == 3 { PAGE_SIZE } else { 0 })
            .filter_map(|index| {
                let theme = self.catalog.as_ref()?.themes.get(*index)?;
                Some(ThemeCardSnapshot {
                    title: format!("{} · {}", theme.name, theme.id),
                    subtitle: format!(
                        "{} · {} · {}",
                        theme.system,
                        theme.variant.as_str(),
                        theme.source
                    ),
                    colors: theme.colors.clone(),
                    favorite: self.catalog.as_ref()?.favorites.schemes.contains(&theme.id),
                })
            })
            .collect::<Vec<_>>();
        let theme_items = theme_cards
            .iter()
            .map(|theme| theme.title.clone())
            .collect();
        let page_images = self
            .filtered_images
            .iter()
            .skip(self.page * PAGE_SIZE)
            .take(if self.view == 2 { PAGE_SIZE } else { 0 });
        let local_items = page_images.clone().filter_map(|index| {
            self.catalog
                .as_ref()?
                .local_paths
                .get(*index)?
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });
        let local_thumbnails = page_images
            .map(|index| self.local_thumbnails.get(*index).cloned().flatten())
            .collect::<Vec<_>>();
        let local_thumbnail_loaded = local_thumbnails.iter().map(Option::is_some).collect();
        let local_folder = self
            .catalog
            .as_ref()
            .map(|catalog| catalog.folder.display().to_string())
            .unwrap_or_default();
        let favorite_themes = self
            .catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .favorites
                    .schemes
                    .iter()
                    .map(|id| id.to_string())
                    .collect()
            })
            .unwrap_or_default();
        let favorite_wallpapers = self
            .catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .favorites
                    .wallpapers
                    .iter()
                    .map(|path| {
                        path.file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .unwrap_or_default();
        Snapshot {
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            page: self.page as i32,
            pages: (if self.view == 2 {
                self.filtered_images.len()
            } else {
                self.filtered_themes.len()
            })
            .div_ceil(PAGE_SIZE) as i32,
            harmonies: selected.harmonies().to_vec(),
            tones: selected.tones().to_vec(),
            recent: self.recent.clone(),
            channel_space: self.channel_space as i32,
            channel_values: channel_values(selected, self.channel_space).to_vec(),
            options: self.options.clone(),
            candidates: self
                .candidates
                .iter()
                .enumerate()
                .map(|(i, c)| ThemeCardSnapshot {
                    title: format!("C{}", i + 1),
                    subtitle: format!("{:.1}:1", c.score.text_contrast),
                    colors: palette_colors(&c.scheme),
                    favorite: false,
                })
                .collect(),
            selected_candidate: self.selected_candidate.map_or(-1, |i| i as i32),
            extracting: self.extract_task.is_some(),
            saving: self.saving,
            slot_names: self
                .palette
                .system
                .slots()
                .iter()
                .map(|s| s.to_string())
                .collect(),
            action_count: self.action_count,
            view: self.view,
            selected_slot: self.selected_slot as i32,
            inspector_open: self.inspector_open,
            live: self.live,
            targets_visible: self.targets_visible,
            loading: self.loading,
            show_all_sliders: self.show_all_sliders,
            status: self.status.clone(),
            tinty_version: self.tinty_version.clone(),
            query: if self.view == 1 {
                self.wall_query.clone()
            } else {
                self.query.clone()
            },
            theme_filter: self.theme_filter as i32,
            local_sort: self.local_sort as i32,
            theme_items,
            theme_cards,
            local_items: local_items.collect(),
            local_thumbnails,
            local_thumbnail_loaded,
            local_folder,
            favorite_themes,
            favorite_wallpapers,
            favorite_pending: self.favorite_pending,
            settings_ready: self.settings.is_some() && !self.settings_pending,
            targets: self
                .settings
                .as_ref()
                .map(|settings| settings.targets.values().to_vec())
                .unwrap_or_default(),
            templates: self
                .settings
                .as_ref()
                .map(|settings| {
                    settings
                        .templates
                        .iter()
                        .map(|(name, _)| name.clone())
                        .collect()
                })
                .unwrap_or_default(),
            template_colors: self
                .settings
                .as_ref()
                .map(|settings| {
                    settings
                        .templates
                        .iter()
                        .flat_map(|(_, colors)| colors.iter().cloned())
                        .collect()
                })
                .unwrap_or_default(),
            image_favorite: self
                .selected_image
                .as_ref()
                .zip(self.catalog.as_ref())
                .is_some_and(|(image, catalog)| catalog.favorites.wallpapers.contains(&image.0)),
            wallhaven_items: self
                .wall_page
                .as_ref()
                .map(|p| {
                    p.data
                        .iter()
                        .map(|w| {
                            format!(
                                "{} · {} · {:.1} MiB",
                                w.id,
                                w.resolution,
                                w.file_size as f64 / 1048576.0
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
            wall_images: self.wall_images.clone(),
            wall_page: self
                .wall_page
                .as_ref()
                .map(|p| p.meta.current_page as i32)
                .unwrap_or(0),
            wall_pages: self
                .wall_page
                .as_ref()
                .map(|p| p.meta.last_page as i32)
                .unwrap_or(0),
            wall_total: self
                .wall_page
                .as_ref()
                .map(|p| p.meta.total as i32)
                .unwrap_or(0),
            wall_busy: self.wall_search.is_some(),
            wall_error: self.wall_error.clone(),
            wall_filters: self.wall_filters.clone(),
            palette_colors: colors,
            palette_hex: hex,
            palette_badges: badges,
            palette_text_colors: text_colors,
            sliders: self.sliders.to_vec(),
            selected_hex: selected.css_hex(),
            contrast_background,
            contrast_foreground,
            channels: channel_text,
            image: self.selected_image.as_ref().map(|image| image.1.clone()),
            image_name: self
                .selected_image
                .as_ref()
                .map(|image| {
                    image
                        .0
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default()
                })
                .unwrap_or_default(),
            image_meta: self
                .selected_image
                .as_ref()
                .map(|image| image.2.clone())
                .unwrap_or_default(),
            chrome: self.chrome,
        }
    }
}

struct Snapshot {
    can_undo: bool,
    can_redo: bool,
    page: i32,
    pages: i32,
    harmonies: Vec<Rgb>,
    tones: Vec<Rgb>,
    recent: Vec<Rgb>,
    channel_space: i32,
    channel_values: Vec<i32>,
    options: ExtractOptions,
    candidates: Vec<ThemeCardSnapshot>,
    selected_candidate: i32,
    extracting: bool,
    saving: bool,
    slot_names: Vec<String>,
    action_count: i32,
    view: i32,
    selected_slot: i32,
    inspector_open: bool,
    live: bool,
    targets_visible: bool,
    loading: bool,
    show_all_sliders: bool,
    status: String,
    tinty_version: String,
    query: String,
    theme_filter: i32,
    local_sort: i32,
    theme_items: Vec<String>,
    theme_cards: Vec<ThemeCardSnapshot>,
    local_items: Vec<String>,
    local_thumbnails: Vec<Option<SharedPixelBuffer<Rgb8Pixel>>>,
    local_thumbnail_loaded: Vec<bool>,
    local_folder: String,
    favorite_themes: Vec<String>,
    favorite_wallpapers: Vec<String>,
    favorite_pending: bool,
    settings_ready: bool,
    targets: Vec<bool>,
    templates: Vec<String>,
    template_colors: Vec<String>,
    image_favorite: bool,
    wallhaven_items: Vec<String>,
    wall_images: Vec<Option<SharedPixelBuffer<Rgb8Pixel>>>,
    wall_page: i32,
    wall_pages: i32,
    wall_total: i32,
    wall_busy: bool,
    wall_error: String,
    wall_filters: wallhaven::Search,
    palette_colors: Vec<Rgb>,
    palette_hex: Vec<String>,
    palette_badges: Vec<String>,
    palette_text_colors: Vec<Rgb>,
    sliders: Vec<i32>,
    selected_hex: String,
    contrast_background: String,
    contrast_foreground: String,
    channels: String,
    image: Option<SharedPixelBuffer<Rgb8Pixel>>,
    image_name: String,
    image_meta: String,
    chrome: crate::theme::Chrome,
}

struct ThemeCardSnapshot {
    title: String,
    subtitle: String,
    colors: Vec<Rgb>,
    favorite: bool,
}

pub fn spawn_coordinator(
    ui: slint::Weak<MainWindow>,
    action_rx: Receiver<Action>,
    action_tx: Sender<Action>,
    last_action: Arc<AtomicI32>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut state = AppState::new();
        let mut pool = WorkerPool::new(action_tx.clone());
        let frame_pending = std::cell::Cell::new(false);
        let latest = std::cell::RefCell::new(None);
        let publish = |ui: &slint::Weak<MainWindow>, snapshot| {
            if frame_pending.replace(true) {
                latest.replace(Some(snapshot));
            } else {
                render_snapshot(ui, snapshot, action_tx.clone());
            }
        };
        let mut catalog_pending = pool.submit(state.task(Work::LoadCatalog));
        pool.submit(state.task(Work::Settings(None)));
        publish(&ui, state.snapshot());
        let mut debounce_deadline: Option<Instant> = None;
        let mut live_deadline: Option<Instant> = None;
        loop {
            let revision = state.revision;
            let wait = debounce_deadline
                .into_iter()
                .chain(live_deadline.filter(|_| !state.saving && !state.settings_pending))
                .min()
                .map(|deadline| deadline.saturating_duration_since(Instant::now()))
                .unwrap_or(Duration::from_secs(24 * 60 * 60));
            match action_rx.recv_timeout(wait) {
                Ok(Action::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(Action::FrameConsumed) => {
                    frame_pending.set(false);
                    if let Some(snapshot) = latest.take() {
                        publish(&ui, snapshot);
                    }
                }
                Ok(Action::ThemeChanged(chrome)) => {
                    state.chrome = chrome;
                    publish(&ui, state.snapshot());
                }
                Ok(Action::Search(query)) => {
                    if state.view == 1 {
                        state.wall_query = query;
                        publish(&ui, state.snapshot());
                        continue;
                    }
                    state.query = query;
                    state.refresh_lists();
                    if state.view == 2 {
                        state.thumbnails_loaded = false;
                        if let Some(job) = thumbnail_job(&mut state) {
                            let _ = pool.submit(job);
                        }
                    }
                    publish(&ui, state.snapshot());
                }
                Ok(Action::HexEdit(hex)) => {
                    if let Some(color) = Rgb::from_hex(&hex) {
                        state.edit_selected(color);
                        publish(&ui, state.snapshot());
                    } else {
                        state.status = String::from("Hex no válido");
                        publish(&ui, state.snapshot());
                    }
                }
                Ok(Action::Channel(channel, value)) => {
                    if let Some(selected) = state.selected_color() {
                        let mut values = channel_values(selected, state.channel_space);
                        if let Some(v) = values.get_mut(channel) {
                            *v = value;
                            let color = from_channels(values, state.channel_space);
                            state.edit_selected(color);
                            publish(&ui, state.snapshot());
                        }
                    }
                }
                Ok(Action::Save(name)) => {
                    if !state.saving && state.extract_task.is_none() {
                        let job = state.task(Work::Output(
                            state.base_palette.clone(),
                            state.adjust_options(),
                            state.overrides.clone(),
                            Output::Save(name),
                        ));
                        state.saving = pool.submit(job);
                        state.status = "Guardando tema…".into();
                        publish(&ui, state.snapshot());
                    }
                }
                Ok(Action::SelectLocal(index)) => {
                    if let Some(path) = state
                        .filtered_images
                        .get(state.page * PAGE_SIZE + index)
                        .and_then(|i| state.catalog.as_ref()?.local_paths.get(*i))
                        .cloned()
                    {
                        let job = state.task(Work::SelectImage(path));
                        state.image_task = job.id;
                        state.extract_task = None;
                        state.loading = pool.submit(job);
                        state.status = "Preparando vista previa…".into();
                        publish(&ui, state.snapshot());
                    }
                }
                Ok(Action::SelectTheme(index)) => {
                    if let Some(theme) = state
                        .filtered_themes
                        .get(state.page * PAGE_SIZE + index)
                        .and_then(|i| state.catalog.as_ref()?.themes.get(*i))
                    {
                        let job =
                            state.task(Work::LoadTheme(theme.id.clone(), theme.source == "Loom"));
                        state.image_task = job.id;
                        state.extract_task = None;
                        state.loading = pool.submit(job);
                        publish(&ui, state.snapshot());
                    }
                }
                Ok(Action::Favorite(theme, index, toggle)) => {
                    let favorite =
                        state
                            .catalog
                            .as_ref()
                            .and_then(|catalog| match (state.view, theme) {
                                (4, true) => catalog
                                    .favorites
                                    .schemes
                                    .get(index)
                                    .cloned()
                                    .map(Favorite::Theme),
                                (4, false) => catalog
                                    .favorites
                                    .wallpapers
                                    .get(index)
                                    .cloned()
                                    .map(Favorite::Wallpaper),
                                (3, true) => state
                                    .filtered_themes
                                    .get(state.page * PAGE_SIZE + index)
                                    .and_then(|i| catalog.themes.get(*i))
                                    .map(|entry| Favorite::Theme(entry.id.clone())),
                                (0, false) => state
                                    .selected_image
                                    .as_ref()
                                    .map(|image| Favorite::Wallpaper(image.0.clone())),
                                _ => None,
                            });
                    if let Some(favorite) = favorite {
                        if toggle && !state.favorite_pending {
                            let job = state.task(Work::ToggleFavorite(favorite));
                            state.favorite_pending = pool.submit(job);
                        } else if !toggle && !state.loading {
                            let work = match favorite {
                                Favorite::Theme(id) => {
                                    let own = state.catalog.as_ref().is_some_and(|catalog| {
                                        catalog
                                            .themes
                                            .iter()
                                            .any(|t| t.id == id && t.source == "Loom")
                                    });
                                    Work::LoadTheme(id, own)
                                }
                                Favorite::Wallpaper(path) => Work::SelectImage(path),
                            };
                            let job = state.task(work);
                            state.image_task = job.id;
                            state.extract_task = None;
                            state.loading = pool.submit(job);
                        }
                        publish(&ui, state.snapshot());
                    }
                }
                Ok(Action::TemplateOverride(template, index, reset)) => {
                    if !state.settings_pending && !state.saving {
                        let color = if reset { None } else { state.selected_color() };
                        let job = state.task(Work::Settings(Some(SettingsEdit::Template(
                            template, index, color,
                        ))));
                        state.settings_pending = pool.submit(job);
                        publish(&ui, state.snapshot());
                    }
                }
                Ok(Action::Ui(code)) => {
                    state.action_count = state.action_count.saturating_add(1);
                    last_action.store(code, Ordering::Release);
                    match code {
                        10..=14 => {
                            if state.view != code - 10 {
                                state.query.clear();
                            }
                            state.page = 0;
                            state.thumbnails_loaded = false;
                            state.view = code - 10;
                            state.status.clear();
                            state.refresh_lists();
                            if state.view == 1
                                && state.wall_page.is_none()
                                && state.wall_error.is_empty()
                            {
                                start_wall_search(&mut state, &mut pool, 1, true);
                            } else if state.view == 1 && state.wall_thumb.is_none() {
                                if let Some(index) =
                                    state.wall_images.iter().position(Option::is_none)
                                {
                                    start_wall_thumb(&mut state, &mut pool, index);
                                }
                            }
                            if state.view == 3 && state.catalog.is_none() && !catalog_pending {
                                state.loading = true;
                                let job = state.task(Work::LoadCatalog);
                                catalog_pending = pool.submit(job);
                            }
                            if state.view == 2 {
                                if let Some(job) = thumbnail_job(&mut state) {
                                    let _ = pool.submit(job);
                                }
                            }
                        }
                        1 => state.inspector_open = !state.inspector_open,
                        700 => state.targets_visible = !state.targets_visible,
                        701 | 704 | 707
                            if !state.saving
                                && !state.settings_pending
                                && state.extract_task.is_none() =>
                        {
                            let wallpaper = if code == 704 {
                                state.selected_image.as_ref().map(|image| image.0.clone())
                            } else {
                                None
                            };
                            let job = state.task(Work::Output(
                                state.base_palette.clone(),
                                state.adjust_options(),
                                state.overrides.clone(),
                                if code == 707 {
                                    Output::Borders
                                } else {
                                    Output::Apply(wallpaper)
                                },
                            ));
                            state.saving = pool.submit(job);
                            state.status = "Aplicando paleta con Aspire…".into();
                        }
                        705 if !state.saving => {
                            if let Some((path, ..)) = &state.selected_image {
                                let job = state.task(Work::Wallpaper(path.clone()));
                                state.saving = pool.submit(job);
                            }
                        }
                        706 if !state.saving => {
                            let job = state.task(Work::Revert);
                            state.saving = pool.submit(job);
                        }
                        708..=709 | 713 if !state.settings_pending && !state.saving => {
                            if let Some(settings) = &state.settings {
                                let index = if code == 713 {
                                    2
                                } else {
                                    (code - 708) as usize
                                };
                                let job = state.task(Work::Settings(Some(SettingsEdit::Target(
                                    ApplicationTargets::NAMES[index],
                                    !settings.targets.values()[index],
                                ))));
                                state.settings_pending = pool.submit(job);
                            }
                        }
                        702 | 703 => {
                            if state.restore(code == 703) {
                                debounce_deadline = Some(Instant::now());
                            }
                        }
                        710..=712 => state.channel_space = (code - 710) as usize,
                        720..=724 => {
                            if let Some(c) = state.selected_color() {
                                state.edit_selected(c.harmonies()[(code - 720) as usize]);
                            }
                        }
                        730..=740 => {
                            if let Some(c) = state.selected_color() {
                                state.edit_selected(c.tones()[(code - 730) as usize]);
                            }
                        }
                        750..=761 => {
                            if let Some(c) = state.recent.get((code - 750) as usize).copied() {
                                state.edit_selected(c);
                            }
                        }
                        200..=223
                            if ((code - 200) as usize) < state.palette.system.slots().len() =>
                        {
                            state.selected_slot = (code - 200) as usize;
                            state.inspector_open = true;
                        }
                        320 => state.view = 0,
                        300 => start_wall_search(&mut state, &mut pool, 1, true),
                        301 | 302 => {
                            if let Some(page) = &state.wall_page {
                                let current = page.meta.current_page;
                                let next = if code == 301 {
                                    current.saturating_sub(1)
                                } else {
                                    current + 1
                                };
                                if next > 0 && next <= page.meta.last_page {
                                    start_wall_search(&mut state, &mut pool, next, false);
                                }
                            }
                        }
                        303 => state.wall_filters.sorting = (state.wall_filters.sorting + 1) % 6,
                        304 => state.wall_filters.ascending = !state.wall_filters.ascending,
                        305 => {
                            state.wall_filters.resolution = (state.wall_filters.resolution + 1) % 4
                        }
                        306..=308 => {
                            let categories = state.wall_filters.categories ^ (1 << (code - 306));
                            if categories != 0 {
                                state.wall_filters.categories = categories;
                            }
                        }
                        330..=353 if state.wall_search.is_none() && !state.loading => {
                            if let Some(item) = state
                                .wall_page
                                .as_ref()
                                .and_then(|p| p.data.get((code - 330) as usize))
                                .cloned()
                            {
                                let job = state.task(Work::WallOpen(item));
                                state.image_task = job.id;
                                state.extract_task = None;
                                state.loading = pool.submit(job);
                                state.status = "Descargando imagen de Wallhaven…".into();
                            }
                        }
                        402 if !state.loading => {
                            state.local_sort = (state.local_sort + 1) % 3;
                            if let Some(catalog) = &state.catalog {
                                state.loading = true;
                                state.thumbnails_loaded = false;
                                state.local_thumbnails = vec![None; catalog.local_paths.len()];
                                state.thumbnail_task = 0;
                                let job = state.task(Work::SortLocal(
                                    catalog.local_paths.clone(),
                                    state.local_sort,
                                ));
                                state.local_task = job.id;
                                let _ = pool.submit(job);
                            }
                            state.refresh_lists();
                        }
                        400 | 401 | 505 | 807
                            if !state.dialog_open && !state.loading && !state.saving =>
                        {
                            state.loading = true;
                            state.status = String::from("Abriendo selector de archivos…");
                            let kind = match code {
                                400 => DialogKind::Folder,
                                401 => DialogKind::Image,
                                505 => DialogKind::Import,
                                _ => DialogKind::Export,
                            };
                            let job = state.task(Work::OpenDialog(kind));
                            state.dialog_open = pool.submit(job);
                        }
                        500..=502 => {
                            state.theme_filter = (code - 500) as u8;
                            state.refresh_lists();
                        }
                        503 | 504 if state.view == 2 || state.view == 3 => {
                            let total = if state.view == 2 {
                                state.filtered_images.len()
                            } else {
                                state.filtered_themes.len()
                            };
                            state.page = if code == 503 {
                                state.page.saturating_sub(1)
                            } else {
                                (state.page + 1).min(total.saturating_sub(1) / PAGE_SIZE)
                            };
                            if state.view == 2 {
                                state.thumbnails_loaded = false;
                                state.local_thumbnails.fill(None);
                                if let Some(job) = thumbnail_job(&mut state) {
                                    let _ = pool.submit(job);
                                }
                            }
                        }
                        code if (1000..=12300).contains(&code) => {
                            let encoded = code - 1000;
                            let index = (encoded / 1000) as usize;
                            let value = encoded % 1000 - 100;
                            state.slider_changed(index, value);
                            debounce_deadline = Some(Instant::now() + DEBOUNCE);
                        }
                        600..=602 => {
                            state.options.mode =
                                [Mode::Dark, Mode::Light, Mode::Auto][(code - 600) as usize]
                        }
                        610..=612 => {
                            state.options.algorithm = [
                                Algorithm::KMeans,
                                Algorithm::MedianCut,
                                Algorithm::HueHistogram,
                            ][(code - 610) as usize]
                        }
                        13000..=13022 => state.options.style = Style::ALL[(code - 13000) as usize],
                        640..=641 => {
                            state.options.practical = if code == 640 {
                                Practical::Faithful
                            } else {
                                Practical::HighContrast
                            }
                        }
                        650 => state.show_all_sliders = !state.show_all_sliders,
                        660 if state.extract_task.is_none() && !state.loading => {
                            if let Some((path, ..)) = &state.selected_image {
                                let job =
                                    state.task(Work::Extract(path.clone(), state.options.clone()));
                                state.extract_task = Some(job.id);
                                state.status = "Extrayendo paletas Base24…".into();
                                let _ = pool.submit(job);
                            }
                        }
                        670..=673 => {
                            state.remember();
                            state.select_candidate((code - 670) as usize);
                            debounce_deadline = None;
                        }
                        900..=906 => {
                            let (index, delta) = match code {
                                900 => (6, -12),
                                901 => (6, 12),
                                902 => (1, -12),
                                903 => (1, 12),
                                904 => (7, -20),
                                905 => (7, 20),
                                _ => {
                                    state.remember();
                                    state.sliders = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 100];
                                    (0, 0)
                                }
                            };
                            if delta != 0 {
                                state.slider_changed(
                                    index,
                                    state.sliders[index] / if index == 11 { 10 } else { 1 } + delta,
                                );
                            }
                            debounce_deadline = Some(Instant::now() + DEBOUNCE);
                        }
                        800 if !catalog_pending => {
                            state.loading = true;
                            state.status = String::from("Volviendo a consultar tinty…");
                            let job = state.task(Work::LoadCatalog);
                            catalog_pending = pool.submit(job);
                        }
                        801 => {
                            state.live = !state.live;
                            live_deadline = None;
                            state.status = if state.live {
                                "Live: las ediciones se aplican al escritorio"
                            } else {
                                "Live desactivado"
                            }
                            .into();
                        }
                        _ => {}
                    }
                    publish(&ui, state.snapshot());
                }
                Ok(Action::WorkerDone(task_id, event)) => {
                    if matches!(&event, WorkerEvent::Catalog(_)) {
                        catalog_pending = false;
                    }
                    if matches!(&event, WorkerEvent::Dialog(..)) {
                        state.dialog_open = false;
                    }
                    match event {
                        WorkerEvent::Settings(result, changed) => {
                            state.settings_pending = false;
                            match result {
                                Ok(settings) => {
                                    state.settings = Some(settings);
                                    if changed {
                                        state.status =
                                            "Preferencia guardada para la próxima aplicación"
                                                .into();
                                    }
                                }
                                Err(error) => state.status = error,
                            }
                        }
                        WorkerEvent::WallSearch(result) if state.wall_search == Some(task_id) => {
                            state.wall_search = None;
                            match result {
                                Ok(page) => {
                                    state.wall_images = vec![None; page.data.len().min(24)];
                                    state.wall_page = Some(page);
                                    start_wall_thumb(&mut state, &mut pool, 0);
                                }
                                Err(error) => state.wall_error = error,
                            }
                        }
                        WorkerEvent::WallThumb(index, image)
                            if state.wall_thumb == Some(task_id) =>
                        {
                            state.wall_thumb = None;
                            if let Some(slot) = state.wall_images.get_mut(index) {
                                *slot = image;
                            }
                            if state.view == 1 {
                                start_wall_thumb(&mut state, &mut pool, index + 1);
                            }
                        }
                        WorkerEvent::Catalog(Ok(catalog)) => {
                            state.thumbnail_task = 0;
                            state.tinty_version = catalog.tinty_version.clone();
                            state.local_thumbnails = vec![None; catalog.local_paths.len()];
                            state.thumbnails_loaded = false;
                            state.catalog = Some(catalog);
                            state.loading = false;
                            state.status.clear();
                            state.refresh_lists();
                            if state.view == 2 {
                                if let Some(job) = thumbnail_job(&mut state) {
                                    let _ = pool.submit(job);
                                }
                            }
                        }
                        WorkerEvent::Catalog(Err(error)) => {
                            state.loading = false;
                            state.status = format!("No se pudieron cargar los datos: {error}");
                        }
                        WorkerEvent::Folder(path, Ok(paths)) if task_id == state.local_task => {
                            state.thumbnail_task = 0;
                            state.local_thumbnails = vec![None; paths.len()];
                            state.thumbnails_loaded = false;
                            if let Some(catalog) = &mut state.catalog {
                                catalog.folder = path;
                                catalog.local_paths = paths;
                            }
                            state.view = 2;
                            state.loading = false;
                            state.refresh_lists();
                            state.status.clear();
                            if let Some(job) = thumbnail_job(&mut state) {
                                let _ = pool.submit(job);
                            }
                        }
                        WorkerEvent::Folder(_, Err(error)) if task_id == state.local_task => {
                            state.loading = false;
                            state.status = format!("No se pudo leer la carpeta: {error}");
                        }
                        WorkerEvent::SortedImages(paths) if task_id == state.local_task => {
                            state.thumbnail_task = 0;
                            state.local_thumbnails = vec![None; paths.len()];
                            state.thumbnails_loaded = false;
                            if let Some(catalog) = &mut state.catalog {
                                catalog.local_paths = paths;
                            }
                            state.loading = false;
                            state.refresh_lists();
                            if state.view == 2 {
                                if let Some(job) = thumbnail_job(&mut state) {
                                    let _ = pool.submit(job);
                                }
                            }
                        }
                        WorkerEvent::Thumbnails(thumbnails) if task_id == state.thumbnail_task => {
                            for (index, result) in thumbnails {
                                if let Some(slot) = state.local_thumbnails.get_mut(index) {
                                    match result {
                                        Ok(image) => *slot = Some(image),
                                        Err(error) => {
                                            state.status = format!("Miniatura omitida: {error}");
                                        }
                                    }
                                }
                            }
                        }
                        WorkerEvent::Image(Ok(image)) if task_id == state.image_task => {
                            state.selected_image = Some(image);
                            state.extract_task = None;
                            state.candidates.clear();
                            state.selected_candidate = None;
                            state.view = 0;
                            state.loading = false;
                            state.status.clear();
                        }
                        WorkerEvent::Image(Err(error)) if task_id == state.image_task => {
                            state.loading = false;
                            state.status = format!("No se pudo abrir la imagen: {error}");
                        }
                        WorkerEvent::Dialog(DialogKind::Folder, Ok(Some(path))) => {
                            state.loading = true;
                            let job = state.task(Work::LoadFolder(path, state.local_sort));
                            state.local_task = job.id;
                            let _ = pool.submit(job);
                        }
                        WorkerEvent::Dialog(DialogKind::Image, Ok(Some(path))) => {
                            if catalog::is_image(&path) {
                                state.loading = true;
                                let job = state.task(Work::SelectImage(path));
                                state.image_task = job.id;
                                state.extract_task = None;
                                let _ = pool.submit(job);
                            } else {
                                state.loading = false;
                                state.status = String::from(
                                    "El archivo seleccionado no es una imagen compatible",
                                );
                            }
                        }
                        WorkerEvent::Dialog(DialogKind::Import, Ok(Some(path))) => {
                            let job = state.task(Work::Import(path));
                            state.saving = pool.submit(job);
                            state.loading = false;
                        }
                        WorkerEvent::Dialog(DialogKind::Export, Ok(Some(mut path))) => {
                            if path.extension().is_none() {
                                path.set_extension("yaml");
                            }
                            let job = state.task(Work::Output(
                                state.base_palette.clone(),
                                state.adjust_options(),
                                state.overrides.clone(),
                                Output::Export(path),
                            ));
                            state.saving = pool.submit(job);
                            state.loading = false;
                        }
                        WorkerEvent::Dialog(_, Ok(None)) => {
                            state.loading = false;
                            state.status.clear();
                        }
                        WorkerEvent::Dialog(_, Err(error)) => {
                            state.loading = false;
                            state.status = format!("Selector no disponible: {error}");
                        }
                        WorkerEvent::Adjust(Ok(scheme)) if task_id == state.palette_task => {
                            state.palette = scheme;
                            state.palette.colors.extend(state.overrides.clone());
                            state.status.clear();
                        }
                        WorkerEvent::Adjust(Err(error)) if task_id == state.palette_task => {
                            state.status = format!("No se pudo ajustar la paleta: {error}");
                        }
                        WorkerEvent::Extract(result) if Some(task_id) == state.extract_task => {
                            state.extract_task = None;
                            match result {
                                Ok(candidates) => {
                                    state.undo.clear();
                                    state.redo.clear();
                                    state.candidates = candidates;
                                    state.select_candidate(0);
                                    debounce_deadline = None;
                                    state.status =
                                        format!("{} candidatas Base24", state.candidates.len());
                                }
                                Err(error) => state.status = format!("No se pudo extraer: {error}"),
                            }
                        }
                        WorkerEvent::Theme(result) if task_id == state.image_task => {
                            state.loading = false;
                            match result {
                                Ok(scheme) => {
                                    state.replace_palette(scheme);
                                    state.undo.clear();
                                    state.redo.clear();
                                    state.selected_image = None;
                                    state.candidates.clear();
                                    state.selected_candidate = None;
                                    state.view = 0;
                                    debounce_deadline = None;
                                    state.status = "Tema cargado en el editor".into();
                                }
                                Err(error) => state.status = error,
                            }
                        }
                        WorkerEvent::Saved(result) => {
                            state.saving = false;
                            match result {
                                Ok(scheme) => {
                                    state.status = format!("Guardado: {}", scheme.slug);
                                    if let Some(catalog) = &mut state.catalog {
                                        catalog.themes.push(catalog::from_scheme(scheme, "Loom"));
                                        state.refresh_lists();
                                    }
                                }
                                Err(error) => state.status = error,
                            }
                        }
                        WorkerEvent::Imported(result) => {
                            state.saving = false;
                            state.status = match result {
                                Ok(scheme) => {
                                    let slug = scheme.slug.clone();
                                    if let Some(catalog) = &mut state.catalog {
                                        catalog.themes.push(catalog::from_scheme(scheme, "Loom"));
                                        state.query.clear();
                                        state.theme_filter = 0;
                                        state.refresh_lists();
                                        state.page = state.filtered_themes.len().saturating_sub(1)
                                            / PAGE_SIZE;
                                    }
                                    format!("Tema importado: {slug}")
                                }
                                Err(error) => error,
                            };
                        }
                        WorkerEvent::Exported(result) => {
                            state.saving = false;
                            state.status = match result {
                                Ok(path) => format!("Paleta exportada: {}", path.display()),
                                Err(error) => error,
                            };
                        }
                        WorkerEvent::Favorites(result) => {
                            state.favorite_pending = false;
                            state.status = match result {
                                Ok((favorites, added)) => {
                                    if let Some(catalog) = &mut state.catalog {
                                        catalog.favorites = favorites;
                                    }
                                    if added {
                                        "Añadido a favoritos"
                                    } else {
                                        "Quitado de favoritos"
                                    }
                                    .into()
                                }
                                Err(error) => error,
                            };
                        }
                        WorkerEvent::Applied(result) => {
                            state.saving = false;
                            state.status = match result {
                                Ok(name) => name,
                                Err(error) => {
                                    state.live = false;
                                    live_deadline = None;
                                    format!("No se pudo aplicar: {error}")
                                }
                            };
                        }
                        _ => {}
                    }
                    publish(&ui, state.snapshot());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if state.live && state.revision != revision {
                live_deadline = Some(Instant::now() + Duration::from_millis(750));
            }
            if debounce_deadline.is_some_and(|d| Instant::now() >= d) {
                debounce_deadline = None;
                let job = state.task(Work::Adjust(
                    state.base_palette.clone(),
                    state.adjust_options(),
                ));
                state.palette_task = job.id;
                if !pool.submit(job) {
                    state.status = String::from("El pool de trabajo está cerrado");
                }
            }
            if !state.saving
                && !state.settings_pending
                && live_deadline.is_some_and(|d| Instant::now() >= d)
            {
                live_deadline = None;
                state.saving = pool.submit(state.task(Work::Output(
                    state.base_palette.clone(),
                    state.adjust_options(),
                    state.overrides.clone(),
                    Output::Live,
                )));
                publish(&ui, state.snapshot());
            }
        }
        pool.shutdown();
    })
}

fn render_snapshot(ui: &slint::Weak<MainWindow>, snapshot: Snapshot, action_tx: Sender<Action>) {
    if let Err(error) = slint::invoke_from_event_loop({
        let ui = ui.clone();
        move || {
            if let Some(ui) = ui.upgrade() {
                if ui.get_current_view() != snapshot.view
                    || (matches!(snapshot.view, 2 | 3) && ui.get_page() != snapshot.page)
                    || (snapshot.view == 1 && ui.get_wall_page() != snapshot.wall_page)
                    || (snapshot.view == 0 && ui.get_preview_meta().as_str() != snapshot.image_meta)
                {
                    ui.set_center_scroll_y(0.0);
                }
                ui.set_action_count(snapshot.action_count);
                ui.set_can_undo(snapshot.can_undo);
                ui.set_can_redo(snapshot.can_redo);
                ui.set_selected_swatch(snapshot.selected_slot);
                ui.set_current_view(snapshot.view);
                ui.set_slider_value(snapshot.sliders.first().copied().unwrap_or_default());
                ui.set_inspector_open(snapshot.inspector_open);
                ui.set_live_enabled(snapshot.live);
                ui.set_targets_visible(snapshot.targets_visible);
                ui.set_loading(snapshot.loading);
                ui.set_page(snapshot.page);
                ui.set_pages(snapshot.pages);
                ui.set_mode(snapshot.options.mode as i32);
                ui.set_style_index(snapshot.options.style as i32);
                ui.set_algorithm(snapshot.options.algorithm as i32);
                ui.set_high_contrast(snapshot.options.practical == Practical::HighContrast);
                ui.set_extracting(snapshot.extracting);
                ui.set_saving(snapshot.saving);
                ui.set_favorite_pending(snapshot.favorite_pending);
                ui.set_image_favorite(snapshot.image_favorite);
                ui.set_settings_ready(snapshot.settings_ready);
                update_model(ui.get_targets(), snapshot.targets, |m| ui.set_targets(m));
                update_strings(ui.get_templates(), snapshot.templates, |m| {
                    ui.set_templates(m)
                });
                update_strings(ui.get_template_colors(), snapshot.template_colors, |m| {
                    ui.set_template_colors(m)
                });
                update_strings(ui.get_slot_names(), snapshot.slot_names, |m| {
                    ui.set_slot_names(m)
                });
                update_cards(ui.get_candidates(), snapshot.candidates, |m| {
                    ui.set_candidates(m)
                });
                ui.set_selected_candidate(snapshot.selected_candidate);
                ui.set_channel_space(snapshot.channel_space);
                update_model(ui.get_channel_values(), snapshot.channel_values, |m| {
                    ui.set_channel_values(m)
                });
                update_model(
                    ui.get_harmonies(),
                    snapshot.harmonies.into_iter().map(color).collect(),
                    |m| ui.set_harmonies(m),
                );
                update_model(
                    ui.get_tones(),
                    snapshot.tones.into_iter().map(color).collect(),
                    |m| ui.set_tones(m),
                );
                update_model(
                    ui.get_recent(),
                    snapshot.recent.into_iter().map(color).collect(),
                    |m| ui.set_recent(m),
                );
                ui.set_show_all_sliders(snapshot.show_all_sliders);
                ui.set_status_text(snapshot.status.into());
                ui.set_tinty_version(snapshot.tinty_version.into());
                ui.set_search_query(snapshot.query.into());
                ui.set_theme_filter(snapshot.theme_filter);
                ui.set_local_sort(snapshot.local_sort);
                update_strings(ui.get_theme_items(), snapshot.theme_items, |m| {
                    ui.set_theme_items(m)
                });
                update_cards(ui.get_theme_cards(), snapshot.theme_cards, |m| {
                    ui.set_theme_cards(m)
                });
                update_strings(ui.get_local_items(), snapshot.local_items, |m| {
                    ui.set_local_items(m)
                });
                let local_images = snapshot
                    .local_thumbnails
                    .into_iter()
                    .map(|buffer| buffer.map(slint::Image::from_rgb8).unwrap_or_default())
                    .collect();
                update_model(ui.get_local_thumbnails(), local_images, |m| {
                    ui.set_local_thumbnails(m)
                });
                update_model(
                    ui.get_local_thumbnail_loaded(),
                    snapshot.local_thumbnail_loaded,
                    |m| ui.set_local_thumbnail_loaded(m),
                );
                ui.set_local_folder(snapshot.local_folder.into());
                update_strings(ui.get_favorite_themes(), snapshot.favorite_themes, |m| {
                    ui.set_favorite_themes(m)
                });
                update_strings(
                    ui.get_favorite_wallpapers(),
                    snapshot.favorite_wallpapers,
                    |m| ui.set_favorite_wallpapers(m),
                );
                update_strings(ui.get_wallhaven_items(), snapshot.wallhaven_items, |m| {
                    ui.set_wallhaven_items(m)
                });
                ui.set_wall_page(snapshot.wall_page);
                ui.set_wall_pages(snapshot.wall_pages);
                ui.set_wall_total(snapshot.wall_total);
                ui.set_wall_busy(snapshot.wall_busy);
                ui.set_wall_error(snapshot.wall_error.into());
                ui.set_wall_sort(snapshot.wall_filters.sorting as i32);
                ui.set_wall_resolution(snapshot.wall_filters.resolution as i32);
                ui.set_wall_ascending(snapshot.wall_filters.ascending);
                ui.set_wall_general(snapshot.wall_filters.categories & 1 != 0);
                ui.set_wall_anime(snapshot.wall_filters.categories & 2 != 0);
                ui.set_wall_people(snapshot.wall_filters.categories & 4 != 0);
                let images = snapshot
                    .wall_images
                    .into_iter()
                    .map(|image| image.map(slint::Image::from_rgb8).unwrap_or_default())
                    .collect();
                update_model(ui.get_wall_images(), images, |m| ui.set_wall_images(m));
                update_model(
                    ui.get_palette_colors(),
                    snapshot.palette_colors.into_iter().map(color).collect(),
                    |m| ui.set_palette_colors(m),
                );
                update_strings(ui.get_palette_hex(), snapshot.palette_hex, |m| {
                    ui.set_palette_hex(m)
                });
                update_strings(ui.get_palette_badges(), snapshot.palette_badges, |m| {
                    ui.set_palette_badges(m)
                });
                update_model(
                    ui.get_palette_text_colors(),
                    snapshot
                        .palette_text_colors
                        .into_iter()
                        .map(color)
                        .collect(),
                    |m| ui.set_palette_text_colors(m),
                );
                update_model(ui.get_slider_values(), snapshot.sliders, |m| {
                    ui.set_slider_values(m)
                });
                ui.set_selected_hex(snapshot.selected_hex.into());
                ui.set_contrast_background(snapshot.contrast_background.into());
                ui.set_contrast_foreground(snapshot.contrast_foreground.into());
                ui.set_selected_channels(snapshot.channels.into());
                let preview = snapshot
                    .image
                    .map(slint::Image::from_rgb8)
                    .unwrap_or_default();
                if ui.get_preview_image() != preview {
                    ui.set_preview_image(preview);
                }
                ui.set_preview_name(snapshot.image_name.into());
                ui.set_preview_meta(snapshot.image_meta.into());
                let global = ui.global::<LoomTokens>();
                global.set_window_bg(color_rgb(snapshot.chrome.background));
                global.set_panel(color_rgb(snapshot.chrome.panel));
                global.set_foreground(color_rgb(snapshot.chrome.foreground));
                global.set_muted(color_rgb(snapshot.chrome.muted));
                global.set_accent(color_rgb(snapshot.chrome.accent));
                global.set_border(color_rgb(snapshot.chrome.border));
                global.set_urgent(color_rgb(snapshot.chrome.urgent));
                global.set_primary_text(color_rgb(snapshot.chrome.primary_text));
            }
            let _ = action_tx.send(Action::FrameConsumed);
        }
    }) {
        eprintln!("[loom-gui] could not dispatch UI snapshot: {error}");
    }
}

fn model<T: Clone + 'static>(values: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(values))
}

fn update_cards(
    current: ModelRc<crate::SchemeCardData>,
    cards: Vec<ThemeCardSnapshot>,
    install: impl FnOnce(ModelRc<crate::SchemeCardData>),
) {
    let rows = cards
        .into_iter()
        .enumerate()
        .map(|(i, card)| {
            let colors = card.colors.into_iter().map(color).collect::<Vec<_>>();
            let existing = current.row_data(i).map(|row| row.colors);
            let colors = existing
                .filter(|old| old.iter().eq(colors.iter().copied()))
                .unwrap_or_else(|| model(colors));
            crate::SchemeCardData {
                title: card.title.into(),
                subtitle: card.subtitle.into(),
                colors,
                favorite: card.favorite,
            }
        })
        .collect();
    update_model(current, rows, install);
}

fn update_model<T: Clone + PartialEq + 'static>(
    current: ModelRc<T>,
    values: Vec<T>,
    install: impl FnOnce(ModelRc<T>),
) {
    let Some(rows) = current.as_any().downcast_ref::<VecModel<T>>() else {
        install(model(values));
        return;
    };
    while rows.row_count() > values.len() {
        rows.remove(rows.row_count() - 1);
    }
    for (index, value) in values.into_iter().enumerate() {
        match rows.row_data(index) {
            None => rows.push(value),
            Some(old) if old != value => rows.set_row_data(index, value),
            _ => {}
        }
    }
}

fn thumbnail_job(state: &mut AppState) -> Option<Job> {
    if state.thumbnails_loaded {
        return None;
    }
    let catalog = state.catalog.as_ref()?;
    state.thumbnail_task = 0;
    let paths = state
        .filtered_images
        .iter()
        .skip(state.page * PAGE_SIZE)
        .take(PAGE_SIZE)
        .filter_map(|index| {
            if state
                .local_thumbnails
                .get(*index)
                .is_some_and(Option::is_some)
            {
                return None;
            }
            catalog
                .local_paths
                .get(*index)
                .cloned()
                .map(|path| (*index, path))
        })
        .collect::<Vec<_>>();
    state.thumbnails_loaded = true;
    if paths.is_empty() {
        return None;
    }
    let job = state.task(Work::LoadThumbnails(paths));
    state.thumbnail_task = job.id;
    Some(job)
}

fn update_strings(
    current: ModelRc<slint::SharedString>,
    values: Vec<String>,
    install: impl FnOnce(ModelRc<slint::SharedString>),
) {
    update_model(
        current,
        values.into_iter().map(Into::into).collect(),
        install,
    );
}

fn color(value: Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(value.r, value.g, value.b)
}

fn color_rgb(value: (u8, u8, u8)) -> slint::Color {
    slint::Color::from_rgb_u8(value.0, value.1, value.2)
}

fn palette_colors(scheme: &Scheme) -> Vec<Rgb> {
    scheme
        .system
        .slots()
        .iter()
        .map(|slot| scheme.get(slot).unwrap_or(Rgb::new(0, 0, 0)))
        .collect()
}

fn seed_palette() -> Scheme {
    let colors = [
        (0x1e, 0x1e, 0x2e),
        (0x18, 0x18, 0x25),
        (0x31, 0x32, 0x44),
        (0x45, 0x47, 0x5a),
        (0xba, 0xc2, 0xde),
        (0xcd, 0xd6, 0xf4),
        (0xf5, 0xe0, 0xdc),
        (0xb4, 0xbe, 0xfe),
        (0xf3, 0x8b, 0xa8),
        (0xfa, 0xb3, 0x87),
        (0xf9, 0xe2, 0xaf),
        (0xa6, 0xe3, 0xa1),
        (0x94, 0xe2, 0xd5),
        (0x89, 0xb4, 0xfa),
        (0xcb, 0xa6, 0xf7),
        (0xf2, 0xcd, 0xcd),
        (0x15, 0x15, 0x20),
        (0x0f, 0x0f, 0x18),
        (0xff, 0xaa, 0xba),
        (0xff, 0xeb, 0xc0),
        (0xbd, 0xf0, 0xb8),
        (0xb2, 0xef, 0xeb),
        (0xaa, 0xca, 0xff),
        (0xe2, 0xc5, 0xff),
    ];
    let colors = BASE24_SLOTS
        .iter()
        .zip(colors)
        .map(|(slot, (r, g, b))| ((*slot).to_string(), Rgb::new(r, g, b)))
        .collect::<BTreeMap<_, _>>();
    Scheme {
        name: String::from("Paleta inicial"),
        slug: String::from("loom-inicial"),
        author: String::from("Loom"),
        description: String::new(),
        system: System::Base24,
        variant: Variant::Dark,
        colors,
    }
}

fn channels(color: Rgb) -> String {
    let [hue, saturation, lightness] = color.to_hsl();
    let oklch = color.to_oklch();
    format!(
        "RGB {} {} {}   HSL {:.0}° {:.0}% {:.0}%   OKLCH {:.2} {:.3} {:.0}°",
        color.r,
        color.g,
        color.b,
        hue,
        saturation * 100.0,
        lightness * 100.0,
        oklch.l,
        oklch.c,
        oklch.h
    )
}

fn channel_values(color: Rgb, space: usize) -> [i32; 3] {
    match space {
        1 => {
            let [h, s, l] = color.to_hsl();
            [h, s * 100.0, l * 100.0].map(|v| v.round() as i32)
        }
        2 => {
            let c = color.to_oklch();
            [c.l * 100.0, c.c * 1000.0, c.h].map(|v| v.round() as i32)
        }
        _ => [color.r, color.g, color.b].map(i32::from),
    }
}

fn from_channels(values: [i32; 3], space: usize) -> Rgb {
    let [a, b, c] = values.map(|v| v as f32);
    match space {
        1 => Rgb::from_hsl([a, b / 100.0, c / 100.0]),
        2 => loom_core::color::Oklch {
            l: a / 100.0,
            c: b / 1000.0,
            h: c,
        }
        .to_rgb(),
        _ => Rgb::new(a as u8, b as u8, c as u8),
    }
}

fn start_wall_search(state: &mut AppState, pool: &mut WorkerPool, page: u32, new_search: bool) {
    if state.wall_search.is_some() {
        return;
    }
    if new_search {
        state.wall_filters.query = state.wall_query.clone();
        state.wall_applied = state.wall_filters.clone();
    }
    let seed = if new_search {
        None
    } else {
        state.wall_page.as_ref().and_then(|p| p.meta.seed.clone())
    };
    let job = state.task(Work::WallSearch(state.wall_applied.clone(), page, seed));
    state.wall_search = Some(job.id);
    state.wall_thumb = None;
    state.wall_error.clear();
    let _ = pool.submit(job);
}

fn start_wall_thumb(state: &mut AppState, pool: &mut WorkerPool, i: usize) {
    if i >= 24 || state.wall_search.is_some() {
        return;
    }
    if let Some(item) = state
        .wall_page
        .as_ref()
        .and_then(|p| p.data.get(i))
        .cloned()
    {
        let job = state.task(Work::WallThumb(i, item));
        state.wall_thumb = Some(job.id);
        let _ = pool.submit(job);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_candidate_has_twenty_four_slots_and_accessible_roles() {
        let palette = seed_palette();
        assert_eq!(palette_colors(&palette).len(), 24);
        let background = palette.get("base00").unwrap_or(Rgb::new(0, 0, 0));
        let text = palette.get("base05").unwrap_or(Rgb::new(0, 0, 0));
        assert!(contrast_ratio(text, background) >= 7.0);
        for slot in [
            "base08", "base09", "base0a", "base0b", "base0c", "base0d", "base0e", "base0f",
        ] {
            let accent = palette.get(slot).unwrap_or(Rgb::new(0, 0, 0));
            assert!(contrast_ratio(accent, background) >= 4.5, "{slot}");
        }
    }

    #[test]
    fn gamma_and_hue_sliders_map_to_core_adjustment_options() {
        let mut state = AppState::new();
        state.slider_changed(6, 24);
        state.slider_changed(11, 12);
        let options = state.adjust_options();
        assert_eq!(options.hue, 24.0);
        assert_eq!(options.contrast, 0.0);
        assert_eq!(options.gamma, Some(1.2));
    }

    #[test]
    fn selected_channels_report_rgb_hsl_and_oklch() {
        let text = channels(Rgb::new(60, 120, 180));
        assert!(text.contains("RGB"));
        assert!(text.contains("HSL"));
        assert!(text.contains("OKLCH"));
    }

    #[test]
    fn inspector_edits_and_restores_the_last_base24_slot() {
        let mut state = AppState::new();
        state.selected_slot = 23;
        let original = state.selected_color();
        let replacement = Rgb::new(12, 56, 210);
        state.edit_selected(replacement);
        assert_eq!(state.palette.get("base17"), Some(replacement));
        assert_eq!(state.snapshot().recent, vec![replacement]);
        assert!(state.restore(false));
        assert_eq!(state.selected_color(), original);
        assert!(state.restore(true));
        assert_eq!(state.selected_color(), Some(replacement));
    }
}

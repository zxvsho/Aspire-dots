use aspire_core::colors::{self, RgbColor};
use aspire_core::theme_engine::{self, Engine};
use gdk_pixbuf::prelude::PixbufAnimationExtManual;
use gtk::gdk::{Key, ModifierType};
use gtk::gio;
use gtk::glib::{self, Propagation};
use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ContentFit, CssProvider,
    DropDown, FlowBox, Label, Orientation, Picture, PolicyType, ScrolledWindow,
};
use gtk4_layer_shell::{KeyboardMode, Layer, LayerShell};
use relm4::{ComponentParts, ComponentSender, RelmApp, SimpleComponent};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const WIN_W: i32 = 1080;
const WIN_H: i32 = 700;
const THUMB_PX: i32 = 960;
const TILE_W: i32 = 328;
const TILE_H: i32 = 185;
const TILE_BORDER_PX: i32 = 2;
const CAROUSEL_BORDER_PX: i32 = 2;
const BACKENDS: [&str; 10] = [
    "swaybg",
    "swww",
    "awww",
    "wallutils",
    "hyprpaper",
    "mpvpaper",
    "gslapper",
    "xwallpaper",
    "feh",
    "linux-wallpaperengine",
];
const FILLS: [&str; 5] = ["fill", "stretch", "fit", "center", "tile"];
const SORT_MODES: [&str; 4] = ["random", "modified", "created", "oldest"];
const FOLDER_PICKER_TITLE: &str = "Aspire Background — Seleccionar carpeta de fondos";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PreviewMode {
    #[default]
    Grid,
    Compact,
    Focus,
    Carousel,
}

impl PreviewMode {
    const ALL: [Self; 4] = [Self::Grid, Self::Compact, Self::Focus, Self::Carousel];

    fn key(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Compact => "compact",
            Self::Focus => "focus",
            Self::Carousel => "carousel",
        }
    }

    fn columns(self) -> u32 {
        match self {
            Self::Grid | Self::Carousel => 3,
            Self::Compact => 5,
            Self::Focus => 1,
        }
    }

    fn is_gallery(self) -> bool {
        matches!(self, Self::Grid | Self::Compact)
    }
}
#[derive(Clone)]
struct BgConfig {
    folder: String,
    backend: String,
    monitors: String,
    monitor_wallpapers: HashMap<String, String>,
    fill: String,
    sort: String,
    sort_mode: String,
    subfolders: bool,
    show_hidden: bool,
    zen_mode: bool,
    preview_mode: PreviewMode,
    color: String,
    wallpaper: String,
    post_command: String,
}

fn home() -> String {
    dirs::home_dir()
        .map(|h| h.display().to_string())
        .unwrap_or_default()
}

fn ini_path() -> String {
    if let Ok(path) = std::env::var("ASPIRE_BG_CONFIG") {
        return path;
    }
    format!("{}/.config/aspire-bg/config.ini", home())
}

fn legacy_ini_path() -> String {
    format!("{}/.config/waypaper/config.ini", home())
}

/// Primera ejecución: hereda la config de waypaper (si existe) una sola vez.
/// El `post_command` antiguo se vacía porque el color ya lo lleva aspire-bg.
fn ensure_config() {
    let path = ini_path();
    if std::path::Path::new(&path).is_file() {
        return;
    }
    let Ok(text) = std::fs::read_to_string(legacy_ini_path()) else {
        return;
    };
    if let Some(dir) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        if line.trim_start().starts_with("post_command") && line.contains("cambio_color.sh") {
            out.push_str("post_command = ");
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    let _ = std::fs::write(&path, out);
}

fn load_config() -> BgConfig {
    ensure_config();
    let mut cfg = BgConfig {
        folder: format!("{}/Imágenes/Fondos", home()),
        backend: "swaybg".to_string(),
        monitors: "All".to_string(),
        monitor_wallpapers: HashMap::new(),
        fill: "fill".to_string(),
        sort: "name".to_string(),
        sort_mode: "random".to_string(),
        subfolders: false,
        show_hidden: false,
        zen_mode: false,
        preview_mode: PreviewMode::Grid,
        color: "#000000".to_string(),
        wallpaper: String::new(),
        post_command: String::new(),
    };
    let Ok(text) = std::fs::read_to_string(ini_path()) else {
        return cfg;
    };
    let mut section = String::new();
    let mut preview_mode = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_lowercase();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        if section.is_empty() || section == "settings" {
            match k {
                "folder" => cfg.folder = shellexpand_home(v),
                "backend" => cfg.backend = v.to_string(),
                "monitors" => cfg.monitors = v.to_string(),
                "monitor_wallpapers" => match decode_monitor_wallpapers(v) {
                    Some(wallpapers) => cfg.monitor_wallpapers = wallpapers,
                    None => eprintln!("aspire-bg: invalid monitor_wallpapers value in config"),
                },
                "fill" => cfg.fill = v.to_string(),
                "sort" => cfg.sort = v.to_string(),
                "sort_mode" => cfg.sort_mode = v.to_string(),
                "subfolders" => cfg.subfolders = v.eq_ignore_ascii_case("true"),
                "show_hidden" => cfg.show_hidden = v.eq_ignore_ascii_case("true"),
                "zen_mode" => cfg.zen_mode = v.eq_ignore_ascii_case("true"),
                "carousel_mode" => {
                    cfg.preview_mode = if v.eq_ignore_ascii_case("true") {
                        PreviewMode::Carousel
                    } else {
                        PreviewMode::Grid
                    };
                }
                "preview_mode" => {
                    preview_mode = PreviewMode::ALL.into_iter().find(|mode| mode.key() == v);
                }
                "color" => cfg.color = v.to_string(),
                "wallpaper" => cfg.wallpaper = shellexpand_home(v),
                "post_command" => cfg.post_command = v.to_string(),
                _ => {}
            }
        }
    }
    cfg.preview_mode = preview_mode.unwrap_or(cfg.preview_mode);
    cfg
}

fn shellexpand_home(s: &str) -> String {
    if let Some(rest) = s.strip_prefix("~/") {
        format!("{}/{rest}", home())
    } else {
        s.to_string()
    }
}

fn encode_monitor_component(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'.' | b'_' | b'-' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn decode_monitor_component(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let pair = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            decoded.push(u8::from_str_radix(pair, 16).ok()?);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

fn encode_monitor_wallpapers(wallpapers: &HashMap<String, String>) -> String {
    let mut entries: Vec<_> = wallpapers.iter().collect();
    entries.sort_by(|(left, _), (right, _)| left.cmp(right));
    entries
        .into_iter()
        .map(|(monitor, path)| {
            format!(
                "{}={}",
                encode_monitor_component(monitor),
                encode_monitor_component(path)
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn decode_monitor_wallpapers(value: &str) -> Option<HashMap<String, String>> {
    let mut wallpapers = HashMap::new();
    if value.trim().is_empty() {
        return Some(wallpapers);
    }
    for entry in value.split(',') {
        let (monitor, path) = entry.split_once('=')?;
        let monitor = decode_monitor_component(monitor)?;
        let path = decode_monitor_component(path)?;
        if monitor.is_empty() || path.is_empty() {
            return None;
        }
        wallpapers.insert(monitor, path);
    }
    Some(wallpapers)
}

/// Reescribe las claves conocidas preservando el resto del ini.
fn save_config(cfg: &BgConfig) {
    if let Err(error) = write_config(cfg, false) {
        eprintln!("aspire-bg: cannot save {}: {error}", ini_path());
    }
}

fn write_config(cfg: &BgConfig, save_wallpaper: bool) -> Result<(), String> {
    let settings_keys = [
        "folder",
        "backend",
        "monitors",
        "monitor_wallpapers",
        "fill",
        "sort",
        "sort_mode",
        "subfolders",
        "show_hidden",
        "zen_mode",
        "preview_mode",
        "carousel_mode",
        "color",
        "wallpaper",
        "post_command",
    ];
    let settings_vals = [
        cfg.folder.clone(),
        cfg.backend.clone(),
        cfg.monitors.clone(),
        encode_monitor_wallpapers(&cfg.monitor_wallpapers),
        cfg.fill.clone(),
        cfg.sort.clone(),
        cfg.sort_mode.clone(),
        (if cfg.subfolders { "True" } else { "False" }).to_string(),
        (if cfg.show_hidden { "True" } else { "False" }).to_string(),
        (if cfg.zen_mode { "True" } else { "False" }).to_string(),
        cfg.preview_mode.key().to_string(),
        (if cfg.preview_mode == PreviewMode::Carousel {
            "True"
        } else {
            "False"
        })
        .to_string(),
        cfg.color.clone(),
        cfg.wallpaper.clone(),
        cfg.post_command.clone(),
    ];
    let mut lines: Vec<String> = std::fs::read_to_string(ini_path())
        .map(|t| t.lines().map(|l| l.to_string()).collect())
        .unwrap_or_default();

    let mut seen_settings = vec![false; settings_keys.len()];
    let mut section = String::new();
    let mut settings_header: Option<usize> = None;

    for (i, line) in lines.iter_mut().enumerate() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            section = t[1..t.len() - 1].trim().to_lowercase();
            if section == "settings" {
                settings_header = Some(i);
            }
            continue;
        }
        let Some((k, _)) = t.split_once('=') else {
            continue;
        };
        let k = k.trim();
        if section.is_empty() || section == "settings" {
            if let Some(idx) = settings_keys.iter().position(|x| *x == k) {
                if save_wallpaper || !matches!(k, "wallpaper" | "monitor_wallpapers") {
                    *line = format!("{} = {}", settings_keys[idx], settings_vals[idx]);
                }
                seen_settings[idx] = true;
            }
        }
    }

    // Asegura [Settings].
    if settings_header.is_none() {
        let mut block = vec!["[Settings]".to_string()];
        for (i, k) in settings_keys.iter().enumerate() {
            if !seen_settings[i] {
                block.push(format!("{} = {}", k, settings_vals[i]));
                seen_settings[i] = true;
            }
        }
        block.push(String::new());
        let mut new_lines = block;
        new_lines.extend(lines);
        lines = new_lines;
        // recalcula header
        settings_header = Some(0);
    }

    // Inserta settings faltantes tras el header.
    let missing_settings: Vec<usize> = (0..settings_keys.len())
        .filter(|&i| !seen_settings[i])
        .collect();
    if !missing_settings.is_empty() {
        let hi = settings_header.unwrap();
        // insertar en orden, de atrás a delante
        for &i in missing_settings.iter().rev() {
            lines.insert(
                hi + 1,
                format!("{} = {}", settings_keys[i], settings_vals[i]),
            );
        }
    }

    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    let path = PathBuf::from(ini_path());
    let path = path.canonicalize().unwrap_or(path);
    if let Some(parent) = path.parent().filter(|path| !path.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    glib::file_set_contents(path, out.as_bytes()).map_err(|error| error.to_string())
}

fn is_image(name: &str) -> bool {
    matches!(
        std::path::Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase()
            .as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "bmp"
            | "gif"
            | "mp4"
            | "m4v"
            | "webm"
            | "mkv"
            | "mov"
            | "avi"
            | "ogv"
    )
}

fn is_video(path: &str) -> bool {
    matches!(
        Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "mp4" | "m4v" | "webm" | "mkv" | "mov" | "avi" | "ogv"
    )
}

fn walk_images(folder: &str, recursive: bool, hidden: bool) -> Vec<String> {
    let mut images = Vec::new();
    for_each_wallpaper(folder, recursive, hidden, |path| {
        images.push(path.to_string_lossy().into_owned());
    });
    images
}

fn for_each_wallpaper(folder: &str, recursive: bool, hidden: bool, mut visit: impl FnMut(PathBuf)) {
    use std::os::unix::fs::MetadataExt;

    let mut stack = vec![PathBuf::from(folder)];
    let mut visited = HashSet::new();
    while let Some(dir) = stack.pop() {
        if recursive {
            let Ok(metadata) = dir.metadata() else {
                continue;
            };
            if !visited.insert((metadata.dev(), metadata.ino())) {
                continue;
            }
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let name = e.file_name();
            if !hidden && name.to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(file_type) = e.file_type() else {
                continue;
            };
            let path = e.path();
            let is_dir =
                file_type.is_dir() || (recursive && file_type.is_symlink() && path.is_dir());
            if is_dir {
                if recursive {
                    stack.push(path);
                }
            } else if is_image(&name.to_string_lossy())
                && (file_type.is_file() || (file_type.is_symlink() && path.is_file()))
            {
                visit(path);
            }
        }
    }
}

fn sample_images(
    folder: &str,
    recursive: bool,
    hidden: bool,
    sort_mode: &str,
    n: usize,
    previous: &[String],
) -> Vec<String> {
    if n == 0 {
        return Vec::new();
    }
    let previous: std::collections::HashSet<_> = previous.iter().map(String::as_str).collect();
    if sort_mode == "random" {
        // Reservoir sampling: O(N), memoria O(n).
        let mut reservoir: Vec<String> = Vec::with_capacity(n);
        let mut fallback = Vec::new();
        let mut count: u64 = 0;
        let mut seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64)
            .unwrap_or(0x9e3779b9)
            ^ (std::process::id() as u64);
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for_each_wallpaper(folder, recursive, hidden, |path| {
            let path = path.to_string_lossy().into_owned();
            if previous.contains(path.as_str()) {
                fallback.push(path);
                return;
            }
            count += 1;
            if reservoir.len() < n {
                reservoir.push(path);
            } else {
                let index = (rnd() % count) as usize;
                if index < n {
                    reservoir[index] = path;
                }
            }
        });
        if previous.is_empty() {
            return reservoir;
        }
        let mut selection = order_images(reservoir, "random");
        selection.extend(
            order_images(fallback, "random")
                .into_iter()
                .take(n - selection.len()),
        );
        selection
    } else {
        use std::collections::BinaryHeap;

        let mut heap = BinaryHeap::new();
        for_each_wallpaper(folder, recursive, hidden, |path| {
            let Ok(metadata) = path.metadata() else {
                return;
            };
            let date = if sort_mode == "created" {
                metadata.created().or_else(|_| metadata.modified())
            } else {
                metadata.modified()
            };
            let Ok(date) = date else { return };
            let timestamp = match date.duration_since(UNIX_EPOCH) {
                Ok(duration) => duration.as_nanos() as i128,
                Err(error) => -(error.duration().as_nanos() as i128),
            };
            let key = if sort_mode == "oldest" {
                timestamp
            } else {
                -timestamp
            };
            heap.push((
                previous.contains(path.to_string_lossy().as_ref()),
                key,
                path,
            ));
            if heap.len() > n {
                heap.pop();
            }
        });
        heap.into_sorted_vec()
            .into_iter()
            .map(|(_, _, path)| path.to_string_lossy().into_owned())
            .collect()
    }
}

fn order_images(mut v: Vec<String>, sort: &str) -> Vec<String> {
    if sort == "random" {
        let mut seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64)
            .unwrap_or(0x9e3779b9)
            ^ (std::process::id() as u64);
        // xorshift64
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for i in (1..v.len()).rev() {
            let j = (rnd() as usize) % (i + 1);
            v.swap(i, j);
        }
    } else {
        v.sort();
    }
    v
}

/// Backends con binario presente. Si no hay ninguno, la UI lo dice y
/// no se puede aplicar.
fn available_backends() -> Vec<String> {
    BACKENDS
        .iter()
        .filter(|backend| {
            let command = match **backend {
                "wallutils" => "setwallpaper",
                "hyprpaper" => "hyprctl",
                command => command,
            };
            backend_bin(command).is_some()
        })
        .map(|s| s.to_string())
        .collect()
}

fn backend_bin(backend: &str) -> Option<String> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(backend))
        .find(|path| {
            use std::os::unix::fs::PermissionsExt;
            path.metadata().is_ok_and(|metadata| {
                metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
            })
        })
        .map(|path| path.to_string_lossy().into_owned())
}

fn stop_persistent_wallpapers() {
    for name in [
        "swaybg",
        "mpvpaper",
        "gslapper",
        "linux-wallpaperengine",
        "swww-daemon",
        "awww-daemon",
    ] {
        let _ = std::process::Command::new("pkill")
            .args(["-x", name])
            .output();
    }
}

fn wallpaper_targets(cfg: &BgConfig, path: &str) -> Vec<(Option<String>, String)> {
    if cfg.monitor_wallpapers.is_empty() {
        return if cfg.monitors == "All" {
            vec![(None, path.to_string())]
        } else {
            vec![(Some(cfg.monitors.clone()), path.to_string())]
        };
    }

    let mut wallpapers = cfg.monitor_wallpapers.clone();
    for monitor in monitor_list()
        .into_iter()
        .filter(|monitor| monitor != "All")
    {
        wallpapers
            .entry(monitor)
            .or_insert_with(|| cfg.wallpaper.clone());
    }
    let mut targets: Vec<_> = wallpapers
        .into_iter()
        .filter(|(_, wallpaper)| !wallpaper.is_empty())
        .map(|(monitor, wallpaper)| (Some(monitor), wallpaper))
        .collect();
    targets.sort_by(|(left, _), (right, _)| left.cmp(right));
    targets
}

fn same_wallpaper_on_all_targets(targets: &[(Option<String>, String)]) -> Option<&str> {
    let (first_monitor, first_path) = targets.first()?;
    if first_monitor.is_none() || targets.iter().all(|(_, path)| path == first_path) {
        Some(first_path)
    } else {
        None
    }
}

fn run_checked(mut command: std::process::Command, label: &str) -> Result<(), String> {
    let output = command
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| format!("{label}: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if detail.is_empty() {
            Err(format!("{label}: exited with {}", output.status))
        } else {
            Err(format!("{label}: {detail}"))
        }
    }
}

fn set_wallpaper(cfg: &BgConfig, path: &str) -> Result<(), String> {
    let targets = wallpaper_targets(cfg, path);
    if targets.is_empty() {
        return Err("No wallpapers are assigned to connected monitors".to_string());
    }
    if !matches!(cfg.backend.as_str(), "mpvpaper" | "gslapper")
        && targets.iter().any(|(_, path)| is_video(path))
    {
        return Err(format!(
            "{} cannot play video files; choose mpvpaper or gslapper",
            cfg.backend
        ));
    }
    match cfg.backend.as_str() {
        "swww" | "awww" => {
            let bin = if cfg.backend == "awww" {
                "awww"
            } else {
                "swww"
            };
            let daemon = format!("{bin}-daemon");
            if backend_bin(&daemon).is_none() && backend_bin(bin).is_none() {
                return Err(format!("{bin} is not installed"));
            }
            stop_persistent_wallpapers();
            if std::process::Command::new("pgrep")
                .args(["-x", &daemon])
                .output()
                .is_ok_and(|o| o.stdout.is_empty())
            {
                std::process::Command::new("setsid")
                    .arg(&daemon)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .map_err(|error| format!("start {daemon}: {error}"))?;
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            for (monitor, wallpaper) in &targets {
                let mut cmd = std::process::Command::new(bin);
                cmd.args(["img", wallpaper]);
                if let Some(monitor) = monitor {
                    cmd.args(["-o", monitor]);
                }
                run_checked(cmd, bin)?;
            }
        }
        "wallutils" => {
            if backend_bin("setwallpaper").is_none() {
                return Err("setwallpaper is not installed".to_string());
            }
            let wallpaper = same_wallpaper_on_all_targets(&targets).ok_or_else(|| {
                "wallutils cannot apply different wallpapers per monitor".to_string()
            })?;
            stop_persistent_wallpapers();
            let mut command = std::process::Command::new("setwallpaper");
            command.arg(wallpaper);
            run_checked(command, "wallutils")?;
        }
        "hyprpaper" => {
            if backend_bin("hyprctl").is_none() {
                return Err("hyprctl is not installed".to_string());
            }
            stop_persistent_wallpapers();
            for (monitor, wallpaper) in &targets {
                let mut preload = std::process::Command::new("hyprctl");
                preload.args(["hyprpaper", "preload", wallpaper]);
                run_checked(preload, "hyprpaper preload")?;
                let target = monitor
                    .as_ref()
                    .map(|monitor| format!("{monitor},{wallpaper}"))
                    .unwrap_or_else(|| wallpaper.clone());
                let mut apply = std::process::Command::new("hyprctl");
                apply.args(["hyprpaper", "wallpaper", &target]);
                run_checked(apply, "hyprpaper wallpaper")?;
            }
        }
        "mpvpaper" => {
            if backend_bin("mpvpaper").is_none() {
                return Err("mpvpaper is not installed".to_string());
            }
            stop_persistent_wallpapers();
            for (monitor, wallpaper) in &targets {
                let output = monitor.as_deref().unwrap_or("*");
                std::process::Command::new("setsid")
                    .args([
                        "--fork",
                        "mpvpaper",
                        "-o",
                        "no-audio loop hwdec=auto",
                        output,
                        wallpaper,
                    ])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .map_err(|error| format!("start mpvpaper: {error}"))?;
            }
        }
        "gslapper" => {
            if backend_bin("gslapper").is_none() {
                return Err("gslapper is not installed".to_string());
            }
            stop_persistent_wallpapers();
            for (monitor, wallpaper) in &targets {
                let output = monitor.as_deref().unwrap_or("*");
                std::process::Command::new("setsid")
                    .args(["--fork", "gslapper", output, wallpaper])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .map_err(|error| format!("start gslapper: {error}"))?;
            }
        }
        "linux-wallpaperengine" => {
            if backend_bin("linux-wallpaperengine").is_none() {
                return Err("linux-wallpaperengine is not installed".to_string());
            }
            let wallpaper = same_wallpaper_on_all_targets(&targets).ok_or_else(|| {
                "linux-wallpaperengine cannot apply different wallpapers per monitor".to_string()
            })?;
            stop_persistent_wallpapers();
            std::process::Command::new("setsid")
                .args(["--fork", "linux-wallpaperengine", wallpaper])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|error| format!("start linux-wallpaperengine: {error}"))?;
        }
        "feh" => {
            if backend_bin("feh").is_none() {
                return Err("feh is not installed".to_string());
            }
            let wallpaper = same_wallpaper_on_all_targets(&targets).ok_or_else(|| {
                "feh cannot apply different wallpapers per monitor on Wayland".to_string()
            })?;
            stop_persistent_wallpapers();
            let mode = match cfg.fill.as_str() {
                "tile" => "--bg-tile",
                "center" => "--bg-center",
                "stretch" => "--bg-scale",
                "fit" => "--bg-max",
                _ => "--bg-fill",
            };
            let mut command = std::process::Command::new("feh");
            command.args([mode, wallpaper]);
            run_checked(command, "feh")?;
        }
        "xwallpaper" => {
            if backend_bin("xwallpaper").is_none() {
                return Err("xwallpaper is not installed".to_string());
            }
            let wallpaper = same_wallpaper_on_all_targets(&targets).ok_or_else(|| {
                "xwallpaper cannot apply different wallpapers per monitor on Wayland".to_string()
            })?;
            stop_persistent_wallpapers();
            let mode = match cfg.fill.as_str() {
                "tile" => "--tile",
                "center" => "--center",
                "stretch" => "--stretch",
                _ => "--zoom",
            };
            let mut command = std::process::Command::new("xwallpaper");
            command.args([mode, wallpaper]);
            run_checked(command, "xwallpaper")?;
        }
        _ => {
            if backend_bin("swaybg").is_none() {
                return Err("swaybg is not installed".to_string());
            }
            stop_persistent_wallpapers();
            for (monitor, wallpaper) in &targets {
                let mut cmd = std::process::Command::new("setsid");
                cmd.arg("swaybg");
                if let Some(monitor) = monitor {
                    cmd.args(["-o", monitor]);
                }
                cmd.args(["-i", wallpaper, "-m", &cfg.fill, "-c", &cfg.color]);
                cmd.stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .map_err(|error| format!("start swaybg: {error}"))?;
            }
        }
    }
    Ok(())
}

/// Pone el fondo, lo persiste y lanza el `post_command` externo si existe.
/// El color lo aplica `theme_engine` aparte (así cambiar ajuste/monitor no
/// recalcula la paleta).
fn record_wallpaper(cfg: &mut BgConfig, path: &str, monitors: &[String]) {
    record_wallpaper_assignment(
        &cfg.monitors,
        &mut cfg.wallpaper,
        &mut cfg.monitor_wallpapers,
        monitors,
        path,
    );
}

fn record_wallpaper_assignment(
    selected_monitor: &str,
    wallpaper: &mut String,
    assignments: &mut HashMap<String, String>,
    monitors: &[String],
    path: &str,
) {
    if selected_monitor == "All" {
        *wallpaper = path.to_string();
        assignments.clear();
    } else {
        if assignments.is_empty() && !wallpaper.is_empty() {
            for monitor in monitors.iter().filter(|monitor| monitor.as_str() != "All") {
                assignments.insert(monitor.clone(), wallpaper.clone());
            }
        }
        assignments.insert(selected_monitor.to_string(), path.to_string());
    }
}

fn apply_wallpaper(cfg: &mut BgConfig, path: &str, no_post: bool) -> Result<(), String> {
    let absolute = Path::new(path)
        .canonicalize()
        .map_err(|error| format!("{path}: {error}"))?;
    let path = absolute
        .to_str()
        .filter(|_| {
            absolute.is_file() || (cfg.backend == "linux-wallpaperengine" && absolute.is_dir())
        })
        .ok_or_else(|| format!("Invalid wallpaper: {}", absolute.display()))?;
    let saved = load_config();
    let mut next_cfg = cfg.clone();
    next_cfg.wallpaper = saved.wallpaper;
    next_cfg.monitor_wallpapers = saved.monitor_wallpapers;
    record_wallpaper(&mut next_cfg, path, &monitor_list());
    set_wallpaper(&next_cfg, path)?;
    write_config(&next_cfg, true).map_err(|error| format!("Cannot save the wallpaper: {error}"))?;
    if let Err(error) = aspire_core::state::save_last_wallpaper(&absolute) {
        eprintln!("aspire-bg: cannot update the shared wallpaper record: {error:#}");
    }
    if !no_post && !next_cfg.post_command.is_empty() {
        let cmd = next_cfg
            .post_command
            .replace("$wallpaper", path)
            .replace("$monitor", &next_cfg.monitors);
        let _ = std::process::Command::new("bash")
            .args(["-c", &cmd])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
    *cfg = next_cfg;
    Ok(())
}

/// Reaplica el fondo actual (sin tocar la paleta) tras cambiar
/// motor de fondos, monitor o ajuste.
fn reapply_wallpaper(ui: &Ui) {
    let saved = load_config();
    let mut cfg = ui.config.borrow_mut();
    cfg.wallpaper = saved.wallpaper;
    cfg.monitor_wallpapers = saved.monitor_wallpapers;
    let wallpaper = selected_wallpaper(&cfg).to_string();
    if wallpaper.is_empty() || !Path::new(&wallpaper).is_file() {
        return;
    }
    if let Err(e) = set_wallpaper(&cfg, &wallpaper) {
        set_status(ui, &format!("Error applying wallpaper: {e}"));
    }
}

fn pick_random(images: &[String], exclude: &str) -> Option<String> {
    let pool: Vec<&String> = images.iter().filter(|p| p.as_str() != exclude).collect();
    if pool.is_empty() {
        return images.first().cloned();
    }
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(0)
        ^ (std::process::id() as usize);
    pool.get(seed % pool.len()).map(|s| (*s).clone())
}

fn pick_next(images: &[String], current: &str) -> Option<String> {
    if images.is_empty() {
        return None;
    }
    let i = images.iter().position(|p| p == current).map(|i| i + 1);
    match i {
        Some(n) if n < images.len() => Some(images[n].clone()),
        _ => images.first().cloned(),
    }
}

fn cache_path(path: &str, video: bool) -> Option<PathBuf> {
    let md = std::fs::metadata(path).ok()?;
    let mtime = md.modified().ok();
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    mtime.hash(&mut h);
    md.len().hash(&mut h);
    THUMB_PX.hash(&mut h);
    2_u8.hash(&mut h); // Cache format version.
    Some(PathBuf::from(format!(
        "{}/.cache/aspire-bg/{:016x}.{}",
        home(),
        h.finish(),
        if video { "gif" } else { "png" }
    )))
}

struct Thumbnail {
    width: i32,
    height: i32,
    stride: usize,
    format: gtk::gdk::MemoryFormat,
    pixels: glib::Bytes,
    animation: Option<PathBuf>,
}

fn generate_video_preview(path: &str, cache: &Path) -> Option<()> {
    let parent = cache.parent()?;
    std::fs::create_dir_all(parent).ok()?;
    let (file, temp) = gtk::gio::File::new_tmp(Some("aspire-bg-XXXXXX")).ok()?;
    let temp_path = file.path()?;
    drop(temp);
    let result = std::process::Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            path,
            "-t",
            "1.5",
            "-an",
            "-vf",
            "fps=8,scale=320:320:force_original_aspect_ratio=decrease",
            "-loop",
            "0",
            "-f",
            "gif",
            "-y",
        ])
        .arg(&temp_path)
        .output();
    // The source and cache can be on different filesystems; publish via GIO.
    let published = match result {
        Ok(output) if output.status.success() => file
            .move_(
                &gtk::gio::File::for_path(cache),
                gtk::gio::FileCopyFlags::OVERWRITE,
                gtk::gio::Cancellable::NONE,
                None,
            )
            .is_ok(),
        Ok(output) => {
            eprintln!(
                "aspire-bg: video preview failed for {path}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
            false
        }
        Err(error) => {
            eprintln!("aspire-bg: cannot run ffmpeg for {path}: {error}");
            false
        }
    };
    let _ = std::fs::remove_file(temp_path);
    published.then_some(())
}

fn read_thumbnail(path: &str) -> Option<Thumbnail> {
    let video = is_video(path);
    let cache = cache_path(path, video)?;
    let pixbuf = if let Ok(pixbuf) = gdk_pixbuf::Pixbuf::from_file(&cache) {
        pixbuf
    } else if video {
        generate_video_preview(path, &cache)?;
        gdk_pixbuf::Pixbuf::from_file(&cache).ok()?
    } else {
        let pixbuf = gdk_pixbuf::Pixbuf::from_file_at_scale(path, THUMB_PX, THUMB_PX, true)
            .ok()?
            .apply_embedded_orientation()?;
        if let Some(parent) = cache.parent() {
            if std::fs::create_dir_all(parent).is_ok() {
                let _ = pixbuf.savev(&cache, "png", &[]);
            }
        }
        pixbuf
    };
    Some(Thumbnail {
        width: pixbuf.width(),
        height: pixbuf.height(),
        stride: pixbuf.rowstride() as usize,
        format: if pixbuf.has_alpha() {
            gtk::gdk::MemoryFormat::R8g8b8a8
        } else {
            gtk::gdk::MemoryFormat::R8g8b8
        },
        pixels: pixbuf.read_pixel_bytes(),
        animation: video.then_some(cache),
    })
}

struct State {
    shown: Vec<String>,
    current: usize,
    thumbs: HashMap<String, gtk::gdk::Texture>,
    pictures: HashMap<String, Picture>,
    video_previews: HashMap<String, PathBuf>,
    video_preview: Option<(String, glib::SourceId)>,
    thumbnail_task: Option<glib::JoinHandle<()>>,
    sample_task: Option<glib::JoinHandle<()>>,
}

#[derive(Clone)]
struct Ui {
    window: ApplicationWindow,
    card: GtkBox,
    provider: CssProvider,
    grid: FlowBox,
    scroll: ScrolledWindow,
    gallery_status: Label,
    local_display: gtk::Stack,
    preview_box: GtkBox,
    carousel_frame: gtk::Overlay,
    carousel_picture: Picture,
    carousel_sides: Vec<(gtk::Overlay, Picture)>,
    preview_caption: Label,
    view_toggle: Button,
    folder_picker_open: Rc<Cell<bool>>,
    backends: Rc<Vec<String>>,
    backend_drop: DropDown,
    monitor_drop: DropDown,
    fill_drop: DropDown,
    sort_drop: DropDown,
    sub_check: CheckButton,
    hidden_check: CheckButton,
    state: Rc<RefCell<State>>,
    config: Rc<RefCell<BgConfig>>,
    /// Si viene de `--create-tinty-theme`: sistema base16/base24.
    theme_system: Option<String>,
    busy: Arc<AtomicBool>,
    bar: GtkBox,
}

struct BgAppInit {
    config: BgConfig,
    theme_system: Option<String>,
}

#[derive(Debug)]
enum BgMsg {
    Close,
    ApplyCurrent,
    ApplyRandom,
    Refresh,
    ChooseFolder,
    MoveSelection { delta: isize, by_row: bool },
    CyclePreview,
}

struct BgApp {
    ui: Ui,
}

impl SimpleComponent for BgApp {
    type Init = BgAppInit;
    type Input = BgMsg;
    type Output = ();
    type Widgets = ();
    type Root = ApplicationWindow;

    fn init_root() -> Self::Root {
        ApplicationWindow::builder()
            .title("Aspire Background")
            .build()
    }

    fn init(
        init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let ui = build_ui(root, init.config, init.theme_system, sender.clone());
        if !std::path::Path::new(&ui.config.borrow().folder).is_dir() {
            let s = sender.clone();
            glib::idle_add_local_once(move || s.input(BgMsg::ChooseFolder));
        }
        ComponentParts {
            model: Self { ui },
            widgets: (),
        }
    }

    fn update(&mut self, message: Self::Input, _sender: ComponentSender<Self>) {
        match message {
            BgMsg::Close => self.ui.window.close(),
            BgMsg::ApplyCurrent => apply_current(&self.ui),
            BgMsg::ApplyRandom => apply_random(&self.ui),
            BgMsg::Refresh => {
                let prefer_new = self.ui.config.borrow().preview_mode != PreviewMode::Carousel;
                resample(&self.ui, prefer_new);
            }
            BgMsg::ChooseFolder => choose_folder(&self.ui),
            BgMsg::MoveSelection { delta, by_row } => {
                move_selection(&self.ui, delta, by_row);
            }
            BgMsg::CyclePreview => {
                let current = self.ui.config.borrow().preview_mode;
                let next = (current as usize + 1) % PreviewMode::ALL.len();
                set_preview_mode(&self.ui, PreviewMode::ALL[next]);
            }
        }
    }
}

fn hex(c: Option<RgbColor>, fallback: &str) -> String {
    c.map(|v| format!("#{:02x}{:02x}{:02x}", v.r, v.g, v.b))
        .unwrap_or_else(|| fallback.to_string())
}

fn set_status(_ui: &Ui, text: &str) {
    if text.starts_with("Error") {
        eprintln!("aspire-bg: {text}");
        notify("Wallpaper error", text, true);
    }
}

fn notify(title: &str, message: &str, critical: bool) {
    let mut command = std::process::Command::new("notify-send");
    command.args(["--app-name=Aspire Background"]);
    if critical {
        command.args(["--urgency=critical"]);
    }
    match command.args([title, message]).output() {
        Ok(output) if output.status.success() => {}
        Ok(output) => eprintln!(
            "aspire-bg: notify-send failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ),
        Err(error) => eprintln!("aspire-bg: cannot run notify-send: {error}"),
    }
}

fn notify_wallpaper_changed() {
    notify(
        "Wallpaper changed",
        "Your wallpaper has been updated",
        false,
    );
}

fn reload_css(ui: &Ui) {
    ui.provider.load_from_string(&build_css());
}

/// Ejecuta el trabajo de color en un hilo y refleja el resultado en la barra.
fn run_color_job<F>(ui: &Ui, job: F, quit_on_ok: bool)
where
    F: FnOnce() -> Result<String, String> + Send + 'static,
{
    if ui.busy.swap(true, Ordering::AcqRel) {
        return;
    }
    set_status(ui, "Applying colors...");
    let slot: Arc<Mutex<Option<Result<String, String>>>> = Arc::new(Mutex::new(None));
    let slot_thread = slot.clone();
    std::thread::spawn(move || {
        let result = job();
        if let Ok(mut guard) = slot_thread.lock() {
            *guard = Some(result);
        }
    });
    let ui_t = ui.clone();
    glib::timeout_add_local(Duration::from_millis(120), move || {
        let result = slot.lock().ok().and_then(|mut guard| guard.take());
        match result {
            Some(Ok(message)) => {
                ui_t.busy.store(false, Ordering::Release);
                set_status(&ui_t, &message);
                reload_css(&ui_t);
                if quit_on_ok {
                    ui_t.window.close();
                }
                glib::ControlFlow::Break
            }
            Some(Err(error)) => {
                ui_t.busy.store(false, Ordering::Release);
                set_status(&ui_t, &format!("Error: {error}"));
                glib::ControlFlow::Break
            }
            None => glib::ControlFlow::Continue,
        }
    });
}

fn selected_wallpaper(cfg: &BgConfig) -> &str {
    if cfg.monitors == "All" {
        &cfg.wallpaper
    } else {
        cfg.monitor_wallpapers
            .get(&cfg.monitors)
            .map(String::as_str)
            .unwrap_or(&cfg.wallpaper)
    }
}

/// Cambiar el fondo conserva la paleta; crear un esquema Tinty es explícito.
fn start_color_job(ui: &Ui, path: String, system: String) {
    run_color_job(
        ui,
        move || {
            let scheme = theme_engine::create_tinty_scheme(Path::new(&path), &system)
                .map_err(|e| format!("crear tema tinty: {e:#}"))?;
            theme_engine::apply_tinty_scheme(&scheme)
                .map_err(|e| format!("apply Tinty theme: {e:#}"))?;
            theme_engine::set_active_engine(Engine::Tinty)
                .map_err(|e| format!("activar tinty: {e:#}"))?;
            Ok(format!("Theme created and applied: {scheme}"))
        },
        true,
    );
}

fn build_css() -> String {
    let colors = colors::load_theme_colors();
    let bg = hex(colors.background, "#1e1e2e");
    let alt = hex(colors.background_alt, "#313244");
    let fg = hex(colors.foreground, "#cdd6f4");
    let sel = hex(colors.selected, "#cba6f7");
    let tile_border = TILE_BORDER_PX;
    let carousel_border = CAROUSEL_BORDER_PX;
    format!(
        r#"
.bg-window {{ background-color: transparent; border: none; font-family: "Aspire UI", "JetBrainsMono Nerd Font"; }}
.bg-card {{ background-color: {bg}; border: 1px solid {sel}; border-radius: 0; }}
.bg-card.bg-carousel-mode {{ background-color: transparent; border: none; }}
.bg-bar {{ min-height: 34px; border-bottom: 1px solid {alt}; padding: 1px 14px; background: transparent; }}
.bg-btn {{ background: {alt}; border: 1px solid {alt}; border-radius: 0; color: {fg}; padding: 1px 10px; }}
menubutton.bg-options-button {{ background: transparent; border: none; box-shadow: none; padding: 0; }}
menubutton.bg-options-button > button {{ background: {alt}; border: 1px solid {sel}; border-radius: 0; color: {fg}; padding: 1px 10px; box-shadow: none; }}
menubutton.bg-options-button > button:hover {{ background: {sel}; border-color: {sel}; color: {bg}; }}
.bg-toolbar-btn {{ background: {alt}; border: 1px solid {sel}; border-radius: 0; color: {fg}; padding: 1px 10px; }}
.bg-toolbar-btn:hover {{ background: {sel}; border-color: {sel}; color: {bg}; }}
.bg-btn:hover {{ border-color: {sel}; }}
.bg-status {{ color: {fg}; font-size: 12px; opacity: 0.85; }}
.bg-opt {{ background: transparent; border-bottom: 1px solid {alt}; padding: 6px 20px; }}
.bg-optlabel {{ color: {fg}; font-size: 12px; opacity: 0.7; }}
.bg-grid {{ background: transparent; padding: 12px; }}
.bg-tile {{ background: transparent; border: {tile_border}px solid transparent; border-radius: 0; padding: 4px; box-shadow: none; outline: none; }}
.bg-grid flowboxchild, .bg-grid flowboxchild:focus, .bg-grid flowboxchild:selected {{ outline: none; box-shadow: none; background: transparent; }}
.bg-grid flowboxchild:selected .bg-tile, .bg-grid flowboxchild:focus .bg-tile {{ background: {alt}; border-color: {sel}; }}
.bg-current {{ border-color: {alt}; }}
.bg-thumb {{ background: transparent; }}
.bg-carousel-side {{ opacity: 0.68; }}
.bg-carousel-center {{ border: {carousel_border}px solid {sel}; }}
.bg-focus-preview {{ background: {bg}; border: {carousel_border}px solid {sel}; border-radius: 10px; }}
.bg-preview-caption {{ background: {bg}; padding: 4px 10px; }}
"#
    )
}

fn make_tile(tex: Option<&gtk::gdk::Texture>, is_current: bool) -> (GtkBox, Picture) {
    let tile = GtkBox::new(Orientation::Vertical, 0);
    tile.add_css_class("bg-tile");
    if is_current {
        tile.add_css_class("bg-current");
    }
    let picture = Picture::new();
    picture.set_content_fit(ContentFit::Cover);
    picture.set_size_request(TILE_W, TILE_H);
    picture.set_hexpand(true);
    picture.add_css_class("bg-thumb");
    if let Some(t) = tex {
        picture.set_paintable(Some(t));
    }
    tile.append(&picture);
    (tile, picture)
}

fn rebuild_grid(ui: &Ui) {
    let config = ui.config.borrow();
    let wallpaper = selected_wallpaper(&config);
    let compact = config.preview_mode == PreviewMode::Compact;
    let mut state = ui.state.borrow_mut();
    ui.gallery_status.set_visible(state.shown.is_empty());
    ui.gallery_status.set_text(if state.sample_task.is_some() {
        "Loading wallpapers…"
    } else {
        "No wallpapers. Choose another folder in Options."
    });
    while let Some(child) = ui.grid.first_child() {
        ui.grid.remove(&child);
    }
    state.pictures.clear();
    let State {
        shown,
        thumbs,
        pictures,
        ..
    } = &mut *state;
    for path in shown {
        let (tile, picture) = make_tile(thumbs.get(path), path == wallpaper);
        if compact {
            picture.set_size_request(188, 106);
        }
        ui.grid.append(&tile);
        pictures.insert(path.clone(), picture);
    }
    if state.current >= state.shown.len() {
        state.current = 0;
    }
    if let Some(child) = ui.grid.child_at_index(state.current as i32) {
        ui.grid.select_child(&child);
        scroll_to_child(ui, &child);
    }
    drop(state);
    drop(config);
    update_video_preview(ui);
}

fn update_carousel_neighbors(ui: &Ui) {
    if ui.config.borrow().preview_mode != PreviewMode::Carousel {
        return;
    }
    let state = ui.state.borrow();
    let count = state.shown.len() as isize;
    for ((_, side), offset) in ui.carousel_sides.iter().zip([-2_isize, -1, 1, 2]) {
        let texture = if count > 0 {
            let index = (state.current as isize + offset).rem_euclid(count) as usize;
            state.thumbs.get(&state.shown[index])
        } else {
            None
        };
        side.set_paintable(texture);
    }
}

fn update_video_preview(ui: &Ui) {
    update_carousel_neighbors(ui);
    let mut state = ui.state.borrow_mut();
    if let Some((path, source)) = state.video_preview.take() {
        source.remove();
        if let Some(picture) = state.pictures.get(&path) {
            picture.set_paintable(state.thumbs.get(&path));
        }
    }
    let Some(path) = state.shown.get(state.current).cloned() else {
        ui.carousel_picture
            .set_paintable(None::<&gtk::gdk::Texture>);
        ui.preview_caption.set_text(&ui.gallery_status.text());
        return;
    };
    let name = Path::new(&path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    ui.preview_caption.set_text(&format!(
        "{} / {}  ·  {name}",
        state.current + 1,
        state.shown.len()
    ));
    let picture = if ui.config.borrow().preview_mode.is_gallery() {
        let Some(tile) = state.pictures.get(&path) else {
            return;
        };
        tile.clone()
    } else {
        ui.carousel_picture.clone()
    };
    picture.set_paintable(state.thumbs.get(&path));
    let Some(animation) = state
        .video_previews
        .get(&path)
        .and_then(|cache| gdk_pixbuf::PixbufAnimation::from_file(cache).ok())
    else {
        return;
    };
    let iter = animation.iter(Some(SystemTime::now()));
    picture.set_paintable(Some(&gtk::gdk::Texture::for_pixbuf(&iter.pixbuf())));
    let source = glib::timeout_add_local(Duration::from_millis(40), move || {
        if iter.advance(SystemTime::now()) {
            picture.set_paintable(Some(&gtk::gdk::Texture::for_pixbuf(&iter.pixbuf())));
        }
        glib::ControlFlow::Continue
    });
    state.video_preview = Some((path, source));
}

#[allow(deprecated)]
fn scroll_to_child(ui: &Ui, child: &gtk::FlowBoxChild) {
    let alloc = child.allocation();
    let view_h = ui.scroll.allocation().height();
    if alloc.height() <= 0 || view_h <= 0 {
        return;
    }
    let adj = ui.scroll.vadjustment();
    let target = (alloc.y() + alloc.height() / 2 - view_h / 2) as f64;
    let max = (adj.upper() - adj.page_size()).max(0.0);
    adj.set_value(target.clamp(0.0, max));
}

#[allow(deprecated)]
fn move_selection(ui: &Ui, delta: isize, by_row: bool) {
    let mode = ui.config.borrow().preview_mode;
    let step = if by_row {
        delta * mode.columns() as isize
    } else {
        delta
    };
    let next = {
        let mut st = ui.state.borrow_mut();
        let n = st.shown.len() as isize;
        if n == 0 {
            return;
        }
        st.current = (st.current as isize + step).rem_euclid(n) as usize;
        st.current as i32
    };
    if let Some(child) = ui.grid.child_at_index(next) {
        ui.grid.select_child(&child);
        if mode.is_gallery() {
            scroll_to_child(ui, &child);
        }
    }
}

fn apply_current(ui: &Ui) {
    let path = {
        let state = ui.state.borrow();
        state.shown.get(state.current).cloned()
    };
    if let Some(path) = path {
        apply_selection(ui, path);
    }
}

fn apply_selection(ui: &Ui, path: String) {
    if ui.theme_system.is_some() && is_video(&path) {
        notify(
            "Choose an image",
            "A video cannot be used to create a color theme.",
            false,
        );
        return;
    }
    if ui.busy.load(Ordering::Acquire) {
        return;
    }
    if let Err(e) = apply_wallpaper(&mut ui.config.borrow_mut(), &path, false) {
        notify("Cannot apply wallpaper", &e, true);
        return;
    }
    notify_wallpaper_changed();
    if let Some(system) = ui.theme_system.clone() {
        start_color_job(ui, path, system);
    } else if ui.config.borrow().preview_mode == PreviewMode::Carousel {
        ui.window.close();
    } else {
        rebuild_grid(ui);
    }
}

fn apply_random(ui: &Ui) {
    let (images, wallpaper) = {
        let st = ui.state.borrow();
        (
            st.shown.clone(),
            selected_wallpaper(&ui.config.borrow()).to_string(),
        )
    };
    if let Some(path) = pick_random(&images, &wallpaper) {
        apply_selection(ui, path);
    } else if ui.state.borrow().sample_task.is_some() {
        notify(
            "Wallpapers loading",
            "Please wait for the wallpaper list to load.",
            false,
        );
    } else {
        set_status(ui, "No wallpapers available");
    }
}

fn resample(ui: &Ui, refresh: bool) {
    if refresh && ui.state.borrow().sample_task.is_some() {
        return;
    }
    let cfg = ui.config.borrow().clone();
    let previous = {
        let mut state = ui.state.borrow_mut();
        for task in [state.sample_task.take(), state.thumbnail_task.take()]
            .into_iter()
            .flatten()
        {
            task.abort();
        }
        let shown = std::mem::take(&mut state.shown);
        state.thumbs.clear();
        state.video_previews.clear();
        state.current = 0;
        if refresh {
            shown
        } else {
            Vec::new()
        }
    };
    let (tx, rx) = relm4::channel();
    std::thread::spawn(move || {
        let shown = sample_images(
            &cfg.folder,
            cfg.subfolders,
            cfg.show_hidden,
            &cfg.sort_mode,
            40,
            &previous,
        );
        let _ = tx.send(shown);
    });
    let view = ui.clone();
    let task = glib::spawn_future_local(async move {
        let shown = rx.recv().await;
        view.state.borrow_mut().sample_task.take();
        if let Some(shown) = shown {
            view.state.borrow_mut().shown = shown.clone();
            rebuild_grid(&view);
            load_thumbs(&view, shown);
        } else {
            rebuild_grid(&view);
        }
    });
    ui.state.borrow_mut().sample_task = Some(task);
    rebuild_grid(ui);
}

fn load_thumbs(ui: &Ui, mut paths: Vec<String>) {
    // Un vídeo sin caché puede necesitar ffmpeg. Muestra las fotos primero.
    paths.sort_by_key(|path| is_video(path));
    let (tx, rx) = relm4::channel();
    std::thread::spawn(move || {
        for path in paths {
            let thumbnail = read_thumbnail(&path);
            if tx.send((path, thumbnail)).is_err() {
                break;
            }
        }
    });
    let view = ui.clone();
    let task = glib::spawn_future_local(async move {
        while let Some((path, thumbnail)) = rx.recv().await {
            let Some(thumb) = thumbnail else { continue };
            let texture = gtk::gdk::MemoryTexture::new(
                thumb.width,
                thumb.height,
                thumb.format,
                &thumb.pixels,
                thumb.stride,
            )
            .upcast::<gtk::gdk::Texture>();
            let mut state = view.state.borrow_mut();
            state.thumbs.insert(path.clone(), texture.clone());
            if let Some(animation) = thumb.animation {
                state.video_previews.insert(path.clone(), animation);
            }
            if let Some(picture) = state.pictures.get(&path) {
                picture.set_paintable(Some(&texture));
            }
            let selected = state.shown.get(state.current) == Some(&path);
            drop(state);
            if selected {
                update_video_preview(&view);
            } else {
                update_carousel_neighbors(&view);
            }
        }
        view.state.borrow_mut().thumbnail_task.take();
    });
    ui.state.borrow_mut().thumbnail_task = Some(task);
}

fn drop_index(list: &[&str], value: &str) -> u32 {
    list.iter().position(|s| *s == value).unwrap_or(0) as u32
}

fn set_zen(ui: &Ui, zen: bool) {
    ui.bar.set_visible(!zen);
    ui.config.borrow_mut().zen_mode = zen;
    save_config(&ui.config.borrow());
}

fn set_preview_mode(ui: &Ui, mode: PreviewMode) {
    let previous = ui.config.borrow().preview_mode;
    ui.config.borrow_mut().preview_mode = mode;
    if previous != mode {
        save_config(&ui.config.borrow());
    }
    let carousel = mode == PreviewMode::Carousel;
    let (width, height) = if carousel {
        (1000, 640)
    } else {
        (WIN_W, WIN_H)
    };
    ui.window.set_size_request(width, -1);
    ui.card.set_size_request(width, height);
    for edge in [
        gtk4_layer_shell::Edge::Top,
        gtk4_layer_shell::Edge::Bottom,
        gtk4_layer_shell::Edge::Left,
        gtk4_layer_shell::Edge::Right,
    ] {
        ui.window.set_anchor(edge, carousel);
    }
    ui.card.set_css_classes(if carousel {
        &["bg-card", "bg-carousel-mode"]
    } else {
        &["bg-card"]
    });
    ui.bar
        .set_visible(!carousel && !ui.config.borrow().zen_mode);
    ui.view_toggle.set_label(match mode {
        PreviewMode::Grid => "View: Grid",
        PreviewMode::Compact => "View: Compact",
        PreviewMode::Focus => "View: Focus",
        PreviewMode::Carousel => "View: Carousel",
    });
    if mode.is_gallery() {
        ui.grid.set_min_children_per_line(1);
        ui.grid.set_max_children_per_line(mode.columns());
        ui.grid.set_min_children_per_line(mode.columns());
        ui.local_display.set_visible_child_name("grid");
        ui.grid.grab_focus();
        if mode != previous {
            rebuild_grid(ui);
            return;
        }
    } else {
        let (width, height, fit) = if carousel {
            (520, 400, ContentFit::Cover)
        } else {
            (1000, 560, ContentFit::Contain)
        };
        ui.preview_box.set_valign(if carousel {
            gtk::Align::Fill
        } else {
            gtk::Align::Center
        });
        ui.preview_caption.set_visible(!carousel);
        ui.carousel_frame.set_css_classes(if carousel {
            &["bg-carousel-center"]
        } else {
            &["bg-focus-preview"]
        });
        ui.carousel_frame.set_size_request(width, height);
        ui.carousel_picture.set_content_fit(fit);
        for (frame, _) in &ui.carousel_sides {
            frame.set_visible(carousel);
        }
        ui.local_display.set_visible_child_name("preview");
        ui.carousel_picture.grab_focus();
    }
    update_video_preview(ui);
}

fn connect_signals(ui: &Ui, sender: ComponentSender<BgApp>) {
    {
        let ui_s = ui.clone();
        ui.grid.connect_selected_children_changed(move |_| {
            // During a rebuild, selection changes are handled after all tiles are in place.
            let Ok(mut state) = ui_s.state.try_borrow_mut() else {
                return;
            };
            if let Some(child) = ui_s.grid.selected_children().first() {
                state.current = child.index() as usize;
            }
            drop(state);
            update_video_preview(&ui_s);
        });
    }
    {
        let sender = sender.clone();
        ui.grid.connect_child_activated(move |_, _| {
            sender.input(BgMsg::ApplyCurrent);
        });
    }
    // Cambios de opciones: persisten y (backend/fill/monitor/sort) reescanean.
    {
        let ui_o = ui.clone();
        ui.backend_drop.connect_selected_notify(move |d| {
            let v = ui_o
                .backends
                .get(d.selected() as usize)
                .map(|s| s.as_str())
                .unwrap_or("swaybg");
            ui_o.config.borrow_mut().backend = v.to_string();
            save_config(&ui_o.config.borrow());
            reapply_wallpaper(&ui_o);
        });
    }
    {
        let ui_o = ui.clone();
        ui.monitor_drop.connect_selected_notify(move |d| {
            let mons = monitor_list();
            let v = mons
                .get(d.selected() as usize)
                .map(|s| s.as_str())
                .unwrap_or("All");
            ui_o.config.borrow_mut().monitors = v.to_string();
            save_config(&ui_o.config.borrow());
        });
    }
    {
        let ui_o = ui.clone();
        ui.fill_drop.connect_selected_notify(move |d| {
            let v = FILLS.get(d.selected() as usize).unwrap_or(&"fill");
            ui_o.config.borrow_mut().fill = v.to_string();
            save_config(&ui_o.config.borrow());
            reapply_wallpaper(&ui_o);
        });
    }
    {
        let ui_o = ui.clone();
        ui.sort_drop.connect_selected_notify(move |d| {
            let v = SORT_MODES
                .get(d.selected() as usize)
                .copied()
                .unwrap_or("random");
            ui_o.config.borrow_mut().sort_mode = v.to_string();
            save_config(&ui_o.config.borrow());
            resample(&ui_o, false);
        });
    }
    {
        let ui_o = ui.clone();
        ui.sub_check.connect_toggled(move |c| {
            ui_o.config.borrow_mut().subfolders = c.is_active();
            save_config(&ui_o.config.borrow());
            resample(&ui_o, false);
        });
    }
    {
        let ui_o = ui.clone();
        ui.hidden_check.connect_toggled(move |c| {
            ui_o.config.borrow_mut().show_hidden = c.is_active();
            save_config(&ui_o.config.borrow());
            resample(&ui_o, false);
        });
    }
    let key = gtk::EventControllerKey::new();
    key.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let ui_k = ui.clone();
        let sender = sender.clone();
        key.connect_key_pressed(move |_, keyval, _, state| {
            let mode = ui_k.config.borrow().preview_mode;
            if state.contains(ModifierType::CONTROL_MASK) && keyval == Key::s {
                sender.input(BgMsg::CyclePreview);
                return Propagation::Stop;
            }
            if mode == PreviewMode::Carousel
                && state.contains(ModifierType::CONTROL_MASK)
                && keyval == Key::d
            {
                sender.input(BgMsg::Refresh);
                return Propagation::Stop;
            }
            if mode != PreviewMode::Carousel
                && state.contains(ModifierType::CONTROL_MASK)
                && keyval == Key::z
            {
                let zen = !ui_k.config.borrow().zen_mode;
                set_zen(&ui_k, zen);
                return Propagation::Stop;
            }
            // Refresh: Ctrl+R
            if state.contains(ModifierType::CONTROL_MASK) && keyval == Key::r {
                sender.input(BgMsg::Refresh);
                return Propagation::Stop;
            }
            if keyval == Key::Escape {
                sender.input(BgMsg::Close);
                Propagation::Stop
            } else if keyval == Key::Return || keyval == Key::KP_Enter {
                sender.input(BgMsg::ApplyCurrent);
                Propagation::Stop
            } else if keyval == Key::Up {
                sender.input(BgMsg::MoveSelection {
                    delta: -1,
                    by_row: true,
                });
                Propagation::Stop
            } else if keyval == Key::Down {
                sender.input(BgMsg::MoveSelection {
                    delta: 1,
                    by_row: true,
                });
                Propagation::Stop
            } else if keyval == Key::Left {
                sender.input(BgMsg::MoveSelection {
                    delta: -1,
                    by_row: false,
                });
                Propagation::Stop
            } else if keyval == Key::Right {
                sender.input(BgMsg::MoveSelection {
                    delta: 1,
                    by_row: false,
                });
                Propagation::Stop
            } else {
                Propagation::Proceed
            }
        });
    }
    ui.window.add_controller(key);
}

fn monitor_list() -> Vec<String> {
    let mut v = vec!["All".to_string()];
    if let Some(display) = gtk::gdk::Display::default() {
        let monitors = display.monitors();
        for i in 0..monitors.n_items() {
            if let Some(obj) = monitors.item(i) {
                if let Ok(monitor) = obj.downcast::<gtk::gdk::Monitor>() {
                    if let Some(connector) = monitor.connector() {
                        let connector = connector.to_string();
                        if !v.contains(&connector) {
                            v.push(connector);
                        }
                    }
                }
            }
        }
    }
    let saved = load_config().monitors;
    if saved != "All" && !v.contains(&saved) {
        v.push(saved);
    }
    v
}

fn choose_folder(ui: &Ui) {
    if ui.folder_picker_open.get() {
        return;
    }
    let mut folder = ui.config.borrow().folder.clone();
    if !Path::new(&folder).is_dir() {
        folder = home();
    }
    // A trailing slash makes Zenity open the directory rather than its parent.
    let start = format!("{}/", folder.trim_end_matches('/'));
    let launcher = gio::SubprocessLauncher::new(
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_PIPE,
    );
    // Use Zenity's own window so Mango can match its title and app ID.
    launcher.setenv("GTK_USE_PORTAL", "0", true);
    launcher.setenv("GDK_DEBUG", "no-portals", true);
    let args = [
        "zenity",
        "--file-selection",
        "--directory",
        "--title",
        FOLDER_PICKER_TITLE,
        "--filename",
        &start,
        "--width=900",
        "--height=600",
    ];
    let args = args.map(std::ffi::OsStr::new);
    let picker = match launcher.spawn(&args) {
        Ok(picker) => picker,
        Err(error) => {
            notify("Cannot open the folder picker", &error.to_string(), true);
            return;
        }
    };
    ui.folder_picker_open.set(true);
    // A layer-shell overlay would otherwise cover Zenity's floating window.
    let hold = ui.window.application().map(|app| app.hold());
    ui.window.set_visible(false);
    let ui = ui.clone();
    let process = picker.clone();
    picker.communicate_utf8_async(None, gio::Cancellable::NONE, move |result| {
        ui.folder_picker_open.set(false);
        match result {
            Ok((stdout, _)) if process.is_successful() => {
                let selected = stdout.as_deref().unwrap_or_default().trim_end_matches('\n');
                if Path::new(selected).is_dir() {
                    ui.config.borrow_mut().folder = selected.to_owned();
                    save_config(&ui.config.borrow());
                    resample(&ui, false);
                } else {
                    notify(
                        "Cannot open the folder",
                        "Zenity returned an invalid folder.",
                        true,
                    );
                }
            }
            Ok(_) if process.has_exited() && process.exit_status() == 1 => {}
            Ok((_, stderr)) => {
                let detail = stderr.as_deref().unwrap_or_default().trim();
                notify("Folder picker failed", detail, true);
            }
            Err(error) => notify("Folder picker failed", &error.to_string(), true),
        }
        ui.window.present();
        drop(hold);
    });
}

fn opt_row(label: &str) -> (GtkBox, Label) {
    let b = GtkBox::new(Orientation::Horizontal, 6);
    let l = Label::new(Some(label));
    l.add_css_class("bg-optlabel");
    b.append(&l);
    (b, l)
}

fn preview_frame(picture: &Picture) -> gtk::Overlay {
    let frame = gtk::Overlay::new();
    frame.set_valign(gtk::Align::Center);
    frame.set_overflow(gtk::Overflow::Hidden);
    // Overlay children do not contribute their image's natural size.
    frame.add_overlay(picture);
    frame
}

#[allow(clippy::too_many_lines)]
fn build_ui(
    window: ApplicationWindow,
    config: BgConfig,
    theme_system: Option<String>,
    sender: ComponentSender<BgApp>,
) -> Ui {
    window.add_css_class("bg-window");
    window.set_size_request(WIN_W, -1);
    window.set_decorated(false);

    window.init_layer_shell();
    window.set_layer(Layer::Overlay);
    window.set_namespace(Some("aspire-bg"));
    window.set_keyboard_mode(KeyboardMode::Exclusive);
    window.set_exclusive_zone(0);

    let card = GtkBox::new(Orientation::Vertical, 0);
    card.add_css_class("bg-card");
    card.set_size_request(WIN_W, WIN_H);
    card.set_halign(gtk::Align::Center);
    card.set_valign(gtk::Align::Center);
    card.set_hexpand(false);
    card.set_vexpand(false);

    let bar = GtkBox::new(Orientation::Horizontal, 10);
    bar.add_css_class("bg-bar");
    let btn_random = Button::with_label("Random");
    btn_random.add_css_class("bg-toolbar-btn");
    btn_random.set_valign(gtk::Align::Center);
    btn_random.set_tooltip_text(Some("Apply a random wallpaper"));
    let btn_reshuffle = Button::with_label("Refresh");
    btn_reshuffle.add_css_class("bg-toolbar-btn");
    btn_reshuffle.set_valign(gtk::Align::Center);
    btn_reshuffle.set_tooltip_text(Some("Refresh wallpapers (Ctrl+R)"));
    let view_toggle = Button::new();
    view_toggle.add_css_class("bg-toolbar-btn");
    view_toggle.set_valign(gtk::Align::Center);
    view_toggle.set_tooltip_text(Some("Cycle Grid, Compact, Focus and Carousel (Ctrl+S)"));
    let btn_folder = Button::with_label("Folder");
    btn_folder.add_css_class("bg-btn");
    btn_folder.set_valign(gtk::Align::Center);
    btn_folder.set_tooltip_text(Some("Choose the wallpaper folder"));
    let btn_options = gtk::MenuButton::new();
    btn_options.set_label("Options");
    btn_options.add_css_class("bg-options-button");
    btn_options.set_valign(gtk::Align::Center);
    let toolbar_spacer_left = GtkBox::new(Orientation::Horizontal, 0);
    toolbar_spacer_left.set_hexpand(true);
    let toolbar_spacer_right = GtkBox::new(Orientation::Horizontal, 0);
    toolbar_spacer_right.set_hexpand(true);
    let toolbar_actions = GtkBox::new(Orientation::Horizontal, 12);
    toolbar_actions.append(&view_toggle);
    toolbar_actions.append(&btn_reshuffle);
    toolbar_actions.append(&btn_random);
    bar.append(&toolbar_spacer_left);
    bar.append(&toolbar_actions);
    bar.append(&toolbar_spacer_right);
    bar.append(&btn_options);

    let (b_backend, _) = opt_row("Wallpaper engine:");
    // Solo motores instalados; si no hay ninguno se avisa en la cuadrícula.
    let backends = Rc::new(available_backends());
    let backend_drop =
        DropDown::from_strings(&backends.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    let (b_monitor, _) = opt_row("Monitor:");
    let mons = monitor_list();
    let monitor_drop = DropDown::from_strings(&mons.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    let (b_fill, _) = opt_row("Fit:");
    let fill_drop = DropDown::from_strings(&FILLS);
    let sort_drop =
        DropDown::from_strings(&["Random", "Last modified", "Date added", "Oldest first"]);
    let sub_check = CheckButton::with_label("Subfolders");
    let hidden_check = CheckButton::with_label("Hidden files");
    for w in [&backend_drop, &monitor_drop, &fill_drop, &sort_drop] {
        w.set_valign(gtk::Align::Center);
    }
    for w in [&sub_check, &hidden_check] {
        w.set_valign(gtk::Align::Center);
    }
    let scroll = ScrolledWindow::new();
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_has_frame(false);
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    let grid = FlowBox::new();
    grid.add_css_class("bg-grid");
    grid.set_homogeneous(true);
    grid.set_column_spacing(12);
    grid.set_row_spacing(12);
    grid.set_selection_mode(gtk::SelectionMode::Single);
    grid.set_activate_on_single_click(true);
    grid.set_focusable(true);
    scroll.set_child(Some(&grid));

    // La cuadrícula y la vista grande comparten la selección local.
    let local_display = gtk::Stack::new();
    local_display.set_vexpand(true);
    local_display.set_hexpand(true);
    let gallery = gtk::Overlay::new();
    gallery.set_child(Some(&scroll));
    let gallery_status = Label::new(None);
    gallery_status.add_css_class("bg-status");
    gallery_status.set_halign(gtk::Align::Center);
    gallery_status.set_valign(gtk::Align::Center);
    gallery_status.set_can_target(false);
    gallery.add_overlay(&gallery_status);
    local_display.add_named(&gallery, Some("grid"));
    let carousel_box = GtkBox::new(Orientation::Vertical, 10);
    carousel_box.set_halign(gtk::Align::Center);
    carousel_box.set_valign(gtk::Align::Center);
    carousel_box.set_hexpand(true);
    carousel_box.set_vexpand(true);
    let carousel_row = GtkBox::new(Orientation::Horizontal, 10);
    carousel_row.set_halign(gtk::Align::Center);
    carousel_row.set_valign(gtk::Align::Center);
    carousel_row.set_hexpand(true);
    let carousel_sides: Vec<_> = [80, 130, 130, 80]
        .into_iter()
        .map(|width| {
            let picture = Picture::new();
            picture.set_content_fit(ContentFit::Cover);
            picture.set_can_shrink(true);
            let height = if width >= 130 { 260 } else { 180 };
            picture.add_css_class("bg-carousel-side");
            let frame = preview_frame(&picture);
            frame.set_size_request(width, height);
            carousel_row.append(&frame);
            (frame, picture)
        })
        .collect();
    let carousel_picture = Picture::new();
    carousel_picture.set_content_fit(ContentFit::Contain);
    carousel_picture.set_can_shrink(true);
    carousel_picture.set_focusable(true);
    let carousel_frame = preview_frame(&carousel_picture);
    carousel_frame.add_css_class("bg-carousel-center");
    carousel_row.insert_child_after(
        &carousel_frame,
        carousel_sides.get(1).map(|(frame, _)| frame),
    );
    carousel_box.append(&carousel_row);
    let preview_caption = Label::new(None);
    preview_caption.add_css_class("bg-status");
    preview_caption.add_css_class("bg-preview-caption");
    preview_caption.set_halign(gtk::Align::Center);
    preview_caption.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    preview_caption.set_max_width_chars(75);
    preview_caption.set_margin_bottom(12);
    carousel_box.append(&preview_caption);
    local_display.add_named(&carousel_box, Some("preview"));
    local_display.set_hhomogeneous(false);
    local_display.set_vhomogeneous(false);

    let opt_popover = gtk::Popover::new();
    let opt_box = GtkBox::new(Orientation::Vertical, 6);
    opt_box.append(&b_backend);
    opt_box.append(&backend_drop);
    opt_box.append(&b_monitor);
    opt_box.append(&monitor_drop);
    opt_box.append(&b_fill);
    opt_box.append(&fill_drop);
    let sort_label = Label::new(Some("Sort by"));
    sort_label.add_css_class("bg-optlabel");
    opt_box.append(&sort_label);
    opt_box.append(&sort_drop);
    opt_box.append(&sub_check);
    opt_box.append(&hidden_check);
    opt_box.append(&btn_folder);
    let btn_exit = Button::with_label("Exit");
    btn_exit.add_css_class("bg-btn");
    opt_box.append(&btn_exit);
    opt_popover.set_child(Some(&opt_box));
    btn_options.set_popover(Some(&opt_popover));

    card.append(&bar);
    card.append(&local_display);
    let root = gtk::Overlay::new();
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.set_child(Some(&card));
    window.set_child(Some(&root));

    let provider = CssProvider::new();
    provider.load_from_string(&build_css());
    let display = gtk::gdk::Display::default().expect("aspire-bg: no display");
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    // recarga en vivo al cambiar el tema
    let theme_dir = gtk::gio::File::for_path(&format!(
        "{}/.config/theme-engine/current",
        std::env::var("HOME").unwrap_or_default()
    ));
    if let Ok(monitor) = theme_dir.monitor_directory(
        gtk::gio::FileMonitorFlags::NONE,
        gtk::gio::Cancellable::NONE,
    ) {
        let p = provider.clone();
        monitor.connect_changed(move |_, _, _, _| {
            p.load_from_string(&build_css());
        });
        std::mem::forget(monitor);
    }

    let ui = Ui {
        window: window.clone(),
        card: card.clone(),
        provider: provider.clone(),
        grid: grid.clone(),
        scroll: scroll.clone(),
        gallery_status,
        local_display: local_display.clone(),
        preview_box: carousel_box,
        carousel_frame,
        carousel_picture: carousel_picture.clone(),
        carousel_sides: carousel_sides.clone(),
        preview_caption,
        view_toggle: view_toggle.clone(),
        folder_picker_open: Rc::new(Cell::new(false)),
        backends,
        backend_drop: backend_drop.clone(),
        monitor_drop: monitor_drop.clone(),
        fill_drop: fill_drop.clone(),
        sort_drop: sort_drop.clone(),
        sub_check: sub_check.clone(),
        hidden_check: hidden_check.clone(),
        state: Rc::new(RefCell::new(State {
            shown: Vec::new(),
            current: 0,
            thumbs: HashMap::new(),
            pictures: HashMap::new(),
            video_previews: HashMap::new(),
            video_preview: None,
            thumbnail_task: None,
            sample_task: None,
        })),
        config: Rc::new(RefCell::new(config)),
        theme_system: theme_system.clone(),
        busy: Arc::new(AtomicBool::new(false)),
        bar: bar.clone(),
    };

    // Sincroniza los controles con la config (sin disparar rescans).
    // Si el motor guardado no está instalado, cae al primero disponible.
    {
        let mut cfg = ui.config.borrow_mut();
        if !ui.backends.contains(&cfg.backend) {
            if let Some(first) = ui.backends.first() {
                cfg.backend = first.clone();
                save_config(&cfg);
            }
        }
    }
    backend_drop.set_selected({
        ui.backends
            .iter()
            .position(|b| *b == ui.config.borrow().backend)
            .unwrap_or(0) as u32
    });
    monitor_drop.set_selected({
        mons.iter()
            .position(|m| *m == ui.config.borrow().monitors)
            .unwrap_or(0) as u32
    });
    fill_drop.set_selected(drop_index(&FILLS, &ui.config.borrow().fill));
    sort_drop.set_selected(drop_index(&SORT_MODES, &ui.config.borrow().sort_mode));
    sub_check.set_active(ui.config.borrow().subfolders);
    hidden_check.set_active(ui.config.borrow().show_hidden);
    {
        let sender = sender.clone();
        btn_random.connect_clicked(move |_| sender.input(BgMsg::ApplyRandom));
    }
    {
        let sender = sender.clone();
        btn_reshuffle.connect_clicked(move |_| sender.input(BgMsg::Refresh));
    }
    {
        let sender = sender.clone();
        btn_folder.connect_clicked(move |_| {
            opt_popover.popdown();
            sender.input(BgMsg::ChooseFolder);
        });
    }
    {
        let sender = sender.clone();
        btn_exit.connect_clicked(move |_| sender.input(BgMsg::Close));
    }
    connect_signals(&ui, sender.clone());
    {
        let click = gtk::GestureClick::new();
        let sender = sender.clone();
        click.connect_released(move |_, _, _, _| sender.input(BgMsg::ApplyCurrent));
        carousel_picture.add_controller(click);
    }
    {
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let sender = sender.clone();
        scroll.connect_scroll(move |_, _, dy| {
            if dy == 0.0 {
                return Propagation::Proceed;
            }
            sender.input(BgMsg::MoveSelection {
                delta: if dy > 0.0 { 1 } else { -1 },
                by_row: false,
            });
            Propagation::Stop
        });
        carousel_row.add_controller(scroll);
    }
    {
        let sender = sender.clone();
        view_toggle.connect_clicked(move |_| {
            sender.input(BgMsg::CyclePreview);
        });
    }
    for ((_, picture), offset) in carousel_sides.iter().zip([-2_isize, -1, 1, 2]) {
        let click = gtk::GestureClick::new();
        let sender = sender.clone();
        click.connect_released(move |_, _, _, _| {
            sender.input(BgMsg::MoveSelection {
                delta: offset,
                by_row: false,
            });
            sender.input(BgMsg::ApplyCurrent);
        });
        picture.add_controller(click);
    }
    let mode = ui.config.borrow().preview_mode;
    set_preview_mode(&ui, mode);
    resample(&ui, false);
    if let Some(system) = &ui.theme_system {
        window.set_title(Some(&format!("Aspire Background — theme {system}")));
        set_status(
            &ui,
            &format!("New {system} theme: choose a wallpaper and press Enter"),
        );
    }
    window.set_default_size(WIN_W, WIN_H);
    let initial_focus = if mode.is_gallery() {
        grid.clone().upcast::<gtk::Widget>()
    } else {
        carousel_picture.clone().upcast::<gtk::Widget>()
    };
    glib::idle_add_local_once(move || {
        initial_focus.grab_focus();
    });
    ui
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn print_list(images: &[String], cfg: &BgConfig) {
    let mut out = String::from("{\"engine\":\"");
    out.push_str(theme_engine::active_engine().as_str());
    out.push_str("\",\"backend\":\"");
    out.push_str(&json_escape(&cfg.backend));
    out.push_str("\",\"monitors\":\"");
    out.push_str(&json_escape(&cfg.monitors));
    out.push_str("\",\"wallpaper\":\"");
    out.push_str(&json_escape(&cfg.wallpaper));
    out.push_str("\",\"wallpapers\":[");
    for (i, p) in images.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(&json_escape(p));
        out.push('"');
    }
    out.push_str("]}");
    println!("{out}");
}

fn print_help() {
    println!(
        "aspire-bg — wallpaper selector and color engine\n\
\n\
Usage: aspire-bg [OPTIONS]\n\
\n\
  (no options)               open the wallpaper grid\n\
  --restore                  restore saved wallpaper without recoloring\n\
  --random                   choose a random wallpaper\n\
  --next                     choose the next wallpaper by name\n\
  --wallpaper IMG            apply IMG\n\
  --apply-colors             reapply the active color palette\n\
  --set-tinty-theme NAME     apply and save a Tinty scheme\n\
  --create-tinty-theme [S]   open the picker to create a Tinty theme (base16|base24)\n\
  --generate-tinty-theme IMG create and apply a Tinty theme without the GUI\n\
  --theme-system base16|base24  theme system for creation (default: base24)\n\
  --folder DIR               wallpaper folder\n\
  --backend X                select and save the wallpaper engine\n\
  --monitor X                select and save the target monitor\n\
  --fill X                   fill|stretch|fit|center|tile\n\
  --zen-mode                 start without the search and options bars\n\
  --list                     list wallpapers as JSON\n\
  --status                   show engine, wallpaper, and Tinty theme\n\
  --no-colors                do not update colors when changing wallpaper\n\
  --no-post-command          do not run post_command\n\
  -h, --help                 show this help\n\
  -V, --version              show version"
    );
}

fn print_status() {
    let config = load_config();
    println!("engine: tinty");
    println!("wallpaper: {}", config.wallpaper);
    if let Some(scheme) = theme_engine::tinty_scheme() {
        println!("tinty-theme: {scheme}");
    }
    println!("config: {}", ini_path());
}

enum Action {
    Gui,
    Wallpaper(String),
    Random,
    Next,
    Restore,
    List,
    ApplyColors,
    SetTintyTheme(String),
    Status,
    GenerateTheme(String),
    Help,
    Version,
}

fn apply_and_color(config: &mut BgConfig, path: &str, no_post: bool, no_colors: bool) -> bool {
    if let Err(e) = apply_wallpaper(config, path, no_post) {
        eprintln!("aspire-bg: {e}");
        return false;
    }
    if no_colors || is_video(path) {
        return true;
    }
    match theme_engine::on_wallpaper_change(Path::new(path)) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("aspire-bg: colores: {e:#}");
            false
        }
    }
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let mut config = load_config();
    let mut no_post = false;
    let mut no_colors = false;
    let mut theme_system: Option<String> = None;
    let mut action = Action::Gui;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--folder" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    config.folder = shellexpand_home(v);
                }
            }
            "--wallpaper" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    action = Action::Wallpaper(shellexpand_home(v));
                }
            }
            "--backend" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    config.backend = v.clone();
                    save_config(&config);
                }
            }
            "--monitor" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    config.monitors = v.clone();
                    save_config(&config);
                }
            }
            "--fill" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    config.fill = v.clone();
                    save_config(&config);
                }
            }
            "--theme-system" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    theme_system = Some(v.clone());
                }
            }
            "--random" => action = Action::Random,
            "--next" => action = Action::Next,
            "--restore" => action = Action::Restore,
            "--list" => action = Action::List,
            "--apply-colors" => action = Action::ApplyColors,
            "--set-tinty-theme" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    action = Action::SetTintyTheme(v.clone());
                }
            }
            "--generate-tinty-theme" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    action = Action::GenerateTheme(shellexpand_home(v));
                }
            }
            "--create-tinty-theme" => {
                let next_is_system = args
                    .get(i + 1)
                    .map(|v| matches!(v.as_str(), "base16" | "base24"))
                    .unwrap_or(false);
                if next_is_system {
                    i += 1;
                    theme_system = args.get(i).cloned();
                }
                theme_system.get_or_insert_with(|| "base24".to_string());
                action = Action::Gui;
            }
            "--status" => action = Action::Status,
            "--no-post-command" => no_post = true,
            "--no-colors" => no_colors = true,
            "--zen-mode" => {
                config.zen_mode = true;
                save_config(&config);
            }
            "-h" | "--help" => action = Action::Help,
            "-V" | "--version" => action = Action::Version,
            _ => {}
        }
        i += 1;
    }

    match action {
        Action::Help => {
            print_help();
            return glib::ExitCode::SUCCESS;
        }
        Action::Version => {
            println!("aspire-bg {}", env!("CARGO_PKG_VERSION"));
            return glib::ExitCode::SUCCESS;
        }
        Action::Status => {
            print_status();
            return glib::ExitCode::SUCCESS;
        }
        Action::Wallpaper(path) => {
            let ok = apply_and_color(&mut config, &path, no_post, no_colors);
            return if ok {
                glib::ExitCode::SUCCESS
            } else {
                glib::ExitCode::FAILURE
            };
        }
        Action::Random => {
            let images = order_images(
                walk_images(&config.folder, config.subfolders, config.show_hidden),
                "random",
            );
            if let Some(path) = pick_random(&images, selected_wallpaper(&config)) {
                if !apply_and_color(&mut config, &path, no_post, no_colors) {
                    return glib::ExitCode::FAILURE;
                }
            }
            return glib::ExitCode::SUCCESS;
        }
        Action::Next => {
            let images = order_images(
                walk_images(&config.folder, config.subfolders, config.show_hidden),
                "name",
            );
            if let Some(path) = pick_next(&images, selected_wallpaper(&config)) {
                if !apply_and_color(&mut config, &path, no_post, no_colors) {
                    return glib::ExitCode::FAILURE;
                }
            }
            return glib::ExitCode::SUCCESS;
        }
        Action::Restore => {
            // Arranque rápido: el fondo guardado ya tiene su paleta en disco.
            let wallpaper = selected_wallpaper(&config);
            if !wallpaper.is_empty() || !config.monitor_wallpapers.is_empty() {
                if let Err(e) = set_wallpaper(&config, wallpaper) {
                    eprintln!("aspire-bg: {e}");
                    return glib::ExitCode::FAILURE;
                }
            }
            return glib::ExitCode::SUCCESS;
        }
        Action::List => {
            let images = order_images(
                walk_images(&config.folder, config.subfolders, config.show_hidden),
                &config.sort.clone(),
            );
            print_list(&images, &config);
            return glib::ExitCode::SUCCESS;
        }
        Action::ApplyColors => {
            return match theme_engine::apply_current_colors() {
                Ok(Some(_)) => glib::ExitCode::SUCCESS,
                Ok(None) => {
                    eprintln!("aspire-bg: no Tinty theme is saved");
                    glib::ExitCode::FAILURE
                }
                Err(e) => {
                    eprintln!("aspire-bg: {e:#}");
                    glib::ExitCode::FAILURE
                }
            };
        }
        Action::SetTintyTheme(name) => {
            return match aspire_core::themes::apply_theme_by_id(&name) {
                Ok(_) => glib::ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("aspire-bg: {e:#}");
                    glib::ExitCode::FAILURE
                }
            };
        }
        Action::GenerateTheme(image) => {
            let system = theme_system.clone().unwrap_or_else(|| "base24".to_string());
            let result =
                theme_engine::create_tinty_scheme(Path::new(&image), &system).and_then(|scheme| {
                    theme_engine::apply_tinty_scheme(&scheme)?;
                    theme_engine::set_active_engine(Engine::Tinty)?;
                    Ok(scheme)
                });
            return match result {
                Ok(scheme) => {
                    println!("{scheme}");
                    glib::ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("aspire-bg: {e:#}");
                    glib::ExitCode::FAILURE
                }
            };
        }
        Action::Gui => {}
    }

    // La cuadrícula se llena en segundo plano con `sample_images`; recorrer
    // toda la carpeta aquí solo retrasaba la aparición de la ventana.
    // Los flags ya están consumidos arriba: a GTK se le pasa argv vacío
    // porque rechaza ("Opción desconocida") todo lo que no conoce.
    RelmApp::from_app(Application::builder().build())
        .with_args(Vec::new())
        .run::<BgApp>(BgAppInit {
            config,
            theme_system,
        });
    glib::ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{
        decode_monitor_wallpapers, encode_monitor_wallpapers, record_wallpaper_assignment,
        sample_images, walk_images,
    };
    use gtk::prelude::FileExt;
    use std::collections::HashMap;

    #[test]
    fn monitor_wallpaper_config_round_trips_delimiters_and_unicode() {
        let wallpapers = HashMap::from([
            (
                "DP-1".to_string(),
                "/home/user/Fondos/foto, verano=1.png".to_string(),
            ),
            (
                "HDMI-A-1".to_string(),
                "/home/user/Imágenes/雪.png".to_string(),
            ),
        ]);
        let encoded = encode_monitor_wallpapers(&wallpapers);
        assert_eq!(decode_monitor_wallpapers(&encoded), Some(wallpapers));
    }

    #[test]
    fn monitor_wallpaper_config_rejects_malformed_encoding() {
        assert_eq!(decode_monitor_wallpapers("DP-1=%GG"), None);
        assert_eq!(decode_monitor_wallpapers("DP-1"), None);
    }

    #[test]
    fn applying_to_each_monitor_preserves_existing_assignments() {
        let monitors = vec![
            "All".to_string(),
            "DP-1".to_string(),
            "HDMI-A-1".to_string(),
        ];
        let mut wallpaper = "/wallpapers/original.jpg".to_string();
        let mut assignments = HashMap::new();

        record_wallpaper_assignment(
            "DP-1",
            &mut wallpaper,
            &mut assignments,
            &monitors,
            "/wallpapers/left.jpg",
        );
        record_wallpaper_assignment(
            "HDMI-A-1",
            &mut wallpaper,
            &mut assignments,
            &monitors,
            "/wallpapers/right.jpg",
        );

        assert_eq!(assignments.get("DP-1").unwrap(), "/wallpapers/left.jpg");
        assert_eq!(
            assignments.get("HDMI-A-1").unwrap(),
            "/wallpapers/right.jpg"
        );
        assert_eq!(wallpaper, "/wallpapers/original.jpg");
    }

    #[test]
    fn recursive_scan_handles_symlink_cycles_and_samples_oldest_first() {
        use std::fs::{self, File, FileTimes};
        use std::os::unix::fs::symlink;
        use std::time::{Duration, UNIX_EPOCH};

        let (directory, _) = gtk::gio::File::new_tmp(Some("aspire-bg-test-XXXXXX")).unwrap();
        let root = directory.path().unwrap();
        fs::remove_file(&root).unwrap();
        fs::create_dir(&root).unwrap();
        symlink(&root, root.join("cycle")).unwrap();
        for (name, seconds) in [("new.jpg", 3), ("old.jpg", 1), ("middle.jpg", 2)] {
            File::create(root.join(name))
                .unwrap()
                .set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(seconds)))
                .unwrap();
        }
        let folder = root.to_str().unwrap();
        let all = walk_images(folder, true, false);
        let oldest = sample_images(folder, true, false, "oldest", 2, &[]);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(
            oldest,
            ["old.jpg", "middle.jpg"].map(|name| root.join(name).to_string_lossy().into_owned())
        );
    }

    #[test]
    fn refresh_prefers_wallpapers_outside_the_previous_selection() {
        let folder = std::env::temp_dir().join(format!("aspire-bg-refresh-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for index in 0..5 {
            std::fs::write(folder.join(format!("{index}.jpg")), []).unwrap();
        }
        let path = folder.to_str().unwrap();
        for sort in ["random", "modified"] {
            let first = sample_images(path, false, false, sort, 2, &[]);
            let refreshed = sample_images(path, false, false, sort, 2, &first);
            assert_eq!(refreshed.len(), 2);
            assert!(refreshed.iter().all(|path| !first.contains(path)));
            let filled = sample_images(path, false, false, sort, 5, &first);
            assert_eq!(filled.len(), 5);
            assert!(filled[..3].iter().all(|path| !first.contains(path)));
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}

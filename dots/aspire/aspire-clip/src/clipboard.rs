//! Backend de portapapeles de `aspire-clip`.
//!
//! **Separado por completo de la interfaz.** Toda la comunicación con el
//! mundo exterior pasa por subprocesos a las herramientas del sistema:
//!
//! - `cliphist list` → historial (id + vista previa).
//! - `cliphist decode <id>` → contenido completo (texto o bytes de imagen).
//! - `wl-copy` → restaurar al portapapeles (con `--type` para imágenes).
//!
//! MangoWC anuncia `zwlr-data-control-v1` y `ext-data-control-v1` (son los
//! que cliphist/wl-paste usan para el vigilante). La app **no** implementa la
//! captura en proceso: exigiría un daemon residente (`wl-paste --watch` u
//! otro), lo que rompería el diseño "se lanza, copias y muere".

use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};

/// Número máximo de entradas del historial (igual que el menú real).
pub const MAX_ITEMS: usize = 50;

/// Entrada del historial.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: u64,
    pub summary: String,
    pub is_image: bool,
    pub mime: String,
}

/// Estado del backend al leer el historial.
#[derive(Debug)]
pub enum History {
    /// Historial leído (posiblemente vacío).
    Ok(Vec<Item>),
    /// `cliphist` no se pudo ejecutar (no instalado o inaccesible).
    Missing,
    /// `cliphist` respondió con error.
    Failed(String),
}

/// Contenido decodificado de una entrada, listo para la vista previa.
pub enum Decoded {
    Text(String),
    /// Imagen premultiplicada escalada para caber en el panel de vista previa.
    Image(tiny_skia::Pixmap),
}

/// Wrapper público para convertir una imagen a Pixmap premultiplicado.
pub fn into_pixmap_public(img: image::DynamicImage) -> Option<tiny_skia::Pixmap> {
    into_premultiplied_pixmap(img)
}

/// Convierte una imagen `image` a un `Pixmap` premultiplicado (lo que
/// `tiny-skia` espera), píxel a píxel.
fn into_premultiplied_pixmap(img: image::DynamicImage) -> Option<tiny_skia::Pixmap> {
    let rgba = img.into_rgba8();
    let (w, h) = rgba.dimensions();
    let mut data = rgba.into_raw();
    for px in data.chunks_exact_mut(4) {
        let a = px[3] as u16;
        if a == 255 {
            continue;
        }
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            continue;
        }
        px[0] = ((px[0] as u16 * a + 127) / 255) as u8;
        px[1] = ((px[1] as u16 * a + 127) / 255) as u8;
        px[2] = ((px[2] as u16 * a + 127) / 255) as u8;
    }
    tiny_skia::Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h)?)
}

/// Parsea una línea de `cliphist list` (`id\tvista`).
pub fn parse_line(line: &str) -> Option<Item> {
    let (id, preview) = line.split_once('\t')?;
    let id: u64 = id.trim().parse().ok()?;
    let preview = preview.trim();

    if preview.starts_with("[[ binary data") {
        let parts: Vec<&str> = preview.split_whitespace().collect();
        let (mime, dims) = match parts.as_slice() {
            [.., mime, dims, _] => (*mime, *dims),
            _ => ("img", ""),
        };
        let summary = if dims.is_empty() {
            "imagen".to_string()
        } else {
            format!("imagen {mime} {dims}")
        };
        Some(Item {
            id,
            summary: format!("\u{f03e} {summary}"),
            is_image: true,
            mime: mime.to_string(),
        })
    } else {
        let first = preview.lines().next().unwrap_or("").trim();
        let mut s: String = first.chars().take(40).collect();
        if first.chars().count() > 40 {
            s.push('…');
        }
        if s.is_empty() {
            s = "(vacío)".to_string();
        }
        Some(Item {
            id,
            summary: s,
            is_image: false,
            mime: "text/plain".to_string(),
        })
    }
}

/// `cliphist list` falla con "opening db: please store something first"
/// (stderr, rc=1) cuando la base de datos aún no existe — es decir, una
/// instalación con cero entradas, no un fallo. Lo tratamos como historial
/// vacío, no como error.
fn is_uninitialized_db(stderr: &str) -> bool {
    stderr.to_lowercase().contains("please store something first")
}

/// Lee el historial completo (hasta [`MAX_ITEMS`]).
pub fn load_history() -> History {
    let out = match Command::new("cliphist").arg("list").output() {
        Ok(out) => out,
        Err(_) => return History::Missing,
    };
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        if is_uninitialized_db(&stderr) {
            return History::Ok(Vec::new());
        }
        let detail = stderr.lines().next().unwrap_or("").trim().to_string();
        return History::Failed(detail);
    }
    History::Ok(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .take(MAX_ITEMS)
            .filter_map(parse_line)
            .collect(),
    )
}

/// Decodifica el contenido crudo de una entrada.
fn decode_raw(id: u64) -> Option<Vec<u8>> {
    let out = Command::new("cliphist")
        .args(["decode", &id.to_string()])
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.is_empty() {
        return None;
    }
    Some(out.stdout)
}

/// Decodifica la imagen original (sin escalar) para permitir zoom con calidad.
pub fn decode_original(item: &Item) -> Option<image::DynamicImage> {
    if !item.is_image {
        return None;
    }
    let raw = decode_raw(item.id)?;
    image::load_from_memory(&raw).ok()
}

/// Decodifica la entrada para la vista previa, escalando imágenes a
/// `max_w × max_h` como máximo (conservando la proporción).
pub fn decode_preview(item: &Item, max_w: u32, max_h: u32) -> Option<Decoded> {
    let raw = decode_raw(item.id)?;
    if item.is_image {
        let image = image::load_from_memory(&raw).ok()?;
        let (w, h) = (image.width(), image.height());
        if w == 0 || h == 0 {
            return None;
        }
        let scale = (max_w as f32 / w as f32)
            .min(max_h as f32 / h as f32)
            .min(1.0);
        if scale < 1.0 {
            let nw = ((w as f32 * scale) as u32).max(1);
            let nh = ((h as f32 * scale) as u32).max(1);
            let scaled = image.resize_exact(nw, nh, image::imageops::FilterType::Lanczos3);
            into_premultiplied_pixmap(scaled).map(Decoded::Image)
        } else {
            into_premultiplied_pixmap(image).map(Decoded::Image)
        }
    } else {
        Some(Decoded::Text(String::from_utf8_lossy(&raw).into_owned()))
    }
}

/// Copia la entrada al portapapeles con `wl-copy` (la restauración pide al
/// compositor el foco de la selección; wl-copy lo sirve hasta que sea
/// reemplazado). Devuelve `true` si wl-copy terminó bien.
pub fn copy_item(item: &Item) -> bool {
    let Some(raw) = decode_raw(item.id) else {
        return false;
    };

    let mut cmd = Command::new("wl-copy");
    if item.is_image {
        let mime = if item.mime.contains('/') {
            item.mime.clone()
        } else {
            format!("image/{}", item.mime)
        };
        cmd.args(["--type", &mime]);
    }

    let child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&raw);
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

/// Caché por id de lo decodificado para la vista previa (se resetea al abrir).
#[derive(Default)]
pub struct PreviewCache {
    map: HashMap<u64, Decoded>,
}

impl PreviewCache {
    pub fn get_or_insert_with(&mut self, item: &Item, f: impl FnOnce(&Item) -> Option<Decoded>) -> Option<&Decoded> {
        if !self.map.contains_key(&item.id) {
            if let Some(decoded) = f(item) {
                self.map.insert(item.id, decoded);
            } else {
                return None;
            }
        }
        self.map.get(&item.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_text_line() {
        let item = parse_line("42\thola mundo").unwrap();
        assert_eq!(item.id, 42);
        assert_eq!(item.summary, "hola mundo");
        assert!(!item.is_image);
        assert_eq!(item.mime, "text/plain");
    }

    #[test]
    fn parse_text_line_truncates_long_text() {
        let long = "a".repeat(80);
        let item = parse_line(&format!("7\t{long}")).unwrap();
        assert_eq!(item.summary.chars().count(), 41); // 40 + '…'
        assert!(item.summary.ends_with('…'));
    }

    #[test]
    fn parse_image_line() {
        let item = parse_line("9\t[[ binary data 1337 bytes png 800x600 ]]").unwrap();
        assert!(item.is_image);
        assert_eq!(item.mime, "png");
        assert!(item.summary.contains("png"));
        assert!(item.summary.contains("800x600"));
    }

    #[test]
    fn uninitialized_db_es_historial_vacio_no_error() {
        assert!(is_uninitialized_db("opening db: please store something first\n"));
        assert!(is_uninitialized_db("Opening DB: Please Store Something First"));
        assert!(!is_uninitialized_db("opening db: permission denied"));
        assert!(!is_uninitialized_db(""));
    }

    #[test]
    fn parse_garbage_line() {
        assert!(parse_line("no hay tab aquí").is_none());
        assert!(parse_line("").is_none());
        assert!(parse_line("abc\ttexto").is_none());
    }
}

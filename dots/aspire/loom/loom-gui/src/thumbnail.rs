use loom_core::extract::decode_image;
use slint::{Rgb8Pixel, SharedPixelBuffer};
use std::path::Path;

pub fn load(path: &Path) -> Result<SharedPixelBuffer<Rgb8Pixel>, String> {
    decode(path, 320).map(|(image, _)| image)
}

pub fn preview(path: &Path) -> Result<(SharedPixelBuffer<Rgb8Pixel>, String), String> {
    decode(path, 1280)
}

fn decode(path: &Path, max_side: u32) -> Result<(SharedPixelBuffer<Rgb8Pixel>, String), String> {
    let image = decode_image(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let (width, height) = (image.width(), image.height());
    let rgb = if width.max(height) > max_side {
        image.thumbnail(max_side, max_side).into_rgb8()
    } else {
        image.into_rgb8()
    };
    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(rgb.width(), rgb.height());
    buffer.make_mut_bytes().copy_from_slice(rgb.as_raw());
    Ok((buffer, format!("{width} × {height} · {}", path.display())))
}

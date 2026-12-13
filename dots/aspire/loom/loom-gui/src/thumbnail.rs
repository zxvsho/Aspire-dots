use fast_image_resize::{images::Image, FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use loom_core::extract::decode_image;
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::path::Path;

pub fn load(path: &Path) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
    decode(path, 512).map(|(image, _)| image)
}

pub fn preview(path: &Path) -> Result<(SharedPixelBuffer<Rgba8Pixel>, String), String> {
    decode(path, 2048)
}

fn decode(path: &Path, max_side: u32) -> Result<(SharedPixelBuffer<Rgba8Pixel>, String), String> {
    let image = decode_image(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let (width, height) = (image.width(), image.height());
    let pixels = image.into_rgba8().into_raw();
    let (width_out, height_out, pixels) = if width.max(height) > max_side {
        let scale = f64::from(max_side) / f64::from(width.max(height));
        let fit = |side| (f64::from(side) * scale).round().max(1.0) as u32;
        let source = Image::from_vec_u8(width, height, pixels, PixelType::U8x4)
            .map_err(|error| error.to_string())?;
        let mut resized = Image::new(fit(width), fit(height), PixelType::U8x4);
        let options =
            ResizeOptions::new().resize_alg(ResizeAlg::SuperSampling(FilterType::Lanczos3, 2));
        Resizer::new()
            .resize(&source, &mut resized, &options)
            .map_err(|error| error.to_string())?;
        (resized.width(), resized.height(), resized.into_vec())
    } else {
        (width, height, pixels)
    };
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(width_out, height_out);
    buffer.make_mut_bytes().copy_from_slice(&pixels);
    Ok((buffer, format!("{width} × {height} · {}", path.display())))
}

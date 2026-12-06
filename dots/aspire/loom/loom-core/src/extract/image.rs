use crate::color::Rgb;
use crate::error::{LoomError, Result};
use image::{DynamicImage, ImageDecoder, ImageReader};
use std::path::Path;

pub const MAX_IMAGE_SIDE: u32 = 256;

pub fn decode_image(path: &Path) -> Result<DynamicImage> {
    const DECODE_LIMIT: u64 = 320 * 1024 * 1024;
    let error = |error| match error {
        image::ImageError::IoError(source) => LoomError::io(path, source),
        other => LoomError::InvalidScheme(format!("no se pudo leer la imagen: {other}")),
    };
    let mut reader = ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|source| LoomError::io(path, source))?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(DECODE_LIMIT);
    limits.max_image_width = Some(24_000);
    limits.max_image_height = Some(24_000);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(error)?;
    if decoder.total_bytes() > DECODE_LIMIT {
        return Err(LoomError::InvalidScheme(
            "la imagen decodificada supera 320 MiB".into(),
        ));
    }
    let orientation = decoder.orientation().map_err(error)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(error)?;
    image.apply_orientation(orientation);
    Ok(image)
}

pub(super) fn decode_and_downscale(path: &Path) -> Result<Vec<Rgb>> {
    let image = decode_image(path)?;
    let (width, height) = (image.width(), image.height());
    if width == 0 || height == 0 {
        return Err(LoomError::InvalidScheme(
            "la imagen tiene dimensiones vacías".to_string(),
        ));
    }

    let reduced = if width.max(height) > MAX_IMAGE_SIDE {
        image.thumbnail(MAX_IMAGE_SIDE, MAX_IMAGE_SIDE)
    } else {
        image
    };
    let rgb = reduced.into_rgb8();
    let mut pixels = Vec::with_capacity((rgb.width() * rgb.height()) as usize);
    for pixel in rgb.pixels() {
        pixels.push(Rgb::new(pixel[0], pixel[1], pixel[2]));
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_image_is_reported_as_io_error() {
        let directory = tempfile::tempdir().expect("directorio temporal");
        let missing = directory.path().join("no-existe.png");
        assert!(matches!(
            decode_and_downscale(&missing),
            Err(LoomError::Io { .. })
        ));
    }
}

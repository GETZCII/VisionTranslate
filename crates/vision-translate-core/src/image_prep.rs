use crate::error::CoreError;
use base64::{engine::general_purpose::STANDARD, Engine};
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, RgbaImage};
use std::io::Cursor;
use std::path::Path;

/// Normalized PNG image buffer ready for OCR and GUI thumbnail rendering.
#[derive(Debug, Clone)]
pub struct PreparedImage {
    pub png_bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub rgba_bytes: Vec<u8>,
}

impl PreparedImage {
    /// Loads and normalizes an image from a filesystem path.
    pub fn prepare_from_path(path: &Path, upscale_small: bool) -> Result<Self, CoreError> {
        let bytes = std::fs::read(path)?;
        Self::prepare_from_bytes(&bytes, upscale_small)
    }

    /// Decodes and normalizes raw encoded image bytes (PNG, JPEG, BMP, WebP).
    pub fn prepare_from_bytes(bytes: &[u8], upscale_small: bool) -> Result<Self, CoreError> {
        let img = image::load_from_memory(bytes)
            .map_err(|e| CoreError::Image(format!("Unsupported or corrupt image: {e}")))?;
        Self::from_dynamic_image(img, upscale_small)
    }

    /// Converts raw RGBA8 pixels (e.g. from the system clipboard) into a `PreparedImage`.
    pub fn prepare_from_rgba(
        width: u32,
        height: u32,
        rgba: &[u8],
        upscale_small: bool,
    ) -> Result<Self, CoreError> {
        let buffer = RgbaImage::from_raw(width, height, rgba.to_vec()).ok_or_else(|| {
            CoreError::Image(format!(
                "RGBA buffer size {} does not match {}x{}",
                rgba.len(),
                width,
                height
            ))
        })?;
        Self::from_dynamic_image(DynamicImage::ImageRgba8(buffer), upscale_small)
    }

    /// Converts a `DynamicImage`, optionally upscaling small UI/game captures 2x for OCR clarity.
    pub fn from_dynamic_image(img: DynamicImage, upscale_small: bool) -> Result<Self, CoreError> {
        let processed = if upscale_small && (img.width() < 320 || img.height() < 120) {
            let new_w = img.width().saturating_mul(2).max(1);
            let new_h = img.height().saturating_mul(2).max(1);
            img.resize_exact(new_w, new_h, FilterType::CatmullRom)
        } else {
            img
        };

        let width = processed.width();
        let height = processed.height();
        let rgba_img = processed.to_rgba8();
        let rgba_bytes = rgba_img.as_raw().clone();

        let mut png_bytes = Vec::new();
        processed
            .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
            .map_err(|e| CoreError::Image(format!("Failed to encode PNG: {e}")))?;

        Ok(Self {
            png_bytes,
            width,
            height,
            rgba_bytes,
        })
    }

    /// Encodes the normalized PNG as a base64 `data:image/png;base64,...` URI for OpenAI Vision.
    pub fn to_data_uri(&self) -> String {
        let encoded = STANDARD.encode(&self.png_bytes);
        format!("data:image/png;base64,{encoded}")
    }
}

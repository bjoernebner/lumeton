use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::imageops::FilterType;
use image::{
    DynamicImage, ExtendedColorType, GrayImage, ImageEncoder, ImageFormat, ImageReader, Limits,
};
use serde::Serialize;
use std::io::Cursor;
use std::sync::Arc;
use ts_rs::TS;

/// The picture of a gobo: 64 by 64 pixels, 8 bit grayscale, white where light passes. It comes from
/// the file of a fixture type and goes to the UI as a PNG in base64, 2 to 3 kB each.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(into = "String")]
#[ts(as = "String")]
pub struct GoboImage {
    /// Shared, because every show message carries the same picture.
    png_base64: Arc<str>,
}

impl GoboImage {
    /// The side in pixels.
    pub const SIDE: u32 = 64;

    /// The longest side of a picture that is read; real ones reach 1024 pixels. A small file can
    /// name a size that takes all memory.
    const MAX_SOURCE_SIDE: u32 = 4096;

    /// A PNG of any color, scaled and centered. Transparent places are dark.
    pub fn from_png(png: &[u8]) -> Result<Self, GoboImageError> {
        Self::of_square(&Self::square_of_png(png, 0)?)
    }

    /// The brightness of a PNG, scaled and centered. `clear` is the light that transparent places let
    /// through.
    pub(crate) fn square_of_png(png: &[u8], clear: u16) -> Result<GrayImage, GoboImageError> {
        let mut reader = ImageReader::with_format(Cursor::new(png), ImageFormat::Png);
        let mut limits = Limits::default();
        limits.max_image_width = Some(Self::MAX_SOURCE_SIDE);
        limits.max_image_height = Some(Self::MAX_SOURCE_SIDE);
        reader.limits(limits);
        let picture = reader
            .decode()
            .map_err(|error| GoboImageError::Unreadable(error.to_string()))?;
        let mut light = GrayImage::new(picture.width(), picture.height());
        for (lit, pixel) in light.pixels_mut().zip(picture.to_luma_alpha8().pixels()) {
            let [brightness, alpha] = pixel.0.map(u16::from);
            lit.0 = [((brightness * alpha + clear * (255 - alpha)) / 255) as u8];
        }
        let side = Self::SIDE;
        let fitted = DynamicImage::ImageLuma8(light)
            .resize(side, side, FilterType::Triangle)
            .into_luma8();
        let mut square = GrayImage::new(side, side);
        let left = i64::from((side - fitted.width().min(side)) / 2);
        let top = i64::from((side - fitted.height().min(side)) / 2);
        image::imageops::replace(&mut square, &fitted, left, top);
        Ok(square)
    }

    /// Takes a square of [`Self::SIDE`] pixels.
    pub(crate) fn of_square(square: &GrayImage) -> Result<Self, GoboImageError> {
        let mut encoded = Vec::new();
        // Size matters more than time here: every show message carries the text.
        PngEncoder::new_with_quality(&mut encoded, CompressionType::Best, PngFilter::Adaptive)
            .write_image(square, Self::SIDE, Self::SIDE, ExtendedColorType::L8)
            .map_err(|error| GoboImageError::Encode(error.to_string()))?;
        Ok(Self {
            png_base64: STANDARD.encode(encoded).into(),
        })
    }

    pub fn png_base64(&self) -> &str {
        &self.png_base64
    }
}

impl From<GoboImage> for String {
    fn from(image: GoboImage) -> Self {
        image.png_base64.as_ref().to_owned()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GoboImageError {
    #[error("the gobo image is no PNG or too large: {0}")]
    Unreadable(String),
    #[error("the gobo image could not be written as a PNG: {0}")]
    Encode(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn png(picture: &RgbaImage) -> Vec<u8> {
        let mut encoded = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut encoded), ImageFormat::Png)
            .expect("png");
        encoded
    }

    fn pixels(image: &GoboImage) -> GrayImage {
        let png = STANDARD.decode(image.png_base64()).expect("base64");
        image::load_from_memory(&png).expect("png").into_luma8()
    }

    #[test]
    fn a_wide_color_picture_becomes_a_centered_gray_square() {
        // Left half white, right half transparent, so light passes only on the left.
        let wide = RgbaImage::from_fn(200, 100, |x, _| {
            Rgba([255, 255, 255, if x < 100 { 255 } else { 0 }])
        });
        let gobo = GoboImage::from_png(&png(&wide)).expect("gobo");
        let square = pixels(&gobo);
        assert_eq!((square.width(), square.height()), (64, 64));
        assert_eq!(square.get_pixel(10, 32).0, [255]);
        assert_eq!(square.get_pixel(54, 32).0, [0], "transparent is dark");
        assert_eq!(square.get_pixel(10, 5).0, [0], "the band above stays dark");
        assert!(gobo.png_base64().len() < 2000);
    }

    #[test]
    fn a_picture_larger_than_any_real_one_is_not_read() {
        let of_width = |width| GoboImage::from_png(&png(&RgbaImage::new(width, 1)));
        assert!(of_width(4096).is_ok());
        assert!(matches!(of_width(4097), Err(GoboImageError::Unreadable(_))));
    }
}

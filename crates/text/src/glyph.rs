//! Glyphs placed on screen and their rasterized images.

use cosmic_text::{CacheKey, SwashContent};

/// Identifies one glyph of one font at one physical size, so its image can be cached.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphKey(pub(crate) CacheKey);

/// A glyph positioned in physical pixels. `x` and `y` are the pen position on the baseline;
/// the image goes at `x + image.left`, `y - image.top`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedGlyph {
    pub key: GlyphKey,
    pub x: i32,
    pub y: i32,
}

/// The pixels of a rasterized glyph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GlyphContent {
    /// One coverage byte per pixel; the text color is applied when drawing.
    Mask(Vec<u8>),
    /// Four bytes (RGBA, straight alpha) per pixel, such as color emoji. Drawn as is.
    Color(Vec<u8>),
}

/// A rasterized glyph and where it sits relative to its pen position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphImage {
    pub width: u32,
    pub height: u32,
    /// Distance from the pen position to the image's left edge.
    pub left: i32,
    /// Distance from the baseline up to the image's top edge.
    pub top: i32,
    pub content: GlyphContent,
}

impl GlyphImage {
    /// Converts rasterizer output, or returns `None` for glyphs that draw nothing (such as a
    /// space) or data whose size does not match the image.
    pub(crate) fn from_raster(
        width: u32,
        height: u32,
        left: i32,
        top: i32,
        content: SwashContent,
        data: &[u8],
    ) -> Option<Self> {
        let pixels = (width as usize).checked_mul(height as usize)?;
        if pixels == 0 {
            return None;
        }
        let content = match content {
            SwashContent::Mask if data.len() == pixels => GlyphContent::Mask(data.to_vec()),
            SwashContent::Color if data.len() == pixels * 4 => GlyphContent::Color(data.to_vec()),
            // Subpixel masks hold one coverage value per color channel; green is the closest
            // single value to the glyph's overall coverage.
            SwashContent::SubpixelMask if data.len() == pixels * 4 => GlyphContent::Mask(
                data.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| pixel[1])
                    .collect(),
            ),
            _ => return None,
        };
        Some(Self {
            width,
            height,
            left,
            top,
            content,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_colors_and_subpixel_masks_are_converted() {
        let mask = GlyphImage::from_raster(2, 1, 1, 9, SwashContent::Mask, &[10, 20]).unwrap();
        assert_eq!(mask.content, GlyphContent::Mask(vec![10, 20]));
        assert_eq!((mask.left, mask.top), (1, 9));

        let rgba = [255, 0, 0, 255, 0, 0, 255, 128];
        let color = GlyphImage::from_raster(2, 1, 0, 0, SwashContent::Color, &rgba).unwrap();
        assert_eq!(color.content, GlyphContent::Color(rgba.to_vec()));

        let subpixel = [1, 2, 3, 4, 5, 6, 7, 8];
        let converted =
            GlyphImage::from_raster(2, 1, 0, 0, SwashContent::SubpixelMask, &subpixel).unwrap();
        assert_eq!(converted.content, GlyphContent::Mask(vec![2, 6]));
    }

    #[test]
    fn empty_or_mismatched_images_are_rejected() {
        assert!(GlyphImage::from_raster(0, 5, 0, 0, SwashContent::Mask, &[]).is_none());
        assert!(GlyphImage::from_raster(2, 2, 0, 0, SwashContent::Mask, &[1, 2, 3]).is_none());
        assert!(GlyphImage::from_raster(1, 1, 0, 0, SwashContent::Color, &[1, 2, 3]).is_none());
    }
}

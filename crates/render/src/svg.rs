//! SVG parsing and HiDPI rasterization via `resvg`.

use resvg::{tiny_skia, usvg};
use std::{
    fmt,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use vitral_core::{Bitmap, BitmapError, Size};

/// Why an SVG document could not be loaded or rasterized.
#[derive(Debug)]
pub enum SvgError {
    /// Reading the SVG file from disk failed.
    Io(std::io::Error),
    /// The SVG XML or syntax could not be parsed.
    Parse(String),
    /// The target rasterization dimensions were zero or too large.
    InvalidSize,
    /// Turning the rasterized pixels into a [`Bitmap`] failed.
    Bitmap(BitmapError),
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SvgError::Io(error) => write!(f, "cannot read SVG file: {error}"),
            SvgError::Parse(error) => write!(f, "cannot parse SVG: {error}"),
            SvgError::InvalidSize => f.write_str("SVG target size must be non-zero"),
            SvgError::Bitmap(error) => write!(f, "cannot build bitmap from SVG: {error}"),
        }
    }
}

impl std::error::Error for SvgError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SvgError::Io(error) => Some(error),
            SvgError::Bitmap(error) => Some(error),
            SvgError::Parse(_) | SvgError::InvalidSize => None,
        }
    }
}

/// A parsed SVG document, cheap to clone and rasterized at the display's physical scale.
///
/// Two `Svg` values are equal when one is a clone of the other.
#[derive(Clone)]
pub struct Svg {
    id: u64,
    tree: Arc<usvg::Tree>,
    size: Size,
}

impl Svg {
    /// Parses an SVG document from a UTF-8 string.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(data: &str) -> Result<Self, SvgError> {
        Self::from_bytes(data.as_bytes())
    }

    /// Parses an SVG document from raw bytes (UTF-8 XML or gzip-compressed `.svgz`).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SvgError> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let options = usvg::Options::default();
        let tree =
            usvg::Tree::from_data(bytes, &options).map_err(|e| SvgError::Parse(e.to_string()))?;
        let raw = tree.size();
        let size = Size::new(raw.width(), raw.height());
        Ok(Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            tree: Arc::new(tree),
            size,
        })
    }

    /// Reads and parses an SVG file from disk.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, SvgError> {
        let bytes = std::fs::read(path).map_err(SvgError::Io)?;
        Self::from_bytes(&bytes)
    }

    /// Unique identifier for this parsed document within the process.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Intrinsic size of the SVG in logical pixels.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Rasterizes the SVG into premultiplied RGBA8 pixels of size `width` by `height`.
    pub(crate) fn rasterize_premultiplied(&self, width: u32, height: u32) -> Option<Vec<u8>> {
        if width == 0 || height == 0 {
            return None;
        }
        let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
        let tree_size = self.tree.size();
        if tree_size.width() > 0.0 && tree_size.height() > 0.0 {
            let sx = width as f32 / tree_size.width();
            let sy = height as f32 / tree_size.height();
            let transform = tiny_skia::Transform::from_scale(sx, sy);
            resvg::render(&self.tree, transform, &mut pixmap.as_mut());
        }
        Some(pixmap.take())
    }

    /// Rasterizes the SVG into a straight-alpha [`Bitmap`] of size `width` by `height`.
    pub fn rasterize(&self, width: u32, height: u32) -> Result<Bitmap, SvgError> {
        let premul = self
            .rasterize_premultiplied(width, height)
            .ok_or(SvgError::InvalidSize)?;
        let straight = unpremultiply(&premul);
        Bitmap::from_rgba8(width, height, straight).map_err(SvgError::Bitmap)
    }
}

/// Converts premultiplied RGBA8 pixels to straight-alpha RGBA8 pixels.
pub(crate) fn unpremultiply(premul: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(premul.len());
    for px in premul.as_chunks::<4>().0 {
        let a = px[3];
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            out.extend_from_slice(px);
        } else {
            let un =
                |c: u8| ((u16::from(c) * 255 + u16::from(a) / 2) / u16::from(a)).min(255) as u8;
            out.extend_from_slice(&[un(px[0]), un(px[1]), un(px[2]), a]);
        }
    }
    out
}

impl std::str::FromStr for Svg {
    type Err = SvgError;

    fn from_str(data: &str) -> Result<Self, Self::Err> {
        Self::from_bytes(data.as_bytes())
    }
}

impl PartialEq for Svg {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Svg {}

impl fmt::Debug for Svg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Svg({}x{})", self.size.width, self.size.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED_SQUARE: &str = r##"
        <svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
            <rect x="0" y="0" width="24" height="24" fill="#ff0000"/>
        </svg>
    "##;

    #[test]
    fn parses_and_rasterizes_svg() {
        let svg = Svg::from_str(RED_SQUARE).expect("valid svg");
        assert_eq!(svg.size(), Size::new(24.0, 24.0));
        assert_eq!(svg, svg.clone());

        let bitmap = svg.rasterize(48, 48).expect("rasterize");
        assert_eq!((bitmap.width(), bitmap.height()), (48, 48));
        // Center pixel must be opaque red.
        let center = (24 * 48 + 24) * 4;
        assert_eq!(&bitmap.pixels()[center..center + 4], &[255, 0, 0, 255]);
    }

    #[test]
    fn rejects_invalid_svg_and_zero_size() {
        assert!(matches!(Svg::from_str("<not-svg"), Err(SvgError::Parse(_))));
        let svg = Svg::from_str(RED_SQUARE).expect("valid svg");
        assert!(matches!(svg.rasterize(0, 10), Err(SvgError::InvalidSize)));
    }
}

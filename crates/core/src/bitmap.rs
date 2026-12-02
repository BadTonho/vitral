//! Images already decoded into pixels.

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

/// How an image is sampled when drawn at a size different from its own pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageFilter {
    /// Smooth interpolation with mipmaps, best for photos and general graphics.
    #[default]
    Linear,
    /// Nearest-neighbor sampling, keeping crisp pixel edges for pixel art and sprites.
    Nearest,
}

/// An image as RGBA pixels, row by row from the top, with straight (not premultiplied)
/// alpha, in the sRGB color space. Applications decode image files with the library they
/// choose and hand over the pixels.
///
/// Cheap to clone. Two bitmaps are equal when one is a clone of the other, so replacing
/// the pixels means making a new one.
#[derive(Clone)]
pub struct Bitmap {
    id: u64,
    width: u32,
    height: u32,
    pixels: Arc<[u8]>,
}

/// Why pixels do not make an image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitmapError {
    /// The width or the height is zero.
    Empty,
    /// The pixels do not hold four bytes for each pixel of the size given.
    WrongLength { expected: u64, actual: usize },
}

impl fmt::Display for BitmapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BitmapError::Empty => f.write_str("an image needs a width and a height"),
            BitmapError::WrongLength { expected, actual } => write!(
                f,
                "the image needs {expected} bytes of pixels, but {actual} were given"
            ),
        }
    }
}

impl std::error::Error for BitmapError {}

impl Bitmap {
    /// An image of `width` by `height` pixels from `pixels`, four bytes each: red, green,
    /// blue and alpha.
    pub fn from_rgba8(
        width: u32,
        height: u32,
        pixels: impl Into<Arc<[u8]>>,
    ) -> Result<Self, BitmapError> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if width == 0 || height == 0 {
            return Err(BitmapError::Empty);
        }
        let pixels = pixels.into();
        // Cannot overflow: both sides fit in 32 bits, but the bytes may not in `usize`.
        let expected = u64::from(width)
            .saturating_mul(u64::from(height))
            .saturating_mul(4);
        if u64::try_from(pixels.len()) != Ok(expected) {
            return Err(BitmapError::WrongLength {
                expected,
                actual: pixels.len(),
            });
        }
        Ok(Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            pixels,
        })
    }

    /// A number that tells this image apart from every other one made by this process.
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Decodes an encoded image (PNG, JPEG, WebP, GIF or BMP) from bytes in memory.
    #[cfg(feature = "images")]
    pub fn from_encoded(bytes: &[u8]) -> Result<Self, ImageDecodeError> {
        let decoded = image::load_from_memory(bytes)
            .map_err(|error| ImageDecodeError::Decode(error.to_string()))?;
        let rgba = decoded.to_rgba8();
        let (width, height) = rgba.dimensions();
        Self::from_rgba8(width, height, rgba.into_raw()).map_err(ImageDecodeError::Bitmap)
    }

    /// Reads and decodes an image file (PNG, JPEG, WebP, GIF or BMP) from disk.
    #[cfg(feature = "images")]
    pub fn from_file(path: impl AsRef<std::path::Path>) -> Result<Self, ImageDecodeError> {
        let bytes = std::fs::read(path).map_err(ImageDecodeError::Io)?;
        Self::from_encoded(&bytes)
    }
}

/// Why an encoded image could not be read or decoded into a [`Bitmap`].
#[cfg(feature = "images")]
#[derive(Debug)]
pub enum ImageDecodeError {
    /// Reading the file failed.
    Io(std::io::Error),
    /// The bytes could not be decoded as a supported image format.
    Decode(String),
    /// The decoded pixels did not form a valid bitmap.
    Bitmap(BitmapError),
}

#[cfg(feature = "images")]
impl fmt::Display for ImageDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageDecodeError::Io(error) => write!(f, "cannot read image file: {error}"),
            ImageDecodeError::Decode(error) => write!(f, "cannot decode image: {error}"),
            ImageDecodeError::Bitmap(error) => write!(f, "invalid decoded image: {error}"),
        }
    }
}

#[cfg(feature = "images")]
impl std::error::Error for ImageDecodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ImageDecodeError::Io(error) => Some(error),
            ImageDecodeError::Bitmap(error) => Some(error),
            ImageDecodeError::Decode(_) => None,
        }
    }
}

impl PartialEq for Bitmap {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Bitmap {}

/// Leaves the pixels out: they may be the application's private content.
impl fmt::Debug for Bitmap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bitmap({}x{})", self.width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pixels_must_match_the_size() {
        let image = Bitmap::from_rgba8(2, 1, vec![0; 8]).expect("valid");
        assert_eq!((image.width(), image.height()), (2, 1));
        assert_eq!(image, image.clone());
        let other = Bitmap::from_rgba8(2, 1, vec![0; 8]).expect("valid");
        assert_ne!(image, other);
        assert_eq!(format!("{image:?}"), "Bitmap(2x1)");
        assert_eq!(Bitmap::from_rgba8(0, 1, vec![]), Err(BitmapError::Empty));
        assert_eq!(
            Bitmap::from_rgba8(2, 2, vec![0; 8]),
            Err(BitmapError::WrongLength {
                expected: 16,
                actual: 8
            })
        );
        assert!(Bitmap::from_rgba8(u32::MAX, u32::MAX, vec![0; 4]).is_err());
    }

    #[cfg(feature = "images")]
    #[test]
    fn decodes_png_bytes_and_rejects_invalid_data() {
        use std::io::Cursor;
        let source = image::RgbaImage::from_fn(2, 2, |x, y| {
            image::Rgba([
                if x == 0 { 255 } else { 0 },
                if y == 0 { 128 } else { 64 },
                32,
                255,
            ])
        });
        let mut png = Vec::new();
        source
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("encode png");

        let bitmap = Bitmap::from_encoded(&png).expect("decode png");
        assert_eq!((bitmap.width(), bitmap.height()), (2, 2));
        assert_eq!(&bitmap.pixels()[0..4], &[255, 128, 32, 255]);
        assert_eq!(&bitmap.pixels()[12..16], &[0, 64, 32, 255]);

        let invalid = Bitmap::from_encoded(b"not an image");
        assert!(matches!(invalid, Err(ImageDecodeError::Decode(_))));

        let missing =
            Bitmap::from_file(std::env::temp_dir().join("vitral-nonexistent-image-404.png"));
        assert!(matches!(missing, Err(ImageDecodeError::Io(_))));
    }
}

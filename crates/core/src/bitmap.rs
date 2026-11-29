//! Images already decoded into pixels.

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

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
}

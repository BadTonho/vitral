//! Vitral's images: shown as they are, with the corners the application chose.

use crate::image::ImageParts;
use vitral_view::Element;

/// Vitral's image.
pub fn image(parts: ImageParts) -> Element {
    parts.picture
}

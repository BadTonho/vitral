//! Text for the Vitral UI framework: font loading, shaping, measuring and glyph
//! rasterization, built on `cosmic-text`. Nothing here touches the GPU.
//!
//! Text is shaped once in logical pixels. Drawing it at a display scale asks the
//! [`TextLayout`] for glyphs at that scale, so text stays sharp on high-DPI screens.

mod cache;
mod glyph;
mod style;
mod system;

pub use glyph::{GlyphContent, GlyphImage, GlyphKey, PlacedGlyph};
pub use style::{FontFamily, TextStyle};
pub use system::{TextLayout, TextSystem};

//! Text for the Vitral UI framework: font loading, shaping, measuring and glyph
//! rasterization, built on `cosmic-text`. Nothing here touches the GPU.
//!
//! Text is shaped once in logical pixels. Drawing it at a display scale asks the
//! [`TextLayout`] for glyphs at that scale, so text stays sharp on high-DPI screens.
//!
//! [`EditBuffer`] holds editable text: selection, movement by grapheme and word, undo and
//! input method composition. [`TextLayout`] adds the geometry an editor needs: which offset
//! is under a point, where the caret goes and which rectangles highlight a selection.

mod cache;
mod edit;
mod glyph;
mod layout;
mod style;
mod system;

pub use edit::{Display, EditBuffer, Movement, Preedit, Selection};
pub use glyph::{GlyphContent, GlyphImage, GlyphKey, PlacedGlyph};
pub use layout::{CharacterBox, LineBoxes, TextLayout};
pub use style::{FontFamily, TextStyle};
pub use system::TextSystem;

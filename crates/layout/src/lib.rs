//! Layout for the Vitral UI framework: Flexbox and Grid, computed by `taffy`.
//!
//! [`LayoutStyle`] describes how a node sizes and places its children; [`LayoutTree`] holds
//! the nodes, keyed by the caller's own ids, and computes an absolute [`Rect`] for each one.
//! Leaves whose size depends on their content, such as text, are measured by a function the
//! caller passes to [`LayoutTree::compute`], so this crate knows nothing about text.
//!
//! [`Rect`]: vitral_core::Rect

mod style;
mod tree;

pub use style::{Align, Direction, Display, Inset, Justify, LayoutStyle, Length, Position, Track};
pub use tree::{LayoutTree, MeasureInput};

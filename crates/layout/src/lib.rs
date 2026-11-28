//! Layout for the Vitral UI framework: Flexbox and Grid, computed by `taffy`.
//!
//! [`LayoutStyle`] describes how a node sizes and places its children; [`LayoutTree`] holds
//! the nodes, keyed by the caller's own ids, and computes an absolute [`Rect`] for each one.
//! Leaves whose size depends on their content, such as text, are measured by a function the
//! caller passes to [`LayoutTree::compute`], so this crate knows nothing about text.
//!
//! Nodes whose [`Overflow`] is `Scroll` may be smaller than their content. The tree reports how
//! far each one can scroll and moves its descendants by the offset the caller sets, so every
//! rectangle it returns is where the node appears on screen.
//!
//! [`Rect`]: vitral_core::Rect

mod style;
mod tree;

pub use style::{
    Align, Direction, Display, Inset, Justify, LayoutStyle, Length, Overflow, Position, Track,
};
pub use tree::{LayoutTree, MeasureInput};

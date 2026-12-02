//! Core types shared by every layer of the framework.
//!
//! This crate has no dependencies and knows nothing about windows, the GPU or any
//! application built with the framework.

mod bitmap;
mod color;
mod geometry;
mod paint;

#[cfg(feature = "images")]
pub use bitmap::ImageDecodeError;
pub use bitmap::{Bitmap, BitmapError, ImageFilter};
pub use color::{Color, ParseColorError};
pub use geometry::{Edges, Point, Rect, Size};
pub use paint::{Border, Corners, Outline, Shadow};

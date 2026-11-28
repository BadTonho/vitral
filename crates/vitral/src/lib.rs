//! Vitral: a general-purpose, GPU-accelerated UI framework for Rust desktop applications of
//! any kind.
//!
//! This crate brings the framework's crates together, so an application only needs
//! `cargo add vitral`. The project is in an early stage: only the core types are available.

pub use vitral_core as core;
pub use vitral_core::{Color, Edges, ParseColorError, Point, Rect, Size};

/// The types most applications need, for `use vitral::prelude::*;`.
pub mod prelude {
    pub use vitral_core::{Color, Edges, Point, Rect, Size};
}

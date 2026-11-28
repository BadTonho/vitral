//! The element tree of the Vitral UI framework and the builders that describe it.
//!
//! Interfaces are written in plain Rust with chained methods:
//!
//! ```
//! use vitral_reactive::signal;
//! use vitral_view::{View, column, container, text};
//!
//! fn counter() -> impl View {
//!     let count = signal(0);
//!     column((
//!         text(move || format!("Clicks: {}", count.get())),
//!         container(text("Add"))
//!             .padding(8.0)
//!             .on_click(move |_| count.update(|count| *count += 1)),
//!     ))
//!     .gap(12.0)
//! }
//! ```
//!
//! The view function runs once and builds a [`ViewTree`]. Properties given as closures
//! become reactive effects: when a signal they read changes, only that property of that
//! element is updated. The tree knows nothing about windows; the platform layer feeds it
//! pointer events and draws the [`Scene`](vitral_render::Scene) it produces.

mod builder;
mod event;
mod prop;
mod tree;

pub use builder::{Children, Element, View, column, container, empty, row, text};
pub use event::{MouseButton, PointerEvent};
pub use prop::{IntoProp, IntoText};
pub use tree::{ElementId, TextInfo, ViewTree};

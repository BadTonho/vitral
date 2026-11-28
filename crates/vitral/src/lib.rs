//! Vitral: a general-purpose, GPU-accelerated UI framework for Rust desktop applications of
//! any kind.
//!
//! ```no_run
//! use vitral::prelude::*;
//!
//! fn main() -> vitral::Result {
//!     App::new()
//!         .window(WindowOptions::new("Counter").size(360.0, 240.0), counter)
//!         .run()
//! }
//!
//! fn counter() -> impl View {
//!     let count = signal(0);
//!     column((
//!         text(move || format!("Clicks: {}", count.get())).font_size(20.0),
//!         container(text("Add").color(Color::WHITE))
//!             .padding(Edges::symmetric(8.0, 16.0))
//!             .background(Color::from_hex("#3366ff").unwrap())
//!             .corner_radius(8.0)
//!             .on_click(move |_| count.update(|count| *count += 1)),
//!     ))
//!     .gap(12.0)
//!     .padding(24.0)
//! }
//! ```
//!
//! The view function runs once. Closures passed as properties, such as the text above, run
//! again when the signals they read change, and only what they set is updated and redrawn.
//!
//! The crates behind this one are also available as modules, for less common needs.

pub use vitral_core::{Border, Color, Corners, Edges, ParseColorError, Point, Rect, Shadow, Size};
pub use vitral_platform::{App, Error, WindowOptions};

/// Geometry, colors and paint types.
pub use vitral_core as core;
/// Flexbox and Grid layout.
pub use vitral_layout as layout;
/// Windows and the event loop.
pub use vitral_platform as platform;
/// Signals, memos and effects.
pub use vitral_reactive as reactive;
/// Scenes and the GPU renderer.
pub use vitral_render as render;
/// Fonts, shaping and measuring.
pub use vitral_text as text_system;
/// Elements, builders and pointer events.
pub use vitral_view as view;

/// The result of running an application.
pub type Result<T = (), E = Error> = std::result::Result<T, E>;

/// What most applications need: `use vitral::prelude::*;`.
pub mod prelude {
    pub use vitral_core::{Border, Color, Corners, Edges, Point, Rect, Shadow, Size};
    pub use vitral_layout::{Align, Justify, Length, Track};
    pub use vitral_platform::{App, WindowOptions};
    pub use vitral_reactive::{Memo, Signal, batch, effect, memo, signal};
    pub use vitral_text::FontFamily;
    pub use vitral_view::{
        Element, MouseButton, PointerEvent, View, column, container, empty, row, text,
    };
}

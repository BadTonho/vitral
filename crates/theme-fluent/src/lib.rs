//! Windows 11 Fluent 2 theme and look for the Vitral UI framework.
//!
//! Built entirely with Vitral's tokens and drawing primitives; ships no system fonts or
//! proprietary icon assets. Compiles and runs on every desktop platform.

mod look;
mod tokens;

pub use look::look;
pub use tokens::{from_preferences, theme, theme_choice};

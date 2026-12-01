//! Animation for the Vitral UI framework: values that can be mixed ([`Interpolate`]), how a
//! change moves ([`Transition`], over a set time along an easing curve or on a [`Spring`])
//! and a value on its way ([`Tween`]).
//!
//! Nothing here reads a clock or needs a window: the time of each frame is passed in, so
//! tests control it. The element tree drives these from its own clock.

mod interpolate;
mod transition;
mod tween;

pub use interpolate::Interpolate;
pub use transition::{Curve, Spring, Transition};
pub use tween::Tween;
pub use vitral_theme::Easing;

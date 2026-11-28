//! Pointer input.

use vitral_core::Point;

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    Other(u16),
}

/// What a pointer handler receives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    /// The pointer position in the window, in logical pixels.
    pub position: Point,
    /// The pointer position relative to the element's top-left corner.
    pub local: Point,
    /// The button that changed, for presses, releases and clicks.
    pub button: Option<MouseButton>,
}

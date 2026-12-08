//! Pointer input.

use super::keyboard::Modifiers;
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
    /// 1 for a single press, 2 for a double press, 3 for a triple press, and so on, for
    /// presses, releases and clicks; 0 for moves.
    pub click_count: u32,
}

/// What a wheel or touchpad handler receives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelEvent {
    /// The pointer position in the window, in logical pixels.
    pub position: Point,
    /// The pointer position relative to the element's top-left corner.
    pub local: Point,
    /// How far the wheel or touchpad asked to scroll.
    pub delta: ScrollDelta,
    /// Modifier keys held during the wheel event.
    pub modifiers: Modifiers,
}

/// How far a wheel or touchpad asks to scroll. Positive values scroll toward the end of the
/// content: down and right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollDelta {
    /// Wheel notches, converted with the line height the tree uses.
    Lines { x: f32, y: f32 },
    /// Exact logical pixels, from touchpads and precise wheels.
    Pixels { x: f32, y: f32 },
}

/// How many logical pixels one wheel notch scrolls.
pub const LINE_SCROLL: f32 = 40.0;

impl ScrollDelta {
    /// The delta in logical pixels.
    pub fn pixels(self) -> Point {
        let finite = |value: f32| if value.is_finite() { value } else { 0.0 };
        match self {
            ScrollDelta::Lines { x, y } => {
                Point::new(finite(x) * LINE_SCROLL, finite(y) * LINE_SCROLL)
            }
            ScrollDelta::Pixels { x, y } => Point::new(finite(x), finite(y)),
        }
    }
}

/// The shape of the mouse pointer over an element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorIcon {
    #[default]
    Default,
    /// A hand, for links and clickable items.
    Pointer,
    /// An I-beam, for text that can be edited or selected.
    Text,
    Crosshair,
    Move,
    Copy,
    Grab,
    Grabbing,
    NotAllowed,
    Wait,
    Progress,
    Help,
    ResizeHorizontal,
    ResizeVertical,
    ResizeDiagonalUp,
    ResizeDiagonalDown,
}

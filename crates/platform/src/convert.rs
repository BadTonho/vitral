//! Conversions from `winit` types to Vitral types.

use vitral_core::{Color, Point, Size};
use vitral_view::MouseButton;
use winit::dpi::{PhysicalPosition, PhysicalSize};

pub(crate) fn mouse_button(button: winit::event::MouseButton) -> MouseButton {
    match button {
        winit::event::MouseButton::Left => MouseButton::Left,
        winit::event::MouseButton::Right => MouseButton::Right,
        winit::event::MouseButton::Middle => MouseButton::Middle,
        winit::event::MouseButton::Back => MouseButton::Back,
        winit::event::MouseButton::Forward => MouseButton::Forward,
        winit::event::MouseButton::Other(code) => MouseButton::Other(code),
    }
}

/// A position in physical pixels, as logical pixels.
pub(crate) fn logical_point(position: PhysicalPosition<f64>, scale: f64) -> Point {
    let scale = valid_scale(scale);
    Point::new((position.x / scale) as f32, (position.y / scale) as f32)
}

/// A window size in physical pixels, as logical pixels.
pub(crate) fn logical_size(size: PhysicalSize<u32>, scale: f64) -> Size {
    let scale = valid_scale(scale);
    Size::new(
        (f64::from(size.width) / scale) as f32,
        (f64::from(size.height) / scale) as f32,
    )
}

/// A scale factor that is safe to divide by.
pub(crate) fn valid_scale(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// Opaque colors make an opaque window; the clear color keeps its alpha otherwise.
pub(crate) fn is_opaque(color: Color) -> bool {
    color.a >= 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_map_one_to_one() {
        use winit::event::MouseButton as W;
        assert_eq!(mouse_button(W::Left), MouseButton::Left);
        assert_eq!(mouse_button(W::Right), MouseButton::Right);
        assert_eq!(mouse_button(W::Middle), MouseButton::Middle);
        assert_eq!(mouse_button(W::Back), MouseButton::Back);
        assert_eq!(mouse_button(W::Forward), MouseButton::Forward);
        assert_eq!(mouse_button(W::Other(9)), MouseButton::Other(9));
    }

    #[test]
    fn physical_values_become_logical() {
        assert_eq!(
            logical_point(PhysicalPosition::new(150.0, 75.0), 1.5),
            Point::new(100.0, 50.0)
        );
        assert_eq!(
            logical_size(PhysicalSize::new(800, 600), 2.0),
            Size::new(400.0, 300.0)
        );
        // A broken scale factor is treated as 1 instead of dividing by zero.
        assert_eq!(
            logical_point(PhysicalPosition::new(10.0, 20.0), 0.0),
            Point::new(10.0, 20.0)
        );
        assert_eq!(valid_scale(f64::NAN), 1.0);
        assert!(is_opaque(Color::WHITE));
        assert!(!is_opaque(Color::TRANSPARENT));
    }
}

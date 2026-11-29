//! How a box is painted: corner radii, border and shadow.

use crate::{Color, Point};

/// The radius of each corner of a box, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Corners {
    pub const fn all(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }

    pub fn is_zero(self) -> bool {
        self.top_left <= 0.0
            && self.top_right <= 0.0
            && self.bottom_right <= 0.0
            && self.bottom_left <= 0.0
    }

    /// Limits every radius to half the shorter side, so corners never overlap, and turns
    /// negative radii into zero.
    pub fn clamped(self, width: f32, height: f32) -> Self {
        let limit = (width.min(height) / 2.0).max(0.0);
        let clamp = |radius: f32| radius.clamp(0.0, limit);
        Self {
            top_left: clamp(self.top_left),
            top_right: clamp(self.top_right),
            bottom_right: clamp(self.bottom_right),
            bottom_left: clamp(self.bottom_left),
        }
    }

    /// Multiplies every radius, for example to turn logical pixels into physical ones.
    pub fn scaled(self, factor: f32) -> Self {
        Self {
            top_left: self.top_left * factor,
            top_right: self.top_right * factor,
            bottom_right: self.bottom_right * factor,
            bottom_left: self.bottom_left * factor,
        }
    }
}

impl From<f32> for Corners {
    fn from(radius: f32) -> Self {
        Self::all(radius)
    }
}

/// A line drawn inside the edge of a box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Border {
    pub width: f32,
    pub color: Color,
}

impl Border {
    pub const fn new(width: f32, color: Color) -> Self {
        Self { width, color }
    }

    pub fn is_visible(self) -> bool {
        self.width > 0.0 && self.color.a > 0.0
    }
}

/// A line drawn around the outside of a box, such as a focus ring. It takes no space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outline {
    pub width: f32,
    /// The space between the box and the line.
    pub offset: f32,
    pub color: Color,
}

impl Outline {
    pub const fn new(width: f32, offset: f32, color: Color) -> Self {
        Self {
            width,
            offset,
            color,
        }
    }

    pub fn is_visible(self) -> bool {
        self.width > 0.0 && self.color.a > 0.0
    }

    /// How far the line reaches beyond the box on each side.
    pub fn extent(self) -> f32 {
        (self.width + self.offset).max(0.0)
    }
}

/// A soft shadow drawn behind a box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadow {
    /// How far the shadow is moved from the box.
    pub offset: Point,
    /// How soft the shadow edge is: the distance over which it fades out.
    pub blur: f32,
    /// How much bigger than the box the shadow is, before blurring.
    pub spread: f32,
    pub color: Color,
}

impl Shadow {
    pub const fn new(offset: Point, blur: f32, spread: f32, color: Color) -> Self {
        Self {
            offset,
            blur,
            spread,
            color,
        }
    }

    pub fn is_visible(self) -> bool {
        self.color.a > 0.0
    }

    /// How far the shadow reaches beyond the box on each side, used to size the area drawn.
    pub fn extent(self) -> f32 {
        // A Gaussian is practically invisible beyond three standard deviations, and the blur
        // is treated as two standard deviations.
        self.spread.max(0.0) + self.blur.max(0.0) * 1.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_clamp_to_half_the_shorter_side() {
        let corners = Corners {
            top_left: 100.0,
            top_right: -3.0,
            bottom_right: 5.0,
            bottom_left: 20.0,
        };
        let clamped = corners.clamped(40.0, 30.0);
        assert_eq!(clamped.top_left, 15.0);
        assert_eq!(clamped.top_right, 0.0);
        assert_eq!(clamped.bottom_right, 5.0);
        assert_eq!(clamped.bottom_left, 15.0);
        assert!(Corners::default().is_zero());
        assert!(!Corners::all(1.0).is_zero());
        assert_eq!(Corners::from(4.0).scaled(2.0), Corners::all(8.0));
    }

    #[test]
    fn invisible_borders_and_shadows_are_detected() {
        assert!(Border::new(1.0, Color::BLACK).is_visible());
        assert!(!Border::new(0.0, Color::BLACK).is_visible());
        assert!(!Border::new(2.0, Color::TRANSPARENT).is_visible());
        let shadow = Shadow::new(Point::new(0.0, 2.0), 8.0, 1.0, Color::BLACK.with_alpha(0.3));
        assert!(shadow.is_visible());
        assert_eq!(shadow.extent(), 13.0);
        assert!(!Shadow::default().is_visible());
    }
}

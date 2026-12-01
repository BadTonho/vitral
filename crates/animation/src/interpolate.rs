//! Values that can be mixed.

use vitral_core::{Border, Color, Corners, Outline, Point, Shadow};

/// A value that can move from one state to another.
///
/// `progress` is 0 at `self` and 1 at `to`. Springs overshoot, so it may go a little below 0
/// or above 1; each type keeps its result meaningful, such as colors within their range.
pub trait Interpolate: Clone + PartialEq {
    fn interpolate(&self, to: &Self, progress: f32) -> Self;
}

fn mix(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

impl Interpolate for f32 {
    fn interpolate(&self, to: &Self, progress: f32) -> Self {
        mix(*self, *to, progress)
    }
}

impl Interpolate for f64 {
    fn interpolate(&self, to: &Self, progress: f32) -> Self {
        self + (to - self) * f64::from(progress)
    }
}

impl Interpolate for Point {
    fn interpolate(&self, to: &Self, progress: f32) -> Self {
        Point::new(mix(self.x, to.x, progress), mix(self.y, to.y, progress))
    }
}

/// Colors are mixed premultiplied by their alpha, so fading to a transparent color does not
/// pass through its (invisible) hue.
impl Interpolate for Color {
    fn interpolate(&self, to: &Self, progress: f32) -> Self {
        let alpha = mix(self.a, to.a, progress).clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return to.with_alpha(0.0);
        }
        let channel = |from: f32, to_channel: f32| {
            (mix(from * self.a, to_channel * to.a, progress) / alpha).clamp(0.0, 1.0)
        };
        Color::rgba(
            channel(self.r, to.r),
            channel(self.g, to.g),
            channel(self.b, to.b),
            alpha,
        )
    }
}

impl Interpolate for Corners {
    fn interpolate(&self, to: &Self, progress: f32) -> Self {
        let radius = |from: f32, to: f32| mix(from, to, progress).max(0.0);
        Corners {
            top_left: radius(self.top_left, to.top_left),
            top_right: radius(self.top_right, to.top_right),
            bottom_right: radius(self.bottom_right, to.bottom_right),
            bottom_left: radius(self.bottom_left, to.bottom_left),
        }
    }
}

impl Interpolate for Border {
    fn interpolate(&self, to: &Self, progress: f32) -> Self {
        Border::new(
            mix(self.width, to.width, progress).max(0.0),
            self.color.interpolate(&to.color, progress),
        )
    }
}

/// A missing shadow or outline fades in from, or out to, a transparent copy of the other.
impl Interpolate for Option<Shadow> {
    fn interpolate(&self, to: &Self, progress: f32) -> Self {
        if progress >= 1.0 && to.is_none() {
            return None;
        }
        let hidden = |shadow: Shadow| Shadow {
            color: shadow.color.with_alpha(0.0),
            ..shadow
        };
        let (from, to) = match (*self, *to) {
            (None, None) => return None,
            (Some(from), None) => (from, hidden(from)),
            (None, Some(to)) => (hidden(to), to),
            (Some(from), Some(to)) => (from, to),
        };
        Some(Shadow::new(
            from.offset.interpolate(&to.offset, progress),
            mix(from.blur, to.blur, progress).max(0.0),
            mix(from.spread, to.spread, progress),
            from.color.interpolate(&to.color, progress),
        ))
    }
}

impl Interpolate for Option<Outline> {
    fn interpolate(&self, to: &Self, progress: f32) -> Self {
        if progress >= 1.0 && to.is_none() {
            return None;
        }
        let hidden = |outline: Outline| Outline {
            color: outline.color.with_alpha(0.0),
            ..outline
        };
        let (from, to) = match (*self, *to) {
            (None, None) => return None,
            (Some(from), None) => (from, hidden(from)),
            (None, Some(to)) => (hidden(to), to),
            (Some(from), Some(to)) => (from, to),
        };
        Some(Outline::new(
            mix(from.width, to.width, progress).max(0.0),
            mix(from.offset, to.offset, progress),
            from.color.interpolate(&to.color, progress),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_points_may_overshoot() {
        assert_eq!(10.0_f32.interpolate(&20.0, 0.5), 15.0);
        assert_eq!(10.0_f64.interpolate(&20.0, 1.5), 25.0);
        assert_eq!(
            Point::new(0.0, 10.0).interpolate(&Point::new(10.0, 0.0), 0.2),
            Point::new(2.0, 8.0)
        );
    }

    #[test]
    fn colors_stay_in_range_and_fade_without_changing_hue() {
        let red = Color::rgba(1.0, 0.0, 0.0, 1.0);
        let clear_blue = Color::rgba(0.0, 0.0, 1.0, 0.0);
        let half = red.interpolate(&clear_blue, 0.5);
        assert_eq!(half, Color::rgba(1.0, 0.0, 0.0, 0.5));
        let over = Color::BLACK.interpolate(&Color::WHITE, 1.4);
        assert_eq!(over, Color::WHITE);
        assert_eq!(red.interpolate(&clear_blue, 1.0).a, 0.0);
    }

    #[test]
    fn missing_shadows_fade_in_and_out() {
        let shadow = Shadow::new(Point::new(0.0, 4.0), 8.0, 0.0, Color::BLACK);
        let entering = None.interpolate(&Some(shadow), 0.5).expect("a shadow");
        assert_eq!(entering.color.a, 0.5);
        assert_eq!(entering.blur, 8.0);
        assert_eq!(Some(shadow).interpolate(&None, 1.0), None);
        assert!(Some(shadow).interpolate(&None, 0.5).is_some());
        assert_eq!(None::<Shadow>.interpolate(&None, 0.5), None);
    }

    #[test]
    fn sizes_never_turn_negative() {
        let corners = Corners::all(2.0).interpolate(&Corners::all(0.0), 1.5);
        assert!(corners.is_zero());
        let border = Border::new(1.0, Color::BLACK).interpolate(&Border::default(), 2.0);
        assert_eq!(border.width, 0.0);
    }
}

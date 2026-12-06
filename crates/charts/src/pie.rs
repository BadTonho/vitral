//! Pie and donut charts: shares of a whole.

use std::f32::consts::{FRAC_PI_2, TAU};
use vitral_core::{Color, Point, Size};

/// One share of a pie.
#[derive(Clone, Debug, PartialEq)]
pub struct Slice {
    pub label: String,
    /// Its size; negative and non-finite values count as zero.
    pub value: f64,
    pub color: Option<Color>,
}

impl Slice {
    pub fn new(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            color: None,
        }
    }

    #[must_use]
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    fn amount(&self) -> f64 {
        if self.value.is_finite() {
            self.value.max(0.0)
        } else {
            0.0
        }
    }
}

/// A slice's place: from `start` to `end`, in radians clockwise from the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wedge {
    pub index: usize,
    pub start: f32,
    pub end: f32,
    /// Its share of the whole, from 0 to 1.
    pub share: f64,
}

/// Where the slices go in an area of `size`.
#[derive(Clone, Debug, PartialEq)]
pub struct Pie {
    pub center: Point,
    pub radius: f32,
    /// The radius of the hole, 0 for a full pie.
    pub inner: f32,
    pub wedges: Vec<Wedge>,
}

impl Pie {
    /// `hole` is the size of the hole as a fraction of the radius, 0 for a full pie.
    pub fn compute(slices: &[Slice], size: Size, hole: f32) -> Self {
        let radius = (size.width.min(size.height) / 2.0 - 4.0).max(0.0);
        let total: f64 = slices.iter().map(Slice::amount).sum();
        let mut angle = 0.0f32;
        let wedges = slices
            .iter()
            .enumerate()
            .map(|(index, slice)| {
                let share = if total > 0.0 {
                    slice.amount() / total
                } else {
                    0.0
                };
                let start = angle;
                angle += share as f32 * TAU;
                Wedge {
                    index,
                    start,
                    end: angle,
                    share,
                }
            })
            .collect();
        Self {
            center: Point::new(size.width / 2.0, size.height / 2.0),
            radius,
            inner: radius * hole.clamp(0.0, 0.95),
            wedges,
        }
    }

    /// The point at `angle` (clockwise from the top) and `distance` from the center.
    pub fn point_at(&self, angle: f32, distance: f32) -> Point {
        let radians = angle - FRAC_PI_2;
        Point::new(
            self.center.x + distance * radians.cos(),
            self.center.y + distance * radians.sin(),
        )
    }

    /// The outline of wedge `wedge`, as points to fill: the outer arc, then the inner arc
    /// back, or the center for a full pie.
    pub fn outline(&self, wedge: &Wedge) -> Vec<Point> {
        let sweep = wedge.end - wedge.start;
        let steps = ((sweep / TAU) * 96.0).ceil().max(1.0) as usize;
        let mut points: Vec<Point> = (0..=steps)
            .map(|step| {
                self.point_at(
                    wedge.start + sweep * step as f32 / steps as f32,
                    self.radius,
                )
            })
            .collect();
        if self.inner > 0.0 {
            points.extend((0..=steps).rev().map(|step| {
                self.point_at(wedge.start + sweep * step as f32 / steps as f32, self.inner)
            }));
        } else {
            points.push(self.center);
        }
        points
    }

    /// The slice at `point`, if any.
    pub fn slice_at(&self, point: Point) -> Option<usize> {
        let (dx, dy) = (point.x - self.center.x, point.y - self.center.y);
        let distance = (dx * dx + dy * dy).sqrt();
        if distance > self.radius || distance < self.inner {
            return None;
        }
        let angle = (dy.atan2(dx) + FRAC_PI_2).rem_euclid(TAU);
        self.wedges
            .iter()
            .find(|wedge| wedge.end > wedge.start && angle >= wedge.start && angle < wedge.end)
            .map(|wedge| wedge.index)
    }
}

/// A share as a percentage with one decimal, such as `42.5%`.
pub fn format_share(share: f64) -> String {
    format!("{:.1}%", share * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slices() -> Vec<Slice> {
        vec![
            Slice::new("Rent", 50.0),
            Slice::new("Food", 25.0),
            Slice::new("Fun", 25.0),
            Slice::new("Broken", f64::NAN),
        ]
    }

    #[test]
    fn shares_split_the_circle() {
        let pie = Pie::compute(&slices(), Size::new(200.0, 200.0), 0.0);
        assert_eq!(pie.wedges[0].share, 0.5);
        assert!((pie.wedges[0].end - std::f32::consts::PI).abs() < 1e-5);
        assert!((pie.wedges[2].end - TAU).abs() < 1e-5);
        assert_eq!(pie.wedges[3].share, 0.0);
        assert_eq!(format_share(pie.wedges[1].share), "25.0%");
    }

    #[test]
    fn points_find_their_slice() {
        let pie = Pie::compute(&slices(), Size::new(200.0, 200.0), 0.5);
        // Right of the center is a quarter turn: inside "Rent".
        assert_eq!(pie.slice_at(Point::new(170.0, 100.0)), Some(0));
        // Left of the center is three quarters: "Fun".
        assert_eq!(pie.slice_at(Point::new(30.0, 100.0)), Some(2));
        // Below: the start of "Food".
        assert_eq!(pie.slice_at(Point::new(100.0, 170.0)), Some(1));
        assert_eq!(pie.slice_at(Point::new(100.0, 100.0)), None, "in the hole");
        assert_eq!(pie.slice_at(Point::new(0.0, 0.0)), None, "outside");
    }

    #[test]
    fn outlines_close_on_the_center_or_the_hole() {
        let full = Pie::compute(&slices(), Size::new(100.0, 100.0), 0.0);
        let outline = full.outline(&full.wedges[0]);
        assert_eq!(*outline.last().unwrap(), full.center);
        let donut = Pie::compute(&slices(), Size::new(100.0, 100.0), 0.6);
        let ring = donut.outline(&donut.wedges[0]);
        assert!(ring.len() > outline.len());
    }
}

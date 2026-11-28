//! Positions and sizes in logical pixels.

/// A position. `y` grows downward.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl std::ops::Add for Point {
    type Output = Point;

    fn add(self, other: Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y)
    }
}

impl std::ops::Sub for Point {
    type Output = Point;

    fn sub(self, other: Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y)
    }
}

/// A width and height. Negative values are clamped to zero.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width: width.max(0.0),
            height: height.max(0.0),
        }
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// Distances from each side, such as padding, margins or border widths.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Edges {
    pub const fn all(value: f32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    pub const fn symmetric(vertical: f32, horizontal: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    /// Moves the edges as one: `(top, right, bottom, left)`.
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub fn horizontal(self) -> f32 {
        self.left + self.right
    }

    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }
}

impl From<f32> for Edges {
    /// The same distance on every side.
    fn from(value: f32) -> Self {
        Self::all(value)
    }
}

/// An axis-aligned rectangle: its top-left corner and its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub fn right(self) -> f32 {
        self.origin.x + self.size.width
    }

    pub fn bottom(self) -> f32 {
        self.origin.y + self.size.height
    }

    /// True for points on the top and left edges, false on the right and bottom edges, so
    /// rectangles placed side by side never both contain the same point.
    pub fn contains(self, point: Point) -> bool {
        point.x >= self.origin.x
            && point.x < self.right()
            && point.y >= self.origin.y
            && point.y < self.bottom()
    }

    /// The overlapping area, or `None` when the rectangles only touch or do not meet.
    pub fn intersect(self, other: Rect) -> Option<Rect> {
        let left = self.origin.x.max(other.origin.x);
        let top = self.origin.y.max(other.origin.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        (right > left && bottom > top).then(|| Rect::new(left, top, right - left, bottom - top))
    }

    /// The same rectangle moved by `offset`.
    pub fn translated(self, offset: Point) -> Rect {
        Rect {
            origin: self.origin + offset,
            size: self.size,
        }
    }

    /// Grows the rectangle by `amount` on every side; a negative amount shrinks it.
    pub fn expanded(self, amount: f32) -> Rect {
        Rect::new(
            self.origin.x - amount,
            self.origin.y - amount,
            self.size.width + amount * 2.0,
            self.size.height + amount * 2.0,
        )
    }

    /// Shrinks the rectangle by `edges`; the size never becomes negative.
    pub fn inset(self, edges: Edges) -> Rect {
        Rect::new(
            self.origin.x + edges.left,
            self.origin.y + edges.top,
            self.size.width - edges.horizontal(),
            self.size.height - edges.vertical(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_sizes_become_empty() {
        let size = Size::new(-4.0, 10.0);
        assert_eq!(size.width, 0.0);
        assert!(size.is_empty());
        assert!(!Size::new(1.0, 1.0).is_empty());
    }

    #[test]
    fn contains_includes_top_left_and_excludes_bottom_right() {
        let rect = Rect::new(10.0, 20.0, 30.0, 40.0);
        assert!(rect.contains(Point::new(10.0, 20.0)));
        assert!(rect.contains(Point::new(39.9, 59.9)));
        assert!(!rect.contains(Point::new(40.0, 30.0)));
        assert!(!rect.contains(Point::new(20.0, 60.0)));
        assert!(!rect.contains(Point::new(9.9, 30.0)));
    }

    #[test]
    fn intersect_returns_overlap_or_none() {
        let a = Rect::new(0.0, 0.0, 100.0, 50.0);
        let b = Rect::new(60.0, 20.0, 100.0, 100.0);
        assert_eq!(a.intersect(b), Some(Rect::new(60.0, 20.0, 40.0, 30.0)));
        let touching = Rect::new(100.0, 0.0, 10.0, 10.0);
        assert_eq!(a.intersect(touching), None);
        let apart = Rect::new(500.0, 500.0, 10.0, 10.0);
        assert_eq!(a.intersect(apart), None);
    }

    #[test]
    fn edges_from_one_value_or_four() {
        assert_eq!(Edges::from(3.0), Edges::all(3.0));
        let edges = Edges::new(1.0, 2.0, 3.0, 4.0);
        assert_eq!(
            (edges.top, edges.right, edges.bottom, edges.left),
            (1.0, 2.0, 3.0, 4.0)
        );
        assert_eq!(edges.horizontal(), 6.0);
        assert_eq!(edges.vertical(), 4.0);
    }

    #[test]
    fn translate_and_expand() {
        let rect = Rect::new(10.0, 10.0, 20.0, 30.0);
        assert_eq!(
            rect.translated(Point::new(5.0, -5.0)),
            Rect::new(15.0, 5.0, 20.0, 30.0)
        );
        assert_eq!(rect.expanded(4.0), Rect::new(6.0, 6.0, 28.0, 38.0));
        assert_eq!(rect.expanded(-20.0).size, Size::new(0.0, 0.0));
        assert_eq!(
            Point::new(1.0, 2.0) + Point::new(3.0, 4.0) - Point::new(1.0, 1.0),
            Point::new(3.0, 5.0)
        );
    }

    #[test]
    fn inset_shrinks_and_never_goes_negative() {
        let rect = Rect::new(0.0, 0.0, 100.0, 40.0);
        assert_eq!(
            rect.inset(Edges::symmetric(5.0, 10.0)),
            Rect::new(10.0, 5.0, 80.0, 30.0)
        );
        let collapsed = rect.inset(Edges::all(60.0));
        assert!(collapsed.size.is_empty());
        assert_eq!(collapsed.size, Size::new(0.0, 0.0));
    }
}

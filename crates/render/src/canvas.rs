//! 2D vector canvas: paths, fills, gradients, strokes, transforms and HiDPI rasterization.

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use vitral_core::{Color, Corners, Point, Rect, Size};

/// A 2D affine transformation matrix:
/// `x' = sx * x + kx * y + tx`
/// `y' = ky * x + sy * y + ty`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform2D {
    pub sx: f32,
    pub ky: f32,
    pub kx: f32,
    pub sy: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform2D {
    pub const IDENTITY: Self = Self {
        sx: 1.0,
        ky: 0.0,
        kx: 0.0,
        sy: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub const fn translate(tx: f32, ty: f32) -> Self {
        Self {
            tx,
            ty,
            ..Self::IDENTITY
        }
    }

    pub const fn scale(sx: f32, sy: f32) -> Self {
        Self {
            sx,
            sy,
            ..Self::IDENTITY
        }
    }

    /// Rotation in radians, clockwise in screen coordinates (y down).
    pub fn rotate(radians: f32) -> Self {
        let (sin, cos) = radians.sin_cos();
        Self {
            sx: cos,
            ky: sin,
            kx: -sin,
            sy: cos,
            tx: 0.0,
            ty: 0.0,
        }
    }

    /// Combines `self` followed by `other` (`self * other`).
    pub fn concat(self, other: Self) -> Self {
        Self {
            sx: self.sx * other.sx + self.kx * other.ky,
            ky: self.ky * other.sx + self.sy * other.ky,
            kx: self.sx * other.kx + self.kx * other.sy,
            sy: self.ky * other.kx + self.sy * other.sy,
            tx: self.sx * other.tx + self.kx * other.ty + self.tx,
            ty: self.ky * other.tx + self.sy * other.ty + self.ty,
        }
    }

    pub fn transform_point(self, point: Point) -> Point {
        Point::new(
            self.sx * point.x + self.kx * point.y + self.tx,
            self.ky * point.x + self.sy * point.y + self.ty,
        )
    }

    fn to_skia(self) -> tiny_skia::Transform {
        tiny_skia::Transform::from_row(self.sx, self.ky, self.kx, self.sy, self.tx, self.ty)
    }
}

/// One segment of a vector [`Path`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathSegment {
    MoveTo(Point),
    LineTo(Point),
    QuadTo { control: Point, to: Point },
    CubicTo { c1: Point, c2: Point, to: Point },
    Close,
}

/// An immutable 2D vector path in logical pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    segments: Arc<[PathSegment]>,
}

impl Path {
    pub fn builder() -> PathBuilder {
        PathBuilder::default()
    }

    pub fn segments(&self) -> &[PathSegment] {
        &self.segments
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    pub fn rect(rect: Rect) -> Self {
        let mut b = PathBuilder::default();
        b.rect(rect);
        b.build()
    }

    pub fn rounded_rect(rect: Rect, corners: Corners) -> Self {
        let mut b = PathBuilder::default();
        b.rounded_rect(rect, corners);
        b.build()
    }

    pub fn circle(center: Point, radius: f32) -> Self {
        let mut b = PathBuilder::default();
        b.circle(center, radius);
        b.build()
    }

    fn to_skia(&self) -> Option<tiny_skia::Path> {
        let mut pb = tiny_skia::PathBuilder::new();
        for &seg in self.segments.iter() {
            match seg {
                PathSegment::MoveTo(p) => pb.move_to(p.x, p.y),
                PathSegment::LineTo(p) => pb.line_to(p.x, p.y),
                PathSegment::QuadTo { control, to } => pb.quad_to(control.x, control.y, to.x, to.y),
                PathSegment::CubicTo { c1, c2, to } => {
                    pb.cubic_to(c1.x, c1.y, c2.x, c2.y, to.x, to.y)
                }
                PathSegment::Close => pb.close(),
            }
        }
        pb.finish()
    }
}

/// Builds a [`Path`] incrementally.
#[derive(Clone, Debug, Default)]
pub struct PathBuilder {
    segments: Vec<PathSegment>,
}

impl PathBuilder {
    pub fn move_to(&mut self, point: Point) -> &mut Self {
        self.segments.push(PathSegment::MoveTo(point));
        self
    }

    pub fn line_to(&mut self, point: Point) -> &mut Self {
        self.segments.push(PathSegment::LineTo(point));
        self
    }

    pub fn quad_to(&mut self, control: Point, to: Point) -> &mut Self {
        self.segments.push(PathSegment::QuadTo { control, to });
        self
    }

    pub fn cubic_to(&mut self, c1: Point, c2: Point, to: Point) -> &mut Self {
        self.segments.push(PathSegment::CubicTo { c1, c2, to });
        self
    }

    pub fn close(&mut self) -> &mut Self {
        self.segments.push(PathSegment::Close);
        self
    }

    pub fn rect(&mut self, rect: Rect) -> &mut Self {
        if rect.size.is_empty() {
            return self;
        }
        let (x, y, w, h) = (
            rect.origin.x,
            rect.origin.y,
            rect.size.width,
            rect.size.height,
        );
        self.move_to(Point::new(x, y))
            .line_to(Point::new(x + w, y))
            .line_to(Point::new(x + w, y + h))
            .line_to(Point::new(x, y + h))
            .close()
    }

    pub fn rounded_rect(&mut self, rect: Rect, corners: Corners) -> &mut Self {
        if rect.size.is_empty() {
            return self;
        }
        let c = corners.clamped(rect.size.width, rect.size.height);
        let (x, y, r, b) = (rect.origin.x, rect.origin.y, rect.right(), rect.bottom());
        // Cubic Bezier approximation constant for a quarter circle: 4/3 * (sqrt(2) - 1).
        const K: f32 = 0.552_284_8;

        self.move_to(Point::new(x + c.top_left, y));
        self.line_to(Point::new(r - c.top_right, y));
        if c.top_right > 0.0 {
            let d = c.top_right * K;
            self.cubic_to(
                Point::new(r - c.top_right + d, y),
                Point::new(r, y + c.top_right - d),
                Point::new(r, y + c.top_right),
            );
        }
        self.line_to(Point::new(r, b - c.bottom_right));
        if c.bottom_right > 0.0 {
            let d = c.bottom_right * K;
            self.cubic_to(
                Point::new(r, b - c.bottom_right + d),
                Point::new(r - c.bottom_right + d, b),
                Point::new(r - c.bottom_right, b),
            );
        }
        self.line_to(Point::new(x + c.bottom_left, b));
        if c.bottom_left > 0.0 {
            let d = c.bottom_left * K;
            self.cubic_to(
                Point::new(x + c.bottom_left - d, b),
                Point::new(x, b - c.bottom_left + d),
                Point::new(x, b - c.bottom_left),
            );
        }
        self.line_to(Point::new(x, y + c.top_left));
        if c.top_left > 0.0 {
            let d = c.top_left * K;
            self.cubic_to(
                Point::new(x, y + c.top_left - d),
                Point::new(x + c.top_left - d, y),
                Point::new(x + c.top_left, y),
            );
        }
        self.close()
    }

    pub fn circle(&mut self, center: Point, radius: f32) -> &mut Self {
        if !radius.is_finite() || radius <= 0.0 {
            return self;
        }
        self.ellipse(center, Size::new(radius, radius))
    }

    pub fn ellipse(&mut self, center: Point, radii: Size) -> &mut Self {
        if radii.is_empty() {
            return self;
        }
        const K: f32 = 0.552_284_8;
        let (cx, cy, rx, ry) = (center.x, center.y, radii.width, radii.height);
        let (kx, ky) = (rx * K, ry * K);
        self.move_to(Point::new(cx, cy - ry))
            .cubic_to(
                Point::new(cx + kx, cy - ry),
                Point::new(cx + rx, cy - ky),
                Point::new(cx + rx, cy),
            )
            .cubic_to(
                Point::new(cx + rx, cy + ky),
                Point::new(cx + kx, cy + ry),
                Point::new(cx, cy + ry),
            )
            .cubic_to(
                Point::new(cx - kx, cy + ry),
                Point::new(cx - rx, cy + ky),
                Point::new(cx - rx, cy),
            )
            .cubic_to(
                Point::new(cx - rx, cy - ky),
                Point::new(cx - kx, cy - ry),
                Point::new(cx, cy - ry),
            )
            .close()
    }

    pub fn build(self) -> Path {
        Path {
            segments: self.segments.into(),
        }
    }
}

/// A color stop along a gradient, with `offset` in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorStop {
    pub offset: f32,
    pub color: Color,
}

impl ColorStop {
    pub const fn new(offset: f32, color: Color) -> Self {
        Self { offset, color }
    }
}

/// How a path is filled or stroked.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Solid(Color),
    LinearGradient {
        start: Point,
        end: Point,
        stops: Vec<ColorStop>,
    },
    RadialGradient {
        center: Point,
        radius: f32,
        stops: Vec<ColorStop>,
    },
}

impl From<Color> for Paint {
    fn from(color: Color) -> Self {
        Paint::Solid(color)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineCap {
    #[default]
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FillRule {
    #[default]
    NonZero,
    EvenOdd,
}

/// How the outline of a path is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct StrokeStyle {
    pub width: f32,
    pub cap: LineCap,
    pub join: LineJoin,
    pub miter_limit: f32,
    pub dash: Option<(Vec<f32>, f32)>,
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self {
            width: 1.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            miter_limit: 4.0,
            dash: None,
        }
    }
}

impl StrokeStyle {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            ..Self::default()
        }
    }

    pub fn cap(mut self, cap: LineCap) -> Self {
        self.cap = cap;
        self
    }

    pub fn join(mut self, join: LineJoin) -> Self {
        self.join = join;
        self
    }

    pub fn dash(mut self, intervals: Vec<f32>, offset: f32) -> Self {
        self.dash = Some((intervals, offset));
        self
    }
}

/// One recorded vector drawing command.
#[derive(Clone, Debug, PartialEq)]
pub enum CanvasCommand {
    Save,
    Restore,
    Transform(Transform2D),
    ClipRect(Rect),
    Fill {
        path: Path,
        paint: Paint,
        rule: FillRule,
    },
    Stroke {
        path: Path,
        paint: Paint,
        style: StrokeStyle,
    },
}

/// An immutable list of recorded vector drawing commands, cheap to clone.
#[derive(Clone)]
pub struct CanvasDrawing {
    id: u64,
    commands: Arc<[CanvasCommand]>,
}

impl CanvasDrawing {
    pub fn empty() -> Self {
        Self::from_commands(Vec::new())
    }

    pub fn from_commands(commands: Vec<CanvasCommand>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            commands: commands.into(),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn commands(&self) -> &[CanvasCommand] {
        &self.commands
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Rasterizes the drawing into premultiplied RGBA8 pixels at `width` by `height` with
    /// display `scale`.
    pub(crate) fn rasterize_premultiplied(
        &self,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Option<Vec<u8>> {
        if width == 0 || height == 0 {
            return None;
        }
        let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
        let base = tiny_skia::Transform::from_scale(scale, scale);
        let mut stack: Vec<(tiny_skia::Transform, Option<tiny_skia::Mask>)> = Vec::new();
        let mut current_transform = base;
        let mut current_clip: Option<tiny_skia::Mask> = None;

        for command in self.commands.iter() {
            match command {
                CanvasCommand::Save => {
                    stack.push((current_transform, current_clip.clone()));
                }
                CanvasCommand::Restore => {
                    if let Some((t, c)) = stack.pop() {
                        current_transform = t;
                        current_clip = c;
                    }
                }
                CanvasCommand::Transform(t) => {
                    current_transform = current_transform.pre_concat(t.to_skia());
                }
                CanvasCommand::ClipRect(rect) => {
                    if let Some(path) = Path::rect(*rect).to_skia() {
                        let mut mask = current_clip
                            .clone()
                            .or_else(|| tiny_skia::Mask::new(width, height));
                        if let Some(m) = mask.as_mut() {
                            if current_clip.is_some() {
                                m.intersect_path(
                                    &path,
                                    tiny_skia::FillRule::Winding,
                                    true,
                                    current_transform,
                                );
                            } else {
                                m.fill_path(
                                    &path,
                                    tiny_skia::FillRule::Winding,
                                    true,
                                    current_transform,
                                );
                            }
                        }
                        current_clip = mask;
                    }
                }
                CanvasCommand::Fill { path, paint, rule } => {
                    let Some(skia_path) = path.to_skia() else {
                        continue;
                    };
                    let Some(skia_paint) = to_skia_paint(paint) else {
                        continue;
                    };
                    let skia_rule = match rule {
                        FillRule::NonZero => tiny_skia::FillRule::Winding,
                        FillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
                    };
                    pixmap.fill_path(
                        &skia_path,
                        &skia_paint,
                        skia_rule,
                        current_transform,
                        current_clip.as_ref(),
                    );
                }
                CanvasCommand::Stroke { path, paint, style } => {
                    if style.width <= 0.0 {
                        continue;
                    }
                    let Some(skia_path) = path.to_skia() else {
                        continue;
                    };
                    let Some(skia_paint) = to_skia_paint(paint) else {
                        continue;
                    };
                    let stroke = to_skia_stroke(style);
                    pixmap.stroke_path(
                        &skia_path,
                        &skia_paint,
                        &stroke,
                        current_transform,
                        current_clip.as_ref(),
                    );
                }
            }
        }
        Some(pixmap.take())
    }
}

impl PartialEq for CanvasDrawing {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for CanvasDrawing {}

impl fmt::Debug for CanvasDrawing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CanvasDrawing({} commands)", self.commands.len())
    }
}

/// Records 2D vector drawing commands into a [`CanvasDrawing`].
#[derive(Default)]
pub struct Painter {
    commands: Vec<CanvasCommand>,
}

impl Painter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn save(&mut self) -> &mut Self {
        self.commands.push(CanvasCommand::Save);
        self
    }

    pub fn restore(&mut self) -> &mut Self {
        self.commands.push(CanvasCommand::Restore);
        self
    }

    pub fn transform(&mut self, transform: Transform2D) -> &mut Self {
        self.commands.push(CanvasCommand::Transform(transform));
        self
    }

    pub fn translate(&mut self, dx: f32, dy: f32) -> &mut Self {
        self.transform(Transform2D::translate(dx, dy))
    }

    pub fn scale(&mut self, sx: f32, sy: f32) -> &mut Self {
        self.transform(Transform2D::scale(sx, sy))
    }

    pub fn rotate(&mut self, radians: f32) -> &mut Self {
        self.transform(Transform2D::rotate(radians))
    }

    pub fn clip_rect(&mut self, rect: Rect) -> &mut Self {
        self.commands.push(CanvasCommand::ClipRect(rect));
        self
    }

    pub fn fill(&mut self, path: Path, paint: impl Into<Paint>, rule: FillRule) -> &mut Self {
        self.commands.push(CanvasCommand::Fill {
            path,
            paint: paint.into(),
            rule,
        });
        self
    }

    pub fn stroke(&mut self, path: Path, paint: impl Into<Paint>, style: StrokeStyle) -> &mut Self {
        self.commands.push(CanvasCommand::Stroke {
            path,
            paint: paint.into(),
            style,
        });
        self
    }

    pub fn fill_rect(&mut self, rect: Rect, paint: impl Into<Paint>) -> &mut Self {
        self.fill(Path::rect(rect), paint, FillRule::NonZero)
    }

    pub fn stroke_rect(
        &mut self,
        rect: Rect,
        paint: impl Into<Paint>,
        style: StrokeStyle,
    ) -> &mut Self {
        self.stroke(Path::rect(rect), paint, style)
    }

    pub fn fill_rounded_rect(
        &mut self,
        rect: Rect,
        corners: Corners,
        paint: impl Into<Paint>,
    ) -> &mut Self {
        self.fill(Path::rounded_rect(rect, corners), paint, FillRule::NonZero)
    }

    pub fn stroke_rounded_rect(
        &mut self,
        rect: Rect,
        corners: Corners,
        paint: impl Into<Paint>,
        style: StrokeStyle,
    ) -> &mut Self {
        self.stroke(Path::rounded_rect(rect, corners), paint, style)
    }

    pub fn fill_circle(
        &mut self,
        center: Point,
        radius: f32,
        paint: impl Into<Paint>,
    ) -> &mut Self {
        self.fill(Path::circle(center, radius), paint, FillRule::NonZero)
    }

    pub fn stroke_circle(
        &mut self,
        center: Point,
        radius: f32,
        paint: impl Into<Paint>,
        style: StrokeStyle,
    ) -> &mut Self {
        self.stroke(Path::circle(center, radius), paint, style)
    }

    pub fn draw_line(
        &mut self,
        from: Point,
        to: Point,
        paint: impl Into<Paint>,
        style: StrokeStyle,
    ) -> &mut Self {
        let mut b = Path::builder();
        b.move_to(from).line_to(to);
        self.stroke(b.build(), paint, style)
    }

    pub fn finish(self) -> CanvasDrawing {
        CanvasDrawing::from_commands(self.commands)
    }
}

fn to_skia_color(c: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba(
        c.r.clamp(0.0, 1.0),
        c.g.clamp(0.0, 1.0),
        c.b.clamp(0.0, 1.0),
        c.a.clamp(0.0, 1.0),
    )
    .unwrap_or(tiny_skia::Color::TRANSPARENT)
}

fn to_skia_stops(stops: &[ColorStop]) -> Vec<tiny_skia::GradientStop> {
    stops
        .iter()
        .map(|s| tiny_skia::GradientStop::new(s.offset.clamp(0.0, 1.0), to_skia_color(s.color)))
        .collect()
}

fn to_skia_paint(paint: &Paint) -> Option<tiny_skia::Paint<'static>> {
    let mut skia = tiny_skia::Paint {
        anti_alias: true,
        ..tiny_skia::Paint::default()
    };
    match paint {
        Paint::Solid(color) => {
            skia.set_color(to_skia_color(*color));
        }
        Paint::LinearGradient { start, end, stops } => {
            let shader = tiny_skia::LinearGradient::new(
                tiny_skia::Point::from_xy(start.x, start.y),
                tiny_skia::Point::from_xy(end.x, end.y),
                to_skia_stops(stops),
                tiny_skia::SpreadMode::Pad,
                tiny_skia::Transform::identity(),
            )?;
            skia.shader = shader;
        }
        Paint::RadialGradient {
            center,
            radius,
            stops,
        } => {
            let pt = tiny_skia::Point::from_xy(center.x, center.y);
            let shader = tiny_skia::RadialGradient::new(
                pt,
                0.0,
                pt,
                radius.max(0.001),
                to_skia_stops(stops),
                tiny_skia::SpreadMode::Pad,
                tiny_skia::Transform::identity(),
            )?;
            skia.shader = shader;
        }
    }
    Some(skia)
}

fn to_skia_stroke(style: &StrokeStyle) -> tiny_skia::Stroke {
    tiny_skia::Stroke {
        width: style.width,
        miter_limit: style.miter_limit,
        line_cap: match style.cap {
            LineCap::Butt => tiny_skia::LineCap::Butt,
            LineCap::Round => tiny_skia::LineCap::Round,
            LineCap::Square => tiny_skia::LineCap::Square,
        },
        line_join: match style.join {
            LineJoin::Miter => tiny_skia::LineJoin::Miter,
            LineJoin::Round => tiny_skia::LineJoin::Round,
            LineJoin::Bevel => tiny_skia::LineJoin::Bevel,
        },
        dash: style
            .dash
            .as_ref()
            .and_then(|(intervals, offset)| tiny_skia::StrokeDash::new(intervals.clone(), *offset)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rasterizes_filled_circle_and_clip() {
        let mut painter = Painter::new();
        painter.save();
        painter.clip_rect(Rect::new(0.0, 0.0, 10.0, 20.0));
        painter.fill_circle(Point::new(10.0, 10.0), 8.0, Color::rgba(0.0, 1.0, 0.0, 1.0));
        painter.restore();
        let drawing = painter.finish();
        assert_eq!(drawing.commands().len(), 4);

        let pixels = drawing
            .rasterize_premultiplied(20, 20, 1.0)
            .expect("rasterize");
        // Left side of circle inside clip is green.
        let left = (10 * 20 + 6) * 4;
        assert_eq!(&pixels[left..left + 4], &[0, 255, 0, 255]);
        // Right side of circle outside clip is transparent.
        let right = (10 * 20 + 14) * 4;
        assert_eq!(&pixels[right..right + 4], &[0, 0, 0, 0]);
    }

    #[test]
    fn radial_gradients_go_from_the_center_to_the_radius() {
        let mut painter = Painter::new();
        painter.fill_rect(
            Rect::new(0.0, 0.0, 40.0, 40.0),
            Paint::RadialGradient {
                center: Point::new(20.0, 20.0),
                radius: 16.0,
                stops: vec![
                    ColorStop::new(0.0, Color::rgba(1.0, 0.0, 0.0, 1.0)),
                    ColorStop::new(1.0, Color::rgba(0.0, 0.0, 1.0, 1.0)),
                ],
            },
        );
        let pixels = painter
            .finish()
            .rasterize_premultiplied(40, 40, 1.0)
            .expect("rasterize");
        let at = |x: usize, y: usize| {
            let index = (y * 40 + x) * 4;
            [
                pixels[index],
                pixels[index + 1],
                pixels[index + 2],
                pixels[index + 3],
            ]
        };
        let center = at(20, 20);
        assert!(center[0] > 230 && center[2] < 25, "{center:?}");
        // Halfway out, both colors mix; past the radius, the last color pads.
        let halfway = at(28, 20);
        assert!((90..170).contains(&halfway[0]), "{halfway:?}");
        assert!((90..170).contains(&halfway[2]), "{halfway:?}");
        let corner = at(1, 1);
        assert_eq!(corner, [0, 0, 255, 255]);
    }

    #[test]
    fn transform_concat_and_point() {
        let t = Transform2D::translate(10.0, 5.0).concat(Transform2D::scale(2.0, 3.0));
        assert_eq!(
            t.transform_point(Point::new(3.0, 4.0)),
            Point::new(16.0, 17.0)
        );
    }
}

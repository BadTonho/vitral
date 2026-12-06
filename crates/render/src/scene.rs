//! The list of things to draw.

#[cfg(feature = "svg")]
use crate::svg::Svg;
use crate::{canvas::CanvasDrawing, surface::GpuSurface};
use vitral_core::{Bitmap, Border, Color, Corners, ImageFilter, Point, Rect, Shadow};
use vitral_text::TextLayout;

/// How a box is filled and outlined.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoxPaint {
    pub background: Color,
    pub corners: Corners,
    pub border: Border,
}

/// One drawing operation, in logical pixels.
#[derive(Clone, Debug)]
pub enum Primitive {
    /// A filled box with optional rounded corners and border.
    Box { rect: Rect, paint: BoxPaint },
    /// A soft shadow for a box with the given corners.
    Shadow {
        rect: Rect,
        corners: Corners,
        shadow: Shadow,
        /// Whether it is left out under the box itself, as a translucent box needs.
        hollow: bool,
    },
    /// What was drawn so far behind a box, blurred, with `tint` over it: a translucent
    /// surface. `blur` is the radius in logical pixels.
    Backdrop {
        rect: Rect,
        corners: Corners,
        blur: f32,
        tint: Color,
    },
    /// A line through three points, with round ends and joint, such as a check mark or an
    /// arrow head. A straight line repeats a point.
    Stroke {
        points: [Point; 3],
        width: f32,
        color: Color,
    },
    /// Part of an image stretched over `rect`, with rounded corners. `source` is the part
    /// shown, in fractions of the image: all of it is `0, 0, 1, 1`.
    Image {
        rect: Rect,
        corners: Corners,
        bitmap: Bitmap,
        source: Rect,
        filter: ImageFilter,
        tint: Color,
    },
    /// An SVG document stretched over `rect`, rasterized at display scale.
    #[cfg(feature = "svg")]
    Svg {
        rect: Rect,
        corners: Corners,
        svg: Svg,
        source: Rect,
        tint: Color,
    },
    /// A 2D vector drawing rasterized at display scale over `rect`.
    Canvas {
        rect: Rect,
        corners: Corners,
        drawing: CanvasDrawing,
    },
    /// An application-owned `wgpu` surface composited over `rect`.
    Surface {
        rect: Rect,
        corners: Corners,
        surface: GpuSurface,
    },
    /// Shaped text with its top-left corner at `origin`.
    Text {
        layout: TextLayout,
        origin: Point,
        color: Color,
    },
}

impl Primitive {
    /// The rectangle the primitive draws in, in logical pixels, before clipping. A shadow
    /// counts the box it belongs to, not its soft edge.
    pub fn bounds(&self) -> Option<Rect> {
        match self {
            Primitive::Box { rect, .. }
            | Primitive::Shadow { rect, .. }
            | Primitive::Backdrop { rect, .. }
            | Primitive::Image { rect, .. }
            | Primitive::Canvas { rect, .. }
            | Primitive::Surface { rect, .. } => Some(*rect),
            #[cfg(feature = "svg")]
            Primitive::Svg { rect, .. } => Some(*rect),
            Primitive::Stroke { points, width, .. } => {
                let (mut left, mut top) = (f32::INFINITY, f32::INFINITY);
                let (mut right, mut bottom) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
                for point in points {
                    left = left.min(point.x);
                    top = top.min(point.y);
                    right = right.max(point.x);
                    bottom = bottom.max(point.y);
                }
                let half = width / 2.0;
                Some(Rect::new(
                    left - half,
                    top - half,
                    right - left + *width,
                    bottom - top + *width,
                ))
            }
            Primitive::Text { layout, origin, .. } => {
                let size = layout.size();
                Some(Rect::new(origin.x, origin.y, size.width, size.height))
            }
        }
    }

    fn translate(&mut self, by: Point) {
        match self {
            Primitive::Box { rect, .. }
            | Primitive::Shadow { rect, .. }
            | Primitive::Backdrop { rect, .. }
            | Primitive::Image { rect, .. }
            | Primitive::Canvas { rect, .. }
            | Primitive::Surface { rect, .. } => *rect = rect.translated(by),
            #[cfg(feature = "svg")]
            Primitive::Svg { rect, .. } => *rect = rect.translated(by),
            Primitive::Stroke { points, .. } => *points = points.map(|point| point + by),
            Primitive::Text { origin, .. } => *origin = *origin + by,
        }
    }
}

/// A primitive and the rectangle it is clipped to, if any.
#[derive(Clone, Debug)]
pub struct SceneItem {
    pub primitive: Primitive,
    pub clip: Option<Rect>,
    /// How solid it is drawn, from 0 to 1, over its own colors.
    pub opacity: f32,
}

/// Where content drawn outside the scene, such as a native child window, should appear: the
/// area an element reserved for it and the part of it left visible by clipping, both in
/// window coordinates. Renderers draw nothing for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeArea {
    /// Identifies the element that reserved the area.
    pub id: u64,
    pub rect: Rect,
    /// The part of `rect` inside every active clip; empty when none of it shows.
    pub visible: Rect,
    /// How many items the scene held when the area was marked: items after it are drawn
    /// over it.
    pub order: usize,
}

/// Primitives in painting order: later items are drawn over earlier ones.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    items: Vec<SceneItem>,
    native: Vec<NativeArea>,
    clips: Vec<Rect>,
    /// The combined opacity and offset of each level pushed.
    opacities: Vec<f32>,
    offsets: Vec<Point>,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    /// Draws what is added next at `opacity` of its own, multiplied by any already active.
    /// Each item fades on its own, so overlapping ones show through each other.
    pub fn push_opacity(&mut self, opacity: f32) {
        let opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.opacities.push(self.opacity() * opacity);
    }

    /// Ends the opacity started by the matching [`Scene::push_opacity`].
    pub fn pop_opacity(&mut self) {
        self.opacities.pop();
    }

    /// Moves what is added next, and the clips pushed next, by `offset`, added to any
    /// already active.
    pub fn push_offset(&mut self, offset: Point) {
        self.offsets.push(self.offset() + offset);
    }

    /// Ends the offset started by the matching [`Scene::push_offset`].
    pub fn pop_offset(&mut self) {
        self.offsets.pop();
    }

    fn opacity(&self) -> f32 {
        self.opacities.last().copied().unwrap_or(1.0)
    }

    fn offset(&self) -> Point {
        self.offsets.last().copied().unwrap_or_default()
    }

    /// Clips what is added next to `rect`, intersected with any clip already active.
    pub fn push_clip(&mut self, rect: Rect) {
        let rect = rect.translated(self.offset());
        let clip = match self.clips.last() {
            // Rectangles that do not overlap leave an empty clip, so nothing is drawn.
            Some(current) => {
                current
                    .intersect(rect)
                    .unwrap_or(Rect::new(rect.origin.x, rect.origin.y, 0.0, 0.0))
            }
            None => rect,
        };
        self.clips.push(clip);
    }

    /// Ends the clip started by the matching [`Scene::push_clip`].
    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn push(&mut self, mut primitive: Primitive) {
        let opacity = self.opacity();
        if opacity <= 0.0 {
            return;
        }
        let offset = self.offset();
        if offset != Point::default() {
            primitive.translate(offset);
        }
        self.items.push(SceneItem {
            primitive,
            clip: self.clips.last().copied(),
            opacity,
        });
    }

    /// Records an area of `rect` where content drawn outside the scene appears, such as a
    /// native child window. Fully transparent levels skip it, like any other item.
    pub fn mark_native_area(&mut self, id: u64, rect: Rect) {
        if self.opacity() <= 0.0 {
            return;
        }
        let rect = rect.translated(self.offset());
        let visible = match self.clips.last() {
            Some(clip) => {
                clip.intersect(rect)
                    .unwrap_or(Rect::new(rect.origin.x, rect.origin.y, 0.0, 0.0))
            }
            None => rect,
        };
        self.native.push(NativeArea {
            id,
            rect,
            visible,
            order: self.items.len(),
        });
    }

    /// The areas recorded with [`Scene::mark_native_area`], in painting order.
    pub fn native_areas(&self) -> &[NativeArea] {
        &self.native
    }

    /// Adds a box. Fully transparent boxes without a border are skipped.
    pub fn draw_box(&mut self, rect: Rect, paint: BoxPaint) {
        if paint.background.a > 0.0 || paint.border.is_visible() {
            self.push(Primitive::Box { rect, paint });
        }
    }

    /// Adds the shadow of a box. Invisible shadows are skipped.
    pub fn draw_shadow(&mut self, rect: Rect, corners: Corners, shadow: Shadow) {
        self.add_shadow(rect, corners, shadow, false);
    }

    /// Adds the shadow of a translucent box, which shows only around the box.
    pub fn draw_hollow_shadow(&mut self, rect: Rect, corners: Corners, shadow: Shadow) {
        self.add_shadow(rect, corners, shadow, true);
    }

    fn add_shadow(&mut self, rect: Rect, corners: Corners, shadow: Shadow, hollow: bool) {
        if shadow.is_visible() {
            self.push(Primitive::Shadow {
                rect,
                corners,
                shadow,
                hollow,
            });
        }
    }

    /// Adds a translucent surface: what is behind `rect` blurred by `blur` logical pixels,
    /// with `tint` over it. An opaque tint hides what is behind, so it is drawn as a plain
    /// box.
    pub fn draw_backdrop(&mut self, rect: Rect, corners: Corners, blur: f32, tint: Color) {
        if rect.size.is_empty() {
            return;
        }
        if tint.a >= 1.0 {
            self.draw_box(
                rect,
                BoxPaint {
                    background: tint,
                    corners,
                    ..BoxPaint::default()
                },
            );
            return;
        }
        self.push(Primitive::Backdrop {
            rect,
            corners,
            blur: if blur.is_finite() { blur.max(0.0) } else { 0.0 },
            tint,
        });
    }

    /// Adds the part `source` of an image, in fractions of it, stretched over `rect`.
    /// Empty areas are skipped.
    pub fn draw_image(&mut self, rect: Rect, corners: Corners, bitmap: Bitmap, source: Rect) {
        self.draw_image_with(
            rect,
            corners,
            bitmap,
            source,
            ImageFilter::Linear,
            Color::WHITE,
        );
    }

    /// Like [`Scene::draw_image`], with a sampling filter and a color tint.
    pub fn draw_image_with(
        &mut self,
        rect: Rect,
        corners: Corners,
        bitmap: Bitmap,
        source: Rect,
        filter: ImageFilter,
        tint: Color,
    ) {
        if !rect.size.is_empty() && !source.size.is_empty() && tint.a > 0.0 {
            self.push(Primitive::Image {
                rect,
                corners,
                bitmap,
                source,
                filter,
                tint,
            });
        }
    }

    /// Adds the part `source` of an SVG document, in fractions of it, over `rect`.
    #[cfg(feature = "svg")]
    pub fn draw_svg(&mut self, rect: Rect, corners: Corners, svg: Svg, source: Rect, tint: Color) {
        if !rect.size.is_empty() && !source.size.is_empty() && tint.a > 0.0 {
            self.push(Primitive::Svg {
                rect,
                corners,
                svg,
                source,
                tint,
            });
        }
    }

    /// Adds a 2D vector [`CanvasDrawing`] over `rect`.
    pub fn draw_canvas(&mut self, rect: Rect, corners: Corners, drawing: CanvasDrawing) {
        if !rect.size.is_empty() && !drawing.is_empty() {
            self.push(Primitive::Canvas {
                rect,
                corners,
                drawing,
            });
        }
    }

    /// Adds an application-owned [`GpuSurface`] composited over `rect`.
    pub fn draw_surface(&mut self, rect: Rect, corners: Corners, surface: GpuSurface) {
        if !rect.size.is_empty() {
            self.push(Primitive::Surface {
                rect,
                corners,
                surface,
            });
        }
    }

    /// Adds a line through three points. Invisible ones are skipped.
    pub fn draw_stroke(&mut self, points: [Point; 3], width: f32, color: Color) {
        if width > 0.0 && color.a > 0.0 {
            self.push(Primitive::Stroke {
                points,
                width,
                color,
            });
        }
    }

    /// Adds text with its top-left corner at `origin`.
    pub fn draw_text(&mut self, layout: TextLayout, origin: Point, color: Color) {
        if color.a > 0.0 {
            self.push(Primitive::Text {
                layout,
                origin,
                color,
            });
        }
    }

    pub fn items(&self) -> &[SceneItem] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.clips.clear();
        self.opacities.clear();
        self.offsets.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_nest_and_invisible_items_are_skipped() {
        let mut scene = Scene::new();
        let red = BoxPaint {
            background: Color::rgba(1.0, 0.0, 0.0, 1.0),
            ..BoxPaint::default()
        };
        scene.draw_box(Rect::new(0.0, 0.0, 10.0, 10.0), red);
        scene.push_clip(Rect::new(0.0, 0.0, 50.0, 50.0));
        scene.push_clip(Rect::new(25.0, 25.0, 50.0, 50.0));
        scene.draw_box(Rect::new(0.0, 0.0, 100.0, 100.0), red);
        scene.pop_clip();
        scene.draw_box(Rect::new(0.0, 0.0, 100.0, 100.0), red);
        scene.pop_clip();
        scene.draw_box(Rect::new(0.0, 0.0, 1.0, 1.0), BoxPaint::default());
        scene.draw_shadow(Rect::default(), Corners::default(), Shadow::default());

        let clips: Vec<_> = scene.items().iter().map(|item| item.clip).collect();
        assert_eq!(
            clips,
            [
                None,
                Some(Rect::new(25.0, 25.0, 25.0, 25.0)),
                Some(Rect::new(0.0, 0.0, 50.0, 50.0)),
            ]
        );
        scene.clear();
        assert!(scene.is_empty());
    }

    #[test]
    fn opacity_and_offsets_nest() {
        let mut scene = Scene::new();
        let red = BoxPaint {
            background: Color::rgba(1.0, 0.0, 0.0, 1.0),
            ..BoxPaint::default()
        };
        let rect = Rect::new(0.0, 0.0, 10.0, 10.0);
        scene.push_opacity(0.5);
        scene.push_offset(Point::new(5.0, 0.0));
        scene.push_opacity(0.5);
        scene.push_offset(Point::new(0.0, 3.0));
        scene.push_clip(rect);
        scene.draw_box(rect, red);
        scene.pop_clip();
        scene.pop_offset();
        scene.pop_opacity();
        scene.draw_box(rect, red);
        scene.pop_offset();
        scene.push_opacity(0.0);
        scene.draw_box(rect, red);
        scene.pop_opacity();
        scene.pop_opacity();
        scene.draw_box(rect, red);

        let items = scene.items();
        // The invisible one is left out.
        assert_eq!(items.len(), 3);
        let moved = |item: &SceneItem| match item.primitive {
            Primitive::Box { rect, .. } => (rect.origin, item.opacity),
            _ => panic!("a box"),
        };
        assert_eq!(moved(&items[0]), (Point::new(5.0, 3.0), 0.25));
        assert_eq!(items[0].clip, Some(Rect::new(5.0, 3.0, 10.0, 10.0)));
        assert_eq!(moved(&items[1]), (Point::new(5.0, 0.0), 0.5));
        assert_eq!(moved(&items[2]), (Point::new(0.0, 0.0), 1.0));
    }

    #[test]
    fn disjoint_clips_leave_nothing_visible() {
        let mut scene = Scene::new();
        scene.push_clip(Rect::new(0.0, 0.0, 10.0, 10.0));
        scene.push_clip(Rect::new(50.0, 50.0, 10.0, 10.0));
        scene.draw_box(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            BoxPaint {
                background: Color::WHITE,
                ..BoxPaint::default()
            },
        );
        assert!(scene.items()[0].clip.unwrap().size.is_empty());
    }
}

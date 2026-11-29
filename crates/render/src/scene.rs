//! The list of things to draw.

use vitral_core::{Bitmap, Border, Color, Corners, Point, Rect, Shadow};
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
    },
    /// Shaped text with its top-left corner at `origin`.
    Text {
        layout: TextLayout,
        origin: Point,
        color: Color,
    },
}

/// A primitive and the rectangle it is clipped to, if any.
#[derive(Clone, Debug)]
pub struct SceneItem {
    pub primitive: Primitive,
    pub clip: Option<Rect>,
}

/// Primitives in painting order: later items are drawn over earlier ones.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    items: Vec<SceneItem>,
    clips: Vec<Rect>,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    /// Clips what is added next to `rect`, intersected with any clip already active.
    pub fn push_clip(&mut self, rect: Rect) {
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

    fn push(&mut self, primitive: Primitive) {
        self.items.push(SceneItem {
            primitive,
            clip: self.clips.last().copied(),
        });
    }

    /// Adds a box. Fully transparent boxes without a border are skipped.
    pub fn draw_box(&mut self, rect: Rect, paint: BoxPaint) {
        if paint.background.a > 0.0 || paint.border.is_visible() {
            self.push(Primitive::Box { rect, paint });
        }
    }

    /// Adds the shadow of a box. Invisible shadows are skipped.
    pub fn draw_shadow(&mut self, rect: Rect, corners: Corners, shadow: Shadow) {
        if shadow.is_visible() {
            self.push(Primitive::Shadow {
                rect,
                corners,
                shadow,
            });
        }
    }

    /// Adds the part `source` of an image, in fractions of it, stretched over `rect`.
    /// Empty areas are skipped.
    pub fn draw_image(&mut self, rect: Rect, corners: Corners, bitmap: Bitmap, source: Rect) {
        if !rect.size.is_empty() && !source.size.is_empty() {
            self.push(Primitive::Image {
                rect,
                corners,
                bitmap,
                source,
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

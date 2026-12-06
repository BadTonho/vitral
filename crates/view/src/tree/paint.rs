//! Painting the tree into a scene, including scrollbars.

use super::{
    ElementId, editor,
    node::{Drag, Inner, NodeKind},
};
use crate::builder::Fit;
use vitral_core::{Border, Color, Corners, Point, Rect, Size};
use vitral_render::{BoxPaint, Scene};
use vitral_theme::Material;

/// Space between a scrollbar thumb and the edges of its container.
const SCROLLBAR_MARGIN: f32 = 2.0;
/// The shortest a thumb gets, so it can always be grabbed.
const MIN_THUMB: f32 = 24.0;

/// Where an image of `natural` size is drawn in `content`, and which part of it shows, in
/// fractions of the image.
fn fit_image(content: Rect, natural: Size, fit: Fit) -> (Rect, Rect) {
    let all = Rect::new(0.0, 0.0, 1.0, 1.0);
    if natural.is_empty() || content.size.is_empty() {
        return (Rect::new(content.origin.x, content.origin.y, 0.0, 0.0), all);
    }
    let across = content.size.width / natural.width;
    let down = content.size.height / natural.height;
    let scale = match fit {
        Fit::Fill => return (content, all),
        Fit::Contain => across.min(down),
        Fit::Cover => across.max(down),
        Fit::None => 1.0,
    };
    let size = Size::new(natural.width * scale, natural.height * scale);
    // Along each axis: what sticks out is cut off both sides alike, and what falls short
    // is centered.
    let axis = |origin: f32, room: f32, length: f32| {
        if length > room {
            let shown = room / length;
            (origin, room, (1.0 - shown) / 2.0, shown)
        } else {
            (origin + (room - length) / 2.0, length, 0.0, 1.0)
        }
    };
    let (x, width, u, shown_u) = axis(content.origin.x, content.size.width, size.width);
    let (y, height, v, shown_v) = axis(content.origin.y, content.size.height, size.height);
    (
        Rect::new(x, y, width, height),
        Rect::new(u, v, shown_u, shown_v),
    )
}

/// A scrollbar of a scroll container, in window coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scrollbar {
    /// The strip the thumb moves along, which also takes clicks.
    pub track: Rect,
    pub thumb: Rect,
    pub vertical: bool,
}

impl Scrollbar {
    /// The length the thumb can travel.
    pub fn travel(&self) -> f32 {
        if self.vertical {
            (self.track.size.height - self.thumb.size.height).max(0.0)
        } else {
            (self.track.size.width - self.thumb.size.width).max(0.0)
        }
    }
}

impl Inner {
    /// The scrollbars a scroll container shows: one for each axis whose content overflows.
    pub(crate) fn scrollbars(&self, id: ElementId) -> Vec<Scrollbar> {
        let (Some(node), Some(rect)) = (self.nodes.get(id), self.layout.rect(id)) else {
            return Vec::new();
        };
        let Some(scroll) = &node.scroll else {
            return Vec::new();
        };
        let range = self.layout.scroll_range(id);
        let offset = self.layout.scroll_offset(id);
        let width = self.theme.shape.scrollbar_width;
        let band = width + 2.0 * SCROLLBAR_MARGIN;
        let vertical = scroll.axes.vertical() && range.height > 0.0;
        let horizontal = scroll.axes.horizontal() && range.width > 0.0;
        let mut bars = Vec::new();
        if vertical {
            let track = Rect::new(
                rect.right() - band,
                rect.origin.y,
                band,
                rect.size.height - if horizontal { band } else { 0.0 },
            );
            let length = track.size.height - 2.0 * SCROLLBAR_MARGIN;
            let content = rect.size.height + range.height;
            let thumb_length = (length * rect.size.height / content)
                .max(MIN_THUMB)
                .min(length);
            let travel = (length - thumb_length).max(0.0);
            let start = track.origin.y + SCROLLBAR_MARGIN + travel * (offset.y / range.height);
            bars.push(Scrollbar {
                track,
                thumb: Rect::new(
                    track.origin.x + SCROLLBAR_MARGIN,
                    start,
                    width,
                    thumb_length,
                ),
                vertical: true,
            });
        }
        if horizontal {
            let track = Rect::new(
                rect.origin.x,
                rect.bottom() - band,
                rect.size.width - if vertical { band } else { 0.0 },
                band,
            );
            let length = track.size.width - 2.0 * SCROLLBAR_MARGIN;
            let content = rect.size.width + range.width;
            let thumb_length = (length * rect.size.width / content)
                .max(MIN_THUMB)
                .min(length);
            let travel = (length - thumb_length).max(0.0);
            let start = track.origin.x + SCROLLBAR_MARGIN + travel * (offset.x / range.width);
            bars.push(Scrollbar {
                track,
                thumb: Rect::new(
                    start,
                    track.origin.y + SCROLLBAR_MARGIN,
                    thumb_length,
                    width,
                ),
                vertical: false,
            });
        }
        bars
    }

    /// The text color an element receives from those around it.
    pub(crate) fn inherited_color(&self, id: ElementId) -> Option<Color> {
        self.ancestors(id)
            .into_iter()
            .skip(1)
            .find_map(|ancestor| self.nodes.get(ancestor).and_then(|node| node.color))
    }

    /// Draws an element and what is inside it. `inherited` is the text color of the
    /// nearest element around it that sets one.
    pub(crate) fn paint(&self, id: ElementId, inherited: Option<Color>, scene: &mut Scene) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        let Some(rect) = self.layout.rect(id) else {
            return;
        };
        if node.hidden || node.opacity <= 0.0 {
            return;
        }
        let faded = node.opacity < 1.0;
        let moved = node.offset != Point::default();
        if faded {
            scene.push_opacity(node.opacity);
        }
        if moved {
            scene.push_offset(node.offset);
        }
        // What the box is filled with: a material stands for the background.
        let mut paint = node.paint;
        let translucent = match node.material {
            Some(Material::Opaque(color)) => {
                paint.background = color;
                None
            }
            Some(Material::Translucent { tint, blur }) => {
                paint.background = Color::TRANSPARENT;
                Some((tint, blur))
            }
            None => None,
        };
        if let Some(shadow) = node.shadow {
            match translucent {
                Some(_) => scene.draw_hollow_shadow(rect, paint.corners, shadow),
                None => scene.draw_shadow(rect, paint.corners, shadow),
            }
        }
        if let Some((tint, blur)) = translucent {
            scene.draw_backdrop(rect, paint.corners, blur, tint);
        }
        // Media elements cover their background; their border is drawn over them.
        let is_media = matches!(
            node.kind,
            NodeKind::Image(_) | NodeKind::Canvas(_) | NodeKind::Surface(_)
        ) || {
            #[cfg(feature = "svg")]
            {
                matches!(node.kind, NodeKind::Svg(_))
            }
            #[cfg(not(feature = "svg"))]
            {
                false
            }
        };
        let over_image = is_media && node.paint.border.is_visible();
        if over_image {
            scene.draw_box(
                rect,
                BoxPaint {
                    border: Border::default(),
                    ..paint
                },
            );
        } else {
            scene.draw_box(rect, paint);
        }
        let color = node.color.or(inherited);
        let text_color = color.unwrap_or(self.theme.colors.text);
        match &node.kind {
            NodeKind::Text { content } => {
                let content_rect = rect.inset(node.layout.padding);
                // A little slack so rounding never wraps text that was measured on one line.
                let layout = self.text.borrow_mut().layout(
                    content,
                    &node.text_style,
                    Some(content_rect.size.width + 0.5),
                );
                scene.draw_text(layout, content_rect.origin, text_color);
            }
            NodeKind::Editor(_) => editor::paint(self, id, text_color, scene),
            NodeKind::Image(image) => {
                if let Some(bitmap) = &image.bitmap {
                    let content = rect.inset(node.layout.padding);
                    let (area, source) = fit_image(content, image.natural_size(), image.fit);
                    scene.draw_image_with(
                        area,
                        node.paint.corners,
                        bitmap.clone(),
                        source,
                        image.filter,
                        image.tint,
                    );
                }
            }
            #[cfg(feature = "svg")]
            NodeKind::Svg(svg_state) => {
                if let Some(svg) = &svg_state.svg {
                    let content = rect.inset(node.layout.padding);
                    let (area, source) =
                        fit_image(content, svg_state.natural_size(), svg_state.fit);
                    scene.draw_svg(
                        area,
                        node.paint.corners,
                        svg.clone(),
                        source,
                        svg_state.tint,
                    );
                }
            }
            NodeKind::Canvas(canvas) => {
                let content = rect.inset(node.layout.padding);
                scene.draw_canvas(content, node.paint.corners, canvas.drawing.clone());
            }
            NodeKind::Surface(surface) => {
                let content = rect.inset(node.layout.padding);
                scene.draw_surface(content, node.paint.corners, surface.surface.clone());
            }
            NodeKind::NativeHost(handle) => {
                scene.mark_native_area(handle.id, rect.inset(node.layout.padding));
            }
            NodeKind::Stroke { points, width } => {
                let points = points.map(|point| {
                    Point::new(
                        rect.origin.x + point.x * rect.size.width,
                        rect.origin.y + point.y * rect.size.height,
                    )
                });
                scene.draw_stroke(points, *width, text_color);
            }
            NodeKind::Container => {}
        }
        if over_image {
            scene.draw_box(
                rect,
                BoxPaint {
                    background: Color::TRANSPARENT,
                    ..paint
                },
            );
        }
        if node.clip {
            scene.push_clip(rect);
        }
        for &child in &node.children {
            self.paint(child, color, scene);
        }
        if node.clip {
            scene.pop_clip();
        }
        if node.scroll.is_some() {
            let dragged = match self.drag {
                Some(Drag::Thumb {
                    scroll, vertical, ..
                }) if scroll == id => Some(vertical),
                _ => None,
            };
            let color = self.theme.colors.scrollbar;
            for bar in self.scrollbars(id) {
                let color = if dragged == Some(bar.vertical) {
                    color.with_alpha((color.a * 1.6).min(1.0))
                } else {
                    color
                };
                scene.draw_box(
                    bar.thumb,
                    BoxPaint {
                        background: color,
                        corners: Corners::all(self.theme.shape.scrollbar_width / 2.0),
                        ..BoxPaint::default()
                    },
                );
            }
        }
        if let Some(outline) = node.outline.filter(|outline| outline.is_visible()) {
            let extent = outline.extent();
            let corners = node
                .paint
                .corners
                .clamped(rect.size.width, rect.size.height);
            // Rounded corners grow with the line; square ones stay square.
            let grow = |radius: f32| if radius > 0.0 { radius + extent } else { 0.0 };
            scene.draw_box(
                rect.expanded(extent),
                BoxPaint {
                    corners: Corners {
                        top_left: grow(corners.top_left),
                        top_right: grow(corners.top_right),
                        bottom_right: grow(corners.bottom_right),
                        bottom_left: grow(corners.bottom_left),
                    },
                    border: Border::new(outline.width, outline.color),
                    ..BoxPaint::default()
                },
            );
        }
        if moved {
            scene.pop_offset();
        }
        if faded {
            scene.pop_opacity();
        }
    }
}

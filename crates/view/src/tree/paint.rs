//! Painting the tree into a scene, including scrollbars.

use super::{
    ElementId, editor,
    node::{Drag, Inner, NodeKind},
};
use vitral_core::{Corners, Rect};
use vitral_render::{BoxPaint, Scene};

/// Space between a scrollbar thumb and the edges of its container.
const SCROLLBAR_MARGIN: f32 = 2.0;
/// The shortest a thumb gets, so it can always be grabbed.
const MIN_THUMB: f32 = 24.0;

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

    pub(crate) fn paint(&self, id: ElementId, scene: &mut Scene) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        let Some(rect) = self.layout.rect(id) else {
            return;
        };
        if node.hidden {
            return;
        }
        if let Some(shadow) = node.shadow {
            scene.draw_shadow(rect, node.paint.corners, shadow);
        }
        scene.draw_box(rect, node.paint);
        match &node.kind {
            NodeKind::Text {
                content,
                style,
                color,
            } => {
                let content_rect = rect.inset(node.layout.padding);
                // A little slack so rounding never wraps text that was measured on one line.
                let layout = self.text.borrow_mut().layout(
                    content,
                    style,
                    Some(content_rect.size.width + 0.5),
                );
                let color = color.unwrap_or(self.theme.colors.text);
                scene.draw_text(layout, content_rect.origin, color);
            }
            NodeKind::Editor(_) => editor::paint(self, id, scene),
            NodeKind::Container => {}
        }
        if node.clip {
            scene.push_clip(rect);
        }
        for &child in &node.children {
            self.paint(child, scene);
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
    }
}

//! In-window developer inspector, enabled by the application.

use vitral_core::{Border, Color, Point, Rect, Size};
use vitral_render::{BoxPaint, Scene};
use vitral_text::{FontFamily, TextStyle, TextSystem};
use vitral_view::{ElementId, InspectionNode, NamedKey, ViewTree};

const LINE: f32 = 19.0;
const DETAIL: f32 = 67.0;
const PADDING: f32 = 8.0;

#[derive(Default)]
pub(crate) struct Inspector {
    pub active: bool,
    selected: Option<ElementId>,
    first: usize,
}

impl Inspector {
    fn panel(size: Size) -> Rect {
        let width = (size.width * 0.5).min(330.0);
        Rect::new(size.width - width, 0.0, width, size.height)
    }

    fn rows(size: Size) -> usize {
        ((size.height - DETAIL - PADDING) / LINE).max(0.0) as usize
    }

    fn select(&mut self, nodes: &[InspectionNode], index: usize, size: Size) {
        self.selected = nodes.get(index).map(|node| node.id);
        let rows = Self::rows(size);
        if rows != 0 {
            self.first = self.first.clamp(index.saturating_sub(rows - 1), index);
        }
    }

    pub fn click(&mut self, tree: &ViewTree, cursor: Point, size: Size) {
        let nodes = tree.inspection();
        let panel = Self::panel(size);
        if panel.contains(cursor) {
            if cursor.y >= DETAIL {
                let row = ((cursor.y - DETAIL) / LINE) as usize;
                self.select(&nodes, self.first + row, size);
            }
        } else if let Some(id) = tree.hit_test(cursor)
            && let Some(index) = nodes.iter().position(|node| node.id == id)
        {
            self.select(&nodes, index, size);
        }
    }

    pub fn key(&mut self, key: NamedKey, tree: &ViewTree, size: Size) -> bool {
        if key == NamedKey::Escape {
            self.active = false;
            return true;
        }
        let nodes = tree.inspection();
        let index = nodes
            .iter()
            .position(|node| Some(node.id) == self.selected)
            .unwrap_or_default();
        let next = match key {
            NamedKey::ArrowUp => index.saturating_sub(1),
            NamedKey::ArrowDown => (index + 1).min(nodes.len().saturating_sub(1)),
            NamedKey::ArrowLeft => nodes
                .get(index)
                .and_then(|node| node.parent)
                .and_then(|parent| nodes.iter().position(|node| node.id == parent))
                .unwrap_or(index),
            NamedKey::ArrowRight => nodes
                .get(index + 1)
                .filter(|node| node.parent == self.selected)
                .map_or(index, |_| index + 1),
            NamedKey::Home => 0,
            NamedKey::End => nodes.len().saturating_sub(1),
            _ => return false,
        };
        self.select(&nodes, next, size);
        true
    }

    pub fn scroll(&mut self, tree: &ViewTree, size: Size, delta: f32) {
        let max = tree.inspection().len().saturating_sub(Self::rows(size));
        let rows = (delta / LINE).round() as isize;
        self.first = self.first.saturating_add_signed(rows).min(max);
    }

    pub fn paint(&mut self, scene: &mut Scene, tree: &ViewTree, text: &mut TextSystem, size: Size) {
        let nodes = tree.inspection();
        let rows = Self::rows(size);
        self.first = self.first.min(nodes.len().saturating_sub(rows));
        let panel = Self::panel(size);
        let ink = Color::WHITE;
        let accent = Color::rgba(0.30, 0.74, 1.0, 1.0);
        let style = TextStyle {
            size: 12.0,
            family: FontFamily::Monospace,
            ..Default::default()
        };
        let selected = nodes.iter().find(|node| Some(node.id) == self.selected);
        if let Some(node) = selected {
            scene.draw_box(
                node.bounds,
                BoxPaint {
                    border: Border::new(2.0, accent),
                    ..Default::default()
                },
            );
        }
        scene.draw_box(
            panel,
            BoxPaint {
                background: Color::rgba(0.09, 0.12, 0.16, 1.0),
                ..Default::default()
            },
        );
        scene.push_clip(panel);
        if let Some(node) = selected {
            let origin = node.bounds.origin;
            let size = node.bounds.size;
            let lines = [
                format!("#{} {:?} {:?}", node.id.as_u64(), node.display, node.role),
                format!(
                    "x:{:.1} y:{:.1} w:{:.1} h:{:.1}",
                    origin.x, origin.y, size.width, size.height
                ),
                format!("focused:{} disabled:{}", node.focused, node.disabled),
            ];
            for (line, value) in lines.iter().enumerate() {
                scene.draw_text(
                    text.layout(value, &style, None),
                    Point::new(panel.origin.x + PADDING, PADDING + line as f32 * LINE),
                    accent,
                );
            }
        }
        for (index, node) in nodes.iter().skip(self.first).take(rows).enumerate() {
            let y = DETAIL + index as f32 * LINE;
            let current = Some(node.id) == self.selected;
            if current {
                scene.draw_box(
                    Rect::new(panel.origin.x, y, panel.size.width, LINE),
                    BoxPaint {
                        background: Color::rgba(0.15, 0.27, 0.37, 1.0),
                        ..Default::default()
                    },
                );
            }
            let name = format!("#{} {:?}", node.id.as_u64(), node.role);
            scene.draw_text(
                text.layout(&name, &style, None),
                Point::new(
                    panel.origin.x + PADDING + node.depth.min(14) as f32 * 9.0,
                    y,
                ),
                ink,
            );
        }
        scene.pop_clip();
    }
}

//! The state kept for each open window.

use crate::{
    input::{cursor_icon, is_opaque, logical_size, valid_scale},
    inspector::Inspector,
    window_renderer::WindowRenderer,
};
use std::{sync::Arc, time::Instant};
use vitral_core::{Color, Point, Rect, Size};
use vitral_view::{CursorIcon, Modifiers, ViewTree, WindowKey, WindowOptions};
use winit::{
    dpi::{LogicalPosition, LogicalSize},
    window::{ImePurpose, ResizeDirection, Window, WindowAttributes},
};

/// The edge or corner of a window of `size` that the pointer at `point` resizes, within
/// `border` of the edges. Corners take twice as much room along each edge, to be easier to
/// grab.
pub(crate) fn resize_direction(size: Size, point: Point, border: f32) -> Option<ResizeDirection> {
    if border <= 0.0 || point.x < 0.0 || point.y < 0.0 {
        return None;
    }
    if point.x >= size.width || point.y >= size.height {
        return None;
    }
    let corner = border * 2.0;
    let (left, right) = (point.x < border, point.x >= size.width - border);
    let (top, bottom) = (point.y < border, point.y >= size.height - border);
    let (near_left, near_right) = (point.x < corner, point.x >= size.width - corner);
    let (near_top, near_bottom) = (point.y < corner, point.y >= size.height - corner);
    use ResizeDirection::*;
    let direction = if (top && near_left) || (left && near_top) {
        NorthWest
    } else if (top && near_right) || (right && near_top) {
        NorthEast
    } else if (bottom && near_left) || (left && near_bottom) {
        SouthWest
    } else if (bottom && near_right) || (right && near_bottom) {
        SouthEast
    } else if top {
        North
    } else if bottom {
        South
    } else if left {
        West
    } else if right {
        East
    } else {
        return None;
    };
    Some(direction)
}

/// What winit needs to open a window as asked.
pub(crate) fn attributes(options: &WindowOptions) -> WindowAttributes {
    let transparent = options.background.is_some_and(|color| !is_opaque(color));
    let mut attributes = Window::default_attributes()
        .with_title(&options.title)
        .with_inner_size(LogicalSize::new(options.size.width, options.size.height))
        .with_resizable(options.resizable)
        .with_decorations(options.decorations)
        .with_transparent(transparent);
    if let Some(min) = options.min_size {
        attributes = attributes.with_min_inner_size(LogicalSize::new(min.width, min.height));
    }
    if let Some(bitmap) = &options.icon
        && let Ok(icon) = winit::window::Icon::from_rgba(
            bitmap.pixels().to_vec(),
            bitmap.width(),
            bitmap.height(),
        )
    {
        attributes = attributes.with_window_icon(Some(icon));
    }
    #[cfg(target_os = "linux")]
    if let Some(app_id) = &options.app_id {
        use winit::platform::wayland::WindowAttributesExtWayland;
        attributes = attributes.with_name(app_id, &options.title);
    }
    attributes
}

/// A window, its renderer and its tree, plus what was last told to the system about it.
pub(crate) struct OpenWindow {
    /// Its name among the application's windows.
    pub key: WindowKey,
    pub window: Arc<Window>,
    /// The connection to the system's accessibility interfaces.
    pub adapter: accesskit_winit::Adapter,
    pub accessibility: vitral_a11y::AccessibilityTree,
    pub renderer: WindowRenderer,
    pub inspector: Inspector,
    pub tree: ViewTree,
    pub background: Option<Color>,
    pub cursor: Point,
    pub modifiers: Modifiers,
    pub ime_allowed: bool,
    /// Whether the input method was told it is typing a password.
    pub ime_password: bool,
    pub ime_area: Option<Rect>,
    pub cursor_icon: CursorIcon,
    /// The band along the edges that resizes the window; zero when the system's borders do.
    pub resize_border: f32,
    /// The edge or corner under the pointer, which a press resizes from.
    pub resize_edge: Option<ResizeDirection>,
    /// The resize arrow shown instead of the tree's pointer.
    pub shown_resize: Option<ResizeDirection>,
    /// OS files currently hovered over this window.
    pub hovered_files: Vec<std::path::PathBuf>,
    /// When the tree asked to be drawn again, such as for the caret blink.
    pub wake_at: Option<Instant>,
}

impl OpenWindow {
    pub fn scale(&self) -> f64 {
        valid_scale(self.window.scale_factor())
    }

    pub fn logical_size(&self) -> Size {
        logical_size(self.window.inner_size(), self.scale())
    }

    /// Finds the edge under the pointer, where a press resizes the window.
    pub fn update_resize_edge(&mut self) {
        let resizable = self.resize_border > 0.0
            && self.window.is_resizable()
            && !self.window.is_maximized()
            && self.window.fullscreen().is_none();
        self.resize_edge = if resizable {
            resize_direction(self.logical_size(), self.cursor, self.resize_border)
        } else {
            None
        };
    }

    /// Tells assistive technologies what the window shows: everything when `full`, else
    /// what changed. The tree is only listed while one of them is listening.
    pub fn describe(&mut self, full: bool) {
        let scale = self.scale();
        let Self {
            adapter,
            accessibility,
            tree,
            ..
        } = self;
        adapter.update_if_active(|| {
            let semantics = tree.semantics();
            if full {
                accessibility.full_update(&semantics, scale)
            } else {
                accessibility.update(&semantics, scale)
            }
        });
    }

    /// The color to clear the window with.
    pub fn clear_color(&self) -> Color {
        self.background
            .unwrap_or_else(|| self.tree.theme().colors.surface)
    }

    /// Tells the system about the tree's input method state and pointer shape, when they
    /// changed.
    pub fn sync_system_state(&mut self) {
        let allowed = self.tree.ime_allowed();
        if allowed != self.ime_allowed {
            self.ime_allowed = allowed;
            self.window.set_ime_allowed(allowed);
            self.ime_area = None;
        }
        let password = allowed && self.tree.ime_is_password();
        if password != self.ime_password {
            self.ime_password = password;
            self.window.set_ime_purpose(if password {
                ImePurpose::Password
            } else {
                ImePurpose::Normal
            });
        }
        if allowed {
            let area = self.tree.ime_cursor_area();
            if area != self.ime_area {
                self.ime_area = area;
                if let Some(area) = area {
                    self.window.set_ime_cursor_area(
                        LogicalPosition::new(area.origin.x, area.origin.y),
                        LogicalSize::new(area.size.width.max(1.0), area.size.height.max(1.0)),
                    );
                }
            }
        }
        let icon = self.tree.cursor_icon();
        if self.resize_edge != self.shown_resize {
            self.shown_resize = self.resize_edge;
            self.cursor_icon = icon;
            match self.resize_edge {
                Some(direction) => self
                    .window
                    .set_cursor(winit::window::CursorIcon::from(direction)),
                None => self.window.set_cursor(cursor_icon(icon)),
            }
        } else if self.resize_edge.is_none() && icon != self.cursor_icon {
            self.cursor_icon = icon;
            self.window.set_cursor(cursor_icon(icon));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral_core::Bitmap;

    #[test]
    fn the_edges_and_corners_resize_and_the_inside_does_not() {
        let size = Size::new(800.0, 600.0);
        let at = |x, y| resize_direction(size, Point::new(x, y), 4.0);
        assert_eq!(at(400.0, 300.0), None);
        assert_eq!(at(400.0, 1.0), Some(ResizeDirection::North));
        assert_eq!(at(400.0, 598.0), Some(ResizeDirection::South));
        assert_eq!(at(0.0, 300.0), Some(ResizeDirection::West));
        assert_eq!(at(797.0, 300.0), Some(ResizeDirection::East));
        assert_eq!(
            at(6.0, 1.0),
            Some(ResizeDirection::NorthWest),
            "corners are wider"
        );
        assert_eq!(at(799.0, 7.0), Some(ResizeDirection::NorthEast));
        assert_eq!(at(1.0, 595.0), Some(ResizeDirection::SouthWest));
        assert_eq!(at(799.0, 599.0), Some(ResizeDirection::SouthEast));
        assert_eq!(resize_direction(size, Point::new(0.0, 0.0), 0.0), None);
        assert_eq!(at(-1.0, 300.0), None, "outside the window");
    }

    #[test]
    fn window_attributes_apply_decorations_and_icon() {
        let icon = Bitmap::from_rgba8(4, 4, vec![255; 64]).unwrap();
        let options = WindowOptions::new("Demo")
            .decorations(false)
            .icon(icon)
            .app_id("dev.example.demo");
        let attrs = attributes(&options);
        assert!(!attrs.decorations);
        assert!(attrs.window_icon.is_some());
    }
}

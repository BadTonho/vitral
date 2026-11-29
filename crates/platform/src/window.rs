//! Window options and the state kept for each open window.

use crate::input::{cursor_icon, is_opaque, logical_size, valid_scale};
use std::{sync::Arc, time::Instant};
use vitral_core::{Color, Point, Rect, Size};
use vitral_render::{Renderer, WindowSurface};
use vitral_view::{CursorIcon, Modifiers, ViewTree};
use winit::{
    dpi::{LogicalPosition, LogicalSize},
    window::{ImePurpose, Window, WindowAttributes},
};

/// How a window opens.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    pub title: String,
    /// Inner size in logical pixels.
    pub size: Size,
    pub min_size: Option<Size>,
    pub resizable: bool,
    /// The color behind everything the window draws. Without one, the theme's surface color,
    /// which follows light and dark mode.
    pub background: Option<Color>,
}

impl WindowOptions {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            size: Size::new(800.0, 600.0),
            min_size: None,
            resizable: true,
            background: None,
        }
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = Size::new(width, height);
        self
    }

    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.min_size = Some(Size::new(width, height));
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    pub(crate) fn attributes(&self) -> WindowAttributes {
        let transparent = self.background.is_some_and(|color| !is_opaque(color));
        let mut attributes = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(LogicalSize::new(self.size.width, self.size.height))
            .with_resizable(self.resizable)
            .with_transparent(transparent);
        if let Some(min) = self.min_size {
            attributes = attributes.with_min_inner_size(LogicalSize::new(min.width, min.height));
        }
        attributes
    }
}

/// A window, its renderer and its tree, plus what was last told to the system about it.
pub(crate) struct OpenWindow {
    pub window: Arc<Window>,
    /// The connection to the system's accessibility interfaces.
    pub adapter: accesskit_winit::Adapter,
    pub accessibility: vitral_a11y::AccessibilityTree,
    pub renderer: Renderer,
    pub surface: WindowSurface,
    pub tree: ViewTree,
    pub background: Option<Color>,
    pub cursor: Point,
    pub modifiers: Modifiers,
    pub ime_allowed: bool,
    /// Whether the input method was told it is typing a password.
    pub ime_password: bool,
    pub ime_area: Option<Rect>,
    pub cursor_icon: CursorIcon,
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
        if icon != self.cursor_icon {
            self.cursor_icon = icon;
            self.window.set_cursor(cursor_icon(icon));
        }
    }
}

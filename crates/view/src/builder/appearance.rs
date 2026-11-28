//! Colors, borders, shadows and text style.

use super::{Element, Kind};
use crate::{event::CursorIcon, prop::IntoProp};
use vitral_core::{Border, Color, Corners, Shadow};
use vitral_text::{FontFamily, TextStyle};

impl Element {
    pub fn background(mut self, color: impl IntoProp<Color>) -> Self {
        self.background = Some(color.into_prop());
        self
    }

    /// A line drawn inside the element's edge.
    pub fn border(mut self, border: impl IntoProp<Border>) -> Self {
        self.border = Some(border.into_prop());
        self
    }

    /// The radius of every corner, or of each one with [`Corners`].
    pub fn corner_radius(mut self, corners: impl IntoProp<Corners>) -> Self {
        self.corners = Some(corners.into_prop());
        self
    }

    pub fn shadow(mut self, shadow: impl IntoProp<Option<Shadow>>) -> Self {
        self.shadow = Some(shadow.into_prop());
        self
    }

    /// Cuts off children where they leave the element's rectangle.
    pub fn clip(mut self) -> Self {
        self.clip = true;
        self
    }

    /// The shape of the mouse pointer over this element and its children, unless a child
    /// sets its own.
    pub fn cursor(mut self, cursor: CursorIcon) -> Self {
        self.cursor = Some(cursor);
        self
    }

    // ---- text ---------------------------------------------------------------------------

    /// The font size of a text element, in logical pixels.
    pub fn font_size(mut self, size: f32) -> Self {
        self.text_style.size = size;
        self
    }

    /// The color of a text element. Without one, text uses the theme's text color.
    pub fn color(mut self, color: impl IntoProp<Color>) -> Self {
        self.text_color = Some(color.into_prop());
        self
    }

    /// From 100 (thin) to 900 (black); 400 is regular and 700 bold.
    pub fn weight(mut self, weight: u16) -> Self {
        self.text_style.weight = weight;
        self
    }

    pub fn bold(self) -> Self {
        self.weight(700)
    }

    pub fn italic(mut self) -> Self {
        self.text_style.italic = true;
        self
    }

    pub fn family(mut self, family: FontFamily) -> Self {
        self.text_style.family = family;
        self
    }

    /// Distance between lines of a text element, as a multiple of the font size.
    pub fn line_height(mut self, line_height: f32) -> Self {
        self.text_style.line_height = line_height;
        self
    }

    /// Replaces the whole text style, for example with one from the theme's typography.
    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.text_style = style;
        self
    }

    // ---- editable text --------------------------------------------------------------------

    /// Lets a [`text_edit`](crate::text_edit) element hold several lines: Enter inserts a
    /// line break and long lines wrap. Has no effect on other elements.
    pub fn multiline(mut self) -> Self {
        if let Kind::Editor(spec) = &mut self.kind {
            spec.multiline = true;
        }
        self
    }

    /// Lets the text of a [`text_edit`](crate::text_edit) element be selected and copied but
    /// not changed, while `read_only` is true. Has no effect on other elements.
    pub fn read_only(mut self, read_only: impl IntoProp<bool>) -> Self {
        if let Kind::Editor(spec) = &mut self.kind {
            spec.read_only = Some(read_only.into_prop());
        }
        self
    }

    /// Runs when Enter is pressed in a single-line [`text_edit`](crate::text_edit) element,
    /// with its text. Has no effect on other elements.
    pub fn on_submit(mut self, handler: impl FnMut(&str) + 'static) -> Self {
        if let Kind::Editor(spec) = &mut self.kind {
            spec.on_submit = Some(Box::new(handler));
        }
        self
    }
}

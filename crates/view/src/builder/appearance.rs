//! Colors, borders, shadows and text style.

use super::{Element, Fit, Kind};
use crate::{
    event::CursorIcon,
    handles::GpuSurfaceHandle,
    prop::{IntoProp, IntoText},
};
use vitral_animation::Transition;
use vitral_core::{Border, Color, Corners, ImageFilter, Outline, Point, Shadow};
use vitral_theme::Material;

impl Element {
    pub fn background(mut self, color: impl IntoProp<Color>) -> Self {
        self.background = Some(color.into_prop());
        self
    }

    /// Fills the element with a material of the theme, such as
    /// `theme.materials.get(Layer::Floating)`, instead of a background. A translucent one
    /// shows what is drawn behind the element, blurred, with the material's tint over it,
    /// and its shadow only around it.
    pub fn material(mut self, material: impl IntoProp<Material>) -> Self {
        self.material = Some(material.into_prop());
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

    /// A line drawn around the outside of the element, over what is around it, such as a
    /// focus ring. It takes no space and takes no clicks; an ancestor that clips can still
    /// cut it off.
    pub fn outline(mut self, outline: impl IntoProp<Option<Outline>>) -> Self {
        self.outline = Some(outline.into_prop());
        self
    }

    /// How solid the element and everything in it is drawn, from 0, invisible, to 1. It
    /// takes the same space and input either way; hide it to take it away.
    ///
    /// Each shape and text fades on its own, so where they overlap, what is below shows
    /// through what is above.
    pub fn opacity(mut self, opacity: impl IntoProp<f32>) -> Self {
        self.opacity = Some(opacity.into_prop());
        self
    }

    /// Draws the element and everything in it moved by `offset`, such as a card sliding
    /// into place. Only the drawing moves: layout and input stay where the element is.
    pub fn offset(mut self, offset: impl IntoProp<Point>) -> Self {
        self.offset = Some(offset.into_prop());
        self
    }

    /// Moves the element's background, border, corners, shadow, outline, text color,
    /// opacity and offset to new values instead of jumping, such as between the looks of
    /// hovered and pressed. The first values are set at once, and with reduced motion so
    /// is every other.
    pub fn transition(mut self, transition: impl IntoProp<Option<Transition>>) -> Self {
        self.transition = Some(transition.into_prop());
        self
    }

    /// How a [`bitmap`](crate::bitmap) element fills a size of another shape. Has no
    /// effect on other elements.
    pub fn fit(mut self, fit: Fit) -> Self {
        self.fit = fit;
        self
    }

    /// How many pixels of a [`bitmap`](crate::bitmap) element's image make one logical
    /// pixel, such as 2 for an image made for screens of that scale. Has no effect on
    /// other elements.
    pub fn pixel_density(mut self, density: f32) -> Self {
        if density.is_finite() && density > 0.0 {
            self.pixel_density = density;
        }
        self
    }

    /// How a [`bitmap`](crate::bitmap) element's image is sampled when scaled. Has no
    /// effect on other elements.
    pub fn filter(mut self, filter: ImageFilter) -> Self {
        self.image_filter = filter;
        self
    }

    /// Multiplies the colors of a [`bitmap`](crate::bitmap) or SVG element by `color`.
    /// Defaults to white (no tint).
    pub fn tint(mut self, color: impl IntoProp<Color>) -> Self {
        self.image_tint = Some(color.into_prop());
        self
    }

    /// Keeps a [`gpu_surface`](crate::gpu_surface) redrawing every frame while `continuous`
    /// is true (e.g. for games, 3D animations or video). Has no effect on other elements.
    pub fn continuous(mut self, continuous: impl IntoProp<bool>) -> Self {
        self.surface_continuous = Some(continuous.into_prop());
        self
    }

    /// Connects a [`GpuSurfaceHandle`] to a [`gpu_surface`](crate::gpu_surface) so
    /// application code can trigger redraws on demand.
    pub fn surface_handle(mut self, handle: GpuSurfaceHandle) -> Self {
        self.surface_handle = Some(handle);
        self
    }

    /// The width of a [`stroke`](crate::stroke) element's line, in logical pixels. Two by
    /// default.
    pub fn stroke_width(mut self, width: impl IntoProp<f32>) -> Self {
        self.stroke_width = Some(width.into_prop());
        self
    }

    /// Cuts off children where they leave the element's rectangle.
    pub fn clip(mut self) -> Self {
        self.clip = true;
        self
    }

    /// The shape of the mouse pointer over this element and its children, unless a child
    /// sets its own.
    pub fn cursor(mut self, cursor: impl IntoProp<CursorIcon>) -> Self {
        self.cursor = Some(cursor.into_prop());
        self
    }

    // ---- text ---------------------------------------------------------------------------

    /// The color of text. A container passes its color on to the text inside it that sets
    /// none. Without any, text uses the theme's text color.
    pub fn color(mut self, color: impl IntoProp<Color>) -> Self {
        self.text_color = Some(color.into_prop());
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

    /// Shows `text`, dimmed, while a [`text_edit`](crate::text_edit) element is empty. It
    /// is a hint, never the value. Has no effect on other elements.
    pub fn placeholder(mut self, text: impl IntoText) -> Self {
        if let Kind::Editor(spec) = &mut self.kind {
            spec.placeholder = Some(text.into_text());
        }
        self
    }

    /// While `password` is true, shows a [`text_edit`](crate::text_edit) element's text as
    /// dots, does not let it be copied, and asks the system to treat it as a password. Has
    /// no effect on other elements.
    pub fn password(mut self, password: impl IntoProp<bool>) -> Self {
        if let Kind::Editor(spec) = &mut self.kind {
            spec.password = Some(password.into_prop());
        }
        self
    }

    /// Limits how many characters the user can type or paste into a
    /// [`text_edit`](crate::text_edit) element, counted as users see them. Text the
    /// application sets is not limited. Has no effect on other elements.
    pub fn max_length(mut self, max_length: usize) -> Self {
        if let Kind::Editor(spec) = &mut self.kind {
            spec.max_length = Some(max_length);
        }
        self
    }

    /// Changes what the user types, pastes or composes into a
    /// [`text_edit`](crate::text_edit) element before it is inserted, for example keeping
    /// only digits. It receives the new text alone. Has no effect on other elements.
    pub fn input_filter(mut self, filter: impl Fn(&str) -> String + 'static) -> Self {
        if let Kind::Editor(spec) = &mut self.kind {
            spec.filter = Some(Box::new(filter));
        }
        self
    }

    /// Runs after the user changes the text of a [`text_edit`](crate::text_edit) element,
    /// once its signal holds the new text. Changes the application makes do not run it. Has
    /// no effect on other elements.
    pub fn on_change(mut self, handler: impl FnMut(&str) + 'static) -> Self {
        if let Kind::Editor(spec) = &mut self.kind {
            spec.on_change = Some(Box::new(handler));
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

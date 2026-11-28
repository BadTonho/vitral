//! Builders that describe elements before they are added to a tree.

use crate::{
    event::PointerEvent,
    prop::{IntoProp, IntoText, Prop},
};
use vitral_core::{Border, Color, Corners, Edges, Shadow};
use vitral_layout::{Align, Direction, Display, Justify, LayoutStyle, Length, Track};
use vitral_text::{FontFamily, TextStyle};

pub(crate) type Handler = Box<dyn FnMut(&PointerEvent)>;

/// The pointer handlers of one element.
#[derive(Default)]
pub(crate) struct Handlers {
    pub click: Option<Handler>,
    pub down: Option<Handler>,
    pub up: Option<Handler>,
    pub moved: Option<Handler>,
    pub enter: Option<Handler>,
    pub leave: Option<Handler>,
}

pub(crate) enum Kind {
    Container,
    Text(Prop<String>),
}

/// A description of one element and its children. Build it with [`container`], [`column`],
/// [`row`] or [`text`], style it with chained methods, and return it from a view function.
///
/// Methods taking `impl IntoProp<T>` accept a value or a closure. A closure becomes reactive:
/// it runs again when the signals it reads change, and only that property is updated.
#[must_use = "an element does nothing until it is part of a view"]
pub struct Element {
    pub(crate) kind: Kind,
    pub(crate) layout: LayoutStyle,
    pub(crate) background: Option<Prop<Color>>,
    pub(crate) border: Option<Prop<Border>>,
    pub(crate) corners: Option<Prop<Corners>>,
    pub(crate) shadow: Option<Prop<Option<Shadow>>>,
    pub(crate) hidden: Option<Prop<bool>>,
    pub(crate) text_style: TextStyle,
    pub(crate) text_color: Option<Prop<Color>>,
    pub(crate) clip: bool,
    pub(crate) children: Vec<Element>,
    pub(crate) handlers: Handlers,
}

impl Element {
    fn new(kind: Kind, layout: LayoutStyle, children: Vec<Element>) -> Self {
        Self {
            kind,
            layout,
            background: None,
            border: None,
            corners: None,
            shadow: None,
            hidden: None,
            text_style: TextStyle::default(),
            text_color: None,
            clip: false,
            children,
            handlers: Handlers::default(),
        }
    }

    // ---- size ---------------------------------------------------------------------------

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.layout.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.layout.height = height.into();
        self
    }

    /// Sets the width and height.
    pub fn size(self, width: impl Into<Length>, height: impl Into<Length>) -> Self {
        self.width(width).height(height)
    }

    pub fn min_width(mut self, width: impl Into<Length>) -> Self {
        self.layout.min_width = width.into();
        self
    }

    pub fn min_height(mut self, height: impl Into<Length>) -> Self {
        self.layout.min_height = height.into();
        self
    }

    pub fn max_width(mut self, width: impl Into<Length>) -> Self {
        self.layout.max_width = width.into();
        self
    }

    pub fn max_height(mut self, height: impl Into<Length>) -> Self {
        self.layout.max_height = height.into();
        self
    }

    /// Width divided by height, used when only one of them is known.
    pub fn aspect_ratio(mut self, ratio: f32) -> Self {
        self.layout.aspect_ratio = Some(ratio);
        self
    }

    // ---- spacing ------------------------------------------------------------------------

    /// Space between the element's edge and its content.
    pub fn padding(mut self, padding: impl Into<Edges>) -> Self {
        self.layout.padding = padding.into();
        self
    }

    /// Space around the element.
    pub fn margin(mut self, margin: impl Into<Edges>) -> Self {
        self.layout.margin = margin.into();
        self
    }

    /// Space between children, in both directions.
    pub fn gap(mut self, gap: f32) -> Self {
        self.layout.row_gap = gap;
        self.layout.column_gap = gap;
        self
    }

    pub fn row_gap(mut self, gap: f32) -> Self {
        self.layout.row_gap = gap;
        self
    }

    pub fn column_gap(mut self, gap: f32) -> Self {
        self.layout.column_gap = gap;
        self
    }

    // ---- placement ----------------------------------------------------------------------

    /// How much of the parent's free space this element takes, relative to its siblings.
    pub fn grow(mut self, grow: f32) -> Self {
        self.layout.grow = grow;
        self
    }

    /// How much this element gives up when space is short, relative to its siblings.
    pub fn shrink(mut self, shrink: f32) -> Self {
        self.layout.shrink = shrink;
        self
    }

    /// The starting size along the parent's main axis, before growing or shrinking.
    pub fn basis(mut self, basis: impl Into<Length>) -> Self {
        self.layout.basis = basis.into();
        self
    }

    /// Placement of the children across the main axis.
    pub fn align_items(mut self, align: Align) -> Self {
        self.layout.align_items = Some(align);
        self
    }

    /// Overrides the parent's `align_items` for this element.
    pub fn align_self(mut self, align: Align) -> Self {
        self.layout.align_self = Some(align);
        self
    }

    /// Distribution of free space along the main axis.
    pub fn justify(mut self, justify: Justify) -> Self {
        self.layout.justify_content = Some(justify);
        self
    }

    /// Centers the children on both axes.
    pub fn center(self) -> Self {
        self.align_items(Align::Center).justify(Justify::Center)
    }

    /// Lets children move to a new line when they do not fit.
    pub fn wrap(mut self) -> Self {
        self.layout.wrap = true;
        self
    }

    /// Places the children in a grid with these columns, and these rows if given.
    pub fn grid(mut self, columns: Vec<Track>, rows: Vec<Track>) -> Self {
        self.layout.display = Display::Grid;
        self.layout.grid_columns = columns;
        self.layout.grid_rows = rows;
        self
    }

    /// Replaces every layout property at once, for cases the methods above do not cover.
    pub fn layout(mut self, layout: LayoutStyle) -> Self {
        self.layout = layout;
        self
    }

    /// Hides the element and its children, taking no space, while `hidden` is true.
    pub fn hidden(mut self, hidden: impl IntoProp<bool>) -> Self {
        self.hidden = Some(hidden.into_prop());
        self
    }

    // ---- appearance ---------------------------------------------------------------------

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

    // ---- text ---------------------------------------------------------------------------

    /// The font size of a text element, in logical pixels.
    pub fn font_size(mut self, size: f32) -> Self {
        self.text_style.size = size;
        self
    }

    /// The color of a text element.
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

    // ---- pointer ------------------------------------------------------------------------

    /// Runs when a button is pressed and released over this element. The nearest element with
    /// a click handler, from the one under the pointer up through its ancestors, receives it.
    pub fn on_click(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.click = Some(Box::new(handler));
        self
    }

    pub fn on_pointer_down(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.down = Some(Box::new(handler));
        self
    }

    pub fn on_pointer_up(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.up = Some(Box::new(handler));
        self
    }

    pub fn on_pointer_move(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.moved = Some(Box::new(handler));
        self
    }

    /// Runs when the pointer moves over this element or one of its children.
    pub fn on_pointer_enter(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.enter = Some(Box::new(handler));
        self
    }

    /// Runs when the pointer leaves this element and its children.
    pub fn on_pointer_leave(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.leave = Some(Box::new(handler));
        self
    }
}

/// Anything that can be shown: an [`Element`], or a string, which becomes text.
pub trait View {
    fn into_element(self) -> Element;
}

impl View for Element {
    fn into_element(self) -> Element {
        self
    }
}

impl View for &str {
    fn into_element(self) -> Element {
        text(self)
    }
}

impl View for String {
    fn into_element(self) -> Element {
        text(self)
    }
}

/// The children of a container: nothing (`()`), one view, a tuple of views, or a `Vec` or
/// array of views of one type.
pub trait Children {
    fn into_children(self) -> Vec<Element>;
}

impl Children for () {
    fn into_children(self) -> Vec<Element> {
        Vec::new()
    }
}

impl<V: View> Children for V {
    fn into_children(self) -> Vec<Element> {
        vec![self.into_element()]
    }
}

impl<V: View> Children for Vec<V> {
    fn into_children(self) -> Vec<Element> {
        self.into_iter().map(View::into_element).collect()
    }
}

impl<V: View, const N: usize> Children for [V; N] {
    fn into_children(self) -> Vec<Element> {
        self.into_iter().map(View::into_element).collect()
    }
}

macro_rules! tuple_children {
    ($($name:ident),+) => {
        impl<$($name: View),+> Children for ($($name,)+) {
            #[allow(non_snake_case)]
            fn into_children(self) -> Vec<Element> {
                let ($($name,)+) = self;
                vec![$($name.into_element()),+]
            }
        }
    };
}

tuple_children!(A);
tuple_children!(A, B);
tuple_children!(A, B, C);
tuple_children!(A, B, C, D);
tuple_children!(A, B, C, D, E);
tuple_children!(A, B, C, D, E, F);
tuple_children!(A, B, C, D, E, F, G);
tuple_children!(A, B, C, D, E, F, G, H);
tuple_children!(A, B, C, D, E, F, G, H, I);
tuple_children!(A, B, C, D, E, F, G, H, I, J);
tuple_children!(A, B, C, D, E, F, G, H, I, J, K);
tuple_children!(A, B, C, D, E, F, G, H, I, J, K, L);

/// A box around its children, which follow each other in a row.
pub fn container(children: impl Children) -> Element {
    Element::new(
        Kind::Container,
        LayoutStyle::default(),
        children.into_children(),
    )
}

/// Children stacked vertically.
pub fn column(children: impl Children) -> Element {
    let layout = LayoutStyle {
        direction: Direction::Column,
        ..LayoutStyle::default()
    };
    Element::new(Kind::Container, layout, children.into_children())
}

/// Children placed side by side.
pub fn row(children: impl Children) -> Element {
    Element::new(
        Kind::Container,
        LayoutStyle::default(),
        children.into_children(),
    )
}

/// Text: a string, or a closure returning one that updates when the signals it reads change.
pub fn text(content: impl IntoText) -> Element {
    Element::new(
        Kind::Text(content.into_text()),
        LayoutStyle::default(),
        Vec::new(),
    )
}

/// An element that draws nothing, useful as a spacer with [`Element::grow`] or a fixed size.
pub fn empty() -> Element {
    container(())
}

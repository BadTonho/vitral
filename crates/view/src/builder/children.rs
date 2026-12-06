//! Element constructors and the traits that turn values into elements.

use super::{EditorSpec, Element, Kind};
use crate::{
    event::CursorIcon,
    handles::NativeHostHandle,
    prop::{IntoProp, IntoText, Prop},
    tree::{ChildSlot, ChildrenBuilder},
};
use std::{collections::HashMap, hash::Hash};
use vitral_core::{Bitmap, Point, Size};
use vitral_layout::{Direction, LayoutStyle};
use vitral_reactive::Signal;
#[cfg(feature = "svg")]
use vitral_render::Svg;
use vitral_render::{GpuPainter, GpuSurface, Painter};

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

fn column_layout() -> LayoutStyle {
    LayoutStyle {
        direction: Direction::Column,
        ..LayoutStyle::default()
    }
}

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
    Element::new(Kind::Container, column_layout(), children.into_children())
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

/// An image, sized by its pixels: change how they map to the screen with
/// [`Element::pixel_density`], and how the image fills a size of another shape with
/// [`Element::fit`]. Corners rounded with [`Element::corner_radius`] round the image.
///
/// Give it a name with [`Element::accessible_label`], or hide decoration from screen
/// readers with [`Element::semantics_hidden`].
pub fn bitmap(source: impl IntoProp<Bitmap>) -> Element {
    Element::new(
        Kind::Image(source.into_prop()),
        LayoutStyle::default(),
        Vec::new(),
    )
}

/// An SVG document, rasterized at display scale so it stays sharp on HiDPI screens.
#[cfg(feature = "svg")]
pub fn svg(source: impl IntoProp<Svg>) -> Element {
    Element::new(
        Kind::Svg(source.into_prop()),
        LayoutStyle::default(),
        Vec::new(),
    )
}

/// A reactive 2D vector canvas. `draw` runs whenever its laid-out size or any reactive
/// signal it reads changes.
pub fn canvas(draw: impl FnMut(&mut Painter, Size) + 'static) -> Element {
    Element::new(
        Kind::Canvas(Box::new(draw)),
        LayoutStyle::default(),
        Vec::new(),
    )
}

/// An application-owned `wgpu` surface composited into the interface (for games, 3D, CAD
/// or video). Use [`Element::continuous`] for animation loops or [`Element::surface_handle`]
/// for on-demand redraws.
pub fn gpu_surface(painter: impl GpuPainter) -> Element {
    Element::new(
        Kind::Surface(GpuSurface::new(painter)),
        LayoutStyle::default(),
        Vec::new(),
    )
}

/// Room for content the interface does not draw itself, such as a webview or a video
/// player's native child window. The element lays out and takes input like a container;
/// `handle` reports where it is, what of it is clipped away and whether anything covers it,
/// so the code owning the native content can follow it. Size it like any other element.
pub fn native_host(handle: NativeHostHandle) -> Element {
    Element::new(Kind::NativeHost(handle), LayoutStyle::default(), Vec::new())
}

/// A line through three points, such as a check mark or an arrow head, drawn in the text
/// color. The points are fractions of the element's size, from its top-left corner; give
/// the element a size, and change the line's width with [`Element::stroke_width`]. It is
/// decoration, so assistive technologies do not see it.
pub fn stroke(points: impl IntoProp<[Point; 3]>) -> Element {
    Element::new(
        Kind::Stroke(points.into_prop()),
        LayoutStyle::default(),
        Vec::new(),
    )
}

/// An element that draws nothing, useful as a spacer with [`Element::grow`] or a fixed size.
pub fn empty() -> Element {
    container(())
}

/// Editable text bound to `value`: typing changes the signal, and setting the signal changes
/// the text. Single-line unless [`Element::multiline`] is called.
///
/// It handles the caret, selection with the mouse and keyboard, the clipboard, undo, and
/// input methods for languages such as Chinese, Japanese and Korean. It draws only the text,
/// the caret, the selection and a [placeholder](Element::placeholder), in the theme's
/// colors; frames and labels are up to the application or the components built on it, such
/// as the text fields of `vitral-widgets`.
pub fn text_edit(value: Signal<String>) -> Element {
    let mut element = Element::new(
        Kind::Editor(EditorSpec {
            value,
            multiline: false,
            read_only: None,
            password: None,
            placeholder: None,
            max_length: None,
            filter: None,
            on_change: None,
            on_submit: None,
        }),
        LayoutStyle::default(),
        Vec::new(),
    );
    element.focus.focusable = true;
    element.cursor = Some(Prop::Static(CursorIcon::Text));
    element
}

/// A part of the interface that is built again when the signals `view` reads change, for
/// showing different content depending on state:
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_view::{dynamic, text};
///
/// let signed_in = signal(false);
/// let header = dynamic(move || {
///     if signed_in.get() { text("Welcome back") } else { text("Sign in") }
/// });
/// ```
///
/// Everything inside is rebuilt, so state created in it starts over. For lists, use
/// [`for_each`], which keeps the rows that stay. The content is wrapped in an element that
/// stacks its children vertically and can be styled like any other.
pub fn dynamic<V: View>(mut view: impl FnMut() -> V + 'static) -> Element {
    let mut current: Option<ChildSlot> = None;
    Element::new(
        Kind::Children(Box::new(move |children: &mut ChildrenBuilder| {
            let element = view().into_element();
            if let Some(previous) = current.take() {
                children.remove(previous);
            }
            let slot = children.build(|| element);
            children.set_order(&[slot.id]);
            current = Some(slot);
        })),
        column_layout(),
        Vec::new(),
    )
}

/// A row for each item that `items` returns, updated when the signals it reads change.
///
/// Rows are matched by `key`: a row whose key is still there is kept as it is, with its
/// state, and moved to its new place; new keys get a new row from `view`; rows whose key is
/// gone are removed. When two items share a key, only the first is shown. The rows are
/// wrapped in an element that stacks them vertically and can be styled like any other, for
/// example with [`Element::gap`].
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_view::{for_each, text};
///
/// let names = signal(vec!["Ada".to_owned(), "Grace".to_owned()]);
/// let list = for_each(move || names.get(), |name| name.clone(), |name| text(name));
/// ```
pub fn for_each<T, K, V>(
    items: impl Fn() -> Vec<T> + 'static,
    key: impl Fn(&T) -> K + 'static,
    view: impl Fn(T) -> V + 'static,
) -> Element
where
    T: 'static,
    K: Eq + Hash + 'static,
    V: View,
{
    let mut rows: HashMap<K, ChildSlot> = HashMap::new();
    Element::new(
        Kind::Children(Box::new(move |children: &mut ChildrenBuilder| {
            let items = items();
            let mut kept: HashMap<K, ChildSlot> = HashMap::with_capacity(items.len());
            let mut order = Vec::with_capacity(items.len());
            for item in items {
                let item_key = key(&item);
                if kept.contains_key(&item_key) {
                    continue;
                }
                let slot = match rows.remove(&item_key) {
                    Some(slot) => slot,
                    None => children.build(|| view(item).into_element()),
                };
                order.push(slot.id);
                kept.insert(item_key, slot);
            }
            for (_, slot) in rows.drain() {
                children.remove(slot);
            }
            rows = kept;
            children.set_order(&order);
        })),
        column_layout(),
        Vec::new(),
    )
}

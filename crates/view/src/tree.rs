//! The live element tree: building, reactive updates, layout, painting and pointer events.
//!
//! The tree is never borrowed while application code runs. Handlers are taken out of their
//! element before being called, and effects borrow the tree only to store a value they have
//! already computed. This is what lets a click handler change a signal whose effects then
//! update the tree.

use crate::{
    builder::{Element, Handler, Handlers, Kind},
    event::{MouseButton, PointerEvent},
    prop::Prop,
};
use slotmap::{SlotMap, new_key_type};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};
use vitral_core::{Color, Point, Rect, Shadow, Size};
use vitral_layout::{Display, LayoutStyle, LayoutTree, Length};
use vitral_reactive::{Scope, effect};
use vitral_render::{BoxPaint, Scene};
use vitral_text::{TextStyle, TextSystem};

new_key_type! {
    /// Identifies an element for as long as it is in the tree.
    pub struct ElementId;
}

/// Text shown by one element, with its position after layout.
#[derive(Clone, Debug, PartialEq)]
pub struct TextInfo {
    pub id: ElementId,
    pub text: String,
    pub rect: Rect,
}

enum NodeKind {
    Container,
    Text {
        content: String,
        style: TextStyle,
        color: Color,
    },
}

struct Node {
    kind: NodeKind,
    layout: LayoutStyle,
    hidden: bool,
    paint: BoxPaint,
    shadow: Option<Shadow>,
    clip: bool,
    children: Vec<ElementId>,
    handlers: Handlers,
}

impl Node {
    fn is_text(&self) -> bool {
        matches!(self.kind, NodeKind::Text { .. })
    }

    /// The layout style with `hidden` applied.
    fn effective_layout(&self) -> LayoutStyle {
        let mut layout = self.layout.clone();
        if self.hidden {
            layout.display = Display::None;
        }
        layout
    }
}

/// What a property change requires.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Paint,
    Layout,
    Measure,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HandlerKind {
    Click,
    Down,
    Up,
    Move,
    Enter,
    Leave,
}

fn slot(handlers: &mut Handlers, kind: HandlerKind) -> &mut Option<Handler> {
    match kind {
        HandlerKind::Click => &mut handlers.click,
        HandlerKind::Down => &mut handlers.down,
        HandlerKind::Up => &mut handlers.up,
        HandlerKind::Move => &mut handlers.moved,
        HandlerKind::Enter => &mut handlers.enter,
        HandlerKind::Leave => &mut handlers.leave,
    }
}

struct Inner {
    nodes: SlotMap<ElementId, Node>,
    layout: LayoutTree<ElementId>,
    root: Option<ElementId>,
    needs_layout: bool,
    needs_paint: bool,
    laid_out_size: Option<Size>,
    /// The element under the pointer and its ancestors, deepest first.
    hovered: Vec<ElementId>,
    /// The element pressed and the button, until it is released.
    pressed: Option<(ElementId, MouseButton)>,
}

impl Inner {
    fn apply<T>(&mut self, id: ElementId, value: T, apply: fn(&mut Node, T) -> Change) {
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        match apply(node, value) {
            Change::Paint => self.needs_paint = true,
            Change::Layout => {
                let (style, measured) = (node.effective_layout(), node.is_text());
                self.layout.set_node(id, &style, measured);
                self.needs_layout = true;
            }
            Change::Measure => {
                self.layout.mark_dirty(id);
                self.needs_layout = true;
            }
        }
    }

    fn update_layout(&mut self, size: Size, text: &mut TextSystem) {
        if !self.needs_layout && self.laid_out_size == Some(size) {
            return;
        }
        let Some(root) = self.root else { return };
        let Inner { nodes, layout, .. } = self;
        layout.compute(root, size, |id, input| {
            let Some(NodeKind::Text { content, style, .. }) = nodes.get(id).map(|node| &node.kind)
            else {
                return Size::default();
            };
            let width = input.known_width.or(input.max_width);
            let measured = text.measure(content, style, width);
            // Rounded up, so the width given back at paint time never wraps the text sooner.
            Size::new(measured.width.ceil(), measured.height.ceil())
        });
        self.laid_out_size = Some(size);
        self.needs_layout = false;
        self.needs_paint = true;
    }

    fn paint(&self, id: ElementId, scene: &mut Scene, text: &mut TextSystem) {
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
        if let NodeKind::Text {
            content,
            style,
            color,
        } = &node.kind
        {
            let content_rect = rect.inset(node.layout.padding);
            // A little slack so rounding never wraps text that was measured on one line.
            let layout = text.layout(content, style, Some(content_rect.size.width + 0.5));
            scene.draw_text(layout, content_rect.origin, *color);
        }
        if node.clip {
            scene.push_clip(rect);
        }
        for &child in &node.children {
            self.paint(child, scene, text);
        }
        if node.clip {
            scene.pop_clip();
        }
    }

    /// The element under `point` and its ancestors, deepest first.
    fn hit_chain(&self, point: Point) -> Vec<ElementId> {
        let mut chain = Vec::new();
        if let Some(root) = self.root {
            self.hit(root, point, &mut chain);
        }
        chain
    }

    fn hit(&self, id: ElementId, point: Point, chain: &mut Vec<ElementId>) -> bool {
        let (Some(node), Some(rect)) = (self.nodes.get(id), self.layout.rect(id)) else {
            return false;
        };
        if node.hidden {
            return false;
        }
        let inside = rect.contains(point);
        // Children may draw outside their parent unless it clips, so they are tested first,
        // the last drawn (topmost) first.
        if inside || !node.clip {
            for &child in node.children.iter().rev() {
                if self.hit(child, point, chain) {
                    chain.push(id);
                    return true;
                }
            }
        }
        if inside {
            chain.push(id);
        }
        inside
    }

    fn texts(&self, id: ElementId, out: &mut Vec<TextInfo>) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        if node.hidden {
            return;
        }
        if let (NodeKind::Text { content, .. }, Some(rect)) = (&node.kind, self.layout.rect(id)) {
            out.push(TextInfo {
                id,
                text: content.clone(),
                rect,
            });
        }
        for &child in &node.children {
            self.texts(child, out);
        }
    }
}

/// A built interface: elements, their layout and their reactive bindings.
///
/// Dropping the tree stops every effect and handler it created.
pub struct ViewTree {
    inner: Rc<RefCell<Inner>>,
    scope: Scope,
}

impl ViewTree {
    /// Runs `view` once and builds its elements. Signals and effects it creates belong to the
    /// tree and stop when it is dropped.
    pub fn new<V: crate::View>(view: impl FnOnce() -> V) -> Self {
        let inner = Rc::new(RefCell::new(Inner {
            nodes: SlotMap::with_key(),
            layout: LayoutTree::new(),
            root: None,
            needs_layout: true,
            needs_paint: true,
            laid_out_size: None,
            hovered: Vec::new(),
            pressed: None,
        }));
        let scope = Scope::new();
        let root = scope.run(|| {
            // An internal root fills the window; the view is its only child.
            let fill = LayoutStyle {
                width: Length::Percent(1.0),
                height: Length::Percent(1.0),
                ..LayoutStyle::column()
            };
            let root = crate::container(view().into_element()).layout(fill);
            build(&inner, root)
        });
        inner.borrow_mut().root = Some(root);
        Self { inner, scope }
    }

    /// Whether something changed since the last [`ViewTree::frame`].
    pub fn needs_frame(&self) -> bool {
        let inner = self.inner.borrow();
        inner.needs_layout || inner.needs_paint
    }

    /// Lays out the tree in a window of `size` logical pixels, if anything changed.
    pub fn layout(&self, size: Size, text: &mut TextSystem) {
        self.inner.borrow_mut().update_layout(size, text);
    }

    /// Lays out the tree and lists what to draw.
    pub fn frame(&self, size: Size, text: &mut TextSystem) -> Scene {
        let mut inner = self.inner.borrow_mut();
        inner.update_layout(size, text);
        let mut scene = Scene::new();
        if let Some(root) = inner.root {
            inner.paint(root, &mut scene, text);
        }
        inner.needs_paint = false;
        scene
    }

    /// The element's rectangle from the last layout.
    pub fn rect(&self, id: ElementId) -> Option<Rect> {
        self.inner.borrow().layout.rect(id)
    }

    /// The deepest element under `point`, from the last layout.
    pub fn hit_test(&self, point: Point) -> Option<ElementId> {
        self.inner.borrow().hit_chain(point).first().copied()
    }

    /// Every visible text, in painting order, from the last layout.
    pub fn texts(&self) -> Vec<TextInfo> {
        let inner = self.inner.borrow();
        let mut out = Vec::new();
        if let Some(root) = inner.root {
            inner.texts(root, &mut out);
        }
        out
    }

    /// Whether the pointer is over the element or one of its children.
    pub fn is_hovered(&self, id: ElementId) -> bool {
        self.inner.borrow().hovered.contains(&id)
    }

    /// The pointer moved to `position` in the window.
    pub fn pointer_moved(&self, position: Point) {
        let chain = self.inner.borrow().hit_chain(position);
        self.update_hover(chain.clone(), position);
        self.dispatch_nearest(&chain, HandlerKind::Move, position, None);
    }

    /// A button was pressed at `position`.
    pub fn pointer_pressed(&self, position: Point, button: MouseButton) {
        let chain = self.inner.borrow().hit_chain(position);
        self.update_hover(chain.clone(), position);
        let target = self.nearest(&chain, HandlerKind::Click);
        self.inner.borrow_mut().pressed = target.map(|target| (target, button));
        self.dispatch_nearest(&chain, HandlerKind::Down, position, Some(button));
    }

    /// A button was released at `position`. If it was pressed over an element with a click
    /// handler and released over that same element, the element is clicked.
    pub fn pointer_released(&self, position: Point, button: MouseButton) {
        let chain = self.inner.borrow().hit_chain(position);
        self.update_hover(chain.clone(), position);
        self.dispatch_nearest(&chain, HandlerKind::Up, position, Some(button));
        let pressed = self.inner.borrow_mut().pressed.take();
        if let Some((target, pressed_button)) = pressed
            && pressed_button == button
            && chain.contains(&target)
        {
            self.call(target, HandlerKind::Click, position, Some(button));
        }
    }

    /// The pointer left the window.
    pub fn pointer_left(&self, position: Point) {
        self.update_hover(Vec::new(), position);
        self.inner.borrow_mut().pressed = None;
    }

    fn update_hover(&self, chain: Vec<ElementId>, position: Point) {
        let previous = std::mem::replace(&mut self.inner.borrow_mut().hovered, chain.clone());
        // Leave from the deepest element outward, then enter from the outermost inward.
        for &id in previous.iter().filter(|id| !chain.contains(id)) {
            self.call(id, HandlerKind::Leave, position, None);
        }
        for &id in chain.iter().rev().filter(|id| !previous.contains(id)) {
            self.call(id, HandlerKind::Enter, position, None);
        }
    }

    fn nearest(&self, chain: &[ElementId], kind: HandlerKind) -> Option<ElementId> {
        let mut inner = self.inner.borrow_mut();
        chain.iter().copied().find(|&id| {
            inner
                .nodes
                .get_mut(id)
                .is_some_and(|node| slot(&mut node.handlers, kind).is_some())
        })
    }

    fn dispatch_nearest(
        &self,
        chain: &[ElementId],
        kind: HandlerKind,
        position: Point,
        button: Option<MouseButton>,
    ) {
        if let Some(target) = self.nearest(chain, kind) {
            self.call(target, kind, position, button);
        }
    }

    fn call(&self, id: ElementId, kind: HandlerKind, position: Point, button: Option<MouseButton>) {
        let taken = {
            let mut inner = self.inner.borrow_mut();
            let origin = inner
                .layout
                .rect(id)
                .map(|rect| rect.origin)
                .unwrap_or_default();
            inner
                .nodes
                .get_mut(id)
                .and_then(|node| slot(&mut node.handlers, kind).take())
                .map(|handler| (handler, origin))
        };
        let Some((mut handler, origin)) = taken else {
            return;
        };
        handler(&PointerEvent {
            position,
            local: position - origin,
            button,
        });
        let mut inner = self.inner.borrow_mut();
        if let Some(node) = inner.nodes.get_mut(id) {
            let slot = slot(&mut node.handlers, kind);
            if slot.is_none() {
                *slot = Some(handler);
            }
        }
    }
}

impl Drop for ViewTree {
    fn drop(&mut self) {
        self.scope.dispose();
    }
}

/// Adds `element` and its children to the tree, inside a scope that owns their effects.
fn build(tree: &Rc<RefCell<Inner>>, element: Element) -> ElementId {
    let scope = Scope::new();
    scope.run(|| {
        let Element {
            kind,
            layout,
            background,
            border,
            corners,
            shadow,
            hidden,
            text_style,
            text_color,
            clip,
            children,
            handlers,
        } = element;
        let (node_kind, content) = match kind {
            Kind::Container => (NodeKind::Container, None),
            Kind::Text(content) => (
                NodeKind::Text {
                    content: String::new(),
                    style: text_style,
                    color: Color::BLACK,
                },
                Some(content),
            ),
        };
        let id = {
            let mut inner = tree.borrow_mut();
            let node = Node {
                kind: node_kind,
                layout,
                hidden: false,
                paint: BoxPaint::default(),
                shadow: None,
                clip,
                children: Vec::new(),
                handlers,
            };
            let (style, measured) = (node.effective_layout(), node.is_text());
            let id = inner.nodes.insert(node);
            inner.layout.set_node(id, &style, measured);
            id
        };

        if let Some(content) = content {
            bind(tree, id, content, |node, value| {
                if let NodeKind::Text { content, .. } = &mut node.kind {
                    *content = value;
                }
                Change::Measure
            });
        }
        if let Some(color) = text_color {
            bind(tree, id, color, |node, value| {
                if let NodeKind::Text { color, .. } = &mut node.kind {
                    *color = value;
                }
                Change::Paint
            });
        }
        if let Some(background) = background {
            bind(tree, id, background, |node, value| {
                node.paint.background = value;
                Change::Paint
            });
        }
        if let Some(border) = border {
            bind(tree, id, border, |node, value| {
                node.paint.border = value;
                Change::Paint
            });
        }
        if let Some(corners) = corners {
            bind(tree, id, corners, |node, value| {
                node.paint.corners = value;
                Change::Paint
            });
        }
        if let Some(shadow) = shadow {
            bind(tree, id, shadow, |node, value| {
                node.shadow = value;
                Change::Paint
            });
        }
        if let Some(hidden) = hidden {
            bind(tree, id, hidden, |node, value| {
                node.hidden = value;
                Change::Layout
            });
        }

        let child_ids: Vec<ElementId> = children
            .into_iter()
            .map(|child| build(tree, child))
            .collect();
        let mut inner = tree.borrow_mut();
        inner.layout.set_children(id, &child_ids);
        if let Some(node) = inner.nodes.get_mut(id) {
            node.children = child_ids;
        }
        id
    })
}

/// Stores a property, now and, for closures, again whenever the signals they read change.
fn bind<T: 'static>(
    tree: &Rc<RefCell<Inner>>,
    id: ElementId,
    prop: Prop<T>,
    apply: fn(&mut Node, T) -> Change,
) {
    match prop {
        Prop::Static(value) => tree.borrow_mut().apply(id, value, apply),
        Prop::Dynamic(compute) => {
            let tree: Weak<RefCell<Inner>> = Rc::downgrade(tree);
            effect(move || {
                // Computed before borrowing the tree, so the closure may read anything.
                let value = compute();
                if let Some(tree) = tree.upgrade() {
                    tree.borrow_mut().apply(id, value, apply);
                }
            });
        }
    }
}

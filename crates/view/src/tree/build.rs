//! Turning element descriptions into live nodes, and removing them again.

use super::{
    ElementId, ViewError,
    animation::{Slot, Value, bind_animated, bind_transition},
    control::cancel_capture,
    focus::set_focus,
    node::{
        Change, Drag, EditorState, ImageState, Node, NodeKind, ScrollNode, Shared, set_later,
        settle,
    },
    overlay,
};
use crate::{
    builder::{Element, Kind, LayoutEdit},
    handles::{FocusRequest, FocusState, ScrollMetrics},
    prop::Prop,
    semantics::SemanticEdit,
};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};
use vitral_layout::Overflow;
use vitral_reactive::{Scope, current_scope, effect, untrack};
use vitral_render::BoxPaint;
use vitral_text::EditBuffer;

/// What stands for each character of a password.
const PASSWORD_MASK: char = '\u{2022}';

/// The width of a stroke without one of its own.
const DEFAULT_STROKE_WIDTH: f32 = 2.0;

/// A child built by a [`ChildrenBuilder`]: its element and the scope that owns its effects.
pub(crate) struct ChildSlot {
    pub id: ElementId,
    scope: Scope,
}

/// What the closures of [`dynamic`](crate::dynamic) and [`for_each`](crate::for_each) use to
/// change an element's children.
pub(crate) struct ChildrenBuilder<'a> {
    tree: &'a Shared,
    parent: ElementId,
    owner: Option<Scope>,
}

impl ChildrenBuilder<'_> {
    /// Builds the element `view` returns. Signals and effects it creates belong to the child
    /// and live until [`ChildrenBuilder::remove`], not until the closure runs again.
    pub fn build(&mut self, view: impl FnOnce() -> Element) -> ChildSlot {
        untrack(|| {
            let scope = match self.owner {
                Some(owner) => owner.run(Scope::new),
                None => Scope::new(),
            };
            let id = scope.run(|| build(self.tree, view(), Some(self.parent)));
            ChildSlot { id, scope }
        })
    }

    /// Removes a child built earlier and stops its effects.
    pub fn remove(&mut self, slot: ChildSlot) {
        untrack(|| {
            slot.scope.dispose();
            remove_subtree(self.tree, slot.id);
        });
    }

    /// Makes `ids` the parent's children, in this order.
    pub fn set_order(&mut self, ids: &[ElementId]) {
        let mut inner = self.tree.borrow_mut();
        let Some(node) = inner.nodes.get_mut(self.parent) else {
            return;
        };
        if node.children == ids {
            return;
        }
        node.children = ids.to_vec();
        inner.layout.set_children(self.parent, ids);
        inner.needs_layout = true;
    }
}

/// Adds `element` and its children to the tree, inside a scope that owns their effects.
pub(crate) fn build(tree: &Shared, element: Element, parent: Option<ElementId>) -> ElementId {
    let scope = Scope::new();
    scope.run(|| build_in_scope(tree, element, parent))
}

fn build_in_scope(tree: &Shared, element: Element, parent: Option<ElementId>) -> ElementId {
    let Element {
        kind,
        mut layout,
        layout_bindings,
        background,
        material,
        border,
        corners,
        shadow,
        hidden,
        disabled,
        outline,
        opacity,
        offset,
        transition,
        stroke_width,
        fit,
        pixel_density,
        image_filter,
        image_tint,
        surface_continuous,
        surface_handle,
        text: text_parts,
        text_base,
        text_bindings,
        text_color,
        clip,
        cursor,
        scroll,
        focus,
        group_current,
        control,
        element_ref,
        interaction,
        semantic_role,
        semantic_properties,
        semantics_hidden,
        pointer_transparent,
        overlay: attached,
        children,
        handlers,
        drag,
        input,
        bindings,
        binding_errors,
    } = element;

    // Children of a scroll container keep their size instead of shrinking to fit it.
    let parent_scrolls = parent.is_some_and(|parent| {
        tree.borrow()
            .nodes
            .get(parent)
            .is_some_and(|node| node.scroll.is_some())
    });
    if parent_scrolls && layout.shrink == 1.0 {
        layout.shrink = 0.0;
    }

    let mut content = None;
    let mut points = None;
    let mut image = None;
    #[cfg(feature = "svg")]
    let mut svg_prop = None;
    let mut canvas_draw = None;
    let mut canvas_size = None;
    let mut editor_spec = None;
    let mut children_fn = None;
    let node_kind = match kind {
        Kind::Container => NodeKind::Container,
        Kind::Image(source) => {
            image = Some(source);
            NodeKind::Image(Box::new(ImageState {
                bitmap: None,
                fit,
                density: pixel_density,
                filter: image_filter,
                tint: vitral_core::Color::WHITE,
            }))
        }
        #[cfg(feature = "svg")]
        Kind::Svg(source) => {
            svg_prop = Some(source);
            NodeKind::Svg(Box::new(super::node::SvgState {
                svg: None,
                fit,
                tint: vitral_core::Color::WHITE,
            }))
        }
        Kind::Canvas(draw) => {
            let size = vitral_reactive::signal(vitral_core::Size::default());
            canvas_draw = Some(draw);
            canvas_size = Some(size);
            NodeKind::Canvas(Box::new(super::node::CanvasState {
                size,
                drawing: vitral_render::CanvasDrawing::empty(),
            }))
        }
        Kind::Surface(surface) => NodeKind::Surface(Box::new(super::node::SurfaceState {
            surface,
            continuous: false,
        })),
        Kind::NativeHost(handle) => NodeKind::NativeHost(handle),
        Kind::Stroke(path) => {
            points = Some(path);
            NodeKind::Stroke {
                points: [Default::default(); 3],
                width: DEFAULT_STROKE_WIDTH,
            }
        }
        Kind::Text(text) => {
            content = Some(text);
            NodeKind::Text {
                content: String::new(),
            }
        }
        Kind::Editor(spec) => {
            let text = spec.value.get_untracked();
            let buffer = if spec.multiline {
                EditBuffer::multiline(text)
            } else {
                EditBuffer::new(text)
            };
            let mut buffer = buffer;
            buffer.set_max_length(spec.max_length);
            if let Some(filter) = spec.filter {
                buffer.set_filter(filter);
            }
            let editor = EditorState {
                buffer,
                value: spec.value,
                style: Default::default(),
                read_only: false,
                placeholder: String::new(),
                on_change: spec.on_change.map(|handler| Rc::new(RefCell::new(handler))),
                on_submit: spec.on_submit,
                preferred_x: None,
                scroll_x: 0.0,
                activity: tree.borrow().now(),
            };
            editor_spec = Some((spec.value, spec.read_only, spec.password, spec.placeholder));
            NodeKind::Editor(Box::new(editor))
        }
        Kind::Children(build_children) => {
            children_fn = Some(build_children);
            NodeKind::Container
        }
    };
    let scroll_handle = scroll.map(|(handle, _)| handle);
    let scroll_node = scroll.map(|(handle, axes)| ScrollNode {
        handle,
        axes,
        metrics: ScrollMetrics::default(),
    });
    if scroll_node.is_some() {
        // A scroll container clips what it scrolls.
        if layout.overflow_x == Overflow::Visible {
            layout.overflow_x = Overflow::Clip;
        }
        if layout.overflow_y == Overflow::Visible {
            layout.overflow_y = Overflow::Clip;
        }
    }

    let id = {
        let mut inner = tree.borrow_mut();
        inner
            .errors
            .extend(binding_errors.into_iter().map(ViewError::Shortcut));
        let node = Node {
            kind: node_kind,
            layout,
            hidden: false,
            disabled: false,
            paint: BoxPaint::default(),
            material: None,
            shadow: None,
            outline: None,
            opacity: 1.0,
            offset: Default::default(),
            transition: None,
            color: None,
            text_parts,
            text_style: Default::default(),
            clip: clip || scroll_node.is_some(),
            cursor: None,
            parent,
            children: Vec::new(),
            handlers,
            drag,
            input,
            bindings,
            focus,
            group_current: false,
            control,
            element_ref,
            interaction,
            semantic_role,
            semantics: Default::default(),
            semantics_hidden,
            pointer_transparent,
            scroll: scroll_node,
            overlay: None,
        };
        let (style, measured) = (node.effective_layout(), node.is_measured());
        let id = inner.nodes.insert(node);
        inner.layout.set_node(id, &style, measured);
        inner.restyle(id);
        // An element added inside a disabled one is disabled from the start.
        if inner.is_disabled(id) {
            inner.update_interaction(id, |state, value| state.disabled = value, true);
        }
        id
    };

    if let Some(element_ref) = element_ref {
        element_ref.id.set(Some(id));
    }
    if let Some(current) = group_current {
        bind(tree, id, current, |node, value| {
            node.group_current = value;
            Change::Paint
        });
    }
    for property in semantic_properties {
        // Repainting tells the platform that what assistive technologies see changed.
        bind(tree, id, property, |node, edit: SemanticEdit| {
            edit(&mut node.semantics);
            Change::Paint
        });
    }
    if let Some(image) = image {
        bind(tree, id, image, |node, value| {
            let NodeKind::Image(state) = &mut node.kind else {
                return Change::Paint;
            };
            let before = state.natural_size();
            state.bitmap = Some(value);
            // Another image of the same size only needs drawing.
            if state.natural_size() == before {
                Change::Paint
            } else {
                Change::Measure
            }
        });
    }
    #[cfg(feature = "svg")]
    if let Some(svg_prop) = svg_prop {
        bind(tree, id, svg_prop, |node, value| {
            let NodeKind::Svg(state) = &mut node.kind else {
                return Change::Paint;
            };
            let before = state.natural_size();
            state.svg = Some(value);
            if state.natural_size() == before {
                Change::Paint
            } else {
                Change::Measure
            }
        });
    }
    if let Some(tint) = image_tint {
        bind(tree, id, tint, |node, value| {
            match &mut node.kind {
                NodeKind::Image(state) => state.tint = value,
                #[cfg(feature = "svg")]
                NodeKind::Svg(state) => state.tint = value,
                _ => {}
            }
            Change::Paint
        });
    }
    if let (Some(mut draw), Some(size_signal)) = (canvas_draw, canvas_size) {
        let weak = Rc::downgrade(tree);
        vitral_reactive::effect(move || {
            let size = size_signal.get();
            if size.is_empty() {
                return;
            }
            let mut painter = vitral_render::Painter::new();
            draw(&mut painter, size);
            let drawing = painter.finish();
            if let Some(tree) = weak.upgrade() {
                let mut inner = tree.borrow_mut();
                if let Some(node) = inner.nodes.get_mut(id)
                    && let NodeKind::Canvas(state) = &mut node.kind
                {
                    state.drawing = drawing;
                    inner.needs_paint = true;
                }
            }
        });
    }
    if let Some(continuous) = surface_continuous {
        bind(tree, id, continuous, |node, value| {
            if let NodeKind::Surface(state) = &mut node.kind {
                state.continuous = value;
            }
            Change::Paint
        });
    }
    if let Some(handle) = surface_handle {
        let weak = Rc::downgrade(tree);
        vitral_reactive::effect(move || {
            let _ = handle.tick.get();
            if let Some(tree) = weak.upgrade() {
                tree.borrow_mut().needs_paint = true;
            }
        });
    }
    if let Some(points) = points {
        bind(tree, id, points, |node, value| {
            if let NodeKind::Stroke { points, .. } = &mut node.kind {
                *points = value;
            }
            Change::Paint
        });
    }
    if let Some(stroke_width) = stroke_width {
        bind(tree, id, stroke_width, |node, value| {
            if let NodeKind::Stroke { width, .. } = &mut node.kind {
                *width = value;
            }
            Change::Paint
        });
    }
    if let Some(content) = content {
        bind(tree, id, content, |node, value| {
            if let NodeKind::Text { content, .. } = &mut node.kind {
                *content = value;
            }
            Change::Measure
        });
    }
    // Before the properties it moves.
    if let Some(transition) = transition {
        bind_transition(tree, id, transition);
    }
    if let Some(color) = text_color {
        bind_animated(tree, id, color, Slot::Color, Value::Color);
    }
    for binding in layout_bindings {
        bind(
            tree,
            id,
            Prop::Dynamic(binding.compute),
            |node, edit: LayoutEdit| {
                edit(&mut node.layout);
                Change::Layout
            },
        );
    }
    if let Some(base) = text_base {
        bind(tree, id, base, |node, value| {
            node.text_parts.base = Some(value);
            Change::Restyle
        });
    }
    for (_, binding) in text_bindings {
        bind(tree, id, binding, |node, value| {
            node.text_parts.set(value);
            Change::Restyle
        });
    }
    if let Some(cursor) = cursor {
        bind(tree, id, cursor, |node, value| {
            node.cursor = Some(value);
            Change::Paint
        });
    }
    if let Some(outline) = outline {
        bind_animated(tree, id, outline, Slot::Outline, Value::Outline);
    }
    if let Some(background) = background {
        bind_animated(tree, id, background, Slot::Background, Value::Color);
    }
    if let Some(material) = material {
        bind(tree, id, material, |node, value| {
            node.material = Some(value);
            Change::Paint
        });
    }
    if let Some(border) = border {
        bind_animated(tree, id, border, Slot::Border, Value::Border);
    }
    if let Some(corners) = corners {
        bind_animated(tree, id, corners, Slot::Corners, Value::Corners);
    }
    if let Some(shadow) = shadow {
        bind_animated(tree, id, shadow, Slot::Shadow, Value::Shadow);
    }
    if let Some(opacity) = opacity {
        bind_animated(tree, id, opacity, Slot::Opacity, Value::Number);
    }
    if let Some(offset) = offset {
        bind_animated(tree, id, offset, Slot::Offset, Value::Point);
    }
    if let Some(hidden) = hidden {
        bind(tree, id, hidden, |node, value| {
            node.hidden = value;
            Change::Layout
        });
    }
    if let Some(disabled) = disabled {
        bind_disabled(tree, id, disabled);
    }
    if let Some((value, read_only, password, placeholder)) = editor_spec {
        if let Some(password) = password {
            bind(tree, id, password, |node, value| {
                if let Some(editor) = node.editor_mut() {
                    editor.buffer.set_mask(value.then_some(PASSWORD_MASK));
                }
                Change::Measure
            });
        }
        if let Some(placeholder) = placeholder {
            bind(tree, id, placeholder, |node, value| {
                if let Some(editor) = node.editor_mut() {
                    editor.placeholder = value;
                }
                Change::Measure
            });
        }
        if let Some(read_only) = read_only {
            bind(tree, id, read_only, |node, value| {
                if let Some(editor) = node.editor_mut() {
                    editor.read_only = value;
                }
                Change::Paint
            });
        }
        // Text set from outside replaces the editor's content.
        let weak = Rc::downgrade(tree);
        effect(move || {
            let text = value.get();
            if let Some(tree) = weak.upgrade() {
                let mut inner = tree.borrow_mut();
                let changed = inner
                    .nodes
                    .get_mut(id)
                    .and_then(|node| node.editor_mut())
                    .filter(|editor| editor.buffer.text() != text)
                    .map(|editor| editor.buffer.set_text(text))
                    .is_some();
                if changed {
                    inner.layout.mark_dirty(id);
                    inner.needs_layout = true;
                }
            }
        });
    }
    if let Some(handle) = focus.handle {
        watch_focus_requests(tree, id, handle);
    }
    if let Some(handle) = scroll_handle {
        // Moves the content as soon as the offset changes, without a new layout.
        let weak: Weak<_> = Rc::downgrade(tree);
        effect(move || {
            let offset = handle.offset.get();
            if let Some(tree) = weak.upgrade() {
                let mut inner = tree.borrow_mut();
                inner.layout.set_scroll_offset(id, offset);
                inner.needs_paint = true;
                inner.scroll_dirty = true;
            }
        });
    }

    if let Some(mut build_children) = children_fn {
        let weak: Weak<_> = Rc::downgrade(tree);
        let owner = current_scope();
        effect(move || {
            let Some(tree) = weak.upgrade() else { return };
            let mut builder = ChildrenBuilder {
                tree: &tree,
                parent: id,
                owner,
            };
            build_children(&mut builder);
            settle(&tree);
        });
    } else {
        let child_ids: Vec<ElementId> = children
            .into_iter()
            .map(|child| build(tree, child, Some(id)))
            .collect();
        let mut inner = tree.borrow_mut();
        inner.layout.set_children(id, &child_ids);
        if let Some(node) = inner.nodes.get_mut(id) {
            node.children = child_ids;
        }
    }
    if let Some(attached) = attached {
        overlay::attach(tree, id, *attached);
    }
    id
}

/// Stores a property, now and, for closures, again whenever the signals they read change.
pub(super) fn bind<T: 'static>(
    tree: &Shared,
    id: ElementId,
    prop: Prop<T>,
    apply: fn(&mut Node, T) -> Change,
) {
    match prop {
        Prop::Static(value) => tree.borrow_mut().apply(id, value, apply),
        Prop::Dynamic(compute) => {
            let tree: Weak<_> = Rc::downgrade(tree);
            effect(move || {
                // Computed before borrowing the tree, so the closure may read anything.
                let value = compute();
                if let Some(tree) = tree.upgrade() {
                    tree.borrow_mut().apply(id, value, apply);
                    settle(&tree);
                }
            });
        }
    }
}

/// Stores whether the element is disabled, reports it to its interaction handle, and moves
/// focus out of it when it becomes disabled.
fn bind_disabled(tree: &Shared, id: ElementId, prop: Prop<bool>) {
    fn store(tree: &Shared, id: ElementId, disabled: bool) {
        let mut inner = tree.borrow_mut();
        inner.apply(id, disabled, |node, value| {
            node.disabled = value;
            Change::Paint
        });
        inner.refresh_disabled(id);
        let captor_disabled = matches!(
            inner.drag,
            Some(Drag::Capture { id: captor }) if inner.is_disabled(captor)
        );
        let focus_inside = inner
            .focused
            .is_some_and(|focused| inner.ancestors(focused).contains(&id));
        drop(inner);
        if captor_disabled {
            cancel_capture(tree);
        }
        if disabled && focus_inside {
            set_focus(tree, None, false);
        }
        settle(tree);
    }
    match prop {
        Prop::Static(disabled) => store(tree, id, disabled),
        Prop::Dynamic(compute) => {
            let weak: Weak<_> = Rc::downgrade(tree);
            effect(move || {
                let disabled = compute();
                if let Some(tree) = weak.upgrade() {
                    store(&tree, id, disabled);
                }
            });
        }
    }
}

/// Moves focus when the application calls [`FocusHandle::focus`] or
/// [`FocusHandle::blur`](crate::FocusHandle::blur).
fn watch_focus_requests(tree: &Shared, id: ElementId, handle: crate::FocusHandle) {
    let weak = Rc::downgrade(tree);
    effect(move || {
        let request = handle.request.get();
        if request == FocusRequest::None {
            return;
        }
        handle.request.set(FocusRequest::None);
        let Some(tree) = weak.upgrade() else { return };
        match request {
            FocusRequest::Focus => set_focus(&tree, Some(id), true),
            FocusRequest::Blur => {
                if tree.borrow().focused == Some(id) {
                    set_focus(&tree, None, false);
                }
            }
            FocusRequest::None => {}
        }
    });
}

/// Removes an element and everything inside it from the tree.
pub(crate) fn remove_subtree(tree: &Shared, id: ElementId) {
    let mut inner = tree.borrow_mut();
    let parent = inner.nodes.get(id).and_then(|node| node.parent);
    let mut stack = vec![id];
    let mut removed = Vec::new();
    loop {
        let Some(current) = stack.pop() else {
            // What floats from a removed element goes with it.
            let orphans: Vec<ElementId> = inner
                .overlays
                .iter()
                .copied()
                .chain(inner.closing.iter().map(|closing| closing.id))
                .filter(|overlay| !removed.contains(overlay))
                .filter(|overlay| {
                    inner
                        .nodes
                        .get(*overlay)
                        .and_then(|node| node.parent)
                        .is_some_and(|owner| removed.contains(&owner))
                })
                .collect();
            if orphans.is_empty() {
                break;
            }
            stack.extend(orphans);
            continue;
        };
        if let Some(node) = inner.nodes.remove(current) {
            stack.extend(node.children.iter().copied());
            inner.layout.remove(current);
            if let Some(handle) = node.focus.handle
                && inner.focused == Some(current)
            {
                inner.defer(set_later(handle.state, FocusState::default()));
            }
            if let Some(element_ref) = node.element_ref
                && element_ref.id.is_alive()
                && element_ref.id.get_untracked() == Some(current)
            {
                inner.defer(set_later(element_ref.id, None));
            }
            removed.push(current);
        }
    }
    if let Some(parent) = parent {
        let remaining = inner.nodes.get_mut(parent).map(|node| {
            node.children.retain(|child| *child != id);
            node.children.clone()
        });
        if let Some(remaining) = remaining {
            inner.layout.set_children(parent, &remaining);
        }
    }
    inner.overlays.retain(|overlay| !removed.contains(overlay));
    let (gone, closing): (Vec<_>, Vec<_>) = std::mem::take(&mut inner.closing)
        .into_iter()
        .partition(|closing| removed.contains(&closing.id));
    inner.closing = closing;
    inner.tracks.retain(|track| !removed.contains(&track.id));
    inner.sync_root_children();
    inner.hovered.retain(|hovered| !removed.contains(hovered));
    inner
        .pressed_chain
        .retain(|pressed| !removed.contains(pressed));
    if inner
        .pressed
        .is_some_and(|pressed| removed.contains(&pressed))
    {
        inner.pressed = None;
    }
    if inner
        .focused
        .is_some_and(|focused| removed.contains(&focused))
    {
        inner.focused = None;
        inner.focus_visible = false;
    }
    let drag_removed = match inner.drag {
        Some(Drag::Capture { id }) => removed.contains(&id),
        Some(Drag::Select { editor, .. }) => removed.contains(&editor),
        Some(Drag::Thumb { scroll, .. }) => removed.contains(&scroll),
        None => false,
    };
    if drag_removed {
        inner.drag = None;
    }
    if inner
        .reveal_caret
        .is_some_and(|editor| removed.contains(&editor))
    {
        inner.reveal_caret = None;
    }
    inner.needs_layout = true;
    drop(inner);
    // After the tree is released: cleanups may use it.
    for closing in gone {
        closing.scope.dispose();
    }
}

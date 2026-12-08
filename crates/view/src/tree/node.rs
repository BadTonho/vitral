//! The elements of a live tree and the state the tree keeps between events.

use super::{
    ElementId, ViewError,
    animation::{Closing, Track},
    overlay::OverlayState,
};
use crate::{
    action::Keymap,
    animation::Timeline,
    builder::{
        DragHandlers, Fit, FocusOptions, Handlers, InputHandlers, ScrollAxes, TextHandler,
        TextStyleParts,
    },
    control::{ElementRef, SharedControl},
    event::{CursorIcon, KeyEvent, Modifiers, MouseButton},
    handles::{Interaction, NativeBounds, NativeHostHandle, ScrollHandle, ScrollMetrics},
    semantics::{Role, SemanticData},
    services::{Clipboard, Clock},
};
use slotmap::SlotMap;
use std::{cell::RefCell, rc::Rc, time::Duration};
use vitral_animation::Transition;
use vitral_core::{Bitmap, Color, ImageFilter, Outline, Point, Shadow, Size};
use vitral_layout::{Display, LayoutStyle, LayoutTree};
use vitral_reactive::Signal;
#[cfg(feature = "svg")]
use vitral_render::Svg;
use vitral_render::{BoxPaint, CanvasDrawing, GpuSurface};
use vitral_text::{EditBuffer, TextStyle, TextSystem};
use vitral_theme::{InteractionState, Material, Theme};

pub(crate) type Shared = Rc<RefCell<Inner>>;
pub(crate) type SharedTextHandler = Rc<RefCell<TextHandler>>;
pub(crate) type Task = Box<dyn FnOnce()>;

/// An editable text element.
pub(crate) struct EditorState {
    pub buffer: EditBuffer,
    pub value: Signal<String>,
    /// The resolved text style of the element.
    pub style: TextStyle,
    pub read_only: bool,
    pub placeholder: String,
    /// Shared so it can be called after the tree is released.
    pub on_change: Option<SharedTextHandler>,
    pub on_submit: Option<TextHandler>,
    /// The horizontal position kept while moving up and down through lines.
    pub preferred_x: Option<f32>,
    /// How far a single line is scrolled to keep the caret visible.
    pub scroll_x: f32,
    /// When the caret last moved; it stays visible for a blink period after that.
    pub activity: Duration,
}

/// An image element.
pub(crate) struct ImageState {
    /// `None` only while the element is being built.
    pub bitmap: Option<Bitmap>,
    pub fit: Fit,
    pub density: f32,
    pub filter: ImageFilter,
    pub tint: Color,
}

impl ImageState {
    /// The image's size in logical pixels.
    pub fn natural_size(&self) -> Size {
        self.bitmap.as_ref().map_or(Size::default(), |bitmap| {
            Size::new(
                bitmap.width() as f32 / self.density,
                bitmap.height() as f32 / self.density,
            )
        })
    }

    /// The size for layout: the natural one, or, when one side is already decided, the
    /// other side keeping the image's shape. It is made narrower to fit the room offered.
    pub fn measure(&self, width: Option<f32>, height: Option<f32>, max_width: Option<f32>) -> Size {
        let natural = self.natural_size();
        if natural.is_empty() {
            return natural;
        }
        let ratio = natural.width / natural.height;
        match (width, height) {
            (Some(width), Some(height)) => Size::new(width, height),
            (Some(width), None) => Size::new(width, width / ratio),
            (None, Some(height)) => Size::new(height * ratio, height),
            (None, None) => {
                let width = max_width
                    .filter(|max| *max > 0.0)
                    .map_or(natural.width, |max| natural.width.min(max));
                Size::new(width, width / ratio)
            }
        }
    }
}

/// An SVG element.
#[cfg(feature = "svg")]
pub(crate) struct SvgState {
    pub svg: Option<Svg>,
    pub fit: Fit,
    pub tint: Color,
}

#[cfg(feature = "svg")]
impl SvgState {
    pub fn natural_size(&self) -> Size {
        self.svg.as_ref().map_or(Size::default(), Svg::size)
    }

    pub fn measure(&self, width: Option<f32>, height: Option<f32>, max_width: Option<f32>) -> Size {
        let natural = self.natural_size();
        if natural.is_empty() {
            return natural;
        }
        let ratio = natural.width / natural.height;
        match (width, height) {
            (Some(width), Some(height)) => Size::new(width, height),
            (Some(width), None) => Size::new(width, width / ratio),
            (None, Some(height)) => Size::new(height * ratio, height),
            (None, None) => {
                let width = max_width
                    .filter(|max| *max > 0.0)
                    .map_or(natural.width, |max| natural.width.min(max));
                Size::new(width, width / ratio)
            }
        }
    }
}

/// A reactive 2D vector canvas element.
pub(crate) struct CanvasState {
    pub size: Signal<Size>,
    pub drawing: CanvasDrawing,
}

/// An application-owned `wgpu` surface element.
pub(crate) struct SurfaceState {
    pub surface: GpuSurface,
    pub continuous: bool,
}

pub(crate) enum NodeKind {
    Container,
    Text {
        content: String,
    },
    Stroke {
        points: [Point; 3],
        width: f32,
    },
    Image(Box<ImageState>),
    #[cfg(feature = "svg")]
    Svg(Box<SvgState>),
    Canvas(Box<CanvasState>),
    Surface(Box<SurfaceState>),
    NativeHost(NativeHostHandle),
    Editor(Box<EditorState>),
}

/// A scroll container's handle and the values last reported to it.
pub(crate) struct ScrollNode {
    pub handle: ScrollHandle,
    pub axes: ScrollAxes,
    pub metrics: ScrollMetrics,
}

pub(crate) struct Node {
    pub kind: NodeKind,
    pub layout: LayoutStyle,
    pub hidden: bool,
    pub disabled: bool,
    pub paint: BoxPaint,
    /// A translucent material is drawn in place of the background.
    pub material: Option<Material>,
    pub shadow: Option<Shadow>,
    pub outline: Option<Outline>,
    pub opacity: f32,
    /// How far the element is drawn from where it is laid out.
    pub offset: Point,
    /// How its properties move to new values.
    pub transition: Option<Transition>,
    /// The color of this element's text, passed on to the elements inside it.
    pub color: Option<Color>,
    /// What the style of this element's text is made of.
    pub text_parts: TextStyleParts,
    /// The resolved style, which the elements inside inherit.
    pub text_style: TextStyle,
    pub clip: bool,
    pub cursor: Option<CursorIcon>,
    pub parent: Option<ElementId>,
    pub children: Vec<ElementId>,
    pub handlers: Handlers,
    pub drag: DragHandlers,
    pub input: InputHandlers,
    pub bindings: Vec<crate::action::KeyBinding>,
    pub focus: FocusOptions,
    pub group_current: bool,
    pub control: Option<SharedControl>,
    pub element_ref: Option<ElementRef>,
    pub interaction: Option<Interaction>,
    pub semantic_role: Option<Role>,
    pub semantics: SemanticData,
    pub semantics_hidden: bool,
    /// The pointer passes through the node and its children.
    pub pointer_transparent: bool,
    pub scroll: Option<ScrollNode>,
    /// Set on the root of an open overlay.
    pub overlay: Option<OverlayState>,
}

impl Node {
    /// Whether the node's size comes from its content, measured by the text system.
    pub fn is_measured(&self) -> bool {
        #[cfg(feature = "svg")]
        if matches!(self.kind, NodeKind::Svg(_)) {
            return true;
        }
        matches!(
            self.kind,
            NodeKind::Text { .. } | NodeKind::Editor(_) | NodeKind::Image(_)
        )
    }

    /// The layout style with `hidden` applied.
    pub fn effective_layout(&self) -> LayoutStyle {
        let mut layout = self.layout.clone();
        if self.hidden {
            layout.display = Display::None;
        }
        layout
    }

    pub fn editor(&self) -> Option<&EditorState> {
        match &self.kind {
            NodeKind::Editor(editor) => Some(editor),
            _ => None,
        }
    }

    pub fn editor_mut(&mut self) -> Option<&mut EditorState> {
        match &mut self.kind {
            NodeKind::Editor(editor) => Some(editor),
            _ => None,
        }
    }
}

/// What a property change requires.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Paint,
    Layout,
    Measure,
    /// The text style changed, for the element and what inherits it.
    Restyle,
}

/// Recent presses, to count double and triple clicks.
#[derive(Clone, Copy, Default)]
pub(crate) struct ClickTracker {
    pub time: Duration,
    pub position: Point,
    pub button: Option<MouseButton>,
    pub count: u32,
}

/// How long and how far apart two presses may be to count as a double click.
pub(crate) const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
pub(crate) const DOUBLE_CLICK_DISTANCE: f32 = 4.0;

impl ClickTracker {
    pub fn press(&mut self, now: Duration, position: Point, button: MouseButton) -> u32 {
        let close = (position.x - self.position.x).abs() <= DOUBLE_CLICK_DISTANCE
            && (position.y - self.position.y).abs() <= DOUBLE_CLICK_DISTANCE;
        let repeated = self.button == Some(button)
            && now.saturating_sub(self.time) <= DOUBLE_CLICK_TIME
            && close;
        self.count = if repeated { self.count + 1 } else { 1 };
        self.time = now;
        self.position = position;
        self.button = Some(button);
        self.count
    }
}

/// What a held button is dragging.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Drag {
    /// A control that captured the pointer.
    Capture { id: ElementId },
    /// Selecting text in an editor, by grapheme, word (double click) or line (triple click),
    /// keeping the unit pressed first selected.
    Select {
        editor: ElementId,
        unit: SelectUnit,
        anchor: (usize, usize),
    },
    /// Moving a scrollbar thumb; `grab` is where the thumb was taken, from its start.
    Thumb {
        scroll: ElementId,
        vertical: bool,
        grab: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectUnit {
    Grapheme,
    Word,
    Paragraph,
}

pub(crate) struct Inner {
    pub nodes: SlotMap<ElementId, Node>,
    /// The roots of the open overlays, the topmost last.
    pub overlays: Vec<ElementId>,
    /// The overlays animating away.
    pub closing: Vec<Closing>,
    /// The element properties on their way to new values.
    pub tracks: Vec<Track>,
    pub timeline: Rc<Timeline>,
    /// The button whose release is ignored because its press only closed an overlay.
    pub swallowed: Option<MouseButton>,
    /// An element to scroll into view after the next layout.
    pub reveal_focus: Option<ElementId>,
    pub layout: LayoutTree<ElementId>,
    pub text: Rc<RefCell<TextSystem>>,
    pub root: Option<ElementId>,
    pub needs_layout: bool,
    pub needs_paint: bool,
    pub laid_out_size: Option<Size>,
    /// The element under the pointer and its ancestors, deepest first.
    pub hovered: Vec<ElementId>,
    /// The element the left button was pressed on for a click, until it is released.
    pub pressed: Option<ElementId>,
    /// The elements whose interaction shows them pressed.
    pub pressed_chain: Vec<ElementId>,
    pub focused: Option<ElementId>,
    pub focus_visible: bool,
    pub pointer: Point,
    /// The modifier keys held, as the platform last reported them.
    pub modifiers_held: Modifiers,
    pub clicks: ClickTracker,
    pub drag: Option<Drag>,
    pub dnd: Option<super::drag::DndState>,
    pub file_drag: super::drag::FileDragState,
    /// The keystrokes of a shortcut typed so far, such as the first half of Ctrl+K Ctrl+S.
    pub pending_chord: Vec<KeyEvent>,
    pub keymap: Keymap,
    pub defaults: Keymap,
    /// The key whose shortcut is being dispatched, passed to controls with their actions.
    pub shortcut_key: Option<KeyEvent>,
    pub theme: Theme,
    pub themes: crate::theming::ThemeContext,
    pub clock: Rc<dyn Clock>,
    pub clipboard: Rc<dyn Clipboard>,
    /// Work that changes signals or runs application code, done once the tree is released.
    pub deferred: Vec<Task>,
    /// What each native host was last told, to report only changes and to tell hosts that
    /// left the tree they are gone.
    pub native_hosts: Vec<(NativeHostHandle, NativeBounds)>,
    pub errors: Vec<ViewError>,
    /// A scroll offset changed since scroll containers were last synchronized.
    pub scroll_dirty: bool,
    /// An editor whose caret should be scrolled into view after the next layout.
    pub reveal_caret: Option<ElementId>,
}

impl Inner {
    pub fn defer(&mut self, task: impl FnOnce() + 'static) {
        self.deferred.push(Box::new(task));
    }

    /// Stores a property and records what it needs.
    pub fn apply<T>(&mut self, id: ElementId, value: T, apply: fn(&mut Node, T) -> Change) {
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        match apply(node, value) {
            Change::Paint => self.needs_paint = true,
            Change::Layout => {
                let (style, measured) = (node.effective_layout(), node.is_measured());
                self.layout.set_node(id, &style, measured);
                self.needs_layout = true;
            }
            Change::Measure => {
                self.layout.mark_dirty(id);
                self.needs_layout = true;
            }
            Change::Restyle => self.restyle(id),
        }
    }

    /// Resolves the text style of `id` and of everything that inherits it.
    pub fn restyle(&mut self, id: ElementId) {
        let inherited = self
            .nodes
            .get(id)
            .and_then(|node| node.parent)
            .and_then(|parent| self.nodes.get(parent))
            .map(|parent| parent.text_style.clone())
            .unwrap_or_default();
        let mut stack = vec![(id, inherited)];
        while let Some((current, inherited)) = stack.pop() {
            let Some(node) = self.nodes.get_mut(current) else {
                continue;
            };
            let resolved = node.text_parts.resolve(&inherited);
            node.text_style = resolved.clone();
            if let NodeKind::Editor(editor) = &mut node.kind {
                editor.style = resolved.clone();
            }
            stack.extend(node.children.iter().map(|child| (*child, resolved.clone())));
            if node.is_measured() {
                self.layout.mark_dirty(current);
                self.needs_layout = true;
            }
        }
        self.needs_paint = true;
    }

    /// `id` and its ancestors, from `id` up to the root.
    pub fn ancestors(&self, id: ElementId) -> Vec<ElementId> {
        let mut chain = Vec::new();
        let mut current = Some(id);
        while let Some(node_id) = current {
            let Some(node) = self.nodes.get(node_id) else {
                break;
            };
            chain.push(node_id);
            current = node.parent;
        }
        chain
    }

    /// Whether the element or one of its ancestors is disabled.
    pub fn is_disabled(&self, id: ElementId) -> bool {
        self.ancestors(id)
            .iter()
            .any(|ancestor| self.nodes.get(*ancestor).is_some_and(|node| node.disabled))
    }

    /// Shows no element pressed any more.
    pub fn release_pressed(&mut self) {
        for id in std::mem::take(&mut self.pressed_chain) {
            self.update_interaction(id, |state, value| state.pressed = value, false);
        }
    }

    /// Reports to the interaction handles of `id` and everything inside it whether they are
    /// disabled, by themselves or by an element around them.
    pub fn refresh_disabled(&mut self, id: ElementId) {
        let inherited = self
            .nodes
            .get(id)
            .and_then(|node| node.parent)
            .is_some_and(|parent| self.is_disabled(parent));
        let mut stack = vec![(id, inherited)];
        while let Some((current, inherited)) = stack.pop() {
            let Some(node) = self.nodes.get(current) else {
                continue;
            };
            let disabled = inherited || node.disabled;
            stack.extend(node.children.iter().map(|child| (*child, disabled)));
            self.update_interaction(current, |state, value| state.disabled = value, disabled);
        }
    }

    /// The view's top element and the internal root around it, which receive keys and
    /// actions when nothing has focus.
    fn top_chain(&self) -> Vec<ElementId> {
        let top = self
            .root
            .and_then(|root| self.nodes.get(root))
            .and_then(|root| root.children.first().copied());
        match top.or(self.root) {
            Some(top) => self.ancestors(top),
            None => Vec::new(),
        }
    }

    /// The chain that receives keyboard input: the focused element and its ancestors, or the
    /// view's top element.
    pub fn focus_chain(&self) -> Vec<ElementId> {
        match self.focused {
            Some(focused) if self.nodes.contains_key(focused) => self.ancestors(focused),
            _ => self.top_chain(),
        }
    }

    /// The chain that receives actions: the focused element and its ancestors, or, with
    /// nothing focused, the element under the pointer and its ancestors, or the view's top
    /// element.
    pub fn action_chain(&self) -> Vec<ElementId> {
        match self.focused {
            Some(focused) if self.nodes.contains_key(focused) => self.ancestors(focused),
            _ if !self.hovered.is_empty() => self.hovered.clone(),
            _ => self.top_chain(),
        }
    }

    /// Records the new interaction state of `id`, if it reports one.
    pub fn update_interaction(
        &mut self,
        id: ElementId,
        change: fn(&mut InteractionState, bool),
        value: bool,
    ) {
        let Some(interaction) = self.nodes.get(id).and_then(|node| node.interaction) else {
            return;
        };
        self.defer(move || {
            if interaction.state.is_alive() {
                let current = interaction.state.get_untracked();
                let mut next = current;
                change(&mut next, value);
                if next != current {
                    interaction.state.set(next);
                }
            }
        });
    }

    pub fn now(&self) -> Duration {
        self.clock.now()
    }
}

/// Runs the deferred work until none is left. The tree must not be borrowed.
pub(crate) fn settle(shared: &Shared) {
    // Each task may defer more; a generous limit stops a runaway loop instead of hanging.
    for _ in 0..1000 {
        let tasks = std::mem::take(&mut shared.borrow_mut().deferred);
        if tasks.is_empty() {
            return;
        }
        for task in tasks {
            task();
        }
    }
}

/// Takes a handler out of a node, calls it with the tree released, and puts it back unless the
/// handler replaced it. Returns whether the node had one.
pub(crate) fn with_handler<H: ?Sized>(
    shared: &Shared,
    id: ElementId,
    slot: fn(&mut Node) -> &mut Option<Box<H>>,
    call: impl FnOnce(&mut Box<H>),
) -> bool {
    let taken = shared
        .borrow_mut()
        .nodes
        .get_mut(id)
        .and_then(|node| slot(node).take());
    let Some(mut handler) = taken else {
        return false;
    };
    call(&mut handler);
    if let Some(node) = shared.borrow_mut().nodes.get_mut(id) {
        let slot = slot(node);
        if slot.is_none() {
            *slot = Some(handler);
        }
    }
    true
}

/// A closure that writes a signal later, if it still exists.
pub(crate) fn set_later<T: 'static>(signal: Signal<T>, value: T) -> impl FnOnce() + 'static {
    move || {
        if signal.is_alive() {
            signal.set(value);
        }
    }
}

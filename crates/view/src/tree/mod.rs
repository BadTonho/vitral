//! The live element tree: building, reactive updates, layout, painting and input.
//!
//! The tree is never borrowed while application code runs. Handlers are taken out of their
//! element before being called, effects borrow the tree only to store a value they have
//! already computed, and signal changes the tree makes itself are deferred until it is
//! released. This is what lets a click handler change a signal whose effects then update the
//! tree.
//!
//! The work is split by topic: `build.rs` (elements to nodes), `layout.rs`, `paint.rs`,
//! `pointer.rs`, `keyboard.rs` (keys, shortcuts and actions), `focus.rs` and `editor.rs`.

mod animation;
mod build;
mod control;
mod drag;
mod editor;
mod focus;
mod inspection;
mod keyboard;
mod layout;
mod native;
mod node;
mod overlay;
mod paint;
mod pointer;
mod semantics;

pub(crate) use build::{ChildSlot, ChildrenBuilder};
pub(crate) use control::{capture, focus_in_group, set_pressed};
pub(crate) use focus::set_focus;
pub use inspection::InspectionNode;
pub(crate) use node::Shared;

use crate::{
    action::Keymap,
    animation::{Timeline, TimelineContext},
    event::{CursorIcon, KeyEvent, Modifiers, MouseButton, ScrollDelta},
    overlay::DismissReason,
    semantics::{SemanticAction, SemanticTree},
    services::{
        Clipboard, ClipboardError, ClipboardHandle, Clock, MemoryClipboard, Services, SystemClock,
    },
    shortcut::{ParseShortcutError, Platform},
    theming::{ThemeChoice, ThemeContext},
    windows::{WindowContext, WindowHub, WindowKey},
};
use node::{ClickTracker, Inner, NodeKind, settle};
use slotmap::{SlotMap, new_key_type};
use std::{cell::RefCell, fmt, ops::Range, rc::Rc, time::Duration};
use vitral_core::{Point, Rect, Size};
use vitral_layout::{LayoutStyle, LayoutTree, Length};
use vitral_reactive::{Scope, Signal, effect, provide_context};
use vitral_render::{BoxPaint, Scene};
use vitral_text::{Selection, TextSystem};
use vitral_theme::{SystemPreferences, Theme};

new_key_type! {
    /// Identifies an element for as long as it is in the tree.
    pub struct ElementId;
}

impl ElementId {
    /// A number unique to this element among those of its tree, for APIs such as the
    /// system's accessibility interfaces. Never zero.
    pub fn as_u64(self) -> u64 {
        slotmap::Key::data(&self).as_ffi()
    }
}

/// Text shown by one element, with its position after layout. Editable text elements report
/// their content as shown, so passwords are hidden.
#[derive(Clone, Debug, PartialEq)]
pub struct TextInfo {
    pub id: ElementId,
    pub text: String,
    pub rect: Rect,
}

/// A problem the tree found that does not stop it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewError {
    /// A shortcut given to [`Element::bind`](crate::Element::bind) could not be parsed; the
    /// binding was skipped.
    Shortcut(ParseShortcutError),
    /// Copying or pasting failed.
    Clipboard(ClipboardError),
}

impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ViewError::Shortcut(error) => error.fmt(f),
            ViewError::Clipboard(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ViewError {}

/// What a tree gets from its surroundings. The defaults suit tests and simple uses: system
/// fonts, real time, an in-memory clipboard, default preferences, Vitral's theme following
/// them, and the current platform's keys.
pub struct TreeOptions {
    /// The fonts and shaping caches, shared with the renderer. Defaults to the system fonts.
    pub text: Option<Rc<RefCell<TextSystem>>>,
    pub clock: Option<Rc<dyn Clock>>,
    pub clipboard: Option<Rc<dyn Clipboard>>,
    /// The system preferences, kept up to date by the caller. Created with default values
    /// when absent.
    pub preferences: Option<Signal<SystemPreferences>>,
    pub theme: ThemeChoice,
    /// Bindings for the whole window, searched after those of elements.
    pub keymap: Keymap,
    /// Vitral's own keys (Tab, editing, scrolling). Defaults to
    /// [`Keymap::platform_defaults`] for `platform`.
    pub default_keymap: Option<Keymap>,
    pub platform: Platform,
    /// The application's windows and which of them this tree shows. Without it, the
    /// interface cannot open windows or file dialogs.
    pub window: Option<(WindowHub, WindowKey)>,
    /// Values for [`use_service`](crate::use_service), such as those added by platform
    /// extensions.
    pub services: Services,
}

impl Default for TreeOptions {
    fn default() -> Self {
        Self {
            text: None,
            clock: None,
            clipboard: None,
            preferences: None,
            theme: ThemeChoice::default(),
            keymap: Keymap::new(),
            default_keymap: None,
            platform: Platform::current(),
            window: None,
            services: Services::new(),
        }
    }
}

/// A built interface: elements, their layout, their reactive bindings and their input state.
///
/// Dropping the tree stops every effect and handler it created.
pub struct ViewTree {
    inner: Shared,
    scope: Scope,
}

impl ViewTree {
    /// Runs `view` once and builds its elements with default [`TreeOptions`]. Signals and
    /// effects it creates belong to the tree and stop when it is dropped.
    pub fn new<V: crate::View>(view: impl FnOnce() -> V) -> Self {
        Self::with_options(TreeOptions::default(), view)
    }

    /// Like [`ViewTree::new`], with the fonts, clock, clipboard, preferences, theme and keys
    /// given in `options`.
    pub fn with_options<V: crate::View>(options: TreeOptions, view: impl FnOnce() -> V) -> Self {
        let TreeOptions {
            text,
            clock,
            clipboard,
            preferences,
            theme,
            keymap,
            default_keymap,
            platform,
            window,
            services,
        } = options;
        let clipboard = clipboard.unwrap_or_else(|| Rc::new(MemoryClipboard::new()));
        let scope = Scope::new();
        let clock: Rc<dyn Clock> = clock.unwrap_or_else(|| Rc::new(SystemClock::new()));
        let timeline = Timeline::new(clock.clone());
        let (inner, root) = scope.run(|| {
            provide_context(TimelineContext(timeline.clone()));
            if let Some((hub, window)) = window {
                provide_context(WindowContext { hub, window });
            }
            let themes = ThemeContext::new(theme, preferences);
            provide_context(themes);
            provide_context(ClipboardHandle(clipboard.clone()));
            provide_context(services);
            let mut errors = Vec::new();
            errors.extend(keymap.errors.iter().cloned().map(ViewError::Shortcut));
            let inner: Shared = Rc::new(RefCell::new(Inner {
                nodes: SlotMap::with_key(),
                overlays: Vec::new(),
                closing: Vec::new(),
                tracks: Vec::new(),
                timeline: timeline.clone(),
                swallowed: None,
                reveal_focus: None,
                layout: LayoutTree::new(),
                text: text.unwrap_or_else(|| Rc::new(RefCell::new(TextSystem::new()))),
                root: None,
                needs_layout: true,
                needs_paint: true,
                laid_out_size: None,
                hovered: Vec::new(),
                pressed: None,
                pressed_chain: Vec::new(),
                focused: None,
                focus_visible: false,
                pointer: Point::default(),
                modifiers_held: Modifiers::NONE,
                clicks: ClickTracker::default(),
                drag: None,
                dnd: None,
                file_drag: drag::FileDragState::default(),
                pending_chord: Vec::new(),
                keymap,
                defaults: default_keymap.unwrap_or_else(|| Keymap::platform_defaults(platform)),
                shortcut_key: None,
                theme: themes.theme.get_untracked(),
                themes,
                clock,
                clipboard,
                deferred: Vec::new(),
                native_hosts: Vec::new(),
                errors,
                scroll_dirty: false,
                reveal_caret: None,
            }));
            // Everything painted with theme colors is repainted when the theme changes.
            let weak = Rc::downgrade(&inner);
            effect(move || {
                let theme = themes.theme.get();
                if let Some(inner) = weak.upgrade() {
                    let mut inner = inner.borrow_mut();
                    // Without motion, the theme's own transitions take no time.
                    inner.timeline.reduced.set(theme.motion.normal.is_zero());
                    inner.theme = theme;
                    inner.needs_paint = true;
                    // Text sizes and fonts may have changed with it.
                    inner.needs_layout = true;
                    let ids: Vec<ElementId> = inner
                        .nodes
                        .iter()
                        .filter(|(_, node)| node.is_measured())
                        .map(|(id, _)| id)
                        .collect();
                    for id in ids {
                        inner.layout.mark_dirty(id);
                    }
                }
            });
            // An internal root fills the window; the view is its only child.
            let fill = LayoutStyle {
                width: Length::Percent(1.0),
                height: Length::Percent(1.0),
                ..LayoutStyle::column()
            };
            // The view never grows past the window, even when its content, such as a long
            // scrolling list, is taller: its minimum size comes from the window, not the
            // content.
            let mut top = view().into_element();
            if top.layout.min_width == Length::Auto {
                top.layout.min_width = Length::Px(0.0);
            }
            if top.layout.min_height == Length::Auto {
                top.layout.min_height = Length::Px(0.0);
            }
            let root = crate::container(top).layout(fill);
            let root = build::build(&inner, root, None);
            (inner, root)
        });
        {
            let mut inner = inner.borrow_mut();
            inner.root = Some(root);
            // Overlays open from the start join the window now that it exists.
            inner.sync_root_children();
        }
        settle(&inner);
        Self { inner, scope }
    }

    /// Whether something changed since the last [`ViewTree::frame`].
    pub fn needs_frame(&self) -> bool {
        let inner = self.inner.borrow();
        inner.needs_layout
            || inner.needs_paint
            || !inner.tracks.is_empty()
            || inner.timeline.is_due()
            || inner.has_continuous_surface()
    }

    /// Lays out the tree in a window of `size` logical pixels, if anything changed.
    pub fn layout(&self, size: Size) {
        layout::update(&self.inner, size);
    }

    /// Lays out the tree and lists what to draw.
    pub fn frame(&self, size: Size) -> Scene {
        layout::update(&self.inner, size);
        let mut inner = self.inner.borrow_mut();
        let mut scene = Scene::new();
        if let Some(root) = inner.root {
            inner.paint(root, None, &mut scene);
        }
        for overlay in inner.painted_overlays() {
            if inner.is_overlay_shown(overlay) {
                if let Some(scrim) = inner.scrim_of(overlay) {
                    scene.draw_box(
                        Rect::new(0.0, 0.0, size.width, size.height),
                        BoxPaint {
                            background: scrim,
                            ..BoxPaint::default()
                        },
                    );
                }
                let color = inner.inherited_color(overlay);
                inner.paint(overlay, color, &mut scene);
            }
        }
        drag::paint_preview(&inner, &mut scene);
        inner.needs_paint = false;
        inner.report_native_hosts(&scene);
        drop(inner);
        settle(&self.inner);
        scene
    }

    /// The fonts and caches the tree shapes text with.
    pub fn text_system(&self) -> Rc<RefCell<TextSystem>> {
        self.inner.borrow().text.clone()
    }

    /// The theme in use.
    pub fn theme(&self) -> Theme {
        self.inner.borrow().theme.clone()
    }

    /// The window's theme choice; setting it switches theme at run time.
    pub fn theme_choice(&self) -> Signal<ThemeChoice> {
        self.inner.borrow().themes.choice
    }

    /// The system preferences the theme follows.
    pub fn preferences(&self) -> Signal<SystemPreferences> {
        self.inner.borrow().themes.preferences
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
            collect_texts(&inner, root, &mut out);
        }
        for &overlay in &inner.overlays {
            if inner.is_overlay_shown(overlay) {
                collect_texts(&inner, overlay, &mut out);
            }
        }
        out
    }

    /// Whether the pointer is over the element or one of its children.
    pub fn is_hovered(&self, id: ElementId) -> bool {
        self.inner.borrow().hovered.contains(&id)
    }

    /// The number of elements in the tree, including the internal root.
    pub fn element_count(&self) -> usize {
        self.inner.borrow().nodes.len()
    }

    // ---- pointer ------------------------------------------------------------------------

    /// The modifier keys now held, as the platform reports them. Used by Shift+click and
    /// Shift+wheel.
    pub fn set_modifiers(&self, modifiers: Modifiers) {
        self.inner.borrow_mut().modifiers_held = modifiers;
    }

    /// The pointer moved to `position` in the window.
    pub fn pointer_moved(&self, position: Point) {
        pointer::moved(&self.inner, position);
    }

    /// A button was pressed at `position`.
    pub fn pointer_pressed(&self, position: Point, button: MouseButton) {
        let modifiers = self.inner.borrow().modifiers_held;
        pointer::pressed(&self.inner, position, button, modifiers);
    }

    /// A button was released at `position`. If it was pressed over an element with a click
    /// handler and released over that same element, the element is clicked.
    pub fn pointer_released(&self, position: Point, button: MouseButton) {
        pointer::released(&self.inner, position, button);
    }

    /// The pointer left the window. A held button is not given up: the platform still
    /// reports its release.
    pub fn pointer_left(&self, position: Point) {
        pointer::left(&self.inner, position);
    }

    /// The window stopped receiving the pointer while a button was held, for example
    /// because another window took focus: presses and drags end without clicking anything.
    pub fn pointer_cancel(&self) {
        pointer::cancel(&self.inner);
    }

    /// The window stopped being the active one: presses and drags end, and what closes
    /// when the window is left, closes.
    pub fn window_focus_lost(&self) {
        self.pointer_cancel();
        drag::files_hover_cancelled(&self.inner);
        overlay::dismiss_all(&self.inner, DismissReason::WindowFocusLost);
        settle(&self.inner);
    }

    /// Files from the operating system are hovering over the window at `position`.
    pub fn files_hovered(&self, position: Point, paths: Vec<std::path::PathBuf>) {
        drag::files_hovered(&self.inner, position, paths);
    }

    /// Files from the operating system were dropped onto the window at `position`.
    pub fn files_dropped(&self, position: Point, paths: Vec<std::path::PathBuf>) {
        drag::files_dropped(&self.inner, position, paths);
    }

    /// An operating system file drag left the window or was cancelled.
    pub fn files_hover_cancelled(&self) {
        drag::files_hover_cancelled(&self.inner);
    }

    /// The wheel or touchpad scrolled over `position`. Returns whether something scrolled.
    pub fn wheel(&self, position: Point, delta: ScrollDelta) -> bool {
        let modifiers = self.inner.borrow().modifiers_held;
        pointer::wheel(&self.inner, position, delta, modifiers)
    }

    /// The shape the mouse pointer should have now.
    pub fn cursor_icon(&self) -> CursorIcon {
        self.inner.borrow().cursor_icon()
    }

    // ---- keyboard -----------------------------------------------------------------------

    /// A key was pressed. Returns whether an element, a shortcut or text input used it.
    pub fn key_down(&self, event: &KeyEvent) -> bool {
        let used = keyboard::key_down(&self.inner, event);
        settle(&self.inner);
        used
    }

    /// A key was released. Returns whether a handler used it.
    pub fn key_up(&self, event: &KeyEvent) -> bool {
        keyboard::key_up(&self.inner, event)
    }

    /// An input method shows `text` being composed, with its own caret or highlight at
    /// `cursor` (byte offsets into `text`). Empty text ends the composition.
    pub fn ime_preedit(&self, text: &str, cursor: Option<Range<usize>>) {
        keyboard::ime_preedit(&self.inner, text, cursor);
    }

    /// An input method finished composing `text`.
    pub fn ime_commit(&self, text: &str) {
        keyboard::ime_commit(&self.inner, text);
    }

    /// Whether the focused element takes text, so the platform should turn its input method
    /// on.
    pub fn ime_allowed(&self) -> bool {
        let inner = self.inner.borrow();
        inner
            .focused
            .and_then(|id| inner.nodes.get(id))
            .is_some_and(|node| match &node.kind {
                NodeKind::Editor(editor) => !editor.read_only,
                _ => node.input.text_input.is_some(),
            })
    }

    /// Whether the focused element is a password field, so the platform can tell the input
    /// method.
    pub fn ime_is_password(&self) -> bool {
        let inner = self.inner.borrow();
        inner
            .focused
            .and_then(|id| inner.nodes.get(id))
            .and_then(|node| node.editor())
            .is_some_and(|editor| editor.buffer.is_masked())
    }

    /// Where the caret of the focused editor is, in window coordinates, so the platform can
    /// place the input method's candidate window next to it.
    pub fn ime_cursor_area(&self) -> Option<Rect> {
        let (rect, area) = {
            let inner = self.inner.borrow();
            let focused = inner.focused?;
            let node = inner.nodes.get(focused)?;
            if let NodeKind::Editor(_) = node.kind {
                return editor::caret_rect(&inner, focused);
            }
            (inner.layout.rect(focused)?, node.input.ime_area.clone())
        };
        // Called with the tree free, as the application's code may read anything.
        let Some(area) = area.and_then(|area| area()) else {
            return Some(rect);
        };
        Some(Rect::new(
            rect.origin.x + area.origin.x,
            rect.origin.y + area.origin.y,
            area.size.width,
            area.size.height,
        ))
    }

    /// Sends `action` from the focused element, or the element under the pointer when
    /// nothing has focus, up to the root. Returns whether an element handled it.
    pub fn dispatch<A: 'static>(&self, action: A) -> bool {
        let action: crate::action::AnyAction = Rc::new(action);
        let handled = keyboard::dispatch(&self.inner, &action);
        settle(&self.inner);
        handled
    }

    // ---- focus --------------------------------------------------------------------------

    /// The element with keyboard focus.
    pub fn focused(&self) -> Option<ElementId> {
        self.inner.borrow().focused
    }

    /// Whether the focus came from the keyboard, so a focus ring should show.
    pub fn is_focus_visible(&self) -> bool {
        self.inner.borrow().focus_visible
    }

    /// Moves focus to `id`, as the keyboard would, or removes it with `None`.
    pub fn set_focus(&self, id: Option<ElementId>) {
        focus::set_focus(&self.inner, id, id.is_some());
    }

    // ---- accessibility ------------------------------------------------------------------

    /// What assistive technologies see, from the last layout.
    pub fn semantics(&self) -> SemanticTree {
        self.inner.borrow().semantic_tree()
    }

    /// Does what an assistive technology asks of an element. Returns false for elements
    /// that are gone, hidden or disabled, and for actions the element does not support.
    pub fn perform_semantic_action(&self, id: ElementId, action: &SemanticAction) -> bool {
        let handled = semantics::perform(&self.inner, id, action);
        settle(&self.inner);
        handled
    }

    // ---- editors and scrolling ------------------------------------------------------------

    /// The content and selection of an editable text element.
    pub fn editor_state(&self, id: ElementId) -> Option<(String, Selection)> {
        let inner = self.inner.borrow();
        let editor = inner.nodes.get(id)?.editor()?;
        Some((editor.buffer.text().to_owned(), editor.buffer.selection()))
    }

    /// A scroll container's current offset.
    pub fn scroll_offset(&self, id: ElementId) -> Point {
        self.inner.borrow().layout.scroll_offset(id)
    }

    /// Whether something is moving, so frames keep coming until it arrives.
    pub fn is_animating(&self) -> bool {
        self.inner.borrow().is_animating()
    }

    /// How long until the window must be drawn again although nothing changed: the next
    /// frame of an animation, a timer or the next blink of the caret. `None` when nothing
    /// is waiting.
    pub fn next_deadline(&self) -> Option<Duration> {
        let inner = self.inner.borrow();
        let continuous = inner.has_continuous_surface();
        let moving = if inner.tracks.is_empty() && !continuous {
            inner.timeline.next_deadline()
        } else {
            let frame = crate::animation::FRAME_INTERVAL;
            Some(
                inner
                    .timeline
                    .next_deadline()
                    .map_or(frame, |next| next.min(frame)),
            )
        };
        match (moving, inner.next_blink()) {
            (Some(moving), Some(blink)) => Some(moving.min(blink)),
            (moving, blink) => moving.or(blink),
        }
    }

    /// Takes the problems found since the last call, such as shortcuts that could not be
    /// parsed or clipboard failures.
    pub fn take_errors(&self) -> Vec<ViewError> {
        std::mem::take(&mut self.inner.borrow_mut().errors)
    }
}

impl Inner {
    /// Whether any visible `gpu_surface` asks for continuous frame redraws.
    fn has_continuous_surface(&self) -> bool {
        self.nodes.values().any(|node| {
            !node.hidden
                && matches!(
                    &node.kind,
                    NodeKind::Surface(state) if state.continuous
                )
        })
    }

    /// How long until the caret of the focused editor changes.
    fn next_blink(&self) -> Option<Duration> {
        let inner = self;
        let blink = inner.theme.motion.caret_blink;
        if blink.is_zero() {
            return None;
        }
        let editor = inner
            .focused
            .and_then(|id| inner.nodes.get(id))
            .and_then(|node| node.editor())
            .filter(|editor| !editor.read_only)?;
        let elapsed = inner.now().saturating_sub(editor.activity);
        let into_phase = Duration::from_nanos(
            (elapsed.as_nanos() % blink.as_nanos().max(1))
                .try_into()
                .unwrap_or(0),
        );
        Some(blink - into_phase)
    }
}

fn collect_texts(inner: &Inner, id: ElementId, out: &mut Vec<TextInfo>) {
    let Some(node) = inner.nodes.get(id) else {
        return;
    };
    if node.hidden {
        return;
    }
    let content = match &node.kind {
        NodeKind::Text { content, .. } => Some(content.clone()),
        NodeKind::Editor(editor) => Some(editor.buffer.shown_text()),
        NodeKind::Container
        | NodeKind::Stroke { .. }
        | NodeKind::Image(_)
        | NodeKind::Canvas(_)
        | NodeKind::Surface(_)
        | NodeKind::NativeHost(_) => None,
        #[cfg(feature = "svg")]
        NodeKind::Svg(_) => None,
    };
    if let (Some(text), Some(rect)) = (content, inner.layout.rect(id)) {
        out.push(TextInfo { id, text, rect });
    }
    for &child in &node.children {
        collect_texts(inner, child, out);
    }
}

impl Drop for ViewTree {
    fn drop(&mut self) {
        self.scope.dispose();
        let timeline = self.inner.borrow().timeline.clone();
        timeline.clear();
    }
}

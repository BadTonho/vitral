//! Behavior attached to an element: what buttons, sliders and other components are made of.
//!
//! A [`Control`] lives in a slot of its own, apart from the handlers an application sets with
//! methods such as [`Element::on_click`](crate::Element::on_click), so neither replaces the
//! other. It receives presses and drags, with pointer capture when it asks for it, the
//! [`ControlAction`]s its keys are bound to, typed text and focus changes.
//!
//! A control is shared and takes `&self`, so it can move focus from one of its own methods
//! and be called again while that call is still running; it keeps its state in signals or
//! cells. When a method calls application code, it must update its own state first: that code
//! may remove the element and dispose its signals.

use crate::{
    event::{KeyEvent, PointerEvent, Propagation},
    semantics::SemanticAction,
    tree::{self, ElementId, Shared},
};
use std::{rc::Rc, time::Duration};
use vitral_core::Rect;
use vitral_reactive::{Signal, signal};

/// What the keys of components do. Apps can bind other keys to them with a
/// [`Keymap`](crate::Keymap), like any action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ControlAction {
    /// Activate on release, as Space does on a button.
    Press,
    /// Activate at once, as Enter does on a button.
    Confirm,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    /// Show the choices of a control that has them.
    Open,
    /// Give up what is in progress, such as a press, an edit or an open list.
    Cancel,
    /// Show the commands for what has focus. Elements with
    /// [`Element::on_context_menu`](crate::Element::on_context_menu) answer it.
    ContextMenu,
}

/// Something that happened to a control.
#[derive(Debug)]
#[non_exhaustive]
pub enum ControlEvent<'a> {
    /// The left button was pressed over the element or inside it. Returning
    /// [`Propagation::Stop`] keeps the controls around it from receiving the press.
    PointerDown(&'a PointerEvent),
    /// The pointer moved while the control holds it with
    /// [`ControlCx::capture_pointer`], wherever it is.
    PointerDrag(&'a PointerEvent),
    /// The captured pointer was released; `inside` tells whether over the element.
    PointerUp {
        event: &'a PointerEvent,
        inside: bool,
    },
    /// The capture ended without a release, for example because the window lost focus.
    PointerCancel,
    /// The pointer came over the element or inside it. Disabled elements do not receive it.
    PointerEnter,
    /// The element was clicked. Sent to controls whose [`Control::is_clickable`] is true,
    /// before the application's click handler.
    Click,
    /// An action reached the element, from a key bound to it or from code. `key` is the key
    /// that triggered it, if one did. A control that only acts when it has focus itself
    /// checks [`ControlCx::is_target`].
    Command {
        action: ControlAction,
        key: Option<&'a KeyEvent>,
    },
    /// A key was released while the element has focus.
    KeyUp(&'a KeyEvent),
    /// Text was typed while the element has focus and no shortcut used the key.
    Text(&'a str),
    /// The element gained or lost focus.
    Focus(bool),
    /// Focus was moved to the element from another one in its focus group with
    /// [`ControlCx::focus_in_group`].
    GroupFocus,
    /// An assistive technology asks for something the tree does not do by itself, such as
    /// stepping a value.
    Assistive(&'a SemanticAction),
}

/// The behavior of an element. Attach it with [`Element::control`](crate::Element::control).
pub trait Control: 'static {
    /// Handles an event. [`Propagation::Stop`] means the control used it.
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation;

    /// Whether a click on the element or inside it belongs to this control.
    fn is_clickable(&self) -> bool {
        false
    }

    /// Whether the control, attached to a single-line editable text element, takes the keys
    /// that move up and down instead of letting the editor use them.
    fn claims_vertical_keys(&self) -> bool {
        false
    }
}

/// A step through the elements of a focus group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupStep {
    /// The element before the focused one, wrapping around to the last.
    Previous,
    /// The element after the focused one, wrapping around to the first.
    Next,
    First,
    Last,
}

/// What a control can ask of the tree while handling an event.
pub struct ControlCx<'a> {
    pub(crate) tree: &'a Shared,
    pub(crate) id: ElementId,
}

impl ControlCx<'_> {
    /// The element the control is attached to.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// The element's rectangle from the last layout, in window coordinates.
    pub fn rect(&self) -> Option<Rect> {
        self.tree.borrow().layout.rect(self.id)
    }

    /// The rectangle of another element, if it is in the tree.
    pub fn rect_of(&self, element: ElementRef) -> Option<Rect> {
        let id = element.get_untracked()?;
        self.tree.borrow().layout.rect(id)
    }

    /// The time since an arbitrary start, from the tree's clock, for what depends on how
    /// quickly input comes.
    pub fn now(&self) -> Duration {
        self.tree.borrow().now()
    }

    /// Whether the element itself has focus, rather than something inside it.
    pub fn is_target(&self) -> bool {
        self.tree.borrow().focused == Some(self.id)
    }

    /// Whether the element or one around it is disabled.
    pub fn is_disabled(&self) -> bool {
        self.tree.borrow().is_disabled(self.id)
    }

    /// While the left button is held, sends the pointer to this control wherever it goes,
    /// until the release. Call it from [`ControlEvent::PointerDown`].
    pub fn capture_pointer(&mut self) {
        tree::capture(self.tree, self.id);
    }

    /// Shows the element as pressed or not, for presses made with the keyboard.
    pub fn set_pressed(&mut self, pressed: bool) {
        tree::set_pressed(self.tree, self.id, pressed);
    }

    /// Gives the element focus. `visible` shows its focus ring, as the keyboard would.
    pub fn focus(&mut self, visible: bool) {
        tree::set_focus(self.tree, Some(self.id), visible);
    }

    /// Gives another element focus.
    pub fn focus_element(&mut self, element: ElementRef, visible: bool) {
        if let Some(id) = element.get_untracked() {
            tree::set_focus(self.tree, Some(id), visible);
        }
    }

    /// Moves focus through the [focus group](crate::Element::focus_group) around the
    /// element, skipping disabled and hidden members. The new element's control receives
    /// [`ControlEvent::GroupFocus`]. Returns it, or `None` when there is nowhere to go.
    pub fn focus_in_group(&mut self, step: GroupStep) -> Option<ElementId> {
        tree::focus_in_group(self.tree, self.id, step)
    }
}

/// A shared control, as the tree keeps it.
pub(crate) type SharedControl = Rc<dyn Control>;

/// A reference to an element, for reading where it is or moving focus to it: attach it with
/// [`Element::element_ref`](crate::Element::element_ref).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElementRef {
    pub(crate) id: Signal<Option<ElementId>>,
}

impl ElementRef {
    /// A reference owned by the scope that is running.
    pub fn new() -> Self {
        Self { id: signal(None) }
    }

    /// The element, once it is in the tree. Reactive.
    pub fn get(self) -> Option<ElementId> {
        self.id.get()
    }

    /// Like [`ElementRef::get`], without making the caller reactive.
    pub fn get_untracked(self) -> Option<ElementId> {
        self.id.get_untracked()
    }
}

impl Default for ElementRef {
    fn default() -> Self {
        Self::new()
    }
}

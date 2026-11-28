//! Builders that describe elements before they are added to a tree.
//!
//! The methods of [`Element`] are spread over files by topic: `layout.rs` (size, spacing,
//! placement, scrolling), `appearance.rs` (colors, borders, text style), `input.rs`
//! (pointer, keyboard, focus and actions) and `children.rs` (the element constructors and
//! the [`View`] and [`Children`] traits).

mod appearance;
mod children;
mod input;
mod layout;

pub use children::{
    Children, View, column, container, dynamic, empty, for_each, row, text, text_edit,
};
pub use layout::ScrollAxes;

use crate::{
    action::KeyBinding,
    event::{CursorIcon, KeyEvent, PointerEvent, Propagation},
    handles::{FocusHandle, Interaction, ScrollHandle},
    prop::Prop,
    shortcut::ParseShortcutError,
    tree::ChildrenBuilder,
};
use std::any::{Any, TypeId};
use vitral_core::{Border, Color, Corners, Shadow};
use vitral_layout::LayoutStyle;
use vitral_reactive::Signal;
use vitral_text::TextStyle;

pub(crate) type Handler = Box<dyn FnMut(&PointerEvent)>;
pub(crate) type KeyHandler = Box<dyn FnMut(&KeyEvent) -> Propagation>;
pub(crate) type ActionHandler = Box<dyn FnMut(&dyn Any)>;
pub(crate) type TextHandler = Box<dyn FnMut(&str)>;
pub(crate) type FocusChangeHandler = Box<dyn FnMut()>;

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

/// Keyboard, focus and action handlers of one element.
#[derive(Default)]
pub(crate) struct InputHandlers {
    pub key_down: Option<KeyHandler>,
    pub key_up: Option<KeyHandler>,
    pub text_input: Option<TextHandler>,
    pub focus: Option<FocusChangeHandler>,
    pub blur: Option<FocusChangeHandler>,
    pub actions: Vec<(TypeId, ActionHandler)>,
}

/// What the tree needs to build an editable text element.
pub(crate) struct EditorSpec {
    pub value: Signal<String>,
    pub multiline: bool,
    pub read_only: Option<Prop<bool>>,
    pub on_submit: Option<TextHandler>,
}

pub(crate) enum Kind {
    Container,
    Text(Prop<String>),
    Editor(EditorSpec),
    /// Children produced by a closure that runs again when the signals it reads change.
    Children(Box<dyn FnMut(&mut ChildrenBuilder)>),
}

/// How an element takes part in keyboard focus.
#[derive(Clone, Copy, Default)]
pub(crate) struct FocusOptions {
    pub focusable: bool,
    /// Whether Tab stops at the element; when false it is focused only by clicks or code.
    pub skip_tab: bool,
    pub trap: bool,
    pub handle: Option<FocusHandle>,
}

/// A description of one element and its children. Build it with [`container`], [`column`],
/// [`row`], [`text`] or [`text_edit`], style it with chained methods, and return it from a
/// view function.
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
    pub(crate) disabled: Option<Prop<bool>>,
    pub(crate) text_style: TextStyle,
    pub(crate) text_color: Option<Prop<Color>>,
    pub(crate) clip: bool,
    pub(crate) cursor: Option<CursorIcon>,
    pub(crate) scroll: Option<(ScrollHandle, ScrollAxes)>,
    pub(crate) focus: FocusOptions,
    pub(crate) interaction: Option<Interaction>,
    pub(crate) children: Vec<Element>,
    pub(crate) handlers: Handlers,
    pub(crate) input: InputHandlers,
    pub(crate) bindings: Vec<KeyBinding>,
    pub(crate) binding_errors: Vec<ParseShortcutError>,
}

impl Element {
    pub(crate) fn new(kind: Kind, layout: LayoutStyle, children: Vec<Element>) -> Self {
        Self {
            kind,
            layout,
            background: None,
            border: None,
            corners: None,
            shadow: None,
            hidden: None,
            disabled: None,
            text_style: TextStyle::default(),
            text_color: None,
            clip: false,
            cursor: None,
            scroll: None,
            focus: FocusOptions::default(),
            interaction: None,
            children,
            handlers: Handlers::default(),
            input: InputHandlers::default(),
            bindings: Vec::new(),
            binding_errors: Vec::new(),
        }
    }
}

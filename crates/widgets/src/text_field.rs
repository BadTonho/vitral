//! Text fields.

use crate::{
    common::{Callback, Common, ControlState},
    look::{SharedSkin, Skin, shared, use_look},
};
use std::rc::Rc;
use vitral_reactive::{Memo, Signal, memo, untrack};
use vitral_view::{
    Control, ControlCx, ControlEvent, Element, ElementRef, IntoProp, MouseButton, Prop,
    Propagation, Role, Semantics, View, row, text_edit,
};

/// What a text field's skin draws.
pub struct TextFieldParts {
    /// The editable text, ready to be placed inside a frame. It is what has focus.
    pub input: Element,
    /// The state of the whole field: hovered and disabled.
    pub state: ControlState,
    /// Whether the text has focus.
    pub focused: Memo<bool>,
    /// Whether the application marked the value as invalid.
    pub invalid: Memo<bool>,
    pub multiline: bool,
    /// Content before the text, such as an icon.
    pub leading: Vec<Element>,
    /// Content after the text, such as a unit or a button.
    pub trailing: Vec<Element>,
}

/// A single-line text field bound to `value`, framed by the look. It edits like
/// [`text_edit`], with the caret, selection, clipboard, undo and input methods. Name it with
/// [`TextField::accessible_label`] or [`TextField::labelled_by`]: a placeholder is a hint,
/// not a name.
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_widgets::text_field;
///
/// let email = signal(String::new());
/// let field = text_field(email)
///     .accessible_label("Email")
///     .placeholder("name@example.com")
///     .max_length(254);
/// ```
pub fn text_field(value: Signal<String>) -> TextField {
    TextField {
        input: Input::default(),
        value,
        multiline: false,
        leading: Vec::new(),
        trailing: Vec::new(),
        skin: None,
        common: Common::default(),
    }
}

/// Changes to the editable text, applied when the field is built.
#[derive(Default)]
pub(crate) struct Input {
    changes: Vec<Box<dyn FnOnce(Element) -> Element>>,
    pub invalid: Option<Box<dyn Fn() -> bool>>,
    pub read_only: Option<Rc<dyn Fn() -> bool>>,
}

impl Input {
    pub fn change(&mut self, change: impl FnOnce(Element) -> Element + 'static) {
        self.changes.push(Box::new(change));
    }

    pub fn set_read_only(&mut self, read_only: Prop<bool>) {
        self.read_only = Some(match read_only {
            Prop::Static(read_only) => Rc::new(move || read_only),
            Prop::Dynamic(read_only) => Rc::from(read_only),
        });
    }

    pub fn apply(&mut self, mut element: Element) -> Element {
        if let Some(read_only) = self.read_only.clone() {
            element = element.read_only(move || read_only());
        }
        std::mem::take(&mut self.changes)
            .into_iter()
            .fold(element, |element, change| change(element))
    }

    pub fn invalid(&mut self) -> Memo<bool> {
        let invalid = self.invalid.take();
        memo(move || invalid.as_ref().is_some_and(|invalid| invalid()))
    }
}

/// The methods fields share. The builder keeps an [`Input`] in a field named `input`.
macro_rules! input_methods {
    () => {
        /// A hint shown while the field is empty. It never becomes the value.
        pub fn placeholder(mut self, text: impl vitral_view::IntoText + 'static) -> Self {
            self.input.change(move |element| element.placeholder(text));
            self
        }

        /// Lets the text be selected and copied but not changed.
        pub fn read_only(mut self, read_only: impl vitral_view::IntoProp<bool>) -> Self {
            self.input.set_read_only(read_only.into_prop());
            self
        }

        /// Marks the value as invalid while `invalid` returns true. Show why in text
        /// beside the field, and pass the same text to
        /// `accessible_description`.
        pub fn invalid(mut self, invalid: impl Fn() -> bool + 'static) -> Self {
            self.input.invalid = Some(Box::new(invalid));
            self
        }
    };
}
pub(crate) use input_methods;

#[must_use = "a component does nothing until it is part of a view"]
pub struct TextField {
    input: Input,
    value: Signal<String>,
    multiline: bool,
    leading: Vec<Element>,
    trailing: Vec<Element>,
    skin: Option<SharedSkin<TextFieldParts>>,
    common: Common,
}

impl TextField {
    input_methods!();

    /// Limits how many characters the user can enter.
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.input
            .change(move |element| element.max_length(max_length));
        self
    }

    /// Changes what the user types, pastes or composes before it is inserted. It receives
    /// the new text alone.
    pub fn filter(mut self, filter: impl Fn(&str) -> String + 'static) -> Self {
        self.input
            .change(move |element| element.input_filter(filter));
        self
    }

    /// While `password` is true, hides the text and does not let it be copied.
    pub fn password(mut self, password: impl IntoProp<bool> + 'static) -> Self {
        self.input.change(move |element| element.password(password));
        self
    }

    /// Several lines: Enter inserts a line break and long lines wrap.
    pub fn multiline(mut self) -> Self {
        self.multiline = true;
        self.input.change(Element::multiline);
        self
    }

    /// Runs after the user changes the text.
    pub fn on_change(mut self, handler: impl FnMut(&str) + 'static) -> Self {
        self.input.change(move |element| element.on_change(handler));
        self
    }

    /// Runs when Enter is pressed in a single-line field.
    pub fn on_submit(mut self, handler: impl FnMut(&str) + 'static) -> Self {
        self.input.change(move |element| element.on_submit(handler));
        self
    }

    /// Shows `content` before the text, such as an icon.
    pub fn leading(mut self, content: impl View) -> Self {
        self.leading.push(content.into_element());
        self
    }

    /// Shows `content` after the text, such as a unit or a button.
    pub fn trailing(mut self, content: impl View) -> Self {
        self.trailing.push(content.into_element());
        self
    }

    pub fn skin(mut self, skin: impl Skin<TextFieldParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

impl View for TextField {
    fn into_element(self) -> Element {
        untrack(move || {
            let mut common = self.common;
            let mut input = self.input;
            let state = ControlState::new();
            let focus = common.focus.take().unwrap_or_default();
            let editor = ElementRef::new();
            let invalid = input.invalid();
            let role = if self.multiline {
                Role::MultilineTextInput
            } else {
                Role::TextInput
            };
            let mut semantics = Semantics::new(role).invalid(move || invalid.get());
            if let Some(label) = common.labelled_by {
                semantics = semantics.labelled_by(label);
            }
            let element = input
                .apply(text_edit(self.value))
                .focus(focus)
                .element_ref(editor)
                .semantics(semantics);
            let element = common.apply_target(element);
            let skin = self.skin.unwrap_or_else(|| use_look().text_field);
            let element = skin.build(TextFieldParts {
                input: element,
                state,
                focused: memo(move || focus.is_focused()),
                invalid,
                multiline: self.multiline,
                leading: self.leading,
                trailing: self.trailing,
            });
            let element = element
                .control(Frame {
                    editor,
                    steppers: None,
                })
                .interaction(state.interaction);
            common.apply_root(element)
        })
    }
}

/// Buttons in a field's frame that step its value.
pub(crate) struct Steppers {
    pub increment: ElementRef,
    pub decrement: ElementRef,
    /// Steps the value by one step up, or down with -1.
    pub step: Rc<Callback<f64>>,
}

/// The behavior of a field's frame: pressing around the text focuses it.
pub(crate) struct Frame {
    pub editor: ElementRef,
    pub steppers: Option<Steppers>,
}

impl Control for Frame {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        let ControlEvent::PointerDown(pointer) = event else {
            return Propagation::Continue;
        };
        if pointer.button != Some(MouseButton::Left) {
            return Propagation::Continue;
        }
        let inside = |element| {
            cx.rect_of(element)
                .is_some_and(|rect| rect.contains(pointer.position))
        };
        if inside(self.editor) {
            // The text handles its own presses.
            return Propagation::Stop;
        }
        let direction = self.steppers.as_ref().and_then(|steppers| {
            if inside(steppers.increment) {
                Some(1.0)
            } else if inside(steppers.decrement) {
                Some(-1.0)
            } else {
                None
            }
        });
        // A press on other content of the frame, such as a button, is left to it.
        cx.focus_element(self.editor, false);
        if let (Some(direction), Some(steppers)) = (direction, &self.steppers) {
            steppers.step.call(direction);
        }
        Propagation::Stop
    }
}

/// The unstyled field: the content and the text in a row.
pub(crate) fn unstyled(parts: TextFieldParts) -> Element {
    let mut children = parts.leading;
    children.push(parts.input.grow(1.0));
    children.extend(parts.trailing);
    row(children)
}

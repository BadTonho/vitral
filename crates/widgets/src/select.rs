//! Selects: one choice from a list that opens over the interface.

use crate::{
    binding::Binding,
    common::{Callback, Common, ControlState, Handler},
    look::{SharedSkin, Skin, shared, use_look},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};
use vitral_reactive::{Memo, Signal, memo, signal, untrack};
use vitral_view::{
    Control, ControlAction, ControlCx, ControlEvent, Element, ElementRef, GroupStep, IntoText,
    Overlay, Prop, Propagation, Role, SemanticAction, Semantics, Toggled, View, dynamic, for_each,
    text,
};

/// How long after a key the next one still adds to what is being searched for.
const TYPEAHEAD_PAUSE: Duration = Duration::from_millis(700);

/// One choice of a [`select`].
#[derive(Clone, Debug, PartialEq)]
pub struct SelectOption<T> {
    pub value: T,
    /// Shown in the list and the closed select, searched by typing, and read aloud.
    pub label: String,
    pub disabled: bool,
}

impl<T> SelectOption<T> {
    pub fn new(value: T, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
            disabled: false,
        }
    }

    /// Shows the option without letting it be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// What a closed select's skin draws.
pub struct SelectParts {
    pub state: ControlState,
    /// Whether the list is open.
    pub open: Memo<bool>,
    /// The chosen option as shown, or the placeholder.
    pub display: Element,
    /// Whether nothing is chosen, so the placeholder shows.
    pub empty: Memo<bool>,
}

/// What the skin of a select's open list draws.
pub struct SelectListParts {
    /// The options, already arranged one under another.
    pub options: Element,
}

/// What the skin of one option in the list draws.
pub struct SelectOptionParts {
    pub content: Element,
    pub state: ControlState,
    /// Whether this option is the chosen one.
    pub selected: Memo<bool>,
}

type Options<T> = Rc<dyn Fn() -> Vec<SelectOption<T>>>;
type OptionView<T> = Rc<dyn Fn(&SelectOption<T>) -> Element>;

/// A choice from the options `options` returns, which may change. The chosen one is the
/// option whose value equals `selected`; with an `Option` as the value, none may be
/// chosen.
///
/// Space, Enter, the arrows or a click open the list. In it, the arrows, Home, End and
/// typing move, Enter, Space or a click choose, and Escape, Tab or a press outside close it
/// without choosing. While closed, typing chooses the option starting with what is typed.
/// Name it with [`Select::accessible_label`] or [`Select::labelled_by`].
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_widgets::{SelectOption, select};
///
/// let country = signal(None::<&str>);
/// let field = select(country, || {
///     vec![
///         SelectOption::new(Some("br"), "Brazil"),
///         SelectOption::new(Some("pt"), "Portugal"),
///     ]
/// })
/// .placeholder("Choose a country")
/// .accessible_label("Country");
/// ```
pub fn select<T: Clone + PartialEq + 'static>(
    selected: impl Into<Binding<T>>,
    options: impl Fn() -> Vec<SelectOption<T>> + 'static,
) -> Select<T> {
    Select {
        selected: selected.into(),
        options: Rc::new(options),
        placeholder: None,
        option_view: None,
        on_change: None,
        skin: None,
        list_skin: None,
        option_skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Select<T: Clone + PartialEq + 'static> {
    selected: Binding<T>,
    options: Options<T>,
    placeholder: Option<Prop<String>>,
    option_view: Option<OptionView<T>>,
    on_change: Option<Handler<T>>,
    skin: Option<SharedSkin<SelectParts>>,
    list_skin: Option<SharedSkin<SelectListParts>>,
    option_skin: Option<SharedSkin<SelectOptionParts>>,
    common: Common,
}

impl<T: Clone + PartialEq + 'static> Select<T> {
    /// What the closed select shows while nothing is chosen.
    pub fn placeholder(mut self, text: impl IntoText) -> Self {
        self.placeholder = Some(text.into_text());
        self
    }

    /// Shows each option with `view` instead of its label alone, in the list and the
    /// closed select.
    pub fn option_view<V: View>(mut self, view: impl Fn(&SelectOption<T>) -> V + 'static) -> Self {
        self.option_view = Some(Rc::new(move |option| view(option).into_element()));
        self
    }

    /// Runs when the user chooses another option.
    pub fn on_change(mut self, handler: impl FnMut(T) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    /// Draws the closed select with `skin` instead of the look's.
    pub fn skin(mut self, skin: impl Skin<SelectParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    pub fn list_skin(mut self, skin: impl Skin<SelectListParts>) -> Self {
        self.list_skin = Some(shared(skin));
        self
    }

    pub fn option_skin(mut self, skin: impl Skin<SelectOptionParts>) -> Self {
        self.option_skin = Some(shared(skin));
        self
    }

    common_methods!();
}

/// What the closed select, the list and its options share.
struct Model<T: Clone + PartialEq + 'static> {
    selected: Binding<T>,
    options: Options<T>,
    open: Signal<bool>,
    on_change: Rc<Callback<T>>,
    /// The elements of the options in the open list, by position.
    elements: RefCell<HashMap<usize, ElementRef>>,
    /// What was typed recently, and when.
    typed: RefCell<(String, Duration)>,
}

impl<T: Clone + PartialEq + 'static> Model<T> {
    fn options(&self) -> Vec<SelectOption<T>> {
        untrack(|| (self.options)())
    }

    /// The position of the chosen option.
    fn chosen(&self, options: &[SelectOption<T>]) -> Option<usize> {
        let selected = untrack(|| self.selected.get());
        options.iter().position(|option| option.value == selected)
    }

    /// Chooses a value, closing the list.
    fn choose(&self, value: T) {
        let changed = untrack(|| self.selected.get()) != value;
        if changed {
            self.selected.set(value.clone());
        }
        if self.open.is_alive() {
            self.open.set(false);
        }
        if changed {
            // Last: the application may remove the select.
            self.on_change.clone().call(value);
        }
    }

    /// The option that what is being typed leads to, searching from `current`. Typing one
    /// letter again moves to the next option starting with it.
    fn search(&self, text: &str, now: Duration, current: Option<usize>) -> Option<usize> {
        let mut typed = self.typed.borrow_mut();
        if now.saturating_sub(typed.1) > TYPEAHEAD_PAUSE {
            typed.0.clear();
        }
        typed.0.push_str(&text.to_lowercase());
        typed.1 = now;
        let mut letters = typed.0.chars();
        let first = letters.next()?;
        let repeated = letters.all(|letter| letter == first);
        let prefix = if repeated {
            first.to_string()
        } else {
            typed.0.clone()
        };
        let options = self.options();
        let count = options.len();
        // One letter looks past the current option; a longer prefix may stay on it.
        let skip = usize::from(repeated);
        let start = current.map_or(0, |current| current + skip);
        (0..count)
            .map(|index| (start + index) % count)
            .find(|&index| {
                let option = &options[index];
                !option.disabled && option.label.to_lowercase().starts_with(&prefix)
            })
    }
}

/// The behavior of the closed select.
struct Trigger<T: Clone + PartialEq + 'static> {
    model: Rc<Model<T>>,
}

impl<T: Clone + PartialEq + 'static> Control for Trigger<T> {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        let open = self.model.open;
        match event {
            ControlEvent::PointerDown(_) => {}
            ControlEvent::Click => open.set(!open.get_untracked()),
            ControlEvent::Command {
                action:
                    ControlAction::Press
                    | ControlAction::Confirm
                    | ControlAction::Open
                    | ControlAction::Up
                    | ControlAction::Down,
                ..
            } if cx.is_target() => open.set(true),
            ControlEvent::Text(typed) if cx.is_target() => {
                let options = self.model.options();
                let current = self.model.chosen(&options);
                match self.model.search(typed, cx.now(), current) {
                    Some(index) => self.model.choose(options[index].value.clone()),
                    None => return Propagation::Continue,
                }
            }
            ControlEvent::Assistive(action) => match action {
                SemanticAction::Expand => open.set(true),
                SemanticAction::Collapse => open.set(false),
                SemanticAction::SetValue(label) => {
                    let option = self
                        .model
                        .options()
                        .into_iter()
                        .find(|option| !option.disabled && option.label == *label);
                    match option {
                        Some(option) => self.model.choose(option.value),
                        None => return Propagation::Continue,
                    }
                }
                _ => return Propagation::Continue,
            },
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }

    fn is_clickable(&self) -> bool {
        true
    }
}

/// The behavior of one option in the open list.
struct Choice<T: Clone + PartialEq + 'static> {
    model: Rc<Model<T>>,
    index: usize,
    value: T,
}

impl<T: Clone + PartialEq + 'static> Control for Choice<T> {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        match event {
            ControlEvent::PointerDown(_) => {}
            ControlEvent::Click => self.model.choose(self.value.clone()),
            ControlEvent::Command { action, .. } if cx.is_target() => {
                let step = match action {
                    ControlAction::Press | ControlAction::Confirm => {
                        self.model.choose(self.value.clone());
                        return Propagation::Stop;
                    }
                    ControlAction::Up => GroupStep::Previous,
                    ControlAction::Down => GroupStep::Next,
                    ControlAction::Home | ControlAction::PageUp => GroupStep::First,
                    ControlAction::End | ControlAction::PageDown => GroupStep::Last,
                    // Escape goes on, closing the list.
                    _ => return Propagation::Continue,
                };
                cx.focus_in_group(step);
            }
            ControlEvent::Text(typed) if cx.is_target() => {
                let found = self.model.search(typed, cx.now(), Some(self.index));
                let element =
                    found.and_then(|index| self.model.elements.borrow().get(&index).copied());
                match element {
                    Some(element) => cx.focus_element(element, true),
                    None => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }

    fn is_clickable(&self) -> bool {
        true
    }
}

/// How options and the list are drawn.
#[derive(Clone)]
struct ListLook<T: Clone + PartialEq + 'static> {
    view: Option<OptionView<T>>,
    list: SharedSkin<SelectListParts>,
    option: SharedSkin<SelectOptionParts>,
}

impl<T: Clone + PartialEq + 'static> ListLook<T> {
    fn content(&self, option: &SelectOption<T>) -> Element {
        match &self.view {
            Some(view) => view(option),
            None => text(option.label.clone()),
        }
    }
}

/// One option of the open list.
fn option_element<T: Clone + PartialEq + 'static>(
    model: &Rc<Model<T>>,
    look: &ListLook<T>,
    index: usize,
    option: SelectOption<T>,
    element: ElementRef,
) -> Element {
    untrack(|| {
        let state = ControlState::new();
        let selected = {
            let (model, value) = (model.clone(), option.value.clone());
            memo(move || model.selected.get() == value)
        };
        let content = look.content(&option);
        model.elements.borrow_mut().insert(index, element);
        let semantics = Semantics::new(Role::ListBoxOption)
            .label(option.label.clone())
            .selected(move || selected.get())
            .toggled(move || {
                if selected.get() {
                    Toggled::On
                } else {
                    Toggled::Off
                }
            });
        look.option
            .build(SelectOptionParts {
                content,
                state,
                selected,
            })
            .control(Choice {
                model: model.clone(),
                index,
                value: option.value,
            })
            .focusable()
            .element_ref(element)
            .interaction(state.interaction)
            .disabled(option.disabled)
            .semantics(semantics)
    })
}

/// The open list, built each time it opens.
fn list<T: Clone + PartialEq + 'static>(
    model: &Rc<Model<T>>,
    look: &ListLook<T>,
    list_ref: ElementRef,
    initial: ElementRef,
    trigger: ElementRef,
) -> Element {
    untrack(|| {
        model.elements.borrow_mut().clear();
        model.typed.borrow_mut().0.clear();
        let options = model.options();
        // Focus starts at the chosen option, or the first one that can be.
        let start = model
            .chosen(&options)
            .filter(|&index| !options[index].disabled)
            .or_else(|| options.iter().position(|option| !option.disabled));
        let (rows_model, rows_look) = (model.clone(), look.clone());
        let source = model.options.clone();
        let rows = for_each(
            move || source().into_iter().enumerate().collect::<Vec<_>>(),
            |(index, option)| (*index, option.label.clone(), option.disabled),
            move |(index, option)| {
                let element = if Some(index) == start {
                    initial
                } else {
                    ElementRef::new()
                };
                option_element(&rows_model, &rows_look, index, option, element)
            },
        )
        .focus_group();
        look.list
            .build(SelectListParts { options: rows })
            .element_ref(list_ref)
            // Named as the select is.
            .semantics(Semantics::new(Role::ListBox).labelled_by(trigger))
    })
}

impl<T: Clone + PartialEq + 'static> View for Select<T> {
    fn into_element(self) -> Element {
        untrack(move || {
            let mut common = self.common;
            let state = ControlState::new();
            let focus = common.focus.take().unwrap_or_default();
            let open = signal(false);
            let model = Rc::new(Model {
                selected: self.selected,
                options: self.options,
                open,
                on_change: Callback::new(self.on_change),
                elements: RefCell::default(),
                typed: RefCell::default(),
            });
            let label = {
                let model = model.clone();
                memo(move || {
                    let selected = model.selected.get();
                    (model.options)()
                        .into_iter()
                        .find(|option| option.value == selected)
                        .map(|option| option.label)
                })
            };
            let is_empty = memo(move || label.with(Option::is_none));
            let placeholder: Rc<dyn Fn() -> String> = match self.placeholder {
                None => Rc::new(String::new),
                Some(Prop::Static(text)) => Rc::new(move || text.clone()),
                Some(Prop::Dynamic(text)) => Rc::from(text),
            };
            let look = use_look();
            let list_look = ListLook {
                view: self.option_view,
                list: self.list_skin.unwrap_or(look.select_list),
                option: self.option_skin.unwrap_or(look.select_option),
            };
            let display = match list_look.view.clone() {
                None => {
                    let placeholder = placeholder.clone();
                    text(move || label.get().unwrap_or_else(|| placeholder()))
                }
                Some(view) => {
                    let (model, placeholder) = (model.clone(), placeholder.clone());
                    dynamic(move || {
                        let selected = model.selected.get();
                        match (model.options)()
                            .into_iter()
                            .find(|option| option.value == selected)
                        {
                            Some(option) => untrack(|| view(&option)),
                            None => {
                                let placeholder = placeholder.clone();
                                text(move || placeholder())
                            }
                        }
                    })
                }
            };
            let skin = self.skin.unwrap_or(look.select);
            let element = skin.build(SelectParts {
                state,
                open: memo(move || open.get()),
                // The chosen option is the select's value, not part of its name.
                display: display.semantics_hidden(),
                empty: is_empty,
            });
            let list_ref = ElementRef::new();
            let initial = ElementRef::new();
            let trigger = ElementRef::new();
            let overlay = {
                let model = model.clone();
                Overlay::new(open, move || {
                    list(&model, &list_look, list_ref, initial, trigger)
                })
                .initial_focus(initial)
                .match_anchor_width()
            };
            let mut semantics = Semantics::new(Role::ComboBox)
                .expanded(move || open.get())
                .controls(list_ref)
                .value(move || label.get().unwrap_or_default())
                .placeholder(move || placeholder());
            if let Some(labelled_by) = common.labelled_by {
                semantics = semantics.labelled_by(labelled_by);
            }
            let element = element
                .control(Trigger { model })
                .focus(focus)
                .element_ref(trigger)
                .interaction(state.interaction)
                .semantics(semantics)
                .overlay(overlay);
            common.apply(element)
        })
    }
}

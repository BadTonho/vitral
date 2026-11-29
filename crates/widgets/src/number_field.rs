//! Number fields.

use crate::{
    binding::Binding,
    common::{Callback, Common, ControlState, Handler},
    look::{SharedSkin, Skin, shared, use_look},
    number_format::{NumberFormat, NumberValue},
    range::tidy,
    text_field::{Frame, Input, Steppers, TextFieldParts, input_methods},
};
use std::{cell::Cell, ops::RangeInclusive, rc::Rc};
use vitral_reactive::{Signal, effect, memo, signal, untrack};
use vitral_view::{
    Control, ControlAction, ControlCx, ControlEvent, Element, ElementRef, NumericValue,
    Propagation, Role, SemanticAction, Semantics, View, text_edit,
};

/// What a number field's skin draws.
pub struct NumberFieldParts {
    /// The field itself, as a text field.
    pub field: TextFieldParts,
    /// Attach this to a button that raises the value. Pressing it steps once. Hide such
    /// buttons from assistive technologies, which step the field itself.
    pub increment: ElementRef,
    /// Attach this to a button that lowers the value.
    pub decrement: ElementRef,
}

/// A field for a number, bound to an integer, a floating point number or an `Option` of
/// one, which may be left empty.
///
/// What the user types becomes the value when they press Enter or leave the field: it is
/// limited to the range and, with a precision, rounded. Text that is not a number gives
/// the old value back, as Escape does. Up and Down step the value, PageUp and PageDown by
/// larger steps, and both take effect at once.
///
/// Numbers are written and read as the [`NumberFormat`] says; give it the separators of the
/// user's language. Integers beyond 2⁵³ lose precision while edited.
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_widgets::{NumberFormat, number_field};
///
/// let price = signal(Some(12.5_f64));
/// let field = number_field(price)
///     .range(0.0..=10_000.0)
///     .step(0.5)
///     .format(NumberFormat::new().decimal_separator(',').precision(2))
///     .accessible_label("Price");
/// ```
pub fn number_field<N: NumberValue>(value: impl Into<Binding<N>>) -> NumberField<N> {
    NumberField {
        value: value.into(),
        min: None,
        max: None,
        step: None,
        page_step: None,
        format: NumberFormat::new(),
        on_change: None,
        input: Input::default(),
        leading: Vec::new(),
        trailing: Vec::new(),
        skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct NumberField<N: NumberValue> {
    value: Binding<N>,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    page_step: Option<f64>,
    format: NumberFormat,
    on_change: Option<Handler<N>>,
    input: Input,
    leading: Vec<Element>,
    trailing: Vec<Element>,
    skin: Option<SharedSkin<NumberFieldParts>>,
    common: Common,
}

impl<N: NumberValue> NumberField<N> {
    input_methods!();

    /// The smallest and largest values the user can give.
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.min = Some(*range.start());
        self.max = Some(*range.end());
        self
    }

    /// How much Up and Down change the value: 1 by default. Typed values need not be whole
    /// steps.
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    /// How much PageUp and PageDown change the value: ten steps by default.
    pub fn page_step(mut self, step: f64) -> Self {
        self.page_step = Some(step);
        self
    }

    /// How numbers are written and read.
    pub fn format(mut self, format: NumberFormat) -> Self {
        self.format = format;
        self
    }

    /// Runs when the user gives a new value.
    pub fn on_change(mut self, handler: impl FnMut(N) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    /// Shows `content` before the number, such as a currency sign.
    pub fn leading(mut self, content: impl View) -> Self {
        self.leading.push(content.into_element());
        self
    }

    /// Shows `content` after the number, such as a unit.
    pub fn trailing(mut self, content: impl View) -> Self {
        self.trailing.push(content.into_element());
        self
    }

    pub fn skin(mut self, skin: impl Skin<NumberFieldParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

/// The value of a number field and the text it shows.
struct Model<N: NumberValue> {
    value: Binding<N>,
    text: Signal<String>,
    /// The user changed the text since it last became the value.
    edited: Cell<bool>,
    min: f64,
    max: f64,
    step: f64,
    /// How many digits after the point are written, when fixed.
    precision: Option<u32>,
    format: NumberFormat,
    on_change: Rc<Callback<N>>,
}

impl<N: NumberValue> Model<N> {
    fn write(&self, value: &N) -> String {
        value
            .to_number()
            .map(|number| self.format.write(number, self.precision))
            .unwrap_or_default()
    }

    /// Shows the value again, dropping what was typed.
    fn revert(&self) {
        self.edited.set(false);
        let text = untrack(|| self.write(&self.value.get()));
        if self.text.is_alive() && self.text.get_untracked() != text {
            self.text.set(text);
        }
    }

    /// `number` as the field lets the user give it: in range and rounded.
    fn limit(&self, number: f64) -> f64 {
        let number = match self.precision {
            Some(precision) => {
                let factor = 10_f64.powi(precision.min(15) as i32);
                let scaled = number * factor;
                if scaled.is_finite() {
                    scaled.round() / factor
                } else {
                    number
                }
            }
            None => number,
        };
        number.clamp(self.min, self.max)
    }

    /// Stores a value the user gave, shows it, and tells the application.
    fn store(&self, value: N) {
        self.edited.set(false);
        let changed = untrack(|| self.value.get()) != value;
        if changed {
            self.value.set(value.clone());
        }
        self.revert();
        if changed {
            // Last: the application may remove the field.
            self.on_change.clone().call(value);
        }
    }

    /// What the typed text stands for: `Some(None)` when it is empty, `None` when it is
    /// not a number.
    fn typed(&self) -> Option<Option<f64>> {
        let text = self.text.get_untracked();
        if text.trim().is_empty() {
            return Some(None);
        }
        self.format.read(&text).map(Some)
    }

    /// Makes the typed text the value, or gives the old value back.
    fn commit(&self) {
        if !self.edited.get() || !self.text.is_alive() {
            return;
        }
        let value = self
            .typed()
            .and_then(|typed| N::from_number(typed.map(|number| self.limit(number))));
        match value {
            Some(value) => self.store(value),
            None => self.revert(),
        }
    }

    fn set_number(&self, number: f64) {
        if let Some(value) = N::from_number(Some(self.limit(number))) {
            self.store(value);
        }
    }

    /// Moves the value by `by`, starting from what is typed.
    fn step_by(&self, by: f64) {
        let current = if self.edited.get() {
            self.typed().flatten()
        } else {
            untrack(|| self.value.get()).to_number()
        };
        let next = match current {
            Some(current) => tidy(current + by, self.step),
            // From empty, the first step gives zero, or the end of the range nearest it.
            None => 0.0,
        };
        self.set_number(next);
    }
}

struct NumberBehavior<N: NumberValue> {
    model: Rc<Model<N>>,
    page: f64,
    read_only: Rc<dyn Fn() -> bool>,
}

impl<N: NumberValue> Control for NumberBehavior<N> {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        let model = &self.model;
        let step = model.step;
        match event {
            ControlEvent::Focus(false) => {
                model.commit();
                return Propagation::Continue;
            }
            ControlEvent::Command { action, .. } if cx.is_target() => {
                let by = match action {
                    ControlAction::Up => step,
                    ControlAction::Down => -step,
                    ControlAction::PageUp => self.page,
                    ControlAction::PageDown => -self.page,
                    ControlAction::Cancel if model.edited.get() => {
                        model.revert();
                        return Propagation::Stop;
                    }
                    _ => return Propagation::Continue,
                };
                if !(self.read_only)() {
                    model.step_by(by);
                }
            }
            ControlEvent::Assistive(action) => {
                if (self.read_only)() {
                    return Propagation::Continue;
                }
                match action {
                    SemanticAction::Increment => model.step_by(step),
                    SemanticAction::Decrement => model.step_by(-step),
                    SemanticAction::SetNumericValue(number) if number.is_finite() => {
                        model.set_number(*number);
                    }
                    SemanticAction::SetValue(text) => match model.format.read(text) {
                        Some(number) => model.set_number(number),
                        None => return Propagation::Continue,
                    },
                    _ => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }

    fn claims_vertical_keys(&self) -> bool {
        true
    }
}

impl<N: NumberValue> View for NumberField<N> {
    fn into_element(self) -> Element {
        untrack(move || {
            let mut common = self.common;
            let mut input = self.input;
            let (type_min, type_max) = N::bounds();
            let given = |end: Option<f64>| end.filter(|end| end.is_finite());
            let (mut min, mut max) = (
                given(self.min).map_or(type_min, |min| min.max(type_min)),
                given(self.max).map_or(type_max, |max| max.min(type_max)),
            );
            if min > max {
                std::mem::swap(&mut min, &mut max);
            }
            let step = self
                .step
                .filter(|step| step.is_finite() && *step > 0.0)
                .unwrap_or(1.0);
            let step = if N::INTEGER {
                step.round().max(1.0)
            } else {
                step
            };
            let page = self
                .page_step
                .filter(|page| page.is_finite() && *page > 0.0)
                .unwrap_or(step * 10.0);
            let precision = if N::INTEGER {
                Some(0)
            } else {
                self.format.fixed_precision()
            };
            let value = self.value;
            let model = Rc::new(Model {
                value: value.clone(),
                text: signal(String::new()),
                edited: Cell::new(false),
                min,
                max,
                step,
                precision,
                format: self.format,
                on_change: Callback::new(self.on_change),
            });
            {
                // The application's values show at once, unless the user is typing.
                let (model, value) = (model.clone(), value.clone());
                effect(move || {
                    let current = value.get();
                    if !model.edited.get() {
                        let text = model.write(&current);
                        if untrack(|| model.text.get()) != text {
                            model.text.set(text);
                        }
                    }
                });
            }
            let state = ControlState::new();
            let focus = common.focus.take().unwrap_or_default();
            let editor = ElementRef::new();
            let invalid = input.invalid();
            let numeric = {
                let value = value.clone();
                let given_min = given(self.min).map(|_| min);
                let given_max = given(self.max).map(|_| max);
                move || NumericValue {
                    value: value.get().to_number(),
                    min: given_min,
                    max: given_max,
                    step: Some(step),
                }
            };
            let mut semantics = Semantics::new(Role::SpinButton)
                .invalid(move || invalid.get())
                .numeric(numeric);
            if let Some(label) = common.labelled_by {
                semantics = semantics.labelled_by(label);
            }
            let read_only: Rc<dyn Fn() -> bool> =
                input.read_only.clone().unwrap_or_else(|| Rc::new(|| false));
            let filter = model.format.clone();
            let integer = N::INTEGER;
            let (typed, submitted) = (model.clone(), model.clone());
            let mut element = text_edit(model.text)
                .on_change(move |_| typed.edited.set(true))
                .on_submit(move |_| submitted.commit());
            if !model.format.is_custom() {
                element = element.input_filter(move |text| filter.filter(text, integer));
            }
            let element = input
                .apply(element)
                .focus(focus)
                .element_ref(editor)
                .semantics(semantics);
            let element = common.apply_target(element);
            let behavior = NumberBehavior {
                model: model.clone(),
                page,
                read_only: Rc::new(move || untrack(|| read_only())),
            };
            let element = element.control(behavior);
            let (increment, decrement) = (ElementRef::new(), ElementRef::new());
            let skin = self.skin.unwrap_or_else(|| use_look().number_field);
            let element = skin.build(NumberFieldParts {
                field: TextFieldParts {
                    input: element,
                    state,
                    focused: memo(move || focus.is_focused()),
                    invalid,
                    multiline: false,
                    leading: self.leading,
                    trailing: self.trailing,
                },
                increment,
                decrement,
            });
            let stepping = model.clone();
            let element = element
                .control(Frame {
                    editor,
                    steppers: Some(Steppers {
                        increment,
                        decrement,
                        step: Callback::new(Some(Box::new(move |direction: f64| {
                            stepping.step_by(direction * stepping.step);
                        }))),
                    }),
                })
                .interaction(state.interaction);
            common.apply_root(element)
        })
    }
}

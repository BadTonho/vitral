//! Check boxes, switches and radio buttons: things that are on or off.

use crate::{
    binding::Binding,
    button::Activation,
    common::{Callback, Common, ControlState, Handler},
    look::{SharedSkin, Skin, shared, use_look},
};
use std::rc::Rc;
use vitral_reactive::{Memo, memo, untrack};
use vitral_view::{
    Children, Control, ControlAction, ControlCx, ControlEvent, Element, GroupStep, IntoProp, Prop,
    Propagation, Role, Semantics, Toggled, View,
};

/// What a check box's skin draws.
pub struct CheckboxParts {
    pub content: Vec<Element>,
    pub state: ControlState,
    pub checked: Memo<Toggled>,
}

/// What a switch's skin draws.
pub struct SwitchParts {
    pub content: Vec<Element>,
    pub state: ControlState,
    pub on: Memo<bool>,
}

/// What a radio button's skin draws.
pub struct RadioParts {
    pub content: Vec<Element>,
    pub state: ControlState,
    pub selected: Memo<bool>,
}

/// What a radio group's skin draws.
pub struct RadioGroupParts {
    /// The application's content, with the group's radio buttons in it.
    pub content: Vec<Element>,
}

/// The behavior of what toggles: a click or Space changes it.
struct Toggle {
    activation: Activation,
    /// Changes the value, then calls the application.
    toggle: Box<dyn Fn()>,
    /// Whether arrows move through the focus group, selecting what they reach, as among
    /// radio buttons.
    in_group: bool,
}

impl Control for Toggle {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        if self.in_group {
            match event {
                ControlEvent::GroupFocus => {
                    (self.toggle)();
                    return Propagation::Stop;
                }
                ControlEvent::Command { action, .. } if cx.is_target() => {
                    let step = match action {
                        ControlAction::Up | ControlAction::Left => Some(GroupStep::Previous),
                        ControlAction::Down | ControlAction::Right => Some(GroupStep::Next),
                        _ => None,
                    };
                    if let Some(step) = step {
                        cx.focus_in_group(step);
                        return Propagation::Stop;
                    }
                }
                _ => {}
            }
        }
        // Enter is left to what is around, such as a form that submits.
        match self.activation.handle(cx, event, false) {
            Some(activated) => {
                if activated {
                    (self.toggle)();
                }
                Propagation::Stop
            }
            None => Propagation::Continue,
        }
    }

    fn is_clickable(&self) -> bool {
        true
    }
}

/// Gives a built skin the behavior, focus and semantics of a toggle.
fn attach(
    element: Element,
    common: Common,
    state: ControlState,
    mut semantics: Semantics,
    behavior: Toggle,
) -> Element {
    if let Some(label) = common.labelled_by {
        semantics = semantics.labelled_by(label);
    }
    let focus = common.focus.unwrap_or_default();
    common.apply(
        element
            .control(behavior)
            .focus(focus)
            .interaction(state.interaction)
            .semantics(semantics),
    )
}

/// A box that is checked or not, with `content` beside it, which names it. Space or a click
/// toggles it; Enter is left to what is around it, such as a form that submits.
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_widgets::checkbox;
///
/// let subscribe = signal(false);
/// let option = checkbox(subscribe, "Send me news");
/// ```
pub fn checkbox(checked: impl Into<Binding<bool>>, content: impl Children) -> Checkbox {
    Checkbox {
        checked: checked.into(),
        mixed: None,
        content: content.into_children(),
        on_change: None,
        skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Checkbox {
    checked: Binding<bool>,
    mixed: Option<Prop<bool>>,
    content: Vec<Element>,
    on_change: Option<Handler<bool>>,
    skin: Option<SharedSkin<CheckboxParts>>,
    common: Common,
}

impl Checkbox {
    /// While `mixed` is true, shows the box as partly checked, as over a list with only
    /// some items checked. Toggling it then checks it; the application clears the mixed
    /// state, usually from [`Checkbox::on_change`].
    pub fn mixed(mut self, mixed: impl IntoProp<bool>) -> Self {
        self.mixed = Some(mixed.into_prop());
        self
    }

    /// Runs when the user toggles the box, with its new value.
    pub fn on_change(mut self, handler: impl FnMut(bool) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    pub fn skin(mut self, skin: impl Skin<CheckboxParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

impl View for Checkbox {
    fn into_element(self) -> Element {
        untrack(move || {
            let state = ControlState::new();
            let checked = self.checked;
            let mixed: Rc<dyn Fn() -> bool> = match self.mixed {
                None => Rc::new(|| false),
                Some(Prop::Static(mixed)) => Rc::new(move || mixed),
                Some(Prop::Dynamic(mixed)) => Rc::from(mixed),
            };
            let toggled = {
                let (checked, mixed) = (checked.clone(), mixed.clone());
                memo(move || {
                    if mixed() {
                        Toggled::Mixed
                    } else if checked.get() {
                        Toggled::On
                    } else {
                        Toggled::Off
                    }
                })
            };
            let skin = self.skin.unwrap_or_else(|| use_look().checkbox);
            let element = skin.build(CheckboxParts {
                content: self.content,
                state,
                checked: toggled,
            });
            let on_change = Callback::new(self.on_change);
            let behavior = Toggle {
                activation: Activation::default(),
                toggle: Box::new(move || {
                    let value = untrack(|| mixed() || !checked.get());
                    checked.set(value);
                    // Last: the application may remove the box.
                    on_change.clone().call(value);
                }),
                in_group: false,
            };
            let semantics = Semantics::new(Role::CheckBox).toggled(move || toggled.get());
            attach(element, self.common, state, semantics, behavior)
        })
    }
}

/// A switch that is on or off, with `content` beside it, which names it. Use it for
/// settings that take effect at once. Space or a click flips it.
pub fn switch(on: impl Into<Binding<bool>>, content: impl Children) -> Switch {
    Switch {
        on: on.into(),
        content: content.into_children(),
        on_change: None,
        skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Switch {
    on: Binding<bool>,
    content: Vec<Element>,
    on_change: Option<Handler<bool>>,
    skin: Option<SharedSkin<SwitchParts>>,
    common: Common,
}

impl Switch {
    /// Runs when the user flips the switch, with its new value.
    pub fn on_change(mut self, handler: impl FnMut(bool) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    pub fn skin(mut self, skin: impl Skin<SwitchParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

impl View for Switch {
    fn into_element(self) -> Element {
        untrack(move || {
            let state = ControlState::new();
            let on = self.on;
            let shown = {
                let on = on.clone();
                memo(move || on.get())
            };
            let skin = self.skin.unwrap_or_else(|| use_look().switch);
            let element = skin.build(SwitchParts {
                content: self.content,
                state,
                on: shown,
            });
            let on_change = Callback::new(self.on_change);
            let behavior = Toggle {
                activation: Activation::default(),
                toggle: Box::new(move || {
                    let value = untrack(|| !on.get());
                    on.set(value);
                    on_change.clone().call(value);
                }),
                in_group: false,
            };
            let semantics = Semantics::new(Role::Switch).toggled(move || {
                if shown.get() {
                    Toggled::On
                } else {
                    Toggled::Off
                }
            });
            attach(element, self.common, state, semantics, behavior)
        })
    }
}

/// One choice of several, selected while `selected` holds `value`. Put the radio buttons of
/// one choice in a [`radio_group`], which makes them one Tab stop where the arrow keys
/// move and select. Use an `Option` as the value when nothing may be selected yet.
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_view::column;
/// use vitral_widgets::{radio, radio_group};
///
/// #[derive(Clone, PartialEq)]
/// enum Plan { Free, Pro }
///
/// let plan = signal(Plan::Free);
/// let choice = radio_group(column((
///     radio(plan, Plan::Free, "Free"),
///     radio(plan, Plan::Pro, "Pro"),
/// )))
/// .accessible_label("Plan");
/// ```
pub fn radio<T: Clone + PartialEq + 'static>(
    selected: impl Into<Binding<T>>,
    value: T,
    content: impl Children,
) -> Radio {
    let selected = selected.into();
    let (chosen, choosing) = (selected.clone(), value.clone());
    let current = selected;
    Radio {
        is_selected: Box::new(move || current.get() == value),
        select: Box::new(move || {
            if untrack(|| chosen.get()) == choosing {
                return false;
            }
            chosen.set(choosing.clone());
            true
        }),
        content: content.into_children(),
        on_select: None,
        skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Radio {
    is_selected: Box<dyn Fn() -> bool>,
    /// Selects this radio button; false when it already was.
    select: Box<dyn Fn() -> bool>,
    content: Vec<Element>,
    on_select: Option<Handler<()>>,
    skin: Option<SharedSkin<RadioParts>>,
    common: Common,
}

impl Radio {
    /// Runs when the user selects this radio button.
    pub fn on_select(mut self, mut handler: impl FnMut() + 'static) -> Self {
        self.on_select = Some(Box::new(move |()| handler()));
        self
    }

    pub fn skin(mut self, skin: impl Skin<RadioParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

impl View for Radio {
    fn into_element(self) -> Element {
        untrack(move || {
            let state = ControlState::new();
            let is_selected = self.is_selected;
            let selected = memo(is_selected);
            let skin = self.skin.unwrap_or_else(|| use_look().radio);
            let element = skin.build(RadioParts {
                content: self.content,
                state,
                selected,
            });
            let on_select = Callback::new(self.on_select);
            let select = self.select;
            let behavior = Toggle {
                activation: Activation::default(),
                toggle: Box::new(move || {
                    if select() {
                        on_select.clone().call(());
                    }
                }),
                in_group: true,
            };
            let semantics = Semantics::new(Role::RadioButton).toggled(move || {
                if selected.get() {
                    Toggled::On
                } else {
                    Toggled::Off
                }
            });
            let element = element.group_current(move || selected.get());
            attach(element, self.common, state, semantics, behavior)
        })
    }
}

/// The radio buttons of one choice, in `content`. Name it with
/// [`RadioGroup::accessible_label`] or [`RadioGroup::labelled_by`].
pub fn radio_group(content: impl Children) -> RadioGroup {
    RadioGroup {
        content: content.into_children(),
        skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct RadioGroup {
    content: Vec<Element>,
    skin: Option<SharedSkin<RadioGroupParts>>,
    common: Common,
}

impl RadioGroup {
    pub fn skin(mut self, skin: impl Skin<RadioGroupParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

impl View for RadioGroup {
    fn into_element(self) -> Element {
        untrack(move || {
            let skin = self.skin.unwrap_or_else(|| use_look().radio_group);
            let element = skin.build(RadioGroupParts {
                content: self.content,
            });
            let mut semantics = Semantics::new(Role::RadioGroup);
            if let Some(label) = self.common.labelled_by {
                semantics = semantics.labelled_by(label);
            }
            self.common
                .apply(element.focus_group().semantics(semantics))
        })
    }
}

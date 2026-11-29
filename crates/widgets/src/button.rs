//! Buttons.

use crate::{
    common::{Callback, Common, ControlState},
    look::{SharedSkin, Skin, shared, use_look},
};
use std::{cell::Cell, rc::Rc};
use vitral_reactive::untrack;
use vitral_view::{
    Children, Code, Control, ControlAction, ControlCx, ControlEvent, Element, Propagation, Role,
    Semantics, View,
};

/// How much a button stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Emphasis {
    #[default]
    Normal,
    /// The main action of its surroundings.
    Primary,
    /// An action that destroys or cannot be undone.
    Danger,
    /// A quiet action, such as one in a toolbar.
    Subtle,
}

/// What a button's skin draws.
pub struct ButtonParts {
    /// The application's content, such as a text.
    pub content: Vec<Element>,
    pub state: ControlState,
    pub emphasis: Emphasis,
}

/// A button showing `content`, which also names it for assistive technologies. Space
/// activates it on release and Enter at once, as a click does.
///
/// ```
/// use vitral_widgets::button;
///
/// let save = button("Save").on_click(|| println!("saved"));
/// ```
pub fn button(content: impl Children) -> Button {
    Button {
        content: content.into_children(),
        on_click: None,
        emphasis: Emphasis::default(),
        skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Button {
    content: Vec<Element>,
    on_click: Option<Box<dyn FnMut(())>>,
    emphasis: Emphasis,
    skin: Option<SharedSkin<ButtonParts>>,
    common: Common,
}

impl Button {
    /// Runs when the button is activated, by pointer, keyboard or assistive technology.
    pub fn on_click(mut self, mut handler: impl FnMut() + 'static) -> Self {
        self.on_click = Some(Box::new(move |()| handler()));
        self
    }

    pub fn emphasis(mut self, emphasis: Emphasis) -> Self {
        self.emphasis = emphasis;
        self
    }

    /// Draws this button with `skin` instead of the look's.
    pub fn skin(mut self, skin: impl Skin<ButtonParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

impl View for Button {
    fn into_element(self) -> Element {
        // Built without tracking, so that reading a value while building never rebuilds
        // what surrounds the button.
        untrack(move || {
            let common = self.common;
            let state = ControlState::new();
            let focus = common.focus.unwrap_or_default();
            let skin = self.skin.unwrap_or_else(|| use_look().button);
            let element = skin.build(ButtonParts {
                content: self.content,
                state,
                emphasis: self.emphasis,
            });
            let mut semantics = Semantics::new(Role::Button);
            if let Some(label) = common.labelled_by {
                semantics = semantics.labelled_by(label);
            }
            let element = element
                .control(ButtonBehavior {
                    activation: Activation::default(),
                    on_click: Callback::new(self.on_click),
                })
                .focus(focus)
                .interaction(state.interaction)
                .semantics(semantics);
            common.apply(element)
        })
    }
}

/// The keyboard activation of buttons and what toggles like them: Space on release, so it
/// can be cancelled, with the component shown pressed meanwhile.
#[derive(Default)]
pub(crate) struct Activation {
    /// The key that was pressed and activates on release.
    armed: Cell<Option<Code>>,
}

impl Activation {
    /// Handles the events of activation. Returns `Some(true)` when the component was
    /// activated, `Some(false)` when the event was used without activating, and `None`
    /// when it is not about activation. `confirm` tells whether Enter activates.
    pub fn handle(
        &self,
        cx: &mut ControlCx<'_>,
        event: &ControlEvent<'_>,
        confirm: bool,
    ) -> Option<bool> {
        match event {
            ControlEvent::Command { action, key } if cx.is_target() => match action {
                ControlAction::Press => match key {
                    Some(key) => {
                        if !key.repeat {
                            self.armed.set(Some(key.code));
                            cx.set_pressed(true);
                        }
                        Some(false)
                    }
                    // Dispatched from code, with no release to wait for.
                    None => Some(true),
                },
                ControlAction::Confirm if confirm => Some(true),
                ControlAction::Cancel if self.armed.get().is_some() => {
                    self.disarm(cx);
                    Some(false)
                }
                _ => None,
            },
            ControlEvent::KeyUp(key) if self.armed.get() == Some(key.code) => {
                self.disarm(cx);
                Some(true)
            }
            ControlEvent::Focus(false) => {
                if self.armed.get().is_some() {
                    self.disarm(cx);
                }
                None
            }
            // Keeps components around this one from also taking the press.
            ControlEvent::PointerDown(_) => Some(false),
            ControlEvent::Click => Some(true),
            _ => None,
        }
    }

    fn disarm(&self, cx: &mut ControlCx<'_>) {
        self.armed.set(None);
        cx.set_pressed(false);
    }
}

struct ButtonBehavior {
    activation: Activation,
    on_click: Rc<Callback<()>>,
}

impl Control for ButtonBehavior {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        match self.activation.handle(cx, event, true) {
            Some(activated) => {
                if activated {
                    // Last: the application may remove the button.
                    let on_click = self.on_click.clone();
                    on_click.call(());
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

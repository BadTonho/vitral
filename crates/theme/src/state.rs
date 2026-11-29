//! Styles that change with the state of an interactive element.

/// The state of an interactive element, as its behavior reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InteractionState {
    /// The pointer is over the element.
    pub hovered: bool,
    /// A button is held down on the element, or a key activates it.
    pub pressed: bool,
    /// The element has keyboard focus.
    pub focused: bool,
    /// Focus came from the keyboard, so a focus ring should show.
    pub focus_visible: bool,
    /// The element ignores input.
    pub disabled: bool,
}

/// A value for each state, such as a background color. States without their own value use
/// `normal`.
///
/// When several states hold at once, the first that has a value wins, in this order:
/// disabled, pressed, hovered, focused, normal.
#[derive(Clone, Debug, PartialEq)]
pub struct StateStyle<T> {
    pub normal: T,
    pub hovered: Option<T>,
    pub pressed: Option<T>,
    pub focused: Option<T>,
    pub disabled: Option<T>,
}

impl<T> StateStyle<T> {
    /// The same value in every state.
    pub fn new(normal: T) -> Self {
        Self {
            normal,
            hovered: None,
            pressed: None,
            focused: None,
            disabled: None,
        }
    }

    pub fn hovered(mut self, value: T) -> Self {
        self.hovered = Some(value);
        self
    }

    pub fn pressed(mut self, value: T) -> Self {
        self.pressed = Some(value);
        self
    }

    pub fn focused(mut self, value: T) -> Self {
        self.focused = Some(value);
        self
    }

    pub fn disabled(mut self, value: T) -> Self {
        self.disabled = Some(value);
        self
    }

    /// The same style with every value changed by `change`.
    pub fn map<U>(&self, mut change: impl FnMut(&T) -> U) -> StateStyle<U> {
        StateStyle {
            normal: change(&self.normal),
            hovered: self.hovered.as_ref().map(&mut change),
            pressed: self.pressed.as_ref().map(&mut change),
            focused: self.focused.as_ref().map(&mut change),
            disabled: self.disabled.as_ref().map(&mut change),
        }
    }

    /// The value for `state`.
    pub fn resolve(&self, state: InteractionState) -> &T {
        let candidates = [
            (state.disabled, &self.disabled),
            (state.pressed, &self.pressed),
            (state.hovered, &self.hovered),
            (state.focused, &self.focused),
        ];
        candidates
            .into_iter()
            .find_map(|(active, value)| if active { value.as_ref() } else { None })
            .unwrap_or(&self.normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strongest_state_with_a_value_wins() {
        let style = StateStyle::new("normal")
            .hovered("hovered")
            .pressed("pressed")
            .disabled("disabled");
        let mut state = InteractionState::default();
        assert_eq!(*style.resolve(state), "normal");
        state.focused = true;
        // No focused value: normal is used.
        assert_eq!(*style.resolve(state), "normal");
        state.hovered = true;
        assert_eq!(*style.resolve(state), "hovered");
        state.pressed = true;
        assert_eq!(*style.resolve(state), "pressed");
        state.disabled = true;
        assert_eq!(*style.resolve(state), "disabled");
    }
}

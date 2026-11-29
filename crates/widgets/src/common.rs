//! What every component shares: its interaction state, and the settings of its builder.

use std::{cell::RefCell, rc::Rc};
use vitral_theme::InteractionState;
use vitral_view::{Element, ElementRef, FocusHandle, Interaction};

/// Whether a component is hovered, pressed, focused or disabled, for skins to style.
#[derive(Clone, Copy, Debug)]
pub struct ControlState {
    pub(crate) interaction: Interaction,
}

impl ControlState {
    pub(crate) fn new() -> Self {
        Self {
            interaction: Interaction::new(),
        }
    }

    /// The whole state. Reactive.
    pub fn get(self) -> InteractionState {
        self.interaction.get()
    }

    pub fn is_hovered(self) -> bool {
        self.interaction.is_hovered()
    }

    pub fn is_pressed(self) -> bool {
        self.interaction.is_pressed()
    }

    /// Whether a focus ring should show.
    pub fn is_focus_visible(self) -> bool {
        self.interaction.is_focus_visible()
    }

    /// Whether the component, or an element around it, is disabled.
    pub fn is_disabled(self) -> bool {
        self.interaction.is_disabled()
    }
}

type Change = Box<dyn FnOnce(Element) -> Element>;

/// The settings every component builder takes.
#[derive(Default)]
pub(crate) struct Common {
    /// Changes to the element that carries the component's focus and semantics.
    target: Vec<Change>,
    /// Changes to the outermost element, such as its size and place.
    root: Vec<Change>,
    pub focus: Option<FocusHandle>,
    pub labelled_by: Option<ElementRef>,
}

impl Common {
    pub fn target(&mut self, change: impl FnOnce(Element) -> Element + 'static) {
        self.target.push(Box::new(change));
    }

    pub fn root(&mut self, change: impl FnOnce(Element) -> Element + 'static) {
        self.root.push(Box::new(change));
    }

    /// Applies the settings for the element with focus and semantics.
    pub fn apply_target(&mut self, element: Element) -> Element {
        std::mem::take(&mut self.target)
            .into_iter()
            .fold(element, |element, change| change(element))
    }

    /// Applies the settings for the outermost element.
    pub fn apply_root(&mut self, element: Element) -> Element {
        std::mem::take(&mut self.root)
            .into_iter()
            .fold(element, |element, change| change(element))
    }

    /// Applies every setting to a component made of a single element.
    pub fn apply(mut self, element: Element) -> Element {
        let element = self.apply_target(element);
        self.apply_root(element)
    }
}

/// A callback of the application, called with nothing of the component borrowed, so it can
/// change anything, even remove the component. A callback that triggers itself again while
/// running is not run a second time.
pub(crate) struct Callback<A>(RefCell<Option<Handler<A>>>);

pub(crate) type Handler<A> = Box<dyn FnMut(A)>;

impl<A> Default for Callback<A> {
    fn default() -> Self {
        Self(RefCell::new(None))
    }
}

impl<A> Callback<A> {
    pub fn new(callback: Option<Handler<A>>) -> Rc<Self> {
        Rc::new(Self(RefCell::new(callback)))
    }

    pub fn call(&self, argument: A) {
        let taken = self.0.borrow_mut().take();
        if let Some(mut callback) = taken {
            callback(argument);
            let mut slot = self.0.borrow_mut();
            if slot.is_none() {
                *slot = Some(callback);
            }
        }
    }
}

/// The methods every component builder has. The builder keeps a [`Common`] in a field named
/// `common`.
macro_rules! common_methods {
    () => {
        /// The name assistive technologies give the component, instead of its text. The
        /// application provides it in the user's language. Needed when the component shows
        /// no text of its own.
        pub fn accessible_label(mut self, label: impl vitral_view::IntoText + 'static) -> Self {
            self.common
                .target(move |element| element.accessible_label(label));
            self
        }

        /// More about the component than its name, read after it.
        pub fn accessible_description(
            mut self,
            description: impl vitral_view::IntoText + 'static,
        ) -> Self {
            self.common
                .target(move |element| element.accessible_description(description));
            self
        }

        /// Names the component after the text of another element, such as a label shown
        /// beside it.
        pub fn labelled_by(mut self, label: vitral_view::ElementRef) -> Self {
            self.common.labelled_by = Some(label);
            self
        }

        /// Ignores input while `disabled` is true, and shows it.
        pub fn disabled(mut self, disabled: impl vitral_view::IntoProp<bool> + 'static) -> Self {
            self.common.root(move |element| element.disabled(disabled));
            self
        }

        /// Hides the component, which then takes no space, while `hidden` is true.
        pub fn hidden(mut self, hidden: impl vitral_view::IntoProp<bool> + 'static) -> Self {
            self.common.root(move |element| element.hidden(hidden));
            self
        }

        /// Connects the component's focus to `handle`.
        pub fn focus(mut self, handle: vitral_view::FocusHandle) -> Self {
            self.common.focus = Some(handle);
            self
        }

        pub fn width(
            mut self,
            width: impl vitral_view::IntoProp<vitral_layout::Length> + 'static,
        ) -> Self {
            self.common.root(move |element| element.width(width));
            self
        }

        pub fn height(
            mut self,
            height: impl vitral_view::IntoProp<vitral_layout::Length> + 'static,
        ) -> Self {
            self.common.root(move |element| element.height(height));
            self
        }

        pub fn min_width(
            mut self,
            width: impl vitral_view::IntoProp<vitral_layout::Length> + 'static,
        ) -> Self {
            self.common.root(move |element| element.min_width(width));
            self
        }

        pub fn max_width(
            mut self,
            width: impl vitral_view::IntoProp<vitral_layout::Length> + 'static,
        ) -> Self {
            self.common.root(move |element| element.max_width(width));
            self
        }

        /// How much of the parent's free space the component takes.
        pub fn grow(mut self, grow: impl vitral_view::IntoProp<f32> + 'static) -> Self {
            self.common.root(move |element| element.grow(grow));
            self
        }

        pub fn shrink(mut self, shrink: impl vitral_view::IntoProp<f32> + 'static) -> Self {
            self.common.root(move |element| element.shrink(shrink));
            self
        }

        pub fn margin(
            mut self,
            margin: impl vitral_view::IntoProp<vitral_core::Edges> + 'static,
        ) -> Self {
            self.common.root(move |element| element.margin(margin));
            self
        }

        pub fn align_self(mut self, align: vitral_layout::Align) -> Self {
            self.common.root(move |element| element.align_self(align));
            self
        }

        /// Changes the component's outermost element after it is built, for what the
        /// methods above do not cover. Handlers added here run beside the component's own.
        pub fn map(
            mut self,
            change: impl FnOnce(vitral_view::Element) -> vitral_view::Element + 'static,
        ) -> Self {
            self.common.root(change);
            self
        }
    };
}

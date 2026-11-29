//! Looks: how every component appears, kept apart from how it behaves.

use crate::{
    button::ButtonParts,
    image::ImageParts,
    number_field::NumberFieldParts,
    progress::ProgressParts,
    select::{SelectListParts, SelectOptionParts, SelectParts},
    slider::SliderParts,
    text_field::{self, TextFieldParts},
    toggle::{CheckboxParts, RadioGroupParts, RadioParts, SwitchParts},
};
use std::rc::Rc;
use vitral_reactive::{provide_context, use_context};
use vitral_view::{Element, ScrollAxes, column, empty, row};

/// How one kind of component appears. A skin receives the component's parts, its state and
/// the application's content, and returns the elements that show them; it runs once, when
/// the component is built, so what changes goes in closure properties.
///
/// A skin only draws: the component attaches its focus, input and semantics to the element
/// the skin returns. Any function with the right shape is a skin.
pub trait Skin<P>: 'static {
    fn build(&self, parts: P) -> Element;
}

impl<P, F: Fn(P) -> Element + 'static> Skin<P> for F {
    fn build(&self, parts: P) -> Element {
        self(parts)
    }
}

pub(crate) type SharedSkin<P> = Rc<dyn Skin<P>>;

pub(crate) fn shared<P>(skin: impl Skin<P>) -> SharedSkin<P> {
    Rc::new(skin)
}

/// Declares [`Look`] with one skin for each component.
macro_rules! looks {
    ($($(#[$meta:meta])* $field:ident: $parts:ty = $unstyled:expr, $vitral:path, $with:ident;)+) => {
        /// A skin for every component. Start from [`Look::vitral`] or [`Look::unstyled`]
        /// and replace the skins you want.
        #[derive(Clone)]
        pub struct Look {
            $(pub(crate) $field: SharedSkin<$parts>,)+
        }

        impl Look {
            /// Components that draw nothing: only the application's content shows, with
            /// full keyboard and screen reader support. The application draws each state
            /// by replacing skins.
            pub fn unstyled() -> Self {
                Self {
                    $($field: shared($unstyled),)+
                }
            }

            /// Vitral's own look, following the window's theme.
            #[cfg(feature = "vitral-look")]
            pub fn vitral() -> Self {
                Self {
                    $($field: shared($vitral),)+
                }
            }

            $(
                $(#[$meta])*
                pub fn $with(mut self, skin: impl Skin<$parts>) -> Self {
                    self.$field = shared(skin);
                    self
                }
            )+
        }
    };
}

looks! {
    button: ButtonParts = |parts: ButtonParts| row(parts.content),
        crate::vitral_look::button, with_button;
    checkbox: CheckboxParts = |parts: CheckboxParts| row(parts.content),
        crate::vitral_look::checkbox, with_checkbox;
    switch: SwitchParts = |parts: SwitchParts| row(parts.content),
        crate::vitral_look::switch, with_switch;
    radio: RadioParts = |parts: RadioParts| row(parts.content),
        crate::vitral_look::radio, with_radio;
    radio_group: RadioGroupParts = |parts: RadioGroupParts| column(parts.content),
        crate::vitral_look::radio_group, with_radio_group;
    slider: SliderParts = |_: SliderParts| empty(),
        crate::vitral_look::slider, with_slider;
    progress_bar: ProgressParts = |_: ProgressParts| empty(),
        crate::vitral_look::progress_bar, with_progress_bar;
    text_field: TextFieldParts = text_field::unstyled,
        crate::vitral_look::text_field, with_text_field;
    number_field: NumberFieldParts = |parts: NumberFieldParts| text_field::unstyled(parts.field),
        crate::vitral_look::number_field, with_number_field;
    select: SelectParts = |parts: SelectParts| row(parts.display),
        crate::vitral_look::select, with_select;
    select_list: SelectListParts = |parts: SelectListParts| parts.options.scroll(ScrollAxes::Vertical),
        crate::vitral_look::select_list, with_select_list;
    select_option: SelectOptionParts = |parts: SelectOptionParts| row(parts.content),
        crate::vitral_look::select_option, with_select_option;
    image: ImageParts = |parts: ImageParts| parts.picture,
        crate::vitral_look::image, with_image;
}

impl Default for Look {
    /// Vitral's own look, or unstyled when the `vitral-look` feature is off.
    fn default() -> Self {
        #[cfg(feature = "vitral-look")]
        {
            Look::vitral()
        }
        #[cfg(not(feature = "vitral-look"))]
        {
            Look::unstyled()
        }
    }
}

/// Uses `look` for the components built from here on, in the scope that is running and
/// what it builds, including content built later, such as the rows of a list. Call it at
/// the start of the view function for the whole interface, or inside a
/// [`dynamic`](vitral_view::dynamic) or [`for_each`](vitral_view::for_each) closure for
/// that part. A component keeps the look it was built with.
pub fn provide_look(look: Look) {
    provide_context(look);
}

/// The look of the interface being built.
pub fn use_look() -> Look {
    use_context::<Look>().unwrap_or_default()
}

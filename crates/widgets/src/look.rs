//! Looks: how every component appears, kept apart from how it behaves.

use crate::{
    advanced::AdvancedItemParts,
    button::ButtonParts,
    dialog::DialogParts,
    image::ImageParts,
    menu::{MenuItemParts, MenuParts, MenuSeparatorParts},
    number_field::NumberFieldParts,
    popover::PopoverParts,
    progress::ProgressParts,
    select::{SelectListParts, SelectOptionParts, SelectParts},
    slider::SliderParts,
    text_field::{self, TextFieldParts},
    toast::{ToastParts, ToastStackParts},
    toggle::{CheckboxParts, RadioGroupParts, RadioParts, SwitchParts},
};
use std::rc::Rc;
use vitral_core::Color;
use vitral_reactive::{provide_context, use_context};
use vitral_theme::Theme;
use vitral_view::{Element, Overlay, OverlayMotion, ScrollAxes, column, empty, row, use_theme};

type LayerMotion = Rc<dyn Fn(&Theme) -> OverlayMotion>;
type Scrim = Rc<dyn Fn(&Theme) -> Color>;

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
            /// How popovers, menus, dialogs and toasts appear and leave, if over time.
            pub(crate) motion: Option<LayerMotion>,
            /// The color a dialog draws over the interface behind it.
            pub(crate) scrim: Scrim,
        }

        impl Look {
            /// Components that draw nothing: only the application's content shows, with
            /// full keyboard and screen reader support. The application draws each state
            /// by replacing skins.
            pub fn unstyled() -> Self {
                Self {
                    $($field: shared($unstyled),)+
                    motion: None,
                    scrim: Rc::new(|_| Color::TRANSPARENT),
                }
            }

            /// Vitral's own look, following the window's theme.
            #[cfg(feature = "vitral-look")]
            pub fn vitral() -> Self {
                Self {
                    $($field: shared($vitral),)+
                    motion: Some(Rc::new(crate::vitral_look::layer_motion)),
                    scrim: Rc::new(crate::vitral_look::scrim),
                }
            }

            /// How popovers, menus, dialogs and toasts appear and leave. Without this,
            /// the unstyled look shows them at once.
            pub fn with_layer_motion(
                mut self,
                motion: impl Fn(&Theme) -> OverlayMotion + 'static,
            ) -> Self {
                self.motion = Some(Rc::new(motion));
                self
            }

            /// The color a dialog draws over the interface behind it.
            pub fn with_scrim(mut self, scrim: impl Fn(&Theme) -> Color + 'static) -> Self {
                self.scrim = Rc::new(scrim);
                self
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
    grid_cell: AdvancedItemParts = |parts: AdvancedItemParts| parts.content,
        crate::vitral_look::grid_cell, with_grid_cell;
    tree_item: AdvancedItemParts = |parts: AdvancedItemParts| parts.content,
        crate::vitral_look::tree_item, with_tree_item;
    tab: AdvancedItemParts = |parts: AdvancedItemParts| parts.content,
        crate::vitral_look::tab, with_tab;
    splitter: AdvancedItemParts = |parts: AdvancedItemParts| parts.content,
        crate::vitral_look::splitter, with_splitter;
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
    popover: PopoverParts = |parts: PopoverParts| column(parts.content),
        crate::vitral_look::popover, with_popover;
    menu: MenuParts = |parts: MenuParts| parts.items.scroll(ScrollAxes::Vertical),
        crate::vitral_look::menu, with_menu;
    menu_item: MenuItemParts = |parts: MenuItemParts| {
            let label = parts.label;
            row((label, parts.shortcut.unwrap_or_else(empty)))
        },
        crate::vitral_look::menu_item, with_menu_item;
    menu_separator: MenuSeparatorParts = |_: MenuSeparatorParts| empty(),
        crate::vitral_look::menu_separator, with_menu_separator;
    dialog: DialogParts = |parts: DialogParts| column((parts.title, parts.content)),
        crate::vitral_look::dialog, with_dialog;
    toast: ToastParts = |parts: ToastParts| {
            row((parts.message, parts.action.unwrap_or_else(empty), parts.close.unwrap_or_else(empty)))
        },
        crate::vitral_look::toast, with_toast;
    toast_stack: ToastStackParts = |parts: ToastStackParts| parts.toasts,
        crate::vitral_look::toast_stack, with_toast_stack;
}

/// Gives an overlay the look's way of appearing and leaving.
pub(crate) fn layer_motion(overlay: Overlay, look: &Look) -> Overlay {
    match look.motion.clone() {
        Some(motion) => {
            let theme = use_theme();
            overlay.motion(move || theme.with(|theme| motion(theme)))
        }
        None => overlay,
    }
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

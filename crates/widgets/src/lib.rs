//! The basic components of the Vitral UI framework.
//!
//! Every component has two layers. Its **behavior** handles state, input, focus and what
//! assistive technologies are told, and never draws anything. Its **look** is a [`Skin`]:
//! a function from the component's [parts](ButtonParts) to elements, which decides how each
//! state appears. A [`Look`] holds one skin for each component.
//!
//! Without further setup, components use Vitral's own look, following the window's theme.
//! [`Look::unstyled`] draws nothing, for applications with a visual identity of their own.
//! Provide another look to the whole interface, or to part of it, with [`provide_look`], or
//! give one component its own skin with its `skin` method. Behavior stays the same.
//!
//! ```
//! use vitral_reactive::signal;
//! use vitral_view::{column, text};
//! use vitral_widgets::{Emphasis, button};
//!
//! let saved = signal(false);
//! let view = column((
//!     button("Save")
//!         .emphasis(Emphasis::Primary)
//!         .on_click(move || saved.set(true)),
//!     text(move || if saved.get() { "Saved" } else { "Not saved" }),
//! ));
//! ```
//!
//! The components show no words of their own: names, placeholders and formats come from
//! the application, in the user's language.

#[macro_use]
mod common;
mod binding;
mod button;
mod dialog;
mod image;
mod look;
mod menu;
mod number_field;
mod number_format;
mod popover;
mod progress;
mod range;
mod select;
mod slider;
#[cfg(feature = "svg")]
mod svg;
mod text_field;
mod toast;
mod toggle;
#[cfg(feature = "vitral-look")]
pub mod vitral_look;

pub use binding::Binding;
pub use button::{Button, ButtonParts, Emphasis, button};
pub use common::ControlState;
pub use dialog::{Dialog, DialogParts, dialog};
pub use image::{Image, ImageParts, image};
pub use look::{Look, Skin, provide_look, use_look};
pub use menu::{
    Menu, MenuButton, MenuItem, MenuItemMark, MenuItemParts, MenuParts, MenuSeparatorParts,
    context_menu, menu_button,
};
pub use number_field::{NumberField, NumberFieldParts, number_field};
pub use number_format::{NumberFormat, NumberValue};
pub use popover::{Popover, PopoverParts, popover};
pub use progress::{ProgressBar, ProgressParts, progress_bar};
pub use select::{Select, SelectListParts, SelectOption, SelectOptionParts, SelectParts, select};
pub use slider::{Slider, SliderParts, slider};
#[cfg(feature = "svg")]
pub use svg::{SvgImage, svg_image};
pub use text_field::{TextField, TextFieldParts, text_field};
pub use toast::{
    Toast, ToastHost, ToastId, ToastKind, ToastParts, ToastStackParts, Toaster, toast_host, toaster,
};
pub use toggle::{
    Checkbox, CheckboxParts, Radio, RadioGroup, RadioGroupParts, RadioParts, Switch, SwitchParts,
    checkbox, radio, radio_group, switch,
};

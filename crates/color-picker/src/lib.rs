//! A color picker for Vitral.
//!
//! [`color_picker`] shows an area of saturation and brightness, strips of hue and opacity,
//! fields for the hexadecimal and red, green and blue values, and the application's
//! swatches; [`color_button`] shows the color and opens a picker in a popover. Every part
//! works with the keyboard and screen readers.
//!
//! Vitral ships no words: the names of the parts come from the application, through
//! [`ColorLabels`]. Conversions between color models are in [`Hsv`], [`Hsl`] and the hex
//! functions.

mod color;
mod look;
mod picker;
#[cfg(feature = "vitral-look")]
pub mod vitral_look;

pub use color::{Hsl, Hsv, parse_hex, same_rgba8, to_hex, to_rgba8};
pub use look::{
    AreaParts, ColorPickerLook, PickerParts, StripKind, StripParts, SwatchParts, hue_stops,
    provide_color_picker_look, use_color_picker_look,
};
pub use picker::{ColorButton, ColorLabels, ColorPicker, Swatch, color_button, color_picker};

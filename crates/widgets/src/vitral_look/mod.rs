//! Vitral's own look, in its Neutral, Balanced and Glass variants. What floats over the
//! interface uses the theme's materials: translucent, with what is behind blurred, where
//! the variant says so.
//!
//! Each component's appearance in each state comes from a plain style value, such as
//! [`ButtonStyle`], built from the theme. To adjust one, build it, change it and pass it to
//! the matching skin constructor, such as [`button_with`]:
//!
//! ```
//! use vitral_widgets::{Look, vitral_look::{ButtonStyle, button_with}};
//!
//! let rounder = Look::vitral().with_button(button_with(|theme, emphasis| {
//!     let mut style = ButtonStyle::from_theme(theme, emphasis);
//!     style.radius = 999.0;
//!     style
//! }));
//! ```

mod advanced;
mod button;
mod field;
mod image;
mod layer;
mod range;
mod select;
mod style;
mod toggle;

pub use advanced::{
    ItemStyle, SplitterStyle, TabStyle, grid_cell, grid_cell_with, splitter, splitter_with, tab,
    tab_with, tree_item, tree_item_with,
};
pub use button::{ButtonStyle, button, button_with};
pub use field::{FieldStyle, number_field, number_field_with, text_field, text_field_with};
pub use image::image;
pub use layer::{
    DialogStyle, MenuStyle, PanelStyle, ToastStyle, dialog, dialog_with, layer_motion, menu,
    menu_item, menu_item_with, menu_separator, menu_separator_with, menu_with, popover,
    popover_with, scrim, toast, toast_stack, toast_stack_with, toast_with,
};
pub use range::{ProgressStyle, SliderStyle, progress_bar, progress_bar_with, slider, slider_with};
pub use select::{
    SelectStyle, select, select_list, select_list_with, select_option, select_option_with,
    select_with,
};
pub use toggle::{
    ToggleStyle, checkbox, checkbox_with, radio, radio_group, radio_with, switch, switch_with,
};

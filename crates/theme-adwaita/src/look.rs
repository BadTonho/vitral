//! GNOME Adwaita skins built over Vitral's component behaviors.

use vitral_core::{Color, Edges};
use vitral_theme::{StateStyle, Theme};
use vitral_view::{OverlayMotion, Transition};
use vitral_widgets::{
    Emphasis, Look,
    vitral_look::{
        ButtonStyle, DialogStyle, FieldStyle, ItemStyle, MenuStyle, PanelStyle, ProgressStyle,
        SelectStyle, SliderStyle, SplitterStyle, TabStyle, ToastStyle, ToggleStyle, button_with,
        checkbox_with, dialog_with, grid_cell_with, menu_item_with, menu_separator_with, menu_with,
        number_field_with, popover_with, progress_bar_with, radio_with, select_list_with,
        select_option_with, select_with, slider_with, splitter_with, switch_with, tab_with,
        text_field_with, toast_stack_with, toast_with, tree_item_with,
    },
};

fn mix(color: Color, toward: Color, amount: f32) -> Color {
    color.lerp(toward.with_alpha(color.a), amount)
}

fn button_style(theme: &Theme, emphasis: Emphasis) -> ButtonStyle {
    let mut style = ButtonStyle::from_theme(theme, emphasis);
    let colors = &theme.colors;
    style.radius = theme.shape.radii.medium;
    style.padding = Edges::symmetric(6.0, 16.0);
    if emphasis == Emphasis::Normal && !theme.mode.is_high_contrast() {
        let fill = mix(colors.surface, colors.text, 0.08);
        style.background = StateStyle::new(fill)
            .hovered(mix(fill, colors.text, 0.07))
            .pressed(mix(fill, colors.text, 0.14))
            .disabled(colors.disabled_surface);
        style.border = StateStyle::new(Color::TRANSPARENT).disabled(Color::TRANSPARENT);
    }
    style
}

fn field_style(theme: &Theme) -> FieldStyle {
    let mut style = FieldStyle::from_theme(theme);
    let colors = &theme.colors;
    style.radius = theme.shape.radii.medium;
    if !theme.mode.is_high_contrast() {
        let fill = mix(colors.surface, colors.text, 0.06);
        style.background = StateStyle::new(fill).disabled(colors.disabled_surface);
        style.border = StateStyle::new(Color::TRANSPARENT)
            .hovered(colors.border)
            .focused(colors.accent)
            .disabled(Color::TRANSPARENT);
    }
    style
}

fn toggle_style(theme: &Theme) -> ToggleStyle {
    let mut style = ToggleStyle::from_theme(theme);
    style.radius = theme.shape.radii.small;
    style
}

fn slider_style(theme: &Theme) -> SliderStyle {
    let mut style = SliderStyle::from_theme(theme);
    style.track_thickness = 4.0;
    style.thumb_size = 20.0;
    style
}

fn progress_style(theme: &Theme) -> ProgressStyle {
    let mut style = ProgressStyle::from_theme(theme);
    style.thickness = 6.0;
    style
}

fn select_style(theme: &Theme) -> SelectStyle {
    let mut style = SelectStyle::from_theme(theme);
    let colors = &theme.colors;
    style.radius = theme.shape.radii.medium;
    style.list_radius = theme.shape.radii.large;
    style.option_radius = theme.shape.radii.small;
    if !theme.mode.is_high_contrast() {
        let fill = mix(colors.surface, colors.text, 0.08);
        style.background = StateStyle::new(fill)
            .hovered(mix(fill, colors.text, 0.07))
            .pressed(mix(fill, colors.text, 0.14))
            .disabled(colors.disabled_surface);
        style.border = StateStyle::new(Color::TRANSPARENT).disabled(Color::TRANSPARENT);
    }
    style
}

fn panel_style(theme: &Theme) -> PanelStyle {
    let mut style = PanelStyle::from_theme(theme);
    style.radius = theme.shape.radii.large;
    style
}

fn menu_style(theme: &Theme) -> MenuStyle {
    let mut style = MenuStyle::from_theme(theme);
    style.panel = panel_style(theme);
    style.panel.padding = Edges::all(theme.spacing.step(1));
    style.item_radius = theme.shape.radii.small;
    style
}

fn dialog_style(theme: &Theme) -> DialogStyle {
    let mut style = DialogStyle::from_theme(theme);
    style.panel.radius = theme.shape.radii.large;
    style.panel.padding = Edges::all(theme.spacing.step(5));
    style
}

fn toast_style(theme: &Theme) -> ToastStyle {
    let mut style = ToastStyle::from_theme(theme);
    style.panel.radius = theme.shape.radii.large;
    style
}

fn tab_style(theme: &Theme) -> TabStyle {
    let mut style = TabStyle::from_theme(theme);
    style.radius = theme.shape.radii.medium;
    style.selected_background = mix(theme.colors.surface, theme.colors.text, 0.09);
    style.selected_border = Color::TRANSPARENT;
    style.indicator = None;
    style
}

fn item_style(theme: &Theme) -> ItemStyle {
    let mut style = ItemStyle::from_theme(theme);
    style.radius = theme.shape.radii.small;
    style
}

fn splitter_style(theme: &Theme) -> SplitterStyle {
    SplitterStyle::from_theme(theme)
}

fn adwaita_motion(theme: &Theme) -> OverlayMotion {
    OverlayMotion {
        enter: Transition::eased(theme.motion.fast, theme.motion.enter),
        exit: Transition::eased(theme.motion.fast, theme.motion.exit),
        slide: 4.0,
    }
}

fn adwaita_scrim(theme: &Theme) -> Color {
    Color::BLACK.with_alpha(if theme.mode.is_dark() { 0.55 } else { 0.35 })
}

/// Returns the GNOME Adwaita [`Look`] for all Vitral components.
pub fn look() -> Look {
    Look::vitral()
        .with_button(button_with(button_style))
        .with_checkbox(checkbox_with(toggle_style))
        .with_switch(switch_with(toggle_style))
        .with_radio(radio_with(toggle_style))
        .with_slider(slider_with(slider_style))
        .with_progress_bar(progress_bar_with(progress_style))
        .with_text_field(text_field_with(field_style))
        .with_number_field(number_field_with(field_style))
        .with_select(select_with(select_style))
        .with_select_list(select_list_with(select_style))
        .with_select_option(select_option_with(select_style))
        .with_popover(popover_with(panel_style))
        .with_menu(menu_with(menu_style))
        .with_menu_item(menu_item_with(menu_style))
        .with_menu_separator(menu_separator_with(menu_style))
        .with_dialog(dialog_with(dialog_style))
        .with_toast(toast_with(toast_style))
        .with_toast_stack(toast_stack_with(toast_style))
        .with_tab(tab_with(tab_style))
        .with_grid_cell(grid_cell_with(item_style))
        .with_tree_item(tree_item_with(item_style))
        .with_splitter(splitter_with(splitter_style))
        .with_layer_motion(adwaita_motion)
        .with_scrim(adwaita_scrim)
}

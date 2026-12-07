//! Integration tests for the four operating-system looks and themes, reactive
//! system-preference resolution, and the `system_themes` example.

#[allow(dead_code)]
#[path = "../../../vitral/examples/system_themes.rs"]
mod system_themes_example;

use vitral::{
    theme_adwaita, theme_breeze, theme_fluent, theme_macos,
    view::{Role, ThemeChoice, Toggled, View, column, text},
};
use vitral_core::Color;
use vitral_reactive::signal;
use vitral_testing::TestHarness;
use vitral_theme::{ColorScheme, Layer, Mode, SystemPreferences};
use vitral_widgets::{
    Emphasis, GridColumn, Look, Menu, MenuItem, SelectOption, Tab, TreeItem, button, checkbox,
    data_grid, menu_button, number_field, provide_look, radio, radio_group, select, slider, switch,
    tabs, text_field, tree_view,
};

fn build_all_controls() -> impl View {
    let checked = signal(false);
    let switched = signal(true);
    let choice = signal("A");
    let value = signal(25.0);
    let name = signal(String::new());
    let qty = signal(2_u32);
    let picked = signal(Some("One"));
    let tab = signal(0_usize);
    let tree_sel = signal(Some("item1"));
    let tree_expanded = signal(Vec::<&'static str>::new());
    let grid_sel = signal(Some((0_usize, 0_usize)));
    let rows = vec![("Row 1", "Alpha"), ("Row 2", "Beta")];
    let grid_rows = rows.clone();

    column((
        button("Action").emphasis(Emphasis::Primary),
        checkbox(checked, "Check option"),
        switch(switched, "Toggle switch"),
        radio_group((
            radio(choice, "A", "Option A"),
            radio(choice, "B", "Option B"),
        ))
        .accessible_label("Choice"),
        slider(value).accessible_label("Level"),
        text_field(name).accessible_label("Name"),
        number_field(qty).accessible_label("Quantity"),
        select(picked, || {
            vec![
                SelectOption::new(Some("One"), "One"),
                SelectOption::new(Some("Two"), "Two"),
            ]
        })
        .accessible_label("Pick"),
        menu_button("Actions", || {
            Menu::new()
                .item(MenuItem::new("First"))
                .separator()
                .item(MenuItem::new("Second"))
        }),
        tabs(
            "Sections",
            tab,
            vec![
                Tab::new("First tab", || text("Tab 1")),
                Tab::new("Second tab", || text("Tab 2")),
            ],
        ),
        tree_view(
            "Tree",
            || vec![TreeItem::new("item1", "Leaf item")],
            tree_sel,
            tree_expanded,
        ),
        data_grid(
            "Grid",
            vec![GridColumn::new("Key", 80.0), GridColumn::new("Val", 80.0)],
            move || (0..rows.len()).collect(),
            grid_sel,
            move |row, col| match col {
                0 => grid_rows[*row].0.to_owned(),
                _ => grid_rows[*row].1.to_owned(),
            },
        ),
    ))
}

#[test]
fn every_system_look_renders_interacts_and_stays_accessible() {
    type LookCase = (&'static str, ThemeChoice, fn() -> Look);
    let looks: [LookCase; 4] = [
        ("fluent", theme_fluent::theme_choice(), theme_fluent::look),
        ("macos", theme_macos::theme_choice(), theme_macos::look),
        (
            "adwaita",
            theme_adwaita::theme_choice(),
            theme_adwaita::look,
        ),
        ("breeze", theme_breeze::theme_choice(), theme_breeze::look),
    ];

    for (name, choice, make_look) in looks {
        let mut ui = TestHarness::new(800.0, 700.0, move || {
            provide_look(make_look());
            build_all_controls()
        });
        ui.set_theme(choice);
        ui.assert_accessible();
        assert!(ui.take_errors().is_empty(), "{name} light errors");

        ui.click_role(Role::CheckBox, "Check option");
        assert_eq!(
            ui.get_by_role(Role::CheckBox, "Check option").data.toggled,
            Some(Toggled::On),
            "{name} checkbox"
        );

        ui.focus_role(Role::TextInput, "Name");
        ui.type_text("Vitral");
        assert!(ui.has_text("Vitral"), "{name} text input");

        ui.click_role(Role::Tab, "Second tab");
        assert!(ui.has_text("Tab 2"), "{name} tab switch");

        ui.click_role(Role::ComboBox, "Pick");
        ui.click_role(Role::ListBoxOption, "Two");
        assert!(ui.has_text("Two"), "{name} select option");

        ui.set_preferences(SystemPreferences {
            color_scheme: ColorScheme::Dark,
            accent: Some(Color::from_hex("#e81123").unwrap()),
            text_scale: 1.25,
            ..SystemPreferences::default()
        });
        assert_eq!(ui.tree().theme().mode, Mode::Dark, "{name} dark mode");
        ui.assert_accessible();

        ui.set_preferences(SystemPreferences {
            color_scheme: ColorScheme::Light,
            high_contrast: true,
            reduce_motion: true,
            reduce_transparency: true,
            ..SystemPreferences::default()
        });
        assert_eq!(
            ui.tree().theme().mode,
            Mode::HighContrastLight,
            "{name} high contrast"
        );
        assert!(
            !ui.tree()
                .theme()
                .materials
                .get(Layer::Floating)
                .is_translucent(),
            "{name} reduced transparency"
        );
        ui.assert_accessible();
        assert!(ui.take_errors().is_empty(), "{name} final errors");
    }
}

#[test]
fn system_themes_example_switches_every_look_and_mode() {
    let mut ui = TestHarness::new(960.0, 760.0, system_themes_example::system_themes);
    ui.assert_accessible();
    ui.click_role(Role::Button, "Primary");
    assert!(ui.has_text("Clicks: 1"));

    for label in [
        "Vitral Neutral",
        "Vitral Balanced",
        "Vitral Glass",
        "Windows 11 (Fluent)",
        "macOS",
        "GNOME (Adwaita)",
        "KDE (Breeze)",
    ] {
        ui.focus_role(Role::ComboBox, "Look");
        ui.press("Enter");
        ui.click_role(Role::ListBoxOption, label);
        assert!(ui.has_text("Clicks: 1"), "{label} preserves state");
        ui.assert_accessible();
    }

    ui.focus_role(Role::ComboBox, "Mode");
    ui.press("Enter");
    ui.click_role(Role::ListBoxOption, "Dark");
    assert_eq!(ui.tree().theme().mode, Mode::Dark);
    assert!(ui.take_errors().is_empty());
}

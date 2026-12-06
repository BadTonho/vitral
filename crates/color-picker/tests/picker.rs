//! The color picker as people use it: pointing, the keyboard, typing values and swatches.

use vitral_color_picker::{ColorLabels, Hsv, Swatch, color_button, color_picker, to_hex};
use vitral_core::{Color, Point};
use vitral_reactive::signal;
use vitral_render::Primitive;
use vitral_testing::TestHarness;
use vitral_view::Role;

fn labels() -> ColorLabels {
    ColorLabels {
        area: "Saturation and brightness".into(),
        hue: "Hue".into(),
        alpha: "Opacity".into(),
        hex: "Hex".into(),
        red: "Red".into(),
        green: "Green".into(),
        blue: "Blue".into(),
        ..ColorLabels::default()
    }
}

fn hex(text: &str) -> Color {
    Color::from_hex(text).unwrap()
}

fn input_value(ui: &mut TestHarness, name: &str) -> String {
    let node = ui.get_by_role(Role::TextInput, name);
    node.text.map(|text| text.text).unwrap_or_default()
}

#[test]
fn every_part_is_named_and_shows_the_color() {
    let color = signal(hex("#ff0000"));
    let mut ui = TestHarness::new(420.0, 520.0, move || color_picker(color, labels()));
    let area = ui.get_by_role(Role::Slider, "Saturation and brightness");
    assert_eq!(area.data.value.as_deref(), Some("100%, 100%"));
    assert_eq!(
        ui.get_by_role(Role::Slider, "Hue").data.value.as_deref(),
        Some("0°")
    );
    assert_eq!(
        ui.get_by_role(Role::Slider, "Opacity")
            .data
            .value
            .as_deref(),
        Some("100%")
    );
    assert_eq!(input_value(&mut ui, "Hex"), "#ff0000");
    assert!(
        ui.scene()
            .items()
            .iter()
            .any(|item| matches!(item.primitive, Primitive::Canvas { .. }))
    );
    ui.assert_accessible();
}

#[test]
fn pointing_in_the_area_picks_saturation_and_brightness() {
    let color = signal(hex("#ff0000"));
    let mut ui = TestHarness::new(420.0, 520.0, move || color_picker(color, labels()));
    let area = ui
        .get_by_role(Role::Slider, "Saturation and brightness")
        .bounds;
    // The middle: half saturated, half bright.
    ui.click(Point::new(
        area.origin.x + area.size.width / 2.0,
        area.origin.y + area.size.height / 2.0,
    ));
    let picked = Hsv::from_color(color.get());
    assert!((picked.s - 0.5).abs() < 0.02, "{picked:?}");
    assert!((picked.v - 0.5).abs() < 0.02, "{picked:?}");
    assert_eq!(picked.h, 0.0);
    // Dragging past the corner stops at white.
    ui.drag(
        Point::new(area.origin.x + 10.0, area.origin.y + 10.0),
        Point::new(area.origin.x - 50.0, area.origin.y - 50.0),
    );
    assert_eq!(to_hex(color.get(), false), "#ffffff");
}

#[test]
fn the_keyboard_steps_the_area_and_the_strips() {
    let color = signal(Hsv::new(200.0, 0.5, 0.5, 1.0).to_color());
    let mut ui = TestHarness::new(420.0, 520.0, move || color_picker(color, labels()));
    ui.focus_role(Role::Slider, "Saturation and brightness");
    ui.press("ArrowRight");
    ui.press("Shift+ArrowUp");
    let stepped = Hsv::from_color(color.get());
    assert!((stepped.s - 0.51).abs() < 0.01, "{stepped:?}");
    assert!((stepped.v - 0.6).abs() < 0.01, "{stepped:?}");
    ui.focus_role(Role::Slider, "Hue");
    ui.press("PageUp");
    assert!((Hsv::from_color(color.get()).h - 230.0).abs() < 1.0);
    ui.focus_role(Role::Slider, "Opacity");
    ui.press("Home");
    assert_eq!(color.get().a, 0.0);
    assert_eq!(input_value(&mut ui, "Hex").len(), "#rrggbbaa".len());
}

#[test]
fn gray_keeps_its_hue_so_the_area_does_not_jump() {
    let color = signal(Hsv::new(200.0, 0.8, 0.8, 1.0).to_color());
    let mut ui = TestHarness::new(420.0, 520.0, move || color_picker(color, labels()));
    ui.focus_role(Role::Slider, "Saturation and brightness");
    ui.press("Home");
    assert_eq!(Hsv::from_color(color.get()).s, 0.0);
    assert_eq!(
        ui.get_by_role(Role::Slider, "Hue").data.value.as_deref(),
        Some("200°")
    );
    ui.press("End");
    assert!((Hsv::from_color(color.get()).h - 200.0).abs() < 1.0);
}

#[test]
fn typed_values_change_the_color() {
    let color = signal(hex("#000000"));
    let changes = signal(0);
    let mut ui = TestHarness::new(420.0, 520.0, move || {
        color_picker(color, labels()).on_change(move |_| changes.update(|count| *count += 1))
    });
    ui.focus_role(Role::TextInput, "Hex");
    ui.press("Mod+A");
    ui.type_text("2463d9");
    ui.press("Enter");
    assert_eq!(to_hex(color.get(), true), "#2463d9");
    assert_eq!(input_value(&mut ui, "Hex"), "#2463d9");
    assert_eq!(changes.get(), 1);

    ui.press("Mod+A");
    ui.type_text("not a color");
    ui.press("Enter");
    assert_eq!(to_hex(color.get(), true), "#2463d9");
    assert!(ui.get_by_role(Role::TextInput, "Hex").data.invalid);

    ui.focus_role(Role::SpinButton, "Red");
    ui.press("Mod+A");
    ui.type_text("255");
    ui.press("Enter");
    assert_eq!(to_hex(color.get(), true), "#ff63d9");
}

#[test]
fn swatches_pick_at_once_and_alpha_can_be_left_out() {
    let color = signal(hex("#000000"));
    let mut ui = TestHarness::new(420.0, 520.0, move || {
        color_picker(color, labels()).alpha(false).swatches(vec![
            Swatch::new(hex("#0f7f7a80"), "Teal"),
            Swatch::new(hex("#c4530d"), "Rust"),
        ])
    });
    assert!(ui.find_role(Role::Slider, "Opacity").is_none());
    assert!(ui.find_role(Role::SpinButton, "Opacity").is_none());
    ui.click_role(Role::Button, "Teal");
    // Without alpha, the swatch's opacity is dropped.
    assert_eq!(to_hex(color.get(), true), "#0f7f7a");
    ui.focus_role(Role::Button, "Rust");
    ui.press("Enter");
    assert_eq!(to_hex(color.get(), true), "#c4530d");
}

#[test]
fn the_picker_follows_the_application() {
    let color = signal(hex("#ff0000"));
    let mut ui = TestHarness::new(420.0, 520.0, move || color_picker(color, labels()));
    color.set(hex("#00ff00"));
    assert_eq!(input_value(&mut ui, "Hex"), "#00ff00");
    assert_eq!(
        ui.get_by_role(Role::Slider, "Hue").data.value.as_deref(),
        Some("120°")
    );
}

#[test]
fn a_color_button_opens_a_picker() {
    let color = signal(hex("#2463d9"));
    let mut ui = TestHarness::new(500.0, 600.0, move || {
        color_button(color, labels()).accessible_label("Label color")
    });
    ui.click_role(Role::Button, "Label color, #2463d9");
    assert!(ui.find_role(Role::Slider, "Hue").is_some());
    ui.focus_role(Role::Slider, "Hue");
    ui.press("Home");
    assert!(
        ui.find_role(Role::Button, "Label color, #d92424").is_some(),
        "{:?}",
        to_hex(color.get(), true)
    );
    ui.press("Escape");
    assert!(ui.find_role(Role::Slider, "Hue").is_none());
}

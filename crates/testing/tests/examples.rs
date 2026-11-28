//! The examples shipped with the `vitral` crate, driven like a user would.

// The example files themselves, so the tests cover exactly what `cargo run --example` shows.
#[allow(dead_code)]
#[path = "../../vitral/examples/counter.rs"]
mod counter;
#[allow(dead_code)]
#[path = "../../vitral/examples/form.rs"]
mod form;
#[allow(dead_code)]
#[path = "../../vitral/examples/hello.rs"]
mod hello;
#[allow(dead_code)]
#[path = "../../vitral/examples/log_viewer.rs"]
mod log_viewer;
#[allow(dead_code)]
#[path = "../../vitral/examples/notes.rs"]
mod notes;
#[allow(dead_code)]
#[path = "../../vitral/examples/themes.rs"]
mod themes;

use vitral::{
    Color, Point,
    render::Primitive,
    theme::{ColorScheme, Mode, SystemPreferences, Variant},
    view::ScrollDelta,
};
use vitral_testing::{HarnessOptions, TestHarness};

/// The examples bind `Mod+` shortcuts for the platform they run on, so their tests press
/// them with the same platform's conventions.
fn host() -> HarnessOptions {
    HarnessOptions::default()
}

#[test]
fn the_counter_counts_clicks() {
    let mut ui = TestHarness::new(360.0, 240.0, counter::counter);
    assert!(ui.has_text("Clicks: 0"));
    ui.click_text("Add");
    ui.click_text("Add");
    assert!(ui.has_text("Clicks: 2"), "{:?}", ui.texts());
}

#[test]
fn the_counter_button_darkens_under_the_pointer() {
    let mut ui = TestHarness::new(360.0, 240.0, counter::counter);
    let background = |ui: &mut TestHarness| {
        ui.scene()
            .items()
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::Box { paint, .. } => Some(paint.background),
                _ => None,
            })
            .expect("the button has a background")
    };
    let resting = background(&mut ui);
    let button = ui.find_text("Add").unwrap();
    ui.move_pointer(Point::new(button.origin.x + 1.0, button.origin.y + 1.0));
    let hovered = background(&mut ui);
    assert_ne!(resting, hovered);
    ui.move_pointer(Point::new(1.0, 1.0));
    assert_eq!(background(&mut ui), resting);
}

#[test]
fn the_counter_is_centered_and_follows_the_window_size() {
    let mut ui = TestHarness::new(360.0, 240.0, counter::counter);
    let label = ui.find_text("Clicks: 0").unwrap();
    let center_x = label.origin.x + label.size.width / 2.0;
    assert!((center_x - 180.0).abs() < 1.0, "centered: {label:?}");
    ui.resize(600.0, 400.0);
    let label = ui.find_text("Clicks: 0").unwrap();
    assert!((label.origin.x + label.size.width / 2.0 - 300.0).abs() < 1.0);
}

#[test]
fn the_counter_draws_on_a_gpu() {
    let mut ui = TestHarness::new(360.0, 240.0, counter::counter);
    let image = match ui.render_image(1.0) {
        Ok(image) => image,
        Err(error) if std::env::var_os("VITRAL_REQUIRE_GPU").is_some() => {
            panic!("VITRAL_REQUIRE_GPU is set but rendering failed: {error}")
        }
        Err(error) => {
            eprintln!("SKIPPED: no graphics adapter on this machine ({error})");
            return;
        }
    };
    let button = ui.find_text("Add").unwrap();
    // Inside the button's padding, left of the text: the button color.
    let pixel = image
        .pixel(
            button.origin.x as u32 - 10,
            (button.origin.y + button.size.height / 2.0) as u32,
        )
        .unwrap();
    let blue = Color::from_hex("#3366ff").unwrap();
    let expected = [
        (blue.r * 255.0).round() as u8,
        (blue.g * 255.0).round() as u8,
        (blue.b * 255.0).round() as u8,
    ];
    for (actual, expected) in pixel.iter().zip(expected) {
        assert!(actual.abs_diff(expected) <= 2, "{pixel:?}");
    }
    assert_eq!(
        image.pixel(2, 2).unwrap(),
        [255, 255, 255, 255],
        "background"
    );
}

#[test]
fn hello_follows_dark_mode() {
    let mut ui = TestHarness::new(480.0, 320.0, hello::hello);
    assert!(ui.has_text("Hello, world"));
    ui.set_preferences(SystemPreferences {
        color_scheme: ColorScheme::Dark,
        ..SystemPreferences::default()
    });
    assert_eq!(ui.tree().theme().mode, Mode::Dark);
    let card = ui
        .scene()
        .items()
        .iter()
        .find_map(|item| match &item.primitive {
            Primitive::Box { paint, .. } => Some(paint.background),
            _ => None,
        })
        .unwrap();
    assert_eq!(card, ui.tree().theme().colors.raised_surface);
}

#[test]
fn the_form_checks_its_fields_and_sends_with_enter() {
    let mut ui = TestHarness::with_options(420.0, 420.0, host(), form::form);
    ui.tab();
    ui.type_text("Ada");
    ui.press("Enter");
    assert!(ui.has_text("Please enter an email address."));
    ui.tab();
    ui.type_text("ada@example.com");
    ui.press("Enter");
    assert!(ui.has_text("Thanks, Ada!"), "{:?}", ui.texts());
}

#[test]
fn the_form_sends_with_its_shortcut_and_its_button() {
    let mut ui = TestHarness::with_options(420.0, 420.0, host(), form::form);
    ui.click_text("Sign up");
    assert!(ui.has_text("Please enter your name."));
    ui.tab();
    ui.type_text("Grace");
    ui.tab();
    ui.type_text("grace@example.com");
    ui.press("Mod+Enter");
    assert!(ui.has_text("Thanks, Grace!"));
}

#[test]
fn notes_are_added_edited_and_copied() {
    let mut ui = TestHarness::with_options(720.0, 480.0, host(), notes::notes);
    assert!(ui.has_text("Groceries"));
    ui.press("Mod+N");
    assert!(ui.has_text("Empty note"));
    ui.type_text("Ideas");
    ui.press("Enter");
    ui.type_text("A garden");
    assert!(ui.has_text("Ideas"), "{:?}", ui.texts());
    // Undo removes the last word typed.
    ui.press("Mod+Z");
    ui.press("Mod+Shift+C");
    assert_eq!(
        ui.clipboard().contents().as_deref(),
        Some(
            "Ideas
A"
        )
    );
    // Going back to the first note shows its text in the editor.
    ui.click_text("Groceries");
    assert!(ui.has_text(
        "Groceries
Bread, apples, coffee"
    ));
}

#[test]
fn the_log_viewer_filters_and_scrolls_a_long_log() {
    let mut ui = TestHarness::with_options(760.0, 520.0, host(), log_viewer::log_viewer);
    assert!(ui.has_text(&format!("{} lines", log_viewer::LINES)));
    assert!(ui.has_text(&log_viewer::line(0)));
    // Only the rows in view, plus a margin, exist.
    assert!(
        ui.tree().element_count() < 200,
        "{}",
        ui.tree().element_count()
    );
    ui.press("Mod+End");
    ui.scene();
    assert!(ui.has_text(&log_viewer::line(log_viewer::LINES - 1)));
    ui.press("Mod+F");
    ui.type_text("ERROR");
    let errors = (0..log_viewer::LINES).filter(|n| n % 17 == 0).count();
    assert!(ui.has_text(&format!("{errors} lines")), "{:?}", ui.texts());
    assert!(ui.has_text(&log_viewer::line(0)));
    assert!(!ui.has_text(&log_viewer::line(1)));
    // Past the rows kept just outside the view.
    ui.scroll(
        Point::new(300.0, 300.0),
        ScrollDelta::Lines { x: 0.0, y: 10.0 },
    );
    assert!(!ui.has_text(&log_viewer::line(0)));
    ui.press("Escape");
    assert!(ui.has_text(&format!("{} lines", log_viewer::LINES)));
}

#[test]
fn the_theme_gallery_switches_variant_and_mode() {
    let mut ui = TestHarness::new(640.0, 560.0, themes::themes);
    assert!(ui.has_text("Balanced · Light · floating layers translucent"));
    ui.click_text("Neutral");
    assert!(ui.has_text("Neutral · Light · floating layers opaque"));
    ui.click_text("High contrast");
    assert!(ui.has_text("Balanced · HighContrastDark · floating layers opaque"));
    assert_eq!(ui.tree().theme().variant, Variant::Balanced);
    ui.click_text("Glass");
    ui.set_preferences(SystemPreferences {
        color_scheme: ColorScheme::Dark,
        ..SystemPreferences::default()
    });
    assert!(ui.has_text("Glass · Dark · floating layers translucent"));
}

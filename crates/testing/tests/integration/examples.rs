//! The examples shipped with the `vitral` crate, driven like a user would.

// The example files themselves, so the tests cover exactly what `cargo run --example` shows.
#[allow(dead_code)]
#[path = "../../../vitral/examples/booking_form.rs"]
mod booking_form;
#[allow(dead_code)]
#[path = "../../../vitral/examples/counter.rs"]
mod counter;
#[allow(dead_code)]
#[path = "../../../vitral/examples/custom_look.rs"]
mod custom_look;
#[allow(dead_code)]
#[path = "../../../vitral/examples/dashboard.rs"]
mod dashboard;
#[allow(dead_code)]
#[path = "../../../vitral/examples/form.rs"]
mod form;
#[allow(dead_code)]
#[path = "../../../vitral/examples/gallery.rs"]
mod gallery;
#[allow(dead_code)]
#[path = "../../../vitral/examples/hello.rs"]
mod hello;
#[allow(dead_code)]
#[path = "../../../vitral/examples/log_viewer.rs"]
mod log_viewer;
#[allow(dead_code)]
#[path = "../../../vitral/examples/notes.rs"]
mod notes;
#[allow(dead_code)]
#[path = "../../../vitral/examples/order_form.rs"]
mod order_form;
#[allow(dead_code)]
#[path = "../../../vitral/examples/photo_library.rs"]
mod photo_library;
#[allow(dead_code)]
#[path = "../../../vitral/examples/preferences.rs"]
mod preferences;
#[allow(dead_code)]
#[path = "../../../vitral/examples/sales_dashboard.rs"]
mod sales_dashboard;
#[allow(dead_code)]
#[path = "../../../vitral/examples/source_browser.rs"]
mod source_browser;
#[allow(dead_code)]
#[path = "../../../vitral/examples/themes.rs"]
mod themes;

use vitral::{
    Color, Point,
    render::Primitive,
    theme::{ColorScheme, Mode, SystemPreferences, Variant},
    view::{Role, ScrollDelta},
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
    let blue: Color = ui.tree().theme().colors.accent;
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

#[test]
fn the_gallery_is_accessible_in_every_style_and_mode() {
    let mut ui = TestHarness::new(760.0, 720.0, gallery::gallery);
    ui.assert_accessible();
    ui.click_role(Role::Button, "Primary");
    assert!(ui.has_text("Clicks: 1"));
    // What was typed is kept when the components are built again in another style.
    ui.focus_role(Role::TextInput, "Name");
    ui.type_text("Ada");
    for style in ["Neutral", "Unstyled", "Balanced"] {
        ui.focus_role(Role::ComboBox, "Style");
        ui.press("Enter");
        ui.click_role(Role::ListBoxOption, style);
        assert!(ui.has_text("Ada"), "{style}");
        assert!(ui.has_text("Clicks: 1"), "{style}");
        ui.assert_accessible();
    }
    ui.focus_role(Role::ComboBox, "Mode");
    ui.press("Enter");
    ui.click_role(Role::ListBoxOption, "High contrast dark");
    assert_eq!(ui.tree().theme().mode, Mode::HighContrastDark);
    ui.click_role(Role::Switch, "Disable all");
    assert!(ui.get_by_role(Role::Button, "Primary").disabled);
    assert!(ui.take_errors().is_empty());
}

#[test]
fn the_player_preferences_follow_their_controls() {
    let mut ui = TestHarness::new(480.0, 560.0, preferences::preferences);
    ui.assert_accessible();
    ui.focus_role(Role::Slider, "Volume");
    ui.press("Right");
    ui.focus_role(Role::SpinButton, "Crossfade");
    ui.press("Up");
    ui.focus_role(Role::RadioButton, "Standard");
    ui.press("Down");
    ui.focus_role(Role::ComboBox, "Output");
    ui.type_text("h");
    assert!(
        ui.has_text("High quality · 75 % · 5 s crossfade · headphones"),
        "{:?}",
        ui.texts()
    );
}

#[test]
fn the_order_form_validates_and_totals() {
    let mut ui = TestHarness::with_options(520.0, 640.0, host(), order_form::order_form);
    ui.assert_accessible();
    let place = |ui: &mut TestHarness| {
        ui.focus_role(Role::Button, "Place order");
        ui.press("Enter");
    };
    place(&mut ui);
    assert!(ui.has_text("Enter the supplier."));
    ui.focus_role(Role::TextInput, "Supplier");
    ui.type_text("Acme");
    ui.focus_role(Role::ComboBox, "Payment");
    ui.press("Enter");
    ui.press("Enter");
    ui.focus_role(Role::SpinButton, "Quantity");
    ui.press("Mod+A");
    ui.type_text("1000");
    ui.focus_role(Role::SpinButton, "Unit price");
    ui.press("Mod+A");
    ui.type_text("2.5");
    ui.tab();
    assert!(ui.has_text("Total: $2,500.00"), "{:?}", ui.texts());
    ui.focus_role(Role::CheckBox, "Urgent delivery (+10 %)");
    ui.press("Space");
    assert!(ui.has_text("Total: $2,750.00"));
    place(&mut ui);
    assert!(ui.has_text("Accept the purchase terms."));
    ui.focus_role(Role::CheckBox, "I accept the purchase terms");
    ui.press("Space");
    place(&mut ui);
    assert!(ui.has_text("Order placed."));
}

#[test]
fn the_dashboard_moves_jobs_along_and_draws_its_charts() {
    let mut ui = TestHarness::new(640.0, 520.0, dashboard::dashboard);
    ui.assert_accessible();
    let images = ui
        .scene()
        .items()
        .iter()
        .filter(|item| matches!(item.primitive, Primitive::Image { .. }))
        .count();
    assert_eq!(images, 3);
    assert!(ui.has_text("40 % done"));
    ui.click_text("Advance");
    assert!(ui.has_text("50 % done"));
    ui.click_text("Reset");
    assert!(ui.has_text("Waiting to start"));
}

#[test]
fn the_custom_look_keeps_the_behavior() {
    let mut ui = TestHarness::new(440.0, 460.0, custom_look::custom_look);
    ui.assert_accessible();
    ui.tab();
    ui.tab();
    ui.press("Space");
    assert!(ui.has_text("Starting over"));
    ui.focus_role(Role::Slider, "Music");
    ui.press("Left");
    assert!(ui.has_text("Music 50"));
    ui.focus_role(Role::Switch, "Vibration");
    ui.press("Space");
    assert!(ui.has_text("▯▯"));
}

#[test]
fn the_photo_library_deletes_with_a_way_back() {
    use vitral::view::Role;
    let mut ui = TestHarness::new(760.0, 560.0, photo_library::photo_library);
    ui.set_preferences(SystemPreferences {
        reduce_motion: true,
        ..SystemPreferences::default()
    });
    ui.assert_accessible();
    ui.click_role(Role::Button, "Actions for Harbor");
    ui.click_text("Delete…");
    ui.get_by_role(Role::AlertDialog, "Delete this photo?");
    ui.click_text("Delete");
    assert!(ui.has_text("Deleted Harbor"));
    assert!(ui.has_text("4 photos"));
    ui.click_text("Undo");
    assert!(ui.has_text("5 photos"));

    // Opening a photo asks for a window.
    ui.click_role(Role::Button, "Actions for Dunes");
    ui.click_text("Open in a window");
    assert!(matches!(
        ui.take_window_commands().as_slice(),
        [vitral::view::WindowCommand::Open { options, .. }] if options.title == "Dunes"
    ));
}

#[test]
fn the_sales_dashboard_filters_and_grows() {
    let mut ui = TestHarness::new(1000.0, 700.0, sales_dashboard::sales_dashboard);
    let revenue = ui.get_by_role(Role::Figure, "Revenue by region");
    assert_eq!(
        revenue.data.description.as_deref(),
        Some("Monthly revenue in thousands of dollars, by region")
    );
    assert!(ui.has_text("Jan"));
    // The last month in the tooltip is June until one is added.
    ui.focus_role(Role::Figure, "Revenue by region");
    ui.press("End");
    assert!(ui.has_text("Jun"), "{:?}", ui.texts());
    ui.click_text("Add a month");
    ui.focus_role(Role::Figure, "Revenue by region");
    ui.press("End");
    assert!(ui.has_text("Jul"), "{:?}", ui.texts());
    // The legend lists every region until one is chosen.
    assert!(ui.has_text("West"));
    ui.press("Home");
    assert!(ui.has_text("North: $120k"), "{:?}", ui.texts());
    ui.focus_role(Role::Figure, "Revenue by product");
    ui.press("ArrowRight");
    assert!(
        ui.texts()
            .iter()
            .any(|text| text.text.starts_with("Subscriptions: $"))
    );
}

#[test]
fn the_booking_form_counts_nights_and_skips_booked_days() {
    let mut ui = TestHarness::new(820.0, 760.0, booking_form::booking_form);
    assert!(ui.has_text("Choose your dates"));
    let days = ui.all_by_role(Role::GridCell);
    assert_eq!(days.len(), 42);
    let free = days
        .iter()
        .find(|day| !day.disabled)
        .expect("a day that can be booked")
        .name
        .clone();
    ui.click_role(Role::GridCell, &free);
    assert!(
        ui.texts()
            .iter()
            .any(|text| text.text.starts_with("1 night from")),
        "{:?}",
        ui.texts()
    );
    assert!(
        ui.all_by_role(Role::GridCell)
            .iter()
            .any(|day| day.disabled)
    );
    ui.click_role(Role::Button, "Tag color, #2463d9");
    ui.click_role(Role::Button, "Teal");
    ui.press("Escape");
    assert!(ui.find_role(Role::Button, "Tag color, #0f7f7a").is_some());
}

#[test]
fn the_source_browser_opens_files_and_finds_in_them() {
    let mut ui = TestHarness::new(1100.0, 720.0, source_browser::source_browser);
    assert!(ui.find_role(Role::Document, "main.rs").is_some());
    assert!(ui.has_text("fn"), "highlighted tokens");
    // README.md opens beside the other files, and closes again.
    ui.click_role(Role::Button, "README.md");
    assert!(ui.find_role(Role::Document, "README.md").is_some());
    assert!(ui.has_text("0 matches in README.md"));
    let close = ui.all_by_role(Role::Button);
    let readme = ui.get_by_role(Role::Tab, "README.md").bounds;
    let button = close
        .iter()
        .find(|button| button.name == "Close" && readme.contains(button.bounds.origin))
        .expect("the README tab closes");
    let point = Point::new(
        button.bounds.origin.x + button.bounds.size.width / 2.0,
        button.bounds.origin.y + button.bounds.size.height / 2.0,
    );
    ui.click(point);
    assert!(ui.find_role(Role::Document, "README.md").is_none());
    // The tab before it is shown, and finding marks matches in it.
    ui.click_role(Role::TextInput, "Find");
    ui.type_text("word");
    assert!(ui.has_text("4 matches in count.rs"));
    ui.click_role(Role::Tab, "main.rs");
    assert!(ui.has_text("6 matches in main.rs"));
}

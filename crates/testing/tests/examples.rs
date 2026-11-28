//! The examples shipped with the `vitral` crate, driven like a user would.

// The example file itself, so the test covers exactly what `cargo run --example` shows.
#[allow(dead_code)]
#[path = "../../vitral/examples/counter.rs"]
mod counter;

use vitral::{Color, Point, render::Primitive};
use vitral_testing::TestHarness;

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

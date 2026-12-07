//! Images: their size, how they fit and what screen readers are told.

use vitral_core::{Bitmap, Rect};
use vitral_layout::{Align, Length};
use vitral_reactive::signal;
use vitral_render::Primitive;
use vitral_testing::TestHarness;
use vitral_view::{Fit, Role, column, text};
use vitral_widgets::image;

fn solid(width: u32, height: u32) -> Bitmap {
    Bitmap::from_rgba8(width, height, vec![200; (width * height * 4) as usize]).expect("valid")
}

/// The area and the part of the image drawn.
fn drawn(ui: &mut TestHarness) -> Vec<(Rect, Rect)> {
    ui.scene()
        .items()
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::Image { rect, source, .. } => Some((*rect, *source)),
            _ => None,
        })
        .collect()
}

fn framed(bitmap: Bitmap, fit: Fit, width: f32, height: f32) -> (Rect, Rect) {
    let mut ui = TestHarness::new(400.0, 400.0, || {
        column(
            image(bitmap)
                .fit(fit)
                .width(Length::Px(width))
                .height(Length::Px(height))
                .decorative(),
        )
        .align_items(Align::Start)
    });
    drawn(&mut ui)[0]
}

#[test]
fn each_fit_places_the_image_as_its_name_says() {
    let all = Rect::new(0.0, 0.0, 1.0, 1.0);
    // A wide image in a square.
    assert_eq!(
        framed(solid(40, 20), Fit::Contain, 100.0, 100.0),
        (Rect::new(0.0, 25.0, 100.0, 50.0), all)
    );
    assert_eq!(
        framed(solid(40, 20), Fit::Fill, 100.0, 100.0),
        (Rect::new(0.0, 0.0, 100.0, 100.0), all)
    );
    assert_eq!(
        framed(solid(40, 20), Fit::Cover, 100.0, 100.0),
        (
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Rect::new(0.25, 0.0, 0.5, 1.0)
        )
    );
    assert_eq!(
        framed(solid(40, 20), Fit::None, 100.0, 100.0),
        (Rect::new(30.0, 40.0, 40.0, 20.0), all)
    );
    // Larger than its place, it is cut off around its middle.
    assert_eq!(
        framed(solid(200, 100), Fit::None, 100.0, 100.0),
        (
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Rect::new(0.25, 0.0, 0.5, 1.0)
        )
    );
}

#[test]
fn an_image_takes_its_size_from_its_pixels_and_keeps_its_shape() {
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 600.0, || {
        let source = signal(solid(120, 60));
        handle = Some(source);
        column((
            image(move || source.get()).pixel_density(2.0).decorative(),
            image(solid(100, 50)).width(Length::Px(40.0)).decorative(),
            image(solid(1000, 500)).decorative(),
            text("below"),
        ))
        .align_items(Align::Start)
    });
    let sizes = |ui: &mut TestHarness| -> Vec<(f32, f32)> {
        drawn(ui)
            .into_iter()
            .map(|(area, _)| (area.size.width, area.size.height))
            .collect()
    };
    // Natural at two pixels each, sized by the width, and shrunk to the window.
    assert_eq!(sizes(&mut ui), [(60.0, 30.0), (40.0, 20.0), (300.0, 150.0)]);
    assert_eq!(ui.find_text("below").expect("shown").origin.y, 200.0);
    handle.expect("the view ran").set(solid(200, 200));
    assert_eq!(sizes(&mut ui)[0], (100.0, 100.0));
}

#[test]
fn images_are_named_or_decorative() {
    let mut ui = TestHarness::new(200.0, 200.0, || {
        column((
            image(solid(10, 10)).accessible_label("A red door"),
            image(solid(10, 10)).decorative(),
        ))
    });
    let images = ui.all_by_role(Role::Image);
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].name, "A red door");
    ui.assert_accessible();
}

#[test]
#[should_panic(expected = "elements without a name")]
fn an_image_that_is_neither_is_reported() {
    let mut ui = TestHarness::new(200.0, 200.0, || image(solid(10, 10)));
    ui.assert_accessible();
}

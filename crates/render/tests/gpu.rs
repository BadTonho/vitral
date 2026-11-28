//! Draws scenes on a real (or software) GPU and checks the pixels.
//!
//! Without a graphics adapter these tests print why they were skipped. Set
//! `VITRAL_REQUIRE_GPU=1` to make a missing adapter fail instead; CI does this where an adapter
//! is known to exist, so a skip there never passes silently.

use vitral_core::{Border, Color, Corners, Point, Rect, Shadow};
use vitral_render::{BoxPaint, Image, Renderer, Scene};
use vitral_text::{TextStyle, TextSystem};

fn text_system() -> TextSystem {
    let inter = include_bytes!("../../../testdata/fonts/Inter-Regular.ttf");
    TextSystem::with_fonts([inter.to_vec()])
}

fn renderer() -> Option<Renderer> {
    match Renderer::headless() {
        Ok(renderer) => Some(renderer),
        Err(error) if std::env::var_os("VITRAL_REQUIRE_GPU").is_some() => {
            panic!("VITRAL_REQUIRE_GPU is set but no adapter is available: {error}")
        }
        Err(error) => {
            eprintln!("SKIPPED: no graphics adapter on this machine ({error})");
            None
        }
    }
}

fn render(scene: &Scene, text: &mut TextSystem, size: u32, scale: f32) -> Option<Image> {
    let mut renderer = renderer()?;
    Some(
        renderer
            .render_image(scene, text, size, size, scale, Color::WHITE)
            .expect("the image is read back"),
    )
}

fn close(actual: [u8; 4], expected: [u8; 4]) -> bool {
    actual.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2)
}

#[test]
fn rounded_boxes_borders_and_clipping() {
    let mut scene = Scene::new();
    scene.draw_box(
        Rect::new(8.0, 8.0, 48.0, 48.0),
        BoxPaint {
            background: Color::rgba(1.0, 0.0, 0.0, 1.0),
            corners: Corners::all(16.0),
            border: Border::new(4.0, Color::rgba(0.0, 0.0, 1.0, 1.0)),
        },
    );
    scene.push_clip(Rect::new(0.0, 60.0, 30.0, 4.0));
    scene.draw_box(
        Rect::new(0.0, 56.0, 64.0, 8.0),
        BoxPaint {
            background: Color::rgba(0.0, 1.0, 0.0, 1.0),
            ..BoxPaint::default()
        },
    );
    scene.pop_clip();
    let Some(image) = render(&scene, &mut text_system(), 64, 1.0) else {
        return;
    };
    let at = |x, y| image.pixel(x, y).unwrap();
    assert!(close(at(32, 32), [255, 0, 0, 255]), "center is the fill");
    assert!(close(at(32, 9), [0, 0, 255, 255]), "top edge is the border");
    assert!(
        close(at(9, 9), [255, 255, 255, 255]),
        "the rounded corner is cut off"
    );
    assert!(close(at(4, 32), [255, 255, 255, 255]), "outside the box");
    assert!(close(at(10, 62), [0, 255, 0, 255]), "inside the clip");
    assert!(close(at(40, 62), [255, 255, 255, 255]), "outside the clip");
    assert!(close(at(10, 57), [255, 255, 255, 255]), "above the clip");
}

#[test]
fn scale_draws_the_same_scene_bigger() {
    let mut scene = Scene::new();
    scene.draw_box(
        Rect::new(4.0, 4.0, 8.0, 8.0),
        BoxPaint {
            background: Color::BLACK,
            ..BoxPaint::default()
        },
    );
    let Some(image) = render(&scene, &mut text_system(), 32, 2.0) else {
        return;
    };
    assert!(
        close(image.pixel(20, 20).unwrap(), [0, 0, 0, 255]),
        "inside at 2x"
    );
    assert!(
        close(image.pixel(26, 20).unwrap(), [255, 255, 255, 255]),
        "past the 2x edge"
    );
}

#[test]
fn shadows_fade_out_from_the_box() {
    let mut scene = Scene::new();
    let rect = Rect::new(16.0, 16.0, 32.0, 32.0);
    scene.draw_shadow(
        rect,
        Corners::default(),
        Shadow::new(Point::default(), 12.0, 0.0, Color::BLACK),
    );
    let Some(image) = render(&scene, &mut text_system(), 64, 1.0) else {
        return;
    };
    let darkness = |x| 255 - image.pixel(x, 32).unwrap()[0];
    // Darkest inside, about half at the edge, fading to nothing far away.
    assert!(darkness(32) > 240, "inside: {}", darkness(32));
    assert!(
        (100..=160).contains(&darkness(16)),
        "edge: {}",
        darkness(16)
    );
    assert!(darkness(10) < darkness(16), "fades outward");
    assert!(darkness(0) < 10, "far away: {}", darkness(0));
}

#[test]
fn text_paints_glyph_pixels_in_its_color() {
    let mut text = text_system();
    let layout = text.layout(
        "Hi",
        &TextStyle {
            size: 32.0,
            ..TextStyle::default()
        },
        None,
    );
    let mut scene = Scene::new();
    scene.draw_text(
        layout,
        Point::new(4.0, 4.0),
        Color::rgba(0.0, 0.0, 1.0, 1.0),
    );
    let Some(image) = render(&scene, &mut text, 64, 1.0) else {
        return;
    };
    let painted: Vec<[u8; 4]> = image
        .pixels
        .chunks_exact(4)
        .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
        .filter(|pixel| *pixel != [255, 255, 255, 255])
        .collect();
    assert!(painted.len() > 50, "glyphs cover pixels: {}", painted.len());
    assert!(
        painted.iter().any(|pixel| close(*pixel, [0, 0, 255, 255])),
        "solid glyph pixels are the text color"
    );
    assert!(
        painted.iter().all(|pixel| pixel[2] == 255),
        "only blue is mixed into the white background"
    );
}

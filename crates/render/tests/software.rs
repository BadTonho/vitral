#![cfg(feature = "software-renderer")]

use vitral_core::{Bitmap, Border, Color, Corners, ImageFilter, Point, Rect, Shadow};
use vitral_render::{BoxPaint, Painter, Scene, SoftwareRenderer};
use vitral_text::{TextStyle, TextSystem};

fn pixel(bytes: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    bytes[(y * width + x) * 4..][..4].try_into().unwrap()
}

fn fill(color: Color) -> BoxPaint {
    BoxPaint {
        background: color,
        ..Default::default()
    }
}

#[test]
fn software_frame_composes_clips_rounded_borders_and_opacity_at_hidpi() {
    let mut scene = Scene::new();
    scene.draw_box(Rect::new(0.0, 0.0, 16.0, 16.0), fill(Color::BLACK));
    scene.push_clip(Rect::new(2.0, 2.0, 7.0, 8.0));
    scene.push_opacity(0.5);
    scene.draw_box(
        Rect::new(2.0, 2.0, 12.0, 8.0),
        BoxPaint {
            corners: Corners::all(2.0),
            background: Color::WHITE,
            border: Border::new(1.0, Color::rgba(1.0, 0.0, 0.0, 1.0)),
        },
    );
    scene.pop_opacity();
    scene.pop_clip();
    let mut renderer = SoftwareRenderer::new();
    let mut fonts = TextSystem::new();
    let bytes = renderer
        .render(&scene, &mut fonts, 32, 32, 2.0, Color::TRANSPARENT)
        .unwrap();
    assert_eq!(pixel(bytes, 32, 4, 4), [0, 0, 0, 255]);
    assert_eq!(pixel(bytes, 32, 12, 4), [128, 0, 0, 255]);
    assert_eq!(pixel(bytes, 32, 12, 10), [128, 128, 128, 255]);
    assert_eq!(pixel(bytes, 32, 18, 10), [0, 0, 0, 255]);
    assert!(
        renderer
            .render(&scene, &mut fonts, 0, 20, 1.0, Color::BLACK)
            .is_err()
    );
    assert!(
        renderer
            .render(&scene, &mut fonts, 32, 32, f32::NAN, Color::BLACK)
            .is_err()
    );
}

#[test]
fn software_frame_draws_sampled_bitmaps_canvas_strokes_and_glyphs() {
    let red = Color::rgba(1.0, 0.0, 0.0, 1.0);
    let blue = Color::rgba(0.0, 0.0, 1.0, 1.0);
    let bitmap = Bitmap::from_rgba8(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
    let mut scene = Scene::new();
    let source = Rect::new(0.0, 0.0, 1.0, 1.0);
    scene.draw_image_with(
        Rect::new(0.0, 0.0, 8.0, 4.0),
        Corners::all(0.0),
        bitmap.clone(),
        source,
        ImageFilter::Nearest,
        Color::WHITE,
    );
    scene.draw_image_with(
        Rect::new(0.0, 4.0, 8.0, 4.0),
        Corners::all(0.0),
        bitmap,
        source,
        ImageFilter::Linear,
        Color::WHITE,
    );
    let mut painter = Painter::new();
    painter.fill_rect(Rect::new(0.0, 0.0, 4.0, 4.0), blue);
    scene.draw_canvas(
        Rect::new(9.0, 0.0, 4.0, 4.0),
        Corners::all(0.0),
        painter.finish(),
    );
    scene.draw_stroke(
        [
            Point::new(10.0, 7.0),
            Point::new(15.0, 7.0),
            Point::new(15.0, 7.0),
        ],
        2.0,
        red,
    );
    let mut fonts = TextSystem::new();
    fonts.load_font(include_bytes!("../../../testdata/fonts/Inter-Regular.ttf").to_vec());
    let label = fonts.layout("CPU", &TextStyle::default(), None);
    scene.draw_text(label, Point::new(0.0, 10.0), Color::WHITE);
    let mut renderer = SoftwareRenderer::new();
    let bytes = renderer
        .render(&scene, &mut fonts, 50, 32, 1.0, Color::BLACK)
        .unwrap();
    assert_eq!(pixel(bytes, 50, 3, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(bytes, 50, 4, 2), [0, 0, 255, 255]);
    let mixed = pixel(bytes, 50, 3, 6);
    assert!(mixed[0] > 0 && mixed[2] > 0);
    assert_eq!(pixel(bytes, 50, 11, 1), [0, 0, 255, 255]);
    assert_eq!(pixel(bytes, 50, 12, 7), [255, 0, 0, 255]);
    assert!(
        bytes[50 * 10 * 4..]
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[0] > 120)
    );
}

#[test]
fn wide_canvases_keep_their_height_when_the_raster_size_is_limited() {
    let mut scene = Scene::new();
    let mut painter = Painter::new();
    let canvas = Rect::new(0.0, 0.0, 5000.0, 8.0);
    painter.fill_rect(canvas, Color::WHITE);
    scene.draw_canvas(canvas, Corners::all(0.0), painter.finish());
    let mut renderer = SoftwareRenderer::new();
    let bytes = renderer
        .render(&scene, &mut TextSystem::new(), 8, 8, 1.0, Color::BLACK)
        .unwrap();
    assert!(pixel(bytes, 8, 4, 7)[0] >= 100);
}

#[test]
fn software_backdrops_blur_painted_content_and_shadows_respect_hollows() {
    let mut scene = Scene::new();
    scene.draw_box(Rect::new(0.0, 0.0, 8.0, 16.0), fill(Color::WHITE));
    scene.draw_backdrop(
        Rect::new(3.0, 3.0, 10.0, 10.0),
        Corners::all(0.0),
        3.0,
        Color::TRANSPARENT,
    );
    scene.draw_hollow_shadow(
        Rect::new(13.0, 3.0, 4.0, 4.0),
        Corners::all(0.0),
        Shadow::new(Point::new(0.0, 0.0), 2.0, 2.0, Color::WHITE),
    );
    let mut renderer = SoftwareRenderer::new();
    let mut fonts = TextSystem::new();
    let bytes = renderer
        .render(&scene, &mut fonts, 20, 16, 1.0, Color::BLACK)
        .unwrap();
    assert_eq!(pixel(bytes, 20, 8, 14), [0, 0, 0, 255]);
    let blurred = pixel(bytes, 20, 8, 8);
    assert!(blurred[0] > 0 && blurred[0] < 255);
    assert_eq!(pixel(bytes, 20, 15, 5), [0, 0, 0, 255]);
    assert!(pixel(bytes, 20, 17, 5)[0] > 0);
}

#[cfg(feature = "svg")]
#[test]
fn software_svg_rasterizes_at_display_scale() {
    let svg = vitral_render::Svg::from_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4" fill="lime"/></svg>"#
    ).unwrap();
    let mut scene = Scene::new();
    scene.draw_svg(
        Rect::new(1.0, 1.0, 4.0, 4.0),
        Corners::all(0.0),
        svg,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Color::WHITE,
    );
    let mut renderer = SoftwareRenderer::new();
    let bytes = renderer
        .render(&scene, &mut TextSystem::new(), 16, 16, 2.0, Color::BLACK)
        .unwrap();
    assert_eq!(pixel(bytes, 16, 6, 6), [0, 255, 0, 255]);
    assert_eq!(pixel(bytes, 16, 1, 1), [0, 0, 0, 255]);
}

//! Draws scenes on a real (or software) GPU and checks the pixels.
//!
//! Without a graphics adapter these tests print why they were skipped. Set
//! `VITRAL_REQUIRE_GPU=1` to make a missing adapter fail instead; CI does this where an adapter
//! is known to exist, so a skip there never passes silently.

use vitral_core::{Bitmap, Border, Color, Corners, Point, Rect, Shadow};
use vitral_render::{BoxPaint, Image, Renderer, Scene};
use vitral_text::{TextStyle, TextSystem};

fn text_system() -> TextSystem {
    let inter = include_bytes!("../../../testdata/fonts/Inter-Regular.ttf");
    TextSystem::with_fonts([inter.to_vec()])
}

static GPU_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn with_renderer<T>(f: impl FnOnce(&mut Renderer) -> T) -> Option<T> {
    let _guard = GPU_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut renderer = match Renderer::headless() {
        Ok(renderer) => renderer,
        Err(error) if std::env::var_os("VITRAL_REQUIRE_GPU").is_some() => {
            panic!("VITRAL_REQUIRE_GPU is set but no adapter is available: {error}")
        }
        Err(error) => {
            eprintln!("SKIPPED: no graphics adapter on this machine ({error})");
            return None;
        }
    };
    Some(f(&mut renderer))
}

fn render(scene: &Scene, text: &mut TextSystem, size: u32, scale: f32) -> Option<Image> {
    with_renderer(|renderer| {
        renderer
            .render_image(scene, text, size, size, scale, Color::WHITE)
            .expect("the image is read back")
    })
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
fn strokes_are_solid_along_their_segments_and_round_at_the_ends() {
    let mut scene = Scene::new();
    scene.draw_stroke(
        [
            Point::new(8.0, 32.0),
            Point::new(32.0, 32.0),
            Point::new(32.0, 56.0),
        ],
        8.0,
        Color::rgba(0.0, 0.0, 0.0, 0.5),
    );
    let Some(image) = render(&scene, &mut text_system(), 64, 1.0) else {
        return;
    };
    let at = |x, y| image.pixel(x, y).unwrap();
    // Half-transparent black over white, the same at the joint as elsewhere.
    let half = at(20, 32);
    assert!(half[0].abs_diff(128) <= 3, "{half:?}");
    assert!(close(at(31, 31), half), "the joint is not blended twice");
    assert!(close(at(32, 45), half), "the second segment");
    assert!(close(at(5, 32), half), "the round end");
    assert!(close(at(3, 28), [255, 255, 255, 255]), "past the end");
    assert!(close(at(20, 44), [255, 255, 255, 255]), "away from both");
}

#[test]
fn images_keep_their_colors_order_corners_and_alpha() {
    // Left half opaque red, right half half-transparent blue.
    let mut pixels = Vec::new();
    for _ in 0..4 {
        for x in 0..4 {
            if x < 2 {
                pixels.extend_from_slice(&[255, 0, 0, 255]);
            } else {
                pixels.extend_from_slice(&[0, 0, 255, 128]);
            }
        }
    }
    let image = Bitmap::from_rgba8(4, 4, pixels).expect("valid");
    let green = Bitmap::from_rgba8(1, 1, vec![0, 255, 0, 255]).expect("valid");
    let all = Rect::new(0.0, 0.0, 1.0, 1.0);
    let mut scene = Scene::new();
    scene.draw_image(
        Rect::new(8.0, 8.0, 48.0, 48.0),
        Corners::all(16.0),
        image.clone(),
        all,
    );
    // Drawn after, so over the first image.
    scene.draw_image(
        Rect::new(40.0, 40.0, 8.0, 8.0),
        Corners::default(),
        green,
        all,
    );
    // Only the right half of the image.
    scene.draw_image(
        Rect::new(0.0, 0.0, 8.0, 8.0),
        Corners::default(),
        image,
        Rect::new(0.75, 0.0, 0.25, 1.0),
    );
    let Some(rendered) = render(&scene, &mut text_system(), 64, 1.0) else {
        return;
    };
    let at = |x, y| rendered.pixel(x, y).unwrap();
    assert!(close(at(18, 32), [255, 0, 0, 255]), "{:?}", at(18, 32));
    let blended = at(50, 20);
    assert!(
        blended[0].abs_diff(127) <= 3 && blended[2] >= 250,
        "{blended:?}"
    );
    assert!(close(at(44, 44), [0, 255, 0, 255]), "painting order");
    assert!(close(at(9, 9), [255, 255, 255, 255]), "rounded corner");
    assert!(
        at(4, 4)[2] >= 250 && at(4, 4)[0].abs_diff(127) <= 3,
        "cropped"
    );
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
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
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

fn fill(color: Color) -> BoxPaint {
    BoxPaint {
        background: color,
        ..BoxPaint::default()
    }
}

/// Black on the left half, white on the right.
fn halves(scene: &mut Scene, size: f32) {
    scene.draw_box(Rect::new(0.0, 0.0, size / 2.0, size), fill(Color::BLACK));
}

#[test]
fn opacity_fades_what_is_drawn_under_it() {
    let mut scene = Scene::new();
    scene.push_opacity(0.5);
    scene.draw_box(Rect::new(0.0, 0.0, 32.0, 64.0), fill(Color::BLACK));
    scene.pop_opacity();
    scene.draw_box(Rect::new(32.0, 0.0, 32.0, 64.0), fill(Color::BLACK));
    let Some(image) = render(&scene, &mut text_system(), 64, 1.0) else {
        return;
    };
    assert!(close(image.pixel(16, 32).unwrap(), [128, 128, 128, 255]));
    assert!(close(image.pixel(48, 32).unwrap(), [0, 0, 0, 255]));
}

#[test]
fn translucent_surfaces_blur_what_is_behind_them() {
    for scale in [1.0, 2.0] {
        let mut scene = Scene::new();
        halves(&mut scene, 128.0);
        scene.draw_backdrop(
            Rect::new(16.0, 32.0, 96.0, 64.0),
            Corners::all(16.0),
            24.0,
            Color::WHITE.with_alpha(0.0),
        );
        let size = (128.0 * scale) as u32;
        let Some(image) = render(&scene, &mut text_system(), size, scale) else {
            return;
        };
        let at = |x: f32, y: f32| image.pixel((x * scale) as u32, (y * scale) as u32).unwrap()[0];
        // Above the surface, the edge stays sharp.
        assert_eq!((at(62.0, 8.0), at(66.0, 8.0)), (0, 255), "scale {scale}");
        // Behind it, the edge became a ramp.
        let ramp: Vec<u8> = [40.0, 52.0, 64.0, 76.0, 88.0]
            .iter()
            .map(|&x| at(x, 64.0))
            .collect();
        assert!(ramp.is_sorted(), "scale {scale}: {ramp:?}");
        assert!((90..=166).contains(&ramp[2]), "scale {scale}: {ramp:?}");
        assert!(ramp[1] > 15 && ramp[3] < 240, "scale {scale}: {ramp:?}");
        assert!(ramp[0] < 40 && ramp[4] > 215, "scale {scale}: {ramp:?}");
        // The rounded corner is not blurred.
        assert_eq!(at(17.0, 33.0), 0, "scale {scale}");
    }
}

#[test]
fn surfaces_are_tinted_stack_and_obey_clips() {
    let mut scene = Scene::new();
    scene.draw_box(Rect::new(0.0, 0.0, 128.0, 128.0), fill(Color::BLACK));
    let tint = Color::WHITE.with_alpha(0.5);
    scene.draw_backdrop(
        Rect::new(0.0, 0.0, 96.0, 96.0),
        Corners::default(),
        8.0,
        tint,
    );
    scene.draw_box(Rect::new(10.0, 10.0, 8.0, 8.0), fill(Color::WHITE));
    // A second surface sees the first and what is on it.
    scene.draw_backdrop(
        Rect::new(48.0, 48.0, 80.0, 80.0),
        Corners::default(),
        4.0,
        tint,
    );
    scene.push_clip(Rect::new(0.0, 100.0, 20.0, 28.0));
    scene.draw_backdrop(
        Rect::new(0.0, 100.0, 40.0, 28.0),
        Corners::default(),
        4.0,
        tint,
    );
    scene.pop_clip();
    let Some(image) = render(&scene, &mut text_system(), 128, 1.0) else {
        return;
    };
    let red = |x, y| image.pixel(x, y).unwrap()[0];
    assert!(
        red(30, 30).abs_diff(128) <= 4,
        "one surface: {}",
        red(30, 30)
    );
    assert!(
        red(70, 70).abs_diff(192) <= 6,
        "two surfaces: {}",
        red(70, 70)
    );
    assert!(red(112, 112).abs_diff(128) <= 4, "only the second");
    assert_eq!(red(13, 13), 255, "drawn over the first surface, and sharp");
    assert!(red(10, 114).abs_diff(128) <= 4, "inside the clip");
    assert_eq!(red(30, 114), 0, "outside the clip");
    assert_eq!(red(110, 20), 0, "outside every surface");
}

#[test]
fn hollow_shadows_stay_out_from_under_their_box() {
    let rect = Rect::new(20.0, 20.0, 40.0, 24.0);
    let shadow = Shadow::new(Point::new(0.0, 6.0), 8.0, 0.0, Color::BLACK);
    let mut scene = Scene::new();
    scene.draw_hollow_shadow(rect, Corners::all(4.0), shadow);
    let Some(image) = render(&scene, &mut text_system(), 80, 1.0) else {
        return;
    };
    assert_eq!(image.pixel(40, 32).unwrap()[0], 255, "under the box");
    assert!(image.pixel(40, 47).unwrap()[0] < 200, "below the box");
}

#[test]
fn a_surface_over_nothing_but_the_background_still_draws() {
    let mut scene = Scene::new();
    scene.draw_backdrop(
        Rect::new(8.0, 8.0, 32.0, 32.0),
        Corners::default(),
        12.0,
        Color::BLACK.with_alpha(0.5),
    );
    with_renderer(|renderer| {
        // Twice, reusing the textures, and at another size.
        for size in [48, 48, 96] {
            let image = renderer
                .render_image(&scene, &mut text_system(), size, size, 1.0, Color::WHITE)
                .expect("the image is read back");
            assert!(close(image.pixel(24, 24).unwrap(), [128, 128, 128, 255]));
            assert!(close(image.pixel(44, 44).unwrap(), [255, 255, 255, 255]));
        }
    });
}

#[test]
fn nearest_filter_and_tint_on_images() {
    use vitral_core::{Bitmap, ImageFilter};
    // 2x1 white + red pixels scaled up to 40x20 with Nearest and tinted blue.
    let bitmap = Bitmap::from_rgba8(2, 1, vec![255, 255, 255, 255, 255, 0, 0, 255]).unwrap();
    let mut scene = Scene::new();
    scene.draw_image_with(
        Rect::new(0.0, 0.0, 40.0, 20.0),
        Corners::default(),
        bitmap,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        ImageFilter::Nearest,
        Color::rgba(0.0, 0.5, 1.0, 1.0),
    );
    let Some(image) = render(&scene, &mut text_system(), 40, 1.0) else {
        return;
    };
    // Left half: white * (0, 0.5, 1.0) = (0, 128, 255).
    assert!(close(image.pixel(10, 10).unwrap(), [0, 128, 255, 255]));
    // Right half: red * (0, 0.5, 1.0) = (0, 0, 0) with sharp nearest boundary right at x=21.
    assert!(close(image.pixel(21, 10).unwrap(), [0, 0, 0, 255]));
}

#[cfg(feature = "svg")]
#[test]
fn svg_renders_crisp_at_hidpi() {
    use vitral_render::Svg;
    let doc = Svg::from_str(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20">
            <rect x="0" y="0" width="20" height="20" fill="#ffffff"/>
        </svg>"##,
    )
    .expect("valid svg");
    let mut scene = Scene::new();
    scene.draw_svg(
        Rect::new(4.0, 4.0, 20.0, 20.0),
        Corners::default(),
        doc,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Color::rgba(0.0, 1.0, 0.0, 1.0),
    );
    let Some(image) = render(&scene, &mut text_system(), 60, 2.0) else {
        return;
    };
    // At 2x scale, logical (14, 14) is physical (28, 28): white SVG tinted green.
    assert!(close(image.pixel(28, 28).unwrap(), [0, 255, 0, 255]));
    // Outside the SVG is the clear color (white).
    assert!(close(image.pixel(2, 2).unwrap(), [255, 255, 255, 255]));
}

#[test]
fn canvas_renders_vector_shapes_and_gradients() {
    use vitral_render::{ColorStop, Paint, Painter, StrokeStyle};
    let mut painter = Painter::new();
    painter.fill_rect(
        Rect::new(0.0, 0.0, 40.0, 40.0),
        Paint::LinearGradient {
            start: Point::new(0.0, 0.0),
            end: Point::new(40.0, 0.0),
            stops: vec![
                ColorStop::new(0.0, Color::rgba(1.0, 0.0, 0.0, 1.0)),
                ColorStop::new(1.0, Color::rgba(0.0, 0.0, 1.0, 1.0)),
            ],
        },
    );
    painter.draw_line(
        Point::new(0.0, 20.0),
        Point::new(40.0, 20.0),
        Color::rgba(0.0, 1.0, 0.0, 1.0),
        StrokeStyle::new(4.0),
    );
    let mut scene = Scene::new();
    scene.draw_canvas(
        Rect::new(4.0, 4.0, 40.0, 40.0),
        Corners::default(),
        painter.finish(),
    );
    let Some(image) = render(&scene, &mut text_system(), 48, 1.0) else {
        return;
    };
    // Left top of gradient is mostly red.
    let left = image.pixel(6, 10).unwrap();
    assert!(left[0] > 200 && left[2] < 50, "left={left:?}");
    // Right top of gradient is mostly blue.
    let right = image.pixel(42, 10).unwrap();
    assert!(right[2] > 200 && right[0] < 50, "right={right:?}");
    // Middle horizontal green stroke at y = 4 + 20 = 24.
    assert!(close(image.pixel(24, 24).unwrap(), [0, 255, 0, 255]));
}

#[test]
fn custom_gpu_surface_composites_with_corners_and_backdrop() {
    use vitral_render::{GpuFrameContext, GpuSurface, wgpu};
    let surface = GpuSurface::new(|cx: &mut GpuFrameContext<'_>| {
        let _pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("custom test pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: cx.target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.0,
                        g: 0.0,
                        b: 1.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    });
    let mut scene = Scene::new();
    scene.draw_surface(Rect::new(4.0, 4.0, 40.0, 40.0), Corners::all(8.0), surface);
    // Translucent overlay on top of the custom wgpu surface.
    scene.draw_backdrop(
        Rect::new(24.0, 12.0, 16.0, 16.0),
        Corners::default(),
        4.0,
        Color::rgba(1.0, 0.0, 0.0, 0.5),
    );
    let Some(image) = render(&scene, &mut text_system(), 48, 1.0) else {
        return;
    };
    // Uncovered part of custom surface is solid blue.
    assert!(close(image.pixel(14, 24).unwrap(), [0, 0, 255, 255]));
    // Rounded corner outside the arc stays white background.
    assert!(close(image.pixel(4, 4).unwrap(), [255, 255, 255, 255]));
    // Under the translucent red backdrop over blue surface: blended purple-ish.
    let over = image.pixel(32, 20).unwrap();
    assert!(over[0] > 100 && over[2] > 100, "over={over:?}");
}

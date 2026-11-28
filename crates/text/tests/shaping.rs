use vitral_core::Point;
use vitral_text::{GlyphContent, TextStyle, TextSystem};

fn text_system() -> TextSystem {
    let inter = include_bytes!("../../../testdata/fonts/Inter-Regular.ttf");
    TextSystem::with_fonts([inter.to_vec()])
}

#[test]
fn width_grows_with_the_text() {
    let mut text = text_system();
    let style = TextStyle::default();
    let short = text.measure("Hi", &style, None);
    let long = text.measure("Hello, world", &style, None);
    assert!(short.width > 0.0);
    assert!(long.width > short.width * 2.0, "{short:?} {long:?}");
    assert_eq!(short.height, style.line_height_px());
}

#[test]
fn a_maximum_width_wraps_into_more_lines() {
    let mut text = text_system();
    let style = TextStyle::default();
    let sentence = "The quick brown fox jumps over the lazy dog";
    let single = text.layout(sentence, &style, None);
    let wrapped = text.layout(sentence, &style, Some(single.size().width / 2.0));
    assert_eq!(single.line_count(), 1);
    assert!(wrapped.line_count() >= 2, "{wrapped:?}");
    assert_eq!(
        wrapped.size().height,
        wrapped.line_count() as f32 * style.line_height_px()
    );
    assert!(wrapped.size().width <= single.size().width / 2.0 + 0.5);
}

#[test]
fn empty_text_is_one_line_tall() {
    let mut text = text_system();
    let style = TextStyle {
        size: 20.0,
        ..TextStyle::default()
    };
    let size = text.measure("", &style, None);
    assert_eq!(size.width, 0.0);
    assert_eq!(size.height, style.line_height_px());
}

#[test]
fn bigger_text_measures_bigger() {
    let mut text = text_system();
    let small = text.measure("Vitral", &TextStyle::default(), None);
    let big = text.measure(
        "Vitral",
        &TextStyle {
            size: 28.0,
            ..TextStyle::default()
        },
        None,
    );
    assert!(big.width > small.width * 1.8);
}

#[test]
fn glyphs_scale_with_the_display_and_rasterize_to_masks() {
    let mut text = text_system();
    let layout = text.layout("A", &TextStyle::default(), None);
    let at_1x = layout.glyphs(Point::new(10.0, 20.0), 1.0);
    let at_2x = layout.glyphs(Point::new(10.0, 20.0), 2.0);
    assert_eq!(at_1x.len(), 1);
    assert_eq!(at_2x.len(), 1);
    assert!(at_2x[0].x >= at_1x[0].x * 2 - 1);
    assert!(at_2x[0].y > at_1x[0].y);

    let small = text.rasterize(at_1x[0].key).expect("A draws pixels");
    let large = text.rasterize(at_2x[0].key).expect("A draws pixels");
    assert!(large.height > small.height);
    match &small.content {
        GlyphContent::Mask(coverage) => {
            assert_eq!(coverage.len(), (small.width * small.height) as usize);
            assert!(coverage.iter().any(|&value| value > 200));
        }
        GlyphContent::Color(_) => panic!("Inter has no color glyphs"),
    }
}

#[test]
fn spaces_draw_nothing() {
    let mut text = text_system();
    let layout = text.layout(" ", &TextStyle::default(), None);
    for glyph in layout.glyphs(Point::new(0.0, 0.0), 1.0) {
        assert!(text.rasterize(glyph.key).is_none());
    }
}

//! Hit testing, carets and selections on shaped text.

use vitral_core::Point;
use vitral_text::{TextLayout, TextStyle, TextSystem};

fn layout(text: &str, max_width: Option<f32>) -> TextLayout {
    let inter = include_bytes!("../../../testdata/fonts/Inter-Regular.ttf");
    let mut system = TextSystem::with_fonts([inter.to_vec()]);
    system.layout(text, &TextStyle::default(), max_width)
}

#[test]
fn carets_move_right_through_a_line_and_hits_find_them_again() {
    let layout = layout("Hello", None);
    let mut previous = -1.0;
    for offset in 0..=5 {
        let caret = layout.caret_rect(offset);
        assert!(caret.origin.x > previous, "offset {offset}: {caret:?}");
        assert_eq!(caret.origin.y, 0.0);
        assert_eq!(caret.size.height, layout.line_height());
        previous = caret.origin.x;
        // Clicking just right of a caret position lands on it.
        let hit = layout.hit(Point::new(caret.origin.x + 0.1, 5.0));
        assert_eq!(hit, offset);
    }
    // Far left and right, above and below.
    assert_eq!(layout.hit(Point::new(-50.0, 5.0)), 0);
    assert_eq!(layout.hit(Point::new(500.0, 5.0)), 5);
    assert_eq!(layout.hit(Point::new(10.0, -5.0)), 0);
    assert_eq!(layout.hit(Point::new(10.0, 500.0)), 5);
    // Offsets past the end are drawn at the end.
    assert_eq!(layout.caret_rect(99), layout.caret_rect(5));
}

#[test]
fn line_breaks_start_new_lines_and_empty_lines_have_carets() {
    let text = "ab\r\n\ncd";
    let layout = layout(text, None);
    let height = layout.line_height();
    assert_eq!(layout.line_count(), 3);
    assert_eq!(layout.caret_rect(4).origin.y, height);
    assert_eq!(layout.caret_rect(4).origin.x, 0.0);
    assert_eq!(layout.caret_rect(5).origin.y, 2.0 * height);
    assert_eq!(layout.hit(Point::new(0.0, 2.5 * height)), 5);
    assert_eq!(layout.hit(Point::new(500.0, 0.5 * height)), 2);
    // Up and down keep the column and stop at the first and last line.
    let x = layout.caret_rect(1).origin.x;
    assert_eq!(layout.offset_above(1, x), None);
    assert_eq!(layout.offset_below(1, x), Some(4));
    assert_eq!(layout.offset_below(6, x), None);
    assert_eq!(
        layout.offset_above(6, layout.caret_rect(6).origin.x),
        Some(4)
    );
}

#[test]
fn selections_cover_each_line_they_touch() {
    let layout = layout("one\ntwo", None);
    assert!(layout.selection_rects(2..2).is_empty());
    let single = layout.selection_rects(0..2);
    assert_eq!(single.len(), 1, "{single:?}");
    assert!(single[0].size.width > 0.0);
    let both = layout.selection_rects(1..6);
    let tops: Vec<f32> = both.iter().map(|rect| rect.origin.y).collect();
    assert!(
        tops.contains(&0.0) && tops.contains(&layout.line_height()),
        "{both:?}"
    );
}

#[test]
fn wrapped_lines_have_their_own_ranges() {
    let sentence = "alpha beta gamma delta";
    let single = layout(sentence, None);
    let wrapped = layout(sentence, Some(single.size().width / 2.0));
    assert!(wrapped.line_count() >= 2);
    let first = wrapped.line_range(0);
    assert_eq!(first.start, 0);
    assert!(first.end < sentence.len());
    let last = wrapped.line_range(sentence.len());
    assert_eq!(last.end, sentence.len());
    assert!(last.start > 0);
    // The next line holds the offset where the first line ends.
    let next = wrapped.offset_below(0, 0.0).expect("a second line exists");
    assert!(next >= first.end, "{next} {first:?}");
}

#[test]
fn empty_text_has_a_caret_at_the_origin() {
    let layout = layout("", None);
    assert_eq!(layout.caret_rect(0).origin, Point::default());
    assert_eq!(layout.hit(Point::new(10.0, 5.0)), 0);
    assert_eq!(layout.line_range(0), 0..0);
}

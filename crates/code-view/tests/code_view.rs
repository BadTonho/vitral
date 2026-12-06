//! The code view as people use it: long texts, selecting, copying and highlighting.

use vitral_code_view::{
    CodeViewHandle, Decoration, KeywordHighlighter, Selection, TextPos, code_view,
};
use vitral_core::Point;
use vitral_reactive::signal;
use vitral_testing::TestHarness;
use vitral_view::{Role, ScrollDelta, View};

const SOURCE: &str =
    "fn main() {\n    let answer = 42; // the answer\n    println!(\"{answer}\");\n}";

fn rust() -> KeywordHighlighter {
    KeywordHighlighter::new(["fn", "let"]).line_comment("//")
}

fn texts(ui: &mut TestHarness) -> Vec<String> {
    ui.texts().into_iter().map(|info| info.text).collect()
}

#[test]
fn long_texts_build_only_the_lines_in_view() {
    let long: String = (0..100_000).map(|line| format!("line {line}\n")).collect();
    let handle = CodeViewHandle::new();
    let mut ui = TestHarness::new(600.0, 400.0, move || {
        code_view(long.clone())
            .handle(handle)
            .accessible_label("log.txt")
            .into_element()
            .grow(1.0)
    });
    let shown = texts(&mut ui);
    assert!(shown.contains(&"line 0".to_owned()));
    assert!(shown.len() < 200, "{} texts", shown.len());
    handle.scroll_to_line(50_000);
    assert!(ui.has_text("line 50000"), "{:?}", texts(&mut ui));
    assert!(ui.has_text("50001"), "the line number");
    assert!(!ui.has_text("line 0"));
    let document = ui.get_by_role(Role::Document, "log.txt");
    assert!(document.focusable);
}

#[test]
fn highlighting_splits_lines_into_tokens() {
    let mut ui = TestHarness::new(600.0, 300.0, || {
        code_view(SOURCE)
            .highlighter(rust())
            .into_element()
            .grow(1.0)
    });
    let shown = texts(&mut ui);
    for token in ["fn", "let", "42", "// the answer", "\"{answer}\""] {
        assert!(shown.contains(&token.to_owned()), "{token}: {shown:?}");
    }
    // Line numbers sit before the text.
    let number = ui.find_text("2").unwrap();
    let keyword = ui.find_text("let").unwrap();
    assert!(number.origin.x < keyword.origin.x);
}

#[test]
fn the_mouse_selects_and_the_keyboard_copies() {
    let handle = CodeViewHandle::new();
    let mut ui = TestHarness::new(600.0, 300.0, move || {
        code_view(SOURCE)
            .highlighter(rust())
            .handle(handle)
            .into_element()
            .grow(1.0)
    });
    // The view places characters in cells as wide as its font's "0", which it measures;
    // the test font is not monospaced, so points are found the same way.
    let cell = ui.find_text("0000000000").unwrap().size.width / 10.0;
    // One digit of line numbers and a gap of two cells.
    let text_left = 3.0 * cell;
    let at = |top: f32, column: f32| Point::new(text_left + (column + 0.5) * cell, top + 8.0);
    let first = ui.find_text("fn").unwrap().origin.y;
    let second = ui.find_text("let").unwrap().origin.y;
    // A double press selects the word: "answer" spans columns 8 to 13.
    let word = at(second, 10.0);
    ui.double_click(word);
    assert_eq!(handle.selected_text(), "answer");
    // A triple press selects the line, with its break.
    ui.triple_click(word);
    assert_eq!(
        handle.selected_text(),
        "    let answer = 42; // the answer\n"
    );
    ui.press("Mod+C");
    assert_eq!(ui.clipboard_text(), "    let answer = 42; // the answer\n");
    // Dragging selects across lines.
    ui.drag(at(first, -0.4), at(second, 3.6));
    assert_eq!(handle.selected_text(), "fn main() {\n    ");
}

#[test]
fn the_keyboard_moves_and_extends_the_selection() {
    let handle = CodeViewHandle::new();
    let mut ui = TestHarness::new(600.0, 300.0, move || {
        code_view(SOURCE).handle(handle).into_element().grow(1.0)
    });
    ui.tab();
    assert!(
        ui.semantics()
            .focused()
            .is_some_and(|node| node.role == Role::Document)
    );
    ui.press("Shift+End");
    assert_eq!(handle.selected_text(), "fn main() {");
    // With a selection, an arrow collapses it to that side; down keeps the column.
    ui.press("ArrowRight");
    ui.press("ArrowDown");
    assert_eq!(handle.selection(), Selection::caret(TextPos::new(1, 11)));
    ui.press("Shift+ArrowLeft");
    ui.press("Shift+ArrowLeft");
    assert_eq!(handle.selected_text(), "ns");
    ui.press("Escape");
    assert!(handle.selection().is_empty());
    ui.press("Mod+A");
    assert_eq!(handle.selected_text(), SOURCE);
    ui.press("Mod+Home");
    assert_eq!(handle.selection(), Selection::caret(TextPos::new(0, 0)));
    ui.press("Mod+End");
    assert_eq!(handle.selection(), Selection::caret(TextPos::new(3, 1)));
}

#[test]
fn decorations_and_selections_follow_the_text() {
    let text = signal(SOURCE.to_owned());
    let found = signal(Vec::<Decoration>::new());
    let handle = CodeViewHandle::new();
    let mut ui = TestHarness::new(600.0, 300.0, move || {
        code_view(text)
            .handle(handle)
            .decorations(move || found.get())
            .into_element()
            .grow(1.0)
    });
    let before = ui.scene().len();
    found.set(vec![Decoration::new(
        TextPos::new(1, 8),
        TextPos::new(1, 14),
    )]);
    assert!(ui.scene().len() > before, "the mark is drawn");
    handle.select(Selection::new(TextPos::new(3, 0), TextPos::new(3, 1)));
    assert_eq!(handle.selected_text(), "}");
    // When the text gets shorter, the selection stays inside it.
    text.set("one line".to_owned());
    assert!(ui.has_text("one line"));
    assert_eq!(handle.selection().focus, TextPos::new(0, 1));
    // A wheel scroll with a short text changes nothing.
    ui.scroll(
        Point::new(100.0, 100.0),
        ScrollDelta::Lines { x: 0.0, y: 3.0 },
    );
    assert!(ui.has_text("one line"));
}

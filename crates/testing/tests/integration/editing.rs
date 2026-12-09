//! Editable text: typing, selection, the clipboard, undo, submission, multiline text, input
//! methods and the mouse.

use std::{cell::RefCell, rc::Rc, time::Duration};
use vitral_core::Point;
use vitral_reactive::{Signal, signal};
use vitral_render::Primitive;
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_text::Selection;
use vitral_theme::SystemPreferences;
use vitral_view::{Clipboard, Modifiers, Platform, column, container, text_edit};

fn options(platform: Platform) -> HarnessOptions {
    HarnessOptions {
        platform,
        ..HarnessOptions::default()
    }
}

/// A single-line field holding `initial`, focused.
fn field(initial: &str, platform: Platform) -> (TestHarness, Signal<String>) {
    let value = signal(initial.to_owned());
    let mut ui = TestHarness::with_options(400.0, 200.0, options(platform), move || {
        column(text_edit(value).width(300.0)).padding(10.0)
    });
    ui.tab();
    (ui, value)
}

#[test]
fn typing_changes_the_signal_and_the_signal_changes_the_text() {
    let (mut ui, value) = field("", Platform::Linux);
    ui.type_text("Hello, world");
    assert_eq!(value.get(), "Hello, world");
    assert!(ui.has_text("Hello, world"));
    value.set("Replaced".to_owned());
    assert_eq!(ui.focused_text(), "Replaced");
    // Text set from outside puts the caret at the end.
    ui.type_text("!");
    assert_eq!(value.get(), "Replaced!");
}

#[test]
fn keyboard_selection_movement_and_deletion() {
    let (mut ui, value) = field("one two three", Platform::Linux);
    ui.press("Ctrl+Left");
    ui.press("Ctrl+Shift+Left");
    assert_eq!(
        ui.focused_editor().unwrap().1,
        Selection {
            anchor: 8,
            focus: 4
        }
    );
    ui.press("Backspace");
    assert_eq!(value.get(), "one three");
    ui.press("Home");
    ui.press("Shift+End");
    assert_eq!(ui.focused_editor().unwrap().1.range(), 0..9);
    ui.press("Right");
    ui.press("Ctrl+Backspace");
    assert_eq!(value.get(), "one ");
    ui.press("Ctrl+A");
    ui.press("Delete");
    assert_eq!(value.get(), "");
}

#[test]
fn macos_uses_its_own_word_and_line_keys() {
    let (mut ui, value) = field("alpha beta", Platform::MacOs);
    ui.press("Alt+Left");
    ui.press("Alt+Backspace");
    assert_eq!(value.get(), "beta");
    ui.press("Cmd+Right");
    ui.press("Cmd+Backspace");
    assert_eq!(value.get(), "");
}

#[test]
fn copy_cut_and_paste_use_the_clipboard() {
    let (mut ui, value) = field("copy this", Platform::Linux);
    ui.press("Ctrl+Shift+Left");
    ui.press("Ctrl+C");
    assert_eq!(ui.clipboard().contents().as_deref(), Some("this"));
    ui.press("Ctrl+X");
    assert_eq!(value.get(), "copy ");
    ui.press("Ctrl+V");
    ui.press("Ctrl+V");
    assert_eq!(value.get(), "copy thisthis");
    // Line breaks become spaces in a single-line field.
    ui.clipboard().write_text("a\nb").unwrap();
    ui.press("Shift+Insert");
    assert_eq!(value.get(), "copy thisthisa b");
}

#[test]
fn undo_and_redo_go_back_and_forth_by_words() {
    let (mut ui, value) = field("", Platform::Linux);
    ui.type_text("quick brown");
    ui.press("Ctrl+Z");
    assert_eq!(value.get(), "quick");
    ui.press("Ctrl+Z");
    assert_eq!(value.get(), "");
    ui.press("Ctrl+Y");
    ui.press("Ctrl+Shift+Z");
    assert_eq!(value.get(), "quick brown");
}

#[test]
fn enter_submits_a_single_line_and_breaks_a_multiline_one() {
    let submitted = Rc::new(RefCell::new(Vec::new()));
    let log = submitted.clone();
    let line = signal("search".to_owned());
    let notes = signal(String::new());
    let mut ui = TestHarness::with_options(400.0, 300.0, options(Platform::Linux), move || {
        column((
            text_edit(line)
                .width(300.0)
                .on_submit(move |text| log.borrow_mut().push(text.to_owned())),
            text_edit(notes).multiline().width(300.0),
        ))
    });
    ui.tab();
    ui.press("Enter");
    assert_eq!(*submitted.borrow(), ["search"]);
    assert_eq!(line.get(), "search");
    ui.tab();
    ui.type_text("first");
    ui.press("Enter");
    ui.type_text("second");
    assert_eq!(notes.get(), "first\nsecond");
    // Up and down move between lines, keeping the column.
    ui.press("Up");
    ui.press("Shift+End");
    assert_eq!(
        ui.focused_editor()
            .map(|(text, selection)| text[selection.range()].to_owned()),
        Some(String::new()),
        "the caret was already at the end of the first line"
    );
    ui.press("Ctrl+Home");
    ui.press("Shift+Down");
    let (text, selection) = ui.focused_editor().unwrap();
    assert_eq!(&text[selection.range()], "first\n");
    // Multiline text grows the element.
    let lines = ui
        .texts()
        .into_iter()
        .find(|info| info.text == text)
        .unwrap();
    assert!(lines.rect.size.height > 30.0, "{lines:?}");
}

#[test]
fn input_method_composition_is_shown_then_committed() {
    let (mut ui, value) = field("ab", Platform::Linux);
    ui.press("Left");
    assert!(ui.tree().ime_allowed());
    let caret_before = ui.tree().ime_cursor_area().unwrap();
    ui.ime_preedit("にほ");
    // The content does not change while composing, but the caret moves after the text.
    assert_eq!(value.get(), "ab");
    assert!(ui.tree().ime_cursor_area().unwrap().origin.x > caret_before.origin.x);
    // Keys belong to the input method while it composes.
    ui.press("Backspace");
    assert_eq!(value.get(), "ab");
    ui.ime_commit("日本");
    assert_eq!(value.get(), "a日本b");
    ui.ime_preedit("x");
    ui.tree().ime_preedit("", None);
    assert_eq!(value.get(), "a日本b");
}

#[test]
fn the_mouse_places_the_caret_and_selects_words_and_ranges() {
    let (mut ui, _value) = field("hello wide world", Platform::Linux);
    let rect = ui.find_text("hello wide world").unwrap();
    let start = Point::new(rect.origin.x + 1.0, rect.origin.y + 5.0);
    let end = Point::new(rect.origin.x + 299.0, rect.origin.y + 5.0);
    ui.advance_time(Duration::from_secs(1));
    ui.click(start);
    assert_eq!(ui.focused_editor().unwrap().1, Selection::caret(0));
    ui.advance_time(Duration::from_secs(1));
    ui.drag(start, end);
    assert_eq!(ui.focused_editor().unwrap().1.range(), 0..16);
    ui.advance_time(Duration::from_secs(1));
    ui.double_click(start);
    assert_eq!(ui.focused_editor().unwrap().1.range(), 0..5);
    ui.advance_time(Duration::from_secs(1));
    ui.triple_click(start);
    assert_eq!(ui.focused_editor().unwrap().1.range(), 0..16);
    // Shift+click extends from where the caret was.
    ui.advance_time(Duration::from_secs(1));
    ui.click(start);
    ui.advance_time(Duration::from_secs(1));
    ui.hold(Modifiers {
        shift: true,
        ..Modifiers::NONE
    });
    ui.click(end);
    assert_eq!(ui.focused_editor().unwrap().1.range(), 0..16);
}

#[test]
fn read_only_text_can_be_selected_and_copied_but_not_changed() {
    let value = signal("fixed".to_owned());
    let mut ui = TestHarness::with_options(400.0, 200.0, options(Platform::Linux), move || {
        column(text_edit(value).read_only(true).width(200.0))
    });
    ui.tab();
    assert!(!ui.tree().ime_allowed());
    ui.type_text("x");
    ui.press("Backspace");
    ui.press("Ctrl+A");
    ui.press("Ctrl+X");
    ui.press("Ctrl+C");
    assert_eq!(value.get(), "fixed");
    assert_eq!(ui.clipboard().contents().as_deref(), Some("fixed"));
}

#[test]
fn the_caret_blinks_unless_motion_is_reduced() {
    let caret_shown = |ui: &mut TestHarness| {
        ui.scene().items().iter().any(|item| match &item.primitive {
            Primitive::Box { rect, .. } => rect.size.width == 1.5,
            _ => false,
        })
    };
    let (mut ui, _) = field("blink", Platform::Linux);
    assert!(caret_shown(&mut ui));
    let wait = ui.tree().next_deadline().expect("the caret blinks");
    ui.advance_time(wait);
    assert!(!caret_shown(&mut ui));
    ui.advance_time(ui.tree().next_deadline().unwrap());
    assert!(caret_shown(&mut ui));
    // Typing shows the caret at once.
    ui.advance_time(wait);
    ui.type_text("!");
    assert!(caret_shown(&mut ui));

    ui.set_preferences(SystemPreferences {
        reduce_motion: true,
        ..SystemPreferences::default()
    });
    assert_eq!(ui.tree().next_deadline(), None);
    ui.advance_time(wait);
    assert!(caret_shown(&mut ui));
}

#[test]
fn a_long_single_line_scrolls_to_keep_the_caret_visible() {
    let value = signal("x".repeat(200));
    let mut ui = TestHarness::with_options(400.0, 200.0, options(Platform::Linux), move || {
        column(text_edit(value).width(100.0)).padding(10.0)
    });
    ui.tab();
    let caret = ui.tree().ime_cursor_area().unwrap();
    assert!(
        caret.origin.x <= 111.0 && caret.origin.x >= 10.0,
        "{caret:?}"
    );
    ui.press("Home");
    let caret = ui.tree().ime_cursor_area().unwrap();
    assert!((caret.origin.x - 10.0).abs() < 1.0, "{caret:?}");
}

/// Text being composed, with its caret.
type Composition = (String, Option<std::ops::Range<usize>>);

#[test]
fn an_element_drawing_its_own_text_receives_the_composition_and_places_the_candidates() {
    let composed: Rc<RefCell<Vec<Composition>>> = Rc::default();
    let typed: Rc<RefCell<String>> = Rc::default();
    let caret = signal(vitral_core::Rect::new(30.0, 10.0, 2.0, 16.0));
    let (seen, text) = (composed.clone(), typed.clone());
    let mut ui = TestHarness::new(400.0, 300.0, move || {
        column((
            vitral_view::empty().height(20.0),
            container(vitral_view::empty())
                .focus(vitral_view::FocusHandle::new())
                .width(200.0)
                .height(100.0)
                .on_text_input(move |typed| text.borrow_mut().push_str(typed))
                .on_ime_preedit(move |text, cursor| {
                    seen.borrow_mut().push((text.to_owned(), cursor));
                })
                .ime_area(move || Some(caret.get_untracked())),
        ))
    });
    ui.tab();
    assert!(ui.tree().ime_allowed());
    ui.ime_preedit("にほ");
    assert_eq!(
        composed.borrow().as_slice(),
        [("にほ".to_owned(), Some(6..6))]
    );
    // The candidates go next to the caret the element reports, inside the element.
    let area = ui.tree().ime_cursor_area().unwrap();
    assert_eq!((area.origin.x, area.origin.y), (30.0, 30.0));
    caret.set(vitral_core::Rect::new(50.0, 10.0, 2.0, 16.0));
    assert_eq!(ui.tree().ime_cursor_area().unwrap().origin.x, 50.0);
    ui.ime_commit("日本");
    assert_eq!(typed.borrow().as_str(), "日本");
}

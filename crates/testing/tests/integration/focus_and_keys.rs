//! Focus, Tab navigation, key handlers, shortcuts and actions.

use std::{cell::RefCell, rc::Rc};
use vitral_core::Point;
use vitral_reactive::signal;
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_view::{
    FocusHandle, Interaction, KeyEvent, Keymap, Platform, Propagation, ViewError, column,
    container, row, text, text_edit,
};

fn linux() -> HarnessOptions {
    HarnessOptions {
        platform: Platform::Linux,
        ..HarnessOptions::default()
    }
}

/// A focusable box labelled `name` that records when it gains focus.
fn field(name: &'static str, log: Rc<RefCell<Vec<&'static str>>>) -> vitral_view::Element {
    container(text(name))
        .padding(4.0)
        .focusable()
        .on_focus(move || log.borrow_mut().push(name))
}

#[test]
fn tab_and_shift_tab_cycle_through_focusable_elements_in_order() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = log.clone();
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        column((
            field("first", log.clone()),
            text("not focusable"),
            row((field("second", log.clone()), field("third", log.clone()))),
            field("skipped", log.clone()).tab_stop(false),
        ))
    });
    assert_eq!(ui.focused(), None);
    for _ in 0..4 {
        ui.tab();
    }
    ui.shift_tab();
    ui.shift_tab();
    assert_eq!(
        *seen.borrow(),
        ["first", "second", "third", "first", "third", "second"]
    );
    assert!(ui.tree().is_focus_visible());
    // Clicking focuses even elements Tab skips, without a focus ring.
    ui.click_text("skipped");
    assert_eq!(seen.borrow().last(), Some(&"skipped"));
    assert!(!ui.tree().is_focus_visible());
    // Clicking where nothing can take focus removes it.
    ui.click_text("not focusable");
    assert_eq!(ui.focused(), None);
}

#[test]
fn disabled_and_hidden_elements_are_skipped_and_lose_focus() {
    let disabled = signal(false);
    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = log.clone();
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        column((
            field("a", log.clone()),
            column(field("b", log.clone())).disabled(move || disabled.get()),
            field("c", log.clone()).hidden(true),
        ))
    });
    ui.tab();
    ui.tab();
    assert_eq!(*seen.borrow(), ["a", "b"]);
    disabled.set(true);
    // Focus leaves the element that became disabled.
    assert_eq!(ui.focused(), None);
    ui.tab();
    // Only "a" is left, so Tab keeps focus there: it gains focus once.
    ui.tab();
    assert_eq!(*seen.borrow(), ["a", "b", "a"]);
    // A click on a disabled element does not focus it.
    ui.click_text("b");
    assert_eq!(ui.focused(), None);
}

#[test]
fn focus_traps_keep_tab_inside() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = log.clone();
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        column((
            field("outside", log.clone()),
            column((field("one", log.clone()), field("two", log.clone()))).focus_trap(),
        ))
    });
    ui.click_text("one");
    ui.tab();
    ui.tab();
    ui.shift_tab();
    assert_eq!(*seen.borrow(), ["one", "two", "one", "two"]);
}

#[test]
fn focus_handles_follow_and_move_focus() {
    let handle = signal(None::<FocusHandle>);
    let blurred = Rc::new(RefCell::new(0));
    let count = blurred.clone();
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        let focus = FocusHandle::new();
        handle.set(Some(focus));
        let count = count.clone();
        column((
            container(text(move || {
                if focus.is_focus_visible() {
                    "ring".to_owned()
                } else if focus.is_focused() {
                    "focused".to_owned()
                } else {
                    "idle".to_owned()
                }
            }))
            .focus(focus)
            .on_blur(move || *count.borrow_mut() += 1),
            container(text("other")).focusable(),
        ))
    });
    let focus = handle.get().unwrap();
    assert!(ui.has_text("idle"));
    focus.focus();
    assert!(ui.has_text("ring"));
    ui.click_text("ring");
    assert!(ui.has_text("focused"));
    ui.click_text("other");
    assert!(ui.has_text("idle"));
    assert_eq!(*blurred.borrow(), 1);
    focus.focus();
    focus.blur();
    assert!(ui.has_text("idle"));
    assert_eq!(*blurred.borrow(), 2);
}

#[test]
fn interaction_reports_hover_press_and_focus() {
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), || {
        let interaction = Interaction::new();
        column((
            container(text(move || {
                let state = interaction.get();
                format!(
                    "h{} p{} f{}",
                    state.hovered as u8, state.pressed as u8, state.focused as u8
                )
            }))
            .focusable()
            .interaction(interaction),
            text("elsewhere"),
        ))
    });
    let rect = ui.find_text("h0 p0 f0").unwrap();
    let inside = Point::new(rect.origin.x + 2.0, rect.origin.y + 2.0);
    ui.move_pointer(inside);
    assert!(ui.has_text("h1 p0 f0"));
    ui.tree()
        .pointer_pressed(inside, vitral_view::MouseButton::Left);
    assert!(ui.has_text("h1 p1 f1"));
    ui.tree()
        .pointer_released(inside, vitral_view::MouseButton::Left);
    assert!(ui.has_text("h1 p0 f1"));
    ui.move_pointer(Point::new(250.0, 250.0));
    assert!(ui.has_text("h0 p0 f1"));
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    Save,
    Find,
    Close,
}

#[test]
fn shortcuts_trigger_actions_from_the_focused_element_up() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = log.clone();
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        let inner_log = log.clone();
        let outer_log = log.clone();
        column((
            container(text("inner"))
                .focusable()
                .bind("Ctrl+S", Command::Save)
                .on_action(move |command: &Command| {
                    inner_log.borrow_mut().push(("inner", *command))
                }),
            container(text("plain")).focusable(),
        ))
        .bind("Ctrl+S", Command::Close)
        .bind("Ctrl+F", Command::Find)
        .on_action(move |command: &Command| outer_log.borrow_mut().push(("outer", *command)))
    });
    ui.click_text("inner");
    assert!(ui.press("Ctrl+S"));
    assert!(ui.press("Ctrl+F"));
    ui.click_text("plain");
    assert!(ui.press("Ctrl+S"));
    // Unbound keys are not used.
    assert!(!ui.press("Ctrl+J"));
    assert_eq!(
        *seen.borrow(),
        [
            // The binding nearest the focus wins, and the action starts at the focus.
            ("inner", Command::Save),
            ("inner", Command::Find),
            ("outer", Command::Close),
        ]
    );
    // Actions can also be dispatched directly.
    assert!(ui.tree().dispatch(Command::Find));
    assert_eq!(seen.borrow().last(), Some(&("outer", Command::Find)));
    assert!(!ui.tree().dispatch("nobody handles text"));
}

#[test]
fn chords_wait_for_their_second_key() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = log.clone();
    let options = HarnessOptions {
        keymap: Keymap::new()
            .bind("Ctrl+K Ctrl+S", Command::Save)
            .bind("Ctrl+K", Command::Close),
        ..linux()
    };
    let mut ui = TestHarness::with_options(300.0, 300.0, options, move || {
        column(text("app")).on_action(move |command: &Command| log.borrow_mut().push(*command))
    });
    // A key that starts a chord waits for the rest, even though it is also bound alone.
    assert!(ui.press("Ctrl+K Ctrl+S"));
    // A second key that completes nothing drops the chord, and is used up by it.
    assert!(ui.press("Ctrl+K"));
    assert!(ui.press("Ctrl+Q"));
    assert!(!ui.press("Ctrl+Q"));
    assert_eq!(*seen.borrow(), [Command::Save]);
}

#[test]
fn key_handlers_bubble_and_can_stop_shortcuts() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = log.clone();
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        let (inner, outer, action) = (log.clone(), log.clone(), log.clone());
        column(
            container(text("target"))
                .focusable()
                .on_key_down(move |event: &KeyEvent| {
                    inner.borrow_mut().push("inner");
                    if event.modifiers.control {
                        Propagation::Stop
                    } else {
                        Propagation::Continue
                    }
                }),
        )
        .on_key_down(move |_| {
            outer.borrow_mut().push("outer");
            Propagation::Continue
        })
        .bind("Ctrl+S", Command::Save)
        .bind("X", Command::Close)
        .on_action(move |_: &Command| action.borrow_mut().push("action"))
    });
    ui.click_text("target");
    // Stopped: neither the parent nor the shortcut see it.
    assert!(ui.press("Ctrl+S"));
    assert!(ui.press("X"));
    assert_eq!(*seen.borrow(), ["inner", "inner", "outer", "action"]);
}

#[test]
fn typed_text_wins_over_single_key_shortcuts_in_editors() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = log.clone();
    let value = signal(String::new());
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        column(text_edit(value).width(200.0))
            .bind("J", Command::Find)
            .on_action(move |command: &Command| log.borrow_mut().push(*command))
    });
    ui.tab();
    ui.type_text("jj");
    assert_eq!(value.get(), "jj");
    assert!(seen.borrow().is_empty());
}

#[test]
fn bad_shortcuts_are_reported_not_fatal() {
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), || {
        column(text("x")).bind("Ctrl+Nope", Command::Save)
    });
    let errors = ui.take_errors();
    assert!(
        matches!(&errors[..], [ViewError::Shortcut(error)] if error.part == "Nope"),
        "{errors:?}"
    );
    assert!(ui.take_errors().is_empty());
    assert!(!ui.press("Ctrl+N"));
}

#[test]
fn a_click_on_an_element_that_keeps_the_focus_leaves_it_where_it_was() {
    let presses = Rc::new(RefCell::new(0));
    let counted = presses.clone();
    let mut ui = TestHarness::with_options(300.0, 300.0, linux(), move || {
        let counted = counted.clone();
        column((
            text_edit(signal(String::new())),
            container(text("Bold"))
                .padding(4.0)
                .focusable()
                .focus_on_click(false)
                .on_click(move |_| *counted.borrow_mut() += 1),
            container(row(text("Plain area")))
                .padding(4.0)
                .focus_on_click(false),
            container(text("Takes focus")).padding(4.0).focusable(),
        ))
    });
    ui.tab();
    let editor = ui.focused();
    assert!(editor.is_some());

    ui.click_text("Bold");
    assert_eq!(*presses.borrow(), 1, "the click still reaches the element");
    assert_eq!(ui.focused(), editor, "the click on Bold moved the focus");
    ui.type_text("x");
    assert_eq!(ui.focused_text(), "x");

    ui.click_text("Plain area");
    assert_eq!(
        ui.focused(),
        editor,
        "a click inside the area moved the focus"
    );

    // Tab still stops at it.
    ui.tab();
    assert_ne!(ui.focused(), editor);
    let bold = ui.focused();

    // An element that takes focus on click still does.
    ui.click_text("Takes focus");
    assert_ne!(ui.focused(), bold);
    assert_ne!(ui.focused(), editor);
}

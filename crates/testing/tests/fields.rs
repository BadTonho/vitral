//! Text fields and number fields, and the editing features they are built on.

use std::{cell::RefCell, rc::Rc};
use vitral_core::{Color, Point};
use vitral_layout::Align;
use vitral_reactive::{Signal, signal};
use vitral_render::Primitive;
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_view::{Platform, Role, SemanticAction, column, text, text_edit};
use vitral_widgets::{Look, NumberFormat, button, number_field, provide_look, text_field};

type Log = Rc<RefCell<Vec<String>>>;

fn texts_in(ui: &mut TestHarness, color: Color) -> usize {
    ui.scene()
        .items()
        .iter()
        .filter(
            |item| matches!(&item.primitive, Primitive::Text { color: used, .. } if *used == color),
        )
        .count()
}

fn field(log: &Log) -> (TestHarness, Signal<String>) {
    let (changes, submits) = (log.clone(), log.clone());
    let mut handle = None;
    let ui = TestHarness::new(400.0, 200.0, || {
        let value = signal(String::new());
        handle = Some(value);
        column(
            text_field(value)
                .accessible_label("Name")
                .placeholder("Your name")
                .max_length(6)
                .filter(|text| text.replace(char::is_numeric, ""))
                .on_change(move |text| changes.borrow_mut().push(format!("change {text}")))
                .on_submit(move |text| submits.borrow_mut().push(format!("submit {text}"))),
        )
        .padding(20.0)
        .align_items(Align::Start)
    });
    (ui, handle.expect("the view ran"))
}

#[test]
fn a_text_field_filters_limits_and_reports_what_the_user_types() {
    let log = Log::default();
    let (mut ui, value) = field(&log);
    let muted = ui.tree().theme().colors.muted_text;
    assert_eq!(texts_in(&mut ui, muted), 1, "the placeholder shows");
    ui.focus_role(Role::TextInput, "Name");
    ui.type_text("Ad4a");
    assert_eq!(value.get_untracked(), "Ada");
    assert_eq!(texts_in(&mut ui, muted), 0);
    // Rejected input changes nothing.
    ui.type_text("7");
    ui.clipboard_write("123 Lovelace");
    ui.press("Mod+V");
    assert_eq!(value.get_untracked(), "Ada Lo");
    ui.type_text("v");
    ui.press("Enter");
    assert_eq!(
        *log.borrow(),
        [
            "change A",
            "change Ad",
            "change Ada",
            "change Ada Lo",
            "submit Ada Lo"
        ]
    );
    // What the application sets is not filtered, limited or reported.
    log.borrow_mut().clear();
    value.set("Application 42".into());
    assert_eq!(ui.focused_text(), "Application 42");
    assert!(log.borrow().is_empty());
}

#[test]
fn input_methods_and_assistive_technology_follow_the_same_rules() {
    let log = Log::default();
    let (mut ui, value) = field(&log);
    ui.focus_role(Role::TextInput, "Name");
    ui.ime_preedit("日本1");
    assert_eq!(value.get_untracked(), "", "composing changes nothing");
    ui.ime_commit("日本1語テキスト長い");
    assert_eq!(value.get_untracked(), "日本語テキス");
    let node = ui.get_by_role(Role::TextInput, "Name");
    assert!(ui.perform(node.id, SemanticAction::SetValue("Grace 99 Hopper".into())));
    assert_eq!(value.get_untracked(), "Grace ");
    assert!(ui.perform(node.id, SemanticAction::SetValue(String::new())));
    assert_eq!(value.get_untracked(), "");
    let node = ui.get_by_role(Role::TextInput, "Name");
    assert_eq!(node.data.placeholder.as_deref(), Some("Your name"));
}

#[test]
fn pressing_the_frame_focuses_the_text() {
    let log = Log::default();
    let (mut ui, _) = field(&log);
    let bounds = ui.get_by_role(Role::TextInput, "Name").bounds;
    // Just above the text, inside the frame's padding.
    ui.click(Point::new(bounds.origin.x + 2.0, bounds.origin.y - 2.0));
    assert!(ui.get_by_role(Role::TextInput, "Name").focused);
    ui.assert_accessible();
}

#[test]
fn a_password_is_never_shown_copied_or_described() {
    let mut handles = None;
    let mut ui = TestHarness::new(400.0, 200.0, || {
        let value = signal("secret word".to_owned());
        let hidden = signal(true);
        handles = Some((value, hidden));
        text_field(value)
            .password(move || hidden.get())
            .accessible_label("Password")
    });
    let (value, hidden) = handles.expect("the view ran");
    let node = ui.get_by_role(Role::PasswordInput, "Password");
    let content = node.text.expect("text");
    assert_eq!(content.text, "•".repeat(11));
    assert!(ui.texts().iter().all(|info| !info.text.contains("secret")));
    assert!(!format!("{:?}", ui.semantics()).contains("secret"));
    ui.focus_role(Role::PasswordInput, "Password");
    assert!(ui.tree().ime_is_password());
    ui.clipboard_write("before");
    ui.press("Mod+A");
    ui.press("Mod+C");
    ui.press("Mod+X");
    assert_eq!(ui.clipboard_text(), "before");
    assert_eq!(value.get_untracked(), "secret word", "cut does nothing");
    // Word movement does not reveal where words end.
    ui.press("End");
    ui.press("Mod+Backspace");
    ui.press("Alt+Backspace");
    assert_eq!(value.get_untracked(), "");
    value.set("shown".into());
    hidden.set(false);
    assert!(ui.has_text("shown"));
    ui.get_by_role(Role::TextInput, "Password");
    assert!(!ui.tree().ime_is_password());
}

#[test]
fn a_read_only_or_invalid_field_says_so() {
    let mut handle = None;
    let mut ui = TestHarness::new(400.0, 200.0, || {
        let value = signal("kept".to_owned());
        let invalid = signal(false);
        handle = Some((value, invalid));
        text_field(value)
            .read_only(true)
            .invalid(move || invalid.get())
            .accessible_label("Code")
    });
    let (value, invalid) = handle.expect("the view ran");
    ui.focus_role(Role::TextInput, "Code");
    ui.type_text("x");
    assert_eq!(value.get_untracked(), "kept");
    let node = ui.get_by_role(Role::TextInput, "Code");
    assert!(node.data.read_only && !node.data.invalid);
    invalid.set(true);
    assert!(ui.get_by_role(Role::TextInput, "Code").data.invalid);
    let danger = ui.tree().theme().colors.danger;
    assert!(ui.scene().items().iter().any(|item| matches!(
        &item.primitive,
        Primitive::Box { paint, .. } if paint.border.color == danger
    )));
}

#[test]
fn a_multiline_field_takes_several_lines() {
    let mut handle = None;
    let mut ui = TestHarness::new(400.0, 300.0, || {
        let value = signal(String::new());
        handle = Some(value);
        text_field(value).multiline().accessible_label("Notes")
    });
    ui.focus_role(Role::MultilineTextInput, "Notes");
    ui.type_text("one");
    ui.press("Enter");
    ui.type_text("two");
    assert_eq!(handle.expect("the view ran").get_untracked(), "one\ntwo");
}

#[test]
fn editors_hint_while_empty_without_changing_their_value() {
    let mut handle = None;
    let mut ui = TestHarness::new(400.0, 100.0, || {
        let value = signal(String::new());
        handle = Some(value);
        column(text_edit(value).placeholder("Search")).align_items(Align::Start)
    });
    let value = handle.expect("the view ran");
    let muted = ui.tree().theme().colors.muted_text;
    assert_eq!(texts_in(&mut ui, muted), 1);
    assert!(ui.has_text(""), "the hint is not the content");
    let width = ui.texts()[0].rect.size.width;
    assert!(width > 20.0, "there is room for the hint: {width}");
    value.set("x".into());
    assert_eq!(texts_in(&mut ui, muted), 0);
}

struct Numbers {
    ui: TestHarness,
    price: Signal<f64>,
    log: Log,
}

fn numbers() -> Numbers {
    numbers_on(Platform::current())
}

/// The price field, with the keyboard conventions of `platform`.
fn numbers_on(platform: Platform) -> Numbers {
    let log = Log::default();
    let changes = log.clone();
    let mut handle = None;
    let options = HarnessOptions {
        platform,
        ..HarnessOptions::default()
    };
    let ui = TestHarness::with_options(400.0, 300.0, options, || {
        let price = signal(12.5);
        handle = Some(price);
        column((
            number_field(price)
                .range(0.0..=1000.0)
                .step(0.1)
                .format(
                    NumberFormat::new()
                        .decimal_separator(',')
                        .grouping_separator('.')
                        .precision(2),
                )
                .accessible_label("Price")
                .on_change(move |price| changes.borrow_mut().push(format!("{price}"))),
            button("Next"),
        ))
        .align_items(Align::Start)
    });
    Numbers {
        ui,
        price: handle.expect("the view ran"),
        log,
    }
}

fn shown(ui: &mut TestHarness, name: &str) -> String {
    ui.get_by_role(Role::SpinButton, name)
        .text
        .expect("a number field has text")
        .text
}

#[test]
fn typed_numbers_apply_on_enter_or_when_leaving() {
    let Numbers { mut ui, price, log } = numbers();
    assert_eq!(shown(&mut ui, "Price"), "12,50");
    ui.focus_role(Role::SpinButton, "Price");
    ui.press("Mod+A");
    ui.type_text("1.0a0,456");
    assert_eq!(price.get_untracked(), 12.5, "nothing changes while typing");
    ui.press("Enter");
    assert_eq!(price.get_untracked(), 100.46);
    assert_eq!(shown(&mut ui, "Price"), "100,46");

    ui.press("Mod+A");
    ui.type_text("5000");
    ui.tab();
    assert_eq!(price.get_untracked(), 1000.0, "limited to the range");
    assert_eq!(shown(&mut ui, "Price"), "1.000,00");
    assert_eq!(*log.borrow(), ["100.46", "1000"]);
}

#[test]
fn escape_and_text_that_is_no_number_give_the_value_back() {
    let Numbers { mut ui, price, log } = numbers();
    ui.focus_role(Role::SpinButton, "Price");
    ui.press("Mod+A");
    ui.type_text("99");
    ui.press("Escape");
    assert_eq!(shown(&mut ui, "Price"), "12,50");
    for wrong in ["-", ",", ""] {
        ui.press("Mod+A");
        ui.press("Backspace");
        ui.type_text(wrong);
        ui.press("Enter");
        assert_eq!(shown(&mut ui, "Price"), "12,50", "{wrong:?}");
    }
    assert_eq!(price.get_untracked(), 12.5);
    assert!(log.borrow().is_empty());
}

#[test]
fn arrows_step_numbers_and_leave_the_other_keys_to_the_text() {
    for platform in [Platform::Windows, Platform::Linux, Platform::MacOs] {
        let Numbers { mut ui, price, .. } = numbers_on(platform);
        ui.focus_role(Role::SpinButton, "Price");
        for _ in 0..3 {
            ui.press("Up");
        }
        assert_eq!(price.get_untracked(), 12.8, "no error accumulates");
        ui.press("PageUp");
        assert_eq!(price.get_untracked(), 13.8);
        ui.press("Down");
        assert_eq!(price.get_untracked(), 13.7);
        // The key that goes to the start of the line still does: Home, except on macOS,
        // where Home scrolls and Command+Left moves the caret.
        let line_start = if platform == Platform::MacOs {
            "Cmd+Left"
        } else {
            "Home"
        };
        ui.press(line_start);
        let caret = ui.focused_editor().expect("editor").1.focus;
        assert_eq!(caret, 0, "{platform:?}");
        // Neither it nor Home steps the number.
        ui.press("Home");
        assert_eq!(price.get_untracked(), 13.7, "{platform:?}");
    }
}

#[test]
fn stepping_and_assistive_technology_set_numbers() {
    let Numbers { mut ui, price, .. } = numbers();
    ui.focus_role(Role::SpinButton, "Price");
    // Stepping starts from what is typed.
    ui.press("Mod+A");
    ui.type_text("2");
    ui.press("Up");
    assert_eq!(price.get_untracked(), 2.1);

    let node = ui.get_by_role(Role::SpinButton, "Price");
    assert!(ui.perform(node.id, SemanticAction::Decrement));
    assert_eq!(price.get_untracked(), 2.0);
    assert!(ui.perform(node.id, SemanticAction::SetValue("7,25".into())));
    assert_eq!(price.get_untracked(), 7.25);
    assert!(ui.perform(node.id, SemanticAction::SetNumericValue(-5.0)));
    assert_eq!(price.get_untracked(), 0.0);
    let numeric = ui
        .get_by_role(Role::SpinButton, "Price")
        .data
        .numeric
        .expect("numeric");
    assert_eq!(
        (numeric.value, numeric.min, numeric.max),
        (Some(0.0), Some(0.0), Some(1000.0))
    );
    ui.assert_accessible();
}

#[test]
fn the_applications_numbers_show_unless_the_user_is_typing() {
    let Numbers { mut ui, price, .. } = numbers();
    price.set(3.0);
    assert_eq!(shown(&mut ui, "Price"), "3,00");
    ui.focus_role(Role::SpinButton, "Price");
    ui.press("Mod+A");
    ui.type_text("8");
    price.set(4.0);
    assert_eq!(shown(&mut ui, "Price"), "8");
    ui.press("Escape");
    assert_eq!(shown(&mut ui, "Price"), "4,00");
}

#[test]
fn optional_and_integer_fields_follow_their_type() {
    let mut handles = None;
    let mut ui = TestHarness::new(400.0, 300.0, || {
        let age = signal(None::<u8>);
        let count = signal(5_i32);
        handles = Some((age, count));
        column((
            number_field(age).accessible_label("Age"),
            number_field(count).accessible_label("Count"),
        ))
    });
    let (age, count) = handles.expect("the view ran");
    assert_eq!(shown(&mut ui, "Age"), "");
    ui.focus_role(Role::SpinButton, "Age");
    ui.type_text("-3,9999");
    ui.press("Enter");
    // Integers take no decimal separator, and stay within their type.
    assert_eq!(age.get_untracked(), Some(0));
    ui.press("Mod+A");
    ui.press("Backspace");
    ui.press("Enter");
    assert_eq!(age.get_untracked(), None);
    ui.press("Up");
    assert_eq!(age.get_untracked(), Some(0));

    ui.focus_role(Role::SpinButton, "Count");
    ui.press("Mod+A");
    ui.press("Backspace");
    ui.press("Enter");
    assert_eq!(
        count.get_untracked(),
        5,
        "a required number cannot be empty"
    );
    ui.press("Down");
    assert_eq!(count.get_untracked(), 4);
}

#[test]
fn vitrals_step_buttons_step_and_unstyled_fields_paint_nothing() {
    let Numbers { mut ui, price, .. } = numbers();
    let bounds = ui.get_by_role(Role::SpinButton, "Price").bounds;
    // The step buttons sit after the text: find them by their arrows.
    let arrows: Vec<Point> = ui
        .scene()
        .items()
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::Stroke { points, .. } => Some(points[1]),
            _ => None,
        })
        .collect();
    assert_eq!(arrows.len(), 2);
    assert!(arrows[0].x > bounds.right());
    ui.click(arrows[0]);
    assert_eq!(price.get_untracked(), 12.6);
    assert!(ui.get_by_role(Role::SpinButton, "Price").focused);
    ui.click(arrows[1]);
    ui.click(arrows[1]);
    assert_eq!(price.get_untracked(), 12.4);

    let mut plain = TestHarness::new(400.0, 200.0, || {
        provide_look(Look::unstyled());
        column((
            text_field(signal("a".to_owned())).accessible_label("a"),
            number_field(signal(1_i32)).accessible_label("b"),
            text("end"),
        ))
    });
    assert!(
        plain
            .scene()
            .items()
            .iter()
            .all(|item| matches!(item.primitive, Primitive::Text { .. }))
    );
}

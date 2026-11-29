//! Selects.

use std::{cell::RefCell, rc::Rc, time::Duration};
use vitral_core::Point;
use vitral_layout::{Align, Length};
use vitral_reactive::{Signal, signal};
use vitral_render::Primitive;
use vitral_testing::TestHarness;
use vitral_view::{Role, SemanticAction, column, empty, text};
use vitral_widgets::{Look, SelectOption, button, provide_look, select};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fruit {
    Apple,
    Apricot,
    Banana,
    Cherry,
    Mango,
}

fn fruits() -> Vec<SelectOption<Option<Fruit>>> {
    [
        (Fruit::Apple, "Apple", false),
        (Fruit::Apricot, "Apricot", false),
        (Fruit::Banana, "Banana", true),
        (Fruit::Cherry, "Cherry", false),
        (Fruit::Mango, "Mango", false),
    ]
    .into_iter()
    .map(|(fruit, label, disabled)| SelectOption::new(Some(fruit), label).disabled(disabled))
    .collect()
}

struct Fixture {
    ui: TestHarness,
    chosen: Signal<Option<Fruit>>,
    changes: Rc<RefCell<Vec<Option<Fruit>>>>,
}

fn fixture() -> Fixture {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let seen = changes.clone();
    let mut handle = None;
    let ui = TestHarness::new(400.0, 400.0, || {
        let chosen = signal(None);
        handle = Some(chosen);
        column((
            select(chosen, fruits)
                .placeholder("Pick one")
                .accessible_label("Fruit")
                .on_change(move |fruit| seen.borrow_mut().push(fruit)),
            button("Next"),
        ))
        .padding(20.0)
        .gap(8.0)
        .align_items(Align::Start)
    });
    Fixture {
        ui,
        chosen: handle.expect("the view ran"),
        changes,
    }
}

fn is_open(ui: &mut TestHarness) -> bool {
    ui.get_by_role(Role::ComboBox, "Fruit").data.expanded == Some(true)
}

fn focused(ui: &mut TestHarness) -> String {
    ui.semantics()
        .focused()
        .map(|node| node.name.clone())
        .unwrap_or_default()
}

#[test]
fn keys_open_the_list_and_move_without_choosing() {
    let Fixture {
        mut ui,
        chosen,
        changes,
    } = fixture();
    assert!(ui.has_text("Pick one"));
    for key in ["Space", "Enter", "Down", "Up", "Alt+Down"] {
        ui.focus_role(Role::ComboBox, "Fruit");
        ui.press(key);
        assert!(is_open(&mut ui), "{key}");
        // Focus starts at the first option that can be chosen.
        assert_eq!(focused(&mut ui), "Apple", "{key}");
        ui.press("Escape");
        assert!(!is_open(&mut ui));
        assert_eq!(focused(&mut ui), "Fruit");
    }
    ui.press("Enter");
    ui.press("Down");
    assert_eq!(focused(&mut ui), "Apricot");
    // The disabled one is skipped.
    ui.press("Down");
    assert_eq!(focused(&mut ui), "Cherry");
    ui.press("End");
    assert_eq!(focused(&mut ui), "Mango");
    ui.press("Home");
    assert_eq!(focused(&mut ui), "Apple");
    ui.press("Up");
    assert_eq!(focused(&mut ui), "Mango");
    assert_eq!(chosen.get_untracked(), None);
    ui.press("Enter");
    assert_eq!(chosen.get_untracked(), Some(Fruit::Mango));
    assert!(!is_open(&mut ui));
    assert_eq!(focused(&mut ui), "Fruit");
    assert!(ui.has_text("Mango") && !ui.has_text("Pick one"));
    // The list opens at the chosen option.
    ui.press("Space");
    assert_eq!(focused(&mut ui), "Mango");
    ui.press("Up");
    ui.press("Space");
    assert_eq!(chosen.get_untracked(), Some(Fruit::Cherry));
    assert_eq!(*changes.borrow(), [Some(Fruit::Mango), Some(Fruit::Cherry)]);
}

#[test]
fn clicks_choose_and_tab_or_outside_presses_cancel() {
    let Fixture {
        mut ui,
        chosen,
        changes,
    } = fixture();
    ui.click_role(Role::ComboBox, "Fruit");
    assert!(is_open(&mut ui));
    ui.click_role(Role::ComboBox, "Fruit");
    assert!(!is_open(&mut ui), "a second click closes");
    ui.click_role(Role::ComboBox, "Fruit");
    ui.click_role(Role::ListBoxOption, "Banana");
    assert!(is_open(&mut ui), "a disabled option does nothing");
    ui.click_role(Role::ListBoxOption, "Cherry");
    assert_eq!(chosen.get_untracked(), Some(Fruit::Cherry));
    assert!(!is_open(&mut ui));

    ui.click_role(Role::ComboBox, "Fruit");
    ui.click(Point::new(390.0, 390.0));
    assert!(!is_open(&mut ui));

    ui.focus_role(Role::ComboBox, "Fruit");
    ui.press("Enter");
    ui.press("Down");
    ui.tab();
    assert!(!is_open(&mut ui));
    assert_eq!(focused(&mut ui), "Next");
    assert_eq!(chosen.get_untracked(), Some(Fruit::Cherry));
    assert_eq!(changes.borrow().len(), 1);
}

#[test]
fn typing_searches_with_and_without_the_list() {
    let Fixture { mut ui, chosen, .. } = fixture();
    ui.focus_role(Role::ComboBox, "Fruit");
    ui.type_text("c");
    assert_eq!(chosen.get_untracked(), Some(Fruit::Cherry));
    assert!(!is_open(&mut ui));
    ui.advance_time(Duration::from_secs(2));
    ui.type_text("a");
    assert_eq!(chosen.get_untracked(), Some(Fruit::Apple));
    // The same letter again moves on.
    ui.advance_time(Duration::from_millis(100));
    ui.type_text("a");
    assert_eq!(chosen.get_untracked(), Some(Fruit::Apricot));
    ui.advance_time(Duration::from_secs(2));
    ui.type_text("man");
    assert_eq!(chosen.get_untracked(), Some(Fruit::Mango));
    ui.advance_time(Duration::from_secs(2));
    ui.press("Enter");
    ui.type_text("ap");
    assert_eq!(focused(&mut ui), "Apple");
    ui.type_text("r");
    assert_eq!(focused(&mut ui), "Apricot");
    assert_eq!(chosen.get_untracked(), Some(Fruit::Mango));
    // A disabled option is never found.
    ui.advance_time(Duration::from_secs(2));
    ui.type_text("b");
    assert_eq!(focused(&mut ui), "Apricot");
}

#[test]
fn assistive_technology_expands_chooses_and_reads_it() {
    let Fixture { mut ui, chosen, .. } = fixture();
    let combo = ui.get_by_role(Role::ComboBox, "Fruit");
    assert_eq!(combo.data.expanded, Some(false));
    assert_eq!(combo.data.placeholder.as_deref(), Some("Pick one"));
    assert!(ui.perform(combo.id, SemanticAction::Expand));
    let list = ui.get_by_role(Role::ListBox, "Fruit");
    assert_eq!(list.children.len(), 5);
    let cherry = ui.get_by_role(Role::ListBoxOption, "Cherry");
    assert_eq!(cherry.data.position_in_set, Some((4, 5)));
    assert_eq!(cherry.data.selected, Some(false));
    assert!(ui.get_by_role(Role::ListBoxOption, "Banana").disabled);
    let combo = ui.get_by_role(Role::ComboBox, "Fruit");
    assert_eq!(
        combo.data.controls.and_then(|list| list.get_untracked()),
        Some(list.id)
    );
    assert!(ui.perform(cherry.id, SemanticAction::Click));
    assert_eq!(chosen.get_untracked(), Some(Fruit::Cherry));
    let combo = ui.get_by_role(Role::ComboBox, "Fruit");
    assert_eq!(combo.data.value.as_deref(), Some("Cherry"));
    assert_eq!(combo.data.expanded, Some(false));
    assert!(ui.perform(combo.id, SemanticAction::SetValue("Mango".into())));
    assert_eq!(chosen.get_untracked(), Some(Fruit::Mango));
    assert!(!ui.perform(combo.id, SemanticAction::SetValue("Banana".into())));
    ui.assert_accessible();
}

#[test]
fn the_options_may_change_and_a_select_near_the_bottom_opens_upward() {
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 300.0, || {
        let options = signal(vec!["one".to_owned()]);
        let chosen = signal("one".to_owned());
        handle = Some(options);
        column((
            empty().height(Length::Px(260.0)),
            select(chosen, move || {
                options
                    .get()
                    .into_iter()
                    .map(|name| SelectOption::new(name.clone(), name))
                    .collect()
            })
            .option_view(|option| text(format!("• {}", option.label)))
            .accessible_label("Number"),
        ))
    });
    let options = handle.expect("the view ran");
    assert!(ui.has_text("• one"));
    options.set((0..40).map(|number| format!("n{number}")).collect());
    ui.click_role(Role::ComboBox, "Number");
    let combo = ui.get_by_role(Role::ComboBox, "Number").bounds;
    let list = ui.get_by_role(Role::ListBox, "Number").bounds;
    assert!(list.bottom() <= combo.origin.y, "{list:?} above {combo:?}");
    assert!(list.origin.y >= 4.0);
    // As wide as the select, within the margin kept at the window's edges.
    assert!(
        list.size.width >= combo.size.width.min(292.0),
        "{list:?} {combo:?}"
    );
    ui.press("End");
    let last = ui.get_by_role(Role::ListBoxOption, "n39").bounds;
    assert!(
        last.origin.y >= list.origin.y && last.bottom() <= list.bottom() + 0.5,
        "scrolled into view: {last:?} in {list:?}"
    );
    options.set(vec!["only".to_owned()]);
    assert_eq!(ui.all_by_role(Role::ListBoxOption).len(), 1);
}

#[test]
fn an_unstyled_select_works_and_paints_nothing() {
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 300.0, || {
        provide_look(Look::unstyled());
        let chosen = signal(None);
        handle = Some(chosen);
        select(chosen, fruits).accessible_label("Fruit")
    });
    let chosen = handle.expect("the view ran");
    ui.focus_role(Role::ComboBox, "Fruit");
    ui.press("Enter");
    assert!(
        ui.scene()
            .items()
            .iter()
            .all(|item| matches!(item.primitive, Primitive::Text { .. }))
    );
    ui.press("Down");
    ui.press("Enter");
    assert_eq!(chosen.get_untracked(), Some(Fruit::Apricot));
}

#[test]
fn a_change_handler_may_remove_the_select() {
    let mut ui = TestHarness::new(300.0, 300.0, || {
        let shown = signal(true);
        column(vitral_view::dynamic(move || {
            if shown.get() {
                column(
                    select(signal(None), fruits)
                        .accessible_label("Fruit")
                        .on_change(move |_| shown.set(false)),
                )
            } else {
                column(text("removed"))
            }
        }))
    });
    ui.focus_role(Role::ComboBox, "Fruit");
    ui.press("Enter");
    ui.press("Enter");
    assert!(ui.has_text("removed"));
    assert!(ui.take_errors().is_empty());
}

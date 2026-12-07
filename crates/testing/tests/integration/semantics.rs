//! What assistive technologies are told, and what they can ask for.

use std::{cell::Cell, rc::Rc};
use vitral_reactive::signal;
use vitral_testing::TestHarness;
use vitral_view::{
    ElementRef, Role, ScrollAxes, SemanticAction, Semantics, Toggled, column, container, empty,
    row, text, text_edit,
};

#[test]
fn text_editors_and_scroll_containers_describe_themselves() {
    let mut ui = TestHarness::new(300.0, 200.0, || {
        let value = signal("typed".to_owned());
        // The plain containers in between mean nothing and are left out.
        column(container(column((
            row(text("Title"))
                .scroll(ScrollAxes::Horizontal)
                .height(40.0),
            container(container(text_edit(value))),
        ))))
    });
    let roles: Vec<Role> = ui.semantics().nodes.iter().map(|node| node.role).collect();
    assert_eq!(
        roles,
        [Role::Window, Role::ScrollView, Role::Label, Role::TextInput]
    );
}

#[test]
fn names_come_from_labels_then_labelling_elements_then_content() {
    let mut ui = TestHarness::new(300.0, 300.0, || {
        let caption = ElementRef::new();
        let value = signal(String::new());
        column((
            container(row((text("Save"), text("now")))).semantics(Semantics::new(Role::Button)),
            container(text("×"))
                .accessible_label("Close")
                .semantics(Semantics::new(Role::Button)),
            text("Name").element_ref(caption),
            text_edit(value).semantics(Semantics::new(Role::TextInput).labelled_by(caption)),
            container(text("hidden from readers")).semantics_hidden(),
            text("not shown").hidden(true),
            container(text("Open")).on_click(|_| {}),
        ))
    });
    ui.get_by_role(Role::Button, "Save now");
    ui.get_by_role(Role::Button, "Close");
    ui.get_by_role(Role::TextInput, "Name");
    ui.get_by_role(Role::Group, "Open");
    let labels: Vec<String> = ui
        .all_by_role(Role::Label)
        .into_iter()
        .map(|node| node.name)
        .collect();
    // Text that names a button or a clickable element is not repeated.
    assert_eq!(labels, ["Name"]);
    ui.assert_accessible();
}

#[test]
#[should_panic(expected = "elements without a name")]
fn assert_accessible_finds_unnamed_controls() {
    let mut ui = TestHarness::new(100.0, 100.0, || {
        empty()
            .size(10.0, 10.0)
            .semantics(Semantics::new(Role::Button))
    });
    ui.assert_accessible();
}

#[test]
fn properties_follow_signals_and_request_a_new_frame() {
    let mut handle = None;
    let mut ui = TestHarness::new(200.0, 100.0, || {
        let on = signal(false);
        handle = Some(on);
        container(text("Mute")).semantics(
            Semantics::new(Role::Switch)
                .toggled(move || if on.get() { Toggled::On } else { Toggled::Off }),
        )
    });
    let on = handle.expect("the view ran");
    assert_eq!(
        ui.get_by_role(Role::Switch, "Mute").data.toggled,
        Some(Toggled::Off)
    );
    ui.scene();
    assert!(!ui.tree().needs_frame());
    on.set(true);
    assert!(ui.tree().needs_frame());
    assert_eq!(
        ui.get_by_role(Role::Switch, "Mute").data.toggled,
        Some(Toggled::On)
    );
}

#[test]
fn actions_focus_click_and_edit_but_not_what_is_disabled_or_gone() {
    let clicks = Rc::new(Cell::new(0));
    let clicked = clicks.clone();
    let mut handles = None;
    let mut ui = TestHarness::new(300.0, 200.0, || {
        let value = signal("hello".to_owned());
        let disabled = signal(false);
        let shown = signal(true);
        handles = Some((value, disabled, shown));
        column((
            container(text("Add"))
                .focusable()
                .on_click(move |_| clicked.set(clicked.get() + 1))
                .semantics(Semantics::new(Role::Button))
                .disabled(move || disabled.get())
                .hidden(move || !shown.get()),
            text_edit(value).accessible_label("Greeting"),
        ))
    });
    let (value, disabled, shown) = handles.expect("the view ran");
    let button = ui.get_by_role(Role::Button, "Add");
    assert!(button.focusable && button.clickable && !button.focused);
    assert!(ui.perform(button.id, SemanticAction::Focus));
    assert!(ui.get_by_role(Role::Button, "Add").focused);
    assert!(ui.perform(button.id, SemanticAction::Click));
    assert_eq!(clicks.get(), 1);
    // Nothing handles stepping a button.
    assert!(!ui.perform(button.id, SemanticAction::Increment));

    disabled.set(true);
    assert!(ui.get_by_role(Role::Button, "Add").disabled);
    assert!(!ui.perform(button.id, SemanticAction::Click));
    disabled.set(false);
    shown.set(false);
    assert!(!ui.perform(button.id, SemanticAction::Click));
    assert_eq!(clicks.get(), 1);

    let editor = ui.get_by_role(Role::TextInput, "Greeting");
    assert!(ui.perform(
        editor.id,
        SemanticAction::SetTextSelection {
            anchor: 0,
            focus: 5
        }
    ));
    assert!(ui.perform(editor.id, SemanticAction::ReplaceSelectedText("hi".into())));
    assert_eq!(value.get_untracked(), "hi");
    assert!(ui.perform(editor.id, SemanticAction::SetValue("bye".into())));
    assert_eq!(value.get_untracked(), "bye");
    let content = ui
        .get_by_role(Role::TextInput, "Greeting")
        .text
        .expect("editors report their text");
    assert_eq!((content.text.as_str(), content.focus), ("bye", 3));
}

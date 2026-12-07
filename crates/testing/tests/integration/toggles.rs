//! Check boxes, switches and radio buttons.

use std::{cell::RefCell, rc::Rc};
use vitral_layout::Align;
use vitral_reactive::{Signal, signal};
use vitral_render::Primitive;
use vitral_testing::TestHarness;
use vitral_view::{Role, SemanticAction, Toggled, column, for_each, text};
use vitral_widgets::{Binding, Look, button, checkbox, provide_look, radio, radio_group, switch};

fn toggled(ui: &mut TestHarness, role: Role, name: &str) -> Option<Toggled> {
    ui.get_by_role(role, name).data.toggled
}

#[test]
fn a_check_box_toggles_by_click_space_and_assistive_technology() {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let seen = changes.clone();
    let submits = Rc::new(RefCell::new(0));
    let submitted = submits.clone();
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 200.0, || {
        let checked = signal(false);
        handle = Some(checked);
        column(checkbox(checked, "Subscribe").on_change(move |value| seen.borrow_mut().push(value)))
            .align_items(Align::Start)
            .bind("Enter", Submit)
            .on_action(move |_: &Submit| *submitted.borrow_mut() += 1)
    });
    #[derive(Clone, Copy)]
    struct Submit;
    let checked = handle.expect("the view ran");
    assert_eq!(
        toggled(&mut ui, Role::CheckBox, "Subscribe"),
        Some(Toggled::Off)
    );
    ui.click_role(Role::CheckBox, "Subscribe");
    assert!(checked.get_untracked());
    assert_eq!(
        toggled(&mut ui, Role::CheckBox, "Subscribe"),
        Some(Toggled::On)
    );
    ui.focus_role(Role::CheckBox, "Subscribe");
    ui.press("Space");
    assert!(!checked.get_untracked());
    // Enter belongs to what is around the box.
    ui.press("Enter");
    assert!(!checked.get_untracked());
    assert_eq!(*submits.borrow(), 1);
    let node = ui.get_by_role(Role::CheckBox, "Subscribe");
    assert!(ui.perform(node.id, SemanticAction::Click));
    assert!(checked.get_untracked());
    // The application's own writes show without calling `on_change`.
    checked.set(false);
    assert_eq!(
        toggled(&mut ui, Role::CheckBox, "Subscribe"),
        Some(Toggled::Off)
    );
    assert_eq!(*changes.borrow(), [true, false, true]);
    ui.assert_accessible();
}

#[test]
fn a_mixed_check_box_becomes_checked() {
    let mut handles = None;
    let mut ui = TestHarness::new(300.0, 100.0, || {
        let all = signal(true);
        let mixed = signal(true);
        handles = Some((all, mixed));
        checkbox(all, "All")
            .mixed(move || mixed.get())
            .on_change(move |_| mixed.set(false))
    });
    let (all, _) = handles.expect("the view ran");
    assert_eq!(
        toggled(&mut ui, Role::CheckBox, "All"),
        Some(Toggled::Mixed)
    );
    ui.click_role(Role::CheckBox, "All");
    assert!(all.get_untracked());
    assert_eq!(toggled(&mut ui, Role::CheckBox, "All"), Some(Toggled::On));
}

#[test]
fn a_switch_can_be_bound_to_part_of_a_larger_value() {
    #[derive(Clone)]
    struct Settings {
        muted: bool,
        volume: u8,
    }
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 100.0, || {
        let settings = signal(Settings {
            muted: false,
            volume: 7,
        });
        handle = Some(settings);
        switch(
            Binding::new(
                move || settings.with(|settings| settings.muted),
                move |muted| settings.update(|settings| settings.muted = muted),
            ),
            "Mute",
        )
    });
    let settings = handle.expect("the view ran");
    ui.focus_role(Role::Switch, "Mute");
    ui.press("Space");
    let current = settings.get_untracked();
    assert!(current.muted);
    assert_eq!(current.volume, 7);
    assert_eq!(toggled(&mut ui, Role::Switch, "Mute"), Some(Toggled::On));
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plan {
    Free,
    Pro,
    Team,
    Gone,
}

fn plans(selected: Signal<Option<Plan>>) -> impl vitral_view::View {
    column((
        button("Before"),
        radio_group(column((
            radio(selected, Some(Plan::Free), "Free"),
            radio(selected, Some(Plan::Gone), "Gone").disabled(true),
            radio(selected, Some(Plan::Pro), "Pro"),
            radio(selected, Some(Plan::Team), "Team"),
        )))
        .accessible_label("Plan"),
        button("After"),
    ))
}

#[test]
fn radio_buttons_are_one_tab_stop_where_arrows_select() {
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 300.0, || {
        let selected = signal(None);
        handle = Some(selected);
        plans(selected)
    });
    let selected: Signal<Option<Plan>> = handle.expect("the view ran");
    let focused = |ui: &mut TestHarness| ui.semantics().focused().map(|node| node.name.clone());

    ui.tab();
    ui.tab();
    // With nothing selected, Tab reaches the first; nothing changes until the user acts.
    assert_eq!(focused(&mut ui).as_deref(), Some("Free"));
    assert_eq!(selected.get_untracked(), None);
    ui.press("Space");
    assert_eq!(selected.get_untracked(), Some(Plan::Free));
    // The disabled one is skipped.
    ui.press("Down");
    assert_eq!(selected.get_untracked(), Some(Plan::Pro));
    ui.press("Right");
    assert_eq!(selected.get_untracked(), Some(Plan::Team));
    ui.press("Down");
    assert_eq!(selected.get_untracked(), Some(Plan::Free));
    ui.press("Up");
    assert_eq!(selected.get_untracked(), Some(Plan::Team));
    ui.tab();
    assert_eq!(focused(&mut ui).as_deref(), Some("After"));
    // Coming back reaches the selected one.
    selected.set(Some(Plan::Pro));
    ui.shift_tab();
    assert_eq!(focused(&mut ui).as_deref(), Some("Pro"));

    ui.click_role(Role::RadioButton, "Free");
    assert_eq!(selected.get_untracked(), Some(Plan::Free));
    ui.click_role(Role::RadioButton, "Gone");
    assert_eq!(selected.get_untracked(), Some(Plan::Free));

    let group = ui.get_by_role(Role::RadioGroup, "Plan");
    assert_eq!(group.children.len(), 4);
    assert_eq!(
        ui.get_by_role(Role::RadioButton, "Pro")
            .data
            .position_in_set,
        Some((3, 4))
    );
    ui.assert_accessible();
}

#[test]
fn radio_buttons_may_come_from_a_list() {
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 200.0, || {
        let selected = signal(0_u32);
        handle = Some(selected);
        radio_group(for_each(
            || vec![1_u32, 2, 3],
            |item| *item,
            move |item| radio(selected, item, text(format!("Item {item}"))),
        ))
        .accessible_label("Items")
    });
    let selected = handle.expect("the view ran");
    ui.tab();
    ui.press("Down");
    assert_eq!(selected.get_untracked(), 2);
}

#[test]
fn unstyled_toggles_paint_nothing_and_vitrals_paint_their_state() {
    fn view(selected: Signal<bool>) -> impl vitral_view::View {
        column((
            checkbox(selected, "Check"),
            switch(selected, "Switch"),
            radio_group(radio(selected, true, "Radio")),
        ))
    }
    let mut unstyled = TestHarness::new(300.0, 200.0, || {
        provide_look(Look::unstyled());
        view(signal(true))
    });
    unstyled.tab();
    assert!(
        unstyled
            .scene()
            .items()
            .iter()
            .all(|item| matches!(item.primitive, Primitive::Text { .. }))
    );
    let mut handle = None;
    let mut styled = TestHarness::new(300.0, 200.0, || {
        let selected = signal(false);
        handle = Some(selected);
        view(selected)
    });
    let strokes = |ui: &mut TestHarness| {
        ui.scene()
            .items()
            .iter()
            .filter(|item| matches!(item.primitive, Primitive::Stroke { .. }))
            .count()
    };
    let boxes = |ui: &mut TestHarness| ui.scene().items().len();
    assert_eq!(strokes(&mut styled), 0);
    let off = boxes(&mut styled);
    handle.expect("the view ran").set(true);
    // The check mark and the radio's dot appear.
    assert_eq!(strokes(&mut styled), 1);
    assert_eq!(boxes(&mut styled), off + 2);
}

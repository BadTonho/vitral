//! The overlay layer: placement, drawing and input above everything, closing and focus.

use std::{cell::RefCell, rc::Rc};
use vitral_core::{Color, Point};
use vitral_layout::{Align, Length};
use vitral_reactive::{Signal, signal};
use vitral_testing::TestHarness;
use vitral_view::{
    DismissReason, Element, ElementRef, OutsidePress, Overlay, OverlayTab, Role, ScrollAxes,
    ScrollDelta, ScrollHandle, Semantics, column, container, dynamic, empty, text,
};

type Reasons = Rc<RefCell<Vec<DismissReason>>>;

/// A focusable button of `name` that toggles `open`.
fn toggle(name: &'static str, open: Signal<bool>) -> Element {
    container(text(name))
        .focusable()
        .align_self(Align::Start)
        .semantics(Semantics::new(Role::Button))
        .on_click(move |_| open.update(|open| *open = !*open))
}

fn item(name: &'static str, element: ElementRef) -> Element {
    container(text(name))
        .focusable()
        .element_ref(element)
        .semantics(Semantics::new(Role::Button))
}

struct Menu {
    ui: TestHarness,
    open: Signal<bool>,
    reasons: Reasons,
    below: Rc<RefCell<u32>>,
    disabled: Signal<bool>,
    shown: Signal<bool>,
}

fn menu(outside: OutsidePress, tab: OverlayTab) -> Menu {
    let reasons = Reasons::default();
    let seen = reasons.clone();
    let below = Rc::new(RefCell::new(0));
    let clicked = below.clone();
    let mut handles = None;
    let ui = TestHarness::new(300.0, 300.0, || {
        let open = signal(false);
        let disabled = signal(false);
        let shown = signal(true);
        handles = Some((open, disabled, shown));
        let first = ElementRef::new();
        let overlay = Overlay::new(open, move || {
            column((item("First", first), item("Second", ElementRef::new())))
        })
        .initial_focus(first)
        .outside_press(outside)
        .on_tab(tab)
        .on_dismiss(move |reason| seen.borrow_mut().push(reason));
        column((
            // A small element owns the overlay, so there is room outside it.
            column(dynamic(move || {
                if shown.get() {
                    column(toggle("Menu", open))
                } else {
                    column(empty().size(Length::Px(40.0), Length::Px(20.0)))
                }
            }))
            .align_self(Align::Start)
            .overlay(overlay),
            container(text("Below"))
                .padding(8.0)
                .margin(vitral_core::Edges::all(40.0))
                .on_click(move |_| *clicked.borrow_mut() += 1),
            container(text("After"))
                .focusable()
                .semantics(Semantics::new(Role::Button)),
        ))
        .disabled(move || disabled.get())
    });
    let (open, disabled, shown) = handles.expect("the view ran");
    Menu {
        ui,
        open,
        reasons,
        below,
        disabled,
        shown,
    }
}

fn focused_name(ui: &mut TestHarness) -> Option<String> {
    ui.semantics().focused().map(|node| node.name.clone())
}

#[test]
fn it_shows_above_everything_and_takes_input_there() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let (inside, behind) = (log.clone(), log.clone());
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 200.0, || {
        let open = signal(false);
        handle = Some(open);
        let anchor = ElementRef::new();
        // The owner clips, and its sibling is drawn after it.
        column((
            column(text("anchor").element_ref(anchor))
                .height(30.0)
                .clip()
                .overlay(
                    Overlay::new(open, move || {
                        let inside = inside.clone();
                        container(text("floating"))
                            .size(Length::Px(120.0), Length::Px(80.0))
                            .on_click(move |_| inside.borrow_mut().push("floating"))
                    })
                    .anchor_to(anchor),
                ),
            container(text("covered"))
                .height(100.0)
                .on_click(move |_| behind.borrow_mut().push("covered")),
        ))
    });
    let open = handle.expect("the view ran");
    let before = ui.tree().element_count();
    assert!(!ui.has_text("floating"));
    open.set(true);
    let shown = ui.find_text("floating").expect("shown");
    let anchor = ui.find_text("anchor").expect("shown");
    assert!(shown.origin.y >= anchor.bottom() + 4.0 - 0.5);
    assert_eq!(ui.texts().last().expect("texts").text, "floating");
    // Painted last, and clipped by nothing.
    let last = ui.scene().items().last().cloned().expect("items");
    assert_eq!(last.clip, None);
    ui.click(Point::new(shown.origin.x + 2.0, shown.origin.y + 2.0));
    assert_eq!(*log.borrow(), ["floating"]);
    open.set(false);
    assert!(!ui.has_text("floating"));
    assert_eq!(ui.tree().element_count(), before);
}

#[test]
fn opening_moves_focus_in_and_every_way_of_closing_gives_it_back() {
    for tab in [OverlayTab::Dismiss, OverlayTab::Trap] {
        let mut menu = menu(OutsidePress::Consume, tab);
        menu.ui.focus_role(Role::Button, "Menu");
        menu.open.set(true);
        assert_eq!(focused_name(&mut menu.ui).as_deref(), Some("First"));
        // Closed by the application.
        menu.open.set(false);
        assert_eq!(focused_name(&mut menu.ui).as_deref(), Some("Menu"));
        assert!(menu.reasons.borrow().is_empty());

        menu.open.set(true);
        menu.ui.press("Escape");
        assert!(!menu.open.get_untracked());
        assert_eq!(focused_name(&mut menu.ui).as_deref(), Some("Menu"));
        assert_eq!(menu.reasons.borrow().last(), Some(&DismissReason::Escape));

        menu.open.set(true);
        menu.ui.tree().window_focus_lost();
        assert!(!menu.open.get_untracked());
        assert_eq!(
            menu.reasons.borrow().last(),
            Some(&DismissReason::WindowFocusLost)
        );
    }
}

#[test]
fn tab_closes_it_and_moves_on_or_stays_inside() {
    let mut closing = menu(OutsidePress::Consume, OverlayTab::Dismiss);
    closing.ui.focus_role(Role::Button, "Menu");
    closing.open.set(true);
    closing.ui.tab();
    assert!(!closing.open.get_untracked());
    assert_eq!(*closing.reasons.borrow(), [DismissReason::Tab]);
    assert_eq!(focused_name(&mut closing.ui).as_deref(), Some("After"));

    let mut trapping = menu(OutsidePress::Consume, OverlayTab::Trap);
    trapping.ui.focus_role(Role::Button, "Menu");
    trapping.open.set(true);
    trapping.ui.tab();
    assert_eq!(focused_name(&mut trapping.ui).as_deref(), Some("Second"));
    trapping.ui.tab();
    assert_eq!(focused_name(&mut trapping.ui).as_deref(), Some("First"));
    assert!(trapping.open.get_untracked());
}

#[test]
fn a_press_outside_closes_it_and_by_default_does_nothing_else() {
    let mut consuming = menu(OutsidePress::Consume, OverlayTab::Dismiss);
    consuming.ui.click_role(Role::Button, "Menu");
    assert!(consuming.open.get_untracked());
    consuming.ui.click_text("Below");
    assert!(!consuming.open.get_untracked());
    assert_eq!(*consuming.below.borrow(), 0);
    assert_eq!(*consuming.reasons.borrow(), [DismissReason::OutsidePress]);
    // The next press works again.
    consuming.ui.click_text("Below");
    assert_eq!(*consuming.below.borrow(), 1);
    // A press on the owner, which anchors it, is not outside: the toggle just closes it.
    consuming.ui.click_role(Role::Button, "Menu");
    consuming.reasons.borrow_mut().clear();
    consuming.ui.click_role(Role::Button, "Menu");
    assert!(!consuming.open.get_untracked());

    let mut passing = menu(OutsidePress::PassThrough, OverlayTab::Dismiss);
    passing.open.set(true);
    passing.ui.click_text("Below");
    assert!(!passing.open.get_untracked());
    assert_eq!(*passing.below.borrow(), 1);
}

#[test]
fn disabling_hiding_or_removing_the_owner_closes_it() {
    let mut disabled = menu(OutsidePress::Consume, OverlayTab::Dismiss);
    disabled.open.set(true);
    disabled.disabled.set(true);
    disabled.ui.texts();
    assert!(!disabled.open.get_untracked());
    assert_eq!(*disabled.reasons.borrow(), [DismissReason::AnchorGone]);

    // Removing what is under the owner leaves it, since the column owns it.
    let mut kept = menu(OutsidePress::Consume, OverlayTab::Dismiss);
    kept.open.set(true);
    kept.shown.set(false);
    assert!(kept.ui.has_text("First"));

    let mut removed = None;
    let mut ui = TestHarness::new(200.0, 200.0, || {
        let open = signal(true);
        let shown = signal(true);
        removed = Some(shown);
        column(dynamic(move || {
            if shown.get() {
                column(text("owner").overlay(Overlay::new(open, || text("floating"))))
            } else {
                column(text("gone"))
            }
        }))
    });
    assert!(ui.has_text("floating"), "open from the start");
    removed.expect("the view ran").set(false);
    assert!(!ui.has_text("floating"));
    assert!(ui.take_errors().is_empty());
}

#[test]
fn scrolling_the_anchor_out_of_sight_closes_it_and_wheels_stay_inside() {
    let mut handles = None;
    let mut ui = TestHarness::new(300.0, 300.0, || {
        let open = signal(false);
        let page = ScrollHandle::new();
        let list = ScrollHandle::new();
        handles = Some((open, page, list));
        column((
            text("owner").overlay(Overlay::new(open, move || {
                column(
                    (0..40)
                        .map(|row| text(format!("row {row}")))
                        .collect::<Vec<_>>(),
                )
                .scroll_with(list, ScrollAxes::Vertical)
                .max_height(Length::Px(100.0))
                .width(Length::Px(120.0))
            })),
            empty().height(Length::Px(900.0)),
        ))
        .scroll_with(page, ScrollAxes::Vertical)
        .height(Length::Px(300.0))
    });
    let (open, page, list) = handles.expect("the view ran");
    open.set(true);
    let row = ui.find_text("row 2").expect("shown");
    ui.scroll(row.origin, ScrollDelta::Pixels { x: 0.0, y: 60.0 });
    assert_eq!(list.offset().y, 60.0);
    assert_eq!(page.offset().y, 0.0);
    // At the end of the list, the wheel does not go on to the page behind.
    list.scroll_to(Point::new(0.0, 10_000.0));
    ui.texts();
    let row = ui.find_text("row 38").expect("shown");
    assert!(!ui.scroll(row.origin, ScrollDelta::Pixels { x: 0.0, y: 60.0 }));
    assert_eq!(page.offset().y, 0.0);
    page.scroll_to(Point::new(0.0, 200.0));
    ui.texts();
    assert!(!open.get_untracked());
}

#[test]
fn near_the_bottom_it_opens_upward_and_never_leaves_the_window() {
    let mut handle = None;
    let mut ui = TestHarness::new(200.0, 200.0, || {
        let open = signal(false);
        handle = Some(open);
        column((
            empty().height(Length::Px(170.0)),
            text("anchor").overlay(Overlay::new(open, || {
                column(
                    (0..30)
                        .map(|row| text(format!("row {row}")))
                        .collect::<Vec<_>>(),
                )
                .scroll(ScrollAxes::Vertical)
                .width(Length::Px(400.0))
            })),
        ))
    });
    handle.expect("the view ran").set(true);
    let anchor = ui.find_text("anchor").expect("shown");
    let tree = ui.semantics();
    let list = tree
        .nodes
        .iter()
        .find(|node| node.role == Role::ScrollView)
        .expect("the list");
    assert!(list.bounds.bottom() <= anchor.origin.y);
    assert!(list.bounds.origin.y >= 4.0);
    assert!(list.bounds.origin.x >= 4.0 && list.bounds.right() <= 196.0);
}

#[test]
fn overlays_nest_and_close_one_at_a_time_or_with_their_parent() {
    let mut handles = None;
    let mut ui = TestHarness::new(300.0, 300.0, || {
        let outer = signal(false);
        let inner = signal(false);
        handles = Some((outer, inner));
        column(toggle("Outer", outer).overlay(Overlay::new(outer, move || {
            column((
                toggle("Inner", inner).overlay(Overlay::new(inner, || {
                    container(text("deepest")).background(Color::WHITE)
                })),
                text("middle"),
            ))
        })))
    });
    let (outer, inner) = handles.expect("the view ran");
    outer.set(true);
    ui.texts();
    inner.set(true);
    assert!(ui.has_text("deepest"));
    ui.press("Escape");
    assert!(!inner.get_untracked() && outer.get_untracked());
    inner.set(true);
    ui.texts();
    outer.set(false);
    assert!(!ui.has_text("deepest") && !ui.has_text("middle"));
    // Opening the parent again opens the child its signal still asks for, anew.
    outer.set(true);
    assert!(ui.has_text("middle"));
    assert!(ui.take_errors().is_empty());
}

#[test]
fn assistive_technology_finds_it_under_its_owner() {
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 300.0, || {
        let open = signal(false);
        handle = Some(open);
        column(
            column(text("owner"))
                .semantics(Semantics::new(Role::Group))
                .accessible_label("Owner")
                .overlay(Overlay::new(open, || {
                    column(text("floating")).accessible_label("Popup")
                })),
        )
    });
    handle.expect("the view ran").set(true);
    let owner = ui.get_by_role(Role::Group, "Owner");
    let popup = ui.get_by_role(Role::Group, "Popup");
    assert!(owner.children.contains(&popup.id));
}

#[test]
fn content_that_takes_focus_as_it_is_built_keeps_it_and_gives_it_back() {
    let open = signal(false);
    let mut ui = TestHarness::new(400.0, 300.0, move || {
        let overlay = Overlay::new(open, move || {
            let chosen = vitral_view::FocusHandle::new();
            let content = column((
                container(text("Earlier"))
                    .focusable()
                    .semantics(Semantics::new(Role::Button)),
                container(text("Chosen"))
                    .focus(chosen)
                    .semantics(Semantics::new(Role::Button)),
            ));
            // Asked for while building, before the overlay is shown.
            chosen.focus();
            content
        })
        .focus_first();
        container(toggle("Open", open)).overlay(overlay)
    });
    ui.focus_role(Role::Button, "Open");
    open.set(true);
    assert_eq!(focused_name(&mut ui).as_deref(), Some("Chosen"));
    ui.press("Escape");
    assert!(!open.get());
    assert_eq!(focused_name(&mut ui).as_deref(), Some("Open"));
}

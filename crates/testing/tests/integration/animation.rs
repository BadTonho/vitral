//! Transitions, animated values, timers and overlays that animate in and out, with time
//! moved by hand.

use std::{cell::Cell, rc::Rc, time::Duration};
use vitral_core::{Color, Point, Rect};
use vitral_reactive::{Signal, signal};
use vitral_render::{Primitive, SceneItem};
use vitral_testing::TestHarness;
use vitral_theme::SystemPreferences;
use vitral_view::{
    Easing, ElementRef, Overlay, OverlayMotion, Transition, animated, column, container, text,
    use_timers,
};

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn linear(milliseconds: u64) -> Transition {
    Transition::eased(ms(milliseconds), Easing::LINEAR)
}

/// Moves the clock on and draws.
fn pass(ui: &mut TestHarness, milliseconds: u64) -> Vec<SceneItem> {
    ui.advance_time(ms(milliseconds));
    ui.scene().items().to_vec()
}

/// The first box 40 by 20, with its color and how solid it is drawn.
fn marked(items: &[SceneItem]) -> Option<(Rect, Color, f32)> {
    items.iter().find_map(|item| match item.primitive {
        Primitive::Box { rect, paint } if rect.size.width == 40.0 && rect.size.height == 20.0 => {
            Some((rect, paint.background, item.opacity))
        }
        _ => None,
    })
}

fn gray(value: f32) -> Color {
    Color::rgba(value, value, value, 1.0)
}

fn reduced() -> SystemPreferences {
    SystemPreferences {
        reduce_motion: true,
        ..SystemPreferences::default()
    }
}

/// A box whose color, opacity and offset follow a signal, with a transition.
fn fading() -> (TestHarness, Signal<bool>) {
    let mut handle = None;
    let ui = TestHarness::new(200.0, 100.0, || {
        let on = signal(false);
        handle = Some(on);
        column(
            container(())
                .size(40.0, 20.0)
                .transition(linear(100))
                .background(move || gray(if on.get() { 1.0 } else { 0.0 }))
                .opacity(move || if on.get() { 0.5 } else { 1.0 })
                .offset(move || Point::new(if on.get() { 10.0 } else { 0.0 }, 0.0)),
        )
        .align_items(vitral_layout::Align::Start)
    });
    (ui, handle.expect("the view ran"))
}

#[test]
fn properties_move_to_new_values_and_start_without_moving() {
    let (mut ui, on) = fading();
    let (rect, color, opacity) = marked(&pass(&mut ui, 0)).expect("the box");
    assert_eq!((rect.origin.x, color, opacity), (0.0, gray(0.0), 1.0));
    assert!(!ui.tree().is_animating());
    assert_eq!(ui.tree().next_deadline(), None);

    on.set(true);
    assert!(ui.tree().needs_frame());
    let (rect, color, opacity) = marked(&pass(&mut ui, 50)).expect("the box");
    assert!((color.r - 0.5).abs() < 0.01, "{color:?}");
    assert!((opacity - 0.75).abs() < 0.01, "{opacity}");
    assert!((rect.origin.x - 5.0).abs() < 0.1, "{rect:?}");
    assert!(ui.tree().next_deadline().is_some_and(|next| next < ms(20)));

    let (rect, color, opacity) = marked(&pass(&mut ui, 60)).expect("the box");
    assert_eq!((rect.origin.x, color, opacity), (10.0, gray(1.0), 0.5));
    assert!(!ui.tree().is_animating());
    assert_eq!(ui.tree().next_deadline(), None);
    assert!(!ui.tree().needs_frame());
}

#[test]
fn a_change_mid_way_turns_back_from_where_it_is() {
    let (mut ui, on) = fading();
    on.set(true);
    pass(&mut ui, 60);
    on.set(false);
    let (_, color, _) = marked(&pass(&mut ui, 0)).expect("the box");
    assert!((color.r - 0.6).abs() < 0.01, "{color:?}");
    let (_, color, _) = marked(&pass(&mut ui, 50)).expect("the box");
    assert!((color.r - 0.3).abs() < 0.01, "{color:?}");
}

#[test]
fn reduced_motion_changes_properties_at_once() {
    let (mut ui, on) = fading();
    on.set(true);
    pass(&mut ui, 20);
    // Turning motion off finishes what was moving.
    ui.set_preferences(reduced());
    let (_, color, opacity) = marked(&pass(&mut ui, 0)).expect("the box");
    assert_eq!((color, opacity), (gray(1.0), 0.5));
    on.set(false);
    let (_, color, opacity) = marked(&pass(&mut ui, 0)).expect("the box");
    assert_eq!((color, opacity), (gray(0.0), 1.0));
    assert!(!ui.tree().is_animating());
}

#[test]
fn animated_values_follow_their_source() {
    let mut handle = None;
    let mut ui = TestHarness::new(200.0, 100.0, || {
        let total = signal(0.0_f64);
        handle = Some(total);
        let shown = animated(move || total.get(), || linear(100));
        text(move || format!("{:.0}", shown.get()))
    });
    let total = handle.expect("the view ran");
    assert!(ui.has_text("0"));
    total.set(100.0);
    ui.advance_time(ms(0));
    assert!(ui.has_text("0"));
    ui.advance_time(ms(25));
    assert!(ui.has_text("25"));
    ui.advance_time(ms(200));
    assert!(ui.has_text("100"));
    assert!(!ui.tree().is_animating());
}

#[test]
fn animated_values_stop_with_what_made_them() {
    let mut handles = None;
    let mut ui = TestHarness::new(200.0, 100.0, || {
        let shown = signal(true);
        let total = signal(0.0_f32);
        handles = Some((shown, total));
        vitral_view::dynamic(move || {
            if shown.get() {
                let value = animated(move || total.get(), || linear(100));
                text(move || format!("{:.0}", value.get()))
            } else {
                vitral_view::empty()
            }
        })
    });
    let (shown, total) = handles.expect("the view ran");
    total.set(10.0);
    assert!(ui.tree().is_animating());
    shown.set(false);
    ui.texts();
    assert!(!ui.tree().is_animating());
}

#[test]
fn timers_run_once_when_due_unless_cancelled() {
    let runs = Rc::new(Cell::new(0));
    let cancelled = Rc::new(Cell::new(0));
    let mut ui = {
        let (runs, cancelled) = (runs.clone(), cancelled.clone());
        TestHarness::new(200.0, 100.0, move || {
            let timers = use_timers();
            timers.after(ms(100), move || runs.set(runs.get() + 1));
            timers
                .after(ms(50), move || cancelled.set(cancelled.get() + 1))
                .cancel();
            text("waiting")
        })
    };
    assert_eq!(ui.tree().next_deadline(), Some(ms(100)));
    ui.advance_time(ms(99));
    ui.texts();
    assert_eq!(runs.get(), 0);
    ui.advance_time(ms(1));
    assert!(ui.tree().needs_frame());
    ui.texts();
    ui.advance_time(ms(500));
    ui.texts();
    assert_eq!((runs.get(), cancelled.get()), (1, 0));
    assert_eq!(ui.tree().next_deadline(), None);
}

/// A button with a popup that fades and slides.
fn popup() -> (TestHarness, Signal<bool>, ElementRef) {
    let mut handles = None;
    let ui = TestHarness::new(200.0, 200.0, || {
        let open = signal(false);
        let inside = ElementRef::new();
        handles = Some((open, inside));
        column(
            container("Open")
                .on_click(move |_| open.set(true))
                .focusable()
                .overlay(
                    Overlay::new(open, move || {
                        container("Inside")
                            .size(40.0, 20.0)
                            .background(Color::WHITE)
                            .element_ref(inside)
                            .focusable()
                            .on_click(|_| panic!("a leaving overlay takes no clicks"))
                    })
                    .initial_focus(inside)
                    .motion(|| OverlayMotion {
                        enter: linear(100),
                        exit: linear(100),
                        slide: 8.0,
                    }),
                ),
        )
        .align_items(vitral_layout::Align::Start)
    });
    let (open, inside) = handles.expect("the view ran");
    (ui, open, inside)
}

#[test]
fn overlays_fade_and_slide_in() {
    let (mut ui, open, _) = popup();
    open.set(true);
    ui.advance_time(ms(0));
    ui.texts();
    // Fully faded out items are not drawn at all.
    assert_eq!(marked(&pass(&mut ui, 0)), None);
    let (middle, _, opacity) = marked(&pass(&mut ui, 50)).expect("the popup");
    assert!((opacity - 0.5).abs() < 0.01, "{opacity}");
    let (end, _, opacity) = marked(&pass(&mut ui, 60)).expect("the popup");
    assert_eq!(opacity, 1.0);
    // It opens below, so it came down into place.
    assert!((end.origin.y - middle.origin.y - 4.0).abs() < 0.1);
}

#[test]
fn leaving_overlays_are_only_drawn_and_give_focus_back_at_once() {
    let (mut ui, open, inside) = popup();
    ui.tab();
    let button = ui.focused();
    ui.press("Enter");
    open.set(true);
    pass(&mut ui, 200);
    let content = inside.get_untracked().expect("built");
    assert_eq!(ui.focused(), Some(content));
    let elements = ui.tree().element_count();
    let (place, ..) = marked(&pass(&mut ui, 0)).expect("the popup");

    ui.press("Escape");
    assert!(!open.get_untracked());
    assert_eq!(ui.focused(), button);
    assert!(!ui.has_text("Inside"));
    let (_, _, opacity) = marked(&pass(&mut ui, 50)).expect("still drawn");
    assert!(opacity < 1.0);
    assert_eq!(ui.tree().element_count(), elements);
    // No clicks, no focus, nothing for screen readers.
    ui.click(Point::new(place.origin.x + 5.0, place.origin.y + 5.0));
    ui.tree().set_focus(Some(content));
    assert_ne!(ui.focused(), Some(content));
    assert!(!ui.perform(content, vitral_view::SemanticAction::Click));
    assert!(ui.semantics().nodes.iter().all(|node| node.id != content));

    assert_eq!(marked(&pass(&mut ui, 60)), None);
    assert!(ui.tree().element_count() < elements);
    assert!(!ui.tree().is_animating());
}

#[test]
fn reopening_replaces_the_one_leaving() {
    let (mut ui, open, _) = popup();
    open.set(true);
    pass(&mut ui, 200);
    let elements = ui.tree().element_count();
    open.set(false);
    pass(&mut ui, 30);
    open.set(true);
    pass(&mut ui, 200);
    assert_eq!(ui.tree().element_count(), elements);
}

#[test]
fn with_reduced_motion_overlays_open_and_close_at_once() {
    let (mut ui, open, _) = popup();
    ui.set_preferences(reduced());
    open.set(true);
    let (_, _, opacity) = marked(&pass(&mut ui, 0)).expect("the popup");
    assert_eq!(opacity, 1.0);
    let elements = ui.tree().element_count();
    open.set(false);
    ui.texts();
    assert!(ui.tree().element_count() < elements);
    assert!(!ui.tree().is_animating());
}

#[test]
fn removing_the_owner_removes_what_is_leaving() {
    let mut handles = None;
    let mut ui = TestHarness::new(200.0, 200.0, || {
        let present = signal(true);
        let open = signal(false);
        handles = Some((present, open));
        vitral_view::dynamic(move || {
            if present.get() {
                container("Owner").overlay(Overlay::new(open, || text("Floating")).motion(|| {
                    OverlayMotion {
                        enter: linear(100),
                        exit: linear(100),
                        slide: 0.0,
                    }
                }))
            } else {
                vitral_view::empty()
            }
        })
    });
    let (present, open) = handles.expect("the view ran");
    // The owner and its text give way to an empty element.
    let empty = ui.tree().element_count() - 1;
    open.set(true);
    pass(&mut ui, 200);
    open.set(false);
    pass(&mut ui, 10);
    present.set(false);
    pass(&mut ui, 0);
    assert_eq!(ui.tree().element_count(), empty);
    assert!(!ui.tree().is_animating());
}

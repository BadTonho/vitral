//! Sliders and progress bars.

use std::{cell::RefCell, rc::Rc};
use vitral_core::{Color, Point, Rect};
use vitral_layout::Align;
use vitral_reactive::{Signal, signal};
use vitral_render::Primitive;
use vitral_testing::TestHarness;
use vitral_view::{MouseButton, Orientation, Role, SemanticAction, column, row, text};
use vitral_widgets::{Look, progress_bar, provide_look, slider};

type Log = Rc<RefCell<Vec<(&'static str, f64)>>>;

fn volume(log: &Log, orientation: Orientation) -> (TestHarness, Signal<f64>) {
    let (changes, commits) = (log.clone(), log.clone());
    let mut handle = None;
    let ui = TestHarness::new(400.0, 400.0, || {
        let value = signal(40.0);
        handle = Some(value);
        let control = slider(value)
            .range(0.0..=100.0)
            .step(5.0)
            .page_step(25.0)
            .orientation(orientation)
            .accessible_label("Volume")
            .value_text(|value| format!("{value} %"))
            .on_change(move |value| changes.borrow_mut().push(("change", value)))
            .on_commit(move |value| commits.borrow_mut().push(("commit", value)));
        let control = if orientation == Orientation::Horizontal {
            control.width(vitral_layout::Length::Px(300.0))
        } else {
            control.height(vitral_layout::Length::Px(300.0))
        };
        column(control).padding(20.0).align_items(Align::Start)
    });
    (ui, handle.expect("the view ran"))
}

fn bounds(ui: &mut TestHarness) -> Rect {
    ui.get_by_role(Role::Slider, "Volume").bounds
}

#[test]
fn dragging_follows_the_pointer_in_steps_even_outside_the_slider() {
    let log = Log::default();
    let (mut ui, value) = volume(&log, Orientation::Horizontal);
    let area = bounds(&mut ui);
    let y = area.origin.y + area.size.height / 2.0;
    ui.pointer_down(
        Point::new(area.origin.x + area.size.width / 2.0, y),
        MouseButton::Left,
    );
    assert_eq!(value.get_untracked(), 50.0);
    ui.move_pointer(Point::new(area.right() + 200.0, y + 150.0));
    assert_eq!(value.get_untracked(), 100.0);
    ui.move_pointer(Point::new(-50.0, y));
    assert_eq!(value.get_untracked(), 0.0);
    ui.pointer_up(Point::new(-50.0, y), MouseButton::Left);
    assert_eq!(
        *log.borrow(),
        [
            ("change", 50.0),
            ("change", 100.0),
            ("change", 0.0),
            ("commit", 0.0)
        ]
    );
}

#[test]
fn taking_the_thumb_does_not_jump() {
    let log = Log::default();
    let (mut ui, value) = volume(&log, Orientation::Horizontal);
    value.set(50.0);
    let area = bounds(&mut ui);
    let center = Point::new(
        area.origin.x + area.size.width / 2.0,
        area.origin.y + area.size.height / 2.0,
    );
    // A little off the middle of the thumb.
    let grab = Point::new(center.x + 6.0, center.y);
    ui.pointer_down(grab, MouseButton::Left);
    ui.pointer_up(grab, MouseButton::Left);
    assert_eq!(value.get_untracked(), 50.0);
    assert!(log.borrow().is_empty(), "nothing changed");
}

#[test]
fn a_vertical_slider_grows_upward() {
    let log = Log::default();
    let (mut ui, value) = volume(&log, Orientation::Vertical);
    let area = bounds(&mut ui);
    let x = area.origin.x + area.size.width / 2.0;
    ui.click(Point::new(x, area.origin.y + 1.0));
    assert_eq!(value.get_untracked(), 100.0);
    ui.click(Point::new(x, area.bottom() - 1.0));
    assert_eq!(value.get_untracked(), 0.0);
}

#[test]
fn keys_and_assistive_technology_step_the_value() {
    let log = Log::default();
    let (mut ui, value) = volume(&log, Orientation::Horizontal);
    ui.focus_role(Role::Slider, "Volume");
    for (key, expected) in [
        ("Right", 45.0),
        ("Up", 50.0),
        ("Left", 45.0),
        ("Down", 40.0),
        ("PageUp", 65.0),
        ("PageDown", 40.0),
        ("End", 100.0),
        ("Right", 100.0),
        ("Home", 0.0),
        ("Left", 0.0),
    ] {
        ui.press(key);
        assert_eq!(value.get_untracked(), expected, "{key}");
    }
    let node = ui.get_by_role(Role::Slider, "Volume");
    assert!(ui.perform(node.id, SemanticAction::Increment));
    assert_eq!(value.get_untracked(), 5.0);
    assert!(ui.perform(node.id, SemanticAction::SetNumericValue(72.0)));
    assert_eq!(value.get_untracked(), 70.0);
    assert!(ui.perform(node.id, SemanticAction::SetValue(" 30 ".into())));
    assert_eq!(value.get_untracked(), 30.0);
    assert!(!ui.perform(node.id, SemanticAction::SetValue("loud".into())));
    assert!(!ui.perform(node.id, SemanticAction::SetNumericValue(f64::NAN)));
    let node = ui.get_by_role(Role::Slider, "Volume");
    let numeric = node.data.numeric.expect("a numeric value");
    assert_eq!(
        (numeric.value, numeric.min, numeric.max, numeric.step),
        (Some(30.0), Some(0.0), Some(100.0), Some(5.0))
    );
    assert_eq!(node.data.value.as_deref(), Some("30 %"));
    assert_eq!(node.data.orientation, Some(Orientation::Horizontal));
    ui.assert_accessible();
}

#[test]
fn values_outside_the_range_show_at_its_ends() {
    let log = Log::default();
    let (mut ui, value) = volume(&log, Orientation::Horizontal);
    value.set(1000.0);
    let numeric = ui
        .get_by_role(Role::Slider, "Volume")
        .data
        .numeric
        .expect("numeric");
    assert_eq!(numeric.value, Some(100.0));
    // The application's value is kept until the user changes it.
    assert_eq!(value.get_untracked(), 1000.0);
}

fn boxes_of(ui: &mut TestHarness, color: Color) -> Vec<Rect> {
    ui.scene()
        .items()
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::Box { rect, paint } if paint.background == color => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn a_progress_bar_shows_the_amount_done_or_an_even_pattern() {
    let mut handle = None;
    let mut ui = TestHarness::new(400.0, 100.0, || {
        let done = signal(Some(0.25));
        handle = Some(done);
        column((
            progress_bar(move || done.get().map(|done: f64| done * 100.0))
                .range(0.0..=100.0)
                .width(vitral_layout::Length::Px(200.0))
                .accessible_label("Upload"),
            row(text("below")),
        ))
        .align_items(Align::Start)
    });
    let done = handle.expect("the view ran");
    let accent = ui.tree().theme().colors.accent;
    let fill = boxes_of(&mut ui, accent);
    assert_eq!(fill.len(), 1);
    assert_eq!(fill[0].size.width, 50.0);
    let numeric = |ui: &mut TestHarness| {
        ui.get_by_role(Role::ProgressIndicator, "Upload")
            .data
            .numeric
            .expect("numeric")
    };
    assert_eq!(numeric(&mut ui).value, Some(25.0));

    done.set(None);
    let pieces = boxes_of(&mut ui, accent);
    assert!(pieces.len() > 4);
    // Pieces reach both ends, so none of them reads as the part done.
    let right = pieces.last().expect("pieces").right() - pieces[0].origin.x;
    assert!((right - 200.0).abs() < 1.0, "{right}");
    assert_eq!(numeric(&mut ui).value, None);

    done.set(Some(f64::NAN));
    assert_eq!(numeric(&mut ui).value, None);
    ui.tab();
    assert_eq!(ui.focused(), None);
    ui.assert_accessible();
}

#[test]
fn unstyled_sliders_still_work_over_their_whole_area() {
    let mut handle = None;
    let mut ui = TestHarness::new(400.0, 100.0, || {
        provide_look(Look::unstyled());
        let value = signal(0.0);
        handle = Some(value);
        column(
            slider(value)
                .accessible_label("Plain")
                .width(vitral_layout::Length::Px(200.0))
                .height(vitral_layout::Length::Px(20.0)),
        )
        .align_items(Align::Start)
    });
    let value = handle.expect("the view ran");
    assert!(ui.scene().is_empty());
    ui.click(Point::new(150.0, 10.0));
    assert_eq!(value.get_untracked(), 0.75);
}

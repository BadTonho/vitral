//! What the components are built on: which buttons click, how presses show, inherited
//! disabled state, reactive layout and text style, inherited text color and outlines.

use std::{cell::Cell, rc::Rc};
use vitral_core::{Color, Outline, Point};
use vitral_layout::{Align, Length};
use vitral_reactive::signal;
use vitral_render::Primitive;
use vitral_testing::TestHarness;
use vitral_view::{
    CursorIcon, FocusHandle, Interaction, MouseButton, column, container, dynamic, empty, text,
};

#[test]
fn only_the_left_button_presses_and_clicks() {
    let clicks = Rc::new(Cell::new(0));
    let downs = Rc::new(Cell::new(0));
    let (clicked, downed) = (clicks.clone(), downs.clone());
    let mut state = None;
    let mut ui = TestHarness::new(200.0, 100.0, || {
        let interaction = Interaction::new();
        state = Some(interaction);
        empty()
            .size(50.0, 50.0)
            .interaction(interaction)
            .on_click(move |_| clicked.set(clicked.get() + 1))
            .on_pointer_down(move |_| downed.set(downed.get() + 1))
    });
    let interaction = state.expect("the view ran");
    let point = Point::new(10.0, 10.0);
    for button in [MouseButton::Right, MouseButton::Middle] {
        ui.pointer_down(point, button);
        assert!(!interaction.is_pressed());
        ui.pointer_up(point, button);
    }
    assert_eq!(clicks.get(), 0);
    // Other handlers still see every button.
    assert_eq!(downs.get(), 2);
    ui.click(point);
    assert_eq!(clicks.get(), 1);
}

#[test]
fn a_press_shows_only_while_the_pointer_is_over_the_element() {
    let clicks = Rc::new(Cell::new(0));
    let clicked = clicks.clone();
    let mut state = None;
    let mut ui = TestHarness::new(200.0, 100.0, || {
        let interaction = Interaction::new();
        state = Some(interaction);
        empty()
            .size(50.0, 50.0)
            .align_self(Align::Start)
            .interaction(interaction)
            .on_click(move |_| clicked.set(clicked.get() + 1))
    });
    let interaction = state.expect("the view ran");
    let inside = Point::new(10.0, 10.0);
    let outside = Point::new(150.0, 80.0);
    ui.pointer_down(inside, MouseButton::Left);
    assert!(interaction.is_pressed());
    ui.move_pointer(outside);
    assert!(!interaction.is_pressed());
    ui.move_pointer(inside);
    assert!(interaction.is_pressed());
    // Leaving the window hides the press without giving it up.
    ui.tree().pointer_left(outside);
    assert!(!interaction.is_pressed());
    ui.pointer_up(inside, MouseButton::Left);
    assert!(!interaction.is_pressed());
    assert_eq!(clicks.get(), 1);
    // Released elsewhere, nothing is clicked.
    ui.pointer_down(inside, MouseButton::Left);
    ui.pointer_up(outside, MouseButton::Left);
    assert_eq!(clicks.get(), 1);
}

#[test]
fn disabled_state_reaches_everything_inside_including_what_is_built_later() {
    let mut handles = None;
    let mut ui = TestHarness::new(200.0, 200.0, || {
        let disabled = signal(false);
        let later = signal(false);
        let early = Interaction::new();
        let late = Interaction::new();
        let own = Interaction::new();
        handles = Some((disabled, later, early, late, own));
        column((
            container(text("early")).interaction(early),
            dynamic(move || {
                if later.get() {
                    container(text("late")).interaction(late)
                } else {
                    empty()
                }
            }),
            container(text("own")).interaction(own).disabled(true),
        ))
        .disabled(move || disabled.get())
    });
    let (disabled, later, early, late, own) = handles.expect("the view ran");
    assert!(!early.is_disabled());
    disabled.set(true);
    assert!(early.is_disabled());
    later.set(true);
    ui.texts();
    assert!(late.is_disabled());
    disabled.set(false);
    assert!(!early.is_disabled());
    assert!(!late.is_disabled());
    // Enabling the parent leaves an element disabled by itself disabled.
    assert!(own.is_disabled());
}

#[test]
fn disabled_elements_do_not_set_the_pointer_shape() {
    let mut ui = TestHarness::new(200.0, 200.0, || {
        column(
            empty()
                .size(50.0, 50.0)
                .cursor(CursorIcon::Pointer)
                .disabled(true),
        )
        .cursor(CursorIcon::Crosshair)
    });
    ui.move_pointer(Point::new(10.0, 10.0));
    assert_eq!(ui.tree().cursor_icon(), CursorIcon::Crosshair);
}

#[test]
fn layout_and_text_properties_follow_signals_without_rebuilding() {
    let mut handles = None;
    let mut ui = TestHarness::new(400.0, 200.0, || {
        let width = signal(100.0);
        let size = signal(14.0);
        let focus = FocusHandle::new();
        handles = Some((width, size, focus));
        column((
            empty()
                .width(move || Length::Px(width.get()))
                .height(20.0)
                .focus(focus),
            text("grows")
                .font_size(move || size.get())
                .align_self(Align::Start),
        ))
        .align_items(Align::Start)
    });
    let (width, size, focus) = handles.expect("the view ran");
    focus.focus();
    let id = ui.focused().expect("the box took focus");
    let count = ui.tree().element_count();
    assert_eq!(ui.tree().rect(id).map(|rect| rect.size.width), Some(100.0));
    let before = ui.find_text("grows").expect("shown");

    width.set(220.0);
    size.set(28.0);
    let after = ui.find_text("grows").expect("shown");
    assert_eq!(ui.tree().rect(id).map(|rect| rect.size.width), Some(220.0));
    assert!(after.size.width > before.size.width * 1.5);
    assert_eq!(ui.focused(), Some(id));
    assert_eq!(ui.tree().element_count(), count);
}

#[test]
fn a_value_set_later_replaces_a_reactive_one() {
    let mut handle = None;
    let mut ui = TestHarness::new(400.0, 200.0, || {
        let width = signal(100.0);
        handle = Some(width);
        column(
            text("fixed")
                .width(move || Length::Px(width.get()))
                .width(60.0),
        )
        .align_items(Align::Start)
    });
    handle.expect("the view ran").set(300.0);
    let rect = ui.find_text("fixed").expect("shown");
    assert_eq!(rect.size.width, 60.0);
}

fn text_colors(ui: &mut TestHarness) -> Vec<Color> {
    ui.scene()
        .items()
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::Text { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

#[test]
fn a_containers_text_color_reaches_the_text_inside_it() {
    let red = Color::rgba(1.0, 0.0, 0.0, 1.0);
    let blue = Color::rgba(0.0, 0.0, 1.0, 1.0);
    let mut handle = None;
    let mut ui = TestHarness::new(200.0, 200.0, || {
        let color = signal(red);
        handle = Some(color);
        column((
            column(container(text("inherits"))).color(move || color.get()),
            column(text("own").color(blue)).color(red),
            text("theme"),
        ))
    });
    let theme = ui.tree().theme().colors.text;
    assert_eq!(text_colors(&mut ui), [red, blue, theme]);
    handle.expect("the view ran").set(blue);
    assert_eq!(text_colors(&mut ui), [blue, blue, theme]);
}

#[test]
fn an_outline_is_drawn_around_the_element_and_takes_no_clicks() {
    let clicks = Rc::new(Cell::new(0));
    let clicked = clicks.clone();
    let color = Color::rgba(0.0, 1.0, 0.0, 1.0);
    let mut ui = TestHarness::new(200.0, 200.0, || {
        column(
            empty()
                .size(40.0, 20.0)
                .margin(10.0)
                .outline(Outline::new(2.0, 3.0, color))
                .on_click(move |_| clicked.set(clicked.get() + 1)),
        )
        .align_items(Align::Start)
    });
    let ring = ui
        .scene()
        .items()
        .iter()
        .find_map(|item| match &item.primitive {
            Primitive::Box { rect, paint } if paint.border.color == color => Some(*rect),
            _ => None,
        })
        .expect("the outline is drawn");
    assert_eq!(ring.origin, Point::new(5.0, 5.0));
    assert_eq!(ring.size.width, 50.0);
    ui.click(Point::new(7.0, 7.0));
    assert_eq!(clicks.get(), 0);
}

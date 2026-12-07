//! Controls, the behavior components are made of: presses and pointer capture, the keys
//! bound to control actions, clicks beside the application's handlers, and focus groups.

use std::{cell::RefCell, rc::Rc};
use vitral_core::Point;
use vitral_layout::{Align, Length};
use vitral_reactive::signal;
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_view::{
    Control, ControlAction, ControlCx, ControlEvent, ElementRef, FocusHandle, GroupStep,
    Interaction, Keymap, MouseButton, Platform, Propagation, ScrollAxes, ScrollHandle, column,
    container, dynamic, empty, text, text_edit,
};

type Log = Rc<RefCell<Vec<String>>>;

/// A control that records what it receives. It captures presses and uses activation keys,
/// vertical keys when `claims` is set, and arrows when `group` is set.
#[derive(Clone, Default)]
struct Probe {
    name: &'static str,
    log: Log,
    claims: bool,
    group: bool,
}

impl Probe {
    fn new(name: &'static str, log: &Log) -> Self {
        Self {
            name,
            log: log.clone(),
            ..Self::default()
        }
    }

    fn record(&self, what: impl AsRef<str>) {
        self.log
            .borrow_mut()
            .push(format!("{} {}", self.name, what.as_ref()));
    }
}

impl Control for Probe {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        match event {
            ControlEvent::PointerDown(_) => {
                self.record("down");
                cx.capture_pointer();
            }
            ControlEvent::PointerDrag(event) => self.record(format!("drag {}", event.position.x)),
            ControlEvent::PointerUp { inside, .. } => self.record(format!("up {inside}")),
            ControlEvent::PointerCancel => self.record("cancel"),
            ControlEvent::Click => self.record("click"),
            ControlEvent::Command { action, key } => {
                if !cx.is_target() {
                    return Propagation::Continue;
                }
                if self.group {
                    let step = match action {
                        ControlAction::Down => Some(GroupStep::Next),
                        ControlAction::Up => Some(GroupStep::Previous),
                        ControlAction::Home => Some(GroupStep::First),
                        ControlAction::End => Some(GroupStep::Last),
                        _ => None,
                    };
                    if let Some(step) = step {
                        cx.focus_in_group(step);
                        return Propagation::Stop;
                    }
                }
                let used =
                    matches!(action, ControlAction::Press | ControlAction::Confirm) || self.claims;
                if !used {
                    return Propagation::Continue;
                }
                self.record(format!("{action:?} key={}", key.is_some()));
            }
            ControlEvent::KeyUp(_) => self.record("key up"),
            ControlEvent::Text(text) => self.record(format!("text {text}")),
            ControlEvent::Focus(focused) => self.record(format!("focus {focused}")),
            ControlEvent::GroupFocus => self.record("group focus"),
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }

    fn is_clickable(&self) -> bool {
        true
    }

    fn claims_vertical_keys(&self) -> bool {
        self.claims
    }
}

fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut log.borrow_mut())
}

#[test]
fn a_captured_pointer_follows_the_drag_anywhere() {
    let log = Log::default();
    let probe = Probe::new("a", &log);
    let mut ui = TestHarness::new(200.0, 200.0, || {
        column(empty().size(50.0, 20.0).control(probe)).align_items(Align::Start)
    });
    ui.pointer_down(Point::new(10.0, 10.0), MouseButton::Left);
    taken(&log);
    // Outside the element and even outside the window.
    ui.move_pointer(Point::new(500.0, 400.0));
    ui.tree().pointer_left(Point::new(500.0, 400.0));
    ui.pointer_up(Point::new(500.0, 400.0), MouseButton::Left);
    // The harness moves the pointer once more before releasing it.
    assert_eq!(taken(&log), ["a drag 500", "a drag 500", "a up false"]);
    // Released over the element, it is also clicked.
    ui.click(Point::new(10.0, 10.0));
    assert_eq!(taken(&log), ["a down", "a up true", "a click"]);
}

#[test]
fn a_capture_ends_without_release_when_cancelled_disabled_or_removed() {
    let log = Log::default();
    let (first, second) = (Probe::new("a", &log), Probe::new("a", &log));
    let mut handles = None;
    let mut ui = TestHarness::new(200.0, 200.0, || {
        let disabled = signal(false);
        let shown = signal(true);
        handles = Some((disabled, shown));
        let first = Rc::new(first);
        column(dynamic(move || {
            if shown.get() {
                let probe = (*first).clone();
                empty()
                    .size(50.0, 20.0)
                    .control(probe)
                    .disabled(move || disabled.get())
            } else {
                empty()
            }
        }))
    });
    drop(second);
    let (disabled, shown) = handles.expect("the view ran");
    let point = Point::new(10.0, 10.0);
    ui.pointer_down(point, MouseButton::Left);
    taken(&log);
    ui.tree().pointer_cancel();
    ui.pointer_up(point, MouseButton::Left);
    assert_eq!(taken(&log), ["a cancel"]);

    ui.pointer_down(point, MouseButton::Left);
    taken(&log);
    disabled.set(true);
    ui.move_pointer(Point::new(90.0, 90.0));
    assert_eq!(taken(&log), ["a cancel"]);

    disabled.set(false);
    ui.pointer_down(point, MouseButton::Left);
    taken(&log);
    shown.set(false);
    ui.pointer_up(point, MouseButton::Left);
    assert!(taken(&log).is_empty());
}

#[test]
fn clicks_reach_the_control_and_the_applications_handler() {
    let log = Log::default();
    let probe = Probe::new("control", &log);
    let seen = log.clone();
    let mut ui = TestHarness::new(200.0, 200.0, || {
        container(text("label"))
            .on_click(move |_| seen.borrow_mut().push("app click".into()))
            .control(probe)
    });
    ui.click_text("label");
    assert_eq!(
        taken(&log),
        [
            "control down",
            "control up true",
            "control click",
            "app click"
        ]
    );
}

#[test]
fn activation_keys_reach_only_the_focused_control() {
    let log = Log::default();
    let (outer, inner) = (Probe::new("outer", &log), Probe::new("inner", &log));
    let mut handle = None;
    let mut ui = TestHarness::new(200.0, 200.0, || {
        let child = FocusHandle::new();
        handle = Some(child);
        column(column(empty().size(10.0, 10.0).focus(child)).control(outer))
            .focusable()
            .control(inner)
    });
    handle.expect("the view ran").focus();
    taken(&log);
    assert!(
        !ui.press("Space"),
        "nothing around the focused element acts"
    );
    assert!(!ui.press("Enter"));
    assert!(taken(&log).is_empty());
}

#[test]
fn space_and_enter_send_press_and_confirm_with_their_key() {
    let log = Log::default();
    let probe = Probe::new("a", &log);
    let mut ui = TestHarness::new(200.0, 200.0, || {
        empty().size(10.0, 10.0).focusable().control(probe)
    });
    ui.tab();
    // The release of Tab already goes to the element it focused.
    assert_eq!(taken(&log), ["a focus true", "a key up"]);
    ui.press("Space");
    assert_eq!(taken(&log), ["a Press key=true", "a key up"]);
    ui.press("Enter");
    assert_eq!(taken(&log), ["a Confirm key=true", "a key up"]);
    // Typed text that no shortcut uses reaches the control.
    ui.type_text("k");
    assert_eq!(taken(&log), ["a text k", "a key up"]);
    ui.tree().set_focus(None);
    assert_eq!(taken(&log), ["a focus false"]);
    // From code, an action reaches the control without a key.
    ui.tab();
    taken(&log);
    assert!(ui.tree().dispatch(ControlAction::Press));
    assert_eq!(taken(&log), ["a Press key=false"]);
}

#[test]
fn applications_can_rebind_control_actions() {
    let log = Log::default();
    let probe = Probe::new("a", &log);
    let options = HarnessOptions {
        keymap: Keymap::new().bind("F2", ControlAction::Confirm),
        ..HarnessOptions::default()
    };
    let mut ui = TestHarness::with_options(200.0, 200.0, options, || {
        empty().size(10.0, 10.0).focusable().control(probe)
    });
    ui.tab();
    taken(&log);
    assert!(ui.press("F2"));
    assert_eq!(taken(&log)[0], "a Confirm key=true");
}

#[test]
fn space_still_types_in_editors_and_scrolls_elsewhere_on_every_platform() {
    for platform in [Platform::Windows, Platform::Linux, Platform::MacOs] {
        let options = HarnessOptions {
            platform,
            ..HarnessOptions::default()
        };
        let mut handles = None;
        let mut ui = TestHarness::with_options(200.0, 100.0, options, || {
            let value = signal(String::new());
            let scroll = ScrollHandle::new();
            let editor = FocusHandle::new();
            handles = Some((value, scroll, editor));
            column((text_edit(value).focus(editor), empty().height(500.0)))
                .scroll_with(scroll, ScrollAxes::Vertical)
                .height(100.0)
        });
        let (value, scroll, editor) = handles.expect("the view ran");
        editor.focus();
        ui.type_text("a b");
        assert_eq!(value.get_untracked(), "a b");
        ui.press("Left");
        ui.type_text("-");
        assert_eq!(value.get_untracked(), "a -b");
        editor.blur();
        ui.move_pointer(Point::new(100.0, 90.0));
        ui.press("Space");
        assert!(scroll.offset().y > 0.0, "{platform:?}");
        ui.press("End");
        assert_eq!(scroll.offset().y, scroll.metrics().range.height);
        ui.press("Home");
        assert_eq!(scroll.offset().y, 0.0);
        ui.press("Down");
        assert!(scroll.offset().y > 0.0);
    }
}

#[test]
fn a_control_may_claim_the_vertical_keys_of_a_single_line_editor() {
    let log = Log::default();
    let probe = Probe {
        claims: true,
        ..Probe::new("number", &log)
    };
    let mut handle = None;
    let mut ui = TestHarness::new(200.0, 100.0, || {
        let value = signal("12".to_owned());
        handle = Some(value);
        text_edit(value).control(probe)
    });
    ui.tab();
    taken(&log);
    ui.press("Up");
    ui.press("PageDown");
    let received = taken(&log);
    assert_eq!(received[0], "number Up key=true");
    assert!(received.contains(&"number PageDown key=true".to_owned()));
    // Moving sideways stays with the editor.
    ui.press("Left");
    assert!(taken(&log).iter().all(|entry| entry.ends_with("key up")));
}

fn option(name: &'static str, log: &Log, current: bool) -> vitral_view::Element {
    let probe = Probe {
        group: true,
        ..Probe::new(name, log)
    };
    container(text(name))
        .focusable()
        .group_current(current)
        .control(probe)
}

#[test]
fn a_focus_group_is_one_tab_stop_at_its_current_member() {
    let log = Log::default();
    let mut handles = None;
    let mut ui = TestHarness::new(200.0, 200.0, || {
        let before = ElementRef::new();
        let disabled = signal(false);
        handles = Some((before, disabled));
        column((
            container("before").focusable().element_ref(before),
            column((
                option("one", &log, false),
                option("two", &log, true).disabled(move || disabled.get()),
                option("off", &log, false).disabled(true),
                option("three", &log, false),
            ))
            .focus_group(),
            container("after").focusable(),
        ))
    });
    let (before, disabled) = handles.expect("the view ran");
    let focused_text = |ui: &mut TestHarness| {
        let focused = ui.focused().expect("something has focus");
        let rect = ui.tree().rect(focused).expect("laid out");
        ui.texts()
            .into_iter()
            .find(|info| rect.contains(info.rect.origin))
            .map(|info| info.text)
            .expect("it has a text")
    };
    ui.tab();
    assert_eq!(ui.focused(), before.get_untracked());
    ui.tab();
    assert_eq!(focused_text(&mut ui), "two");
    ui.tab();
    assert_eq!(focused_text(&mut ui), "after");
    ui.shift_tab();
    assert_eq!(focused_text(&mut ui), "two");

    // Arrows move through the members that can take focus, wrapping around.
    taken(&log);
    ui.press("Down");
    assert_eq!(focused_text(&mut ui), "three");
    assert!(taken(&log).contains(&"three group focus".to_owned()));
    ui.press("Down");
    assert_eq!(focused_text(&mut ui), "one");
    ui.press("Up");
    assert_eq!(focused_text(&mut ui), "three");
    ui.press("Home");
    assert_eq!(focused_text(&mut ui), "one");
    ui.press("End");
    assert_eq!(focused_text(&mut ui), "three");
    // The member with focus is the stop while focus is in the group.
    ui.tab();
    assert_eq!(focused_text(&mut ui), "after");
    // With the current one disabled, the first that can take focus is the stop.
    disabled.set(true);
    ui.shift_tab();
    assert_eq!(focused_text(&mut ui), "one");
}

#[test]
fn a_control_may_move_focus_while_handling_an_event() {
    struct Jump {
        to: ElementRef,
    }
    impl Control for Jump {
        fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
            if matches!(event, ControlEvent::Focus(true)) {
                cx.focus_element(self.to, true);
            }
            Propagation::Stop
        }
    }
    let mut state = None;
    let mut ui = TestHarness::new(200.0, 200.0, || {
        let target = ElementRef::new();
        let interaction = Interaction::new();
        state = Some((target, interaction));
        column((
            empty()
                .size(10.0, 10.0)
                .focusable()
                .interaction(interaction)
                .control(Jump { to: target }),
            empty()
                .width(Length::Px(10.0))
                .height(10.0)
                .focusable()
                .element_ref(target),
        ))
    });
    let (target, interaction) = state.expect("the view ran");
    ui.tab();
    assert_eq!(ui.focused(), target.get_untracked());
    assert!(!interaction.is_focused());
}

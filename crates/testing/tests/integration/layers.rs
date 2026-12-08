//! Popovers, menus, dialogs and toasts, used as a person would, with Vitral's look and
//! unstyled. Motion is reduced, so layers open and close at once; their animations are
//! tested with the animations.

use std::{cell::RefCell, rc::Rc, time::Duration};
use vitral_core::Point;
use vitral_reactive::{Signal, signal};
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_theme::SystemPreferences;
use vitral_view::{
    DismissReason, ElementRef, Live, MouseButton, Role, SemanticAction, Toggled, View, column, text,
};
use vitral_widgets::{
    Look, Menu, MenuItem, Toast, ToastKind, Toaster, button, context_menu, dialog, menu_button,
    menu_popup, popover, provide_look, text_field, toast_host, toaster,
};

type Log = Rc<RefCell<Vec<String>>>;

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn harness<V: View>(view: impl FnOnce() -> V) -> TestHarness {
    let options = HarnessOptions {
        preferences: SystemPreferences {
            reduce_motion: true,
            ..SystemPreferences::default()
        },
        ..HarnessOptions::default()
    };
    TestHarness::with_options(600.0, 500.0, options, view)
}

fn entries(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

fn push(log: &Log, entry: impl Into<String>) -> impl FnMut() + 'static {
    let (log, entry) = (log.clone(), entry.into());
    move || log.borrow_mut().push(entry.clone())
}

fn focused_name(ui: &mut TestHarness) -> String {
    ui.semantics()
        .focused()
        .map(|node| node.name.clone())
        .unwrap_or_default()
}

fn center(ui: &mut TestHarness, role: Role, name: &str) -> Point {
    let bounds = ui.get_by_role(role, name).bounds;
    Point::new(
        bounds.origin.x + bounds.size.width / 2.0,
        bounds.origin.y + bounds.size.height / 2.0,
    )
}

// ---- menus ------------------------------------------------------------------------------

struct MenuState {
    grid: Signal<bool>,
    zoom: Signal<u32>,
}

fn menus(log: &Log, unstyled: bool) -> (TestHarness, MenuState) {
    let log = log.clone();
    let mut state = None;
    let ui = harness(|| {
        if unstyled {
            provide_look(Look::unstyled());
        }
        let grid = signal(false);
        let zoom = signal(100_u32);
        state = Some(MenuState { grid, zoom });
        column((
            menu_button("View", move || {
                let log = log.clone();
                Menu::new()
                    .item(
                        MenuItem::new("Refresh")
                            .shortcut("F5")
                            .on_select(push(&log, "refresh")),
                    )
                    .item(
                        MenuItem::new("Locked")
                            .disabled(true)
                            .on_select(push(&log, "locked")),
                    )
                    .separator()
                    .item(MenuItem::checkbox("Grid", grid))
                    .item(MenuItem::submenu("Zoom", move || {
                        Menu::new()
                            .item(MenuItem::radio("Small", zoom, 50))
                            .item(MenuItem::radio("Normal", zoom, 100))
                            .item(
                                MenuItem::radio("Large", zoom, 200).on_select(push(&log, "large")),
                            )
                    }))
            }),
            button("After"),
        ))
    });
    (ui, state.expect("the view ran"))
}

fn menu_is_open(ui: &mut TestHarness) -> bool {
    !ui.all_by_role(Role::Menu).is_empty()
}

#[test]
fn a_menu_opens_from_the_keyboard_and_runs_the_chosen_command() {
    for unstyled in [false, true] {
        let log = Log::default();
        let (mut ui, _) = menus(&log, unstyled);
        ui.tab();
        ui.press("Enter");
        assert_eq!(focused_name(&mut ui), "Refresh", "unstyled: {unstyled}");
        assert_eq!(ui.get_by_role(Role::Menu, "View").children.len(), 5);
        assert_eq!(
            ui.get_by_role(Role::MenuItem, "Refresh")
                .data
                .shortcut
                .as_deref(),
            Some("F5")
        );
        ui.assert_accessible();
        ui.press("Enter");
        assert_eq!(entries(&log), ["refresh"]);
        assert!(!menu_is_open(&mut ui));
        assert_eq!(focused_name(&mut ui), "View");
        assert_eq!(
            ui.get_by_role(Role::Button, "View").data.expanded,
            Some(false)
        );
    }
}

#[test]
fn arrows_home_end_and_typing_move_skipping_disabled_items() {
    let log = Log::default();
    let (mut ui, _) = menus(&log, false);
    ui.tab();
    ui.press("Down");
    assert_eq!(focused_name(&mut ui), "Refresh");
    ui.press("Down");
    assert_eq!(focused_name(&mut ui), "Grid");
    ui.press("End");
    assert_eq!(focused_name(&mut ui), "Zoom");
    ui.press("Down");
    assert_eq!(focused_name(&mut ui), "Refresh");
    ui.press("Up");
    assert_eq!(focused_name(&mut ui), "Zoom");
    ui.press("Home");
    assert_eq!(focused_name(&mut ui), "Refresh");
    ui.type_text("g");
    assert_eq!(focused_name(&mut ui), "Grid");
    // Nothing disabled is found by typing either.
    ui.type_text("l");
    assert_eq!(focused_name(&mut ui), "Grid");
    ui.press("Escape");
    assert!(!menu_is_open(&mut ui));
    assert_eq!(focused_name(&mut ui), "View");
    assert!(entries(&log).is_empty());
}

#[test]
fn check_items_toggle_their_value() {
    let log = Log::default();
    let (mut ui, state) = menus(&log, false);
    ui.click_text("View");
    assert_eq!(
        ui.get_by_role(Role::MenuItemCheckBox, "Grid").data.toggled,
        Some(Toggled::Off)
    );
    ui.click_text("Grid");
    assert!(state.grid.get_untracked());
    assert!(!menu_is_open(&mut ui));
    ui.click_text("View");
    assert_eq!(
        ui.get_by_role(Role::MenuItemCheckBox, "Grid").data.toggled,
        Some(Toggled::On)
    );
}

#[test]
fn submenus_open_and_close_with_the_side_arrows() {
    let log = Log::default();
    let (mut ui, state) = menus(&log, false);
    ui.tab();
    ui.press("Enter");
    ui.press("End");
    ui.press("Right");
    assert_eq!(focused_name(&mut ui), "Small");
    assert_eq!(ui.all_by_role(Role::Menu).len(), 2);
    assert_eq!(
        ui.get_by_role(Role::MenuItem, "Zoom").data.expanded,
        Some(true)
    );
    assert_eq!(
        ui.get_by_role(Role::MenuItemRadio, "Normal").data.toggled,
        Some(Toggled::On)
    );
    ui.press("Left");
    assert_eq!(focused_name(&mut ui), "Zoom");
    assert_eq!(ui.all_by_role(Role::Menu).len(), 1);

    ui.press("Enter");
    assert_eq!(focused_name(&mut ui), "Small");
    // Escape leaves one menu at a time.
    ui.press("Escape");
    assert_eq!(focused_name(&mut ui), "Zoom");
    assert!(menu_is_open(&mut ui));

    ui.press("Right");
    ui.press("End");
    ui.press("Space");
    assert_eq!(state.zoom.get_untracked(), 200);
    assert_eq!(entries(&log), ["large"]);
    assert!(!menu_is_open(&mut ui));
    assert_eq!(focused_name(&mut ui), "View");
}

#[test]
fn the_pointer_opens_submenus_and_chooses_in_them() {
    let log = Log::default();
    let (mut ui, state) = menus(&log, false);
    ui.click_text("View");
    let zoom = center(&mut ui, Role::MenuItem, "Zoom");
    ui.move_pointer(zoom);
    assert_eq!(ui.all_by_role(Role::Menu).len(), 2);
    // Moving to another item closes it.
    let refresh = center(&mut ui, Role::MenuItem, "Refresh");
    ui.move_pointer(refresh);
    assert_eq!(ui.all_by_role(Role::Menu).len(), 1);
    ui.move_pointer(zoom);
    // Clicking the item that holds it keeps the menus open.
    ui.click(zoom);
    assert_eq!(ui.all_by_role(Role::Menu).len(), 2);
    let small = center(&mut ui, Role::MenuItemRadio, "Small");
    ui.move_pointer(small);
    ui.click(small);
    assert_eq!(state.zoom.get_untracked(), 50);
    assert!(!menu_is_open(&mut ui));
}

#[test]
fn a_press_outside_or_tab_closes_every_menu() {
    let log = Log::default();
    let (mut ui, _) = menus(&log, false);
    ui.click_text("View");
    let zoom = center(&mut ui, Role::MenuItem, "Zoom");
    ui.move_pointer(zoom);
    ui.click(Point::new(590.0, 490.0));
    assert!(!menu_is_open(&mut ui));

    ui.focus_role(Role::Button, "View");
    ui.press("Enter");
    ui.press("End");
    ui.press("Right");
    ui.tab();
    assert!(!menu_is_open(&mut ui));
    assert_eq!(focused_name(&mut ui), "After");
}

#[test]
fn disabled_items_do_nothing() {
    let log = Log::default();
    let (mut ui, _) = menus(&log, false);
    ui.click_text("View");
    ui.click_text("Locked");
    assert!(entries(&log).is_empty());
    let locked = ui.get_by_role(Role::MenuItem, "Locked");
    assert!(locked.disabled);
    assert!(!ui.perform(locked.id, SemanticAction::Click));
}

#[test]
fn context_menus_open_at_the_pointer_and_from_the_keyboard() {
    let log = Log::default();
    let mut ui = harness({
        let log = log.clone();
        move || {
            column(
                context_menu(button("Photo"), move || {
                    Menu::new().item(MenuItem::new("Rotate").on_select(push(&log, "rotate")))
                })
                .accessible_label("Photo actions"),
            )
            .padding(50.0)
        }
    });
    let photo = center(&mut ui, Role::Button, "Photo");
    ui.pointer_down(photo, MouseButton::Right);
    assert!(!menu_is_open(&mut ui));
    ui.pointer_up(photo, MouseButton::Right);
    let menu = ui.all_by_role(Role::Menu).remove(0);
    assert_eq!(
        menu.bounds.origin,
        Point::new(photo.x.round(), photo.y.round())
    );
    ui.click_text("Rotate");
    assert_eq!(entries(&log), ["rotate"]);

    ui.focus_role(Role::Button, "Photo");
    ui.press("Shift+F10");
    let button = ui.get_by_role(Role::Button, "Photo").bounds;
    let menu = ui.all_by_role(Role::Menu).remove(0);
    assert!((menu.bounds.origin.y - button.bottom()).abs() <= 1.0);
    assert_eq!(focused_name(&mut ui), "Rotate");
    ui.press("Escape");
    assert_eq!(focused_name(&mut ui), "Photo");
}

#[test]
fn a_menu_popup_opens_where_the_application_says_and_reports_closing() {
    let log = Log::default();
    let mut handle = None;
    let mut ui = harness({
        let log = log.clone();
        let handle = &mut handle;
        move || {
            let open = signal(false);
            *handle = Some(open);
            column((
                menu_popup(open, text("Canvas"), move || {
                    Menu::new()
                        .item(MenuItem::new("Drop a pin").on_select(push(&log, "pin")))
                        .item(MenuItem::new("Measure").disabled(true))
                })
                .at_point(|| Point::new(120.0, 90.0)),
                button("Other"),
            ))
        }
    });
    let open = handle.expect("the view ran");
    assert!(!menu_is_open(&mut ui));

    open.set(true);
    let menu = ui.all_by_role(Role::Menu).remove(0);
    assert_eq!(menu.bounds.origin, Point::new(120.0, 90.0));
    assert_eq!(focused_name(&mut ui), "Drop a pin");
    ui.press("Escape");
    assert!(!menu_is_open(&mut ui));
    assert!(!open.get_untracked());

    open.set(true);
    ui.press("Enter");
    assert_eq!(entries(&log), ["pin"]);
    assert!(!menu_is_open(&mut ui));
    assert!(!open.get_untracked());

    open.set(true);
    let other = center(&mut ui, Role::Button, "Other");
    ui.click(other);
    assert!(!menu_is_open(&mut ui));
    assert!(!open.get_untracked());
    assert!(entries(&log).is_empty());
}

// ---- popovers -------------------------------------------------------------------------------

#[test]
fn popovers_take_focus_keep_tab_inside_and_close() {
    let mut handle = None;
    let mut ui = harness(|| {
        let open = signal(false);
        handle = Some(open);
        column((
            popover(
                open,
                button("Filter").on_click(move || open.update(|open| *open = !*open)),
                || column((button("Apply"), button("Reset"))),
            )
            .accessible_label("Filters"),
            button("Other"),
        ))
    });
    let open = handle.expect("the view ran");
    ui.tab();
    ui.press("Enter");
    assert!(open.get_untracked());
    assert_eq!(focused_name(&mut ui), "Apply");
    ui.tab();
    ui.tab();
    assert_eq!(focused_name(&mut ui), "Apply");
    ui.assert_accessible();
    ui.get_by_role(Role::Dialog, "Filters");
    ui.press("Escape");
    assert!(!open.get_untracked());
    assert_eq!(focused_name(&mut ui), "Filter");

    ui.click_text("Filter");
    // A press outside only closes it.
    ui.click(Point::new(590.0, 490.0));
    assert!(!open.get_untracked());
}

// ---- dialogs --------------------------------------------------------------------------------

struct DialogState {
    open: Signal<bool>,
    name: Signal<String>,
}

fn form_dialog(log: &Log, escape: bool, outside: bool) -> (TestHarness, DialogState) {
    let log = log.clone();
    let mut state = None;
    let ui = harness(|| {
        let open = signal(false);
        let name = signal(String::new());
        state = Some(DialogState { open, name });
        let dismissed = log.clone();
        let safe = ElementRef::new();
        column((
            button("Rename").on_click(move || open.set(true)),
            button("Behind").on_click(push(&log, "behind")),
            dialog(open, "Rename file", move || {
                column((
                    text_field(name).accessible_label("Name"),
                    button("Save").on_click(move || open.set(false)),
                    button("Cancel")
                        .on_click(move || open.set(false))
                        .map(move |element| element.element_ref(safe)),
                ))
            })
            .close_on_escape(escape)
            .close_on_outside_press(outside)
            .on_dismiss(move |reason| {
                dismissed.borrow_mut().push(format!("{reason:?}"));
            }),
        ))
        .align_items(vitral_layout::Align::Start)
    });
    (ui, state.expect("the view ran"))
}

#[test]
fn a_dialog_takes_focus_and_keeps_the_rest_out_of_reach() {
    let log = Log::default();
    let (mut ui, state) = form_dialog(&log, true, false);
    ui.tab();
    let behind = ui.get_by_role(Role::Button, "Behind");
    ui.press("Enter");
    assert_eq!(focused_name(&mut ui), "Name");
    let node = ui.get_by_role(Role::Dialog, "Rename file");
    assert!(node.data.modal);
    // Only the dialog is described while it is open.
    assert!(ui.find_role(Role::Button, "Behind").is_none());
    assert!(!ui.perform(behind.id, SemanticAction::Click));
    assert!(!ui.perform(behind.id, SemanticAction::Focus));
    ui.tree().set_focus(Some(behind.id));
    assert_eq!(focused_name(&mut ui), "Name");
    for expected in ["Save", "Cancel", "Name"] {
        ui.tab();
        assert_eq!(focused_name(&mut ui), expected);
    }
    ui.shift_tab();
    assert_eq!(focused_name(&mut ui), "Cancel");
    ui.assert_accessible();

    // A press behind it does nothing, and neither does losing the window's focus.
    ui.click(Point::new(
        behind.bounds.origin.x + 5.0,
        behind.bounds.origin.y + 5.0,
    ));
    ui.tree().window_focus_lost();
    assert!(state.open.get_untracked());
    assert!(entries(&log).is_empty());

    ui.focus_role(Role::TextInput, "Name");
    ui.type_text("notes");
    assert_eq!(state.name.get_untracked(), "notes");
    ui.press("Escape");
    assert!(!state.open.get_untracked());
    assert_eq!(entries(&log), [format!("{:?}", DismissReason::Escape)]);
    assert_eq!(focused_name(&mut ui), "Rename");
    ui.get_by_role(Role::Button, "Behind");
}

#[test]
fn dialogs_choose_what_closes_them() {
    let log = Log::default();
    let (mut ui, state) = form_dialog(&log, false, true);
    ui.click_text("Rename");
    ui.press("Escape");
    assert!(state.open.get_untracked());
    ui.click(Point::new(590.0, 490.0));
    assert!(!state.open.get_untracked());
    assert_eq!(
        entries(&log),
        [format!("{:?}", DismissReason::OutsidePress)]
    );
}

#[test]
fn an_alert_without_controls_takes_focus_itself() {
    let mut handle = None;
    let mut ui = harness(|| {
        let open = signal(false);
        handle = Some(open);
        column((
            button("Behind"),
            dialog(open, "Working", || text("Please wait.")).alert(),
        ))
    });
    ui.tab();
    handle.expect("the view ran").set(true);
    assert_eq!(focused_name(&mut ui), "Working");
    ui.get_by_role(Role::AlertDialog, "Working");
    ui.tab();
    assert_eq!(focused_name(&mut ui), "Working");
}

#[test]
fn lists_and_menus_work_inside_a_dialog() {
    let log = Log::default();
    let mut handle = None;
    let mut ui = harness({
        let log = log.clone();
        || {
            let open = signal(false);
            handle = Some(open);
            dialog(open, "Options", move || {
                let log = log.clone();
                menu_button("More", move || {
                    Menu::new().item(MenuItem::new("Reset").on_select(push(&log, "reset")))
                })
            })
        }
    });
    let open = handle.expect("the view ran");
    open.set(true);
    ui.click_text("More");
    ui.get_by_role(Role::MenuItem, "Reset");
    ui.press("Escape");
    assert!(open.get_untracked());
    ui.click_text("More");
    ui.click_text("Reset");
    assert_eq!(entries(&log), ["reset"]);
    assert!(open.get_untracked());
}

// ---- toasts ----------------------------------------------------------------------------------

fn toasts(log: &Log) -> (TestHarness, Toaster) {
    let log = log.clone();
    let mut handle = None;
    let ui = harness(|| {
        let toasts = toaster();
        handle = Some(toasts);
        column((
            button("Behind").on_click(push(&log, "behind")),
            toast_host(toasts).max_visible(2),
        ))
    });
    (ui, handle.expect("the view ran"))
}

/// Lets time pass and the timers run.
fn pass(ui: &mut TestHarness, milliseconds: u64) {
    ui.advance_time(ms(milliseconds));
    ui.texts();
}

#[test]
fn toasts_show_without_taking_focus_and_leave_after_their_time() {
    let log = Log::default();
    let (mut ui, toaster) = toasts(&log);
    ui.tab();
    toaster.show(Toast::new("Saved").duration(ms(1000)));
    assert!(ui.has_text("Saved"));
    assert_eq!(focused_name(&mut ui), "Behind");
    let node = ui.get_by_role(Role::Status, "Saved");
    assert_eq!(node.data.live, Some(Live::Polite));
    // What is behind stays in use.
    ui.click_text("Behind");
    assert_eq!(entries(&log), ["behind"]);
    pass(&mut ui, 999);
    assert!(ui.has_text("Saved"));
    pass(&mut ui, 1);
    assert!(!ui.has_text("Saved"));
    assert_eq!(ui.tree().next_deadline(), None);
}

#[test]
fn errors_are_announced_at_once() {
    let (mut ui, toaster) = toasts(&Log::default());
    toaster.show(Toast::new("Upload failed").kind(ToastKind::Error));
    let node = ui.get_by_role(Role::Alert, "Upload failed");
    assert_eq!(node.data.live, Some(Live::Assertive));
}

#[test]
fn the_time_stops_while_the_pointer_or_focus_is_on_a_toast() {
    let (mut ui, toaster) = toasts(&Log::default());
    toaster.show(
        Toast::new("Moved to trash")
            .duration(ms(1000))
            .close_button("Close"),
    );
    pass(&mut ui, 400);
    let place = ui.find_text("Moved to trash").expect("showing");
    ui.move_pointer(Point::new(place.origin.x + 2.0, place.origin.y + 2.0));
    pass(&mut ui, 5000);
    assert!(ui.has_text("Moved to trash"));
    ui.move_pointer(Point::new(1.0, 1.0));
    pass(&mut ui, 500);
    assert!(ui.has_text("Moved to trash"));
    ui.focus_role(Role::Button, "Close");
    pass(&mut ui, 5000);
    assert!(ui.has_text("Moved to trash"));
    ui.focus_role(Role::Button, "Behind");
    pass(&mut ui, 99);
    assert!(ui.has_text("Moved to trash"));
    pass(&mut ui, 1);
    assert!(!ui.has_text("Moved to trash"));
}

#[test]
fn actions_and_close_buttons_close_the_toast() {
    let log = Log::default();
    let (mut ui, toaster) = toasts(&log);
    toaster.show(
        Toast::new("Photo deleted")
            .persistent()
            .action("Undo", push(&log, "undo")),
    );
    pass(&mut ui, 60_000);
    ui.click_text("Undo");
    assert_eq!(entries(&log), ["undo"]);
    assert!(!ui.has_text("Photo deleted"));

    toaster.show(Toast::new("Offline").persistent().close_button("Close"));
    ui.click_text("Close");
    assert!(!ui.has_text("Offline"));
    assert!(toaster.is_empty());
    // Escape leaves toasts alone.
    toaster.show(Toast::new("Still here").persistent());
    ui.press("Escape");
    ui.tree().window_focus_lost();
    assert!(ui.has_text("Still here"));
}

#[test]
fn only_a_few_show_at_once_and_the_rest_wait() {
    let (mut ui, toaster) = toasts(&Log::default());
    let first = toaster.show(Toast::new("One").duration(ms(1000)));
    toaster.show(Toast::new("Two").duration(ms(1000)));
    toaster.show(Toast::new("Three").duration(ms(1000)));
    assert!(ui.has_text("One") && ui.has_text("Two"));
    assert!(!ui.has_text("Three"));
    pass(&mut ui, 600);
    toaster.dismiss(first);
    toaster.dismiss(first);
    assert!(ui.has_text("Three"));
    // Its time starts when it shows.
    pass(&mut ui, 500);
    assert!(!ui.has_text("Two"));
    assert!(ui.has_text("Three"));
    pass(&mut ui, 600);
    assert!(toaster.is_empty());
}

#[test]
fn toasts_stay_above_dialogs_and_can_be_used() {
    let log = Log::default();
    let mut handles = None;
    let mut ui = harness(|| {
        let toasts = toaster();
        let open = signal(false);
        handles = Some((toasts, open));
        column((
            toast_host(toasts),
            dialog(open, "Settings", || button("Done")),
        ))
    });
    let (toaster, open) = handles.expect("the view ran");
    toaster.show(
        Toast::new("Connected")
            .persistent()
            .action("Details", push(&log, "details")),
    );
    open.set(true);
    ui.get_by_role(Role::Status, "Connected");
    ui.press("Escape");
    assert!(!open.get_untracked());
    open.set(true);
    ui.click_text("Details");
    assert_eq!(entries(&log), ["details"]);
    assert!(open.get_untracked());
}

#[test]
fn the_last_toast_is_still_drawn_while_the_stack_leaves() {
    let mut handle = None;
    let mut ui = TestHarness::new(600.0, 500.0, || {
        let toasts = toaster();
        handle = Some(toasts);
        toast_host(toasts)
    });
    let toaster = handle.expect("the view ran");
    let first = toaster.show(Toast::new("Saved").persistent());
    pass(&mut ui, 1000);
    let shown = ui.scene().len();
    toaster.dismiss(first);
    pass(&mut ui, 20);
    // Fading, not gone: the same shapes and text, no longer described or in use.
    assert_eq!(ui.scene().len(), shown);
    assert!(ui.find_role(Role::Status, "Saved").is_none());
    pass(&mut ui, 1000);
    assert!(ui.scene().is_empty() || ui.scene().len() < shown);
    // A new one starts a new stack, without the old toast.
    toaster.show(Toast::new("Sent").persistent());
    assert!(ui.has_text("Sent") && !ui.has_text("Saved"));
}

#[test]
fn a_pointer_transparent_layer_lets_presses_through() {
    let build = |transparent: bool, log: &Log| {
        let log = Rc::clone(log);
        move || {
            let note = column(text("Only shows something"))
                .absolute(vitral_layout::Inset {
                    top: Some(0.0),
                    left: Some(0.0),
                    right: None,
                    bottom: None,
                })
                .size(300.0, 100.0);
            let note = if transparent {
                note.pointer_transparent()
            } else {
                note
            };
            vitral_view::container((
                vitral_view::container(button("Under").on_click(push(&log, "pressed")))
                    .size(300.0, 100.0),
                note,
            ))
        }
    };
    let log: Log = Rc::default();
    let mut ui = harness(build(true, &log));
    let under = center(&mut ui, Role::Button, "Under");
    ui.click(under);
    assert_eq!(entries(&log), ["pressed"]);
    assert!(ui.has_text("Only shows something"));

    let log: Log = Rc::default();
    let mut ui = harness(build(false, &log));
    let under = center(&mut ui, Role::Button, "Under");
    ui.click(under);
    assert!(
        entries(&log).is_empty(),
        "an ordinary layer takes the press"
    );
}

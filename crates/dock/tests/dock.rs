//! The dock as people use it: dragging tabs to zones, out of the window and back,
//! closing them and moving between groups with the keyboard.

use std::{cell::Cell, rc::Rc};
use vitral_core::{Point, Rect};
use vitral_dock::{DockLabels, DockLayout, GroupId, Panel, Zone, dock};
use vitral_reactive::{Signal, signal};
use vitral_testing::TestHarness;
use vitral_view::{Role, View, WindowCommand, text};

fn labels() -> DockLabels {
    DockLabels {
        panels: "Panels".into(),
        close: "Close".into(),
        resize: "Resize".into(),
        float: "Float".into(),
        dock: "Dock".into(),
    }
}

/// files | (main.rs, lib.rs)
fn start() -> (DockLayout, GroupId, GroupId) {
    let mut layout = DockLayout::new();
    let files = layout.add("files", None);
    let editor = layout
        .split(files, Zone::Right, ["main.rs", "lib.rs"])
        .unwrap();
    (layout, files, editor)
}

fn harness(layout: Signal<DockLayout>) -> TestHarness {
    TestHarness::new(800.0, 400.0, move || {
        dock(layout, labels(), |id| {
            let id = id.to_owned();
            Panel::new(id.clone(), move || text(format!("Contents of {id}"))).closable(true)
        })
        .into_element()
        .grow(1.0)
    })
}

fn tab_center(ui: &mut TestHarness, name: &str) -> Point {
    center(ui.get_by_role(Role::Tab, name).bounds)
}

fn center(rect: Rect) -> Point {
    Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    )
}

#[test]
fn groups_show_their_tabs_side_by_side() {
    let (start, ..) = start();
    let layout = signal(start);
    let mut ui = harness(layout);
    assert!(ui.has_text("Contents of files"));
    assert!(ui.has_text("Contents of main.rs"));
    assert!(!ui.has_text("Contents of lib.rs"));
    assert!(tab_center(&mut ui, "files").x < tab_center(&mut ui, "main.rs").x);
    let point = tab_center(&mut ui, "lib.rs");
    ui.click(point);
    assert!(ui.has_text("Contents of lib.rs"));
    assert_eq!(ui.all_by_role(Role::Splitter).len(), 1);
}

#[test]
fn dragging_a_tab_to_an_edge_splits_the_group() {
    let (start, files, editor) = start();
    let layout = signal(start);
    let mut ui = harness(layout);
    // The files group fills the left half; its bottom edge is a drop zone.
    let from = tab_center(&mut ui, "lib.rs");
    ui.drag(from, Point::new(200.0, 390.0));
    let moved = layout.with(|layout| layout.find("lib.rs")).unwrap();
    assert_ne!(moved, files);
    assert_ne!(moved, editor);
    assert_eq!(
        layout.with(|layout| layout.groups()),
        vec![files, moved, editor]
    );
    assert!(tab_center(&mut ui, "lib.rs").y > tab_center(&mut ui, "files").y);
    assert_eq!(ui.all_by_role(Role::Splitter).len(), 2);
    // Onto the middle of the editor: back among its tabs, and the split goes.
    let from = tab_center(&mut ui, "lib.rs");
    ui.drag(from, Point::new(600.0, 200.0));
    assert_eq!(layout.with(|layout| layout.find("lib.rs")), Some(editor));
    assert_eq!(ui.all_by_role(Role::Splitter).len(), 1);
    assert!(ui.has_text("Contents of lib.rs"), "the moved tab is shown");
}

#[test]
fn dropping_on_a_tab_puts_the_panel_before_it() {
    let (start, files, editor) = start();
    let layout = signal(start);
    let mut ui = harness(layout);
    let (from, to) = (tab_center(&mut ui, "files"), tab_center(&mut ui, "main.rs"));
    ui.drag(from, to);
    assert_eq!(
        layout.with(|layout| layout.group(editor).unwrap().panels().to_vec()),
        ["files", "main.rs", "lib.rs"]
    );
    assert!(layout.with(|layout| layout.group(files).is_none()));
    assert_eq!(ui.all_by_role(Role::Splitter).len(), 0);
}

#[test]
fn tabs_close_with_their_button_or_delete() {
    let (start, _, editor) = start();
    let layout = signal(start);
    let mut ui = harness(layout);
    let close = ui.all_by_role(Role::Button);
    assert_eq!(close.len(), 3, "one close button per tab");
    ui.click(center(close[0].bounds));
    assert!(!layout.with(|layout| layout.contains("files")));
    assert!(!ui.has_text("Contents of files"));
    ui.tab();
    assert_eq!(
        ui.semantics().focused().map(|node| node.name.clone()),
        Some("main.rs".into())
    );
    ui.press("Delete");
    assert_eq!(
        layout.with(|layout| layout.group(editor).unwrap().panels().to_vec()),
        ["lib.rs"]
    );
}

#[test]
fn f6_moves_focus_between_groups() {
    let (start, ..) = start();
    let layout = signal(start);
    let mut ui = harness(layout);
    let focused = |ui: &mut TestHarness| ui.semantics().focused().map(|node| node.name.clone());
    ui.tab();
    assert_eq!(focused(&mut ui), Some("files".into()));
    ui.press("F6");
    assert_eq!(focused(&mut ui), Some("main.rs".into()));
    ui.press("F6");
    assert_eq!(focused(&mut ui), Some("files".into()));
    ui.press("Shift+F6");
    assert_eq!(focused(&mut ui), Some("main.rs".into()));
}

#[test]
fn tabs_dragged_out_float_in_a_window_that_docks_them_back() {
    let (start, files, _) = start();
    let layout = signal(start);
    let mut ui = harness(layout);
    let from = tab_center(&mut ui, "lib.rs");
    ui.drag(from, Point::new(900.0, 200.0));
    let floating = layout.with(|layout| layout.find("lib.rs")).unwrap();
    assert!(layout.with(|layout| layout.is_floating(floating)));
    let commands = ui.take_window_commands();
    let Some(WindowCommand::Open {
        window,
        options,
        view,
    }) = commands.into_iter().next()
    else {
        panic!("a window opens");
    };
    assert_eq!(options.title, "lib.rs");
    let mut window_ui = ui.open_window(window, &options, view);
    assert!(window_ui.has_text("Contents of lib.rs"));
    assert!(!ui.has_text("Contents of lib.rs"));
    // Closing the window puts the panel back, in the first group.
    assert!(window_ui.request_close());
    assert_eq!(layout.with(|layout| layout.find("lib.rs")), Some(files));
    assert!(ui.has_text("Contents of lib.rs"));
}

#[test]
fn closing_a_floating_panel_closes_its_window() {
    let (mut start, ..) = start();
    start.float("lib.rs", 300.0, 200.0);
    let layout = signal(start);
    let ui = harness(layout);
    let commands = ui.take_window_commands();
    let Some(WindowCommand::Open {
        window, options, ..
    }) = commands.into_iter().next()
    else {
        panic!("floating groups open windows");
    };
    assert_eq!((options.size.width, options.size.height), (300.0, 200.0));
    layout.update(|layout| {
        layout.close("lib.rs");
    });
    let closed = ui.take_window_commands();
    assert!(
        closed
            .iter()
            .any(|command| matches!(command, WindowCommand::Close(key) if *key == window))
    );
}

#[test]
fn dividers_resize_without_rebuilding_panels() {
    let (start, files, editor) = start();
    let layout = signal(start);
    let builds = Rc::new(Cell::new(0));
    let counted = builds.clone();
    let mut ui = TestHarness::new(800.0, 400.0, move || {
        dock(layout, labels(), move |id| {
            let (id, counted) = (id.to_owned(), counted.clone());
            Panel::new(id.clone(), move || {
                counted.set(counted.get() + 1);
                text(format!("Contents of {id}"))
            })
        })
        .into_element()
        .grow(1.0)
    });
    let before = ui.find_text("Contents of main.rs").unwrap().origin.x;
    let built = builds.get();
    layout.update(|layout| layout.resize(files, 0.25));
    layout.update(|layout| layout.set_active(editor, 0));
    let after = ui.find_text("Contents of main.rs").unwrap().origin.x;
    assert!(after < before - 100.0, "{before} -> {after}");
    assert_eq!(builds.get(), built);
}

#[cfg(feature = "serde")]
#[test]
fn layouts_save_and_restore() {
    let (mut start, ..) = start();
    start.float("lib.rs", 300.0, 200.0);
    let saved = serde_json::to_string(&start).unwrap();
    let restored: DockLayout = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored, start);
}

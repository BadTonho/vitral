//! Stage 5 (Media) integration tests: reactive canvas, custom wgpu surface scheduling,
//! optional SVG layout, internal drag-and-drop and OS file drop.

use std::{cell::RefCell, path::PathBuf, rc::Rc};
use vitral_core::{Color, Point};
use vitral_reactive::signal;
use vitral_render::Primitive;
use vitral_testing::TestHarness;
use vitral_view::{
    Code, CursorIcon, DragEndEvent, DragPayload, DragStart, DropEffect, GpuFrameContext,
    GpuSurfaceHandle, Key, KeyEvent, Modifiers, MouseButton, NamedKey, canvas, column, container,
    gpu_surface, row,
};

#[test]
fn reactive_canvas_updates_when_signal_changes() {
    let radius = signal(10.0_f32);
    let mut ui = TestHarness::new(200.0, 200.0, move || {
        canvas(move |painter, size| {
            painter.fill_circle(
                Point::new(size.width / 2.0, size.height / 2.0),
                radius.get(),
                Color::rgba(1.0, 0.0, 0.0, 1.0),
            );
        })
        .size(100.0, 100.0)
    });

    let first_id = {
        let scene = ui.scene();
        scene
            .items()
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::Canvas { drawing, .. } => Some((drawing.id(), drawing.commands().len())),
                _ => None,
            })
            .expect("canvas primitive painted")
    };
    assert_eq!(first_id.1, 1);

    radius.set(25.0);
    let second_id = {
        let scene = ui.scene();
        scene
            .items()
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::Canvas { drawing, .. } => Some(drawing.id()),
                _ => None,
            })
            .expect("canvas primitive repainted")
    };
    assert_ne!(first_id.0, second_id);
}

#[test]
fn gpu_surface_continuous_and_handle_redraw() {
    let handle = GpuSurfaceHandle::new();
    let running = signal(false);
    let mut ui = TestHarness::new(200.0, 200.0, move || {
        gpu_surface(|_cx: &mut GpuFrameContext<'_>| {})
            .size(120.0, 80.0)
            .continuous(move || running.get())
            .surface_handle(handle)
    });

    let scene = ui.scene();
    assert!(
        scene
            .items()
            .iter()
            .any(|item| matches!(item.primitive, Primitive::Surface { .. }))
    );
    assert!(!ui.tree().needs_frame());
    assert!(ui.tree().next_deadline().is_none());

    // On-demand redraw via handle.
    handle.request_redraw();
    assert!(ui.tree().needs_frame());
    let _ = ui.scene();
    assert!(!ui.tree().needs_frame());

    // Continuous redraw mode schedules frame intervals.
    running.set(true);
    let _ = ui.scene();
    assert!(ui.tree().needs_frame());
    assert!(ui.tree().next_deadline().is_some());
}

#[test]
fn internal_drag_and_drop_lifecycle_and_payload_filtering() {
    let clicks = Rc::new(RefCell::new(0u32));
    let events = Rc::new(RefCell::new(Vec::<String>::new()));

    let clicks_click = clicks.clone();
    let events_end = events.clone();
    let events_enter = events.clone();
    let events_leave = events.clone();
    let events_drop = events.clone();

    let mut ui = TestHarness::new(300.0, 200.0, move || {
        row((
            container("Card")
                .size(80.0, 80.0)
                .on_click(move |_| *clicks_click.borrow_mut() += 1)
                .on_drag_start(|_| Some(DragStart::new(DragPayload::new(42u32)).label("Card #42")))
                .on_drag_end(move |end: &DragEndEvent| {
                    events_end
                        .borrow_mut()
                        .push(format!("end:{:?}:{}", end.effect, end.cancelled));
                }),
            // Target that rejects u32 payloads.
            container("Reject").size(80.0, 80.0).on_drag_over(|e| {
                if e.payload.is::<String>() {
                    DropEffect::Copy
                } else {
                    DropEffect::None
                }
            }),
            // Target that accepts u32 payloads as Move.
            container("Accept")
                .size(80.0, 80.0)
                .on_drag_enter(move |_| events_enter.borrow_mut().push("enter".into()))
                .on_drag_over(|e| {
                    if e.payload.is::<u32>() {
                        DropEffect::Move
                    } else {
                        DropEffect::None
                    }
                })
                .on_drag_leave(move || events_leave.borrow_mut().push("leave".into()))
                .on_drop(move |e| {
                    let val = *e.payload.downcast_ref::<u32>().unwrap();
                    events_drop.borrow_mut().push(format!("drop:{val}"));
                    DropEffect::Move
                }),
        ))
    });

    // Short click (< threshold) clicks normally without starting a drag.
    ui.click(Point::new(40.0, 40.0));
    assert_eq!(*clicks.borrow(), 1);
    assert!(events.borrow().is_empty());

    // Drag from Card -> over Reject (NotAllowed cursor) -> over Accept (Grabbing cursor) -> drop.
    let _ = ui.scene();
    ui.tree().pointer_moved(Point::new(40.0, 40.0));
    ui.tree()
        .pointer_pressed(Point::new(40.0, 40.0), MouseButton::Left);
    // Move over Reject target.
    ui.tree().pointer_moved(Point::new(120.0, 40.0));
    assert_eq!(ui.tree().cursor_icon(), CursorIcon::NotAllowed);
    // Move over Accept target.
    ui.tree().pointer_moved(Point::new(200.0, 40.0));
    assert_eq!(ui.tree().cursor_icon(), CursorIcon::Grabbing);
    // Release to drop.
    ui.tree()
        .pointer_released(Point::new(200.0, 40.0), MouseButton::Left);

    // Click count must stay 1 (drag suppressed click).
    assert_eq!(*clicks.borrow(), 1);
    assert_eq!(
        *events.borrow(),
        vec!["enter", "drop:42", "leave", "end:Move:false"]
    );
}

#[test]
fn internal_drag_cancels_on_escape() {
    let ended = Rc::new(RefCell::new(None::<DragEndEvent>));
    let ended_cb = ended.clone();
    let mut ui = TestHarness::new(200.0, 100.0, move || {
        container("Drag me")
            .size(80.0, 80.0)
            .on_drag_start(|_| Some(DragStart::new(DragPayload::new("item"))))
            .on_drag_end(move |e| *ended_cb.borrow_mut() = Some(*e))
    });

    let _ = ui.scene();
    ui.tree().pointer_moved(Point::new(20.0, 20.0));
    ui.tree()
        .pointer_pressed(Point::new(20.0, 20.0), MouseButton::Left);
    ui.tree().pointer_moved(Point::new(60.0, 20.0));
    assert_eq!(ui.tree().cursor_icon(), CursorIcon::NotAllowed);

    let used = ui.key(KeyEvent {
        key: Key::Named(NamedKey::Escape),
        code: Code::Named(NamedKey::Escape),
        modifiers: Modifiers::NONE,
        repeat: false,
        text: None,
    });
    assert!(used);
    assert_eq!(
        *ended.borrow(),
        Some(DragEndEvent {
            effect: DropEffect::None,
            cancelled: true,
            position: Point::new(60.0, 20.0),
            outside: false,
        })
    );
}

#[test]
fn external_os_file_hover_drop_and_cancel() {
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let log_hover = log.clone();
    let log_leave = log.clone();
    let log_drop = log.clone();

    let mut ui = TestHarness::new(200.0, 200.0, move || {
        column((container("Drop files here")
            .size(160.0, 120.0)
            .on_file_hover(move |e| {
                log_hover
                    .borrow_mut()
                    .push(format!("hover:{}", e.paths.len()));
                true
            })
            .on_file_leave(move || log_leave.borrow_mut().push("leave".into()))
            .on_file_drop(move |e| {
                log_drop
                    .borrow_mut()
                    .push(format!("drop:{}", e.paths[0].display()));
            }),))
    });

    let target = Point::new(50.0, 50.0);
    ui.hover_files(target, vec![PathBuf::from("photo.png")]);
    ui.cancel_file_hover();
    ui.hover_files(target, vec![PathBuf::from("doc.svg")]);
    ui.drop_files(target, vec![PathBuf::from("doc.svg")]);

    assert_eq!(
        *log.borrow(),
        vec!["hover:1", "leave", "hover:1", "leave", "drop:doc.svg"]
    );
}

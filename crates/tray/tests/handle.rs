//! The tray handle as views use it, with a stand-in for the system icon.

use std::{cell::RefCell, rc::Rc};
use vitral_core::Bitmap;
use vitral_reactive::signal;
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_tray::{Tray, TrayEvent, TrayHandle, TrayItem, TrayMenu, use_tray};
use vitral_view::{container, dynamic, text};

fn icon() -> Bitmap {
    Bitmap::from_rgba8(2, 2, vec![255; 16]).unwrap()
}

fn tray() -> Tray {
    Tray::new(icon()).tooltip("Sync").menu(
        TrayMenu::new()
            .item("open", "Open")
            .check("pause", "Pause", false),
    )
}

#[test]
fn views_find_the_tray_and_hear_its_events() {
    let handle = TrayHandle::new(tray());
    let options = HarnessOptions::default().service(Rc::new(handle.clone()));
    let mut ui = TestHarness::with_options(200.0, 100.0, options, || {
        let paused = signal(false);
        let tray = use_tray().expect("provided");
        let shown = tray.clone();
        tray.on_event(move |event| {
            if let TrayEvent::Item {
                id,
                checked: Some(checked),
            } = event
                && id == "pause"
            {
                paused.set(*checked);
                shown.set_checked("pause", *checked);
            }
        });
        text(move || if paused.get() { "Paused" } else { "Running" })
    });
    assert!(ui.has_text("Running"));
    handle.dispatch(&TrayEvent::Item {
        id: "pause".into(),
        checked: Some(true),
    });
    assert!(ui.has_text("Paused"));
    assert_eq!(
        handle.tray().menu.find("pause"),
        Some(&TrayItem::check("pause", "Pause", true))
    );
}

#[test]
fn listeners_go_away_with_their_view() {
    let handle = TrayHandle::new(tray());
    let heard = Rc::new(RefCell::new(0));
    let shown = signal(true);
    let options = HarnessOptions::default().service(Rc::new(handle.clone()));
    let counter = heard.clone();
    let mut ui = TestHarness::with_options(200.0, 100.0, options, move || {
        dynamic(move || {
            if shown.get() {
                let counter = counter.clone();
                use_tray()
                    .unwrap()
                    .on_event(move |_| *counter.borrow_mut() += 1);
                container("Listening")
            } else {
                container("Quiet")
            }
        })
    });
    handle.dispatch(&TrayEvent::Activated);
    assert_eq!(*heard.borrow(), 1);
    shown.set(false);
    assert!(ui.has_text("Quiet"));
    handle.dispatch(&TrayEvent::Activated);
    assert_eq!(*heard.borrow(), 1, "the listener left with its view");
}

#[test]
fn changes_count_only_when_something_differs() {
    let handle = TrayHandle::new(tray());
    let start = handle.revision();
    handle.set_tooltip("Sync");
    assert_eq!(handle.revision(), start, "same tooltip");
    handle.set_tooltip("Syncing 3 files");
    assert_eq!(handle.revision(), start + 1);
    assert!(handle.set_enabled("open", false));
    assert!(!handle.tray().menu.find("open").unwrap().is_enabled());
    assert!(!handle.set_checked("missing", true));
    handle.set_visible(false);
    assert!(!handle.tray().visible);
    // Not attached to the system, so never on screen.
    assert!(!handle.is_shown());
}

#[test]
fn without_a_tray_views_get_nothing() {
    let found = std::cell::Cell::new(true);
    let _ui = TestHarness::new(100.0, 100.0, || {
        found.set(use_tray().is_some());
        container("")
    });
    assert!(!found.get());
}

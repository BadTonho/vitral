//! The notifier as views use it, with the in-memory stand-in for the system.

use std::rc::Rc;
use vitral_notify::{
    Notification, NotificationEvent, NotificationId, Notifier, NotifyError, Urgency, use_notifier,
};
use vitral_reactive::signal;
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_view::{container, text};

#[test]
fn views_show_notifications_and_hear_their_buttons() {
    let notifier = Notifier::memory();
    let options = HarnessOptions::default().service(Rc::new(notifier.clone()));
    let mut ui = TestHarness::with_options(300.0, 100.0, options, || {
        let status = signal(String::from("Idle"));
        let notifier = use_notifier().expect("provided");
        notifier.on_event(move |event| {
            if let NotificationEvent::Action { action, .. } = event {
                status.set(format!("Chose {action}"));
            }
        });
        vitral_view::column((
            text(move || status.get()),
            container("Finish").on_click(move |_| {
                notifier
                    .show(
                        &Notification::new("Export finished")
                            .body("3 files")
                            .action("open", "Open folder")
                            .urgency(Urgency::Low),
                    )
                    .unwrap();
            }),
        ))
    });
    ui.click_text("Finish");
    let shown = notifier.shown();
    assert_eq!(shown.len(), 1);
    let (id, notification) = &shown[0];
    assert_eq!(notification.title, "Export finished");
    assert_eq!(notification.actions[0].label, "Open folder");
    notifier.dispatch(&NotificationEvent::Action {
        notification: *id,
        action: "open".into(),
    });
    assert!(ui.has_text("Chose open"));
}

#[test]
fn closing_removes_what_was_shown_and_ids_increase() {
    let notifier = Notifier::memory();
    let first = notifier.show(&Notification::new("One")).unwrap();
    let second = notifier.show(&Notification::new("Two")).unwrap();
    assert!(second > first);
    notifier.close(first);
    let shown: Vec<_> = notifier.shown().into_iter().map(|(id, _)| id).collect();
    assert_eq!(shown, vec![second]);
    assert!(notifier.is_available());
}

#[test]
fn events_name_their_notification() {
    let id = NotificationId(9);
    assert_eq!(NotificationEvent::Clicked(id).notification(), id);
    assert_eq!(NotificationEvent::Dismissed(id).notification(), id);
    assert_eq!(
        NotificationEvent::Action {
            notification: id,
            action: "x".into()
        }
        .notification(),
        id
    );
    assert!(NotifyError::Denied.to_string().contains("turned off"));
}

#[test]
fn without_the_extension_views_get_nothing() {
    let found = std::cell::Cell::new(true);
    let _ui = TestHarness::new(100.0, 100.0, || {
        found.set(use_notifier().is_some());
        container("")
    });
    assert!(!found.get());
}

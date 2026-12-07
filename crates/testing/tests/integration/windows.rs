//! Opening and closing windows, and asking for files, with the test carrying out what the
//! interface asks.

use std::{cell::RefCell, path::PathBuf, rc::Rc};
use vitral_reactive::{Signal, signal};
use vitral_testing::TestHarness;
use vitral_view::{
    FileDialogError, FileDialogKind, FileFilter, WindowCommand, WindowHandle, WindowOptions,
    column, container, text, use_file_dialog, use_window, use_windows,
};

type Log = Rc<RefCell<Vec<String>>>;
type Answer = Result<Option<PathBuf>, FileDialogError>;

fn entries(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

/// Opens the window the interface just asked for.
fn open_asked(ui: &TestHarness) -> TestHarness {
    let mut commands = ui.take_window_commands();
    assert_eq!(commands.len(), 1, "{commands:?}");
    match commands.remove(0) {
        WindowCommand::Open {
            window,
            options,
            view,
        } => ui.open_window(window, &options, view),
        other => panic!("not a window to open: {other:?}"),
    }
}

#[test]
fn a_window_opens_after_the_event_and_shares_what_is_shared() {
    let mut handle: Option<Rc<RefCell<Option<WindowHandle>>>> = None;
    let mut ui = TestHarness::new(300.0, 200.0, || {
        let windows = use_windows();
        let count = windows.shared(|| signal(0));
        let opened: Rc<RefCell<Option<WindowHandle>>> = Rc::default();
        handle = Some(opened.clone());
        column((
            text(move || format!("Main: {}", count.get())),
            container("Open").on_click(move |_| {
                let window = windows.open(
                    WindowOptions::new("Details").size(200.0, 100.0),
                    move || {
                        let window = use_window();
                        column((
                            text(move || format!("Details: {}", count.get())),
                            container("Add").on_click(move |_| count.update(|count| *count += 1)),
                            container("Done").on_click(move |_| window.close()),
                        ))
                    },
                );
                *opened.borrow_mut() = Some(window);
            }),
        ))
    });
    ui.click_text("Open");
    let mut details = open_asked(&ui);
    let window = handle
        .and_then(|opened| opened.borrow().clone())
        .expect("a handle");
    assert!(window.is_open());
    assert_eq!(window.key(), Some(details.window_key()));
    details.click_text("Add");
    assert!(details.has_text("Details: 1"));
    assert!(ui.has_text("Main: 1"));

    window.focus();
    window.set_title("More details");
    let key = details.window_key();
    assert_eq!(
        format!("{:?}", ui.take_window_commands()),
        format!("[Focus({key:?}), SetTitle({key:?}, \"More details\")]")
    );
    details.click_text("Done");
    assert!(matches!(
        ui.take_window_commands().as_slice(),
        [WindowCommand::Close(closing)] if *closing == key
    ));
    ui.windows().closed(key);
    drop(details);
    assert!(!window.is_open());
    // Nothing more can be asked of it.
    window.focus();
    window.close();
    assert!(ui.take_window_commands().is_empty());
    assert!(ui.has_text("Main: 1"));
}

#[test]
fn shared_signals_outlive_the_window_that_made_them() {
    let mut shared: Option<Rc<RefCell<Option<Signal<i32>>>>> = None;
    let mut ui = TestHarness::new(300.0, 200.0, || {
        let windows = use_windows();
        let kept: Rc<RefCell<Option<Signal<i32>>>> = Rc::default();
        shared = Some(kept.clone());
        container("Open").on_click(move |_| {
            let kept = kept.clone();
            windows.open(WindowOptions::new("Other"), move || {
                let windows = use_windows();
                *kept.borrow_mut() = Some(windows.shared(|| signal(7)));
                let own = signal(1);
                text(move || own.get().to_string())
            });
        })
    });
    ui.click_text("Open");
    let other = open_asked(&ui);
    let key = other.window_key();
    ui.windows().closed(key);
    drop(other);
    let signal = shared
        .and_then(|shared| *shared.borrow())
        .expect("made when the window opened");
    assert!(signal.is_alive());
    assert_eq!(signal.get_untracked(), 7);
}

#[test]
fn the_interface_can_keep_a_window_the_user_asks_to_close() {
    let log = Log::default();
    let mut ui = TestHarness::new(300.0, 200.0, {
        let log = log.clone();
        move || {
            let window = use_window();
            let unsaved = signal(true);
            let asking = signal(false);
            window.on_close_requested(move || {
                log.borrow_mut().push("asked".into());
                if unsaved.get_untracked() {
                    asking.set(true);
                    false
                } else {
                    true
                }
            });
            column((
                text(move || if asking.get() { "Save first?" } else { "" }),
                container("Discard").on_click(move |_| unsaved.set(false)),
            ))
        }
    });
    assert!(!ui.request_close());
    assert!(ui.has_text("Save first?"));
    assert!(ui.windows().is_open(ui.window_key()));
    ui.click_text("Discard");
    assert!(ui.request_close());
    assert!(!ui.windows().is_open(ui.window_key()));
    assert_eq!(entries(&log), ["asked", "asked"]);
}

#[test]
fn without_a_handler_a_window_closes_when_asked() {
    let mut ui = TestHarness::new(300.0, 200.0, || text("Anything"));
    assert!(ui.request_close());
}

#[test]
fn outside_an_application_nothing_opens() {
    let answered: Rc<RefCell<Vec<Answer>>> = Rc::default();
    let window = use_windows().open(WindowOptions::new("Nowhere"), || text("never built"));
    assert!(!window.is_open());
    assert_eq!(window.key(), None);
    window.close();
    use_window().focus();
    use_file_dialog().open_file({
        let answered = answered.clone();
        move |result| answered.borrow_mut().push(result)
    });
    assert_eq!(*answered.borrow(), [Err(FileDialogError::Unavailable)]);
}

/// A view with a button for each kind of dialog, logging the answers.
fn files(log: &Log) -> TestHarness {
    let log = log.clone();
    TestHarness::new(300.0, 300.0, move || {
        let dialog = use_file_dialog();
        let chosen = signal(String::from("Nothing"));
        let open = {
            let (dialog, log) = (dialog.clone(), log.clone());
            move |_: &vitral_view::PointerEvent| {
                let log = log.clone();
                dialog
                    .clone()
                    .title("Open a picture")
                    .filter("Pictures", ["png", "jpg"])
                    .directory("pictures")
                    .open_file(move |result| {
                        if let Ok(Some(path)) = &result {
                            chosen.set(path.display().to_string());
                        }
                        log.borrow_mut().push(format!("{result:?}"));
                    });
            }
        };
        let many = {
            let (dialog, log) = (dialog.clone(), log.clone());
            move |_: &vitral_view::PointerEvent| {
                let log = log.clone();
                dialog.clone().open_files(move |result| {
                    log.borrow_mut()
                        .push(format!("{:?}", result.map(|paths| paths.map(|p| p.len()))));
                });
            }
        };
        let save = {
            let dialog = dialog.clone();
            move |_: &vitral_view::PointerEvent| {
                dialog.clone().file_name("report.txt").save_file(|_| {});
            }
        };
        let folder = move |_: &vitral_view::PointerEvent| dialog.clone().pick_folder(|_| {});
        column((
            text(move || chosen.get()),
            container("Open").on_click(open),
            container("Many").on_click(many),
            container("Save").on_click(save),
            container("Folder").on_click(folder),
        ))
    })
}

#[test]
fn file_dialogs_report_choices_cancels_and_failures_apart() {
    let log = Log::default();
    let mut ui = files(&log);
    for (answer, expected) in [
        (
            Ok(Some(vec![PathBuf::from("a.png")])),
            "Ok(Some(\"a.png\"))",
        ),
        (Ok(None), "Ok(None)"),
        (
            Err(FileDialogError::Failed("no portal".into())),
            "Err(Failed(\"no portal\"))",
        ),
    ] {
        ui.click_text("Open");
        let mut commands = ui.take_window_commands();
        let Some(WindowCommand::FileDialog {
            window,
            request,
            done,
        }) = commands.pop()
        else {
            panic!("no dialog was asked for: {commands:?}");
        };
        assert_eq!(window, ui.window_key());
        assert_eq!(request.kind, FileDialogKind::OpenFile);
        assert_eq!(request.title, "Open a picture");
        assert_eq!(
            request.filters,
            [FileFilter {
                name: "Pictures".into(),
                extensions: vec!["png".into(), "jpg".into()],
            }]
        );
        assert_eq!(request.directory, Some(PathBuf::from("pictures")));
        // Nothing is answered until the system does.
        assert!(entries(&log).is_empty());
        done(answer);
        assert_eq!(entries(&log), [expected]);
    }
    assert!(ui.has_text("a.png"));
}

#[test]
fn each_kind_of_file_dialog_asks_for_its_own() {
    let log = Log::default();
    let mut ui = files(&log);
    for (button, kind) in [
        ("Many", FileDialogKind::OpenFiles),
        ("Save", FileDialogKind::SaveFile),
        ("Folder", FileDialogKind::PickFolder),
    ] {
        ui.click_text(button);
        let mut commands = ui.take_window_commands();
        let Some(WindowCommand::FileDialog { request, done, .. }) = commands.pop() else {
            panic!("no dialog was asked for");
        };
        assert_eq!(request.kind, kind);
        if kind == FileDialogKind::SaveFile {
            assert_eq!(request.file_name.as_deref(), Some("report.txt"));
        }
        done(Ok(Some(vec!["one".into(), "two".into()])));
    }
    assert_eq!(entries(&log), ["Ok(Some(2))"]);
}

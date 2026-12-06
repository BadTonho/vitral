//! A background sync client: it lives in the system tray, keeps running when its window is
//! closed, and tells the user with a notification when a sync finishes.
//!
//! - Click the tray icon, or choose "Open", to bring the window back.
//! - "Pause syncing" is a check entry shared by the tray menu and the window.
//! - The notification's "Show window" button opens the window too.
//!
//! Run with `cargo run -p vitral --example background_sync --features tray,notifications`.

use std::{cell::Cell, rc::Rc, time::Duration};
use vitral::{
    ExtensionCx,
    notify::{AppIdentity, Notification, NotificationEvent, NotifyExtension, use_notifier},
    prelude::*,
    tray::{Tray, TrayEvent, TrayExtension, TrayHandle, TrayMenu, use_tray},
};

/// What the tray menu and every window share.
#[derive(Clone, Default)]
struct Shared {
    window: Rc<Cell<Option<WindowKey>>>,
    paused: Rc<Cell<bool>>,
}

fn main() -> vitral::Result {
    let shared = Shared::default();
    let tray = TrayExtension::new(
        Tray::new(icon())
            .tooltip("Background Sync")
            .menu(menu(false)),
    )
    .keep_running();
    let tray_handle = tray.handle();
    let (from_tray, from_notification, for_window) = (shared.clone(), shared.clone(), shared);
    App::new()
        .extension(tray.on_event(move |event, cx| match event {
            TrayEvent::Activated => show_window(cx, &from_tray),
            TrayEvent::Item { id, checked } => match (id.as_str(), checked) {
                ("open", _) => show_window(cx, &from_tray),
                ("pause", Some(paused)) => {
                    from_tray.paused.set(*paused);
                    tray_handle.set_checked("pause", *paused);
                }
                ("quit", _) => cx.exit(),
                _ => {}
            },
        }))
        .extension(
            NotifyExtension::new(AppIdentity::new(
                "Background Sync",
                "dev.vitral.examples.background-sync",
            ))
            .on_event(move |event, cx| match event {
                NotificationEvent::Clicked(_) => show_window(cx, &from_notification),
                NotificationEvent::Action { action, .. } if action == "show" => {
                    show_window(cx, &from_notification);
                }
                _ => {}
            }),
        )
        .window(options(), move || sync_window(for_window))
        .on_error(|error| eprintln!("{error}"))
        .run()
}

fn options() -> WindowOptions {
    WindowOptions::new("Background Sync").size(420.0, 260.0)
}

fn menu(paused: bool) -> TrayMenu {
    TrayMenu::new()
        .item("open", "Open")
        .check("pause", "Pause syncing", paused)
        .separator()
        .item("quit", "Quit")
}

/// Focuses the window, or opens a new one if it was closed.
fn show_window(cx: &mut ExtensionCx, shared: &Shared) {
    if let Some(key) = shared.window.get()
        && cx.window(key).is_some()
    {
        cx.window_handle(key).focus();
        return;
    }
    let shared = shared.clone();
    cx.app_windows()
        .open(options(), move || sync_window(shared));
}

fn sync_window(shared: Shared) -> impl View {
    shared.window.set(use_window().key());
    let tray: Option<TrayHandle> = use_tray();
    let notifier = use_notifier();
    let timers = use_timers();
    let paused = signal(shared.paused.get());
    let status = signal(String::from("Up to date"));
    let synced = signal(0u32);
    if let Some(tray) = &tray {
        tray.on_event(move |event| {
            if let TrayEvent::Item {
                id,
                checked: Some(value),
            } = event
                && id == "pause"
            {
                paused.set(*value);
            }
        });
    }
    let toggle_pause = {
        let (tray, shared) = (tray.clone(), shared.clone());
        move || {
            let value = !paused.get_untracked();
            paused.set(value);
            shared.paused.set(value);
            if let Some(tray) = &tray {
                tray.set_checked("pause", value);
            }
        }
    };
    let sync_now = move || {
        if paused.get_untracked() {
            status.set("Paused: resume to sync".into());
            return;
        }
        status.set("Syncing…".into());
        if let Some(tray) = &tray {
            tray.set_tooltip("Background Sync: syncing");
        }
        let (tray, notifier) = (tray.clone(), notifier.clone());
        timers.after(Duration::from_millis(1500), move || {
            synced.update(|count| *count += 12);
            status.set("Up to date".into());
            if let Some(tray) = &tray {
                tray.set_tooltip("Background Sync");
            }
            if let Some(notifier) = &notifier {
                let shown = notifier.show(
                    &Notification::new("Sync finished")
                        .body("12 files were updated.")
                        .action("show", "Show window"),
                );
                if let Err(error) = shown {
                    status.set(format!("Up to date ({error})"));
                }
            }
        });
    };
    column((
        text("Background Sync").font_size(20.0),
        text(move || status.get()),
        text(move || format!("Files synced this session: {}", synced.get())),
        row((
            button("Sync now").on_click(sync_now),
            button(text(move || if paused.get() { "Resume" } else { "Pause" }))
                .on_click(toggle_pause),
        ))
        .gap(8.0),
        text("Closing this window keeps the app in the system tray.").font_size(12.0),
    ))
    .gap(12.0)
    .padding(24.0)
}

/// A round blue icon with a white ring, drawn in code so the example needs no files.
fn icon() -> Bitmap {
    const SIZE: u32 = 32;
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = SIZE as f32 / 2.0 - 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let distance = ((x as f32 - center).powi(2) + (y as f32 - center).powi(2)).sqrt();
            let pixel = if distance > 15.5 {
                [0, 0, 0, 0]
            } else if (9.0..12.0).contains(&distance) {
                [255, 255, 255, 255]
            } else {
                [40, 110, 230, 255]
            };
            pixels.extend_from_slice(&pixel);
        }
    }
    Bitmap::from_rgba8(SIZE, SIZE, pixels).expect("a valid icon")
}

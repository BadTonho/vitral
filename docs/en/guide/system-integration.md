# System Integration

Three optional crates connect an application to the operating system: an icon in the system tray, the system's notifications and web pages inside the interface. Each is a Cargo feature of `vitral`, so applications that do not use them do not build them:

```toml
vitral = { version = "0.0.6", features = ["tray", "notifications", "webview"] }
```

| Feature | Crate | Re-exported as |
| --- | --- | --- |
| `tray` | `vitral-tray` | `vitral::tray` |
| `notifications` | `vitral-notify` | `vitral::notify` |
| `webview` | `vitral-webview` | `vitral::webview` |

All three follow the same pattern. The application adds an *extension* to the `App`. The extension talks to the system on the event loop's thread and gives views a handle through a *service*. Views get that handle with `use_tray`, `use_notifier`, or with the `webview` element. See [Extensions](../architecture/extensions.md) for how this works inside.

Vitral ships no words. Every label, tooltip, title and button text comes from the application, in its users' language.

## System tray

An icon in the notification area on Windows, the menu bar on macOS and the status area on Linux. It has a tooltip and a menu of actions, check items, separators and submenus.

```rust
use vitral::tray::{Tray, TrayEvent, TrayExtension, TrayMenu};

let tray = Tray::new(icon)
    .tooltip("Backup")
    .menu(
        TrayMenu::new()
            .item("open", "Open")
            .check("pause", "Pause backups", false)
            .separator()
            .item("quit", "Quit"),
    );

App::new()
    .extension(
        TrayExtension::new(tray)
            .keep_running() // closing the last window leaves the icon
            .on_event(|event, cx| {
                if matches!(event, TrayEvent::Item { id, .. } if id == "quit") {
                    cx.exit();
                }
            }),
    )
    .window(WindowOptions::new("Backup"), app)
    .run()
```

- **From a view:** `use_tray()` returns a `TrayHandle`. With it, a view can change the icon (`set_icon`), the tooltip, the menu and visibility, check or enable items, and listen to events (`on_event`). `TrayHandle::new` makes a stand-in, not attached to the system, to provide in tests with `HarnessOptions::service`.
- **Events:** clicking the icon gives `TrayEvent::Activated`. Choosing an item gives `TrayEvent::Item { id, checked }`, where `checked` is the new state of a check item.
- **`keep_running`:** the application keeps running after its last window closes, so the tray can bring a window back with `cx.app_windows().open(...)`.
- **Icons:** use square icons of 32 by 32 pixels or more; they are scaled to fit.

| System | How it is shown |
| --- | --- |
| Windows | `Shell_NotifyIconW`, with a native popup menu. |
| macOS | An `NSStatusItem` in the menu bar, with an `NSMenu`. |
| Linux | The StatusNotifierItem protocol, with its menu over D-Bus, as KDE, Xfce, Cinnamon, Budgie and GNOME with the AppIndicator extension show it. Where nothing hosts it, the application's error hook is told the tray is unavailable. |

## Notifications

Notifications from the system, with a title, a body, an icon, an urgency and buttons.

```rust
use vitral::notify::{AppIdentity, Notification, NotificationEvent, NotifyExtension, use_notifier};

App::new()
    .extension(NotifyExtension::new(AppIdentity::new("Backup", "com.example.backup")))
    .window(WindowOptions::new("Backup"), || {
        let notifier = use_notifier().expect("the extension provides it");
        notifier.on_event(|event| {
            if let NotificationEvent::Action { action, .. } = event {
                // "open" was pressed
            }
        });
        button("Back up now").on_click(move || {
            let _ = notifier.show(
                &Notification::new("Backup finished")
                    .body("128 files are safe.")
                    .action("open", "Show files"),
            );
        })
    })
    .run()
```

`show` returns a `NotificationId`, or a `NotifyError`:

- `Unavailable`: the system cannot show notifications here;
- `Denied`: the user turned them off;
- `Failed`: the system refused.

Events report clicks, buttons and dismissals with the same id. `Notifier::memory()` records notifications instead of showing them, for tests.

Each system has its own rules:

- **Windows** shows toasts for an AppUserModelID, the `id` of `AppIdentity`. Installed applications register it with their Start menu shortcut. Otherwise, the first time the application runs, the extension registers it for the current user, with the application's name.
- **macOS** allows notifications only to applications in a bundle, and asks the user once. Outside a bundle, such as with `cargo run`, notifications are unavailable.
- **Linux** uses the desktop's notification server (`org.freedesktop.Notifications`), or the desktop portal inside a Flatpak sandbox.

## Web pages

`webview(&page)` places a web page in the interface, rendered by the system's engine: WebView2 on Windows, WKWebView on macOS and WebKitGTK on Linux.

```rust
use vitral::webview::{WebView, WebViewExtension, webview};

App::new()
    .extension(WebViewExtension::new().data_dir(cache_dir))
    .window(WindowOptions::new("Help"), || {
        let page = WebView::url("https://example.com/help");
        page.on_message(|text| println!("the page says {text}"));
        page.on_navigation(|url| url.starts_with("https://example.com/"));
        let shown = page.clone();
        column((text(move || shown.title()), webview(&page).grow(1.0)))
    })
    .run()
```

- **Content:** `WebView::url` or `WebView::html` to start, then `navigate`, `load_html`, `reload` and `eval(script)`.
- **Messages:** the page sends text with `window.ipc.postMessage(text)`, which arrives in `on_message` on the interface thread.
- **Navigation:** `on_navigation` decides which addresses the page may open. `on_new_window` keeps the page from opening windows of its own and hands each address it asks for to the application instead.
- **State:** `title()`, `is_loading()`, `current_url()` and `error()` follow signals, so text bound to them updates by itself.
- **Options:** `transparent`, `devtools`, `user_agent`, `initialization_script`, `background` (the color shown before the page paints), and `deny_downloads` and `deny_permissions` for pages that should not save files or ask for the camera, microphone or location.
- **Keyboard:** `focus` gives the page the keyboard; `release_focus` gives it back to the window, since a page the user clicked keeps it even when an element is focused. `WebViewExtension::data_dir` sets where the engine keeps its cache and storage; the application chooses the folder.

The page is a native window over the interface, so it always shows above what Vitral draws. The element follows layout, scrolling and clipping. While a menu, popover or dialog covers it, the page is hidden, and the element's own background shows in its place. When a scroll container cuts off part of the element, the page is fitted to the part left visible.

On Linux, pages need WebKitGTK (`libwebkit2gtk-4.1`) and an X11 session, including XWayland. In a Wayland window the page reports `WebViewError::Unsupported`, and the element stays empty.

## Examples

```sh
cargo run -p vitral --example background_sync --features tray,notifications
cargo run -p vitral --example help_browser --features webview
```

`background_sync` keeps syncing from the tray after its window closes, and notifies with a button. `help_browser` shows help pages with navigation, messages from the page and a menu that covers the page.

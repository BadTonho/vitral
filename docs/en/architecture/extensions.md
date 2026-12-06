# Extensions Architecture

Optional crates such as `vitral-tray`, `vitral-notify` and `vitral-webview` add to what an application can do, without the platform crate knowing about them. Three pieces make that possible: platform extensions, services and native hosts. Each is general, so applications and third-party crates can use them too.

## Platform extensions (`vitral-platform`)

`PlatformExtension` is a trait. An application registers extensions with `App::extension`, and the runner calls them on the thread of the event loop, which is the main thread on macOS:

| Method | Called when |
| --- | --- |
| `started` | The event loop starts, before the first windows open. |
| `services` | A window is about to build its interface; the extension adds services for its views. |
| `window_opened` / `window_closed` | A window opened and shows its interface / closed, so native content inside it must go. |
| `message` | A message sent with this extension's `ExtensionProxy` arrives. |
| `about_to_wait` | The loop handled every pending event. `ExtensionCx::wake_at` asks to be called again by a given time, for example to pump another toolkit's events. |
| `keeps_running` | The loop asks whether the application keeps running without windows, as a tray icon needs. |
| `exiting` | The application ends; native resources are let go of. |

Every method has an empty default. Through `ExtensionCx`, an extension can:

- get its `ExtensionProxy`;
- list the open windows as `WindowAccess`;
- open windows (`app_windows`) or reach one (`window_handle`);
- report an error to the application's error hook (`report`);
- end the application (`exit`).

`WindowAccess` implements `HasWindowHandle` and `HasDisplayHandle` from `raw-window-handle`, re-exported by `vitral-platform`, so native content can be parented to the window. It also gives the window's key, size and scale.

### Messages from other threads

System callbacks often arrive on other threads: a D-Bus connection, a COM callback or a web engine's IPC. `ExtensionProxy` is `Send + Clone`. `send` wraps the message in a user event of the event loop, tagged with the extension's index. The runner hands it to that extension's `message`, on the loop's thread, in order. Nothing of the interface is touched off that thread.

## Services (`vitral-view`)

`Services` is a map from types to `Rc` values. The runner gathers the services of every extension when a window builds its tree, and the tree provides them as context. A view reads one with `use_service::<T>()`, which returns `None` when no extension provides it. Crates wrap this in their own function, such as `use_tray` or `use_notifier`.

In tests, `HarnessOptions::service` provides the same types without any system, for example `Notifier::memory()` or a `TrayHandle` that is not attached to the system.

## Native hosts (`vitral-view`)

`native_host(handle)` is an element that reserves room for content Vitral does not draw, such as a webview or a video player's child window. It lays out, takes input and has semantics like a container. After each frame, the tree reports `NativeBounds` to its `NativeHostHandle`:

- `rect`: the area the element reserved, in logical pixels of the window;
- `visible`: the part of `rect` left after clipping by ancestors, such as a scroll container;
- `covered`: whether anything was painted over the area, such as a menu, popover or dialog.

The scene records each host's area and its place in the paint order (`NativeArea` in `vitral-render`). `covered` checks whether any item painted after it overlaps its visible part. The bounds become `None` when the host is hidden, fully transparent or removed from the tree.

The code owning the native content follows the bounds signal in an effect. The webview extension, for example, does this:

- it places the page on `visible`;
- it hides the page while `covered` is true, because native windows always show above the GPU surface;
- it destroys the page when the element leaves the tree or the window closes.

## Why this design

- **No dependency from the platform on optional crates.** The runner knows only the trait. A crate such as `vitral-tray` depends on the platform, never the other way around, so applications build only what they use.
- **One thread for the interface.** Extensions run on the loop's thread, and the proxy is the only way in from other threads. The reactive runtime, which is single-threaded, stays safe.
- **Testable without a system.** Views depend on services, not on the system, so tests provide fakes through the harness. Each crate keeps its system code behind an internal backend trait, which tests replace.

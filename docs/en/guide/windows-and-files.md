# Windows and File Dialogs

## Open windows

`App::window` opens windows at start; the interface can open more.

```rust
let windows = use_windows();
button("Open").on_click(move || {
    windows.open(
        WindowOptions::new("Details").size(420.0, 320.0),
        details,
    );
})
```

Call `use_windows()` in the view function and move it into handlers. The new window's view runs once, after the current event. The `WindowHandle` returned can `close`, `focus` and `set_title` it, minimize, maximize or drag it, and put it in full screen with `set_fullscreen` or `toggle_fullscreen`; `is_open()`, `is_maximized()` and `is_fullscreen()` are reactive. `use_window()` is the window being built, so its content can close it. The application ends when the last window closes.

## Windows without decorations

`WindowOptions::decorations(false)` leaves the title bar and borders to the application, which draws its own and moves the window with `drag_window`. A resizable window without decorations is still resized from its edges: a band of `resize_border` logical pixels (4 by default) along them shows the resize arrows, and a press there resizes the window instead of reaching the interface. `resize_border(0.0)` turns the band off. Maximized and full-screen windows have none.

## State shared between windows

Signals made in a window's view stop when that window closes. Make what several windows use with `Windows::shared`, once:

```rust
let windows = use_windows();
let playlist = windows.shared(|| signal(Vec::<Track>::new()));
```

A new window does not see context provided in the one that opened it, such as `provide_look`; provide it again in its view.

## Keep a window the user asks to close

```rust
let window = use_window();
let asking = signal(false);
window.on_close_requested(move || {
    if unsaved.get_untracked() {
        asking.set(true); // show a dialog
        false
    } else {
        true
    }
});
```

Return false to keep the window, then call `window.close()` once the user answers; `close` does not ask again. There are no native modal windows: use a [dialog](menus-and-dialogs.md).

## File dialogs

Turn on the feature:

```sh
cargo add vitral --features file-dialogs
```

```rust
let files = use_file_dialog();
button("Open…").on_click(move || {
    files
        .clone()
        .title("Open a picture")
        .filter("Pictures", ["png", "jpg"])
        .open_file(move |result| match result {
            Ok(Some(path)) => load(path),
            Ok(None) => {}               // closed without choosing
            Err(error) => report(error), // could not be shown
        });
})
```

There are also `open_files`, `save_file` (with `.file_name(...)`) and `pick_folder`; `.directory(...)` chooses where it starts. The interface keeps running while the dialog is open. The callback runs later on the interface's thread, only if the window is still open; check that the signals it uses are still alive when they belong to a part of the interface that can go away. `save_file` only returns the path: the application writes the file.

Titles and filter names come from the application, in the user's language. On Linux, dialogs come from the XDG desktop portal; where there is none, the dialog may not appear and the answer looks like a cancel.

## Testing

`TestHarness::take_window_commands` returns what the interface asked. Open a window with `ui.open_window(...)`, ask to close one with `request_close`, and answer a file dialog by calling the command's `done`. No real window or dialog is needed.

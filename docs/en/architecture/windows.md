# Windows and File Dialogs

The element tree knows nothing about the system's windows. An interface asks for what it needs, and whoever runs the trees carries it out: `vitral-platform`, or a test.

## The hub

A `WindowHub`, shared by every window of an application, holds:

- one entry per window, with a signal telling whether it is open and its close handler;
- the `WindowCommand`s asked and not yet carried out: open, close, focus, set the title and show a file dialog;
- a scope of its own, for the signals that outlive any window.

`use_windows`, `use_window` and `use_file_dialog` find the hub in the context the tree provides. Outside an application, opening does nothing and a file dialog answers that it is unavailable.

## In the platform

Requests are queued, never carried out inside the event handler that made them: creating a window needs the event loop, and closing one would drop the tree that is running. The loop carries them out before it waits again. A window that cannot open is reported to `App::on_error` and counted as closed. When the user closes a window, `WindowHub::request_close` asks the interface's handler first. The application ends when no window is left and none is waiting to open.

Each window has its own tree, renderer and accessibility adapter. The reactive runtime is shared, so a signal one window changes updates the others. A tree's signals stop when its window closes; state shared between windows is made with `Windows::shared`, in the hub's scope.

There are no native modal windows. Modality is that of [dialogs](controls-and-overlays.md) inside a window.

## File dialogs

With the `file-dialogs` feature, `vitral-platform` shows the system's dialogs with [`rfd`](https://docs.rs/rfd): the Windows and macOS dialogs, and the XDG desktop portal on Linux. The interface's thread never waits. The dialog is created on it, as macOS requires, and waited for on a thread of its own, which sends the answer back to the event loop; no async runtime is needed. The callback is kept on the interface's thread and runs only if the window that asked is still open.

`Ok(None)` means the dialog closed without a choice. `Err` means it could not be shown: without the feature, or if it fails to start or stops unexpectedly. `rfd` does not report why a system dialog failed to appear, for example on a Linux desktop without a portal; such a failure looks like a cancel.

## Tests

`TestHarness` shares a hub with the harnesses of the windows it opens. Nothing happens until the test carries out a command: open the window with `TestHarness::open_window`, report a close with `WindowHub::closed`, or call a dialog's `done` with an answer.

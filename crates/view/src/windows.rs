//! Windows and file dialogs, as an interface asks for them.
//!
//! The tree knows nothing about the system's windows. An interface asks through
//! [`use_windows`], [`use_window`] and [`use_file_dialog`]; the requests wait in a
//! [`WindowHub`], shared by every window of an application, until whoever runs the trees
//! carries them out: the platform layer, or a test.

use crate::{
    builder::{Element, View},
    prop::IntoText,
    prop::Prop,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    fmt,
    path::PathBuf,
    rc::{Rc, Weak},
};
use vitral_core::{Bitmap, Color, Size};
use vitral_reactive::{Scope, Signal, signal, untrack, use_context};

/// How a window opens.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    pub title: String,
    /// Inner size in logical pixels.
    pub size: Size,
    pub min_size: Option<Size>,
    pub resizable: bool,
    /// Whether the operating system draws its title bar and borders around the window.
    pub decorations: bool,
    /// How wide, in logical pixels, the band along the edges of a resizable window without
    /// decorations is where the pointer resizes it, as the system's borders would. Zero
    /// leaves resizing to the application.
    pub resize_border: f32,
    /// Optional RGBA window icon shown in the taskbar, title bar or window switcher.
    pub icon: Option<Bitmap>,
    /// Application identifier for desktop environments (Wayland `app_id` / X11 `WM_CLASS` on Linux).
    pub app_id: Option<String>,
    /// The color behind everything the window draws. Without one, the theme's surface color,
    /// which follows light and dark mode.
    pub background: Option<Color>,
}

impl WindowOptions {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            size: Size::new(800.0, 600.0),
            min_size: None,
            resizable: true,
            decorations: true,
            resize_border: 4.0,
            icon: None,
            app_id: None,
            background: None,
        }
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = Size::new(width, height);
        self
    }

    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.min_size = Some(Size::new(width, height));
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn decorations(mut self, decorations: bool) -> Self {
        self.decorations = decorations;
        self
    }

    pub fn resize_border(mut self, width: f32) -> Self {
        self.resize_border = width.max(0.0);
        self
    }

    pub fn icon(mut self, icon: Bitmap) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn app_id(mut self, app_id: impl Into<String>) -> Self {
        self.app_id = Some(app_id.into());
        self
    }

    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }
}

/// Names a window for as long as the application runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowKey(u64);

/// A kind of file the user may pick, shown by the system's dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFilter {
    /// What the dialog calls it, in the user's language.
    pub name: String,
    /// Extensions without the dot, such as `"png"`.
    pub extensions: Vec<String>,
}

/// What a file dialog asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FileDialogKind {
    OpenFile,
    OpenFiles,
    SaveFile,
    PickFolder,
}

/// A file dialog as it was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDialogRequest {
    pub kind: FileDialogKind,
    /// The system's own title when empty.
    pub title: String,
    pub filters: Vec<FileFilter>,
    /// Where the dialog starts.
    pub directory: Option<PathBuf>,
    /// The name suggested when saving.
    pub file_name: Option<String>,
}

/// Why a file dialog could not be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileDialogError {
    /// This application or build cannot show file dialogs.
    Unavailable,
    /// The system failed to show it.
    Failed(String),
}

impl fmt::Display for FileDialogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileDialogError::Unavailable => f.write_str("file dialogs are not available"),
            FileDialogError::Failed(error) => write!(f, "the file dialog failed: {error}"),
        }
    }
}

impl std::error::Error for FileDialogError {}

/// What the user chose: `Ok(None)` when the dialog was closed without choosing.
pub type FileDialogResult = Result<Option<Vec<PathBuf>>, FileDialogError>;

type CloseHandler = Box<dyn FnMut() -> bool>;

/// Receives the answer of a file dialog. Run it only while the window that asked is open,
/// with its tree not borrowed; dropping it ignores the answer.
pub type FileDialogDone = Box<dyn FnOnce(FileDialogResult)>;

/// Something an interface asked of whoever runs its windows.
#[non_exhaustive]
pub enum WindowCommand {
    /// Open a window showing the view. Report [`WindowHub::closed`] if it cannot open.
    Open {
        window: WindowKey,
        options: WindowOptions,
        view: Box<dyn FnOnce() -> Element>,
    },
    /// Close the window, without asking it. Then report [`WindowHub::closed`].
    Close(WindowKey),
    /// Bring the window to the front.
    Focus(WindowKey),
    SetTitle(WindowKey, String),
    /// Minimize the window to the taskbar or dock.
    Minimize(WindowKey),
    /// Maximize or restore the window.
    SetMaximized(WindowKey, bool),
    /// Cover the whole screen with the window, without borders, or leave full screen.
    SetFullscreen(WindowKey, bool),
    /// Start an interactive window drag (for applications drawing their own title bar).
    DragWindow(WindowKey),
    /// Show a file dialog over the window, and call `done` with the answer.
    FileDialog {
        window: WindowKey,
        request: FileDialogRequest,
        done: FileDialogDone,
    },
}

impl fmt::Debug for WindowCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WindowCommand::Open {
                window, options, ..
            } => write!(f, "Open({window:?}, {options:?})"),
            WindowCommand::Close(window) => write!(f, "Close({window:?})"),
            WindowCommand::Focus(window) => write!(f, "Focus({window:?})"),
            WindowCommand::SetTitle(window, title) => write!(f, "SetTitle({window:?}, {title:?})"),
            WindowCommand::Minimize(window) => write!(f, "Minimize({window:?})"),
            WindowCommand::SetMaximized(window, maximized) => {
                write!(f, "SetMaximized({window:?}, {maximized})")
            }
            WindowCommand::SetFullscreen(window, fullscreen) => {
                write!(f, "SetFullscreen({window:?}, {fullscreen})")
            }
            WindowCommand::DragWindow(window) => write!(f, "DragWindow({window:?})"),
            WindowCommand::FileDialog {
                window, request, ..
            } => write!(f, "FileDialog({window:?}, {request:?})"),
        }
    }
}

struct Entry {
    open: Signal<bool>,
    maximized: Signal<bool>,
    fullscreen: Signal<bool>,
    on_close_requested: Option<CloseHandler>,
}

#[derive(Default)]
struct Registry {
    next: u64,
    windows: HashMap<WindowKey, Entry>,
    commands: Vec<WindowCommand>,
}

struct Hub {
    registry: RefCell<Registry>,
    /// Owns the signals telling whether each window is open, which outlive every window.
    scope: Scope,
}

impl Drop for Hub {
    fn drop(&mut self) {
        // Pending commands and handlers go before the signals they may read.
        let registry = std::mem::take(&mut *self.registry.borrow_mut());
        drop(registry);
        self.scope.dispose();
    }
}

/// The windows of one application and what their interfaces ask for. Clones share it.
/// Applications use [`use_windows`]; this is for what runs the trees.
#[derive(Clone)]
pub struct WindowHub {
    hub: Rc<Hub>,
}

impl Default for WindowHub {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowHub {
    pub fn new() -> Self {
        // A scope of its own, not under whatever is running.
        Self {
            hub: Rc::new(Hub {
                registry: RefCell::default(),
                scope: Scope::detached(),
            }),
        }
    }

    /// A new window, counted as open from now.
    pub fn register(&self) -> WindowKey {
        let (open, maximized, fullscreen) = self
            .hub
            .scope
            .run(|| (signal(true), signal(false), signal(false)));
        let mut registry = self.hub.registry.borrow_mut();
        registry.next += 1;
        let key = WindowKey(registry.next);
        registry.windows.insert(
            key,
            Entry {
                open,
                maximized,
                fullscreen,
                on_close_requested: None,
            },
        );
        key
    }

    /// Updates the reactive maximized state reported by [`WindowHandle::is_maximized`].
    pub fn set_maximized_state(&self, window: WindowKey, maximized: bool) {
        let signal = self
            .hub
            .registry
            .borrow()
            .windows
            .get(&window)
            .map(|entry| entry.maximized);
        if let Some(signal) = signal
            && signal.is_alive()
            && signal.get_untracked() != maximized
        {
            signal.set(maximized);
        }
    }

    /// Updates the reactive full screen state reported by [`WindowHandle::is_fullscreen`].
    pub fn set_fullscreen_state(&self, window: WindowKey, fullscreen: bool) {
        let signal = self
            .hub
            .registry
            .borrow()
            .windows
            .get(&window)
            .map(|entry| entry.fullscreen);
        if let Some(signal) = signal
            && signal.is_alive()
            && signal.get_untracked() != fullscreen
        {
            signal.set(fullscreen);
        }
    }

    /// Takes what was asked since the last call, in order.
    pub fn take_commands(&self) -> Vec<WindowCommand> {
        std::mem::take(&mut self.hub.registry.borrow_mut().commands)
    }

    pub fn has_commands(&self) -> bool {
        !self.hub.registry.borrow().commands.is_empty()
    }

    /// Whether the window is open, or about to be.
    pub fn is_open(&self, window: WindowKey) -> bool {
        self.hub.registry.borrow().windows.contains_key(&window)
    }

    /// The user asked to close the window. Returns whether it may close: the interface's
    /// handler decides, and without one it may. The window's tree must not be borrowed.
    pub fn request_close(&self, window: WindowKey) -> bool {
        let handler = self
            .hub
            .registry
            .borrow_mut()
            .windows
            .get_mut(&window)
            .and_then(|entry| entry.on_close_requested.take());
        let Some(mut handler) = handler else {
            return true;
        };
        let close = untrack(&mut handler);
        if let Some(entry) = self.hub.registry.borrow_mut().windows.get_mut(&window) {
            entry.on_close_requested.get_or_insert(handler);
        }
        close
    }

    /// The window is gone.
    pub fn closed(&self, window: WindowKey) {
        let entry = self.hub.registry.borrow_mut().windows.remove(&window);
        if let Some(entry) = entry {
            if entry.open.is_alive() {
                entry.open.set(false);
            }
            // Dropped with the registry released: it may hold handles to other windows.
            drop(entry.on_close_requested);
        }
    }

    fn push(&self, command: WindowCommand) {
        self.hub.registry.borrow_mut().commands.push(command);
    }

    /// Opens windows of this application from outside a view, such as from a platform
    /// extension.
    pub fn windows(&self) -> Windows {
        Windows {
            hub: Some(self.clone()),
        }
    }

    /// A handle to `window`, from outside a view.
    pub fn window(&self, window: WindowKey) -> WindowHandle {
        self.handle(Some(window))
    }

    fn handle(&self, key: Option<WindowKey>) -> WindowHandle {
        WindowHandle {
            hub: Rc::downgrade(&self.hub),
            key,
        }
    }
}

impl fmt::Debug for WindowHub {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WindowHub")
    }
}

/// The hub and the window an interface is built in.
#[derive(Clone)]
pub(crate) struct WindowContext {
    pub hub: WindowHub,
    pub window: WindowKey,
}

/// A window of the application. Cheap to clone and to move into event handlers.
#[derive(Clone)]
pub struct WindowHandle {
    hub: Weak<Hub>,
    /// `None` outside a window.
    key: Option<WindowKey>,
}

impl fmt::Debug for WindowHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WindowHandle({:?})", self.key)
    }
}

impl WindowHandle {
    fn target(&self) -> Option<(WindowHub, WindowKey)> {
        let hub = WindowHub {
            hub: self.hub.upgrade()?,
        };
        let key = self.key?;
        hub.is_open(key).then_some((hub, key))
    }

    /// Which window it is, if it was opened in an application.
    pub fn key(&self) -> Option<WindowKey> {
        self.key
    }

    /// Whether the window is open, or about to be. Reactive.
    pub fn is_open(&self) -> bool {
        let Some(hub) = self.hub.upgrade() else {
            return false;
        };
        let open = self.key.and_then(|key| {
            let registry = hub.registry.borrow();
            registry.windows.get(&key).map(|entry| entry.open)
        });
        open.is_some_and(|open| open.get())
    }

    /// Closes the window, without asking its [`WindowHandle::on_close_requested`] handler.
    pub fn close(&self) {
        if let Some((hub, key)) = self.target() {
            hub.push(WindowCommand::Close(key));
        }
    }

    /// Brings the window to the front.
    pub fn focus(&self) {
        if let Some((hub, key)) = self.target() {
            hub.push(WindowCommand::Focus(key));
        }
    }

    pub fn set_title(&self, title: impl Into<String>) {
        if let Some((hub, key)) = self.target() {
            hub.push(WindowCommand::SetTitle(key, title.into()));
        }
    }

    /// Whether the window is currently maximized. Reactive.
    pub fn is_maximized(&self) -> bool {
        let Some(hub) = self.hub.upgrade() else {
            return false;
        };
        let maximized = self.key.and_then(|key| {
            let registry = hub.registry.borrow();
            registry.windows.get(&key).map(|entry| entry.maximized)
        });
        maximized.is_some_and(|maximized| maximized.get())
    }

    /// Minimizes the window.
    pub fn minimize(&self) {
        if let Some((hub, key)) = self.target() {
            hub.push(WindowCommand::Minimize(key));
        }
    }

    /// Maximizes (`true`) or restores (`false`) the window.
    pub fn set_maximized(&self, maximized: bool) {
        if let Some((hub, key)) = self.target() {
            hub.push(WindowCommand::SetMaximized(key, maximized));
        }
    }

    /// Toggles between maximized and restored states.
    pub fn toggle_maximized(&self) {
        let current = untrack(|| self.is_maximized());
        self.set_maximized(!current);
    }

    /// Whether the window covers the whole screen. Reactive.
    pub fn is_fullscreen(&self) -> bool {
        let Some(hub) = self.hub.upgrade() else {
            return false;
        };
        let fullscreen = self.key.and_then(|key| {
            let registry = hub.registry.borrow();
            registry.windows.get(&key).map(|entry| entry.fullscreen)
        });
        fullscreen.is_some_and(|fullscreen| fullscreen.get())
    }

    /// Makes the window cover the screen it is on, without borders (`true`), or leaves full
    /// screen (`false`).
    pub fn set_fullscreen(&self, fullscreen: bool) {
        if let Some((hub, key)) = self.target() {
            hub.push(WindowCommand::SetFullscreen(key, fullscreen));
        }
    }

    /// Enters or leaves full screen.
    pub fn toggle_fullscreen(&self) {
        let current = untrack(|| self.is_fullscreen());
        self.set_fullscreen(!current);
    }

    /// Begins dragging the window with the pointer (for custom title bars).
    pub fn drag_window(&self) {
        if let Some((hub, key)) = self.target() {
            hub.push(WindowCommand::DragWindow(key));
        }
    }

    /// Asks `handler` whether the window may close when the user asks to close it. While it
    /// returns false the window stays, so it can first show a question, and close with
    /// [`WindowHandle::close`] once answered. A window has one handler; setting another
    /// replaces it. The handler must only use what lives as long as the window.
    pub fn on_close_requested(&self, handler: impl FnMut() -> bool + 'static) {
        let Some((hub, key)) = self.target() else {
            return;
        };
        let old = hub
            .hub
            .registry
            .borrow_mut()
            .windows
            .get_mut(&key)
            .and_then(|entry| entry.on_close_requested.replace(Box::new(handler)));
        drop(old);
    }
}

/// Opens windows. Get one with [`use_windows`].
#[derive(Clone)]
pub struct Windows {
    hub: Option<WindowHub>,
}

impl Windows {
    /// Opens a window showing the view `view` builds, which runs once, as the window
    /// opens, after the current event. A window that cannot open is reported to the
    /// application's error hook, and the handle then says it is not open.
    ///
    /// The new window is separate: it does not see the context provided in this one, and
    /// signals made in this window's view stop when this window closes. Make what both
    /// windows use with [`Windows::shared`].
    pub fn open<V: View + 'static>(
        &self,
        options: WindowOptions,
        view: impl FnOnce() -> V + 'static,
    ) -> WindowHandle {
        let Some(hub) = &self.hub else {
            return WindowHandle {
                hub: Weak::new(),
                key: None,
            };
        };
        let window = hub.register();
        hub.push(WindowCommand::Open {
            window,
            options,
            view: Box::new(move || view().into_element()),
        });
        hub.handle(Some(window))
    }

    /// Runs `make`, so that the signals and memos it creates live as long as the
    /// application instead of this window, for state several windows share. They are never
    /// freed before the application ends, so make them once, not for each window.
    pub fn shared<T>(&self, make: impl FnOnce() -> T) -> T {
        match &self.hub {
            Some(hub) => hub.hub.scope.run(make),
            None => make(),
        }
    }
}

/// Opens other windows. Call it in a view function and move the result into event
/// handlers. Outside an application, opening does nothing.
///
/// ```
/// use vitral_view::{WindowOptions, container, text, use_windows};
///
/// let windows = use_windows();
/// let button = container("About").on_click(move |_| {
///     windows.open(WindowOptions::new("About"), || text("Version 1"));
/// });
/// ```
pub fn use_windows() -> Windows {
    Windows {
        hub: use_context::<WindowContext>().map(|context| context.hub),
    }
}

/// The window the interface being built is shown in.
pub fn use_window() -> WindowHandle {
    match use_context::<WindowContext>() {
        Some(context) => context.hub.handle(Some(context.window)),
        None => WindowHandle {
            hub: Weak::new(),
            key: None,
        },
    }
}

/// A file dialog being set up. Get one with [`use_file_dialog`].
///
/// ```
/// use vitral_view::{container, use_file_dialog};
///
/// let dialog = use_file_dialog();
/// let button = container("Open").on_click(move |_| {
///     dialog
///         .clone()
///         .title("Open a picture")
///         .filter("Pictures", ["png", "jpg"])
///         .open_file(|result| match result {
///             Ok(Some(path)) => println!("{}", path.display()),
///             Ok(None) => {}
///             Err(error) => eprintln!("{error}"),
///         });
/// });
/// ```
#[derive(Clone)]
#[must_use = "a file dialog does nothing until it is shown"]
pub struct FileDialog {
    window: WindowHandle,
    request: FileDialogRequest,
}

impl FileDialog {
    /// The dialog's title, in the user's language.
    pub fn title(mut self, title: impl IntoText) -> Self {
        self.request.title = match title.into_text() {
            Prop::Static(title) => title,
            Prop::Dynamic(title) => untrack(title),
        };
        self
    }

    /// Adds a kind of file to choose from.
    pub fn filter<S: Into<String>>(
        mut self,
        name: impl Into<String>,
        extensions: impl IntoIterator<Item = S>,
    ) -> Self {
        self.request.filters.push(FileFilter {
            name: name.into(),
            extensions: extensions.into_iter().map(Into::into).collect(),
        });
        self
    }

    /// Where the dialog starts.
    pub fn directory(mut self, directory: impl Into<PathBuf>) -> Self {
        self.request.directory = Some(directory.into());
        self
    }

    /// The name suggested when saving.
    pub fn file_name(mut self, name: impl Into<String>) -> Self {
        self.request.file_name = Some(name.into());
        self
    }

    fn show(mut self, kind: FileDialogKind, done: FileDialogDone) {
        self.request.kind = kind;
        match self.window.target() {
            Some((hub, window)) => hub.push(WindowCommand::FileDialog {
                window,
                request: self.request,
                done,
            }),
            None => done(Err(FileDialogError::Unavailable)),
        }
    }

    fn show_one(
        self,
        kind: FileDialogKind,
        done: impl FnOnce(Result<Option<PathBuf>, FileDialogError>) + 'static,
    ) {
        self.show(
            kind,
            Box::new(move |result| {
                done(result.map(|paths| paths.and_then(|paths| paths.into_iter().next())));
            }),
        );
    }

    /// Asks for one file to open. `done` runs later, on the interface's thread, unless the
    /// window closes first. It must check that what it uses still exists.
    pub fn open_file(self, done: impl FnOnce(Result<Option<PathBuf>, FileDialogError>) + 'static) {
        self.show_one(FileDialogKind::OpenFile, done);
    }

    /// Asks for one or more files to open, as [`FileDialog::open_file`] does.
    pub fn open_files(self, done: impl FnOnce(FileDialogResult) + 'static) {
        self.show(FileDialogKind::OpenFiles, Box::new(done));
    }

    /// Asks where to save, as [`FileDialog::open_file`] does. Nothing is written: the
    /// application writes the file.
    pub fn save_file(self, done: impl FnOnce(Result<Option<PathBuf>, FileDialogError>) + 'static) {
        self.show_one(FileDialogKind::SaveFile, done);
    }

    /// Asks for a folder, as [`FileDialog::open_file`] does.
    pub fn pick_folder(
        self,
        done: impl FnOnce(Result<Option<PathBuf>, FileDialogError>) + 'static,
    ) {
        self.show_one(FileDialogKind::PickFolder, done);
    }
}

/// A file dialog over the window being built. Call it in a view function and clone the
/// result into the handlers that show it.
pub fn use_file_dialog() -> FileDialog {
    FileDialog {
        window: use_window(),
        request: FileDialogRequest {
            kind: FileDialogKind::OpenFile,
            title: String::new(),
            filters: Vec::new(),
            directory: None,
            file_name: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_options_configure_decorations_icon_and_app_id() {
        let icon = Bitmap::from_rgba8(2, 2, vec![255; 16]).unwrap();
        let options = WindowOptions::new("Studio")
            .decorations(false)
            .icon(icon.clone())
            .app_id("dev.example.studio");
        assert!(!options.decorations);
        assert_eq!(options.icon, Some(icon));
        assert_eq!(options.app_id.as_deref(), Some("dev.example.studio"));
    }

    #[test]
    fn window_handle_emits_minimize_maximize_and_drag_commands() {
        let hub = WindowHub::new();
        let key = hub.register();
        let handle = hub.window(key);

        assert!(!handle.is_maximized());
        handle.minimize();
        handle.toggle_maximized();
        handle.drag_window();

        let commands = hub.take_commands();
        assert_eq!(commands.len(), 3);
        assert!(matches!(commands[0], WindowCommand::Minimize(k) if k == key));
        assert!(matches!(commands[1], WindowCommand::SetMaximized(k, true) if k == key));
        assert!(matches!(commands[2], WindowCommand::DragWindow(k) if k == key));

        hub.set_maximized_state(key, true);
        assert!(handle.is_maximized());
        handle.toggle_maximized();
        let next = hub.take_commands();
        assert!(matches!(
            next.as_slice(),
            [WindowCommand::SetMaximized(k, false)] if *k == key
        ));
    }

    #[test]
    fn full_screen_is_asked_for_and_reported_back() {
        let hub = WindowHub::new();
        let key = hub.register();
        let handle = hub.window(key);

        assert!(!handle.is_fullscreen());
        handle.toggle_fullscreen();
        assert!(matches!(
            hub.take_commands().as_slice(),
            [WindowCommand::SetFullscreen(k, true)] if *k == key
        ));
        // Only what the window reports changes the state.
        assert!(!handle.is_fullscreen());
        hub.set_fullscreen_state(key, true);
        assert!(handle.is_fullscreen());
        handle.toggle_fullscreen();
        assert!(matches!(
            hub.take_commands().as_slice(),
            [WindowCommand::SetFullscreen(k, false)] if *k == key
        ));
    }
}

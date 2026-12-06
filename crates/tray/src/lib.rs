//! System tray icons for the Vitral UI framework: an icon in the notification area on
//! Windows, the menu bar on macOS and the status area on Linux, with a tooltip and a menu.
//!
//! Add a [`TrayExtension`] to the application, then change the icon from any view through
//! [`use_tray`]:
//!
//! ```no_run
//! use vitral_core::Bitmap;
//! use vitral_platform::{App, WindowOptions};
//! use vitral_tray::{Tray, TrayEvent, TrayExtension, TrayMenu};
//! use vitral_view::text;
//!
//! let icon = Bitmap::from_rgba8(16, 16, vec![255; 16 * 16 * 4]).unwrap();
//! let tray = Tray::new(icon)
//!     .tooltip("Backup")
//!     .menu(TrayMenu::new().item("open", "Open").separator().item("quit", "Quit"));
//! App::new()
//!     .extension(TrayExtension::new(tray).keep_running().on_event(|event, cx| {
//!         if matches!(event, TrayEvent::Item { id, .. } if id == "quit") {
//!             cx.exit();
//!         }
//!     }))
//!     .window(WindowOptions::new("Backup"), || text("Up to date"))
//!     .run()
//!     .unwrap();
//! ```
//!
//! Every label and tooltip comes from the application. On Linux the icon uses the
//! StatusNotifierItem protocol, which KDE, Xfce, Cinnamon, Budgie and GNOME with the
//! AppIndicator extension show; where nothing hosts it, the tray is reported unavailable.

mod backend;
mod menu;

pub use menu::{TrayItem, TrayMenu};

use std::{cell::RefCell, fmt, rc::Rc, sync::Arc};
use vitral_core::Bitmap;
use vitral_platform::{ExtensionCx, PlatformExtension, WindowAccess};
use vitral_view::{Services, use_service};

/// What a tray icon shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Tray {
    pub icon: Bitmap,
    pub tooltip: String,
    pub menu: TrayMenu,
    pub visible: bool,
}

impl Tray {
    /// A visible icon, without a tooltip or menu. Square icons of 32 by 32 pixels or more
    /// look sharp on every system; they are scaled to fit.
    pub fn new(icon: Bitmap) -> Self {
        Self {
            icon,
            tooltip: String::new(),
            menu: TrayMenu::new(),
            visible: true,
        }
    }

    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = tooltip.into();
        self
    }

    #[must_use]
    pub fn menu(mut self, menu: TrayMenu) -> Self {
        self.menu = menu;
        self
    }

    /// Starts hidden; show it later with [`TrayHandle::set_visible`].
    #[must_use]
    pub fn hidden(mut self) -> Self {
        self.visible = false;
        self
    }
}

/// What the user did with the tray icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// The icon itself was clicked: with the primary button on Windows and Linux, or on
    /// macOS when it has no menu.
    Activated,
    /// A menu entry was chosen. For an entry with a check mark, `checked` is the state the
    /// user asked for; the entry changes only when the application sets it.
    Item { id: String, checked: Option<bool> },
}

/// Why the tray icon cannot be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayError {
    /// The system has nowhere to show it, such as a Linux desktop without a
    /// StatusNotifierItem host.
    Unavailable(String),
    /// The system refused to create or change it.
    Failed(String),
}

impl fmt::Display for TrayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrayError::Unavailable(reason) => write!(f, "the system tray is unavailable: {reason}"),
            TrayError::Failed(reason) => write!(f, "the tray icon failed: {reason}"),
        }
    }
}

impl std::error::Error for TrayError {}

type Listener = Rc<dyn Fn(&TrayEvent)>;

struct State {
    tray: Tray,
    revision: u64,
    available: bool,
    listeners: Vec<(u64, Listener)>,
    next_listener: u64,
}

/// Changes the tray icon and hears what the user does with it. Get it in a view with
/// [`use_tray`]; clones share the icon.
#[derive(Clone)]
pub struct TrayHandle {
    state: Rc<RefCell<State>>,
}

impl TrayHandle {
    /// A handle not attached to the system, as [`TrayExtension`] makes one, or a stand-in in
    /// tests, provided with `HarnessOptions::service`.
    pub fn new(tray: Tray) -> Self {
        Self {
            state: Rc::new(RefCell::new(State {
                tray,
                revision: 0,
                available: false,
                listeners: Vec::new(),
                next_listener: 0,
            })),
        }
    }

    /// What the icon shows now.
    pub fn tray(&self) -> Tray {
        self.state.borrow().tray.clone()
    }

    /// Whether the icon is on screen: created by the system and not hidden.
    pub fn is_shown(&self) -> bool {
        let state = self.state.borrow();
        state.available && state.tray.visible
    }

    /// Increases with every change, so the system copy is updated only when needed.
    pub fn revision(&self) -> u64 {
        self.state.borrow().revision
    }

    fn change(&self, change: impl FnOnce(&mut Tray)) {
        let mut state = self.state.borrow_mut();
        let before = state.tray.clone();
        change(&mut state.tray);
        if state.tray != before {
            state.revision += 1;
        }
    }

    pub fn set_icon(&self, icon: Bitmap) {
        self.change(|tray| tray.icon = icon);
    }

    pub fn set_tooltip(&self, tooltip: impl Into<String>) {
        let tooltip = tooltip.into();
        self.change(|tray| tray.tooltip = tooltip);
    }

    pub fn set_menu(&self, menu: TrayMenu) {
        self.change(|tray| tray.menu = menu);
    }

    /// Shows or hides the icon without forgetting it.
    pub fn set_visible(&self, visible: bool) {
        self.change(|tray| tray.visible = visible);
    }

    /// Sets the check mark of the entry `id`. Returns whether such an entry exists.
    pub fn set_checked(&self, id: &str, value: bool) -> bool {
        let mut found = false;
        self.change(|tray| {
            found = tray.menu.update(id, |item| {
                if let TrayItem::Check { checked, .. } = item {
                    *checked = value;
                }
            });
        });
        found
    }

    /// Enables or disables the entry `id`. Returns whether such an entry exists.
    pub fn set_enabled(&self, id: &str, value: bool) -> bool {
        let mut found = false;
        self.change(|tray| {
            found = tray
                .menu
                .update(id, |item| *item = item.clone().enabled(value));
        });
        found
    }

    /// Calls `listener` for everything the user does with the icon. Inside a view the
    /// listener is removed when the view goes away, such as when its window closes.
    pub fn on_event(&self, listener: impl Fn(&TrayEvent) + 'static) {
        let id = {
            let mut state = self.state.borrow_mut();
            state.next_listener += 1;
            let id = state.next_listener;
            state.listeners.push((id, Rc::new(listener)));
            id
        };
        if vitral_reactive::current_scope().is_some() {
            let weak = Rc::downgrade(&self.state);
            vitral_reactive::on_cleanup(move || {
                if let Some(state) = weak.upgrade() {
                    state
                        .borrow_mut()
                        .listeners
                        .retain(|(other, _)| *other != id);
                }
            });
        }
    }

    /// Gives `event` to the listeners, as if the user had done it. The extension calls it
    /// for real events; tests call it to act as the user.
    pub fn dispatch(&self, event: &TrayEvent) {
        let listeners: Vec<Listener> = self
            .state
            .borrow()
            .listeners
            .iter()
            .map(|(_, listener)| listener.clone())
            .collect();
        for listener in listeners {
            listener(event);
        }
    }

    fn set_available(&self, available: bool) {
        self.state.borrow_mut().available = available;
    }
}

impl fmt::Debug for TrayHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state.borrow();
        f.debug_struct("TrayHandle")
            .field("tray", &state.tray)
            .field("available", &state.available)
            .finish_non_exhaustive()
    }
}

/// The tray icon of the application, when a [`TrayExtension`] was added (or a stand-in was
/// provided in a test). Call it in a view and move the handle into event handlers.
pub fn use_tray() -> Option<TrayHandle> {
    use_service::<TrayHandle>().map(|handle| (*handle).clone())
}

type AppHandler = Box<dyn FnMut(&TrayEvent, &mut ExtensionCx)>;

/// Puts a [`Tray`] on screen for the life of the application. Add it with
/// [`App::extension`](vitral_platform::App::extension).
pub struct TrayExtension {
    handle: TrayHandle,
    backend: Option<Box<dyn backend::Backend>>,
    applied: Option<u64>,
    on_event: Option<AppHandler>,
    keep_running: bool,
}

impl TrayExtension {
    pub fn new(tray: Tray) -> Self {
        Self {
            handle: TrayHandle::new(tray),
            backend: None,
            applied: None,
            on_event: None,
            keep_running: false,
        }
    }

    /// The handle views get from [`use_tray`].
    pub fn handle(&self) -> TrayHandle {
        self.handle.clone()
    }

    /// Calls `handler` for every event, before the listeners of views, with access to the
    /// application: open or focus a window with [`ExtensionCx::app_windows`], or quit with
    /// [`ExtensionCx::exit`]. It runs even when no window is open.
    #[must_use]
    pub fn on_event(mut self, handler: impl FnMut(&TrayEvent, &mut ExtensionCx) + 'static) -> Self {
        self.on_event = Some(Box::new(handler));
        self
    }

    /// Keeps the application running after its last window closes, while the icon exists,
    /// so it can open a window again. Quit with [`ExtensionCx::exit`].
    #[must_use]
    pub fn keep_running(mut self) -> Self {
        self.keep_running = true;
        self
    }

    fn apply(&mut self, cx: &mut ExtensionCx) {
        let revision = self.handle.revision();
        if self.applied == Some(revision) {
            return;
        }
        let Some(backend) = &mut self.backend else {
            return;
        };
        self.applied = Some(revision);
        if let Err(error) = backend.apply(&self.handle.tray()) {
            cx.report(error.to_string());
        }
    }
}

impl PlatformExtension for TrayExtension {
    fn started(&mut self, cx: &mut ExtensionCx) {
        let proxy = cx.proxy();
        let sink: backend::Sink = Arc::new(move |event| {
            proxy.send(event);
        });
        match backend::create(sink) {
            Ok(backend) => {
                self.backend = Some(backend);
                self.handle.set_available(true);
                self.apply(cx);
            }
            Err(error) => cx.report(error.to_string()),
        }
    }

    fn services(&mut self, _window: &WindowAccess, services: &mut Services) {
        services.insert(Rc::new(self.handle.clone()));
    }

    fn message(&mut self, message: Box<dyn std::any::Any + Send>, cx: &mut ExtensionCx) {
        let Ok(event) = message.downcast::<TrayEvent>() else {
            return;
        };
        if let Some(handler) = &mut self.on_event {
            handler(&event, cx);
        }
        self.handle.dispatch(&event);
        self.apply(cx);
    }

    fn about_to_wait(&mut self, cx: &mut ExtensionCx) {
        self.apply(cx);
    }

    fn keeps_running(&self) -> bool {
        self.keep_running && self.backend.is_some()
    }

    fn exiting(&mut self) {
        self.backend = None;
        self.handle.set_available(false);
    }
}

impl fmt::Debug for TrayExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TrayExtension")
            .field("handle", &self.handle)
            .field("keep_running", &self.keep_running)
            .finish_non_exhaustive()
    }
}

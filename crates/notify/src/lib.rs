//! System notifications for the Vitral UI framework: toasts on Windows, the notification
//! center on macOS and desktop notifications on Linux, with buttons the user can press.
//!
//! Add a [`NotifyExtension`] to the application, then show notifications from any view
//! through [`use_notifier`]:
//!
//! ```no_run
//! use vitral_notify::{AppIdentity, Notification, NotifyExtension, use_notifier};
//! use vitral_platform::{App, WindowOptions};
//! use vitral_view::container;
//!
//! App::new()
//!     .extension(NotifyExtension::new(AppIdentity::new("Backup", "com.example.backup")))
//!     .window(WindowOptions::new("Backup"), || {
//!         let notifier = use_notifier().expect("the extension provides it");
//!         container("Back up now").on_click(move |_| {
//!             let _ = notifier.show(
//!                 &Notification::new("Backup finished")
//!                     .body("128 files are safe.")
//!                     .action("open", "Show files"),
//!             );
//!         })
//!     })
//!     .run()
//!     .unwrap();
//! ```
//!
//! Every text comes from the application. Each system has its own rules:
//!
//! - **Windows** shows toasts for an AppUserModelID. Installed applications register it with
//!   their Start menu shortcut; otherwise the extension registers it for the current user,
//!   with the application's name, the first time it runs.
//! - **macOS** allows notifications only to applications in a bundle, and asks the user once.
//!   Outside a bundle, such as with `cargo run`, notifications are unavailable.
//! - **Linux** uses the desktop's notification server, or the desktop portal inside a
//!   Flatpak sandbox.

mod backend;

use std::{cell::RefCell, fmt, rc::Rc, sync::Arc};
use vitral_core::Bitmap;
use vitral_platform::{ExtensionCx, PlatformExtension, WindowAccess};
use vitral_view::{Services, use_service};

/// Who sends the notifications, as the system shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppIdentity {
    /// The application's name, as people know it.
    pub name: String,
    /// A reverse domain name that identifies the application, such as `com.example.app`.
    /// Used as the AppUserModelID on Windows.
    pub id: String,
}

impl AppIdentity {
    pub fn new(name: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            id: id.into(),
        }
    }
}

/// How much a notification should interrupt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Urgency {
    Low,
    #[default]
    Normal,
    /// Stays on screen until the user dismisses it, where the system allows.
    Critical,
}

/// A button on a notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationAction {
    /// What [`NotificationEvent::Action`] reports when it is pressed.
    pub id: String,
    pub label: String,
}

/// A message to show outside the application's windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Notification {
    pub title: String,
    pub body: String,
    /// A picture shown with the message where the system supports one (Linux). Windows and
    /// macOS show the application's icon.
    pub icon: Option<Bitmap>,
    pub actions: Vec<NotificationAction>,
    pub urgency: Urgency,
    /// Shows it without a sound.
    pub silent: bool,
}

impl Notification {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: String::new(),
            icon: None,
            actions: Vec::new(),
            urgency: Urgency::Normal,
            silent: false,
        }
    }

    #[must_use]
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: Bitmap) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Adds a button. Systems show up to three to five; extra ones may be left out.
    #[must_use]
    pub fn action(mut self, id: impl Into<String>, label: impl Into<String>) -> Self {
        self.actions.push(NotificationAction {
            id: id.into(),
            label: label.into(),
        });
        self
    }

    #[must_use]
    pub fn urgency(mut self, urgency: Urgency) -> Self {
        self.urgency = urgency;
        self
    }

    #[must_use]
    pub fn silent(mut self) -> Self {
        self.silent = true;
        self
    }
}

/// Identifies a notification shown by this application while it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NotificationId(pub u64);

/// What the user did with a notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotificationEvent {
    /// The notification itself was clicked.
    Clicked(NotificationId),
    /// One of its buttons was pressed.
    Action {
        notification: NotificationId,
        action: String,
    },
    /// It was closed without a choice, by the user or because it expired.
    Dismissed(NotificationId),
}

impl NotificationEvent {
    /// The notification the event is about.
    pub fn notification(&self) -> NotificationId {
        match self {
            NotificationEvent::Clicked(id) | NotificationEvent::Dismissed(id) => *id,
            NotificationEvent::Action { notification, .. } => *notification,
        }
    }
}

/// Why a notification could not be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotifyError {
    /// The system cannot show notifications for this application, such as on macOS outside
    /// an application bundle, or with no notification server on Linux.
    Unavailable(String),
    /// The user turned notifications off for this application.
    Denied,
    /// The system refused this notification.
    Failed(String),
}

impl fmt::Display for NotifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotifyError::Unavailable(reason) => {
                write!(f, "notifications are unavailable: {reason}")
            }
            NotifyError::Denied => f.write_str("notifications are turned off for this application"),
            NotifyError::Failed(reason) => write!(f, "the notification failed: {reason}"),
        }
    }
}

impl std::error::Error for NotifyError {}

type Listener = Rc<dyn Fn(&NotificationEvent)>;

enum Delivery {
    /// Not started yet, or the system could not be reached.
    None(Option<NotifyError>),
    System(Box<dyn backend::Backend>),
    /// Keeps what was shown, for tests.
    Memory(Vec<(NotificationId, Notification)>),
}

struct State {
    delivery: Delivery,
    next: u64,
    listeners: Vec<(u64, Listener)>,
    next_listener: u64,
}

/// Shows notifications and hears what the user does with them. Get it in a view with
/// [`use_notifier`]; clones share it.
#[derive(Clone)]
pub struct Notifier {
    state: Rc<RefCell<State>>,
}

impl Notifier {
    fn with(delivery: Delivery) -> Self {
        Self {
            state: Rc::new(RefCell::new(State {
                delivery,
                next: 0,
                listeners: Vec::new(),
                next_listener: 0,
            })),
        }
    }

    /// A notifier that shows nothing and keeps what it was asked to show, as a stand-in in
    /// tests, provided with `HarnessOptions::service`. Read it back with
    /// [`Notifier::shown`].
    pub fn memory() -> Self {
        Self::with(Delivery::Memory(Vec::new()))
    }

    /// Shows `notification`.
    pub fn show(&self, notification: &Notification) -> Result<NotificationId, NotifyError> {
        let mut state = self.state.borrow_mut();
        state.next += 1;
        let id = NotificationId(state.next);
        match &mut state.delivery {
            Delivery::None(error) => Err(error.clone().unwrap_or_else(|| {
                NotifyError::Unavailable("the notification extension has not started".into())
            })),
            Delivery::System(backend) => backend.show(id, notification).map(|()| id),
            Delivery::Memory(shown) => {
                shown.push((id, notification.clone()));
                Ok(id)
            }
        }
    }

    /// Removes a notification from the screen and the system's list, if it is still there.
    pub fn close(&self, id: NotificationId) {
        match &mut self.state.borrow_mut().delivery {
            Delivery::System(backend) => backend.close(id),
            Delivery::Memory(shown) => shown.retain(|(shown, _)| *shown != id),
            Delivery::None(_) => {}
        }
    }

    /// Whether notifications can be shown at all.
    pub fn is_available(&self) -> bool {
        !matches!(self.state.borrow().delivery, Delivery::None(_))
    }

    /// For a [`Notifier::memory`] stand-in, what was shown and not closed, oldest first.
    pub fn shown(&self) -> Vec<(NotificationId, Notification)> {
        match &self.state.borrow().delivery {
            Delivery::Memory(shown) => shown.clone(),
            _ => Vec::new(),
        }
    }

    /// Calls `listener` for everything the user does with this application's notifications.
    /// Inside a view the listener is removed when the view goes away.
    pub fn on_event(&self, listener: impl Fn(&NotificationEvent) + 'static) {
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
    pub fn dispatch(&self, event: &NotificationEvent) {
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
}

impl fmt::Debug for Notifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Notifier")
            .field("available", &self.is_available())
            .finish_non_exhaustive()
    }
}

/// The application's notifier, when a [`NotifyExtension`] was added (or a stand-in was
/// provided in a test). Call it in a view and move the notifier into event handlers.
pub fn use_notifier() -> Option<Notifier> {
    use_service::<Notifier>().map(|notifier| (*notifier).clone())
}

type AppHandler = Box<dyn FnMut(&NotificationEvent, &mut ExtensionCx)>;

/// Connects the application to the system's notifications. Add it with
/// [`App::extension`](vitral_platform::App::extension).
pub struct NotifyExtension {
    identity: AppIdentity,
    notifier: Notifier,
    on_event: Option<AppHandler>,
}

impl NotifyExtension {
    pub fn new(identity: AppIdentity) -> Self {
        Self {
            identity,
            notifier: Notifier::with(Delivery::None(None)),
            on_event: None,
        }
    }

    /// The notifier views get from [`use_notifier`].
    pub fn notifier(&self) -> Notifier {
        self.notifier.clone()
    }

    /// Calls `handler` for every event, before the listeners of views, with access to the
    /// application, for example to open a window when a notification is clicked while none
    /// is open.
    #[must_use]
    pub fn on_event(
        mut self,
        handler: impl FnMut(&NotificationEvent, &mut ExtensionCx) + 'static,
    ) -> Self {
        self.on_event = Some(Box::new(handler));
        self
    }
}

impl PlatformExtension for NotifyExtension {
    fn started(&mut self, cx: &mut ExtensionCx) {
        let proxy = cx.proxy();
        let sink: backend::Sink = Arc::new(move |event| {
            proxy.send(event);
        });
        let delivery = match backend::create(&self.identity, sink) {
            Ok(backend) => Delivery::System(backend),
            Err(error) => {
                cx.report(error.to_string());
                Delivery::None(Some(error))
            }
        };
        self.notifier.state.borrow_mut().delivery = delivery;
    }

    fn services(&mut self, _window: &WindowAccess, services: &mut Services) {
        services.insert(Rc::new(self.notifier.clone()));
    }

    fn message(&mut self, message: Box<dyn std::any::Any + Send>, cx: &mut ExtensionCx) {
        let Ok(event) = message.downcast::<NotificationEvent>() else {
            return;
        };
        if let Some(handler) = &mut self.on_event {
            handler(&event, cx);
        }
        self.notifier.dispatch(&event);
    }

    fn exiting(&mut self) {
        self.notifier.state.borrow_mut().delivery = Delivery::None(None);
    }
}

impl fmt::Debug for NotifyExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NotifyExtension")
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}

//! Notifications on Linux: the desktop's notification server
//! (`org.freedesktop.Notifications`), or the desktop portal inside a Flatpak sandbox. Their
//! signals are read on threads of their own.

use super::{Backend, Sink};
use crate::{AppIdentity, Notification, NotificationEvent, NotificationId, NotifyError, Urgency};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{StructureBuilder, Value},
};

const SERVER: &str = "org.freedesktop.Notifications";
const SERVER_PATH: &str = "/org/freedesktop/Notifications";
const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_INTERFACE: &str = "org.freedesktop.portal.Notification";
/// The action servers report for a click on the notification itself.
const DEFAULT_ACTION: &str = "default";
/// The same for the portal, where action names are the application's own.
const PORTAL_DEFAULT_ACTION: &str = "vitral-default";

pub(crate) fn create(identity: &AppIdentity, sink: Sink) -> Result<Box<dyn Backend>, NotifyError> {
    let connection =
        Connection::session().map_err(|error| NotifyError::Unavailable(error.to_string()))?;
    if std::path::Path::new("/.flatpak-info").exists() {
        return Ok(Box::new(Portal::new(connection, sink)?));
    }
    Ok(Box::new(Server::new(connection, identity, sink)?))
}

fn failed(error: zbus::Error) -> NotifyError {
    NotifyError::Failed(error.to_string())
}

#[derive(Default)]
struct Ids {
    /// The server's number for each notification shown.
    shown: HashMap<u32, NotificationId>,
    /// Notifications whose action was already reported, so their closing is not reported as
    /// a dismissal too.
    acted: HashSet<u32>,
}

struct Server {
    proxy: Proxy<'static>,
    app_name: String,
    desktop_entry: String,
    actions: bool,
    ids: Arc<Mutex<Ids>>,
}

impl Server {
    fn new(
        connection: Connection,
        identity: &AppIdentity,
        sink: Sink,
    ) -> Result<Self, NotifyError> {
        let unavailable = |error: zbus::Error| NotifyError::Unavailable(error.to_string());
        let proxy = Proxy::new(&connection, SERVER, SERVER_PATH, SERVER).map_err(unavailable)?;
        let capabilities: Vec<String> = proxy.call("GetCapabilities", &()).map_err(|error| {
            NotifyError::Unavailable(format!("no notification server is running ({error})"))
        })?;
        let ids = Arc::new(Mutex::new(Ids::default()));
        listen_to_server(&proxy, ids.clone(), sink)?;
        Ok(Self {
            proxy,
            app_name: identity.name.clone(),
            desktop_entry: identity.id.clone(),
            actions: capabilities
                .iter()
                .any(|capability| capability == "actions"),
            ids,
        })
    }
}

/// Reads the server's signals on two threads and reports what they mean.
fn listen_to_server(
    proxy: &Proxy<'static>,
    ids: Arc<Mutex<Ids>>,
    sink: Sink,
) -> Result<(), NotifyError> {
    let invoked = proxy
        .receive_signal("ActionInvoked")
        .map_err(|error| NotifyError::Unavailable(error.to_string()))?;
    let closed = proxy
        .receive_signal("NotificationClosed")
        .map_err(|error| NotifyError::Unavailable(error.to_string()))?;
    let (action_ids, action_sink) = (ids.clone(), sink.clone());
    std::thread::Builder::new()
        .name("vitral-notify-actions".into())
        .spawn(move || {
            for message in invoked {
                let Ok((server_id, action)) = message.body().deserialize::<(u32, String)>() else {
                    continue;
                };
                let event = {
                    let Ok(mut ids) = action_ids.lock() else {
                        return;
                    };
                    let Some(&id) = ids.shown.get(&server_id) else {
                        continue;
                    };
                    ids.acted.insert(server_id);
                    action_event(id, &action, DEFAULT_ACTION)
                };
                action_sink(event);
            }
        })
        .map_err(|error| NotifyError::Unavailable(error.to_string()))?;
    std::thread::Builder::new()
        .name("vitral-notify-closed".into())
        .spawn(move || {
            for message in closed {
                let Ok((server_id, reason)) = message.body().deserialize::<(u32, u32)>() else {
                    continue;
                };
                let event = {
                    let Ok(mut ids) = ids.lock() else { return };
                    let Some(id) = ids.shown.remove(&server_id) else {
                        continue;
                    };
                    let acted = ids.acted.remove(&server_id);
                    // 1: expired, 2: dismissed by the user, 3: closed by the application.
                    (!acted && matches!(reason, 1 | 2)).then_some(NotificationEvent::Dismissed(id))
                };
                if let Some(event) = event {
                    sink(event);
                }
            }
        })
        .map_err(|error| NotifyError::Unavailable(error.to_string()))?;
    Ok(())
}

/// The event for `action` on notification `id`, where `default` names a click on it.
pub(crate) fn action_event(id: NotificationId, action: &str, default: &str) -> NotificationEvent {
    if action == default {
        NotificationEvent::Clicked(id)
    } else {
        NotificationEvent::Action {
            notification: id,
            action: action.to_owned(),
        }
    }
}

/// The `image-data` hint: width, height, bytes per row, alpha, bits per sample, samples and
/// the RGBA pixels.
fn image_hint(icon: &vitral_core::Bitmap) -> Option<Value<'static>> {
    StructureBuilder::new()
        .add_field(icon.width() as i32)
        .add_field(icon.height() as i32)
        .add_field((icon.width() * 4) as i32)
        .add_field(true)
        .add_field(8i32)
        .add_field(4i32)
        .add_field(icon.pixels().to_vec())
        .build()
        .ok()
        .map(Value::from)
}

/// The hints the server gets with `notification`.
pub(crate) fn hints(
    notification: &Notification,
    desktop_entry: &str,
) -> HashMap<String, Value<'static>> {
    let mut hints = HashMap::new();
    let urgency: u8 = match notification.urgency {
        Urgency::Low => 0,
        Urgency::Normal => 1,
        Urgency::Critical => 2,
    };
    hints.insert("urgency".to_owned(), Value::from(urgency));
    if notification.silent {
        hints.insert("suppress-sound".to_owned(), Value::from(true));
    }
    if !desktop_entry.is_empty() {
        hints.insert(
            "desktop-entry".to_owned(),
            Value::from(desktop_entry.to_owned()),
        );
    }
    if let Some(image) = notification.icon.as_ref().and_then(image_hint) {
        hints.insert("image-data".to_owned(), image);
    }
    hints
}

impl Backend for Server {
    fn show(&mut self, id: NotificationId, notification: &Notification) -> Result<(), NotifyError> {
        let mut actions: Vec<&str> = Vec::new();
        if self.actions {
            actions.extend([DEFAULT_ACTION, ""]);
            for action in &notification.actions {
                actions.extend([action.id.as_str(), action.label.as_str()]);
            }
        }
        let hints = hints(notification, &self.desktop_entry);
        // Holding the lock while calling keeps a fast signal from arriving before the id is
        // known.
        let mut ids = self
            .ids
            .lock()
            .map_err(|_| NotifyError::Failed("the notification state is poisoned".into()))?;
        let server_id: u32 = self
            .proxy
            .call(
                "Notify",
                &(
                    self.app_name.as_str(),
                    0u32,
                    "",
                    notification.title.as_str(),
                    notification.body.as_str(),
                    actions,
                    hints,
                    -1i32,
                ),
            )
            .map_err(failed)?;
        ids.shown.insert(server_id, id);
        Ok(())
    }

    fn close(&mut self, id: NotificationId) {
        let server_id = self.ids.lock().ok().and_then(|ids| {
            ids.shown
                .iter()
                .find_map(|(server, shown)| (*shown == id).then_some(*server))
        });
        if let Some(server_id) = server_id {
            let _: Result<(), _> = self.proxy.call("CloseNotification", &(server_id,));
        }
    }
}

/// The desktop portal's notifications, for sandboxed applications.
struct Portal {
    proxy: Proxy<'static>,
}

impl Portal {
    fn new(connection: Connection, sink: Sink) -> Result<Self, NotifyError> {
        let unavailable = |error: zbus::Error| NotifyError::Unavailable(error.to_string());
        let proxy =
            Proxy::new(&connection, PORTAL, PORTAL_PATH, PORTAL_INTERFACE).map_err(unavailable)?;
        let invoked = proxy.receive_signal("ActionInvoked").map_err(unavailable)?;
        std::thread::Builder::new()
            .name("vitral-notify-portal".into())
            .spawn(move || {
                for message in invoked {
                    let Ok((id, action, _)) =
                        message
                            .body()
                            .deserialize::<(String, String, Vec<zbus::zvariant::OwnedValue>)>()
                    else {
                        continue;
                    };
                    if let Some(id) = portal_id(&id) {
                        sink(action_event(id, &action, PORTAL_DEFAULT_ACTION));
                    }
                }
            })
            .map_err(|error| NotifyError::Unavailable(error.to_string()))?;
        Ok(Self { proxy })
    }
}

fn portal_name(id: NotificationId) -> String {
    format!("vitral-{}", id.0)
}

pub(crate) fn portal_id(name: &str) -> Option<NotificationId> {
    name.strip_prefix("vitral-")?
        .parse()
        .ok()
        .map(NotificationId)
}

impl Backend for Portal {
    fn show(&mut self, id: NotificationId, notification: &Notification) -> Result<(), NotifyError> {
        let mut fields: HashMap<&str, Value<'_>> = HashMap::new();
        fields.insert("title", Value::from(notification.title.as_str()));
        if !notification.body.is_empty() {
            fields.insert("body", Value::from(notification.body.as_str()));
        }
        let priority = match notification.urgency {
            Urgency::Low => "low",
            Urgency::Normal => "normal",
            Urgency::Critical => "urgent",
        };
        fields.insert("priority", Value::from(priority));
        fields.insert("default-action", Value::from(PORTAL_DEFAULT_ACTION));
        if !notification.actions.is_empty() {
            let buttons: Vec<HashMap<&str, Value<'_>>> = notification
                .actions
                .iter()
                .map(|action| {
                    HashMap::from([
                        ("label", Value::from(action.label.as_str())),
                        ("action", Value::from(action.id.as_str())),
                    ])
                })
                .collect();
            fields.insert("buttons", Value::from(buttons));
        }
        self.proxy
            .call::<_, _, ()>("AddNotification", &(portal_name(id), fields))
            .map_err(failed)
    }

    fn close(&mut self, id: NotificationId) {
        let _: Result<(), _> = self.proxy.call("RemoveNotification", &(portal_name(id),));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_name_clicks_and_buttons() {
        let id = NotificationId(5);
        assert_eq!(
            action_event(id, "default", DEFAULT_ACTION),
            NotificationEvent::Clicked(id)
        );
        assert_eq!(
            action_event(id, "open", DEFAULT_ACTION),
            NotificationEvent::Action {
                notification: id,
                action: "open".into()
            }
        );
        assert_eq!(portal_id(&portal_name(id)), Some(id));
        assert_eq!(portal_id("other"), None);
    }

    #[test]
    fn hints_carry_urgency_sound_and_image() {
        let icon = vitral_core::Bitmap::from_rgba8(1, 1, vec![1, 2, 3, 4]).unwrap();
        let notification = Notification::new("Done")
            .urgency(Urgency::Critical)
            .silent()
            .icon(icon);
        let hints = hints(&notification, "com.example.app");
        assert_eq!(hints["urgency"], Value::from(2u8));
        assert_eq!(hints["suppress-sound"], Value::from(true));
        assert_eq!(hints["desktop-entry"], Value::from("com.example.app"));
        assert!(hints.contains_key("image-data"));
        let quiet = super::hints(&Notification::new("Hi"), "");
        assert_eq!(quiet.len(), 1);
    }
}

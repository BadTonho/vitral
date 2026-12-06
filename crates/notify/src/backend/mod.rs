//! The system side of notifications, one module per operating system.

use crate::{AppIdentity, Notification, NotificationEvent, NotificationId, NotifyError};
use std::sync::Arc;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// Where the system side sends what the user did. Called from any thread.
pub(crate) type Sink = Arc<dyn Fn(NotificationEvent) + Send + Sync>;

/// The system's notifications, used on the thread of the event loop.
pub(crate) trait Backend {
    fn show(&mut self, id: NotificationId, notification: &Notification) -> Result<(), NotifyError>;
    fn close(&mut self, id: NotificationId);
}

pub(crate) fn create(identity: &AppIdentity, sink: Sink) -> Result<Box<dyn Backend>, NotifyError> {
    #[cfg(target_os = "windows")]
    return windows::Toasts::new(identity, sink).map(|b| Box::new(b) as Box<dyn Backend>);
    #[cfg(target_os = "linux")]
    return linux::create(identity, sink);
    #[cfg(target_os = "macos")]
    return macos::NotificationCenter::new(identity, sink).map(|b| Box::new(b) as Box<dyn Backend>);
    #[allow(unreachable_code)]
    {
        let _ = (identity, sink);
        Err(NotifyError::Unavailable(
            "this operating system has no supported notifications".into(),
        ))
    }
}

/// What a notification's click or button carries back, so it can be told apart from other
/// applications' and other runs': `vitral;<id>` or `vitral;<id>;<action>`.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub(crate) fn encode_activation(id: NotificationId, action: Option<&str>) -> String {
    match action {
        Some(action) => format!("vitral;{};{action}", id.0),
        None => format!("vitral;{}", id.0),
    }
}

/// The event an activation string made by [`encode_activation`] stands for.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub(crate) fn decode_activation(text: &str) -> Option<NotificationEvent> {
    let rest = text.strip_prefix("vitral;")?;
    let (id, action) = match rest.split_once(';') {
        Some((id, action)) => (id, Some(action)),
        None => (rest, None),
    };
    let notification = NotificationId(id.parse().ok()?);
    Some(match action {
        Some(action) => NotificationEvent::Action {
            notification,
            action: action.to_owned(),
        },
        None => NotificationEvent::Clicked(notification),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activations_round_trip() {
        let id = NotificationId(42);
        assert_eq!(
            decode_activation(&encode_activation(id, None)),
            Some(NotificationEvent::Clicked(id))
        );
        assert_eq!(
            decode_activation(&encode_activation(id, Some("open;later"))),
            Some(NotificationEvent::Action {
                notification: id,
                action: "open;later".into()
            })
        );
        assert_eq!(decode_activation("other;1"), None);
        assert_eq!(decode_activation("vitral;x"), None);
    }
}

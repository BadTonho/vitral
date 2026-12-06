//! Notifications on Windows: toasts in the notification center, shown for the
//! application's AppUserModelID. Their events arrive on system threads.

use super::{Sink, decode_activation, encode_activation};
use crate::{AppIdentity, Notification, NotificationEvent, NotificationId, NotifyError, Urgency};
use std::collections::HashMap;
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::{
        NotificationSetting, ToastActivatedEventArgs, ToastDismissalReason,
        ToastDismissedEventArgs, ToastNotification, ToastNotificationManager, ToastNotifier,
    },
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
            RegCreateKeyExW, RegSetValueExW,
        },
    },
    core::{HSTRING, IInspectable, Interface, PCWSTR},
};

pub(crate) struct Toasts {
    notifier: ToastNotifier,
    sink: Sink,
    shown: HashMap<NotificationId, ToastNotification>,
}

impl Toasts {
    pub fn new(identity: &AppIdentity, sink: Sink) -> Result<Self, NotifyError> {
        // Unpackaged applications without a Start menu shortcut need the ID registered for
        // the current user, or Windows drops their toasts. Failing to is not fatal: an
        // installer may have registered it already.
        register_app_id(identity);
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
            identity.id.as_str(),
        ))
        .map_err(|error| NotifyError::Unavailable(error.message()))?;
        Ok(Self {
            notifier,
            sink,
            shown: HashMap::new(),
        })
    }
}

impl super::Backend for Toasts {
    fn show(&mut self, id: NotificationId, notification: &Notification) -> Result<(), NotifyError> {
        if let Ok(setting) = self.notifier.Setting()
            && setting != NotificationSetting::Enabled
        {
            return Err(NotifyError::Denied);
        }
        let failed = |error: windows::core::Error| NotifyError::Failed(error.message());
        let document = XmlDocument::new().map_err(failed)?;
        document
            .LoadXml(&HSTRING::from(toast_xml(id, notification)))
            .map_err(failed)?;
        let toast = ToastNotification::CreateToastNotification(&document).map_err(failed)?;
        let sink = self.sink.clone();
        toast
            .Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
                move |_, args| {
                    if let Some(args) = args.as_ref()
                        && let Ok(args) = args.cast::<ToastActivatedEventArgs>()
                        && let Ok(arguments) = args.Arguments()
                        && let Some(event) = decode_activation(&arguments.to_string_lossy())
                    {
                        sink(event);
                    }
                    Ok(())
                },
            ))
            .map_err(failed)?;
        let sink = self.sink.clone();
        toast
            .Dismissed(&TypedEventHandler::<
                ToastNotification,
                ToastDismissedEventArgs,
            >::new(move |_, args| {
                if let Some(args) = args.as_ref()
                    && let Ok(reason) = args.Reason()
                    && reason != ToastDismissalReason::ApplicationHidden
                {
                    sink(NotificationEvent::Dismissed(id));
                }
                Ok(())
            }))
            .map_err(failed)?;
        self.notifier.Show(&toast).map_err(failed)?;
        self.shown.insert(id, toast);
        // Toasts that left the screen stay in the notification center; only the most recent
        // ones are kept here, to close them.
        if self.shown.len() > 64
            && let Some(oldest) = self.shown.keys().min().copied()
        {
            self.shown.remove(&oldest);
        }
        Ok(())
    }

    fn close(&mut self, id: NotificationId) {
        if let Some(toast) = self.shown.remove(&id) {
            let _ = self.notifier.Hide(&toast);
        }
    }
}

/// Registers the AppUserModelID with the application's name for the current user.
fn register_app_id(identity: &AppIdentity) {
    let path = wide(&format!(
        "Software\\Classes\\AppUserModelId\\{}",
        identity.id.replace('\\', "_")
    ));
    let name = wide(&identity.name);
    unsafe {
        let mut key = HKEY::default();
        let created = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        );
        if created != ERROR_SUCCESS {
            return;
        }
        let bytes = std::slice::from_raw_parts(name.as_ptr().cast::<u8>(), name.len() * 2);
        let _ = RegSetValueExW(
            key,
            windows::core::w!("DisplayName"),
            None,
            REG_SZ,
            Some(bytes),
        );
        let _ = RegCloseKey(key);
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Escapes text for an XML attribute or element.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // Characters XML 1.0 does not allow are left out.
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

/// The toast document for `notification`.
pub(crate) fn toast_xml(id: NotificationId, notification: &Notification) -> String {
    let duration = if notification.urgency == Urgency::Critical {
        " duration=\"long\""
    } else {
        ""
    };
    let mut xml = format!(
        "<toast launch=\"{}\" activationType=\"foreground\"{duration}><visual><binding template=\"ToastGeneric\"><text>{}</text>",
        escape(&encode_activation(id, None)),
        escape(&notification.title),
    );
    if !notification.body.is_empty() {
        xml.push_str(&format!("<text>{}</text>", escape(&notification.body)));
    }
    xml.push_str("</binding></visual>");
    if !notification.actions.is_empty() {
        xml.push_str("<actions>");
        // Windows shows at most five buttons.
        for action in notification.actions.iter().take(5) {
            xml.push_str(&format!(
                "<action content=\"{}\" arguments=\"{}\" activationType=\"foreground\"/>",
                escape(&action.label),
                escape(&encode_activation(id, Some(&action.id))),
            ));
        }
        xml.push_str("</actions>");
    }
    if notification.silent || notification.urgency == Urgency::Low {
        xml.push_str("<audio silent=\"true\"/>");
    }
    xml.push_str("</toast>");
    xml
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toasts_escape_their_text() {
        let notification = Notification::new("Fish & <chips>")
            .body("\"quoted\"")
            .action("open", "Open 'it'")
            .silent();
        let xml = toast_xml(NotificationId(3), &notification);
        assert!(xml.contains("<text>Fish &amp; &lt;chips&gt;</text>"));
        assert!(xml.contains("<text>&quot;quoted&quot;</text>"));
        assert!(xml.contains("content=\"Open &apos;it&apos;\""));
        assert!(xml.contains("arguments=\"vitral;3;open\""));
        assert!(xml.contains("launch=\"vitral;3\""));
        assert!(xml.contains("<audio silent=\"true\"/>"));
        assert_eq!(escape("a\u{1}b"), "ab");
    }

    #[test]
    fn critical_toasts_stay_longer() {
        let xml = toast_xml(
            NotificationId(1),
            &Notification::new("Alarm").urgency(Urgency::Critical),
        );
        assert!(xml.contains("duration=\"long\""));
        assert!(!xml.contains("<actions>"));
    }
}

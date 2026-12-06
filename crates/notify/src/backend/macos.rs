//! Notifications on macOS, through the user notifications framework. It works only for
//! applications in a bundle, and asks the user for permission the first time.

use super::{Backend, Sink, decode_activation, encode_activation};
use crate::{AppIdentity, Notification, NotificationEvent, NotificationId, NotifyError};
use block2::RcBlock;
use objc2::{
    AnyThread, DefinedClass, define_class, msg_send,
    rc::Retained,
    runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{NSArray, NSBundle, NSError, NSSet, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationAction,
    UNNotificationActionOptions, UNNotificationCategory, UNNotificationCategoryOptions,
    UNNotificationDefaultActionIdentifier, UNNotificationDismissActionIdentifier,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSound, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

struct DelegateIvars {
    sink: Sink,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and `Delegate` does not implement
    // Drop.
    #[unsafe(super(NSObject))]
    #[name = "VitralNotificationDelegate"]
    #[ivars = DelegateIvars]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        // Shows notifications even while the application is in front.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            completion.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion: &block2::DynBlock<dyn Fn()>,
        ) {
            let identifier = response.notification().request().identifier().to_string();
            let action = response.actionIdentifier();
            if let Some(NotificationEvent::Clicked(id)) = decode_activation(&identifier) {
                let event = if &*action == unsafe { UNNotificationDefaultActionIdentifier } {
                    NotificationEvent::Clicked(id)
                } else if &*action == unsafe { UNNotificationDismissActionIdentifier } {
                    NotificationEvent::Dismissed(id)
                } else {
                    NotificationEvent::Action {
                        notification: id,
                        action: action.to_string(),
                    }
                };
                (self.ivars().sink)(event);
            }
            completion.call(());
        }
    }
);

impl Delegate {
    fn new(sink: Sink) -> Retained<Self> {
        let this = Self::alloc().set_ivars(DelegateIvars { sink });
        unsafe { msg_send![super(this), init] }
    }
}

pub(crate) struct NotificationCenter {
    center: Retained<UNUserNotificationCenter>,
    // The center keeps only a weak reference to its delegate.
    _delegate: Retained<Delegate>,
    denied: Arc<AtomicBool>,
    /// The categories registered so far, by the buttons they show.
    categories: HashMap<String, Retained<UNNotificationCategory>>,
}

impl NotificationCenter {
    pub fn new(_identity: &AppIdentity, sink: Sink) -> Result<Self, NotifyError> {
        // Without a bundle, the framework stops the process instead of failing.
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            return Err(NotifyError::Unavailable(
                "notifications need the application to run from a bundle".into(),
            ));
        }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let delegate = Delegate::new(sink);
        center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let denied = Arc::new(AtomicBool::new(false));
        let answer = denied.clone();
        let handler = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
            answer.store(!granted.as_bool(), Ordering::Relaxed);
        });
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &handler,
        );
        Ok(Self {
            center,
            _delegate: delegate,
            denied,
            categories: HashMap::new(),
        })
    }

    /// The category showing `notification`'s buttons, registered the first time.
    fn category(&mut self, notification: &Notification) -> Option<String> {
        if notification.actions.is_empty() {
            return None;
        }
        let key = category_key(notification);
        if !self.categories.contains_key(&key) {
            let actions: Vec<_> = notification
                .actions
                .iter()
                .map(|action| {
                    UNNotificationAction::actionWithIdentifier_title_options(
                        &NSString::from_str(&action.id),
                        &NSString::from_str(&action.label),
                        UNNotificationActionOptions::Foreground,
                    )
                })
                .collect();
            let category =
                UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
                    &NSString::from_str(&key),
                    &NSArray::from_retained_slice(&actions),
                    &NSArray::new(),
                    UNNotificationCategoryOptions::CustomDismissAction,
                );
            self.categories.insert(key.clone(), category);
            let all: Vec<_> = self.categories.values().cloned().collect();
            self.center
                .setNotificationCategories(&NSSet::from_retained_slice(&all));
        }
        Some(key)
    }
}

/// A name for the set of buttons of `notification`, the same for the same buttons.
pub(crate) fn category_key(notification: &Notification) -> String {
    let mut key = String::from("vitral");
    for action in &notification.actions {
        // Lengths keep different splits of the same characters apart.
        key.push_str(&format!(
            "|{}:{}|{}:{}",
            action.id.len(),
            action.id,
            action.label.len(),
            action.label
        ));
    }
    key
}

impl Backend for NotificationCenter {
    fn show(&mut self, id: NotificationId, notification: &Notification) -> Result<(), NotifyError> {
        if self.denied.load(Ordering::Relaxed) {
            return Err(NotifyError::Denied);
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&notification.title));
        content.setBody(&NSString::from_str(&notification.body));
        if !notification.silent {
            content.setSound(Some(&UNNotificationSound::defaultSound()));
        }
        if let Some(category) = self.category(notification) {
            content.setCategoryIdentifier(&NSString::from_str(&category));
        }
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(&encode_activation(id, None)),
            &content,
            None,
        );
        self.center
            .addNotificationRequest_withCompletionHandler(&request, None);
        Ok(())
    }

    fn close(&mut self, id: NotificationId) {
        let identifier = NSString::from_str(&encode_activation(id, None));
        let identifiers = NSArray::from_retained_slice(&[identifier]);
        self.center
            .removeDeliveredNotificationsWithIdentifiers(&identifiers);
    }
}

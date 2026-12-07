use crate::look::SharedSkin;
use vitral_reactive::{Signal, effect, signal};
use vitral_view::{Element, FocusHandle};

/// Content and interaction state supplied to an advanced component's item skin.
pub struct AdvancedItemParts {
    pub content: Element,
    pub selected: Box<dyn Fn() -> bool>,
    pub focus: FocusHandle,
}

pub(crate) fn item(
    skin: &SharedSkin<AdvancedItemParts>,
    content: Element,
    focus: FocusHandle,
    selected: impl Fn() -> bool + 'static,
) -> Element {
    skin.build(AdvancedItemParts {
        content,
        selected: Box::new(selected),
        focus,
    })
}

/// Request focus by identity, including when virtualization must mount the item first.
pub(crate) struct ItemFocus<K: Clone + 'static> {
    requested: Signal<Option<K>>,
}

impl<K: Clone + PartialEq + 'static> ItemFocus<K> {
    pub fn new() -> Self {
        Self {
            requested: signal(None),
        }
    }

    pub fn request(&self, key: K) {
        self.requested.set(Some(key));
    }

    pub fn handle(&self, key: K) -> FocusHandle {
        let focus = FocusHandle::new();
        let requested = self.requested;
        effect(move || {
            if requested.with(|item| item.as_ref() == Some(&key)) {
                requested.set(None);
                focus.focus();
            }
        });
        focus
    }
}

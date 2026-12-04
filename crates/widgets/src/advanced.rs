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

#[cfg(feature = "vitral-look")]
pub(crate) fn themed(parts: AdvancedItemParts) -> Element {
    use vitral_core::{Border, Color, Edges};
    use vitral_view::use_theme;

    let theme = use_theme();
    let focus = parts.focus;
    let selected: std::rc::Rc<dyn Fn() -> bool> = parts.selected.into();
    let filled = selected.clone();
    parts
        .content
        .padding(Edges::symmetric(3.0, 6.0))
        .background(move || {
            if filled() {
                theme.with(|theme| theme.colors.selection)
            } else {
                Color::TRANSPARENT
            }
        })
        .border(move || {
            let color = if focus.is_focus_visible() && selected() {
                theme.with(|theme| theme.colors.focus_ring)
            } else {
                Color::TRANSPARENT
            };
            Border::new(1.0, color)
        })
}

#[cfg(feature = "vitral-look")]
pub(crate) fn themed_splitter(parts: AdvancedItemParts) -> Element {
    let theme = vitral_view::use_theme();
    parts.content.background(move || {
        theme.with(|theme| {
            if parts.focus.is_focus_visible() {
                theme.colors.focus_ring
            } else {
                theme.colors.border
            }
        })
    })
}

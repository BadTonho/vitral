//! Popovers: a panel of the application's content floating beside an element.

use crate::{
    common::Callback,
    look::{SharedSkin, Skin, layer_motion, shared, use_look},
};
use std::rc::Rc;
use vitral_reactive::{Signal, untrack};
use vitral_view::{
    DismissReason, Element, ElementRef, IntoText, OutsidePress, Overlay, OverlayTab, Placement,
    Prop, Role, Semantics, View, container,
};

/// What a popover's skin draws.
pub struct PopoverParts {
    /// The application's content.
    pub content: Element,
}

/// A panel with `content`, shown beside `anchor` while `open` is true. The application sets
/// `open`, usually from the anchor, such as a button. It takes focus as it opens, keeps Tab
/// inside and gives focus back as it closes; Escape or a press outside it and its anchor
/// closes it. Name it with [`Popover::accessible_label`].
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_view::text;
/// use vitral_widgets::{button, popover};
///
/// let open = signal(false);
/// let help = popover(
///     open,
///     button("Help").on_click(move || open.update(|open| *open = !*open)),
///     || text("Drag a file onto the window to open it."),
/// )
/// .accessible_label("Help");
/// ```
pub fn popover<A: View, V: View>(
    open: Signal<bool>,
    anchor: A,
    mut content: impl FnMut() -> V + 'static,
) -> Popover {
    Popover {
        open,
        anchor: anchor.into_element(),
        content: Box::new(move || content().into_element()),
        label: None,
        placement: Placement::default(),
        on_dismiss: None,
        skin: None,
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Popover {
    open: Signal<bool>,
    anchor: Element,
    content: Box<dyn FnMut() -> Element>,
    label: Option<Rc<dyn Fn() -> String>>,
    placement: Placement,
    on_dismiss: Option<Box<dyn FnMut(DismissReason)>>,
    skin: Option<SharedSkin<PopoverParts>>,
}

impl Popover {
    /// The name assistive technologies give the popover, in the user's language.
    pub fn accessible_label(mut self, label: impl IntoText + 'static) -> Self {
        let label: Rc<dyn Fn() -> String> = match label.into_text() {
            Prop::Static(text) => Rc::new(move || text.clone()),
            Prop::Dynamic(compute) => Rc::from(compute),
        };
        self.label = Some(label);
        self
    }

    /// Where it opens; below the anchor by default.
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// Runs when the popover closes itself. Setting `open` to false does not run it.
    pub fn on_dismiss(mut self, handler: impl FnMut(DismissReason) + 'static) -> Self {
        self.on_dismiss = Some(Box::new(handler));
        self
    }

    /// Draws this popover with `skin` instead of the look's.
    pub fn skin(mut self, skin: impl Skin<PopoverParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }
}

impl View for Popover {
    fn into_element(self) -> Element {
        untrack(move || {
            let look = use_look();
            let skin = self.skin.unwrap_or_else(|| look.popover.clone());
            let label = self.label;
            let mut content = self.content;
            let anchor_ref = ElementRef::new();
            let on_dismiss = Callback::new(self.on_dismiss);
            let overlay = Overlay::new(self.open, move || {
                let panel = untrack(|| skin.build(PopoverParts { content: content() }))
                    .focusable()
                    .tab_stop(false)
                    .semantics(Semantics::new(Role::Dialog));
                match label.clone() {
                    Some(label) => panel.accessible_label(move || label()),
                    None => panel,
                }
            })
            .anchor_to(anchor_ref)
            .placement(self.placement)
            .outside_press(OutsidePress::Consume)
            .on_tab(OverlayTab::Trap)
            .focus_first()
            .on_dismiss(move |reason| on_dismiss.call(reason));
            let overlay = layer_motion(overlay, &look);
            // A box of its own, so the anchor may have an overlay too.
            container(self.anchor.element_ref(anchor_ref)).overlay(overlay)
        })
    }
}

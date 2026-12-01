//! Modal dialogs.

use crate::{
    common::Callback,
    look::{SharedSkin, Skin, layer_motion, shared, use_look},
};
use std::rc::Rc;
use vitral_reactive::{Signal, untrack};
use vitral_view::{
    DismissReason, Element, ElementRef, IntoText, OutsidePress, Overlay, Prop, Role, Semantics,
    View, container, text, use_theme,
};

/// What a dialog's skin draws.
pub struct DialogParts {
    /// The title, which also names the dialog.
    pub title: Element,
    /// The application's content, with whatever buttons it has.
    pub content: Element,
    /// Whether it interrupts to report something that needs an answer.
    pub alert: bool,
}

/// A dialog titled `title` with `content`, shown in the middle of the window while `open`
/// is true. Nothing else in the window can be used meanwhile. It takes focus as it opens,
/// keeps Tab inside and gives focus back as it closes. Escape closes it, unless
/// [`Dialog::close_on_escape`] says otherwise; a press outside does not, unless
/// [`Dialog::close_on_outside_press`] does.
///
/// The result takes no space: put it anywhere in the view.
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_view::{column, text};
/// use vitral_widgets::{button, dialog};
///
/// let open = signal(false);
/// let view = column((
///     button("Delete").on_click(move || open.set(true)),
///     dialog(open, "Delete this photo?", move || {
///         column((
///             text("This cannot be undone."),
///             button("Cancel").on_click(move || open.set(false)),
///         ))
///     })
///     .alert(),
/// ));
/// ```
pub fn dialog<V: View>(
    open: Signal<bool>,
    title: impl IntoText,
    mut content: impl FnMut() -> V + 'static,
) -> Dialog {
    Dialog {
        open,
        title: title.into_text(),
        content: Box::new(move || content().into_element()),
        description: None,
        alert: false,
        escape: true,
        outside: false,
        initial_focus: None,
        on_dismiss: None,
        skin: None,
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Dialog {
    open: Signal<bool>,
    title: Prop<String>,
    content: Box<dyn FnMut() -> Element>,
    description: Option<Rc<str>>,
    alert: bool,
    escape: bool,
    outside: bool,
    initial_focus: Option<ElementRef>,
    on_dismiss: Option<Box<dyn FnMut(DismissReason)>>,
    skin: Option<SharedSkin<DialogParts>>,
}

impl Dialog {
    /// Makes it an alert dialog, which assistive technologies announce as interrupting.
    pub fn alert(mut self) -> Self {
        self.alert = true;
        self
    }

    /// More about the dialog than its title, read after it.
    pub fn accessible_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into().into());
        self
    }

    pub fn close_on_escape(mut self, close: bool) -> Self {
        self.escape = close;
        self
    }

    pub fn close_on_outside_press(mut self, close: bool) -> Self {
        self.outside = close;
        self
    }

    /// Gives focus to this element of the content as the dialog opens, instead of the
    /// first that can take it. For a destructive question, point it at the safe answer.
    pub fn initial_focus(mut self, element: ElementRef) -> Self {
        self.initial_focus = Some(element);
        self
    }

    /// Runs when the dialog closes itself. Setting `open` to false does not run it.
    pub fn on_dismiss(mut self, handler: impl FnMut(DismissReason) + 'static) -> Self {
        self.on_dismiss = Some(Box::new(handler));
        self
    }

    /// Draws this dialog with `skin` instead of the look's.
    pub fn skin(mut self, skin: impl Skin<DialogParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }
}

impl View for Dialog {
    fn into_element(self) -> Element {
        untrack(move || {
            let look = use_look();
            let skin = self.skin.unwrap_or_else(|| look.dialog.clone());
            let theme = use_theme();
            let scrim = look.scrim.clone();
            let title: Rc<dyn Fn() -> String> = match self.title {
                Prop::Static(title) => Rc::new(move || title.clone()),
                Prop::Dynamic(title) => Rc::from(title),
            };
            let (alert, description) = (self.alert, self.description);
            let mut content = self.content;
            let on_dismiss = Callback::new(self.on_dismiss);
            let overlay = Overlay::new(self.open, move || {
                let title_ref = ElementRef::new();
                let title = title.clone();
                let panel = untrack(|| {
                    skin.build(DialogParts {
                        title: text(move || title()).element_ref(title_ref),
                        content: content(),
                        alert,
                    })
                });
                let role = if alert {
                    Role::AlertDialog
                } else {
                    Role::Dialog
                };
                let panel = panel
                    // Takes focus itself when nothing in it can.
                    .focusable()
                    .tab_stop(false)
                    .semantics(Semantics::new(role).modal(true).labelled_by(title_ref));
                match &description {
                    Some(description) => panel.accessible_description(description.to_string()),
                    None => panel,
                }
            })
            .centered()
            .modal(move || theme.with(|theme| scrim(theme)))
            .focus_first()
            .close_on_escape(self.escape)
            .outside_press(if self.outside {
                OutsidePress::Consume
            } else {
                OutsidePress::Ignore
            })
            .on_dismiss(move |reason| on_dismiss.call(reason));
            let overlay = match self.initial_focus {
                Some(element) => overlay.initial_focus(element),
                None => overlay,
            };
            let overlay = layer_motion(overlay, &look);
            host().overlay(overlay)
        })
    }
}

/// An element that takes no room, to own an overlay placed in the window.
pub(crate) fn host() -> Element {
    container(())
        .absolute(vitral_layout::Inset::default())
        .size(0.0, 0.0)
}

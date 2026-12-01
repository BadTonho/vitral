//! Toasts: short messages stacked in a corner of the window.

use crate::{
    button::{Emphasis, button},
    common::{Callback, ControlState, Handler},
    dialog::host,
    look::{SharedSkin, Skin, layer_motion, shared, use_look},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};
use vitral_reactive::{Signal, effect, memo, on_cleanup, signal, untrack};
use vitral_view::{
    Corner, Element, FocusHandle, Live, OutsidePress, Overlay, Role, Semantics, TimerHandle, View,
    column, for_each, text, use_timers,
};

/// How long a toast shows unless it says otherwise.
const DEFAULT_DURATION: Duration = Duration::from_secs(5);

/// What a toast reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToastKind {
    /// News that needs no action.
    #[default]
    Info,
    Success,
    /// Announced at once by assistive technologies.
    Warning,
    /// Announced at once by assistive technologies.
    Error,
}

impl ToastKind {
    fn is_urgent(self) -> bool {
        matches!(self, ToastKind::Warning | ToastKind::Error)
    }
}

type Action = (String, Rc<Callback<()>>);

/// A message to show with a [`Toaster`]. Its texts come from the application.
#[must_use = "a toast does nothing until a toaster shows it"]
pub struct Toast {
    message: String,
    kind: ToastKind,
    /// `None` stays until closed.
    duration: Option<Duration>,
    action: Option<(String, Handler<()>)>,
    close_label: Option<String>,
}

impl Toast {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            kind: ToastKind::default(),
            duration: Some(DEFAULT_DURATION),
            action: None,
            close_label: None,
        }
    }

    pub fn kind(mut self, kind: ToastKind) -> Self {
        self.kind = kind;
        self
    }

    /// How long it shows, counting only while neither the pointer nor focus is on it.
    /// Five seconds by default.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Keeps it until it is closed. Give it a close button or an action.
    pub fn persistent(mut self) -> Self {
        self.duration = None;
        self
    }

    /// A button with one thing to do about the message, which also closes it. Something
    /// that matters should be reachable another way too, since the toast leaves.
    pub fn action(mut self, label: impl Into<String>, mut handler: impl FnMut() + 'static) -> Self {
        self.action = Some((label.into(), Box::new(move |()| handler())));
        self
    }

    /// Adds a button that closes it, labelled `label`.
    pub fn close_button(mut self, label: impl Into<String>) -> Self {
        self.close_label = Some(label.into());
        self
    }
}

/// Names a toast that was shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

#[derive(Clone)]
struct Entry {
    id: ToastId,
    message: Rc<str>,
    kind: ToastKind,
    duration: Option<Duration>,
    action: Option<Action>,
    close_label: Option<Rc<str>>,
}

/// Shows toasts. Make one in a view with [`toaster`], put a [`toast_host`] in the view and
/// move the toaster into event handlers.
#[derive(Clone, Copy)]
pub struct Toaster {
    entries: Signal<Vec<Entry>>,
    /// Whether the stack is on screen.
    open: Signal<bool>,
    next: Signal<u64>,
}

/// The toasts of the interface being built.
///
/// ```
/// use vitral_view::column;
/// use vitral_widgets::{Toast, button, toast_host, toaster};
///
/// let toasts = toaster();
/// let view = column((
///     button("Save").on_click(move || {
///         toasts.show(Toast::new("Saved").close_button("Close"));
///     }),
///     toast_host(toasts),
/// ));
/// ```
pub fn toaster() -> Toaster {
    Toaster {
        entries: signal(Vec::new()),
        open: signal(false),
        next: signal(0),
    }
}

impl Toaster {
    /// Shows `toast` after those already showing. Does nothing once the interface that
    /// made the toaster is gone.
    pub fn show(self, toast: Toast) -> ToastId {
        if !self.entries.is_alive() {
            return ToastId(0);
        }
        let id = ToastId(self.next.get_untracked() + 1);
        self.next.set(id.0);
        let entry = Entry {
            id,
            message: toast.message.into(),
            kind: toast.kind,
            duration: toast.duration,
            action: toast
                .action
                .map(|(label, handler)| (label, Callback::new(Some(handler)))),
            close_label: toast.close_label.map(Rc::from),
        };
        self.entries.update(|entries| entries.push(entry));
        self.open.set(true);
        id
    }

    /// Closes a toast. Has no effect when it is gone already.
    pub fn dismiss(self, id: ToastId) {
        if !self.entries.is_alive() {
            return;
        }
        let present = self
            .entries
            .with_untracked(|entries| entries.iter().any(|entry| entry.id == id));
        if !present {
            return;
        }
        // Closed first, so the stack leaves with the last toast still drawn in it.
        if self.entries.with_untracked(|entries| entries.len() == 1) {
            self.open.set(false);
        }
        self.entries
            .update(|entries| entries.retain(|entry| entry.id != id));
    }

    /// Closes every toast.
    pub fn clear(self) {
        if self.entries.is_alive() {
            self.open.set(false);
            self.entries.update(Vec::clear);
        }
    }

    /// How many toasts are showing or waiting for room. Reactive.
    pub fn len(self) -> usize {
        self.entries.with(Vec::len)
    }

    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
}

/// What a toast's skin draws.
pub struct ToastParts {
    pub message: Element,
    pub kind: ToastKind,
    pub action: Option<Element>,
    pub close: Option<Element>,
    pub state: ControlState,
}

/// Where the toasts of `toaster` appear. It takes no space: put it anywhere in the view.
/// The toasts float above everything, dialogs too, without taking focus.
pub fn toast_host(toaster: Toaster) -> ToastHost {
    ToastHost {
        toaster,
        corner: Corner::default(),
        max_visible: 5,
        skin: None,
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct ToastHost {
    toaster: Toaster,
    corner: Corner,
    max_visible: usize,
    skin: Option<SharedSkin<ToastParts>>,
}

impl ToastHost {
    /// The corner of the window they stack in; the bottom right by default.
    pub fn corner(mut self, corner: Corner) -> Self {
        self.corner = corner;
        self
    }

    /// How many show at once. The others wait, and their time starts when they show.
    pub fn max_visible(mut self, max_visible: usize) -> Self {
        self.max_visible = max_visible.max(1);
        self
    }

    /// Draws its toasts with `skin` instead of the look's.
    pub fn skin(mut self, skin: impl Skin<ToastParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }
}

/// Closes a toast once its time passes, not counting while `paused`.
fn expire(toaster: Toaster, id: ToastId, duration: Duration, paused: impl Fn() -> bool + 'static) {
    let timers = use_timers();
    let left = Rc::new(Cell::new(duration));
    let running: Rc<RefCell<Option<(TimerHandle, Duration)>>> = Rc::default();
    let stop = {
        let (running, left, timers) = (running.clone(), left.clone(), timers.clone());
        move || {
            if let Some((timer, started)) = running.borrow_mut().take() {
                timer.cancel();
                left.set(
                    left.get()
                        .saturating_sub(timers.now().saturating_sub(started)),
                );
            }
        }
    };
    let stop = Rc::new(stop);
    on_cleanup({
        let stop = stop.clone();
        move || stop()
    });
    let paused = memo(paused);
    effect(move || {
        if paused.get() {
            stop();
        } else if running.borrow().is_none() {
            let timer = timers.after(left.get(), move || toaster.dismiss(id));
            *running.borrow_mut() = Some((timer, timers.now()));
        }
    });
}

/// One toast of the stack.
fn toast_element(toaster: Toaster, entry: Entry, skin: &SharedSkin<ToastParts>) -> Element {
    let state = ControlState::new();
    let id = entry.id;
    let (action_focus, close_focus) = (FocusHandle::new(), FocusHandle::new());
    if let Some(duration) = entry.duration {
        expire(toaster, id, duration, move || {
            state.is_hovered() || action_focus.is_focused() || close_focus.is_focused()
        });
    }
    let action = entry.action.map(|(label, handler)| {
        button(text(label))
            .focus(action_focus)
            .on_click(move || {
                let handler = handler.clone();
                toaster.dismiss(id);
                // Last: the application may remove the toaster.
                handler.call(());
            })
            .into_element()
    });
    let close = entry.close_label.map(|label| {
        button(text(label.to_string()))
            .emphasis(Emphasis::Subtle)
            .focus(close_focus)
            .on_click(move || toaster.dismiss(id))
            .into_element()
    });
    let (role, live) = if entry.kind.is_urgent() {
        (Role::Alert, Live::Assertive)
    } else {
        (Role::Status, Live::Polite)
    };
    skin.build(ToastParts {
        message: text(entry.message.to_string()).semantics_hidden(),
        kind: entry.kind,
        action,
        close,
        state,
    })
    .interaction(state.interaction)
    .semantics(
        Semantics::new(role)
            .label(entry.message.to_string())
            .live(live),
    )
}

impl View for ToastHost {
    fn into_element(self) -> Element {
        untrack(move || {
            let toaster = self.toaster;
            let look = use_look();
            let skin = self.skin.unwrap_or_else(|| look.toast.clone());
            let max = self.max_visible;
            let stack_look = look.clone();
            let overlay = Overlay::new(toaster.open, move || {
                let skin = skin.clone();
                // What was shown last, which stays while the empty stack leaves.
                let last: RefCell<Vec<Entry>> = RefCell::default();
                let rows = for_each(
                    move || {
                        let shown = toaster
                            .entries
                            .with(|entries| entries.iter().take(max).cloned().collect::<Vec<_>>());
                        if shown.is_empty() {
                            return last.borrow().clone();
                        }
                        *last.borrow_mut() = shown.clone();
                        shown
                    },
                    |entry| entry.id,
                    move |entry| toast_element(toaster, entry, &skin),
                );
                // Narrow enough to leave the interface behind it in use.
                let rows = column(rows).max_width(400.0);
                stack_look
                    .toast_stack
                    .build(ToastStackParts { toasts: rows })
            })
            .in_corner(self.corner)
            .topmost()
            .close_on_escape(false)
            .close_on_window_focus_lost(false)
            .outside_press(OutsidePress::Ignore);
            let overlay = layer_motion(overlay, &look);
            host().overlay(overlay)
        })
    }
}

/// What the skin of the stack of toasts draws.
pub struct ToastStackParts {
    /// The toasts, already arranged one under another.
    pub toasts: Element,
}

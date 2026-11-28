//! A sign-up form: text fields with a focus ring, Tab between them, Enter or Ctrl+Enter
//! (Cmd+Enter on macOS) to send, and a message that replaces the form when it is sent.
//!
//! Run with `cargo run -p vitral --example form`.

use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .window(WindowOptions::new("Sign up").size(420.0, 420.0), form)
        .run()
}

#[derive(Clone, Copy)]
struct Send;

/// A labelled single-line field whose frame shows when it has focus.
fn field(
    label: &'static str,
    value: Signal<String>,
    on_enter: impl FnMut(&str) + 'static,
) -> Element {
    let theme = use_theme();
    let focus = FocusHandle::new();
    column((
        text(label).color(move || theme.get().colors.muted_text),
        container(text_edit(value).focus(focus).on_submit(on_enter).grow(1.0))
            .padding(Edges::symmetric(6.0, 8.0))
            .background(move || theme.get().colors.raised_surface)
            .corner_radius(move || Corners::all(theme.get().shape.radii.medium))
            .border(move || {
                let theme = theme.get();
                if focus.is_focused() {
                    Border::new(theme.shape.strong_border_width, theme.colors.focus_ring)
                } else {
                    Border::new(theme.shape.border_width, theme.colors.border)
                }
            }),
    ))
    .gap(4.0)
}

pub fn form() -> impl View {
    let theme = use_theme();
    let name = signal(String::new());
    let email = signal(String::new());
    let sent = signal(false);
    let problem = signal(None::<&'static str>);
    let send = move || {
        if name.with(|name| name.trim().is_empty()) {
            problem.set(Some("Please enter your name."));
        } else if !email.with(|email| email.contains('@')) {
            problem.set(Some("Please enter an email address."));
        } else {
            problem.set(None);
            sent.set(true);
        }
    };
    dynamic(move || {
        if sent.get() {
            return column((
                text(format!("Thanks, {}!", name.get_untracked().trim()))
                    .font_size(22.0)
                    .bold(),
                text("We sent a confirmation to your email.")
                    .color(move || theme.get().colors.muted_text),
            ))
            .gap(8.0)
            .padding(24.0);
        }
        column((
            text("Create an account").font_size(22.0).bold(),
            field("Name", name, move |_| send()),
            field("Email", email, move |_| send()),
            text(move || problem.get().unwrap_or_default())
                .color(move || theme.get().colors.danger)
                .hidden(move || problem.get().is_none()),
            container(text("Sign up").color(move || theme.get().colors.accent_text))
                .padding(Edges::symmetric(8.0, 16.0))
                .background(move || theme.get().colors.accent)
                .corner_radius(move || Corners::all(theme.get().shape.radii.medium))
                .cursor(CursorIcon::Pointer)
                .align_self(Align::Start)
                .on_click(move |_| send()),
        ))
        .gap(14.0)
        .padding(24.0)
        .bind("Mod+Enter", Send)
        .on_action(move |_: &Send| send())
    })
    .grow(1.0)
}

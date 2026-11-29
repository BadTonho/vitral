//! A sign-up form: labelled text fields, Tab between them, Enter or Ctrl+Enter (Cmd+Enter
//! on macOS) to send, validation shown on the field, and a message that replaces the form
//! when it is sent.
//!
//! Run with `cargo run -p vitral --example form`.

use vitral::prelude::*;
use vitral::view::ElementRef;

fn main() -> vitral::Result {
    App::new()
        .window(WindowOptions::new("Sign up").size(420.0, 460.0), form)
        .run()
}

#[derive(Clone, Copy)]
struct Send;

#[derive(Clone, Copy, PartialEq)]
enum Problem {
    Name,
    Email,
}

impl Problem {
    fn message(self) -> &'static str {
        match self {
            Problem::Name => "Please enter your name.",
            Problem::Email => "Please enter an email address.",
        }
    }
}

/// A labelled field that shows when its value is what is wrong.
fn field(
    label: &'static str,
    value: Signal<String>,
    problem: Signal<Option<Problem>>,
    about: Problem,
    mut on_enter: impl FnMut() + 'static,
) -> Element {
    let theme = use_theme();
    let caption = ElementRef::new();
    column((
        text(label)
            .element_ref(caption)
            .color(move || theme.get().colors.muted_text),
        text_field(value)
            .labelled_by(caption)
            .invalid(move || problem.get() == Some(about))
            .accessible_description(move || {
                match problem.get() {
                    Some(current) if current == about => current.message(),
                    _ => "",
                }
                .to_owned()
            })
            .on_submit(move |_| on_enter()),
    ))
    .gap(4.0)
}

pub fn form() -> impl View {
    let theme = use_theme();
    let name = signal(String::new());
    let email = signal(String::new());
    let news = signal(false);
    let sent = signal(false);
    let problem = signal(None::<Problem>);
    let send = move || {
        if name.with(|name| name.trim().is_empty()) {
            problem.set(Some(Problem::Name));
        } else if !email.with(|email| email.contains('@')) {
            problem.set(Some(Problem::Email));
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
            field("Name", name, problem, Problem::Name, send),
            field("Email", email, problem, Problem::Email, send),
            checkbox(news, "Send me product news"),
            text(move || problem.get().map(Problem::message).unwrap_or_default())
                .color(move || theme.get().colors.danger)
                .hidden(move || problem.get().is_none()),
            button("Sign up")
                .emphasis(Emphasis::Primary)
                .align_self(Align::Start)
                .on_click(send),
        ))
        .gap(14.0)
        .padding(24.0)
        .bind("Mod+Enter", Send)
        .on_action(move |_: &Send| send())
    })
    .grow(1.0)
}

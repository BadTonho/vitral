//! A notes app: a list of notes and a multiline editor with undo, the clipboard and
//! shortcuts. Ctrl+N (Cmd+N on macOS) adds a note, Ctrl+Shift+C copies the whole note.
//!
//! Run with `cargo run -p vitral --example notes`.

use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .window(WindowOptions::new("Notes").size(720.0, 480.0), notes)
        .run()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum NoteCommand {
    New,
    CopyAll,
}

#[derive(Clone, PartialEq)]
struct Note {
    id: u32,
    body: Signal<String>,
}

impl Note {
    /// The first line, shown in the list.
    fn title(&self) -> String {
        self.body.with(|body| {
            let first = body.lines().next().unwrap_or("").trim();
            if first.is_empty() {
                "Empty note".to_owned()
            } else {
                first.to_owned()
            }
        })
    }
}

pub fn notes() -> impl View {
    let theme = use_theme();
    let clipboard = use_clipboard();
    let next_id = signal(2_u32);
    let first = Note {
        id: 1,
        body: signal("Groceries\nBread, apples, coffee".to_owned()),
    };
    let notes = signal(vec![first.clone()]);
    let selected = signal(first);
    let editor_focus = FocusHandle::new();

    let list = for_each(
        move || notes.get(),
        |note| note.id,
        move |note: Note| {
            let shown = note.clone();
            let chosen = note.clone();
            container(text(move || shown.title()))
                .padding(Edges::symmetric(6.0, 10.0))
                .corner_radius(move || Corners::all(theme.get().shape.radii.small))
                .background(move || {
                    let theme = theme.get();
                    if selected.with(|selected| selected.id == note.id) {
                        theme.colors.selection
                    } else {
                        Color::TRANSPARENT
                    }
                })
                .cursor(CursorIcon::Pointer)
                .on_click(move |_| selected.set(chosen.clone()))
        },
    )
    .gap(2.0);

    let editor = dynamic(move || {
        let note = selected.get();
        text_edit(note.body)
            .multiline()
            .focus(editor_focus)
            .grow(1.0)
    })
    .padding(12.0)
    .grow(1.0)
    .scroll(ScrollAxes::Vertical);

    row((
        column(list)
            .width(200.0)
            .padding(8.0)
            .background(move || theme.get().colors.raised_surface)
            .scroll(ScrollAxes::Vertical),
        editor,
    ))
    .grow(1.0)
    .bind("Mod+N", NoteCommand::New)
    .bind("Mod+Shift+C", NoteCommand::CopyAll)
    .on_action(move |command: &NoteCommand| match command {
        NoteCommand::New => {
            let note = Note {
                id: next_id.get_untracked(),
                body: signal(String::new()),
            };
            next_id.update(|id| *id += 1);
            notes.update(|notes| notes.push(note.clone()));
            selected.set(note);
            editor_focus.focus();
        }
        NoteCommand::CopyAll => {
            let body = selected.with_untracked(|note| note.body.get_untracked());
            // A failure here only means nothing was copied; the note stays as it is.
            let _ = clipboard.write_text(&body);
        }
    })
}

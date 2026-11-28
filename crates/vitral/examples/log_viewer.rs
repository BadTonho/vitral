//! A log viewer: 100,000 lines in a virtual list that builds only the visible rows, with a
//! filter box. Ctrl+F (Cmd+F on macOS) focuses the filter; Escape clears it; Ctrl+End jumps
//! to the last line.
//!
//! Run with `cargo run -p vitral --example log_viewer`.

use std::rc::Rc;
use vitral::prelude::*;
use vitral::view::{Key, NamedKey, VirtualList};

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Log viewer").size(760.0, 520.0),
            log_viewer,
        )
        .run()
}

/// How many lines the example generates.
pub const LINES: usize = 100_000;
const ROW_HEIGHT: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum LogCommand {
    Find,
    Bottom,
}

/// A made-up log line, the same every time for the same number.
pub fn line(number: usize) -> String {
    let level = match number % 17 {
        0 => "ERROR",
        3 | 9 => "WARN ",
        _ => "INFO ",
    };
    let subsystem = ["network", "storage", "scheduler", "cache"][number % 4];
    format!(
        "{:02}:{:02}:{:02}.{:03} {level} {subsystem}: request {number} finished",
        number / 3_600_000 % 24,
        number / 60_000 % 60,
        number / 1000 % 60,
        number % 1000
    )
}

pub fn log_viewer() -> impl View {
    let theme = use_theme();
    let lines: Rc<Vec<String>> = Rc::new((0..LINES).map(line).collect());
    let filter = signal(String::new());
    let filter_focus = FocusHandle::new();
    let scroll = ScrollHandle::new();
    let matches = {
        let lines = lines.clone();
        memo(move || {
            let filter = filter.get().to_lowercase();
            let indices: Vec<usize> = if filter.is_empty() {
                (0..lines.len()).collect()
            } else {
                (0..lines.len())
                    .filter(|&index| lines[index].to_lowercase().contains(&filter))
                    .collect()
            };
            Rc::new(indices)
        })
    };
    // A new filter shows its matches from the top.
    effect(move || {
        filter.with(|_| ());
        scroll.scroll_to(Point::new(0.0, 0.0));
    });
    let rows = {
        let lines = lines.clone();
        virtual_list(
            move || matches.with(|matches| matches.len()),
            ItemHeight::Fixed(ROW_HEIGHT),
            move |index| {
                // Rows are kept while they stay in view, so they read the filtered lines
                // reactively: a new filter changes their text in place.
                let lines = lines.clone();
                let content = move || {
                    matches.with(|matches| {
                        matches
                            .get(index)
                            .map(|&number| lines[number].clone())
                            .unwrap_or_default()
                    })
                };
                let level = content.clone();
                text(content)
                    .family(FontFamily::Monospace)
                    .font_size(13.0)
                    .color(move || {
                        let colors = theme.get().colors;
                        if level().contains("ERROR") {
                            colors.danger
                        } else {
                            colors.text
                        }
                    })
                    .padding(Edges::symmetric(2.0, 8.0))
            },
        )
        .handle(scroll)
    };
    column((
        row((
            text("Filter").color(move || theme.get().colors.muted_text),
            container(
                text_edit(filter)
                    .focus(filter_focus)
                    .grow(1.0)
                    .on_key_down(move |event| {
                        if event.key == Key::Named(NamedKey::Escape) {
                            filter.set(String::new());
                            Propagation::Stop
                        } else {
                            Propagation::Continue
                        }
                    }),
            )
            .grow(1.0)
            .padding(Edges::symmetric(4.0, 8.0))
            .background(move || theme.get().colors.surface)
            .border(move || Border::new(1.0, theme.get().colors.border))
            .corner_radius(move || Corners::all(theme.get().shape.radii.small)),
            text(move || format!("{} lines", matches.with(|matches| matches.len())))
                .color(move || theme.get().colors.muted_text),
        ))
        .gap(10.0)
        .align_items(Align::Center)
        .padding(10.0)
        .background(move || theme.get().colors.raised_surface),
        rows.into_element().grow(1.0),
    ))
    .grow(1.0)
    .bind("Mod+F", LogCommand::Find)
    .bind("Mod+End", LogCommand::Bottom)
    .on_action(move |command: &LogCommand| match command {
        LogCommand::Find => filter_focus.focus(),
        LogCommand::Bottom => {
            let count = matches.with_untracked(|matches| matches.len());
            VirtualList::scroll_to_index(
                scroll,
                &ItemHeight::Fixed(ROW_HEIGHT),
                count.saturating_sub(1),
            );
        }
    })
}

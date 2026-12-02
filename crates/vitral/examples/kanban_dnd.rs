//! Internal drag-and-drop Kanban board + external OS file drop zone.
//!
//! Run with: `cargo run -p vitral --example kanban_dnd`

use vitral::prelude::*;

#[derive(Clone, Debug)]
struct Card {
    id: u32,
    title: String,
    column: usize,
}

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Vitral — Drag & Drop Board").size(760.0, 500.0),
            kanban_app,
        )
        .run()
}

fn kanban_app() -> impl View {
    let theme = use_theme();
    let cards = signal(vec![
        Card {
            id: 1,
            title: "Decode PNG & WebP".into(),
            column: 0,
        },
        Card {
            id: 2,
            title: "Rasterize HiDPI SVGs".into(),
            column: 0,
        },
        Card {
            id: 3,
            title: "Build Vector Canvas".into(),
            column: 1,
        },
        Card {
            id: 4,
            title: "Composite wgpu Surface".into(),
            column: 2,
        },
    ]);
    let dropped_files = signal(Vec::<String>::new());
    let file_hovering = signal(false);

    let columns = ["To Do", "In Progress", "Done"];

    column((
        text("Drag cards between columns, or drop files from your OS below").font_size(15.0),
        row(columns
            .iter()
            .enumerate()
            .map(|(col_idx, name)| {
                let over = signal(false);
                let title = (*name).to_string();
                column((
                    text(title).font_size(14.0),
                    for_each(
                        move || {
                            cards
                                .get()
                                .into_iter()
                                .filter(move |c| c.column == col_idx)
                                .collect::<Vec<_>>()
                        },
                        |c| c.id,
                        move |card| {
                            let id = card.id;
                            let label = card.title.clone();
                            container(text(card.title))
                                .padding(10.0)
                                .corner_radius(8.0)
                                .background(move || theme.get().colors.raised_surface)
                                .border(move || Border::new(1.0, theme.get().colors.border))
                                .cursor(CursorIcon::Grab)
                                .on_drag_start(move |_| {
                                    Some(DragStart::new(DragPayload::new(id)).label(label.clone()))
                                })
                        },
                    ),
                ))
                .gap(8.0)
                .padding(12.0)
                .grow(1.0)
                .corner_radius(10.0)
                .background(move || theme.get().colors.surface)
                .border(move || {
                    let color = if over.get() {
                        theme.get().colors.accent
                    } else {
                        theme.get().colors.border
                    };
                    Border::new(if over.get() { 2.0 } else { 1.0 }, color)
                })
                .on_drag_enter(move |_| over.set(true))
                .on_drag_over(|e| {
                    if e.payload.is::<u32>() {
                        DropEffect::Move
                    } else {
                        DropEffect::None
                    }
                })
                .on_drag_leave(move || over.set(false))
                .on_drop(move |e| {
                    if let Some(&card_id) = e.payload.downcast_ref::<u32>() {
                        cards.update(|list| {
                            if let Some(card) = list.iter_mut().find(|c| c.id == card_id) {
                                card.column = col_idx;
                            }
                        });
                        DropEffect::Move
                    } else {
                        DropEffect::None
                    }
                })
            })
            .collect::<Vec<_>>())
        .gap(12.0)
        .grow(1.0),
        container(text(move || {
            let files = dropped_files.get();
            if files.is_empty() {
                "Drop files from Explorer / Finder / file manager here".to_string()
            } else {
                format!("Dropped: {}", files.join(", "))
            }
        }))
        .padding(16.0)
        .corner_radius(10.0)
        .background(move || theme.get().colors.raised_surface)
        .border(move || {
            let color = if file_hovering.get() {
                theme.get().colors.accent
            } else {
                theme.get().colors.border
            };
            Border::new(if file_hovering.get() { 2.0 } else { 1.0 }, color)
        })
        .on_file_hover(move |_| {
            file_hovering.set(true);
            true
        })
        .on_file_leave(move || file_hovering.set(false))
        .on_file_drop(move |e| {
            file_hovering.set(false);
            dropped_files.set(
                e.paths
                    .iter()
                    .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .collect(),
            );
        }),
    ))
    .gap(12.0)
    .padding(16.0)
    .size(Length::Percent(1.0), Length::Percent(1.0))
}

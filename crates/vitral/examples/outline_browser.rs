//! A collection outline, resizable panes, tabs and the element inspector (F12).

use vitral::prelude::*;

fn main() -> vitral::Result {
    let preference = if std::env::args().any(|arg| arg == "--software") {
        RendererPreference::Software
    } else {
        RendererPreference::Auto
    };
    App::new()
        .renderer(preference)
        .inspector()
        .window(
            WindowOptions::new("Collection Browser").size(680.0, 420.0),
            browser,
        )
        .run()
}

fn browser() -> impl View {
    let selected = signal(None);
    let expanded = signal(vec!["Birds"]);
    let ratio = signal(0.35);
    let tab = signal(0);
    let outline = tree_view(
        "Collection",
        || {
            vec![
                TreeItem::new("Birds", "Birds").children(vec![
                    TreeItem::new("Kingfisher", "Kingfisher"),
                    TreeItem::new("Owl", "Owl"),
                ]),
                TreeItem::new("Plants", "Plants").children(vec![
                    TreeItem::new("Fern", "Fern"),
                    TreeItem::new("Moss", "Moss"),
                ]),
            ]
        },
        selected,
        expanded,
    );
    let details = tabs(
        "Collection details",
        tab,
        vec![
            Tab::new("Overview", move || {
                column((
                    text(move || selected.get().unwrap_or("Choose a collection item")).bold(),
                    text("Browse the outline to change the selection."),
                ))
                .padding(12.0)
                .gap(8.0)
            }),
            Tab::new("Keyboard", || {
                column((
                    text("Use the arrow keys to navigate."),
                    text("Drag the divider or focus it and use the arrow keys."),
                    text("F12 opens the developer inspector."),
                ))
                .padding(12.0)
                .gap(8.0)
            }),
        ],
    );
    split_pane(
        "Resize collection outline",
        Orientation::Horizontal,
        ratio,
        outline,
        details,
    )
    .minimums(140.0, 200.0)
    .into_element()
    .padding(12.0)
}

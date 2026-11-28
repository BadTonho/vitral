//! The smallest Vitral application: one window with a card in the middle, in the colors of
//! the theme, which follows the system's light or dark mode.
//!
//! Run with `cargo run -p vitral --example hello`.

use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Hello, Vitral").size(480.0, 320.0),
            hello,
        )
        .run()
}

pub fn hello() -> impl View {
    let theme = use_theme();
    column(
        column((
            text("Hello, world").font_size(28.0).bold(),
            text("A window drawn by Vitral on the GPU.")
                .color(move || theme.get().colors.muted_text),
        ))
        .gap(6.0)
        .padding(Edges::symmetric(24.0, 32.0))
        .background(move || theme.get().colors.raised_surface)
        .corner_radius(move || Corners::all(theme.get().shape.radii.large))
        .border(move || Border::new(1.0, theme.get().colors.border))
        .shadow(move || theme.get().elevation.shadow(2)),
    )
    .grow(1.0)
    .center()
}

//! The smallest Vitral application: one window with a card in the middle.
//!
//! Run with `cargo run -p vitral --example hello`.

use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Hello, Vitral")
                .size(480.0, 320.0)
                .background(Color::from_rgba8(0xf2, 0xf4, 0xf8, 0xff)),
            hello,
        )
        .run()
}

fn hello() -> impl View {
    column(
        column((
            text("Hello, world").font_size(28.0).bold(),
            text("A window drawn by Vitral on the GPU.")
                .color(Color::from_rgba8(0x55, 0x5f, 0x6d, 0xff)),
        ))
        .gap(6.0)
        .padding(Edges::symmetric(24.0, 32.0))
        .background(Color::WHITE)
        .corner_radius(16.0)
        .border(Border::new(1.0, Color::from_rgba8(0xe3, 0xe6, 0xec, 0xff)))
        .shadow(Shadow::new(
            Point::new(0.0, 8.0),
            24.0,
            0.0,
            Color::BLACK.with_alpha(0.12),
        )),
    )
    .grow(1.0)
    .center()
}

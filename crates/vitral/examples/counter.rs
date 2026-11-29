//! A counter: a signal, a reactive label and a button.
//!
//! Run with `cargo run -p vitral --example counter`.

use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .window(WindowOptions::new("Counter").size(360.0, 240.0), counter)
        .run()
}

pub fn counter() -> impl View {
    let count = signal(0);
    column((
        text(move || format!("Clicks: {}", count.get())).font_size(22.0),
        button("Add")
            .emphasis(Emphasis::Primary)
            .on_click(move || count.update(|count| *count += 1)),
    ))
    .gap(16.0)
    .grow(1.0)
    .center()
}

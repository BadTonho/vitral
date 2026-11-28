//! A counter: a signal, a reactive label and a button that changes color under the pointer.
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
    let hovered = signal(false);
    let blue = Color::from_hex("#3366ff").unwrap();
    let dark_blue = Color::from_hex("#2449cc").unwrap();
    column((
        text(move || format!("Clicks: {}", count.get())).font_size(22.0),
        container(text("Add").color(Color::WHITE).font_size(16.0))
            .padding(Edges::symmetric(10.0, 20.0))
            .background(move || if hovered.get() { dark_blue } else { blue })
            .corner_radius(8.0)
            .shadow(Shadow::new(
                Point::new(0.0, 2.0),
                6.0,
                0.0,
                Color::BLACK.with_alpha(0.2),
            ))
            .on_pointer_enter(move |_| hovered.set(true))
            .on_pointer_leave(move |_| hovered.set(false))
            .on_click(move |_| count.update(|count| *count += 1)),
    ))
    .gap(16.0)
    .grow(1.0)
    .center()
}

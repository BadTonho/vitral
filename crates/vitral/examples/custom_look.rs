//! A game menu with a look of its own: the unstyled components, drawn by the application.
//! Keyboard, focus and screen reader support come with the behavior, whatever it looks like.
//!
//! Run with `cargo run -p vitral --example custom_look`.

use vitral::prelude::*;
use vitral::widgets::{ButtonParts, SliderParts, SwitchParts};

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Game menu").size(440.0, 460.0),
            custom_look,
        )
        .run()
}

fn hex(value: &str) -> Color {
    Color::from_hex(value).unwrap_or(Color::WHITE)
}

/// The menu's highlight, for what has the pointer or the keyboard.
fn gold() -> Color {
    hex("#ffcc33")
}

fn ink() -> Color {
    hex("#f4efe0")
}

fn menu_button(parts: ButtonParts) -> Element {
    let state = parts.state;
    let lit = move || state.is_hovered() || state.is_focus_visible();
    row(parts.content)
        .justify(Justify::Center)
        .padding(Edges::symmetric(12.0, 24.0))
        .font_size(18.0)
        .bold()
        .color(move || if lit() { hex("#201a30") } else { ink() })
        .background(move || {
            if state.is_pressed() {
                hex("#d9a514")
            } else if lit() {
                gold()
            } else {
                hex("#3a3156")
            }
        })
        .border(move || Border::new(2.0, if lit() { gold() } else { hex("#6b5c99") }))
}

fn menu_switch(parts: SwitchParts) -> Element {
    let (state, on) = (parts.state, parts.on);
    let mut content = parts.content;
    // The state is drawn beside the name. It is decoration: screen readers get the state
    // from the switch itself, not as part of its name.
    content.push(
        text(move || if on.get() { "▮▮" } else { "▯▯" })
            .color(move || if on.get() { gold() } else { ink() })
            .semantics_hidden(),
    );
    row(content)
        .gap(12.0)
        .padding(6.0)
        .color(ink())
        .border(move || {
            let color = if state.is_focus_visible() {
                gold()
            } else {
                Color::TRANSPARENT
            };
            Border::new(2.0, color)
        })
}

fn menu_slider(parts: SliderParts) -> Element {
    let (state, fraction) = (parts.state, parts.fraction);
    // Ten blocks that light up with the value.
    let blocks: Vec<Element> = (0..10)
        .map(|block| {
            empty().grow(1.0).height(16.0).background(move || {
                if fraction.get() * 10.0 > block as f32 + 0.5 {
                    gold()
                } else {
                    hex("#3a3156")
                }
            })
        })
        .collect();
    row(blocks)
        .gap(3.0)
        .padding(3.0)
        .element_ref(parts.track)
        .border(move || {
            let color = if state.is_focus_visible() {
                ink()
            } else {
                Color::TRANSPARENT
            };
            Border::new(1.0, color)
        })
}

pub fn custom_look() -> impl View {
    provide_look(
        Look::unstyled()
            .with_button(menu_button)
            .with_switch(menu_switch)
            .with_slider(menu_slider),
    );
    let music = signal(60.0);
    let vibration = signal(true);
    let status = signal("Ready");
    column((
        text("STAR HARBOR").font_size(30.0).bold().color(gold()),
        button("Continue").on_click(move || status.set("Continuing")),
        button("New game").on_click(move || status.set("Starting over")),
        text(move || format!("Music {:.0}", music.get())).color(ink()),
        slider(music)
            .range(0.0..=100.0)
            .step(10.0)
            .accessible_label("Music"),
        switch(vibration, "Vibration"),
        text(move || status.get()).color(ink()),
    ))
    .gap(14.0)
    .padding(32.0)
    .grow(1.0)
    .background(hex("#201a30"))
}

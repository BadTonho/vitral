//! The settings of a media player: switches, sliders, radio buttons and a select, with a
//! summary that follows them.
//!
//! Run with `cargo run -p vitral --example preferences`.

use vitral::prelude::*;
use vitral::view::ElementRef;

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Player settings").size(480.0, 560.0),
            preferences,
        )
        .run()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quality {
    Saver,
    Standard,
    High,
}

/// A setting's name on the left and its control on the right.
fn setting(name: &'static str, control: impl FnOnce(ElementRef) -> Element) -> Element {
    let caption = ElementRef::new();
    row((
        text(name).element_ref(caption).width(Length::Px(150.0)),
        control(caption),
    ))
    .gap(12.0)
    .align_items(Align::Center)
}

pub fn preferences() -> impl View {
    let theme = use_theme();
    let normalize = signal(true);
    let autoplay = signal(false);
    let volume = signal(70.0);
    let crossfade = signal(4_u8);
    let quality = signal(Quality::Standard);
    let device = signal("speakers");
    column((
        text("Playback").font_size(20.0).bold(),
        setting("Volume", move |caption| {
            row((
                slider(volume)
                    .range(0.0..=100.0)
                    .step(5.0)
                    .labelled_by(caption)
                    .value_text(|value| format!("{value} %"))
                    .width(Length::Px(180.0)),
                text(move || format!("{} %", volume.get())),
            ))
            .gap(10.0)
            .align_items(Align::Center)
        }),
        setting("Crossfade", move |caption| {
            number_field(crossfade)
                .range(0.0..=12.0)
                .labelled_by(caption)
                .trailing(text("s"))
                .into_element()
        }),
        setting("Output", move |caption| {
            select(device, || {
                vec![
                    SelectOption::new("speakers", "Speakers"),
                    SelectOption::new("headphones", "Headphones"),
                    SelectOption::new("hdmi", "Television").disabled(true),
                ]
            })
            .labelled_by(caption)
            .into_element()
        }),
        switch(normalize, "Even out loudness"),
        switch(autoplay, "Play similar songs afterwards"),
        text("Streaming quality").font_size(20.0).bold(),
        radio_group(column((
            radio(quality, Quality::Saver, "Data saver"),
            radio(quality, Quality::Standard, "Standard"),
            radio(quality, Quality::High, "High"),
        )))
        .accessible_label("Streaming quality"),
        text(move || {
            format!(
                "{:?} quality · {} % · {} s crossfade · {}",
                quality.get(),
                volume.get(),
                crossfade.get(),
                device.get()
            )
        })
        .color(move || theme.get().colors.muted_text),
    ))
    .gap(14.0)
    .padding(24.0)
    .grow(1.0)
    .scroll(ScrollAxes::Vertical)
}

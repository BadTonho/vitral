//! Every component and its states, in Vitral's Neutral, Balanced and Glass variants or
//! unstyled, in each mode.
//!
//! Run with `cargo run -p vitral --example gallery`. Try it with only the keyboard and with
//! a screen reader.

use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .window(WindowOptions::new("Gallery").size(760.0, 720.0), gallery)
        .run()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Neutral,
    Balanced,
    Glass,
    Unstyled,
}

/// A part of the gallery: a heading and its components.
fn section(title: &'static str, content: impl vitral::view::Children) -> Element {
    column((
        text(title).font_size(16.0).bold(),
        row(content).gap(16.0).wrap().align_items(Align::Center),
    ))
    .gap(10.0)
}

/// A checkerboard fading from one color to another, made here so the example needs no
/// files.
fn picture() -> Bitmap {
    let side = 96_u32;
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let light = (x / 12 + y / 12) % 2 == 0;
            let red = (x * 255 / side) as u8;
            let blue = (y * 255 / side) as u8;
            let green = if light { 190 } else { 90 };
            pixels.extend_from_slice(&[red, green, blue, 255]);
        }
    }
    Bitmap::from_rgba8(side, side, pixels).expect("the pixels match the size")
}

/// What the gallery's components show, kept while the style changes.
#[derive(Clone, Copy)]
struct State {
    clicks: Signal<u32>,
    news: Signal<bool>,
    some: Signal<bool>,
    wifi: Signal<bool>,
    size: Signal<&'static str>,
    volume: Signal<f64>,
    name: Signal<String>,
    secret: Signal<String>,
    notes: Signal<String>,
    quantity: Signal<u32>,
    city: Signal<Option<&'static str>>,
}

impl State {
    fn new() -> Self {
        Self {
            clicks: signal(0),
            news: signal(true),
            some: signal(false),
            wifi: signal(true),
            size: signal("Medium"),
            volume: signal(40.0),
            name: signal(String::new()),
            secret: signal(String::new()),
            notes: signal(String::new()),
            quantity: signal(1),
            city: signal(None),
        }
    }
}

/// What floats over the interface.
fn layers(disabled: Signal<bool>) -> Element {
    let off = move || disabled.get();
    let toasts = toaster();
    let help = signal(false);
    let ask = signal(false);
    let wrap = signal(true);
    section(
        "Layers",
        (
            menu_button("Menu", move || {
                Menu::new()
                    .item(MenuItem::new("Copy").shortcut("Ctrl+C"))
                    .item(MenuItem::new("Unavailable").disabled(true))
                    .separator()
                    .item(MenuItem::checkbox("Wrap lines", wrap))
                    .item(MenuItem::submenu("More", || {
                        Menu::new().item(MenuItem::new("Properties"))
                    }))
            })
            .disabled(off),
            popover(
                help,
                button("Popover")
                    .disabled(off)
                    .on_click(move || help.update(|open| *open = !*open)),
                || text("A panel beside what opened it."),
            )
            .accessible_label("Help"),
            button("Dialog")
                .disabled(off)
                .on_click(move || ask.set(true)),
            button("Toast").disabled(off).on_click(move || {
                toasts.show(Toast::new("Saved").close_button("Dismiss"));
            }),
            context_menu(text("Right-click here"), || {
                Menu::new().item(MenuItem::new("Paste"))
            })
            .accessible_label("Actions"),
            dialog(ask, "A question", move || {
                column((
                    text("Nothing else can be used while it is open."),
                    button("Close").on_click(move || ask.set(false)),
                ))
                .gap(12.0)
            }),
            toast_host(toasts),
        ),
    )
}

fn components(state: State, disabled: Signal<bool>) -> Element {
    let off = move || disabled.get();
    let click = move || state.clicks.update(|clicks| *clicks += 1);
    column((
        section(
            "Buttons",
            (
                button("Normal").disabled(off).on_click(click),
                button("Primary")
                    .emphasis(Emphasis::Primary)
                    .disabled(off)
                    .on_click(click),
                button("Danger")
                    .emphasis(Emphasis::Danger)
                    .disabled(off)
                    .on_click(click),
                button("Subtle")
                    .emphasis(Emphasis::Subtle)
                    .disabled(off)
                    .on_click(click),
                text(move || format!("Clicks: {}", state.clicks.get())),
            ),
        ),
        layers(disabled),
        section(
            "On and off",
            (
                checkbox(state.news, "News").disabled(off),
                checkbox(state.some, "Some items")
                    .mixed(move || !state.some.get())
                    .disabled(off),
                switch(state.wifi, "Wi-Fi").disabled(off),
                radio_group(
                    row(["Small", "Medium", "Large"]
                        .map(|size| radio(state.size, size, size).disabled(off)))
                    .gap(12.0),
                )
                .accessible_label("Size"),
            ),
        ),
        section(
            "Ranges",
            (
                slider(state.volume)
                    .range(0.0..=100.0)
                    .step(1.0)
                    .accessible_label("Volume")
                    .value_text(|value| format!("{value} %"))
                    .width(Length::Px(220.0))
                    .disabled(off),
                text(move || format!("{} %", state.volume.get())),
                progress_bar(move || Some(state.volume.get() / 100.0))
                    .accessible_label("Loaded")
                    .width(Length::Px(160.0)),
                progress_bar(|| None)
                    .accessible_label("Waiting")
                    .width(Length::Px(160.0)),
            ),
        ),
        section(
            "Fields",
            (
                text_field(state.name)
                    .accessible_label("Name")
                    .placeholder("Name")
                    .disabled(off),
                text_field(state.secret)
                    .password(true)
                    .accessible_label("Password")
                    .placeholder("Password")
                    .disabled(off),
                number_field(state.quantity)
                    .range(0.0..=99.0)
                    .accessible_label("Quantity")
                    .disabled(off),
                select(state.city, || {
                    [
                        "Lisbon",
                        "Maputo",
                        "Porto Alegre",
                        "Praia",
                        "Recife",
                        "Luanda",
                    ]
                    .map(|city| SelectOption::new(Some(city), city))
                    .to_vec()
                })
                .placeholder("City")
                .accessible_label("City")
                .disabled(off),
                text_field(state.notes)
                    .multiline()
                    .accessible_label("Notes")
                    .placeholder("Notes")
                    .width(Length::Px(340.0))
                    .disabled(off),
            ),
        ),
        section(
            "Images",
            (
                image(picture())
                    .corner_radius(12.0)
                    .accessible_label("A colored checkerboard"),
                image(picture())
                    .fit(Fit::Cover)
                    .width(Length::Px(160.0))
                    .height(Length::Px(64.0))
                    .corner_radius(8.0)
                    .accessible_label("The checkerboard, cropped"),
            ),
        ),
    ))
    .gap(24.0)
}

pub fn gallery() -> impl View {
    let style = signal(Style::Balanced);
    let mode = signal(None::<Mode>);
    let disabled = signal(false);
    let state = State::new();
    let choice = use_theme_choice();
    // The theme follows the two choices.
    effect(move || {
        let variant = match style.get() {
            Style::Neutral => Variant::Neutral,
            Style::Glass => Variant::Glass,
            Style::Balanced | Style::Unstyled => Variant::Balanced,
        };
        choice.set(match mode.get() {
            None => ThemeChoice::FollowSystem(variant),
            Some(mode) => ThemeChoice::fixed(Theme::vitral(variant, mode)),
        });
    });
    column((
        row((
            select(style, || {
                vec![
                    SelectOption::new(Style::Neutral, "Neutral"),
                    SelectOption::new(Style::Balanced, "Balanced"),
                    SelectOption::new(Style::Glass, "Glass"),
                    SelectOption::new(Style::Unstyled, "Unstyled"),
                ]
            })
            .accessible_label("Style"),
            select(mode, || {
                vec![
                    SelectOption::new(None, "System"),
                    SelectOption::new(Some(Mode::Light), "Light"),
                    SelectOption::new(Some(Mode::Dark), "Dark"),
                    SelectOption::new(Some(Mode::HighContrastLight), "High contrast light"),
                    SelectOption::new(Some(Mode::HighContrastDark), "High contrast dark"),
                ]
            })
            .accessible_label("Mode"),
            switch(disabled, "Disable all"),
        ))
        .gap(16.0)
        .wrap()
        .align_items(Align::Center),
        // A component keeps the look it was built with, so they are built again.
        dynamic(move || {
            provide_look(if style.get() == Style::Unstyled {
                Look::unstyled()
            } else {
                Look::default()
            });
            components(state, disabled)
        }),
    ))
    .gap(24.0)
    .padding(24.0)
    .grow(1.0)
    .scroll(ScrollAxes::Vertical)
}

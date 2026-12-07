//! Interactive showcase of Vitral's own variants (Neutral, Balanced, Glass) and the four
//! operating-system looks (Windows 11 Fluent, macOS, GNOME Adwaita, KDE Breeze).
//!
//! Run with `cargo run -p vitral --features system-themes --example system_themes`.

use vitral::prelude::*;
use vitral::{theme_adwaita, theme_breeze, theme_fluent, theme_macos};

fn main() -> vitral::Result {
    App::new()
        .theme(system_theme_choice())
        .window(
            WindowOptions::new("System Themes").size(900.0, 720.0),
            system_themes,
        )
        .run()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookChoice {
    VitralNeutral,
    VitralBalanced,
    VitralGlass,
    Fluent,
    MacOS,
    Adwaita,
    Breeze,
}

impl LookChoice {
    fn resolve_theme(self, mode: Option<Mode>) -> ThemeChoice {
        match (self, mode) {
            (LookChoice::VitralNeutral, None) => ThemeChoice::FollowSystem(Variant::Neutral),
            (LookChoice::VitralNeutral, Some(mode)) => {
                ThemeChoice::fixed(Theme::vitral(Variant::Neutral, mode))
            }
            (LookChoice::VitralBalanced, None) => ThemeChoice::FollowSystem(Variant::Balanced),
            (LookChoice::VitralBalanced, Some(mode)) => {
                ThemeChoice::fixed(Theme::vitral(Variant::Balanced, mode))
            }
            (LookChoice::VitralGlass, None) => ThemeChoice::FollowSystem(Variant::Glass),
            (LookChoice::VitralGlass, Some(mode)) => {
                ThemeChoice::fixed(Theme::vitral(Variant::Glass, mode))
            }
            (LookChoice::Fluent, None) => theme_fluent::theme_choice(),
            (LookChoice::Fluent, Some(mode)) => ThemeChoice::fixed(theme_fluent::theme(mode)),
            (LookChoice::MacOS, None) => theme_macos::theme_choice(),
            (LookChoice::MacOS, Some(mode)) => ThemeChoice::fixed(theme_macos::theme(mode)),
            (LookChoice::Adwaita, None) => theme_adwaita::theme_choice(),
            (LookChoice::Adwaita, Some(mode)) => ThemeChoice::fixed(theme_adwaita::theme(mode)),
            (LookChoice::Breeze, None) => theme_breeze::theme_choice(),
            (LookChoice::Breeze, Some(mode)) => ThemeChoice::fixed(theme_breeze::theme(mode)),
        }
    }

    fn look(self) -> Look {
        match self {
            LookChoice::VitralNeutral | LookChoice::VitralBalanced | LookChoice::VitralGlass => {
                Look::vitral()
            }
            LookChoice::Fluent => theme_fluent::look(),
            LookChoice::MacOS => theme_macos::look(),
            LookChoice::Adwaita => theme_adwaita::look(),
            LookChoice::Breeze => theme_breeze::look(),
        }
    }
}

#[derive(Clone, Copy)]
struct DemoState {
    clicks: Signal<u32>,
    checked: Signal<bool>,
    switched: Signal<bool>,
    radio_value: Signal<&'static str>,
    volume: Signal<f64>,
    name: Signal<String>,
    count: Signal<u32>,
    region: Signal<Option<&'static str>>,
    tab_index: Signal<usize>,
    tree_selection: Signal<Option<&'static str>>,
    tree_expanded: Signal<Vec<&'static str>>,
    grid_selection: Signal<Option<(usize, usize)>>,
}

impl DemoState {
    fn new() -> Self {
        Self {
            clicks: signal(0),
            checked: signal(true),
            switched: signal(true),
            radio_value: signal("Standard"),
            volume: signal(55.0),
            name: signal("Ada".to_owned()),
            count: signal(3),
            region: signal(Some("North")),
            tab_index: signal(0),
            tree_selection: signal(Some("themes")),
            tree_expanded: signal(vec!["root"]),
            grid_selection: signal(Some((0, 0))),
        }
    }
}

fn section(title: &'static str, content: impl vitral::view::Children) -> Element {
    let theme = use_theme();
    column((
        text(title)
            .font_size(15.0)
            .bold()
            .color(move || theme.get().colors.text),
        row(content).gap(12.0).wrap().align_items(Align::Center),
    ))
    .gap(8.0)
}

fn showcase(state: DemoState) -> Element {
    let toasts = toaster();
    let open_popover = signal(false);
    let open_dialog = signal(false);
    let wrap = signal(true);
    let click = move || state.clicks.update(|n| *n += 1);
    let rows = vec![
        ("Controls", "Buttons, fields, toggles"),
        ("Layers", "Menus, dialogs, toasts"),
        ("Views", "Tabs, trees, grids"),
    ];
    let grid_rows = rows.clone();

    column((
        section(
            "Buttons and layers",
            (
                button("Normal").on_click(click),
                button("Primary")
                    .emphasis(Emphasis::Primary)
                    .on_click(click),
                button("Danger").emphasis(Emphasis::Danger).on_click(click),
                button("Subtle").emphasis(Emphasis::Subtle).on_click(click),
                text(move || format!("Clicks: {}", state.clicks.get())),
                menu_button("Menu", move || {
                    Menu::new()
                        .item(MenuItem::new("Refresh").shortcut("Ctrl+R"))
                        .item(MenuItem::checkbox("Wrap", wrap))
                        .separator()
                        .item(MenuItem::new("Archive"))
                }),
                popover(
                    open_popover,
                    button("Popover").on_click(move || open_popover.update(|v| *v = !*v)),
                    || text("Floating panel using the active look."),
                )
                .accessible_label("Details"),
                button("Dialog").on_click(move || open_dialog.set(true)),
                button("Toast").on_click(move || {
                    toasts.show(
                        Toast::new("Saved preferences")
                            .kind(ToastKind::Success)
                            .close_button("Dismiss"),
                    );
                }),
                dialog(open_dialog, "Theme preview", move || {
                    column((
                        text("Dialogs follow the active look and mode."),
                        button("Close")
                            .emphasis(Emphasis::Primary)
                            .on_click(move || open_dialog.set(false)),
                    ))
                    .gap(12.0)
                }),
                toast_host(toasts),
            ),
        ),
        section(
            "Selection and ranges",
            (
                checkbox(state.checked, "Enable sync"),
                switch(state.switched, "Notifications"),
                radio_group(
                    row(["Compact", "Standard", "Comfort"]
                        .map(|opt| radio(state.radio_value, opt, opt)))
                    .gap(10.0),
                )
                .accessible_label("Density"),
                slider(state.volume)
                    .range(0.0..=100.0)
                    .step(5.0)
                    .accessible_label("Volume")
                    .width(Length::Px(180.0)),
                progress_bar(move || Some(state.volume.get() / 100.0))
                    .accessible_label("Level")
                    .width(Length::Px(140.0)),
            ),
        ),
        section(
            "Fields",
            (
                text_field(state.name)
                    .accessible_label("Name")
                    .placeholder("Name"),
                number_field(state.count)
                    .range(0.0..=99.0)
                    .accessible_label("Count"),
                select(state.region, || {
                    vec![
                        SelectOption::new(Some("North"), "North"),
                        SelectOption::new(Some("South"), "South"),
                        SelectOption::new(Some("West"), "West"),
                    ]
                })
                .accessible_label("Region"),
            ),
        ),
        section(
            "Tabs, tree and grid",
            (
                container(tabs(
                    "Sections",
                    state.tab_index,
                    vec![
                        Tab::new("Overview", || text("Overview panel").padding(8.0)),
                        Tab::new("Details", || text("Details panel").padding(8.0)),
                    ],
                ))
                .width(Length::Px(240.0))
                .height(Length::Px(96.0)),
                container(tree_view(
                    "Navigation",
                    || {
                        vec![TreeItem::new("root", "Workspace").children(vec![
                            TreeItem::new("themes", "Themes"),
                            TreeItem::new("looks", "Looks"),
                        ])]
                    },
                    state.tree_selection,
                    state.tree_expanded,
                ))
                .width(Length::Px(200.0))
                .height(Length::Px(96.0)),
                container(data_grid(
                    "Components",
                    vec![
                        GridColumn::new("Area", 110.0),
                        GridColumn::new("Summary", 190.0),
                    ],
                    move || (0..rows.len()).collect(),
                    state.grid_selection,
                    move |row_idx, col| match col {
                        0 => grid_rows[*row_idx].0.to_owned(),
                        _ => grid_rows[*row_idx].1.to_owned(),
                    },
                ))
                .width(Length::Px(320.0))
                .height(Length::Px(140.0)),
            ),
        ),
    ))
    .gap(20.0)
}

pub fn system_themes() -> impl View {
    let look_choice = signal(LookChoice::Fluent);
    let mode_choice = signal(None::<Mode>);
    let state = DemoState::new();
    let choice = use_theme_choice();
    let theme = use_theme();

    effect(move || {
        choice.set(look_choice.get().resolve_theme(mode_choice.get()));
    });

    column((
        row((
            select(look_choice, || {
                vec![
                    SelectOption::new(LookChoice::VitralNeutral, "Vitral Neutral"),
                    SelectOption::new(LookChoice::VitralBalanced, "Vitral Balanced"),
                    SelectOption::new(LookChoice::VitralGlass, "Vitral Glass"),
                    SelectOption::new(LookChoice::Fluent, "Windows 11 (Fluent)"),
                    SelectOption::new(LookChoice::MacOS, "macOS"),
                    SelectOption::new(LookChoice::Adwaita, "GNOME (Adwaita)"),
                    SelectOption::new(LookChoice::Breeze, "KDE (Breeze)"),
                ]
            })
            .accessible_label("Look"),
            select(mode_choice, || {
                vec![
                    SelectOption::new(None, "System"),
                    SelectOption::new(Some(Mode::Light), "Light"),
                    SelectOption::new(Some(Mode::Dark), "Dark"),
                    SelectOption::new(Some(Mode::HighContrastLight), "High contrast light"),
                    SelectOption::new(Some(Mode::HighContrastDark), "High contrast dark"),
                ]
            })
            .accessible_label("Mode"),
            text(move || format!("{:?} · {:?}", look_choice.get(), theme.get().mode)),
        ))
        .gap(12.0)
        .wrap()
        .align_items(Align::Center),
        dynamic(move || {
            provide_look(look_choice.get().look());
            showcase(state)
        }),
    ))
    .gap(20.0)
    .padding(24.0)
    .grow(1.0)
    .scroll(ScrollAxes::Vertical)
}

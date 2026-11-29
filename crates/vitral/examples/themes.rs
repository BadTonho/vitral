//! A theme gallery: Vitral's theme in its three variants and four modes, switched at run time,
//! or following the system's light or dark mode, accent color and text size.
//!
//! Run with `cargo run -p vitral --example themes`.

use vitral::prelude::*;
use vitral::theme::{ColorRoles, Layer};

fn main() -> vitral::Result {
    App::new()
        .window(WindowOptions::new("Themes").size(640.0, 560.0), themes)
        .run()
}

/// The choices of theme, one of which is the window's.
fn choices(label: &'static str, options: [(&'static str, ThemeChoice); 3]) -> Element {
    let theme = use_theme();
    let current = use_theme_choice();
    column((
        text(label)
            .font_size(13.0)
            .color(move || theme.get().colors.muted_text),
        radio_group(
            row(options.map(|(name, choice)| radio(current, choice, name)))
                .gap(16.0)
                .wrap(),
        )
        .accessible_label(label),
    ))
    .gap(6.0)
}

fn swatch(name: &'static str, color: fn(&ColorRoles) -> Color) -> Element {
    let theme = use_theme();
    row((
        empty()
            .size(28.0, 28.0)
            .corner_radius(move || Corners::all(theme.get().shape.radii.small))
            .background(move || color(&theme.get().colors))
            .border(move || Border::new(1.0, theme.get().colors.border)),
        text(name),
    ))
    .gap(8.0)
    .align_items(Align::Center)
}

pub fn themes() -> impl View {
    let theme = use_theme();
    let fixed = |variant, mode| ThemeChoice::fixed(Theme::vitral(variant, mode));
    column((
        choices(
            "Follow the system",
            [
                ("Neutral", ThemeChoice::FollowSystem(Variant::Neutral)),
                ("Balanced", ThemeChoice::FollowSystem(Variant::Balanced)),
                ("Glass", ThemeChoice::FollowSystem(Variant::Glass)),
            ],
        ),
        choices(
            "Fixed",
            [
                ("Light", fixed(Variant::Balanced, Mode::Light)),
                ("Dark", fixed(Variant::Balanced, Mode::Dark)),
                (
                    "High contrast",
                    fixed(Variant::Balanced, Mode::HighContrastDark),
                ),
            ],
        ),
        column((
            swatch("Surface", |colors| colors.surface),
            swatch("Raised surface", |colors| colors.raised_surface),
            swatch("Accent", |colors| colors.accent),
            swatch("Danger", |colors| colors.danger),
            swatch("Warning", |colors| colors.warning),
            swatch("Success", |colors| colors.success),
            swatch("Selection", |colors| colors.selection),
        ))
        .gap(6.0),
        container(text(move || {
            let theme = theme.get();
            let floating = theme.materials.get(Layer::Floating);
            format!(
                "{:?} · {:?} · floating layers {}",
                theme.variant,
                theme.mode,
                if floating.is_translucent() {
                    "translucent"
                } else {
                    "opaque"
                }
            )
        }))
        .padding(10.0)
        .corner_radius(move || Corners::all(theme.get().shape.radii.large))
        .background(move || theme.get().materials.get(Layer::Floating).fallback())
        .shadow(move || theme.get().elevation.shadow(3)),
    ))
    .gap(12.0)
    .padding(24.0)
    .grow(1.0)
    .scroll(ScrollAxes::Vertical)
}

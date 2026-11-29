//! A dashboard of jobs: progress bars, buttons that move them along, and small charts
//! drawn into images by the application itself.
//!
//! Run with `cargo run -p vitral --example dashboard`.

use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Dashboard").size(640.0, 520.0),
            dashboard,
        )
        .run()
}

const CHART_WIDTH: u32 = 240;
const CHART_HEIGHT: u32 = 64;

/// Bars for `values`, each from 0 to 1, drawn into pixels with a transparent background.
pub fn chart(values: &[f64], color: Color) -> Bitmap {
    let mut pixels = vec![0_u8; (CHART_WIDTH * CHART_HEIGHT * 4) as usize];
    let channel = |value: f32| (value * 255.0).round() as u8;
    let fill = [
        channel(color.r),
        channel(color.g),
        channel(color.b),
        channel(color.a),
    ];
    let slot = CHART_WIDTH / values.len().max(1) as u32;
    for (index, value) in values.iter().enumerate() {
        let height = (value.clamp(0.0, 1.0) * f64::from(CHART_HEIGHT)).round() as u32;
        let start = index as u32 * slot;
        for y in CHART_HEIGHT - height..CHART_HEIGHT {
            for x in start..(start + slot.saturating_sub(4)).min(CHART_WIDTH) {
                let at = ((y * CHART_WIDTH + x) * 4) as usize;
                pixels[at..at + 4].copy_from_slice(&fill);
            }
        }
    }
    Bitmap::from_rgba8(CHART_WIDTH, CHART_HEIGHT, pixels).expect("the pixels match the size")
}

/// A card about one job: its progress, and a chart of its recent speed.
fn card(name: &'static str, done: Signal<Option<f64>>, speeds: [f64; 8]) -> Element {
    let theme = use_theme();
    let accent = memo(move || theme.get().colors.accent);
    column((
        text(name).bold(),
        text(move || match done.get() {
            Some(done) => format!("{:.0} % done", done * 100.0),
            None => "Waiting to start".to_owned(),
        })
        .color(move || theme.get().colors.muted_text),
        progress_bar(move || done.get()).accessible_label(name),
        image(move || chart(&speeds, accent.get()))
            .pixel_density(1.0)
            .accessible_label(format!("{name}: speed over the last eight hours")),
        row((
            button("Advance").on_click(move || {
                done.update(|done| *done = Some((done.unwrap_or(0.0) + 0.1).min(1.0)));
            }),
            button("Reset")
                .emphasis(Emphasis::Subtle)
                .on_click(move || done.set(None)),
        ))
        .gap(8.0),
    ))
    .gap(8.0)
    .padding(16.0)
    .width(Length::Px(280.0))
    .background(move || theme.get().colors.raised_surface)
    .corner_radius(move || Corners::all(theme.get().shape.radii.large))
}

pub fn dashboard() -> impl View {
    column((
        text("Jobs").font_size(20.0).bold(),
        row((
            card(
                "Backup",
                signal(Some(0.4)),
                [0.2, 0.5, 0.4, 0.7, 0.9, 0.6, 0.8, 1.0],
            ),
            card(
                "Video export",
                signal(Some(0.85)),
                [0.9, 0.8, 0.85, 0.6, 0.5, 0.4, 0.45, 0.3],
            ),
            card("Search index", signal(None), [0.1; 8]),
        ))
        .gap(16.0)
        .wrap(),
    ))
    .gap(16.0)
    .padding(24.0)
    .grow(1.0)
    .scroll(ScrollAxes::Vertical)
}

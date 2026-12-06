//! A sales dashboard: monthly revenue by region as bars or lines, the share of each product
//! as a donut, and visits on a logarithmic scale. The region filter and the "Add a month"
//! button change the data, and every chart follows.
//!
//! Hover a chart to read its values, or focus it with Tab and move with the arrow keys.
//!
//! Run with `cargo run -p vitral --example sales_dashboard --features charts`.

use vitral::{
    charts::{ChartData, ChartKind, ScaleKind, Series, Slice, chart, pie_chart},
    prelude::*,
};

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Sales").size(1000.0, 700.0),
            sales_dashboard,
        )
        .run()
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const REGIONS: [&str; 3] = ["North", "South", "West"];

/// Made-up revenue in thousands, steady enough to read as a trend.
fn revenue(region: usize, month: usize) -> f64 {
    let base = [120.0, 90.0, 70.0][region];
    let season = ((month as f64 + region as f64) * 0.9).sin() * 18.0;
    (base + month as f64 * 6.5 + season).round()
}

fn money(value: f64) -> String {
    format!("${value:.0}k")
}

pub fn sales_dashboard() -> impl View {
    let months = signal(6_usize);
    let region = signal(None::<usize>);
    let lines = signal(false);

    let revenue_data = move || {
        let shown = months.get();
        let mut data = ChartData::new().categories(MONTHS[..shown].iter().copied());
        for (index, name) in REGIONS.iter().enumerate() {
            if region.get().is_none_or(|only| only == index) {
                data = data.series(Series::values(
                    *name,
                    (0..shown).map(|month| revenue(index, month)),
                ));
            }
        }
        data
    };
    let products = move || {
        let shown = months.get() as f64;
        vec![
            Slice::new("Subscriptions", 420.0 + shown * 30.0),
            Slice::new("Hardware", 260.0 + shown * 8.0),
            Slice::new("Services", 180.0 + shown * 14.0),
            Slice::new("Training", 60.0 + shown * 4.0),
        ]
    };
    let visits = move || {
        ChartData::new().series(Series::points(
            "Visits",
            (0..months.get()).map(|month| (month as f64 + 1.0, 40.0 * 2.2_f64.powi(month as i32))),
        ))
    };

    let revenue_chart = dynamic(move || {
        let kind = if lines.get() {
            ChartKind::Line
        } else {
            ChartKind::Bar
        };
        chart(kind, "Revenue by region", revenue_data)
            .description("Monthly revenue in thousands of dollars, by region")
            .format_value(money)
            .into_element()
            .grow(1.0)
    });

    column((
        row((
            text("Sales overview").font_size(20.0).bold().grow(1.0),
            select(region, || {
                std::iter::once(SelectOption::new(None, "All regions"))
                    .chain(
                        REGIONS
                            .iter()
                            .enumerate()
                            .map(|(index, name)| SelectOption::new(Some(index), *name)),
                    )
                    .collect()
            })
            .accessible_label("Region"),
            switch(lines, "Lines"),
            button("Add a month")
                .on_click(move || months.update(|shown| *shown = (*shown + 1).min(12))),
            button("Reset").on_click(move || months.set(6)),
        ))
        .gap(12.0)
        .align_items(Align::Center),
        container(revenue_chart).grow(1.0),
        row((
            column((
                text("Revenue by product").bold(),
                pie_chart("Revenue by product", products)
                    .donut(0.6)
                    .format_value(money)
                    .into_element()
                    .grow(1.0),
            ))
            .gap(8.0)
            .grow(1.0),
            column((
                text("Visits (logarithmic)").bold(),
                chart(ChartKind::Scatter, "Visits per month", visits)
                    .y_scale(ScaleKind::Log)
                    .description("Visits more than double every month")
                    .into_element()
                    .grow(1.0),
            ))
            .gap(8.0)
            .grow(1.0),
        ))
        .gap(24.0)
        .grow(1.0),
    ))
    .gap(16.0)
    .padding(20.0)
    .grow(1.0)
}

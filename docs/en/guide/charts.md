# Charts

The `charts` feature adds `vitral-charts`, re-exported as `vitral::charts`. It draws line, area, bar, stacked bar and scatter charts, plus pies and donuts:

```toml
vitral = { version = "0.0.6", features = ["charts"] }
```

## Data

A chart shows `ChartData`, built from series. A series has a name and either one value per category (`Series::values`) or points with their own x (`Series::points`):

```rust
use vitral::charts::{ChartData, ChartKind, Series, chart};

let sales = ChartData::new()
    .categories(["Jan", "Feb", "Mar"])
    .series(Series::values("North", [120.0, 135.0, 150.0]))
    .series(Series::values("South", [90.0, 110.0, 95.0]));

chart(ChartKind::Bar, "Sales by region", sales)
    .description("North grows every month; South peaks in February.")
    .format_value(|value| format!("${value:.0}k"))
```

To follow signals, pass a closure that builds the data instead of the data itself. The chart redraws when a signal it read changes:

```rust
let region = signal(None::<usize>);
chart(ChartKind::Line, "Revenue", move || revenue_for(region.get()))
```

## Kinds and options

| `ChartKind` | Draws |
| --- | --- |
| `Line` | A line through each series' points. |
| `Area` | Lines with the area below them filled. |
| `Bar` | Bars side by side in each category. |
| `StackedBar` | Bars stacked in each category; negative values go down. |
| `Scatter` | A dot at each point. |

- `y_scale(ScaleKind::Log)` uses a logarithmic scale; `y_range(min, max)` fixes the range; `y_ticks(count)` asks for about that many ticks. Ticks are "nice" numbers: 1, 2 or 5 times a power of ten.
- `legend(false)` and `grid(false)` hide the legend and the grid lines.
- `format_value` writes the numbers on the axis, in the tooltip and in what screen readers hear, so units and the user's number format come from the application.
- `Series::color` overrides a series' color. Otherwise colors come from the theme's `data` colors, eight colors chosen to be told apart and to keep a contrast of at least 4.5:1 against the surface, in every mode.

## Pies and donuts

```rust
use vitral::charts::{Slice, pie_chart};

pie_chart("Revenue by product", vec![
    Slice::new("Subscriptions", 420.0),
    Slice::new("Hardware", 260.0),
    Slice::new("Services", 180.0),
])
.donut(0.6) // the hole, as a part of the radius
.format_value(|value| format!("${value:.0}k"))
```

The legend lists each slice with its share, written by `format_share`.

## Interaction and accessibility

- Hovering shows a tooltip with the values under the pointer: every series in a category, or the nearest point, or the slice.
- A chart takes focus. The arrow keys move between categories, points or slices, Home and End go to the first and last, and Escape hides the tooltip. Each step shows the tooltip, and its text is announced politely, as a status.
- A chart is a `Figure` named by its label, with the description given by the application, so write a description that says what the chart shows.

## Example

```sh
cargo run -p vitral --example sales_dashboard --features charts
```

A dashboard with revenue by region (bars or lines, filtered by a select), a donut of products and a logarithmic scatter of visits.

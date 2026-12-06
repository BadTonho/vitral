//! Charts for the Vitral UI framework: lines, areas, grouped and stacked bars, scatter plots,
//! pies and donuts, drawn on a canvas with the theme's data colors.
//!
//! ```
//! use vitral_charts::{ChartData, ChartKind, Series, chart};
//!
//! let sales = ChartData::new()
//!     .categories(["Jan", "Feb", "Mar"])
//!     .series(Series::values("North", [120.0, 135.0, 150.0]))
//!     .series(Series::values("South", [90.0, 110.0, 95.0]));
//! let view = chart(ChartKind::Bar, "Sales by region", sales)
//!     .description("North grows every month; South peaks in February.");
//! ```
//!
//! Charts follow signals when given a closure instead of fixed data. Hovering shows the
//! values under the pointer; with the keyboard, the arrow keys move between categories or
//! points and announce their values. Every label comes from the application: category and
//! series names, and, through [`Chart::format_value`], how numbers are written.

mod model;
mod pie;
mod scale;
mod view;

pub use model::{
    ChartData, ChartKind, Hover, Mark, Plot, PlotOptions, Series, XAxis, category_count, describe,
};
pub use pie::{Pie, Slice, Wedge, format_share};
pub use scale::{Scale, ScaleKind, decimals, format_value, log_domain, nice_domain, ticks};
pub use view::{Chart, DataSource, PieChart, chart, pie_chart};

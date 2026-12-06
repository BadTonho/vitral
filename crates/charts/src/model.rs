//! What a chart shows, as plain data: series, and where each of their marks goes for a given
//! size. Drawing and hit testing both read this model, so they always agree.

use crate::scale::{Scale, ScaleKind, format_value, log_domain, nice_domain, ticks};
use vitral_core::{Color, Point, Rect, Size};

/// One named set of values.
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub name: String,
    /// Each point's position along the horizontal axis and its value. For charts with
    /// categories, the position is the category's index.
    pub points: Vec<(f64, f64)>,
    /// Its color; by default the theme's data colors, in order.
    pub color: Option<Color>,
}

impl Series {
    /// Values for consecutive categories, starting with the first.
    pub fn values(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            name: name.into(),
            points: values
                .into_iter()
                .enumerate()
                .map(|(index, value)| (index as f64, value))
                .collect(),
            color: None,
        }
    }

    /// Points on two numeric axes, for scatter plots and lines over numbers.
    pub fn points(name: impl Into<String>, points: impl IntoIterator<Item = (f64, f64)>) -> Self {
        Self {
            name: name.into(),
            points: points.into_iter().collect(),
            color: None,
        }
    }

    #[must_use]
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// What a chart plots: series, and the names of the categories along the horizontal axis
/// when it has them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChartData {
    pub categories: Vec<String>,
    pub series: Vec<Series>,
}

impl ChartData {
    pub fn new() -> Self {
        Self::default()
    }

    /// Names the categories, such as months or products, in order.
    #[must_use]
    pub fn categories<S: Into<String>>(mut self, categories: impl IntoIterator<Item = S>) -> Self {
        self.categories = categories.into_iter().map(Into::into).collect();
        self
    }

    #[must_use]
    pub fn series(mut self, series: Series) -> Self {
        self.series.push(series);
        self
    }
}

/// How the series are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartKind {
    /// Lines through each series' points.
    #[default]
    Line,
    /// Lines with the area below them filled.
    Area,
    /// Bars side by side in each category.
    Bar,
    /// Bars stacked in each category, positive values up and negative ones down.
    StackedBar,
    /// A dot at each point.
    Scatter,
}

impl ChartKind {
    fn is_bar(self) -> bool {
        matches!(self, ChartKind::Bar | ChartKind::StackedBar)
    }
}

/// The settings that shape the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotOptions {
    pub kind: ChartKind,
    pub y_scale: ScaleKind,
    /// The value range, instead of one that fits the data.
    pub y_range: Option<(f64, f64)>,
    /// About how many ticks the value axis gets.
    pub y_ticks: usize,
}

impl Default for PlotOptions {
    fn default() -> Self {
        Self {
            kind: ChartKind::Line,
            y_scale: ScaleKind::Linear,
            y_range: None,
            y_ticks: 5,
        }
    }
}

/// The horizontal axis: named categories, each a band of equal width, or numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum XAxis {
    Categories {
        count: usize,
        band: f32,
    },
    Numbers {
        scale: Scale,
        ticks: Vec<f64>,
        step: f64,
    },
}

/// One thing drawn for the data.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Line {
        series: usize,
        points: Vec<Point>,
    },
    Area {
        series: usize,
        points: Vec<Point>,
        baseline: f32,
    },
    Bar {
        series: usize,
        index: usize,
        rect: Rect,
    },
    Dot {
        series: usize,
        index: usize,
        center: Point,
    },
}

/// What is under the pointer or chosen with the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    /// A category, with every series' value in it.
    Category(usize),
    /// One point of one series.
    Point { series: usize, index: usize },
}

/// Where everything goes in a plot area of `size`.
#[derive(Clone, Debug, PartialEq)]
pub struct Plot {
    pub size: Size,
    pub y: Scale,
    pub y_ticks: Vec<f64>,
    pub y_step: f64,
    pub x: XAxis,
    pub marks: Vec<Mark>,
}

/// Room left inside the plot area so dots and lines at the edges are not cut in half.
const EDGE: f32 = 6.0;
/// The share of a category band bars fill.
const BAR_FILL: f32 = 0.7;
/// How close the pointer must be to a point to pick it, in logical pixels.
const PICK_DISTANCE: f32 = 24.0;

fn finite(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    values
        .filter(|value| value.is_finite())
        .fold(None, |range, value| match range {
            None => Some((value, value)),
            Some((low, high)) => Some((low.min(value), high.max(value))),
        })
}

/// The top of each stack of positive values and the bottom of each stack of negative ones,
/// per category.
fn stack_extents(data: &ChartData, count: usize) -> (Vec<f64>, Vec<f64>) {
    let mut up = vec![0.0; count];
    let mut down = vec![0.0; count];
    for series in &data.series {
        for &(x, value) in &series.points {
            let index = x.round();
            if index < 0.0 || index as usize >= count || !value.is_finite() {
                continue;
            }
            if value >= 0.0 {
                up[index as usize] += value;
            } else {
                down[index as usize] += value;
            }
        }
    }
    (up, down)
}

/// Where the keyboard enters `len` items with nothing hovered: an arrow forward goes to the
/// first and back to the last; a jump, such as End or Home, goes to that end.
fn entry(step: isize, len: usize) -> usize {
    let forward = step > 0;
    let jump = step.unsigned_abs() > 1;
    if forward == jump { len - 1 } else { 0 }
}

/// How many categories the data has: the names given, or the most points in a series.
pub fn category_count(data: &ChartData) -> usize {
    let longest = data
        .series
        .iter()
        .flat_map(|series| series.points.iter())
        .filter(|&&(x, _)| x >= 0.0 && x.is_finite())
        .map(|&(x, _)| x.round() as usize + 1)
        .max()
        .unwrap_or(0);
    data.categories.len().max(longest)
}

impl Plot {
    /// Lays the data out in a plot area of `size`.
    pub fn compute(data: &ChartData, size: Size, options: &PlotOptions) -> Self {
        let categorical = options.kind.is_bar() || !data.categories.is_empty();
        let count = category_count(data);
        let (width, height) = (size.width.max(0.0), size.height.max(0.0));
        // The value range: what the data spans, with zero for bars and areas.
        let values = if options.kind == ChartKind::StackedBar {
            let (up, down) = stack_extents(data, count);
            finite(up.into_iter().chain(down))
        } else {
            finite(
                data.series
                    .iter()
                    .flat_map(|s| s.points.iter().map(|p| p.1)),
            )
        };
        let (mut low, mut high) = values.unwrap_or((0.0, 1.0));
        if matches!(
            options.kind,
            ChartKind::Bar | ChartKind::StackedBar | ChartKind::Area
        ) && options.y_scale == ScaleKind::Linear
        {
            low = low.min(0.0);
            high = high.max(0.0);
        }
        if let Some((from, to)) = options.y_range {
            low = from;
            high = to;
        }
        let range = (height - EDGE, EDGE.min(height));
        let (y, y_ticks, y_step) = match options.y_scale {
            ScaleKind::Linear => {
                let (domain, step) = nice_domain(low, high, options.y_ticks);
                let domain = options.y_range.unwrap_or(domain);
                (
                    Scale::new(ScaleKind::Linear, domain, range),
                    ticks(domain, step),
                    step,
                )
            }
            ScaleKind::Log => {
                let positive = finite(
                    data.series
                        .iter()
                        .flat_map(|s| s.points.iter().map(|p| p.1))
                        .filter(|value| *value > 0.0),
                )
                .unwrap_or((1.0, 10.0));
                let (low, high) = options.y_range.unwrap_or(positive);
                let (domain, ticks) = log_domain(low, high);
                (Scale::new(ScaleKind::Log, domain, range), ticks, 1.0)
            }
        };
        let x = if categorical {
            XAxis::Categories {
                count,
                band: if count == 0 {
                    0.0
                } else {
                    width / count as f32
                },
            }
        } else {
            let (low, high) = finite(
                data.series
                    .iter()
                    .flat_map(|s| s.points.iter().map(|p| p.0)),
            )
            .unwrap_or((0.0, 1.0));
            let (domain, step) = nice_domain(low, high, (width / 90.0).clamp(2.0, 10.0) as usize);
            XAxis::Numbers {
                scale: Scale::new(ScaleKind::Linear, domain, (EDGE, (width - EDGE).max(EDGE))),
                ticks: ticks(domain, step),
                step,
            }
        };
        let mut plot = Self {
            size,
            y,
            y_ticks,
            y_step,
            x,
            marks: Vec::new(),
        };
        plot.marks = plot.layout_marks(data, options.kind, count);
        plot
    }

    /// The horizontal position of `x`: a category's center or a number's place.
    pub fn x_position(&self, x: f64) -> f32 {
        match &self.x {
            XAxis::Categories { band, .. } => band * (x as f32 + 0.5),
            XAxis::Numbers { scale, .. } => scale.map(x),
        }
    }

    fn layout_marks(&self, data: &ChartData, kind: ChartKind, count: usize) -> Vec<Mark> {
        let baseline = self.y.map(match self.y.kind {
            ScaleKind::Linear => 0f64.clamp(self.y.domain.0, self.y.domain.1),
            ScaleKind::Log => self.y.domain.0,
        });
        let point = |x: f64, value: f64| Point::new(self.x_position(x), self.y.map(value));
        let mut marks = Vec::new();
        match kind {
            ChartKind::Line | ChartKind::Area => {
                for (index, series) in data.series.iter().enumerate() {
                    let mut points: Vec<_> = series
                        .points
                        .iter()
                        .filter(|p| p.0.is_finite() && p.1.is_finite())
                        .copied()
                        .collect();
                    points.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let points: Vec<_> = points.iter().map(|p| point(p.0, p.1)).collect();
                    if kind == ChartKind::Area {
                        marks.push(Mark::Area {
                            series: index,
                            points: points.clone(),
                            baseline,
                        });
                    }
                    marks.push(Mark::Line {
                        series: index,
                        points,
                    });
                }
            }
            ChartKind::Scatter => {
                for (index, series) in data.series.iter().enumerate() {
                    for (at, &(x, value)) in series.points.iter().enumerate() {
                        if x.is_finite() && value.is_finite() {
                            marks.push(Mark::Dot {
                                series: index,
                                index: at,
                                center: point(x, value),
                            });
                        }
                    }
                }
            }
            ChartKind::Bar => {
                let XAxis::Categories { band, .. } = self.x else {
                    return marks;
                };
                let groups = data.series.len().max(1) as f32;
                let width = band * BAR_FILL / groups;
                for (index, series) in data.series.iter().enumerate() {
                    for &(x, value) in &series.points {
                        let at = x.round();
                        if at < 0.0 || at as usize >= count || !value.is_finite() {
                            continue;
                        }
                        let left =
                            band * at as f32 + band * (1.0 - BAR_FILL) / 2.0 + width * index as f32;
                        let top = self.y.map(value);
                        marks.push(Mark::Bar {
                            series: index,
                            index: at as usize,
                            rect: Rect::new(left, top.min(baseline), width, (top - baseline).abs()),
                        });
                    }
                }
            }
            ChartKind::StackedBar => {
                let XAxis::Categories { band, .. } = self.x else {
                    return marks;
                };
                let mut up = vec![0.0f64; count];
                let mut down = vec![0.0f64; count];
                let width = band * BAR_FILL;
                for (index, series) in data.series.iter().enumerate() {
                    for &(x, value) in &series.points {
                        let at = x.round();
                        if at < 0.0 || at as usize >= count || !value.is_finite() {
                            continue;
                        }
                        let at = at as usize;
                        let stack = if value >= 0.0 { &mut up } else { &mut down };
                        let start = stack[at];
                        stack[at] += value;
                        let (from, to) = (self.y.map(start), self.y.map(stack[at]));
                        marks.push(Mark::Bar {
                            series: index,
                            index: at,
                            rect: Rect::new(
                                band * at as f32 + band * (1.0 - BAR_FILL) / 2.0,
                                from.min(to),
                                width,
                                (from - to).abs(),
                            ),
                        });
                    }
                }
            }
        }
        marks
    }

    /// What is at `point` in the plot area, if anything: the category under it, or the
    /// nearest point within reach on numeric axes.
    pub fn hover_at(&self, point: Point, data: &ChartData) -> Option<Hover> {
        if point.x < 0.0 || point.y < 0.0 || point.x > self.size.width || point.y > self.size.height
        {
            return None;
        }
        match &self.x {
            XAxis::Categories { count, band } => {
                if *count == 0 || *band <= 0.0 {
                    return None;
                }
                let index = ((point.x / band) as usize).min(count - 1);
                Some(Hover::Category(index))
            }
            XAxis::Numbers { .. } => {
                let mut best: Option<(f32, Hover)> = None;
                for (series, data) in data.series.iter().enumerate() {
                    for (index, &(x, value)) in data.points.iter().enumerate() {
                        if !x.is_finite() || !value.is_finite() {
                            continue;
                        }
                        let at = Point::new(self.x_position(x), self.y.map(value));
                        let distance = ((at.x - point.x).powi(2) + (at.y - point.y).powi(2)).sqrt();
                        if distance <= PICK_DISTANCE
                            && best.is_none_or(|(closest, _)| distance < closest)
                        {
                            best = Some((distance, Hover::Point { series, index }));
                        }
                    }
                }
                best.map(|(_, hover)| hover)
            }
        }
    }

    /// The labels of the vertical axis and their heights.
    pub fn y_labels(&self, format: &dyn Fn(f64) -> String) -> Vec<(String, f32)> {
        self.y_ticks
            .iter()
            .map(|&value| (format(value), self.y.map(value)))
            .collect()
    }

    /// The labels of the horizontal axis and their positions.
    pub fn x_labels(&self, data: &ChartData, format: &dyn Fn(f64) -> String) -> Vec<(String, f32)> {
        match &self.x {
            XAxis::Categories { count, .. } => (0..*count)
                .map(|index| {
                    let name = data
                        .categories
                        .get(index)
                        .cloned()
                        .unwrap_or_else(|| (index + 1).to_string());
                    (name, self.x_position(index as f64))
                })
                .collect(),
            XAxis::Numbers { scale, ticks, .. } => ticks
                .iter()
                .map(|&value| (format(value), scale.map(value)))
                .collect(),
        }
    }

    /// The default way to write a value of the vertical axis.
    pub fn format_y(&self, value: f64) -> String {
        match self.y.kind {
            ScaleKind::Linear => format_value(value, self.y_step),
            ScaleKind::Log => format_value(value, if value < 1.0 { value } else { 1.0 }),
        }
    }

    /// The default way to write a number of the horizontal axis.
    pub fn format_x(&self, value: f64) -> String {
        match &self.x {
            XAxis::Numbers { step, .. } => format_value(value, *step),
            XAxis::Categories { .. } => format_value(value, 1.0),
        }
    }

    /// The hover after moving by `step` (−1 or +1) with the keyboard, from `from`.
    pub fn step_hover(&self, from: Option<Hover>, step: isize, data: &ChartData) -> Option<Hover> {
        match &self.x {
            XAxis::Categories { count, .. } => {
                if *count == 0 {
                    return None;
                }
                let next = match from {
                    Some(Hover::Category(index)) => {
                        (index as isize + step).clamp(0, *count as isize - 1) as usize
                    }
                    _ => entry(step, *count),
                };
                Some(Hover::Category(next))
            }
            XAxis::Numbers { .. } => {
                // Every point of every series, left to right.
                let mut all: Vec<(f64, usize, usize)> = data
                    .series
                    .iter()
                    .enumerate()
                    .flat_map(|(series, s)| {
                        s.points
                            .iter()
                            .enumerate()
                            .filter(|(_, p)| p.0.is_finite() && p.1.is_finite())
                            .map(move |(index, p)| (p.0, series, index))
                    })
                    .collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                if all.is_empty() {
                    return None;
                }
                let current = from.and_then(|hover| {
                    all.iter()
                        .position(|&(_, series, index)| hover == Hover::Point { series, index })
                });
                let next = match current {
                    Some(at) => (at as isize + step).clamp(0, all.len() as isize - 1) as usize,
                    None => entry(step, all.len()),
                };
                let (_, series, index) = all[next];
                Some(Hover::Point { series, index })
            }
        }
    }
}

/// The lines a tooltip shows for `hover`: a heading, then each series' value.
pub fn describe(
    hover: Hover,
    data: &ChartData,
    plot: &Plot,
    format: &dyn Fn(f64) -> String,
) -> Vec<String> {
    match hover {
        Hover::Category(index) => {
            let mut lines = vec![
                data.categories
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| (index + 1).to_string()),
            ];
            for series in &data.series {
                if let Some(&(_, value)) = series
                    .points
                    .iter()
                    .find(|p| p.0.round() as usize == index && p.0 >= 0.0)
                {
                    lines.push(format!("{}: {}", series.name, format(value)));
                }
            }
            lines
        }
        Hover::Point { series, index } => {
            let Some(data_series) = data.series.get(series) else {
                return Vec::new();
            };
            let Some(&(x, value)) = data_series.points.get(index) else {
                return Vec::new();
            };
            vec![
                data_series.name.clone(),
                format!("{}, {}", plot.format_x(x), format(value)),
            ]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sales() -> ChartData {
        ChartData::new()
            .categories(["Jan", "Feb", "Mar"])
            .series(Series::values("North", [10.0, 20.0, 30.0]))
            .series(Series::values("South", [5.0, -5.0, 15.0]))
    }

    fn options(kind: ChartKind) -> PlotOptions {
        PlotOptions {
            kind,
            ..PlotOptions::default()
        }
    }

    #[test]
    fn grouped_bars_sit_side_by_side_from_zero() {
        let plot = Plot::compute(&sales(), Size::new(300.0, 200.0), &options(ChartKind::Bar));
        let bars: Vec<_> = plot
            .marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Bar {
                    series,
                    index,
                    rect,
                } => Some((*series, *index, *rect)),
                _ => None,
            })
            .collect();
        assert_eq!(bars.len(), 6);
        let zero = plot.y.map(0.0);
        let (_, _, north_jan) = bars[0];
        let (_, _, south_jan) = bars[3];
        assert!(north_jan.origin.x < south_jan.origin.x, "side by side");
        assert!((north_jan.bottom() - zero).abs() < 0.01, "from zero");
        // A negative value goes down from zero.
        let (_, _, south_feb) = bars[4];
        assert!((south_feb.origin.y - zero).abs() < 0.01);
        assert!(plot.y_ticks.contains(&0.0));
    }

    #[test]
    fn stacks_add_up_per_category() {
        let data = ChartData::new()
            .categories(["A"])
            .series(Series::values("one", [10.0]))
            .series(Series::values("two", [30.0]));
        let plot = Plot::compute(
            &data,
            Size::new(100.0, 200.0),
            &options(ChartKind::StackedBar),
        );
        let rects: Vec<_> = plot
            .marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Bar { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect();
        assert_eq!(rects.len(), 2);
        assert!(
            (rects[0].origin.y - rects[1].bottom()).abs() < 0.01,
            "stacked"
        );
        assert!(plot.y.domain.1 >= 40.0);
    }

    #[test]
    fn lines_follow_their_points_and_areas_reach_the_baseline() {
        let plot = Plot::compute(&sales(), Size::new(300.0, 200.0), &options(ChartKind::Area));
        let areas = plot
            .marks
            .iter()
            .filter(|mark| matches!(mark, Mark::Area { .. }))
            .count();
        assert_eq!(areas, 2);
        let Some(Mark::Line { points, .. }) = plot
            .marks
            .iter()
            .find(|mark| matches!(mark, Mark::Line { series: 0, .. }))
        else {
            panic!("a line for the first series");
        };
        assert_eq!(points.len(), 3);
        assert!(points[0].y > points[2].y, "rising values go up");
        assert_eq!(points[1].x, 150.0, "the center of the second band");
    }

    #[test]
    fn numeric_axes_pick_the_nearest_point() {
        let data = ChartData::new()
            .series(Series::points("a", [(0.0, 0.0), (10.0, 10.0)]))
            .series(Series::points("b", [(5.0, 5.0)]));
        let plot = Plot::compute(&data, Size::new(200.0, 200.0), &options(ChartKind::Scatter));
        assert!(matches!(plot.x, XAxis::Numbers { .. }));
        let center = Point::new(plot.x_position(5.0), plot.y.map(5.0));
        assert_eq!(
            plot.hover_at(center, &data),
            Some(Hover::Point {
                series: 1,
                index: 0
            })
        );
        assert_eq!(plot.hover_at(Point::new(-5.0, 10.0), &data), None);
        // Keyboard steps visit points left to right.
        let first = plot.step_hover(None, 1, &data);
        assert_eq!(
            first,
            Some(Hover::Point {
                series: 0,
                index: 0
            })
        );
        let second = plot.step_hover(first, 1, &data);
        assert_eq!(
            second,
            Some(Hover::Point {
                series: 1,
                index: 0
            })
        );
        assert_eq!(
            plot.step_hover(None, -1, &data),
            Some(Hover::Point {
                series: 0,
                index: 1
            })
        );
    }

    #[test]
    fn categories_are_described_with_every_value() {
        let data = sales();
        let plot = Plot::compute(&data, Size::new(300.0, 200.0), &options(ChartKind::Line));
        let hover = plot.hover_at(Point::new(160.0, 50.0), &data).unwrap();
        assert_eq!(hover, Hover::Category(1));
        let lines = describe(hover, &data, &plot, &|value| plot.format_y(value));
        assert_eq!(lines, vec!["Feb", "North: 20", "South: -5"]);
        assert_eq!(
            plot.step_hover(Some(hover), 5, &data),
            Some(Hover::Category(2))
        );
        // Entering with nothing hovered: arrows start at their side, Home and End jump.
        let last = Hover::Category(category_count(&data) - 1);
        assert_eq!(plot.step_hover(None, 1, &data), Some(Hover::Category(0)));
        assert_eq!(plot.step_hover(None, -1, &data), Some(last));
        assert_eq!(plot.step_hover(None, 10_000, &data), Some(last));
        assert_eq!(
            plot.step_hover(None, -10_000, &data),
            Some(Hover::Category(0))
        );
    }

    #[test]
    fn log_scales_tick_at_powers_of_ten() {
        let data = ChartData::new().series(Series::points("growth", [(1.0, 3.0), (2.0, 4200.0)]));
        let plot = Plot::compute(
            &data,
            Size::new(200.0, 200.0),
            &PlotOptions {
                kind: ChartKind::Line,
                y_scale: ScaleKind::Log,
                ..PlotOptions::default()
            },
        );
        assert_eq!(plot.y_ticks, vec![1.0, 10.0, 100.0, 1000.0, 10000.0]);
        assert_eq!(plot.format_y(1000.0), "1000");
    }

    #[test]
    fn empty_data_makes_an_empty_plot() {
        let plot = Plot::compute(
            &ChartData::new(),
            Size::new(100.0, 100.0),
            &options(ChartKind::Bar),
        );
        assert!(plot.marks.is_empty());
        assert_eq!(
            plot.hover_at(Point::new(10.0, 10.0), &ChartData::new()),
            None
        );
        assert_eq!(category_count(&ChartData::new()), 0);
    }
}

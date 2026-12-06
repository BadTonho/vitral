//! The chart elements: a canvas for the marks, text for the axes and legend, and a tooltip
//! that follows the pointer or the keyboard.

use crate::{
    model::{ChartData, ChartKind, Hover, Mark, Plot, PlotOptions, describe},
    pie::{Pie, Slice, format_share},
    scale::ScaleKind,
};
use std::rc::Rc;
use vitral_core::{Color, Corners, Point, Rect, Size};
use vitral_layout::{Align, Inset};
use vitral_reactive::{Memo, Signal, memo, signal};
use vitral_render::{FillRule, Path, StrokeStyle};
use vitral_theme::Theme;
use vitral_view::{
    Element, Key, KeyEvent, Live, NamedKey, Propagation, Role, Semantics, View, canvas, column,
    container, dynamic, row, text, use_theme,
};

/// The width kept for the value axis' labels.
const GUTTER: f32 = 52.0;
/// Stretches an overlay over its whole parent.
const FILL: Inset = Inset {
    top: Some(0.0),
    right: Some(0.0),
    bottom: Some(0.0),
    left: Some(0.0),
};
/// The height kept for the horizontal axis' labels.
const X_LABELS: f32 = 22.0;
/// The width of each horizontal axis label, centered on its tick.
const X_LABEL_WIDTH: f32 = 72.0;

type Format = Rc<dyn Fn(f64) -> String>;

/// The color of series or slice `index`: its own, or the theme's data colors in turn.
fn series_color(theme: &Theme, own: Option<Color>, index: usize) -> Color {
    own.unwrap_or(theme.colors.data[index % theme.colors.data.len()])
}

/// The chart's data, as a fixed value or read from signals.
pub struct DataSource<T>(Rc<dyn Fn() -> T>);

impl<T> Clone for DataSource<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: 'static, F: Fn() -> T + 'static> From<F> for DataSource<T> {
    fn from(read: F) -> Self {
        Self(Rc::new(read))
    }
}

impl From<ChartData> for DataSource<ChartData> {
    fn from(data: ChartData) -> Self {
        Self(Rc::new(move || data.clone()))
    }
}

impl From<Vec<Slice>> for DataSource<Vec<Slice>> {
    fn from(slices: Vec<Slice>) -> Self {
        Self(Rc::new(move || slices.clone()))
    }
}

/// A line, area, bar or scatter chart. Make one with [`chart`].
#[must_use = "a chart does nothing until it is part of a view"]
pub struct Chart {
    data: DataSource<ChartData>,
    options: PlotOptions,
    label: String,
    description: Option<String>,
    legend: Option<bool>,
    grid: bool,
    format_value: Option<Format>,
}

/// A chart of `kind` showing `data`: a [`ChartData`], or a closure returning one that reads
/// signals, so the chart follows them.
///
/// `label` names the chart for assistive technologies; describe what it shows with
/// [`Chart::description`]. With the keyboard, the arrow keys move from category to category
/// (or point to point), and each one's values are announced.
pub fn chart(
    kind: ChartKind,
    label: impl Into<String>,
    data: impl Into<DataSource<ChartData>>,
) -> Chart {
    Chart {
        data: data.into(),
        options: PlotOptions {
            kind,
            ..PlotOptions::default()
        },
        label: label.into(),
        description: None,
        legend: None,
        grid: true,
        format_value: None,
    }
}

impl Chart {
    /// A longer account of what the chart shows, such as its main trend.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Spreads values over a logarithmic axis instead of a linear one.
    pub fn y_scale(mut self, scale: ScaleKind) -> Self {
        self.options.y_scale = scale;
        self
    }

    /// Fixes the value axis to `min` and `max` instead of fitting the data.
    pub fn y_range(mut self, min: f64, max: f64) -> Self {
        self.options.y_range = Some((min, max));
        self
    }

    /// About how many labels the value axis gets.
    pub fn y_ticks(mut self, count: usize) -> Self {
        self.options.y_ticks = count.max(2);
        self
    }

    /// Shows or hides the legend. By default it shows when there are several series.
    pub fn legend(mut self, show: bool) -> Self {
        self.legend = Some(show);
        self
    }

    /// Shows or hides the lines across the plot at each value label.
    pub fn grid(mut self, show: bool) -> Self {
        self.grid = show;
        self
    }

    /// Writes values with `format`, such as a currency or a language's decimal separator,
    /// on the value axis and in the tooltip.
    pub fn format_value(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format_value = Some(Rc::new(format));
        self
    }
}

impl View for Chart {
    fn into_element(self) -> Element {
        let Chart {
            data,
            options,
            label,
            description,
            legend,
            grid,
            format_value,
        } = self;
        let theme = use_theme();
        let read = data.0.clone();
        let data: Memo<ChartData> = memo(move || read());
        let size = signal(Size::default());
        let plot: Memo<Plot> = memo(move || Plot::compute(&data.get(), size.get(), &options));
        let hover = signal(None::<Hover>);
        let format: Format = match format_value {
            Some(format) => format,
            None => Rc::new(move |value| plot.with_untracked_format(value)),
        };
        let marks = canvas(move |painter, area| {
            if size.get_untracked() != area {
                size.set(area);
            }
            let theme = theme.get();
            let data = data.get();
            let plot = plot.get();
            let hovered = hover.get();
            if grid {
                for &value in &plot.y_ticks {
                    let y = plot.y.map(value).round() + 0.5;
                    painter.draw_line(
                        Point::new(0.0, y),
                        Point::new(area.width, y),
                        theme.colors.border,
                        StrokeStyle::new(1.0),
                    );
                }
            }
            draw_marks(painter, &plot, &data, &theme, hovered);
        })
        .grow(1.0);
        let plot_area = {
            let tooltip_format = format.clone();
            container((
                marks,
                dynamic(move || tooltip(hover.get(), &data, &plot, &tooltip_format)).absolute(FILL),
            ))
            .grow(1.0)
            .focusable()
            .semantics(
                Semantics::new(Role::Figure)
                    .label(label.clone())
                    .description(description.clone().unwrap_or_default()),
            )
            .on_pointer_move(move |event| {
                let found = plot.with(|plot| data.with(|data| plot.hover_at(event.local, data)));
                if hover.get_untracked() != found {
                    hover.set(found);
                }
            })
            .on_pointer_leave(move |_| hover.set(None))
            .on_key_down(move |event| step_with_keys(event, hover, plot, data))
        };
        let axis_format = format.clone();
        let y_axis = container(
            dynamic(move || {
                let theme = theme.get();
                let labels = plot.with(|plot| plot.y_labels(&*axis_format));
                column(
                    labels
                        .into_iter()
                        .map(|(label, y)| {
                            container(text(label).font_size(11.0).color(theme.colors.muted_text))
                                .absolute(Inset {
                                    top: Some(y - 7.0),
                                    right: Some(6.0),
                                    ..Inset::default()
                                })
                        })
                        .collect::<Vec<_>>(),
                )
                .absolute(FILL)
            })
            .absolute(FILL),
        )
        .width(GUTTER)
        .semantics_hidden();
        let x_axis = container(
            dynamic(move || {
                let theme = theme.get();
                let labels = plot.with(|plot| {
                    data.with(|data| plot.x_labels(data, &|value| plot.format_x(value)))
                });
                // Labels that would overlap are thinned out evenly.
                let width = size.get().width.max(1.0);
                let room = (width / X_LABEL_WIDTH).floor().max(1.0) as usize;
                let every = labels.len().div_ceil(room).max(1);
                row(labels
                    .into_iter()
                    .enumerate()
                    .filter(|(index, _)| index % every == 0)
                    .map(|(_, (label, x))| {
                        container(text(label).font_size(11.0).color(theme.colors.muted_text))
                            .width(X_LABEL_WIDTH)
                            .absolute(Inset {
                                left: Some(x - X_LABEL_WIDTH / 2.0),
                                top: Some(4.0),
                                ..Inset::default()
                            })
                            .align_items(Align::Center)
                    })
                    .collect::<Vec<_>>())
                .absolute(FILL)
            })
            .absolute(FILL),
        )
        .height(X_LABELS)
        .semantics_hidden();
        let legend = dynamic(move || {
            let data = data.get();
            let shown = legend.unwrap_or(data.series.len() > 1);
            if !shown {
                return container(());
            }
            let theme = theme.get();
            row(data
                .series
                .iter()
                .enumerate()
                .map(|(index, series)| {
                    legend_entry(
                        series_color(&theme, series.color, index),
                        series.name.clone(),
                        &theme,
                    )
                })
                .collect::<Vec<_>>())
            .gap(16.0)
            .wrap()
            .padding(vitral_core::Edges {
                left: GUTTER,
                ..vitral_core::Edges::default()
            })
        });
        column((
            row((y_axis, column((plot_area, x_axis)).grow(1.0))).grow(1.0),
            legend,
        ))
        .gap(8.0)
        // Room for the top value label, centered on the top of the plot.
        .padding(vitral_core::Edges {
            top: 8.0,
            ..vitral_core::Edges::default()
        })
        .min_height(120.0)
    }
}

/// Moves the hover with the arrow keys, Home and End, and clears it with Escape.
fn step_with_keys(
    event: &KeyEvent,
    hover: Signal<Option<Hover>>,
    plot: Memo<Plot>,
    data: Memo<ChartData>,
) -> Propagation {
    let step: isize = match &event.key {
        Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => 1,
        Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => -1,
        Key::Named(NamedKey::Home) => -10_000,
        Key::Named(NamedKey::End) => 10_000,
        Key::Named(NamedKey::Escape) if hover.get_untracked().is_some() => {
            hover.set(None);
            return Propagation::Stop;
        }
        _ => return Propagation::Continue,
    };
    let next =
        plot.with(|plot| data.with(|data| plot.step_hover(hover.get_untracked(), step, data)));
    hover.set(next);
    Propagation::Stop
}

trait FormatY {
    fn with_untracked_format(&self, value: f64) -> String;
}

impl FormatY for Memo<Plot> {
    fn with_untracked_format(&self, value: f64) -> String {
        self.with_untracked(|plot| plot.format_y(value))
    }
}

fn draw_marks(
    painter: &mut vitral_render::Painter,
    plot: &Plot,
    data: &ChartData,
    theme: &Theme,
    hovered: Option<Hover>,
) {
    let color_of =
        |series: usize| series_color(theme, data.series.get(series).and_then(|s| s.color), series);
    let active_category = match hovered {
        Some(Hover::Category(index)) => Some(index),
        _ => None,
    };
    // A band behind the hovered category.
    if let (Some(index), crate::model::XAxis::Categories { band, .. }) = (active_category, &plot.x)
    {
        painter.fill_rect(
            Rect::new(band * index as f32, 0.0, *band, plot.size.height),
            theme
                .colors
                .selection
                .with_alpha(theme.colors.selection.a * 0.5),
        );
    }
    for mark in &plot.marks {
        match mark {
            Mark::Area {
                series,
                points,
                baseline,
            } => {
                if let (Some(first), Some(last)) = (points.first(), points.last()) {
                    let mut path = Path::builder();
                    path.move_to(Point::new(first.x, *baseline));
                    for point in points {
                        path.line_to(*point);
                    }
                    path.line_to(Point::new(last.x, *baseline)).close();
                    let color = color_of(*series);
                    painter.fill(path.build(), color.with_alpha(0.22), FillRule::NonZero);
                }
            }
            Mark::Line { series, points } => {
                if points.len() >= 2 {
                    let mut path = Path::builder();
                    path.move_to(points[0]);
                    for point in &points[1..] {
                        path.line_to(*point);
                    }
                    painter.stroke(path.build(), color_of(*series), StrokeStyle::new(2.0));
                }
                for (index, point) in points.iter().enumerate() {
                    let active = active_category.is_some_and(|at| {
                        data.series
                            .get(*series)
                            .and_then(|s| s.points.get(index))
                            .is_some_and(|p| p.0.round() as usize == at)
                    }) || hovered
                        == Some(Hover::Point {
                            series: *series,
                            index,
                        });
                    if active || points.len() == 1 {
                        painter.fill_circle(*point, 4.0, color_of(*series));
                        painter.stroke_circle(
                            *point,
                            4.0,
                            theme.colors.surface,
                            StrokeStyle::new(1.5),
                        );
                    }
                }
            }
            Mark::Bar {
                series,
                rect,
                index,
                ..
            } => {
                let color = color_of(*series);
                let dimmed = active_category.is_some_and(|at| at != *index);
                let color = if dimmed {
                    color.with_alpha(0.55)
                } else {
                    color
                };
                painter.fill_rounded_rect(
                    *rect,
                    Corners::all(2.0_f32.min(rect.size.width / 2.0)),
                    color,
                );
            }
            Mark::Dot {
                series,
                index,
                center,
            } => {
                let active = hovered
                    == Some(Hover::Point {
                        series: *series,
                        index: *index,
                    });
                let radius = if active { 6.0 } else { 4.0 };
                painter.fill_circle(
                    *center,
                    radius,
                    color_of(*series).with_alpha(if active { 1.0 } else { 0.8 }),
                );
                if active {
                    painter.stroke_circle(
                        *center,
                        radius,
                        theme.colors.surface,
                        StrokeStyle::new(1.5),
                    );
                }
            }
        }
    }
}

/// The tooltip for `hover`, placed beside it and announced to screen readers.
fn tooltip(
    hover: Option<Hover>,
    data: &Memo<ChartData>,
    plot: &Memo<Plot>,
    format: &Format,
) -> Element {
    let Some(hover) = hover else {
        return container(()).width(0.0).height(0.0);
    };
    let theme = use_theme().get_untracked();
    let (lines, anchor, width) = plot.with_untracked(|plot| {
        data.with_untracked(|data| {
            let lines = describe(hover, data, plot, &**format);
            let anchor = match hover {
                Hover::Category(index) => Point::new(plot.x_position(index as f64), 12.0),
                Hover::Point { series, index } => data
                    .series
                    .get(series)
                    .and_then(|s| s.points.get(index))
                    .map(|&(x, value)| Point::new(plot.x_position(x), plot.y.map(value)))
                    .unwrap_or_default(),
            };
            (lines, anchor, plot.size.width)
        })
    });
    let announcement = lines.join(", ");
    // Beside the anchor, on the side with more room.
    let left = if anchor.x > width / 2.0 {
        None
    } else {
        Some(anchor.x + 12.0)
    };
    let right = left.is_none().then_some(width - anchor.x + 12.0);
    let mut entries: Vec<Element> = Vec::new();
    for (index, line) in lines.into_iter().enumerate() {
        let mut entry = text(line).font_size(12.0).color(theme.colors.text);
        if index == 0 {
            entry = entry.bold();
        }
        entries.push(entry);
    }
    column(entries)
        .gap(2.0)
        .padding(8.0)
        .background(theme.colors.raised_surface)
        .border(vitral_core::Border::new(1.0, theme.colors.border))
        .corner_radius(theme.shape.radii.medium)
        .absolute(Inset {
            top: Some((anchor.y - 12.0).max(0.0)),
            left,
            right,
            ..Inset::default()
        })
        .semantics(
            Semantics::new(Role::Status)
                .label(announcement)
                .live(Live::Polite),
        )
}

fn legend_entry(color: Color, name: String, theme: &Theme) -> Element {
    row((
        container(())
            .size(10.0, 10.0)
            .background(color)
            .corner_radius(2.0),
        text(name).font_size(12.0).color(theme.colors.text),
    ))
    .gap(6.0)
    .align_items(Align::Center)
}

/// A pie or donut chart. Make one with [`pie_chart`].
#[must_use = "a chart does nothing until it is part of a view"]
pub struct PieChart {
    slices: DataSource<Vec<Slice>>,
    label: String,
    description: Option<String>,
    hole: f32,
    format_value: Option<Format>,
}

/// A pie chart of `slices`: a list, or a closure returning one that reads signals. `label`
/// names it for assistive technologies. The arrow keys move from slice to slice.
pub fn pie_chart(label: impl Into<String>, slices: impl Into<DataSource<Vec<Slice>>>) -> PieChart {
    PieChart {
        slices: slices.into(),
        label: label.into(),
        description: None,
        hole: 0.0,
        format_value: None,
    }
}

impl PieChart {
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Makes it a donut, with a hole of `ratio` of the radius, such as 0.6.
    pub fn donut(mut self, ratio: f32) -> Self {
        self.hole = ratio;
        self
    }

    /// Writes slice values with `format` in the tooltip.
    pub fn format_value(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format_value = Some(Rc::new(format));
        self
    }
}

impl View for PieChart {
    fn into_element(self) -> Element {
        let PieChart {
            slices,
            label,
            description,
            hole,
            format_value,
        } = self;
        let theme = use_theme();
        let read = slices.0.clone();
        let slices: Memo<Vec<Slice>> = memo(move || read());
        let size = signal(Size::default());
        let pie: Memo<Pie> =
            memo(move || slices.with(|slices| Pie::compute(slices, size.get(), hole)));
        let hover = signal(None::<usize>);
        let format: Format = format_value.unwrap_or_else(|| {
            Rc::new(|value| {
                crate::scale::format_value(value, if value.fract() == 0.0 { 1.0 } else { 0.01 })
            })
        });
        let drawing = canvas(move |painter, area| {
            if size.get_untracked() != area {
                size.set(area);
            }
            let theme = theme.get();
            let pie = pie.get();
            let hovered = hover.get();
            slices.with(|slices| {
                for wedge in &pie.wedges {
                    if wedge.end <= wedge.start {
                        continue;
                    }
                    let points = pie.outline(wedge);
                    let mut path = Path::builder();
                    path.move_to(points[0]);
                    for point in &points[1..] {
                        path.line_to(*point);
                    }
                    path.close();
                    let color = series_color(&theme, slices[wedge.index].color, wedge.index);
                    let color = if hovered.is_some_and(|at| at != wedge.index) {
                        color.with_alpha(0.55)
                    } else {
                        color
                    };
                    let path = path.build();
                    painter.fill(path.clone(), color, FillRule::NonZero);
                    // Thin gaps between slices keep neighbors apart.
                    painter.stroke(path, theme.colors.surface, StrokeStyle::new(1.5));
                }
            });
        })
        .grow(1.0);
        let announcement = move || {
            let index = hover.get()?;
            let wedge = pie.with(|pie| pie.wedges.get(index).copied())?;
            slices.with(|slices| {
                slices.get(index).map(|slice| {
                    format!(
                        "{}: {} ({})",
                        slice.label,
                        format(slice.value),
                        format_share(wedge.share)
                    )
                })
            })
        };
        let area = container((
            drawing,
            dynamic(move || match announcement() {
                Some(line) => {
                    let theme = theme.get_untracked();
                    container(text(line.clone()).font_size(12.0).color(theme.colors.text))
                        .padding(8.0)
                        .background(theme.colors.raised_surface)
                        .border(vitral_core::Border::new(1.0, theme.colors.border))
                        .corner_radius(theme.shape.radii.medium)
                        .absolute(Inset {
                            top: Some(8.0),
                            left: Some(8.0),
                            ..Inset::default()
                        })
                        .semantics(Semantics::new(Role::Status).label(line).live(Live::Polite))
                }
                None => container(()).width(0.0).height(0.0),
            })
            .absolute(FILL),
        ))
        .grow(1.0)
        .focusable()
        .semantics(
            Semantics::new(Role::Figure)
                .label(label)
                .description(description.unwrap_or_default()),
        )
        .on_pointer_move(move |event| {
            let found = pie.with(|pie| pie.slice_at(event.local));
            if hover.get_untracked() != found {
                hover.set(found);
            }
        })
        .on_pointer_leave(move |_| hover.set(None))
        .on_key_down(move |event| {
            let count = slices.with_untracked(Vec::len);
            if count == 0 {
                return Propagation::Continue;
            }
            let next = match (&event.key, hover.get_untracked()) {
                (Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown), Some(at)) => {
                    (at + 1).min(count - 1)
                }
                (Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp), Some(at)) => {
                    at.saturating_sub(1)
                }
                (Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown | NamedKey::Home), _) => 0,
                (Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp | NamedKey::End), _) => {
                    count - 1
                }
                (Key::Named(NamedKey::Escape), Some(_)) => {
                    hover.set(None);
                    return Propagation::Stop;
                }
                _ => return Propagation::Continue,
            };
            hover.set(Some(next));
            Propagation::Stop
        });
        let legend = dynamic(move || {
            let theme = theme.get();
            let pie = pie.get();
            slices.with(|slices| {
                column(
                    slices
                        .iter()
                        .enumerate()
                        .map(|(index, slice)| {
                            let share = pie.wedges.get(index).map_or(0.0, |wedge| wedge.share);
                            legend_entry(
                                series_color(&theme, slice.color, index),
                                format!("{} · {}", slice.label, format_share(share)),
                                &theme,
                            )
                        })
                        .collect::<Vec<_>>(),
                )
                .gap(6.0)
            })
        });
        // The pie fills the height; only the legend is centered beside it.
        row((area, container(legend).align_self(Align::Center)))
            .gap(16.0)
            .min_height(120.0)
    }
}

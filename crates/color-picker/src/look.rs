//! How the color picker appears, kept apart from how it behaves.

use std::rc::Rc;
use vitral_core::{Color, Corners, Edges, Outline, Point, Rect, Size};
use vitral_layout::{Align, Inset, Length};
use vitral_reactive::{Memo, memo, provide_context, use_context};
use vitral_render::{ColorStop, Paint, Path, StrokeStyle};
use vitral_view::{Element, Interaction, canvas, column, container, empty, row};
use vitral_widgets::{ControlState, Skin, SliderParts};

/// What the saturation and brightness area's skin draws.
pub struct AreaParts {
    /// The hue the area shows, in degrees.
    pub hue: Memo<f32>,
    /// From 0 at the left to 1 at the right.
    pub saturation: Memo<f32>,
    /// Brightness, from 0 at the bottom to 1 at the top.
    pub value: Memo<f32>,
    pub interaction: Interaction,
}

/// Which strip a skin draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripKind {
    /// Every hue, from red back to red.
    Hue,
    /// The color from transparent to opaque.
    Alpha,
}

/// What a hue or opacity strip's skin draws. It is a slider: attach `slider.track` to the
/// element the thumb moves along and `slider.thumb` to the thumb.
pub struct StripParts {
    pub kind: StripKind,
    /// The color chosen, opaque.
    pub color: Memo<Color>,
    pub slider: SliderParts,
}

/// What a swatch's skin draws.
pub struct SwatchParts {
    pub color: Color,
    /// Whether it is the color chosen.
    pub selected: Memo<bool>,
    /// The state of the swatch's button.
    pub state: ControlState,
}

/// What the whole picker's skin arranges. Every part is ready to place.
pub struct PickerParts {
    pub area: Element,
    pub hue: Element,
    /// The opacity strip, unless the picker hides it.
    pub alpha: Option<Element>,
    /// The color chosen, to show beside the strips.
    pub color: Memo<Color>,
    /// The hex, red, green, blue and opacity fields.
    pub fields: Element,
    /// The application's swatches, if any.
    pub swatches: Option<Element>,
}

type SharedSkin<P> = Rc<dyn Skin<P>>;

/// A skin for each part of the color picker. Start from [`ColorPickerLook::vitral`] or
/// [`ColorPickerLook::unstyled`] and replace the skins you want.
#[derive(Clone)]
pub struct ColorPickerLook {
    pub(crate) area: SharedSkin<AreaParts>,
    pub(crate) strip: SharedSkin<StripParts>,
    pub(crate) swatch: SharedSkin<SwatchParts>,
    pub(crate) picker: SharedSkin<PickerParts>,
}

impl ColorPickerLook {
    /// Plain gradients with square corners and simple markers, without the theme.
    pub fn unstyled() -> Self {
        Self {
            area: Rc::new(|parts: AreaParts| area(parts, memo(PartStyle::plain))),
            strip: Rc::new(|parts: StripParts| strip(parts, memo(PartStyle::plain))),
            swatch: Rc::new(|parts: SwatchParts| swatch(parts, memo(PartStyle::plain))),
            picker: Rc::new(|parts: PickerParts| {
                column((
                    parts.area.height(160.0),
                    parts.hue,
                    parts.alpha.unwrap_or_else(empty),
                    parts.fields,
                    parts.swatches.unwrap_or_else(empty),
                ))
                .gap(8.0)
            }),
        }
    }

    /// Vitral's own look, following the window's theme.
    #[cfg(feature = "vitral-look")]
    pub fn vitral() -> Self {
        Self {
            area: Rc::new(crate::vitral_look::area),
            strip: Rc::new(crate::vitral_look::strip),
            swatch: Rc::new(crate::vitral_look::swatch),
            picker: Rc::new(crate::vitral_look::picker),
        }
    }

    pub fn with_area(mut self, skin: impl Skin<AreaParts>) -> Self {
        self.area = Rc::new(skin);
        self
    }

    pub fn with_strip(mut self, skin: impl Skin<StripParts>) -> Self {
        self.strip = Rc::new(skin);
        self
    }

    pub fn with_swatch(mut self, skin: impl Skin<SwatchParts>) -> Self {
        self.swatch = Rc::new(skin);
        self
    }

    pub fn with_picker(mut self, skin: impl Skin<PickerParts>) -> Self {
        self.picker = Rc::new(skin);
        self
    }
}

impl Default for ColorPickerLook {
    /// Vitral's own look, or unstyled when the `vitral-look` feature is off.
    fn default() -> Self {
        #[cfg(feature = "vitral-look")]
        {
            Self::vitral()
        }
        #[cfg(not(feature = "vitral-look"))]
        {
            Self::unstyled()
        }
    }
}

/// Uses `look` for the color pickers built from here on, in the scope that is running and
/// what it builds.
pub fn provide_color_picker_look(look: ColorPickerLook) {
    provide_context(look);
}

/// The color picker look of the interface being built.
pub fn use_color_picker_look() -> ColorPickerLook {
    use_context::<ColorPickerLook>().unwrap_or_default()
}

/// The measures the drawing helpers take, so looks can share them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PartStyle {
    pub radius: f32,
    /// The diameter of the markers.
    pub marker: f32,
    /// The thickness of the strips.
    pub strip: f32,
    /// The side of a swatch.
    pub swatch: f32,
    pub focus: Color,
    pub focus_width: f32,
    pub border: Color,
}

impl PartStyle {
    pub fn plain() -> Self {
        Self {
            radius: 0.0,
            marker: 14.0,
            strip: 14.0,
            swatch: 22.0,
            focus: Color::BLACK,
            focus_width: 2.0,
            border: Color::rgba(0.0, 0.0, 0.0, 0.3),
        }
    }
}

/// Stretches a layer over its whole parent.
pub(crate) const FILL: Inset = Inset {
    top: Some(0.0),
    right: Some(0.0),
    bottom: Some(0.0),
    left: Some(0.0),
};

/// Every hue from red back to red, as gradient stops.
pub fn hue_stops() -> Vec<ColorStop> {
    (0..=6)
        .map(|step| {
            let hue = step as f32 * 60.0;
            ColorStop::new(
                step as f32 / 6.0,
                crate::color::Hsv::new(hue, 1.0, 1.0, 1.0).to_color(),
            )
        })
        .collect()
}

/// A checkerboard that shows through transparent colors.
fn checkers(painter: &mut vitral_render::Painter, area: Size, cell: f32) {
    painter.fill_rect(Rect::new(0.0, 0.0, area.width, area.height), Color::WHITE);
    let light_gray = Color::rgba(0.8, 0.8, 0.8, 1.0);
    let columns = (area.width / cell).ceil() as usize;
    let rows = (area.height / cell).ceil() as usize;
    for row in 0..rows {
        for column in (row % 2..columns).step_by(2) {
            let x = column as f32 * cell;
            let y = row as f32 * cell;
            painter.fill_rect(
                Rect::new(x, y, cell.min(area.width - x), cell.min(area.height - y)),
                light_gray,
            );
        }
    }
}

type Style = Memo<PartStyle>;

fn focus_outline(
    focus_visible: impl Fn() -> bool + 'static,
    style: Style,
) -> impl Fn() -> Option<Outline> {
    move || {
        focus_visible()
            .then(|| style.with(|style| Outline::new(style.focus_width, 2.0, style.focus)))
    }
}

/// The saturation and brightness area: the hue, whitened to the left and darkened to the
/// bottom, with a ring at the color chosen.
pub(crate) fn area(parts: AreaParts, style: Style) -> Element {
    let AreaParts {
        hue,
        saturation,
        value,
        interaction,
    } = parts;
    canvas(move |painter, size| {
        let style = style.get();
        let bounds = Rect::new(0.0, 0.0, size.width, size.height);
        let shape = Path::rounded_rect(bounds, Corners::all(style.radius));
        let pure = crate::color::Hsv::new(hue.get(), 1.0, 1.0, 1.0).to_color();
        painter.fill(shape.clone(), pure, vitral_render::FillRule::NonZero);
        painter.fill(
            shape.clone(),
            Paint::LinearGradient {
                start: Point::new(0.0, 0.0),
                end: Point::new(size.width, 0.0),
                stops: vec![
                    ColorStop::new(0.0, Color::WHITE),
                    ColorStop::new(1.0, Color::WHITE.with_alpha(0.0)),
                ],
            },
            vitral_render::FillRule::NonZero,
        );
        painter.fill(
            shape.clone(),
            Paint::LinearGradient {
                start: Point::new(0.0, 0.0),
                end: Point::new(0.0, size.height),
                stops: vec![
                    ColorStop::new(0.0, Color::BLACK.with_alpha(0.0)),
                    ColorStop::new(1.0, Color::BLACK),
                ],
            },
            vitral_render::FillRule::NonZero,
        );
        painter.stroke(shape, style.border, StrokeStyle::new(1.0));
        let center = Point::new(
            saturation.get() * size.width,
            (1.0 - value.get()) * size.height,
        );
        let radius = style.marker / 2.0;
        painter.stroke_circle(
            center,
            radius + 1.0,
            Color::BLACK.with_alpha(0.4),
            StrokeStyle::new(1.0),
        );
        painter.stroke_circle(center, radius, Color::WHITE, StrokeStyle::new(2.0));
    })
    .min_height(Length::Px(120.0))
    .corner_radius(move || Corners::all(style.with(|style| style.radius)))
    .outline(focus_outline(move || interaction.is_focus_visible(), style))
}

/// A strip: the hues or the color from transparent to opaque, with a round thumb.
pub(crate) fn strip(parts: StripParts, style: Style) -> Element {
    let StripParts {
        kind,
        color,
        slider,
    } = parts;
    let SliderParts {
        state,
        fraction,
        track,
        thumb,
        ..
    } = slider;
    let gradient = canvas(move |painter, size| {
        let style = style.get();
        let bounds = Rect::new(0.0, 0.0, size.width, size.height);
        let shape = Path::rounded_rect(bounds, Corners::all(style.radius));
        painter.save();
        painter.clip_rect(bounds);
        let stops = match kind {
            StripKind::Hue => hue_stops(),
            StripKind::Alpha => {
                checkers(painter, size, size.height / 2.0);
                let opaque = color.get();
                vec![
                    ColorStop::new(0.0, opaque.with_alpha(0.0)),
                    ColorStop::new(1.0, opaque.with_alpha(1.0)),
                ]
            }
        };
        painter.fill(
            shape.clone(),
            Paint::LinearGradient {
                start: Point::new(0.0, 0.0),
                end: Point::new(size.width, 0.0),
                stops,
            },
            vitral_render::FillRule::NonZero,
        );
        painter.restore();
        painter.stroke(shape, style.border, StrokeStyle::new(1.0));
    })
    .absolute(FILL)
    .corner_radius(move || Corners::all(style.with(|style| style.radius)))
    .clip();
    let knob = marker(state, style).element_ref(thumb);
    let spacer = move |before: bool| {
        empty().basis(Length::Px(0.0)).grow(move || {
            let fraction = fraction.get();
            if before { fraction } else { 1.0 - fraction }
        })
    };
    container((
        gradient,
        row((spacer(true), knob, spacer(false)))
            .grow(1.0)
            .align_items(Align::Center),
    ))
    .element_ref(track)
    .height(move || Length::Px(style.with(|style| style.strip.max(style.marker))))
    .min_width(Length::Px(120.0))
}

/// The round thumb of a strip.
fn marker(state: ControlState, style: Style) -> Element {
    let side = move || Length::Px(style.with(|style| style.marker));
    empty()
        .width(side)
        .height(side)
        .shrink(0.0)
        .corner_radius(move || Corners::all(style.with(|style| style.marker)))
        .border(vitral_core::Border::new(2.0, Color::WHITE))
        .outline(move || {
            let style = style.get();
            Some(if state.is_focus_visible() {
                Outline::new(style.focus_width, 1.0, style.focus)
            } else {
                Outline::new(1.0, 0.0, Color::BLACK.with_alpha(0.4))
            })
        })
}

/// A square of the color, over checkers when it is transparent.
pub(crate) fn color_square(
    color: impl Fn() -> Color + 'static,
    side: impl Fn() -> f32 + Copy + 'static,
    radius: impl Fn() -> f32 + Copy + 'static,
) -> Element {
    canvas(move |painter, size| {
        let color = color();
        let radius = radius();
        let bounds = Rect::new(0.0, 0.0, size.width, size.height);
        painter.save();
        painter.clip_rect(bounds);
        if color.a < 1.0 {
            checkers(painter, size, (size.height / 3.0).max(4.0));
        }
        painter.fill(
            Path::rounded_rect(bounds, Corners::all(radius)),
            color,
            vitral_render::FillRule::NonZero,
        );
        painter.restore();
    })
    .width(move || Length::Px(side()))
    .height(move || Length::Px(side()))
    .shrink(0.0)
    .corner_radius(move || Corners::all(radius()))
    .clip()
}

/// A swatch: a square of its color, outlined while chosen.
pub(crate) fn swatch(parts: SwatchParts, style: Style) -> Element {
    let SwatchParts {
        color,
        selected,
        state,
    } = parts;
    container(color_square(
        move || color,
        move || style.with(|style| style.swatch),
        move || style.with(|style| style.radius),
    ))
    .padding(Edges::all(2.0))
    .corner_radius(move || Corners::all(style.with(|style| style.radius + 2.0)))
    .border(move || {
        vitral_core::Border::new(
            2.0,
            if selected.get() {
                style.with(|style| style.focus)
            } else {
                Color::TRANSPARENT
            },
        )
    })
    .outline(focus_outline(move || state.is_focus_visible(), style))
}

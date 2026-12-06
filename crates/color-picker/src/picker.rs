//! The color picker and the button that opens one.

use crate::{
    color::{Hsv, parse_hex, same_rgba8, to_hex, to_rgba8},
    look::{AreaParts, PickerParts, StripKind, StripParts, SwatchParts, use_color_picker_look},
};
use std::{cell::RefCell, rc::Rc};
use vitral_core::{Color, Point};
use vitral_layout::Align;
use vitral_reactive::{Signal, effect, memo, signal, untrack};
use vitral_view::{
    Control, ControlAction, ControlCx, ControlEvent, Element, FocusHandle, Interaction, Key,
    NamedKey, Propagation, Role, SemanticAction, Semantics, View, column, row, text,
};
use vitral_widgets::{
    Binding, ButtonParts, SliderParts, button, number_field, popover, slider, text_field,
};

type AreaValue = Rc<dyn Fn(f32, f32) -> String>;

/// The names the picker's parts have, in the user's language. Vitral ships no words; set
/// every field that applies.
#[derive(Clone, Default)]
pub struct ColorLabels {
    /// The saturation and brightness area, such as "Saturation and brightness".
    pub area: String,
    pub hue: String,
    /// The opacity strip and field.
    pub alpha: String,
    /// The hexadecimal field, such as "Hex".
    pub hex: String,
    pub red: String,
    pub green: String,
    pub blue: String,
    /// How the area's position is said, from saturation and brightness between 0 and 1.
    /// By default, both as percentages.
    pub area_value: Option<AreaValue>,
}

impl ColorLabels {
    fn speak_area(&self, saturation: f32, value: f32) -> String {
        match &self.area_value {
            Some(speak) => speak(saturation, value),
            None => format!("{:.0}%, {:.0}%", saturation * 100.0, value * 100.0),
        }
    }
}

/// A color the application offers to pick at once.
#[derive(Clone, Debug, PartialEq)]
pub struct Swatch {
    pub color: Color,
    /// Its name for assistive technologies, such as "Ocean blue".
    pub name: String,
}

impl Swatch {
    pub fn new(color: Color, name: impl Into<String>) -> Self {
        Self {
            color,
            name: name.into(),
        }
    }
}

type Changed = Rc<RefCell<Option<Box<dyn FnMut(Color)>>>>;

/// A picker for the color in `value`: an area of saturation and brightness, strips of hue
/// and opacity, fields for the hexadecimal and red, green and blue values, and the
/// application's swatches.
///
/// On the keyboard, the arrow keys move in the area, left and right for saturation and up
/// and down for brightness, by 1%, or 10% with Shift or PageUp and PageDown; Home and End
/// go to no and full saturation. The strips are sliders.
///
/// ```
/// use vitral_color_picker::{ColorLabels, Swatch, color_picker};
/// use vitral_core::Color;
/// use vitral_reactive::signal;
///
/// let accent = signal(Color::from_hex("#2463d9").unwrap());
/// let labels = ColorLabels {
///     area: "Saturation and brightness".into(),
///     hue: "Hue".into(),
///     alpha: "Opacity".into(),
///     hex: "Hex".into(),
///     red: "Red".into(),
///     green: "Green".into(),
///     blue: "Blue".into(),
///     ..ColorLabels::default()
/// };
/// let picker = color_picker(accent, labels)
///     .swatches(vec![Swatch::new(Color::from_hex("#0f7f7a").unwrap(), "Teal")]);
/// ```
pub fn color_picker(value: impl Into<Binding<Color>>, labels: ColorLabels) -> ColorPicker {
    ColorPicker {
        config: Config {
            value: value.into(),
            labels,
            alpha: true,
            swatches: Vec::new(),
            label: None,
        },
        on_change: None,
    }
}

#[derive(Clone)]
struct Config {
    value: Binding<Color>,
    labels: ColorLabels,
    alpha: bool,
    swatches: Vec<Swatch>,
    label: Option<String>,
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct ColorPicker {
    config: Config,
    on_change: Option<Box<dyn FnMut(Color)>>,
}

impl ColorPicker {
    /// Whether the color has an opacity to choose; when false, the picker keeps colors
    /// opaque and hides the opacity strip and field. True by default.
    pub fn alpha(mut self, alpha: bool) -> Self {
        self.config.alpha = alpha;
        self
    }

    /// Colors to offer at once, after the fields.
    pub fn swatches(mut self, swatches: Vec<Swatch>) -> Self {
        self.config.swatches = swatches;
        self
    }

    /// The name assistive technologies give the whole picker.
    pub fn accessible_label(mut self, label: impl Into<String>) -> Self {
        self.config.label = Some(label.into());
        self
    }

    /// Runs when the user changes the color, after `value` holds it.
    pub fn on_change(mut self, handler: impl FnMut(Color) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }
}

impl View for ColorPicker {
    fn into_element(self) -> Element {
        untrack(move || build(self.config, Rc::new(RefCell::new(self.on_change))))
    }
}

/// `color` in the picker's model, keeping `previous`'s hue for grays and its saturation for
/// black, which have none of their own.
fn keep_hue(color: Color, previous: Hsv) -> Hsv {
    let mut hsv = Hsv::from_color(color);
    if hsv.s <= 0.0 || hsv.v <= 0.0 {
        hsv.h = previous.h;
    }
    if hsv.v <= 0.0 {
        hsv.s = previous.s;
    }
    hsv
}

fn build(config: Config, on_change: Changed) -> Element {
    let Config {
        value,
        labels,
        alpha,
        swatches,
        label,
    } = config;
    let look = use_color_picker_look();
    let opaque_only = move |color: Color| if alpha { color } else { color.with_alpha(1.0) };
    let hsv = signal(Hsv::from_color(opaque_only(value.get())));
    // The picker follows a color the application sets.
    {
        let value = value.clone();
        effect(move || {
            let color = opaque_only(value.get());
            let current = untrack(|| hsv.get());
            if !same_rgba8(color, current.to_color()) {
                hsv.set(keep_hue(color, current));
            }
        });
    }
    let apply: Rc<dyn Fn(Hsv)> = {
        let value = value.clone();
        Rc::new(move |next: Hsv| {
            let next = Hsv {
                h: next.h.clamp(0.0, 360.0),
                s: next.s.clamp(0.0, 1.0),
                v: next.v.clamp(0.0, 1.0),
                a: if alpha { next.a.clamp(0.0, 1.0) } else { 1.0 },
            };
            if untrack(|| hsv.get()) == next {
                return;
            }
            hsv.set(next);
            let color = next.to_color();
            if same_rgba8(color, untrack(|| value.get())) {
                return;
            }
            value.set(color);
            let handler = on_change.borrow_mut().take();
            if let Some(mut handler) = handler {
                // Last: the application may remove the picker.
                handler(color);
                on_change.borrow_mut().get_or_insert(handler);
            }
        })
    };
    let color = memo(move || hsv.get().to_color());
    let opaque = memo(move || color.get().with_alpha(1.0));

    let interaction = Interaction::new();
    let area = look
        .area
        .build(AreaParts {
            hue: memo(move || hsv.get().h),
            saturation: memo(move || hsv.get().s),
            value: memo(move || hsv.get().v),
            interaction,
        })
        .interaction(interaction)
        .focus(FocusHandle::new())
        .control(AreaControl {
            hsv,
            apply: apply.clone(),
        })
        .on_key_down({
            // Shift with an arrow takes larger steps; the keymap leaves those keys alone.
            let control = AreaControl {
                hsv,
                apply: apply.clone(),
            };
            move |event| {
                if !event.modifiers.shift {
                    return Propagation::Continue;
                }
                let step = match &event.key {
                    Key::Named(NamedKey::ArrowLeft) => (-0.1, 0.0),
                    Key::Named(NamedKey::ArrowRight) => (0.1, 0.0),
                    Key::Named(NamedKey::ArrowUp) => (0.0, 0.1),
                    Key::Named(NamedKey::ArrowDown) => (0.0, -0.1),
                    _ => return Propagation::Continue,
                };
                control.step(step.0, step.1);
                Propagation::Stop
            }
        })
        .semantics({
            let labels = labels.clone();
            Semantics::new(Role::Slider)
                .label(labels.area.clone())
                .value(move || hsv.with(|hsv| labels.speak_area(hsv.s, hsv.v)))
        });

    let strip = |kind: StripKind| {
        let skin = look.strip.clone();
        move |parts: SliderParts| {
            skin.build(StripParts {
                kind,
                color: opaque,
                slider: parts,
            })
        }
    };
    let hue = {
        let apply = apply.clone();
        slider(Binding::new(
            move || f64::from(hsv.get().h),
            move |hue| {
                apply(Hsv {
                    h: hue as f32,
                    ..untrack(|| hsv.get())
                })
            },
        ))
        .range(0.0..=360.0)
        .step(1.0)
        .page_step(30.0)
        .accessible_label(labels.hue.clone())
        .value_text(|hue| format!("{hue:.0}°"))
        .skin(strip(StripKind::Hue))
        .into_element()
    };
    let alpha_strip = alpha.then(|| {
        let apply = apply.clone();
        slider(Binding::new(
            move || f64::from((hsv.get().a * 100.0).round()),
            move |percent| {
                apply(Hsv {
                    a: percent as f32 / 100.0,
                    ..untrack(|| hsv.get())
                })
            },
        ))
        .range(0.0..=100.0)
        .step(1.0)
        .accessible_label(labels.alpha.clone())
        .value_text(|percent| format!("{percent:.0}%"))
        .skin(strip(StripKind::Alpha))
        .into_element()
    });

    let fields = fields(&labels, alpha, hsv, color, apply.clone());

    let swatches = (!swatches.is_empty()).then(|| {
        row(swatches
            .into_iter()
            .map(|swatch| {
                let skin = look.swatch.clone();
                let selected = memo(move || same_rgba8(color.get(), swatch.color));
                let apply = apply.clone();
                let chosen = opaque_only(swatch.color);
                button(())
                    .accessible_label(swatch.name)
                    .skin(move |parts: ButtonParts| {
                        skin.build(SwatchParts {
                            color: swatch.color,
                            selected,
                            state: parts.state,
                        })
                    })
                    .on_click(move || apply(keep_hue(chosen, untrack(|| hsv.get()))))
                    .into_element()
            })
            .collect::<Vec<_>>())
        .gap(6.0)
        .wrap()
    });

    let element = look.picker.build(PickerParts {
        area,
        hue,
        alpha: alpha_strip,
        color,
        fields,
        swatches,
    });
    let semantics = Semantics::new(Role::Group);
    match label {
        Some(label) => element.semantics(semantics.label(label)),
        None => element.semantics(semantics),
    }
}

/// The hexadecimal field, then red, green, blue and opacity, each under its name.
fn fields(
    labels: &ColorLabels,
    alpha: bool,
    hsv: Signal<Hsv>,
    color: vitral_reactive::Memo<Color>,
    apply: Rc<dyn Fn(Hsv)>,
) -> Element {
    let captioned = |name: &str, field: Element| {
        column((text(name.to_owned()).font_size(11.0), field)).gap(2.0)
    };
    let hex_text = signal(to_hex(untrack(|| color.get()), alpha));
    let invalid = signal(false);
    effect(move || {
        let written = to_hex(color.get(), alpha);
        if untrack(|| hex_text.get()) != written {
            hex_text.set(written);
        }
        invalid.set(false);
    });
    let commit = {
        let apply = apply.clone();
        move || {
            let typed = untrack(|| hex_text.get());
            match parse_hex(&typed) {
                Some(parsed) => {
                    let parsed = if alpha {
                        parsed
                    } else {
                        parsed.with_alpha(1.0)
                    };
                    apply(keep_hue(parsed, untrack(|| hsv.get())));
                    hex_text.set(to_hex(untrack(|| color.get()), alpha));
                    invalid.set(false);
                }
                None => invalid.set(typed.trim() != to_hex(untrack(|| color.get()), alpha)),
            }
        }
    };
    let focus = FocusHandle::new();
    {
        let commit = commit.clone();
        let was_focused = std::cell::Cell::new(false);
        effect(move || {
            let focused = focus.is_focused();
            if was_focused.replace(focused) && !focused {
                commit();
            }
        });
    }
    let hex = text_field(hex_text)
        .focus(focus)
        .accessible_label(labels.hex.clone())
        .invalid(move || invalid.get())
        .max_length(9)
        .on_submit(move |_| commit())
        .width(96.0)
        .into_element();
    let channel = |index: usize, name: &str| {
        let apply = apply.clone();
        let field = number_field::<u8>(Binding::new(
            move || to_rgba8(color.get())[index],
            move |amount: u8| {
                let current = untrack(|| color.get());
                let mut channels = [current.r, current.g, current.b];
                channels[index] = f32::from(amount) / 255.0;
                let next = Color::rgba(channels[0], channels[1], channels[2], current.a);
                apply(keep_hue(next, untrack(|| hsv.get())));
            },
        ))
        .range(0.0..=255.0)
        .accessible_label(name.to_owned())
        .width(64.0)
        .into_element();
        captioned(name, field)
    };
    let mut parts = vec![
        captioned(&labels.hex, hex),
        channel(0, &labels.red),
        channel(1, &labels.green),
        channel(2, &labels.blue),
    ];
    if alpha {
        let apply = apply.clone();
        let field = number_field::<u8>(Binding::new(
            move || (hsv.get().a * 100.0).round() as u8,
            move |percent: u8| {
                apply(Hsv {
                    a: f32::from(percent) / 100.0,
                    ..untrack(|| hsv.get())
                })
            },
        ))
        .range(0.0..=100.0)
        .accessible_label(labels.alpha.clone())
        .width(64.0)
        .into_element();
        parts.push(captioned(&labels.alpha, field));
    }
    row(parts).gap(8.0).wrap().align_items(Align::End)
}

/// The behavior of the saturation and brightness area: pointing and dragging pick, the
/// arrow keys step.
struct AreaControl {
    hsv: Signal<Hsv>,
    apply: Rc<dyn Fn(Hsv)>,
}

impl AreaControl {
    fn pick(&self, cx: &ControlCx<'_>, position: Point) {
        let Some(rect) = cx.rect() else { return };
        if rect.size.width <= 0.0 || rect.size.height <= 0.0 {
            return;
        }
        let s = (position.x - rect.origin.x) / rect.size.width;
        let v = 1.0 - (position.y - rect.origin.y) / rect.size.height;
        (self.apply)(Hsv {
            s: s.clamp(0.0, 1.0),
            v: v.clamp(0.0, 1.0),
            ..untrack(|| self.hsv.get())
        });
    }

    fn step(&self, saturation: f32, value: f32) {
        let current = untrack(|| self.hsv.get());
        (self.apply)(Hsv {
            s: ((current.s + saturation) * 100.0).round() / 100.0,
            v: ((current.v + value) * 100.0).round() / 100.0,
            ..current
        });
    }
}

impl Control for AreaControl {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        match event {
            ControlEvent::PointerDown(pointer) => {
                cx.capture_pointer();
                cx.focus(false);
                self.pick(cx, pointer.position);
            }
            ControlEvent::PointerDrag(pointer) => self.pick(cx, pointer.position),
            ControlEvent::PointerUp { event, .. } => self.pick(cx, event.position),
            ControlEvent::Command { action, .. } if cx.is_target() => {
                let amount = 0.01;
                match action {
                    ControlAction::Left => self.step(-amount, 0.0),
                    ControlAction::Right => self.step(amount, 0.0),
                    ControlAction::Up => self.step(0.0, amount),
                    ControlAction::Down => self.step(0.0, -amount),
                    ControlAction::PageUp => self.step(0.0, 0.1),
                    ControlAction::PageDown => self.step(0.0, -0.1),
                    ControlAction::Home => self.step(-1.0, 0.0),
                    ControlAction::End => self.step(1.0, 0.0),
                    _ => return Propagation::Continue,
                }
            }
            ControlEvent::Assistive(SemanticAction::Increment) => self.step(0.0, 0.01),
            ControlEvent::Assistive(SemanticAction::Decrement) => self.step(0.0, -0.01),
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}

/// A button showing the color in `value`, which opens a [`color_picker`] in a popover.
/// Name it with [`ColorButton::accessible_label`]; the color's hexadecimal value is read
/// after the name.
pub fn color_button(value: impl Into<Binding<Color>>, labels: ColorLabels) -> ColorButton {
    ColorButton {
        config: Config {
            value: value.into(),
            labels,
            alpha: true,
            swatches: Vec::new(),
            label: None,
        },
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct ColorButton {
    config: Config,
}

impl ColorButton {
    /// Whether the color has an opacity to choose. True by default.
    pub fn alpha(mut self, alpha: bool) -> Self {
        self.config.alpha = alpha;
        self
    }

    /// Colors the picker offers at once.
    pub fn swatches(mut self, swatches: Vec<Swatch>) -> Self {
        self.config.swatches = swatches;
        self
    }

    /// The button's name, such as "Label color"; the picker is named after it too.
    pub fn accessible_label(mut self, label: impl Into<String>) -> Self {
        self.config.label = Some(label.into());
        self
    }
}

impl View for ColorButton {
    fn into_element(self) -> Element {
        untrack(move || {
            let config = self.config;
            let open = signal(false);
            let shown = config.value.clone();
            let alpha = config.alpha;
            let name = config.label.clone().unwrap_or_default();
            let spoken = {
                let shown = shown.clone();
                let name = name.clone();
                move || format!("{name}, {}", to_hex(shown.get(), alpha))
            };
            let square = {
                let shown = shown.clone();
                crate::look::color_square(move || shown.get(), || 16.0, || 3.0)
            };
            let anchor = button((square, text(move || to_hex(shown.get(), alpha))))
                .accessible_label(spoken)
                .on_click(move || open.update(|open| *open = !*open));
            popover(open, anchor, move || {
                build(config.clone(), Rc::new(RefCell::new(None))).padding(4.0)
            })
            .accessible_label(name)
            .into_element()
        })
    }
}

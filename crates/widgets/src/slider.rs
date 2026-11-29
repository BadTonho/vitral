//! Sliders.

use crate::{
    binding::Binding,
    common::{Callback, Common, ControlState, Handler},
    look::{SharedSkin, Skin, shared, use_look},
    range::Range,
};
use std::{cell::Cell, ops::RangeInclusive, rc::Rc};
use vitral_core::Point;
use vitral_reactive::{Memo, memo, untrack};
use vitral_view::{
    Control, ControlAction, ControlCx, ControlEvent, Element, ElementRef, NumericValue,
    Orientation, Propagation, Role, SemanticAction, Semantics, View,
};

/// What a slider's skin draws.
pub struct SliderParts {
    pub state: ControlState,
    /// Where the value is in the range, from 0 to 1.
    pub fraction: Memo<f32>,
    pub orientation: Orientation,
    /// Attach this to the element the thumb moves along. Without it, the whole slider is.
    pub track: ElementRef,
    /// Attach this to the thumb, so dragging keeps the point it was taken by.
    pub thumb: ElementRef,
}

/// A value chosen from a range by dragging a thumb, from 0 to 1 unless
/// [`Slider::range`] says otherwise. Arrow keys step it, PageUp and PageDown by larger
/// steps, and Home and End go to the ends. Name it with
/// [`Slider::accessible_label`] or [`Slider::labelled_by`].
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_widgets::slider;
///
/// let volume = signal(40.0);
/// let control = slider(volume)
///     .range(0.0..=100.0)
///     .step(5.0)
///     .accessible_label("Volume")
///     .value_text(|value| format!("{value} %"));
/// ```
pub fn slider(value: impl Into<Binding<f64>>) -> Slider {
    Slider {
        value: value.into(),
        min: 0.0,
        max: 1.0,
        step: None,
        page_step: None,
        orientation: Orientation::Horizontal,
        value_text: None,
        on_change: None,
        on_commit: None,
        skin: None,
        common: Common::default(),
    }
}

type ValueText = Box<dyn Fn(f64) -> String>;

#[must_use = "a component does nothing until it is part of a view"]
pub struct Slider {
    value: Binding<f64>,
    min: f64,
    max: f64,
    step: Option<f64>,
    page_step: Option<f64>,
    orientation: Orientation,
    value_text: Option<ValueText>,
    on_change: Option<Handler<f64>>,
    on_commit: Option<Handler<f64>>,
    skin: Option<SharedSkin<SliderParts>>,
    common: Common,
}

impl Slider {
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.min = *range.start();
        self.max = *range.end();
        self
    }

    /// Values are whole steps from the start of the range; the end can be chosen even when
    /// it is not. Without a step the value is continuous and keys move it by a hundredth of
    /// the range.
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    /// How much PageUp and PageDown change the value: a tenth of the range by default.
    pub fn page_step(mut self, step: f64) -> Self {
        self.page_step = Some(step);
        self
    }

    /// A vertical slider has its largest value at the top.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// How assistive technologies say a value, such as `"40 %"`, in the user's language.
    pub fn value_text(mut self, text: impl Fn(f64) -> String + 'static) -> Self {
        self.value_text = Some(Box::new(text));
        self
    }

    /// Runs each time the user changes the value, including while dragging.
    pub fn on_change(mut self, handler: impl FnMut(f64) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    /// Runs when the user finishes a change: at the end of a drag, and after each key.
    pub fn on_commit(mut self, handler: impl FnMut(f64) + 'static) -> Self {
        self.on_commit = Some(Box::new(handler));
        self
    }

    pub fn skin(mut self, skin: impl Skin<SliderParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

impl View for Slider {
    fn into_element(self) -> Element {
        untrack(move || {
            let mut common = self.common;
            let range = Range::new(self.min, self.max, self.step);
            let page = self
                .page_step
                .filter(|page| page.is_finite() && *page > 0.0)
                .unwrap_or_else(|| (range.span() / 10.0).max(range.step.unwrap_or(0.0)));
            let state = ControlState::new();
            let value = self.value;
            let fraction = {
                let value = value.clone();
                memo(move || range.fraction(value.get()) as f32)
            };
            let track = ElementRef::new();
            let thumb = ElementRef::new();
            let skin = self.skin.unwrap_or_else(|| use_look().slider);
            let element = skin.build(SliderParts {
                state,
                fraction,
                orientation: self.orientation,
                track,
                thumb,
            });
            let numeric = {
                let value = value.clone();
                move || NumericValue {
                    value: Some(range.clamp(value.get())),
                    min: Some(range.min),
                    max: Some(range.max),
                    step: Some(range.key_step()),
                }
            };
            let mut semantics = Semantics::new(Role::Slider)
                .numeric(numeric)
                .orientation(self.orientation);
            if let Some(text) = self.value_text {
                let value = value.clone();
                semantics = semantics.value(move || text(range.clamp(value.get())));
            }
            if let Some(label) = common.labelled_by {
                semantics = semantics.labelled_by(label);
            }
            let behavior = SliderBehavior {
                value,
                range,
                page,
                orientation: self.orientation,
                track,
                thumb,
                drag: Cell::new(None),
                on_change: Callback::new(self.on_change),
                on_commit: Callback::new(self.on_commit),
            };
            let focus = common.focus.take().unwrap_or_default();
            common.apply(
                element
                    .control(behavior)
                    .focus(focus)
                    .interaction(state.interaction)
                    .semantics(semantics),
            )
        })
    }
}

#[derive(Clone, Copy)]
struct SliderDrag {
    /// Where the thumb was taken, from its center.
    grab: Point,
    /// The value when the drag began.
    start: f64,
}

struct SliderBehavior {
    value: Binding<f64>,
    range: Range,
    page: f64,
    orientation: Orientation,
    track: ElementRef,
    thumb: ElementRef,
    drag: Cell<Option<SliderDrag>>,
    on_change: Rc<Callback<f64>>,
    on_commit: Rc<Callback<f64>>,
}

impl SliderBehavior {
    fn current(&self) -> f64 {
        self.range.clamp(untrack(|| self.value.get()))
    }

    /// Stores a value the user chose. Returns it when it changed.
    fn change(&self, value: f64) -> Option<f64> {
        if value == untrack(|| self.value.get()) {
            return None;
        }
        self.value.set(value);
        Some(value)
    }

    /// A change that is complete by itself, as from a key.
    fn change_and_commit(&self, value: f64) {
        if let Some(value) = self.change(value) {
            // The callbacks come last: the application may remove the slider.
            let (on_change, on_commit) = (self.on_change.clone(), self.on_commit.clone());
            on_change.call(value);
            on_commit.call(value);
        }
    }

    /// The value for the pointer at `position`, keeping the thumb's grabbed point under it.
    fn value_at(&self, cx: &ControlCx<'_>, position: Point, grab: Point) -> Option<f64> {
        let track = cx.rect_of(self.track).or_else(|| cx.rect())?;
        let thumb = cx
            .rect_of(self.thumb)
            .map(|rect| rect.size)
            .unwrap_or_default();
        let (offset, travel) = match self.orientation {
            Orientation::Horizontal => (
                position.x - grab.x - track.origin.x - thumb.width / 2.0,
                track.size.width - thumb.width,
            ),
            Orientation::Vertical => (
                // The largest value is at the top.
                track.bottom() - thumb.height / 2.0 - (position.y - grab.y),
                track.size.height - thumb.height,
            ),
        };
        if travel <= 0.0 {
            return None;
        }
        Some(self.range.at(f64::from(offset / travel)))
    }

    fn drag_to(&self, cx: &ControlCx<'_>, position: Point) {
        let Some(drag) = self.drag.get() else { return };
        if let Some(value) = self.value_at(cx, position, drag.grab)
            && let Some(value) = self.change(value)
        {
            self.on_change.clone().call(value);
        }
    }

    fn end_drag(&self) {
        let Some(drag) = self.drag.take() else { return };
        let value = self.current();
        if value != drag.start {
            self.on_commit.clone().call(value);
        }
    }

    /// The value a key leads to.
    fn key_target(&self, action: ControlAction) -> Option<f64> {
        let step = self.range.key_step();
        let current = self.current();
        Some(match action {
            ControlAction::Up | ControlAction::Right => self.range.step_from(current, step),
            ControlAction::Down | ControlAction::Left => self.range.step_from(current, -step),
            ControlAction::PageUp => self.range.step_from(current, self.page),
            ControlAction::PageDown => self.range.step_from(current, -self.page),
            ControlAction::Home => self.range.min,
            ControlAction::End => self.range.max,
            _ => return None,
        })
    }
}

impl Control for SliderBehavior {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        match event {
            ControlEvent::PointerDown(pointer) => {
                let on_thumb = cx
                    .rect_of(self.thumb)
                    .filter(|thumb| thumb.contains(pointer.position));
                let grab = on_thumb.map_or(Point::default(), |thumb| {
                    Point::new(
                        pointer.position.x - thumb.origin.x - thumb.size.width / 2.0,
                        pointer.position.y - thumb.origin.y - thumb.size.height / 2.0,
                    )
                });
                self.drag.set(Some(SliderDrag {
                    grab,
                    start: self.current(),
                }));
                cx.capture_pointer();
                self.drag_to(cx, pointer.position);
            }
            ControlEvent::PointerDrag(pointer) => self.drag_to(cx, pointer.position),
            ControlEvent::PointerUp { event, .. } => {
                self.drag_to(cx, event.position);
                self.end_drag();
            }
            ControlEvent::PointerCancel => self.end_drag(),
            ControlEvent::Command { action, .. } if cx.is_target() => {
                match self.key_target(*action) {
                    Some(value) => self.change_and_commit(value),
                    None => return Propagation::Continue,
                }
            }
            ControlEvent::Assistive(action) => {
                let step = self.range.key_step();
                let value = match action {
                    SemanticAction::Increment => self.range.step_from(self.current(), step),
                    SemanticAction::Decrement => self.range.step_from(self.current(), -step),
                    SemanticAction::SetNumericValue(value) if value.is_finite() => {
                        self.range.snap(*value)
                    }
                    SemanticAction::SetValue(text) => match text.trim().parse::<f64>() {
                        Ok(value) if value.is_finite() => self.range.snap(value),
                        _ => return Propagation::Continue,
                    },
                    _ => return Propagation::Continue,
                };
                self.change_and_commit(value);
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}

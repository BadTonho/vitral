//! The date field: a date typed as text, or chosen from a calendar in a popover.

use crate::{
    calendar::{Allowed, calendar},
    date::{Date, Weekday},
    labels::DateLabels,
};
use std::{cell::RefCell, rc::Rc};
use vitral_core::{Corners, Point, Rect};
use vitral_layout::Length;
use vitral_reactive::{effect, signal, untrack};
use vitral_render::StrokeStyle;
use vitral_view::{Element, FocusHandle, IntoProp, Prop, View, canvas, use_theme};
use vitral_widgets::{Binding, button, popover, text_field};

type Changed = Rc<RefCell<Option<Box<dyn FnMut(Option<Date>)>>>>;

/// A small calendar page, drawn in the text's color, so it needs no icon font.
fn calendar_icon() -> Element {
    let theme = use_theme();
    canvas(move |painter, size| {
        let color = theme.with(|theme| theme.colors.text);
        let side = size.width.min(size.height);
        let unit = side / 14.0;
        let page = Rect::new(unit, 2.0 * unit, 12.0 * unit, 11.0 * unit);
        let line = StrokeStyle::new(1.25 * unit);
        painter.stroke_rounded_rect(page, Corners::all(1.5 * unit), color, line.clone());
        painter.fill_rect(Rect::new(unit, 2.0 * unit, 12.0 * unit, 3.0 * unit), color);
        for (x, y) in [
            (4.0, 8.0),
            (7.0, 8.0),
            (10.0, 8.0),
            (4.0, 11.0),
            (7.0, 11.0),
        ] {
            painter.fill_rect(
                Rect::new((x - 0.75) * unit, (y - 0.75) * unit, 1.5 * unit, 1.5 * unit),
                color,
            );
        }
        for x in [4.0, 10.0] {
            painter.draw_line(
                Point::new(x * unit, 0.5 * unit),
                Point::new(x * unit, 3.0 * unit),
                color,
                line.clone(),
            );
        }
    })
    .width(Length::Px(14.0))
    .height(Length::Px(14.0))
    .semantics_hidden()
}

/// A field holding a date, `None` while empty. The user types it in the format of
/// [`DateLabels::format`], or opens a calendar from the button at its end. What they type
/// is read when they press Enter or leave the field; text that is not a date that can be
/// chosen marks the field invalid and leaves the value as it was.
///
/// ```
/// use vitral_date_picker::{Date, DateLabels, date_field};
/// use vitral_reactive::signal;
///
/// # let labels = DateLabels::new(["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"],
/// #     ["M", "T", "W", "T", "F", "S", "S"]);
/// let due = signal(None::<Date>);
/// let field = date_field(due, labels.open_calendar("Choose a date"))
///     .accessible_label("Due date")
///     .placeholder("YYYY-MM-DD");
/// ```
pub fn date_field(value: impl Into<Binding<Option<Date>>>, labels: DateLabels) -> DateField {
    DateField {
        value: value.into(),
        labels,
        allowed: Allowed {
            min: None,
            max: None,
            disabled: None,
        },
        first_weekday: Weekday::Monday,
        today: None,
        label: None,
        placeholder: None,
        on_change: None,
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct DateField {
    value: Binding<Option<Date>>,
    labels: DateLabels,
    allowed: Allowed,
    first_weekday: Weekday,
    today: Option<Prop<Option<Date>>>,
    label: Option<String>,
    placeholder: Option<String>,
    on_change: Option<Box<dyn FnMut(Option<Date>)>>,
}

impl DateField {
    /// The earliest date that can be chosen.
    pub fn min(mut self, min: Date) -> Self {
        self.allowed.min = Some(min);
        self
    }

    /// The latest date that can be chosen.
    pub fn max(mut self, max: Date) -> Self {
        self.allowed.max = Some(max);
        self
    }

    /// Dates for which `disabled` is true cannot be chosen.
    pub fn disable(mut self, disabled: impl Fn(Date) -> bool + 'static) -> Self {
        self.allowed.disabled = Some(Rc::new(disabled));
        self
    }

    /// The day the calendar's weeks start on: Monday by default.
    pub fn first_weekday(mut self, weekday: Weekday) -> Self {
        self.first_weekday = weekday;
        self
    }

    /// The day the calendar marks as today and opens on while the field is empty.
    pub fn today(mut self, today: impl IntoProp<Option<Date>>) -> Self {
        self.today = Some(today.into_prop());
        self
    }

    /// The field's name, in the user's language. The calendar is named after it too.
    pub fn accessible_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// What the empty field shows, such as the format to type.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Runs when the user changes the date, after the value holds it.
    pub fn on_change(mut self, handler: impl FnMut(Option<Date>) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }
}

impl View for DateField {
    fn into_element(self) -> Element {
        untrack(move || build(self))
    }
}

fn build(field: DateField) -> Element {
    let DateField {
        value,
        labels,
        allowed,
        first_weekday,
        today,
        label,
        placeholder,
        on_change,
    } = field;
    let today: Rc<dyn Fn() -> Option<Date>> = match today {
        None => Rc::new(|| None),
        Some(Prop::Static(date)) => Rc::new(move || date),
        Some(Prop::Dynamic(compute)) => Rc::from(compute),
    };
    let on_change: Changed = Rc::new(RefCell::new(on_change));
    let written = {
        let labels = labels.clone();
        move |date: Option<Date>| {
            date.map(|date| labels.format_date(date))
                .unwrap_or_default()
        }
    };
    let text = signal(written(value.get()));
    let invalid = signal(false);
    // The text follows the value, whoever changes it.
    {
        let (value, written) = (value.clone(), written.clone());
        effect(move || {
            let shown = written(value.get());
            if untrack(|| text.get()) != shown {
                text.set(shown);
            }
            invalid.set(false);
        });
    }
    let store = {
        let (value, on_change) = (value.clone(), on_change.clone());
        move |date: Option<Date>| {
            invalid.set(false);
            if untrack(|| value.get()) == date {
                return;
            }
            value.set(date);
            let handler = on_change.borrow_mut().take();
            if let Some(mut handler) = handler {
                handler(date);
                on_change.borrow_mut().get_or_insert(handler);
            }
        }
    };
    let commit = {
        let (labels, allowed, store, value, written) = (
            labels.clone(),
            allowed.clone(),
            store.clone(),
            value.clone(),
            written.clone(),
        );
        move || {
            let typed = untrack(|| text.get());
            let typed = typed.trim();
            if typed.is_empty() {
                store(None);
                return;
            }
            match labels.parse_date(typed) {
                Some(date) if allowed.allows(date) => {
                    store(Some(date));
                    // Written back the field's way, as "2024-2-9" becomes "2024-02-09".
                    text.set(written(Some(date)));
                }
                _ => {
                    // Unchanged text is not an error, even if the value was set elsewhere.
                    let current = written(untrack(|| value.get()));
                    invalid.set(typed != current);
                }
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
    let open = signal(false);
    let picker = {
        let open_label = labels.open_calendar.clone();
        let popover_label = label.clone().unwrap_or_else(|| open_label.clone());
        let label = label.clone();
        let value = value.clone();
        let store = store.clone();
        popover(
            open,
            button(calendar_icon())
                .accessible_label(open_label)
                .on_click(move || open.update(|open| *open = !*open)),
            move || {
                let store = store.clone();
                let mut picker = calendar(value.clone(), labels.clone())
                    .first_weekday(first_weekday)
                    .focus_on_open()
                    .on_change(move |date| {
                        store(Some(date));
                        open.set(false);
                    });
                let today = today.clone();
                picker = picker.today(move || today());
                if let Some(min) = allowed.min {
                    picker = picker.min(min);
                }
                if let Some(max) = allowed.max {
                    picker = picker.max(max);
                }
                if let Some(disabled) = allowed.disabled.clone() {
                    picker = picker.disable(move |date| disabled(date));
                }
                if let Some(label) = &label {
                    picker = picker.accessible_label(label.clone());
                }
                picker
            },
        )
        .accessible_label(popover_label)
    };
    let mut field = text_field(text)
        .focus(focus)
        .invalid(move || invalid.get())
        .on_submit(move |_| commit())
        .trailing(picker);
    if let Some(label) = label {
        field = field.accessible_label(label);
    }
    if let Some(placeholder) = placeholder {
        field = field.placeholder(placeholder);
    }
    field.into_element()
}

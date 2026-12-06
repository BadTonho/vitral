//! How the calendar appears, kept apart from how it behaves.

use std::rc::Rc;
use vitral_reactive::{Memo, provide_context, use_context};
use vitral_view::{Element, Interaction, column, container, row};
use vitral_widgets::Skin;

/// What a day's skin draws.
pub struct DayParts {
    /// The day's number, as text.
    pub label: Element,
    /// Whether the day is hovered, pressed or focused.
    pub interaction: Interaction,
    pub selected: Memo<bool>,
    /// Whether it is the day the application gave as today.
    pub today: Memo<bool>,
    /// Whether it belongs to the month before or after the one shown.
    pub outside: Memo<bool>,
    /// Whether it cannot be chosen.
    pub disabled: Memo<bool>,
}

/// What a calendar's skin draws. Every part is ready to place; the skin arranges them.
pub struct CalendarParts {
    /// The button that shows the month before.
    pub previous: Element,
    /// The month and year shown.
    pub title: Element,
    /// The button that shows the month after.
    pub next: Element,
    /// The names of the days of the week, in the order of the columns.
    pub weekdays: Element,
    /// The weeks, one row each, seven days a row.
    pub days: Element,
}

type SharedSkin<P> = Rc<dyn Skin<P>>;

/// A skin for each part of the date picker. Start from [`DatePickerLook::vitral`] or
/// [`DatePickerLook::unstyled`] and replace the skins you want.
#[derive(Clone)]
pub struct DatePickerLook {
    pub(crate) day: SharedSkin<DayParts>,
    pub(crate) calendar: SharedSkin<CalendarParts>,
}

impl DatePickerLook {
    /// Days that show only their numbers, in a plain arrangement, with full keyboard and
    /// screen reader support.
    pub fn unstyled() -> Self {
        Self {
            day: Rc::new(|parts: DayParts| container(parts.label)),
            calendar: Rc::new(|parts: CalendarParts| {
                column((
                    row((parts.previous, parts.title.grow(1.0), parts.next)),
                    parts.weekdays,
                    parts.days,
                ))
            }),
        }
    }

    /// Vitral's own look, following the window's theme.
    #[cfg(feature = "vitral-look")]
    pub fn vitral() -> Self {
        Self {
            day: Rc::new(crate::vitral_look::day),
            calendar: Rc::new(crate::vitral_look::calendar),
        }
    }

    pub fn with_day(mut self, skin: impl Skin<DayParts>) -> Self {
        self.day = Rc::new(skin);
        self
    }

    pub fn with_calendar(mut self, skin: impl Skin<CalendarParts>) -> Self {
        self.calendar = Rc::new(skin);
        self
    }
}

impl Default for DatePickerLook {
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

/// Uses `look` for the calendars built from here on, in the scope that is running and what
/// it builds.
pub fn provide_date_picker_look(look: DatePickerLook) {
    provide_context(look);
}

/// The date picker look of the interface being built.
pub fn use_date_picker_look() -> DatePickerLook {
    use_context::<DatePickerLook>().unwrap_or_default()
}

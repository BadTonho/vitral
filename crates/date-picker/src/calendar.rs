//! The calendar: a month of days to choose one from.

use crate::{
    date::{Date, Weekday},
    labels::DateLabels,
    look::{CalendarParts, DayParts, use_date_picker_look},
};
use std::{cell::RefCell, rc::Rc};
use vitral_layout::Align;
use vitral_reactive::{Memo, Signal, effect, memo, signal, untrack};
use vitral_view::{
    Element, FocusHandle, Interaction, IntoProp, Key, KeyEvent, Live, NamedKey, Prop, Propagation,
    Role, Semantics, View, column, container, row, text,
};
use vitral_widgets::{Binding, button};

/// How many weeks the calendar shows: always six, so its height never changes.
pub const WEEKS: usize = 6;

impl IntoProp<Option<Date>> for Date {
    fn into_prop(self) -> Prop<Option<Date>> {
        Prop::Static(Some(self))
    }
}

/// Which dates can be chosen.
#[derive(Clone)]
pub(crate) struct Allowed {
    pub min: Option<Date>,
    pub max: Option<Date>,
    pub disabled: Option<Rc<dyn Fn(Date) -> bool>>,
}

impl Allowed {
    pub fn in_range(&self, date: Date) -> bool {
        self.min.is_none_or(|min| date >= min) && self.max.is_none_or(|max| date <= max)
    }

    pub fn allows(&self, date: Date) -> bool {
        self.in_range(date)
            && !self
                .disabled
                .as_ref()
                .is_some_and(|disabled| disabled(date))
    }

    pub fn clamp(&self, date: Date) -> Date {
        let date = self.min.map_or(date, |min| date.max(min));
        self.max.map_or(date, |max| date.min(max))
    }

    /// The nearest date that can be chosen from `from`, going `step` days at a time, within
    /// a year's search.
    fn search(&self, from: Date, step: i64) -> Option<Date> {
        let mut date = from;
        for _ in 0..=366 {
            if self.allows(date) {
                return Some(date);
            }
            date = date.add_days(step)?;
            if !self.in_range(date) {
                return None;
            }
        }
        None
    }

    /// Where a move from `cursor` toward `target` lands: on `target` when it can be chosen,
    /// or else the nearest date that can, past it in the direction of the move, or before it.
    pub fn land(&self, cursor: Date, target: Date) -> Option<Date> {
        let forward = target >= cursor;
        let target = self.clamp(target);
        let (ahead, back) = if forward { (1, -1) } else { (-1, 1) };
        self.search(target, ahead)
            .or_else(|| self.search(target, back))
    }
}

/// A move of the keyboard cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    Days(i64),
    Months(i32),
    Years(i32),
    WeekStart,
    WeekEnd,
}

impl Move {
    /// The move a key makes, as in a grid of dates: arrows by a day or a week, Home and End
    /// to the ends of the week, PageUp and PageDown by a month, or a year with Shift.
    pub fn for_key(event: &KeyEvent) -> Option<Self> {
        let Key::Named(key) = &event.key else {
            return None;
        };
        let shift = event.modifiers.shift;
        Some(match key {
            NamedKey::ArrowLeft => Move::Days(-1),
            NamedKey::ArrowRight => Move::Days(1),
            NamedKey::ArrowUp => Move::Days(-7),
            NamedKey::ArrowDown => Move::Days(7),
            NamedKey::Home => Move::WeekStart,
            NamedKey::End => Move::WeekEnd,
            NamedKey::PageUp if shift => Move::Years(-1),
            NamedKey::PageDown if shift => Move::Years(1),
            NamedKey::PageUp => Move::Months(-1),
            NamedKey::PageDown => Move::Months(1),
            _ => return None,
        })
    }

    pub fn apply(self, cursor: Date, first: Weekday) -> Option<Date> {
        match self {
            Move::Days(days) => cursor.add_days(days),
            Move::Months(months) => cursor.add_months(months),
            Move::Years(years) => cursor.add_years(years),
            Move::WeekStart => Some(cursor.start_of_week(first)),
            Move::WeekEnd => cursor.start_of_week(first).add_days(6),
        }
    }
}

type Changed = Rc<RefCell<Option<Box<dyn FnMut(Date)>>>>;

/// A month of days to choose a date from, with buttons for the months before and after.
/// `selected` holds the chosen date, `None` while there is none.
///
/// It is one Tab stop. The arrow keys move by a day or a week, Home and End to the start
/// and end of the week, PageUp and PageDown by a month and, with Shift, by a year; Enter or
/// Space chooses the day. Assistive technologies read it as a grid of days named by
/// [`DateLabels::spoken`].
///
/// ```
/// use vitral_date_picker::{Date, DateLabels, Weekday, calendar};
/// use vitral_reactive::signal;
///
/// # let labels = DateLabels::new(["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"],
/// #     ["M", "T", "W", "T", "F", "S", "S"]);
/// let check_in = signal(None::<Date>);
/// let picker = calendar(check_in, labels)
///     .min(Date::new(2025, 1, 1).unwrap())
///     .first_weekday(Weekday::Sunday)
///     .disable(|date| date.weekday() == Weekday::Sunday);
/// ```
pub fn calendar(selected: impl Into<Binding<Option<Date>>>, labels: DateLabels) -> Calendar {
    Calendar {
        selected: selected.into(),
        labels,
        allowed: Allowed {
            min: None,
            max: None,
            disabled: None,
        },
        first_weekday: Weekday::Monday,
        today: None,
        label: None,
        on_change: None,
        focus_now: false,
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Calendar {
    selected: Binding<Option<Date>>,
    labels: DateLabels,
    allowed: Allowed,
    first_weekday: Weekday,
    today: Option<Prop<Option<Date>>>,
    label: Option<String>,
    on_change: Option<Box<dyn FnMut(Date)>>,
    focus_now: bool,
}

impl Calendar {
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

    /// Dates for which `disabled` is true cannot be chosen, such as weekends or days that
    /// are fully booked. The keyboard skips them.
    pub fn disable(mut self, disabled: impl Fn(Date) -> bool + 'static) -> Self {
        self.allowed.disabled = Some(Rc::new(disabled));
        self
    }

    /// The day the weeks start on: Monday by default. Many regions start on Sunday.
    pub fn first_weekday(mut self, weekday: Weekday) -> Self {
        self.first_weekday = weekday;
        self
    }

    /// The day to mark as today, and to show first while nothing is chosen. Pass a date, or
    /// a closure that reads a signal so the mark moves at midnight. Without it, the
    /// calendar opens on today in UTC and marks no day.
    pub fn today(mut self, today: impl IntoProp<Option<Date>>) -> Self {
        self.today = Some(today.into_prop());
        self
    }

    /// The name assistive technologies give the calendar, such as "Check-in date". The
    /// month shown is added to it.
    pub fn accessible_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Runs when the user chooses a date, after `selected` holds it.
    pub fn on_change(mut self, handler: impl FnMut(Date) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    /// Moves focus to the chosen day, or the day shown first, as soon as the calendar is
    /// built, as when it opens in a popover.
    pub fn focus_on_open(mut self) -> Self {
        self.focus_now = true;
        self
    }
}

impl View for Calendar {
    fn into_element(self) -> Element {
        untrack(move || build(self))
    }
}

fn build(calendar: Calendar) -> Element {
    let Calendar {
        selected,
        labels,
        allowed,
        first_weekday,
        today,
        label,
        on_change,
        focus_now,
    } = calendar;
    let look = use_date_picker_look();
    let today: Rc<dyn Fn() -> Option<Date>> = match today {
        None => Rc::new(|| None),
        Some(Prop::Static(date)) => Rc::new(move || date),
        Some(Prop::Dynamic(compute)) => Rc::from(compute),
    };
    let start = selected
        .get()
        .or_else(|| today())
        .unwrap_or_else(Date::today_utc);
    let cursor = signal(allowed.clamp(start));
    // The cursor follows a date the application chooses.
    {
        let selected = selected.clone();
        effect(move || {
            if let Some(date) = selected.get()
                && untrack(|| cursor.get()) != date
            {
                cursor.set(date);
            }
        });
    }
    let month = memo(move || cursor.get().first_of_month());
    let grid_start = memo(move || month.get().start_of_week(first_weekday));
    let handles: Rc<[FocusHandle]> = (0..WEEKS * 7).map(|_| FocusHandle::new()).collect();
    let on_change: Changed = Rc::new(RefCell::new(on_change));
    let labels = Rc::new(labels);
    let today: Memo<Option<Date>> = memo(move || today());

    let focus_cursor = {
        let handles = handles.clone();
        move || {
            let index = grid_start
                .get_untracked()
                .days_until(cursor.get_untracked());
            if let Some(handle) = usize::try_from(index).ok().and_then(|at| handles.get(at)) {
                handle.focus();
            }
        }
    };
    let choose = {
        let (allowed, selected) = (allowed.clone(), selected.clone());
        move |date: Date| {
            if !allowed.allows(date) {
                return;
            }
            cursor.set(date);
            if untrack(|| selected.get()) != Some(date) {
                selected.set(Some(date));
            }
            let handler = on_change.borrow_mut().take();
            if let Some(mut handler) = handler {
                // Last: the application may remove the calendar.
                handler(date);
                on_change.borrow_mut().get_or_insert(handler);
            }
        }
    };
    let move_cursor = {
        let (allowed, focus_cursor) = (allowed.clone(), focus_cursor.clone());
        move |step: Move, focus: bool| {
            let from = cursor.get_untracked();
            let Some(target) = step.apply(from, first_weekday) else {
                return;
            };
            if let Some(date) = allowed.land(from, target) {
                cursor.set(date);
                if focus {
                    focus_cursor();
                }
            }
        }
    };

    let days: Vec<Element> = (0..WEEKS)
        .map(|week| {
            let cells: Vec<Element> = (0..7)
                .map(|column| {
                    let index = week * 7 + column;
                    day_cell(
                        &look.day,
                        index,
                        handles[index],
                        DayState {
                            grid_start,
                            cursor,
                            month,
                            today,
                            selected: selected.clone(),
                            allowed: allowed.clone(),
                        },
                        labels.clone(),
                        {
                            let choose = choose.clone();
                            move |date| choose(date)
                        },
                    )
                })
                .collect();
            row(cells).semantics(Semantics::new(Role::Row))
        })
        .collect();
    let grid_label = {
        let labels = labels.clone();
        move || {
            let title = labels.month_title(month.get());
            match &label {
                Some(label) => format!("{label}, {title}"),
                None => title,
            }
        }
    };
    let keys = {
        let choose = choose.clone();
        let move_cursor = move_cursor.clone();
        move |event: &KeyEvent| -> Propagation {
            if let Some(step) = Move::for_key(event) {
                move_cursor(step, true);
                return Propagation::Stop;
            }
            match &event.key {
                Key::Named(NamedKey::Enter | NamedKey::Space) => {
                    choose(cursor.get_untracked());
                    Propagation::Stop
                }
                Key::Character(character) if character == " " => {
                    choose(cursor.get_untracked());
                    Propagation::Stop
                }
                _ => Propagation::Continue,
            }
        }
    };
    let days = column(days)
        .focus_group()
        .semantics(
            Semantics::new(Role::Grid)
                .label(grid_label)
                .grid_size(|| (WEEKS, 7)),
        )
        .on_key_down(keys);

    let weekdays = row(Weekday::ALL
        .iter()
        .map(|&weekday| Weekday::from_index(weekday.index() + first_weekday.index()))
        .map(|weekday| {
            let name = labels.weekday_name(weekday).to_owned();
            container(text(name.clone()))
                .grow(1.0)
                .basis(0.0)
                .align_items(Align::Center)
                .semantics(Semantics::new(Role::ColumnHeader).label(name))
        })
        .collect::<Vec<_>>())
    .semantics_hidden();

    let month_button = |step: i32, name: String, glyph: &'static str| {
        let move_cursor = move_cursor.clone();
        let allowed = allowed.clone();
        button(glyph)
            .accessible_label(name)
            .disabled(move || {
                // Nothing to show when that whole month is out of range.
                let shown = month.get();
                match step {
                    -1 => allowed.min.is_some_and(|min| shown <= min.first_of_month()),
                    _ => allowed.max.is_some_and(|max| shown >= max.first_of_month()),
                }
            })
            .on_click(move || move_cursor(Move::Months(step), false))
    };
    let previous = month_button(-1, labels.previous_month.clone(), "‹").into_element();
    let next = month_button(1, labels.next_month.clone(), "›").into_element();
    let title = {
        let labels = labels.clone();
        text(move || labels.month_title(month.get()))
            .bold()
            .semantics(Semantics::new(Role::Label).live(Live::Polite))
    };
    let element = look.calendar.build(CalendarParts {
        previous,
        title,
        next,
        weekdays,
        days,
    });
    if focus_now {
        focus_cursor();
    }
    element
}

/// What every day reads.
#[derive(Clone)]
struct DayState {
    grid_start: Memo<Date>,
    cursor: Signal<Date>,
    month: Memo<Date>,
    today: Memo<Option<Date>>,
    selected: Binding<Option<Date>>,
    allowed: Allowed,
}

fn day_cell(
    skin: &Rc<dyn vitral_widgets::Skin<DayParts>>,
    index: usize,
    focus: FocusHandle,
    state: DayState,
    labels: Rc<DateLabels>,
    choose: impl Fn(Date) + 'static,
) -> Element {
    let DayState {
        grid_start,
        cursor,
        month,
        today,
        selected,
        allowed,
    } = state;
    let date = memo(move || {
        grid_start
            .get()
            .add_days(index as i64)
            .unwrap_or_else(|| grid_start.get())
    });
    let is_selected = memo(move || selected.get() == Some(date.get()));
    let is_today = memo(move || today.get() == Some(date.get()));
    let outside = memo(move || !date.get().same_month(month.get()));
    let disabled = memo(move || !allowed.allows(date.get()));
    let interaction = Interaction::new();
    let element = skin.build(DayParts {
        label: text(move || date.get().day().to_string()),
        interaction,
        selected: is_selected,
        today: is_today,
        outside,
        disabled,
    });
    element
        .grow(1.0)
        .basis(0.0)
        .interaction(interaction)
        .focus(focus)
        .group_current(move || cursor.get() == date.get())
        .disabled(move || disabled.get())
        .semantics(
            Semantics::new(Role::GridCell)
                .label(move || labels.speak(date.get()))
                .selected(move || is_selected.get())
                .grid_position((index / 7, index % 7)),
        )
        .on_click(move |_| {
            let date = date.get_untracked();
            cursor.set(date);
            choose(date);
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).unwrap()
    }

    #[test]
    fn moves_land_on_dates_that_can_be_chosen() {
        let allowed = Allowed {
            min: Some(date(2024, 2, 5)),
            max: Some(date(2024, 3, 20)),
            disabled: Some(Rc::new(|date: Date| date.weekday() == Weekday::Saturday)),
        };
        // Friday 9 February, right: Saturday is skipped.
        assert_eq!(
            allowed.land(date(2024, 2, 9), date(2024, 2, 10)),
            Some(date(2024, 2, 11))
        );
        // Left from Sunday skips Saturday back to Friday.
        assert_eq!(
            allowed.land(date(2024, 2, 11), date(2024, 2, 10)),
            Some(date(2024, 2, 9))
        );
        // Past the minimum, the move stops on it.
        assert_eq!(
            allowed.land(date(2024, 2, 6), date(2024, 1, 30)),
            Some(date(2024, 2, 5))
        );
        // Past the maximum, the move stops on it.
        assert_eq!(
            allowed.land(date(2024, 3, 15), date(2024, 4, 15)),
            Some(date(2024, 3, 20))
        );
        let none = Allowed {
            min: None,
            max: None,
            disabled: Some(Rc::new(|_| true)),
        };
        assert_eq!(none.land(date(2024, 2, 9), date(2024, 2, 10)), None);
    }

    #[test]
    fn keys_move_like_a_grid_of_dates() {
        let from = date(2024, 1, 31);
        let first = Weekday::Monday;
        assert_eq!(Move::Days(7).apply(from, first), Some(date(2024, 2, 7)));
        assert_eq!(Move::Months(1).apply(from, first), Some(date(2024, 2, 29)));
        assert_eq!(Move::Years(-1).apply(from, first), Some(date(2023, 1, 31)));
        // Wednesday 31 January: its week runs Monday 29 January to Sunday 4 February.
        assert_eq!(Move::WeekStart.apply(from, first), Some(date(2024, 1, 29)));
        assert_eq!(Move::WeekEnd.apply(from, first), Some(date(2024, 2, 4)));
        assert_eq!(
            Move::WeekStart.apply(from, Weekday::Sunday),
            Some(date(2024, 1, 28))
        );
    }
}

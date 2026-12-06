//! The words a calendar shows and speaks, which come from the application in the user's
//! language.

use crate::date::{Date, Weekday};
use std::rc::Rc;

type Format = Rc<dyn Fn(Date) -> String>;
type Parse = Rc<dyn Fn(&str) -> Option<Date>>;

/// The names and formats a calendar and a date field use. Vitral ships no words of its own:
/// the application supplies them in the user's language.
///
/// ```
/// use vitral_date_picker::DateLabels;
///
/// let labels = DateLabels::new(
///     ["January", "February", "March", "April", "May", "June", "July", "August",
///      "September", "October", "November", "December"],
///     ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
/// )
/// .previous_month("Previous month")
/// .next_month("Next month")
/// .open_calendar("Choose a date")
/// .format(|date| format!("{}/{}/{}", date.month(), date.day(), date.year()));
/// ```
#[derive(Clone)]
pub struct DateLabels {
    pub(crate) months: Rc<[String; 12]>,
    pub(crate) weekdays: Rc<[String; 7]>,
    pub(crate) previous_month: String,
    pub(crate) next_month: String,
    pub(crate) open_calendar: String,
    pub(crate) format: Format,
    pub(crate) parse: Parse,
    pub(crate) spoken: Option<Format>,
    pub(crate) title: Option<Format>,
}

impl DateLabels {
    /// The names of the months, from January, and short names of the days of the week,
    /// from Monday, as shown above the calendar's columns.
    pub fn new<M: Into<String>, W: Into<String>>(months: [M; 12], weekdays: [W; 7]) -> Self {
        Self {
            months: Rc::new(months.map(Into::into)),
            weekdays: Rc::new(weekdays.map(Into::into)),
            previous_month: String::new(),
            next_month: String::new(),
            open_calendar: String::new(),
            format: Rc::new(|date| date.to_string()),
            parse: Rc::new(|text| text.parse().ok()),
            spoken: None,
            title: None,
        }
    }

    /// The name of the button that shows the month before.
    pub fn previous_month(mut self, label: impl Into<String>) -> Self {
        self.previous_month = label.into();
        self
    }

    /// The name of the button that shows the month after.
    pub fn next_month(mut self, label: impl Into<String>) -> Self {
        self.next_month = label.into();
        self
    }

    /// The name of a date field's button that opens its calendar.
    pub fn open_calendar(mut self, label: impl Into<String>) -> Self {
        self.open_calendar = label.into();
        self
    }

    /// How a date field writes a date. `YYYY-MM-DD` by default.
    pub fn format(mut self, format: impl Fn(Date) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    /// How a date field reads what the user typed, `None` when it is not a date.
    /// `YYYY-MM-DD` by default. Accept at least what [`DateLabels::format`] writes.
    pub fn parse(mut self, parse: impl Fn(&str) -> Option<Date> + 'static) -> Self {
        self.parse = Rc::new(parse);
        self
    }

    /// How assistive technologies say a day of the calendar, such as "Friday, 9 February
    /// 2024". By default, the day, the month's name and the year.
    pub fn spoken(mut self, spoken: impl Fn(Date) -> String + 'static) -> Self {
        self.spoken = Some(Rc::new(spoken));
        self
    }

    /// The calendar's heading for the month of `date`. By default, the month's name and
    /// the year.
    pub fn title(mut self, title: impl Fn(Date) -> String + 'static) -> Self {
        self.title = Some(Rc::new(title));
        self
    }

    /// The name of `month`, from 1 to 12.
    pub fn month_name(&self, month: u8) -> &str {
        &self.months[usize::from(month.clamp(1, 12)) - 1]
    }

    /// The short name of `weekday`.
    pub fn weekday_name(&self, weekday: Weekday) -> &str {
        &self.weekdays[weekday.index()]
    }

    pub fn format_date(&self, date: Date) -> String {
        (self.format)(date)
    }

    pub fn parse_date(&self, text: &str) -> Option<Date> {
        (self.parse)(text)
    }

    pub fn speak(&self, date: Date) -> String {
        match &self.spoken {
            Some(spoken) => spoken(date),
            None => format!(
                "{} {} {}",
                date.day(),
                self.month_name(date.month()),
                date.year()
            ),
        }
    }

    pub fn month_title(&self, date: Date) -> String {
        match &self.title {
            Some(title) => title(date),
            None => format!("{} {}", self.month_name(date.month()), date.year()),
        }
    }
}

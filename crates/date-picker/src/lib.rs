//! A calendar and a date field for Vitral.
//!
//! [`calendar`] shows a month to choose a day from; [`date_field`] holds a date typed as
//! text or chosen from a calendar in a popover. Both follow the APG pattern for date grids
//! on the keyboard and with screen readers. Dates are plain calendar days ([`Date`]),
//! without time or time zone, with their own arithmetic.
//!
//! Vitral ships no words: month and day names, button names and the date format come from
//! the application, through [`DateLabels`].
//!
//! ```
//! use vitral_date_picker::{Date, DateLabels, calendar};
//! use vitral_reactive::signal;
//!
//! let labels = DateLabels::new(
//!     ["January", "February", "March", "April", "May", "June", "July", "August",
//!      "September", "October", "November", "December"],
//!     ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
//! )
//! .previous_month("Previous month")
//! .next_month("Next month");
//! let day = signal(Date::new(2024, 2, 9));
//! let picker = calendar(day, labels);
//! ```

mod calendar;
mod date;
mod field;
mod labels;
mod look;
#[cfg(feature = "vitral-look")]
pub mod vitral_look;

pub use calendar::{Calendar, WEEKS, calendar};
pub use date::{Date, ParseDateError, Weekday, days_in_month, is_leap_year};
pub use field::{DateField, date_field};
pub use labels::DateLabels;
pub use look::{
    CalendarParts, DatePickerLook, DayParts, provide_date_picker_look, use_date_picker_look,
};

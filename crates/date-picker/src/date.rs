//! Calendar dates: the proleptic Gregorian calendar, without time or time zone.

use std::{fmt, str::FromStr};

/// A day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    /// Every day, from Monday.
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    /// Its place from Monday, 0, to Sunday, 6.
    pub fn index(self) -> usize {
        self as usize
    }

    /// The day `index` days after Monday, counting around the week.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index % 7]
    }

    /// How many days this day comes after `start`, from 0 to 6.
    pub fn days_since(self, start: Weekday) -> usize {
        (self.index() + 7 - start.index()) % 7
    }
}

/// A calendar date. The year may be any `i32` that keeps the date within range; month and
/// day are checked by [`Date::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

/// Whether `year` has a 29 February.
pub fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// How many days `month` (1 to 12) of `year` has, or 0 for a month that does not exist.
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

impl Date {
    /// The date, or `None` when the month or the day does not exist.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        (day >= 1 && day <= days_in_month(year, month)).then_some(Self { year, month, day })
    }

    pub fn year(self) -> i32 {
        self.year
    }

    /// From 1, January, to 12.
    pub fn month(self) -> u8 {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
    }

    /// Days since 1 January 1970, negative before it.
    pub fn to_days(self) -> i64 {
        // Howard Hinnant's days_from_civil.
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year - era * 400;
        let month = i64::from(self.month);
        let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5
            + i64::from(self.day)
            - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    /// The date `days` after 1 January 1970, or `None` outside the years an `i32` holds.
    pub fn from_days(days: i64) -> Option<Self> {
        let days = days.checked_add(719_468)?;
        let era = days.div_euclid(146_097);
        let day_of_era = days - era * 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted = (5 * day_of_year + 2) / 153;
        let day = (day_of_year - (153 * shifted + 2) / 5 + 1) as u8;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        } as u8;
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Some(Self {
            year: i32::try_from(year).ok()?,
            month,
            day,
        })
    }

    /// Today in Coordinated Universal Time, from the system clock. An application that
    /// knows the user's time zone should work out today itself, since near midnight the two
    /// differ.
    pub fn today_utc() -> Self {
        let seconds = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(elapsed) => elapsed.as_secs() as i64,
            Err(before) => -(before.duration().as_secs() as i64),
        };
        Self::from_days(seconds.div_euclid(86_400)).unwrap_or(Self {
            year: 1970,
            month: 1,
            day: 1,
        })
    }

    pub fn weekday(self) -> Weekday {
        // 1 January 1970 was a Thursday.
        Weekday::from_index((self.to_days() + 3).rem_euclid(7) as usize)
    }

    /// The date `days` later, or earlier when negative; `None` past the range of years.
    pub fn add_days(self, days: i64) -> Option<Self> {
        Self::from_days(self.to_days().checked_add(days)?)
    }

    /// The same day `months` later, or earlier when negative, moved back to the last day of
    /// a shorter month: 31 January plus one month is 28 or 29 February.
    pub fn add_months(self, months: i32) -> Option<Self> {
        let index = i64::from(self.year) * 12 + i64::from(self.month) - 1 + i64::from(months);
        let year = i32::try_from(index.div_euclid(12)).ok()?;
        let month = (index.rem_euclid(12) + 1) as u8;
        let day = self.day.min(days_in_month(year, month));
        Some(Self { year, month, day })
    }

    /// The same day `years` later, or earlier; 29 February becomes 28 February.
    pub fn add_years(self, years: i32) -> Option<Self> {
        self.add_months(years.checked_mul(12)?)
    }

    /// The first day of this date's month.
    pub fn first_of_month(self) -> Self {
        Self { day: 1, ..self }
    }

    /// The last day of this date's month.
    pub fn last_of_month(self) -> Self {
        Self {
            day: days_in_month(self.year, self.month),
            ..self
        }
    }

    /// The first day of this date's week, for weeks that start on `start`.
    pub fn start_of_week(self, start: Weekday) -> Self {
        let back = self.weekday().days_since(start) as i64;
        self.add_days(-back).unwrap_or(self)
    }

    /// Whether this date and `other` are in the same month of the same year.
    pub fn same_month(self, other: Date) -> bool {
        self.year == other.year && self.month == other.month
    }

    /// Days from this date to `other`: positive when `other` is later.
    pub fn days_until(self, other: Date) -> i64 {
        other.to_days() - self.to_days()
    }
}

/// `YYYY-MM-DD`, as in ISO 8601. Years outside 0 to 9999 get a sign and more digits.
impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if (0..=9999).contains(&self.year) {
            write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
        } else {
            write!(f, "{:+05}-{:02}-{:02}", self.year, self.month, self.day)
        }
    }
}

/// A date that is not `YYYY-MM-DD` or does not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseDateError;

impl fmt::Display for ParseDateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a valid YYYY-MM-DD date")
    }
}

impl std::error::Error for ParseDateError {}

/// Reads `YYYY-MM-DD`, with an optional sign before the year.
impl FromStr for Date {
    type Err = ParseDateError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        let (sign, digits) = match text.as_bytes().first() {
            Some(b'-') => (-1, &text[1..]),
            Some(b'+') => (1, &text[1..]),
            _ => (1, text),
        };
        let mut parts = digits.split('-');
        let mut number = |longest: usize| -> Result<i64, ParseDateError> {
            let part = parts.next().ok_or(ParseDateError)?;
            if part.is_empty()
                || part.len() > longest
                || !part.bytes().all(|byte| byte.is_ascii_digit())
            {
                return Err(ParseDateError);
            }
            part.parse().map_err(|_| ParseDateError)
        };
        let year = number(9)? * sign;
        let month = number(2)?;
        let day = number(2)?;
        if parts.next().is_some() {
            return Err(ParseDateError);
        }
        Date::new(
            i32::try_from(year).map_err(|_| ParseDateError)?,
            u8::try_from(month).map_err(|_| ParseDateError)?,
            u8::try_from(day).map_err(|_| ParseDateError)?,
        )
        .ok_or(ParseDateError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).unwrap()
    }

    #[test]
    fn leap_years_follow_the_gregorian_rule() {
        assert!(is_leap_year(2024));
        assert!(is_leap_year(2000));
        assert!(!is_leap_year(1900));
        assert!(!is_leap_year(2023));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2100, 2), 28);
        assert_eq!(days_in_month(2024, 13), 0);
        assert!(Date::new(2023, 2, 29).is_none());
        assert!(Date::new(2024, 4, 31).is_none());
        assert!(Date::new(2024, 0, 1).is_none());
    }

    #[test]
    fn days_round_trip_across_eras() {
        assert_eq!(date(1970, 1, 1).to_days(), 0);
        assert_eq!(date(2000, 3, 1).to_days(), 11_017);
        assert_eq!(date(1969, 12, 31).to_days(), -1);
        for days in (-800_000..800_000).step_by(997) {
            assert_eq!(Date::from_days(days).unwrap().to_days(), days);
        }
        assert_eq!(Date::from_days(i64::MAX), None);
    }

    #[test]
    fn weekdays_are_known() {
        assert_eq!(date(1970, 1, 1).weekday(), Weekday::Thursday);
        assert_eq!(date(2024, 2, 29).weekday(), Weekday::Thursday);
        assert_eq!(date(2026, 12, 6).weekday(), Weekday::Sunday);
        assert_eq!(date(1900, 1, 1).weekday(), Weekday::Monday);
        assert_eq!(
            date(2026, 12, 6).start_of_week(Weekday::Monday),
            date(2026, 11, 30)
        );
        assert_eq!(
            date(2026, 12, 6).start_of_week(Weekday::Sunday),
            date(2026, 12, 6)
        );
    }

    #[test]
    fn months_and_years_keep_the_day_when_they_can() {
        assert_eq!(date(2024, 1, 31).add_months(1), Some(date(2024, 2, 29)));
        assert_eq!(date(2023, 1, 31).add_months(1), Some(date(2023, 2, 28)));
        assert_eq!(date(2024, 3, 15).add_months(-3), Some(date(2023, 12, 15)));
        assert_eq!(date(2024, 2, 29).add_years(1), Some(date(2025, 2, 28)));
        assert_eq!(date(2024, 12, 31).add_days(1), Some(date(2025, 1, 1)));
        assert_eq!(date(2024, 3, 1).add_days(-1), Some(date(2024, 2, 29)));
        assert_eq!(date(2024, 5, 9).last_of_month(), date(2024, 5, 31));
        assert_eq!(date(2024, 1, 1).days_until(date(2025, 1, 1)), 366);
    }

    #[test]
    fn iso_text_round_trips_and_rejects_nonsense() {
        assert_eq!(date(2024, 2, 9).to_string(), "2024-02-09");
        assert_eq!(date(-44, 3, 15).to_string(), "-0044-03-15");
        assert_eq!("2024-02-09".parse(), Ok(date(2024, 2, 9)));
        assert_eq!(" 2024-2-9 ".parse(), Ok(date(2024, 2, 9)));
        assert_eq!("-0044-03-15".parse(), Ok(date(-44, 3, 15)));
        for bad in [
            "",
            "2024",
            "2024-02",
            "2024-02-30",
            "2024-13-01",
            "24-02-09x",
            "2024-02-09-1",
            "a-b-c",
        ] {
            assert_eq!(bad.parse::<Date>(), Err(ParseDateError), "{bad}");
        }
    }
}

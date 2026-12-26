//! Days of the calendar, and how they are written.
use std::fmt;

mod calendar;
mod field;
mod format;
#[cfg(feature = "locale")]
mod locale;

pub use calendar::{Calendar, CalendarView, calendar};
pub use field::{DateField, DateFieldView, date_field, date_field_with};
pub use format::{DateFormat, DateOrder, DatePart, DateWords};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    pub const ALL: [Self; 7] = [
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
        Self::Sunday,
    ];

    /// How many days it comes after another.
    pub const fn days_after(self, other: Self) -> i64 {
        (self as i64 - other as i64).rem_euclid(7)
    }
}

/// A day of the Gregorian calendar, reckoned back to the years before it was in use. The year
/// before 1 is 0, as in ISO 8601.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

impl Date {
    pub const MIN: Self = Self {
        year: -9999,
        month: 1,
        day: 1,
    };
    pub const MAX: Self = Self {
        year: 9999,
        month: 12,
        day: 31,
    };

    /// There is none for a day that the month does not have.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        let is_there = (Self::MIN.year..=Self::MAX.year).contains(&year)
            && (1..=12).contains(&month)
            && (1..=Self::days_in(year, month)).contains(&day);
        is_there.then_some(Self { year, month, day })
    }

    /// The day in this month, or the month's last if it has fewer.
    fn nearest(year: i32, month: u8, day: u8) -> Self {
        let day = day.clamp(1, Self::days_in(year, month));
        Self { year, month, day }
    }

    pub const fn year(self) -> i32 {
        self.year
    }

    pub const fn month(self) -> u8 {
        self.month
    }

    pub const fn day(self) -> u8 {
        self.day
    }

    pub const fn days_in(year: i32, month: u8) -> u8 {
        match month {
            2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// How many days it is after 1 January 1970.
    ///
    /// Years are taken from March on, so that a leap day is the last one of its year, and in
    /// spans of 400, which all have the same length.
    pub fn days_since_1970(self) -> i64 {
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let month = (i64::from(self.month) + 9) % 12;
        let day_of_year = (153 * month + 2) / 5 + i64::from(self.day) - 1;
        let (span, year) = (year.div_euclid(400), year.rem_euclid(400));
        span * 146_097 + year * 365 + year / 4 - year / 100 + day_of_year - 719_468
    }

    pub fn from_days_since_1970(days: i64) -> Self {
        let days = days.clamp(Self::MIN.days_since_1970(), Self::MAX.days_since_1970());
        let days = days + 719_468;
        let (span, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
        let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
        let day_of_year = day - (365 * year + year / 4 - year / 100);
        let month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month + 2) / 5 + 1;
        let year = span * 400 + year + i64::from(month >= 10);
        Self {
            year: year as i32,
            month: ((month + 2) % 12 + 1) as u8,
            day: day as u8,
        }
    }

    pub fn weekday(self) -> Weekday {
        // 1 January 1970 was a Thursday.
        let after_monday = (self.days_since_1970() + 3).rem_euclid(7);
        Weekday::ALL[after_monday as usize]
    }

    /// Goes no further than the first or the last day that there is.
    #[must_use]
    pub fn plus_days(self, days: i64) -> Self {
        Self::from_days_since_1970(self.days_since_1970().saturating_add(days))
    }

    /// The same day of another month, or that month's last if it has fewer.
    #[must_use]
    pub fn plus_months(self, months: i32) -> Self {
        let month = i64::from(self.year) * 12 + i64::from(self.month) - 1 + i64::from(months);
        let year = month.div_euclid(12);
        if year < i64::from(Self::MIN.year) {
            return Self::MIN;
        }
        if year > i64::from(Self::MAX.year) {
            return Self::MAX;
        }
        Self::nearest(year as i32, (month.rem_euclid(12) + 1) as u8, self.day)
    }

    #[must_use]
    pub fn first_of_month(self) -> Self {
        Self { day: 1, ..self }
    }

    #[must_use]
    pub fn last_of_month(self) -> Self {
        let day = Self::days_in(self.year, self.month);
        Self { day, ..self }
    }

    /// Reads a date that is written as in ISO 8601, `2026-12-25`.
    pub fn from_iso(text: &str) -> Option<Self> {
        let (text, sign) = match text.strip_prefix(['-', '\u{2212}']) {
            Some(rest) => (rest, -1),
            None => (text, 1),
        };
        let mut parts = text.splitn(3, '-');
        let mut number = |digits: usize| {
            let part = parts.next()?;
            let fits = part.len() == digits && part.bytes().all(|byte| byte.is_ascii_digit());
            part.parse::<i32>().ok().filter(|_| fits)
        };
        let [year, month, day] = [number(4)?, number(2)?, number(2)?];
        Self::new(sign * year, month as u8, day as u8)
    }
}

/// Writes it as in ISO 8601.
impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.year < 0 { "-" } else { "" };
        let year = self.year.abs();
        write!(f, "{sign}{year:04}-{:02}-{:02}", self.month, self.day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> Date {
        Date::from_iso(text).unwrap_or_else(|| panic!("{text} is a date"))
    }

    #[test]
    fn days_are_counted_and_have_their_weekday() {
        for (text, days, weekday) in [
            ("1970-01-01", 0, Weekday::Thursday),
            ("2000-02-29", 11_016, Weekday::Tuesday),
            ("2026-12-25", 20_812, Weekday::Friday),
            ("1969-12-31", -1, Weekday::Wednesday),
            ("1600-02-29", -135_081, Weekday::Tuesday),
            ("0000-03-01", -719_468, Weekday::Wednesday),
        ] {
            let date = date(text);
            assert_eq!(date.days_since_1970(), days, "{text}");
            assert_eq!(date.weekday(), weekday, "{text}");
            assert_eq!(Date::from_days_since_1970(days), date);
        }
    }

    #[test]
    fn every_day_follows_the_one_before() {
        let mut day = date("1899-12-30");
        for count in day.days_since_1970()..date("2101-01-02").days_since_1970() {
            assert_eq!(Date::from_days_since_1970(count), day);
            let next = day.plus_days(1);
            let expected = Date::new(day.year, day.month, day.day + 1)
                .or_else(|| Date::new(day.year, day.month + 1, 1))
                .or_else(|| Date::new(day.year + 1, 1, 1));
            assert_eq!(Some(next), expected);
            assert_eq!(next.weekday().days_after(day.weekday()), 1);
            day = next;
        }
    }

    #[test]
    fn months_keep_the_day_as_far_as_they_have_it() {
        let day = date("2024-01-31");
        assert_eq!(day.plus_months(1), date("2024-02-29"));
        assert_eq!(day.plus_months(-2), date("2023-11-30"));
        assert_eq!(day.plus_months(-12 * 24 - 1), date("1999-12-31"));
        assert_eq!(day.plus_months(i32::MAX), Date::MAX);
        assert_eq!(Date::MIN.plus_days(-1), Date::MIN);
        assert_eq!(date("2023-02-10").last_of_month(), date("2023-02-28"));
    }

    #[test]
    fn only_days_that_exist_are_dates() {
        for text in [
            "2023-02-29",
            "1900-02-29",
            "2024-13-01",
            "2024-00-10",
            "24-01-01",
            "",
        ] {
            assert_eq!(Date::from_iso(text), None, "{text}");
        }
        assert!(Date::from_iso("2000-02-29").is_some());
        for text in ["2026-12-25", "0033-04-03", "-0043-03-15"] {
            assert_eq!(date(text).to_string(), text);
        }
    }
}

//! How dates are written, and what they are called.
use super::{Date, Weekday};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DatePart {
    Year,
    Month,
    Day,
}

impl DatePart {
    /// How many digits it is written with.
    pub const fn digits(self) -> usize {
        match self {
            Self::Year => 4,
            Self::Month | Self::Day => 2,
        }
    }

    pub const fn of(self, date: Date) -> i32 {
        match self {
            Self::Year => date.year(),
            Self::Month => date.month() as i32,
            Self::Day => date.day() as i32,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateOrder {
    /// As in ISO 8601, which nobody can take for another date.
    #[default]
    YearMonthDay,
    DayMonthYear,
    MonthDayYear,
}

impl DateOrder {
    pub const fn parts(self) -> [DatePart; 3] {
        use DatePart::{Day, Month, Year};
        match self {
            Self::YearMonthDay => [Year, Month, Day],
            Self::DayMonthYear => [Day, Month, Year],
            Self::MonthDayYear => [Month, Day, Year],
        }
    }
}

/// What the parts of a date and the controls for one are called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateWords {
    pub months: [String; 12],
    /// As they stand beside a day, which is another form in many languages.
    pub months_in_dates: [String; 12],
    /// From Monday on.
    pub weekdays: [String; 7],
    /// The same as short as they stand over the days of a calendar.
    pub weekdays_short: [String; 7],
    pub year: String,
    pub month: String,
    pub day: String,
    /// Stand in the parts while they are empty.
    pub empty_year: String,
    pub empty_month: String,
    pub empty_day: String,
    /// A whole date. `{weekday}`, `{day}`, `{month}` and `{year}` stand for its parts.
    pub whole: String,
    /// The month that a calendar shows.
    pub month_of_year: String,
    /// What the button does. The label of the field comes after it.
    pub choose: String,
    pub previous_month: String,
    pub next_month: String,
    pub previous_year: String,
    pub next_year: String,
    /// What is wrong with a date that lacks a part or is on no calendar.
    pub refusal: String,
    /// What is wrong with a day that is too early or too late. `{first}` and `{last}` stand for
    /// the days that are not.
    pub out_of_range: String,
    pub unavailable: String,
}

impl Default for DateWords {
    fn default() -> Self {
        let months = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let weekdays = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ];
        Self {
            months: months.map(Into::into),
            months_in_dates: months.map(Into::into),
            weekdays: weekdays.map(Into::into),
            weekdays_short: weekdays.map(|name| name[..2].into()),
            year: "Year".into(),
            month: "Month".into(),
            day: "Day".into(),
            empty_year: "yyyy".into(),
            empty_month: "mm".into(),
            empty_day: "dd".into(),
            whole: "{weekday} {day} {month} {year}".into(),
            month_of_year: "{month} {year}".into(),
            choose: "Choose".into(),
            previous_month: "Previous month".into(),
            next_month: "Next month".into(),
            previous_year: "Previous year".into(),
            next_year: "Next year".into(),
            refusal: "Enter a whole date".into(),
            out_of_range: "Enter a day from {first} to {last}".into(),
            unavailable: "This day can't be chosen".into(),
        }
    }
}

/// Dates as an app or a person wants them. Without anything else said they are written as in
/// ISO 8601, where a week begins on Monday, with English words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateFormat {
    pub order: DateOrder,
    /// Stands between the parts.
    pub separator: String,
    pub first_day: Weekday,
    pub words: DateWords,
}

impl Default for DateFormat {
    fn default() -> Self {
        Self {
            order: DateOrder::default(),
            separator: "-".into(),
            first_day: Weekday::Monday,
            words: DateWords::default(),
        }
    }
}

impl DateFormat {
    pub fn new(order: DateOrder, separator: impl Into<String>, first_day: Weekday) -> Self {
        Self {
            order,
            separator: separator.into(),
            first_day,
            ..Self::default()
        }
    }

    pub(super) fn write_part(part: DatePart, value: i32) -> String {
        format!("{value:0digits$}", digits = part.digits())
    }

    pub fn write(&self, date: Date) -> String {
        let parts = self.order.parts();
        let parts = parts.map(|part| Self::write_part(part, part.of(date)));
        parts.join(&self.separator)
    }

    /// Reads a date in this order or in that of ISO 8601, with anything between its parts. The
    /// year has four digits, so that nobody has to guess it.
    pub fn read(&self, text: &str) -> Option<Date> {
        let text = text.trim();
        if let Some(date) = Date::from_iso(text) {
            return Some(date);
        }
        let mut numbers = text.split(|sign: char| !sign.is_ascii_digit());
        let numbers = numbers.by_ref().filter(|number| !number.is_empty());
        let numbers: Vec<_> = numbers.collect();
        let numbers: [&str; 3] = numbers.try_into().ok()?;
        let order = match numbers[0].len() {
            4 => DateOrder::YearMonthDay,
            _ => self.order,
        };
        let of = |wanted: DatePart| {
            let at = order.parts().iter().position(|part| *part == wanted)?;
            let fits = match wanted {
                DatePart::Year => numbers[at].len() == 4,
                DatePart::Month | DatePart::Day => numbers[at].len() <= 2,
            };
            numbers[at].parse::<i32>().ok().filter(|_| fits)
        };
        let [year, month, day] = [DatePart::Year, DatePart::Month, DatePart::Day].map(of);
        Date::new(year?, month? as u8, day? as u8)
    }

    /// The whole date in words, as a screen reader says it.
    pub fn say(&self, date: Date) -> String {
        self.fill(&self.words.whole, &self.words.months_in_dates, date)
    }

    pub fn say_month(&self, date: Date) -> String {
        self.fill(&self.words.month_of_year, &self.words.months, date)
    }

    fn fill(&self, pattern: &str, months: &[String; 12], date: Date) -> String {
        let weekday = &self.words.weekdays[date.weekday() as usize];
        pattern
            .replace("{weekday}", weekday)
            .replace("{day}", &date.day().to_string())
            .replace("{month}", &months[usize::from(date.month() - 1)])
            .replace("{year}", &date.year().to_string())
    }

    pub(super) fn name(&self, part: DatePart) -> (&str, &str) {
        let words = &self.words;
        match part {
            DatePart::Year => (&words.year, &words.empty_year),
            DatePart::Month => (&words.month, &words.empty_month),
            DatePart::Day => (&words.day, &words.empty_day),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Option<Date> {
        Date::new(year, month, day)
    }

    #[test]
    fn dates_are_written_and_read_in_the_order_that_was_chosen() {
        let christmas = date(2026, 12, 5);
        for (order, separator, written) in [
            (DateOrder::YearMonthDay, "-", "2026-12-05"),
            (DateOrder::DayMonthYear, ".", "05.12.2026"),
            (DateOrder::MonthDayYear, "/", "12/05/2026"),
        ] {
            let format = DateFormat::new(order, separator, Weekday::Sunday);
            assert_eq!(format.write(christmas.unwrap()), written);
            assert_eq!(format.read(written), christmas, "{written}");
            assert_eq!(format.read(" 2026-12-05 "), christmas);
            assert_eq!(format.read("2026/12/5"), christmas);
        }
        let format = DateFormat::new(DateOrder::DayMonthYear, ".", Weekday::Monday);
        assert_eq!(format.read("5. 12. 2026"), christmas);
        for nothing in [
            "5.12.26",
            "31.2.2026",
            "5.12.",
            "tomorrow",
            "",
            "1.2.3.2026",
        ] {
            assert_eq!(format.read(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn dates_are_said_in_words() {
        let mut format = DateFormat::default();
        let day = date(2026, 12, 25).unwrap();
        assert_eq!(format.say(day), "Friday 25 December 2026");
        assert_eq!(format.say_month(day), "December 2026");
        format.words.whole = "{weekday}, {month} {day}, {year}".into();
        assert_eq!(format.say(day), "Friday, December 25, 2026");
    }
}

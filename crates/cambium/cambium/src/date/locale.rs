//! Dates as people of a language and a place write them, by the tables of Unicode's CLDR.
use std::fmt;
use std::ops::Range;

use icu_calendar::Gregorian;
use icu_calendar::week::WeekInformation;
use icu_datetime::parts::{DAY, MONTH, WEEKDAY, YEAR};
use icu_datetime::{FixedCalendarDateTimeFormatter, fieldsets};
use icu_locale_core::Locale;
use writeable::{Part, PartsWrite, Writeable};

use super::{DateFormat, DateOrder, DatePart, DateWords, Weekday};

type IcuDate = icu_calendar::Date<Gregorian>;

/// A text that knows what its pieces are.
#[derive(Default)]
struct Pieces {
    text: String,
    parts: Vec<(Part, Range<usize>)>,
}

impl fmt::Write for Pieces {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.text.push_str(text);
        Ok(())
    }
}

impl PartsWrite for Pieces {
    type SubPartsWrite = Self;

    fn with_part(
        &mut self,
        part: Part,
        mut write: impl FnMut(&mut Self) -> fmt::Result,
    ) -> fmt::Result {
        let start = self.text.len();
        write(self)?;
        self.parts.push((part, start..self.text.len()));
        Ok(())
    }
}

impl Pieces {
    fn of(written: &impl Writeable) -> Option<Self> {
        let mut pieces = Self::default();
        written.write_to_parts(&mut pieces).ok()?;
        pieces.parts.sort_by_key(|(_, range)| range.start);
        Some(pieces)
    }

    fn get(&self, wanted: Part) -> Option<&str> {
        let found = self.parts.iter().find(|(part, _)| *part == wanted);
        found.map(|(_, range)| &self.text[range.clone()])
    }

    /// The text with names in the place of its parts.
    fn pattern(&self) -> String {
        let mut pattern = String::new();
        let mut at = 0;
        for (part, range) in &self.parts {
            let name = match *part {
                WEEKDAY => "{weekday}",
                DAY => "{day}",
                MONTH => "{month}",
                YEAR => "{year}",
                _ => continue,
            };
            pattern.push_str(&self.text[at..range.start]);
            pattern.push_str(name);
            at = range.end;
        }
        pattern.push_str(&self.text[at..]);
        pattern
    }

    /// The order of the parts, and what stands between the first two.
    fn order(&self) -> Option<(DateOrder, String)> {
        let parts = self.parts.iter().filter_map(|(part, range)| {
            let part = match *part {
                DAY => DatePart::Day,
                MONTH => DatePart::Month,
                YEAR => DatePart::Year,
                _ => return None,
            };
            Some((part, range))
        });
        let parts: Vec<_> = parts.collect();
        let [(first, before), (_, after), _] = parts[..] else {
            return None;
        };
        let order = match first {
            DatePart::Year => DateOrder::YearMonthDay,
            DatePart::Month => DateOrder::MonthDayYear,
            DatePart::Day => DateOrder::DayMonthYear,
        };
        // Marks for the direction of the text belong to the text that they were written for.
        let between = &self.text[before.end..after.start];
        let between = between.replace(['\u{200e}', '\u{200f}'], "");
        Some((order, between))
    }
}

/// Something for each day or month, by its place in the week or the year.
fn each<const N: usize>(name: impl Fn(u8) -> Option<String>) -> Option<[String; N]> {
    let names: Option<Vec<_>> = (0..N as u8).map(name).collect();
    names?.try_into().ok()
}

impl DateFormat {
    /// The way of a language and a place, by its tag as in BCP 47, such as `de-CH`. What the
    /// controls say stays English, since the tables have no words for it. None if it is no tag.
    pub fn of_locale(tag: &str) -> Option<Self> {
        let locale: Locale = tag.parse().ok()?;
        macro_rules! formatter {
            ($fields:expr) => {
                FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new((&locale).into(), $fields)
                    .ok()?
            };
        }
        let numbers = formatter!(fieldsets::YMD::short());
        let whole = formatter!(fieldsets::YMDE::long());
        let month = formatter!(fieldsets::YM::long());
        let weekday = formatter!(fieldsets::E::long());
        let weekday_short = formatter!(fieldsets::E::short());

        let day_of = |month, day| IcuDate::try_new_gregorian(2026, month, day).ok();
        // The 21st of December in 2026 is a Monday.
        let in_week = |days| day_of(12, 21 + days);
        let christmas = day_of(12, 25)?;
        let (order, separator) = Pieces::of(&numbers.format(&christmas))?.order()?;
        let week = WeekInformation::try_new((&locale).into()).ok()?;
        let written = |pieces: Pieces, part| pieces.get(part).map(str::to_owned);
        let words = DateWords {
            months: each(|at| written(Pieces::of(&month.format(&day_of(at + 1, 1)?))?, MONTH))?,
            months_in_dates: each(|at| {
                written(Pieces::of(&whole.format(&day_of(at + 1, 1)?))?, MONTH)
            })?,
            weekdays: each(|at| written(Pieces::of(&weekday.format(&in_week(at)?))?, WEEKDAY))?,
            weekdays_short: each(|at| {
                written(Pieces::of(&weekday_short.format(&in_week(at)?))?, WEEKDAY)
            })?,
            whole: Pieces::of(&whole.format(&christmas))?.pattern(),
            month_of_year: Pieces::of(&month.format(&christmas))?.pattern(),
            ..DateWords::default()
        };
        Some(Self {
            order,
            separator,
            first_day: Weekday::ALL[week.first_weekday as usize - 1],
            words,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Date;

    #[test]
    fn a_place_has_its_own_way_with_dates() {
        let day = Date::new(2026, 12, 5).unwrap();
        for (tag, first_day, written, said, month) in [
            (
                "en-US",
                Weekday::Sunday,
                "12/05/2026",
                "Saturday, December 5, 2026",
                "December 2026",
            ),
            (
                "en-GB",
                Weekday::Monday,
                "05/12/2026",
                "Saturday, 5 December 2026",
                "December 2026",
            ),
            (
                "de-CH",
                Weekday::Monday,
                "05.12.2026",
                "Samstag, 5. Dezember 2026",
                "Dezember 2026",
            ),
            (
                "sv-SE",
                Weekday::Monday,
                "2026-12-05",
                "lördag 5 december 2026",
                "december 2026",
            ),
            (
                "ru-RU",
                Weekday::Monday,
                "05.12.2026",
                "суббота, 5 декабря 2026\u{202f}г.",
                "декабрь 2026\u{202f}г.",
            ),
        ] {
            let format = DateFormat::of_locale(tag).unwrap_or_else(|| panic!("{tag} is known"));
            assert_eq!(format.first_day, first_day, "{tag}");
            assert_eq!(format.write(day), written, "{tag}");
            assert_eq!(format.read(written), Some(day), "{tag}");
            assert_eq!(format.say(day), said, "{tag}");
            assert_eq!(format.say_month(day), month, "{tag}");
        }
    }

    #[test]
    fn a_person_can_choose_another_first_day() {
        let format = DateFormat::of_locale("en-US-u-fw-mon").unwrap();
        assert_eq!(format.first_day, Weekday::Monday);
        assert_eq!(format.words.weekdays_short[6], "Sun");
        assert_eq!(DateFormat::of_locale("not a tag"), None);
    }

    #[test]
    fn every_date_can_be_read_again_in_any_of_them() {
        let day = Date::new(2026, 2, 13).unwrap();
        for tag in [
            "ar-EG", "fa-IR", "hu-HU", "ja-JP", "ko-KR", "sk-SK", "th-TH", "zh-CN",
        ] {
            let format = DateFormat::of_locale(tag).unwrap_or_else(|| panic!("{tag} is known"));
            assert_eq!(
                format.read(&format.write(day)),
                Some(day),
                "{tag}: {format:?}"
            );
        }
    }
}

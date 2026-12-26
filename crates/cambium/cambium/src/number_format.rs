//! How a number is written and read.
use crate::value_range::number;

/// How a field writes its number, and what it takes for one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberFormat {
    /// So many digits come after the point, or as many as the number has.
    pub decimals: Option<usize>,
    pub point: char,
    /// Stands between groups of three digits.
    pub group: Option<char>,
    /// What the number counts, such as "px". It stands beside the field, and a person can type it
    /// or leave it out.
    pub unit: String,
}

impl Default for NumberFormat {
    fn default() -> Self {
        Self {
            decimals: None,
            point: '.',
            group: None,
            unit: String::new(),
        }
    }
}

impl NumberFormat {
    pub fn write(&self, value: f64) -> String {
        let written = match self.decimals {
            Some(decimals) => format!("{value:.decimals$}"),
            None => number(value),
        };
        let (sign, digits) = match written.strip_prefix('-') {
            Some(digits) if digits.contains(|digit| ('1'..='9').contains(&digit)) => ("-", digits),
            Some(zero) => ("", zero),
            None => ("", written.as_str()),
        };
        let (whole, rest) = digits.split_once('.').unwrap_or((digits, ""));
        let mut out = String::from(sign);
        for (at, digit) in whole.chars().enumerate() {
            let ends_a_group = at > 0 && (whole.len() - at).is_multiple_of(3);
            out.extend(self.group.filter(|_| ends_a_group));
            out.push(digit);
        }
        if !rest.is_empty() {
            out.push(self.point);
            out.push_str(rest);
        }
        out
    }

    /// Takes a number with or without its unit and its groups. Where the point is another sign, a
    /// full stop does too, unless that parts the groups.
    pub fn read(&self, text: &str) -> Option<f64> {
        let text = text.trim();
        let digits = text
            .strip_suffix(self.unit.trim())
            .unwrap_or(text)
            .trim_end();
        let mut plain = String::with_capacity(digits.len());
        for (at, sign) in digits.char_indices() {
            if self.group == Some(sign) || sign.is_whitespace() {
                let after = &digits[at + sign.len_utf8()..];
                let digit = |digit: &char| digit.is_ascii_digit();
                if !plain.ends_with(|last: char| last.is_ascii_digit())
                    || after.chars().take_while(digit).count() != 3
                {
                    return None;
                }
            } else if sign == self.point {
                plain.push('.');
            } else {
                plain.push(if sign == '\u{2212}' { '-' } else { sign });
            }
        }
        // Names such as "inf" are no numbers here.
        let is_digits = plain.contains(|digit: char| digit.is_ascii_digit());
        plain
            .parse()
            .ok()
            .filter(|value: &f64| is_digits && value.is_finite())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_written_as_the_format_has_it_and_read_back() {
        let plain = NumberFormat::default();
        let german = NumberFormat {
            decimals: Some(2),
            point: ',',
            group: Some('.'),
            unit: "\u{20ac}".into(),
        };
        let swiss = NumberFormat {
            group: Some('\u{2019}'),
            ..NumberFormat::default()
        };
        for (format, value, written) in [
            (&plain, 0.1 + 0.2, "0.30000000000000004"),
            (&plain, -0.0, "0"),
            (&plain, -12.5, "-12.5"),
            (&german, 1234567.891, "1.234.567,89"),
            (&german, -1234.0, "-1.234,00"),
            (&german, 999.0, "999,00"),
            (&german, -0.001, "0,00"),
            (&swiss, 100000.5, "100\u{2019}000.5"),
        ] {
            assert_eq!(format.write(value), written);
            let kept = format
                .decimals
                .map_or(0.0, |digits| 0.5 / 10f64.powi(digits as i32));
            let read = format.read(written).expect("its own writing");
            assert!((read - value).abs() <= kept, "{written} read as {read}");
        }
    }

    #[test]
    fn what_a_person_types_is_read_or_refused() {
        let german = NumberFormat {
            point: ',',
            group: Some('.'),
            unit: "px".into(),
            ..NumberFormat::default()
        };
        let plain = NumberFormat::default();
        for (format, typed, read) in [
            (&plain, " 12 ", Some(12.0)),
            (&plain, "+3", Some(3.0)),
            (&plain, ".5", Some(0.5)),
            (&plain, "5.", Some(5.0)),
            (&plain, "\u{2212}2", Some(-2.0)),
            (&plain, "1e3", Some(1000.0)),
            (&plain, "12 000", Some(12000.0)),
            (&plain, "12 00", None),
            (&plain, "1 2", None),
            (&plain, "12 px", None),
            (&plain, "1.2.3", None),
            (&plain, "1,5", None),
            (&plain, "", None),
            (&plain, "-", None),
            (&plain, "inf", None),
            (&plain, "nan", None),
            (&plain, "1e999", None),
            (&german, "12,5 px", Some(12.5)),
            (&german, "12,5px", Some(12.5)),
            (&german, "1.234,5", Some(1234.5)),
            (&german, "1.5", None),
        ] {
            assert_eq!(format.read(typed), read, "{typed:?}");
        }
        let no_groups = NumberFormat {
            point: ',',
            ..NumberFormat::default()
        };
        assert_eq!(no_groups.read("1.5"), Some(1.5));
    }
}

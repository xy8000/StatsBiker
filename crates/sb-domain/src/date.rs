//! A calendar date without a time or a timezone (WKT-20, §8.10, BE-24).
//!
//! Planned entries carry a local calendar date (`YYYY-MM-DD`); the value is a
//! pure date with no clock read — "today" is supplied by the caller (the shell
//! reads the wall clock at the edge). Ordering is chronological, and parsing
//! refuses a date the calendar does not have (`2026-02-30`), so a corrupt
//! stored row is caught at the adapter instead of sorting wrongly.

use std::fmt;

use crate::error::DomainError;

/// One calendar date, `YYYY-MM-DD` (WKT-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDate {
    year: u16,
    month: u8,
    day: u8,
}

impl CalendarDate {
    /// Build a date from its parts; a day outside the month (leap years
    /// included) is refused.
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, DomainError> {
        if !(1..=9999).contains(&year)
            || !(1..=12).contains(&month)
            || day == 0
            || day > days_in_month(year, month)
        {
            return Err(DomainError::InvalidCalendarDate(format!(
                "{year:04}-{month:02}-{day:02}"
            )));
        }
        Ok(Self { year, month, day })
    }

    /// Parse a strict `YYYY-MM-DD` date.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        let bytes = text.as_bytes();
        let shaped = bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes[..4].iter().all(u8::is_ascii_digit)
            && bytes[5..7].iter().all(u8::is_ascii_digit)
            && bytes[8..].iter().all(u8::is_ascii_digit);
        if !shaped {
            return Err(DomainError::InvalidCalendarDate(text.to_owned()));
        }
        let year: u16 = text[..4]
            .parse()
            .map_err(|_| DomainError::InvalidCalendarDate(text.to_owned()))?;
        let month: u8 = text[5..7]
            .parse()
            .map_err(|_| DomainError::InvalidCalendarDate(text.to_owned()))?;
        let day: u8 = text[8..]
            .parse()
            .map_err(|_| DomainError::InvalidCalendarDate(text.to_owned()))?;
        Self::new(year, month, day).map_err(|_| DomainError::InvalidCalendarDate(text.to_owned()))
    }

    pub fn year(self) -> u16 {
        self.year
    }

    pub fn month(self) -> u8 {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
    }
}

impl fmt::Display for CalendarDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: u16) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_round_trips_through_its_wire_form() {
        let date = CalendarDate::parse("2026-12-16").unwrap();
        assert_eq!(date.to_string(), "2026-12-16");
        assert_eq!((date.year(), date.month(), date.day()), (2026, 12, 16));
    }

    #[test]
    fn dates_order_chronologically() {
        let earlier = CalendarDate::parse("2026-12-16").unwrap();
        let later = CalendarDate::parse("2027-01-02").unwrap();
        assert!(earlier < later);
    }

    #[test]
    fn a_date_the_calendar_does_not_have_is_refused() {
        for bad in [
            "2026-02-30",
            "2026-13-01",
            "2026-00-10",
            "2025-02-29",
            "2026-1-01",
            "16-12-2026",
            "",
        ] {
            assert!(
                CalendarDate::parse(bad).is_err(),
                "{bad} must be refused, not guessed at"
            );
        }
        assert!(
            CalendarDate::parse("2024-02-29").is_ok(),
            "a leap-year day is a real date"
        );
    }
}

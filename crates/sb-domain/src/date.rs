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
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

/// One UTC day in milliseconds.
const MS_PER_DAY: u64 = 86_400_000;

/// The instant `months` calendar months before `now_ms`, in UTC epoch
/// milliseconds (DATA-09, BE-42).
///
/// The retention policy of DATA-09 speaks of rides "older than 12 months" (or
/// six); this is the one pure calendar rule that turns that into an
/// epoch-millisecond bound the store compares against, with no clock read and
/// no timezone:
///
/// * the day of the month stays the same where the target month has it
///   (`2026-12-19` − 12 months = `2025-12-19`);
/// * where the target month is shorter the day clamps to its last day
///   (`2026-08-31` − 6 months = `2026-02-28`; in a leap year `2028-02-29`);
/// * the UTC time of day is kept;
/// * a result before the epoch saturates at `0` (nothing is older than
///   1970-01-01 in epoch milliseconds).
///
/// Pure: no I/O, no clock. The `sb-app` retention use case calls it with
/// `ClockPort::epoch_millis`; the store only compares stored instants against
/// the bound it is handed.
pub fn months_before_epoch_ms(now_ms: u64, months: u32) -> u64 {
    let days = (now_ms / MS_PER_DAY) as i64;
    let time_of_day = now_ms % MS_PER_DAY;
    let (year, month, day) = civil_from_days(days);
    let total_months = year * 12 + (month - 1) - i64::from(months);
    if total_months < 0 {
        return 0;
    }
    let target_year = total_months / 12;
    let target_month = total_months % 12 + 1;
    let target_day = day.min(days_in_month_wide(target_year, target_month));
    let shifted = days_from_civil(target_year, target_month, target_day);
    if shifted < 0 {
        return 0;
    }
    (shifted as u64)
        .saturating_mul(MS_PER_DAY)
        .saturating_add(time_of_day)
}

/// The day count since 1970-01-01 of a proleptic Gregorian date (Howard
/// Hinnant's `days_from_civil`; months are 1..=12).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The proleptic Gregorian `(year, month, day)` of a day count since
/// 1970-01-01 (Howard Hinnant's `civil_from_days`). Shared with the sync
/// vocabulary's UTC stamp of a conflict field (`sync::format_utc_stamp`,
/// BE-65) so the calendar arithmetic has one definition.
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

fn days_in_month_wide(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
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

    /// 2026-12-19T12:00:00Z and its earlier same-day counterparts.
    const DEC_2026_NOON_MS: u64 = 1_797_681_600_000;
    const DEC_2025_NOON_MS: u64 = 1_766_145_600_000;
    const JUN_2026_NOON_MS: u64 = 1_781_870_400_000;
    const APR_2026_NOON_MS: u64 = 1_776_600_000_000;

    #[test]
    fn months_before_keeps_the_day_and_the_utc_time_of_day() {
        assert_eq!(
            months_before_epoch_ms(DEC_2026_NOON_MS, 12),
            DEC_2025_NOON_MS,
            "2026-12-19T12:00:00Z minus 12 months is 2025-12-19T12:00:00Z"
        );
        assert_eq!(
            months_before_epoch_ms(DEC_2026_NOON_MS, 6),
            JUN_2026_NOON_MS
        );
        assert_eq!(
            months_before_epoch_ms(DEC_2026_NOON_MS, 8),
            APR_2026_NOON_MS,
            "the time of day survives the month shift"
        );
        assert_eq!(
            months_before_epoch_ms(DEC_2026_NOON_MS, 0),
            DEC_2026_NOON_MS
        );
    }

    #[test]
    fn months_before_clamps_to_the_last_day_of_a_shorter_month() {
        // 2026-08-31T00:00:00Z minus 6 months: February 2026 has 28 days.
        assert_eq!(
            months_before_epoch_ms(1_788_134_400_000, 6),
            1_772_236_800_000
        );
        // 2028-08-31T00:00:00Z minus 6 months: leap year, 29 February.
        assert_eq!(
            months_before_epoch_ms(1_851_292_800_000, 6),
            1_835_395_200_000
        );
        // 2026-03-31T00:00:00Z minus 1 month.
        assert_eq!(
            months_before_epoch_ms(1_774_915_200_000, 1),
            1_772_236_800_000
        );
    }

    #[test]
    fn months_before_crosses_the_year_boundary_and_saturates_at_the_epoch() {
        // 2026-01-15T00:00:00Z minus 12 months is 2025-01-15T00:00:00Z.
        assert_eq!(
            months_before_epoch_ms(1_768_435_200_000, 12),
            1_736_899_200_000
        );
        assert_eq!(months_before_epoch_ms(0, 12), 0);
        assert_eq!(
            months_before_epoch_ms(1_209_600_000, 1),
            0,
            "1970-01-15 minus one month lies before the epoch and saturates at 0"
        );
        assert_eq!(months_before_epoch_ms(1_209_600_000, 0), 1_209_600_000);
    }

    #[test]
    fn the_civil_day_conversions_are_inverse() {
        for days in [-1, 0, 1, 19_000, 20_000, 21_000, 100_000] {
            let (year, month, day) = civil_from_days(days);
            assert_eq!(
                days_from_civil(year, month, day),
                days,
                "{year}-{month}-{day}"
            );
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(days_from_civil(2026, 12, 19), 20_806);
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

    #[test]
    fn every_month_has_its_calendar_length() {
        // The 30-day months: April, June, September, November.
        for month in [4u8, 6, 9, 11] {
            assert!(
                CalendarDate::new(2026, month, 30).is_ok(),
                "2026-{month:02}-30 is a real date"
            );
            assert_eq!(
                CalendarDate::new(2026, month, 31).unwrap_err(),
                DomainError::InvalidCalendarDate(format!("2026-{month:02}-31")),
                "month {month} ends on the 30th"
            );
        }
        // The 31-day months accept the 31st and refuse the 32nd.
        for month in [1u8, 3, 5, 7, 8, 10, 12] {
            assert!(
                CalendarDate::new(2026, month, 31).is_ok(),
                "2026-{month:02}-31 is a real date"
            );
            assert!(CalendarDate::new(2026, month, 32).is_err());
        }
        // February: 28 days, 29 in a leap year, and the century rule.
        assert!(CalendarDate::new(2026, 2, 28).is_ok());
        assert!(CalendarDate::new(2026, 2, 29).is_err());
        assert!(
            CalendarDate::new(2028, 2, 29).is_ok(),
            "2028 is a leap year"
        );
        assert!(
            CalendarDate::new(2100, 2, 29).is_err(),
            "2100 is divisible by 100 but not 400"
        );
        assert!(
            CalendarDate::new(2000, 2, 29).is_ok(),
            "2000 is divisible by 400"
        );
        // Out-of-band parts have no date either.
        assert!(CalendarDate::new(2026, 0, 10).is_err());
        assert!(CalendarDate::new(2026, 13, 10).is_err());
        assert!(CalendarDate::new(2026, 1, 0).is_err());
        assert!(CalendarDate::new(0, 1, 1).is_err());
        assert!(CalendarDate::new(10_000, 1, 1).is_err());
    }

    #[test]
    fn the_two_month_length_tables_agree_for_every_month() {
        for year in [1970, 2000, 2025, 2026, 2028, 2100] {
            for month in 1..=12u8 {
                assert_eq!(
                    days_in_month(year, month),
                    days_in_month_wide(i64::from(year), i64::from(month)) as u8,
                    "{year}-{month:02}"
                );
            }
        }
        // A month outside 1..=12 has no days in either table.
        assert_eq!(days_in_month(2026, 0), 0);
        assert_eq!(days_in_month(2026, 13), 0);
        assert_eq!(days_in_month_wide(2026, 0), 0);
        assert_eq!(days_in_month_wide(2026, 13), 0);
    }

    #[test]
    fn a_strict_shape_with_unparsable_or_impossible_parts_is_refused() {
        // The shape is checked before any part is read: wrong length, wrong
        // separators and non-digits all fail without being guessed at.
        for bad in [
            "2026-12-19T00:00:00",
            "20261219",
            "2026_12_19",
            "2026-12-1x",
            "abcd-12-19",
            " 2026-12-19",
            "+026-12-19",
            "2026-1a-19",
        ] {
            assert_eq!(
                CalendarDate::parse(bad).unwrap_err(),
                DomainError::InvalidCalendarDate(bad.to_owned()),
                "{bad:?} must be refused with its own text"
            );
        }
        // Year 0000 and month 00 / 13 / day 00 parse as digits but are no date.
        for bad in ["0000-01-01", "2026-00-10", "2026-13-01", "2026-12-00"] {
            assert_eq!(
                CalendarDate::parse(bad).unwrap_err(),
                DomainError::InvalidCalendarDate(bad.to_owned()),
                "{bad:?} must be refused with its own text"
            );
        }
        // 31-day and 30-day ends through the strict wire form.
        assert_eq!(
            CalendarDate::parse("2026-04-31").unwrap_err(),
            DomainError::InvalidCalendarDate("2026-04-31".into())
        );
        assert!(CalendarDate::parse("2026-04-30").is_ok());
        assert!(CalendarDate::parse("2026-12-31").is_ok());
        assert_eq!(
            CalendarDate::parse("2026-12-31").unwrap().to_string(),
            "2026-12-31"
        );
    }

    #[test]
    fn months_before_saturates_before_the_epoch_and_before_year_zero() {
        // A shift longer than the calendar back to year 0 saturates at 0.
        assert_eq!(months_before_epoch_ms(0, 12), 0);
        assert_eq!(months_before_epoch_ms(1_209_600_000, 12), 0);
        assert_eq!(
            months_before_epoch_ms(DEC_2026_NOON_MS, 100_000),
            0,
            "a shift past year zero has no instant to point at"
        );
        assert_eq!(
            months_before_epoch_ms(0, u32::MAX),
            0,
            "an absurd shift still answers 0 rather than wrapping"
        );
        // A shift in the thousands of months still lands well before the
        // epoch and answers 0.
        let year_2050 = days_from_civil(2050, 1, 15) as u64 * MS_PER_DAY + 45_000_000;
        assert_eq!(months_before_epoch_ms(year_2050, 100 * 12), 0);
    }
}

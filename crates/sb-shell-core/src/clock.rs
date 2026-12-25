//! The runtime's clock. This is I/O — the one thing the domain and the use
//! cases must never do — so it lives at the edge, implemented over `std::time`
//! and injected as `dyn ClockPort`.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use chrono::{Datelike, Local, Timelike};
use sb_domain::{CalendarDate, ExportStamp};
use sb_ports::ClockPort;

pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl ClockPort for SystemClock {
    fn epoch_millis(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    /// `Instant` on every platform, so an NTP correction or a timezone change
    /// cannot make ride time jump (and cannot reorder samples).
    fn monotonic_millis(&self) -> u64 {
        self.origin.elapsed().as_millis() as u64
    }
}

/// The **local calendar date** of a wall-clock instant (WKT-20, §8.10, BE-24):
/// planned entries carry a local date and "today" is the day the athlete is
/// in, so the timezone is read here at the edge and never inside the domain or
/// the use cases. `epoch_ms` is the clock port's wall-clock face, which keeps
/// tests deterministic (`ManualClock` at noon picks the day it was given).
/// `None` only for an instant outside the representable calendar range.
pub fn local_date(epoch_ms: u64) -> Option<CalendarDate> {
    let millis = i64::try_from(epoch_ms).ok()?;
    let local = chrono::DateTime::from_timestamp_millis(millis)?.with_timezone(&Local);
    let date = local.date_naive();
    CalendarDate::new(
        u16::try_from(date.year()).ok()?,
        u8::try_from(date.month()).ok()?,
        u8::try_from(date.day()).ok()?,
    )
    .ok()
}

/// The **local start stamp** of a ride for the suggested export file name
/// (Q32 = c, BE-38): the local calendar date and wall-clock minute of the
/// ride's stored `started_at_epoch_ms`. Like [`local_date`], the timezone is
/// read here at the edge; the domain and the export use case receive the
/// stamp and compute the file name from it. `None` only for an instant
/// outside the representable calendar range.
pub fn local_stamp(epoch_ms: u64) -> Option<ExportStamp> {
    let millis = i64::try_from(epoch_ms).ok()?;
    let local = chrono::DateTime::from_timestamp_millis(millis)?.with_timezone(&Local);
    let date = local.date_naive();
    let date = CalendarDate::new(
        u16::try_from(date.year()).ok()?,
        u8::try_from(date.month()).ok()?,
        u8::try_from(date.day()).ok()?,
    )
    .ok()?;
    ExportStamp::new(date, local.hour() as u8, local.minute() as u8).ok()
}

/// The **local backup stamp** for the suggested backup file name (BE-73,
/// DATA-10): the local calendar date and wall-clock time including the second
/// of the wall-clock instant. Like [`local_stamp`], only the shell edge reads
/// the timezone; the use case receives the stamp and computes the name
/// `statsbiker-backup-YYYYMMDD-HHMMSS.json`. `None` only for an instant
/// outside the representable calendar range.
pub fn local_backup_stamp(epoch_ms: u64) -> Option<ExportStamp> {
    let millis = i64::try_from(epoch_ms).ok()?;
    let local = chrono::DateTime::from_timestamp_millis(millis)?.with_timezone(&Local);
    let date = local.date_naive();
    let date = CalendarDate::new(
        u16::try_from(date.year()).ok()?,
        u8::try_from(date.month()).ok()?,
        u8::try_from(date.day()).ok()?,
    )
    .ok()?;
    ExportStamp::with_second(
        date,
        local.hour() as u8,
        local.minute() as u8,
        local.second() as u8,
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_clock_instant_maps_to_its_local_calendar_date() {
        let millis = 1_797_444_000_000_i64;
        let expected = chrono::DateTime::from_timestamp_millis(millis)
            .unwrap()
            .with_timezone(&Local)
            .date_naive();
        let date = local_date(millis as u64).expect("the test instant is in range");
        assert_eq!(
            date.to_string(),
            expected.format("%Y-%m-%d").to_string(),
            "the calendar date is the local date of the wall-clock instant"
        );
    }

    #[test]
    fn an_out_of_range_instant_has_no_calendar_date() {
        assert_eq!(local_date(u64::MAX), None);
    }

    #[test]
    fn a_wall_clock_instant_maps_to_its_local_date_and_minute_stamp() {
        let millis = 1_797_444_000_000_i64;
        let expected = chrono::DateTime::from_timestamp_millis(millis)
            .unwrap()
            .with_timezone(&Local)
            .format("%Y-%m-%d_%H%M")
            .to_string();
        let stamp = local_stamp(millis as u64).expect("the test instant is in range");
        assert_eq!(
            stamp.to_string(),
            expected,
            "the export stamp is the local date and wall-clock minute"
        );
        assert_eq!(local_stamp(u64::MAX), None);
        // An instant chrono can represent but the domain calendar cannot (a
        // year past 9999) has no export stamp either.
        assert_eq!(local_stamp(700_000_000_000_000), None);
    }

    #[test]
    fn a_wall_clock_instant_maps_to_its_local_date_time_and_second_stamp() {
        let millis = 1_797_444_123_000_i64;
        let expected = chrono::DateTime::from_timestamp_millis(millis)
            .unwrap()
            .with_timezone(&Local)
            .format("%Y%m%d-%H%M%S")
            .to_string();
        let stamp = local_backup_stamp(millis as u64).expect("the test instant is in range");
        let date = stamp.date.to_string().replace('-', "");
        let actual = format!(
            "{date}-{:02}{:02}{:02}",
            stamp.hour, stamp.minute, stamp.second
        );
        assert_eq!(actual, expected);
        assert_eq!(local_backup_stamp(u64::MAX), None);
        assert_eq!(local_backup_stamp(700_000_000_000_000), None);
    }
}

//! The runtime's clock. This is I/O — the one thing the domain and the use
//! cases must never do — so it lives at the edge, implemented over `std::time`
//! and injected as `dyn ClockPort`.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use chrono::{Datelike, Local};
use sb_domain::CalendarDate;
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
}

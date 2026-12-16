//! The runtime's clock. This is I/O — the one thing the domain and the use
//! cases must never do — so it lives at the edge, implemented over `std::time`
//! and injected as `dyn ClockPort`.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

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

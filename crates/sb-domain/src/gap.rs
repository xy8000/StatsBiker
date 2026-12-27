//! Sample gaps: declared on the ride clock, stored with cause, never
//! interpolated (DEV-06, NFR-06, DATA-01, DATA-14).
//!
//! **The definition (NFR-06).** A gap is declared when no sample arrives within
//! twice the expected period. The v0.1 streams deliver at 1 Hz, so the expected
//! period is [`EXPECTED_SAMPLE_PERIOD_MS`] (1 000 ms) and the threshold is
//! [`GAP_AFTER_MS`] (2 000 ms). A source that has delivered a sample at `t`
//! and delivers nothing until after `t + 2 000 ms` is in a gap from `t` on —
//! the same 2 s boundary at which LIVE-06 marks the source stale, so the stale
//! flag and the gap cannot disagree.
//!
//! **The record.** A [`RideGap`] carries its source (`device` + `metric`), the
//! ride-relative `start` (the last sample received before the silence) and
//! `end` (the first sample received after it), the [`GapCause`], and the
//! expected period it was declared against. From those, [`RideGap::missed_samples`]
//! names **exactly** the expected samples that did not arrive — the ticks
//! `start + period`, `start + 2·period`, … strictly before `end`. Nothing is
//! invented: the ride log keeps the samples the device sent, in their own
//! sequence, with a hole where the data is missing and this mark explaining
//! it. There is no interpolation anywhere (DEV-06, DATA-14).
//!
//! **The cause.** `no_sample` — nothing arrived within twice the expected
//! period while the link was up (a delayed or dropped frame, a quiet sensor);
//! `link_lost` — the device's link was lost and is reconnecting (DEV-07);
//! `os_suspended` — the app, the screen or the OS suspended the BLE stack
//! (PLT-22), which is stated explicitly instead of showing stale values as
//! live; `app_restart` — the app was not running (a crash, a kill, a power
//! cut) and came back at the restart (DATA-01, BE-27), the gap
//! [`restart_gaps`] records for an unfinished ride. A suspension outranks a
//! link loss: when the OS took the stack down, that is the honest cause.
//!
//! **Sources gap independently.** Every `SourceId` has its own last sample and
//! its own open gap: a silent heart-rate strap gaps while the trainer's power
//! keeps flowing, and the trainer's record is untouched.
//!
//! [`GapTracker`] is pure: it is driven by the sample timestamps and the ride
//! clock reading the use case passes in, and it owns no clock of its own.

use crate::device::{DeviceId, SourceId};
use crate::ride::{Millis, Sample};

/// The period a v0.1 sample source is expected to deliver at: the 1 Hz stream
/// of DATA-14 and NFR-01.
pub const EXPECTED_SAMPLE_PERIOD_MS: i64 = 1_000;

/// Twice the expected period: the NFR-06 threshold at which a source that has
/// delivered nothing is in a gap (the same 2 000 ms as LIVE-06's stale rule).
pub const GAP_AFTER_MS: i64 = 2 * EXPECTED_SAMPLE_PERIOD_MS;

/// Why a source is silent for longer than twice its expected period (DEV-06,
/// NFR-06). The wire words are stored in the ride record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GapCause {
    /// No sample arrived within twice the expected period while the link was
    /// up: a delayed or dropped frame, a quiet sensor.
    NoSample,
    /// The device's link was lost (a dropped connection, the reconnect ladder
    /// of DEV-07 running).
    LinkLost,
    /// The OS suspended the app or the BLE stack (a locked screen, a
    /// backgrounded app, a system-suspended radio — PLT-22).
    OsSuspended,
    /// The app was not running: it crashed, was killed or the machine lost
    /// power, and came back at the restart (DATA-01, BE-27). The silence runs
    /// from the last committed sample of a source to the ride-relative time
    /// the app came back.
    AppRestart,
}

impl GapCause {
    /// The stored word of the cause.
    pub const fn word(self) -> &'static str {
        match self {
            GapCause::NoSample => "no_sample",
            GapCause::LinkLost => "link_lost",
            GapCause::OsSuspended => "os_suspended",
            GapCause::AppRestart => "app_restart",
        }
    }

    /// The cause a stored word names; `None` for anything else (a loud read
    /// error in the store, never a default).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "no_sample" => Some(GapCause::NoSample),
            "link_lost" => Some(GapCause::LinkLost),
            "os_suspended" => Some(GapCause::OsSuspended),
            "app_restart" => Some(GapCause::AppRestart),
            _ => None,
        }
    }
}

/// One stored gap mark of a ride: a source that delivered no sample within
/// twice its expected period, from `start` to `end`, and why (DEV-06, NFR-06,
/// DATA-14).
///
/// `start` is the ride time of the last sample received before the silence and
/// `end` the ride time of the first sample received after it (or the ride end
/// for a gap still open when the ride finished). The gap is a **mark beside
/// the samples**, not a sample: no synthetic value is inserted, and the
/// sequence numbers of the real samples around it stay contiguous.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideGap {
    pub source: SourceId,
    pub start: Millis,
    pub end: Millis,
    pub cause: GapCause,
    /// The expected period the gap was declared against (v0.1 streams: 1 000
    /// ms). Stored so the missed samples are re-derived from the record, not
    /// from a constant this build happens to hold.
    pub expected_period_ms: i64,
}

impl RideGap {
    pub fn new(
        source: SourceId,
        start: Millis,
        end: Millis,
        cause: GapCause,
        expected_period_ms: i64,
    ) -> Self {
        Self {
            source,
            start,
            end,
            cause,
            expected_period_ms,
        }
    }

    /// The length of the hole between the last sample before it and the first
    /// sample after it.
    pub fn duration_ms(&self) -> i64 {
        self.end.as_millis().saturating_sub(self.start.as_millis())
    }

    /// How many expected samples did not arrive: the ticks strictly between
    /// `start` and `end` at the gap's expected period.
    pub fn missed_count(&self) -> u32 {
        let span = self.end.as_millis() - self.start.as_millis();
        if span <= 0 || self.expected_period_ms <= 0 {
            return 0;
        }
        // k·period < span for k >= 1, i.e. k <= (span - 1) / period.
        u32::try_from((span - 1) / self.expected_period_ms).unwrap_or(u32::MAX)
    }

    /// The ride-relative times of exactly the samples that were missed: the
    /// expected ticks `start + period`, `start + 2·period`, … strictly before
    /// `end`. Nothing here is a recorded sample — the log holds the real ones,
    /// in their own sequence, and this is the honest list of what is absent.
    pub fn missed_samples(&self) -> Vec<Millis> {
        let mut missed = Vec::new();
        if self.expected_period_ms <= 0 {
            return missed;
        }
        let mut at = self
            .start
            .as_millis()
            .saturating_add(self.expected_period_ms);
        while at < self.end.as_millis() {
            missed.push(Millis::from_millis(at));
            match at.checked_add(self.expected_period_ms) {
                Some(next) => at = next,
                None => break,
            }
        }
        missed
    }

    /// The invariants the store checks before writing a gap and after reading
    /// one: a forward span, a named source, a positive period and **at least
    /// one** missed sample — a span that names no missed sample is not a gap.
    pub fn validate(&self) -> Result<(), String> {
        if self.start.as_millis() < 0 {
            return Err(format!(
                "gap start {} ms is negative",
                self.start.as_millis()
            ));
        }
        if self.end.as_millis() <= self.start.as_millis() {
            return Err(format!(
                "gap end {} ms is not after its start {} ms",
                self.end.as_millis(),
                self.start.as_millis()
            ));
        }
        if self.expected_period_ms <= 0 {
            return Err(format!(
                "gap expected period {} ms must be positive",
                self.expected_period_ms
            ));
        }
        if self.source.device.as_str().trim().is_empty() {
            return Err("gap carries an empty device id".to_string());
        }
        if self.missed_count() == 0 {
            return Err(format!(
                "gap {}..{} names no missed sample at a {} ms period",
                self.start.as_millis(),
                self.end.as_millis(),
                self.expected_period_ms
            ));
        }
        Ok(())
    }
}

/// The gap a crash, power cut or kill left behind (DATA-01, BE-27).
///
/// Every source that delivered samples before the app went away is silent
/// from its last committed sample to `restart_at` — the ride-relative time at
/// which the app came back — with cause [`GapCause::AppRestart`]. `existing`
/// are the ride's already stored gap marks: a source whose silence from that
/// same last sample is already recorded as an `app_restart` gap yields
/// nothing, so recovering the same unfinished ride twice writes no second
/// gap. A silence that missed no expected tick is no gap and yields nothing.
///
/// The returned gaps are marks beside the samples: no synthetic sample is
/// inserted and the sequence numbers stay contiguous (DEV-06, DATA-14).
pub fn restart_gaps(
    samples: &[Sample],
    existing: &[RideGap],
    restart_at: Millis,
    expected_period_ms: i64,
) -> Vec<RideGap> {
    let mut last: Vec<(SourceId, Millis)> = Vec::new();
    for sample in samples {
        match last.iter_mut().find(|(source, _)| *source == sample.source) {
            Some((_, at)) => {
                if sample.at > *at {
                    *at = sample.at;
                }
            }
            None => last.push((sample.source.clone(), sample.at)),
        }
    }
    let period = expected_period_ms.max(1);
    last.into_iter()
        .filter(|(source, start)| {
            !existing.iter().any(|gap| {
                gap.cause == GapCause::AppRestart && gap.source == *source && gap.start == *start
            })
        })
        .filter_map(|(source, start)| {
            let gap = RideGap::new(source, start, restart_at, GapCause::AppRestart, period);
            (gap.missed_count() > 0).then_some(gap)
        })
        .collect()
}

/// One source's gap state: its last sample, whether its link is known lost,
/// and the gap it is in right now (declared, waiting for a sample to end it).
#[derive(Debug, Clone)]
struct SourceGap {
    source: SourceId,
    last_at: Millis,
    link_lost: bool,
    open: Option<OpenGap>,
}

#[derive(Debug, Clone, Copy)]
struct OpenGap {
    start: Millis,
    cause: GapCause,
}

/// The gap tracker of one ride (DEV-06, NFR-06): per-source last sample, gap
/// declaration after twice the expected period, and the cause in force.
///
/// The use case drives it three ways:
///
/// * [`GapTracker::observe`] for every sample that arrives — it registers the
///   sample and returns the [`RideGap`] that sample closes, if any;
/// * [`GapTracker::advance`] on the tick / pump with the ride clock — it
///   declares the open gap of any source whose silence passed the threshold;
/// * [`GapTracker::note_link_lost`], [`GapTracker::note_os_suspended`] and
///   [`GapTracker::note_os_resumed`] when the use case knows why the silence
///   is happening.
///
/// A gap is only *recorded* (returned, and stored by the use case) when it
/// names at least one missed sample; a silence that missed none is not a gap.
#[derive(Debug, Clone)]
pub struct GapTracker {
    expected_period_ms: i64,
    sources: Vec<SourceGap>,
    suspended: bool,
    /// Set by [`GapTracker::close_all`]: the ride ended, the tracker is done —
    /// closing again (an idempotent ride finalise) adds no second gap.
    finished: bool,
}

impl Default for GapTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl GapTracker {
    /// A tracker for the 1 Hz streams of v0.1.
    pub fn new() -> Self {
        Self::with_expected_period_ms(EXPECTED_SAMPLE_PERIOD_MS)
    }

    /// A tracker whose sources are expected every `expected_period_ms`. The
    /// value is stored on every gap it records; a value below 1 ms is clamped
    /// to 1 ms.
    pub fn with_expected_period_ms(expected_period_ms: i64) -> Self {
        Self {
            expected_period_ms: expected_period_ms.max(1),
            sources: Vec::new(),
            suspended: false,
            finished: false,
        }
    }

    pub fn expected_period_ms(&self) -> i64 {
        self.expected_period_ms
    }

    /// Twice the expected period: the NFR-06 gap threshold.
    pub fn threshold_ms(&self) -> i64 {
        self.expected_period_ms.saturating_mul(2)
    }

    /// True while the OS is reported to have suspended the stack (PLT-22,
    /// DEV-06): gaps declared now carry [`GapCause::OsSuspended`] and the
    /// caller can state the suspended stack instead of showing stale values as
    /// live.
    pub fn is_suspended(&self) -> bool {
        self.suspended
    }

    /// How many sources are in a declared, still-open gap right now.
    pub fn open_gap_count(&self) -> usize {
        self.sources
            .iter()
            .filter(|entry| entry.open.is_some())
            .count()
    }

    fn closed_gap(
        source: &SourceId,
        start: Millis,
        end: Millis,
        cause: GapCause,
        expected_period_ms: i64,
    ) -> Option<RideGap> {
        let gap = RideGap::new(source.clone(), start, end, cause, expected_period_ms);
        (gap.missed_count() > 0).then_some(gap)
    }

    /// Register one sample of `source` at ride time `at`. The first sample of
    /// a source only starts its record. A sample that ends a silence longer
    /// than twice the expected period — declared on a tick or not — returns
    /// the closed [`RideGap`] for the use case to store; a source whose link
    /// was marked lost delivers again, so its link is back.
    pub fn observe(&mut self, source: &SourceId, at: Millis) -> Option<RideGap> {
        if self.finished {
            return None;
        }
        let expected_period_ms = self.expected_period_ms;
        let threshold_ms = self.threshold_ms();
        let suspended = self.suspended;
        let Some(entry) = self
            .sources
            .iter_mut()
            .find(|entry| &entry.source == source)
        else {
            self.sources.push(SourceGap {
                source: source.clone(),
                last_at: at,
                link_lost: false,
                open: None,
            });
            return None;
        };
        let link_lost = entry.link_lost;
        entry.link_lost = false;
        let (start, cause, was_open) = match entry.open.take() {
            Some(open) => (open.start, open.cause, true),
            None => (
                entry.last_at,
                if suspended {
                    GapCause::OsSuspended
                } else if link_lost {
                    GapCause::LinkLost
                } else {
                    GapCause::NoSample
                },
                false,
            ),
        };
        if at > entry.last_at {
            entry.last_at = at;
        }
        if !was_open && at.as_millis() - start.as_millis() <= threshold_ms {
            return None;
        }
        Self::closed_gap(source, start, at, cause, expected_period_ms)
    }

    /// Declare the open gap of every source whose silence has passed twice the
    /// expected period at ride time `now`. Runs on the tick and the pump; a
    /// gap declared here is closed by [`GapTracker::observe`] or
    /// [`GapTracker::close_all`].
    pub fn advance(&mut self, now: Millis) {
        if self.finished {
            return;
        }
        let threshold_ms = self.threshold_ms();
        let suspended = self.suspended;
        for entry in &mut self.sources {
            if entry.open.is_some() {
                continue;
            }
            if now.as_millis() - entry.last_at.as_millis() > threshold_ms {
                let cause = if suspended {
                    GapCause::OsSuspended
                } else if entry.link_lost {
                    GapCause::LinkLost
                } else {
                    GapCause::NoSample
                };
                entry.open = Some(OpenGap {
                    start: entry.last_at,
                    cause,
                });
            }
        }
    }

    /// The link of `device` was lost (DEV-07): every source of that device is
    /// silent because of it, so an open gap that read `no_sample` reads
    /// `link_lost` and the next gap opens with that cause until a sample
    /// arrives.
    pub fn note_link_lost(&mut self, device: &DeviceId) {
        if self.finished {
            return;
        }
        for entry in &mut self.sources {
            if &entry.source.device != device {
                continue;
            }
            entry.link_lost = true;
            if let Some(open) = entry.open.as_mut()
                && open.cause == GapCause::NoSample
            {
                open.cause = GapCause::LinkLost;
            }
        }
    }

    /// The OS suspended the app or the BLE stack (PLT-22, DEV-06): every
    /// source that has delivered is in a gap caused by the suspended stack,
    /// from its last sample on. The cause outranks a link loss and stays on
    /// the gap when the stack resumes.
    pub fn note_os_suspended(&mut self) {
        if self.finished {
            return;
        }
        self.suspended = true;
        for entry in &mut self.sources {
            match entry.open.as_mut() {
                Some(open) => open.cause = GapCause::OsSuspended,
                None => {
                    entry.open = Some(OpenGap {
                        start: entry.last_at,
                        cause: GapCause::OsSuspended,
                    })
                }
            }
        }
    }

    /// The app is back in the foreground: later gaps take their cause from the
    /// link again. Gaps opened while suspended stay `os_suspended` until a
    /// sample closes them.
    pub fn note_os_resumed(&mut self) {
        self.suspended = false;
    }

    /// Close every open gap at `now` (the ride end): a gap still open when the
    /// ride finishes is stored with the ride end as its `end`. A source that
    /// was silent past the threshold with no gap declared yet opens first.
    /// Closing ends the tracker: a second close (an idempotent ride finalise)
    /// returns nothing and adds no second gap.
    pub fn close_all(&mut self, now: Millis) -> Vec<RideGap> {
        if self.finished {
            return Vec::new();
        }
        self.advance(now);
        self.finished = true;
        let expected_period_ms = self.expected_period_ms;
        let mut closed = Vec::new();
        for entry in &mut self.sources {
            if let Some(open) = entry.open.take()
                && let Some(gap) = Self::closed_gap(
                    &entry.source,
                    open.start,
                    now,
                    open.cause,
                    expected_period_ms,
                )
            {
                closed.push(gap);
            }
        }
        closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Metric;

    fn power() -> SourceId {
        SourceId::new(DeviceId::new("kickr"), Metric::Power)
    }

    fn heart() -> SourceId {
        SourceId::new(DeviceId::new("strap-a"), Metric::HeartRate)
    }

    fn ms(v: i64) -> Millis {
        Millis::from_millis(v)
    }

    #[test]
    fn a_gap_is_declared_only_after_twice_the_expected_period() {
        let mut gaps = GapTracker::new();
        assert_eq!(gaps.expected_period_ms(), 1_000);
        assert_eq!(gaps.threshold_ms(), GAP_AFTER_MS);
        assert_eq!(GAP_AFTER_MS, 2_000);

        gaps.observe(&power(), ms(0));
        // Exactly twice the period: the window is still open, no gap yet.
        gaps.advance(ms(2_000));
        assert_eq!(
            gaps.open_gap_count(),
            0,
            "2 000 ms is within twice the period"
        );
        // One millisecond past it: the source is in a gap from its last sample.
        gaps.advance(ms(2_001));
        assert_eq!(gaps.open_gap_count(), 1);

        // The same boundary on the sample itself: a sample at exactly 2 000 ms
        // arrived within twice the period and closes no gap.
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(1_000));
        assert!(gaps.observe(&power(), ms(3_000)).is_none());
        assert_eq!(gaps.open_gap_count(), 0);
        // At 2 001 ms after the last sample it is a gap...
        let gap = gaps.observe(&power(), ms(5_001)).expect("a gap");
        assert_eq!(gap.start, ms(3_000));
        assert_eq!(gap.end, ms(5_001));
        // ...and the declared ticks are the ones strictly between start and end.
        assert_eq!(gap.missed_samples(), vec![ms(4_000), ms(5_000)]);
        assert_eq!(gap.missed_count(), 2);
    }

    #[test]
    fn a_five_second_gap_records_start_end_and_cause_and_names_the_missed_samples() {
        let mut gaps = GapTracker::new();
        for at in [0, 1_000, 2_000, 3_000] {
            assert!(gaps.observe(&power(), ms(at)).is_none(), "healthy at {at}");
        }
        // Nothing arrives until 8 s: a 5 s hole between 3 s and 8 s.
        gaps.advance(ms(7_000));
        assert_eq!(
            gaps.open_gap_count(),
            1,
            "declared before the sample returns"
        );
        let gap = gaps.observe(&power(), ms(8_000)).expect("the gap closes");
        assert_eq!(
            gap,
            RideGap::new(power(), ms(3_000), ms(8_000), GapCause::NoSample, 1_000)
        );
        assert_eq!(gap.duration_ms(), 5_000);
        assert_eq!(
            gap.missed_samples(),
            vec![ms(4_000), ms(5_000), ms(6_000), ms(7_000)]
        );
        assert_eq!(gap.missed_count(), 4);
        assert!(gap.validate().is_ok());
        assert_eq!(GapCause::parse(gap.cause.word()), Some(gap.cause));
        assert_eq!(gaps.open_gap_count(), 0);
    }

    #[test]
    fn a_silence_that_missed_no_expected_sample_is_not_a_gap() {
        // A short OS suspension: the gap opens at the suspension and closes
        // when the sample returns, but no expected tick fell in between.
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(1_000));
        gaps.note_os_suspended();
        gaps.note_os_resumed();
        assert!(gaps.observe(&power(), ms(1_500)).is_none());
        assert_eq!(gaps.open_gap_count(), 0);
    }

    #[test]
    fn a_link_loss_names_its_cause_and_a_suspension_outranks_it() {
        let mut gaps = GapTracker::new();
        let kickr = DeviceId::new("kickr");
        for at in [0, 1_000] {
            gaps.observe(&power(), ms(at));
        }
        // The link drops at 2 s: the gap opens `link_lost` once it is declared.
        gaps.note_link_lost(&kickr);
        gaps.advance(ms(3_100));
        let gap = gaps.close_all(ms(10_000));
        assert_eq!(gap.len(), 1);
        assert_eq!(gap[0].cause, GapCause::LinkLost);
        assert_eq!(gap[0].start, ms(1_000));
        assert_eq!(gap[0].end, ms(10_000));

        // A gap already declared `no_sample` is upgraded when the link loss is
        // reported, and a sample clears the flag again.
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(0));
        gaps.advance(ms(2_500));
        gaps.note_link_lost(&kickr);
        let gap = gaps
            .observe(&power(), ms(4_000))
            .expect("the link came back");
        assert_eq!(gap.cause, GapCause::LinkLost);
        assert!(gaps.observe(&power(), ms(5_000)).is_none());
        let gap = gaps.observe(&power(), ms(8_000)).expect("silent again");
        assert_eq!(
            gap.cause,
            GapCause::NoSample,
            "the link loss ended with the sample; the next silence is no_sample"
        );

        // OS suspension outranks the link loss and stays on the gap across the
        // resume; the next gap reads its cause from the flags again.
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(0));
        gaps.note_link_lost(&kickr);
        gaps.advance(ms(2_500));
        gaps.note_os_suspended();
        assert!(gaps.is_suspended());
        gaps.note_os_resumed();
        assert!(!gaps.is_suspended());
        let gap = gaps.observe(&power(), ms(6_000)).expect("a gap");
        assert_eq!(gap.cause, GapCause::OsSuspended);
        assert_eq!(
            gap.missed_samples(),
            vec![ms(1_000), ms(2_000), ms(3_000), ms(4_000), ms(5_000)]
        );
    }

    #[test]
    fn two_sources_gap_independently() {
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(1_000));
        gaps.observe(&heart(), ms(1_000));
        gaps.observe(&power(), ms(2_000));
        gaps.observe(&power(), ms(3_000));

        // The heart-rate strap is silent: only its gap is declared, and the
        // trainer keeps producing with no gap of its own.
        gaps.advance(ms(4_000));
        assert_eq!(gaps.open_gap_count(), 1);
        assert!(gaps.observe(&power(), ms(4_000)).is_none());
        assert!(gaps.observe(&power(), ms(5_000)).is_none());

        let heart_gap = gaps.observe(&heart(), ms(7_000)).expect("the strap's gap");
        assert_eq!(heart_gap.source, heart());
        assert_eq!(heart_gap.start, ms(1_000));
        assert_eq!(heart_gap.end, ms(7_000));
        assert_eq!(heart_gap.missed_count(), 5);
        assert_eq!(
            heart_gap.missed_samples(),
            vec![ms(2_000), ms(3_000), ms(4_000), ms(5_000), ms(6_000)],
            "the strap's own expected ticks, not the trainer's samples"
        );
        // The trainer's samples at 2, 3, 4 and 5 s never became a gap: the
        // open gap that was counted above was the strap's.
        assert_eq!(gaps.open_gap_count(), 0);
    }

    #[test]
    fn finishing_closes_an_open_gap_at_the_ride_end() {
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(0));
        gaps.observe(&power(), ms(1_000));
        // The ride ends at 6 s with nothing since 1 s.
        let closed = gaps.close_all(ms(6_000));
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].start, ms(1_000));
        assert_eq!(closed[0].end, ms(6_000));
        assert_eq!(
            closed[0].missed_samples(),
            vec![ms(2_000), ms(3_000), ms(4_000), ms(5_000)]
        );
        assert_eq!(gaps.open_gap_count(), 0);
        assert!(
            gaps.close_all(ms(6_000)).is_empty(),
            "closing twice adds nothing"
        );
    }

    #[test]
    fn the_missed_samples_follow_the_gaps_own_expected_period() {
        let mut gaps = GapTracker::with_expected_period_ms(250);
        gaps.observe(&power(), ms(0));
        let gap = gaps.observe(&power(), ms(1_000)).expect("gap at 4 Hz");
        assert_eq!(gap.expected_period_ms, 250);
        assert_eq!(gap.missed_count(), 3, "expected at 250, 500 and 750 ms");
        assert_eq!(gap.missed_samples(), vec![ms(250), ms(500), ms(750)]);
    }

    #[test]
    fn a_gap_that_names_nothing_or_runs_backwards_is_refused() {
        let empty = RideGap::new(power(), ms(1_000), ms(1_500), GapCause::NoSample, 1_000);
        assert_eq!(empty.missed_count(), 0);
        assert!(empty.validate().is_err());
        let backwards = RideGap::new(power(), ms(5_000), ms(4_000), GapCause::NoSample, 1_000);
        assert!(backwards.validate().is_err());
        let zero_period = RideGap::new(power(), ms(0), ms(5_000), GapCause::NoSample, 0);
        assert!(zero_period.validate().is_err());
        assert!(
            RideGap::new(power(), ms(0), ms(5_000), GapCause::NoSample, 1_000)
                .validate()
                .is_ok()
        );
    }

    fn sample(seq: u64, at_ms: i64, source: &SourceId) -> Sample {
        Sample {
            seq,
            at: ms(at_ms),
            source: source.clone(),
            power: Some(crate::workout::Watt::new(200).unwrap()),
            cadence_rpm: Some(90),
            heart_rate_bpm: Some(140),
            speed_kmh: None,
        }
    }

    #[test]
    fn a_restart_gap_runs_from_each_sources_last_sample_to_the_restart() {
        let samples = vec![
            sample(1, 0, &power()),
            sample(2, 1_000, &power()),
            sample(3, 2_000, &power()),
            sample(4, 1_000, &heart()),
        ];
        let gaps = restart_gaps(&samples, &[], ms(9_000), 1_000);
        assert_eq!(
            gaps,
            vec![
                RideGap::new(power(), ms(2_000), ms(9_000), GapCause::AppRestart, 1_000),
                RideGap::new(heart(), ms(1_000), ms(9_000), GapCause::AppRestart, 1_000),
            ],
            "each source gaps from its own last committed sample"
        );
        assert_eq!(gaps[0].missed_count(), 6);
        assert_eq!(
            gaps[0].missed_samples(),
            vec![
                ms(3_000),
                ms(4_000),
                ms(5_000),
                ms(6_000),
                ms(7_000),
                ms(8_000)
            ]
        );
        assert!(gaps.iter().all(|gap| gap.validate().is_ok()));
        assert_eq!(
            GapCause::parse(GapCause::AppRestart.word()),
            Some(GapCause::AppRestart)
        );
    }

    #[test]
    fn a_restart_recorded_twice_writes_no_second_gap() {
        let samples = vec![
            sample(1, 0, &power()),
            sample(2, 1_000, &power()),
            sample(3, 2_000, &power()),
        ];
        let first = restart_gaps(&samples, &[], ms(9_000), 1_000);
        assert_eq!(first.len(), 1);
        let second = restart_gaps(&samples, &first, ms(20_000), 1_000);
        assert!(
            second.is_empty(),
            "the silence from the same last sample is already on record"
        );
        // A later crash with new samples after the first restart is a new gap.
        let mut more = samples.clone();
        more.push(sample(4, 9_000, &power()));
        more.push(sample(5, 10_000, &power()));
        let third = restart_gaps(&more, &first, ms(30_000), 1_000);
        assert_eq!(
            third,
            vec![RideGap::new(
                power(),
                ms(10_000),
                ms(30_000),
                GapCause::AppRestart,
                1_000
            )],
            "a second crash gaps from the newer last sample"
        );
    }

    #[test]
    fn a_restart_that_missed_no_expected_sample_records_no_gap() {
        let samples = vec![sample(1, 2_000, &power()), sample(2, 3_000, &power())];
        assert!(
            restart_gaps(&samples, &[], ms(3_500), 1_000).is_empty(),
            "less than twice the expected period: no gap"
        );
        assert!(
            restart_gaps(&samples, &[], ms(3_000), 1_000).is_empty(),
            "the restart at the last sample: no gap"
        );
        assert!(
            restart_gaps(&[], &[], ms(5_000), 1_000).is_empty(),
            "a ride with no committed sample has nothing to mark"
        );
    }

    /// Every cause has exactly one stored word and an unknown word is refused
    /// (a loud read error in the store, never a default) — `link_lost` is a
    /// cause of its own beside `no_sample`.
    #[test]
    fn every_gap_cause_has_its_word_and_an_unknown_word_is_refused() {
        let causes = [
            (GapCause::NoSample, "no_sample"),
            (GapCause::LinkLost, "link_lost"),
            (GapCause::OsSuspended, "os_suspended"),
            (GapCause::AppRestart, "app_restart"),
        ];
        for (cause, word) in causes {
            assert_eq!(cause.word(), word);
            assert_eq!(GapCause::parse(word), Some(cause));
        }
        assert_eq!(GapCause::parse("no-samples"), None);
        assert_eq!(GapCause::parse("linklost"), None);
        assert_eq!(GapCause::parse(""), None);
    }

    /// `missed_samples` walks the expected ticks across the hole: one per tick
    /// strictly before the end, and none at all on a non-positive period or
    /// beyond what the clock can hold.
    #[test]
    fn missed_samples_counts_over_a_gap_and_stops_on_a_bad_period_or_overflow() {
        let gap = RideGap::new(power(), ms(2_000), ms(6_000), GapCause::NoSample, 1_000);
        assert_eq!(gap.missed_samples(), vec![ms(3_000), ms(4_000), ms(5_000)]);
        assert_eq!(gap.missed_samples().len(), gap.missed_count() as usize);

        let zero = RideGap::new(power(), ms(0), ms(5_000), GapCause::NoSample, 0);
        assert!(zero.missed_samples().is_empty());
        let negative = RideGap::new(power(), ms(0), ms(5_000), GapCause::NoSample, -1_000);
        assert!(negative.missed_samples().is_empty());

        // A period wider than half the clock: the first tick fits, the second
        // does not and is never invented.
        let half = i64::MAX / 2 + 1;
        let huge = RideGap::new(power(), ms(0), ms(i64::MAX), GapCause::NoSample, half);
        assert_eq!(huge.missed_samples(), vec![ms(half)]);
        assert_eq!(huge.missed_count(), 1);
        assert_eq!(huge.validate(), Ok(()));
    }

    /// The read-time invariants that the other tests do not reach: a negative
    /// start and an empty device id are refused with their own reason.
    #[test]
    fn validate_refuses_a_negative_start_and_an_empty_device_id() {
        let negative = RideGap::new(power(), ms(-1), ms(5_000), GapCause::NoSample, 1_000);
        let err = negative.validate().unwrap_err();
        assert!(err.contains("negative"), "{err}");

        let nameless = RideGap::new(
            SourceId::new(DeviceId::new("   "), Metric::Power),
            ms(0),
            ms(5_000),
            GapCause::NoSample,
            1_000,
        );
        assert_eq!(
            nameless.validate(),
            Err("gap carries an empty device id".to_string())
        );
    }

    /// `GapTracker::default()` is the 1 Hz tracker of [`EXPECTED_SAMPLE_PERIOD_MS`]
    /// and a period below 1 ms is clamped, never used as a divisor.
    #[test]
    fn default_tracker_is_the_one_hertz_tracker() {
        let gaps = GapTracker::default();
        assert_eq!(gaps.expected_period_ms(), EXPECTED_SAMPLE_PERIOD_MS);
        assert_eq!(gaps.threshold_ms(), GAP_AFTER_MS);
        assert_eq!(gaps.open_gap_count(), 0);
        assert!(!gaps.is_suspended());
        assert_eq!(
            GapTracker::with_expected_period_ms(0).expected_period_ms(),
            1
        );
        assert_eq!(GapTracker::with_expected_period_ms(-5).threshold_ms(), 2);
    }

    /// Once `close_all` ended the ride the tracker is done: a late sample, a
    /// late tick, a late link loss and a late suspension are all ignored and
    /// a second close adds no second gap.
    #[test]
    fn a_finished_tracker_ignores_every_later_call() {
        let kickr = DeviceId::new("kickr");
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(0));
        gaps.observe(&power(), ms(1_000));
        assert_eq!(
            gaps.close_all(ms(4_000)).len(),
            1,
            "past twice the expected period the ride end declares the gap"
        );

        assert!(
            gaps.observe(&power(), ms(9_000)).is_none(),
            "a sample after the ride ended closes no gap"
        );
        gaps.advance(ms(100_000));
        gaps.note_link_lost(&kickr);
        gaps.note_os_suspended();
        assert_eq!(gaps.open_gap_count(), 0);
        assert!(
            !gaps.is_suspended(),
            "the suspension flag is not set after the ride ended"
        );
        assert!(gaps.close_all(ms(100_000)).is_empty());
    }

    /// A suspension opens a gap for every source that has delivered and
    /// outranks a link loss reported while it runs; while the stack is
    /// suspended the next silence reads `os_suspended` with no tick needed.
    #[test]
    fn a_suspension_opens_every_sources_gap_and_outranks_a_late_link_loss() {
        let kickr = DeviceId::new("kickr");
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(0));
        gaps.observe(&heart(), ms(500));

        gaps.note_os_suspended();
        assert_eq!(
            gaps.open_gap_count(),
            2,
            "the suspension opens a gap for every source at once"
        );
        gaps.note_link_lost(&kickr);
        let first = gaps
            .observe(&power(), ms(3_000))
            .expect("the trainer's gap");
        assert_eq!(
            first,
            RideGap::new(power(), ms(0), ms(3_000), GapCause::OsSuspended, 1_000),
            "the suspension outranked the link loss and stayed on the gap"
        );

        // The sample closed the gap, the stack is still reported suspended:
        // the next silence opens `os_suspended` with no tick and no link loss.
        let second = gaps
            .observe(&power(), ms(7_000))
            .expect("silent again while suspended");
        assert_eq!(
            second,
            RideGap::new(power(), ms(3_000), ms(7_000), GapCause::OsSuspended, 1_000)
        );
        gaps.note_os_resumed();

        // Back in the foreground the tick declares the cause from the flags:
        // the trainer's next silence is `no_sample`, the strap's open gap
        // stays `os_suspended` until its sample closes it.
        gaps.advance(ms(10_000));
        assert_eq!(gaps.open_gap_count(), 2);
        let heart_gap = gaps.observe(&heart(), ms(11_000)).expect("the strap's gap");
        assert_eq!(
            heart_gap,
            RideGap::new(heart(), ms(500), ms(11_000), GapCause::OsSuspended, 1_000)
        );
        let closed = gaps.close_all(ms(12_000));
        assert_eq!(
            closed,
            vec![RideGap::new(
                power(),
                ms(7_000),
                ms(12_000),
                GapCause::NoSample,
                1_000
            )]
        );
    }

    /// A source first seen while the stack is suspended opens `os_suspended`
    /// on the next tick, and its first sample only starts the record.
    #[test]
    fn a_source_first_seen_while_suspended_opens_on_the_next_tick() {
        let mut gaps = GapTracker::new();
        gaps.note_os_suspended();
        assert_eq!(gaps.open_gap_count(), 0, "no source has delivered yet");
        assert!(gaps.observe(&heart(), ms(0)).is_none());
        assert_eq!(
            gaps.open_gap_count(),
            0,
            "the first sample only starts the record"
        );
        gaps.advance(ms(2_500));
        assert_eq!(gaps.open_gap_count(), 1);
        assert_eq!(
            gaps.close_all(ms(4_000)),
            vec![RideGap::new(
                heart(),
                ms(0),
                ms(4_000),
                GapCause::OsSuspended,
                1_000
            )]
        );
    }

    /// A link loss reported before any gap is declared opens the gap with the
    /// `link_lost` cause when the sample returns, and only for the device that
    /// lost its link; the returning sample clears the flag again.
    #[test]
    fn a_link_loss_before_the_gap_is_declared_opens_it_with_the_link_lost_cause() {
        let kickr = DeviceId::new("kickr");
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(0));
        // Another device's link loss leaves the trainer's source alone.
        gaps.note_link_lost(&DeviceId::new("strap-a"));
        gaps.note_link_lost(&kickr);
        let gap = gaps
            .observe(&power(), ms(4_000))
            .expect("the link came back");
        assert_eq!(
            gap,
            RideGap::new(power(), ms(0), ms(4_000), GapCause::LinkLost, 1_000)
        );
        let next = gaps.observe(&power(), ms(8_000)).expect("silent again");
        assert_eq!(
            next.cause,
            GapCause::NoSample,
            "the returning sample ended the link loss"
        );
    }

    /// An open gap that missed no expected tick closes to nothing: declaring
    /// the gap is not the same as recording one.
    #[test]
    fn an_open_gap_that_missed_no_expected_tick_closes_to_nothing() {
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(1_000));
        gaps.note_os_suspended();
        assert_eq!(
            gaps.open_gap_count(),
            1,
            "the suspension opens the gap at its last sample"
        );
        assert!(
            gaps.close_all(ms(1_500)).is_empty(),
            "half a period later no expected sample is missing"
        );
        assert_eq!(gaps.open_gap_count(), 0);
    }

    /// `restart_gaps` marks the silence from each source's latest committed
    /// sample even when the stored rows arrive out of order, and a period
    /// below 1 ms is clamped rather than dividing by zero.
    #[test]
    fn restart_gaps_marks_the_latest_committed_sample_of_each_source() {
        let samples = vec![
            sample(1, 2_000, &power()),
            sample(2, 1_000, &power()),
            sample(3, 2_000, &heart()),
        ];
        let gaps = restart_gaps(&samples, &[], ms(6_000), 1_000);
        assert_eq!(
            gaps,
            vec![
                RideGap::new(power(), ms(2_000), ms(6_000), GapCause::AppRestart, 1_000),
                RideGap::new(heart(), ms(2_000), ms(6_000), GapCause::AppRestart, 1_000),
            ],
            "the silence runs from the latest sample, not from the last row"
        );
        let clamped = restart_gaps(&samples, &[], ms(6_000), 0);
        assert_eq!(clamped.len(), 2);
        assert!(clamped.iter().all(|gap| gap.expected_period_ms == 1));
    }

    /// A sample that does not advance the ride time — the same instant or an
    /// earlier one — closes no gap and never moves the source's last sample
    /// backwards: the silence still runs from the last real sample.
    #[test]
    fn a_sample_at_the_same_or_an_earlier_time_leaves_the_last_sample_alone() {
        let mut gaps = GapTracker::new();
        gaps.observe(&power(), ms(1_000));
        assert!(
            gaps.observe(&power(), ms(1_000)).is_none(),
            "the same instant is not a gap and does not move the last sample"
        );
        assert!(
            gaps.observe(&power(), ms(500)).is_none(),
            "an earlier instant does not move the last sample backwards"
        );
        gaps.advance(ms(3_500));
        assert_eq!(gaps.open_gap_count(), 1);
        let gap = gaps.observe(&power(), ms(4_500)).expect("the gap closes");
        assert_eq!(gap.start, ms(1_000));
        assert_eq!(gap.end, ms(4_500));
        assert_eq!(gap.missed_count(), 3);
    }
}

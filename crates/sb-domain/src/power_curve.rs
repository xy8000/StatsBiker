//! The single-ride power curve: the best-effort (mean-max) average power the
//! ride sustained over the standard durations (DATA-15, issue 551).
//!
//! ANA-01 (a mean-max power curve for a whole date range) was withdrawn on
//! 2026-12-07 with CAP-05; this is the **single-ride** curve of the finished
//! ride page and nothing across rides.
//!
//! # Rules this module fixes
//!
//! * **Durations.** The standard cycling durations, 1 s to 60 min on the
//!   logarithmic duration axis ([`POWER_CURVE_DURATIONS_S`]: 1 s, 5 s, 10 s,
//!   20 s, 30 s, 1 min, 2, 5, 10, 20, 30, 45, 60 min), reported in ascending
//!   order. A duration longer than the ride is never reported.
//! * **Power series.** The stored power samples as recorded (DATA-01): one
//!   value per distinct ride-relative time, the later stored sample winning
//!   (the same merge the ride graph does). Samples carrying no power are
//!   skipped; a ride that recorded no power at all has **no curve** — an
//!   empty list, never a zero point.
//! * **Coverage.** A sample covers the ride time up to the next power sample,
//!   the last one up to the ride's end — but never longer than the gap
//!   horizon [`POWER_CURVE_GAP_HORIZON_MS`] (2 s, twice the 1 Hz sample
//!   period, the same freshness horizon the ride graph uses). A source slower
//!   than 1 Hz is still one continuous stretch as long as its sample spacing
//!   stays within that horizon (the test for sample spacing > 1 s).
//! * **Gap rule.** A silence longer than the gap horizon is a hole with no
//!   power: the sample before it covers only up to the horizon, and **no
//!   window ever extends across a gap** — a best-effort window must lie wholly
//!   inside one gap-free stretch of the series. A duration with no gap-free
//!   window of its length in the ride is not reported (the curve ends where
//!   the continuous series ends); a window is never filled with a held value
//!   to reach a longer duration.
//! * **Average.** The half-up mean of the window, `Σ power × Δt / Δ` over the
//!   covered time, the same rounding the summary's averages use
//!   ([`crate::summary`]). The best effort of a duration is the highest such
//!   mean over every gap-free window of that length the ride holds.

use std::collections::BTreeMap;

use crate::ride::Sample;
use crate::workout::Watt;

/// The standard durations of the single-ride power curve, seconds: 1 s to
/// 60 min on the cycling log-duration axis (DATA-15; the operator's answer of
/// 2026-12-29: best-effort, mean-max over these, log duration axis).
pub const POWER_CURVE_DURATIONS_S: [u32; 13] = [
    1, 5, 10, 20, 30, 60, 120, 300, 600, 1_200, 1_800, 2_700, 3_600,
];

/// The longest silence between two power samples a window may cover: twice
/// the 1 Hz sample period (the same freshness horizon the ride graph uses,
/// DEV-06's twice-the-expected-period gap rule). A longer silence is a hole
/// and no window extends across it (DATA-15).
pub const POWER_CURVE_GAP_HORIZON_MS: i64 = 2_000;

/// One point of the ride's power curve (DATA-15): the best average power the
/// ride sustained for [`duration_s`](Self::duration_s) seconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerCurvePoint {
    /// The effort's duration, seconds — one of [`POWER_CURVE_DURATIONS_S`].
    pub duration_s: u32,
    /// The best average power over a gap-free window of that duration, watts.
    pub best_power_w: Watt,
}

/// The single-ride best-effort (mean-max) power curve over the stored power
/// samples (DATA-15, issue 551).
///
/// `duration_ms` is the ride's duration (its end marker, the same duration
/// the summary uses); `samples` is the ride's raw stored series, not the
/// decimated graph. Empty when the ride recorded no power at all — never a
/// zero point.
pub fn power_curve(samples: &[Sample], duration_ms: i64) -> Vec<PowerCurvePoint> {
    let stretches = power_stretches(samples, duration_ms);
    if stretches.is_empty() {
        return Vec::new();
    }
    let mut curve = Vec::new();
    for duration_s in POWER_CURVE_DURATIONS_S {
        let length_ms = i64::from(duration_s) * 1_000;
        if length_ms > duration_ms {
            continue;
        }
        let Some(best_watt_ms) = stretches
            .iter()
            .filter_map(|stretch| stretch.best_window(length_ms))
            .max()
        else {
            continue;
        };
        // Half-up mean over the window's length, the summary's rounding.
        let length_ms = u64::try_from(length_ms).unwrap_or(u64::MAX);
        let watts = (best_watt_ms + length_ms / 2) / length_ms;
        curve.push(PowerCurvePoint {
            duration_s,
            best_power_w: Watt::saturating(u16::try_from(watts).unwrap_or(u16::MAX)),
        });
    }
    curve
}

/// One covered stretch of the ride's power series: consecutive power samples
/// at most [`POWER_CURVE_GAP_HORIZON_MS`] apart, so no hole lies inside it.
/// Its segments are contiguous and sorted: segment `k` covers
/// `[starts[k], ends[k])` at `powers[k]` watts, and `ends[k] == starts[k + 1]`.
struct PowerStretch {
    start_ms: i64,
    ends: Vec<i64>,
    powers: Vec<u64>,
}

/// Split the ride's power series into its gap-free stretches (DATA-15).
///
/// One value per distinct time, the later stored sample winning (the graph's
/// own merge); each sample covers up to the next one, the last up to the
/// ride's end, and never longer than the gap horizon. A silence longer than
/// the horizon ends the stretch — the sample before it covers only up to the
/// horizon and the hole after it holds no power.
fn power_stretches(samples: &[Sample], duration_ms: i64) -> Vec<PowerStretch> {
    if duration_ms <= 0 {
        return Vec::new();
    }
    let mut series: BTreeMap<i64, u64> = BTreeMap::new();
    for sample in samples {
        let Some(power) = sample.power else {
            continue;
        };
        let t_ms = sample.at.as_millis();
        if !(0..duration_ms).contains(&t_ms) {
            continue;
        }
        series.insert(t_ms, u64::from(power.value()));
    }
    let mut stretches: Vec<PowerStretch> = Vec::new();
    let mut samples_iter = series.iter().peekable();
    while let Some((&t_ms, &power)) = samples_iter.next() {
        let horizon_end = t_ms.saturating_add(POWER_CURVE_GAP_HORIZON_MS);
        let end_ms = match samples_iter.peek() {
            Some(&(&next_ms, _)) => next_ms.min(horizon_end),
            None => duration_ms.min(horizon_end),
        };
        let end_ms = end_ms.min(duration_ms);
        match stretches.last_mut() {
            // Contiguous with the stretch's last segment: same stretch.
            Some(stretch) if stretch.ends.last().copied() == Some(t_ms) => {
                stretch.ends.push(end_ms);
                stretch.powers.push(power);
            }
            _ => stretches.push(PowerStretch {
                start_ms: t_ms,
                ends: vec![end_ms],
                powers: vec![power],
            }),
        }
    }
    stretches
}

impl PowerStretch {
    /// The highest `Σ power × Δt` (W·ms) over every window of `length_ms`
    /// wholly inside this stretch; `None` when the stretch is shorter.
    ///
    /// The window average of a piecewise-constant series is piecewise linear
    /// in the window's start, so its maximum sits on a boundary: either a
    /// window starting at a segment boundary or one ending at one.
    fn best_window(&self, length_ms: i64) -> Option<u64> {
        let segments = self.powers.len();
        let mut boundaries = Vec::with_capacity(segments + 1);
        boundaries.push(self.start_ms);
        boundaries.extend_from_slice(&self.ends);
        let first_ms = boundaries[0];
        let last_ms = boundaries[segments];
        let last_start_ms = last_ms - length_ms;
        if last_start_ms < first_ms {
            return None;
        }
        let mut prefix = Vec::with_capacity(segments + 1);
        prefix.push(0u64);
        for index in 0..segments {
            let span = u64::try_from(boundaries[index + 1] - boundaries[index]).unwrap_or(0);
            prefix.push(prefix[index] + self.powers[index] * span);
        }
        let integral_to = |x_ms: i64| -> u64 {
            // The first boundary after `x_ms` is the segment `x_ms` falls in.
            // `x_ms` is at or after `boundaries[0]`, so there is always one.
            let index = boundaries.partition_point(|&boundary| boundary <= x_ms) - 1;
            if index >= segments {
                return prefix[segments];
            }
            let span = u64::try_from(x_ms - boundaries[index]).unwrap_or(0);
            prefix[index] + self.powers[index] * span
        };
        let mut candidates: Vec<i64> = Vec::with_capacity(2 * segments + 2);
        for boundary in &boundaries {
            if (first_ms..=last_start_ms).contains(boundary) {
                candidates.push(*boundary);
            }
            let shifted = boundary - length_ms;
            if (first_ms..=last_start_ms).contains(&shifted) {
                candidates.push(shifted);
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        candidates
            .iter()
            .map(|&start_ms| integral_to(start_ms + length_ms) - integral_to(start_ms))
            .max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{DeviceId, Metric, SourceId};
    use crate::ride::Millis;

    fn watts(value: u16) -> Watt {
        Watt::new(value).expect("a valid watt value")
    }

    fn power_sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
        Sample {
            seq,
            at: Millis::from_millis(t_ms),
            source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
            power: Some(watts(power_w)),
            cadence_rpm: None,
            heart_rate_bpm: None,
            speed_kmh: None,
        }
    }

    fn heart_rate_sample(seq: u64, t_ms: i64) -> Sample {
        Sample {
            seq,
            at: Millis::from_millis(t_ms),
            source: SourceId::new(DeviceId::new("strap"), Metric::HeartRate),
            power: None,
            cadence_rpm: None,
            heart_rate_bpm: Some(140),
            speed_kmh: None,
        }
    }

    /// A ride of 1 Hz power samples: entry `i` is the sample at second `i`.
    fn hz_ride(powers: &[u16]) -> Vec<Sample> {
        powers
            .iter()
            .enumerate()
            .map(|(second, &power_w)| {
                power_sample(second as u64 + 1, second as i64 * 1_000, power_w)
            })
            .collect()
    }

    /// The curve of a 1 Hz ride as `(durationS, bestPowerW)` pairs.
    fn curve_of_hz_ride(powers: &[u16]) -> Vec<(u32, u16)> {
        curve_at_pairs(&hz_ride(powers), powers.len() as i64 * 1_000)
    }

    fn curve_at_pairs(samples: &[Sample], duration_ms: i64) -> Vec<(u32, u16)> {
        power_curve(samples, duration_ms)
            .into_iter()
            .map(|point| (point.duration_s, point.best_power_w.value()))
            .collect()
    }

    /// DATA-15: a ride that held the same power for its whole length has the
    /// same best power at every duration the ride is long enough for, and no
    /// duration longer than the ride.
    #[test]
    fn data_15_a_constant_power_ride_holds_its_power_at_every_duration() {
        let curve = curve_of_hz_ride(&[200; 120]);
        assert_eq!(
            curve,
            vec![
                (1, 200),
                (5, 200),
                (10, 200),
                (20, 200),
                (30, 200),
                (60, 200),
                (120, 200)
            ],
            "120 s at 200 W: every standard duration up to 2 min, none longer"
        );
    }

    /// DATA-15: the best effort of a duration is the highest average over a
    /// window of that duration — a 10 s burst of 400 W inside 100 W riding
    /// shows at 1 s … 10 s and dilutes as the window grows.
    #[test]
    fn data_15_the_best_effort_is_the_highest_average_over_its_window() {
        let mut powers = vec![100u16; 60];
        for second in powers.iter_mut().take(35).skip(25) {
            *second = 400;
        }
        let curve = curve_of_hz_ride(&powers);
        assert_eq!(
            curve,
            vec![
                (1, 400),
                (5, 400),
                (10, 400),
                // 10 s at 400 W + 10 s at 100 W over 20 s = 250 W.
                (20, 250),
                // 10 s at 400 W + 20 s at 100 W over 30 s = 200 W.
                (30, 200),
                // 10 s at 400 W + 50 s at 100 W over 60 s = 150 W.
                (60, 150),
            ]
        );
    }

    /// DATA-15 gap rule: a silence longer than the gap horizon is a hole and
    /// no window extends across it — a duration the continuous stretches do
    /// not hold is not reported, though the ride itself is long enough.
    #[test]
    fn data_15_a_gap_never_extends_a_window() {
        // 0 … 19 s at 300 W, a 20 s silence, 40 … 59 s at 100 W: 60 s of ride
        // in two stretches of 21 s and 20 s.
        let mut samples = hz_ride(&[300; 20]);
        samples.extend((40..60).map(|second| power_sample(second as u64 + 1, second * 1_000, 100)));
        let curve = curve_at_pairs(&samples, 60_000);
        assert_eq!(
            curve,
            vec![(1, 300), (5, 300), (10, 300), (20, 300)],
            "the 20 s window stays inside the first stretch; 30 s and 60 s \
             have no gap-free window and are not reported"
        );
        assert!(
            curve.iter().all(|(duration_s, _)| *duration_s <= 20),
            "a window never spans the gap: a 30 s effort would need the held \
             values across the 20 s silence"
        );
    }

    /// DATA-15 gap rule: the sample before a silence is trusted only up to
    /// the gap horizon (2 s), never up to the next sample or the ride's end.
    #[test]
    fn data_15_one_power_sample_is_trusted_no_longer_than_the_gap_horizon() {
        let samples = vec![power_sample(1, 0, 500)];
        let curve = curve_at_pairs(&samples, 60_000);
        assert_eq!(
            curve,
            vec![(1, 500)],
            "one sample covers 2 s of the horizon, so only the 1 s effort is \
             real — holding it for 60 s would fabricate the ride"
        );
    }

    /// DATA-15 coverage: a source slower than 1 Hz stays continuous while its
    /// spacing fits the gap horizon (sample spacing > 1 s).
    #[test]
    fn data_15_sample_spacing_more_than_one_second_stays_continuous() {
        // Every 2 s, 200 W, for 60 s: the whole ride is one stretch.
        let samples: Vec<Sample> = (0..30)
            .map(|index| power_sample(index as u64 + 1, index * 2_000, 200))
            .collect();
        assert_eq!(
            curve_at_pairs(&samples, 60_000),
            vec![
                (1, 200),
                (5, 200),
                (10, 200),
                (20, 200),
                (30, 200),
                (60, 200)
            ],
            "2 s spacing is within the 2 s horizon: one continuous series"
        );

        // 2 s spacing with alternating values: the average is time-weighted,
        // not the mean of the samples' count.
        let samples: Vec<Sample> = [(0i64, 100u16), (2_000, 300), (4_000, 100), (6_000, 300)]
            .into_iter()
            .enumerate()
            .map(|(index, (t_ms, power_w))| power_sample(index as u64 + 1, t_ms, power_w))
            .collect();
        assert_eq!(
            curve_at_pairs(&samples, 8_000),
            vec![(1, 300), (5, 220)],
            "a 1 s window sits on the 300 W sample; the best 5 s window runs \
             from 3 s to 8 s — 1 s at 300 W + 2 s at 100 W + 2 s at 300 W = \
             220 W, a time-weighted mean"
        );
    }

    /// DATA-15 coverage: spacing beyond the gap horizon leaves holes, so the
    /// series falls apart into stretches no longer than the horizon.
    #[test]
    fn data_15_samples_spaced_beyond_the_gap_horizon_leave_holes() {
        let samples: Vec<Sample> = (0..4)
            .map(|index| power_sample(index as u64 + 1, index * 3_000, 200))
            .collect();
        assert_eq!(
            curve_at_pairs(&samples, 12_000),
            vec![(1, 200)],
            "3 s apart is past the 2 s horizon: 2 s stretches, holes between \
             them — no 5 s window exists"
        );
    }

    /// DATA-15: a duration longer than the ride is never reported, and a
    /// sample at or past the ride's end covers no ride time.
    #[test]
    fn data_15_a_duration_longer_than_the_ride_is_not_reported() {
        let mut samples = hz_ride(&[250; 12]);
        samples.push(power_sample(99, 12_000, 900));
        assert_eq!(
            curve_at_pairs(&samples, 12_000),
            vec![(1, 250), (5, 250), (10, 250)],
            "a 12 s ride reports 1 s, 5 s and 10 s only; the sample at the \
             ride's end covers no time"
        );
    }

    /// DATA-15: a ride without a power source has no curve — an empty list,
    /// never a zero point.
    #[test]
    fn data_15_a_ride_without_power_has_no_curve_and_never_a_zero_point() {
        let heart_rate: Vec<Sample> = (0..60)
            .map(|second| heart_rate_sample(second as u64 + 1, second * 1_000))
            .collect();
        assert!(power_curve(&heart_rate, 60_000).is_empty());
        assert!(power_curve(&[], 60_000).is_empty());
        assert!(
            power_curve(&hz_ride(&[200; 30]), 0).is_empty(),
            "a ride with no duration has no window"
        );
    }
}

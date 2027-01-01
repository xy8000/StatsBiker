//! The power curve: the single-ride best-effort (mean-max) average power the
//! ride sustained over the standard durations (DATA-15, issue 551) and the
//! all-workouts **Max** curve ([`max_power_curve`], DATA-15, issue 788).
//!
//! ANA-01 (a mean-max power curve for a whole date range) was withdrawn on
//! 2026-12-07 with CAP-05. The Max curve is a different figure: a fixed
//! all-time best per duration over the finished rides of one store, recomputed
//! on read — never a date-range analysis and never stored (DATA-06).
//!
//! # Rules this module fixes
//!
//! * **Durations.** The 23 log-spaced durations 1 s to 6 h
//!   ([`POWER_CURVE_DURATIONS_S`]: the 1-2-3-5 ladder up to one minute —
//!   1, 2, 3, 5, 10, 20, 30, 50, 60 s — and then whole-minute steps in the
//!   same density — 2, 3, 5, 10, 20, 30, 50, 60, 90, 120, 180, 240, 300,
//!   360 min), reported in ascending order. A duration longer than the ride
//!   is never reported. **The ride's own length
//!   is the final duration** when it is not on the ladder (capped at 6 h;
//!   its best effort is the whole-ride mean), so the curve always reaches the
//!   ride's end — a 29:52 ride ends at 29:52, not at 20 min. A ride shorter
//!   than 1 s has no duration and no curve point.
//! * **Power series.** The stored power samples as recorded (DATA-01): one
//!   value per distinct ride-relative time, the later stored sample winning
//!   (the same merge the ride graph does). Samples carrying no power are
//!   skipped; a ride that recorded no power at all has **no curve** — an
//!   empty list, never a zero point.
//! * **Coverage.** One power reading stands for the ride time up to the next
//!   power sample, the last one up to the ride's end — but never longer than
//!   the gap horizon [`POWER_CURVE_GAP_HORIZON_MS`] (2 s, twice the 1 Hz
//!   sample period, the same freshness horizon the ride graph uses, DEV-06's
//!   gap threshold). A source slower than 1 Hz is covered as long as its
//!   sample spacing stays within that horizon (the test for sample spacing
//!   > 1 s).
//! * **Gap rule.** Every other millisecond of the ride `[0, duration_ms)` —
//!   before the first reading, inside a silence longer than the gap horizon,
//!   after the last reading's covered horizon — weighs **0 W**. A window of a
//!   standard duration slides over the whole ride, so a gap dilutes it like a
//!   rest would; no duration is dropped because of a gap, and the curve
//!   covers `min(ride length, 6 h)`.
//! * **Average.** The half-up mean of the window, `Σ power × Δt / Δ` over
//!   the window's full length with its zeros included — the same rounding
//!   the summary's averages use ([`crate::summary`]). The *raw best* of a
//!   duration is the highest such mean over every window of that length the
//!   ride holds.
//! * **Monotonic envelope.** The *reported* point of a duration is the lower
//!   of its raw best mean and the reported point of the next shorter
//!   standard duration, so the emitted curve never rises with duration
//!   (DATA-15, issue 700). Only a pair of consecutive standard durations
//!   where the longer is not a whole multiple of the shorter (e.g. 20 s→30 s,
//!   2 min→5 min, 45 min→60 min, 3 h→4 h) can have a raw rise — between whole
//!   multiples the raw mean cannot rise — and that rise is never displayed.
//!   Every reported value is a power the ride sustained for at least that
//!   duration: the cap only understates, never overstates.

use std::collections::BTreeMap;

use crate::ride::Sample;
use crate::workout::Watt;

/// The standard durations of the power curve, seconds: the 23 durations in
/// the 1-2-3-5 log step — 1, 2, 3, 5, 10, 20, 30, 50, 60 s up to one minute,
/// then whole-minute steps 2, 3, 5, 10, 20, 30, 50, 60, 90, 120, 180, 240,
/// 300, 360 min up to the 6 h cap (DATA-15; the operator's answer of
/// 2026-12-29: best-effort, mean-max over these, log duration axis; dense
/// ladder and 6 h cap from issue 788, operator clarification 2027-01-01).
pub const POWER_CURVE_DURATIONS_S: [u32; 23] = [
    1, 2, 3, 5, 10, 20, 30, 50, 60, 120, 180, 300, 600, 1_200, 1_800, 3_000, 3_600, 5_400, 7_200,
    10_800, 14_400, 18_000, 21_600,
];

/// How long one power reading stands, ms: twice the 1 Hz sample period (the
/// same freshness horizon the ride graph uses, DEV-06's twice-the-expected-
/// period gap rule). Covered time carries the reading's power; every other
/// millisecond of the ride weighs 0 W. The horizon bounds sample coverage
/// only — it never ends a window (DATA-15).
pub const POWER_CURVE_GAP_HORIZON_MS: i64 = 2_000;

/// One point of the ride's power curve (DATA-15): the best average power the
/// ride sustained for [`duration_s`](Self::duration_s) seconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerCurvePoint {
    /// The effort's duration, seconds — one of [`POWER_CURVE_DURATIONS_S`].
    pub duration_s: u32,
    /// The best average power over a window of that duration, watts.
    pub best_power_w: Watt,
}

/// The single-ride best-effort (mean-max) power curve over the stored power
/// samples (DATA-15, issue 551).
///
/// `duration_ms` is the ride's duration (its end marker, the same duration
/// the summary uses); `samples` is the ride's raw stored series, not the
/// decimated graph. Covers every ladder duration up to `min(duration_ms, 6 h)`
/// with gap time weighing 0 W, plus the ride's own length as the final point
/// when it is not on the ladder (whole-ride mean, capped at 6 h). Empty when
/// the ride recorded no power at all — never a zero point.
pub fn power_curve(samples: &[Sample], duration_ms: i64) -> Vec<PowerCurvePoint> {
    let Some(timeline) = power_timeline(samples, duration_ms) else {
        return Vec::new();
    };
    let mut curve = Vec::new();
    let mut previous: Option<u16> = None;
    for duration_s in POWER_CURVE_DURATIONS_S {
        let length_ms = i64::from(duration_s) * 1_000;
        if length_ms > duration_ms {
            continue;
        }
        push_curve_point(&mut curve, &mut previous, &timeline, duration_s, length_ms);
    }
    // DATA-15 (operator ask 788): the ride's own length is the final duration
    // when it is not on the ladder (capped at 6 h, where the ladder already
    // ends), so the curve reaches the ride's end; its best effort is the
    // whole-ride mean and the monotone envelope applies as everywhere.
    let ride_end_s = u32::try_from(duration_ms / 1_000).unwrap_or(u32::MAX);
    let max_duration_s = POWER_CURVE_DURATIONS_S[POWER_CURVE_DURATIONS_S.len() - 1];
    if ride_end_s >= 1
        && ride_end_s <= max_duration_s
        && !POWER_CURVE_DURATIONS_S.contains(&ride_end_s)
    {
        push_curve_point(
            &mut curve,
            &mut previous,
            &timeline,
            ride_end_s,
            duration_ms,
        );
    }
    curve
}

/// Append one curve point for `length_ms`: the best window's half-up mean,
/// capped by the previous reported point (the monotone envelope, DATA-15
/// issue 700 — round first, clamp after, so the emitted curve never rises).
fn push_curve_point(
    curve: &mut Vec<PowerCurvePoint>,
    previous: &mut Option<u16>,
    timeline: &PowerTimeline,
    duration_s: u32,
    length_ms: i64,
) {
    let best_watt_ms = timeline.best_window(length_ms);
    // Half-up mean over the window's length, the summary's rounding.
    let length_ms = u64::try_from(length_ms).unwrap_or(u64::MAX);
    let raw_watts = (best_watt_ms + length_ms / 2) / length_ms;
    let raw_watts = u16::try_from(raw_watts).unwrap_or(u16::MAX);
    let watts = previous.map_or(raw_watts, |prev| raw_watts.min(prev));
    *previous = Some(watts);
    curve.push(PowerCurvePoint {
        duration_s,
        best_power_w: Watt::saturating(watts),
    });
}

/// The all-workouts Max curve (DATA-15, issue 788): the pointwise maximum of
/// the given single-ride curves over the shared duration ladder — for every
/// duration the highest best-effort power any counted ride sustained for it.
///
/// The result is in ascending duration order and has no point for a duration
/// no ride reported (it ends at the longest ride's last duration, never past
/// 6 h). Empty input, or curves that are all empty, gives an empty list. The
/// result is non-increasing by construction: every ride's curve is, and the
/// maximum of non-increasing series over nested duration sets is.
pub fn max_power_curve(curves: &[Vec<PowerCurvePoint>]) -> Vec<PowerCurvePoint> {
    let mut best: BTreeMap<u32, u16> = BTreeMap::new();
    for curve in curves {
        for point in curve {
            let watts = point.best_power_w.value();
            let entry = best.entry(point.duration_s).or_insert(watts);
            if watts > *entry {
                *entry = watts;
            }
        }
    }
    best.into_iter()
        .map(|(duration_s, best_power_w)| PowerCurvePoint {
            duration_s,
            best_power_w: Watt::saturating(best_power_w),
        })
        .collect()
}

/// The ride's whole timeline `[0, duration_ms)` as one contiguous power
/// series: covered segments carry the sample's power, every uncovered
/// millisecond (leading, inside a silence past the gap horizon, trailing)
/// carries 0 W. Segment `k` covers `[ends[k - 1], ends[k])` (from 0 for the
/// first) at `powers[k]` watts, so `ends` is strictly ascending and its last
/// value is the ride's duration.
struct PowerTimeline {
    ends: Vec<i64>,
    powers: Vec<u64>,
}

/// Build the ride's zero-filled power timeline (DATA-15).
///
/// One value per distinct time, the later stored sample winning (the graph's
/// own merge); each sample covers up to the next one, the last up to the
/// ride's end, and never longer than the gap horizon. Uncovered ride time
/// weighs 0 W. `None` when the ride has no duration or recorded no power
/// sample inside `[0, duration_ms)`.
fn power_timeline(samples: &[Sample], duration_ms: i64) -> Option<PowerTimeline> {
    if duration_ms <= 0 {
        return None;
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
    if series.is_empty() {
        return None;
    }
    let mut ends = Vec::new();
    let mut powers = Vec::new();
    let mut covered_until = 0i64;
    let mut samples_iter = series.iter().peekable();
    while let Some((&t_ms, &power)) = samples_iter.next() {
        if t_ms > covered_until {
            // Uncovered time before this reading (ride start or a silence).
            ends.push(t_ms);
            powers.push(0);
        }
        let horizon_end = t_ms.saturating_add(POWER_CURVE_GAP_HORIZON_MS);
        let next_ms = match samples_iter.peek() {
            Some(&(&next_ms, _)) => next_ms,
            None => duration_ms,
        };
        let end_ms = next_ms.min(horizon_end).min(duration_ms);
        ends.push(end_ms);
        powers.push(power);
        covered_until = end_ms;
    }
    if covered_until < duration_ms {
        // Uncovered time after the last reading's horizon.
        ends.push(duration_ms);
        powers.push(0);
    }
    Some(PowerTimeline { ends, powers })
}

impl PowerTimeline {
    /// The highest `Σ power × Δt` (W·ms) over every window of `length_ms`
    /// sliding across the whole ride; callers pass `length_ms <= duration_ms`.
    ///
    /// The window average of a piecewise-constant series is piecewise linear
    /// in the window's start, so its maximum sits on a boundary: either a
    /// window starting at a segment boundary or one ending at one.
    fn best_window(&self, length_ms: i64) -> u64 {
        let segments = self.powers.len();
        let mut boundaries = Vec::with_capacity(segments + 1);
        boundaries.push(0);
        boundaries.extend_from_slice(&self.ends);
        let last_start_ms = self.ends[segments - 1] - length_ms;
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
            if (0..=last_start_ms).contains(boundary) {
                candidates.push(*boundary);
            }
            let shifted = boundary - length_ms;
            if (0..=last_start_ms).contains(&shifted) {
                candidates.push(shifted);
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        candidates
            .iter()
            .map(|&start_ms| integral_to(start_ms + length_ms) - integral_to(start_ms))
            .max()
            .unwrap_or(0)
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

    /// The 23-duration ladder every expectation below re-derives against.
    #[test]
    fn data_15_the_ladder_is_the_1_2_3_5_steps_up_to_six_hours() {
        assert_eq!(
            POWER_CURVE_DURATIONS_S,
            [
                1, 2, 3, 5, 10, 20, 30, 50, 60, 120, 180, 300, 600, 1_200, 1_800, 3_000, 3_600,
                5_400, 7_200, 10_800, 14_400, 18_000, 21_600
            ],
            "the 1-2-3-5 ladder up to 60 s, then whole-minute steps to 6 h"
        );
        assert!(POWER_CURVE_DURATIONS_S.is_sorted());
        assert_eq!(
            POWER_CURVE_DURATIONS_S.len(),
            23,
            "9 second steps + 14 whole-minute steps (1 min is 60 s, once)"
        );
        assert!(
            POWER_CURVE_DURATIONS_S[..9]
                .iter()
                .eq(&[1, 2, 3, 5, 10, 20, 30, 50, 60]),
            "up to one minute the 1-2-3-5 second ladder, 60 s explicit"
        );
        assert!(
            POWER_CURVE_DURATIONS_S[9..]
                .iter()
                .all(|duration_s| duration_s % 60 == 0),
            "after 60 s only whole-minute points, no fractional minutes"
        );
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
                (2, 200),
                (3, 200),
                (5, 200),
                (10, 200),
                (20, 200),
                (30, 200),
                (50, 200),
                (60, 200),
                (120, 200)
            ],
            "120 s at 200 W: every ladder duration up to 2 min, none longer"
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
                (2, 400),
                (3, 400),
                (5, 400),
                (10, 400),
                // 10 s at 400 W + 10 s at 100 W over 20 s = 250 W.
                (20, 250),
                // 10 s at 400 W + 20 s at 100 W over 30 s = 200 W.
                (30, 200),
                // 10 s at 400 W + 40 s at 100 W over 50 s = 8 000 / 50 = 160 W.
                (50, 160),
                // 10 s at 400 W + 50 s at 100 W over 60 s = 150 W.
                (60, 150),
            ]
        );
    }

    /// DATA-15 gap rule: a silence beyond the gap horizon is not a hole that
    /// ends the curve — the gap time weighs 0 W inside every window, so the
    /// longer durations are diluted, never omitted.
    #[test]
    fn data_15_a_gap_weighs_zero_and_never_ends_the_curve() {
        // 0 … 19 s at 300 W (the last reading stands 2 s, so 21 s covered),
        // a silence, 40 … 59 s at 100 W: 60 s of ride, 21 s covered at 300 W,
        // 20 s at 100 W and 19 s at 0 W.
        let mut samples = hz_ride(&[300; 20]);
        samples.extend((40..60).map(|second| power_sample(second as u64 + 1, second * 1_000, 100)));
        let curve = curve_at_pairs(&samples, 60_000);
        assert_eq!(
            curve,
            vec![
                (1, 300),
                (2, 300),
                (3, 300),
                (5, 300),
                (10, 300),
                (20, 300),
                // 21 s at 300 W + 9 s at 0 W over 30 s = 210 W.
                (30, 210),
                // The best 50 s window starts at 0: 21 s at 300 W +
                // 10 s at 100 W + 19 s at 0 W = 7 300 W·s / 50 s = 146 W.
                (50, 146),
                // 21 s at 300 W + 20 s at 100 W + 19 s at 0 W over 60 s =
                // 8 300 W·s / 60 s = 138 W.
                (60, 138),
            ],
            "the ride keeps every ladder duration up to its length; the \
             silence dilutes the window instead of truncating the curve"
        );
    }

    /// DATA-15 coverage: one power reading stands for the gap horizon (2 s)
    /// and no longer; the rest of the ride weighs 0 W, and the curve still
    /// covers the ride's full length.
    #[test]
    fn data_15_one_power_sample_stands_only_for_the_gap_horizon() {
        let samples = vec![power_sample(1, 0, 500)];
        let curve = curve_at_pairs(&samples, 60_000);
        assert_eq!(
            curve,
            vec![
                (1, 500),
                (2, 500),
                // 2 s at 500 W = 1 000 W·s over each longer window.
                (3, 333),
                (5, 200),
                (10, 100),
                (20, 50),
                (30, 33),
                (50, 20),
                (60, 17),
            ],
            "the reading stands 2 s; the rest of the 60 s ride weighs 0 W — \
             the reading is never held longer than the horizon, and the \
             curve still reaches 60 s"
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
                (2, 200),
                (3, 200),
                (5, 200),
                (10, 200),
                (20, 200),
                (30, 200),
                (50, 200),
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
            vec![
                (1, 300),
                (2, 300),
                // The best 3 s window runs from 5 s to 8 s — 1 s at 100 W +
                // 2 s at 300 W = 700 W·s / 3 s = 233 W.
                (3, 233),
                // The best 5 s window runs from 3 s to 8 s — 1 s at 300 W +
                // 2 s at 100 W + 2 s at 300 W = 1 100 W·s / 5 s = 220 W.
                (5, 220),
                // The ride's own 8 s length closes the curve: the whole ride
                // weighs 2×100 + 2×300 + 2×100 + 2×300 = 1 600 W·s over 8 s =
                // 200 W, below the 5 s point (220 W).
                (8, 200)
            ],
            "a 1 s window sits on a 300 W sample; the longer windows are the \
             time-weighted mean of the segments they span, and the ride's own \
             8 s length is the final point"
        );
    }

    /// DATA-15 coverage: spacing beyond the gap horizon leaves uncovered
    /// time that weighs 0 W — the durations dilute, the curve still covers
    /// the ride.
    #[test]
    fn data_15_samples_spaced_beyond_the_gap_horizon_dilute_the_window() {
        let samples: Vec<Sample> = (0..4)
            .map(|index| power_sample(index as u64 + 1, index * 3_000, 200))
            .collect();
        assert_eq!(
            curve_at_pairs(&samples, 12_000),
            vec![
                (1, 200),
                (2, 200),
                // 2 s at 200 W over 3 s = 133 W.
                (3, 133),
                // Raw 4 s at 200 W over 5 s = 160 W and raw 7 s at 200 W
                // over 10 s = 140 W — both above the 3 s point, so the
                // monotone envelope caps them at 133 W.
                (5, 133),
                (10, 133),
                // The ride's own 12 s length: the whole-ride mean is 8 covered
                // seconds at 200 W / 12 s = 133 W (rounded), capped at the
                // 10 s point.
                (12, 133),
            ],
            "3 s apart is past the 2 s horizon: every sample stands 2 s and \
             the uncovered second weighs 0 W — longer windows are diluted and \
             capped by the envelope, not dropped; the ride's own length ends \
             the curve"
        );
    }

    /// DATA-15: the operator's symptom — a 50 min 1 Hz ride with a 4 s
    /// silence every 2 min carries a point for every ladder duration up to
    /// its length (50 min included), diluted by the silences, and none
    /// longer than the ride.
    #[test]
    fn data_15_a_ride_with_silences_covers_every_duration_up_to_its_length() {
        // 25 blocks of 120 s: 116 s at 200 W (1 Hz), 4 s silence.
        let mut samples = Vec::new();
        let mut seq = 0u64;
        for block in 0..25i64 {
            for second in 0..116i64 {
                seq += 1;
                samples.push(power_sample(seq, (block * 120 + second) * 1_000, 200));
            }
        }
        assert_eq!(
            curve_at_pairs(&samples, 3_000_000),
            vec![
                (1, 200),
                (2, 200),
                (3, 200),
                (5, 200),
                (10, 200),
                (20, 200),
                (30, 200),
                (50, 200),
                (60, 200),
                (120, 195),
                // Every longer raw best is 196–197 W (a rise over 2 min's
                // 195 W); the monotone envelope caps them at the 2 min point.
                (180, 195),
                (300, 195),
                (600, 195),
                (1_200, 195),
                (1_800, 195),
                // The 50 min ladder point is the ride's own length: whole-ride
                // mean 2 925 covered seconds at 200 W over 3 000 s = 195 W.
                (3_000, 195),
            ],
            "50 min ride with 4 s silences every 2 min: every ladder duration \
             up to its own 50 min length is reported, none longer"
        );
    }

    /// DATA-15 monotonic envelope: a genuine raw rise between two
    /// non-multiple ladder durations is capped at the next shorter point.
    /// The pattern is 1 Hz, 90 s at 300 W then 30 s at 150 W, repeating —
    /// 2 min 263 W, raw 3 min 275 W, raw 5 min 270 W, reported 263 W.
    #[test]
    fn data_15_a_non_multiple_rise_is_capped_to_the_previous_point() {
        let powers: Vec<u16> = (0..1_200)
            .map(|second| if second % 120 < 90 { 300 } else { 150 })
            .collect();
        assert_eq!(
            curve_of_hz_ride(&powers),
            vec![
                (1, 300),
                (2, 300),
                (3, 300),
                (5, 300),
                (10, 300),
                (20, 300),
                (30, 300),
                (50, 300),
                (60, 300),
                (120, 263),
                (180, 263),
                (300, 263),
                (600, 263),
                (1_200, 263),
            ],
            "a 90 s / 30 s interval ride rises raw at 2 min -> 3 min \
             (263 W -> 275 W) and 2 min -> 5 min (263 W -> 270 W); the \
             envelope reports 263 W at every longer duration"
        );
    }

    /// DATA-15 monotonic envelope: the zero-fill of the 2026-12-30 gap rule
    /// is itself a source of a raw rise — 1 Hz 250 W with a 4 s silence
    /// every 20 s gives 20 s 213 W and raw 30 s 225 W; the reported 30 s
    /// point is capped at 213 W.
    #[test]
    fn data_15_a_gap_rise_between_twenty_and_thirty_seconds_is_capped() {
        let samples: Vec<Sample> = (0..1_200)
            .filter(|second| second % 20 < 16)
            .enumerate()
            .map(|(seq, second)| power_sample(seq as u64 + 1, second * 1_000, 250))
            .collect();
        let curve = curve_at_pairs(&samples, 1_200_000);
        assert_eq!(
            curve,
            vec![
                (1, 250),
                (2, 250),
                (3, 250),
                (5, 250),
                (10, 250),
                (20, 213),
                (30, 213),
                (50, 213),
                (60, 213),
                (120, 213),
                (180, 213),
                (300, 213),
                (600, 213),
                (1_200, 213),
            ],
            "a 4 s silence every 20 s rises 20 s -> 30 s raw (213 W -> 225 W); \
             the envelope reports 213 W at both"
        );
    }

    /// DATA-15 monotonic envelope: over the whole emitted vector no point is
    /// higher than the point before it — for an interval ride, a ride with
    /// silences and a 5 min / 5 min block ride alike.
    #[test]
    fn data_15_the_curve_never_rises_with_duration() {
        let assert_non_increasing = |powers: &[u16], label: &str| {
            let curve = curve_of_hz_ride(powers);
            assert!(!curve.is_empty(), "{label}: the ride reports a curve");
            for pair in curve.windows(2) {
                assert!(
                    pair[1].1 <= pair[0].1,
                    "{label}: {} s at {} W rises above {} s at {} W",
                    pair[1].0,
                    pair[1].1,
                    pair[0].0,
                    pair[0].1
                );
            }
        };

        // 90 s at 300 W + 30 s at 150 W, 20 min.
        let intervals: Vec<u16> = (0..1_200)
            .map(|second| if second % 120 < 90 { 300 } else { 150 })
            .collect();
        assert_non_increasing(&intervals, "interval ride");

        // 5 min at 325 W + 5 min at 162 W, 60 min (the canonical single-ride
        // counter-example: raw 30 min 244 W, raw 45 min 253 W).
        let blocks: Vec<u16> = (0..3_600)
            .map(|second| if second % 600 < 300 { 325 } else { 162 })
            .collect();
        assert_non_increasing(&blocks, "5 min block ride");

        // A ride with a 4 s silence every 20 s is checked on its own sample
        // series (a silence is a missing sample, not a zero sample).
        let samples: Vec<Sample> = (0..1_200)
            .filter(|second| second % 20 < 16)
            .enumerate()
            .map(|(seq, second)| power_sample(seq as u64 + 1, second * 1_000, 250))
            .collect();
        let curve = curve_at_pairs(&samples, 1_200_000);
        assert!(!curve.is_empty());
        for pair in curve.windows(2) {
            assert!(
                pair[1].1 <= pair[0].1,
                "silences: {} s at {} W rises above {} s at {} W",
                pair[1].0,
                pair[1].1,
                pair[0].0,
                pair[0].1
            );
        }
    }

    /// DATA-15 gap rule: uncovered time before the first reading and after
    /// the last reading's horizon also weighs 0 W — the curve starts at the
    /// ride's start and reaches its end.
    #[test]
    fn data_15_leading_and_trailing_silence_weigh_zero() {
        // A 10 s ride with one 500 W reading at 2 s: 0 … 2 s and 4 … 10 s are
        // uncovered.
        let samples = vec![power_sample(1, 2_000, 500)];
        assert_eq!(
            curve_at_pairs(&samples, 10_000),
            vec![
                (1, 500),
                (2, 500),
                // 2 s at 500 W over 3 s = 333 W.
                (3, 333),
                (5, 200),
                (10, 100)
            ],
            "the single reading stands 2 s; the 10 s ride's leading and \
             trailing silence weigh 0 W, so every ladder duration is reported"
        );
    }

    /// DATA-15: a duration longer than the ride is never reported, the ride's
    /// own length closes the curve, and a sample at or past the ride's end
    /// covers no ride time.
    #[test]
    fn data_15_a_duration_longer_than_the_ride_is_not_reported() {
        let mut samples = hz_ride(&[250; 12]);
        samples.push(power_sample(99, 12_000, 900));
        assert_eq!(
            curve_at_pairs(&samples, 12_000),
            vec![(1, 250), (2, 250), (3, 250), (5, 250), (10, 250), (12, 250)],
            "a 12 s ride reports 1, 2, 3, 5 and 10 s plus its own 12 s length \
             as the last point; the sample at the ride's end covers no time"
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

    /// DATA-15: the ladder is capped at 6 h — a ride longer than six hours
    /// ends its curve at 21 600 s and never reports a longer duration.
    #[test]
    fn data_15_a_ride_longer_than_six_hours_ends_at_six_hours() {
        // 7 h at 200 W (2 s spacing keeps the sample count small; the
        // spacing is within the gap horizon, so the whole ride is covered).
        let samples: Vec<Sample> = (0..12_600)
            .map(|index| power_sample(index as u64 + 1, index * 2_000, 200))
            .collect();
        let curve = curve_at_pairs(&samples, 7 * 3_600 * 1_000);
        assert_eq!(
            curve.len(),
            POWER_CURVE_DURATIONS_S.len(),
            "every one of the 23 ladder durations is reported"
        );
        assert_eq!(
            curve.last(),
            Some(&(21_600, 200)),
            "the curve ends at 6 h, never at the ride's 7 h length"
        );
        assert!(
            curve.iter().all(|&(_, power_w)| power_w == 200),
            "a constant 200 W ride: every point is 200 W"
        );
    }

    /// DATA-15 (operator feedback #788): the ride's own length closes the
    /// curve when it is not on the ladder — a 29:52 ride ends at 29:52 with
    /// the whole-ride mean, so the span reaches the ride's end and the last
    /// point shows the ride's average even after the athlete rode down.
    #[test]
    fn data_15_the_rides_own_length_is_the_final_duration_when_not_on_the_ladder() {
        // 29:52 = 1 792 s: 1 000 s at 220 W, then 792 s at 140 W (rode down).
        let powers: Vec<u16> = (0..1_792u32)
            .map(|second| if second < 1_000 { 220 } else { 140 })
            .collect();
        let curve = curve_of_hz_ride(&powers);
        let durations: Vec<u32> = curve.iter().map(|&(duration_s, _)| duration_s).collect();
        assert_eq!(
            durations,
            vec![
                1, 2, 3, 5, 10, 20, 30, 50, 60, 120, 180, 300, 600, 1_200, 1_792
            ],
            "every ladder duration up to the ride's length (the 20 min \
            point, 1 200 s), then the ride's own 1 792 s (29:52) as the final \
            point — 30 min (1 800 s) is longer than the ride"
        );
        let whole_ride_mean = (u32::from(1_000u16) * 220 + u32::from(792u16) * 140 + 896) / 1_792;
        let whole_ride_mean = u16::try_from(whole_ride_mean).unwrap();
        assert_eq!(
            curve.last(),
            Some(&(1_792, whole_ride_mean)),
            "the last point is the whole-ride mean, half-up ((1 000×220 + \
             792×140) W·s / 1 792 s = 185 W), below the 20 min best effort \
             (207 W) — the curve reaches the ride's end"
        );
        assert_eq!(
            curve.iter().find(|&&(duration_s, _)| duration_s == 600),
            Some(&(600, 220)),
            "durations inside the 220 W stretch keep 220 W"
        );
        assert_eq!(
            curve.iter().find(|&&(duration_s, _)| duration_s == 1_200),
            Some(&(1_200, 207)),
            "the 20 min best window mixes 1 000 s at 220 W with 200 s at 140 W"
        );
        assert!(
            curve.windows(2).all(|pair| pair[1].1 <= pair[0].1),
            "the envelope still holds over the appended ride-length point"
        );

        // A ride whose own length is on the ladder gets no duplicate point.
        assert_eq!(
            curve_of_hz_ride(&[200; 10]).last(),
            Some(&(10, 200)),
            "a 10 s ride ends at the 10 s ladder point, appended once"
        );
    }

    /// DATA-15: a ride shorter than the smallest ladder duration (1 s) has no
    /// curve point — no zero-duration point is invented.
    #[test]
    fn data_15_a_sub_second_ride_has_no_curve_point() {
        let samples = vec![power_sample(1, 0, 400)];
        assert!(
            power_curve(&samples, 500).is_empty(),
            "a 500 ms ride has no duration on the 1 s ladder"
        );
    }

    fn point(duration_s: u32, best_power_w: u16) -> PowerCurvePoint {
        PowerCurvePoint {
            duration_s,
            best_power_w: watts(best_power_w),
        }
    }

    /// DATA-15 (issue 788): an empty set of curves — no counted ride holds
    /// power — answers an empty Max curve, never a zero point.
    #[test]
    fn max_power_curve_of_no_curves_is_empty() {
        assert!(max_power_curve(&[]).is_empty());
        assert!(
            max_power_curve(&[Vec::new(), Vec::new()]).is_empty(),
            "curves that are all empty contribute nothing"
        );
    }

    /// DATA-15: one counted ride's Max curve is that ride's own curve.
    #[test]
    fn max_power_curve_of_one_ride_is_that_ride_s_curve() {
        let curve = vec![point(1, 400), point(5, 320), point(60, 210)];
        assert_eq!(max_power_curve(std::slice::from_ref(&curve)), curve);
    }

    /// DATA-15: over several rides the Max is the pointwise maximum per
    /// duration — the longer ride owns the tail, a shorter ride contributes
    /// nothing past its length, an empty curve contributes nothing, and the
    /// result is ascending and non-increasing.
    #[test]
    fn max_power_curve_of_several_rides_is_the_pointwise_maximum() {
        let short = vec![point(1, 500), point(5, 360), point(60, 240)];
        // The ride with no curve: a ride without power.
        let no_power: Vec<PowerCurvePoint> = Vec::new();
        // A longer ride: lower sprint, higher endurance, tail up to 2 min.
        let long = vec![
            point(1, 420),
            point(5, 400),
            point(60, 260),
            point(300, 250),
            point(7_200, 180),
        ];
        assert_eq!(
            max_power_curve(&[short, no_power, long]),
            vec![
                point(1, 500),
                point(5, 400),
                point(60, 260),
                // Only the long ride reports 5 min and 2 h.
                point(300, 250),
                point(7_200, 180),
            ],
            "pointwise maximum per duration, ascending, the shorter ride \
             contributing nothing past its 60 s length"
        );
        let mixed = max_power_curve(&[
            vec![point(1, 100), point(300, 90), point(7_200, 80)],
            vec![point(1, 200), point(60, 150)],
        ]);
        let durations: Vec<u32> = mixed.iter().map(|point| point.duration_s).collect();
        assert!(durations.is_sorted(), "ascending duration order");
        assert!(
            mixed
                .windows(2)
                .all(|pair| pair[1].best_power_w <= pair[0].best_power_w),
            "non-increasing by construction"
        );
        // A ride's own length (not on the ladder) takes part like any other
        // duration: the Max carries it when no other ride beats it.
        assert_eq!(
            max_power_curve(&[vec![point(8, 260)], vec![point(10, 240)]]),
            vec![point(8, 260), point(10, 240)],
            "an off-ladder ride length is kept in ascending order"
        );
    }
}

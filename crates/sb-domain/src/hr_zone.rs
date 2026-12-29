//! Heart-rate zones derived from the athlete's maximum heart rate (ANA-12,
//! BE-30) and the per-ride time in each band (Q35 = b).
//!
//! **The five bands.** ANA-12 fixes the heart-rate model: five bands at
//! **50–60 / 60–70 / 70–80 / 80–90 / 90–100 %** of the athlete's maximum
//! heart rate, always from max HR and never from FTP or from a ride. The
//! bands use the neutral HR-band chips and never share the power-zone palette
//! (`crate::zone`). Each band starts where the previous ends and the top band
//! ends at max HR:
//!
//! | Band | `% max HR` | At 185 bpm | At 200 bpm |
//! |------|------------|------------|------------|
//! | 1    | 50–60      | 93–111     | 100–120    |
//! | 2    | 60–70      | 111–130    | 120–140    |
//! | 3    | 70–80      | 130–148    | 140–160    |
//! | 4    | 80–90      | 148–167    | 160–180    |
//! | 5    | 90–100     | 167–185    | 180–200    |
//!
//! **Boundary arithmetic** rounds **half up** on every percent edge —
//! `(max_hr × percent + 50) / 100` in integer arithmetic, the same rule as
//! `% FTP` target resolution (`crate::workout::Target::resolve`) — so 50 % of
//! 185 bpm is 92.5 → **93**, 70 % is 129.5 → **130** and 90 % is 166.5 →
//! **167**. The six edges are computed once and shared by adjacent bands, so
//! band *n*'s `high_bpm` is always band *n + 1*'s `low_bpm` and the top
//! band's `high_bpm` is the stored max HR itself. There is no second table.
//!
//! **Max HR has no default** (ANA-12): it is an athlete value like FTP, typed
//! or stepped as `measured`, or derived from the age behind the explicit
//! `Estimate from age` action as `220 − age` and stored as `estimated` — never
//! as a measurement. `MaxHr` validates `1…=255` bpm; no `Default` exists on
//! `MaxHr` or `MaxHrSource`. The age range for the estimate is **20…=90**
//! years: the requirement names only the formula, and outside that range
//! `220 − age` is physiologically meaningless, so [`estimate_max_hr`] refuses
//! it loudly rather than clamping it silently (BE-40 turns the refusal into a
//! non-retryable message).
//!
//! **Per-ride time in each band (Q35 = b).** [`hr_zone_times`] measures how
//! long the ride's **resolved** heart-rate series spent in each band against
//! the ride's own stored max HR. Each resolved sample owns the interval from
//! its timestamp to the next resolved sample's timestamp; the **last sample
//! owns nothing**. A **gap** — silence longer than twice the expected period
//! (`crate::gap::GAP_AFTER_MS`, ADR-0013 / NFR-06) — breaks the chain and its
//! interval contributes nothing; nothing is interpolated and no value is
//! invented. A value below the first band's lower edge (under 50 % of max
//! HR) lies in **no band**; a value at or above the top band's lower edge
//! counts in band 5, so a reading **above** the stored max HR counts in the
//! top band (90–100 % — an estimate may be beaten). A value exactly on a
//! shared boundary belongs to the **higher** band: band *n* owns
//! `[low_bpm, high_bpm)`, and the top band owns every value at or above its
//! `low_bpm`. The function is pure: it reads no clock, does no I/O and has no
//! dependency beyond the domain itself.

use crate::error::DomainError;
use crate::gap::GAP_AFTER_MS;
use crate::ride::Millis;

/// The five HR-zone bands of ANA-12, in order (band 1 = 50–60 %, band 5 =
/// 90–100 %).
pub const HR_ZONE_BAND_COUNT: usize = 5;

/// The six percent edges of the five bands: 50 / 60 / 70 / 80 / 90 / 100 % of
/// max HR. This is the one place the percent numbers live.
pub const HR_ZONE_PERCENT_EDGES: [u8; 6] = [50, 60, 70, 80, 90, 100];

/// The lowest accepted max HR, bpm (ANA-12: a max HR is at least 1 bpm).
pub const MAX_HR_MIN_BPM: u16 = 1;
/// The highest accepted max HR, bpm (ANA-12: `1…=255` bpm).
pub const MAX_HR_MAX_BPM: u16 = 255;

/// The youngest age accepted by [`estimate_max_hr`], years.
pub const MAX_HR_ESTIMATE_MIN_AGE: u8 = 20;
/// The oldest age accepted by [`estimate_max_hr`], years.
pub const MAX_HR_ESTIMATE_MAX_AGE: u8 = 90;

/// The typical deviation of the age estimate, in bpm: about **±10–12 bpm**
/// (ANA-12) — the two numbers the UI copy prints beside an `estimated` max HR.
pub const MAX_HR_TYPICAL_DEVIATION: (u8, u8) = (10, 12);

/// One of the five heart-rate bands of ANA-12: its index, its percent range
/// and the bpm edges it maps to for a given max HR.
///
/// Band *n* owns `[low_bpm, high_bpm)` in [`hr_zone_times`]; adjacent bands
/// share the edge (`band.high_bpm` of one is `band.low_bpm` of the next), and
/// the top band's `high_bpm` is the stored max HR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HrZoneBand {
    /// The band index `1` … `5` (50–60 % is 1, 90–100 % is 5).
    pub index: u8,
    /// The band's lower edge in percent of max HR (50, 60, 70, 80, 90).
    pub low_percent: u8,
    /// The band's upper edge in percent of max HR (60, 70, 80, 90, 100).
    pub high_percent: u8,
    /// The band's lower edge in bpm (rounded half up from `low_percent`).
    pub low_bpm: u16,
    /// The band's upper edge in bpm (rounded half up from `high_percent`;
    /// the stored max HR for the top band).
    pub high_bpm: u16,
}

/// The five heart-rate bands for the athlete's max HR, or `None` when max HR
/// is unset (`None`) or outside `1…=255` bpm — never a default band set and
/// never bands from nonsense (ANA-12).
///
/// Each band starts where the previous ends and the top band ends at max HR.
/// Edges round half up: at 185 bpm the bands are 93–111 / 111–130 /
/// 130–148 / 148–167 / 167–185.
pub fn hr_zones(max_hr: Option<u16>) -> Option<[HrZoneBand; HR_ZONE_BAND_COUNT]> {
    let max_hr = max_hr?;
    if !(MAX_HR_MIN_BPM..=MAX_HR_MAX_BPM).contains(&max_hr) {
        return None;
    }
    let mut edges = [0u16; 6];
    for (edge, &percent) in edges.iter_mut().zip(HR_ZONE_PERCENT_EDGES.iter()) {
        *edge = round_half_up_percent(max_hr, percent);
    }
    Some(std::array::from_fn(|i| HrZoneBand {
        index: (i + 1) as u8,
        low_percent: HR_ZONE_PERCENT_EDGES[i],
        high_percent: HR_ZONE_PERCENT_EDGES[i + 1],
        low_bpm: edges[i],
        high_bpm: edges[i + 1],
    }))
}

/// `max_hr × percent` rounded half up, in whole bpm — the one boundary
/// rounding rule of the HR-zone model (same half-up rule as `% FTP` targets).
fn round_half_up_percent(max_hr: u16, percent: u8) -> u16 {
    ((u32::from(max_hr) * u32::from(percent) + 50) / 100) as u16
}

/// Where the source of the stored max HR came from (ANA-12): typed or
/// stepped by the athlete (`measured`), or derived from the age behind
/// `Estimate from age` (`estimated`). Stored with the value and the wire
/// words are `measured` / `estimated`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaxHrSource {
    /// Entered or stepped by the athlete.
    Measured,
    /// Derived from the age with `220 − age`; an estimate, never a
    /// measurement.
    Estimated,
}

impl MaxHrSource {
    /// The stored and wire word of the source: `measured` or `estimated`.
    pub const fn word(self) -> &'static str {
        match self {
            MaxHrSource::Measured => "measured",
            MaxHrSource::Estimated => "estimated",
        }
    }

    /// The source a stored word names; `None` for anything else (a loud read
    /// error at the store, never a default).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "measured" => Some(MaxHrSource::Measured),
            "estimated" => Some(MaxHrSource::Estimated),
            _ => None,
        }
    }
}

impl std::fmt::Display for MaxHrSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.word())
    }
}

/// The athlete's max HR with where it came from (ANA-12, BE-30): `1…=255`
/// bpm and a [`MaxHrSource`]. There is no `Default` — max HR has no default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaxHr {
    bpm: u8,
    source: MaxHrSource,
}

impl MaxHr {
    /// Build a max HR from bpm and its source; anything outside `1…=255` bpm
    /// is refused with [`DomainError::MaxHrOutOfRange`].
    pub fn new(bpm: u16, source: MaxHrSource) -> Result<Self, DomainError> {
        if !(MAX_HR_MIN_BPM..=MAX_HR_MAX_BPM).contains(&bpm) {
            return Err(DomainError::MaxHrOutOfRange(bpm));
        }
        Ok(Self {
            bpm: bpm as u8,
            source,
        })
    }

    /// A measured max HR (`source = measured`).
    pub fn measured(bpm: u16) -> Result<Self, DomainError> {
        Self::new(bpm, MaxHrSource::Measured)
    }

    /// An estimated max HR (`source = estimated`).
    pub fn estimated(bpm: u16) -> Result<Self, DomainError> {
        Self::new(bpm, MaxHrSource::Estimated)
    }

    /// The value in bpm (`1…=255`).
    pub const fn bpm(self) -> u8 {
        self.bpm
    }

    /// Where the value came from.
    pub const fn source(self) -> MaxHrSource {
        self.source
    }

    /// The five HR bands for this max HR (never empty: the value is valid).
    pub fn zones(self) -> Option<[HrZoneBand; HR_ZONE_BAND_COUNT]> {
        hr_zones(Some(u16::from(self.bpm)))
    }
}

/// Estimate max HR from age with the `220 − age` formula of ANA-12, stored as
/// `estimated` — never as a measurement.
///
/// Age **20…=90** years is accepted; below 20 or above 90 the estimate is
/// refused with [`DomainError::MaxHrAgeOutOfRange`] instead of clamping a
/// meaningless value (the requirement names only the formula). Within the
/// range the result is always `130…=200` bpm, inside `1…=255`.
pub fn estimate_max_hr(age: u8) -> Result<MaxHr, DomainError> {
    if !(MAX_HR_ESTIMATE_MIN_AGE..=MAX_HR_ESTIMATE_MAX_AGE).contains(&age) {
        return Err(DomainError::MaxHrAgeOutOfRange(age));
    }
    MaxHr::new(u16::from(220u8 - age), MaxHrSource::Estimated)
}

/// One resolved heart-rate sample of a ride: its ride-relative arrival time
/// and the bpm as read (no interpolation, DATA-01 / ADR-0013).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HrSample {
    /// Ride-relative arrival time, from the ride clock.
    pub at: Millis,
    /// Heart rate in bpm as delivered by the resolved source.
    pub bpm: u8,
}

/// The time the ride's resolved HR series spent in one band (Q35 = b).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HrZoneTime {
    /// The band index `1` … `5` (matches [`HrZoneBand::index`]).
    pub index: u8,
    /// Time in the band, milliseconds; `0` when the ride carried no sample
    /// in it. Never includes a gap or an interpolated span.
    pub duration_ms: i64,
}

/// The time the ride's resolved heart-rate series spent in each of the five
/// bands (Q35 = b), against the ride's own max HR.
///
/// Each resolved sample owns the interval to the **next** resolved sample
/// (`next.at − cur.at`); the last sample owns nothing. An interval longer
/// than [`GAP_AFTER_MS`] (twice the expected 1 Hz period) is a gap of
/// ADR-0013 and contributes nothing; a zero or backwards interval likewise.
/// The interval's duration is credited to the band of the **earlier**
/// sample's value: a value below the first band's `low_bpm` (under 50 % of
/// max HR) is in no band, a value at or above the top band's `low_bpm` counts
/// in band 5 (so a value above the stored max HR counts in the top band).
///
/// The returned indices are the five bands' `index` values in order. Pure:
/// deterministic, no clock, no I/O.
pub fn hr_zone_times(
    hr_samples: &[HrSample],
    zones: &[HrZoneBand; HR_ZONE_BAND_COUNT],
) -> [HrZoneTime; HR_ZONE_BAND_COUNT] {
    let mut times: [HrZoneTime; HR_ZONE_BAND_COUNT] = std::array::from_fn(|i| HrZoneTime {
        index: zones[i].index,
        duration_ms: 0,
    });
    for pair in hr_samples.windows(2) {
        let (current, next) = (pair[0], pair[1]);
        let Some(elapsed_ms) = next.at.as_millis().checked_sub(current.at.as_millis()) else {
            continue;
        };
        // Zero or backwards time contributes nothing; silence past twice the
        // expected period is a gap (ADR-0013) and contributes nothing either.
        if elapsed_ms <= 0 || elapsed_ms > GAP_AFTER_MS {
            continue;
        }
        if let Some(slot) = band_index_for_bpm(zones, current.bpm) {
            times[slot].duration_ms += elapsed_ms;
        }
    }
    times
}

/// The per-mille share of each of the five HR bands (Q35 = b, issue 548):
/// the band's stored time as its share of the ride's **total** HR-zone time,
/// in band order (index 1 … 5). The ride detail's HR-zone block prints this
/// share and fills its share track from it, so the screen computes no share
/// itself (ADR-0006).
///
/// The shares use the same largest-remainder rule as the power zones
/// (`crate::summary::shares_permille`), so a non-empty distribution always
/// adds up to exactly **1 000** per-mille over the five bands and an empty
/// total (the ride spent no time in any band) gives five zeros — never a
/// division by zero or NaN. A negative stored duration counts as zero. Pure:
/// deterministic, no clock, no I/O.
pub fn hr_zone_shares_permille(
    durations_ms: &[i64; HR_ZONE_BAND_COUNT],
) -> [u32; HR_ZONE_BAND_COUNT] {
    let weights: [u64; HR_ZONE_BAND_COUNT] =
        std::array::from_fn(|i| u64::try_from(durations_ms[i].max(0)).unwrap_or(0));
    let total = weights.iter().copied().fold(0u64, u64::saturating_add);
    crate::summary::shares_permille(&weights, total)
}

/// The five band times for a ride's max HR, or an **empty** list when max HR
/// is unset (or outside `1…=255`) — a ride with no max HR has no HR-zone time
/// and the store writes no rows (Q35 = b, BE-39).
pub fn ride_hr_zone_times(hr_samples: &[HrSample], max_hr: Option<u16>) -> Vec<HrZoneTime> {
    match hr_zones(max_hr) {
        Some(zones) => hr_zone_times(hr_samples, &zones).to_vec(),
        None => Vec::new(),
    }
}

/// The band a bpm value falls in: the first band whose half-open interval
/// `[low_bpm, high_bpm)` contains it, the top band taking everything at or
/// above its `low_bpm` (including values above the stored max HR). Below the
/// first band's lower edge there is no band.
fn band_index_for_bpm(zones: &[HrZoneBand; HR_ZONE_BAND_COUNT], bpm: u8) -> Option<usize> {
    let bpm = u16::from(bpm);
    let top = HR_ZONE_BAND_COUNT - 1;
    zones.iter().enumerate().find_map(|(i, band)| {
        let in_band = bpm >= band.low_bpm && (i == top || bpm < band.high_bpm);
        in_band.then_some(i)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(at_ms: i64, bpm: u8) -> HrSample {
        HrSample {
            at: Millis::from_millis(at_ms),
            bpm,
        }
    }

    fn band(index: u8, low_pct: u8, high_pct: u8, low_bpm: u16, high_bpm: u16) -> HrZoneBand {
        HrZoneBand {
            index,
            low_percent: low_pct,
            high_percent: high_pct,
            low_bpm,
            high_bpm,
        }
    }

    #[test]
    fn the_design_example_at_185_bpm_maps_every_edge() {
        let zones = hr_zones(Some(185)).expect("185 bpm yields five bands");
        assert_eq!(
            zones,
            [
                band(1, 50, 60, 93, 111),
                band(2, 60, 70, 111, 130),
                band(3, 70, 80, 130, 148),
                band(4, 80, 90, 148, 167),
                band(5, 90, 100, 167, 185),
            ],
            "92.5 -> 93, 111, 129.5 -> 130, 148, 166.5 -> 167, 185"
        );
    }

    #[test]
    fn the_bands_at_200_bpm_are_exact_whole_percents() {
        let zones = hr_zones(Some(200)).expect("200 bpm yields five bands");
        assert_eq!(
            zones,
            [
                band(1, 50, 60, 100, 120),
                band(2, 60, 70, 120, 140),
                band(3, 70, 80, 140, 160),
                band(4, 80, 90, 160, 180),
                band(5, 90, 100, 180, 200),
            ]
        );
    }

    #[test]
    fn an_unset_or_out_of_range_max_hr_yields_no_bands_never_a_default() {
        assert_eq!(hr_zones(None), None);
        assert_eq!(hr_zones(Some(0)), None);
        assert_eq!(hr_zones(Some(256)), None);
        assert_eq!(hr_zones(Some(u16::MAX)), None);
        assert!(hr_zones(Some(MAX_HR_MIN_BPM)).is_some());
        assert!(hr_zones(Some(MAX_HR_MAX_BPM)).is_some());
    }

    #[test]
    fn boundaries_are_shared_and_the_top_band_ends_at_max_hr() {
        for max_hr in 1..=255u16 {
            let zones = hr_zones(Some(max_hr)).expect("valid max HR");
            assert_eq!(zones[0].low_bpm, round_half_up_percent(max_hr, 50));
            for i in 0..HR_ZONE_BAND_COUNT - 1 {
                assert_eq!(
                    zones[i].high_bpm,
                    zones[i + 1].low_bpm,
                    "band {} ends where band {} starts at {max_hr} bpm",
                    i + 1,
                    i + 2
                );
                assert!(zones[i].low_bpm <= zones[i].high_bpm);
            }
            assert_eq!(zones[4].high_bpm, max_hr, "top band ends at max HR");
            assert_eq!(zones[0].low_percent, 50);
            assert_eq!(zones[4].high_percent, 100);
            for (i, zone) in zones.iter().enumerate() {
                assert_eq!(zone.index, (i + 1) as u8);
                assert_eq!(zone.low_percent, HR_ZONE_PERCENT_EDGES[i]);
                assert_eq!(zone.high_percent, HR_ZONE_PERCENT_EDGES[i + 1]);
            }
        }
    }

    #[test]
    fn every_edge_rounds_half_up_the_same_way() {
        // 185: .5 edges round up; 183: .5 up and .4 down; 187: .5 up and .8 up.
        let cases: &[(u16, [u16; 6])] = &[
            (185, [93, 111, 130, 148, 167, 185]),
            (183, [92, 110, 128, 146, 165, 183]),
            (187, [94, 112, 131, 150, 168, 187]),
            (201, [101, 121, 141, 161, 181, 201]),
        ];
        for &(max_hr, expected) in cases {
            let zones = hr_zones(Some(max_hr)).unwrap();
            let got = [
                zones[0].low_bpm,
                zones[0].high_bpm,
                zones[1].high_bpm,
                zones[2].high_bpm,
                zones[3].high_bpm,
                zones[4].high_bpm,
            ];
            assert_eq!(got, expected, "{max_hr} bpm");
        }
        // The formula is the same half-up integer rule for every percent.
        assert_eq!(round_half_up_percent(185, 50), 93);
        assert_eq!(round_half_up_percent(185, 70), 130);
        assert_eq!(round_half_up_percent(185, 90), 167);
        assert_eq!(round_half_up_percent(183, 50), 92);
        assert_eq!(round_half_up_percent(200, 100), 200);
    }

    #[test]
    fn measured_and_estimated_round_trip_through_their_words() {
        assert_eq!(MaxHrSource::Measured.word(), "measured");
        assert_eq!(MaxHrSource::Estimated.word(), "estimated");
        assert_eq!(MaxHrSource::parse("measured"), Some(MaxHrSource::Measured));
        assert_eq!(
            MaxHrSource::parse("estimated"),
            Some(MaxHrSource::Estimated)
        );
        assert_eq!(MaxHrSource::parse(""), None);
        assert_eq!(MaxHrSource::parse("Measured"), None);
        assert_eq!(MaxHrSource::parse("auto"), None);
        assert_eq!(MaxHrSource::Measured.to_string(), "measured");
        assert_eq!(MaxHrSource::Estimated.to_string(), "estimated");
        for source in [MaxHrSource::Measured, MaxHrSource::Estimated] {
            assert_eq!(MaxHrSource::parse(source.word()), Some(source));
        }
    }

    #[test]
    fn max_hr_validates_one_to_255_bpm_and_carries_its_source() {
        let measured = MaxHr::measured(185).unwrap();
        assert_eq!(measured.bpm(), 185);
        assert_eq!(measured.source(), MaxHrSource::Measured);
        assert_eq!(measured, MaxHr::new(185, MaxHrSource::Measured).unwrap());

        let estimated = MaxHr::estimated(186).unwrap();
        assert_eq!(estimated.bpm(), 186);
        assert_eq!(estimated.source(), MaxHrSource::Estimated);

        assert_eq!(MaxHr::measured(1).unwrap().bpm(), 1);
        assert_eq!(MaxHr::measured(255).unwrap().bpm(), 255);

        assert_eq!(
            MaxHr::measured(0),
            Err(DomainError::MaxHrOutOfRange(0)),
            "no default and no zero max HR"
        );
        assert_eq!(MaxHr::measured(256), Err(DomainError::MaxHrOutOfRange(256)));
        assert_eq!(
            MaxHr::new(256, MaxHrSource::Estimated),
            Err(DomainError::MaxHrOutOfRange(256))
        );
        assert_eq!(
            MaxHr::new(u16::MAX, MaxHrSource::Measured),
            Err(DomainError::MaxHrOutOfRange(u16::MAX))
        );
    }

    #[test]
    fn a_max_hr_derives_the_same_zones_as_hr_zones() {
        let max_hr = MaxHr::measured(185).unwrap();
        assert_eq!(max_hr.zones(), hr_zones(Some(185)));
        assert_eq!(max_hr.zones().unwrap().len(), HR_ZONE_BAND_COUNT);
    }

    #[test]
    fn estimate_max_hr_34_is_186_estimated() {
        let estimated = estimate_max_hr(34).unwrap();
        assert_eq!(estimated.bpm(), 186);
        assert_eq!(estimated.source(), MaxHrSource::Estimated);
        assert_eq!(estimated, MaxHr::new(186, MaxHrSource::Estimated).unwrap());
        assert_eq!(estimated.zones(), hr_zones(Some(186)));
    }

    #[test]
    fn estimate_max_hr_uses_220_minus_age_over_the_whole_accepted_range() {
        for age in MAX_HR_ESTIMATE_MIN_AGE..=MAX_HR_ESTIMATE_MAX_AGE {
            let value = estimate_max_hr(age).unwrap();
            assert_eq!(value.bpm(), 220 - age, "age {age}");
            assert_eq!(value.source(), MaxHrSource::Estimated);
            assert!((130..=200).contains(&value.bpm()));
        }
        assert_eq!(estimate_max_hr(20).unwrap().bpm(), 200);
        assert_eq!(estimate_max_hr(90).unwrap().bpm(), 130);
    }

    #[test]
    fn estimate_max_hr_refuses_ages_outside_20_to_90() {
        for age in [0u8, 1, 19, 91, 120, 255] {
            assert_eq!(
                estimate_max_hr(age),
                Err(DomainError::MaxHrAgeOutOfRange(age)),
                "age {age}"
            );
        }
    }

    #[test]
    fn the_typical_deviation_is_the_ui_copy_pair() {
        assert_eq!(MAX_HR_TYPICAL_DEVIATION, (10, 12));
    }

    #[test]
    fn a_one_hz_series_covering_all_five_bands_sums_to_its_elapsed_time() {
        let zones = hr_zones(Some(185)).unwrap();
        // 1 Hz, one value per band in order; the last sample owns nothing.
        let samples = [
            sample(0, 100),     // band 1: 93–111
            sample(1_000, 120), // band 2: 111–130
            sample(2_000, 140), // band 3: 130–148
            sample(3_000, 155), // band 4: 148–167
            sample(4_000, 170), // band 5: 167+
            sample(5_000, 180), // owns nothing
        ];
        let times = hr_zone_times(&samples, &zones);
        assert_eq!(
            times,
            [
                HrZoneTime {
                    index: 1,
                    duration_ms: 1_000
                },
                HrZoneTime {
                    index: 2,
                    duration_ms: 1_000
                },
                HrZoneTime {
                    index: 3,
                    duration_ms: 1_000
                },
                HrZoneTime {
                    index: 4,
                    duration_ms: 1_000
                },
                HrZoneTime {
                    index: 5,
                    duration_ms: 1_000
                },
            ]
        );
        let total: i64 = times.iter().map(|time| time.duration_ms).sum();
        assert_eq!(total, 5_000, "elapsed time of the series");
    }

    #[test]
    fn a_longer_one_hz_series_sums_to_the_elapsed_time_and_keeps_band_totals() {
        let zones = hr_zones(Some(200)).unwrap();
        // 11 samples at 1 Hz -> 10 one-second intervals; last sample owns none.
        let bpms = [80u8, 105, 105, 125, 145, 145, 165, 165, 185, 185, 190];
        let samples: Vec<HrSample> = bpms
            .iter()
            .enumerate()
            .map(|(i, &bpm)| sample(i as i64 * 1_000, bpm))
            .collect();
        let times = hr_zone_times(&samples, &zones);
        // Index 0 is 80 bpm (below 100 = 50 %) -> no band.
        assert_eq!(
            times,
            [
                HrZoneTime {
                    index: 1,
                    duration_ms: 2_000
                },
                HrZoneTime {
                    index: 2,
                    duration_ms: 1_000
                },
                HrZoneTime {
                    index: 3,
                    duration_ms: 2_000
                },
                HrZoneTime {
                    index: 4,
                    duration_ms: 2_000
                },
                HrZoneTime {
                    index: 5,
                    duration_ms: 2_000
                },
            ]
        );
        let total: i64 = times.iter().map(|time| time.duration_ms).sum();
        assert_eq!(total, 9_000, "10 intervals minus the one below 50 %");
    }

    #[test]
    fn a_gap_breaks_the_chain_and_contributes_nothing() {
        let zones = hr_zones(Some(185)).unwrap();
        let samples = [
            sample(0, 100),
            sample(1_000, 100),
            // 5 s of silence: a gap of ADR-0013 from 1 000 ms to 6 000 ms.
            sample(6_000, 120),
            sample(7_000, 120),
        ];
        let times = hr_zone_times(&samples, &zones);
        assert_eq!(
            times,
            [
                HrZoneTime {
                    index: 1,
                    duration_ms: 1_000
                },
                HrZoneTime {
                    index: 2,
                    duration_ms: 1_000
                },
                HrZoneTime {
                    index: 3,
                    duration_ms: 0
                },
                HrZoneTime {
                    index: 4,
                    duration_ms: 0
                },
                HrZoneTime {
                    index: 5,
                    duration_ms: 0
                },
            ],
            "the 5 s gap contributes nothing, no interpolation"
        );
        let total: i64 = times.iter().map(|time| time.duration_ms).sum();
        assert_eq!(total, 2_000);
    }

    #[test]
    fn the_gap_threshold_is_twice_the_expected_period_inclusive() {
        let zones = hr_zones(Some(185)).unwrap();
        // Exactly twice the 1 Hz period is not a gap (ADR-0013): 2 s counts.
        let at_threshold = [sample(0, 100), sample(2_000, 100)];
        let times = hr_zone_times(&at_threshold, &zones);
        assert_eq!(times[0].duration_ms, 2_000);
        // One millisecond more declares the gap: nothing counts.
        let past_threshold = [sample(0, 100), sample(2_001, 100)];
        let times = hr_zone_times(&past_threshold, &zones);
        assert_eq!(times[0].duration_ms, 0);
    }

    #[test]
    fn a_value_above_max_hr_lands_in_band_5_and_below_50_percent_in_no_band() {
        let zones = hr_zones(Some(185)).unwrap();
        let above = [sample(0, 220), sample(1_000, 220)];
        let times = hr_zone_times(&above, &zones);
        assert_eq!(times[4].duration_ms, 1_000);
        assert_eq!(times[4].index, 5);
        assert_eq!(times[..4].iter().map(|t| t.duration_ms).sum::<i64>(), 0);

        // 92 bpm is below 50 % of 185 (92.5 -> 93): in no band.
        let below = [sample(0, 92), sample(1_000, 92)];
        let times = hr_zone_times(&below, &zones);
        assert!(times.iter().all(|time| time.duration_ms == 0));
    }

    #[test]
    fn every_band_edge_at_185_belongs_to_the_higher_band() {
        let zones = hr_zones(Some(185)).unwrap();
        // (bpm, expected zero-based band slot) — each edge value goes to the
        // higher band; 92 is below 50 % and in no band.
        let edges: &[(u8, usize)] = &[
            (93, 0),
            (110, 0),
            (111, 1),
            (129, 1),
            (130, 2),
            (147, 2),
            (148, 3),
            (166, 3),
            (167, 4),
            (185, 4),
            (186, 4),
            (92, 0),
        ];
        for &(bpm, slot) in edges {
            let samples = [sample(0, bpm), sample(1_000, bpm)];
            let times = hr_zone_times(&samples, &zones);
            let counted: Vec<usize> = times
                .iter()
                .enumerate()
                .filter(|(_, time)| time.duration_ms > 0)
                .map(|(i, _)| i)
                .collect();
            if bpm == 92 {
                assert!(counted.is_empty(), "92 bpm is in no band");
            } else {
                assert_eq!(counted, vec![slot], "{bpm} bpm -> band {}", slot + 1);
                assert_eq!(times[slot].duration_ms, 1_000);
            }
        }
    }

    #[test]
    fn the_last_sample_owns_nothing_and_a_lone_sample_yields_zeros() {
        let zones = hr_zones(Some(185)).unwrap();
        // Two samples 1 s apart: only the first owns an interval. If the last
        // owned one it would be band 5 forever, but the series ends there.
        let samples = [sample(0, 100), sample(1_000, 180)];
        let times = hr_zone_times(&samples, &zones);
        assert_eq!(times[0].duration_ms, 1_000);
        assert_eq!(times[4].duration_ms, 0);

        let lone = [sample(0, 170)];
        let times = hr_zone_times(&lone, &zones);
        assert!(times.iter().all(|time| time.duration_ms == 0));
        assert_eq!(
            times.iter().map(|time| time.index).collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5]
        );
    }

    #[test]
    fn empty_samples_yield_five_zero_bands_with_their_indices() {
        let zones = hr_zones(Some(185)).unwrap();
        let times = hr_zone_times(&[], &zones);
        assert_eq!(
            times,
            [
                HrZoneTime {
                    index: 1,
                    duration_ms: 0
                },
                HrZoneTime {
                    index: 2,
                    duration_ms: 0
                },
                HrZoneTime {
                    index: 3,
                    duration_ms: 0
                },
                HrZoneTime {
                    index: 4,
                    duration_ms: 0
                },
                HrZoneTime {
                    index: 5,
                    duration_ms: 0
                },
            ]
        );
    }

    #[test]
    fn zero_and_backwards_time_contribute_nothing() {
        let zones = hr_zones(Some(185)).unwrap();
        let same_time = [sample(1_000, 100), sample(1_000, 100)];
        let times = hr_zone_times(&same_time, &zones);
        assert!(times.iter().all(|time| time.duration_ms == 0));

        let backwards = [sample(2_000, 100), sample(1_000, 100)];
        let times = hr_zone_times(&backwards, &zones);
        assert!(times.iter().all(|time| time.duration_ms == 0));
    }

    #[test]
    fn no_max_hr_or_no_zones_yields_an_empty_result() {
        let samples = [sample(0, 100), sample(1_000, 120)];
        assert!(ride_hr_zone_times(&samples, None).is_empty());
        assert!(ride_hr_zone_times(&samples, Some(0)).is_empty());
        assert!(ride_hr_zone_times(&samples, Some(256)).is_empty());

        let zones = ride_hr_zone_times(&samples, Some(185));
        assert_eq!(zones.len(), HR_ZONE_BAND_COUNT);
        assert_eq!(
            zones[0],
            HrZoneTime {
                index: 1,
                duration_ms: 1_000
            }
        );
        // No samples at all, but max HR set: five zero rows (the store's job
        // is to skip them only when max HR is unset).
        let empty = ride_hr_zone_times(&[], Some(185));
        assert_eq!(empty.len(), HR_ZONE_BAND_COUNT);
        assert!(empty.iter().all(|time| time.duration_ms == 0));
    }

    #[test]
    fn ride_hr_zone_times_agrees_with_hr_zones_and_hr_zone_times() {
        let samples = [
            sample(0, 100),
            sample(1_000, 125),
            sample(2_000, 150),
            sample(3_000, 170),
        ];
        let zones = hr_zones(Some(185)).unwrap();
        assert_eq!(
            ride_hr_zone_times(&samples, Some(185)),
            hr_zone_times(&samples, &zones).to_vec()
        );
    }

    #[test]
    fn the_function_is_deterministic_and_reads_no_clock() {
        let zones = hr_zones(Some(185)).unwrap();
        let samples = [
            sample(0, 95),
            sample(1_000, 120),
            sample(2_000, 140),
            sample(3_000, 160),
            sample(4_000, 175),
        ];
        let first = hr_zone_times(&samples, &zones);
        let second = hr_zone_times(&samples, &zones);
        assert_eq!(first, second);
        // Same samples at a different absolute start give the same result:
        // only ride-relative differences enter.
        let shifted: Vec<HrSample> = samples
            .iter()
            .map(|s| sample(s.at.as_millis() + 100_000, s.bpm))
            .collect();
        assert_eq!(first, hr_zone_times(&shifted, &zones));
    }

    /// Q35 = b (issue 548): the ride detail's five-band HR-zone block
    /// carries a per-mille share per band so the screen computes no share
    /// itself (ADR-0006). The five shares of one distribution add up to
    /// exactly 1 000 — the same largest-remainder rule as the power zones.
    #[test]
    fn q35_b_the_hr_zone_shares_sum_to_1000() {
        // 02:00 / 05:00 / 07:00 / 04:00 / 01:00 = 19:00 (1 140 000 ms):
        // 105.26 / 263.16 / 368.42 / 210.53 / 52.63 → the two spare
        // per-mille (largest remainders: band 5 then band 4) bring the sum
        // to exactly 1 000.
        let durations = [120_000i64, 300_000, 420_000, 240_000, 60_000];
        let shares = hr_zone_shares_permille(&durations);
        assert_eq!(shares, [105, 263, 368, 211, 53]);
        assert_eq!(shares.iter().sum::<u32>(), 1_000);
    }

    /// Q35 = b: any non-empty distribution over the five bands adds up to
    /// exactly 1 000 per-mille, whatever its split — and a band that owns
    /// the whole time owns all 1 000.
    #[test]
    fn q35_b_every_non_empty_hr_distribution_sums_to_exactly_1000() {
        for unit_ms in [1i64, 3, 7, 333, 1_000, 59_999] {
            for split in 1..=HR_ZONE_BAND_COUNT {
                let durations = std::array::from_fn(|i| if i < split { unit_ms } else { 0 });
                let shares = hr_zone_shares_permille(&durations);
                assert_eq!(
                    shares.iter().sum::<u32>(),
                    1_000,
                    "{split} bands of {unit_ms} ms must still add up to 1 000"
                );
            }
        }
        let only_top = [0i64, 0, 0, 0, 42_000];
        assert_eq!(hr_zone_shares_permille(&only_top), [0, 0, 0, 0, 1_000]);
    }

    /// Q35 = b: a ride whose heart rate spent no time in any band has an
    /// empty total — five zero shares, never a division by zero or NaN; a
    /// negative stored duration counts as zero, not as a huge share.
    #[test]
    fn q35_b_an_empty_hr_total_gives_five_zero_shares() {
        let empty = [0i64; HR_ZONE_BAND_COUNT];
        assert_eq!(hr_zone_shares_permille(&empty), [0, 0, 0, 0, 0]);
        // The distribution of a ride whose HR series was empty is the same
        // five zero bands, so its shares are five zeros too.
        let zones = hr_zones(Some(185)).expect("185 bpm yields five bands");
        let times = hr_zone_times(&[], &zones);
        let durations: [i64; HR_ZONE_BAND_COUNT] = std::array::from_fn(|i| times[i].duration_ms);
        assert_eq!(hr_zone_shares_permille(&durations), [0, 0, 0, 0, 0]);
        let negative = [-5_000i64, 10_000, 0, 0, 0];
        assert_eq!(hr_zone_shares_permille(&negative), [0, 1_000, 0, 0, 0]);
    }
}

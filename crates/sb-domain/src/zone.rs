//! The seven power zones by `% FTP` (ANA-11, style guide §13) and the Sweet
//! Spot band.
//!
//! The zone model is fixed: seven zones, six continuous lower bounds in
//! `% FTP` — **56 / 76 / 91 / 106 / 121 / 151** — and a zone is the highest
//! bound at or below the value (below 56 % FTP is Z1). In continuous terms:
//!
//! | Zone | Name           | `% FTP`      | Per-mille     | Colour token |
//! |------|----------------|--------------|---------------|--------------|
//! | Z1   | Active recovery| < 56         | < 560         | `zone.1`     |
//! | Z2   | Endurance      | [56, 76)     | [560, 760)    | `zone.2`     |
//! | Z3   | Tempo          | [76, 91)     | [760, 910)    | `zone.3`     |
//! | Z4   | Threshold      | [91, 106)    | [910, 1060)   | `zone.4`     |
//! | Z5   | VO₂max         | [106, 121)   | [1060, 1210)  | `zone.5`     |
//! | Z6   | Anaerobic      | [121, 151)   | [1210, 1510)  | `zone.6`     |
//! | Z7   | Neuromuscular  | [151, ∞)     | [1510, ∞)     | `zone.7`     |
//!
//! This is the style guide §13 integer table (Z1 < 56, Z2 56–75, Z3 76–90,
//! Z4 91–105, Z5 106–120, Z6 121–150, Z7 > 150) expressed as continuous lower
//! bounds, so a fractional `% FTP` has one unambiguous zone and the integer
//! table is the special case at whole percents. The per-mille bounds are the
//! single source: `heightPermille = % FTP × 10`, so the six numbers live here
//! once and both entry points are computed from them.
//!
//! **Sweet Spot is a band, not an eighth zone** (§13 rule 1): 88–94 % FTP
//! inclusive, straddling the Z3/Z4 boundary at 91 % FTP. It overlays whichever
//! zone it crosses and is never substituted for one.
//!
//! Nothing here reads a clock or a file, and the crate stays dependency-free
//! beyond `thiserror` — this module adds no dependency at all.

use crate::workout::Watt;

/// The zone model stored with a ride (DATA-13): the model and its version
/// string, so a later boundary change never rewrites history.
pub const ZONE_MODEL: &str = "zone model Z1–Z7 v1";

/// The six continuous lower bounds of Z2 … Z7, per-mille of FTP
/// (56 / 76 / 91 / 106 / 121 / 151 % FTP). Z1 lies below the first.
///
/// This is the one place the boundary numbers live; [`zone_of_permille`] and
/// [`zone_of`] both read it.
pub const ZONE_LOWER_BOUNDS_PERMILLE: [u32; 6] = [560, 760, 910, 1_060, 1_210, 1_510];

/// The six continuous lower bounds of Z2 … Z7 in whole `% FTP`: the integer
/// rows style guide §13 prints (56 / 76 / 91 / 106 / 121 / 151), derived from
/// [`ZONE_LOWER_BOUNDS_PERMILLE`] — never a second table.
const ZONE_LOWER_BOUNDS_PERCENT: [u8; 6] = [
    (ZONE_LOWER_BOUNDS_PERMILLE[0] / 10) as u8,
    (ZONE_LOWER_BOUNDS_PERMILLE[1] / 10) as u8,
    (ZONE_LOWER_BOUNDS_PERMILLE[2] / 10) as u8,
    (ZONE_LOWER_BOUNDS_PERMILLE[3] / 10) as u8,
    (ZONE_LOWER_BOUNDS_PERMILLE[4] / 10) as u8,
    (ZONE_LOWER_BOUNDS_PERMILLE[5] / 10) as u8,
];

/// The lower bound of the Sweet Spot band, `% FTP` (88 % FTP).
pub const SWEET_SPOT_LOWER_PERCENT: f64 = permille_as_percent(SWEET_SPOT_LOWER_PERMILLE);
/// The upper bound of the Sweet Spot band, `% FTP` (94 % FTP), inclusive.
pub const SWEET_SPOT_UPPER_PERCENT: f64 = permille_as_percent(SWEET_SPOT_UPPER_PERMILLE);
/// The lower bound of the Sweet Spot band, per-mille of FTP (88 % FTP).
pub const SWEET_SPOT_LOWER_PERMILLE: u32 = 880;
/// The upper bound of the Sweet Spot band, per-mille of FTP (94 % FTP), inclusive.
pub const SWEET_SPOT_UPPER_PERMILLE: u32 = 940;
/// The band's name (style guide §13).
pub const SWEET_SPOT_NAME: &str = "Sweet Spot";
/// The band's on-screen label (§13 rule 2: every zone reading carries its
/// number and name, and the band is `SS 88–94 %`).
pub const SWEET_SPOT_LABEL: &str = "SS 88–94 %";
/// The band's colour token — the only token outside the Z1→Z7 ramp (§13).
pub const SWEET_SPOT_COLOUR_TOKEN: &str = "zone.ss";

/// `% FTP` from per-mille of FTP. Exact for every whole per-mille: a boundary
/// of 560 per-mille is 56.0, never 55.99999999999999.
const fn permille_as_percent(permille: u32) -> f64 {
    permille as f64 / 10.0
}

/// The seven fixed power zones of ANA-11, in order Z1 → Z7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Zone {
    Z1,
    Z2,
    Z3,
    Z4,
    Z5,
    Z6,
    Z7,
}

impl Zone {
    /// All seven zones in order Z1 → Z7.
    pub const ALL: [Zone; 7] = [
        Zone::Z1,
        Zone::Z2,
        Zone::Z3,
        Zone::Z4,
        Zone::Z5,
        Zone::Z6,
        Zone::Z7,
    ];

    /// The zone word `z1` … `z7` (ANA-11), the wire value of `sb-ipc`.
    pub const fn word(self) -> &'static str {
        match self {
            Zone::Z1 => "z1",
            Zone::Z2 => "z2",
            Zone::Z3 => "z3",
            Zone::Z4 => "z4",
            Zone::Z5 => "z5",
            Zone::Z6 => "z6",
            Zone::Z7 => "z7",
        }
    }

    /// The zone display name of style guide §13.
    pub const fn name(self) -> &'static str {
        match self {
            Zone::Z1 => "Active recovery",
            Zone::Z2 => "Endurance",
            Zone::Z3 => "Tempo",
            Zone::Z4 => "Threshold",
            Zone::Z5 => "VO₂max",
            Zone::Z6 => "Anaerobic",
            Zone::Z7 => "Neuromuscular",
        }
    }

    /// The zone colour token name: `zone.1` … `zone.7` (style guide §13).
    pub const fn colour_token(self) -> &'static str {
        match self {
            Zone::Z1 => "zone.1",
            Zone::Z2 => "zone.2",
            Zone::Z3 => "zone.3",
            Zone::Z4 => "zone.4",
            Zone::Z5 => "zone.5",
            Zone::Z6 => "zone.6",
            Zone::Z7 => "zone.7",
        }
    }
}

impl std::fmt::Display for Zone {
    /// Prints the zone word (`z4`), the same value [`Zone::word`] returns.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.word())
    }
}

/// One fixed ANA-11 power zone ready to print: the zone word and name, the
/// `% FTP` range of style guide §13 and the watt range at the athlete's FTP.
///
/// Built by [`power_zone_ranges`] so neither client does zone or watt
/// arithmetic (ADR-0006): the lower bounds are the six of
/// [`ZONE_LOWER_BOUNDS_PERMILLE`] and the watt thresholds use the half-up
/// rounding of [`crate::Target::resolve`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerZoneRange {
    /// The zone itself (`Z1` … `Z7`); [`Zone::word`] is the wire word.
    pub zone: Zone,
    /// The zone display name of style guide §13 (`Active recovery` …).
    pub name: &'static str,
    /// The `% FTP` row: `< 56 %`, `56–75 %`, … `> 150 %`.
    pub percent_range: String,
    /// The watt range at the FTP the range was built for: `< 126 W`,
    /// `126–169 W`, … `> 338 W`.
    pub watt_range: String,
}

/// The Sweet Spot band of ANA-11 ready to print: a named band of 88–94 % FTP
/// that straddles Z3/Z4 — never an eighth zone — with its watt range at the
/// athlete's FTP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerBandRange {
    /// The band's name (`Sweet Spot`).
    pub name: &'static str,
    /// The `% FTP` range: `88–94 %`.
    pub percent_range: String,
    /// The watt range at the FTP the range was built for: `198–212 W`.
    pub watt_range: String,
}

/// The watts of a whole `% FTP` value at `ftp`, rounded half-up — the same
/// rule as [`crate::Target::resolve`] (`percentage × FTP`, rounded half-up).
fn watts_at_percent(ftp: Watt, percent: u8) -> u16 {
    let watts = (u32::from(ftp.value()) * u32::from(percent) + 50) / 100;
    u16::try_from(watts).unwrap_or(u16::MAX)
}

/// The seven ANA-11 power zones in Z1 → Z7 order with the `% FTP` rows of
/// style guide §13 and their watt ranges at `ftp`.
///
/// The integer rows are the continuous lower bounds of
/// [`ZONE_LOWER_BOUNDS_PERMILLE`]: Z1 lies below 56 %, Z2 spans 56–75 %,
/// Z3 76–90 %, Z4 91–105 %, Z5 106–120 %, Z6 121–150 % and Z7 lies above
/// 150 %. A later boundary change therefore changes this listing with the
/// zone model itself.
pub fn power_zone_ranges(ftp: Watt) -> [PowerZoneRange; 7] {
    let edges = ZONE_LOWER_BOUNDS_PERCENT;
    std::array::from_fn(|index| {
        let zone = Zone::ALL[index];
        let (percent_range, watt_range) = if index == 0 {
            let high = edges[0];
            let watts = watts_at_percent(ftp, high);
            (format!("< {high} %"), format!("< {watts} W"))
        } else if index == Zone::ALL.len() - 1 {
            let edge = edges[edges.len() - 1];
            let high = edge - 1;
            let watts = watts_at_percent(ftp, high);
            (format!("> {high} %"), format!("> {watts} W"))
        } else {
            let low = edges[index - 1];
            let high = edges[index] - 1;
            let low_w = watts_at_percent(ftp, low);
            let high_w = watts_at_percent(ftp, high);
            (format!("{low}–{high} %"), format!("{low_w}–{high_w} W"))
        };
        PowerZoneRange {
            zone,
            name: zone.name(),
            percent_range,
            watt_range,
        }
    })
}

/// The Sweet Spot band (88–94 % FTP, inclusive) with its watt range at `ftp`
/// — the named band of §13 rule 1, never an eighth zone.
pub fn sweet_spot_range(ftp: Watt) -> PowerBandRange {
    let low = (SWEET_SPOT_LOWER_PERMILLE / 10) as u8;
    let high = (SWEET_SPOT_UPPER_PERMILLE / 10) as u8;
    PowerBandRange {
        name: SWEET_SPOT_NAME,
        percent_range: format!("{low}–{high} %"),
        watt_range: format!(
            "{}–{} W",
            watts_at_percent(ftp, low),
            watts_at_percent(ftp, high)
        ),
    }
}

/// The zone of a value given in per-mille of FTP (`heightPermille` in `sb-ipc`,
/// which is `% FTP × 10`).
///
/// Zone = highest of the six bounds at or below `permille`; below 560 is Z1.
/// This is the exact path for power divided by the ride's own FTP.
pub fn zone_of_permille(permille: u32) -> Zone {
    let above = ZONE_LOWER_BOUNDS_PERMILLE
        .iter()
        .filter(|&&bound| bound <= permille)
        .count();
    Zone::ALL[above]
}

/// The zone of a value given in `% FTP`.
///
/// Zone = highest of the six bounds at or below `percent`; below 56 is Z1.
/// `NaN` and negative values are below every bound and therefore Z1; `+∞`
/// is above every bound and therefore Z7. The comparisons read the per-mille
/// bounds of [`ZONE_LOWER_BOUNDS_PERMILLE`] — there is no second table.
pub fn zone_of(percent: f64) -> Zone {
    let above = ZONE_LOWER_BOUNDS_PERMILLE
        .iter()
        .filter(|&&bound| percent >= permille_as_percent(bound))
        .count();
    Zone::ALL[above]
}

/// Whether a value given in `% FTP` lies in the Sweet Spot band: 88–94 %
/// inclusive (ANA-11, §13). The band straddles Z3/Z4; it never replaces a zone.
pub fn in_sweet_spot(percent: f64) -> bool {
    (SWEET_SPOT_LOWER_PERCENT..=SWEET_SPOT_UPPER_PERCENT).contains(&percent)
}

/// Whether a value given in per-mille of FTP lies in the Sweet Spot band
/// (880–940 per-mille inclusive).
pub fn in_sweet_spot_permille(permille: u32) -> bool {
    (SWEET_SPOT_LOWER_PERMILLE..=SWEET_SPOT_UPPER_PERMILLE).contains(&permille)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_boundary_of_the_percent_table_and_its_neighbours() {
        // Z1 < 56 % FTP; Z2 56–75; Z3 76–90; Z4 91–105; Z5 106–120;
        // Z6 121–150; Z7 > 150 — as continuous lower bounds.
        let cases: &[(f64, Zone)] = &[
            (0.0, Zone::Z1),
            (55.9, Zone::Z1),
            (56.0, Zone::Z2),
            (75.9, Zone::Z2),
            (76.0, Zone::Z3),
            (90.9, Zone::Z3),
            (91.0, Zone::Z4),
            (105.9, Zone::Z4),
            (106.0, Zone::Z5),
            (120.9, Zone::Z5),
            (121.0, Zone::Z6),
            (150.9, Zone::Z6),
            (151.0, Zone::Z7),
            (200.0, Zone::Z7),
        ];
        for &(percent, expected) in cases {
            assert_eq!(zone_of(percent), expected, "{percent} % FTP");
        }
    }

    #[test]
    fn every_boundary_of_the_permille_table_and_its_neighbours() {
        let cases: &[(u32, Zone)] = &[
            (0, Zone::Z1),
            (559, Zone::Z1),
            (560, Zone::Z2),
            (759, Zone::Z2),
            (760, Zone::Z3),
            (909, Zone::Z3),
            (910, Zone::Z4),
            (1_059, Zone::Z4),
            (1_060, Zone::Z5),
            (1_209, Zone::Z5),
            (1_210, Zone::Z6),
            (1_509, Zone::Z6),
            (1_510, Zone::Z7),
            (1_511, Zone::Z7),
        ];
        for &(permille, expected) in cases {
            assert_eq!(zone_of_permille(permille), expected, "{permille} per-mille");
        }
    }

    #[test]
    fn the_two_entry_points_agree_on_every_whole_percent() {
        // 10 per-mille per percent: 0 … 300 % FTP.
        for percent in 0..=300u32 {
            assert_eq!(
                zone_of(f64::from(percent)),
                zone_of_permille(percent * 10),
                "{percent} % FTP"
            );
        }
    }

    #[test]
    fn the_six_bounds_are_the_same_numbers_the_table_states() {
        assert_eq!(
            ZONE_LOWER_BOUNDS_PERMILLE,
            [560, 760, 910, 1_060, 1_210, 1_510]
        );
        // Each bound is the first value of the next zone in both units.
        for (index, &bound) in ZONE_LOWER_BOUNDS_PERMILLE.iter().enumerate() {
            let zone = Zone::ALL[index + 1];
            assert_eq!(zone_of_permille(bound), zone);
            assert_eq!(zone_of_permille(bound - 1), Zone::ALL[index]);
            assert_eq!(zone_of(permille_as_percent(bound)), zone);
            assert_eq!(zone_of(permille_as_percent(bound - 1)), Zone::ALL[index]);
        }
    }

    #[test]
    fn a_non_finite_or_negative_percent_lands_in_z1_and_infinity_in_z7() {
        assert_eq!(zone_of(f64::NAN), Zone::Z1);
        assert_eq!(zone_of(f64::NEG_INFINITY), Zone::Z1);
        assert_eq!(zone_of(-5.0), Zone::Z1);
        assert_eq!(zone_of(f64::INFINITY), Zone::Z7);
    }

    #[test]
    fn sweet_spot_is_inclusive_at_88_and_94_and_lives_in_z3_and_z4() {
        assert!(in_sweet_spot(88.0));
        assert!(in_sweet_spot(94.0));
        assert!(in_sweet_spot(90.95));
        assert!(in_sweet_spot_permille(880));
        assert!(in_sweet_spot_permille(940));
        // The band straddles the Z3/Z4 boundary at 91 % FTP.
        assert_eq!(zone_of(88.0), Zone::Z3);
        assert_eq!(zone_of(90.9), Zone::Z3);
        assert_eq!(zone_of(91.0), Zone::Z4);
        assert_eq!(zone_of(94.0), Zone::Z4);
    }

    #[test]
    fn sweet_spot_is_false_just_outside_the_band() {
        assert!(!in_sweet_spot(87.0));
        assert!(!in_sweet_spot(87.9));
        assert!(!in_sweet_spot(95.0));
        assert!(!in_sweet_spot(94.1));
        assert!(!in_sweet_spot(f64::NAN));
        assert!(!in_sweet_spot_permille(879));
        assert!(!in_sweet_spot_permille(941));
        assert!(!in_sweet_spot_permille(700));
    }

    #[test]
    fn the_band_has_a_name_a_label_and_its_own_colour_token() {
        assert_eq!(SWEET_SPOT_NAME, "Sweet Spot");
        assert_eq!(SWEET_SPOT_LABEL, "SS 88–94 %");
        assert_eq!(SWEET_SPOT_COLOUR_TOKEN, "zone.ss");
        assert_eq!(SWEET_SPOT_LOWER_PERCENT, 88.0);
        assert_eq!(SWEET_SPOT_UPPER_PERCENT, 94.0);
        assert_eq!(SWEET_SPOT_LOWER_PERMILLE, 880);
        assert_eq!(SWEET_SPOT_UPPER_PERMILLE, 940);
    }

    #[test]
    fn each_zone_has_its_word_name_and_colour_token() {
        // Style guide §13, row for row.
        let table: &[(Zone, &str, &str, &str)] = &[
            (Zone::Z1, "z1", "Active recovery", "zone.1"),
            (Zone::Z2, "z2", "Endurance", "zone.2"),
            (Zone::Z3, "z3", "Tempo", "zone.3"),
            (Zone::Z4, "z4", "Threshold", "zone.4"),
            (Zone::Z5, "z5", "VO₂max", "zone.5"),
            (Zone::Z6, "z6", "Anaerobic", "zone.6"),
            (Zone::Z7, "z7", "Neuromuscular", "zone.7"),
        ];
        assert_eq!(table.len(), Zone::ALL.len());
        for &(zone, word, name, token) in table {
            assert_eq!(zone.word(), word);
            assert_eq!(zone.name(), name);
            assert_eq!(zone.colour_token(), token);
            assert_eq!(zone.to_string(), word);
        }
        for (index, &zone) in Zone::ALL.iter().enumerate() {
            assert_eq!(zone, table[index].0);
        }
    }

    #[test]
    fn the_model_string_names_the_model_and_its_version() {
        assert_eq!(ZONE_MODEL, "zone model Z1–Z7 v1");
    }

    #[test]
    fn the_power_zone_ranges_are_the_seven_style_guide_rows_at_ftp_225() {
        let ftp = Watt::new(225).unwrap();
        let ranges = power_zone_ranges(ftp);
        let expected: &[(Zone, &str, &str, &str)] = &[
            (Zone::Z1, "Active recovery", "< 56 %", "< 126 W"),
            (Zone::Z2, "Endurance", "56–75 %", "126–169 W"),
            (Zone::Z3, "Tempo", "76–90 %", "171–203 W"),
            (Zone::Z4, "Threshold", "91–105 %", "205–236 W"),
            (Zone::Z5, "VO₂max", "106–120 %", "239–270 W"),
            (Zone::Z6, "Anaerobic", "121–150 %", "272–338 W"),
            (Zone::Z7, "Neuromuscular", "> 150 %", "> 338 W"),
        ];
        for (index, &(zone, name, percent, watts)) in expected.iter().enumerate() {
            assert_eq!(ranges[index].zone, zone);
            assert_eq!(ranges[index].name, name);
            assert_eq!(ranges[index].percent_range, percent);
            assert_eq!(ranges[index].watt_range, watts);
        }
    }

    #[test]
    fn the_watt_ranges_follow_the_ftp_half_up() {
        let ranges = power_zone_ranges(Watt::new(200).unwrap());
        // 56 % of 200 = 112 W; 75 % = 150 W; 90 % = 180 W; 94 % of 200 = 188 W.
        assert_eq!(ranges[0].watt_range, "< 112 W");
        assert_eq!(ranges[1].watt_range, "112–150 W");
        assert_eq!(ranges[2].watt_range, "152–180 W");
        // 105 % of 200 is 210, 120 % = 240, 150 % = 300 W.
        assert_eq!(ranges[5].watt_range, "242–300 W");
        assert_eq!(ranges[6].watt_range, "> 300 W");

        // Half-up: 94 % of 225 is 211.5 -> 212 W; 90 % of 225 is 202.5 -> 203 W.
        let at_225 = power_zone_ranges(Watt::new(225).unwrap());
        assert_eq!(at_225[2].watt_range, "171–203 W");
        let sweet = sweet_spot_range(Watt::new(225).unwrap());
        assert_eq!(sweet.name, SWEET_SPOT_NAME);
        assert_eq!(sweet.percent_range, "88–94 %");
        assert_eq!(sweet.watt_range, "198–212 W");
        assert_eq!(
            sweet_spot_range(Watt::new(200).unwrap()).watt_range,
            "176–188 W"
        );
    }

    #[test]
    fn the_power_zone_rows_are_the_lower_bounds_and_never_a_sweet_spot_zone() {
        let ranges = power_zone_ranges(Watt::new(225).unwrap());
        assert_eq!(ranges.len(), 7);
        // The six lower bounds of the continuous model are the stored edges;
        // Z7 is shown as `> 150 %` because the top row of the §13 table is
        // open above 150 % (its continuous bound is 151 %).
        let bounds: Vec<&str> = ranges
            .iter()
            .skip(1)
            .map(|range| range.percent_range.split(['–', ' ']).next().unwrap())
            .collect();
        assert_eq!(bounds, ["56", "76", "91", "106", "121", ">"]);
        assert_eq!(ranges[6].percent_range, "> 150 %");
        for (index, &bound) in ZONE_LOWER_BOUNDS_PERMILLE
            .iter()
            .take(ZONE_LOWER_BOUNDS_PERMILLE.len() - 1)
            .enumerate()
        {
            let percent = (bound / 10).to_string();
            assert!(
                ranges[index + 1].percent_range.starts_with(&percent),
                "zone {} carries the bound {percent} %",
                index + 2
            );
        }
        assert!(
            ranges.iter().all(|range| range.name != SWEET_SPOT_NAME),
            "Sweet Spot is a named band, not an eighth zone"
        );
    }
}

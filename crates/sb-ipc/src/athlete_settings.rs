//! Athlete settings: max HR and the five HR zones (RC-06, ANA-12)

use sb_app::AthleteSettingsView;
use sb_domain::{HrZoneBand, PowerBandRange, PowerZoneRange};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The athlete settings read behind the minimal `settings` route (UI-30,
/// Q28 = a; PLT-17, ANA-12): the base FTP with its default flag, the stored
/// start scale as a percentage, the effective FTP, the remembered control
/// mode, the athlete's max HR with its source word and the five heart-rate
/// bands derived from it, and — operator request 2026-12-20 — the seven fixed
/// ANA-11 power zones with their `% FTP` and watt ranges at the stored FTP
/// plus the named Sweet Spot band.
///
/// The three WKT-21 audio categories (`audioCountdown`, `audioWorkoutEnd`,
/// `audioNotice`) are **not** part of this contract (operator decision
/// 2026-12-19): they stay the stored athlete values of `sb-ports`'s
/// `AudioCategories`, but no v0.2 screen has a row for them (Q28 = a draws
/// only the athlete and zone block), so they return with the v0.4 settings
/// screen that reads them.
///
/// Max HR is an athlete value like FTP with **no default** (ANA-12): a fresh
/// store answers `maxHrBpm: null`, `maxHrSource: null` and an empty
/// `hrZones` — UI-30 prints `not set` and lists no band — and five bands
/// only once a max HR is stored. The bands are ANA-12's neutral HR bands
/// (never the power-zone palette) and the same five bands UI-27's HR-zone
/// time block uses (Q35 = b).
///
/// The power zones are the seven fixed ANA-11 zones in Z1 → Z7 order with the
/// style-guide §13 `% FTP` rows and the watt ranges at the stored FTP; they
/// need no athlete value beyond the always-present FTP. The Sweet Spot band
/// is a **named band** (`sweetSpot`: 88–94 % FTP with its watt range), never
/// an eighth zone (ANA-11). One listed zone per row keeps the UI free of zone
/// and watt arithmetic (ADR-0006).
///
/// RC-06 is the contract; the builder is [`athlete_settings_dto`] and the
/// `athlete_settings`, `save_max_hr` and `estimate_max_hr` commands land in
/// BE-40.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct AthleteSettingsDto {
    /// The base FTP in whole watts (WKT-16); UI-30's `FTP` row value.
    pub ftp_w: u16,
    /// `true` until an FTP is confirmed for the first time (WKT-16); UI-30
    /// shows its default label while true and clears it after a write.
    pub ftp_is_default: bool,
    /// The stored start scale as an integer percentage (100 = base FTP,
    /// 50–200, WKT-19); UI-30 shows it beside the FTP.
    pub start_scale_percent: u16,
    /// The base FTP at the stored start scale, whole watts (WKT-19); UI-30's
    /// FTP block shows it beside the base FTP as the L02 check does.
    pub effective_ftp_w: u16,
    /// The remembered control mode: `erg` or `sim` (WKT-17); the mode word of
    /// the athlete block UI-30 renders.
    pub control_mode: &'static str,
    /// The athlete's max HR in bpm (`1…=255`); `null` on a fresh store and
    /// until the athlete types or steps it or estimates it from age — never a
    /// default (ANA-12). UI-30's `MAX HEART RATE` row prints `not set` while
    /// null.
    pub max_hr_bpm: Option<u8>,
    /// The source word of `maxHrBpm`: `measured` when typed or stepped,
    /// `estimated` after `Estimate from age`; `null` together with
    /// `maxHrBpm` (ANA-12). UI-30 labels `estimated` as an estimate with the
    /// ±10–12 bpm typical-deviation note.
    pub max_hr_source: Option<&'static str>,
    /// The five heart-rate bands in index order (ANA-12, Q35 = b): **empty**
    /// when `maxHrBpm` is `null` and **five** bands otherwise, each with its
    /// percent and bpm range so UI-30 prints the rows and does no zone
    /// arithmetic (ADR-0006). The same band definition as UI-27's HR-zone
    /// time block.
    pub hr_zones: Vec<HeartRateZoneDto>,
    /// The seven fixed ANA-11 power zones in Z1 → Z7 order (operator request
    /// 2026-12-20): each with its zone word, display name, the `% FTP` range
    /// of style guide §13 and the watt range at the stored FTP, so UI-30
    /// prints the rows and does no zone or watt arithmetic (ADR-0006).
    pub power_zones: Vec<PowerZoneDto>,
    /// The Sweet Spot band of ANA-11 as a named band (88–94 % FTP with its
    /// watt range at the stored FTP) — never an eighth zone; UI-30 prints the
    /// hint under the seven power zones (operator request 2026-12-20).
    pub sweet_spot: PowerBandDto,
    /// The athlete's own display name (operator request 2026-12-20): trimmed,
    /// at most `ATHLETE_NAME_MAX_CHARS` characters; the empty string means
    /// "no name" — there is no default and the navigation rail shows no
    /// athlete line for it. UI-30's `ATHLETE NAME` card and the rail foot read
    /// it.
    pub athlete_name: String,
}

/// One heart-rate band of [`AthleteSettingsDto`]'s `hrZones` (ANA-12,
/// Q35 = b): 50–60 / 60–70 / 70–80 / 80–90 / 90–100 % of the athlete's max
/// HR, with the bpm bounds it maps to. UI-30's five `Heart-rate zones` rows
/// print the percent range with the bpm range in the neutral HR-band chips
/// (never the power-zone palette).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HeartRateZoneDto {
    /// The band index `1` … `5` (50–60 % is 1, 90–100 % is 5); UI-30 prints
    /// the neutral chip from it.
    pub index: u8,
    /// The band's lower edge in percent of max HR (50, 60, 70, 80, 90).
    pub low_percent: u8,
    /// The band's upper edge in percent of max HR (60, 70, 80, 90, 100).
    pub high_percent: u8,
    /// The band's lower edge in bpm, derived from the stored max HR; UI-30's
    /// `lowBpm`–`highBpm` range.
    pub low_bpm: u16,
    /// The band's upper edge in bpm; the top band ends at the stored max HR.
    pub high_bpm: u16,
}

/// One fixed power zone of [`AthleteSettingsDto`]'s `powerZones` (ANA-11,
/// operator request 2026-12-20): the zone word (`z1` … `z7`), its display
/// name, the `% FTP` range of style guide §13 and the watt range at the
/// stored FTP. The ranges are formatted by the core (`< 56 %`, `56–75 %`,
/// `< 126 W`, `126–169 W`, …) so the UI neither computes a boundary nor a
/// watt figure (ADR-0006).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PowerZoneDto {
    /// The ANA-11 zone word `z1` … `z7` (the same word the ride screens use);
    /// UI-30 colours the row's chip from it.
    pub zone: &'static str,
    /// The zone display name of style guide §13 (`Active recovery` …).
    pub name: &'static str,
    /// The `% FTP` row: `< 56 %`, `56–75 %`, … `> 150 %`.
    pub percent_range: String,
    /// The watt range at the stored FTP: `< 126 W`, `126–169 W`, …
    pub watt_range: String,
}

/// The Sweet Spot band of [`AthleteSettingsDto`]'s `sweetSpot` (ANA-11): a
/// **named band** of 88–94 % FTP that straddles Z3/Z4 — never an eighth zone.
/// The core formats both ranges (ADR-0006).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PowerBandDto {
    /// The band's name (`Sweet Spot`).
    pub name: &'static str,
    /// The `% FTP` range: `88–94 %`.
    pub percent_range: String,
    /// The watt range at the stored FTP: `198–212 W` at 225 W.
    pub watt_range: String,
}

/// The request of `save_max_hr` (BE-40): the measured max HR the athlete
/// types or steps on UI-30's `MAX HEART RATE` row. The core stores it with
/// source `measured` — never `estimated` — and answers with the rebuilt
/// [`AthleteSettingsDto`]. `1…=255` bpm; the bounds are the core's check, not
/// a UI rule, and a fresh store has no value to fall back to (ANA-12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SaveMaxHrDto {
    /// The measured max HR in beats per minute.
    pub bpm: u8,
}

/// The request of `estimate_max_hr` (BE-40): the athlete's age in whole years
/// from UI-30's `Estimate from age` action. The core derives `220 − age`
/// (ANA-12), stores it with source `estimated` — never as a measurement — and
/// answers with the rebuilt [`AthleteSettingsDto`]; the age itself is not
/// stored and the valid age range is the core's rule (BE-30).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct EstimateMaxHrDto {
    /// The athlete's age in whole years.
    pub age: u8,
}

/// The request of `save_athlete_name` (operator request 2026-12-20): the
/// athlete's own display name as typed on UI-30's `ATHLETE NAME` dialog. The
/// core trims it, refuses control characters and more than
/// `ATHLETE_NAME_MAX_CHARS` characters, stores it and answers with the rebuilt
/// [`AthleteSettingsDto`]. The empty string clears the name — "no name", never
/// a default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SaveAthleteNameDto {
    /// The typed athlete name; `""` clears it.
    pub name: String,
}

/// The [`AthleteSettingsDto`] of the `athlete_settings`, `save_max_hr`,
/// `estimate_max_hr` and `save_athlete_name` commands (BE-40, UI-30): the use
/// case's read model mapped one-to-one, with the five HR bands in index order
/// and empty when the athlete has no max HR.
pub fn athlete_settings_dto(view: &AthleteSettingsView) -> AthleteSettingsDto {
    AthleteSettingsDto {
        ftp_w: view.ftp_w,
        ftp_is_default: view.ftp_is_default,
        start_scale_percent: view.start_scale_percent,
        effective_ftp_w: view.effective_ftp_w,
        control_mode: view.control_mode,
        max_hr_bpm: view.max_hr_bpm,
        max_hr_source: view.max_hr_source,
        hr_zones: view.hr_zones.iter().map(heart_rate_zone_dto).collect(),
        power_zones: view.power_zones.iter().map(power_zone_dto).collect(),
        sweet_spot: power_band_dto(&view.sweet_spot),
        athlete_name: view.athlete_name.clone(),
    }
}

/// One heart-rate band of [`AthleteSettingsDto::hr_zones`] from BE-30's band.
fn heart_rate_zone_dto(band: &HrZoneBand) -> HeartRateZoneDto {
    HeartRateZoneDto {
        index: band.index,
        low_percent: band.low_percent,
        high_percent: band.high_percent,
        low_bpm: band.low_bpm,
        high_bpm: band.high_bpm,
    }
}

/// One power zone of [`AthleteSettingsDto::power_zones`] from the domain's
/// pre-formatted range.
fn power_zone_dto(range: &PowerZoneRange) -> PowerZoneDto {
    PowerZoneDto {
        zone: range.zone.word(),
        name: range.name,
        percent_range: range.percent_range.clone(),
        watt_range: range.watt_range.clone(),
    }
}

/// The Sweet Spot band of [`AthleteSettingsDto::sweet_spot`].
fn power_band_dto(band: &PowerBandRange) -> PowerBandDto {
    PowerBandDto {
        name: band.name,
        percent_range: band.percent_range.clone(),
        watt_range: band.watt_range.clone(),
    }
}

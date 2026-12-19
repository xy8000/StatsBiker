//! BE-40 — the athlete-settings mapping into the RC-06 contract: the use
//! case's read model maps one-to-one onto the golden JSON the UI receives,
//! with the five BE-30 heart-rate bands when a max HR is stored and an empty
//! list when it is not (ANA-12).

use sb_app::AthleteSettingsView;
use sb_domain::{MaxHr, hr_zones};
use sb_ipc::athlete_settings_dto;

const SETTINGS_GOLDEN: &str = include_str!("golden/athlete_settings_dto.json");
const SETTINGS_UNSET_GOLDEN: &str = include_str!("golden/athlete_settings_unset_dto.json");

fn assert_golden(actual: serde_json::Value, golden_str: &str) {
    let golden: serde_json::Value = serde_json::from_str(golden_str).expect("golden is valid JSON");
    assert_eq!(actual, golden);
}

fn settings_with_max_hr() -> AthleteSettingsView {
    let max_hr = MaxHr::measured(185).unwrap();
    AthleteSettingsView {
        ftp_w: 225,
        ftp_is_default: false,
        start_scale_percent: 100,
        effective_ftp_w: 225,
        control_mode: "erg",
        audio_countdown: true,
        audio_workout_end: true,
        audio_notice: true,
        max_hr_bpm: Some(max_hr.bpm()),
        max_hr_source: Some(max_hr.source().word()),
        hr_zones: max_hr.zones().unwrap().to_vec(),
    }
}

fn settings_fresh_store() -> AthleteSettingsView {
    AthleteSettingsView {
        ftp_w: 200,
        ftp_is_default: true,
        start_scale_percent: 100,
        effective_ftp_w: 200,
        control_mode: "erg",
        audio_countdown: true,
        audio_workout_end: true,
        audio_notice: true,
        max_hr_bpm: None,
        max_hr_source: None,
        hr_zones: Vec::new(),
    }
}

#[test]
fn athlete_settings_view_maps_to_the_rc06_golden_json() {
    assert_golden(
        serde_json::to_value(athlete_settings_dto(&settings_with_max_hr())).unwrap(),
        SETTINGS_GOLDEN,
    );
}

#[test]
fn a_fresh_store_maps_to_null_max_hr_and_empty_zones() {
    let dto = athlete_settings_dto(&settings_fresh_store());
    assert_eq!(dto.max_hr_bpm, None);
    assert_eq!(dto.max_hr_source, None);
    assert!(dto.hr_zones.is_empty());
    assert_golden(serde_json::to_value(&dto).unwrap(), SETTINGS_UNSET_GOLDEN);
}

#[test]
fn the_five_bands_are_be30_hr_zones_in_index_order() {
    let max_hr = MaxHr::estimated(186).unwrap();
    let view = AthleteSettingsView {
        ftp_w: 225,
        ftp_is_default: false,
        start_scale_percent: 110,
        effective_ftp_w: 248,
        control_mode: "sim",
        audio_countdown: false,
        audio_workout_end: true,
        audio_notice: false,
        max_hr_bpm: Some(max_hr.bpm()),
        max_hr_source: Some(max_hr.source().word()),
        hr_zones: hr_zones(Some(186)).unwrap().to_vec(),
    };
    let dto = athlete_settings_dto(&view);
    assert_eq!(dto.max_hr_bpm, Some(186));
    assert_eq!(dto.max_hr_source, Some("estimated"));
    assert_eq!(dto.control_mode, "sim");
    assert_eq!(dto.start_scale_percent, 110);
    assert_eq!(dto.effective_ftp_w, 248);
    assert_eq!(dto.hr_zones.len(), 5);
    for (index, band) in dto.hr_zones.iter().enumerate() {
        assert_eq!(band.index, (index + 1) as u8);
        assert_eq!(band.low_percent, 50 + 10 * index as u8);
        assert_eq!(band.high_percent, 60 + 10 * index as u8);
    }
    assert_eq!(dto.hr_zones[4].high_bpm, 186, "the top band ends at max HR");
}

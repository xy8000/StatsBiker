//! BE-40 — the athlete-settings mapping into the RC-06 contract: the use
//! case's read model maps one-to-one onto the golden JSON the UI receives,
//! with the five BE-30 heart-rate bands when a max HR is stored and an empty
//! list when it is not (ANA-12).

use sb_app::AthleteSettingsView;
use sb_domain::{MaxHr, Watt, hr_zones, power_zone_ranges, sweet_spot_range};
use sb_ipc::athlete_settings_dto;

const SETTINGS_GOLDEN: &str = include_str!("golden/athlete_settings_dto.json");
const SETTINGS_UNSET_GOLDEN: &str = include_str!("golden/athlete_settings_unset_dto.json");

fn assert_golden(actual: serde_json::Value, golden_str: &str) {
    let golden: serde_json::Value = serde_json::from_str(golden_str).expect("golden is valid JSON");
    assert_eq!(actual, golden);
}

fn settings_with_max_hr() -> AthleteSettingsView {
    let max_hr = MaxHr::measured(185).unwrap();
    let ftp = Watt::new(225).unwrap();
    AthleteSettingsView {
        ftp_w: 225,
        ftp_is_default: false,
        start_scale_percent: 100,
        effective_ftp_w: 225,
        control_mode: "erg",
        max_hr_bpm: Some(max_hr.bpm()),
        max_hr_source: Some(max_hr.source().word()),
        hr_zones: max_hr.zones().unwrap().to_vec(),
        power_zones: power_zone_ranges(ftp).to_vec(),
        sweet_spot: sweet_spot_range(ftp),
        athlete_name: "Ada Lovelace".to_string(),
    }
}

fn settings_fresh_store() -> AthleteSettingsView {
    let ftp = Watt::new(200).unwrap();
    AthleteSettingsView {
        ftp_w: 200,
        ftp_is_default: true,
        start_scale_percent: 100,
        effective_ftp_w: 200,
        control_mode: "erg",
        max_hr_bpm: None,
        max_hr_source: None,
        hr_zones: Vec::new(),
        power_zones: power_zone_ranges(ftp).to_vec(),
        sweet_spot: sweet_spot_range(ftp),
        athlete_name: String::new(),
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
    let ftp = Watt::new(225).unwrap();
    let view = AthleteSettingsView {
        ftp_w: 225,
        ftp_is_default: false,
        start_scale_percent: 110,
        effective_ftp_w: 248,
        control_mode: "sim",
        max_hr_bpm: Some(max_hr.bpm()),
        max_hr_source: Some(max_hr.source().word()),
        hr_zones: hr_zones(Some(186)).unwrap().to_vec(),
        power_zones: power_zone_ranges(ftp).to_vec(),
        sweet_spot: sweet_spot_range(ftp),
        athlete_name: "Ada Lovelace".to_string(),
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

#[test]
fn the_seven_power_zones_and_the_sweet_spot_band_map_one_to_one() {
    let dto = athlete_settings_dto(&settings_with_max_hr());
    assert_eq!(dto.power_zones.len(), 7);
    let words: Vec<&str> = dto.power_zones.iter().map(|zone| zone.zone).collect();
    assert_eq!(words, ["z1", "z2", "z3", "z4", "z5", "z6", "z7"]);
    assert_eq!(dto.power_zones[0].name, "Active recovery");
    assert_eq!(dto.power_zones[0].percent_range, "< 56 %");
    assert_eq!(dto.power_zones[0].watt_range, "< 126 W");
    assert_eq!(dto.power_zones[6].name, "Neuromuscular");
    assert_eq!(dto.power_zones[6].percent_range, "> 150 %");
    assert_eq!(dto.power_zones[6].watt_range, "> 338 W");
    // Sweet Spot is the named band beside the zones, not an eighth zone.
    assert_eq!(dto.sweet_spot.name, "Sweet Spot");
    assert_eq!(dto.sweet_spot.percent_range, "88–94 %");
    assert_eq!(dto.sweet_spot.watt_range, "198–212 W");
    assert!(
        dto.power_zones
            .iter()
            .all(|zone| zone.name != dto.sweet_spot.name),
        "Sweet Spot must not be listed as a zone"
    );
    // The watt ranges follow the stored FTP: a fresh store's 200 W default.
    let fresh = athlete_settings_dto(&settings_fresh_store());
    assert_eq!(fresh.power_zones[0].watt_range, "< 112 W");
    assert_eq!(fresh.power_zones[6].watt_range, "> 300 W");
    assert_eq!(fresh.sweet_spot.watt_range, "176–188 W");
}

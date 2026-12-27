//! RC-06 — the athlete max HR and heart-rate zone contract (ANA-12, Q28 = a,
//! Q35 = b): golden JSON per new type, the fresh-store shape (no default max
//! HR), the five bands when a max HR is stored and the request DTOs of
//! `save_max_hr` / `estimate_max_hr`.
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_ipc::{
    AthleteSettingsDto, EstimateMaxHrDto, HeartRateZoneDto, PowerBandDto, PowerZoneDto,
    SaveAthleteNameDto, SaveMaxHrDto, SaveSettingsAnswerDto,
};

const SETTINGS_GOLDEN: &str = include_str!("golden/athlete_settings_dto.json");
const SETTINGS_UNSET_GOLDEN: &str = include_str!("golden/athlete_settings_unset_dto.json");
const HR_ZONE_GOLDEN: &str = include_str!("golden/heart_rate_zone_dto.json");
const POWER_ZONE_GOLDEN: &str = include_str!("golden/power_zone_dto.json");
const POWER_BAND_GOLDEN: &str = include_str!("golden/power_band_dto.json");
const SAVE_MAX_HR_GOLDEN: &str = include_str!("golden/save_max_hr_dto.json");
const ESTIMATE_MAX_HR_GOLDEN: &str = include_str!("golden/estimate_max_hr_dto.json");
const SAVE_ATHLETE_NAME_GOLDEN: &str = include_str!("golden/save_athlete_name_dto.json");
const GENERATED_TS: &str = include_str!("../../../ui/src/ipc.generated.ts");

fn assert_golden(actual: serde_json::Value, golden_str: &str) {
    let golden: serde_json::Value = serde_json::from_str(golden_str).expect("golden is valid JSON");
    assert_eq!(actual, golden);
}

fn sorted_keys(value: &serde_json::Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(|key| key.as_str())
        .collect();
    keys.sort_unstable();
    keys
}

/// The five ANA-12 bands of a stored max HR of 185 bpm — the design's example
/// (92.5 → 93 … 185) and the same bands RC-05's summary golden carries for
/// its HR-zone time block (Q35 = b: one band definition).
fn hr_zones_at_185() -> Vec<HeartRateZoneDto> {
    vec![
        HeartRateZoneDto {
            index: 1,
            low_percent: 50,
            high_percent: 60,
            low_bpm: 93,
            high_bpm: 111,
        },
        HeartRateZoneDto {
            index: 2,
            low_percent: 60,
            high_percent: 70,
            low_bpm: 111,
            high_bpm: 130,
        },
        HeartRateZoneDto {
            index: 3,
            low_percent: 70,
            high_percent: 80,
            low_bpm: 130,
            high_bpm: 148,
        },
        HeartRateZoneDto {
            index: 4,
            low_percent: 80,
            high_percent: 90,
            low_bpm: 148,
            high_bpm: 167,
        },
        HeartRateZoneDto {
            index: 5,
            low_percent: 90,
            high_percent: 100,
            low_bpm: 167,
            high_bpm: 185,
        },
    ]
}

/// The seven ANA-11 power zones at FTP 225 W: the style-guide §13 `% FTP`
/// rows and the half-up watt ranges the core derives from the stored FTP.
/// Z1 lies below 56 %, Z7 above 150 %; each zone carries its own word and
/// name.
fn power_zones_at_225() -> Vec<PowerZoneDto> {
    vec![
        PowerZoneDto {
            zone: "z1",
            name: "Active recovery",
            percent_range: "< 56 %".to_string(),
            watt_range: "< 126 W".to_string(),
        },
        PowerZoneDto {
            zone: "z2",
            name: "Endurance",
            percent_range: "56–75 %".to_string(),
            watt_range: "126–169 W".to_string(),
        },
        PowerZoneDto {
            zone: "z3",
            name: "Tempo",
            percent_range: "76–90 %".to_string(),
            watt_range: "171–203 W".to_string(),
        },
        PowerZoneDto {
            zone: "z4",
            name: "Threshold",
            percent_range: "91–105 %".to_string(),
            watt_range: "205–236 W".to_string(),
        },
        PowerZoneDto {
            zone: "z5",
            name: "VO₂max",
            percent_range: "106–120 %".to_string(),
            watt_range: "239–270 W".to_string(),
        },
        PowerZoneDto {
            zone: "z6",
            name: "Anaerobic",
            percent_range: "121–150 %".to_string(),
            watt_range: "272–338 W".to_string(),
        },
        PowerZoneDto {
            zone: "z7",
            name: "Neuromuscular",
            percent_range: "> 150 %".to_string(),
            watt_range: "> 338 W".to_string(),
        },
    ]
}

/// The named Sweet Spot band (88–94 % FTP) at FTP 225 W — a band, not an
/// eighth zone (ANA-11).
fn sweet_spot_at_225() -> PowerBandDto {
    PowerBandDto {
        name: "Sweet Spot",
        percent_range: "88–94 %".to_string(),
        watt_range: "198–212 W".to_string(),
    }
}

/// The seven power zones at the fresh-store default FTP 200 W.
fn power_zones_at_200() -> Vec<PowerZoneDto> {
    vec![
        PowerZoneDto {
            zone: "z1",
            name: "Active recovery",
            percent_range: "< 56 %".to_string(),
            watt_range: "< 112 W".to_string(),
        },
        PowerZoneDto {
            zone: "z2",
            name: "Endurance",
            percent_range: "56–75 %".to_string(),
            watt_range: "112–150 W".to_string(),
        },
        PowerZoneDto {
            zone: "z3",
            name: "Tempo",
            percent_range: "76–90 %".to_string(),
            watt_range: "152–180 W".to_string(),
        },
        PowerZoneDto {
            zone: "z4",
            name: "Threshold",
            percent_range: "91–105 %".to_string(),
            watt_range: "182–210 W".to_string(),
        },
        PowerZoneDto {
            zone: "z5",
            name: "VO₂max",
            percent_range: "106–120 %".to_string(),
            watt_range: "212–240 W".to_string(),
        },
        PowerZoneDto {
            zone: "z6",
            name: "Anaerobic",
            percent_range: "121–150 %".to_string(),
            watt_range: "242–300 W".to_string(),
        },
        PowerZoneDto {
            zone: "z7",
            name: "Neuromuscular",
            percent_range: "> 150 %".to_string(),
            watt_range: "> 300 W".to_string(),
        },
    ]
}

fn sweet_spot_at_200() -> PowerBandDto {
    PowerBandDto {
        name: "Sweet Spot",
        percent_range: "88–94 %".to_string(),
        watt_range: "176–188 W".to_string(),
    }
}

/// UI-30's stored athlete: 225 W FTP with a measured max HR of 185 bpm, the
/// five bands derived from it, the seven power zones at 225 W, the Sweet Spot
/// band and the athlete's own display name.
fn settings_with_max_hr() -> AthleteSettingsDto {
    AthleteSettingsDto {
        ftp_w: 225,
        ftp_is_default: false,
        start_scale_percent: 100,
        effective_ftp_w: 225,
        control_mode: "erg",
        max_hr_bpm: Some(185),
        max_hr_source: Some("measured"),
        hr_zones: hr_zones_at_185(),
        power_zones: power_zones_at_225(),
        sweet_spot: sweet_spot_at_225(),
        athlete_name: "Ada Lovelace".to_string(),
    }
}

/// A fresh store: the FTP is still the 200 W default, there is **no** max
/// HR — `null` value, `null` source and an empty zone list (ANA-12) — the
/// power zones are derived from the 200 W default, and there is no athlete
/// name.
fn settings_fresh_store() -> AthleteSettingsDto {
    AthleteSettingsDto {
        ftp_w: 200,
        ftp_is_default: true,
        start_scale_percent: 100,
        effective_ftp_w: 200,
        control_mode: "erg",
        max_hr_bpm: None,
        max_hr_source: None,
        hr_zones: Vec::new(),
        power_zones: power_zones_at_200(),
        sweet_spot: sweet_spot_at_200(),
        athlete_name: String::new(),
    }
}

// --- golden JSON per new type -----------------------------------------------

#[test]
fn athlete_settings_dto_golden() {
    assert_golden(
        serde_json::to_value(settings_with_max_hr()).unwrap(),
        SETTINGS_GOLDEN,
    );
    assert_eq!(
        sorted_keys(&serde_json::to_value(settings_with_max_hr()).unwrap()),
        [
            "athleteName",
            "controlMode",
            "effectiveFtpW",
            "ftpIsDefault",
            "ftpW",
            "hrZones",
            "maxHrBpm",
            "maxHrSource",
            "powerZones",
            "startScalePercent",
            "sweetSpot"
        ]
    );
}

#[test]
fn athlete_settings_dto_fresh_store_golden() {
    assert_golden(
        serde_json::to_value(settings_fresh_store()).unwrap(),
        SETTINGS_UNSET_GOLDEN,
    );
    let json = serde_json::to_value(settings_fresh_store()).unwrap();
    assert!(json["maxHrBpm"].is_null(), "a fresh store has no max HR");
    assert!(json["maxHrSource"].is_null());
    assert_eq!(json["hrZones"], serde_json::json!([]));
    assert_eq!(json["athleteName"], "", "a fresh store has no athlete name");
    assert_eq!(json["ftpW"], 200);
    assert_eq!(json["ftpIsDefault"], true);
    assert_eq!(
        json["powerZones"].as_array().unwrap().len(),
        7,
        "the power zones need no athlete value beyond the default FTP"
    );
}

#[test]
fn save_settings_answer_dto_golden() {
    // Issue #461: the answer carries the rebuilt athlete settings in every
    // session state and the reconstructed pre-ride check only while a workout
    // is selected — here `null` (no workout selected).
    let answer = SaveSettingsAnswerDto {
        settings: settings_fresh_store(),
        pre_ride: None,
    };
    let json = serde_json::to_value(&answer).unwrap();
    assert_eq!(sorted_keys(&json), ["preRide", "settings"]);
    assert!(
        json["preRide"].is_null(),
        "no workout selected: there is no pre-ride check to answer"
    );
    assert_eq!(
        json["settings"],
        serde_json::to_value(settings_fresh_store()).unwrap(),
        "`settings` is `athlete_settings`' own JSON shape"
    );
}

#[test]
fn heart_rate_zone_dto_golden() {
    assert_golden(
        serde_json::to_value(hr_zones_at_185()[2].clone()).unwrap(),
        HR_ZONE_GOLDEN,
    );
    assert_eq!(
        sorted_keys(&serde_json::to_value(hr_zones_at_185()[2].clone()).unwrap()),
        ["highBpm", "highPercent", "index", "lowBpm", "lowPercent"]
    );
}

#[test]
fn power_zone_dto_golden() {
    assert_golden(
        serde_json::to_value(power_zones_at_225()[2].clone()).unwrap(),
        POWER_ZONE_GOLDEN,
    );
    assert_eq!(
        sorted_keys(&serde_json::to_value(power_zones_at_225()[2].clone()).unwrap()),
        ["name", "percentRange", "wattRange", "zone"]
    );
}

#[test]
fn power_band_dto_golden() {
    assert_golden(
        serde_json::to_value(sweet_spot_at_225()).unwrap(),
        POWER_BAND_GOLDEN,
    );
    assert_eq!(
        sorted_keys(&serde_json::to_value(sweet_spot_at_225()).unwrap()),
        ["name", "percentRange", "wattRange"]
    );
}

/// The power zones are the seven fixed ANA-11 zones in Z1 → Z7 order with the
/// style-guide §13 lower bounds; the Sweet Spot band is a named band beside
/// them, never an eighth zone.
#[test]
fn power_zones_are_seven_zones_with_their_lower_bounds_and_sweet_spot_is_a_band() {
    let json = serde_json::to_value(settings_with_max_hr()).unwrap();
    let zones = json["powerZones"].as_array().unwrap();
    assert_eq!(zones.len(), 7, "seven fixed zones, never eight");
    let words: Vec<&str> = zones
        .iter()
        .map(|zone| zone["zone"].as_str().unwrap())
        .collect();
    assert_eq!(words, ["z1", "z2", "z3", "z4", "z5", "z6", "z7"]);
    let names: Vec<&str> = zones
        .iter()
        .map(|zone| zone["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "Active recovery",
            "Endurance",
            "Tempo",
            "Threshold",
            "VO₂max",
            "Anaerobic",
            "Neuromuscular"
        ]
    );
    let percents: Vec<&str> = zones
        .iter()
        .map(|zone| zone["percentRange"].as_str().unwrap())
        .collect();
    assert_eq!(
        percents,
        [
            "< 56 %",
            "56–75 %",
            "76–90 %",
            "91–105 %",
            "106–120 %",
            "121–150 %",
            "> 150 %"
        ],
        "the six lower bounds 56/76/91/106/121/151 % FTP"
    );
    // Sweet Spot is the named band beside the zones, not a zone entry.
    assert_eq!(json["sweetSpot"]["name"], "Sweet Spot");
    assert_eq!(json["sweetSpot"]["percentRange"], "88–94 %");
    assert_eq!(json["sweetSpot"]["wattRange"], "198–212 W");
    assert!(
        zones.iter().all(|zone| zone["name"] != "Sweet Spot"),
        "Sweet Spot is marked as a named band, not as an eighth zone"
    );
    // The watt ranges follow the stored FTP (fresh store: the 200 W default).
    let fresh = serde_json::to_value(settings_fresh_store()).unwrap();
    assert_eq!(fresh["powerZones"][0]["wattRange"], "< 112 W");
    assert_eq!(fresh["powerZones"][6]["wattRange"], "> 300 W");
    assert_eq!(fresh["sweetSpot"]["wattRange"], "176–188 W");
}

#[test]
fn save_max_hr_dto_golden() {
    let request = SaveMaxHrDto { bpm: 185 };
    assert_golden(serde_json::to_value(&request).unwrap(), SAVE_MAX_HR_GOLDEN);
    assert_eq!(
        sorted_keys(&serde_json::to_value(&request).unwrap()),
        ["bpm"]
    );
    // The shell deserializes the same payload the UI sends (BE-40).
    let parsed: SaveMaxHrDto = serde_json::from_str(r#"{ "bpm": 185 }"#).unwrap();
    assert_eq!(parsed, request);
    // `1…=255` bpm is the contract's range — the measured value is a u8.
    assert_eq!(
        serde_json::to_value(SaveMaxHrDto { bpm: u8::MAX }).unwrap()["bpm"],
        255
    );
}

#[test]
fn estimate_max_hr_dto_golden() {
    let request = EstimateMaxHrDto { age: 34 };
    assert_golden(
        serde_json::to_value(&request).unwrap(),
        ESTIMATE_MAX_HR_GOLDEN,
    );
    assert_eq!(
        sorted_keys(&serde_json::to_value(&request).unwrap()),
        ["age"]
    );
    // The request carries the age only; the core derives `220 − age` = 186
    // and stores it with source `estimated` (ANA-12, BE-30) — the UI sends no
    // max-HR value of its own and the age itself is never stored.
    let parsed: EstimateMaxHrDto = serde_json::from_str(r#"{ "age": 34 }"#).unwrap();
    assert_eq!(parsed, request);
    assert_eq!(220 - u16::from(parsed.age), 186);
}

#[test]
fn save_athlete_name_dto_golden() {
    let request = SaveAthleteNameDto {
        name: "Ada Lovelace".to_string(),
    };
    assert_golden(
        serde_json::to_value(&request).unwrap(),
        SAVE_ATHLETE_NAME_GOLDEN,
    );
    assert_eq!(
        sorted_keys(&serde_json::to_value(&request).unwrap()),
        ["name"]
    );
    // The shell deserializes the same payload the UI sends; the empty name is
    // the "clear it" request, never an omitted field.
    let parsed: SaveAthleteNameDto = serde_json::from_str(r#"{ "name": "" }"#).unwrap();
    assert_eq!(parsed.name, "");
    assert_eq!(
        serde_json::to_value(&parsed).unwrap(),
        serde_json::json!({ "name": "" })
    );
}

/// The athlete name is part of the contract: the golden carries it and the
/// generated TS names the field the UI reads.
#[test]
fn athlete_name_is_in_the_contract_and_the_generated_types() {
    let set: serde_json::Value = serde_json::from_str(SETTINGS_GOLDEN).unwrap();
    assert_eq!(set["athleteName"], "Ada Lovelace");
    let fresh: serde_json::Value = serde_json::from_str(SETTINGS_UNSET_GOLDEN).unwrap();
    assert_eq!(fresh["athleteName"], "");
    assert!(
        GENERATED_TS.contains("athleteName: string"),
        "the generated type carries the athlete name"
    );
    assert!(
        GENERATED_TS.contains("export type SaveAthleteNameDto = "),
        "the save request type is generated"
    );
}

// --- five bands when a max HR is stored, empty when it is not --------------

#[test]
fn hr_zones_is_empty_without_a_max_hr_and_five_bands_with_one() {
    let unset = serde_json::to_value(settings_fresh_store()).unwrap();
    assert_eq!(
        unset["hrZones"].as_array().unwrap().len(),
        0,
        "no max HR => no bands (ANA-12)"
    );

    let set = serde_json::to_value(settings_with_max_hr()).unwrap();
    let bands = set["hrZones"].as_array().unwrap();
    assert_eq!(bands.len(), 5, "a stored max HR => five bands");

    let expected_percents = [(50u64, 60u64), (60, 70), (70, 80), (80, 90), (90, 100)];
    for (i, (band, (low_percent, high_percent))) in bands.iter().zip(expected_percents).enumerate()
    {
        assert_eq!(
            sorted_keys(band),
            ["highBpm", "highPercent", "index", "lowBpm", "lowPercent"]
        );
        assert_eq!(band["index"], (i + 1) as u64, "index 1..5");
        assert_eq!(band["lowPercent"], low_percent);
        assert_eq!(band["highPercent"], high_percent);
        let low_bpm = band["lowBpm"].as_u64().unwrap();
        let high_bpm = band["highBpm"].as_u64().unwrap();
        assert!(low_bpm < high_bpm, "a band has a bpm range: {band}");
        if i > 0 {
            // Each band starts where the previous one ended: one band
            // definition, no gap and no overlap (BE-30's consistent edges).
            let previous_high = bands[i - 1]["highBpm"].as_u64().unwrap();
            assert_eq!(
                low_bpm,
                previous_high,
                "band {i} starts at band {}'s end",
                i - 1
            );
        }
    }
    // The lowest edge is rounded up from 92.5 (50 % of 185); the top band
    // ends exactly at the stored max HR — never above it.
    assert_eq!(bands[0]["lowBpm"], 93);
    let max_hr = set["maxHrBpm"].as_u64().unwrap();
    assert_eq!(max_hr, 185);
    assert_eq!(bands[4]["highBpm"], max_hr);
}

#[test]
fn the_source_word_is_measured_or_estimated_and_null_without_a_max_hr() {
    let measured = serde_json::to_value(settings_with_max_hr()).unwrap();
    assert_eq!(measured["maxHrSource"], "measured");

    let mut estimated = settings_with_max_hr();
    estimated.max_hr_bpm = Some(186);
    estimated.max_hr_source = Some("estimated");
    let json = serde_json::to_value(&estimated).unwrap();
    assert_eq!(json["maxHrSource"], "estimated");
    assert_eq!(json["maxHrBpm"], 186);

    let unset = serde_json::to_value(settings_fresh_store()).unwrap();
    assert!(unset["maxHrSource"].is_null());
    assert!(unset["maxHrBpm"].is_null());
}

// --- no default max HR in any fixture --------------------------------------

#[test]
fn no_fixture_carries_a_default_max_hr() {
    // The fresh-store golden is the fixture a first run renders: it carries
    // `null`, never a starter value (ANA-12: max HR has no default).
    let unset: serde_json::Value = serde_json::from_str(SETTINGS_UNSET_GOLDEN).unwrap();
    assert!(unset["maxHrBpm"].is_null());
    assert!(unset["maxHrSource"].is_null());
    assert_eq!(unset["hrZones"], serde_json::json!([]));

    // Where a max HR does appear it is the stored athlete value, and the
    // bands are derived from that value rather than from a constant.
    let set: serde_json::Value = serde_json::from_str(SETTINGS_GOLDEN).unwrap();
    let max_hr = set["maxHrBpm"].as_u64().unwrap();
    let top_band = &set["hrZones"].as_array().unwrap()[4];
    assert_eq!(top_band["highBpm"].as_u64().unwrap(), max_hr);
    assert_eq!(top_band["highPercent"], 100);

    // The zone fixture is a band of that stored max HR, not a standalone
    // default: 70–80 % of 185 bpm.
    let zone: serde_json::Value = serde_json::from_str(HR_ZONE_GOLDEN).unwrap();
    assert_eq!(zone["highPercent"], 80);
    assert_eq!(zone["highBpm"], 148);
}

// --- the generated TS names the reader of every field -----------------------

#[test]
fn generated_ipc_types_cover_the_athlete_settings_contract() {
    for name in [
        "AthleteSettingsDto",
        "HeartRateZoneDto",
        "PowerZoneDto",
        "PowerBandDto",
        "SaveMaxHrDto",
        "EstimateMaxHrDto",
    ] {
        assert!(
            GENERATED_TS.contains(&format!("export type {name} = ")),
            "{name} is missing from ui/src/ipc.generated.ts"
        );
    }
    assert!(
        GENERATED_TS.contains("maxHrBpm: number | null"),
        "the generated type keeps the nullable max HR"
    );
    assert!(
        GENERATED_TS.contains("maxHrSource: string | null"),
        "the generated type keeps the nullable source word"
    );
    assert!(
        GENERATED_TS.contains("hrZones: Array<HeartRateZoneDto>"),
        "the generated type names the band type"
    );
    assert!(
        GENERATED_TS.contains("powerZones: Array<PowerZoneDto>"),
        "the generated type names the power-zone type"
    );
    assert!(
        GENERATED_TS.contains("sweetSpot: PowerBandDto"),
        "the generated type carries the named Sweet Spot band"
    );
    assert!(
        GENERATED_TS.contains("UI-30"),
        "the generated JSDoc names the settings screen that reads the DTO"
    );
}

#[test]
fn the_athlete_settings_contract_carries_no_audio_category_field() {
    // Operator decision 2026-12-19: the three WKT-21 audio categories stay
    // stored athlete values (`sb-ports::AudioCategories`) and are not part of
    // the v0.2 settings contract — no v0.2 screen reads them (Q28 = a). They
    // return with the v0.4 settings screen, so a reintroduced field must fail
    // here first.
    for field in ["audioCountdown", "audioWorkoutEnd", "audioNotice"] {
        assert!(
            !GENERATED_TS.contains(field),
            "the v0.2 AthleteSettingsDto must not carry {field}"
        );
        let json = serde_json::to_value(settings_with_max_hr()).unwrap();
        assert!(
            json.get(field).is_none(),
            "the golden shape must not carry {field}"
        );
    }
}

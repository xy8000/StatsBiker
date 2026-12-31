//! RC-13 — the setup contract (PLT-21): golden JSON for
//! `SetupPermissionRowDto`, `SetupAthleteDto` and `SetupDto` on a platform
//! with no OS permission dialogs (the Linux laptop, Q47 = a: an empty
//! `permissionRows` list) and with rows present; the five permission row
//! words and the three setup state words; every field is rendered by UI-47 or
//! carries the assertion below; the negative contract (no invented state word
//! for the open question, no replication field, no secret, no progress/cancel
//! type).
//!
//! No `std::fs` here — arch rule R5 scans test code too, so the golden files
//! are read with `include_str!`.

use sb_ipc::{
    SetupAthleteDto, SetupDto, SetupPermissionRowDto, setup_dto, setup_permission_row_dto,
};

const PERMISSION_ROW_GOLDEN: &str = include_str!("golden/setup_permission_row_dto.json");
const ATHLETE_GOLDEN: &str = include_str!("golden/setup_athlete_dto.json");
const SETUP_GOLDEN: &str = include_str!("golden/setup_dto.json");
const SETUP_ROWS_GOLDEN: &str = include_str!("golden/setup_dto_rows.json");

/// PLT-21: the five permission rows the setup screen explains, in the order
/// the requirement names them.
const SETUP_ROWS: [&str; 5] = [
    "bluetoothScan",
    "location",
    "notifications",
    "backgroundActivity",
    "batteryExemption",
];

/// RC-13: the three setup state words. There is **no fourth** — Q47 = a means
/// the list is empty on a platform with nothing to ask, never rows in a
/// `notApplicable` word.
const SETUP_STATES: [&str; 3] = ["notAsked", "granted", "denied"];

/// ANA-12: the two source words of `maxHrSource` when a max HR is stored.
const MAX_HR_SOURCES: [&str; 2] = ["measured", "estimated"];

/// RC-13 fixes these three commands.
const COMMANDS: [&str; 3] = ["setup_state", "ask_permission", "complete_setup"];

const DUMMY_KEY: &str = "test-key-not-real";

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let expected: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, expected);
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

fn collect_keys<'a>(value: &'a serde_json::Value, keys: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, inner) in map {
                keys.push(key.as_str());
                collect_keys(inner, keys);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_keys(item, keys);
            }
        }
        _ => {}
    }
}

fn row_bluetooth() -> SetupPermissionRowDto {
    setup_permission_row_dto(
        "bluetoothScan",
        "notAsked",
        "find and control the trainer, the pedals and the straps",
    )
}

fn athlete_set() -> SetupAthleteDto {
    SetupAthleteDto {
        ftp_w: 225,
        ftp_is_default: false,
        max_hr_bpm: Some(185),
        max_hr_source: Some("estimated"),
    }
}

fn athlete_default() -> SetupAthleteDto {
    SetupAthleteDto {
        ftp_w: 200,
        ftp_is_default: true,
        max_hr_bpm: None,
        max_hr_source: None,
    }
}

fn rows_present() -> Vec<SetupPermissionRowDto> {
    vec![
        setup_permission_row_dto(
            "bluetoothScan",
            "granted",
            "find and control the trainer, the pedals and the straps",
        ),
        setup_permission_row_dto(
            "location",
            "denied",
            "Android requires it for BLE discovery; the app does not record or use a position",
        ),
        setup_permission_row_dto(
            "notifications",
            "notAsked",
            "say that a ride is running and that the trainer dropped, with the screen off; and that cluster sync is running while the app is minimised",
        ),
    ]
}

/// The Linux laptop on first start (Q47 = a): no OS dialog to raise, so the
/// list is empty; the athlete block carries the FTP default and no max HR.
fn setup_first_run_linux() -> SetupDto {
    setup_dto(true, Vec::new(), athlete_default())
}

/// A platform that raises rows, reached again from Settings after the first
/// run: the three rows come back with their states and purpose lines.
fn setup_with_rows() -> SetupDto {
    setup_dto(false, rows_present(), athlete_set())
}

// --- golden JSON per type ----------------------------------------------------

#[test]
fn setup_permission_row_dto_golden() {
    let json = serde_json::to_value(row_bluetooth()).unwrap();
    assert_golden(json.clone(), PERMISSION_ROW_GOLDEN);
    assert_eq!(sorted_keys(&json), ["purpose", "row", "state"]);
    assert_eq!(json["row"], "bluetoothScan");
    assert_eq!(json["state"], "notAsked");
    assert_eq!(
        json["purpose"],
        "find and control the trainer, the pedals and the straps"
    );
}

#[test]
fn setup_athlete_dto_golden() {
    let json = serde_json::to_value(athlete_set()).unwrap();
    assert_golden(json.clone(), ATHLETE_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["ftpIsDefault", "ftpW", "maxHrBpm", "maxHrSource"]
    );
    assert_eq!(json["ftpW"], 225);
    assert_eq!(json["ftpIsDefault"], false);
    assert_eq!(json["maxHrBpm"], 185);
    assert_eq!(json["maxHrSource"], "estimated");
}

#[test]
fn setup_dto_golden_with_no_rows_on_this_platform() {
    let json = serde_json::to_value(setup_first_run_linux()).unwrap();
    assert_golden(json.clone(), SETUP_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["athlete", "firstRun", "permissionRows"]
    );
    assert_eq!(json["firstRun"], true);
    let rows = json["permissionRows"]
        .as_array()
        .expect("permissionRows is always a JSON array, never null or absent");
    assert!(
        rows.is_empty(),
        "Q47 = a: the Linux laptop raises no OS permission dialog, so the list is empty"
    );
    assert_eq!(json["athlete"]["ftpW"], 200);
    assert_eq!(json["athlete"]["ftpIsDefault"], true);
    assert!(
        json["athlete"]["maxHrBpm"].is_null(),
        "ANA-12: max HR has no default"
    );
    assert!(json["athlete"]["maxHrSource"].is_null());
}

#[test]
fn setup_dto_golden_with_rows_present() {
    let json = serde_json::to_value(setup_with_rows()).unwrap();
    assert_golden(json.clone(), SETUP_ROWS_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["athlete", "firstRun", "permissionRows"]
    );
    assert_eq!(json["firstRun"], false);
    let rows = json["permissionRows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["row"], "bluetoothScan");
    assert_eq!(rows[0]["state"], "granted");
    assert_eq!(rows[1]["row"], "location");
    assert_eq!(rows[1]["state"], "denied");
    assert_eq!(rows[2]["row"], "notifications");
    assert_eq!(rows[2]["state"], "notAsked");
    for row in rows {
        assert_eq!(sorted_keys(row), ["purpose", "row", "state"]);
        assert!(
            !row["purpose"].as_str().unwrap().is_empty(),
            "every row carries its §8.11 purpose line"
        );
    }
    assert_eq!(json["athlete"]["ftpW"], 225);
    assert_eq!(json["athlete"]["ftpIsDefault"], false);
    assert_eq!(json["athlete"]["maxHrBpm"], 185);
    assert_eq!(json["athlete"]["maxHrSource"], "estimated");
}

// --- the permission rows and their state words -------------------------------

#[test]
fn permission_rows_are_the_five_rows_of_plt_21() {
    assert_eq!(
        SETUP_ROWS,
        [
            "bluetoothScan",
            "location",
            "notifications",
            "backgroundActivity",
            "batteryExemption"
        ]
    );
    for word in SETUP_ROWS {
        assert!(
            word.chars().next().is_some_and(|c| c.is_ascii_lowercase()),
            "a setup row word starts lower-case: {word}"
        );
        let dto = setup_permission_row_dto(word, "notAsked", "purpose line");
        assert_eq!(serde_json::to_value(&dto).unwrap()["row"], word);
    }
}

#[test]
fn setup_state_words_are_the_three_contract_words() {
    assert_eq!(SETUP_STATES, ["notAsked", "granted", "denied"]);
    for word in SETUP_STATES {
        assert!(
            word.chars().next().is_some_and(|c| c.is_ascii_lowercase()),
            "a setup state word starts lower-case: {word}"
        );
        let dto = setup_permission_row_dto("bluetoothScan", word, "purpose line");
        assert_eq!(serde_json::to_value(&dto).unwrap()["state"], word);
    }
    for invented in [
        "notApplicable",
        "notApplicableOnThisPlatform",
        "unavailable",
        "allowed",
    ] {
        assert!(
            !SETUP_STATES.contains(&invented),
            "RC-13 / Q47 = a: no word is invented for a permission a platform cannot raise: {invented}"
        );
    }
}

#[test]
fn q47_answer_a_the_contract_expresses_no_rows_and_rows_present() {
    // No rows on this platform: the list is an empty JSON array and every
    // other field is still present.
    let empty = serde_json::to_value(setup_first_run_linux()).unwrap();
    assert_eq!(empty["permissionRows"], serde_json::json!([]));
    assert!(empty["permissionRows"].is_array());

    // Rows present: the same field carries the real rows with their purpose
    // lines, in PLT-21's order.
    let present = serde_json::to_value(setup_with_rows()).unwrap();
    let rows = present["permissionRows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    let words: Vec<&str> = rows
        .iter()
        .map(|row| row["row"].as_str().expect("a row word"))
        .collect();
    assert_eq!(words, ["bluetoothScan", "location", "notifications"]);
    for row in rows {
        assert!(
            SETUP_STATES.contains(&row["state"].as_str().expect("a state word")),
            "every row state is one of the three setup words"
        );
    }

    // Neither shape carries a word invented for the open question.
    let text = serde_json::to_string(&present).unwrap();
    for invented in ["notApplicable", "not applicable"] {
        assert!(
            !text.contains(invented),
            "the contract invents no word for the open question: {invented}"
        );
    }
}

#[test]
fn max_hr_source_is_one_of_the_two_source_words_or_absent() {
    assert_eq!(MAX_HR_SOURCES, ["measured", "estimated"]);
    for word in MAX_HR_SOURCES {
        let dto = SetupAthleteDto {
            ftp_w: 200,
            ftp_is_default: true,
            max_hr_bpm: Some(185),
            max_hr_source: Some(word),
        };
        let json = serde_json::to_value(&dto).unwrap();
        assert_eq!(json["maxHrSource"], word);
        assert_eq!(json["maxHrBpm"], 185);
    }
    // ANA-12: no max HR means no source word either.
    let fresh = serde_json::to_value(athlete_default()).unwrap();
    assert!(fresh["maxHrSource"].is_null());
    assert!(fresh["maxHrBpm"].is_null());
}

// --- every field is rendered by UI-47 or carries this test -------------------

#[test]
fn every_field_is_rendered_by_ui_47_or_carries_this_test() {
    // (contract field, the surface of UI-47 that renders it — the assertion
    // below proves the field is in the DTO so neither side can drop it
    // silently).
    let setup_fields = [
        ("firstRun", "UI-47 first-run gate of the setup route"),
        ("permissionRows", "UI-47 permission rows (compact and wide)"),
        ("athlete", "UI-47 YOUR NUMBERS block"),
    ];
    let json = serde_json::to_value(setup_with_rows()).unwrap();
    let mut expected: Vec<&str> = setup_fields.iter().map(|(key, _)| *key).collect();
    expected.sort_unstable();
    assert_eq!(sorted_keys(&json), expected);

    let row_fields = [
        ("row", "UI-47 permission row label"),
        ("state", "UI-47 row tick / exclamation / state word"),
        ("purpose", "UI-47 purpose line under the label"),
    ];
    let row_json = serde_json::to_value(row_bluetooth()).unwrap();
    let mut expected: Vec<&str> = row_fields.iter().map(|(key, _)| *key).collect();
    expected.sort_unstable();
    assert_eq!(sorted_keys(&row_json), expected);

    let athlete_fields = [
        ("ftpW", "UI-47 FTP stepper value"),
        ("ftpIsDefault", "UI-47 FTP default label"),
        ("maxHrBpm", "UI-47 MAX HEART RATE row value"),
        ("maxHrSource", "UI-47 estimate label and source word"),
    ];
    let athlete_json = serde_json::to_value(athlete_set()).unwrap();
    let mut expected: Vec<&str> = athlete_fields.iter().map(|(key, _)| *key).collect();
    expected.sort_unstable();
    assert_eq!(sorted_keys(&athlete_json), expected);
}

// --- the negative contract ---------------------------------------------------

#[test]
fn the_setup_contract_carries_no_secret_and_no_v04_field_it_must_not() {
    let mut values = vec![
        serde_json::to_value(row_bluetooth()).unwrap(),
        serde_json::to_value(athlete_set()).unwrap(),
        serde_json::to_value(athlete_default()).unwrap(),
        serde_json::to_value(setup_first_run_linux()).unwrap(),
        serde_json::to_value(setup_with_rows()).unwrap(),
    ];
    let mut keys = Vec::new();
    for value in &mut values {
        collect_keys(value, &mut keys);
    }
    assert!(
        keys.len() > 15,
        "the sweep walked every field of every setup DTO"
    );

    for key in &keys {
        let lower = key.to_ascii_lowercase();
        for forbidden in [
            "apikey",
            "authorization",
            "secret",
            "password",
            "token",
            "replication",
            "progress",
            "cancel",
        ] {
            assert!(
                !lower.contains(forbidden),
                "RC-13: the setup contract carries no {forbidden} field: {key}"
            );
        }
    }
    // Q52 = a: no replication field and no replication row in v0.4.
    for text in [
        serde_json::to_string(&setup_first_run_linux()).unwrap(),
        serde_json::to_string(&setup_with_rows()).unwrap(),
    ] {
        assert!(!text.to_ascii_lowercase().contains("replication"));
        assert!(!text.contains(DUMMY_KEY), "no setup answer echoes a key");
    }
    // Nothing in the setup contract carries a state word from the capability
    // matrix: the screen's three words are its own.
    let rows = serde_json::to_value(setup_with_rows()).unwrap();
    for row in rows["permissionRows"].as_array().unwrap() {
        assert!(
            !["available", "notOnThisDevice", "allowed"].contains(&row["state"].as_str().unwrap()),
            "a setup row carries a setup state word, never a capability state word"
        );
    }
}

#[test]
fn the_commands_fixed_by_rc_13() {
    assert_eq!(
        COMMANDS,
        ["setup_state", "ask_permission", "complete_setup"]
    );
    for command in COMMANDS {
        assert!(
            command.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "a command name stays a lower-case identifier: {command}"
        );
    }
    // `complete_setup { ftpW, maxHrBpm, maxHrSource }` carries the same three
    // athlete fields the athlete block answers, so the screen writes what it
    // showed.
    let athlete = serde_json::to_value(athlete_set()).unwrap();
    for key in ["ftpW", "maxHrBpm", "maxHrSource"] {
        assert!(
            athlete.get(key).is_some(),
            "complete_setup names {key} and the athlete block carries it"
        );
    }
}

#[test]
fn every_setup_dto_is_debug_clone_and_value_equal() {
    // The contract DTOs derive Debug, Clone and PartialEq: the UI's error
    // paths and the shell's comparisons rely on all three, so each one is
    // exercised here (a derive cannot be dropped silently).
    let row = row_bluetooth();
    assert_eq!(row.clone(), row);
    assert!(format!("{row:?}").contains("bluetoothScan"));

    let athlete = athlete_set();
    assert_eq!(athlete.clone(), athlete);
    assert!(format!("{athlete:?}").contains("225"));
    assert_ne!(athlete, athlete_default());

    let empty = setup_first_run_linux();
    assert_eq!(empty.clone(), empty);
    assert!(format!("{empty:?}").contains("first_run: true"));
    assert!(empty.permission_rows.is_empty());
    assert_eq!(empty.athlete, athlete_default());

    let with_rows = setup_with_rows();
    assert_eq!(with_rows.clone(), with_rows);
    assert!(format!("{with_rows:?}").contains("location"));
    assert_ne!(with_rows, empty);
    assert_eq!(with_rows.permission_rows, rows_present());
}

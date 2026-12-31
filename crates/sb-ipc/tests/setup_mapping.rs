//! BE-79 — the setup view maps onto the RC-13 `SetupDto` (PLT-21).
//!
//! `sb_ipc::setup_view_dto` is the one mapper from the use case's view to
//! the wire contract: the first-run flag, the permission rows the platform
//! probe reports and the athlete block, with the purpose line the core holds
//! and the three state words RC-13 fixes (Q47 = a: the Linux laptop answers
//! an empty list).

use sb_app::{SetupAthleteView, SetupPermissionRowView, SetupView};
use sb_ipc::{SetupAthleteDto, SetupPermissionRowDto, setup_dto, setup_view_dto};

fn linux_first_run() -> SetupView {
    SetupView {
        first_run: true,
        permission_rows: Vec::new(),
        athlete: SetupAthleteView {
            ftp_w: 200,
            ftp_is_default: true,
            max_hr_bpm: None,
            max_hr_source: None,
        },
    }
}

#[test]
fn the_linux_first_run_view_maps_to_the_rc_13_empty_rows_dto() {
    let dto = setup_view_dto(&linux_first_run());
    assert!(dto.first_run);
    assert!(dto.permission_rows.is_empty(), "Q47 = a: no rows on Linux");
    assert_eq!(
        dto.athlete,
        SetupAthleteDto {
            ftp_w: 200,
            ftp_is_default: true,
            max_hr_bpm: None,
            max_hr_source: None,
        }
    );
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["firstRun"], true);
    assert_eq!(json["permissionRows"], serde_json::json!([]));
    assert_eq!(json["athlete"]["ftpW"], 200);
    assert_eq!(json["athlete"]["ftpIsDefault"], true);
    assert!(json["athlete"]["maxHrBpm"].is_null());
    assert!(json["athlete"]["maxHrSource"].is_null());
}

#[test]
fn rows_present_map_with_their_purpose_lines_and_state_words() {
    let view = SetupView {
        first_run: false,
        permission_rows: vec![
            SetupPermissionRowView {
                row: "bluetoothScan",
                state: "granted",
                purpose: "find and control the trainer, the pedals and the straps",
            },
            SetupPermissionRowView {
                row: "location",
                state: "denied",
                purpose: "Android requires it for BLE discovery; the app does not record or use a position",
            },
            SetupPermissionRowView {
                row: "notifications",
                state: "notAsked",
                purpose: "say that a ride is running and that the trainer dropped, with the screen off; and that cluster sync is running while the app is minimised",
            },
        ],
        athlete: SetupAthleteView {
            ftp_w: 225,
            ftp_is_default: false,
            max_hr_bpm: Some(185),
            max_hr_source: Some("estimated"),
        },
    };
    let dto = setup_view_dto(&view);
    assert!(!dto.first_run);
    assert_eq!(
        dto.permission_rows,
        vec![
            SetupPermissionRowDto {
                row: "bluetoothScan",
                state: "granted",
                purpose: "find and control the trainer, the pedals and the straps",
            },
            SetupPermissionRowDto {
                row: "location",
                state: "denied",
                purpose: "Android requires it for BLE discovery; the app does not record or use a position",
            },
            SetupPermissionRowDto {
                row: "notifications",
                state: "notAsked",
                purpose: "say that a ride is running and that the trainer dropped, with the screen off; and that cluster sync is running while the app is minimised",
            },
        ]
    );
    assert_eq!(
        dto.athlete,
        SetupAthleteDto {
            ftp_w: 225,
            ftp_is_default: false,
            max_hr_bpm: Some(185),
            max_hr_source: Some("estimated"),
        }
    );
    // The mapper builds the DTO through RC-13's own constructor: the same
    // bytes as building it by hand.
    assert_eq!(
        serde_json::to_value(&dto).unwrap(),
        serde_json::to_value(setup_dto(
            false,
            vec![
                sb_ipc::setup_permission_row_dto(
                    "bluetoothScan",
                    "granted",
                    "find and control the trainer, the pedals and the straps"
                ),
                sb_ipc::setup_permission_row_dto(
                    "location",
                    "denied",
                    "Android requires it for BLE discovery; the app does not record or use a position"
                ),
                sb_ipc::setup_permission_row_dto(
                    "notifications",
                    "notAsked",
                    "say that a ride is running and that the trainer dropped, with the screen off; and that cluster sync is running while the app is minimised"
                ),
            ],
            SetupAthleteDto {
                ftp_w: 225,
                ftp_is_default: false,
                max_hr_bpm: Some(185),
                max_hr_source: Some("estimated"),
            },
        ))
        .unwrap()
    );
}

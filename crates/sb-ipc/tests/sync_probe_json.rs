//! Operator finding V17-3 (2026-12-25) — the `SyncProbeDto` contract golden
//! JSON of `probe_credential {}` and its mapping: the existing status DTO
//! nested unchanged, the outcome word (`accepted`, `rejected`, `failed`), the
//! HTTP status and the redacted reason — never a key.
//!
//! No `std::fs` here — arch rule R5 scans test code too, so the golden is read
//! with `include_str!`.

use sb_app::{CredentialProbeView, CredentialView, SyncStatusView, SyncSwitches};
use sb_domain::SyncCredentialState;
use sb_ipc::{
    StatusExtras, SyncCredentialDto, SyncProbeDto, SyncStatusDto, sync_probe_dto, sync_switches_dto,
};

const SYNC_PROBE_GOLDEN: &str = include_str!("golden/sync_probe_dto.json");
const DUMMY_KEY: &str = "test-key-not-real";

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let expected: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, expected);
}

fn status_view() -> SyncStatusView {
    SyncStatusView {
        destination: "intervals",
        state: "failed",
        last_synced_at_epoch_ms: None,
        queued_count: 0,
        conflict_count: 0,
        next_attempt_at_epoch_ms: None,
        credential: CredentialView {
            state: SyncCredentialState::Rejected,
            last_four: Some("7f2a".to_string()),
        },
        switches: SyncSwitches::ALL_OFF.with(sb_app::SyncSwitchKind::RideUpload, true),
        queue: Vec::new(),
        destinations: vec![
            sb_app::SyncDestinationView {
                destination: "intervals",
                state: "failed",
                last_synced_at_epoch_ms: None,
                queued_count: 0,
                remote_id: None,
                ride_id: None,
                credential: CredentialView {
                    state: SyncCredentialState::Rejected,
                    last_four: Some("7f2a".to_string()),
                },
                link: sb_app::SyncLinkView {
                    owner_device_id: Some("9c1f0b2c3d4e5f60718293a4b5c6d8f3".to_string()),
                    owner_device_name: Some("Laptop".to_string()),
                    connected_through_cluster: false,
                    owned_here: true,
                    can_connect_here: false,
                },
            },
            sb_app::SyncDestinationView {
                destination: "strava",
                state: "notConfigured",
                last_synced_at_epoch_ms: None,
                queued_count: 0,
                remote_id: None,
                ride_id: None,
                credential: CredentialView::none(),
                link: sb_app::SyncLinkView::unowned(),
            },
        ],
    }
}

fn probe_dto() -> SyncProbeDto {
    SyncProbeDto {
        status: SyncStatusDto {
            destination: "intervals",
            state: "failed",
            last_synced_at_epoch_ms: None,
            queued_count: 0,
            conflict_count: 0,
            next_attempt_at_epoch_ms: None,
            credential: SyncCredentialDto {
                saved: true,
                last_four: Some("7f2a".to_string()),
                state: "rejected",
            },
            switches: sync_switches_dto("intervals", false, false, false, true),
            queue: Vec::new(),
            destinations: vec![
                sb_ipc::SyncDestinationRowDto {
                    destination: "intervals",
                    state: "failed",
                    last_synced_at_epoch_ms: None,
                    queued_count: 0,
                    remote_id: None,
                    ride_id: None,
                    credential: SyncCredentialDto {
                        saved: true,
                        last_four: Some("7f2a".to_string()),
                        state: "rejected",
                    },
                    link: sb_ipc::SyncLinkDto {
                        owner_device_id: Some("9c1f0b2c3d4e5f60718293a4b5c6d8f3".to_string()),
                        owner_device_name: Some("Laptop".to_string()),
                        connected_through_cluster: false,
                        owned_here: true,
                        can_connect_here: false,
                    },
                },
                sb_ipc::SyncDestinationRowDto {
                    destination: "strava",
                    state: "notConfigured",
                    last_synced_at_epoch_ms: None,
                    queued_count: 0,
                    remote_id: None,
                    ride_id: None,
                    credential: SyncCredentialDto {
                        saved: false,
                        last_four: None,
                        state: "none",
                    },
                    link: sb_ipc::SyncLinkDto {
                        owner_device_id: None,
                        owner_device_name: None,
                        connected_through_cluster: false,
                        owned_here: false,
                        can_connect_here: true,
                    },
                },
            ],
            field_mapping: None,
            athlete_values: None,
            garmin_import: None,
        },
        outcome: "rejected",
        http_status: Some(401),
        error_text: Some("401 Unauthorized: bad key".to_string()),
    }
}

#[test]
fn sync_probe_dto_golden() {
    let json = serde_json::to_value(probe_dto()).unwrap();
    assert_golden(json.clone(), SYNC_PROBE_GOLDEN);
    let mut keys: Vec<&str> = json
        .as_object()
        .expect("an object")
        .keys()
        .map(|key| key.as_str())
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["errorText", "httpStatus", "outcome", "status"]);
    assert!(
        !json.to_string().contains(DUMMY_KEY),
        "no key ever enters the probe answer"
    );
}

#[test]
fn the_mapping_carries_the_status_view_and_the_outcome_word_without_a_key() {
    let view = CredentialProbeView {
        outcome: sb_app::CredentialProbeOutcome::AuthRejected,
        http_status: Some(401),
        error_text: Some("401 Unauthorized: bad key".to_string()),
        credential: CredentialView {
            state: SyncCredentialState::Rejected,
            last_four: Some("7f2a".to_string()),
        },
    };
    let dto = sync_probe_dto(&view, &status_view(), &StatusExtras::none());
    assert_eq!(dto, probe_dto());
    assert_eq!(dto.outcome, "rejected");
    assert_eq!(dto.status.state, "failed");
    assert_eq!(dto.status.credential.state, "rejected");
    assert_eq!(dto.status.switches.switches.len(), 4);

    for outcome in sb_app::CredentialProbeOutcome::ALL {
        let word = outcome.word();
        assert!(
            ["accepted", "rejected", "failed"].contains(&word),
            "the outcome word stays one of the three: {word}"
        );
    }
}

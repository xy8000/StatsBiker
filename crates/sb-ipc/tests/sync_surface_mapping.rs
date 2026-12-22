//! BE-62 — the sync surface mappings (RC-11, BE-62): `sync_status_dto`,
//! `sync_audit_dto`, `sync_switches_from`, `sync_credential_dto` and
//! `apply_ride_sync` map the core's views onto the RC-11 contract, and no
//! answer carries a key.

use sb_app::{
    CredentialView, SyncAuditEntryView, SyncAuditView, SyncQueueRowView, SyncStatusView,
    SyncSwitchKind, SyncSwitches,
};
use sb_domain::SyncCredentialState;
use sb_ipc::{
    RideSyncFacts, SummaryDto, apply_ride_sync, sync_audit_dto, sync_conflict_dto,
    sync_credential_dto, sync_status_dto, sync_switches_from,
};

fn switches() -> SyncSwitches {
    SyncSwitches::ALL_OFF.with(SyncSwitchKind::RideUpload, true)
}

#[test]
fn the_status_view_maps_onto_the_contract_and_never_carries_a_key() {
    let view = SyncStatusView {
        destination: "intervals",
        state: "queued",
        last_synced_at_epoch_ms: Some(1_797_444_000_000),
        queued_count: 1,
        conflict_count: 0,
        next_attempt_at_epoch_ms: Some(1_797_451_200_000),
        credential: CredentialView {
            state: SyncCredentialState::Saved,
            last_four: Some("real".to_string()),
        },
        switches: switches(),
        queue: vec![SyncQueueRowView {
            ride_id: "ride-1797444000000".to_string(),
            started_at_epoch_ms: 1_797_444_000_000,
            workout_name: Some("Sweet Spot 3 × 20".to_string()),
            destination: "intervals",
            state: "failed",
            attempts: 2,
            next_attempt_at_epoch_ms: Some(1_797_451_200_000),
            http_status: Some(429),
            error_text: Some("HTTP 429 Too Many Requests".to_string()),
        }],
    };
    let dto = sync_status_dto(&view);
    assert_eq!(dto.destination, "intervals");
    assert_eq!(dto.state, "queued");
    assert_eq!(dto.last_synced_at_epoch_ms, Some(1_797_444_000_000));
    assert_eq!(dto.queued_count, 1);
    assert_eq!(dto.conflict_count, 0);
    assert_eq!(dto.next_attempt_at_epoch_ms, Some(1_797_451_200_000));
    assert_eq!(dto.credential.state, "saved");
    assert!(dto.credential.saved);
    assert_eq!(dto.credential.last_four.as_deref(), Some("real"));
    assert_eq!(dto.switches.destination, "intervals");
    assert_eq!(dto.switches.switches.len(), 4);
    let ride_upload = dto
        .switches
        .switches
        .iter()
        .find(|switch| switch.kind == "rideUpload")
        .expect("the rideUpload row");
    assert!(ride_upload.enabled);
    assert_eq!(dto.queue.len(), 1);
    let row = &dto.queue[0];
    assert_eq!(row.ride_id, "ride-1797444000000");
    assert_eq!(row.destination, "intervals");
    assert_eq!(row.state, "failed");
    assert_eq!(row.attempts, 2);
    assert_eq!(row.http_status, Some(429));
    assert_eq!(row.workout_name.as_deref(), Some("Sweet Spot 3 × 20"));
    let json = serde_json::to_string(&dto).unwrap();
    assert!(!json.contains("test-key-not-real"));
    for word in ["queued", "uploading", "synced", "conflict", "failed"] {
        assert!(
            sb_domain::SyncState::parse(word).is_some(),
            "the row word {word} is a D-V4-9 state"
        );
    }
}

#[test]
fn the_credential_switch_and_audit_mappings_carry_the_contract_words() {
    let none = sync_credential_dto(&CredentialView::none());
    assert!(!none.saved);
    assert_eq!(none.state, "none");
    assert_eq!(none.last_four, None);
    let rejected = sync_credential_dto(&CredentialView {
        state: SyncCredentialState::Rejected,
        last_four: Some("7f2a".to_string()),
    });
    assert!(rejected.saved);
    assert_eq!(rejected.state, "rejected");
    assert_eq!(rejected.last_four.as_deref(), Some("7f2a"));

    let dto = sync_switches_from("intervals", &switches());
    assert_eq!(dto.destination, "intervals");
    let kinds: Vec<&str> = dto.switches.iter().map(|switch| switch.kind).collect();
    assert_eq!(
        kinds,
        vec![
            "metadata",
            "plannedWorkouts",
            "templateLibrary",
            "rideUpload"
        ]
    );
    assert_eq!(
        dto.switches.iter().filter(|switch| switch.enabled).count(),
        1
    );

    let audit = sync_audit_dto(&SyncAuditView {
        entries: vec![SyncAuditEntryView {
            at_epoch_ms: 1_797_444_000_000,
            destination: "intervals",
            category: "rideUpload".to_string(),
            event: "upload".to_string(),
            outcome: "uploaded".to_string(),
            http_status: Some(201),
            error_text: None,
            actor: "manual",
        }],
        total_count: 3,
    });
    assert_eq!(audit.total_count, 3);
    assert_eq!(audit.entries.len(), 1);
    assert_eq!(audit.entries[0].destination, "intervals");
    assert_eq!(audit.entries[0].actor, "manual");
    assert_eq!(audit.entries[0].http_status, Some(201));
}

#[test]
fn the_conflict_view_maps_onto_the_contract_with_the_reason_word_and_fields() {
    let view = sb_app::ConflictView {
        ride_id: "ride-7f3a".to_string(),
        destination: "intervals",
        reason: sb_domain::SyncConflictReason::RemoteEdited,
        fields: vec![sb_domain::SyncConflictField {
            field: "name".to_string(),
            local_value: "Sweet Spot 60".to_string(),
            remote_value: "Sweet Spot".to_string(),
        }],
        detected_at_ms: 1_797_445_300_000,
    };
    let dto = sync_conflict_dto(&view);
    assert_eq!(dto.ride_id, "ride-7f3a");
    assert_eq!(dto.destination, "intervals");
    assert_eq!(dto.reason, "remoteEdited");
    assert_eq!(dto.detected_at_epoch_ms, 1_797_445_300_000);
    assert_eq!(dto.fields.len(), 1);
    assert_eq!(dto.fields[0].field, "name");
    assert_eq!(dto.fields[0].local_value, "Sweet Spot 60");
    assert_eq!(dto.fields[0].remote_value, "Sweet Spot");
    let json = serde_json::to_string(&dto).unwrap();
    assert!(json.contains("\"remoteEdited\""), "{json}");
    assert!(
        json.contains("\"detectedAtEpochMs\":1797445300000"),
        "{json}"
    );

    let missing = sync_conflict_dto(&sb_app::ConflictView {
        ride_id: "ride-7f3b".to_string(),
        destination: "intervals",
        reason: sb_domain::SyncConflictReason::RemoteMissing,
        fields: Vec::new(),
        detected_at_ms: 1_797_445_300_001,
    });
    assert_eq!(missing.reason, "remoteMissing");
    assert!(missing.fields.is_empty());
}

#[test]
fn apply_ride_sync_fills_the_sync_row_and_uploads_once_an_upload_is_recorded() {
    use sb_ipc::summary_dto;
    let record = sb_domain::RideRecord {
        header: sb_domain::RideHeader::at_start(
            sb_domain::RideId::new("ride-1797444000000").unwrap(),
            1_797_444_000_000,
            sb_domain::Watt::new(225).unwrap(),
            0,
            sb_domain::ControlMode::Erg,
            sb_domain::StartModeSource::Carried,
        )
        .with_free_ride(),
        interventions: Vec::new(),
        samples: Vec::new(),
        gaps: Vec::new(),
        connection_log: Vec::new(),
        plan: None,
    };
    let summary = sb_domain::summarize_ride(&record, None, true);
    let base: SummaryDto = summary_dto(&summary);
    assert_eq!(base.sync[0].state, "notConfigured");
    assert!(base.uploads.is_empty());

    let mut queued = base.clone();
    apply_ride_sync(
        &mut queued,
        &RideSyncFacts {
            state: Some("queued"),
            next_attempt_at_epoch_ms: Some(1_797_451_200_000),
            remote_id: None,
            uploaded_at_epoch_ms: None,
            external_id: "statsbiker:ride-1797444000000".to_string(),
        },
    );
    assert_eq!(queued.sync[0].destination, "Intervals.icu");
    assert_eq!(queued.sync[0].state, "queued");
    assert_eq!(
        queued.sync[0].next_attempt_at_epoch_ms,
        Some(1_797_451_200_000)
    );
    assert!(queued.uploads.is_empty());

    let mut synced = base;
    apply_ride_sync(
        &mut synced,
        &RideSyncFacts {
            state: Some("synced"),
            next_attempt_at_epoch_ms: None,
            remote_id: Some("i55751783"),
            uploaded_at_epoch_ms: Some(1_797_444_010_000),
            external_id: "statsbiker:ride-1797444000000".to_string(),
        },
    );
    assert_eq!(synced.sync[0].state, "synced");
    assert_eq!(synced.sync[0].next_attempt_at_epoch_ms, None);
    assert_eq!(synced.uploads.len(), 1);
    let upload = &synced.uploads[0];
    assert_eq!(upload.destination, "intervals");
    assert_eq!(upload.external_id, "statsbiker:ride-1797444000000");
    assert_eq!(upload.remote_id.as_deref(), Some("i55751783"));
    assert_eq!(upload.uploaded_at_epoch_ms, Some(1_797_444_010_000));
}

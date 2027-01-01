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
    RideSyncFacts, StatusExtras, SummaryDto, apply_ride_sync, sync_audit_dto, sync_conflict_dto,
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
        destinations: vec![
            sb_app::SyncDestinationView {
                destination: "intervals",
                state: "queued",
                last_synced_at_epoch_ms: Some(1_797_444_000_000),
                queued_count: 1,
                remote_id: None,
                ride_id: None,
                credential: CredentialView {
                    state: SyncCredentialState::Saved,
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
                state: "synced",
                last_synced_at_epoch_ms: Some(1_797_443_000_000),
                queued_count: 0,
                remote_id: Some("2847193642".to_string()),
                ride_id: Some("8f3c2a1b".to_string()),
                credential: CredentialView {
                    state: SyncCredentialState::Saved,
                    last_four: Some("3b1c".to_string()),
                },
                link: sb_app::SyncLinkView {
                    owner_device_id: Some("a1b2c3d4e5f60718293a4b5c6d8f3e9".to_string()),
                    owner_device_name: Some("Pixel 8".to_string()),
                    connected_through_cluster: true,
                    owned_here: false,
                    can_connect_here: true,
                },
            },
        ],
    };
    let dto = sync_status_dto(&view, &StatusExtras::none());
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
    let base: SummaryDto = summary_dto(&summary, &[]);
    assert_eq!(base.sync[0].state, "notConfigured");
    assert!(base.uploads.is_empty());

    let mut queued = base.clone();
    apply_ride_sync(
        &mut queued,
        &RideSyncFacts {
            state: "pending",
            next_attempt_at_epoch_ms: Some(1_797_451_200_000),
            remote_id: None,
            uploaded_at_epoch_ms: None,
            external_id: "statsbiker:ride-1797444000000".to_string(),
        },
    );
    assert_eq!(queued.sync[0].destination, "Intervals.icu");
    assert_eq!(queued.sync[0].state, "pending");
    assert_eq!(
        queued.sync[0].next_attempt_at_epoch_ms,
        Some(1_797_451_200_000)
    );
    assert!(queued.uploads.is_empty());

    let mut synced = base;
    apply_ride_sync(
        &mut synced,
        &RideSyncFacts {
            state: "synced",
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

/// A bare status view: the primary destination with nothing waiting, no
/// credentials and no destinations beyond the one list row being tested.
fn bare_view(destinations: Vec<sb_app::SyncDestinationView>) -> SyncStatusView {
    SyncStatusView {
        destination: "intervals",
        state: "notConfigured",
        last_synced_at_epoch_ms: None,
        queued_count: 0,
        conflict_count: 0,
        next_attempt_at_epoch_ms: None,
        credential: CredentialView::none(),
        switches: SyncSwitches::ALL_OFF,
        queue: Vec::new(),
        destinations,
    }
}

#[test]
fn the_destination_list_and_the_field_mapping_map_onto_the_contract() {
    // UI-48 (SYNC-11, SYNC-12): the destination list rows of the screen carry
    // the destination word, the state word and the newest upload identity; the
    // field mapping carries the four fields in the DSN-07 order with the drawn
    // defaults and the `3 of 4` count.
    let strava = sb_app::SyncDestinationView {
        destination: "strava",
        state: "synced",
        last_synced_at_epoch_ms: Some(1_797_443_000_000),
        queued_count: 0,
        remote_id: Some("2847193642".to_string()),
        ride_id: Some("8f3c2a1b".to_string()),
        credential: CredentialView {
            state: SyncCredentialState::Saved,
            last_four: Some("3b1c".to_string()),
        },
        link: sb_app::SyncLinkView {
            owner_device_id: Some("a1b2c3d4e5f60718293a4b5c6d8f3e9".to_string()),
            owner_device_name: Some("Pixel 8".to_string()),
            connected_through_cluster: true,
            owned_here: false,
            can_connect_here: true,
        },
    };
    let row = sb_ipc::sync_destination_row_dto(&strava);
    assert_eq!(row.destination, "strava");
    assert_eq!(row.state, "synced");
    assert_eq!(row.last_synced_at_epoch_ms, Some(1_797_443_000_000));
    assert_eq!(row.remote_id.as_deref(), Some("2847193642"));
    assert_eq!(row.ride_id.as_deref(), Some("8f3c2a1b"));
    assert_eq!(row.credential.state, "saved");
    assert_eq!(row.credential.last_four.as_deref(), Some("3b1c"));
    // CLU-20/CLU-21 (plan §10.3): the row carries the link of the destination
    // — the paired peer that holds the key, and `Connect on this device`.
    assert_eq!(
        row.link.owner_device_id.as_deref(),
        Some("a1b2c3d4e5f60718293a4b5c6d8f3e9")
    );
    assert_eq!(row.link.owner_device_name.as_deref(), Some("Pixel 8"));
    assert!(row.link.connected_through_cluster);
    assert!(!row.link.owned_here);
    assert!(row.link.can_connect_here);

    let mapping = sb_app::FieldMapping::defaults(sb_app::SyncDestination::Strava);
    let dto = sb_ipc::field_mapping_dto(&mapping);
    assert_eq!(dto.destination, "strava");
    assert_eq!(dto.field_count, 4);
    assert_eq!(dto.enabled_count, 3);
    let words: Vec<&str> = dto.fields.iter().map(|field| field.field).collect();
    assert_eq!(words, ["name", "description", "privacy", "sportType"]);
    let sources: Vec<&str> = dto
        .fields
        .iter()
        .map(|field| field.source.as_str())
        .collect();
    assert_eq!(sources, ["Ride title", "Ride notes", "Private", "Ride"]);
    let off: Vec<&str> = dto
        .fields
        .iter()
        .filter(|field| !field.enabled)
        .map(|field| field.field)
        .collect();
    assert_eq!(off, ["description"], "Description is the drawn opt-out");
    // A stored opt-out changes the count the entry row prints.
    let mut changed = mapping.clone();
    changed.set_enabled(sb_app::FieldMappingField::Description, true);
    assert_eq!(sb_ipc::field_mapping_dto(&changed).enabled_count, 4);

    // The status answer carries the destination list and the mapping when the
    // read is given one, and none when it is not (the diagnostics summary).
    let extras = StatusExtras {
        field_mapping: Some(&mapping),
        ..StatusExtras::none()
    };
    let with_mapping = sync_status_dto(&bare_view(vec![strava]), &extras);
    assert_eq!(with_mapping.destinations.len(), 1);
    assert_eq!(with_mapping.destinations[0].destination, "strava");
    assert_eq!(
        with_mapping
            .field_mapping
            .as_ref()
            .expect("the mapping rides on the status")
            .enabled_count,
        3
    );
    let without = sync_status_dto(&bare_view(Vec::new()), &StatusExtras::none());
    assert!(without.destinations.is_empty());
    assert!(without.field_mapping.is_none());
}

#[test]
fn the_athlete_value_state_and_the_garmin_record_map_onto_the_contract() {
    // UI-49 (SYNC-15, SYNC-10): the athlete-value state carries the direction
    // word, the stored FTP, the athlete record, the proposal and the conflict
    // statement; the Garmin record carries its state word, the last run's
    // counts and its own credential record (#455) — never a key.
    let watts = |value: u16| sb_domain::Watt::new(value).unwrap();
    let state = sb_app::AthleteValueState {
        destination: sb_app::SyncDestination::Intervals,
        direction: sb_domain::AthleteValueDirection::Download,
        switch_on: true,
        local_ftp_w: watts(250),
        record: Some(sb_app::AthleteValueRecord {
            destination: sb_app::SyncDestination::Intervals,
            ftp_w: watts(250),
            source: sb_domain::AthleteValueSource::Local,
            at_ms: 1_797_444_000_000,
            pushed_ftp_w: None,
            pushed_at_ms: None,
        }),
        proposal: Some(sb_app::AthleteValueProposal {
            destination: sb_app::SyncDestination::Intervals,
            value: watts(270),
            source: sb_domain::AthleteValueSource::Intervals,
            fetched_at_ms: 1_797_445_300_000,
            current_local: watts(250),
            remote_updated_at_ms: Some(1_797_444_900_000),
            declined: false,
        }),
        conflict: Some(sb_domain::AthleteValueConflict {
            local_ftp_w: watts(250),
            local_source: sb_domain::AthleteValueSource::Local,
            local_at_ms: Some(1_797_444_000_000),
            remote_ftp_w: watts(270),
            remote_at_ms: Some(1_797_444_900_000),
            newer: sb_domain::AthleteValueNewer::Remote,
            winner: sb_domain::AthleteValueWinner::Local,
        }),
    };
    let dto = sb_ipc::athlete_values_dto(&state);
    assert_eq!(dto.destination, "intervals");
    assert_eq!(dto.direction, "download");
    assert!(dto.switch_on);
    assert_eq!(dto.local_ftp_w, 250);
    let record = dto.record.as_ref().expect("the athlete record");
    assert_eq!(record.ftp_w, 250);
    assert_eq!(record.source, "local");
    assert_eq!(record.at_epoch_ms, 1_797_444_000_000);
    let proposal = dto.proposal.as_ref().expect("the proposal");
    assert_eq!(proposal.value_w, 270);
    assert_eq!(proposal.source, "intervals");
    assert_eq!(proposal.fetched_at_epoch_ms, 1_797_445_300_000);
    assert_eq!(proposal.current_local_w, 250);
    assert_eq!(proposal.remote_updated_at_epoch_ms, Some(1_797_444_900_000));
    let conflict = dto.conflict.as_ref().expect("the conflict statement");
    assert_eq!(conflict.local_ftp_w, 250);
    assert_eq!(conflict.local_source, "local");
    assert_eq!(conflict.remote_ftp_w, 270);
    assert_eq!(conflict.remote_at_epoch_ms, Some(1_797_444_900_000));
    assert_eq!(conflict.newer, "remote");
    assert_eq!(conflict.winner, "local");

    // A fresh store: direction off, the 200 W default, no record, no proposal.
    let fresh = sb_ipc::athlete_values_dto(&sb_app::AthleteValueState {
        destination: sb_app::SyncDestination::Intervals,
        direction: sb_domain::AthleteValueDirection::Off,
        switch_on: false,
        local_ftp_w: watts(200),
        record: None,
        proposal: None,
        conflict: None,
    });
    assert_eq!(fresh.direction, "off");
    assert_eq!(fresh.local_ftp_w, 200);
    assert!(fresh.record.is_none());
    assert!(fresh.proposal.is_none());
    assert!(fresh.conflict.is_none());

    let garmin = sb_ipc::garmin_import_dto(&sb_app::GarminImportView {
        destination: "garmin",
        state: "synced",
        last_run_at_epoch_ms: Some(1_797_445_400_000),
        imported_count: 2,
        duplicate_count: 1,
        unparsable_count: 0,
        failed_count: 0,
        credential: CredentialView {
            state: SyncCredentialState::Saved,
            last_four: Some("9a4d".to_string()),
        },
    });
    assert_eq!(garmin.destination, "garmin");
    assert_eq!(garmin.state, "synced");
    assert_eq!(garmin.last_run_at_epoch_ms, Some(1_797_445_400_000));
    assert_eq!(garmin.imported_count, 2);
    assert_eq!(garmin.duplicate_count, 1);
    assert_eq!(garmin.credential.state, "saved");
    assert_eq!(garmin.credential.last_four.as_deref(), Some("9a4d"));

    // The status carries both records when its read has them, and null when it
    // does not (the diagnostics summary).
    let extras = StatusExtras {
        athlete_values: Some(&state),
        garmin_import: Some(&sb_app::GarminImportView {
            destination: "garmin",
            state: "synced",
            last_run_at_epoch_ms: Some(1_797_445_400_000),
            imported_count: 2,
            duplicate_count: 1,
            unparsable_count: 0,
            failed_count: 0,
            credential: CredentialView::none(),
        }),
        ..StatusExtras::none()
    };
    let status = sync_status_dto(&bare_view(Vec::new()), &extras);
    assert!(status.athlete_values.is_some());
    assert!(status.garmin_import.is_some());
    let bare = sync_status_dto(&bare_view(Vec::new()), &StatusExtras::none());
    assert!(bare.athlete_values.is_none());
    assert!(bare.garmin_import.is_none());
    let json = serde_json::to_string(&status).unwrap();
    assert!(!json.contains("test-key-not-real"));
}

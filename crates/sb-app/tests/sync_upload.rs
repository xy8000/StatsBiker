//! BE-56 — the one-shot ride upload (SYNC-01, SYNC-03, SYNC-16, D-V4-7,
//! D-V4-8): the switch is enforced before any other port, the `external_id`
//! is the one `statsbiker:<ride id>` rule, the bytes are the render of
//! `ride_export(record)` in FIT and the port's outcome is answered unchanged.
//!
//! The doubles are the testkit's: `InMemoryLog` (ride log, history,
//! duplicates, retention), `InMemorySyncSwitches`, `FakeRideFile` and
//! `FakeUpload` — no network, no adapter, no clock (R4, Q45 = a).

use sb_app::{AppError, upload_finalised_ride};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, ExportFormat, InterventionKind, Metric, Millis,
    RideDevice, RideHeader, RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId,
    StartModeSource, Watt, build_plan, ride_export, starter_templates,
};
use sb_ports::{
    DeletionReason, DuplicatesPort, PortError, RetentionPort, RideLogPort, Secret, SyncDestination,
    SyncSwitchKind, SyncSwitchesPort, UploadOutcome, UploadReport,
};
use sb_testkit::{
    DEFAULT_FIELD_MAPPINGS, FakeRideFile, FakeUpload, InMemoryLog, InMemorySyncSwitches,
};

const START_MS: u64 = 1_797_444_000_000;
const DUMMY_KEY: &str = "test-key-not-real";

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn device() -> RideDevice {
    RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [DeviceRole::Power, DeviceRole::Cadence],
    )
}

fn sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

fn header(ride: &RideId, free_ride: bool) -> RideHeader {
    let mut header = RideHeader::at_start(
        ride.clone(),
        START_MS,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![device()]);
    if free_ride {
        header = header.with_free_ride();
    }
    header
}

fn end_and_finalise(log: &mut InMemoryLog, ride: &RideId, at_ms: i64) {
    log.append_intervention(
        ride,
        &RideIntervention::new(
            Millis::from_millis(at_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(ride).unwrap();
}

/// A finalised planned ride executing the Sweet Spot starter template.
fn seed_planned(log: &mut InMemoryLog, id: &str) -> RideId {
    let ride = RideId::new(id).unwrap();
    let template = starter_templates()
        .into_iter()
        .find(|template| template.id.as_str() == "starter-sweet-spot-3x20")
        .expect("the starter library holds the Sweet Spot template");
    let plan = build_plan(&template, None).unwrap();
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    let planned = header(&ride, false).with_plan_checksum(plan.checksum());
    log.open_planned_ride(&planned, &snapshot).unwrap();
    log.append(
        &ride,
        &[
            sample(1, 0, 200),
            sample(2, 1_000, 205),
            sample(3, 2_000, 210),
        ],
    )
    .unwrap();
    end_and_finalise(log, &ride, 3_000);
    ride
}

/// A finalised free ride (`free_ride = true`, no plan).
fn seed_free(log: &mut InMemoryLog, id: &str) -> RideId {
    let ride = RideId::new(id).unwrap();
    log.open_ride(&header(&ride, true)).unwrap();
    log.append(&ride, &[sample(1, 0, 200), sample(2, 1_000, 205)])
        .unwrap();
    end_and_finalise(log, &ride, 2_000);
    ride
}

/// A finalised plan-less legacy ride (Q31 = a): a planned header that never
/// stored a plan row.
fn seed_plan_less(log: &mut InMemoryLog, id: &str) -> RideId {
    let ride = RideId::new(id).unwrap();
    log.open_ride(&header(&ride, false)).unwrap();
    log.append(&ride, &[sample(1, 0, 200)]).unwrap();
    end_and_finalise(log, &ride, 1_000);
    ride
}

fn switches(ride_upload: bool, others_on: bool) -> InMemorySyncSwitches {
    let mut switches = InMemorySyncSwitches::new();
    for kind in [
        SyncSwitchKind::Metadata,
        SyncSwitchKind::PlannedWorkouts,
        SyncSwitchKind::TemplateLibrary,
    ] {
        if others_on {
            switches
                .set_sync_switch(SyncDestination::Intervals, kind, true)
                .unwrap();
        }
    }
    if ride_upload {
        switches
            .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
            .unwrap();
    }
    switches
}

#[test]
fn with_ride_upload_off_the_call_refuses_and_no_other_port_is_called() {
    let mut log = InMemoryLog::default();
    let ride = seed_planned(&mut log, "ride-1797444000000");
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();
    let key = Secret::new(DUMMY_KEY);

    // A fresh store: all four switches off.
    let fresh = InMemorySyncSwitches::new();
    let err = upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &fresh,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        ride.as_str(),
        &key,
    )
    .expect_err("ride upload is off");
    assert!(matches!(err, AppError::RideUploadOff), "got {err:?}");
    assert!(!err.is_retryable(), "the refusal is not retryable");
    assert!(
        err.to_string().contains("ride upload is off"),
        "the refusal says why: {err}"
    );

    // The other three switches on and ride upload still off: still refused.
    let others = switches(false, true);
    let err = upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &others,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        ride.as_str(),
        &key,
    )
    .expect_err("only ride upload counts");
    assert!(matches!(err, AppError::RideUploadOff), "got {err:?}");
    assert!(!err.is_retryable());

    assert_eq!(upload.call_count(), 0, "zero calls to the upload port");
    assert_eq!(
        file.call_count(),
        0,
        "nothing rendered while the switch is off"
    );
    assert!(upload.requests().is_empty());
}

#[test]
fn a_finalised_ride_uploads_the_fit_render_with_the_stable_external_id() {
    let mut log = InMemoryLog::default();
    let ride = seed_planned(&mut log, "ride-1797444000000");
    let record = log.read_record(&ride).unwrap().expect("the ride is stored");
    let model = ride_export(&record);
    let switches = switches(true, false);
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();
    let key = Secret::new(DUMMY_KEY);

    let report = upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        ride.as_str(),
        &key,
    )
    .expect("the upload answers a report");
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    assert_eq!(report.http_status, Some(201));
    assert!(
        report.remote_id.as_deref().is_some_and(|id| !id.is_empty()),
        "Uploaded names the remote id: {report:?}"
    );
    assert_eq!(report.retry_after_s, None);
    assert_eq!(report.error_text, None);

    // Exactly one render, of `ride_export(record)` in FIT, and exactly one
    // upload carrying those very bytes.
    let renders = file.renders();
    assert_eq!(renders.len(), 1);
    assert_eq!(renders[0].format, ExportFormat::Fit);
    assert_eq!(renders[0].model, model, "the stored record's export model");
    assert_eq!(
        renders[0].bytes,
        FakeRideFile::rendered_bytes(&model, ExportFormat::Fit)
    );

    let requests = upload.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.destination, SyncDestination::Intervals);
    assert_eq!(request.ride_id, ride);
    assert_eq!(request.external_id, "statsbiker:ride-1797444000000");
    assert_eq!(request.file_name, "ride-1797444000000.fit");
    assert_eq!(request.name.as_deref(), Some("Sweet Spot 3 × 20"));
    assert_eq!(
        request.fit_bytes, renders[0].bytes,
        "the rendered FIT bytes"
    );
    assert_eq!(request.api_key.expose(), DUMMY_KEY);
    let debug = format!("{request:?}");
    assert!(!debug.contains(DUMMY_KEY), "the key never prints: {debug}");
}

#[test]
fn a_second_call_sends_the_same_external_id_and_the_all_dups_answer_is_already_synced() {
    let mut log = InMemoryLog::default();
    let ride = seed_planned(&mut log, "ride-1797444000001");
    let switches = switches(true, false);
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();
    let key = Secret::new(DUMMY_KEY);

    let first = upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        ride.as_str(),
        &key,
    )
    .expect("first upload");
    assert_eq!(first.outcome, UploadOutcome::Uploaded);
    let remote_id = first
        .remote_id
        .clone()
        .expect("the first upload's remote id");

    let second = upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        ride.as_str(),
        &key,
    )
    .expect("second upload");
    assert_eq!(second.outcome, UploadOutcome::AlreadySynced);
    assert_eq!(second.http_status, Some(200));
    assert_eq!(
        second.remote_id,
        Some(remote_id),
        "the all-dups answer names the existing remote activity"
    );
    assert_eq!(second.retry_after_s, None);
    assert_eq!(second.error_text, None);

    let requests = upload.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].external_id, "statsbiker:ride-1797444000001");
    assert_eq!(requests[1].external_id, requests[0].external_id);
    assert_eq!(requests[1].fit_bytes, requests[0].fit_bytes);
    assert_eq!(
        file.call_count(),
        2,
        "each call renders the stored ride again"
    );
}

#[test]
fn an_unknown_unfinished_or_tombstoned_ride_is_refused_non_retryably() {
    let mut log = InMemoryLog::default();
    let unfinished = RideId::new("ride-unfinished").unwrap();
    log.open_ride(&header(&unfinished, true)).unwrap();
    log.append(&unfinished, &[sample(1, 0, 200)]).unwrap();
    let tombstoned = seed_free(&mut log, "ride-deleted");
    log.delete_ride(
        &tombstoned,
        true,
        DeletionReason::Athlete,
        START_MS + 10_000,
    )
    .expect("the confirmed delete writes the tombstone");

    let switches = switches(true, false);
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();
    let key = Secret::new(DUMMY_KEY);

    for ride_id in ["ride-unknown", unfinished.as_str(), tombstoned.as_str()] {
        let err = upload_finalised_ride(
            SyncDestination::Intervals,
            &log,
            &log,
            &switches,
            &DEFAULT_FIELD_MAPPINGS,
            &file,
            &upload,
            ride_id,
            &key,
        )
        .expect_err("only a finalised, stored ride uploads");
        assert!(
            matches!(&err, AppError::RideNotFound(id) if id == ride_id),
            "{ride_id}: expected RideNotFound, got {err:?}"
        );
        assert!(!err.is_retryable(), "{ride_id}: not retryable");
        assert!(
            err.to_string().contains(ride_id),
            "the refusal names the ride: {err}"
        );
    }
    assert_eq!(upload.call_count(), 0, "the upload port is never called");
    assert_eq!(file.call_count(), 0, "nothing is rendered");
}

#[test]
fn a_merged_duplicate_is_refused_and_only_the_primary_uploads() {
    let mut log = InMemoryLog::default();
    let primary = seed_planned(&mut log, "ride-primary");
    let duplicate = seed_planned(&mut log, "ride-duplicate");
    log.merge_rides(&primary, &duplicate, START_MS + 20_000)
        .expect("merge the duplicate into the primary");

    let switches = switches(true, false);
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();
    let key = Secret::new(DUMMY_KEY);

    let err = upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        duplicate.as_str(),
        &key,
    )
    .expect_err("a merged duplicate is not uploaded on its own");
    assert!(
        matches!(&err, AppError::RideMerged { ride, into } if ride == duplicate.as_str() && into == primary.as_str()),
        "got {err:?}"
    );
    assert!(!err.is_retryable());
    assert!(
        err.to_string().contains("merged into") && err.to_string().contains("ride-primary"),
        "the refusal names both rides: {err}"
    );
    assert_eq!(upload.call_count(), 0, "the duplicate makes no upload call");
    assert_eq!(file.call_count(), 0);

    let report = upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        primary.as_str(),
        &key,
    )
    .expect("the primary uploads");
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    let requests = upload.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].external_id, "statsbiker:ride-primary");
}

#[test]
fn a_free_ride_is_named_free_ride_and_a_plan_less_ride_keeps_its_id() {
    let mut log = InMemoryLog::default();
    let free = seed_free(&mut log, "ride-free");
    let plan_less = seed_plan_less(&mut log, "ride-legacy");
    let switches = switches(true, false);
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();
    let key = Secret::new(DUMMY_KEY);

    upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        free.as_str(),
        &key,
    )
    .expect("the free ride uploads");
    upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        plan_less.as_str(),
        &key,
    )
    .expect("the plan-less ride uploads");

    let requests = upload.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].name.as_deref(), Some("Free ride"));
    assert_eq!(requests[1].name.as_deref(), Some("ride-legacy"));
    assert_eq!(requests[1].external_id, "statsbiker:ride-legacy");
}

#[test]
fn the_ports_report_passes_through_unchanged_and_a_render_error_uploads_nothing() {
    let mut log = InMemoryLog::default();
    let ride = seed_planned(&mut log, "ride-report");
    let switches = switches(true, false);
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();
    let key = Secret::new(DUMMY_KEY);

    // A rate-limited answer is passed through as it came back — the use case
    // does not retry or reinterpret it (D-V4-10, BE-60 owns the ladder).
    let scripted = UploadReport {
        outcome: UploadOutcome::RateLimited,
        http_status: Some(429),
        remote_id: None,
        retry_after_s: Some(120),
        error_text: Some("HTTP 429 Too Many Requests".to_string()),
    };
    upload.push_answer(scripted.clone());
    let report = upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        ride.as_str(),
        &key,
    )
    .expect("the report is the answer");
    assert_eq!(report, scripted);
    assert_eq!(upload.call_count(), 1);

    // A render failure is a PortError and never reaches the upload port.
    let failing_file = FakeRideFile::new();
    failing_file.fail_next(PortError::Store("the FIT writer failed".to_string()));
    let uploads = FakeUpload::new();
    let err = upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &failing_file,
        &uploads,
        ride.as_str(),
        &key,
    )
    .expect_err("the render failed");
    assert!(
        matches!(err, AppError::Port(PortError::Store(_))),
        "got {err:?}"
    );
    assert_eq!(uploads.call_count(), 0);
    assert_eq!(failing_file.call_count(), 0);

    // A port error from the upload itself is answered as the AppError's Port
    // variant (a transient transport error stays retryable).
    let failing_upload = FakeUpload::new();
    failing_upload.push_error(PortError::Disconnected(
        "the destination link dropped".to_string(),
    ));
    let err = upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &failing_upload,
        ride.as_str(),
        &key,
    )
    .expect_err("the upload port failed");
    assert!(
        matches!(err, AppError::Port(PortError::Disconnected(_))),
        "got {err:?}"
    );
    assert!(err.is_retryable(), "a dropped link is retryable");
    assert_eq!(failing_upload.call_count(), 1);
}

#[test]
fn the_default_mapping_sends_name_privacy_and_sport_type_and_no_description() {
    let mut log = InMemoryLog::default();
    let ride = seed_planned(&mut log, "ride-mapping-defaults");
    let switches = switches(true, false);
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();
    let key = Secret::new(DUMMY_KEY);

    upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &DEFAULT_FIELD_MAPPINGS,
        &file,
        &upload,
        ride.as_str(),
        &key,
    )
    .expect("the upload answers a report");

    let requests = upload.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.name.as_deref(), Some("Sweet Spot 3 × 20"));
    assert_eq!(
        request.description, None,
        "Description is off by default (DSN-07 frame): the request carries no description"
    );
    assert_eq!(request.private, Some(true), "Privacy `Private` is on");
    assert_eq!(
        request.sport_type.as_deref(),
        Some("Ride"),
        "Sport type `Ride` is on"
    );
}

#[test]
fn a_changed_mapping_applies_to_the_next_attempt_and_an_opted_out_field_is_absent() {
    use sb_ports::{FieldMappingField, SyncFieldMappingPort};
    use sb_testkit::InMemoryFieldMappings;

    let mut log = InMemoryLog::default();
    let ride = seed_planned(&mut log, "ride-mapping-changed");
    let switches = switches(true, false);
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();
    let key = Secret::new(DUMMY_KEY);

    // The stored mapping starts at the drawn defaults.
    let mut mapping = InMemoryFieldMappings::new();
    assert_eq!(
        mapping.field_mapping(SyncDestination::Intervals).unwrap(),
        sb_ports::FieldMapping::defaults(SyncDestination::Intervals)
    );
    upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &mapping,
        &file,
        &upload,
        ride.as_str(),
        &key,
    )
    .expect("the first upload answers a report");

    // The athlete changes the mapping: description on, name/privacy/sport type
    // opted out. The next attempt carries exactly that — and the opted-out
    // fields are absent (`None`), never sent empty.
    mapping
        .set_field_enabled(
            SyncDestination::Intervals,
            FieldMappingField::Description,
            true,
        )
        .unwrap();
    mapping
        .set_field_enabled(SyncDestination::Intervals, FieldMappingField::Name, false)
        .unwrap();
    mapping
        .set_field_enabled(
            SyncDestination::Intervals,
            FieldMappingField::Privacy,
            false,
        )
        .unwrap();
    mapping
        .set_field_enabled(
            SyncDestination::Intervals,
            FieldMappingField::SportType,
            false,
        )
        .unwrap();
    upload_finalised_ride(
        SyncDestination::Intervals,
        &log,
        &log,
        &switches,
        &mapping,
        &file,
        &upload,
        ride.as_str(),
        &key,
    )
    .expect("the second upload answers a report");

    let requests = upload.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[0].description, None,
        "the first attempt followed the defaults"
    );
    let second = &requests[1];
    assert_eq!(second.name, None, "the name is opted out");
    assert_eq!(
        second.description.as_deref(),
        Some("Sweet Spot 3 × 20 · 3 s"),
        "the changed mapping applies to the next attempt: the ride notes line"
    );
    assert_eq!(second.private, None, "the privacy is opted out");
    assert_eq!(second.sport_type, None, "the sport type is opted out");
}

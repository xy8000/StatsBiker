//! BE-42 — the retention policy, preview and explicit-delete use cases through
//! the in-memory doubles (DATA-09, NFR-15, Q29 = a, Q30 = a): `keepForever` on a
//! fresh store, the durable policy write as a setting that deletes nothing, the
//! calendar-month cutoff computed from `ClockPort`, an unconfirmed delete
//! refused non-retryable, and a confirmed delete that takes its instant from
//! the clock and removes the ride from history, detail and the record reader.

use sb_app::{
    AppError, DeletionReason, HistoryQuery, RetentionPolicy, Settings, delete_expired_rides,
    delete_ride, delete_ride_with_reason, retention_cutoff_epoch_ms, retention_preview,
    ride_detail, ride_history,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{
    ClockPort, HistoryPort, HistoryRange, HistorySort, RetentionPort, RideDeletion,
    RideHistoryQuery, RideLogPort,
};
use sb_testkit::{InMemoryLog, InMemorySettings, ManualClock};

const NOW_MS: u64 = 1_800_000_000_000;
const DAY_MS: u64 = 86_400_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).unwrap()
}

fn header(ride: &str, started_at_epoch_ms: u64) -> RideHeader {
    RideHeader::at_start(
        ride_id(ride),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Kickr".to_string(),
        [DeviceRole::Control, DeviceRole::Power],
    )])
    .with_free_ride()
}

fn sample(seq: u64, at_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn seed(log: &mut InMemoryLog, ride: &str, started_at_epoch_ms: u64, ended_at_ms: i64) {
    let header = header(ride, started_at_epoch_ms);
    let id = header.ride_id.clone();
    log.open_ride(&header).unwrap();
    log.append(&id, &[sample(1, 0, 200)]).unwrap();
    log.append_intervention(
        &id,
        &RideIntervention::new(
            Millis::from_millis(ended_at_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&id).unwrap();
}

fn query() -> HistoryQuery {
    HistoryQuery {
        range: HistoryRange::All,
        workout_id: None,
        sort: HistorySort::Newest,
    }
}

#[test]
fn the_fresh_settings_keep_forever_and_the_policy_write_is_a_setting() {
    let mut settings = InMemorySettings::new();
    {
        let usecase = Settings::new(&mut settings);
        let fresh = usecase.load().unwrap();
        assert_eq!(
            fresh.retention_policy,
            RetentionPolicy::KeepForever,
            "NFR-15: the fresh store keeps the raw log forever"
        );
        assert_eq!(fresh.retention_policy.word(), "keepForever");
    }
    for policy in RetentionPolicy::ALL {
        let mut usecase = Settings::new(&mut settings);
        let saved = usecase.set_retention_policy(policy).unwrap();
        assert_eq!(saved.retention_policy, policy);
        assert_eq!(saved.ftp_w.value(), 200, "the policy write keeps FTP");
        assert!(saved.ftp_is_default);
        assert_eq!(
            Settings::new(&mut settings)
                .load()
                .unwrap()
                .retention_policy,
            policy
        );
    }
    // Another setting write keeps the stored policy.
    let saved = Settings::new(&mut settings).set_ftp(watts(250)).unwrap();
    assert_eq!(saved.retention_policy, RetentionPolicy::Months6);
    assert_eq!(saved.ftp_w.value(), 250);
}

#[test]
fn the_cutoff_is_computed_from_the_clock_in_calendar_months() {
    // 2026-12-19T12:00:00Z.
    const DEC_2026_NOON_MS: u64 = 1_797_681_600_000;
    assert_eq!(
        retention_cutoff_epoch_ms(RetentionPolicy::KeepForever, DEC_2026_NOON_MS),
        None,
        "keepForever never makes a ride eligible and needs no cutoff"
    );
    assert_eq!(
        retention_cutoff_epoch_ms(RetentionPolicy::Months12, DEC_2026_NOON_MS),
        Some(1_766_145_600_000),
        "12 months before 2026-12-19T12:00:00Z is 2025-12-19T12:00:00Z"
    );
    assert_eq!(
        retention_cutoff_epoch_ms(RetentionPolicy::Months6, DEC_2026_NOON_MS),
        Some(1_781_870_400_000),
        "6 months before 2026-12-19T12:00:00Z is 2026-06-19T12:00:00Z"
    );
    assert_eq!(
        retention_cutoff_epoch_ms(RetentionPolicy::Months12, 0),
        Some(0),
        "a cutoff before the epoch saturates at 0"
    );
}

#[test]
fn retention_preview_counts_rides_older_than_the_policy_and_deletes_nothing() {
    let mut log = InMemoryLog::default();
    // 13 months old, about 8.5 months old, 5 months old and 10 days old.
    seed(&mut log, "ride-13m", NOW_MS - 396 * DAY_MS, 60_000);
    seed(&mut log, "ride-8m", NOW_MS - 260 * DAY_MS, 60_000);
    seed(&mut log, "ride-5m", NOW_MS - 152 * DAY_MS, 60_000);
    seed(&mut log, "ride-fresh", NOW_MS - 10 * DAY_MS, 60_000);
    let clock = ManualClock::new(NOW_MS);

    let months12 = retention_preview(&log, &clock, RetentionPolicy::Months12).unwrap();
    assert_eq!(months12.policy, RetentionPolicy::Months12);
    assert_eq!(
        months12
            .eligible
            .iter()
            .map(RideId::as_str)
            .collect::<Vec<_>>(),
        vec!["ride-13m"],
        "only the ride older than 12 months is counted"
    );
    assert_eq!(months12.ride_count(), 1);

    let months6 = retention_preview(&log, &clock, RetentionPolicy::Months6).unwrap();
    assert_eq!(
        months6
            .eligible
            .iter()
            .map(RideId::as_str)
            .collect::<Vec<_>>(),
        vec!["ride-13m", "ride-8m"],
        "the 13- and 8.5-month-old rides are eligible for 6 months, oldest first"
    );

    let keep = retention_preview(&log, &clock, RetentionPolicy::KeepForever).unwrap();
    assert_eq!(keep.ride_count(), 0, "keepForever counts nothing");

    // NFR-15: the preview deleted nothing — the old ride still opens in the
    // detail and history still lists all four rides.
    assert!(ride_detail(&log, &log, "ride-13m").is_ok());
    assert_eq!(ride_history(&log, &clock, &query()).unwrap().rides.len(), 4);
    assert_eq!(log.ride_deletion(&ride_id("ride-13m")).unwrap(), None);

    // Changing the policy is a setting write and deletes nothing either.
    let mut settings = InMemorySettings::new();
    Settings::new(&mut settings)
        .set_retention_policy(RetentionPolicy::Months6)
        .unwrap();
    assert_eq!(ride_history(&log, &clock, &query()).unwrap().rides.len(), 4);
}

#[test]
fn an_unconfirmed_delete_is_refused_and_changes_nothing() {
    let mut log = InMemoryLog::default();
    seed(&mut log, "ride-a", NOW_MS - 10 * DAY_MS, 60_000);
    let clock = ManualClock::new(NOW_MS);
    let record_before = log.read_record(&ride_id("ride-a")).unwrap();
    let fin_before = log.finalisation(&ride_id("ride-a")).unwrap();

    let error = delete_ride(&mut log, &clock, "ride-a", false)
        .expect_err("an unconfirmed delete is refused");
    assert!(
        matches!(error, AppError::DeleteRefused { .. }),
        "got {error:?}"
    );
    assert!(!error.is_retryable(), "an unconfirmed delete is permanent");
    assert!(error.to_string().contains("confirmation"), "{error}");

    assert_eq!(log.read_record(&ride_id("ride-a")).unwrap(), record_before);
    assert_eq!(log.finalisation(&ride_id("ride-a")).unwrap(), fin_before);
    assert_eq!(log.ride_deletion(&ride_id("ride-a")).unwrap(), None);
    assert_eq!(ride_history(&log, &clock, &query()).unwrap().rides.len(), 1);
}

#[test]
fn a_confirmed_delete_uses_the_clock_and_removes_detail_history_and_export_source() {
    let mut log = InMemoryLog::default();
    seed(&mut log, "ride-a", NOW_MS - 10 * DAY_MS, 60_000);
    seed(&mut log, "ride-b", NOW_MS - 2 * DAY_MS, 60_000);
    let clock = ManualClock::new(NOW_MS + 5_000);
    let fin_a = log.finalisation(&ride_id("ride-a")).unwrap().unwrap();

    let deletion = delete_ride(&mut log, &clock, "ride-a", true).expect("confirmed delete");
    assert_eq!(deletion.ride_id.as_str(), "ride-a");
    assert_eq!(
        deletion.deleted_at_ms,
        clock.epoch_millis(),
        "the tombstone instant comes from ClockPort"
    );
    assert_eq!(deletion.reason, DeletionReason::Athlete);
    assert_eq!(deletion.reason.word(), "athlete");
    assert_eq!(
        deletion.content_hash, fin_a.content_hash,
        "the tombstone keeps the ride's content hash"
    );
    assert_eq!(
        log.ride_deletion(&ride_id("ride-a")).unwrap(),
        Some(deletion)
    );

    // History lists only the other ride; the detail is non-retryable NotFound;
    // the record reader (export) answers None.
    let history = ride_history(&log, &clock, &query()).unwrap();
    assert_eq!(
        history
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-b"]
    );
    let error = ride_detail(&log, &log, "ride-a").expect_err("the deleted ride has no detail");
    assert!(matches!(error, AppError::RideNotFound(_)), "got {error:?}");
    assert!(!error.is_retryable());
    assert_eq!(log.read_record(&ride_id("ride-a")).unwrap(), None);

    // A second delete and an unknown ride are refused non-retryable.
    let error =
        delete_ride(&mut log, &clock, "ride-a", true).expect_err("a second delete is refused");
    assert!(!error.is_retryable(), "{error:?}");
    assert!(error.to_string().contains("already deleted"), "{error}");
    let error = delete_ride(&mut log, &clock, "ride-missing", true)
        .expect_err("an unknown ride is refused");
    assert!(!error.is_retryable(), "{error:?}");
    assert!(error.to_string().contains("not stored"), "{error}");

    // An empty ride id is refused by the domain and is not retryable.
    let error = delete_ride(&mut log, &clock, "", true).expect_err("an empty id is refused");
    assert!(!error.is_retryable(), "{error:?}");
}

#[test]
fn delete_expired_rides_deletes_the_store_eligible_set_with_the_retention_reason() {
    let mut log = InMemoryLog::default();
    // 13 months old (eligible for 12 and 6 months) and 5 months old (not).
    seed(&mut log, "ride-13m", NOW_MS - 396 * DAY_MS, 60_000);
    seed(&mut log, "ride-5m", NOW_MS - 152 * DAY_MS, 60_000);
    let clock = ManualClock::new(NOW_MS);

    // Unconfirmed: refused before anything is read or deleted.
    let refused = delete_expired_rides(&mut log, &clock, RetentionPolicy::Months12, false)
        .expect_err("an unconfirmed bulk delete is refused");
    assert!(
        matches!(refused, AppError::DeleteRefused { .. }),
        "got {refused:?}"
    );
    assert!(
        !refused.is_retryable(),
        "an unconfirmed delete is permanent"
    );
    assert_eq!(ride_history(&log, &clock, &query()).unwrap().rides.len(), 2);
    assert_eq!(log.ride_deletion(&ride_id("ride-13m")).unwrap(), None);

    // Confirmed: only the 13-month-old ride, with the retention reason and
    // the one clock instant.
    let deleted = delete_expired_rides(&mut log, &clock, RetentionPolicy::Months12, true).unwrap();
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].ride_id.as_str(), "ride-13m");
    assert_eq!(deleted[0].reason, DeletionReason::Retention);
    assert_eq!(deleted[0].deleted_at_ms, NOW_MS);
    assert_eq!(
        log.ride_deletion(&ride_id("ride-13m")).unwrap(),
        Some(deleted[0].clone())
    );
    let history = ride_history(&log, &clock, &query()).unwrap();
    assert_eq!(
        history
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-5m"]
    );
    assert_eq!(log.ride_deletion(&ride_id("ride-5m")).unwrap(), None);

    // keepForever names nothing and deletes nothing (NFR-15).
    assert!(
        delete_expired_rides(&mut log, &clock, RetentionPolicy::KeepForever, true)
            .unwrap()
            .is_empty()
    );
    assert_eq!(ride_history(&log, &clock, &query()).unwrap().rides.len(), 1);

    // A second confirmed call finds only the ineligible ride and deletes nothing.
    assert!(
        delete_expired_rides(&mut log, &clock, RetentionPolicy::Months12, true)
            .unwrap()
            .is_empty()
    );
    assert_eq!(ride_history(&log, &clock, &query()).unwrap().rides.len(), 1);
}

#[test]
fn delete_ride_with_reason_records_the_retention_word() {
    let mut log = InMemoryLog::default();
    seed(&mut log, "ride-old", NOW_MS - 400 * DAY_MS, 60_000);
    let clock = ManualClock::new(NOW_MS);
    let deletion = delete_ride_with_reason(
        &mut log,
        &clock,
        "ride-old",
        true,
        DeletionReason::Retention,
    )
    .expect("the retention delete succeeds");
    assert_eq!(
        deletion,
        RideDeletion {
            ride_id: ride_id("ride-old"),
            deleted_at_ms: NOW_MS,
            reason: DeletionReason::Retention,
            content_hash: deletion.content_hash.clone(),
        }
    );
    assert_eq!(deletion.reason.word(), "retention");
    assert_eq!(
        log.list_rides(&RideHistoryQuery {
            range: HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: HistorySort::Newest,
        })
        .unwrap(),
        Vec::new()
    );
    // The template list is empty too (a free ride never offered one anyway).
    assert!(log.list_workouts().unwrap().is_empty());
}

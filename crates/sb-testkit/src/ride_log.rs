//! The shared `RideLogPort` contract (BE-03, DATA-01, DATA-02, DATA-12,
//! DATA-13, WKT-12, WKT-17).
//!
//! [`ride_log_port_contract`] is the suite every adapter runs against its real
//! store (the SQLite adapter calls it from `tests/ride_log.rs`); the test at
//! the bottom runs the same suite against [`InMemoryLog`], so the double and
//! the database adapter cannot drift apart without failing a test. Every point
//! builds a fresh log so the checks do not depend on order.

use sb_domain::{
    AttemptOutcome, ConnectionLogEntry, ControlMode, DeviceId, DeviceRole, DeviceState, EndedBy,
    Fault, FaultClass, FaultEvent, GapCause, HrSample, HrZoneTime, ImportFormat, ImportProvenance,
    ImportSource, InterventionKind, MaxHr, MaxHrSource, Metric, Millis, NoticeLogEntry,
    NoticeLogEvent, PlanChecksum, RIDE_RECORD_SCHEMA_VERSION, ReconnectAttempt, ReconnectOutcome,
    ResolutionBy, RideDevice, RideGap, RideHeader, RideId, RideIntervention, RidePlanSnapshot,
    Sample, SetpointAttempt, SourceId, StartModeSource, Watt, ZONE_MODEL, build_plan,
    hr_zone_times, hr_zones, starter_templates,
};
use sb_ports::{PortError, RideLogPort};

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("in range")
}

fn ride_id() -> RideId {
    RideId::new("ride-0001").expect("a non-empty id")
}

fn sample(seq: u64) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(seq as i64 * 1_000),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(200 + seq as u16)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

fn header() -> RideHeader {
    RideHeader::at_start(
        ride_id(),
        1_766_000_000_000,
        watts(250),
        5,
        ControlMode::Sim,
        StartModeSource::Override,
    )
    .with_plan_checksum(PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap())
    .with_devices(vec![
        RideDevice::new(
            DeviceId::new("kickr"),
            "Wahoo Kickr",
            [DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
        ),
        RideDevice::new(
            DeviceId::new("strap-a"),
            "Garmin HR strap",
            [DeviceRole::HeartRate],
        ),
    ])
}

fn assert_store_error(result: Result<impl std::fmt::Debug, PortError>, what: &str) {
    let error = result.expect_err(what);
    assert!(
        matches!(error, PortError::Store(_)),
        "{what}: expected a loud store error, got {error:?}"
    );
    assert!(error.is_permanent(), "{what}: store errors are permanent");
}

/// The `RideLogPort` contract (BE-03). `fresh` returns a new, empty log for
/// every point — for the adapter a new temporary database file; for the
/// testkit a new [`InMemoryLog`].
pub fn ride_log_port_contract(mut fresh: impl FnMut() -> Box<dyn RideLogPort>) {
    // 1. An unopened ride has nothing and refuses writes.
    {
        let mut log = fresh();
        let ride = ride_id();
        assert_eq!(
            log.last_committed(&ride)
                .expect("unknown ride is not an error"),
            None,
            "an unopened ride has no committed sequence"
        );
        assert!(
            log.read(&ride)
                .expect("unknown ride reads empty")
                .is_empty(),
            "an unopened ride has no samples"
        );
        assert!(
            log.read_record(&ride)
                .expect("unknown ride reads no record")
                .is_none(),
            "an unopened ride has no header"
        );
        assert_store_error(log.append(&ride, &[sample(1)]), "append before open_ride");
        assert_store_error(
            log.append_intervention(
                &ride,
                &RideIntervention::new(Millis::ZERO, 0, InterventionKind::Pause),
            ),
            "intervention before open_ride",
        );
        assert_store_error(
            log.append_gap(
                &ride,
                &RideGap::new(
                    SourceId::new(DeviceId::new("kickr"), Metric::Power),
                    Millis::from_millis(1_000),
                    Millis::from_millis(5_000),
                    GapCause::NoSample,
                    1_000,
                ),
            ),
            "gap before open_ride",
        );
        assert_store_error(
            log.append_connection_entry(
                &ride,
                &ConnectionLogEntry::device(
                    Millis::ZERO,
                    DeviceId::new("kickr"),
                    DeviceState::Idle,
                    DeviceState::Scanning,
                ),
            ),
            "connection-log row before open_ride",
        );
        assert_store_error(log.finalise(&ride), "finalise before open_ride");
    }

    // 2. Opening writes the header (with devices and roles) and reads it back;
    //    a second open of the same ride is refused.
    {
        let mut log = fresh();
        let ride = ride_id();
        let expected = header();
        assert_eq!(expected.schema_version, RIDE_RECORD_SCHEMA_VERSION);
        assert_eq!(expected.zone_model, ZONE_MODEL);
        assert_eq!(expected.max_hr_bpm, None, "Q19: no max HR in v0.1");
        assert_eq!(expected.step_count, 0);
        assert_eq!(expected.effective_ftp_w.value(), 263, "250 W at 105 %");

        log.open_ride(&expected).expect("header opens the ride");
        let record = log
            .read_record(&ride)
            .expect("opened ride reads")
            .expect("opened ride has a record");
        assert_eq!(record.header, expected, "the header round-trips");
        assert_eq!(
            record.header.devices[0].roles,
            vec![DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
            "role assignment keeps its order"
        );
        assert!(record.interventions.is_empty());
        assert!(record.samples.is_empty());
        assert_eq!(
            log.last_committed(&ride).unwrap(),
            Some(0),
            "an opened ride with no samples is at sequence 0"
        );
        assert_store_error(log.open_ride(&expected), "a second header for one ride");
    }

    // 3. One append is one committed batch; samples keep their values and
    //    sequence; an empty batch changes nothing.
    {
        let mut log = fresh();
        let ride = ride_id();
        log.open_ride(&header()).unwrap();
        let mut second = sample(2);
        second.source = SourceId::new(DeviceId::new("strap-a"), Metric::HeartRate);
        second.power = None;
        second.cadence_rpm = None;
        second.heart_rate_bpm = Some(151);

        let committed = log.append(&ride, &[sample(1), second.clone()]).unwrap();
        assert_eq!(committed.ride, ride);
        assert_eq!(committed.last_seq, 2);
        assert_eq!(log.last_committed(&ride).unwrap(), Some(2));
        assert_eq!(log.read(&ride).unwrap(), vec![sample(1), second.clone()]);

        let empty = log.append(&ride, &[]).unwrap();
        assert_eq!(empty.last_seq, 2, "an empty batch is a no-op");
        assert_eq!(log.read(&ride).unwrap().len(), 2);

        log.append(&ride, &[sample(3)]).unwrap();
        assert_eq!(log.last_committed(&ride).unwrap(), Some(3));
        assert_eq!(log.read(&ride).unwrap(), vec![sample(1), second, sample(3)]);
    }

    // 4. Interventions between batches preserve the sample sequence and
    //    round-trip every kind with its timestamp and block index.
    {
        let mut log = fresh();
        let ride = ride_id();
        log.open_ride(&header()).unwrap();
        log.append(&ride, &[sample(1)]).unwrap();

        let interventions = vec![
            RideIntervention::new(Millis::from_millis(15_000), 0, InterventionKind::Pause),
            RideIntervention::new(
                Millis::from_millis(25_000),
                0,
                InterventionKind::Resume { lead_in_ms: 5_000 },
            ),
            RideIntervention::new(Millis::from_millis(40_000), 1, InterventionKind::NextBlock),
            RideIntervention::new(
                Millis::from_millis(45_000),
                1,
                InterventionKind::ModeSwitch {
                    to: ControlMode::Sim,
                },
            ),
            RideIntervention::new(
                Millis::from_millis(50_000),
                1,
                InterventionKind::ScaleStep {
                    step_count: 2,
                    effective_ftp_w: watts(268),
                },
            ),
            RideIntervention::new(
                Millis::from_millis(600_000),
                3,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        ];
        for intervention in &interventions {
            log.append_intervention(&ride, intervention)
                .expect("intervention appends");
        }
        log.append(&ride, &[sample(2), sample(3)]).unwrap();

        let record = log.read_record(&ride).unwrap().expect("stored record");
        assert_eq!(
            record.samples.iter().map(|s| s.seq).collect::<Vec<_>>(),
            vec![1, 2, 3],
            "an intervention never advances or gaps the sample sequence"
        );
        assert_eq!(record.interventions, interventions);
    }

    // 5. Finalise is idempotent: the same call twice returns the same value.
    {
        let mut log = fresh();
        let ride = ride_id();
        log.open_ride(&header()).unwrap();
        log.append(&ride, &[sample(1), sample(2)]).unwrap();
        let a = log.finalise(&ride).unwrap();
        let b = log.finalise(&ride).unwrap();
        assert_eq!(a, b, "DATA-02: finalising again returns the same value");
        assert_eq!(a.ride, ride);
        assert_eq!(a.last_seq, 2);
        assert!(!a.content_hash.is_empty(), "DATA-07: a content hash is set");
        assert_eq!(
            a.duration_ms, 2_000,
            "BE-32: the finalisation row carries the summary's duration"
        );
        assert!(
            a.ended_at_ms >= header().started_at_epoch_ms,
            "BE-32: the ending epoch time is recorded"
        );
        assert!(a.avg_power_w.is_some(), "BE-32: average power is indexed");
    }

    // 6. Gap marks round-trip through the record with their source, start, end,
    //    cause and expected period — beside the samples, never inside their
    //    sequence (BE-19, DEV-06, NFR-06, DATA-01, DATA-14).
    {
        let mut log = fresh();
        let ride = ride_id();
        log.open_ride(&header()).unwrap();
        log.append(&ride, &[sample(1), sample(2)]).unwrap();

        let kickr = SourceId::new(DeviceId::new("kickr"), Metric::Power);
        let strap = SourceId::new(DeviceId::new("strap-a"), Metric::HeartRate);
        let gaps = vec![
            RideGap::new(
                kickr.clone(),
                Millis::from_millis(2_000),
                Millis::from_millis(7_000),
                GapCause::NoSample,
                1_000,
            ),
            RideGap::new(
                kickr.clone(),
                Millis::from_millis(7_000),
                Millis::from_millis(20_000),
                GapCause::LinkLost,
                1_000,
            ),
            RideGap::new(
                strap.clone(),
                Millis::from_millis(2_000),
                Millis::from_millis(4_000),
                GapCause::OsSuspended,
                1_000,
            ),
        ];
        assert_eq!(gaps[0].missed_count(), 4, "5 s at 1 Hz misses 4 samples");
        assert_eq!(
            gaps[0].missed_samples(),
            vec![
                Millis::from_millis(3_000),
                Millis::from_millis(4_000),
                Millis::from_millis(5_000),
                Millis::from_millis(6_000)
            ]
        );
        for gap in &gaps {
            log.append_gap(&ride, gap).expect("a gap appends");
        }
        // The samples around the gaps keep their sequence: a gap mark is not
        // a sample and inserts none.
        log.append(&ride, &[sample(3)]).unwrap();
        let record = log.read_record(&ride).unwrap().expect("stored record");
        assert_eq!(record.gaps, gaps, "the gap list round-trips");
        assert_eq!(
            record.samples.iter().map(|s| s.seq).collect::<Vec<_>>(),
            vec![1, 2, 3],
            "a gap never advances or interpolates the sample sequence"
        );

        // A gap that names no missed sample is refused and writes nothing.
        let no_missed = RideGap::new(
            kickr,
            Millis::from_millis(2_000),
            Millis::from_millis(2_500),
            GapCause::NoSample,
            1_000,
        );
        assert_store_error(
            log.append_gap(&ride, &no_missed),
            "a gap naming no missed sample",
        );
        assert_eq!(
            log.read_record(&ride).unwrap().unwrap().gaps.len(),
            3,
            "the refused gap wrote no row"
        );
    }

    // 7. Connection-log rows round-trip through the record beside the samples,
    //    projected from the state machines' events (DEV-10, ERG-04, BE-20).
    {
        let mut log = fresh();
        let ride = ride_id();
        log.open_ride(&header()).unwrap();
        log.append(&ride, &[sample(1), sample(2)]).unwrap();

        let device = DeviceId::new("kickr");
        let entries = vec![
            ConnectionLogEntry::device(
                Millis::from_millis(250),
                device.clone(),
                DeviceState::Connecting,
                DeviceState::Ready,
            ),
            ConnectionLogEntry::from_setpoint_attempt(&SetpointAttempt {
                at: Millis::from_millis(1_000),
                target: watts(200),
                write: 1,
                outcome: AttemptOutcome::Refused {
                    code: Some(2),
                    permanent: true,
                },
            }),
            ConnectionLogEntry::from_fault_event(&FaultEvent::Detected {
                at: Millis::from_millis(1_500),
                fault: Fault::WriteTimeout,
                class: FaultClass::Transient,
                target: watts(200),
                measured_w: Some(watts(150)),
            }),
            ConnectionLogEntry::from_notice_log_entry(&NoticeLogEntry {
                at: Millis::from_millis(2_000),
                notice_id: "erg-write_timeout-1".to_owned(),
                event: NoticeLogEvent::AnnouncementCleared,
            }),
            ConnectionLogEntry::from_fault_event(&FaultEvent::Resolved {
                at: Millis::from_millis(3_000),
                fault: Fault::WriteTimeout,
                by: ResolutionBy::System,
            }),
            ConnectionLogEntry::from_reconnect_attempt(&ReconnectAttempt {
                device,
                attempt: 2,
                at: Millis::from_millis(4_000),
                delay_ms: 2_000,
                outcome: ReconnectOutcome::Failed { permanent: false },
                control_reacquired: false,
                target_reapplied: None,
            }),
        ];
        for entry in &entries {
            log.append_connection_entry(&ride, entry)
                .expect("a connection-log row appends");
        }
        // The rows never touch the sample sequence.
        log.append(&ride, &[sample(3)]).unwrap();
        let record = log.read_record(&ride).unwrap().expect("stored record");
        assert_eq!(
            record.connection_log, entries,
            "the connection log round-trips every kind in order"
        );
        assert_eq!(
            record.samples.iter().map(|s| s.seq).collect::<Vec<_>>(),
            vec![1, 2, 3],
            "a connection-log row is not a sample"
        );

        // A negative timestamp is refused and writes nothing.
        let negative = ConnectionLogEntry::device(
            Millis::from_millis(-1),
            DeviceId::new("kickr"),
            DeviceState::Idle,
            DeviceState::Scanning,
        );
        assert_store_error(
            log.append_connection_entry(&ride, &negative),
            "a negative connection-log timestamp",
        );
        assert_eq!(
            log.read_record(&ride)
                .unwrap()
                .unwrap()
                .connection_log
                .len(),
            entries.len(),
            "the refused row wrote nothing"
        );
    }

    // 8. An opened ride is unfinished until it is finalised; the finalisation
    //    is durable and idempotent, and a finalised ride is never offered
    //    again (DATA-01, DATA-02, BE-27).
    {
        let mut log = fresh();
        assert_eq!(
            log.unfinished_ride()
                .expect("an empty store is not an error"),
            None,
            "nothing stored, nothing unfinished"
        );
        let ride = ride_id();
        assert_eq!(
            log.finalisation(&ride).unwrap(),
            None,
            "an unknown ride has no finalisation row (BE-35)"
        );
        log.open_ride(&header()).unwrap();
        assert_eq!(
            log.unfinished_ride().unwrap(),
            Some(ride.clone()),
            "an opened ride with no finalisation is the unfinished ride"
        );
        assert_eq!(
            log.finalisation(&ride).unwrap(),
            None,
            "an opened ride that was never finalised has no finalisation row"
        );
        log.append(&ride, &[sample(1), sample(2)]).unwrap();
        assert_eq!(
            log.unfinished_ride().unwrap(),
            Some(ride.clone()),
            "samples alone do not finish a ride"
        );

        let first = log.finalise(&ride).unwrap();
        assert_eq!(first.last_seq, 2);
        assert_eq!(
            log.finalisation(&ride).unwrap(),
            Some(first.clone()),
            "the finalisation read answers the index row `finalise` wrote (BE-35)"
        );
        assert_eq!(
            log.unfinished_ride().unwrap(),
            None,
            "a finalised ride is no longer unfinished"
        );
        assert_eq!(
            log.finalise(&ride).unwrap(),
            first,
            "the second finalise returns the same value (DATA-02)"
        );

        // A second ride opened later is the unfinished one; finalising it too
        // leaves nothing unfinished.
        let second_id = RideId::new("ride-0002").unwrap();
        let mut second_header = header();
        second_header.ride_id = second_id.clone();
        second_header.started_at_epoch_ms += 60_000;
        log.open_ride(&second_header).unwrap();
        assert_eq!(
            log.unfinished_ride().unwrap(),
            Some(second_id.clone()),
            "the newest unfinalised ride is offered"
        );
        log.finalise(&second_id).unwrap();
        assert_eq!(log.unfinished_ride().unwrap(), None);
    }

    // 9. A planned ride stores its executed plan snapshot with the header in
    //    one transaction (BE-27 follow-up, BE-33, DATA-01, WKT-10): the
    //    snapshot the use case took at Start round-trips unchanged, its
    //    `plan_checksum` equals the header's `plan_checksum`, a mismatching
    //    plan is refused and opens no ride, a free ride cannot store a plan,
    //    and a ride opened without a plan (a free ride or a pre-migration
    //    record) reads `plan: None`.
    {
        let mut log = fresh();
        let templates = starter_templates();
        let plan = build_plan(&templates[0], None).unwrap();
        let other_plan = build_plan(&templates[1], None).unwrap();
        assert_ne!(plan.checksum(), other_plan.checksum());
        let snapshot = RidePlanSnapshot::from_plan(&plan);

        let ride = RideId::new("ride-0003").unwrap();
        let mut planned = header();
        planned.ride_id = ride.clone();
        planned.started_at_epoch_ms += 120_000;
        planned.plan_checksum = Some(plan.checksum());
        log.open_planned_ride(&planned, &snapshot)
            .expect("a planned ride opens with its plan");
        let record = log.read_record(&ride).unwrap().expect("stored record");
        assert_eq!(
            record.plan.as_ref(),
            Some(&snapshot),
            "the executed plan snapshot round-trips with every block and target"
        );
        assert_eq!(
            record.plan.as_ref().map(|stored| stored.plan_checksum),
            record.header.plan_checksum,
            "the stored plan and the header's plan checksum agree"
        );

        // A plan whose checksum does not match the header is refused before
        // anything is written.
        let mut mismatched = planned.clone();
        mismatched.ride_id = RideId::new("ride-0004").unwrap();
        mismatched.started_at_epoch_ms += 60_000;
        mismatched.plan_checksum = Some(other_plan.checksum());
        assert_store_error(
            log.open_planned_ride(&mismatched, &snapshot),
            "a plan that does not match the header checksum",
        );
        assert!(
            log.read_record(&mismatched.ride_id).unwrap().is_none(),
            "the refused plan opened no ride"
        );

        // A free ride carries no plan; a planned header without a checksum is
        // refused as the header contract already demands.
        let free = RideHeader::at_start(
            RideId::new("ride-0005").unwrap(),
            1_766_000_000_000,
            watts(250),
            0,
            ControlMode::Sim,
            StartModeSource::Override,
        )
        .with_free_ride();
        assert_store_error(
            log.open_planned_ride(&free, &snapshot),
            "a plan on a free ride",
        );

        // A ride opened through open_ride (a free ride, a pre-migration
        // record) carries no plan and still reads back as before.
        let bare = header();
        log.open_ride(&bare).unwrap();
        assert_eq!(
            log.read_record(&bare.ride_id).unwrap().unwrap().plan,
            None,
            "a ride without a stored plan reads plan: None"
        );
    }

    // 10. Max HR and its source on the ride header, and the per-ride HR-zone
    //     times of Q35 = b (ANA-12, BE-39): a header opened with a stored
    //     max HR and source round-trips both; a ride opened without a max HR
    //     stores nulls; the first finalise stores the five band times of
    //     BE-30's `hr_zone_times` over the resolved heart-rate series, none
    //     for a ride without a max HR, and a second finalise adds no second
    //     set.
    {
        let mut log = fresh();
        let ride = RideId::new("ride-0006").unwrap();
        let max_hr = MaxHr::measured(185).unwrap();
        let mut with_hr = header();
        with_hr.ride_id = ride.clone();
        with_hr.started_at_epoch_ms += 300_000;
        with_hr = with_hr.with_max_hr(Some(max_hr));
        log.open_ride(&with_hr).unwrap();

        let stored = log.read_record(&ride).unwrap().expect("stored ride");
        assert_eq!(
            stored.header.max_hr_bpm,
            Some(185),
            "the header copies the max HR at Start"
        );
        assert_eq!(
            stored.header.max_hr_source,
            Some(MaxHrSource::Measured),
            "the header copies the source at Start"
        );

        let hr_sample = |seq: u64, at_ms: i64, bpm: u8| Sample {
            seq,
            at: Millis::from_millis(at_ms),
            source: SourceId::new(DeviceId::new("strap-a"), Metric::HeartRate),
            power: None,
            cadence_rpm: None,
            heart_rate_bpm: Some(bpm),
            speed_kmh: None,
        };
        // Five 1 Hz readings on the resolved heart-rate source (strap-a):
        // 100, 100 (band 1 at 185: 93–111), 120 (band 2), 140 (band 3),
        // 140 (owns nothing).
        log.append(
            &ride,
            &[
                hr_sample(1, 0, 100),
                hr_sample(2, 1_000, 100),
                hr_sample(3, 2_000, 120),
                hr_sample(4, 3_000, 140),
                hr_sample(5, 4_000, 140),
            ],
        )
        .unwrap();
        assert!(
            log.hr_zone_times(&ride).unwrap().is_empty(),
            "no HR-zone rows before the ride is finalised"
        );

        log.finalise(&ride).unwrap();
        let expected_zones = hr_zones(Some(185)).unwrap();
        let expected: Vec<HrZoneTime> = hr_zone_times(
            &[
                HrSample {
                    at: Millis::from_millis(0),
                    bpm: 100,
                },
                HrSample {
                    at: Millis::from_millis(1_000),
                    bpm: 100,
                },
                HrSample {
                    at: Millis::from_millis(2_000),
                    bpm: 120,
                },
                HrSample {
                    at: Millis::from_millis(3_000),
                    bpm: 140,
                },
                HrSample {
                    at: Millis::from_millis(4_000),
                    bpm: 140,
                },
            ],
            &expected_zones,
        )
        .to_vec();
        let rows = log.hr_zone_times(&ride).unwrap();
        assert_eq!(
            rows, expected,
            "the finalise stores BE-30's five band times over the resolved HR series"
        );
        assert_eq!(rows.len(), 5);
        assert_eq!(
            rows.iter().map(|row| row.duration_ms).sum::<i64>(),
            4_000,
            "the one-Hz series' elapsed time is fully attributed"
        );
        assert_eq!(
            rows,
            vec![
                HrZoneTime {
                    index: 1,
                    duration_ms: 2_000
                },
                HrZoneTime {
                    index: 2,
                    duration_ms: 1_000
                },
                HrZoneTime {
                    index: 3,
                    duration_ms: 1_000
                },
                HrZoneTime {
                    index: 4,
                    duration_ms: 0
                },
                HrZoneTime {
                    index: 5,
                    duration_ms: 0
                },
            ]
        );

        // A second finalise writes no second set (and no second index row).
        log.finalise(&ride).unwrap();
        assert_eq!(
            log.hr_zone_times(&ride).unwrap(),
            expected,
            "a second finalise leaves the stored band times alone"
        );

        // A header written without a max HR stores nulls and no zone rows.
        let no_hr = RideId::new("ride-0007").unwrap();
        let mut plain = header();
        plain.ride_id = no_hr.clone();
        plain.started_at_epoch_ms += 600_000;
        log.open_ride(&plain).unwrap();
        let stored = log.read_record(&no_hr).unwrap().expect("stored ride");
        assert_eq!(stored.header.max_hr_bpm, None);
        assert_eq!(stored.header.max_hr_source, None, "no max HR, no source");
        log.append(&no_hr, &[sample(1), sample(2)]).unwrap();
        log.finalise(&no_hr).unwrap();
        assert!(
            log.hr_zone_times(&no_hr).unwrap().is_empty(),
            "a ride finalised with no max HR stores zero HR-zone rows"
        );
    }

    // 11. Import provenance on the ride header (SYNC-10, DATA-11, BE-82): an
    //     imported ride opened with its provenance reads back the source, the
    //     activity id and the format, its samples at their own timestamps and
    //     no plan / no FTP snapshot / no control claim; a ride this app
    //     recorded reads no provenance; opening the same imported ride twice
    //     is refused like any other header.
    {
        let mut log = fresh();
        let ride = RideId::new("import-garmin-1234567890").expect("a non-empty id");
        let provenance =
            ImportProvenance::new(ImportSource::Garmin, "1234567890", ImportFormat::Fit)
                .expect("a valid provenance");
        let imported = RideHeader::at_start(
            ride.clone(),
            1_767_000_000_000,
            Watt::ZERO,
            0,
            ControlMode::Sim,
            StartModeSource::Carried,
        )
        .with_import_source(provenance.clone())
        .with_devices(vec![RideDevice::new(
            DeviceId::new("garmin-edge-830"),
            "Garmin Edge 830",
            [
                DeviceRole::Power,
                DeviceRole::Cadence,
                DeviceRole::HeartRate,
            ],
        )]);
        assert_eq!(imported.validate_snapshot(), Ok(()));
        log.open_ride(&imported).unwrap();
        log.append(&ride, &[sample(1), sample(2)]).unwrap();
        log.finalise(&ride).unwrap();

        let stored = log
            .read_record(&ride)
            .unwrap()
            .expect("the imported ride is stored");
        assert_eq!(
            stored.header.import_source,
            Some(provenance),
            "the provenance round-trips through the store"
        );
        assert_eq!(stored.header.ride_id, ride);
        assert_eq!(stored.header.started_at_epoch_ms, 1_767_000_000_000);
        assert_eq!(stored.header.base_ftp_w, Watt::ZERO);
        assert!(
            !stored.header.carries_ftp_snapshot(),
            "an imported ride carries no FTP snapshot (ANA-10)"
        );
        assert_eq!(stored.header.devices, imported.devices);
        assert_eq!(
            stored.samples,
            vec![sample(1), sample(2)],
            "the samples at their own timestamps"
        );
        assert_eq!(stored.plan, None, "an imported ride has no plan");
        assert_eq!(stored.header.plan_checksum, None);
        assert!(stored.interventions.is_empty());
        assert_store_error(
            log.open_ride(&imported),
            "the same imported ride opened twice",
        );

        let recorded = ride_id();
        log.open_ride(&header()).unwrap();
        assert_eq!(
            log.read_record(&recorded)
                .unwrap()
                .expect("the recorded ride is stored")
                .header
                .import_source,
            None,
            "a ride this app recorded carries no import provenance"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InMemoryLog;

    #[test]
    fn the_in_memory_log_passes_the_ride_log_port_contract() {
        ride_log_port_contract(|| Box::new(InMemoryLog::default()));
    }
}

//! BE-19 — DEV-06, NFR-06: gaps recorded with cause, never interpolated, over
//! the deterministic `sb-adapter-sim` and the real SQLite ride record on a
//! hand-advanced clock.
//!
//! The first test scripts the sim's `Delay` fault: a 5 s hole in the trainer's
//! 1 Hz stream records start, end and cause (`no_sample`), names exactly the
//! four expected samples that did not arrive, keeps the sample sequence
//! contiguous and inserts no synthetic sample — and the gap list round-trips
//! through the reopened database.
//!
//! The second test scripts the sim's `Drop` fault: while the reconnect ladder
//! runs, the trainer's gap reads `link_lost`; the sample that returns closes
//! it and the ride keeps one id and one contiguous sequence.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a); without the
//! feature this target compiles to zero tests.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::time::Duration;

use sb_adapter_sim::{Fault, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::{SessionHost, SessionPorts, SessionSettings, SessionState, WorkoutLibrary};
use sb_domain::{
    DeviceId, GapCause, Metric, Millis, RideGap, Segment, SegmentKind, SourceId, Target,
    TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::RideLogPort;
use sb_testkit::ManualClock;

const EPOCH_MS: u64 = 1_797_444_000_000;

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sb-gaps-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn open_store(&self) -> SqliteStore {
        SqliteStore::open_in_data_dir(&self.0).expect("the store opens in the temp dir")
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn ms(v: i64) -> Millis {
    Millis::from_millis(v)
}

fn trainer_source() -> SourceId {
    SourceId::new(
        DeviceId::new(sb_adapter_sim::DEFAULT_DEVICE_ID),
        Metric::Power,
    )
}

fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-gaps-sim").unwrap(),
        "Gap sim",
        "One steady block for the DEV-06 simulated-fault tests.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Work,
            label: "Steady".into(),
            duration_s: 600,
            target: TargetSpec::Power(Target::PercentFtp(100)),
            cadence_rpm: None,
        })],
    )
    .unwrap()
}

fn with_ports<T>(
    trainer: &mut SimTrainer,
    log: &mut SqliteStore,
    clock: &ManualClock,
    action: impl FnOnce(&mut SessionPorts<'_>) -> T,
) -> T {
    let mut ports = SessionPorts::new(trainer, log, clock);
    action(&mut ports)
}

fn start(
    host: &mut SessionHost,
    trainer: &mut SimTrainer,
    log: &mut SqliteStore,
    clock: &ManualClock,
) -> sb_app::SessionSnapshot {
    with_ports(trainer, log, clock, |ports| {
        host.pair(ports, Duration::from_millis(50))
            .expect("the simulator pairs")
    });
    host.choose("test-gaps-sim").unwrap();
    with_ports(trainer, log, clock, |ports| host.go(ports)).expect("GO starts the ride")
}

/// DEV-06, NFR-06 with the sim's `Delay` fault: a 5 s gap records start, end
/// and cause, names exactly the missed samples, keeps the sample sequence
/// contiguous, inserts no synthetic sample, and round-trips through the
/// stored record.
#[test]
fn sim_delay_fault_records_a_five_second_gap_and_round_trips_through_the_record() {
    let dir = DataDir::new("delay");
    let mut trainer = SimTrainer::new();
    let mut log = dir.open_store();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
        SessionSettings::default(),
    );
    let started = start(&mut host, &mut trainer, &mut log, &clock);
    let ride_id = started.ride_id.clone().expect("a ride id exists");

    // Four healthy 1 Hz samples at 1, 2, 3 and 4 s.
    for _ in 0..4 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
        assert_eq!(
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
            1
        );
    }
    assert!(host.gaps().is_empty());

    // The delayed sample: the poll at 5 s returns nothing and the sim's own
    // clock jumps 5 s ahead; the next sample arrives at 9 s ride time.
    trainer.script_fault(Fault::Delay { ms: 5_000 });
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        0,
        "the delayed poll delivers no sample at 5 s"
    );
    clock.advance_ms(4_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let stale = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let live = stale.live.expect("a running ride has a live readout");
    assert!(
        live.power.stale,
        "the silent source is stale, not shown as live"
    );
    assert_eq!(live.power.age_ms, Some(5_000));
    assert_eq!(
        live.power.value,
        Some(watts(200)),
        "the last value, marked stale"
    );
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1,
        "the delayed sample arrives at 9 s"
    );

    let gaps = host.gaps().to_vec();
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        gaps[0],
        RideGap::new(
            trainer_source(),
            ms(4_000),
            ms(9_000),
            GapCause::NoSample,
            1_000
        )
    );
    assert_eq!(gaps[0].duration_ms(), 5_000);
    assert_eq!(
        gaps[0].missed_samples(),
        vec![ms(5_000), ms(6_000), ms(7_000), ms(8_000)],
        "exactly the four expected 1 Hz samples that were missed"
    );

    // The ride keeps running with one id and the sequence stays contiguous.
    let after = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(after.state, SessionState::Running);
    assert_eq!(after.ride_id.as_ref(), Some(&ride_id));
    assert_eq!(after.samples, 5, "five real samples, no synthetic one");
    with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports))
        .expect("the ride finalises");
    drop(log);

    // The reopened database still holds the gap list beside the real samples.
    let reopened = dir.open_store();
    let record = reopened
        .read_record(&ride_id)
        .expect("the store reads")
        .expect("the ride is stored");
    assert_eq!(
        record.gaps, gaps,
        "the gap list round-trips through the record"
    );
    assert_eq!(
        record.samples.iter().map(|s| s.seq).collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5]
    );
    assert_eq!(
        record
            .samples
            .iter()
            .map(|s| s.at.as_millis())
            .collect::<Vec<_>>(),
        vec![1_000, 2_000, 3_000, 4_000, 9_000],
        "a hole in the timestamps, never a filled one"
    );
    assert!(
        record
            .samples
            .iter()
            .all(|s| !(4_000 < s.at.as_millis() && s.at.as_millis() < 9_000)),
        "no synthetic sample was interpolated into the gap"
    );
}

/// DEV-06, DEV-07 with the sim's `Drop` fault: the gap that opens while the
/// reconnect ladder runs reads `link_lost`, names the missed samples, and
/// closes when the link returns with the next contiguous sample.
#[test]
fn sim_drop_fault_records_a_gap_with_cause_link_lost_until_the_sample_returns() {
    let dir = DataDir::new("drop");
    let mut trainer = SimTrainer::new();
    let mut log = dir.open_store();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
        SessionSettings::default(),
    );
    let started = start(&mut host, &mut trainer, &mut log, &clock);
    let ride_id = started.ride_id.clone().expect("a ride id exists");

    // Three healthy samples at 1, 2 and 3 s.
    for _ in 0..3 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
        assert_eq!(
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
            1
        );
    }

    // 4 s: the link drops; the next two reconnect attempts (5 s, 7 s) fail
    // and the third (11 s) reconnects.
    trainer.script_fault(Fault::Drop);
    trainer.script_fault(Fault::Connect);
    trainer.script_fault(Fault::Connect);
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).is_err(),
        "the scripted drop surfaces as the dropped poll"
    );
    assert!(host.reconnecting());

    // Walk on: attempts at 5, 7 and 11 s, then the sample returns at 11 s.
    for second in 5_i64..=11 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
        let pumped = with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1));
        if second < 11 {
            assert!(pumped.is_err(), "still lost at {second} s");
            assert!(host.gaps().is_empty(), "the gap closes with the sample");
        } else {
            assert_eq!(pumped.unwrap(), 1, "the reconnect tick delivers the sample");
        }
    }
    assert!(!host.reconnecting());

    let gaps = host.gaps().to_vec();
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        gaps[0],
        RideGap::new(
            trainer_source(),
            ms(3_000),
            ms(11_000),
            GapCause::LinkLost,
            1_000
        ),
        "the cause names the lost link"
    );
    assert_eq!(
        gaps[0].missed_samples(),
        vec![
            ms(4_000),
            ms(5_000),
            ms(6_000),
            ms(7_000),
            ms(8_000),
            ms(9_000),
            ms(10_000)
        ]
    );
    assert_eq!(gaps[0].missed_count(), 7);

    with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports))
        .expect("the ride finalises");
    drop(log);
    let reopened = dir.open_store();
    let record = reopened
        .read_record(&ride_id)
        .expect("the store reads")
        .expect("the ride is stored");
    assert_eq!(
        record.gaps, gaps,
        "the gap list round-trips through the record"
    );
    assert_eq!(
        record.samples.iter().map(|s| s.seq).collect::<Vec<_>>(),
        vec![1, 2, 3, 4],
        "one ride, one contiguous sequence, no synthetic sample"
    );
    assert_eq!(record.samples[3].at, ms(11_000));
    assert_eq!(record.samples[3].power, Some(watts(200)));
}

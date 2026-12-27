//! Operator rule 2026-12-27 (ANA-12, BE-39): a max-HR change during a running
//! ride acts at once — the running ride's five heart-rate zones re-derive from
//! the new max HR (value and source), in the settings view and in the running
//! session snapshot.

use sb_app::{SessionHost, SessionPorts, SessionSettings, WorkoutLibrary};
use sb_domain::{
    MaxHr, MaxHrSource, Segment, SegmentKind, Target, TargetSpec, TemplatePart, Watt, WorkoutId,
    WorkoutTemplate, hr_zones,
};
use sb_ports::Capabilities;
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-max-hr").unwrap(),
        "Max HR running test",
        "One long block for the mid-ride max-HR tests.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Work,
            label: "Work".to_owned(),
            duration_s: 60,
            target: TargetSpec::Power(Target::PercentFtp(80)),
            cadence_rpm: None,
        })],
    )
    .unwrap()
}

fn band_bpms(
    host: &mut SessionHost,
    ports: &mut SessionPorts<'_>,
) -> (Option<u8>, Option<&'static str>, Vec<(u16, u16)>) {
    let snapshot = host.snapshot(ports);
    let bands: Vec<(u16, u16)> = snapshot
        .hr_zones
        .iter()
        .map(|band| (band.low_bpm, band.high_bpm))
        .collect();
    (snapshot.max_hr_bpm, snapshot.max_hr_source, bands)
}

#[test]
fn a_max_hr_change_while_running_rederives_the_five_hr_zones_immediately() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Default::default()
    });
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
        SessionSettings::new(watts(200)),
    );
    host.choose("test-max-hr").unwrap();

    // Before GO: no max HR stored, no bands.
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let (bpm, source, bands) = band_bpms(&mut host, &mut ports);
        assert_eq!(bpm, None, "ANA-12: no default max HR");
        assert_eq!(source, None);
        assert!(bands.is_empty(), "no max HR means no bands");
        host.go(&mut ports).unwrap();
    }
    assert_eq!(trainer.writes, vec![watts(160)], "80 % of 200 W at GO");

    // A measured max HR arrives mid-ride: the five bands exist at once.
    host.set_max_hr(Some(MaxHr::measured(180).unwrap()));
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let snapshot = host.snapshot(&mut ports);
        assert_eq!(snapshot.max_hr_bpm, Some(180));
        assert_eq!(snapshot.max_hr_source, Some("measured"));
        assert_eq!(snapshot.hr_zones.len(), 5);
        assert_eq!(snapshot.hr_zones, hr_zones(Some(180)).unwrap().to_vec());
    }

    // A new estimated max HR re-derives the bands from the new value at once
    // (and carries the new source); the ride itself is untouched.
    host.set_max_hr(Some(MaxHr::estimated(190).unwrap()));
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let snapshot = host.snapshot(&mut ports);
        assert_eq!(snapshot.max_hr_bpm, Some(190));
        assert_eq!(snapshot.max_hr_source, Some("estimated"));
        assert_eq!(snapshot.hr_zones.len(), 5);
        assert_eq!(snapshot.hr_zones, hr_zones(Some(190)).unwrap().to_vec());
        assert_eq!(
            snapshot.hr_zones[4].high_bpm, 190,
            "the top band follows the new max HR, not the old 180"
        );
        assert_eq!(snapshot.target_w, Some(watts(160)), "the target stays");
        assert_eq!(snapshot.max_hr_source, Some(MaxHrSource::Estimated.word()));
    }
    assert_eq!(
        trainer.writes,
        vec![watts(160)],
        "a max-HR change writes no setpoint"
    );
}

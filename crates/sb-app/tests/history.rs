//! BE-34 — the history use case computes the 30-day cutoff from `ClockPort`
//! and applies range, template filter and sort through `HistoryPort`
//! (DATA-03, Q31 = a, Q33 = a).

use sb_app::{HISTORY_WINDOW_30_DAYS_MS, HistoryQuery, history_cutoff_epoch_ms, ride_history};
use sb_domain::{
    ControlMode, DeviceId, EndedBy, InterventionKind, Metric, Millis, RideHeader, RideId,
    RideIntervention, RidePlanSnapshot, Sample, StartModeSource, Watt, WorkoutTemplate, build_plan,
    starter_templates,
};
use sb_ports::{ClockPort, HistoryPort, HistoryRange, HistorySort, RideLogPort};
use sb_testkit::{InMemoryLog, ManualClock};

const NOW_MS: u64 = 1_800_000_000_000;
const DAY_MS: u64 = 86_400_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn seed_ride(
    log: &mut InMemoryLog,
    raw_id: &str,
    started_at_epoch_ms: u64,
    duration_ms: i64,
    template: Option<&WorkoutTemplate>,
) {
    let ride = RideId::new(raw_id).unwrap();
    let mut header = RideHeader::at_start(
        ride.clone(),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    );
    match template {
        Some(template) => {
            let plan = build_plan(template, None).unwrap();
            let snapshot = RidePlanSnapshot::from_plan(&plan);
            header.plan_checksum = Some(plan.checksum());
            log.open_planned_ride(&header, &snapshot).unwrap();
        }
        None => {
            // A free ride: no plan and no checksum.
            header = header.with_free_ride();
            log.open_ride(&header).unwrap();
        }
    }
    let sample = Sample {
        seq: 1,
        at: Millis::from_millis(0),
        source: sb_domain::SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(200)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    };
    log.append(&ride, &[sample]).unwrap();
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(duration_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&ride).unwrap();
}

fn query(range: HistoryRange, workout_id: Option<&str>, sort: HistorySort) -> HistoryQuery {
    HistoryQuery {
        range,
        workout_id: workout_id.map(str::to_string),
        sort,
    }
}

#[test]
fn the_30_day_cutoff_comes_from_the_clock_and_moves_with_it() {
    const DAY: u64 = DAY_MS;
    let templates = starter_templates();
    let mut log = InMemoryLog::default();
    // Ended 31 days ago: outside the window.
    seed_ride(
        &mut log,
        "ride-old",
        NOW_MS - 31 * DAY - 10_000,
        10_000,
        Some(&templates[0]),
    );
    // Ended exactly at the cutoff (now - 30 days): inclusive.
    seed_ride(
        &mut log,
        "ride-border",
        NOW_MS - HISTORY_WINDOW_30_DAYS_MS - 5_000,
        5_000,
        Some(&templates[0]),
    );
    // Ended two days ago: inside the window.
    seed_ride(
        &mut log,
        "ride-new",
        NOW_MS - 2 * DAY,
        60_000,
        Some(&templates[1]),
    );

    let clock = ManualClock::new(NOW_MS);
    let all = ride_history(
        &log,
        &clock,
        &query(HistoryRange::All, None, HistorySort::Newest),
    )
    .unwrap();
    assert_eq!(
        all.rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-new", "ride-border", "ride-old"]
    );
    assert_eq!(all.matched_count(), 3);
    assert_eq!(all.workouts.len(), 2);

    let days30 = ride_history(
        &log,
        &clock,
        &query(HistoryRange::Days30, None, HistorySort::Newest),
    )
    .unwrap();
    assert_eq!(
        days30
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-new", "ride-border"],
        "the boundary ride is included by the inclusive cutoff"
    );
    assert_eq!(days30.matched_count(), 2);

    // The window is recomputed from the clock on every call: ten seconds
    // later the boundary ride is one instant outside it.
    let later_clock = ManualClock::new(NOW_MS + 10_000);
    let later = ride_history(
        &log,
        &later_clock,
        &query(HistoryRange::Days30, None, HistorySort::Newest),
    )
    .unwrap();
    assert_eq!(
        later
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-new"]
    );

    // Oldest sort and the template filter are applied by the port.
    let oldest = ride_history(
        &log,
        &clock,
        &query(HistoryRange::All, None, HistorySort::Oldest),
    )
    .unwrap();
    assert_eq!(
        oldest
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-old", "ride-border", "ride-new"]
    );
    let template1 = ride_history(
        &log,
        &clock,
        &query(
            HistoryRange::All,
            Some(templates[1].id.as_str()),
            HistorySort::Newest,
        ),
    )
    .unwrap();
    assert_eq!(
        template1
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-new"]
    );

    assert_eq!(clock.epoch_millis(), NOW_MS);
    assert_eq!(
        history_cutoff_epoch_ms(HistoryRange::Days30, NOW_MS),
        Some(NOW_MS - 30 * DAY)
    );
    assert_eq!(history_cutoff_epoch_ms(HistoryRange::All, NOW_MS), None);
    assert_eq!(
        history_cutoff_epoch_ms(HistoryRange::Days30, 1_000),
        Some(0),
        "the cutoff saturates at zero rather than wrapping"
    );
}

#[test]
fn a_template_filter_excludes_plan_less_and_free_rides() {
    let templates = starter_templates();
    let mut log = InMemoryLog::default();
    let started = NOW_MS - DAY_MS;
    seed_ride(
        &mut log,
        "ride-planned",
        started,
        60_000,
        Some(&templates[0]),
    );
    // Plan-less (no plan row, placeholder checksum header) and free.
    let bare = RideId::new("ride-planless").unwrap();
    let placeholder = sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap();
    let mut bare_header = RideHeader::at_start(
        bare.clone(),
        started + 1_000,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(placeholder);
    log.open_ride(&bare_header).unwrap();
    log.append_intervention(
        &bare,
        &RideIntervention::new(
            Millis::from_millis(30_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&bare).unwrap();
    let free = RideId::new("ride-free").unwrap();
    bare_header.ride_id = free.clone();
    bare_header.started_at_epoch_ms = started + 2_000;
    bare_header.free_ride = true;
    bare_header.plan_checksum = None;
    log.open_ride(&bare_header).unwrap();
    log.append_intervention(
        &free,
        &RideIntervention::new(
            Millis::from_millis(20_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&free).unwrap();

    let clock = ManualClock::new(NOW_MS);
    let all = ride_history(
        &log,
        &clock,
        &query(HistoryRange::All, None, HistorySort::Newest),
    )
    .unwrap();
    assert_eq!(all.rides.len(), 3);
    assert_eq!(all.workouts.len(), 1);

    let filtered = ride_history(
        &log,
        &clock,
        &query(
            HistoryRange::All,
            Some(templates[0].id.as_str()),
            HistorySort::Newest,
        ),
    )
    .unwrap();
    assert_eq!(
        filtered
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-planned"]
    );
    // The port/suite itself also sees the plan-less row as plan-less.
    let planless_row = log
        .list_rides(&sb_ports::RideHistoryQuery {
            range: HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: HistorySort::Newest,
        })
        .unwrap();
    assert_eq!(
        planless_row
            .iter()
            .find(|ride| ride.ride_id.as_str() == "ride-planless")
            .map(|ride| (ride.has_plan, ride.free_ride, ride.workout_name.clone())),
        Some((false, false, None))
    );
}

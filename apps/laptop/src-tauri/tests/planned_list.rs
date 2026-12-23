//! BE-24 — WKT-20 / §8.6 / §8.10 at the laptop shell: the planned list read,
//! the today-first pre-selection, an entry whose template file was deleted
//! staying listed but not choosable, and the last-ridden value written when a
//! ride starts.
//!
//! Driven through the shell's public command surface over the simulator and a
//! temporary data dir with a hand-advanced `ManualClock` (no wall clock, no
//! webview). Only the `sim` build has a trainer to ride against (Q9 = a).

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_domain::{CalendarDate, WorkoutId};
use sb_ports::{PlannedEntry, PlannedEntryPort};
use sb_shell_laptop::{Runtime, Shell, local_date, wire};
use sb_testkit::ManualClock;

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sb-planned-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 2026-12-16 18:00 UTC — a date in December, so `+/- 24 h` never crosses a
/// daylight-saving shift in the zones the tests run in.
const EPOCH_MS: u64 = 1_797_444_000_000;

/// A tick period long enough that the background thread never fires during
/// the deterministic command calls.
const SLOW_TICK: Duration = Duration::from_secs(600);

fn clock_at_epoch() -> Arc<ManualClock> {
    Arc::new(ManualClock::new(EPOCH_MS))
}

fn date_at(epoch_ms: u64) -> CalendarDate {
    local_date(epoch_ms).expect("the test instants are in calendar range")
}

fn today() -> CalendarDate {
    date_at(EPOCH_MS)
}

fn day_offset(days: i64) -> CalendarDate {
    let millis = i64::try_from(EPOCH_MS).unwrap() + days * 86_400_000;
    date_at(millis as u64)
}

/// Open the shell through the production composition root (`wire()` opens the
/// database and the template folder) with a manual clock.
fn open_shell(dir: &DataDir, clock: Arc<ManualClock>) -> Shell {
    let runtime = wire(&dir.0).expect("the composition root wires");
    let Runtime {
        log,
        trainer,
        library,
        ..
    } = runtime;
    let clock_port: Arc<dyn sb_ports::ClockPort + Send + Sync> = clock;
    Shell::from_runtime(
        Runtime {
            clock: clock_port,
            log,
            trainer,
            probe: Box::new(sb_testkit::FakeProbe::default()),
            library,
            upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
            secrets: Box::new(sb_testkit::InMemorySecrets::new()),
        },
        SLOW_TICK,
    )
    .expect("the shell starts")
}

fn plan_in(dir: &DataDir, entries: &[(&str, CalendarDate)]) {
    let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
    for (workout, date) in entries {
        store
            .add_planned_entry(&PlannedEntry::new(WorkoutId::new(*workout).unwrap(), *date))
            .expect("a planned entry is added");
    }
}

fn last_ridden_in(dir: &DataDir) -> Option<String> {
    SqliteStore::open_in_data_dir(&dir.0)
        .expect("the store reopens")
        .last_ridden()
        .expect("last_ridden reads")
        .map(|id| id.as_str().to_owned())
}

#[test]
fn a_fresh_store_preselects_the_first_template_and_plans_nothing() {
    let dir = DataDir::new("fresh");
    let shell = open_shell(&dir, clock_at_epoch());

    let home = shell.home_state().expect("home reads");
    assert!(home.planned_today.is_empty(), "WKT-20: nothing is planned");
    assert_eq!(
        home.preselected_id.as_deref(),
        Some("starter-vo2max-30-15"),
        "§8.6 fallback: the first template in the library is highlighted"
    );
    assert_eq!(
        shell
            .workout_library()
            .expect("library lists")
            .preselected_id,
        home.preselected_id,
        "the chooser and the home read agree on the pre-selected row"
    );
    assert_eq!(last_ridden_in(&dir), None, "no ride has been ridden yet");

    shell.shutdown();
}

#[test]
fn todays_first_planned_entry_is_preselected_and_fills_planned_today() {
    let dir = DataDir::new("today");
    // Seed the planned list through the store; `wire()` then opens the same
    // database and the folder library.
    let today = today();
    plan_in(
        &dir,
        &[
            ("starter-sweet-spot-3x20", day_offset(-1)),
            ("starter-the-long-ride", today),
            ("starter-over-under-3x12", today),
            ("starter-vo2max-30-15", day_offset(1)),
        ],
    );

    let shell = open_shell(&dir, clock_at_epoch());
    let home = shell.home_state().expect("home reads");

    assert_eq!(
        home.preselected_id.as_deref(),
        Some("starter-the-long-ride"),
        "§8.6/§8.10: the first entry dated today pre-selects"
    );
    assert_eq!(
        home.planned_today.len(),
        2,
        "plannedToday carries today's entries from the list, not tomorrow's"
    );
    assert_eq!(
        home.planned_today
            .iter()
            .map(|entry| entry.workout_id.as_str())
            .collect::<Vec<_>>(),
        vec!["starter-the-long-ride", "starter-over-under-3x12"],
        "§8.10: date order with a stable order inside the day"
    );
    for entry in &home.planned_today {
        assert_eq!(entry.date, today.to_string());
        assert!(entry.available, "both templates are in the library");
        assert!(!entry.profile.blocks.is_empty());
        assert_eq!(
            entry.profile.blocks.len(),
            entry.block_count,
            "an available entry carries its profile"
        );
    }
    assert_eq!(home.planned_today[0].name, "The Long Ride");
    assert_eq!(home.planned_today[0].duration_s, 7_200);
    assert_eq!(
        shell
            .workout_library()
            .expect("library lists")
            .preselected_id,
        home.preselected_id
    );

    shell.shutdown();
}

#[test]
fn an_entry_whose_template_file_was_deleted_stays_listed_but_is_not_choosable() {
    let dir = DataDir::new("deleted");
    let today = today();
    plan_in(&dir, &[("starter-the-long-ride", today)]);

    // First open seeds the five starter files into `<data-dir>/workouts/`.
    let shell = open_shell(&dir, clock_at_epoch());
    assert_eq!(
        shell
            .home_state()
            .expect("home reads")
            .preselected_id
            .as_deref(),
        Some("starter-the-long-ride")
    );
    shell.shutdown();

    // Delete the planned template's file: the folder is the library (WKT-01).
    std::fs::remove_file(
        dir.0
            .join(sb_adapter_store::WORKOUTS_DIR_NAME)
            .join("starter-the-long-ride.json"),
    )
    .unwrap();

    let shell = open_shell(&dir, clock_at_epoch());
    let home = shell.home_state().expect("home reads");
    assert_eq!(
        home.planned_today.len(),
        1,
        "WKT-20: the entry is listed, not dropped"
    );
    let entry = &home.planned_today[0];
    assert_eq!(entry.workout_id, "starter-the-long-ride");
    assert!(!entry.available, "the template file is gone");
    assert_eq!(entry.name, "starter-the-long-ride");
    assert_eq!(entry.duration_s, 0);
    assert_eq!(entry.block_count, 0);
    assert!(entry.profile.blocks.is_empty());
    assert_eq!(
        home.preselected_id.as_deref(),
        Some("starter-vo2max-30-15"),
        "an unavailable entry cannot pre-select; the first template is highlighted"
    );

    // Not choosable: the chooser refuses it with the unknown-workout error.
    let err = shell
        .choose_workout("starter-the-long-ride")
        .expect_err("an unavailable entry is not choosable");
    assert!(!err.retryable);
    assert!(err.message.contains("starter-the-long-ride"), "{err:?}");

    // A lesson from the same list: the other starters are still choosable.
    let chosen = shell
        .choose_workout("starter-over-under-3x12")
        .expect("an available workout still opens its preview");
    assert_eq!(chosen.workout_id, "starter-over-under-3x12");

    shell.shutdown();
}

#[test]
fn the_last_ridden_workout_is_written_when_a_ride_starts() {
    let dir = DataDir::new("last-ridden");
    let shell = open_shell(&dir, clock_at_epoch());

    shell
        .choose_workout("starter-over-under-3x12")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    assert_eq!(running.state, "running");

    // Written at Start, before the ride ends: the store reads it back while
    // the ride is still running.
    assert_eq!(
        last_ridden_in(&dir).as_deref(),
        Some("starter-over-under-3x12"),
        "WKT-20: the last-ridden value is written when a ride starts"
    );

    // A free ride has no workout id: it leaves the last-ridden value alone.
    let free_dir = DataDir::new("free-ride");
    {
        let mut store = SqliteStore::open_in_data_dir(&free_dir.0).expect("the store opens");
        store
            .set_last_ridden(&WorkoutId::new("starter-sweet-spot-3x20").unwrap())
            .unwrap();
    }
    let free_shell = open_shell(&free_dir, clock_at_epoch());
    free_shell.start_free_ride().expect("a free ride starts");
    assert_eq!(
        last_ridden_in(&free_dir).as_deref(),
        Some("starter-sweet-spot-3x20"),
        "WKT-26: a free ride is not a workout and writes no last-ridden id"
    );
    free_shell.finish_ride().expect("the free ride finalises");
    free_shell.shutdown();

    shell.finish_ride().expect("the ride finalises");
    let home = shell.home_state().expect("home reads");
    assert_eq!(
        home.preselected_id.as_deref(),
        Some("starter-over-under-3x12"),
        "§8.6: with nothing planned today the last workout ridden pre-selects"
    );
    shell.shutdown();

    // Across a restart: the last-ridden value survives and pre-selects.
    let reclock = clock_at_epoch();
    let reopened = open_shell(&dir, reclock);
    assert_eq!(
        reopened
            .home_state()
            .expect("home reads")
            .preselected_id
            .as_deref(),
        Some("starter-over-under-3x12")
    );
    reopened.shutdown();
}

#[test]
fn a_planned_entry_for_later_does_not_displace_the_last_ridden_workout_today() {
    let dir = DataDir::new("later");
    let today = today();
    plan_in(&dir, &[("starter-the-long-ride", day_offset(1))]);
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
        store
            .set_last_ridden(&WorkoutId::new("starter-sweet-spot-3x20").unwrap())
            .unwrap();
    }

    let shell = open_shell(&dir, clock_at_epoch());
    let home = shell.home_state().expect("home reads");
    assert!(
        home.planned_today.is_empty(),
        "the list window starts at today; a later entry is not in plannedToday"
    );
    assert_eq!(
        home.preselected_id.as_deref(),
        Some("starter-sweet-spot-3x20"),
        "§8.6: nothing is dated today, so the last workout ridden pre-selects"
    );
    assert_ne!(today, day_offset(1));
    shell.shutdown();
}

//! BE-79 — the setup commands over a real store and the probe double
//! (PLT-21, §8.11, DSN-08, Q47 = a).
//!
//! `setup_state {}` answers the first-run flag, the permission rows the probe
//! reports now and the athlete block with its defaults visible; `complete_setup
//! { ftpW, maxHrBpm, maxHrSource }` validates through the existing settings
//! rules, writes both values through the settings paths and marks the first
//! run done; a second start (the store reopened) answers `firstRun: false`;
//! an invalid FTP or max HR is refused non-retryably and changes nothing;
//! `ask_permission { row }` delegates to the probe (an unknown row word is
//! refused before the probe is called) and the rows double answers two
//! different lists that both come back unchanged.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ports::{
    HostCapabilities, HostCapabilitiesPort, LocalNetworkAccess, SetupPermission,
    SetupPermissionRow, SetupPermissionState,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeProbe, FakeTrainer, InMemorySecrets, ManualClock};

const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-setup-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn runtime_with_probe(dir: &TempDir, probe: Box<dyn HostCapabilitiesPort + Send>) -> Runtime {
    Runtime {
        clock: Arc::new(ManualClock::new(1_797_444_000_000)),
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens"),
        trainer: Box::new(FakeTrainer::default()),
        probe,
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(InMemorySecrets::new()),
    }
}

fn runtime_in(dir: &TempDir, probe: &FakeProbe) -> Runtime {
    runtime_with_probe(dir, Box::new(probe.clone()))
}

fn row(row: SetupPermissionRow, state: SetupPermissionState) -> SetupPermission {
    SetupPermission::new(row, state)
}

#[test]
fn a_fresh_store_answers_first_run_true_and_complete_setup_persists_over_a_restart() {
    let dir = TempDir::new("first-run");
    let probe = FakeProbe::default();
    {
        let shell =
            Shell::from_runtime(runtime_in(&dir, &probe), SLOW_TICK).expect("the shell opens");

        // Fresh store: first run open, no rows on the Linux laptop (Q47 = a),
        // the athlete block with the FTP default flagged and no max HR.
        let fresh = shell.setup_state().expect("the fresh setup state answers");
        assert!(
            fresh.first_run,
            "BE-79: a fresh store answers firstRun: true"
        );
        assert!(
            fresh.permission_rows.is_empty(),
            "Q47 = a: the Linux laptop raises no OS permission dialog"
        );
        assert_eq!(fresh.athlete.ftp_w, 200);
        assert!(fresh.athlete.ftp_is_default);
        assert_eq!(fresh.athlete.max_hr_bpm, None);
        assert_eq!(fresh.athlete.max_hr_source, None);

        // An invalid FTP (149 W) is refused with the existing rule and
        // changes nothing: no setting, no first-run flag.
        let refused = shell
            .complete_setup(149, Some(185), Some("measured"))
            .expect_err("149 W is refused");
        assert!(!refused.retryable, "a refused FTP is not retryable");
        let unchanged = shell.setup_state().expect("still the fresh state");
        assert!(
            unchanged.first_run,
            "a refused write never marks the first run"
        );
        assert_eq!(unchanged.athlete.ftp_w, 200);
        assert!(unchanged.athlete.ftp_is_default);
        assert_eq!(unchanged.athlete.max_hr_bpm, None);

        // An invalid max HR (0 bpm) is refused with ANA-12's rule too.
        let refused = shell
            .complete_setup(250, Some(0), Some("measured"))
            .expect_err("0 bpm is refused");
        assert!(!refused.retryable);
        assert!(
            shell
                .setup_state()
                .expect("state after max HR refusal")
                .first_run
        );

        // A valid completion writes both values through the settings paths,
        // marks the first run done and answers the rebuilt SetupDto.
        let done = shell
            .complete_setup(250, Some(185), Some("measured"))
            .expect("a valid setup completes");
        assert!(!done.first_run, "complete_setup answers firstRun: false");
        assert_eq!(done.athlete.ftp_w, 250);
        assert!(!done.athlete.ftp_is_default);
        assert_eq!(done.athlete.max_hr_bpm, Some(185));
        assert_eq!(done.athlete.max_hr_source, Some("measured"));

        // The same values the settings block reads: the settings paths wrote
        // them (WK-16 / ANA-12).
        let settings = shell.athlete_settings().expect("the settings read");
        assert_eq!(settings.ftp_w, 250);
        assert!(!settings.ftp_is_default);
        assert_eq!(settings.max_hr_bpm, Some(185));
        assert_eq!(settings.max_hr_source, Some("measured"));
        shell.shutdown();
    }

    // A second start (the store reopened) answers firstRun: false and the
    // stored athlete values.
    {
        let shell =
            Shell::from_runtime(runtime_in(&dir, &probe), SLOW_TICK).expect("the shell reopens");
        let again = shell.setup_state().expect("the second start reads");
        assert!(
            !again.first_run,
            "BE-79: a second start answers firstRun: false"
        );
        assert_eq!(again.athlete.ftp_w, 250);
        assert!(!again.athlete.ftp_is_default);
        assert_eq!(again.athlete.max_hr_bpm, Some(185));
        assert_eq!(again.athlete.max_hr_source, Some("measured"));
        shell.shutdown();
    }
}

#[test]
fn complete_setup_stores_an_estimated_max_hr_and_accepts_no_max_hr() {
    let dir = TempDir::new("max-hr");
    let probe = FakeProbe::default();
    let shell = Shell::from_runtime(runtime_in(&dir, &probe), SLOW_TICK).expect("the shell opens");

    let estimated = shell
        .complete_setup(180, Some(186), Some("estimated"))
        .expect("an estimated max HR completes");
    assert!(!estimated.first_run);
    assert_eq!(estimated.athlete.max_hr_bpm, Some(186));
    assert_eq!(estimated.athlete.max_hr_source, Some("estimated"));

    // An unknown source word and half a pair are refused, nothing written.
    for (bpm, source) in [
        (Some(185), Some("guessed")),
        (Some(185), None),
        (None, Some("measured")),
    ] {
        let refused = shell
            .complete_setup(200, bpm, source)
            .expect_err("a malformed max-HR pair is refused");
        assert!(!refused.retryable);
    }
    let still = shell.setup_state().expect("state after malformed pairs");
    assert_eq!(still.athlete.max_hr_bpm, Some(186));
    assert_eq!(still.athlete.max_hr_source, Some("estimated"));

    // A completion without max HR keeps the stored pair (no default).
    let ftp_only = shell
        .complete_setup(205, None, None)
        .expect("FTP-only complete");
    assert_eq!(ftp_only.athlete.ftp_w, 205);
    assert_eq!(ftp_only.athlete.max_hr_bpm, Some(186));
    shell.shutdown();
}

#[test]
fn the_permission_rows_are_the_probes_list_and_ask_permission_delegates() {
    let dir = TempDir::new("rows");
    let probe = FakeProbe::default();
    let shell = Shell::from_runtime(runtime_in(&dir, &probe), SLOW_TICK).expect("the shell opens");

    // Two different lists come back unchanged (read per call, no cache).
    let first = vec![row(
        SetupPermissionRow::BluetoothScan,
        SetupPermissionState::Granted,
    )];
    probe.set_permissions(first.clone());
    let state = shell.setup_state().expect("the first list reads");
    assert_eq!(state.permission_rows.len(), 1);
    assert_eq!(state.permission_rows[0].row, "bluetoothScan");
    assert_eq!(state.permission_rows[0].state, "granted");
    assert_eq!(
        state.permission_rows[0].purpose,
        "find and control the trainer, the pedals and the straps"
    );

    let second = vec![
        row(SetupPermissionRow::Location, SetupPermissionState::Denied),
        row(
            SetupPermissionRow::Notifications,
            SetupPermissionState::NotAsked,
        ),
    ];
    probe.set_permissions(second.clone());
    let state = shell.setup_state().expect("the second list reads");
    let words: Vec<(&str, &str)> = state
        .permission_rows
        .iter()
        .map(|row| (row.row, row.state))
        .collect();
    assert_eq!(
        words,
        [("location", "denied"), ("notifications", "notAsked")]
    );
    assert!(!state.permission_rows[0].purpose.is_empty());

    // ask_permission delegates to the probe and answers the reported state.
    let asked = shell
        .ask_permission("location")
        .expect("the ask answers the rebuilt DTO");
    assert_eq!(
        probe.asked_permissions(),
        vec![SetupPermissionRow::Location]
    );
    let location = asked
        .permission_rows
        .iter()
        .find(|row| row.row == "location")
        .expect("the location row is reported");
    assert_eq!(
        location.state, "denied",
        "the platform-reported state comes back"
    );

    // An unknown row word is refused non-retryably before the probe is asked.
    let before = probe.asked_permissions();
    let refused = shell
        .ask_permission("notARow")
        .expect_err("an unknown row word is refused");
    assert!(!refused.retryable);
    assert_eq!(
        probe.asked_permissions(),
        before,
        "the probe was not called for an unknown row"
    );

    // The Linux laptop (no dialog) answers an empty list before and after.
    probe.set_permissions(Vec::new());
    let before_ask = shell.setup_state().expect("the empty list reads");
    assert!(before_ask.permission_rows.is_empty());
    let after_ask = shell
        .ask_permission("bluetoothScan")
        .expect("the no-dialog ask answers");
    assert!(
        after_ask.permission_rows.is_empty(),
        "Q47 = a: the rows do not change on a platform with no dialog"
    );
    assert!(
        probe
            .asked_permissions()
            .contains(&SetupPermissionRow::BluetoothScan),
        "the probe still received the request"
    );
    shell.shutdown();
}

#[test]
fn a_corrupt_store_makes_the_setup_commands_fail_loudly_and_non_retryably() {
    let dir = TempDir::new("corrupt");
    let probe = FakeProbe::default();
    let shell = Shell::from_runtime(runtime_in(&dir, &probe), SLOW_TICK).expect("the shell opens");

    // Delete the settings row behind the shell's back: every setup command
    // that reads or writes the settings surfaces the store error loudly.
    {
        let raw = rusqlite::Connection::open(dir.path().join(sb_adapter_store::DATABASE_FILE_NAME))
            .expect("the raw connection opens");
        raw.execute("DELETE FROM settings WHERE id = 1", [])
            .expect("the settings row is deleted");
    }

    let error = shell.setup_state().expect_err("a corrupt store is loud");
    assert!(!error.retryable, "a corrupt store is not retryable");
    assert!(!error.message.is_empty());

    let error = shell
        .ask_permission("bluetoothScan")
        .expect_err("the ask reads the settings and fails loudly");
    assert!(!error.retryable);

    let error = shell
        .complete_setup(250, Some(185), Some("measured"))
        .expect_err("the write fails loudly on the missing row");
    assert!(!error.retryable);

    // The first-run flag is never marked by a refused completion.
    let error = shell
        .setup_state()
        .expect_err("the store still holds no settings row");
    assert!(!error.retryable);
    shell.shutdown();
}

#[test]
fn open_permission_settings_opens_the_rows_route_and_refuses_without_one() {
    /// A probe with an OS settings route (BE-94: the Android probe's shape):
    /// it records the row the route was opened for and reports that row
    /// `granted` afterwards, like a grant made in the OS settings.
    struct SettingsRouteProbe {
        rows: Vec<SetupPermission>,
        opened: Arc<Mutex<Vec<SetupPermissionRow>>>,
    }

    impl HostCapabilitiesPort for SettingsRouteProbe {
        fn host_capabilities(&self) -> HostCapabilities {
            HostCapabilities::default()
        }

        fn permission_rows(&self) -> Vec<SetupPermission> {
            self.rows.clone()
        }

        fn open_settings(&mut self, row: SetupPermissionRow) -> Result<(), sb_ports::PortError> {
            self.opened
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(row);
            for reported in &mut self.rows {
                if reported.row == row {
                    reported.state = SetupPermissionState::Granted;
                }
            }
            Ok(())
        }
    }

    let dir = TempDir::new("open-settings");
    let opened = Arc::new(Mutex::new(Vec::new()));
    let probe = SettingsRouteProbe {
        rows: vec![
            row(SetupPermissionRow::Location, SetupPermissionState::Denied),
            row(
                SetupPermissionRow::Notifications,
                SetupPermissionState::NotAsked,
            ),
        ],
        opened: Arc::clone(&opened),
    };
    let shell = Shell::from_runtime(runtime_with_probe(&dir, Box::new(probe)), SLOW_TICK)
        .expect("the shell opens");

    // BE-94, UI-51: the command opens the row's OS settings screen and answers
    // the rebuilt SetupDto — the setup state re-read after the route opened.
    let after = shell
        .open_permission_settings("location")
        .expect("the route opens and the setup state is re-read");
    assert_eq!(
        *opened
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
        vec![SetupPermissionRow::Location],
        "the probe was asked for the row"
    );
    let words: Vec<(&str, &str)> = after
        .permission_rows
        .iter()
        .map(|reported| (reported.row, reported.state))
        .collect();
    assert_eq!(
        words,
        [("location", "granted"), ("notifications", "notAsked")],
        "the rebuilt DTO carries the state re-read after the route opened"
    );
    assert!(after.first_run, "opening settings completes no setup");

    // An unknown row word is refused non-retryably before the probe is asked.
    let refused = shell
        .open_permission_settings("notARow")
        .expect_err("an unknown row word is refused");
    assert!(!refused.retryable);
    assert_eq!(
        opened
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len(),
        1,
        "the probe was not called for an unknown row"
    );
    shell.shutdown();

    // The Linux laptop's probe has no settings route (Q47 = a): the refusal
    // is non-retryable and the rows stay unchanged.
    let dir = TempDir::new("no-settings-route");
    let probe = FakeProbe::default();
    let shell = Shell::from_runtime(runtime_in(&dir, &probe), SLOW_TICK).expect("the shell opens");
    let refused = shell
        .open_permission_settings("location")
        .expect_err("the laptop has no OS settings route");
    assert!(
        !refused.retryable,
        "BE-94: a platform with no such route refuses non-retryably"
    );
    assert!(
        refused.message.contains("no OS settings screen"),
        "the message names the reason: {}",
        refused.message
    );
    assert!(
        shell
            .setup_state()
            .expect("the setup state still answers")
            .permission_rows
            .is_empty(),
        "the refusal changes no row"
    );
    shell.shutdown();
}

#[test]
fn open_permission_settings_answers_the_platforms_reason_in_the_error_dto() {
    /// A probe whose settings route the OS refuses (the Android probe's shape
    /// after #434: `UnavailableReason` with the Kotlin answer).
    struct RefusingProbe;

    impl HostCapabilitiesPort for RefusingProbe {
        fn host_capabilities(&self) -> HostCapabilities {
            HostCapabilities::default()
        }

        fn permission_rows(&self) -> Vec<SetupPermission> {
            Vec::new()
        }

        fn open_settings(&mut self, _row: SetupPermissionRow) -> Result<(), sb_ports::PortError> {
            Err(sb_ports::PortError::UnavailableReason(
                "the Android settings screen could not be opened — \
                 android.content.ActivityNotFoundException: No Activity found to handle \
                 Intent { act=android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS }"
                    .to_owned(),
            ))
        }
    }

    let dir = TempDir::new("refused-settings");
    let shell = Shell::from_runtime(runtime_with_probe(&dir, Box::new(RefusingProbe)), SLOW_TICK)
        .expect("the shell opens");
    let refused = shell
        .open_permission_settings("batteryExemption")
        .expect_err("a refused settings intent is the error the UI prints");
    assert!(
        !refused.retryable,
        "#434: a refused settings screen is never retried"
    );
    assert!(
        refused.message.contains("ActivityNotFoundException"),
        "the platform's reason is carried verbatim: {}",
        refused.message
    );
    assert!(
        refused
            .message
            .contains("IGNORE_BATTERY_OPTIMIZATION_SETTINGS"),
        "the reason names the refused intent: {}",
        refused.message
    );
    assert!(
        !refused.message.contains("there is no running activity"),
        "a running activity is not blamed for a refused intent: {}",
        refused.message
    );
    shell.shutdown();
}

#[test]
fn the_capability_read_still_answers_beside_the_setup_surface() {
    let dir = TempDir::new("capabilities");
    let probe = FakeProbe::new(HostCapabilities {
        ble: true,
        ant: false,
        background_recording: false,
        notifications: true,
        local_network: LocalNetworkAccess::NotAsked,
    });
    let shell = Shell::from_runtime(runtime_in(&dir, &probe), SLOW_TICK).expect("the shell opens");
    assert_eq!(
        shell
            .host_capabilities()
            .expect("the host capabilities answer"),
        HostCapabilities {
            ble: true,
            ant: false,
            background_recording: false,
            notifications: true,
            local_network: LocalNetworkAccess::NotAsked,
        },
        "the probe keeps answering the capability matrix beside the setup rows"
    );
    shell.shutdown();
}

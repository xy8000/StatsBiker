//! BE-79 — the setup use case: the first-run step and the athlete-values
//! capture (PLT-21, §8.11, DSN-08, Q47 = a).
//!
//! The probe double answers the permission rows the platform raises; the
//! settings double is the testkit's `InMemorySettings` behind `SettingsPort`.
//! The tests pin: a fresh store answers `first_run: true` with the FTP default
//! flagged and max HR absent; `complete_setup` validates through the existing
//! settings rules, writes both values through the settings paths and marks
//! the first run done; a second start answers `first_run: false`; an invalid
//! FTP or max HR is refused and changes nothing; the permission rows list is
//! the probe's list, read per call (a double answers two different lists and
//! both come back unchanged); `ask_permission` delegates to the platform and
//! the no-dialog platform keeps its empty list.

use sb_app::{
    AppError, Settings, ask_permission, complete_setup, open_permission_settings,
    setup_athlete_view, setup_permission_rows, setup_state,
};
use sb_domain::{DomainError, MaxHrSource};
use sb_ports::{
    AthleteSettings, HostCapabilities, HostCapabilitiesPort, SettingsPatch, SettingsPort,
    SetupPermission, SetupPermissionRow, SetupPermissionState,
};
use sb_testkit::{FakeProbe, InMemorySettings};

/// A probe whose rows the test can swap between calls (the "two different
/// lists" acceptance) and that records the rows `ask_permission` was asked
/// for; it reports no dialogs, so an ask answers the reported state.
struct SwappingProbe {
    rows: Vec<SetupPermission>,
    asked: Vec<SetupPermissionRow>,
}

impl SwappingProbe {
    fn new(rows: Vec<SetupPermission>) -> Self {
        Self {
            rows,
            asked: Vec::new(),
        }
    }
}

impl HostCapabilitiesPort for SwappingProbe {
    fn host_capabilities(&self) -> HostCapabilities {
        HostCapabilities::default()
    }

    fn permission_rows(&self) -> Vec<SetupPermission> {
        self.rows.clone()
    }

    fn ask_permission(&mut self, row: SetupPermissionRow) -> SetupPermissionState {
        self.asked.push(row);
        self.rows
            .iter()
            .find(|reported| reported.row == row)
            .map_or(SetupPermissionState::NotAsked, |reported| reported.state)
    }
}

/// A probe with a dialog: asking a not-asked row grants it and updates the
/// list the probe reports, like a platform that really raises the dialog.
struct DialogProbe {
    rows: Vec<SetupPermission>,
}

impl HostCapabilitiesPort for DialogProbe {
    fn host_capabilities(&self) -> HostCapabilities {
        HostCapabilities::default()
    }

    fn permission_rows(&self) -> Vec<SetupPermission> {
        self.rows.clone()
    }

    fn ask_permission(&mut self, row: SetupPermissionRow) -> SetupPermissionState {
        for reported in &mut self.rows {
            if reported.row == row {
                reported.state = SetupPermissionState::Granted;
                return SetupPermissionState::Granted;
            }
        }
        SetupPermissionState::NotAsked
    }
}

fn row(row: SetupPermissionRow, state: SetupPermissionState) -> SetupPermission {
    SetupPermission::new(row, state)
}

fn three_rows() -> Vec<SetupPermission> {
    vec![
        row(
            SetupPermissionRow::BluetoothScan,
            SetupPermissionState::Granted,
        ),
        row(SetupPermissionRow::Location, SetupPermissionState::Denied),
        row(
            SetupPermissionRow::Notifications,
            SetupPermissionState::NotAsked,
        ),
    ]
}

#[test]
fn a_fresh_store_answers_first_run_true_with_the_ftp_default_flagged() {
    let probe = FakeProbe::default();
    let settings = InMemorySettings::new();
    let view = setup_state(&probe, &settings).expect("the fresh setup read answers");

    assert!(
        view.first_run,
        "BE-79: a fresh store opens the first-run step"
    );
    assert!(
        view.permission_rows.is_empty(),
        "Q47 = a: the Linux laptop raises no OS permission dialog"
    );
    assert_eq!(view.athlete.ftp_w, 200, "WKT-16: the FTP default is 200 W");
    assert!(
        view.athlete.ftp_is_default,
        "WKT-16: the FTP default is flagged until confirmed"
    );
    assert_eq!(view.athlete.max_hr_bpm, None, "ANA-12: no default max HR");
    assert_eq!(view.athlete.max_hr_source, None);
}

#[test]
fn the_permission_rows_are_the_probe_list_and_both_lists_come_back_unchanged() {
    let first = vec![row(
        SetupPermissionRow::BluetoothScan,
        SetupPermissionState::Granted,
    )];
    let second = three_rows();
    let mut probe = SwappingProbe::new(first.clone());
    let settings = InMemorySettings::new();

    let from_first = setup_state(&probe, &settings).expect("first read");
    assert_eq!(
        from_first.permission_rows,
        vec![sb_app::SetupPermissionRowView {
            row: "bluetoothScan",
            state: "granted",
            purpose: "find and control the trainer, the pedals and the straps",
        }]
    );

    probe.rows = second.clone();
    let from_second = setup_state(&probe, &settings).expect("second read");
    let words: Vec<(&str, &str)> = from_second
        .permission_rows
        .iter()
        .map(|row| (row.row, row.state))
        .collect();
    assert_eq!(
        words,
        [
            ("bluetoothScan", "granted"),
            ("location", "denied"),
            ("notifications", "notAsked"),
        ],
        "the double answers two different lists and both come back unchanged"
    );
    assert!(
        from_second
            .permission_rows
            .iter()
            .all(|row| !row.purpose.is_empty()),
        "every row carries the core's §8.11 purpose line"
    );

    // The probe read is not cached: flipping back answers the first list.
    probe.rows = first;
    let back = setup_state(&probe, &settings).expect("third read");
    assert_eq!(back.permission_rows.len(), 1);
    assert_eq!(back.permission_rows[0].row, "bluetoothScan");
}

#[test]
fn all_five_rows_map_with_their_words_states_and_purposes() {
    let rows: Vec<SetupPermission> = SetupPermissionRow::ALL
        .iter()
        .map(|row| SetupPermission::new(*row, SetupPermissionState::Granted))
        .collect();
    let views = setup_permission_rows(&rows);
    assert_eq!(views.len(), 5);
    let words: Vec<&str> = views.iter().map(|view| view.row).collect();
    assert_eq!(
        words,
        [
            "bluetoothScan",
            "location",
            "notifications",
            "backgroundActivity",
            "batteryExemption"
        ],
        "PLT-21's order, no invented row"
    );
    for view in &views {
        assert_eq!(view.state, "granted");
        assert!(!view.purpose.is_empty());
        assert_eq!(
            view.purpose,
            SetupPermissionRow::parse(view.row)
                .expect("a known row word")
                .purpose()
        );
    }
    // The state words are the three setup words, never a capability word.
    let denied = setup_permission_rows(&[SetupPermission::new(
        SetupPermissionRow::Location,
        SetupPermissionState::Denied,
    )]);
    assert_eq!(denied[0].state, "denied");
    let not_asked = setup_permission_rows(&[SetupPermission::new(
        SetupPermissionRow::Location,
        SetupPermissionState::NotAsked,
    )]);
    assert_eq!(not_asked[0].state, "notAsked");
}

#[test]
fn complete_setup_writes_both_values_through_the_settings_paths_and_marks_the_first_run_done() {
    let probe = FakeProbe::default();
    let mut settings = InMemorySettings::new();

    let view = complete_setup(&probe, &mut settings, 250, Some(185), Some("measured"))
        .expect("a valid setup completes");
    assert!(!view.first_run, "complete_setup marks the first run done");
    assert!(view.permission_rows.is_empty());
    assert_eq!(view.athlete.ftp_w, 250);
    assert!(
        !view.athlete.ftp_is_default,
        "a confirmed FTP clears default"
    );
    assert_eq!(view.athlete.max_hr_bpm, Some(185));
    assert_eq!(view.athlete.max_hr_source, Some("measured"));

    // The store holds both values through the WK-16 and ANA-12 settings
    // paths, and the first-run flag is marked.
    let stored = settings.load().expect("the stored settings read");
    assert_eq!(stored.ftp_w.value(), 250);
    assert!(!stored.ftp_is_default);
    let max_hr = stored.max_hr.expect("the measured max HR is stored");
    assert_eq!(max_hr.bpm(), 185);
    assert_eq!(max_hr.source(), MaxHrSource::Measured);
    assert!(settings.first_run_done().expect("the flag reads"));

    // A second start (a new read against the same store) answers firstRun:
    // false and the stored athlete values.
    let again = setup_state(&probe, &settings).expect("a second start reads");
    assert!(!again.first_run, "BE-79: a second start answers false");
    assert_eq!(again.athlete.ftp_w, 250);
    assert!(!again.athlete.ftp_is_default);
    assert_eq!(again.athlete.max_hr_bpm, Some(185));
    assert_eq!(again.athlete.max_hr_source, Some("measured"));
}

#[test]
fn complete_setup_accepts_an_estimate_and_an_absent_max_hr() {
    let probe = FakeProbe::default();

    // An estimated max HR keeps the `estimated` source word (ANA-12).
    let mut settings = InMemorySettings::new();
    let estimated = complete_setup(&probe, &mut settings, 180, Some(186), Some("estimated"))
        .expect("an estimated max HR completes");
    assert_eq!(estimated.athlete.max_hr_bpm, Some(186));
    assert_eq!(estimated.athlete.max_hr_source, Some("estimated"));
    let stored = settings.load().expect("stored after estimate");
    assert_eq!(stored.max_hr.unwrap().source(), MaxHrSource::Estimated);

    // No max HR leaves the stored max HR untouched — there is no default.
    let mut fresh = InMemorySettings::new();
    let none = complete_setup(&probe, &mut fresh, 200, None, None)
        .expect("no max HR completes; FTP alone is enough");
    assert_eq!(none.athlete.ftp_w, 200);
    assert_eq!(none.athlete.max_hr_bpm, None);
    assert_eq!(none.athlete.max_hr_source, None);
    assert!(fresh.first_run_done().expect("the flag is marked"));

    // On an existing max HR a later complete_setup without max HR keeps the
    // stored pair.
    let kept = complete_setup(&probe, &mut settings, 205, None, None).expect("FTP-only update");
    assert_eq!(kept.athlete.max_hr_bpm, Some(186));
    assert_eq!(kept.athlete.max_hr_source, Some("estimated"));
}

#[test]
fn an_invalid_ftp_or_max_hr_is_refused_with_the_existing_rule_and_changes_nothing() {
    let probe = FakeProbe::default();
    let mut settings = InMemorySettings::new();
    let before = settings.load().expect("fresh load");

    for ftp in [0u16, 149, 401, 2500] {
        let error = complete_setup(&probe, &mut settings, ftp, Some(185), Some("measured"))
            .expect_err("an out-of-range FTP is refused");
        assert_eq!(
            error,
            AppError::Domain(DomainError::FtpOutOfRange(ftp)),
            "WKT-16: FTP outside 150–400 W is refused with the existing rule"
        );
        assert!(!error.is_retryable(), "a refused setup input is permanent");
    }

    // Max HR 0 is outside 1…=255 bpm (u8 already caps the top at 255).
    let error = complete_setup(&probe, &mut settings, 250, Some(0), Some("measured"))
        .expect_err("max HR 0 is refused");
    assert_eq!(
        error,
        AppError::Domain(DomainError::MaxHrOutOfRange(0)),
        "ANA-12: max HR outside 1…=255 is refused with the existing rule"
    );
    assert!(!error.is_retryable());

    // A max-HR pair that is not a pair is refused, never guessed.
    let error = complete_setup(&probe, &mut settings, 250, Some(185), None)
        .expect_err("a bpm without a source word is refused");
    assert!(matches!(error, AppError::SetupRefused { .. }), "{error:?}");
    let error = complete_setup(&probe, &mut settings, 250, None, Some("measured"))
        .expect_err("a source word without a bpm is refused");
    assert!(matches!(error, AppError::SetupRefused { .. }), "{error:?}");
    let error = complete_setup(&probe, &mut settings, 250, Some(185), Some("guessed"))
        .expect_err("an unknown source word is refused");
    assert!(matches!(error, AppError::SetupRefused { .. }), "{error:?}");
    assert!(!error.is_retryable());

    // Nothing was written: the fresh defaults and the first-run flag stay.
    assert_eq!(settings.load().expect("load after refusals"), before);
    assert!(
        !settings.first_run_done().expect("the flag still reads"),
        "a refused complete_setup never marks the first run done"
    );
    let view = setup_state(&probe, &settings).expect("the setup state after refusals");
    assert!(view.first_run);
    assert!(view.athlete.ftp_is_default);
    assert_eq!(view.athlete.ftp_w, 200);
}

#[test]
fn ask_permission_delegates_to_the_platform_and_answers_the_rebuilt_view() {
    // A platform with a dialog: the ask grants the not-asked row.
    let mut probe = DialogProbe { rows: three_rows() };
    let settings = InMemorySettings::new();
    let view = ask_permission(&mut probe, &settings, SetupPermissionRow::Notifications)
        .expect("the ask answers");
    let notifications = view
        .permission_rows
        .iter()
        .find(|row| row.row == "notifications")
        .expect("the notifications row is reported");
    assert_eq!(
        notifications.state, "granted",
        "the answer carries the state the platform reports after the ask"
    );
    assert_eq!(
        view.permission_rows.len(),
        3,
        "the other rows keep their states"
    );
    assert_eq!(view.permission_rows[1].state, "denied");

    // A platform with no dialog (Q47 = a): the rows do not change and the
    // reported state comes back; the probe still receives the request.
    let mut linux = SwappingProbe::new(Vec::new());
    let unchanged = ask_permission(&mut linux, &settings, SetupPermissionRow::BluetoothScan)
        .expect("the no-dialog ask answers");
    assert!(
        unchanged.permission_rows.is_empty(),
        "the Linux rows do not change"
    );
    assert_eq!(
        linux.asked,
        vec![SetupPermissionRow::BluetoothScan],
        "the probe was asked for the row"
    );

    // A probe with rows but no dialog keeps its reported state on the ask.
    let mut reported = SwappingProbe::new(three_rows());
    let same = ask_permission(&mut reported, &settings, SetupPermissionRow::Location)
        .expect("the reported state comes back");
    let location = same
        .permission_rows
        .iter()
        .find(|row| row.row == "location")
        .expect("the location row is reported");
    assert_eq!(location.state, "denied", "the reported state comes back");
    assert_eq!(reported.asked, vec![SetupPermissionRow::Location]);
}

#[test]
fn open_permission_settings_opens_the_route_and_rereads_the_rebuilt_setup_view() {
    /// A probe with an OS-settings route (BE-94: the Android probe's shape):
    /// it records the row the route was opened for and — like a grant made in
    /// the OS settings — flips that row to `granted` when the route opens.
    struct SettingsRouteProbe {
        rows: Vec<SetupPermission>,
        opened: Vec<SetupPermissionRow>,
    }

    impl HostCapabilitiesPort for SettingsRouteProbe {
        fn host_capabilities(&self) -> HostCapabilities {
            HostCapabilities::default()
        }

        fn permission_rows(&self) -> Vec<SetupPermission> {
            self.rows.clone()
        }

        fn open_settings(&mut self, row: SetupPermissionRow) -> Result<(), sb_ports::PortError> {
            self.opened.push(row);
            for reported in &mut self.rows {
                if reported.row == row {
                    reported.state = SetupPermissionState::Granted;
                }
            }
            Ok(())
        }
    }

    let settings = InMemorySettings::new();
    let mut probe = SettingsRouteProbe {
        rows: vec![
            row(
                SetupPermissionRow::BluetoothScan,
                SetupPermissionState::Granted,
            ),
            row(SetupPermissionRow::Location, SetupPermissionState::Denied),
        ],
        opened: Vec::new(),
    };

    let view = open_permission_settings(&mut probe, &settings, SetupPermissionRow::Location)
        .expect("the settings route opens and the view is re-read");
    assert_eq!(
        probe.opened,
        vec![SetupPermissionRow::Location],
        "BE-94: the probe is asked to open the row's OS settings screen"
    );
    let words: Vec<(&str, &str)> = view
        .permission_rows
        .iter()
        .map(|row| (row.row, row.state))
        .collect();
    assert_eq!(
        words,
        [("bluetoothScan", "granted"), ("location", "granted")],
        "the view is rebuilt from the probe after the route opened (UI-51)"
    );
    assert!(view.first_run, "opening settings never completes setup");

    // A platform with no settings route (the Linux laptop, Q47 = a): the
    // refusal is the port's `Unavailable` — non-retryable — and the probe is
    // still the one asked; nothing is opened.
    let mut linux = FakeProbe::default();
    let error = open_permission_settings(&mut linux, &settings, SetupPermissionRow::Location)
        .expect_err("the laptop has no OS settings route");
    assert!(matches!(
        error,
        AppError::Port(sb_ports::PortError::Unavailable(_))
    ));
    assert!(
        !error.is_retryable(),
        "BE-94: a platform with no such route refuses non-retryably"
    );
}

/// Issue #434: a refused OS settings screen reaches the UI with the platform's
/// own reason — the setup error line prints `Could not open the settings
/// (<reason>)` — and the view is not re-read: never a fixed message that
/// blames the wrong cause ("there is no running activity").
#[test]
fn open_permission_settings_carries_the_platforms_reason_when_the_screen_is_refused() {
    /// A probe whose settings route the OS refuses (the Android probe's shape
    /// after #434: `UnavailableReason` with the Kotlin answer).
    struct RefusingProbe;

    impl HostCapabilitiesPort for RefusingProbe {
        fn host_capabilities(&self) -> HostCapabilities {
            HostCapabilities::default()
        }

        fn permission_rows(&self) -> Vec<SetupPermission> {
            panic!("a refused settings screen re-reads no rows")
        }

        fn open_settings(&mut self, row: SetupPermissionRow) -> Result<(), sb_ports::PortError> {
            assert_eq!(
                row,
                SetupPermissionRow::BatteryExemption,
                "the row the athlete tapped is the one opened"
            );
            Err(sb_ports::PortError::UnavailableReason(
                "the Android settings screen could not be opened — \
                 android.content.ActivityNotFoundException: No Activity found to handle \
                 Intent { act=android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS }"
                    .to_owned(),
            ))
        }
    }

    let settings = InMemorySettings::new();
    let mut probe = RefusingProbe;
    let error =
        open_permission_settings(&mut probe, &settings, SetupPermissionRow::BatteryExemption)
            .expect_err("a refused settings intent is a refusal, not a silent no-op");
    assert!(
        matches!(
            error,
            AppError::Port(sb_ports::PortError::UnavailableReason(_))
        ),
        "the port's reason-carrying refusal reaches the application layer: {error:?}"
    );
    assert!(
        !error.is_retryable(),
        "BE-94: a refused settings screen is never retried"
    );
    let message = error.to_string();
    assert!(
        message.contains("ActivityNotFoundException"),
        "the platform's reason is carried verbatim: {message}"
    );
    assert!(
        message.contains("IGNORE_BATTERY_OPTIMIZATION_SETTINGS"),
        "the reason names the refused intent: {message}"
    );
    assert!(
        !message.contains("there is no running activity"),
        "a running activity is not blamed for a refused intent: {message}"
    );
}

#[test]
fn the_athlete_view_mirrors_the_stored_settings_with_defaults_visible() {
    let mut settings = InMemorySettings::new();
    let fresh = setup_athlete_view(&settings.load().expect("fresh load"));
    assert_eq!(fresh.ftp_w, 200);
    assert!(fresh.ftp_is_default);
    assert_eq!(fresh.max_hr_bpm, None);
    assert_eq!(fresh.max_hr_source, None);

    settings
        .save(&SettingsPatch {
            ftp_w: Some(sb_domain::Watt::new(225).unwrap()),
            max_hr: Some(sb_domain::MaxHr::estimated(186).unwrap()),
            ..SettingsPatch::default()
        })
        .expect("store FTP and max HR");
    let loaded: AthleteSettings = settings.load().expect("load");
    let view = setup_athlete_view(&loaded);
    assert_eq!(view.ftp_w, 225);
    assert!(!view.ftp_is_default);
    assert_eq!(view.max_hr_bpm, Some(186));
    assert_eq!(view.max_hr_source, Some("estimated"));
}

#[test]
fn a_failing_settings_port_is_loud_and_never_defaults() {
    struct BrokenSettings;

    impl SettingsPort for BrokenSettings {
        fn load(&self) -> Result<AthleteSettings, sb_ports::PortError> {
            Err(sb_ports::PortError::Store("corrupt settings.ftp_w".into()))
        }

        fn save(&mut self, _patch: &SettingsPatch) -> Result<AthleteSettings, sb_ports::PortError> {
            Err(sb_ports::PortError::Store("corrupt settings.ftp_w".into()))
        }

        fn load_source_priority(&self) -> Result<sb_domain::SourcePriority, sb_ports::PortError> {
            Err(sb_ports::PortError::Store("corrupt".into()))
        }

        fn save_metric_priority(
            &mut self,
            _metric: sb_domain::Metric,
            _order: &[sb_domain::DeviceId],
        ) -> Result<sb_domain::SourcePriority, sb_ports::PortError> {
            Err(sb_ports::PortError::Store("corrupt".into()))
        }

        fn first_run_done(&self) -> Result<bool, sb_ports::PortError> {
            Err(sb_ports::PortError::Store("corrupt setup_state".into()))
        }

        fn mark_first_run_done(&mut self) -> Result<bool, sb_ports::PortError> {
            Err(sb_ports::PortError::Store("corrupt setup_state".into()))
        }
    }

    let probe = FakeProbe::default();
    let mut settings = BrokenSettings;
    let error = setup_state(&probe, &settings).expect_err("a corrupt store is loud");
    assert!(matches!(
        error,
        AppError::Port(sb_ports::PortError::Store(_))
    ));
    assert!(!error.is_retryable());

    let error = complete_setup(&probe, &mut settings, 250, None, None)
        .expect_err("a corrupt store refuses the write loudly");
    assert!(matches!(
        error,
        AppError::Port(sb_ports::PortError::Store(_))
    ));

    // The settings use case shares the same path: `Settings::set_ftp` on a
    // healthy double still answers the stored record.
    let mut healthy = InMemorySettings::new();
    let saved = Settings::new(&mut healthy)
        .set_ftp(sb_domain::Watt::new(260).unwrap())
        .expect("the same settings path stores the FTP");
    assert_eq!(saved.ftp_w.value(), 260);
}

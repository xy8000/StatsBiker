//! The `Settings` use case through the testkit double only (NFR-64): no path,
//! no SQL, no file I/O above the port.

use sb_app::{AppError, Settings};
use sb_domain::{SCALE_MAX_N, SCALE_MIN_N, Watt};
use sb_ports::{
    AthleteSettings, AudioCategories, ControlMode, PortError, SettingsPatch, SettingsPort,
};
use sb_testkit::InMemorySettings;

#[test]
fn a_fresh_store_loads_the_documented_defaults() {
    let mut port = InMemorySettings::new();
    let settings = Settings::new(&mut port);
    let loaded = settings.load().unwrap();
    assert_eq!(loaded.ftp_w.value(), 200);
    assert!(loaded.ftp_is_default);
    assert_eq!(loaded.start_scale_n, 0);
    assert_eq!(loaded.control_mode, ControlMode::Erg);
    assert_eq!(loaded.audio_categories, AudioCategories::ALL_ON);
    assert_eq!(loaded, AthleteSettings::default());
}

#[test]
fn a_confirmed_ftp_write_persists_and_clears_the_default_flag() {
    let mut port = InMemorySettings::new();
    let mut settings = Settings::new(&mut port);

    let saved = settings.set_ftp(Watt::new(250).unwrap()).unwrap();
    assert_eq!(saved.ftp_w.value(), 250);
    assert!(!saved.ftp_is_default, "WKT-16: default flag clears");
    assert_eq!(settings.load().unwrap(), saved);
}

#[test]
fn the_start_scale_is_stored_as_the_offset_n0_and_clamped() {
    let mut port = InMemorySettings::new();
    let mut settings = Settings::new(&mut port);

    assert_eq!(settings.set_start_scale_n(15).unwrap().start_scale_n, 15);
    assert_eq!(
        settings.set_start_scale_n(500).unwrap().start_scale_n,
        SCALE_MAX_N,
        "WKT-19: bounded at 200 %"
    );
    assert_eq!(
        settings.set_start_scale_n(-500).unwrap().start_scale_n,
        SCALE_MIN_N,
        "WKT-19: bounded at 50 %"
    );

    // The wire unit is integer percent; the use case stores n0 = percent - 100.
    assert_eq!(
        settings.set_start_scale_percent(150).unwrap().start_scale_n,
        50
    );
    assert_eq!(
        settings.set_start_scale_percent(100).unwrap().start_scale_n,
        0
    );
    assert_eq!(
        settings.set_start_scale_percent(20).unwrap().start_scale_n,
        SCALE_MIN_N
    );
    assert_eq!(
        settings.set_start_scale_percent(900).unwrap().start_scale_n,
        SCALE_MAX_N
    );
}

#[test]
fn the_control_mode_is_remembered_in_both_directions() {
    let mut port = InMemorySettings::new();
    let mut settings = Settings::new(&mut port);

    assert_eq!(
        settings
            .set_control_mode(ControlMode::Sim)
            .unwrap()
            .control_mode,
        ControlMode::Sim
    );
    assert_eq!(settings.load().unwrap().control_mode, ControlMode::Sim);

    assert_eq!(
        settings
            .set_control_mode(ControlMode::Erg)
            .unwrap()
            .control_mode,
        ControlMode::Erg
    );
    assert_eq!(settings.load().unwrap().control_mode, ControlMode::Erg);
}

#[test]
fn the_three_audio_categories_persist_independently() {
    let mut port = InMemorySettings::new();
    let mut settings = Settings::new(&mut port);
    let quiet = AudioCategories {
        countdown: false,
        workout_end: false,
        notice: true,
    };

    let saved = settings.set_audio_categories(quiet).unwrap();
    assert_eq!(saved.audio_categories, quiet);
    assert_eq!(settings.load().unwrap().audio_categories, quiet);
}

#[test]
fn partial_writes_keep_the_other_values() {
    let mut port = InMemorySettings::new();
    let mut settings = Settings::new(&mut port);

    settings.set_ftp(Watt::new(240).unwrap()).unwrap();
    let mode = settings.set_control_mode(ControlMode::Sim).unwrap();
    assert_eq!(mode.ftp_w.value(), 240);
    assert!(!mode.ftp_is_default);

    let clamped = settings
        .apply(&SettingsPatch {
            start_scale_n: Some(1000),
            ..SettingsPatch::default()
        })
        .unwrap();
    assert_eq!(clamped.start_scale_n, SCALE_MAX_N);
    assert_eq!(clamped.ftp_w.value(), 240);
    assert_eq!(clamped.control_mode, ControlMode::Sim);
}

#[test]
fn a_corrupt_store_error_propagates_and_is_not_retryable() {
    struct CorruptSettings;

    impl SettingsPort for CorruptSettings {
        fn load(&self) -> Result<AthleteSettings, PortError> {
            Err(PortError::Store("corrupt settings.control_mode".into()))
        }

        fn save(&mut self, _patch: &SettingsPatch) -> Result<AthleteSettings, PortError> {
            Err(PortError::Store("corrupt settings.control_mode".into()))
        }

        fn load_source_priority(&self) -> Result<sb_domain::SourcePriority, PortError> {
            Err(PortError::Store("corrupt source_priority".into()))
        }

        fn save_metric_priority(
            &mut self,
            _metric: sb_domain::Metric,
            _order: &[sb_domain::DeviceId],
        ) -> Result<sb_domain::SourcePriority, PortError> {
            Err(PortError::Store("corrupt source_priority".into()))
        }
    }

    let mut port = CorruptSettings;
    let mut settings = Settings::new(&mut port);
    let err = settings
        .load()
        .expect_err("a corrupt store must not default");
    assert!(
        matches!(err, AppError::Port(PortError::Store(_))),
        "got {err:?}"
    );
    assert!(!err.is_retryable(), "PLT-09: never retry a corrupt store");

    let err = settings
        .set_ftp(Watt::new(220).unwrap())
        .expect_err("a refused write must surface");
    assert!(
        matches!(err, AppError::Port(PortError::Store(_))),
        "got {err:?}"
    );
    assert!(!err.is_retryable());
}

#[test]
fn source_priority_round_trips_through_the_use_case_and_refuses_duplicates() {
    use sb_domain::{DeviceId, Metric};
    let mut port = InMemorySettings::new();
    let mut settings = Settings::new(&mut port);
    assert!(
        settings.load_source_priority().unwrap().is_empty(),
        "fresh store has no priority"
    );

    let kickr = DeviceId::new("kickr");
    let pedals = DeviceId::new("pedals");
    let saved = settings
        .set_metric_priority(Metric::Power, &[pedals.clone(), kickr.clone()])
        .expect("the order is stored");
    assert_eq!(saved.order(Metric::Power), &[pedals.clone(), kickr]);

    let err = settings
        .set_metric_priority(Metric::Power, &[pedals.clone(), pedals.clone()])
        .expect_err("a duplicate device is refused");
    assert!(matches!(
        err,
        AppError::Domain(sb_domain::DomainError::InvalidSourcePriority(_))
    ));
    assert_eq!(
        settings
            .load_source_priority()
            .unwrap()
            .order(Metric::Power),
        &[pedals, DeviceId::new("kickr")],
        "a refused order leaves the stored priority untouched"
    );
}

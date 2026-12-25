//! The `Settings` use case through the testkit double only (NFR-64): no path,
//! no SQL, no file I/O above the port.

use sb_app::{AppError, Settings};
use sb_domain::{DomainError, MaxHr, MaxHrSource, SCALE_MAX_N, SCALE_MIN_N, Watt};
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
    assert_eq!(settings.set_start_scale_n(0).unwrap().start_scale_n, 0);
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

        fn first_run_done(&self) -> Result<bool, PortError> {
            Err(PortError::Store(
                "corrupt setup_state.first_run_done".into(),
            ))
        }

        fn mark_first_run_done(&mut self) -> Result<bool, PortError> {
            Err(PortError::Store(
                "corrupt setup_state.first_run_done".into(),
            ))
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

/// ANA-12 / BE-39: the max HR has no default; a measured value is stored with
/// `measured`, an estimate from age 34 with `220 − age = 186` and `estimated`;
/// invalid bpm and out-of-range ages are refused loudly and write nothing.
#[test]
fn max_hr_measured_and_estimated_are_stored_with_their_source() {
    let mut port = InMemorySettings::new();
    let mut settings = Settings::new(&mut port);
    assert_eq!(
        settings.load().unwrap().max_hr,
        None,
        "ANA-12: a fresh store has no max HR"
    );

    let saved = settings.set_max_hr_measured(185).unwrap();
    assert_eq!(saved.max_hr, Some(MaxHr::measured(185).unwrap()));
    assert_eq!(saved.max_hr.unwrap().bpm(), 185);
    assert_eq!(saved.max_hr.unwrap().source(), MaxHrSource::Measured);
    assert_eq!(
        settings.load().unwrap().max_hr,
        Some(MaxHr::measured(185).unwrap())
    );

    let estimated = settings.set_max_hr_estimate_from_age(34).unwrap();
    assert_eq!(
        estimated.max_hr,
        Some(MaxHr::estimated(186).unwrap()),
        "220 - 34 = 186 bpm, stored as an estimate"
    );
    assert_eq!(estimated.max_hr.unwrap().source(), MaxHrSource::Estimated);
    assert_eq!(
        settings.load().unwrap().max_hr,
        Some(MaxHr::estimated(186).unwrap())
    );

    // Every other settings write keeps the stored max HR.
    let mode = settings.set_control_mode(ControlMode::Sim).unwrap();
    assert_eq!(mode.max_hr, Some(MaxHr::estimated(186).unwrap()));

    // Out-of-range bpm is refused and leaves the stored value untouched.
    for bpm in [0u16, 256, 1000] {
        let err = settings
            .set_max_hr_measured(bpm)
            .expect_err("bpm outside 1..=255 must be refused");
        assert_eq!(err, AppError::Domain(DomainError::MaxHrOutOfRange(bpm)));
        assert!(!err.is_retryable(), "a refused max HR is not retryable");
    }
    // Out-of-range age is refused and leaves the stored value untouched.
    for age in [0u8, 19, 91, 255] {
        let err = settings
            .set_max_hr_estimate_from_age(age)
            .expect_err("age outside 20..=90 must be refused");
        assert_eq!(err, AppError::Domain(DomainError::MaxHrAgeOutOfRange(age)));
        assert!(!err.is_retryable());
    }
    assert_eq!(
        settings.load().unwrap().max_hr,
        Some(MaxHr::estimated(186).unwrap()),
        "every refused write left the stored max HR untouched"
    );
}

/// BE-40: the athlete-settings read model — derived effective FTP and the
/// five heart-rate bands when max HR is set, empty when it is not.
#[test]
fn the_athlete_settings_view_carries_effective_ftp_and_hr_zones() {
    let mut port = InMemorySettings::new();
    let mut settings = Settings::new(&mut port);

    let fresh = settings.athlete_settings().unwrap();
    assert_eq!(fresh.ftp_w, 200);
    assert!(fresh.ftp_is_default);
    assert_eq!(fresh.start_scale_percent, 100);
    assert_eq!(fresh.effective_ftp_w, 200);
    assert_eq!(fresh.control_mode, "erg");
    assert_eq!(fresh.max_hr_bpm, None);
    assert_eq!(fresh.max_hr_source, None);
    assert!(fresh.hr_zones.is_empty(), "no max HR => no bands");
    assert_eq!(fresh.athlete_name, "", "a fresh store has no athlete name");
    assert_eq!(
        fresh.power_zones,
        sb_domain::power_zone_ranges(Watt::new(200).unwrap()).to_vec(),
        "the power zones are the fixed ANA-11 ranges at the 200 W default FTP"
    );
    assert_eq!(fresh.power_zones.len(), 7);
    assert_eq!(fresh.power_zones[0].percent_range, "< 56 %");
    assert_eq!(fresh.power_zones[0].watt_range, "< 112 W");
    assert_eq!(
        fresh.sweet_spot,
        sb_domain::sweet_spot_range(Watt::new(200).unwrap())
    );
    assert_eq!(fresh.sweet_spot.percent_range, "88–94 %");

    settings.set_ftp(Watt::new(225).unwrap()).unwrap();
    // The stored start-scale column (legacy rows) still feeds the read
    // model's derived effective FTP; no command writes it since 2026-12-20.
    settings.set_start_scale_n(10).unwrap();
    settings.set_max_hr_measured(185).unwrap();
    let measured = settings.athlete_settings().unwrap();
    assert_eq!(measured.ftp_w, 225);
    assert!(!measured.ftp_is_default);
    assert_eq!(measured.start_scale_percent, 110);
    assert_eq!(measured.effective_ftp_w, 248, "225 W at 110 %");
    assert_eq!(measured.max_hr_bpm, Some(185));
    assert_eq!(measured.max_hr_source, Some("measured"));
    assert_eq!(
        measured.hr_zones,
        sb_domain::hr_zones(Some(185)).unwrap().to_vec(),
        "the five bands are BE-30's hr_zones of the stored max HR"
    );
    assert_eq!(measured.hr_zones.len(), 5);
    assert_eq!(
        measured.power_zones,
        sb_domain::power_zone_ranges(Watt::new(225).unwrap()).to_vec(),
        "the power zones follow the stored FTP (225 W)"
    );
    assert_eq!(measured.power_zones[2].watt_range, "171–203 W");
    assert_eq!(measured.sweet_spot.watt_range, "198–212 W");

    settings.set_max_hr_estimate_from_age(34).unwrap();
    let estimated = settings.athlete_settings().unwrap();
    assert_eq!(estimated.max_hr_bpm, Some(186));
    assert_eq!(estimated.max_hr_source, Some("estimated"));
    assert_eq!(estimated.hr_zones[4].high_bpm, 186);
    assert_eq!(
        estimated.hr_zones,
        sb_domain::hr_zones(Some(186)).unwrap().to_vec()
    );
}

/// Operator request 2026-12-20: the athlete name use case trims the typed
/// name, stores the empty name as "no name", and refuses a name the domain
/// rule cannot accept without changing any stored value.
#[test]
fn set_athlete_name_trims_stores_clears_and_refuses_through_the_domain_rule() {
    let mut port = InMemorySettings::new();
    {
        let mut settings = Settings::new(&mut port);
        let saved = settings.set_athlete_name("  Ada Lovelace  ").unwrap();
        assert_eq!(saved.athlete_name, "Ada Lovelace", "the name is trimmed");
        assert_eq!(
            settings.athlete_settings().unwrap().athlete_name,
            "Ada Lovelace",
            "the read model carries the stored name"
        );
        assert!(
            saved.ftp_is_default,
            "the name write is a partial write: FTP and its default flag stay"
        );
        assert_eq!(saved.ftp_w.value(), 200, "other settings keep their value");

        // 40 characters are accepted, 41 are refused and change nothing.
        let longest = "a".repeat(sb_domain::ATHLETE_NAME_MAX_CHARS);
        assert_eq!(
            settings.set_athlete_name(&longest).unwrap().athlete_name,
            longest
        );
        let err = settings
            .set_athlete_name(&"a".repeat(sb_domain::ATHLETE_NAME_MAX_CHARS + 1))
            .expect_err("a name longer than the maximum is refused");
        assert!(!err.to_string().is_empty());
        assert_eq!(
            settings.load().unwrap().athlete_name,
            longest,
            "a refused name leaves the stored name untouched"
        );

        // A control character is refused too.
        assert!(settings.set_athlete_name("Ada\nLovelace").is_err());
        assert_eq!(settings.load().unwrap().athlete_name, longest);
    }
    // The empty (or whitespace-only) name clears the setting: read it back
    // through a fresh borrow of the double.
    let mut again = Settings::new(&mut port);
    let cleared = again.set_athlete_name("   ").unwrap();
    assert_eq!(cleared.athlete_name, "");
    assert_eq!(again.athlete_settings().unwrap().athlete_name, "");
}

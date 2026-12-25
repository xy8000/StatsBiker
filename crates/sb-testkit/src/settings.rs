//! The settings double and the shared `SettingsPort` contract.
//!
//! [`settings_port_contract`] is the suite every adapter runs against its real
//! store (the SQLite adapter calls it from `tests/settings_sqlite.rs`); the
//! test at the bottom runs the same suite against [`InMemorySettings`], so the
//! double and the adapter cannot drift apart without failing a test.

use sb_domain::{
    DeviceId, MaxHr, MaxHrSource, Metric, SCALE_MAX_N, SCALE_MIN_N, SourcePriority, Watt,
};
use sb_ports::{
    AthleteSettings, AudioCategories, ControlMode, PortError, RetentionPolicy, SettingsPatch,
    SettingsPort,
};

/// In-memory `SettingsPort` double: the same defaults and patch semantics as
/// the SQLite adapter, with no I/O.
#[derive(Debug, Clone, Default)]
pub struct InMemorySettings {
    pub settings: AthleteSettings,
    pub source_priority: SourcePriority,
    /// The `first_run_done` setting of BE-79: `false` on a fresh store, set
    /// by `mark_first_run_done` when `complete_setup` runs.
    pub first_run_done: bool,
}

impl InMemorySettings {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SettingsPort for InMemorySettings {
    fn load(&self) -> Result<AthleteSettings, PortError> {
        Ok(self.settings.clone())
    }

    fn save(&mut self, patch: &SettingsPatch) -> Result<AthleteSettings, PortError> {
        // Validate before mutating so a refused patch changes nothing.
        if let Some(n) = patch.start_scale_n
            && !(SCALE_MIN_N..=SCALE_MAX_N).contains(&n)
        {
            return Err(PortError::Store(format!(
                "start scale n0={n} is outside {SCALE_MIN_N}..={SCALE_MAX_N}"
            )));
        }
        if let Some(name) = &patch.athlete_name {
            match sb_domain::normalize_athlete_name(name) {
                Ok(normalized) if normalized == *name => {}
                _ => {
                    return Err(PortError::Store(format!(
                        "athlete name {name:?} is not a normalised name"
                    )));
                }
            }
        }
        if let Some(ftp_w) = patch.ftp_w {
            self.settings.ftp_w = ftp_w;
            // WKT-16: the default flag clears from the first confirmed value.
            self.settings.ftp_is_default = false;
        }
        if let Some(n) = patch.start_scale_n {
            self.settings.start_scale_n = n;
        }
        if let Some(mode) = patch.control_mode {
            self.settings.control_mode = mode;
        }
        if let Some(audio) = patch.audio_categories {
            self.settings.audio_categories = audio;
        }
        if let Some(max_hr) = patch.max_hr {
            self.settings.max_hr = Some(max_hr);
        }
        if let Some(policy) = patch.retention_policy {
            self.settings.retention_policy = policy;
        }
        if let Some(name) = &patch.athlete_name {
            self.settings.athlete_name = name.clone();
        }
        Ok(self.settings.clone())
    }

    fn load_source_priority(&self) -> Result<SourcePriority, PortError> {
        Ok(self.source_priority.clone())
    }

    fn save_metric_priority(
        &mut self,
        metric: Metric,
        order: &[DeviceId],
    ) -> Result<SourcePriority, PortError> {
        let mut next = self.source_priority.clone();
        next.set_order(metric, order.to_vec())
            .map_err(|error| PortError::Store(error.to_string()))?;
        self.source_priority = next;
        Ok(self.source_priority.clone())
    }

    fn first_run_done(&self) -> Result<bool, PortError> {
        Ok(self.first_run_done)
    }

    fn mark_first_run_done(&mut self) -> Result<bool, PortError> {
        self.first_run_done = true;
        Ok(true)
    }
}

/// The `SettingsPort` contract (PLT-17, WKT-16, WKT-17, WKT-19, WKT-21).
///
/// `fresh` returns a new store in its fresh-install state — for the adapter,
/// a new database file; for the testkit, an empty [`InMemorySettings`]. Every
/// point runs on its own instance so the checks do not depend on order.
pub fn settings_port_contract(mut fresh: impl FnMut() -> Box<dyn SettingsPort>) {
    // 1. Fresh-store defaults (WKT-16, WKT-17, WKT-19, WKT-21).
    {
        let port = fresh();
        let defaults = port.load().expect("a fresh store loads");
        assert_eq!(defaults.ftp_w.value(), 200, "WKT-16: default FTP is 200 W");
        assert!(
            defaults.ftp_is_default,
            "WKT-16: fresh FTP is flagged default"
        );
        assert_eq!(
            defaults.start_scale_n, 0,
            "WKT-19: fresh start scale is 100 %"
        );
        assert_eq!(
            defaults.control_mode,
            ControlMode::Erg,
            "WKT-17: fresh mode is ERG"
        );
        assert_eq!(
            defaults.audio_categories,
            AudioCategories {
                countdown: true,
                workout_end: true,
                notice: true,
            },
            "WKT-21: all three audio categories default on"
        );
        assert_eq!(
            defaults.max_hr, None,
            "ANA-12: max HR has no default on a fresh store"
        );
        assert_eq!(
            defaults.retention_policy,
            RetentionPolicy::KeepForever,
            "NFR-15: a fresh store keeps the raw log forever"
        );
        assert_eq!(
            defaults.athlete_name, "",
            "there is no default athlete name on a fresh store"
        );
        assert_eq!(defaults, AthleteSettings::default());
    }

    // 2. Every field round-trips; a confirmed FTP clears the default flag.
    {
        let mut port = fresh();
        let audio = AudioCategories {
            countdown: false,
            workout_end: true,
            notice: false,
        };
        let patch = SettingsPatch {
            ftp_w: Some(Watt::new(250).unwrap()),
            start_scale_n: Some(-12),
            control_mode: Some(ControlMode::Sim),
            audio_categories: Some(audio),
            max_hr: None,
            retention_policy: Some(RetentionPolicy::Months12),
            athlete_name: Some("Ada Lovelace".to_string()),
        };
        let saved = port.save(&patch).expect("save all fields");
        assert_eq!(saved.ftp_w.value(), 250);
        assert!(
            !saved.ftp_is_default,
            "WKT-16: a confirmed FTP clears the default flag"
        );
        assert_eq!(saved.start_scale_n, -12);
        assert_eq!(saved.control_mode, ControlMode::Sim);
        assert_eq!(saved.audio_categories, audio);
        assert_eq!(saved.retention_policy, RetentionPolicy::Months12);
        assert_eq!(saved.athlete_name, "Ada Lovelace");
        assert_eq!(port.load().expect("reload after write"), saved);
    }

    // 3. Partial writes leave the other fields untouched (WKT-16 one value
    //    at a time); mode memory holds both modes (WKT-17).
    {
        let mut port = fresh();
        let first = port
            .save(&SettingsPatch {
                ftp_w: Some(Watt::new(230).unwrap()),
                ..SettingsPatch::default()
            })
            .expect("save ftp");
        assert!(!first.ftp_is_default);

        let second = port
            .save(&SettingsPatch {
                start_scale_n: Some(25),
                ..SettingsPatch::default()
            })
            .expect("save start scale");
        assert_eq!(second.ftp_w, first.ftp_w, "start scale leaves FTP alone");
        assert!(
            !second.ftp_is_default,
            "start scale leaves the FTP flag alone"
        );
        assert_eq!(second.start_scale_n, 25);

        let third = port
            .save(&SettingsPatch {
                control_mode: Some(ControlMode::Sim),
                ..SettingsPatch::default()
            })
            .expect("save mode");
        assert_eq!(third.ftp_w, first.ftp_w);
        assert_eq!(third.start_scale_n, 25);
        assert_eq!(third.control_mode, ControlMode::Sim);

        let fourth = port
            .save(&SettingsPatch {
                audio_categories: Some(AudioCategories {
                    countdown: false,
                    workout_end: true,
                    notice: true,
                }),
                ..SettingsPatch::default()
            })
            .expect("save audio");
        assert_eq!(fourth.ftp_w, first.ftp_w);
        assert_eq!(fourth.start_scale_n, 25);
        assert_eq!(fourth.control_mode, ControlMode::Sim);
        assert_eq!(
            fourth.audio_categories,
            AudioCategories {
                countdown: false,
                workout_end: true,
                notice: true,
            }
        );

        let back = port
            .save(&SettingsPatch {
                control_mode: Some(ControlMode::Erg),
                ..SettingsPatch::default()
            })
            .expect("save erg again");
        assert_eq!(back.control_mode, ControlMode::Erg);
        assert_eq!(port.load().expect("reload"), back);
    }

    // 4. The three audio categories switch independently (WKT-21).
    {
        let mut port = fresh();
        for toggled in [
            AudioCategories {
                countdown: false,
                workout_end: true,
                notice: true,
            },
            AudioCategories {
                countdown: true,
                workout_end: false,
                notice: true,
            },
            AudioCategories {
                countdown: true,
                workout_end: true,
                notice: false,
            },
        ] {
            let saved = port
                .save(&SettingsPatch {
                    audio_categories: Some(toggled),
                    ..SettingsPatch::default()
                })
                .expect("save audio flags");
            assert_eq!(saved.audio_categories, toggled);
            assert_eq!(
                port.load().expect("reload audio flags").audio_categories,
                toggled
            );
        }
    }

    // 5. An empty patch is a no-op.
    {
        let mut port = fresh();
        let before = port.load().expect("load before empty patch");
        let after = port
            .save(&SettingsPatch::default())
            .expect("empty patch is accepted");
        assert_eq!(after, before);
    }

    // 6. An out-of-range start scale is refused and changes nothing (WKT-19).
    {
        let mut port = fresh();
        let before = port
            .save(&SettingsPatch {
                start_scale_n: Some(10),
                ..SettingsPatch::default()
            })
            .expect("save valid start scale");
        let err = port
            .save(&SettingsPatch {
                start_scale_n: Some(SCALE_MAX_N + 1),
                ..SettingsPatch::default()
            })
            .expect_err("start scale above 200 % is refused");
        assert!(
            matches!(err, PortError::Store(_)),
            "expected a store error, got {err:?}"
        );
        assert!(err.is_permanent(), "a refused write is not retryable");
        assert_eq!(
            port.load().expect("load after refused write"),
            before,
            "a refused write changes nothing"
        );
    }

    // 7. Per-metric source priority (DEV-04, BE-16): empty on a fresh store,
    //    one metric at a time, replaces the whole order and keeps the others.
    {
        let mut port = fresh();
        assert!(
            port.load_source_priority()
                .expect("fresh priority loads")
                .is_empty(),
            "a fresh store has no configured source priority"
        );
        let assioma = DeviceId::new("ble:assioma");
        let kickr = DeviceId::new("ble:kickr");
        let strap = DeviceId::new("ble:strap");
        let saved = port
            .save_metric_priority(Metric::Power, &[assioma.clone(), kickr.clone()])
            .expect("save power priority");
        assert_eq!(
            saved.order(Metric::Power),
            &[assioma.clone(), kickr.clone()]
        );
        assert!(saved.order(Metric::HeartRate).is_empty());

        let saved = port
            .save_metric_priority(Metric::HeartRate, std::slice::from_ref(&strap))
            .expect("save heart-rate priority");
        assert_eq!(
            saved.order(Metric::Power),
            &[assioma.clone(), kickr.clone()],
            "another metric's priority is untouched"
        );
        assert_eq!(saved.order(Metric::HeartRate), std::slice::from_ref(&strap));

        // A later save replaces that metric's order (highest priority first).
        let saved = port
            .save_metric_priority(Metric::Power, std::slice::from_ref(&kickr))
            .expect("replace power priority");
        assert_eq!(saved.order(Metric::Power), std::slice::from_ref(&kickr));

        // The ordering survives a reload of the same port.
        assert_eq!(port.load_source_priority().expect("reload priority"), saved);

        // An empty list clears the metric's custom order.
        let cleared = port
            .save_metric_priority(Metric::Power, &[])
            .expect("clear power priority");
        assert!(cleared.order(Metric::Power).is_empty());
        assert_eq!(cleared.order(Metric::HeartRate), &[strap]);

        // A duplicate id is refused and changes nothing.
        let before = port.load_source_priority().expect("load before refusal");
        let err = port
            .save_metric_priority(Metric::Cadence, &[kickr.clone(), kickr.clone()])
            .expect_err("a duplicate device in one metric is refused");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert_eq!(
            port.load_source_priority().expect("load after refusal"),
            before,
            "a refused priority write changes nothing"
        );
    }

    // 8. Max HR (ANA-12, BE-39): a measured value round-trips with its source,
    //    an estimate keeps the `estimated` source, and a patch that does not
    //    name max HR keeps the stored pair.
    {
        let mut port = fresh();
        let measured = MaxHr::measured(185).unwrap();
        let saved = port
            .save(&SettingsPatch {
                max_hr: Some(measured),
                ..SettingsPatch::default()
            })
            .expect("save measured max HR");
        assert_eq!(saved.max_hr, Some(measured));
        assert_eq!(saved.max_hr.unwrap().bpm(), 185);
        assert_eq!(saved.max_hr.unwrap().source(), MaxHrSource::Measured);
        assert_eq!(
            port.load().expect("reload after max HR write").max_hr,
            Some(measured),
            "the max HR survives a reload"
        );

        let other = port
            .save(&SettingsPatch {
                ftp_w: Some(Watt::new(230).unwrap()),
                ..SettingsPatch::default()
            })
            .expect("save another setting");
        assert_eq!(
            other.max_hr,
            Some(measured),
            "a patch that does not name max HR keeps it"
        );

        let estimated = MaxHr::estimated(186).unwrap();
        let saved = port
            .save(&SettingsPatch {
                max_hr: Some(estimated),
                ..SettingsPatch::default()
            })
            .expect("save estimated max HR");
        assert_eq!(saved.max_hr, Some(estimated));
        assert_eq!(
            saved.max_hr.unwrap().source(),
            MaxHrSource::Estimated,
            "an estimate is stored as an estimate"
        );
        assert_eq!(
            port.load().expect("reload after estimate").max_hr,
            Some(estimated)
        );
    }

    // 9. The retention policy (DATA-09, BE-42): a setting, not an action —
    //    each of the three words round-trips, and a patch that does not name
    //    it keeps the stored policy.
    {
        let mut port = fresh();
        for policy in RetentionPolicy::ALL {
            let saved = port
                .save(&SettingsPatch {
                    retention_policy: Some(policy),
                    ..SettingsPatch::default()
                })
                .expect("save retention policy");
            assert_eq!(saved.retention_policy, policy);
            assert_eq!(saved.retention_policy.word(), policy.word());
            assert_eq!(
                port.load()
                    .expect("reload retention policy")
                    .retention_policy,
                policy
            );
        }
        let other = port
            .save(&SettingsPatch {
                ftp_w: Some(Watt::new(240).unwrap()),
                ..SettingsPatch::default()
            })
            .expect("save another setting");
        assert_eq!(
            other.retention_policy,
            RetentionPolicy::Months6,
            "a patch that does not name the policy keeps the stored one"
        );
    }

    // 10. The athlete name (operator request 2026-12-20): stored trimmed, the
    //     empty name clears it, an un-normalised or over-long name is refused
    //     and changes nothing, and a patch that does not name it keeps it.
    {
        let mut port = fresh();
        let before = port.load().expect("load before name write");
        let saved = port
            .save(&SettingsPatch {
                athlete_name: Some("Ada Lovelace".to_string()),
                ..SettingsPatch::default()
            })
            .expect("save athlete name");
        assert_eq!(saved.athlete_name, "Ada Lovelace");
        assert_eq!(
            port.load().expect("reload after name write").athlete_name,
            "Ada Lovelace",
            "the name survives a reload"
        );

        let other = port
            .save(&SettingsPatch {
                ftp_w: Some(Watt::new(230).unwrap()),
                ..SettingsPatch::default()
            })
            .expect("save another setting");
        assert_eq!(
            other.athlete_name, "Ada Lovelace",
            "a patch that does not name the athlete keeps it"
        );

        let cleared = port
            .save(&SettingsPatch {
                athlete_name: Some(String::new()),
                ..SettingsPatch::default()
            })
            .expect("clear athlete name");
        assert_eq!(cleared.athlete_name, "", "the empty name means no name");

        for unnormalised in [
            " Ada Lovelace".to_string(),
            "Ada\nLovelace".to_string(),
            "x".repeat(41),
        ] {
            let err = port
                .save(&SettingsPatch {
                    athlete_name: Some(unnormalised),
                    ..SettingsPatch::default()
                })
                .expect_err("a non-normalised athlete name is refused");
            assert!(
                matches!(err, PortError::Store(_)),
                "expected a store error, got {err:?}"
            );
        }
        assert_eq!(
            port.load().expect("load after refused name"),
            cleared,
            "a refused name write changes nothing"
        );
        assert_eq!(before.athlete_name, "");
    }

    // 11. The `first_run_done` setting (BE-79, PLT-21): false on a fresh
    //     store, true after the one mark, a second mark keeps it true, and
    //     the flag is independent of the athlete-settings fields.
    {
        let mut port = fresh();
        assert!(
            !port.first_run_done().expect("fresh store reads the flag"),
            "BE-79: a fresh store has not completed the first-run setup"
        );
        let before = port.load().expect("load before the mark");
        assert!(
            port.mark_first_run_done().expect("mark the first run done"),
            "the mark answers the stored true"
        );
        assert!(port.first_run_done().expect("read the flag after the mark"));
        assert!(
            port.mark_first_run_done()
                .expect("a second mark keeps the flag"),
            "a second mark answers true"
        );
        assert_eq!(
            port.load().expect("load after the mark"),
            before,
            "the first-run flag is not an athlete-settings field"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_settings_pass_the_port_contract() {
        settings_port_contract(|| Box::new(InMemorySettings::new()));
    }
}

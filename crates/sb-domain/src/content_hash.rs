//! The canonical content hash of a stored ride record (DATA-07, PLT-03,
//! ADR-0004, ADR-0007 point 6, BE-41).
//!
//! `RideLogPort::finalise` writes this hash into the finalisation index row
//! (`ride_finalisations.content_hash`) and the duplicate detection of DATA-07
//! compares two rides by it: two records with the same recorded content carry
//! the same hash even when they were stored under different ride ids and
//! different start times.
//!
//! **What is covered.** Every stored record value that describes *what was
//! recorded*: the header's athlete snapshot and start mode, the executed plan
//! snapshot, the device list with its roles, every intervention, every sample
//! (sequence, time, source device, metric, values), every gap mark and every
//! connection-log entry. The encoding is fixed-width (`fnv1a64:` plus 16
//! lower-case hex digits, the same FNV-1a 64-bit function the plan checksum
//! uses) so the same record produces the same hash after a reopen, a copy or
//! a checkpoint.
//!
//! **What is deliberately not covered.** The ride's identity and its position
//! in wall-clock time — `ride_id` and `started_at_epoch_ms` — and the import
//! provenance (`import_source`, the source's activity id and format, BE-82): a
//! re-record or a recovery edge that stored the same ride's content under a new
//! id or a new start is exactly the duplicate DATA-07 must detect with the
//! `sameContentHash` rule; hashing the identity would make that rule unfirable
//! (two stored rows never share a ride id) and the start is compared by the
//! separate `sameStartAndDevices` rule instead. An imported ride and a ride
//! this app recorded with the same samples hash equal for the same reason: the
//! duplicate rule compares what was recorded, not where it came from.
//!
//! Pure: no I/O, no clock, no serde. The SQLite adapter and the in-memory
//! double both call this one function, so the two can never disagree on what
//! "equal content hash" means.

use crate::device::Metric;
use crate::plan::TargetSpec;
use crate::record::{InterventionKind, RideRecord};
use crate::workout::{Target, Watt};

/// The canonical content hash of `record` as `fnv1a64:<16 hex digits>`.
pub fn content_hash(record: &RideRecord) -> String {
    let mut h = Hasher::new();
    let header = &record.header;
    // Identity and start are excluded on purpose: see the module docs.
    h.u64("schema", u64::from(header.schema_version));
    h.u64("base_ftp", u64::from(header.base_ftp_w.value()));
    h.i64("start_scale", i64::from(header.start_scale_n));
    h.i64("steps", i64::from(header.step_count));
    h.u64("effective_ftp", u64::from(header.effective_ftp_w.value()));
    h.str("zone_model", &header.zone_model);
    h.opt_u8("max_hr", header.max_hr_bpm);
    match header.max_hr_source {
        Some(source) => h.str("max_hr_source", source.word()),
        None => h.str("max_hr_source", "-"),
    }
    h.str("start_mode", header.start_mode.as_str());
    h.str("start_mode_source", header.start_mode_source.as_str());
    h.u64("free_ride", if header.free_ride { 1 } else { 0 });
    match header.plan_checksum {
        Some(checksum) => h.str("plan_checksum", &checksum.to_string()),
        None => h.str("plan_checksum", "-"),
    }
    match &record.plan {
        None => h.str("plan", "-"),
        Some(plan) => {
            h.str("plan", "present");
            h.str("plan_workout_id", plan.workout_id.as_str());
            h.str("plan_name", &plan.workout_name);
            match plan.repeat_count {
                None => h.str("plan_repeat", "-"),
                Some(count) => {
                    h.str("plan_repeat", "some");
                    h.u64("plan_repeat_count", u64::from(count));
                }
            }
            h.u64("plan_total_duration", u64::from(plan.total_duration_s));
            h.u64("plan_block_count", plan.blocks.len() as u64);
            for block in &plan.blocks {
                h.u64("plan_block_index", u64::from(block.ordinal));
                h.str("plan_block_label", &block.label);
                h.str("plan_block_kind", block.kind.as_str());
                h.u64("plan_block_duration", u64::from(block.duration_s));
                match &block.target {
                    TargetSpec::Power(target) => {
                        h.str("plan_target", "power");
                        hash_target(&mut h, "plan_from", *target);
                    }
                    TargetSpec::Ramp { from, to } => {
                        h.str("plan_target", "ramp");
                        hash_target(&mut h, "plan_from", *from);
                        hash_target(&mut h, "plan_to", *to);
                    }
                }
                h.opt_u8("plan_cadence", block.cadence_rpm);
            }
        }
    }
    h.u64("device_count", header.devices.len() as u64);
    for device in &header.devices {
        h.str("device_id", device.device.as_str());
        h.str("device_name", &device.name);
        h.u64("role_count", device.roles.len() as u64);
        for role in &device.roles {
            h.str("role", role.as_str());
        }
    }
    h.u64("intervention_count", record.interventions.len() as u64);
    for intervention in &record.interventions {
        h.i64("at", intervention.at.as_millis());
        h.u64("block", u64::from(intervention.block_index));
        match &intervention.kind {
            InterventionKind::Pause => h.str("kind", "pause"),
            InterventionKind::Resume { lead_in_ms } => {
                h.str("kind", "resume");
                h.u64("lead_in", *lead_in_ms);
            }
            InterventionKind::NextBlock => h.str("kind", "next_block"),
            InterventionKind::ModeSwitch { to } => {
                h.str("kind", "mode_switch");
                h.str("to_mode", to.as_str());
            }
            InterventionKind::ScaleStep {
                step_count,
                effective_ftp_w,
            } => {
                h.str("kind", "scale_step");
                h.i64("steps", i64::from(*step_count));
                h.u64("effective_ftp", u64::from(effective_ftp_w.value()));
            }
            InterventionKind::EndedBy(ended) => {
                h.str("kind", "ended_by");
                h.str("ended", ended.as_str());
            }
            InterventionKind::SourceSwitch { metric, from, to } => {
                h.str("kind", "source_switch");
                h.str("source_metric", metric_word(*metric));
                match from {
                    Some(id) => h.str("from_device", id.as_str()),
                    None => h.str("from_device", "-"),
                }
                match to {
                    Some(id) => h.str("to_device", id.as_str()),
                    None => h.str("to_device", "-"),
                }
            }
        }
    }
    h.u64("sample_count", record.samples.len() as u64);
    for sample in &record.samples {
        h.u64("seq", sample.seq);
        h.i64("at", sample.at.as_millis());
        h.str("device", sample.source.device.as_str());
        h.str("metric", metric_word(sample.source.metric));
        h.opt_u16("power", sample.power.map(Watt::value));
        h.opt_u8("cadence", sample.cadence_rpm);
        h.opt_u8("heart_rate", sample.heart_rate_bpm);
        h.opt_u16("speed", sample.speed_kmh);
    }
    h.u64("gap_count", record.gaps.len() as u64);
    for gap in &record.gaps {
        h.str("gap_device", gap.source.device.as_str());
        h.str("gap_metric", metric_word(gap.source.metric));
        h.i64("gap_start", gap.start.as_millis());
        h.i64("gap_end", gap.end.as_millis());
        h.str("gap_cause", gap.cause.word());
        h.i64("gap_period", gap.expected_period_ms);
    }
    h.u64("connection_log_count", record.connection_log.len() as u64);
    for entry in &record.connection_log {
        h.i64("connection_at", entry.at.as_millis());
        h.str("connection_kind", entry.kind());
        h.str("connection_fields", &entry.fields_line());
    }
    format!("fnv1a64:{:016x}", h.finish())
}

fn metric_word(metric: Metric) -> &'static str {
    match metric {
        Metric::Power => "power",
        Metric::Cadence => "cadence",
        Metric::HeartRate => "heart_rate",
        Metric::Speed => "speed",
    }
}

fn hash_target(h: &mut Hasher, tag: &str, target: Target) {
    match target {
        Target::Absolute(watts) => {
            h.str(tag, "absolute");
            h.u64("value", u64::from(watts.value()));
        }
        Target::PercentFtp(percent) => {
            h.str(tag, "percent_ftp");
            h.u64("value", u64::from(percent));
        }
    }
}

/// The canonical FNV-1a 64-bit streaming hasher the plan checksum, the ride
/// content hash and the imported-template fingerprint (BE-85) share:
/// tagged length-prefixed values, so no two different values can encode to
/// the same byte sequence.
pub(crate) struct Hasher {
    hash: u64,
}

impl Hasher {
    pub(crate) fn new() -> Self {
        Self {
            hash: 0xcbf2_9ce4_8422_2325,
        }
    }

    pub(crate) fn bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.hash ^= u64::from(*byte);
            self.hash = self.hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    pub(crate) fn str(&mut self, tag: &str, value: &str) {
        self.bytes(tag.as_bytes());
        self.bytes(b"=");
        self.u64("len", value.len() as u64);
        self.bytes(value.as_bytes());
    }

    pub(crate) fn u64(&mut self, tag: &str, value: u64) {
        self.bytes(tag.as_bytes());
        self.bytes(b"=");
        self.bytes(&value.to_be_bytes());
    }

    pub(crate) fn i64(&mut self, tag: &str, value: i64) {
        self.bytes(tag.as_bytes());
        self.bytes(b"=");
        self.bytes(&value.to_be_bytes());
    }

    pub(crate) fn opt_u8(&mut self, tag: &str, value: Option<u8>) {
        match value {
            None => {
                self.bytes(tag.as_bytes());
                self.bytes(b"=-");
            }
            Some(value) => {
                self.bytes(tag.as_bytes());
                self.bytes(b"=");
                self.bytes(&[value]);
            }
        }
    }

    pub(crate) fn opt_u16(&mut self, tag: &str, value: Option<u16>) {
        match value {
            None => {
                self.bytes(tag.as_bytes());
                self.bytes(b"=-");
            }
            Some(value) => {
                self.bytes(tag.as_bytes());
                self.bytes(b"=");
                self.bytes(&value.to_be_bytes());
            }
        }
    }

    pub(crate) fn finish(&self) -> u64 {
        self.hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{DeviceId, SourceId};
    use crate::gap::{GapCause, RideGap};
    use crate::mode::ControlMode;
    use crate::record::{
        DeviceRole, EndedBy, RideDevice, RideHeader, RideIntervention, StartModeSource,
    };
    use crate::ride::{Millis, RideId, Sample};

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn device(raw: &str, name: &str, roles: &[DeviceRole]) -> RideDevice {
        RideDevice::new(DeviceId::new(raw), name, roles.iter().copied())
    }

    fn base_record(ride_id: &str, started_at_epoch_ms: u64) -> RideRecord {
        let header = RideHeader::at_start(
            RideId::new(ride_id).unwrap(),
            started_at_epoch_ms,
            watts(200),
            0,
            ControlMode::Erg,
            StartModeSource::Carried,
        )
        .with_devices(vec![device(
            "kickr",
            "KICKR",
            &[DeviceRole::Control, DeviceRole::Power],
        )]);
        RideRecord {
            header,
            interventions: vec![RideIntervention::new(
                Millis::from_millis(10_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            )],
            samples: vec![Sample {
                seq: 1,
                at: Millis::from_millis(0),
                source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
                power: Some(watts(200)),
                cadence_rpm: Some(90),
                heart_rate_bpm: None,
                speed_kmh: None,
            }],
            gaps: Vec::new(),
            connection_log: Vec::new(),
            plan: None,
        }
    }

    #[test]
    fn the_content_hash_is_deterministic_and_well_formed() {
        let record = base_record("ride-a", 1_700_000_000_000);
        let first = content_hash(&record);
        let second = content_hash(&record.clone());
        assert_eq!(first, second);
        assert!(first.starts_with("fnv1a64:"));
        assert_eq!(first.len(), "fnv1a64:".len() + 16);
    }

    #[test]
    fn the_content_hash_ignores_identity_and_start_time() {
        // DATA-07: two records with the same recorded content but a different
        // ride id and start time must hash equal — that is what the
        // `sameContentHash` duplicate rule compares.
        let original = base_record("ride-original", 1_700_000_000_000);
        let re_recorded = base_record("ride-re-recorded", 1_700_000_500_000);
        assert_eq!(content_hash(&original), content_hash(&re_recorded));
    }

    #[test]
    fn the_content_hash_ignores_the_import_provenance() {
        // BE-82: the provenance is identity, like the ride id — the duplicate
        // rule compares what was recorded, not where it came from.
        let recorded = base_record("ride-a", 1_700_000_000_000);
        let mut imported = recorded.clone();
        imported.header = imported.header.with_import_source(
            crate::import::ImportProvenance::new(
                crate::import::ImportSource::Garmin,
                "1234567890",
                crate::import::ImportFormat::Fit,
            )
            .unwrap(),
        );
        assert_eq!(
            content_hash(&recorded),
            content_hash(&imported),
            "the same recorded content hashes equal with and without provenance"
        );
    }

    #[test]
    fn the_content_hash_follows_every_recorded_value() {
        let base = base_record("ride-a", 1_700_000_000_000);
        let baseline = content_hash(&base);

        let mut other_sample = base.clone();
        other_sample.samples[0].power = Some(watts(201));
        assert_ne!(baseline, content_hash(&other_sample), "sample value");

        let mut other_time = base.clone();
        other_time.samples[0].at = Millis::from_millis(1_000);
        assert_ne!(baseline, content_hash(&other_time), "sample time");

        let mut other_session = base.clone();
        other_session.interventions[0].at = Millis::from_millis(10_001);
        assert_ne!(baseline, content_hash(&other_session), "intervention");

        let mut other_devices = base.clone();
        other_devices.header.devices = vec![device(
            "kickr",
            "KICKR",
            &[DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence],
        )];
        assert_ne!(baseline, content_hash(&other_devices), "device roles");

        let mut other_max_hr = base.clone();
        other_max_hr.header = other_max_hr
            .header
            .with_max_hr(Some(crate::hr_zone::MaxHr::measured(185).unwrap()));
        assert_ne!(baseline, content_hash(&other_max_hr), "max HR");

        let mut with_gap = base.clone();
        with_gap.gaps.push(RideGap::new(
            SourceId::new(DeviceId::new("kickr"), Metric::Power),
            Millis::from_millis(2_000),
            Millis::from_millis(6_000),
            GapCause::NoSample,
            1_000,
        ));
        assert_ne!(baseline, content_hash(&with_gap), "gap mark");

        let mut with_plan = base.clone();
        let mut templates = crate::starter::starter_templates();
        let template = templates.remove(0);
        let plan = crate::plan::build_plan(&template, None).unwrap();
        with_plan.header.plan_checksum = Some(plan.checksum());
        with_plan.plan = Some(crate::plan_snapshot::RidePlanSnapshot::from_plan(&plan));
        assert_ne!(baseline, content_hash(&with_plan), "executed plan");
    }

    /// A template with a ramp warm-up, a repeated work block (cadence target)
    /// and an absolute steady block: between them every plan branch the
    /// content hash encodes — repeat count, both target kinds, ramp and
    /// cadence — is present.
    fn rich_template() -> crate::plan::WorkoutTemplate {
        use crate::plan::{
            RepeatGroup, Segment, SegmentKind, TargetSpec, TemplatePart, WorkoutId, WorkoutTemplate,
        };

        let seg = |kind, label: &str, duration_s, target, cadence_rpm| Segment {
            kind,
            label: label.into(),
            duration_s,
            target,
            cadence_rpm,
        };
        WorkoutTemplate::new(
            WorkoutId::new("hash-plan").unwrap(),
            "Hash plan",
            "Ramp warm-up, repeated work, absolute steady block.",
            false,
            None,
            vec![
                TemplatePart::Segment(seg(
                    SegmentKind::Warmup,
                    "Warm-up",
                    600,
                    TargetSpec::Ramp {
                        from: Target::PercentFtp(50),
                        to: Target::PercentFtp(75),
                    },
                    Some(85),
                )),
                TemplatePart::Repeat(RepeatGroup {
                    label: "Threshold".into(),
                    repeats: 2,
                    block: vec![seg(
                        SegmentKind::Work,
                        "Work",
                        480,
                        TargetSpec::Power(Target::PercentFtp(100)),
                        Some(90),
                    )],
                    between: None,
                }),
                TemplatePart::Segment(seg(
                    SegmentKind::Steady,
                    "Steady",
                    300,
                    TargetSpec::Power(Target::Absolute(watts(170))),
                    None,
                )),
            ],
        )
        .unwrap()
    }

    fn record_with_plan(plan: &crate::plan::Plan) -> RideRecord {
        let mut record = base_record("ride-planned", 1_700_000_000_000);
        record.header.plan_checksum = Some(plan.checksum());
        record.plan = Some(crate::plan_snapshot::RidePlanSnapshot::from_plan(plan));
        record
    }

    #[test]
    fn the_content_hash_carries_the_plan_repeats_and_absolute_targets() {
        let template = rich_template();
        let plan = crate::plan::build_plan(&template, None).unwrap();
        let record = record_with_plan(&plan);
        let baseline = content_hash(&record);

        // The repeat count itself is hashed: the same expanded blocks with a
        // changed repeat count is a different ride, and dropping the count
        // takes the `none` branch of `plan_repeat`.
        assert_eq!(record.plan.as_ref().unwrap().repeat_count, Some(2));
        let mut fewer = record.clone();
        fewer.plan.as_mut().unwrap().repeat_count = Some(1);
        assert_ne!(
            baseline,
            content_hash(&fewer),
            "a changed repeat count changes the hash"
        );
        let mut unrepeated = record.clone();
        unrepeated.plan.as_mut().unwrap().repeat_count = None;
        assert_ne!(
            baseline,
            content_hash(&unrepeated),
            "dropping the repeat count changes the hash"
        );
        // A plan with no repeat group at all is the `none` branch of
        // `plan_repeat` on its own.
        let steady_only = crate::plan::WorkoutTemplate::new(
            crate::plan::WorkoutId::new("steady-hash").unwrap(),
            "Steady",
            "One steady block without repeats.",
            false,
            None,
            vec![crate::plan::TemplatePart::Segment(crate::plan::Segment {
                kind: crate::plan::SegmentKind::Steady,
                label: "Steady".into(),
                duration_s: 600,
                target: TargetSpec::Power(Target::PercentFtp(70)),
                cadence_rpm: None,
            })],
        )
        .unwrap();
        let no_repeat_plan = crate::plan::build_plan(&steady_only, None).unwrap();
        assert_eq!(no_repeat_plan.repeat_count, None);
        let no_repeat_record = record_with_plan(&no_repeat_plan);
        assert_eq!(no_repeat_record.plan.as_ref().unwrap().repeat_count, None);
        assert_eq!(
            content_hash(&no_repeat_record),
            content_hash(&no_repeat_record.clone()),
            "a repeat-less plan hashes deterministically"
        );

        // An absolute target is hashed as absolute watts, and differs from a
        // percentage of the same watts.
        let absolute_index = record
            .plan
            .as_ref()
            .unwrap()
            .blocks
            .iter()
            .position(|block| {
                matches!(
                    block.target,
                    TargetSpec::Power(Target::Absolute(absolute)) if absolute == watts(170)
                )
            })
            .expect("the rich plan carries one absolute steady block");
        let mut other_watts = record.clone();
        other_watts.plan.as_mut().unwrap().blocks[absolute_index].target =
            TargetSpec::Power(Target::Absolute(watts(171)));
        assert_ne!(
            baseline,
            content_hash(&other_watts),
            "absolute watts are part of the hash"
        );
        let mut as_percent = record.clone();
        as_percent.plan.as_mut().unwrap().blocks[absolute_index].target =
            TargetSpec::Power(Target::PercentFtp(85));
        assert_ne!(
            baseline,
            content_hash(&as_percent),
            "an absolute target and a percentage target never hash equal"
        );

        // A changed ramp endpoint and a changed block cadence count too.
        let mut other_ramp = record.clone();
        other_ramp.plan.as_mut().unwrap().blocks[0].target = TargetSpec::Ramp {
            from: Target::PercentFtp(50),
            to: Target::PercentFtp(80),
        };
        assert_ne!(
            baseline,
            content_hash(&other_ramp),
            "a ramp endpoint is part of the hash"
        );
        let mut other_cadence = record.clone();
        other_cadence.plan.as_mut().unwrap().blocks[0].cadence_rpm = Some(86);
        assert_ne!(
            baseline,
            content_hash(&other_cadence),
            "a plan cadence target is part of the hash"
        );
    }

    #[test]
    fn the_content_hash_names_the_metric_of_every_sample_and_gap() {
        let base = base_record("ride-a", 1_700_000_000_000);
        let with_metric = |metric: Metric| {
            let mut record = base.clone();
            record.samples[0].source = SourceId::new(DeviceId::new("kickr"), metric);
            record
        };
        // The same sample with the same values, only its metric word differs:
        // every metric word must hash differently from the others.
        let words = [
            Metric::Power,
            Metric::Cadence,
            Metric::HeartRate,
            Metric::Speed,
        ];
        for (i, a) in words.iter().enumerate() {
            for b in &words[i + 1..] {
                assert_ne!(
                    content_hash(&with_metric(*a)),
                    content_hash(&with_metric(*b)),
                    "{a:?} and {b:?} must not hash equal"
                );
            }
        }
        // The gap metric word goes through the same function.
        let gap_with = |metric: Metric| {
            let mut record = base.clone();
            record.gaps.push(RideGap::new(
                SourceId::new(DeviceId::new("kickr"), metric),
                Millis::from_millis(2_000),
                Millis::from_millis(6_000),
                GapCause::NoSample,
                1_000,
            ));
            record
        };
        assert_ne!(
            content_hash(&gap_with(Metric::Cadence)),
            content_hash(&gap_with(Metric::Power)),
            "a gap on the cadence stream is not a gap on power"
        );
    }

    #[test]
    fn the_content_hash_covers_every_intervention_kind_and_the_connection_log() {
        use crate::connection_log::ConnectionLogEntry;
        use crate::device::DeviceState;

        let base = base_record("ride-a", 1_700_000_000_000);
        let with_intervention = |kind: InterventionKind| {
            let mut record = base.clone();
            record
                .interventions
                .push(RideIntervention::new(Millis::from_millis(5_000), 1, kind));
            record
        };
        // Every intervention kind hashes as itself: no two kinds share a hash.
        let kinds = [
            InterventionKind::Pause,
            InterventionKind::Resume { lead_in_ms: 5_000 },
            InterventionKind::NextBlock,
            InterventionKind::ModeSwitch {
                to: ControlMode::Sim,
            },
            InterventionKind::SourceSwitch {
                metric: Metric::Power,
                from: Some(DeviceId::new("kickr")),
                to: Some(DeviceId::new("stages")),
            },
            InterventionKind::ScaleStep {
                step_count: 2,
                effective_ftp_w: watts(204),
            },
            InterventionKind::EndedBy(EndedBy::Athlete),
        ];
        let hashes: Vec<String> = kinds
            .iter()
            .map(|kind| content_hash(&with_intervention(kind.clone())))
            .collect();
        for (i, hash_a) in hashes.iter().enumerate() {
            for (j, hash_b) in hashes.iter().enumerate().skip(i + 1) {
                assert_ne!(
                    hash_a, hash_b,
                    "{:?} and {:?} must not hash equal",
                    kinds[i], kinds[j]
                );
            }
        }
        // Every payload field of a kind moves the hash too.
        let one = |kind: InterventionKind| content_hash(&with_intervention(kind));
        assert_ne!(
            one(InterventionKind::Resume { lead_in_ms: 5_000 }),
            one(InterventionKind::Resume { lead_in_ms: 5_001 }),
            "the resume lead-in is hashed"
        );
        assert_ne!(
            one(InterventionKind::ModeSwitch {
                to: ControlMode::Sim
            }),
            one(InterventionKind::ModeSwitch {
                to: ControlMode::Erg
            }),
            "the switched-to mode is hashed"
        );
        assert_ne!(
            one(InterventionKind::ScaleStep {
                step_count: 2,
                effective_ftp_w: watts(204),
            }),
            one(InterventionKind::ScaleStep {
                step_count: 3,
                effective_ftp_w: watts(206),
            }),
            "the scale step count and its effective FTP are hashed"
        );
        assert_ne!(
            one(InterventionKind::SourceSwitch {
                metric: Metric::Power,
                from: Some(DeviceId::new("kickr")),
                to: Some(DeviceId::new("stages")),
            }),
            one(InterventionKind::SourceSwitch {
                metric: Metric::Cadence,
                from: Some(DeviceId::new("kickr")),
                to: None,
            }),
            "the source-switch metric, old and new source are hashed"
        );
        assert_ne!(
            one(InterventionKind::SourceSwitch {
                metric: Metric::Power,
                from: None,
                to: Some(DeviceId::new("kickr")),
            }),
            one(InterventionKind::SourceSwitch {
                metric: Metric::Power,
                from: Some(DeviceId::new("kickr")),
                to: Some(DeviceId::new("kickr")),
            }),
            "no previously resolved source is hashed as its own value"
        );
        assert_ne!(
            one(InterventionKind::EndedBy(EndedBy::Athlete)),
            one(InterventionKind::EndedBy(EndedBy::WorkoutComplete)),
            "who ended the ride is hashed"
        );

        // Connection-log rows: the row itself, its time and its fields count.
        let logged = {
            let mut record = base.clone();
            record.connection_log.push(ConnectionLogEntry::device(
                Millis::from_millis(500),
                DeviceId::new("kickr"),
                DeviceState::Scanning,
                DeviceState::Ready,
            ));
            record
        };
        assert_ne!(
            content_hash(&base),
            content_hash(&logged),
            "a connection-log row counts"
        );
        let later = {
            let mut record = base.clone();
            record.connection_log.push(ConnectionLogEntry::device(
                Millis::from_millis(501),
                DeviceId::new("kickr"),
                DeviceState::Scanning,
                DeviceState::Ready,
            ));
            record
        };
        assert_ne!(
            content_hash(&logged),
            content_hash(&later),
            "the connection-log time is hashed"
        );
        let other_move = {
            let mut record = base.clone();
            record.connection_log.push(ConnectionLogEntry::device(
                Millis::from_millis(500),
                DeviceId::new("kickr"),
                DeviceState::Ready,
                DeviceState::Degraded,
            ));
            record
        };
        assert_ne!(
            content_hash(&logged),
            content_hash(&other_move),
            "the connection-log kind and fields are hashed"
        );
    }
}

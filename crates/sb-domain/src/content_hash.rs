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
}

//! The device readings read model (Issue #238, E1–E6, #234): the live value
//! per device and per value type that the Device overview shows **without** a
//! ride running.
//!
//! [`ReadingCache`] is the one store of "last observed value per (device,
//! metric) with the stamp of the monotonic clock". It is fed by both paths of
//! the host: [`crate::SessionHost::pump`] while a ride runs and
//! [`crate::SessionHost::poll_readings`] while the device surface is open — the
//! same path, so the numbers of the overview and the record cannot disagree.
//!
//! The metric of a sample is the **field** that carries it, never
//! `source.metric`: the trainer's combined FTMS tick is labelled
//! `SourceId(device, Metric::Power)` and still carries the cadence
//! (`sb_ports::SampleTick`, `sb_testkit`'s trainer contract). [`ReadingCache`]
//! therefore stores `power` … `speed_kmh` one by one under the sample's device.
//!
//! Everything below the cache is a **pure projection** (no port, no wall
//! clock): the per-device rows in registry order and the five value types in
//! their fixed order power, cadence, heart rate, speed, target (E5). No copy
//! and no unit lives here — units and labels are the UI catalog's (style
//! guide: the core carries facts, never wording).

use sb_domain::{DeviceId, DeviceState, Metric, Sample};
use sb_ports::SampleTick;

use crate::devices::{DeviceRegistry, ResolvedSources};

/// The last observed value of one `(device, metric)` source with the stamp of
/// the monotonic clock it was observed at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadingCache {
    /// One entry per observed `(device, metric)` pair, oldest observation
    /// first; the registry is small, so a flat list keeps the projection
    /// deterministic and dependency-free.
    entries: Vec<CachedReading>,
}

/// One cached reading: the device, the metric, the newest value and the
/// monotonic millisecond the observation was stamped with.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CachedReading {
    device: DeviceId,
    metric: Metric,
    value: u16,
    at_ms: i64,
}

/// The values one tick carries, one tuple per field that is set (a trainer's
/// combined FTMS tick carries power **and** cadence; a sensor tick one field).
fn tick_values(tick: &SampleTick) -> Vec<(Metric, u16)> {
    let mut values = Vec::new();
    if let Some(power) = tick.power {
        values.push((Metric::Power, power.value()));
    }
    if let Some(cadence) = tick.cadence_rpm {
        values.push((Metric::Cadence, u16::from(cadence)));
    }
    if let Some(heart_rate) = tick.heart_rate_bpm {
        values.push((Metric::HeartRate, u16::from(heart_rate)));
    }
    if let Some(speed) = tick.speed_kmh {
        values.push((Metric::Speed, speed));
    }
    values
}

impl ReadingCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Observe one sample and keep every metric field it carries under
    /// `sample.source.device`, stamped `at_ms` on the monotonic clock.
    ///
    /// A sample can carry more than one metric (the FTMS tick: power **and**
    /// cadence) and its `source.metric` names only one of them, so the field
    /// decides the metric and `source.metric` is ignored (Issue #238, §1.3).
    pub fn observe_sample(&mut self, sample: &Sample, at_ms: i64) {
        let mut values = Vec::new();
        if let Some(power) = sample.power {
            values.push((Metric::Power, power.value()));
        }
        if let Some(cadence) = sample.cadence_rpm {
            values.push((Metric::Cadence, u16::from(cadence)));
        }
        if let Some(heart_rate) = sample.heart_rate_bpm {
            values.push((Metric::HeartRate, u16::from(heart_rate)));
        }
        if let Some(speed) = sample.speed_kmh {
            values.push((Metric::Speed, speed));
        }
        self.touch(&sample.source.device, &values, at_ms);
    }

    /// Observe one drained sample tick (the idle read's shape of a sample):
    /// every field it carries lands under `tick.source.device`, stamped
    /// `at_ms`; `tick.source.metric` is ignored for the same reason as in
    /// [`Self::observe_sample`].
    pub fn observe_tick(&mut self, tick: &SampleTick, at_ms: i64) {
        self.touch(&tick.source.device, &tick_values(tick), at_ms);
    }

    /// Store these `(metric, value)` pairs for `device`, stamped `at_ms`. A
    /// second observation of the same pair replaces the value and the stamp —
    /// only the newest value is ever kept.
    pub fn touch(&mut self, device: &DeviceId, values: &[(Metric, u16)], at_ms: i64) {
        for (metric, value) in values {
            match self
                .entries
                .iter_mut()
                .find(|entry| &entry.device == device && entry.metric == *metric)
            {
                Some(entry) => {
                    entry.value = *value;
                    entry.at_ms = at_ms;
                }
                None => self.entries.push(CachedReading {
                    device: device.clone(),
                    metric: *metric,
                    value: *value,
                    at_ms,
                }),
            }
        }
    }

    /// The newest observed value of one `(device, metric)` source and the
    /// monotonic stamp it was observed at; `None` when nothing was observed
    /// yet.
    pub fn get(&self, device: &DeviceId, metric: Metric) -> Option<(u16, i64)> {
        self.entries
            .iter()
            .find(|entry| &entry.device == device && entry.metric == metric)
            .map(|entry| (entry.value, entry.at_ms))
    }

    /// How many `(device, metric)` pairs are held.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// One metric's reading of one device row of the overview (Issue #238, §3):
/// the last value this device delivered for the metric, its age against the
/// monotonic clock and whether the age reached the staleness threshold. A
/// metric without a sample is `None`/`None`/`false`, never a zero (LIVE-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceMetricReading {
    pub metric: Metric,
    pub value: Option<u16>,
    pub age_ms: Option<i64>,
    pub stale: bool,
}

/// One device row of the overview: the registry entry in registration order
/// with the readings of exactly the metrics its capabilities name (a metric
/// the device does not advertise is never shown for it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceReadingRow {
    pub device_id: DeviceId,
    pub state: DeviceState,
    pub readings: Vec<DeviceMetricReading>,
}

/// The five value types of the overview in their fixed order, the target
/// last (Issue #238, E5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    Power,
    Cadence,
    HeartRate,
    Speed,
    Target,
}

impl ValueType {
    /// The five value types in the order the overview lists them (E5).
    pub const ALL: [ValueType; 5] = [
        ValueType::Power,
        ValueType::Cadence,
        ValueType::HeartRate,
        ValueType::Speed,
        ValueType::Target,
    ];

    /// The wire/storage word: the metric word of `sb_domain::Metric` for the
    /// four measured types (`power`, `cadence`, `heartRate`, `speed`) and
    /// `target` for the setpoint type.
    pub const fn word(self) -> &'static str {
        match self {
            ValueType::Power => Metric::Power.word(),
            ValueType::Cadence => Metric::Cadence.word(),
            ValueType::HeartRate => Metric::HeartRate.word(),
            ValueType::Speed => Metric::Speed.word(),
            ValueType::Target => "target",
        }
    }

    /// The metric this value type reads from a device; `None` for the target,
    /// which is written to the control device rather than measured by it.
    pub const fn metric(self) -> Option<Metric> {
        match self {
            ValueType::Power => Some(Metric::Power),
            ValueType::Cadence => Some(Metric::Cadence),
            ValueType::HeartRate => Some(Metric::HeartRate),
            ValueType::Speed => Some(Metric::Speed),
            ValueType::Target => None,
        }
    }
}

/// What the target value of the overview stands for (E5): the ERG target in
/// watts the core last wrote, or the manual SIM resistance in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetMode {
    Erg,
    Sim,
}

impl TargetMode {
    /// The word of the control mode the target belongs to (`erg` / `sim`),
    /// the same vocabulary the session and storage use.
    pub const fn word(self) -> &'static str {
        match self {
            TargetMode::Erg => "erg",
            TargetMode::Sim => "sim",
        }
    }
}

/// One value-type cell of the overview (E5, E6): the value, the device that
/// resolves it (name and id) and — for the four measured types — the age and
/// staleness of its last sample. `mode` is set for the target only.
///
/// A value type without a source is absent (`None` in value, device, age,
/// `stale` false), never a zero; a stale value keeps its last number and age
/// so the screen can say `—` and `STALE <age>` instead of freezing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueReading {
    pub value_type: ValueType,
    pub value: Option<u16>,
    pub device_id: Option<DeviceId>,
    pub device_name: Option<String>,
    pub age_ms: Option<i64>,
    pub stale: bool,
    /// `Some` for the target (ERG or SIM), `None` for every measured type.
    pub mode: Option<TargetMode>,
}

/// The target in force while a ride runs (E5): the **written** ERG target in
/// watts (`written_target_w`, which in the pause is the stepped-down 20 % the
/// trainer really holds) or the manual SIM resistance in percent, with the
/// control device it is written to. Without a ride there is no target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetReading {
    pub value: u16,
    pub mode: TargetMode,
    pub device_id: DeviceId,
}

/// The whole device-readings read (Issue #238, E1–E6): one row per registry
/// entry with the values it delivers, the five value types in fixed order and
/// the device the ERG loop regulates on (DEV-04, the same `<device>:power` key
/// `LiveReadoutDto.ergRegulatesOn` carries).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceReadings {
    pub devices: Vec<DeviceReadingRow>,
    pub values: Vec<ValueReading>,
    pub erg_regulates_on: Option<DeviceId>,
}

/// The age of a stamp against `now_ms`, never negative, and whether it
/// reached `stale_after_ms`.
fn aged(at_ms: i64, now_ms: i64, stale_after_ms: i64) -> (i64, bool) {
    let age_ms = now_ms.saturating_sub(at_ms).max(0);
    (age_ms, age_ms >= stale_after_ms)
}

/// Project the readings cache onto the overview (Issue #238, §4.1): pure — no
/// port, no wall clock, the caller passes `now_ms` and the staleness
/// threshold.
///
/// * `devices` is one row per registry entry in registration order; its
///   `readings` are `entry.metrics()` (the capabilities decide which metrics
///   exist for a device), each with the value, age and stale flag of that
///   device's cache entry.
/// * `values` is power, cadence, heart rate, speed (each through the resolved
///   source of `resolved`, its cache entry under that device) and the target
///   from `target` — five entries, always in that order.
/// * `erg_regulates_on` is carried through for the contract's `ergRegulatesOn`
///   (the control device's own power, DEV-04): the value types name the
///   resolved source, the sentence above the table names who regulates on it.
pub fn device_readings(
    cache: &ReadingCache,
    now_ms: i64,
    stale_after_ms: i64,
    registry: &DeviceRegistry,
    resolved: &ResolvedSources,
    erg_regulates_on: Option<&DeviceId>,
    target: Option<&TargetReading>,
) -> DeviceReadings {
    let devices = registry
        .entries()
        .iter()
        .map(|entry| DeviceReadingRow {
            device_id: entry.id.clone(),
            state: entry.state,
            readings: entry
                .metrics()
                .into_iter()
                .map(|metric| match cache.get(&entry.id, metric) {
                    Some((value, at_ms)) => {
                        let (age_ms, stale) = aged(at_ms, now_ms, stale_after_ms);
                        DeviceMetricReading {
                            metric,
                            value: Some(value),
                            age_ms: Some(age_ms),
                            stale,
                        }
                    }
                    None => DeviceMetricReading {
                        metric,
                        value: None,
                        age_ms: None,
                        stale: false,
                    },
                })
                .collect(),
        })
        .collect();

    let values = ValueType::ALL
        .iter()
        .map(|&value_type| match value_type.metric() {
            Some(metric) => {
                let device_id = resolved.get(metric).cloned();
                let device_name = device_id
                    .as_ref()
                    .and_then(|id| registry.get(id))
                    .map(|entry| entry.name.clone());
                let (value, age_ms, stale) =
                    match device_id.as_ref().and_then(|id| cache.get(id, metric)) {
                        Some((value, at_ms)) => {
                            let (age_ms, stale) = aged(at_ms, now_ms, stale_after_ms);
                            (Some(value), Some(age_ms), stale)
                        }
                        None => (None, None, false),
                    };
                ValueReading {
                    value_type,
                    value,
                    device_id,
                    device_name,
                    age_ms,
                    stale,
                    mode: None,
                }
            }
            None => match target {
                Some(target) => ValueReading {
                    value_type,
                    value: Some(target.value),
                    device_id: Some(target.device_id.clone()),
                    device_name: registry
                        .get(&target.device_id)
                        .map(|entry| entry.name.clone()),
                    age_ms: None,
                    stale: false,
                    mode: Some(target.mode),
                },
                None => ValueReading {
                    value_type,
                    value: None,
                    device_id: None,
                    device_name: None,
                    age_ms: None,
                    stale: false,
                    mode: None,
                },
            },
        })
        .collect();

    DeviceReadings {
        devices,
        values,
        erg_regulates_on: erg_regulates_on.cloned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::DeviceRegistry;
    use sb_domain::{DeviceRole, Millis, SourceId, SourcePriority, Watt};
    use sb_ports::{Capabilities, DeviceKind};

    const STALE_AFTER_MS: i64 = 2_000;

    fn id(name: &str) -> DeviceId {
        DeviceId::new(name)
    }

    fn controllable() -> Capabilities {
        Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        }
    }

    fn heart_rate_strap() -> Capabilities {
        Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        }
    }

    fn trainer_sample(seq: u64, device: &str, power: Option<u16>, cadence: Option<u8>) -> Sample {
        Sample {
            seq,
            at: Millis::from_millis(0),
            // The combined FTMS tick is labelled Power and still carries the
            // cadence — the field decides, not the source's metric label.
            source: SourceId::new(id(device), Metric::Power),
            power: power.map(|watts| Watt::new(watts).unwrap()),
            cadence_rpm: cadence,
            heart_rate_bpm: None,
            speed_kmh: None,
        }
    }

    fn registry_with_trainer_and_strap() -> DeviceRegistry {
        let mut registry = DeviceRegistry::new();
        registry
            .connected(&id("kikr"), "Wahoo Kickr", &controllable(), 1)
            .unwrap();
        registry
            .connected(&id("strap"), "Garmin HRM", &heart_rate_strap(), 2)
            .unwrap();
        registry
    }

    #[test]
    fn a_combined_tick_stores_power_and_cadence_under_its_device() {
        let mut cache = ReadingCache::new();
        cache.observe_sample(&trainer_sample(1, "kikr", Some(205), Some(88)), 1_000);
        assert_eq!(cache.get(&id("kikr"), Metric::Power), Some((205, 1_000)));
        assert_eq!(cache.get(&id("kikr"), Metric::Cadence), Some((88, 1_000)));
        assert_eq!(cache.get(&id("kikr"), Metric::HeartRate), None);
        assert_eq!(cache.get(&id("kikr"), Metric::Speed), None);
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn the_newest_observation_replaces_value_and_stamp() {
        let mut cache = ReadingCache::new();
        cache.observe_sample(&trainer_sample(1, "kikr", Some(200), None), 1_000);
        cache.observe_sample(&trainer_sample(2, "kikr", Some(218), None), 2_500);
        assert_eq!(cache.get(&id("kikr"), Metric::Power), Some((218, 2_500)));
        assert_eq!(cache.len(), 1, "one entry per (device, metric)");
    }

    #[test]
    fn touch_stores_a_metric_the_device_never_named_before_and_overwrites_it() {
        let mut cache = ReadingCache::new();
        cache.touch(
            &id("csc"),
            &[(Metric::Speed, 34), (Metric::Cadence, 88)],
            10,
        );
        cache.touch(&id("csc"), &[(Metric::Speed, 36)], 20);
        assert_eq!(cache.get(&id("csc"), Metric::Speed), Some((36, 20)));
        assert_eq!(cache.get(&id("csc"), Metric::Cadence), Some((88, 10)));
        cache.touch(&id("csc"), &[], 30);
        assert_eq!(cache.get(&id("csc"), Metric::Speed), Some((36, 20)));
    }

    #[test]
    fn an_observed_tick_orders_every_field_under_its_device() {
        let mut cache = ReadingCache::new();
        let tick = SampleTick {
            // A speed/cadence tick labelled Speed that carries only cadence —
            // the field decides.
            source: SourceId::new(id("csc"), Metric::Speed),
            at: Millis::from_millis(0),
            power: None,
            cadence_rpm: Some(91),
            heart_rate_bpm: None,
            speed_kmh: None,
        };
        cache.observe_tick(&tick, 500);
        assert_eq!(cache.get(&id("csc"), Metric::Cadence), Some((91, 500)));
        assert_eq!(cache.get(&id("csc"), Metric::Speed), None);

        let empty = SampleTick {
            source: SourceId::new(id("csc"), Metric::Power),
            at: Millis::from_millis(0),
            power: None,
            cadence_rpm: None,
            heart_rate_bpm: None,
            speed_kmh: None,
        };
        cache.observe_tick(&empty, 600);
        assert_eq!(cache.len(), 1, "a tick with no values stores nothing");

        let full = SampleTick {
            source: SourceId::new(id("all"), Metric::Power),
            at: Millis::from_millis(0),
            power: Some(Watt::new(210).unwrap()),
            cadence_rpm: Some(90),
            heart_rate_bpm: Some(142),
            speed_kmh: Some(35),
        };
        cache.observe_tick(&full, 700);
        assert_eq!(cache.get(&id("all"), Metric::Power), Some((210, 700)));
        assert_eq!(cache.get(&id("all"), Metric::Cadence), Some((90, 700)));
        assert_eq!(cache.get(&id("all"), Metric::HeartRate), Some((142, 700)));
        assert_eq!(cache.get(&id("all"), Metric::Speed), Some((35, 700)));
    }

    #[test]
    fn the_projection_lists_one_row_per_registry_entry_with_the_metrics_it_supplies() {
        let registry = registry_with_trainer_and_strap();
        let mut cache = ReadingCache::new();
        cache.observe_sample(&trainer_sample(1, "kikr", Some(205), Some(88)), 1_000);
        cache.touch(&id("strap"), &[(Metric::HeartRate, 142)], 1_500);
        let readings = device_readings(
            &cache,
            2_000,
            STALE_AFTER_MS,
            &registry,
            &ResolvedSources::resolve(&registry, &SourcePriority::new()),
            Some(&id("kikr")),
            None,
        );

        assert_eq!(readings.devices.len(), 2);
        let trainer = &readings.devices[0];
        assert_eq!(trainer.device_id, id("kikr"));
        assert_eq!(trainer.state, DeviceState::Ready);
        assert_eq!(
            trainer.readings,
            vec![
                DeviceMetricReading {
                    metric: Metric::Power,
                    value: Some(205),
                    age_ms: Some(1_000),
                    stale: false,
                },
                DeviceMetricReading {
                    metric: Metric::Cadence,
                    value: Some(88),
                    age_ms: Some(1_000),
                    stale: false,
                },
            ]
        );
        let strap = &readings.devices[1];
        assert_eq!(strap.device_id, id("strap"));
        assert_eq!(
            strap.readings,
            vec![DeviceMetricReading {
                metric: Metric::HeartRate,
                value: Some(142),
                age_ms: Some(500),
                stale: false,
            }],
            "a strap shows heart rate only — its capabilities decide"
        );
        assert_eq!(readings.erg_regulates_on, Some(id("kikr")));
    }

    #[test]
    fn a_metric_without_a_sample_is_absent_and_never_stale() {
        let registry = registry_with_trainer_and_strap();
        let cache = ReadingCache::new();
        let readings = device_readings(
            &cache,
            5_000,
            STALE_AFTER_MS,
            &registry,
            &ResolvedSources::resolve(&registry, &SourcePriority::new()),
            None,
            None,
        );
        for row in &readings.devices {
            for reading in &row.readings {
                assert_eq!(reading.value, None);
                assert_eq!(reading.age_ms, None);
                assert!(!reading.stale);
            }
        }
        assert_eq!(readings.values.len(), 5);
        for value in &readings.values {
            assert_eq!(value.value, None);
            assert_eq!(value.age_ms, None);
            assert!(!value.stale);
            assert_eq!(value.mode, None);
        }
        assert_eq!(readings.erg_regulates_on, None);
    }

    #[test]
    fn the_age_crosses_stale_at_the_threshold_and_the_value_stays() {
        let registry = registry_with_trainer_and_strap();
        let mut cache = ReadingCache::new();
        cache.observe_sample(&trainer_sample(1, "kikr", Some(205), Some(88)), 1_000);
        let resolved = ResolvedSources::resolve(&registry, &SourcePriority::new());

        let fresh = device_readings(
            &cache,
            2_999,
            STALE_AFTER_MS,
            &registry,
            &resolved,
            None,
            None,
        );
        assert_eq!(fresh.devices[0].readings[0].age_ms, Some(1_999));
        assert!(!fresh.devices[0].readings[0].stale);
        let power = fresh
            .values
            .iter()
            .find(|value| value.value_type == ValueType::Power)
            .unwrap();
        assert_eq!(power.value, Some(205));
        assert_eq!(power.age_ms, Some(1_999));
        assert!(!power.stale);

        let stale = device_readings(
            &cache,
            3_000,
            STALE_AFTER_MS,
            &registry,
            &resolved,
            None,
            None,
        );
        assert_eq!(
            stale.devices[0].readings[0].age_ms,
            Some(2_000),
            "two seconds is the threshold"
        );
        assert!(stale.devices[0].readings[0].stale);
        assert_eq!(
            stale.devices[0].readings[0].value,
            Some(205),
            "the last value stays in the read; the screen decides"
        );
        let power = stale
            .values
            .iter()
            .find(|value| value.value_type == ValueType::Power)
            .unwrap();
        assert!(power.stale);
        assert_eq!(power.value, Some(205));

        // A clock that reads before the stamp never yields a negative age.
        let early = device_readings(
            &cache,
            500,
            STALE_AFTER_MS,
            &registry,
            &resolved,
            None,
            None,
        );
        assert_eq!(early.devices[0].readings[0].age_ms, Some(0));
    }

    #[test]
    fn the_value_types_resolve_through_the_resolved_source_and_the_target_through_the_ride() {
        let mut registry = registry_with_trainer_and_strap();
        registry
            .connected(
                &id("meter"),
                "Assioma Duo",
                &Capabilities {
                    power: true,
                    ..Capabilities::default()
                },
                3,
            )
            .unwrap();
        let mut priority = SourcePriority::new();
        priority
            .set_order(Metric::Power, vec![id("meter"), id("kikr")])
            .unwrap();
        let resolved = ResolvedSources::resolve(&registry, &priority);

        let mut cache = ReadingCache::new();
        cache.observe_sample(&trainer_sample(1, "kikr", Some(205), Some(88)), 1_000);
        cache.touch(&id("meter"), &[(Metric::Power, 218)], 1_200);
        cache.touch(&id("strap"), &[(Metric::HeartRate, 142)], 1_300);
        let target = TargetReading {
            value: 148,
            mode: TargetMode::Erg,
            device_id: id("kikr"),
        };
        let readings = device_readings(
            &cache,
            1_500,
            STALE_AFTER_MS,
            &registry,
            &resolved,
            Some(&id("kikr")),
            Some(&target),
        );

        // One value row flattened for comparison: type, value, device id and
        // device name.
        type ValueRow<'a> = (ValueType, Option<u16>, Option<&'a str>, Option<&'a str>);
        let by_type: Vec<ValueRow<'_>> = readings
            .values
            .iter()
            .map(|value| {
                (
                    value.value_type,
                    value.value,
                    value.device_id.as_ref().map(|id| id.as_str()),
                    value.device_name.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            by_type,
            vec![
                (
                    ValueType::Power,
                    Some(218),
                    Some("meter"),
                    Some("Assioma Duo")
                ),
                (
                    ValueType::Cadence,
                    Some(88),
                    Some("kikr"),
                    Some("Wahoo Kickr")
                ),
                (
                    ValueType::HeartRate,
                    Some(142),
                    Some("strap"),
                    Some("Garmin HRM")
                ),
                (ValueType::Speed, None, None, None),
                (
                    ValueType::Target,
                    Some(148),
                    Some("kikr"),
                    Some("Wahoo Kickr")
                ),
            ]
        );
        let target = readings.values.last().unwrap();
        assert_eq!(target.mode, Some(TargetMode::Erg));
        assert_eq!(target.age_ms, None);
        assert!(!target.stale, "a written target does not go stale");
        assert!(
            readings
                .values
                .iter()
                .take(4)
                .all(|value| value.mode.is_none()),
            "only the target carries a mode"
        );
        // Both numbers are in the per-device rows: the meter's 218 and the
        // control device's own 205 (E6).
        assert_eq!(readings.devices[0].readings[0].value, Some(205));
        assert_eq!(readings.devices[2].readings[0].value, Some(218));
        assert_eq!(readings.erg_regulates_on, Some(id("kikr")));
    }

    #[test]
    fn a_sim_target_is_the_manual_resistance_and_the_words_follow_the_contract() {
        let registry = registry_with_trainer_and_strap();
        let cache = ReadingCache::new();
        let target = TargetReading {
            value: 42,
            mode: TargetMode::Sim,
            device_id: id("kikr"),
        };
        let readings = device_readings(
            &cache,
            0,
            STALE_AFTER_MS,
            &registry,
            &ResolvedSources::resolve(&registry, &SourcePriority::new()),
            Some(&id("kikr")),
            Some(&target),
        );
        let target = readings.values.last().unwrap();
        assert_eq!(target.value_type, ValueType::Target);
        assert_eq!(target.value, Some(42));
        assert_eq!(target.mode, Some(TargetMode::Sim));
        assert_eq!(target.mode.unwrap().word(), "sim");
        assert_eq!(TargetMode::Erg.word(), "erg");

        let words: Vec<&str> = ValueType::ALL.iter().map(|value| value.word()).collect();
        assert_eq!(
            words,
            vec!["power", "cadence", "heartRate", "speed", "target"]
        );
        assert_eq!(ValueType::Power.metric(), Some(Metric::Power));
        assert_eq!(ValueType::Target.metric(), None);
    }

    #[test]
    fn a_target_naming_a_device_the_registry_does_not_know_has_no_name() {
        let registry = DeviceRegistry::new();
        let cache = ReadingCache::new();
        let target = TargetReading {
            value: 120,
            mode: TargetMode::Erg,
            device_id: id("ghost"),
        };
        let readings = device_readings(
            &cache,
            0,
            STALE_AFTER_MS,
            &registry,
            &ResolvedSources::default(),
            None,
            Some(&target),
        );
        assert!(readings.devices.is_empty());
        let target = readings.values.last().unwrap();
        assert_eq!(target.value, Some(120));
        assert_eq!(target.device_id, Some(id("ghost")));
        assert_eq!(target.device_name, None);
    }

    #[test]
    fn a_registry_entry_without_capabilities_has_no_reading_rows() {
        let mut registry = DeviceRegistry::new();
        registry.register(
            id("idle"),
            "Idle Sensor",
            DeviceRole::HeartRate,
            DeviceKind::HeartRate,
            None,
        );
        let cache = ReadingCache::new();
        let readings = device_readings(
            &cache,
            0,
            STALE_AFTER_MS,
            &registry,
            &ResolvedSources::default(),
            None,
            None,
        );
        assert_eq!(readings.devices.len(), 1);
        assert_eq!(readings.devices[0].state, DeviceState::Idle);
        assert!(readings.devices[0].readings.is_empty());
    }
}

//! BE-44 — the end-to-end rehearsal over the simulator (NFR-64, DATA-03,
//! DATA-04, DATA-05, DATA-09, ANA-10, ANA-12, Q29/Q31/Q32/Q35).
//!
//! One rehearsal through the shell's service layer (`Shell`) over
//! `sb-adapter-sim`, a temp data dir and a hand-advanced `ManualClock`:
//! record a planned ride (a pause, a gap and a `NextBlock`) and a free ride,
//! restart the shell over the same store, read `ride_history` and
//! `ride_detail` of every finalised ride, write FIT, TCX and CSV with
//! `export_ride` to test-chosen paths and decode them (FIT with `rustyfit`,
//! the independent decoder the BE-37 round trip uses), change FTP and max HR
//! and prove both finished rides are unchanged (ANA-10), record a third ride
//! under the new max HR (ANA-12), then delete one ride through the explicit
//! confirmed BE-42 delete path and prove history, detail and export drop it
//! while the tombstone stays (Q29, Q30).
//!
//! Every assertion reads the stored record: the history rows, the detail's
//! interval table, snapshot, zones and HR-zone times, and all three export
//! files are checked against `ride_export` / `summarize_ride` over the
//! record the store hands back after the restart, never against an in-memory
//! summary. No wall clock and no network.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a); without the
//! feature this target compiles to zero tests.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rustyfit::profile::lookup;
use rustyfit::profile::typedef::{Event as FitEvent, EventType as FitEventType, MesgNum};
use rustyfit::proto::{DeveloperField, FIT, Message, Value};

use sb_adapter_export::csv::HEADER as CSV_HEADER;
use sb_adapter_export::fit::{EVENT_FIELD_SOURCE_METRIC, LAP_FIELD_TARGET_POWER};
use sb_adapter_sim::{Fault, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::{AppError, DeletionReason, WorkoutLibrary, delete_ride};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, DeviceState, EndedBy, GapCause, GearLevel,
    HR_ZONE_BAND_COUNT, HrSample, InterventionKind, Metric, Millis, RideDevice, RideHeader, RideId,
    RideIntervention, RideRecord, Sample, SourceId, StartModeSource, Watt, hr_zone_shares_permille,
    hr_zones, ride_export, ride_hr_zone_times, summarize_ride,
};
use sb_ipc::{
    ExportFormatDto, ExportPreviewDto, HistoryQueryDto, HrZoneTimeDto, SaveMaxHrDto,
    SaveSettingsDto, SummaryDto, summary_dto,
};
use sb_ports::{
    Ack, Capabilities, ClockPort, DiscoveredTrainer, PortError, RetentionPort, RideLogPort,
    SampleTick, SettingsPatch, SettingsPort, TrainerPort,
};
use sb_shell_laptop::{Runtime, Shell, local_stamp};
use sb_testkit::ManualClock;

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean directory under the system temp dir, removed on drop. Holds the
/// store (`statsbiker.db`) and the `exports/` subdirectory the test writes to.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-history-export-{tag}-{}-{}",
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

    fn exports(&self) -> PathBuf {
        let dir = self.0.join("exports");
        fs::create_dir_all(&dir).expect("the export dir is created");
        dir
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const EPOCH_MS: u64 = 1_797_444_000_000;
const HOUR_MS: u64 = 3_600_000;
const DAY_MS: u64 = 86_400_000;
/// Seconds from the Unix epoch to the FIT `date_time` epoch (1989-12-31Z).
const FIT_EPOCH_OFFSET_S: i64 = 631_065_600;
/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

/// The simulator behind a shared handle: the test scripts a fault into the
/// running ride (a 5 s gap) without taking the trainer away from the shell.
#[derive(Clone)]
struct ScriptableTrainer {
    inner: Arc<Mutex<SimTrainer>>,
}

impl ScriptableTrainer {
    fn new() -> Self {
        // The simulator advertises heart rate too, so the ride's header
        // assigns the HeartRate role to the paired device and the HR series
        // reaches the export model and the stored HR-zone times (ANA-12).
        let capabilities = Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            heart_rate: true,
            ..Capabilities::default()
        };
        Self {
            inner: Arc::new(Mutex::new(
                SimTrainer::new().with_capabilities(capabilities),
            )),
        }
    }

    fn script_fault(&self, fault: Fault) {
        self.inner
            .lock()
            .expect("the trainer lock")
            .script_fault(fault);
    }
}

impl TrainerPort for ScriptableTrainer {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner.lock().expect("the trainer lock").scan(timeout)
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        self.inner.lock().expect("the trainer lock").connect(id)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.inner
            .lock()
            .expect("the trainer lock")
            .request_control()
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        self.inner
            .lock()
            .expect("the trainer lock")
            .set_target(target)
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.inner.lock().expect("the trainer lock").release()
    }

    fn set_gear(&mut self, percent: GearLevel) -> Result<Ack, PortError> {
        self.inner
            .lock()
            .expect("the trainer lock")
            .set_gear(percent)
    }

    fn state(&self) -> DeviceState {
        self.inner.lock().expect("the trainer lock").state()
    }

    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError> {
        self.inner
            .lock()
            .expect("the trainer lock")
            .poll_sample(wait)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.inner.lock().expect("the trainer lock").disconnect()
    }

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.inner
            .lock()
            .expect("the trainer lock")
            .disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.inner
            .lock()
            .expect("the trainer lock")
            .linked_devices()
    }
}

fn runtime_in(dir: &TempDir, clock: Arc<ManualClock>, trainer: ScriptableTrainer) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("in range")
}

fn query(range: &str, workout_id: Option<&str>, sort: &str) -> HistoryQueryDto {
    HistoryQueryDto {
        range: range.to_owned(),
        workout_id: workout_id.map(str::to_owned),
        sort: sort.to_owned(),
    }
}

fn format_word(format: ExportFormatDto) -> &'static str {
    match format {
        ExportFormatDto::Fit => "fit",
        ExportFormatDto::Tcx => "tcx",
        ExportFormatDto::Csv => "csv",
    }
}

fn trainer_device() -> RideDevice {
    RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
        ],
    )
}

fn sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

/// Seed a finalised plan-less legacy ride (Q31 = a): a planned header whose
/// plan row was never stored, ended 41 days before the rehearsal so the
/// 30-day window excludes it.
fn seed_legacy_ride(dir: &TempDir, raw_id: &str) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        EPOCH_MS - 41 * DAY_MS,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap())
    .with_devices(vec![trainer_device()]);
    store.open_ride(&header).expect("the legacy ride opens");
    store
        .append(&ride, &[sample(1, 0, 180), sample(2, 1_000, 182)])
        .expect("the legacy samples commit");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(1_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the legacy end mark commits");
    store.finalise(&ride).expect("the legacy ride finalises");
    ride
}

/// Seed an unfinished ride: the store row exists, no finalisation index row.
/// Never listed, never detailed, never exportable.
fn seed_unfinished_ride(dir: &TempDir, raw_id: &str) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        EPOCH_MS + 10 * HOUR_MS,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap())
    .with_devices(vec![trainer_device()]);
    store.open_ride(&header).expect("the unfinished ride opens");
    store
        .append(&ride, &[sample(1, 0, 150)])
        .expect("the unfinished sample commits");
    ride
}

/// The stored record of `ride`, read back through a fresh store connection.
fn stored_record(dir: &TempDir, ride: &RideId) -> (SqliteStore, RideRecord) {
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let record = store
        .read_record(ride)
        .expect("the record read")
        .unwrap_or_else(|| panic!("ride {} is stored", ride.as_str()));
    (store, record)
}

/// The detail of `ride` is exactly the stored record's own summary, snapshot
/// and resolved export series — every field, including the five HR-zone time
/// rows derived from the record's HR series and its header max HR (Q35 = b).
fn assert_detail_is_the_stored_record(detail: &SummaryDto, record: &RideRecord) {
    let mut expected = summary_dto(&summarize_ride(record, None, true), &[]);
    // The all-workouts Max curve is a property of the whole store's counted
    // rides, not of this record; it is asserted against the store in the
    // power-curve tests, so the record-only comparison keeps it untouched.
    expected.power_curve_max = detail.power_curve_max.clone();
    let model = ride_export(record);
    expected.sample_count = model.sample_count;
    let max_hr = record.header.max_hr_bpm.map(u16::from);
    let hr_samples: Vec<HrSample> = model
        .heart_rate_bpm
        .iter()
        .map(|point| HrSample {
            at: Millis::from_millis(point.t_ms),
            bpm: u8::try_from(point.value).expect("an 8-bit heart rate"),
        })
        .collect();
    let times = ride_hr_zone_times(&hr_samples, max_hr);
    expected.hr_zone_times = match hr_zones(max_hr) {
        Some(bands) if !times.is_empty() => {
            let durations: [i64; HR_ZONE_BAND_COUNT] =
                std::array::from_fn(|i| times[i].duration_ms);
            let shares = hr_zone_shares_permille(&durations);
            bands
                .iter()
                .zip(&times)
                .zip(shares)
                .map(|((band, time), share_permille)| HrZoneTimeDto {
                    index: band.index,
                    low_percent: band.low_percent,
                    high_percent: band.high_percent,
                    low_bpm: band.low_bpm,
                    high_bpm: band.high_bpm,
                    duration_ms: time.duration_ms,
                    share_permille,
                })
                .collect()
        }
        _ => Vec::new(),
    };
    assert_eq!(
        detail, &expected,
        "the detail is the stored record's summary"
    );
    assert_eq!(
        expected.base_ftp_w,
        record.header.base_ftp_w.value(),
        "the snapshot carries the header's own base FTP"
    );
    assert_eq!(
        expected.effective_ftp_w,
        record.header.effective_ftp_w.value()
    );
    assert_eq!(expected.start_scale_n, record.header.start_scale_n);
    assert_eq!(expected.max_hr_bpm, record.header.max_hr_bpm);
}

// --- FIT decoding with the independent `rustyfit` decoder ------------------

fn decode_fit(bytes: &[u8]) -> FIT {
    let mut reader = bytes;
    let mut decoder = rustyfit::Decoder::new();
    decoder
        .decode(&mut reader)
        .expect("rustyfit decodes the FIT export with CRC validation on")
        .expect("one FIT sequence")
}

fn messages_of(fit: &FIT, num: MesgNum) -> Vec<&Message> {
    fit.messages
        .iter()
        .filter(|message| message.num == num)
        .collect()
}

fn named_field<'a>(message: &'a Message, name: &str) -> Option<&'a Value> {
    message.fields.iter().find_map(|field| {
        let reference = lookup::field_reference(message.num, field.num)?;
        (reference.name() == name).then_some(&field.value)
    })
}

fn field_u32(message: &Message, name: &str) -> Option<u32> {
    match named_field(message, name)? {
        Value::Uint8(number) => Some(u32::from(*number)),
        Value::Uint16(number) => Some(u32::from(*number)),
        Value::Uint32(number) => Some(*number),
        _ => None,
    }
}

fn developer_field(message: &Message, number: u8) -> Option<&DeveloperField> {
    message
        .developer_fields
        .iter()
        .find(|field| field.num == number)
}

fn mean_and_rounded_power(records: &[&Message]) -> (f64, u32) {
    let powers: Vec<u32> = records
        .iter()
        .filter_map(|message| field_u32(message, "power"))
        .collect();
    assert!(!powers.is_empty(), "the fixture carries power readings");
    let sum: u64 = powers.iter().map(|power| u64::from(*power)).sum();
    let count = powers.len() as u64;
    let mean = sum as f64 / count as f64;
    let rounded = u32::try_from((sum + count / 2) / count).expect("a mean in u32 watts");
    (mean, rounded)
}

/// The DATA-05 FIT round trip over the decoded file: one `record` per
/// resolved export row, start time, duration within 1 s, average power within
/// 0.1 %, `threshold_power` = the ride's effective FTP, one lap per plan block
/// with its target-power developer field, one gap event per stored gap and a
/// failover event per source switch (none in this single-trainer ride).
fn assert_fit_matches_model(bytes: &[u8], model: &sb_domain::ExportModel) {
    let fit = decode_fit(bytes);
    assert_ne!(fit.crc, 0, "the file CRC validates");
    let started_unix = model.started_at_epoch_ms / 1_000;
    let started_unix = i64::try_from(started_unix).expect("a FIT timestamp");
    // FIT's date_time counts seconds from 1989-12-31T00:00:00Z: unix − offset.
    let started_fit = u32::try_from(started_unix - FIT_EPOCH_OFFSET_S).expect("a FIT date_time");
    let rows = model.rows();

    let records = messages_of(&fit, MesgNum::RECORD);
    assert_eq!(records.len(), model.sample_count);
    assert_eq!(records.len(), rows.len(), "one FIT record per resolved row");
    for (message, row) in records.iter().zip(&rows) {
        assert_eq!(
            field_u32(message, "timestamp"),
            Some(started_fit + u32::try_from(row.t_ms.div_euclid(1_000)).expect("t_ms in u32 s")),
            "the record timestamp is the row's UTC second"
        );
        assert_eq!(field_u32(message, "power"), row.power_w);
        assert_eq!(field_u32(message, "heart_rate"), row.heart_rate_bpm);
        assert_eq!(field_u32(message, "cadence"), row.cadence_rpm);
    }

    let sessions = messages_of(&fit, MesgNum::SESSION);
    assert_eq!(sessions.len(), 1);
    let session = sessions[0];
    assert_eq!(
        field_u32(session, "start_time"),
        Some(started_fit),
        "the session starts at the ride's start"
    );
    let duration_ms =
        i64::from(field_u32(session, "total_elapsed_time").expect("total_elapsed_time"));
    assert!(
        (duration_ms - model.duration_ms).abs() <= 1_000,
        "the decoded duration is within 1 s of the export model: {duration_ms} vs {} ms",
        model.duration_ms
    );
    assert_eq!(
        field_u32(session, "threshold_power"),
        Some(u32::from(model.snapshot.effective_ftp_w.value())),
        "threshold_power reads back as the ride's effective FTP"
    );
    assert_eq!(
        field_u32(session, "num_laps"),
        Some(u32::try_from(model.lap_count()).expect("a lap count"))
    );
    if model.power_w.is_empty() {
        assert!(
            named_field(session, "avg_power").is_none(),
            "a ride without power writes no average"
        );
    } else {
        // DATA-05's round trip matches the average power within 0.1 %. FIT's
        // session `avg_power` is a whole watt (u16), so the check also allows
        // the half-watt rounding quantum and pins the exact half-up integer
        // mean the writer documents.
        let (mean, rounded) = mean_and_rounded_power(&records);
        assert_eq!(
            field_u32(session, "avg_power"),
            Some(rounded),
            "avg_power is the half-up whole-watt mean of the records"
        );
        let decoded_avg = f64::from(rounded);
        assert!(
            (decoded_avg - mean).abs() <= mean * 0.001 + 0.5,
            "average power within 0.1 % plus the half-watt u16 rounding: decoded {decoded_avg} vs mean {mean}"
        );
    }

    let laps = messages_of(&fit, MesgNum::LAP);
    assert_eq!(laps.len(), model.laps.len());
    for (index, (message, lap)) in laps.iter().zip(&model.laps).enumerate() {
        assert_eq!(field_u32(message, "message_index"), Some(index as u32));
        assert_eq!(
            field_u32(message, "start_time"),
            Some(started_fit + u32::try_from(lap.start_ms.div_euclid(1_000)).expect("lap start"))
        );
        assert_eq!(
            field_u32(message, "timestamp"),
            Some(started_fit + u32::try_from(lap.end_ms.div_euclid(1_000)).expect("lap end"))
        );
        let target = developer_field(message, LAP_FIELD_TARGET_POWER)
            .expect("the lap's target_power developer field is present");
        match &target.value {
            Value::Uint16(value) => assert_eq!(*value, lap.target_w.value()),
            other => panic!("the lap target is a u16 developer field, got {other:?}"),
        }
    }

    let events = messages_of(&fit, MesgNum::EVENT);
    let timers: Vec<&&Message> = events
        .iter()
        .filter(|message| field_u32(message, "event") == Some(u32::from(FitEvent::TIMER.0)))
        .collect();
    for (kind, word) in [
        (FitEventType::START.0, "timer start"),
        (FitEventType::STOP.0, "timer stop"),
    ] {
        assert!(
            timers
                .iter()
                .any(|message| field_u32(message, "event_type") == Some(u32::from(kind))),
            "the {word} event is written"
        );
    }
    let markers: Vec<&Message> = events
        .iter()
        .copied()
        .filter(|message| field_u32(message, "event") == Some(u32::from(FitEvent::USER_MARKER.0)))
        .collect();
    let failovers: Vec<&Message> = markers
        .iter()
        .copied()
        .filter(|message| developer_field(message, EVENT_FIELD_SOURCE_METRIC).is_some())
        .collect();
    assert_eq!(
        failovers.len(),
        model.source_changes.len(),
        "one failover event per source switch"
    );
    let gap_events: Vec<&Message> = markers
        .iter()
        .copied()
        .filter(|message| developer_field(message, EVENT_FIELD_SOURCE_METRIC).is_none())
        .collect();
    assert_eq!(
        gap_events.len(),
        model.gaps.len(),
        "one event per stored gap"
    );
    for (message, gap) in gap_events.iter().zip(&model.gaps) {
        assert_eq!(
            field_u32(message, "event_type"),
            Some(u32::from(FitEventType::MARKER.0))
        );
        assert_eq!(
            field_u32(message, "timestamp"),
            Some(
                started_fit
                    + u32::try_from(gap.start.as_millis().div_euclid(1_000))
                        .expect("a gap start in u32 s")
            ),
            "the gap event sits at the gap's start"
        );
        assert_eq!(
            field_u32(message, "data"),
            Some(u32::try_from(gap.duration_ms()).expect("a gap duration in u32 ms")),
            "the event data carries the gap duration in milliseconds"
        );
    }
}

// --- CSV parsing ------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
struct CsvRecord {
    t_ms: i64,
    power_w: Option<u32>,
    cadence_rpm: Option<u32>,
    heart_rate_bpm: Option<u32>,
    speed_kmh: Option<u32>,
}

fn parse_csv(text: &str) -> Vec<CsvRecord> {
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some(CSV_HEADER), "the fixed CSV header");
    lines
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let cells: Vec<&str> = line.split(',').collect();
            assert_eq!(cells.len(), 5, "five columns: {line}");
            let optional = |cell: &str| -> Option<u32> {
                if cell.is_empty() {
                    None
                } else {
                    Some(cell.parse().expect("an integer cell"))
                }
            };
            CsvRecord {
                t_ms: cells[0].parse().expect("the t_ms column parses"),
                power_w: optional(cells[1]),
                cadence_rpm: optional(cells[2]),
                heart_rate_bpm: optional(cells[3]),
                speed_kmh: optional(cells[4]),
            }
        })
        .collect()
}

fn assert_csv_matches_model(rows: &[CsvRecord], model: &sb_domain::ExportModel) {
    let expected = model.rows();
    assert_eq!(rows.len(), model.sample_count);
    assert_eq!(rows.len(), expected.len(), "one CSV line per resolved row");
    for (row, expected_row) in rows.iter().zip(&expected) {
        assert_eq!(row.t_ms, expected_row.t_ms);
        assert_eq!(row.power_w, expected_row.power_w);
        assert_eq!(row.cadence_rpm, expected_row.cadence_rpm);
        assert_eq!(row.heart_rate_bpm, expected_row.heart_rate_bpm);
        assert_eq!(row.speed_kmh, expected_row.speed_kmh);
    }
}

// --- TCX parsing ------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
struct TcxPoint {
    time_ms: i64,
    watts: Option<u32>,
    cadence_rpm: Option<u32>,
    heart_rate_bpm: Option<u32>,
}

fn parse_tcx_time(raw: &str) -> i64 {
    let trimmed = raw.trim_end_matches('Z');
    let parsed = chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S%.f")
        .unwrap_or_else(|error| panic!("the TCX time {raw} parses: {error}"));
    parsed.and_utc().timestamp_millis()
}

fn parse_tcx_points(text: &str) -> Vec<TcxPoint> {
    text.split("<Trackpoint>")
        .skip(1)
        .map(|chunk| {
            let chunk = chunk
                .split("</Trackpoint>")
                .next()
                .expect("a closed Trackpoint");
            let between = |open: &str, close: &str| -> Option<&str> {
                let start = chunk.find(open)? + open.len();
                let end = chunk[start..].find(close)? + start;
                Some(&chunk[start..end])
            };
            TcxPoint {
                time_ms: parse_tcx_time(between("<Time>", "</Time>").expect("a trackpoint Time")),
                watts: between("<Watts>", "</Watts>").map(|value| value.parse().expect("Watts")),
                cadence_rpm: between("<Cadence>", "</Cadence>")
                    .map(|value| value.parse().expect("Cadence")),
                heart_rate_bpm: between("<HeartRateBpm><Value>", "</Value></HeartRateBpm>")
                    .map(|value| value.parse().expect("HeartRateBpm")),
            }
        })
        .collect()
}

fn assert_tcx_matches_model(text: &str, model: &sb_domain::ExportModel) {
    assert!(
        text.contains("<TrainingCenterDatabase"),
        "the TCX root element is written"
    );
    assert_eq!(
        text.matches("<Lap StartTime=").count(),
        model.lap_count(),
        "one Lap per plan block, none on a free or plan-less ride"
    );
    let points = parse_tcx_points(text);
    let rows = model.rows();
    assert_eq!(points.len(), model.sample_count);
    assert_eq!(points.len(), rows.len(), "one trackpoint per resolved row");
    let started = i64::try_from(model.started_at_epoch_ms).expect("an epoch-ms start");
    for (point, row) in points.iter().zip(&rows) {
        assert_eq!(
            point.time_ms,
            started + row.t_ms,
            "the trackpoint time is the CSV t_ms offset from the ride start"
        );
        assert_eq!(point.watts, row.power_w);
        assert_eq!(point.cadence_rpm, row.cadence_rpm);
        assert_eq!(point.heart_rate_bpm, row.heart_rate_bpm);
    }
}

/// Write all three formats for one stored ride through `Shell::export_ride`
/// into test-chosen paths, prove the preview numbers and the written files
/// against the stored record's export model, and hand back the bytes so a
/// later re-export can be compared byte for byte.
fn export_all_three(
    shell: &Shell,
    export_dir: &Path,
    record: &RideRecord,
    stem: &str,
) -> Vec<(ExportFormatDto, ExportPreviewDto, Vec<u8>)> {
    let ride_id = record.header.ride_id.as_str();
    let model = ride_export(record);
    let stamp = local_stamp(record.header.started_at_epoch_ms).expect("the ride's local start");
    let mut written = Vec::new();
    for format in [
        ExportFormatDto::Fit,
        ExportFormatDto::Tcx,
        ExportFormatDto::Csv,
    ] {
        let preview = shell
            .export_preview(ride_id, format)
            .expect("a finalised ride has a preview");
        assert_eq!(preview.format, format);
        assert_eq!(preview.duration_ms, model.duration_ms);
        assert_eq!(preview.sample_count, model.sample_count);
        assert_eq!(preview.interval_count, model.lap_count());
        assert_eq!(preview.ftp_w, model.snapshot.effective_ftp_w.value());
        assert_eq!(preview.max_hr_bpm, record.header.max_hr_bpm);
        assert_eq!(
            preview.suggested_file_name,
            format!("{stamp}_{stem}.{}", format_word(format)),
            "YYYY-MM-DD_HHMM_<stem>.<ext>"
        );

        let destination = export_dir.join(format!("{ride_id}.{}", format_word(format)));
        let result = shell
            .export_ride(
                ride_id,
                format,
                destination.to_str().expect("a UTF-8 destination"),
            )
            .expect("the export writes the chosen path");
        assert_eq!(result.format, format);
        assert_eq!(
            result.file_name,
            destination
                .file_name()
                .and_then(|name| name.to_str())
                .expect("a UTF-8 file name")
        );
        assert_eq!(result.place, destination.to_str().expect("a UTF-8 path"));
        assert_eq!(result.sample_count, model.sample_count);
        let bytes = fs::read(&destination).expect("the export file exists at the chosen path");
        assert_eq!(bytes.len() as u64, result.byte_count);
        match format {
            ExportFormatDto::Fit => assert_fit_matches_model(&bytes, &model),
            ExportFormatDto::Tcx => {
                assert_tcx_matches_model(std::str::from_utf8(&bytes).expect("TCX is UTF-8"), &model)
            }
            ExportFormatDto::Csv => assert_csv_matches_model(
                &parse_csv(std::str::from_utf8(&bytes).expect("CSV is UTF-8")),
                &model,
            ),
        }
        written.push((format, preview, bytes));
    }
    written
}

fn written_bytes(written: &[(ExportFormatDto, ExportPreviewDto, Vec<u8>)]) -> Vec<Vec<u8>> {
    written.iter().map(|(_, _, bytes)| bytes.clone()).collect()
}

#[test]
fn two_rides_restart_history_detail_three_exports_ana10_and_delete_over_sim() {
    let dir = TempDir::new("rehearsal");
    let export_dir = dir.exports();

    // A legacy settings row from before the 2026-12-20 rule: the stored start
    // offset is 110 % (n0 = 10). Every new ride still starts at 100 % of the
    // base FTP — the stored column is never read for a new ride.
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        store
            .save(&SettingsPatch {
                start_scale_n: Some(10),
                ..SettingsPatch::default()
            })
            .expect("the legacy start scale is stored");
    }

    // --- Ride 1: a planned ride with a pause, a gap and a NextBlock --------
    let planned_id: RideId;
    {
        let clock = Arc::new(ManualClock::new(EPOCH_MS));
        let trainer = ScriptableTrainer::new();
        let shell = Shell::from_runtime(
            runtime_in(&dir, Arc::clone(&clock), trainer.clone()),
            SLOW_TICK,
        )
        .expect("the shell opens over a fresh store");

        // The athlete's settings before the first ride: FTP 225 W and a
        // measured max HR of 185 bpm (ANA-12). The legacy stored start scale
        // of 110 % is ignored: a new ride starts at 100 % (effective 225 W).
        shell
            .choose_workout("starter-sweet-spot-3x20")
            .expect("the Sweet Spot starter is in the library");
        let saved = shell
            .save_settings(&SaveSettingsDto { ftp_w: Some(225) })
            .expect("save_settings writes the FTP");
        assert_eq!(saved.settings.ftp_w, 225);
        assert_eq!(
            saved.settings.start_scale_percent, 110,
            "issue 461: the settings read names the legacy stored start scale as stored"
        );
        let selected = saved.pre_ride.expect("a selected plan is answered");
        assert_eq!(
            selected.start_scale_percent, 100,
            "the legacy stored scale is never read for a new ride"
        );
        assert_eq!(
            selected.effective_ftp_w, 225,
            "225 W at the always-100 % start scale"
        );
        shell
            .save_max_hr(&SaveMaxHrDto { bpm: 185 })
            .expect("measured max HR 185 saves");
        shell.pair_trainer(50).expect("the simulator pairs");

        let running = shell.go(None).expect("GO starts the planned ride");
        assert_eq!(running.state, "running");
        let ride_id = running.ride_id.clone().expect("GO opens a ride");
        planned_id = RideId::new(ride_id).expect("a valid ride id");
        assert!(
            running.block_count > 1,
            "the Sweet Spot plan has blocks to advance"
        );

        // Six healthy 1 Hz ticks in block 0: the same tick + pump the shell's
        // 1 Hz loop runs.
        let mut dto = shell.tick().expect("the first tick records a sample");
        assert_eq!(dto.samples, 1);
        for expected in 2..=6 {
            clock.advance_ms(1_000);
            dto = shell.tick().expect("a healthy tick records a sample");
            assert_eq!(dto.samples, expected);
        }
        assert!(shell.gaps().expect("the ride gaps answer").is_empty());

        // Pause: the 20 % hold is written, the clock frozen, recording goes on.
        let paused = shell.pause().expect("pause steps the target down");
        assert!(paused.paused);
        // #280 C2: the response precedes the device ack; settle the hold write
        // so the paused tick samples against the written 20 % hold.
        assert_eq!(shell.pump(0).expect("the hold write settles"), 0);
        clock.advance_ms(1_000);
        let paused_tick = shell.tick().expect("a paused tick records a sample");
        assert_eq!(paused_tick.samples, 7, "the paused sample appends");

        // Resume and Next: block 1 (the first 20 min work block) starts; five
        // ticks clear the 5 s lead-in.
        let resumed = shell.resume().expect("resume restores the target");
        assert!(!resumed.paused);
        let next = shell.next_block().expect("Next moves to block 1");
        assert_eq!(next.block_index, Some(1));
        assert_eq!(shell.pump(0).expect("the resume and next writes settle"), 0);
        for _ in 0..5 {
            clock.advance_ms(1_000);
            shell.tick().expect("a lead-in tick records a sample");
        }
        let cleared = shell.session_state();
        assert!(!cleared.in_lead_in, "the 5 s lead-in is cleared");
        let before_gap = cleared.samples;

        // A scripted 5 s silence on the trainer's stream: the delayed tick
        // records nothing, the next sample closes a `no_sample` gap and no
        // synthetic sample is inserted (DEV-06, NFR-06).
        trainer.script_fault(Fault::Delay { ms: 5_000 });
        clock.advance_ms(1_000);
        let silent = shell.tick().expect("the delayed tick records no sample");
        assert_eq!(silent.samples, before_gap);
        clock.advance_ms(4_000);
        let delayed = shell.tick().expect("the delayed sample arrives");
        assert_eq!(
            delayed.samples,
            before_gap + 1,
            "no synthetic sample is added"
        );
        let gaps = shell.gaps().expect("the ride gaps answer");
        assert_eq!(gaps.len(), 1, "exactly one gap is recorded");
        assert_eq!(gaps[0].cause, GapCause::NoSample);
        assert_eq!(gaps[0].duration_ms(), 5_000);
        clock.advance_ms(1_000);
        shell.tick().expect("a healthy tick after the gap");

        let planned_summary = shell.finish_ride().expect("finish finalises the ride");
        assert!(planned_summary.finalised);
        assert!(!planned_summary.free_ride);
        assert_eq!(planned_summary.ride_id, planned_id.as_str());

        shell.shutdown();
    }

    // The ride id is minted from the clock's epoch millisecond, so the free
    // ride opens on the next hour's clock — the restart over the same store
    // the rehearsal drives.
    let free_id: RideId;
    {
        let clock = Arc::new(ManualClock::new(EPOCH_MS + HOUR_MS));
        let shell = Shell::from_runtime(
            runtime_in(&dir, Arc::clone(&clock), ScriptableTrainer::new()),
            SLOW_TICK,
        )
        .expect("the shell reopens over the same store");
        shell.pair_trainer(50).expect("the simulator pairs again");
        let free = shell.start_free_ride().expect("the free ride starts");
        assert_eq!(free.state, "running");
        free_id = RideId::new(free.ride_id.clone().expect("the free ride opens a ride"))
            .expect("a valid ride id");
        assert_eq!(
            shell
                .tick()
                .expect("the first free tick records a sample")
                .samples,
            1
        );
        for expected in 2..=4 {
            clock.advance_ms(1_000);
            assert_eq!(
                shell.tick().expect("a free tick records a sample").samples,
                expected
            );
        }
        let free_summary = shell.finish_ride().expect("finish finalises the free ride");
        assert!(free_summary.finalised);
        assert!(free_summary.free_ride);

        shell.shutdown();
    }

    // A plan-less legacy ride (Q31 = a) sits in the store beside the two
    // finished ones before the restart.
    let legacy_id = seed_legacy_ride(&dir, "ride-legacy-0b0e");
    assert_ne!(planned_id.as_str(), free_id.as_str());

    // --- Restart: reopen the shell over the same store ---------------------
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 2 * HOUR_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), ScriptableTrainer::new()),
        SLOW_TICK,
    )
    .expect("the shell reopens over the same store");
    shell.start_remembered_devices();
    assert!(
        shell.wait_io_idle(Duration::from_secs(5)),
        "the start reconnect completed"
    );
    let (_, planned_record) = stored_record(&dir, &planned_id);
    let (_, free_record) = stored_record(&dir, &free_id);
    let (_, legacy_record) = stored_record(&dir, &legacy_id);

    // The stored planned record carries the pause, resume, next-block marks
    // and the gap, not only the in-memory host of the first shell.
    assert!(
        planned_record
            .interventions
            .iter()
            .any(|i| matches!(&i.kind, InterventionKind::Pause))
    );
    assert!(
        planned_record
            .interventions
            .iter()
            .any(|i| matches!(&i.kind, InterventionKind::Resume { .. }))
    );
    assert!(
        planned_record
            .interventions
            .iter()
            .any(|i| matches!(&i.kind, InterventionKind::NextBlock))
    );
    assert_eq!(planned_record.gaps.len(), 1);
    assert_eq!(planned_record.gaps[0].cause, GapCause::NoSample);

    // --- ride_history: all / 30d / template filter / newest / oldest --------
    let all_newest = shell
        .ride_history(&query("all", None, "newest"))
        .expect("all rides, newest first");
    assert_eq!(
        all_newest
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec![free_id.as_str(), planned_id.as_str(), legacy_id.as_str()],
        "both finished rides and the legacy ride; the unfinished ride is absent"
    );
    assert_eq!(all_newest.matched_count, 3);
    assert_eq!(all_newest.workouts.len(), 1);
    assert_eq!(all_newest.workouts[0].workout_id, "starter-sweet-spot-3x20");
    assert_eq!(all_newest.workouts[0].workout_name, "Sweet Spot 3 × 20");

    let oldest = shell
        .ride_history(&query("all", None, "oldest"))
        .expect("all rides, oldest first");
    assert_eq!(
        oldest
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec![legacy_id.as_str(), planned_id.as_str(), free_id.as_str()]
    );

    let days30 = shell
        .ride_history(&query("30d", None, "newest"))
        .expect("the 30-day window");
    assert_eq!(
        days30
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec![free_id.as_str(), planned_id.as_str()],
        "the 41-day-old legacy ride drops out of the 30-day window"
    );

    let filtered = shell
        .ride_history(&query("all", Some("starter-sweet-spot-3x20"), "newest"))
        .expect("the template filter");
    assert_eq!(filtered.matched_count, 1);
    assert_eq!(filtered.rides[0].ride_id, planned_id.as_str());

    // Every history row carries the stored record's own numbers and words.
    let planned_row = &all_newest.rides[1];
    let planned_expected = summary_dto(&summarize_ride(&planned_record, None, true), &[]);
    assert!(planned_row.has_plan);
    assert!(!planned_row.free_ride);
    assert_eq!(
        planned_row.workout_id.as_deref(),
        Some("starter-sweet-spot-3x20")
    );
    assert_eq!(
        planned_row.workout_name.as_deref(),
        Some("Sweet Spot 3 × 20")
    );
    assert_eq!(planned_row.duration_ms, planned_expected.duration_ms);
    assert_eq!(planned_row.work_kj, planned_expected.work_kj);
    assert_eq!(planned_row.avg_power_w, planned_expected.avg_power_w);
    assert_eq!(planned_row.sync_state, "localOnly");
    assert!(planned_row.merged_from.is_empty());
    let free_row = &all_newest.rides[0];
    assert!(free_row.free_ride);
    assert!(!free_row.has_plan);
    assert_eq!(free_row.workout_id, None);
    assert_eq!(free_row.workout_name, None);
    let legacy_row = &all_newest.rides[2];
    assert!(!legacy_row.free_ride);
    assert!(!legacy_row.has_plan);
    assert_eq!(legacy_row.workout_id, None);
    assert_eq!(legacy_row.workout_name, None);

    // --- ride_detail: the stored plan's interval table, snapshot and zones --
    let planned_detail = shell
        .ride_detail(planned_id.as_str())
        .expect("the planned ride has a detail");
    assert_eq!(
        planned_detail.workout_name.as_deref(),
        Some("Sweet Spot 3 × 20")
    );
    assert!(
        !planned_detail.intervals.is_empty(),
        "the stored plan gives the interval table"
    );
    assert_eq!(
        planned_detail.intervals.len(),
        planned_record_blocks(&dir, &planned_id)
    );
    assert_eq!(planned_detail.base_ftp_w, 225);
    assert_eq!(
        planned_detail.start_scale_n, 0,
        "the legacy 110 % stored scale does not start a new ride"
    );
    assert_eq!(planned_detail.effective_ftp_w, 225);
    assert_eq!(planned_detail.max_hr_bpm, Some(185));
    assert_eq!(planned_detail.max_hr_source, Some("measured"));
    assert_eq!(planned_detail.hr_zone_times.len(), 5, "Q35 = b: five bands");
    assert_eq!(planned_detail.hr_zone_times[4].high_bpm, 185);
    assert!(
        planned_detail
            .hr_zone_times
            .iter()
            .any(|row| row.duration_ms > 0),
        "the ride's HR samples are attributed to their bands"
    );
    assert_detail_is_the_stored_record(&planned_detail, &planned_record);

    let free_detail = shell
        .ride_detail(free_id.as_str())
        .expect("the free ride has a detail");
    assert!(free_detail.free_ride);
    assert!(free_detail.intervals.is_empty());
    assert!(free_detail.zones.is_empty());
    assert_eq!(free_detail.sweet_spot, None);
    assert_eq!(free_detail.workout_name, None);
    assert_eq!(free_detail.base_ftp_w, 225);
    assert_eq!(free_detail.effective_ftp_w, 225);
    assert_eq!(free_detail.max_hr_bpm, Some(185));
    assert_eq!(free_detail.max_hr_source, Some("measured"));
    assert_eq!(free_detail.hr_zone_times.len(), 5);
    assert_detail_is_the_stored_record(&free_detail, &free_record);

    let legacy_detail = shell
        .ride_detail(legacy_id.as_str())
        .expect("the plan-less legacy ride has a detail");
    assert!(
        legacy_detail.intervals.is_empty(),
        "Q31 = a: no interval table"
    );
    assert_eq!(legacy_detail.workout_name, None);
    assert_eq!(legacy_detail.max_hr_bpm, None, "ANA-12: no default max HR");
    assert_eq!(legacy_detail.max_hr_source, None);
    assert!(legacy_detail.hr_zone_times.is_empty());
    assert_eq!(legacy_detail.base_ftp_w, 200);
    assert_detail_is_the_stored_record(&legacy_detail, &legacy_record);

    // An unknown ride is refused non-retryably.
    let error = shell
        .ride_detail("ride-missing")
        .expect_err("no detail for a ride the store does not hold");
    assert!(!error.retryable, "{}", error.message);

    // --- Three exports of every ride, decoded --------------------------------
    let planned_exports = export_all_three(&shell, &export_dir, &planned_record, "sweet-spot-3-20");
    let free_exports = export_all_three(&shell, &export_dir, &free_record, "free-ride");
    let legacy_exports = export_all_three(&shell, &export_dir, &legacy_record, "ride-legacy-0b0e");
    // Q31 = a: the free ride and the plan-less ride carry no laps;
    // `assert_fit_matches_model`/`assert_tcx_matches_model` prove zero laps
    // against the stored export model, and the preview agrees.
    for (_, preview, _) in free_exports.iter().chain(&legacy_exports) {
        assert_eq!(preview.interval_count, 0, "Q31 = a: no laps");
    }
    for (_, preview, _) in &planned_exports {
        assert_eq!(
            preview.interval_count,
            planned_record_blocks(&dir, &planned_id)
        );
        assert_eq!(preview.ftp_w, 225);
        assert_eq!(preview.max_hr_bpm, Some(185));
    }

    // --- ANA-10: changing FTP and max HR leaves both finished rides alone ----
    let history_before = shell
        .ride_history(&query("all", None, "newest"))
        .expect("history before the settings change");
    assert_eq!(history_before, all_newest);

    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("a workout is selected for the settings write");
    let changed = shell
        .save_settings(&SaveSettingsDto { ftp_w: Some(300) })
        .expect("FTP changes to 300 W");
    assert_eq!(changed.settings.ftp_w, 300);
    let changed_check = changed.pre_ride.expect("a selected plan is answered");
    assert_eq!(changed_check.effective_ftp_w, 300);
    let settings = shell
        .save_max_hr(&SaveMaxHrDto { bpm: 190 })
        .expect("max HR changes to 190 bpm");
    assert_eq!(settings.ftp_w, 300);
    assert_eq!(settings.max_hr_bpm, Some(190));
    assert_eq!(settings.max_hr_source, Some("measured"));

    // History, detail (zones, interval targets, snapshot, HR-zone times) and
    // all three exports of both finished rides are byte-for-byte unchanged.
    assert_eq!(
        shell
            .ride_history(&query("all", None, "newest"))
            .expect("history after the settings change"),
        history_before,
        "ANA-10: history rows keep the rides' own values"
    );
    assert_eq!(
        shell
            .ride_detail(planned_id.as_str())
            .expect("the planned detail after the settings change"),
        planned_detail,
        "ANA-10: zone shares, Sweet Spot, interval targets, snapshot and HR-zone times unchanged"
    );
    assert_eq!(
        shell
            .ride_detail(free_id.as_str())
            .expect("the free detail after the settings change"),
        free_detail
    );
    assert_eq!(
        shell
            .ride_detail(legacy_id.as_str())
            .expect("the legacy detail after the settings change"),
        legacy_detail
    );

    for (ride_id, before, stem) in [
        (planned_id.as_str(), &planned_exports, "sweet-spot-3-20"),
        (free_id.as_str(), &free_exports, "free-ride"),
    ] {
        for (format, preview_before, bytes_before) in before {
            let preview_after = shell
                .export_preview(ride_id, *format)
                .expect("the preview after the settings change");
            assert_eq!(
                &preview_after, preview_before,
                "the export preview keeps the ride's own snapshot"
            );
            let destination = export_dir.join(format!("after-{ride_id}.{}", format_word(*format)));
            let result = shell
                .export_ride(
                    ride_id,
                    *format,
                    destination.to_str().expect("a UTF-8 destination"),
                )
                .expect("the re-export writes");
            assert_eq!(result.sample_count, preview_before.sample_count);
            let bytes_after = fs::read(&destination).expect("the re-export file exists");
            assert_eq!(
                &bytes_after, bytes_before,
                "ANA-10: the {stem} {format:?} export is byte-identical after the settings change"
            );
        }
    }

    // --- A third ride opened afterwards carries the new max HR (ANA-12) -----
    let third = shell.start_free_ride().expect("a third ride starts");
    let third_id = RideId::new(third.ride_id.clone().expect("the third ride opens a ride"))
        .expect("a valid ride id");
    assert_eq!(shell.tick().expect("the first third-ride tick").samples, 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.tick().expect("a second third-ride tick").samples, 2);
    shell
        .finish_ride()
        .expect("finish finalises the third ride");
    let third_detail = shell
        .ride_detail(third_id.as_str())
        .expect("the third ride has a detail");
    assert_eq!(third_detail.max_hr_bpm, Some(190), "ANA-12: the new max HR");
    assert_eq!(third_detail.max_hr_source, Some("measured"));
    assert_eq!(third_detail.base_ftp_w, 300, "ANA-12: the new FTP");
    assert_eq!(third_detail.effective_ftp_w, 300);
    assert_eq!(third_detail.start_scale_n, 0);
    assert_eq!(third_detail.hr_zone_times.len(), 5);
    assert_eq!(
        third_detail.hr_zone_times[4].high_bpm, 190,
        "the top band ends at the new max HR"
    );
    let (_, third_record) = stored_record(&dir, &third_id);
    assert_detail_is_the_stored_record(&third_detail, &third_record);
    let after_third = shell
        .ride_history(&query("all", None, "newest"))
        .expect("history with the third ride");
    assert_eq!(
        after_third
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec![
            third_id.as_str(),
            free_id.as_str(),
            planned_id.as_str(),
            legacy_id.as_str()
        ]
    );
    // The two older rides still carry their own 225 W / 185 bpm snapshot.
    assert_eq!(
        shell
            .ride_detail(planned_id.as_str())
            .expect("the planned detail"),
        planned_detail
    );

    // An unfinished ride (a stored header with no finalisation index row) is
    // never listed, never detailed and never exportable.
    let unfinished_id = seed_unfinished_ride(&dir, "ride-unfinished");
    assert_eq!(
        shell
            .ride_history(&query("all", None, "newest"))
            .expect("history with an unfinished ride"),
        after_third,
        "an unfinished ride is not listed"
    );
    let detail_error = shell
        .ride_detail(unfinished_id.as_str())
        .expect_err("no detail without a finalisation row");
    assert!(!detail_error.retryable, "{}", detail_error.message);
    let preview_error = shell
        .export_preview(unfinished_id.as_str(), ExportFormatDto::Csv)
        .expect_err("no preview without a finalisation row");
    assert!(!preview_error.retryable, "{}", preview_error.message);

    // --- Delete one ride through the explicit confirmed path (Q29, Q30) -----
    // The BE-42 use case is driven directly over the store: the shell's own
    // `delete_ride` forwarder is the follow-up card `t_acc82ae9` (not on this
    // branch), and the deletion is read back through the shell's history,
    // detail and export commands.
    let mut deleter = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let before_delete = shell
        .ride_history(&query("all", None, "newest"))
        .expect("history before the delete");

    // Without the explicit confirmation nothing changes.
    let refused = delete_ride(&mut deleter, clock.as_ref(), planned_id.as_str(), false)
        .expect_err("an unconfirmed delete is refused");
    assert!(
        matches!(refused, AppError::DeleteRefused { .. }),
        "the use case refuses before the store is called: {refused}"
    );
    assert_eq!(
        shell
            .ride_history(&query("all", None, "newest"))
            .expect("history after the refused delete"),
        before_delete,
        "an unconfirmed delete changes nothing"
    );
    assert_eq!(
        shell
            .ride_detail(planned_id.as_str())
            .expect("the ride still has a detail"),
        planned_detail
    );

    // With the confirmation the ride and its rows are removed, one tombstone
    // stays and the other rides are untouched.
    let deletion = delete_ride(&mut deleter, clock.as_ref(), planned_id.as_str(), true)
        .expect("the confirmed delete removes the ride");
    assert_eq!(deletion.ride_id, planned_id);
    assert_eq!(deletion.reason, DeletionReason::Athlete);
    assert_eq!(deletion.deleted_at_ms, clock.epoch_millis());
    assert!(!deletion.content_hash.is_empty());
    assert_eq!(
        deleter
            .ride_deletion(&planned_id)
            .expect("the tombstone reads"),
        Some(deletion),
        "the tombstone row outlives the deleted ride"
    );
    assert!(
        deleter
            .read_record(&planned_id)
            .expect("the record read")
            .is_none(),
        "the ride's rows are gone"
    );
    let second = delete_ride(&mut deleter, clock.as_ref(), planned_id.as_str(), true)
        .expect_err("a second delete is refused");
    assert!(
        matches!(second, AppError::DeleteRefused { .. } | AppError::Port(_)),
        "a second delete changes nothing: {second}"
    );

    // History drops the ride; detail and export refuse it non-retryably.
    let after_delete = shell
        .ride_history(&query("all", None, "newest"))
        .expect("history after the delete");
    assert_eq!(
        after_delete
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec![third_id.as_str(), free_id.as_str(), legacy_id.as_str()],
        "the deleted ride is gone from history and the rest stay intact"
    );
    assert_eq!(after_delete.matched_count, 3);
    let detail_error = shell
        .ride_detail(planned_id.as_str())
        .expect_err("a deleted ride has no detail");
    assert!(!detail_error.retryable, "{}", detail_error.message);
    let preview_error = shell
        .export_preview(planned_id.as_str(), ExportFormatDto::Fit)
        .expect_err("a deleted ride has no preview");
    assert!(!preview_error.retryable, "{}", preview_error.message);
    let gone = export_dir.join("deleted.fit");
    let export_error = shell
        .export_ride(
            planned_id.as_str(),
            ExportFormatDto::Fit,
            gone.to_str().expect("a UTF-8 destination"),
        )
        .expect_err("a deleted ride cannot be exported");
    assert!(!export_error.retryable, "{}", export_error.message);
    assert!(!gone.exists(), "the refused export wrote nothing");

    // The rides that were not deleted keep their detail and exports. Deleting
    // the planned ride removes it from the counted rides of the all-workouts
    // Max curve (DATA-15), so the Max on the surviving details shrinks while
    // every other field stays unchanged.
    let store_after = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    let expected_max: Vec<sb_ipc::PowerCurvePointDto> = sb_app::power_curve_max(&store_after)
        .expect("the store answers the Max")
        .into_iter()
        .map(|point| sb_ipc::PowerCurvePointDto {
            duration_s: point.duration_s,
            best_power_w: point.best_power_w.value(),
        })
        .collect();
    drop(store_after);
    assert_ne!(
        expected_max, free_detail.power_curve_max,
        "the deleted ride's power contributed to the Max before the delete"
    );
    let free_detail_after = shell
        .ride_detail(free_id.as_str())
        .expect("the free detail after the delete");
    let mut expected_free_detail = free_detail.clone();
    expected_free_detail.power_curve_max = expected_max.clone();
    assert_eq!(
        free_detail_after, expected_free_detail,
        "every field but the all-workouts Max is unchanged by the delete"
    );
    let legacy_detail_after = shell
        .ride_detail(legacy_id.as_str())
        .expect("the legacy detail after the delete");
    let mut expected_legacy_detail = legacy_detail.clone();
    expected_legacy_detail.power_curve_max = expected_max.clone();
    assert_eq!(
        legacy_detail_after, expected_legacy_detail,
        "every field but the all-workouts Max is unchanged by the delete"
    );
    let kept = shell
        .ride_detail(third_id.as_str())
        .expect("the third detail after the delete");
    let mut expected_third_detail = third_detail.clone();
    expected_third_detail.power_curve_max = expected_max;
    assert_eq!(kept, expected_third_detail);

    // The surviving ride's stored record and its three exports are unchanged.
    let (_, free_record_after) = stored_record(&dir, &free_id);
    assert_eq!(free_record_after, free_record);
    let free_exports_after = export_all_three(&shell, &export_dir, &free_record_after, "free-ride");
    assert_eq!(
        written_bytes(&free_exports_after),
        written_bytes(&free_exports),
        "the surviving ride's exports are unchanged"
    );

    shell.shutdown();
}

/// The number of plan blocks of the stored planned ride — the lap count every
/// export of it carries.
fn planned_record_blocks(dir: &TempDir, ride: &RideId) -> usize {
    let (_, record) = stored_record(dir, ride);
    record
        .plan
        .as_ref()
        .expect("the planned ride stores its plan")
        .blocks
        .len()
}

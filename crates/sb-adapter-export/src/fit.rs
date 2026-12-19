//! FIT export over the domain `ExportModel` (BE-37, DATA-05).
//!
//! The file is a FIT Protocol 2.0 activity file written through the
//! `rustyfit` encoder (BSD-3-Clause), every message built from the one
//! [`ExportModel`] of BE-31 so the FIT file carries the same resolved rows,
//! gaps, source changes, laps and snapshot as the CSV and TCX writers of
//! BE-36. Nothing is resampled or interpolated: one `record` message is
//! written per resolved export row ([`ExportModel::rows`]), a metric the
//! ride carried nothing for is **omitted** (the FIT "invalid" sentinel, never
//! an invented `0`) and stored readings are written verbatim.
//!
//! **Why `rustyfit` and not `fit-encoder`.** BE-37's plan named
//! `fit-encoder = "0.2"` as the writer and allowed a switch to `rustyfit`'s
//! encoder if `fit-encoder` cannot emit the standard session
//! `threshold_power`. It cannot: `fit-encoder` 0.2 models the session message
//! without `threshold_power` and offers no raw-field path into a session (it
//! also cannot attach developer fields to `event` messages), so the writer
//! uses `rustyfit` 0.11.3's protocol-level encoder. The round-trip test
//! decodes the bytes with `fitparser` 0.12 (an independent decoder) **and**
//! with `rustyfit`'s decoder with CRC validation on.
//!
//! Messages written:
//!
//! * `file_id` — an activity file created at the ride start.
//! * `developer_data_id` and one `field_description` per developer field
//!   below, declared before the first message that uses them.
//! * `event` — timer start/stop, plus:
//!   * **gaps as events:** one `user_marker` (`event_type = marker`) per
//!     stored [`RideGap`] at the gap's start, with the gap duration in
//!     milliseconds in the event's `data` field. No synthetic record is
//!     inserted for the hole;
//!   * **a source failover as an event + developer fields:** one
//!     `user_marker` event at the `SourceSwitch` time whose developer fields
//!     name the metric, the old and new device and the ride-relative time in
//!     milliseconds (`source_metric`, `source_old`, `source_new`,
//!     `source_time_ms`; a `None` side is omitted, never invented).
//! * `record` — one per resolved export row: `timestamp` (UTC seconds; FIT's
//!   protocol resolution is one second, so a row's timestamp is the UTC
//!   second of its instant, floored; every row still gets its own record),
//!   `power`, `heart_rate`, `cadence` and `speed` (metres per second, FIT's
//!   `m/s × 1000` integer scale) only where the row carried that metric.
//! * `lap` — one per plan block from [`ExportModel::laps`], with `start_time`,
//!   `timestamp`, `total_elapsed_time`/`total_timer_time` in milliseconds and
//!   **`target_power` in the developer field** of the same name. A free ride
//!   and a plan-less legacy ride write **no `lap` message** (Q31 = a).
//! * `session` — `start_time`, `timestamp`, `total_elapsed_time`,
//!   `total_timer_time`, `sport = cycling`, `sub_sport = indoor_cycling`,
//!   **`threshold_power` = the ride's `effective_ftp_w`**, the averages and
//!   maxima the records add up to (omitted when the ride carried no such
//!   series), and the snapshot developer fields `base_ftp`, `start_scale`,
//!   `step_count` and `zone_model`. `num_laps` is the number of laps written
//!   (zero when the ride has none).
//! * `activity` — the activity start/stop envelope with `num_sessions = 1`.
//!
//! Developer fields belong to one application (`DEVELOPER_APPLICATION_ID`)
//! and are declared once in [`field_descriptions`]; their numbers and names
//! are the public constants below so tests and later readers share one
//! spelling.

use embedded_io::{ErrorType, Seek, SeekFrom, Write};
use rustyfit::Encoder;
use rustyfit::profile::{PROFILE_VERSION, mesgdef as md, typedef as td};
use rustyfit::proto::{DeveloperField, FIT, FileHeader, Message, ProtocolVersion, Value};
use sb_domain::{ExportLap, ExportModel, ExportRow, RideGap, SourceChange};
use sb_ports::PortError;

/// The StatsBiker FIT developer application id (16 bytes).
pub const DEVELOPER_APPLICATION_ID: [u8; 16] = *b"StatsBiker-FIT01";
/// The developer data index every StatsBiker developer field uses.
pub const DEVELOPER_DATA_INDEX: u8 = 0;
/// The application version written to `developer_data_id` (1.00).
pub const DEVELOPER_APPLICATION_VERSION: u32 = 100;

/// Session developer field: the ride's base FTP in watts.
pub const SESSION_FIELD_BASE_FTP: u8 = 0;
/// Session developer field: the scale offset at Start (`start_scale_n`, %).
pub const SESSION_FIELD_START_SCALE: u8 = 1;
/// Session developer field: the number of scale steps taken (`step_count`).
pub const SESSION_FIELD_STEP_COUNT: u8 = 2;
/// Session developer field: the ride's zone model word.
pub const SESSION_FIELD_ZONE_MODEL: u8 = 3;
/// Lap developer field: the block's target power as ridden, in watts.
pub const LAP_FIELD_TARGET_POWER: u8 = 4;
/// Event developer field: the metric whose source changed.
pub const EVENT_FIELD_SOURCE_METRIC: u8 = 5;
/// Event developer field: the old source device id.
pub const EVENT_FIELD_SOURCE_OLD: u8 = 6;
/// Event developer field: the new source device id.
pub const EVENT_FIELD_SOURCE_NEW: u8 = 7;
/// Event developer field: the ride-relative switch time in milliseconds.
pub const EVENT_FIELD_SOURCE_TIME_MS: u8 = 8;

/// The developer field name of a lap's target power.
pub const TARGET_POWER_FIELD_NAME: &str = "target_power";
/// The developer field name of the session's base FTP.
pub const BASE_FTP_FIELD_NAME: &str = "base_ftp";
/// The developer field name of the session's start scale offset.
pub const START_SCALE_FIELD_NAME: &str = "start_scale";
/// The developer field name of the session's scale step count.
pub const STEP_COUNT_FIELD_NAME: &str = "step_count";
/// The developer field name of the session's zone model word.
pub const ZONE_MODEL_FIELD_NAME: &str = "zone_model";
/// The developer field name of a failover event's metric word.
pub const SOURCE_METRIC_FIELD_NAME: &str = "source_metric";
/// The developer field name of a failover event's old device id.
pub const SOURCE_OLD_FIELD_NAME: &str = "source_old";
/// The developer field name of a failover event's new device id.
pub const SOURCE_NEW_FIELD_NAME: &str = "source_new";
/// The developer field name of a failover event's ride-relative time (ms).
pub const SOURCE_TIME_MS_FIELD_NAME: &str = "source_time_ms";

/// Render the ride's export model as a FIT activity file.
///
/// Returns the bytes of the file (header, message data, CRC) or a
/// [`PortError::Store`] when the model carries a value FIT cannot represent
/// (a timestamp outside FIT's epoch range, a duration past FIT's millisecond
/// range, or a stored reading equal to FIT's "invalid" sentinel). Nothing is
/// clamped or silently dropped.
pub fn to_fit(model: &ExportModel) -> Result<Vec<u8>, PortError> {
    let started_ms = i128::from(model.started_at_epoch_ms);
    let duration_ms = u32_from_ms(model.duration_ms.max(0), "ride duration")?;
    let ended_ms = started_ms + i128::from(model.duration_ms.max(0));
    let started = fit_time(started_ms)?;
    let ended = fit_time(ended_ms)?;

    let mut messages: Vec<Message> = Vec::new();
    messages.push(file_id_message(started));
    messages.push(developer_data_id_message());
    for (number, base_type, name, units) in field_descriptions() {
        messages.push(field_description_message(number, base_type, name, units));
    }
    messages.push(timer_event(started, td::EventType::START));

    let rows = model.rows();
    let mut items: Vec<Item<'_>> = Vec::new();
    for gap in &model.gaps {
        items.push(Item::Gap(gap));
    }
    for change in &model.source_changes {
        items.push(Item::SourceChange(change));
    }
    for row in rows {
        items.push(Item::Row(row));
    }
    for (index, lap) in model.laps.iter().enumerate() {
        items.push(Item::Lap(index, lap));
    }
    items.sort_by_key(|item| (item.t_ms(), item.rank()));

    for item in &items {
        let message = match item {
            Item::Gap(gap) => gap_event(started_ms, gap)?,
            Item::SourceChange(change) => source_change_event(started_ms, change)?,
            Item::Row(row) => record_message(started_ms, row)?,
            Item::Lap(index, lap) => lap_message(started_ms, *index, lap)?,
        };
        messages.push(message);
    }

    messages.push(timer_event(ended, td::EventType::STOP));
    messages.push(session_message(model, started, ended, duration_ms)?);
    messages.push(activity_message(ended, duration_ms));

    let mut encoder = Encoder::builder()
        .protocol_version(ProtocolVersion::V2)
        .build();
    let mut fit = FIT {
        file_header: FileHeader {
            size: 14,
            protocol_version: ProtocolVersion::V2,
            profile_version: PROFILE_VERSION,
            data_size: 0,
            crc: 0,
        },
        messages,
        crc: 0,
    };
    let mut sink = VecSink::new();
    encoder
        .encode(&mut sink, &mut fit)
        .map_err(|err| PortError::Store(format!("FIT export could not be encoded: {err}")))?;
    Ok(sink.into_bytes())
}

/// One timed item of the activity, ordered by ride-relative time and then by
/// rank so a mark and a record at the same instant always land in the same
/// order.
enum Item<'a> {
    Gap(&'a RideGap),
    SourceChange(&'a SourceChange),
    Row(ExportRow),
    Lap(usize, &'a ExportLap),
}

impl Item<'_> {
    fn t_ms(&self) -> i64 {
        match self {
            Item::Gap(gap) => gap.start.as_millis(),
            Item::SourceChange(change) => change.t_ms,
            Item::Row(row) => row.t_ms,
            Item::Lap(_, lap) => lap.end_ms.max(lap.start_ms),
        }
    }

    fn rank(&self) -> u8 {
        match self {
            Item::Gap(_) | Item::SourceChange(_) => 0,
            Item::Row(_) => 1,
            Item::Lap(_, _) => 2,
        }
    }
}

/// The developer field descriptions this writer declares, in field-number
/// order: `(number, base type, name, units)`.
fn field_descriptions() -> [(u8, td::FitBaseType, &'static str, &'static str); 9] {
    [
        (
            SESSION_FIELD_BASE_FTP,
            td::FitBaseType::UINT16,
            BASE_FTP_FIELD_NAME,
            "W",
        ),
        (
            SESSION_FIELD_START_SCALE,
            td::FitBaseType::SINT16,
            START_SCALE_FIELD_NAME,
            "%",
        ),
        (
            SESSION_FIELD_STEP_COUNT,
            td::FitBaseType::SINT16,
            STEP_COUNT_FIELD_NAME,
            "steps",
        ),
        (
            SESSION_FIELD_ZONE_MODEL,
            td::FitBaseType::STRING,
            ZONE_MODEL_FIELD_NAME,
            "",
        ),
        (
            LAP_FIELD_TARGET_POWER,
            td::FitBaseType::UINT16,
            TARGET_POWER_FIELD_NAME,
            "W",
        ),
        (
            EVENT_FIELD_SOURCE_METRIC,
            td::FitBaseType::STRING,
            SOURCE_METRIC_FIELD_NAME,
            "",
        ),
        (
            EVENT_FIELD_SOURCE_OLD,
            td::FitBaseType::STRING,
            SOURCE_OLD_FIELD_NAME,
            "",
        ),
        (
            EVENT_FIELD_SOURCE_NEW,
            td::FitBaseType::STRING,
            SOURCE_NEW_FIELD_NAME,
            "",
        ),
        (
            EVENT_FIELD_SOURCE_TIME_MS,
            td::FitBaseType::UINT32,
            SOURCE_TIME_MS_FIELD_NAME,
            "ms",
        ),
    ]
}

fn file_id_message(started: td::DateTime) -> Message {
    let mut id = md::FileId::new();
    id.r#type = td::File::ACTIVITY;
    id.manufacturer = td::Manufacturer::DEVELOPMENT;
    id.time_created = started;
    id.product_name = "StatsBiker".into();
    Message::from(id)
}

fn developer_data_id_message() -> Message {
    let mut id = md::DeveloperDataId::new();
    id.application_id = Box::from(&DEVELOPER_APPLICATION_ID[..]);
    id.manufacturer_id = td::Manufacturer::DEVELOPMENT;
    id.developer_data_index = DEVELOPER_DATA_INDEX;
    id.application_version = DEVELOPER_APPLICATION_VERSION;
    Message::from(id)
}

fn field_description_message(
    number: u8,
    base_type: td::FitBaseType,
    name: &str,
    units: &str,
) -> Message {
    let mut description = md::FieldDescription::new();
    description.developer_data_index = DEVELOPER_DATA_INDEX;
    description.field_definition_number = number;
    description.fit_base_type_id = base_type;
    description.field_name = Box::from([Box::<str>::from(name)]);
    description.units = Box::from([Box::<str>::from(units)]);
    Message::from(description)
}

fn developer_field(number: u8, value: Value) -> DeveloperField {
    DeveloperField {
        num: number,
        developer_data_index: DEVELOPER_DATA_INDEX,
        value,
    }
}

fn timer_event(timestamp: td::DateTime, event_type: td::EventType) -> Message {
    let mut event = md::Event::new();
    event.timestamp = timestamp;
    event.event = td::Event::TIMER;
    event.event_type = event_type;
    Message::from(event)
}

fn gap_event(started_ms: i128, gap: &RideGap) -> Result<Message, PortError> {
    let timestamp = fit_time(started_ms + i128::from(gap.start.as_millis()))?;
    let duration_ms = u32_from_ms(gap.duration_ms().max(0), "gap duration")?;
    let mut event = md::Event::new();
    event.timestamp = timestamp;
    event.event = td::Event::USER_MARKER;
    event.event_type = td::EventType::MARKER;
    event.data = duration_ms;
    Ok(Message::from(event))
}

fn source_change_event(started_ms: i128, change: &SourceChange) -> Result<Message, PortError> {
    let timestamp = fit_time(started_ms + i128::from(change.t_ms))?;
    let mut event = md::Event::new();
    event.timestamp = timestamp;
    event.event = td::Event::USER_MARKER;
    event.event_type = td::EventType::MARKER;
    event.developer_fields.push(developer_field(
        EVENT_FIELD_SOURCE_METRIC,
        Value::String(Box::from(change.metric.word())),
    ));
    if let Some(from) = &change.from_device {
        event.developer_fields.push(developer_field(
            EVENT_FIELD_SOURCE_OLD,
            Value::String(Box::from(from.as_str())),
        ));
    }
    if let Some(to) = &change.to_device {
        event.developer_fields.push(developer_field(
            EVENT_FIELD_SOURCE_NEW,
            Value::String(Box::from(to.as_str())),
        ));
    }
    let time_ms = u32::try_from(change.t_ms)
        .map_err(|_| fit_error("source change time is outside FIT's range"))?;
    event.developer_fields.push(developer_field(
        EVENT_FIELD_SOURCE_TIME_MS,
        Value::Uint32(time_ms),
    ));
    Ok(Message::from(event))
}

fn record_message(started_ms: i128, row: &ExportRow) -> Result<Message, PortError> {
    let mut record = md::Record::new();
    record.timestamp = fit_time(started_ms + i128::from(row.t_ms))?;
    if let Some(power_w) = row.power_w {
        record.power = fit_u16(power_w, "power")?;
    }
    if let Some(bpm) = row.heart_rate_bpm {
        record.heart_rate = fit_u8(bpm, "heart rate")?;
    }
    if let Some(rpm) = row.cadence_rpm {
        record.cadence = fit_u8(rpm, "cadence")?;
    }
    if let Some(kmh) = row.speed_kmh {
        record.speed = speed_mps_scaled(kmh)?;
    }
    Ok(Message::from(record))
}

fn lap_message(started_ms: i128, index: usize, lap: &ExportLap) -> Result<Message, PortError> {
    let start_ms = lap.start_ms;
    let end_ms = lap.end_ms.max(lap.start_ms);
    let mut message = md::Lap::new();
    let message_index =
        u16::try_from(index).map_err(|_| fit_error("too many laps for FIT's message index"))?;
    message.message_index = td::MessageIndex(message_index);
    message.start_time = fit_time(started_ms + i128::from(start_ms))?;
    message.timestamp = fit_time(started_ms + i128::from(end_ms))?;
    let duration = u32_from_ms((end_ms - start_ms).max(0), "lap duration")?;
    message.total_elapsed_time = duration;
    message.total_timer_time = duration;
    message.event = td::Event::LAP;
    message.event_type = td::EventType::STOP;
    message.sport = td::Sport::CYCLING;
    message.sub_sport = td::SubSport::INDOOR_CYCLING;
    message.lap_trigger = td::LapTrigger::MANUAL;
    message.developer_fields.push(developer_field(
        LAP_FIELD_TARGET_POWER,
        Value::Uint16(fit_u16(
            u32::from(lap.target_w.value()),
            "lap target power",
        )?),
    ));
    Ok(Message::from(message))
}

fn session_message(
    model: &ExportModel,
    started: td::DateTime,
    ended: td::DateTime,
    duration_ms: u32,
) -> Result<Message, PortError> {
    let snapshot = &model.snapshot;
    let mut session = md::Session::new();
    session.message_index = td::MessageIndex(0);
    session.start_time = started;
    session.timestamp = ended;
    session.event = td::Event::SESSION;
    session.event_type = td::EventType::STOP;
    session.sport = td::Sport::CYCLING;
    session.sub_sport = td::SubSport::INDOOR_CYCLING;
    session.total_elapsed_time = duration_ms;
    session.total_timer_time = duration_ms;
    session.threshold_power = fit_u16(
        u32::from(snapshot.effective_ftp_w.value()),
        "threshold power",
    )?;
    let lap_count = u16::try_from(model.laps.len())
        .map_err(|_| fit_error("too many laps for FIT's lap count"))?;
    session.num_laps = lap_count;
    if lap_count > 0 {
        session.first_lap_index = 0;
    }

    if let Some((avg, max)) = average_and_max_u32(model.power_w.iter().map(|p| p.value))? {
        session.avg_power = fit_u16(avg, "average power")?;
        session.max_power = fit_u16(max, "maximum power")?;
    }
    if let Some((avg, max)) = average_and_max_u32(model.heart_rate_bpm.iter().map(|p| p.value))? {
        session.avg_heart_rate = fit_u8(avg, "average heart rate")?;
        session.max_heart_rate = fit_u8(max, "maximum heart rate")?;
    }
    if let Some((avg, max)) = average_and_max_u32(model.cadence_rpm.iter().map(|p| p.value))? {
        session.avg_cadence = fit_u8(avg, "average cadence")?;
        session.max_cadence = fit_u8(max, "maximum cadence")?;
    }
    if !model.speed_kmh.is_empty() {
        let mut sum = 0u64;
        let mut max = 0u16;
        for point in &model.speed_kmh {
            let scaled = speed_mps_scaled(point.value)?;
            sum += u64::from(scaled);
            max = max.max(scaled);
        }
        let count = model.speed_kmh.len() as u64;
        let avg = u16::try_from((sum + count / 2) / count)
            .map_err(|_| fit_error("average speed is outside FIT's range"))?;
        session.avg_speed = avg;
        session.max_speed = max;
    }

    session.developer_fields.push(developer_field(
        SESSION_FIELD_BASE_FTP,
        Value::Uint16(fit_u16(u32::from(snapshot.base_ftp_w.value()), "base FTP")?),
    ));
    session.developer_fields.push(developer_field(
        SESSION_FIELD_START_SCALE,
        Value::Int16(snapshot.start_scale_n),
    ));
    session.developer_fields.push(developer_field(
        SESSION_FIELD_STEP_COUNT,
        Value::Int16(snapshot.step_count),
    ));
    session.developer_fields.push(developer_field(
        SESSION_FIELD_ZONE_MODEL,
        Value::String(Box::from(snapshot.zone_model.as_str())),
    ));
    Ok(Message::from(session))
}

fn activity_message(ended: td::DateTime, duration_ms: u32) -> Message {
    let mut activity = md::Activity::new();
    activity.timestamp = ended;
    activity.total_timer_time = duration_ms;
    activity.num_sessions = 1;
    activity.r#type = td::Activity::MANUAL;
    activity.event = td::Event::ACTIVITY;
    activity.event_type = td::EventType::STOP;
    Message::from(activity)
}

/// The rounded half-up mean and maximum of a non-empty u32 series.
fn average_and_max_u32(
    values: impl ExactSizeIterator<Item = u32>,
) -> Result<Option<(u32, u32)>, PortError> {
    if values.len() == 0 {
        return Ok(None);
    }
    let count = values.len() as u64;
    let mut sum = 0u64;
    let mut max = 0u32;
    for value in values {
        sum += u64::from(value);
        max = max.max(value);
    }
    let avg = u32::try_from((sum + count / 2) / count)
        .map_err(|_| fit_error("average reading is outside FIT's range"))?;
    Ok(Some((avg, max)))
}

/// Speed in the FIT record/session unit: metres per second scaled by 1000
/// (`m/s × 1000`), converted from the stored whole km/h with half-up
/// rounding (`km/h × 1000 / 3.6 = km/h × 2500 / 9`).
fn speed_mps_scaled(kmh: u32) -> Result<u16, PortError> {
    let scaled = (u64::from(kmh) * 2500 + 4) / 9;
    let value = u16::try_from(scaled)
        .ok()
        .filter(|value| *value != u16::MAX)
        .ok_or_else(|| fit_error("speed is outside FIT's range"))?;
    Ok(value)
}

fn fit_u16(value: u32, what: &'static str) -> Result<u16, PortError> {
    u16::try_from(value)
        .ok()
        .filter(|value| *value != u16::MAX)
        .ok_or_else(|| fit_error(what))
}

fn fit_u8(value: u32, what: &'static str) -> Result<u8, PortError> {
    u8::try_from(value)
        .ok()
        .filter(|value| *value != u8::MAX)
        .ok_or_else(|| fit_error(what))
}

fn u32_from_ms(value: i64, what: &'static str) -> Result<u32, PortError> {
    u32::try_from(value).map_err(|_| fit_error(what))
}

/// A UTC instant in milliseconds as a FIT `date_time` (whole UTC seconds;
/// FIT's protocol resolution is one second, so sub-second milliseconds are
/// floored, never rounded up into a different second).
fn fit_time(unix_ms: i128) -> Result<td::DateTime, PortError> {
    let secs = unix_ms.div_euclid(1000);
    let secs = i64::try_from(secs).map_err(|_| fit_error("timestamp"))?;
    let fit = td::DateTime::from_unix_timestamp(secs);
    if fit.0 == u32::MAX || fit.0 < td::DateTime::MIN.0 {
        return Err(fit_error("timestamp"));
    }
    Ok(fit)
}

fn fit_error(what: &'static str) -> PortError {
    PortError::Store(format!("FIT export cannot encode the ride's {what}"))
}

/// The in-memory sink the encoder writes into. FIT's encoder needs a
/// `Write + Seek` target to patch the file header with the data size and
/// header CRC once the last message is written.
struct VecSink {
    bytes: Vec<u8>,
    pos: usize,
}

impl VecSink {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            pos: 0,
        }
    }

    fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

#[derive(Debug)]
struct SinkError;

impl core::fmt::Display for SinkError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("FIT sink seek out of range")
    }
}

impl embedded_io::Error for SinkError {
    fn kind(&self) -> embedded_io::ErrorKind {
        embedded_io::ErrorKind::Other
    }
}

impl std::error::Error for SinkError {}

impl ErrorType for VecSink {
    type Error = SinkError;
}

impl Write for VecSink {
    fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
        let end = self.pos.checked_add(buf.len()).ok_or(SinkError)?;
        if end > self.bytes.len() {
            self.bytes.resize(end, 0);
        }
        self.bytes[self.pos..end].copy_from_slice(buf);
        self.pos = end;
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl Seek for VecSink {
    fn seek(&mut self, pos: SeekFrom) -> Result<u64, Self::Error> {
        let target = match pos {
            SeekFrom::Start(offset) => i128::from(offset),
            SeekFrom::End(offset) => self.bytes.len() as i128 + i128::from(offset),
            SeekFrom::Current(offset) => self.pos as i128 + i128::from(offset),
        };
        if target < 0 {
            return Err(SinkError);
        }
        self.pos = usize::try_from(target).map_err(|_| SinkError)?;
        Ok(self.pos as u64)
    }
}

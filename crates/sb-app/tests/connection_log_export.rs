//! BE-51 — the connection-log export use case (DEV-10, RC-09, A-BLE-6):
//! the newest finalised ride that carries a connection log, the suggested file
//! name `YYYY-MM-DD_HHMM_connection-log.<json|txt>` built in the core, the
//! no-ride preview and the finalisation gate an explicit export takes.

use sb_app::{
    AppError, ConnectionLogExportFormat, ConnectionLogPreview, StoredConnectionLog,
    connection_log_preview, connection_log_suggested_file_name, newest_logged_ride,
    no_connection_log_preview, read_connection_log_for_export,
};
use sb_domain::{
    CalendarDate, ConnectionLogEntry, ControlMode, DeviceId, DeviceState, EndedBy, ExportStamp,
    InterventionKind, Millis, RideHeader, RideId, RideIntervention, StartModeSource, Watt,
};
use sb_ports::RideLogPort;
use sb_testkit::InMemoryLog;

const START_MS: u64 = 1_797_444_000_000;
const HOUR_MS: u64 = 3_600_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

/// 2026-12-16 18:00 local — the golden's date-and-time prefix.
fn stamp() -> ExportStamp {
    ExportStamp::new(CalendarDate::new(2026, 12, 16).unwrap(), 18, 0).unwrap()
}

fn header(ride: &RideId, started_at_epoch_ms: u64) -> RideHeader {
    RideHeader::at_start(
        ride.clone(),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
}

fn device_entry(at_ms: i64, to: DeviceState) -> ConnectionLogEntry {
    ConnectionLogEntry::device(
        Millis::from_millis(at_ms),
        DeviceId::new("kickr"),
        DeviceState::Idle,
        to,
    )
}

fn end_and_finalise(log: &mut InMemoryLog, ride: &RideId, at_ms: i64) {
    log.append_intervention(
        ride,
        &RideIntervention::new(
            Millis::from_millis(at_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(ride).unwrap();
}

/// A finalised ride with the given connection-log rows.
fn seed_logged(log: &mut InMemoryLog, id: &str, started_at_epoch_ms: u64) -> RideId {
    let ride = RideId::new(id).unwrap();
    log.open_ride(&header(&ride, started_at_epoch_ms)).unwrap();
    log.append_connection_entry(&ride, &device_entry(0, DeviceState::Ready))
        .unwrap();
    log.append_connection_entry(&ride, &device_entry(1_000, DeviceState::Lost))
        .unwrap();
    end_and_finalise(log, &ride, 2_000);
    ride
}

/// A finalised ride whose connection log is empty (a ride recorded with no
/// device at all).
fn seed_silent(log: &mut InMemoryLog, id: &str, started_at_epoch_ms: u64) -> RideId {
    let ride = RideId::new(id).unwrap();
    log.open_ride(&header(&ride, started_at_epoch_ms)).unwrap();
    end_and_finalise(log, &ride, 1_000);
    ride
}

#[test]
fn the_format_words_and_the_suggested_name_extensions_are_the_rc09_ones() {
    assert_eq!(
        ConnectionLogExportFormat::parse("json"),
        Some(ConnectionLogExportFormat::Json)
    );
    assert_eq!(
        ConnectionLogExportFormat::parse("text"),
        Some(ConnectionLogExportFormat::Text)
    );
    assert_eq!(ConnectionLogExportFormat::parse("csv"), None);
    assert_eq!(ConnectionLogExportFormat::Json.word(), "json");
    assert_eq!(ConnectionLogExportFormat::Json.extension(), "json");
    assert_eq!(ConnectionLogExportFormat::Text.word(), "text");
    assert_eq!(
        ConnectionLogExportFormat::Text.extension(),
        "txt",
        "the text export's extension is txt, not the wire word"
    );
    assert_eq!(
        connection_log_suggested_file_name(ConnectionLogExportFormat::Json, stamp()),
        "2026-12-16_1800_connection-log.json"
    );
    assert_eq!(
        connection_log_suggested_file_name(ConnectionLogExportFormat::Text, stamp()),
        "2026-12-16_1800_connection-log.txt"
    );
}

#[test]
fn no_finalised_ride_with_a_log_answers_the_no_ride_preview() {
    let log = InMemoryLog::default();
    assert_eq!(
        newest_logged_ride(&log, &log).unwrap(),
        None,
        "an empty store carries no logged ride"
    );
    let none = no_connection_log_preview(ConnectionLogExportFormat::Json);
    assert_eq!(
        none,
        ConnectionLogPreview {
            format: ConnectionLogExportFormat::Json,
            ride_id: None,
            entry_count: 0,
            suggested_file_name: None,
        }
    );
    let text = no_connection_log_preview(ConnectionLogExportFormat::Text);
    assert_eq!(text.format, ConnectionLogExportFormat::Text);
    assert_eq!(text.ride_id, None);
    assert_eq!(text.entry_count, 0);
    assert_eq!(text.suggested_file_name, None);
}

#[test]
fn the_newest_finalised_ride_with_a_log_wins_and_a_logless_ride_is_skipped() {
    let mut log = InMemoryLog::default();
    let older = seed_logged(&mut log, "ride-older", START_MS);
    // A newer finalised ride that carries no connection log does not hide the
    // older logged ride.
    let _silent = seed_silent(&mut log, "ride-silent", START_MS + HOUR_MS);
    let found = newest_logged_ride(&log, &log)
        .unwrap()
        .expect("the older logged ride is offered");
    assert_eq!(found.ride, older);
    assert_eq!(found.started_at_epoch_ms, START_MS);
    assert_eq!(found.entries.len(), 2);
    assert_eq!(found.entries[0], device_entry(0, DeviceState::Ready));
    assert_eq!(found.entries[1], device_entry(1_000, DeviceState::Lost));

    // A newer finalised ride with a log takes over.
    let newer = seed_logged(&mut log, "ride-newer", START_MS + 2 * HOUR_MS);
    let found = newest_logged_ride(&log, &log)
        .unwrap()
        .expect("the newest logged ride is offered");
    assert_eq!(found.ride, newer);
    assert_eq!(found.started_at_epoch_ms, START_MS + 2 * HOUR_MS);
    assert_eq!(found.entries.len(), 2);

    // An unfinished ride with a log is not finalised and is never offered.
    let unfinished = RideId::new("ride-unfinished").unwrap();
    log.open_ride(&header(&unfinished, START_MS + 3 * HOUR_MS))
        .unwrap();
    log.append_connection_entry(&unfinished, &device_entry(0, DeviceState::Ready))
        .unwrap();
    let found = newest_logged_ride(&log, &log).unwrap().unwrap();
    assert_eq!(found.ride, newer, "an unfinished ride is not listed");
}

#[test]
fn the_preview_carries_the_ride_the_entry_count_and_the_core_built_name() {
    let stored = StoredConnectionLog {
        ride: RideId::new("ride-1792596000000").unwrap(),
        started_at_epoch_ms: START_MS,
        entries: vec![
            device_entry(0, DeviceState::Ready),
            device_entry(1_000, DeviceState::Lost),
        ],
    };
    let preview = connection_log_preview(&stored, ConnectionLogExportFormat::Json, stamp());
    assert_eq!(preview.format, ConnectionLogExportFormat::Json);
    assert_eq!(preview.ride_id.as_deref(), Some("ride-1792596000000"));
    assert_eq!(preview.entry_count, 2);
    assert_eq!(
        preview.suggested_file_name.as_deref(),
        Some("2026-12-16_1800_connection-log.json")
    );
    let text = connection_log_preview(&stored, ConnectionLogExportFormat::Text, stamp());
    assert_eq!(text.format, ConnectionLogExportFormat::Text);
    assert_eq!(
        text.suggested_file_name.as_deref(),
        Some("2026-12-16_1800_connection-log.txt"),
        "the suggested name is format-specific"
    );
}

#[test]
fn the_export_gate_accepts_only_a_finalised_ride_and_refuses_the_rest() {
    let mut log = InMemoryLog::default();
    let ride = seed_logged(&mut log, "ride-finalised", START_MS);
    let stored = read_connection_log_for_export(&log, ride.as_str()).unwrap();
    assert_eq!(stored.ride, ride);
    assert_eq!(stored.started_at_epoch_ms, START_MS);
    assert_eq!(stored.entries.len(), 2);

    let unknown = read_connection_log_for_export(&log, "ride-missing").unwrap_err();
    assert!(matches!(unknown, AppError::RideNotFound(_)));
    assert!(!unknown.is_retryable());

    let empty = read_connection_log_for_export(&log, "").unwrap_err();
    assert!(!empty.is_retryable(), "an empty ride id is never retryable");

    let unfinished = RideId::new("ride-unfinished").unwrap();
    log.open_ride(&header(&unfinished, START_MS + HOUR_MS))
        .unwrap();
    log.append_connection_entry(&unfinished, &device_entry(0, DeviceState::Ready))
        .unwrap();
    let refused = read_connection_log_for_export(&log, unfinished.as_str()).unwrap_err();
    assert!(
        matches!(refused, AppError::RideNotFound(_)),
        "an unfinished ride is refused with the same not-found gate"
    );
    assert!(!refused.is_retryable());

    // The gate reads: the stored record is unchanged by the read.
    let record = log.read_record(&ride).unwrap().unwrap();
    assert_eq!(record.connection_log.len(), 2);
    assert_eq!(log.read_record(&ride).unwrap().unwrap(), record);
}

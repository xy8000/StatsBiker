//! BE-20 — DEV-10: both connection-log exports come from the same in-memory
//! log, every logged event appears once in each, and the set-parity test
//! proves no entry exists in one export only.

use std::collections::BTreeSet;

use sb_adapter_export::connection_log::{
    ConnectionLogFormat, export_connection_log, parse_text, to_json, to_text,
};
use sb_domain::{
    AttemptOutcome, ConnectionLogEntry, ConnectionLogEvent, DeviceId, DeviceState, Fault,
    FaultClass, FaultEvent, Millis, NoticeAcknowledgedBy, NoticeLogEntry, NoticeLogEvent,
    ReconnectAttempt, ReconnectOutcome, RideId, SetpointAttempt, Watt,
};

fn ride() -> RideId {
    RideId::new("ride-1").unwrap()
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn sample_entries() -> Vec<ConnectionLogEntry> {
    let device = DeviceId::new("kickr");
    vec![
        ConnectionLogEntry::device(
            Millis::from_millis(250),
            device.clone(),
            DeviceState::Idle,
            DeviceState::Connecting,
        ),
        ConnectionLogEntry::device(
            Millis::from_millis(400),
            device.clone(),
            DeviceState::Connecting,
            DeviceState::Ready,
        ),
        ConnectionLogEntry::from_setpoint_attempt(&SetpointAttempt {
            at: Millis::from_millis(1_000),
            target: watts(200),
            write: 1,
            outcome: AttemptOutcome::Acknowledged,
        }),
        ConnectionLogEntry::from_setpoint_attempt(&SetpointAttempt {
            at: Millis::from_millis(1_500),
            target: watts(200),
            write: 2,
            outcome: AttemptOutcome::Refused {
                code: Some(4),
                permanent: true,
            },
        }),
        ConnectionLogEntry::from_fault_event(&FaultEvent::Detected {
            at: Millis::from_millis(2_000),
            fault: Fault::WriteTimeout,
            class: FaultClass::Transient,
            target: watts(200),
            measured_w: None,
        }),
        ConnectionLogEntry::from_notice_log_entry(&NoticeLogEntry {
            at: Millis::from_millis(3_000),
            notice_id: "erg-write_timeout-1".to_owned(),
            event: NoticeLogEvent::AnnouncementCleared,
        }),
        ConnectionLogEntry::from_notice_log_entry(&NoticeLogEntry {
            at: Millis::from_millis(5_000),
            notice_id: "erg-write_timeout-1".to_owned(),
            event: NoticeLogEvent::Acknowledged {
                by: NoticeAcknowledgedBy::Athlete,
            },
        }),
        ConnectionLogEntry::from_fault_event(&FaultEvent::Resolved {
            at: Millis::from_millis(8_000),
            fault: Fault::WriteTimeout,
            by: sb_domain::ResolutionBy::Retry,
        }),
        ConnectionLogEntry::from_reconnect_attempt(&ReconnectAttempt {
            device,
            attempt: 1,
            at: Millis::from_millis(9_000),
            delay_ms: 1_000,
            outcome: ReconnectOutcome::Connected,
            control_reacquired: true,
            target_reapplied: Some(watts(200)),
        }),
    ]
}

type Signature = (i64, &'static str, BTreeSet<(String, String)>);

/// A canonical value-level signature of one entry: time, kind and the sorted
/// field pairs. Both exports and the in-memory entries compare through this,
/// independent of line order or JSON key order.
fn signature(entry: &ConnectionLogEntry) -> Signature {
    (
        entry.at.as_millis(),
        entry.kind(),
        entry
            .fields()
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn signatures(entries: &[ConnectionLogEntry]) -> BTreeSet<Signature> {
    entries.iter().map(signature).collect()
}

/// DEV-10: every logged event appears once in both exports, both recover the
/// exact same entry list in the same order, and a set-parity test proves no
/// entry exists in one export only.
#[test]
fn every_logged_event_appears_once_in_both_exports_with_set_parity() {
    let entries = sample_entries();
    let text = export_connection_log(&ride(), &entries, ConnectionLogFormat::Text);
    let json = export_connection_log(&ride(), &entries, ConnectionLogFormat::Json);

    // The text export parses back to the same entries in order.
    let parsed_text = parse_text(&text).expect("the text export parses");
    assert_eq!(parsed_text.ride.as_deref(), Some("ride-1"));
    assert_eq!(
        parsed_text.entries, entries,
        "text carries every entry once"
    );
    assert_eq!(parsed_text.entries.len(), entries.len());

    // The JSON export is valid JSON with the same entries in order.
    let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
    assert_eq!(value["version"], 1);
    assert_eq!(value["ride"], "ride-1");
    let json_entries = value["entries"].as_array().expect("an entries array");
    assert_eq!(
        json_entries.len(),
        entries.len(),
        "JSON carries every entry once"
    );
    for (json_entry, original) in json_entries.iter().zip(entries.iter()) {
        assert_eq!(json_entry["atMs"].as_i64(), Some(original.at.as_millis()));
        assert_eq!(json_entry["kind"].as_str(), Some(original.kind()));
        let fields = json_entry["fields"].as_object().expect("a fields object");
        let fields: BTreeSet<(String, String)> = fields
            .iter()
            .map(|(key, value)| {
                (
                    key.clone(),
                    value.as_str().expect("string value").to_owned(),
                )
            })
            .collect();
        assert_eq!(
            fields,
            signature(original).2,
            "the JSON object carries the same fields as the text line"
        );
    }
    // Set parity: the set of entries in the text export equals the set of
    // entries in the JSON export, and both equal the in-memory log.
    let text_set = signatures(&parsed_text.entries);
    assert_eq!(text_set, signatures(&entries));
    assert_eq!(
        text_set.len(),
        entries.len(),
        "no duplicate or missing text entry"
    );
    let json_set: BTreeSet<_> = json_entries
        .iter()
        .map(|entry| {
            (
                entry["atMs"].as_i64().unwrap(),
                entry["kind"].as_str().unwrap(),
                entry["fields"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(text_set, json_set, "no entry exists in one export only");
    assert_eq!(
        text_set.symmetric_difference(&json_set).count(),
        0,
        "set parity is exact"
    );

    // Every entry's canonical line appears exactly once in the text export.
    for entry in &entries {
        let needle = entry.to_line();
        assert_eq!(
            text.lines().filter(|line| *line == needle).count(),
            1,
            "entry {needle:?} appears exactly once"
        );
    }
}

/// DEV-10: characters that would break JSON or the tab-separated line format
/// are escaped in both exports and come back verbatim from the text parser
/// and the JSON value.
#[test]
fn separators_in_values_round_trip_in_both_exports() {
    let notice_id = "weird \"id\" \\ line\nbreak\tend".to_owned();
    let entries = vec![ConnectionLogEntry::new(
        Millis::from_millis(7_000),
        ConnectionLogEvent::Notice {
            notice_id: notice_id.clone(),
            event: NoticeLogEvent::Raised,
        },
    )];
    let text = to_text(&ride(), &entries);
    assert_eq!(
        text.lines().count(),
        3,
        "the escaped newline never splits an entry across two lines"
    );
    let parsed = parse_text(&text).expect("escaped text parses");
    assert_eq!(parsed.entries, entries);

    let json = to_json(&ride(), &entries);
    let value: serde_json::Value = serde_json::from_str(&json).expect("escaped JSON is valid");
    assert_eq!(
        value["entries"][0]["fields"]["notice"].as_str(),
        Some(notice_id.as_str())
    );
    assert_eq!(
        value["entries"][0]["fields"]["event"].as_str(),
        Some("raised")
    );
}

//! Connection-log exports (DEV-10, BE-20): the same in-memory log rendered as
//! JSON and as plain text readable without tooling.
//!
//! Both exports read the one `ConnectionLogEntry` list and the entry's own
//! [`ConnectionLogEntry::fields`] list: the JSON object of an entry and its
//! plain-text line carry the same `(key, value)` pairs in the same order, so
//! neither export can omit an entry (or a field) the other contains.
//!
//! # Plain-text format
//!
//! ```text
//! # statsbiker connection log v1
//! # ride <ride_id>
//! <at_ms>\t<kind>\t<field>=<value>[\t<field>=<value>]...
//! ```
//!
//! Lines starting with `#` are comments. The entry line is the canonical
//! format documented in `sb_domain::connection_log`: ride-relative `at_ms`,
//! one of the kinds `device`, `setpoint`, `fault`, `notice`, `reconnect`, and
//! tab-separated `key=value` fields in their fixed order. A backslash, tab,
//! newline or carriage return inside a value is escaped (`\\`, `\t`, `\n`,
//! `\r`); spaces stay verbatim. [`parse_text`] reads the export back.
//!
//! # JSON format
//!
//! ```json
//! {"version":1,"ride":"<ride_id>","entries":[
//!   {"atMs":1000,"kind":"setpoint","fields":{"target_w":"200","write":"1","outcome":"acknowledged"}}
//! ]}
//! ```
//!
//! Field values are strings (the canonical words and numbers of the entry);
//! the parser is the same canonical value set as the text export.

use sb_domain::{CONNECTION_LOG_FORMAT_VERSION, ConnectionLogEntry, RideId};

/// The two connection-log exports of DEV-10.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionLogFormat {
    Json,
    Text,
}

impl ConnectionLogFormat {
    /// Parse the format word a caller passes (`json` or `text`).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "json" => Some(ConnectionLogFormat::Json),
            "text" => Some(ConnectionLogFormat::Text),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            ConnectionLogFormat::Json => "json",
            ConnectionLogFormat::Text => "text",
        }
    }
}

/// Render the connection log of `ride` in `format` from the one entry list.
pub fn export_connection_log(
    ride: &RideId,
    entries: &[ConnectionLogEntry],
    format: ConnectionLogFormat,
) -> String {
    match format {
        ConnectionLogFormat::Json => to_json(ride, entries),
        ConnectionLogFormat::Text => to_text(ride, entries),
    }
}

/// The plain-text export: comment header, then one canonical line per entry in
/// log order.
pub fn to_text(ride: &RideId, entries: &[ConnectionLogEntry]) -> String {
    let mut out = format!(
        "# statsbiker connection log v{}\n# ride {}\n",
        CONNECTION_LOG_FORMAT_VERSION,
        ride.as_str()
    );
    for entry in entries {
        out.push_str(&entry.to_line());
        out.push('\n');
    }
    out
}

/// The JSON export: one object per entry in log order, each carrying the same
/// `atMs`, `kind` and `fields` map as the text line.
pub fn to_json(ride: &RideId, entries: &[ConnectionLogEntry]) -> String {
    let mut out = format!(
        "{{\"version\":{},\"ride\":{},\"entries\":[",
        CONNECTION_LOG_FORMAT_VERSION,
        json_string(ride.as_str())
    );
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"atMs\":");
        out.push_str(&entry.at.as_millis().to_string());
        out.push_str(",\"kind\":");
        out.push_str(&json_string(entry.kind()));
        out.push_str(",\"fields\":{");
        for (field_index, (key, value)) in entry.fields().iter().enumerate() {
            if field_index > 0 {
                out.push(',');
            }
            out.push_str(&json_string(key));
            out.push(':');
            out.push_str(&json_string(value));
        }
        out.push_str("}}");
    }
    out.push_str("]}\n");
    out
}

/// One parsed plain-text export: the ride id of the header, when present, and
/// the entries in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedConnectionLog {
    pub ride: Option<String>,
    pub entries: Vec<ConnectionLogEntry>,
}

/// Parse a plain-text export back into its entries. Comment and blank lines
/// are skipped; every other line must be a well-formed canonical entry line.
pub fn parse_text(text: &str) -> Option<ParsedConnectionLog> {
    let mut ride = None;
    let mut entries = Vec::new();
    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            if let Some(rest) = comment.trim().strip_prefix("ride ") {
                ride = Some(rest.trim().to_owned());
            }
            continue;
        }
        entries.push(ConnectionLogEntry::parse_line(line)?);
    }
    Some(ParsedConnectionLog { ride, entries })
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if (control as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", control as u32));
            }
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::{
        AttemptOutcome, DeviceId, DeviceState, Fault, FaultClass, FaultEvent, Millis,
        NoticeAcknowledgedBy, NoticeLogEntry, NoticeLogEvent, ReconnectAttempt, ReconnectOutcome,
        SetpointAttempt, Watt,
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
                Millis::from_millis(0),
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
            ConnectionLogEntry::from_reconnect_attempt(&ReconnectAttempt {
                device,
                attempt: 1,
                at: Millis::from_millis(4_000),
                delay_ms: 1_000,
                outcome: ReconnectOutcome::Failed { permanent: false },
                control_reacquired: false,
                target_reapplied: None,
            }),
            ConnectionLogEntry::from_notice_log_entry(&NoticeLogEntry {
                at: Millis::from_millis(5_000),
                notice_id: "erg-write_timeout-1".to_owned(),
                event: NoticeLogEvent::Acknowledged {
                    by: NoticeAcknowledgedBy::Athlete,
                },
            }),
        ]
    }

    #[test]
    fn the_text_export_is_a_documented_human_line_format() {
        let text = to_text(&ride(), &sample_entries());
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "# statsbiker connection log v1");
        assert_eq!(lines[1], "# ride ride-1");
        assert_eq!(
            lines[2],
            "0\tdevice\tdevice=kickr\tfrom=connecting\tto=ready"
        );
        assert_eq!(
            lines[3],
            "1000\tsetpoint\ttarget_w=200\twrite=1\toutcome=acknowledged"
        );
        assert_eq!(
            lines[4],
            "1500\tsetpoint\ttarget_w=200\twrite=2\toutcome=refused\tcode=4\tpermanent=true"
        );
        assert_eq!(
            lines[5],
            "2000\tfault\tevent=detected\tfault=write_timeout\tclass=transient\ttarget_w=200\tmeasured_w=none"
        );
        assert_eq!(
            lines[6],
            "3000\tnotice\tnotice=erg-write_timeout-1\tevent=cleared automatically"
        );
        assert_eq!(
            lines[7],
            "4000\treconnect\tdevice=kickr\tattempt=1\tdelay_ms=1000\toutcome=failed\tpermanent=false\tcontrol_reacquired=false\ttarget_reapplied_w=none"
        );
        assert_eq!(
            lines[8],
            "5000\tnotice\tnotice=erg-write_timeout-1\tevent=acknowledged athlete"
        );
    }

    #[test]
    fn the_entries_are_recovered_from_the_text_export_with_the_same_timestamps() {
        let parsed = parse_text(&to_text(&ride(), &sample_entries())).unwrap();
        assert_eq!(parsed.ride.as_deref(), Some("ride-1"));
        assert_eq!(
            parsed.entries.len(),
            sample_entries().len(),
            "every event is present once"
        );
        for (parsed, original) in parsed.entries.iter().zip(sample_entries().iter()) {
            assert_eq!(parsed, original, "the entry round-trips");
        }
        // The filter-event `at` is restored from the line, not left at zero.
        match &parsed.entries[3].event {
            sb_domain::ConnectionLogEvent::Fault(FaultEvent::Detected { at, .. }) => {
                assert_eq!(*at, Millis::from_millis(2_000))
            }
            other => panic!("expected the fault detection, got {other:?}"),
        }
    }

    #[test]
    fn an_empty_log_has_both_exports_with_zero_entries() {
        let text = to_text(&ride(), &[]);
        assert_eq!(text, "# statsbiker connection log v1\n# ride ride-1\n");
        assert!(parse_text(&text).unwrap().entries.is_empty());
        let json = to_json(&ride(), &[]);
        assert_eq!(json, "{\"version\":1,\"ride\":\"ride-1\",\"entries\":[]}\n");
    }

    #[test]
    fn the_format_word_parses_both_known_exports_and_refuses_others() {
        assert_eq!(
            ConnectionLogFormat::parse("json"),
            Some(ConnectionLogFormat::Json)
        );
        assert_eq!(
            ConnectionLogFormat::parse("text"),
            Some(ConnectionLogFormat::Text)
        );
        assert_eq!(ConnectionLogFormat::parse("csv"), None);
        assert_eq!(ConnectionLogFormat::Text.word(), "text");
    }
}

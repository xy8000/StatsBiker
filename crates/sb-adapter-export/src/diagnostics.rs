//! The diagnostics report exports (BE-78, PLT-10, DEV-10): the one fact list
//! of a diagnostics read rendered as JSON and as plain text readable without
//! tooling, in the connection-log writer's shape (`connection_log::to_json` /
//! `to_text`).
//!
//! Both exports read the one `DiagnosticsReportEntry` list and each entry's
//! own ordered `(key, value)` fields: the JSON object of an entry and its
//! plain-text line carry the same `(key, value)` pairs in the same order, so
//! neither export can omit an entry (or a field) the other contains — DEV-10's
//! parity rule holds by construction. The list is built by the core
//! (`sb_app::diagnostics::report_entries`).
//!
//! # Plain-text format
//!
//! ```text
//! # statsbiker diagnostics report v1
//! # entries 2
//! build<TAB>version=0.1.17
//! capability<TAB>row=ble<TAB>state=available
//! ```
//!
//! Lines starting with `#` are comments; `<TAB>` marks one tab character.
//! Each entry is one tab-separated line: the entry word, then `key=value`
//! fields in their fixed order. A backslash, tab, newline or carriage return
//! inside a value is escaped with a backslash (backslash, tab, newline and
//! carriage return); spaces stay verbatim. [`parse_text`] reads the export
//! back.
//!
//! # JSON format
//!
//! ```json
//! {"version":1,"entries":[
//!   {"entry":"build","fields":{"version":"0.1.17"}},
//!   {"entry":"capability","fields":{"row":"ble","state":"available"}}
//! ]}
//! ```
//!
//! Field values are strings (the canonical words and numbers of the entry),
//! as in the connection-log JSON export. Nothing in either format is uploaded:
//! the report is written where the operator chooses (DSN-09 decision 8).

use sb_ports::DiagnosticsReportEntry;

/// The version line of the plain-text diagnostics report and the `version`
/// field of the JSON one.
pub const DIAGNOSTICS_REPORT_VERSION: u32 = 1;

/// The two diagnostics report exports of BE-78.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticsExportFormat {
    Json,
    Text,
}

impl DiagnosticsExportFormat {
    /// Parse the format word a caller passes (`json` or `text`); any other
    /// value is `None` (outside the contract).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "json" => Some(DiagnosticsExportFormat::Json),
            "text" => Some(DiagnosticsExportFormat::Text),
            _ => None,
        }
    }

    /// The wire word: `json` or `text` (RC-12's `format` field).
    pub fn word(self) -> &'static str {
        match self {
            DiagnosticsExportFormat::Json => "json",
            DiagnosticsExportFormat::Text => "text",
        }
    }

    /// The suggested file name's extension: `json` or `txt` (the text
    /// export's extension is `txt`, not the wire word `text`, as for the
    /// connection log).
    pub fn extension(self) -> &'static str {
        match self {
            DiagnosticsExportFormat::Json => "json",
            DiagnosticsExportFormat::Text => "txt",
        }
    }
}

/// Render the diagnostics report `entries` in `format`.
pub fn export_diagnostics_report(
    entries: &[DiagnosticsReportEntry],
    format: DiagnosticsExportFormat,
) -> String {
    match format {
        DiagnosticsExportFormat::Json => to_json(entries),
        DiagnosticsExportFormat::Text => to_text(entries),
    }
}

/// The plain-text report: comment header (version, entry count), then one
/// canonical line per entry in list order.
pub fn to_text(entries: &[DiagnosticsReportEntry]) -> String {
    let mut out = format!(
        "# statsbiker diagnostics report v{DIAGNOSTICS_REPORT_VERSION}\n# entries {}\n",
        entries.len()
    );
    for entry in entries {
        out.push_str(entry.entry);
        for (key, value) in &entry.fields {
            out.push('\t');
            out.push_str(key);
            out.push('=');
            out.push_str(&escape(value));
        }
        out.push('\n');
    }
    out
}

/// The JSON report: one object per entry in list order, each carrying the
/// same `entry` word and `fields` map as the plain-text line.
pub fn to_json(entries: &[DiagnosticsReportEntry]) -> String {
    let mut out = format!("{{\"version\":{DIAGNOSTICS_REPORT_VERSION},\"entries\":[");
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"entry\":");
        out.push_str(&json_string(entry.entry));
        out.push_str(",\"fields\":{");
        for (field_index, (key, value)) in entry.fields.iter().enumerate() {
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

/// One parsed entry of a plain-text diagnostics report: the entry word and
/// its ordered `(key, value)` fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedReportEntry {
    pub entry: String,
    pub fields: Vec<(String, String)>,
}

/// Parse a plain-text diagnostics report back into its entries. Comment and
/// blank lines are skipped; every other line must be a well-formed entry line.
pub fn parse_text(text: &str) -> Option<Vec<ParsedReportEntry>> {
    let mut entries = Vec::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let entry = parts.next()?;
        let mut fields = Vec::new();
        for part in parts {
            let (key, value) = part.split_once('=')?;
            if key.is_empty() {
                return None;
            }
            fields.push((key.to_owned(), unescape(value)?));
        }
        entries.push(ParsedReportEntry {
            entry: entry.to_owned(),
            fields,
        });
    }
    Some(entries)
}

/// Escape a value so one entry stays one line: backslash, tab, newline and
/// carriage return (spaces stay verbatim, as in the connection-log export).
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

/// Reverse [`escape`]; any other backslash escape is malformed.
fn unescape(value: &str) -> Option<String> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            '\\' => out.push('\\'),
            't' => out.push('\t'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            _ => return None,
        }
    }
    Some(out)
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
    use sb_ports::diagnostics_report_entry;

    fn sample() -> Vec<DiagnosticsReportEntry> {
        vec![
            diagnostics_report_entry("build", vec![("version", "0.1.17".to_owned())]),
            diagnostics_report_entry("schema", vec![("version", "28".to_owned())]),
            diagnostics_report_entry(
                "storage",
                vec![
                    ("database_bytes", "432128000".to_owned()),
                    ("free_bytes", "1600000000".to_owned()),
                    ("ride_count", "47".to_owned()),
                    ("template_count", "5".to_owned()),
                ],
            ),
            diagnostics_report_entry(
                "capability",
                vec![("row", "ble".to_owned()), ("state", "available".to_owned())],
            ),
            diagnostics_report_entry(
                "capability",
                vec![
                    ("row", "ant".to_owned()),
                    ("state", "notOnThisDevice".to_owned()),
                ],
            ),
            diagnostics_report_entry(
                "capability",
                vec![
                    ("row", "backgroundRecording".to_owned()),
                    ("state", "notOnThisDevice".to_owned()),
                ],
            ),
            diagnostics_report_entry(
                "capability",
                vec![
                    ("row", "notifications".to_owned()),
                    ("state", "allowed".to_owned()),
                ],
            ),
            diagnostics_report_entry(
                "connection_log",
                vec![
                    ("format", "json".to_owned()),
                    ("ride_id", "ride-1792596000000".to_owned()),
                    ("entry_count", "14".to_owned()),
                    (
                        "suggested_file_name",
                        "2026-12-16_1800_connection-log.json".to_owned(),
                    ),
                ],
            ),
        ]
    }

    #[test]
    fn the_text_report_is_the_connection_log_writer_shape() {
        let text = to_text(&sample());
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "# statsbiker diagnostics report v1");
        assert_eq!(lines[1], "# entries 8");
        assert_eq!(lines[2], "build\tversion=0.1.17");
        assert_eq!(lines[3], "schema\tversion=28");
        assert_eq!(
            lines[4],
            "storage\tdatabase_bytes=432128000\tfree_bytes=1600000000\tride_count=47\ttemplate_count=5"
        );
        assert_eq!(lines[5], "capability\trow=ble\tstate=available");
        assert_eq!(
            lines[7],
            "capability\trow=backgroundRecording\tstate=notOnThisDevice"
        );
        assert_eq!(lines[8], "capability\trow=notifications\tstate=allowed");
        assert_eq!(
            lines[9],
            "connection_log\tformat=json\tride_id=ride-1792596000000\tentry_count=14\tsuggested_file_name=2026-12-16_1800_connection-log.json"
        );
        assert_eq!(lines.len(), 10);
    }

    #[test]
    fn the_text_report_parses_back_to_the_entries_it_rendered() {
        let parsed = parse_text(&to_text(&sample())).expect("the text report parses");
        assert_eq!(parsed.len(), sample().len());
        for (parsed, original) in parsed.iter().zip(sample().iter()) {
            assert_eq!(parsed.entry, original.entry);
            let expected: Vec<(String, String)> = original
                .fields
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone()))
                .collect();
            assert_eq!(parsed.fields, expected, "the entry round-trips");
        }
    }

    /// Issue 764 Card 2: the exported JSON carries a blocked lane's failure
    /// cause in the `cluster_event` reason field verbatim.
    #[test]
    fn the_json_report_carries_a_blocked_sync_state_cause() {
        let entries = vec![diagnostics_report_entry(
            "cluster_event",
            vec![
                ("at_ms", "1500".to_owned()),
                ("kind", "syncState".to_owned()),
                ("device_name", "Phone".to_owned()),
                ("state", "error".to_owned()),
                (
                    "reason",
                    "blocked: seed: store, pending 38, never converged".to_owned(),
                ),
            ],
        )];
        let json = to_json(&entries);
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(value["entries"][0]["entry"], "cluster_event");
        assert_eq!(value["entries"][0]["fields"]["kind"], "syncState");
        assert_eq!(value["entries"][0]["fields"]["state"], "error");
        assert_eq!(
            value["entries"][0]["fields"]["reason"],
            "blocked: seed: store, pending 38, never converged"
        );
        let text = to_text(&entries);
        assert!(text.contains("reason=blocked: seed: store, pending 38, never converged"));
    }

    #[test]
    fn the_json_report_carries_the_same_entries_as_the_text_report() {
        let json = to_json(&sample());
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(value["version"], 1);
        let json_entries = value["entries"].as_array().expect("an entries array");
        assert_eq!(json_entries.len(), sample().len());
        let from_json: Vec<ParsedReportEntry> = json_entries
            .iter()
            .map(|entry| {
                let mut fields: Vec<(String, String)> = entry["fields"]
                    .as_object()
                    .expect("a fields object")
                    .iter()
                    .map(|(key, value)| {
                        (
                            key.clone(),
                            value.as_str().expect("a string value").to_owned(),
                        )
                    })
                    .collect();
                // A JSON object has no field order: compare the field set.
                fields.sort();
                ParsedReportEntry {
                    entry: entry["entry"].as_str().expect("an entry word").to_owned(),
                    fields,
                }
            })
            .collect();
        let mut from_text = parse_text(&to_text(&sample())).expect("the text report parses");
        for entry in &mut from_text {
            entry.fields.sort();
        }
        assert_eq!(
            from_json, from_text,
            "both formats carry the same entries — DEV-10 parity"
        );
    }

    /// Issue 698 (NFR-55 exception): one `cluster_link` entry with the
    /// measurement fields renders the same ordered fields in JSON and in plain
    /// text.
    #[test]
    fn a_cluster_link_entry_renders_the_same_fields_in_both_formats() {
        let fields = vec![
            ("peer_device_id", "dev-b".to_owned()),
            ("peer_name", "Phone".to_owned()),
            ("peer_transport", "wifi".to_owned()),
            ("link_class", "wireless".to_owned()),
            ("link_level", "2".to_owned()),
            ("probe_count", "40".to_owned()),
            ("answered_count", "38".to_owned()),
            ("lost_count", "2".to_owned()),
            ("loss_permille", "50".to_owned()),
            ("rtt_p50_ms", "22".to_owned()),
            ("rtt_p95_ms", "96".to_owned()),
            ("rtt_max_ms", "120".to_owned()),
            ("reconnects_5min", "0".to_owned()),
            ("window_ms", "10000".to_owned()),
            ("recompute_ms", "2000".to_owned()),
        ];
        let entries = vec![diagnostics_report_entry("cluster_link", fields.clone())];
        let parsed = parse_text(&to_text(&entries)).expect("the text report parses");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].entry, "cluster_link");
        let expected: Vec<(String, String)> = fields
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect();
        assert_eq!(
            parsed[0].fields, expected,
            "the text keeps the fixed field order"
        );
        let json: serde_json::Value = serde_json::from_str(&to_json(&entries)).expect("valid JSON");
        assert_eq!(json["entries"][0]["entry"], "cluster_link");
        let object = json["entries"][0]["fields"]
            .as_object()
            .expect("a fields object");
        assert_eq!(object.len(), fields.len());
        for (key, value) in &fields {
            assert_eq!(
                object.get(*key).and_then(|field| field.as_str()),
                Some(value.as_str()),
                "{key}"
            );
        }
    }

    /// Issue 756: the three new entry groups (platform, process, startup and
    /// one `startup_stage` per trail step) render the same ordered fields in
    /// both export formats (DEV-10 parity).
    #[test]
    fn the_platform_process_and_startup_entries_render_the_same_in_both_formats() {
        let entries = vec![
            diagnostics_report_entry(
                "platform",
                vec![
                    ("shell", "phone".to_owned()),
                    ("os", "android".to_owned()),
                    ("osRelease", "Android 15 (API 35)".to_owned()),
                    ("arch", "aarch64".to_owned()),
                    ("deviceModel", "Pixel 9".to_owned()),
                ],
            ),
            diagnostics_report_entry(
                "process",
                vec![
                    ("pid", "12345".to_owned()),
                    ("uptimeMs", "341000".to_owned()),
                ],
            ),
            diagnostics_report_entry(
                "startup",
                vec![
                    ("state", "opening".to_owned()),
                    ("stage", "store-lock-wait".to_owned()),
                    ("elapsedMs", "19820".to_owned()),
                ],
            ),
            diagnostics_report_entry(
                "startup_stage",
                vec![
                    ("name", "store-lock-wait".to_owned()),
                    ("atMs", "2".to_owned()),
                ],
            ),
        ];
        let from_text = parse_text(&to_text(&entries)).expect("the text report parses");
        let json: serde_json::Value = serde_json::from_str(&to_json(&entries)).expect("valid JSON");
        let json_entries = json["entries"].as_array().expect("an entries array");
        let mut from_json: Vec<ParsedReportEntry> = json_entries
            .iter()
            .map(|entry| {
                let mut fields: Vec<(String, String)> = entry["fields"]
                    .as_object()
                    .expect("a fields object")
                    .iter()
                    .map(|(key, value)| {
                        (
                            key.clone(),
                            value.as_str().expect("a string value").to_owned(),
                        )
                    })
                    .collect();
                fields.sort();
                ParsedReportEntry {
                    entry: entry["entry"].as_str().expect("an entry word").to_owned(),
                    fields,
                }
            })
            .collect();
        let mut sorted_text: Vec<ParsedReportEntry> = from_text
            .iter()
            .map(|entry| {
                let mut fields = entry.fields.clone();
                fields.sort();
                ParsedReportEntry {
                    entry: entry.entry.clone(),
                    fields,
                }
            })
            .collect();
        sorted_text.sort_by(|a, b| a.entry.cmp(&b.entry).then_with(|| a.fields.cmp(&b.fields)));
        from_json.sort_by(|a, b| a.entry.cmp(&b.entry).then_with(|| a.fields.cmp(&b.fields)));
        assert_eq!(
            from_json, sorted_text,
            "both formats carry the same entries — DEV-10 parity"
        );
    }

    #[test]
    fn an_empty_report_has_an_empty_header_in_both_formats() {
        assert_eq!(
            to_text(&[]),
            "# statsbiker diagnostics report v1\n# entries 0\n"
        );
        assert_eq!(to_json(&[]), "{\"version\":1,\"entries\":[]}\n");
        assert!(parse_text(&to_text(&[])).unwrap().is_empty());
    }

    #[test]
    fn special_characters_are_escaped_in_both_formats() {
        let entries = vec![diagnostics_report_entry(
            "sync_queue",
            vec![("error_text", "429\ttoo\nmany\\lines\r".to_owned())],
        )];
        let text = to_text(&entries);
        assert!(text.ends_with("error_text=429\\ttoo\\nmany\\\\lines\\r\n"));
        let parsed = parse_text(&text).unwrap();
        assert_eq!(
            parsed[0].fields,
            vec![(
                "error_text".to_owned(),
                "429\ttoo\nmany\\lines\r".to_owned()
            )]
        );
        let json = to_json(&entries);
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(
            value["entries"][0]["fields"]["error_text"],
            "429\ttoo\nmany\\lines\r"
        );
    }

    #[test]
    fn malformed_text_lines_are_refused() {
        assert!(parse_text("build\tno-equals\n").is_none());
        assert!(parse_text("build\t=value\n").is_none());
        assert!(parse_text("build\tversion=\\q\n").is_none());
        // A comment and a blank line are skipped; an entry word without
        // fields is a valid entry.
        let parsed = parse_text("# header\n\nbuild\n").expect("comments are skipped");
        assert_eq!(
            parsed,
            vec![ParsedReportEntry {
                entry: "build".to_owned(),
                fields: Vec::new(),
            }]
        );
    }

    #[test]
    fn a_control_character_is_escaped_in_the_json_report() {
        let entries = vec![diagnostics_report_entry(
            "sync_queue",
            vec![("error_text", "bell\u{1}text".to_owned())],
        )];
        let json = to_json(&entries);
        assert!(json.contains("bell\\u0001text"), "{json}");
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(value["entries"][0]["fields"]["error_text"], "bell\u{1}text");
    }

    #[test]
    fn the_format_word_parses_both_known_exports_and_refuses_others() {
        assert_eq!(
            DiagnosticsExportFormat::parse("json"),
            Some(DiagnosticsExportFormat::Json)
        );
        assert_eq!(
            DiagnosticsExportFormat::parse("text"),
            Some(DiagnosticsExportFormat::Text)
        );
        assert_eq!(DiagnosticsExportFormat::parse("csv"), None);
        assert_eq!(DiagnosticsExportFormat::Text.word(), "text");
        assert_eq!(DiagnosticsExportFormat::Text.extension(), "txt");
        assert_eq!(DiagnosticsExportFormat::Json.extension(), "json");
        assert_eq!(
            export_diagnostics_report(&sample(), DiagnosticsExportFormat::Json),
            to_json(&sample())
        );
    }

    #[test]
    fn issue781_a_failure_entry_renders_identically_in_both_formats_and_parses_back() {
        let entries = vec![diagnostics_report_entry(
            "failure",
            vec![
                ("at_ms", "1767293350123".to_owned()),
                ("last_at_ms", "1767293350440".to_owned()),
                ("repeats", "2".to_owned()),
                ("scope", "cluster".to_owned()),
                ("operation", "apply".to_owned()),
                ("error_class", "store".to_owned()),
                (
                    "detail",
                    "could not write: <path>: Permission denied\twith\ttabs = and back\\slash"
                        .to_owned(),
                ),
                ("entity_kind", "ride".to_owned()),
                ("entity_id", "ride-1".to_owned()),
                ("seq", "37".to_owned()),
                ("hlc", "1767293350123.0.laptop-1".to_owned()),
                ("command", "export_ride".to_owned()),
            ],
        )];
        let text = to_text(&entries);
        let parsed = parse_text(&text).expect("the text report parses");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].entry, "failure");
        let expected: Vec<(String, String)> = entries[0]
            .fields
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect();
        assert_eq!(parsed[0].fields, expected);
        let json = to_json(&entries);
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(value["entries"][0]["entry"], "failure");
        let fields = value["entries"][0]["fields"]
            .as_object()
            .expect("a fields object");
        for (key, field_value) in &entries[0].fields {
            assert_eq!(
                fields.get(*key).and_then(serde_json::Value::as_str),
                Some(field_value.as_str()),
                "field {key}"
            );
        }
    }
}

//! The per-ride connection log (DEV-10, ERG-04, BE-20).
//!
//! The log is a **projection** of the events the ride's state machines already
//! record — never a second source of truth:
//!
//! * a device state move from the DEV-05 registry (`device` rows: connect,
//!   disconnect, degraded, reconnecting, lost, closed);
//! * every setpoint write attempt from `SetpointMachine::attempts` (`setpoint`
//!   rows: target, write number 1..=6, acknowledged or refused with the
//!   device's error code and the ERG-01 classification);
//! * every fault decision from `FaultMonitor::events` (`fault` rows: detected
//!   with class/target/measured, cleared, resolved — control timeouts appear as
//!   `fault=write_timeout` with their timestamp);
//! * every notice transition from `NoticeBook::log` (`notice` rows, including
//!   the literal `cleared automatically` word of NTC-01);
//! * every automatic reconnect attempt from the DEV-07 ladder (`reconnect`
//!   rows: attempt number, backoff delay, outcome, whether control was
//!   re-acquired and the target re-applied).
//!
//! # Canonical text line format
//!
//! One entry is one line, fields separated by one tab:
//!
//! ```text
//! <at_ms>\t<kind>\t<field>=<value>[\t<field>=<value>]...
//! ```
//!
//! `at_ms` is ride-relative milliseconds, `kind` is one of `device`,
//! `setpoint`, `fault`, `notice` or `reconnect`, and the field order is fixed
//! per kind (see [`ConnectionLogEntry::fields`]). Inside a value a backslash is
//! escaped as `\\`, a tab as `\t`, a newline as `\n` and a carriage return as
//! `\r`; spaces are written verbatim (the notice word `cleared automatically`
//! keeps its space). Blank lines and lines starting with `#` are comments in
//! the plain-text export. [`ConnectionLogEntry::parse_line`] reads one line
//! back, so the stored row, the text export and the JSON export all speak the
//! same typed entries.

use crate::device::{DeviceId, DeviceState};
use crate::fault::{FaultEvent, ResolutionBy};
use crate::notice::{NoticeAcknowledgedBy, NoticeLogEntry, NoticeLogEvent};
use crate::reconnect::{ReconnectAttempt, ReconnectOutcome};
use crate::ride::Millis;
use crate::setpoint::{AttemptOutcome, Fault, FaultClass, SetpointAttempt};
use crate::workout::Watt;

/// The version of the connection-log line/JSON layout (PLT-09 forward rule).
pub const CONNECTION_LOG_FORMAT_VERSION: u16 = 1;

/// One row of the per-ride connection log: ride-relative time and the event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionLogEntry {
    /// Ride-relative timestamp of the event.
    pub at: Millis,
    pub event: ConnectionLogEvent,
}

/// What one connection-log row records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionLogEvent {
    /// A move of the DEV-05 device state machine (connect, disconnect, …).
    DeviceState {
        device: DeviceId,
        from: DeviceState,
        to: DeviceState,
    },
    /// One setpoint write attempt (initial write or retry, ERG-01, ERG-04).
    SetpointWrite {
        target: Watt,
        /// 1 for the initial write, 2..=6 for the retries of that target.
        write: u8,
        outcome: AttemptOutcome,
    },
    /// One ERG fault decision (BE-10: detected, cleared, resolved).
    Fault(FaultEvent),
    /// One notice transition (BE-11, NTC-01).
    Notice {
        notice_id: String,
        event: NoticeLogEvent,
    },
    /// One automatic reconnect attempt (DEV-07, BE-18).
    Reconnect(ReconnectAttempt),
    /// The proxy path of one peripheral (CLU-16): the stream of `device` is
    /// used through `via` (the owner that holds the radio link).
    Proxy {
        /// The peripheral whose stream is proxied.
        device: DeviceId,
        /// The owner device the stream is proxied through.
        via: DeviceId,
    },
}

impl ConnectionLogEntry {
    pub fn new(at: Millis, event: ConnectionLogEvent) -> Self {
        Self { at, event }
    }

    /// A device state move at `at` (DEV-05, DEV-10).
    pub fn device(at: Millis, device: DeviceId, from: DeviceState, to: DeviceState) -> Self {
        Self::new(at, ConnectionLogEvent::DeviceState { device, from, to })
    }

    /// Project one recorded setpoint attempt — the same row
    /// `SetpointMachine::attempts` holds (no second source of truth).
    pub fn from_setpoint_attempt(attempt: &SetpointAttempt) -> Self {
        Self::new(
            attempt.at,
            ConnectionLogEvent::SetpointWrite {
                target: attempt.target,
                write: attempt.write,
                outcome: attempt.outcome,
            },
        )
    }

    /// Project one recorded fault decision — the same `FaultEvent` the fault
    /// monitor holds.
    pub fn from_fault_event(event: &FaultEvent) -> Self {
        Self::new(fault_event_at(event), ConnectionLogEvent::Fault(*event))
    }

    /// Project one recorded notice transition — the same `NoticeLogEntry`
    /// the notice book holds.
    pub fn from_notice_log_entry(entry: &NoticeLogEntry) -> Self {
        Self::new(
            entry.at,
            ConnectionLogEvent::Notice {
                notice_id: entry.notice_id.clone(),
                event: entry.event,
            },
        )
    }

    /// Project one recorded reconnect attempt — the same `ReconnectAttempt`
    /// the DEV-07 ladder records.
    pub fn from_reconnect_attempt(attempt: &ReconnectAttempt) -> Self {
        Self::new(attempt.at, ConnectionLogEvent::Reconnect(attempt.clone()))
    }

    /// A proxy-path row at `at` (CLU-16): the ride records which device each
    /// stream is proxied through — at attach and on every path change. The
    /// row has kind `device` with `event=proxy via=<device id>`.
    pub fn proxy(at: Millis, device: DeviceId, via: DeviceId) -> Self {
        Self::new(at, ConnectionLogEvent::Proxy { device, via })
    }

    /// The §7 point 8 shadow-log conflict record (CLU-10): one `notice` row
    /// with the notice id [`SHADOW_CONFLICT_NOTICE`]
    /// (`crate::cluster_session::SHADOW_CONFLICT_NOTICE`, `event=raised`) —
    /// the review surface of a shadow log that disagreed with the Main's log;
    /// the two logs are never merged.
    pub fn shadow_log_conflict(at: Millis) -> Self {
        Self::new(
            at,
            ConnectionLogEvent::Notice {
                notice_id: crate::cluster_session::SHADOW_CONFLICT_NOTICE.to_owned(),
                event: NoticeLogEvent::Raised,
            },
        )
    }

    /// The stable kind word of this row (`device`, `setpoint`, `fault`,
    /// `notice`, `reconnect`).
    pub fn kind(&self) -> &'static str {
        match self.event {
            ConnectionLogEvent::DeviceState { .. } | ConnectionLogEvent::Proxy { .. } => "device",
            ConnectionLogEvent::SetpointWrite { .. } => "setpoint",
            ConnectionLogEvent::Fault(_) => "fault",
            ConnectionLogEvent::Notice { .. } => "notice",
            ConnectionLogEvent::Reconnect(_) => "reconnect",
        }
    }

    /// The ordered `key=value` fields of this row, in the fixed documented
    /// order. Both exports and the stored row read this one list, so neither
    /// export can omit a field or an entry the other carries.
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        let mut fields: Vec<(&'static str, String)> = Vec::new();
        match &self.event {
            ConnectionLogEvent::DeviceState { device, from, to } => {
                fields.push(("device", device.as_str().to_owned()));
                fields.push(("from", from.word().to_owned()));
                fields.push(("to", to.word().to_owned()));
            }
            ConnectionLogEvent::Proxy { device, via } => {
                fields.push(("event", "proxy".to_owned()));
                fields.push(("device", device.as_str().to_owned()));
                fields.push(("via", via.as_str().to_owned()));
            }
            ConnectionLogEvent::SetpointWrite {
                target,
                write,
                outcome,
            } => {
                fields.push(("target_w", target.value().to_string()));
                fields.push(("write", write.to_string()));
                match outcome {
                    AttemptOutcome::Acknowledged => {
                        fields.push(("outcome", "acknowledged".to_owned()));
                    }
                    AttemptOutcome::Refused { code, permanent } => {
                        fields.push(("outcome", "refused".to_owned()));
                        fields.push((
                            "code",
                            code.map_or_else(|| "none".to_owned(), |c| c.to_string()),
                        ));
                        fields.push(("permanent", bool_word(*permanent).to_owned()));
                    }
                }
            }
            ConnectionLogEvent::Fault(event) => match event {
                FaultEvent::Detected {
                    fault,
                    class,
                    target,
                    measured_w,
                    ..
                } => {
                    fields.push(("event", "detected".to_owned()));
                    fields.push(("fault", fault.as_str().to_owned()));
                    fields.push(("class", fault_class_word(*class).to_owned()));
                    fields.push(("target_w", target.value().to_string()));
                    fields.push((
                        "measured_w",
                        measured_w.map_or_else(|| "none".to_owned(), |w| w.value().to_string()),
                    ));
                }
                FaultEvent::Cleared { fault, .. } => {
                    fields.push(("event", "cleared".to_owned()));
                    fields.push(("fault", fault.as_str().to_owned()));
                }
                FaultEvent::Resolved { fault, by, .. } => {
                    fields.push(("event", "resolved".to_owned()));
                    fields.push(("fault", fault.as_str().to_owned()));
                    fields.push(("by", resolution_by_word(*by).to_owned()));
                }
            },
            ConnectionLogEvent::Notice { notice_id, event } => {
                fields.push(("notice", notice_id.clone()));
                fields.push(("event", event.word().to_owned()));
            }
            ConnectionLogEvent::Reconnect(attempt) => {
                fields.push(("device", attempt.device.as_str().to_owned()));
                fields.push(("attempt", attempt.attempt.to_string()));
                fields.push(("delay_ms", attempt.delay_ms.to_string()));
                match attempt.outcome {
                    ReconnectOutcome::Connected => {
                        fields.push(("outcome", "connected".to_owned()));
                    }
                    ReconnectOutcome::Failed { permanent } => {
                        fields.push(("outcome", "failed".to_owned()));
                        fields.push(("permanent", bool_word(permanent).to_owned()));
                    }
                }
                fields.push((
                    "control_reacquired",
                    bool_word(attempt.control_reacquired).to_owned(),
                ));
                fields.push((
                    "target_reapplied_w",
                    attempt
                        .target_reapplied
                        .map_or_else(|| "none".to_owned(), |w| w.value().to_string()),
                ));
            }
        }
        fields
    }

    /// The canonical line of this row (see the module documentation):
    /// `<at_ms>\t<kind>\t<field>=<value>...`.
    pub fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{}",
            self.at.as_millis(),
            self.kind(),
            self.fields_line()
        )
    }

    /// The canonical tab-separated `<field>=<value>` payload of this row —
    /// what the store keeps in `ride_connection_log.fields` and what both
    /// exports emit per entry.
    pub fn fields_line(&self) -> String {
        let mut out = String::new();
        for (index, (key, value)) in self.fields().iter().enumerate() {
            if index > 0 {
                out.push('\t');
            }
            out.push_str(key);
            out.push('=');
            out.push_str(&escape_value(value));
        }
        out
    }

    /// Rebuild one entry from the stored columns (`at_ms`, `kind`, `fields`).
    /// Returns `None` when the row is not a well-formed entry.
    pub fn from_stored_parts(at_ms: i64, kind: &str, fields_line: &str) -> Option<Self> {
        if at_ms < 0 || fields_line.is_empty() {
            return None;
        }
        Self::parse_line(&format!("{at_ms}\t{kind}\t{fields_line}"))
    }

    /// Rebuild the whole stored connection log from its rows (`at_ms`, `kind`,
    /// `fields`): every well-formed row comes back in stored order and a row
    /// whose kind, event word or field word is unknown is **skipped** — the
    /// log stays readable, the load is not aborted and nothing is defaulted
    /// (operator 2026-12-27). [`ConnectionLogEntry::from_stored_parts`] judges
    /// one row on its own; this is the read of the whole log the store adapter
    /// uses.
    pub fn from_stored_rows<S: AsRef<str>>(rows: &[(i64, S, S)]) -> Vec<ConnectionLogEntry> {
        rows.iter()
            .filter_map(|(at_ms, kind, fields_line)| {
                Self::from_stored_parts(*at_ms, kind.as_ref(), fields_line.as_ref())
            })
            .collect()
    }

    /// Parse one canonical line back into a typed entry. `None` for anything
    /// that is not a complete, well-formed row — never a silent default. When a
    /// stored log is read, a row that answers `None` is skipped and the read
    /// continues (see [`ConnectionLogEntry::from_stored_rows`]).
    pub fn parse_line(line: &str) -> Option<Self> {
        let mut parts = line.split('\t');
        let at_ms: i64 = parts.next()?.parse().ok()?;
        if at_ms < 0 {
            return None;
        }
        let kind = parts.next()?;
        let mut fields: Vec<(String, String)> = Vec::new();
        for part in parts {
            let (key, value) = part.split_once('=')?;
            fields.push((key.to_owned(), unescape_value(value)?));
        }
        let mut event = parse_event(kind, &fields)?;
        let at = Millis::from_millis(at_ms);
        match &mut event {
            ConnectionLogEvent::Fault(FaultEvent::Detected { at: inner, .. })
            | ConnectionLogEvent::Fault(FaultEvent::Cleared { at: inner, .. })
            | ConnectionLogEvent::Fault(FaultEvent::Resolved { at: inner, .. }) => *inner = at,
            ConnectionLogEvent::Reconnect(attempt) => attempt.at = at,
            ConnectionLogEvent::DeviceState { .. }
            | ConnectionLogEvent::Proxy { .. }
            | ConnectionLogEvent::SetpointWrite { .. }
            | ConnectionLogEvent::Notice { .. } => {}
        }
        Some(Self::new(at, event))
    }
}

fn fault_event_at(event: &FaultEvent) -> Millis {
    match event {
        FaultEvent::Detected { at, .. }
        | FaultEvent::Cleared { at, .. }
        | FaultEvent::Resolved { at, .. } => *at,
    }
}

fn bool_word(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn fault_class_word(class: FaultClass) -> &'static str {
    match class {
        FaultClass::Transient => "transient",
        FaultClass::Permanent => "permanent",
    }
}

fn parse_fault_class(value: &str) -> Option<FaultClass> {
    match value {
        "transient" => Some(FaultClass::Transient),
        "permanent" => Some(FaultClass::Permanent),
        _ => None,
    }
}

fn resolution_by_word(by: ResolutionBy) -> &'static str {
    match by {
        ResolutionBy::Retry => "retry",
        ResolutionBy::System => "system",
    }
}

fn parse_resolution_by(value: &str) -> Option<ResolutionBy> {
    match value {
        "retry" => Some(ResolutionBy::Retry),
        "system" => Some(ResolutionBy::System),
        _ => None,
    }
}

fn parse_device_state(value: &str) -> Option<DeviceState> {
    match value {
        "idle" => Some(DeviceState::Idle),
        "scanning" => Some(DeviceState::Scanning),
        "connecting" => Some(DeviceState::Connecting),
        "ready" => Some(DeviceState::Ready),
        "degraded" => Some(DeviceState::Degraded),
        "reconnecting" => Some(DeviceState::Reconnecting),
        "lost" => Some(DeviceState::Lost),
        "closed" => Some(DeviceState::Closed),
        _ => None,
    }
}

fn parse_fault(value: &str) -> Option<Fault> {
    match value {
        "deviation" => Some(Fault::Deviation),
        "no_response" => Some(Fault::NoResponse),
        "write_timeout" => Some(Fault::WriteTimeout),
        "operation_failed" => Some(Fault::OperationFailed),
        "link_lost" => Some(Fault::LinkLost),
        "unsupported" => Some(Fault::Unsupported),
        "invalid_parameter" => Some(Fault::InvalidParameter),
        "not_permitted" => Some(Fault::NotPermitted),
        "device_fault" => Some(Fault::DeviceFault),
        _ => None,
    }
}

fn parse_notice_event(value: &str) -> Option<NoticeLogEvent> {
    match value {
        "raised" => Some(NoticeLogEvent::Raised),
        "reopened" => Some(NoticeLogEvent::Reopened),
        "escalated" => Some(NoticeLogEvent::Escalated),
        "acknowledged athlete" => Some(NoticeLogEvent::Acknowledged {
            by: NoticeAcknowledgedBy::Athlete,
        }),
        "acknowledged system" => Some(NoticeLogEvent::Acknowledged {
            by: NoticeAcknowledgedBy::System,
        }),
        "resolved" => Some(NoticeLogEvent::Resolved),
        "cleared automatically" => Some(NoticeLogEvent::AnnouncementCleared),
        _ => None,
    }
}

fn opt_watt(value: &str) -> Option<Option<Watt>> {
    if value == "none" {
        return Some(None);
    }
    let value: u16 = value.parse().ok()?;
    Some(Some(Watt::new(value).ok()?))
}

struct FieldReader<'a> {
    fields: &'a [(String, String)],
    index: usize,
}

impl<'a> FieldReader<'a> {
    fn new(fields: &'a [(String, String)]) -> Self {
        Self { fields, index: 0 }
    }

    fn take(&mut self, key: &str) -> Option<&'a str> {
        let (found, value) = self.fields.get(self.index)?;
        if found != key {
            return None;
        }
        self.index += 1;
        Some(value.as_str())
    }

    fn done(&self) -> bool {
        self.index == self.fields.len()
    }
}

fn parse_event(kind: &str, fields: &[(String, String)]) -> Option<ConnectionLogEvent> {
    let mut reader = FieldReader::new(fields);
    let event = match kind {
        "device" => {
            if fields
                .first()
                .is_some_and(|(key, value)| key == "event" && value == "proxy")
            {
                // CLU-16: the proxy path is a `device` row with `event=proxy`.
                let _ = reader.take("event")?;
                let device = DeviceId::new(reader.take("device")?);
                let via = DeviceId::new(reader.take("via")?);
                ConnectionLogEvent::Proxy { device, via }
            } else {
                let device = DeviceId::new(reader.take("device")?);
                let from = parse_device_state(reader.take("from")?)?;
                let to = parse_device_state(reader.take("to")?)?;
                ConnectionLogEvent::DeviceState { device, from, to }
            }
        }
        "setpoint" => {
            let target = Watt::new(reader.take("target_w")?.parse().ok()?).ok()?;
            let write: u8 = reader.take("write")?.parse().ok()?;
            let outcome = match reader.take("outcome")? {
                "acknowledged" => AttemptOutcome::Acknowledged,
                "refused" => {
                    let code = match reader.take("code")? {
                        "none" => None,
                        other => Some(other.parse().ok()?),
                    };
                    let permanent = parse_bool(reader.take("permanent")?)?;
                    AttemptOutcome::Refused { code, permanent }
                }
                _ => return None,
            };
            ConnectionLogEvent::SetpointWrite {
                target,
                write,
                outcome,
            }
        }
        "fault" => match reader.take("event")? {
            "detected" => {
                let fault = parse_fault(reader.take("fault")?)?;
                let class = parse_fault_class(reader.take("class")?)?;
                let target = Watt::new(reader.take("target_w")?.parse().ok()?).ok()?;
                let measured_w = opt_watt(reader.take("measured_w")?)?;
                ConnectionLogEvent::Fault(FaultEvent::Detected {
                    at: Millis::ZERO,
                    fault,
                    class,
                    target,
                    measured_w,
                })
            }
            "cleared" => {
                let fault = parse_fault(reader.take("fault")?)?;
                ConnectionLogEvent::Fault(FaultEvent::Cleared {
                    at: Millis::ZERO,
                    fault,
                })
            }
            "resolved" => {
                let fault = parse_fault(reader.take("fault")?)?;
                let by = parse_resolution_by(reader.take("by")?)?;
                ConnectionLogEvent::Fault(FaultEvent::Resolved {
                    at: Millis::ZERO,
                    fault,
                    by,
                })
            }
            _ => return None,
        },
        "notice" => {
            let notice_id = reader.take("notice")?.to_owned();
            let event = parse_notice_event(reader.take("event")?)?;
            ConnectionLogEvent::Notice { notice_id, event }
        }
        "reconnect" => {
            let device = DeviceId::new(reader.take("device")?);
            let attempt: u32 = reader.take("attempt")?.parse().ok()?;
            let delay_ms: i64 = reader.take("delay_ms")?.parse().ok()?;
            let outcome = match reader.take("outcome")? {
                "connected" => ReconnectOutcome::Connected,
                "failed" => ReconnectOutcome::Failed {
                    permanent: parse_bool(reader.take("permanent")?)?,
                },
                _ => return None,
            };
            let control_reacquired = parse_bool(reader.take("control_reacquired")?)?;
            let target_reapplied = opt_watt(reader.take("target_reapplied_w")?)?;
            ConnectionLogEvent::Reconnect(ReconnectAttempt {
                device,
                attempt,
                at: Millis::ZERO,
                delay_ms,
                outcome,
                control_reacquired,
                target_reapplied,
            })
        }
        _ => return None,
    };
    if !reader.done() {
        return None;
    }
    Some(event)
}

fn escape_value(value: &str) -> String {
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

fn unescape_value(value: &str) -> Option<String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notice::NoticeLogEntry;

    fn ms(value: i64) -> Millis {
        Millis::from_millis(value)
    }

    fn entries() -> Vec<ConnectionLogEntry> {
        let device = DeviceId::new("kickr");
        let attempt = SetpointAttempt {
            at: ms(1_000),
            target: Watt::new(200).unwrap(),
            write: 1,
            outcome: AttemptOutcome::Refused {
                code: Some(4),
                permanent: true,
            },
        };
        let detected = FaultEvent::Detected {
            at: ms(2_000),
            fault: Fault::WriteTimeout,
            class: FaultClass::Transient,
            target: Watt::new(200).unwrap(),
            measured_w: None,
        };
        let notice = NoticeLogEntry {
            at: ms(3_000),
            notice_id: "erg-write_timeout-1".to_owned(),
            event: NoticeLogEvent::AnnouncementCleared,
        };
        let reconnect = ReconnectAttempt {
            device: device.clone(),
            attempt: 2,
            at: ms(4_000),
            delay_ms: 2_000,
            outcome: ReconnectOutcome::Failed { permanent: false },
            control_reacquired: false,
            target_reapplied: None,
        };
        vec![
            ConnectionLogEntry::device(
                ms(500),
                device,
                DeviceState::Connecting,
                DeviceState::Ready,
            ),
            ConnectionLogEntry::from_setpoint_attempt(&attempt),
            ConnectionLogEntry::from_fault_event(&detected),
            ConnectionLogEntry::from_notice_log_entry(&notice),
            ConnectionLogEntry::from_reconnect_attempt(&reconnect),
        ]
    }

    /// The canonical line format round-trips every kind and is readable as-is:
    /// the notice word keeps its space, and the fields are the documented ones.
    #[test]
    fn every_kind_round_trips_through_the_documented_line_format() {
        let entries = entries();
        for entry in &entries {
            let line = entry.to_line();
            let parsed = ConnectionLogEntry::parse_line(&line).expect("the line parses");
            assert_eq!(&parsed, entry, "round-trip of {line:?}");
        }
        let notice_line = entries[3].to_line();
        assert_eq!(
            notice_line,
            "3000\tnotice\tnotice=erg-write_timeout-1\tevent=cleared automatically"
        );
        let fault_line = entries[2].to_line();
        assert_eq!(
            fault_line,
            "2000\tfault\tevent=detected\tfault=write_timeout\tclass=transient\ttarget_w=200\tmeasured_w=none"
        );
        assert_eq!(
            entries[0].to_line(),
            "500\tdevice\tdevice=kickr\tfrom=connecting\tto=ready"
        );
    }

    /// A tab, newline or backslash in a value is escaped, never breaks the
    /// line, and comes back verbatim.
    #[test]
    fn values_with_separators_are_escaped_and_restored() {
        let entry = ConnectionLogEntry::new(
            ms(1_000),
            ConnectionLogEvent::Notice {
                notice_id: "a\tb\nc\\d".to_owned(),
                event: NoticeLogEvent::Raised,
            },
        );
        let line = entry.to_line();
        assert_eq!(line, "1000\tnotice\tnotice=a\\tb\\nc\\\\d\tevent=raised");
        assert_eq!(ConnectionLogEntry::parse_line(&line).unwrap(), entry);
    }

    /// Every source state-machine event projects to exactly one typed row —
    /// the connection log holds no event the state machines did not record.
    #[test]
    fn entries_project_one_to_one_from_the_state_machine_events() {
        let device = DeviceId::new("fake-kickr");
        let reconnect = ReconnectAttempt {
            device: device.clone(),
            attempt: 1,
            at: ms(7_000),
            delay_ms: 1_000,
            outcome: ReconnectOutcome::Connected,
            control_reacquired: true,
            target_reapplied: Some(Watt::new(200).unwrap()),
        };
        let entry = ConnectionLogEntry::from_reconnect_attempt(&reconnect);
        assert_eq!(entry.kind(), "reconnect");
        assert_eq!(entry.at, ms(7_000));
        assert_eq!(entry.fields()[4], ("control_reacquired", "true".to_owned()));
        assert_eq!(entry.fields()[5], ("target_reapplied_w", "200".to_owned()));

        let notice = NoticeLogEntry {
            at: ms(9_000),
            notice_id: "erg-deviation-1".to_owned(),
            event: NoticeLogEvent::Acknowledged {
                by: NoticeAcknowledgedBy::Athlete,
            },
        };
        let entry = ConnectionLogEntry::from_notice_log_entry(&notice);
        assert_eq!(entry.kind(), "notice");
        assert_eq!(
            entry.fields(),
            vec![
                ("notice", "erg-deviation-1".to_owned()),
                ("event", "acknowledged athlete".to_owned())
            ]
        );

        let resolved = FaultEvent::Resolved {
            at: ms(11_000),
            fault: Fault::Deviation,
            by: ResolutionBy::Retry,
        };
        let entry = ConnectionLogEntry::from_fault_event(&resolved);
        assert_eq!(entry.at, ms(11_000));
        assert_eq!(
            entry.fields(),
            vec![
                ("event", "resolved".to_owned()),
                ("fault", "deviation".to_owned()),
                ("by", "retry".to_owned())
            ]
        );

        let write = SetpointAttempt {
            at: ms(1_000),
            target: Watt::new(176).unwrap(),
            write: 2,
            outcome: AttemptOutcome::Acknowledged,
        };
        let entry = ConnectionLogEntry::from_setpoint_attempt(&write);
        assert_eq!(entry.kind(), "setpoint");
        assert_eq!(
            entry.fields(),
            vec![
                ("target_w", "176".to_owned()),
                ("write", "2".to_owned()),
                ("outcome", "acknowledged".to_owned())
            ]
        );
    }

    #[test]
    fn a_malformed_line_is_refused_not_defaulted() {
        assert!(ConnectionLogEntry::parse_line("").is_none());
        assert!(
            ConnectionLogEntry::parse_line("-1\tdevice\tdevice=x\tfrom=idle\tto=ready").is_none()
        );
        assert!(ConnectionLogEntry::parse_line("10\tsetpoint\ttarget_w=200").is_none());
        assert!(ConnectionLogEntry::parse_line("10\tunknown\tfoo=bar").is_none());
        assert!(
            ConnectionLogEntry::parse_line("10\tdevice\tdevice=x\tfrom=bogus\tto=ready").is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line("10\tnotice\tnotice=x\tevent=raised\textra=1").is_none()
        );
    }

    /// The stored columns (`at_ms`, `kind`, `fields`) rebuild exactly the row
    /// they were written from; a negative time, an empty payload or an unknown
    /// kind is refused.
    #[test]
    fn the_stored_columns_rebuild_every_kind_and_refuse_a_malformed_row() {
        for entry in &entries() {
            let rebuilt = ConnectionLogEntry::from_stored_parts(
                entry.at.as_millis(),
                entry.kind(),
                &entry.fields_line(),
            )
            .expect("the stored columns parse");
            assert_eq!(&rebuilt, entry, "stored round-trip of {entry:?}");
        }
        assert!(
            ConnectionLogEntry::from_stored_parts(
                -1,
                "device",
                "device=kickr\tfrom=idle\tto=ready"
            )
            .is_none()
        );
        assert!(ConnectionLogEntry::from_stored_parts(10, "device", "").is_none());
        assert!(ConnectionLogEntry::from_stored_parts(10, "bogus", "foo=bar").is_none());
    }

    /// Every DEV-05 state word round-trips through the device row; an unknown
    /// state word is refused, never defaulted.
    #[test]
    fn every_device_state_word_round_trips_and_an_unknown_state_is_refused() {
        let states = [
            DeviceState::Idle,
            DeviceState::Scanning,
            DeviceState::Connecting,
            DeviceState::Ready,
            DeviceState::Degraded,
            DeviceState::Reconnecting,
            DeviceState::Lost,
            DeviceState::Closed,
        ];
        for state in states {
            assert_eq!(parse_device_state(state.word()), Some(state));
            let entry = ConnectionLogEntry::device(
                ms(100),
                DeviceId::new("kickr"),
                DeviceState::Idle,
                state,
            );
            let line = entry.to_line();
            assert_eq!(
                ConnectionLogEntry::parse_line(&line).unwrap(),
                entry,
                "state {state:?}"
            );
        }
        assert_eq!(parse_device_state("bogus"), None);
        assert_eq!(parse_device_state(""), None);
    }

    /// Every §9.3 fault word, both classes and both resolution words round-trip
    /// through the fault rows; the cleared row carries `event=cleared` and its
    /// fault word only; an unknown word is refused.
    #[test]
    fn every_fault_class_and_resolution_word_round_trips_and_unknown_words_are_refused() {
        let faults = [
            Fault::Deviation,
            Fault::NoResponse,
            Fault::WriteTimeout,
            Fault::OperationFailed,
            Fault::LinkLost,
            Fault::Unsupported,
            Fault::InvalidParameter,
            Fault::NotPermitted,
            Fault::DeviceFault,
        ];
        for fault in faults {
            assert_eq!(parse_fault(fault.as_str()), Some(fault));
            let detected = ConnectionLogEntry::from_fault_event(&FaultEvent::Detected {
                at: ms(2_000),
                fault,
                class: fault.class(),
                target: Watt::new(200).unwrap(),
                measured_w: Some(Watt::new(210).unwrap()),
            });
            let line = detected.to_line();
            assert_eq!(
                ConnectionLogEntry::parse_line(&line).unwrap(),
                detected,
                "{line}"
            );

            let cleared = ConnectionLogEntry::from_fault_event(&FaultEvent::Cleared {
                at: ms(2_500),
                fault,
            });
            assert_eq!(
                cleared.fields(),
                vec![
                    ("event", "cleared".to_owned()),
                    ("fault", fault.as_str().to_owned())
                ]
            );
            assert_eq!(
                ConnectionLogEntry::parse_line(&cleared.to_line()).unwrap(),
                cleared
            );
        }
        for class in [FaultClass::Transient, FaultClass::Permanent] {
            assert_eq!(parse_fault_class(fault_class_word(class)), Some(class));
        }
        for by in [ResolutionBy::Retry, ResolutionBy::System] {
            assert_eq!(parse_resolution_by(resolution_by_word(by)), Some(by));
            let resolved = ConnectionLogEntry::from_fault_event(&FaultEvent::Resolved {
                at: ms(3_000),
                fault: Fault::Deviation,
                by,
            });
            let line = resolved.to_line();
            assert_eq!(
                ConnectionLogEntry::parse_line(&line).unwrap(),
                resolved,
                "{line}"
            );
        }
        assert_eq!(
            ConnectionLogEntry::from_fault_event(&FaultEvent::Resolved {
                at: ms(3_000),
                fault: Fault::Deviation,
                by: ResolutionBy::System,
            })
            .to_line(),
            "3000\tfault\tevent=resolved\tfault=deviation\tby=system"
        );

        assert_eq!(parse_fault("bogus"), None);
        assert_eq!(parse_fault_class("bogus"), None);
        assert_eq!(parse_resolution_by("bogus"), None);
        assert!(
            ConnectionLogEntry::parse_line(
                "10\tfault\tevent=detected\tfault=bogus\tclass=transient\ttarget_w=200\tmeasured_w=none"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "10\tfault\tevent=detected\tfault=deviation\tclass=bogus\ttarget_w=200\tmeasured_w=none"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "10\tfault\tevent=detected\tfault=deviation\tclass=transient\ttarget_w=200\tmeasured_w=abc"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "10\tfault\tevent=detected\tfault=deviation\tclass=transient\ttarget_w=200\tmeasured_w=9999"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line("10\tfault\tevent=resolved\tfault=deviation\tby=bogus")
                .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line("10\tfault\tevent=bogus\tfault=deviation").is_none()
        );
    }

    /// Every notice transition word round-trips through the notice row,
    /// including the two space-carrying acknowledgements and the literal
    /// `cleared automatically`; an unknown notice word is refused.
    #[test]
    fn every_notice_event_word_round_trips_and_an_unknown_word_is_refused() {
        let events = [
            NoticeLogEvent::Raised,
            NoticeLogEvent::Reopened,
            NoticeLogEvent::Escalated,
            NoticeLogEvent::Acknowledged {
                by: NoticeAcknowledgedBy::Athlete,
            },
            NoticeLogEvent::Acknowledged {
                by: NoticeAcknowledgedBy::System,
            },
            NoticeLogEvent::Resolved,
            NoticeLogEvent::AnnouncementCleared,
        ];
        for event in events {
            let entry = ConnectionLogEntry::from_notice_log_entry(&NoticeLogEntry {
                at: ms(5_000),
                notice_id: "erg-deviation-1".to_owned(),
                event,
            });
            let line = entry.to_line();
            assert_eq!(
                ConnectionLogEntry::parse_line(&line).unwrap(),
                entry,
                "{line}"
            );
        }
        assert_eq!(
            ConnectionLogEntry::from_notice_log_entry(&NoticeLogEntry {
                at: ms(5_000),
                notice_id: "n".to_owned(),
                event: NoticeLogEvent::Acknowledged {
                    by: NoticeAcknowledgedBy::System,
                },
            })
            .to_line(),
            "5000\tnotice\tnotice=n\tevent=acknowledged system"
        );
        assert!(ConnectionLogEntry::parse_line("5000\tnotice\tnotice=n\tevent=bogus").is_none());
    }

    /// Both setpoint outcomes round-trip — the acknowledged write and the
    /// refused write with and without a device code; unknown words and
    /// out-of-range targets are refused.
    #[test]
    fn setpoint_outcomes_round_trip_and_unknown_words_are_refused() {
        let acknowledged = ConnectionLogEntry::from_setpoint_attempt(&SetpointAttempt {
            at: ms(1_000),
            target: Watt::new(200).unwrap(),
            write: 1,
            outcome: AttemptOutcome::Acknowledged,
        });
        assert_eq!(
            acknowledged.to_line(),
            "1000\tsetpoint\ttarget_w=200\twrite=1\toutcome=acknowledged"
        );
        assert_eq!(
            ConnectionLogEntry::parse_line(&acknowledged.to_line()).unwrap(),
            acknowledged
        );

        let refused_no_code = ConnectionLogEntry::from_setpoint_attempt(&SetpointAttempt {
            at: ms(2_000),
            target: Watt::new(176).unwrap(),
            write: 3,
            outcome: AttemptOutcome::Refused {
                code: None,
                permanent: false,
            },
        });
        assert_eq!(
            refused_no_code.to_line(),
            "2000\tsetpoint\ttarget_w=176\twrite=3\toutcome=refused\tcode=none\tpermanent=false"
        );
        assert_eq!(
            ConnectionLogEntry::parse_line(&refused_no_code.to_line()).unwrap(),
            refused_no_code
        );

        assert!(
            ConnectionLogEntry::parse_line("10\tsetpoint\ttarget_w=200\twrite=1\toutcome=bogus")
                .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "10\tsetpoint\ttarget_w=200\twrite=1\toutcome=refused\tcode=abc\tpermanent=true"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "10\tsetpoint\ttarget_w=200\twrite=1\toutcome=refused\tcode=none\tpermanent=yes"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "10\tsetpoint\ttarget_w=9999\twrite=1\toutcome=acknowledged"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "10\tsetpoint\ttarget_w=abc\twrite=1\toutcome=acknowledged"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "10\tsetpoint\ttarget_w=200\twrite=x\toutcome=acknowledged"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "10\tsetpoint\ttarget_w=200\twrite=1\toutcome=refused\tcode=none"
            )
            .is_none()
        );
    }

    /// Both reconnect outcomes round-trip — the connected attempt with its
    /// re-applied target and the failed one with and without a permanent flag;
    /// an unknown outcome or boolean word and an out-of-range target are
    /// refused.
    #[test]
    fn reconnect_outcomes_round_trip_and_unknown_words_are_refused() {
        let connected = ConnectionLogEntry::from_reconnect_attempt(&ReconnectAttempt {
            device: DeviceId::new("kickr"),
            attempt: 1,
            at: ms(2_000),
            delay_ms: 1_000,
            outcome: ReconnectOutcome::Connected,
            control_reacquired: true,
            target_reapplied: Some(Watt::new(200).unwrap()),
        });
        assert_eq!(
            connected.to_line(),
            "2000\treconnect\tdevice=kickr\tattempt=1\tdelay_ms=1000\toutcome=connected\tcontrol_reacquired=true\ttarget_reapplied_w=200"
        );
        assert_eq!(
            ConnectionLogEntry::parse_line(&connected.to_line()).unwrap(),
            connected
        );

        let failed_permanent = ConnectionLogEntry::from_reconnect_attempt(&ReconnectAttempt {
            device: DeviceId::new("kickr"),
            attempt: 4,
            at: ms(9_000),
            delay_ms: 15_000,
            outcome: ReconnectOutcome::Failed { permanent: true },
            control_reacquired: false,
            target_reapplied: None,
        });
        assert_eq!(
            failed_permanent.to_line(),
            "9000\treconnect\tdevice=kickr\tattempt=4\tdelay_ms=15000\toutcome=failed\tpermanent=true\tcontrol_reacquired=false\ttarget_reapplied_w=none"
        );
        assert_eq!(
            ConnectionLogEntry::parse_line(&failed_permanent.to_line()).unwrap(),
            failed_permanent
        );

        assert!(
            ConnectionLogEntry::parse_line(
                "2000\treconnect\tdevice=kickr\tattempt=1\tdelay_ms=1000\toutcome=bogus\tcontrol_reacquired=true\ttarget_reapplied_w=none"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "2000\treconnect\tdevice=kickr\tattempt=1\tdelay_ms=1000\toutcome=failed\tpermanent=maybe\tcontrol_reacquired=true\ttarget_reapplied_w=none"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "2000\treconnect\tdevice=kickr\tattempt=1\tdelay_ms=1000\toutcome=connected\tcontrol_reacquired=maybe\ttarget_reapplied_w=none"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "2000\treconnect\tdevice=kickr\tattempt=1\tdelay_ms=1000\toutcome=connected\tcontrol_reacquired=true\ttarget_reapplied_w=9999"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "2000\treconnect\tdevice=kickr\tattempt=x\tdelay_ms=1000\toutcome=connected\tcontrol_reacquired=true\ttarget_reapplied_w=none"
            )
            .is_none()
        );
        assert!(
            ConnectionLogEntry::parse_line(
                "2000\treconnect\tdevice=kickr\tattempt=1\tdelay_ms=x\toutcome=connected\tcontrol_reacquired=true\ttarget_reapplied_w=none"
            )
            .is_none()
        );
    }

    /// A carriage return is escaped to its two-character form and comes back
    /// verbatim; an unknown escape and a dangling backslash are refused.
    #[test]
    fn a_carriage_return_is_escaped_and_restored_and_an_unknown_escape_is_refused() {
        let entry = ConnectionLogEntry::new(
            ms(1_000),
            ConnectionLogEvent::Notice {
                notice_id: "a\rb\r\nc".to_owned(),
                event: NoticeLogEvent::Raised,
            },
        );
        assert_eq!(
            entry.to_line(),
            "1000\tnotice\tnotice=a\\rb\\r\\nc\tevent=raised"
        );
        assert_eq!(
            ConnectionLogEntry::parse_line(&entry.to_line()).unwrap(),
            entry
        );
        assert!(
            ConnectionLogEntry::parse_line("1000\tnotice\tnotice=a\\qb\tevent=raised").is_none()
        );
        assert!(ConnectionLogEntry::parse_line("1000\tnotice\tnotice=a\\\tevent=raised").is_none());
    }

    /// The field order is fixed and every field is required: a swapped, a
    /// missing or an extra field leaves the row unreadable instead of
    /// defaulting it.
    #[test]
    fn a_reordered_or_incomplete_field_list_is_refused() {
        assert!(
            ConnectionLogEntry::parse_line("10\tdevice\tfrom=idle\tdevice=kickr\tto=ready")
                .is_none()
        );
        assert!(ConnectionLogEntry::parse_line("10\tdevice\tdevice=kickr\tfrom=idle").is_none());
        assert!(ConnectionLogEntry::parse_line("10\tsetpoint\ttarget_w=200\twrite=1").is_none());
        assert!(ConnectionLogEntry::parse_line("10\tfault\tevent=cleared").is_none());
        assert!(ConnectionLogEntry::parse_line("10\tnotice\tnotice=n").is_none());
        assert!(
            ConnectionLogEntry::parse_line(
                "500\treconnect\tdevice=kickr\tattempt=1\tdelay_ms=1000\toutcome=connected"
            )
            .is_none()
        );
    }

    /// Operator 2026-12-27: a stored row whose kind, event word or field word
    /// is unknown is skipped and the read continues — the log stays readable,
    /// the well-formed rows on both sides of the corrupt one come back in
    /// stored order, and nothing is defaulted.
    #[test]
    fn a_stored_row_with_an_unknown_word_is_skipped_and_the_log_stays_readable() {
        let rows = [
            (500, "device", "device=kickr\tfrom=connecting\tto=ready"),
            (600, "bogus", "foo=bar"),
            (
                700,
                "fault",
                "event=detected\tfault=deviation\tclass=unknown\ttarget_w=200\tmeasured_w=none",
            ),
            (800, "notice", "notice=n1\tevent=reopened"),
            (900, "device", "device=kickr\tfrom=ready\tto=teleported"),
            (-5, "notice", "notice=n2\tevent=raised"),
            (1_000, "setpoint", ""),
            (1_100, "notice", "notice=n3\tevent=acknowledged system"),
        ];
        let parsed = ConnectionLogEntry::from_stored_rows(&rows);
        assert_eq!(
            parsed,
            vec![
                ConnectionLogEntry::device(
                    ms(500),
                    DeviceId::new("kickr"),
                    DeviceState::Connecting,
                    DeviceState::Ready,
                ),
                ConnectionLogEntry::from_notice_log_entry(&NoticeLogEntry {
                    at: ms(800),
                    notice_id: "n1".to_owned(),
                    event: NoticeLogEvent::Reopened,
                }),
                ConnectionLogEntry::from_notice_log_entry(&NoticeLogEntry {
                    at: ms(1_100),
                    notice_id: "n3".to_owned(),
                    event: NoticeLogEvent::Acknowledged {
                        by: NoticeAcknowledgedBy::System,
                    },
                }),
            ],
            "the unreadable rows are skipped, the readable ones survive in order"
        );
        assert!(
            ConnectionLogEntry::from_stored_rows::<&str>(&[]).is_empty(),
            "an empty stored log reads as an empty log"
        );
        // The skip belongs to the reader: each row on its own is still refused.
        assert!(ConnectionLogEntry::from_stored_parts(600, "bogus", "foo=bar").is_none());
    }

    #[test]
    fn clu16_the_proxy_path_row_round_trips_as_a_device_row_with_event_proxy() {
        let entry =
            ConnectionLogEntry::proxy(ms(1_500), DeviceId::new("hrm-1"), DeviceId::new("pixel-8"));
        assert_eq!(entry.kind(), "device");
        assert_eq!(
            entry.fields(),
            vec![
                ("event", "proxy".to_owned()),
                ("device", "hrm-1".to_owned()),
                ("via", "pixel-8".to_owned()),
            ]
        );
        assert_eq!(
            entry.to_line(),
            "1500\tdevice\tevent=proxy\tdevice=hrm-1\tvia=pixel-8"
        );
        let parsed =
            ConnectionLogEntry::parse_line(&entry.to_line()).expect("the proxy row parses");
        assert_eq!(parsed, entry);
        assert_eq!(
            ConnectionLogEntry::from_stored_parts(
                1_500,
                "device",
                "event=proxy\tdevice=hrm-1\tvia=pixel-8"
            ),
            Some(entry)
        );
        // A proxy row without its `via` device is not a well-formed row.
        assert!(
            ConnectionLogEntry::from_stored_parts(1_500, "device", "event=proxy\tdevice=hrm-1")
                .is_none()
        );
    }

    #[test]
    fn clu10_the_shadow_log_conflict_is_one_notice_row_that_round_trips() {
        let entry = ConnectionLogEntry::shadow_log_conflict(ms(1_200));
        assert_eq!(entry.kind(), "notice");
        assert_eq!(
            entry.to_line(),
            "1200\tnotice\tnotice=shadow_log_conflict\tevent=raised"
        );
        assert_eq!(
            ConnectionLogEntry::parse_line(&entry.to_line()),
            Some(entry.clone()),
            "the stored row reads back as the same entry"
        );
        assert_eq!(
            ConnectionLogEntry::from_stored_parts(
                1_200,
                "notice",
                "notice=shadow_log_conflict\tevent=raised"
            ),
            Some(entry)
        );
    }
}

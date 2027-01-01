//! The generic failure-context ring (issue 781): one bounded, in-process list
//! every subsystem records a structured failure into, and the diagnostics
//! export carries as `failure` entries.
//!
//! A record names the closed `scope` (which subsystem), the closed `operation`
//! (what it was doing), the error class (the `PortError::short_word` vocabulary
//! or one of the non-port class words), a bounded `detail` — the one sanitiser
//! [`clean_text`] keeps it free of credentials, payload values and file paths —
//! and the entity the failure concerned (kind, id, seq, hlc) plus the lane job
//! name (`command`).
//!
//! The ring lives here, in layer 1, because every recorder (`sb-cluster`,
//! adapters, `sb-app`, `sb-shell-core`) may depend on `sb-ports` and the
//! domain may not read a clock. It is memory-only: nothing is persisted or
//! uploaded, and a restart starts empty. The oldest entry is dropped when the
//! ring is full and a repeating identical failure collapses into one entry with
//! `repeats` and `last_at_ms` — so a failure on every 1 Hz tick cannot flush
//! the ring.

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::PortError;

/// How many failure records the process-global ring keeps.
pub const FAILURE_RING_LIMIT: usize = 64;
/// Maximum chars of one failure record's `detail`.
pub const FAILURE_DETAIL_MAX_CHARS: usize = 256;
/// Maximum chars of one failure record's `entity_id`.
pub const FAILURE_ENTITY_ID_MAX_CHARS: usize = 80;
/// Maximum chars of one failure record's `hlc`.
pub const FAILURE_HLC_MAX_CHARS: usize = 48;

/// Closed vocabulary — which subsystem owns the failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureScope {
    Cluster,
    Sync,
    Store,
    Device,
    Export,
    Backup,
    Command,
}

impl FailureScope {
    pub const ALL: [FailureScope; 7] = [
        FailureScope::Cluster,
        FailureScope::Sync,
        FailureScope::Store,
        FailureScope::Device,
        FailureScope::Export,
        FailureScope::Backup,
        FailureScope::Command,
    ];

    /// The lowercase word the diagnostics export prints.
    pub fn word(self) -> &'static str {
        match self {
            FailureScope::Cluster => "cluster",
            FailureScope::Sync => "sync",
            FailureScope::Store => "store",
            FailureScope::Device => "device",
            FailureScope::Export => "export",
            FailureScope::Backup => "backup",
            FailureScope::Command => "command",
        }
    }
}

/// Closed vocabulary — what the subsystem was doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureOperation {
    Apply,
    Record,
    Dial,
    Pair,
    Connect,
    Upload,
    Write,
    Read,
    Restore,
    Save,
    Open,
    Run,
}

impl FailureOperation {
    pub const ALL: [FailureOperation; 12] = [
        FailureOperation::Apply,
        FailureOperation::Record,
        FailureOperation::Dial,
        FailureOperation::Pair,
        FailureOperation::Connect,
        FailureOperation::Upload,
        FailureOperation::Write,
        FailureOperation::Read,
        FailureOperation::Restore,
        FailureOperation::Save,
        FailureOperation::Open,
        FailureOperation::Run,
    ];

    /// The lowercase word the diagnostics export prints.
    pub fn word(self) -> &'static str {
        match self {
            FailureOperation::Apply => "apply",
            FailureOperation::Record => "record",
            FailureOperation::Dial => "dial",
            FailureOperation::Pair => "pair",
            FailureOperation::Connect => "connect",
            FailureOperation::Upload => "upload",
            FailureOperation::Write => "write",
            FailureOperation::Read => "read",
            FailureOperation::Restore => "restore",
            FailureOperation::Save => "save",
            FailureOperation::Open => "open",
            FailureOperation::Run => "run",
        }
    }
}

/// Non-port error classes; the port classes are [`PortError::short_word`].
pub const ERROR_CLASS_APP: &str = "app";
pub const ERROR_CLASS_REPLICATION: &str = "replication";
pub const ERROR_CLASS_LANE_STALLED: &str = "lane stalled";
pub const ERROR_CLASS_LANE_STOPPED: &str = "lane stopped";

/// One structured failure record of the generic ring (issue 781).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureRecord {
    /// First occurrence, epoch ms (set by the ring).
    pub at_ms: i64,
    /// Newest occurrence, epoch ms (set by the ring).
    pub last_at_ms: i64,
    /// How many times the identical failure repeated (1 on first record).
    pub repeats: u32,
    pub scope: FailureScope,
    pub operation: FailureOperation,
    pub error_class: &'static str,
    /// The cleaned, bounded real error text.
    pub detail: String,
    pub entity_kind: &'static str,
    pub entity_id: String,
    pub seq: Option<u64>,
    pub hlc: Option<String>,
    /// The lane job (IPC command) name, `""` when none.
    pub command: &'static str,
}

impl FailureRecord {
    /// Start a record with the closed scope/operation/class words.
    pub fn new(
        scope: FailureScope,
        operation: FailureOperation,
        error_class: &'static str,
    ) -> Self {
        Self {
            at_ms: 0,
            last_at_ms: 0,
            repeats: 0,
            scope,
            operation,
            error_class,
            detail: String::new(),
            entity_kind: "",
            entity_id: String::new(),
            seq: None,
            hlc: None,
            command: "",
        }
    }

    /// Set the detail through the one sanitiser ([`clean_text`]).
    pub fn detail(mut self, raw: &str) -> Self {
        self.detail = clean_text(raw, FAILURE_DETAIL_MAX_CHARS);
        self
    }

    /// Set the entity kind and id (the id through [`clean_text`]).
    pub fn entity(mut self, kind: &'static str, id: &str) -> Self {
        self.entity_kind = kind;
        self.entity_id = clean_text(id, FAILURE_ENTITY_ID_MAX_CHARS);
        self
    }

    pub fn seq(mut self, seq: u64) -> Self {
        self.seq = Some(seq);
        self
    }

    /// Set the logical timestamp `phys_ms.logical.device_id` (cleaned).
    pub fn hlc(mut self, raw: &str) -> Self {
        self.hlc = Some(clean_text(raw, FAILURE_HLC_MAX_CHARS));
        self
    }

    pub fn command(mut self, command: &'static str) -> Self {
        self.command = command;
        self
    }

    /// The class word of one port error (closed: [`PortError::short_word`]).
    pub fn port_class(error: &PortError) -> &'static str {
        error.short_word()
    }

    /// The subsystem a port error class names, for a record built at the one
    /// shell boundary: store -> Store, cluster -> Cluster, remote read -> Sync,
    /// export write -> Export, backup file -> Backup, everything else ->
    /// Command.
    pub fn scope_for_class(class: &'static str) -> FailureScope {
        match class {
            "store" => FailureScope::Store,
            "cluster" => FailureScope::Cluster,
            "remote read" => FailureScope::Sync,
            "export write" => FailureScope::Export,
            "backup file" => FailureScope::Backup,
            _ => FailureScope::Command,
        }
    }
}

/// The bounded in-process failure ring (issue 781).
pub struct FailureRing {
    capacity: usize,
    entries: Mutex<VecDeque<FailureRecord>>,
}

impl FailureRing {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: Mutex::new(VecDeque::new()),
        }
    }

    /// Record one failure at `at_ms`: an identical newest entry collapses into
    /// it (`repeats`, `last_at_ms`), the oldest entry drops when full.
    pub fn record(&self, mut entry: FailureRecord, at_ms: i64) {
        if entry.command.is_empty() {
            entry.command = current_command();
        }
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(last) = entries.back_mut()
            && same_failure(last, &entry)
        {
            last.last_at_ms = at_ms;
            last.repeats = last.repeats.saturating_add(1);
            return;
        }
        entry.at_ms = at_ms;
        entry.last_at_ms = at_ms;
        entry.repeats = 1;
        entries.push_back(entry);
        while entries.len() > self.capacity {
            entries.pop_front();
        }
    }

    /// The records, oldest first.
    pub fn snapshot(&self) -> Vec<FailureRecord> {
        self.entries
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    /// Whether the newest record carries exactly this detail and command — the
    /// boundary uses it to skip a failure a seam already recorded one step
    /// earlier.
    pub fn newest_matches(&self, detail: &str, command: &str) -> bool {
        self.entries
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .back()
            .is_some_and(|last| last.detail == detail && last.command == command)
    }

    pub fn len(&self) -> usize {
        self.entries
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drop every record (tests only).
    pub fn clear(&self) {
        self.entries
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clear();
    }
}

/// Every field except the ring-stamped `at_ms`, `last_at_ms`, `repeats`.
fn same_failure(a: &FailureRecord, b: &FailureRecord) -> bool {
    a.scope == b.scope
        && a.operation == b.operation
        && a.error_class == b.error_class
        && a.detail == b.detail
        && a.entity_kind == b.entity_kind
        && a.entity_id == b.entity_id
        && a.seq == b.seq
        && a.hlc == b.hlc
        && a.command == b.command
}

/// The process-global ring (capacity [`FAILURE_RING_LIMIT`]).
pub fn failure_ring() -> &'static FailureRing {
    static RING: OnceLock<FailureRing> = OnceLock::new();
    RING.get_or_init(|| FailureRing::new(FAILURE_RING_LIMIT))
}

/// Record one failure in the process-global ring at the current instant.
pub fn record_failure(record: FailureRecord) {
    record_failure_at(record, epoch_ms());
}

/// Record one failure in the process-global ring at an explicit instant
/// (deterministic tests).
pub fn record_failure_at(record: FailureRecord, at_ms: i64) {
    failure_ring().record(record, at_ms);
}

/// The process-global ring's snapshot, oldest first.
pub fn failure_snapshot() -> Vec<FailureRecord> {
    failure_ring().snapshot()
}

fn epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

thread_local! {
    /// The lane job name running on this thread ("" outside a lane job).
    static CURRENT_COMMAND: Cell<&'static str> = const { Cell::new("") };
}

/// The lane job name running on this thread (`""` outside a lane job).
pub fn current_command() -> &'static str {
    CURRENT_COMMAND.with(Cell::get)
}

/// Restores the previous command name when dropped.
pub struct CommandScope {
    previous: &'static str,
}

impl Drop for CommandScope {
    fn drop(&mut self) {
        CURRENT_COMMAND.with(|current| current.set(self.previous));
    }
}

/// Name the lane job this thread runs until the returned scope drops.
pub fn enter_command(name: &'static str) -> CommandScope {
    let previous = CURRENT_COMMAND.with(|current| current.replace(name));
    CommandScope { previous }
}

/// The one sanitiser every failure detail passes through (issue 781,
/// absorbed from #779's `note_text`): no credential value, no payload value,
/// no file path, one printable ASCII line, bounded to `max_chars` chars.
///
/// Rules, in order:
/// 1. credential markers are scrubbed (`redact_credentials`) and the marker
///    becomes `<redacted>`;
/// 2. quoted spans become `"…"`;
/// 3. whitespace tokens that are filesystem paths (`/…`, `~/…`, a drive
///    letter path) become `<path>` (trailing punctuation kept);
/// 4. every char that is not printable ASCII or a space becomes a space, runs
///    of spaces collapse, both ends are trimmed;
/// 5. the result is clamped at a char boundary to `max_chars`, ending in `…`.
pub fn clean_text(raw: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    // 1. Credentials: the marker `••••` becomes the plain `<redacted>` word.
    let scrubbed = crate::sync::redact_credentials(raw);
    let scrubbed = if scrubbed.contains(crate::sync::REDACTED_VALUE) {
        scrubbed.replace(crate::sync::REDACTED_VALUE, "<redacted>")
    } else {
        scrubbed
    };
    // 2. Quoted spans.
    let mut unquoted = String::with_capacity(scrubbed.len());
    let mut chars = scrubbed.chars();
    while let Some(c) = chars.next() {
        if c == '"' {
            unquoted.push_str("\"…");
            let mut closed = false;
            for next in chars.by_ref() {
                if next == '"' {
                    closed = true;
                    break;
                }
            }
            if closed {
                unquoted.push('"');
            }
        } else {
            unquoted.push(c);
        }
    }
    // 3. Path tokens.
    let mut paths = String::with_capacity(unquoted.len());
    for (index, token) in unquoted.split_whitespace().enumerate() {
        if index > 0 {
            paths.push(' ');
        }
        paths.push_str(&clean_path_token(token));
    }
    // 4. One printable ASCII line, runs of spaces collapsed, trimmed.
    let mut line = String::with_capacity(paths.len());
    let mut last_space = true;
    for c in paths.chars() {
        // `…` is the redaction / clamp marker added above and below, not raw
        // input: it survives the ASCII-only pass.
        let mapped = if c == ' ' || c == '…' || c.is_ascii_graphic() {
            c
        } else {
            ' '
        };
        if mapped == ' ' {
            if !last_space {
                line.push(' ');
            }
            last_space = true;
        } else {
            line.push(mapped);
            last_space = false;
        }
    }
    while line.ends_with(' ') {
        line.pop();
    }
    // 5. Clamp.
    if line.chars().count() > max_chars {
        let mut clamped: String = line.chars().take(max_chars - 1).collect();
        clamped.push('…');
        return clamped;
    }
    line
}

/// One whitespace token: a filesystem path (`/…`, `~/…`, `X:\…`, `X:/…`)
/// becomes `<path>`, a trailing punctuation run stays outside the placeholder.
fn clean_path_token(token: &str) -> String {
    let core_end = token
        .trim_end_matches(|c: char| {
            matches!(c, ':' | ';' | ',' | '.' | '!' | '?' | ')' | ']' | '}')
        })
        .len();
    let (core, suffix) = token.split_at(core_end);
    if is_path_like(core) {
        format!("<path>{suffix}")
    } else {
        token.to_string()
    }
}

fn is_path_like(token: &str) -> bool {
    if token.starts_with('/') || token.starts_with("~/") {
        return true;
    }
    let bytes = token.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(detail: &str) -> FailureRecord {
        FailureRecord::new(FailureScope::Store, FailureOperation::Apply, "store").detail(detail)
    }

    #[test]
    fn every_scope_and_operation_word_is_closed_unique_and_lowercase() {
        let mut words: Vec<&str> = FailureScope::ALL.iter().map(|scope| scope.word()).collect();
        assert_eq!(words.len(), 7);
        for word in &words {
            assert!(!word.is_empty());
            assert_eq!(*word, word.to_ascii_lowercase());
            assert!(!word.contains("  "));
            assert_eq!(*word, word.trim());
        }
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), 7);

        let mut operations: Vec<&str> = FailureOperation::ALL
            .iter()
            .map(|operation| operation.word())
            .collect();
        assert_eq!(operations.len(), 12);
        for word in &operations {
            assert!(!word.is_empty());
            assert_eq!(*word, word.to_ascii_lowercase());
            assert_eq!(*word, word.trim());
        }
        operations.sort_unstable();
        operations.dedup();
        assert_eq!(operations.len(), 12);
    }

    #[test]
    fn records_land_oldest_first_and_the_ring_drops_the_oldest_when_full() {
        let ring = FailureRing::new(3);
        for index in 0..5 {
            ring.record(record(&format!("failure {index}")), 1_000 + index as i64);
        }
        assert_eq!(ring.len(), 3);
        let snapshot = ring.snapshot();
        let details: Vec<&str> = snapshot.iter().map(|entry| entry.detail.as_str()).collect();
        assert_eq!(details, ["failure 2", "failure 3", "failure 4"]);
        assert_eq!(snapshot[0].at_ms, 1_002);
        assert_eq!(snapshot[2].at_ms, 1_004);
    }

    #[test]
    fn a_repeated_identical_record_collapses_into_one_entry() {
        let ring = FailureRing::new(8);
        for at in [100_i64, 200, 300] {
            ring.record(record("boom"), at);
        }
        let snapshot = ring.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].repeats, 3);
        assert_eq!(snapshot[0].at_ms, 100);
        assert_eq!(snapshot[0].last_at_ms, 300);
    }

    #[test]
    fn records_differing_in_any_field_are_separate_entries() {
        let base = FailureRecord::new(FailureScope::Store, FailureOperation::Apply, "store")
            .detail("boom")
            .entity("ride", "ride-1")
            .seq(1)
            .hlc("5000.0.bb")
            .command("cmd");
        let variants = [
            FailureRecord::new(FailureScope::Sync, FailureOperation::Apply, "store")
                .detail("boom")
                .entity("ride", "ride-1")
                .seq(1)
                .hlc("5000.0.bb")
                .command("cmd"),
            FailureRecord::new(FailureScope::Store, FailureOperation::Record, "store")
                .detail("boom")
                .entity("ride", "ride-1")
                .seq(1)
                .hlc("5000.0.bb")
                .command("cmd"),
            FailureRecord::new(FailureScope::Store, FailureOperation::Apply, "timeout")
                .detail("boom")
                .entity("ride", "ride-1")
                .seq(1)
                .hlc("5000.0.bb")
                .command("cmd"),
            base.clone().detail("other"),
            base.clone().entity("setting", "ride-1"),
            base.clone().entity("ride", "ride-2"),
            base.clone().seq(2),
            base.clone().hlc("5000.1.bb"),
            base.clone().command("other"),
        ];
        for variant in variants {
            let ring = FailureRing::new(8);
            ring.record(base.clone(), 1);
            ring.record(variant, 2);
            assert_eq!(ring.snapshot().len(), 2);
        }
    }

    #[test]
    fn clean_text_scrubs_credentials_quotes_paths_and_keeps_one_bounded_line() {
        let auth = clean_text("Authorization: Bearer super-secret-token", 256);
        assert!(auth.contains("<redacted>"), "{auth}");
        assert!(!auth.contains("super-secret-token"), "{auth}");
        let key = clean_text("request failed api_key=abc123", 256);
        assert!(key.contains("<redacted>"), "{key}");
        assert!(!key.contains("abc123"), "{key}");
        assert_eq!(
            clean_text(
                "invalid type: string \"Vanessa\", expected u32 at line 1 column 7",
                120
            ),
            "invalid type: string \"…\", expected u32 at line 1 column 7"
        );
        assert_eq!(clean_text("abc \"def", 80), "abc \"…");
        assert_eq!(
            clean_text("/storage/emulated/0/x.txt: Permission denied", 256),
            "<path>: Permission denied"
        );
        assert_eq!(clean_text("~/Documents/b.json", 256), "<path>");
        assert_eq!(clean_text("C:\\Users\\x\\b.json", 256), "<path>");
        assert_eq!(
            clean_text("https://host/api/v1/x", 256),
            "https://host/api/v1/x"
        );
        assert_eq!(clean_text("a\tb\nc\rd\u{7}e\u{1F600}f", 80), "a b c d e f");
        assert_eq!(clean_text("  a   b  ", 80), "a b");
        let exact = "x".repeat(256);
        assert_eq!(clean_text(&exact, 256), exact);
        let longer = "x".repeat(300);
        let clamped = clean_text(&longer, 256);
        assert_eq!(clamped.chars().count(), 256);
        assert!(clamped.ends_with('…'));
    }

    #[test]
    fn the_builder_cleans_detail_entity_and_hlc_and_defaults_the_command() {
        let record = record(&"d".repeat(300))
            .entity("ride", &"e".repeat(200))
            .hlc(&"h".repeat(120));
        assert_eq!(record.detail.chars().count(), 256);
        assert!(record.detail.ends_with('…'));
        assert_eq!(record.entity_id.chars().count(), 80);
        assert_eq!(record.hlc.expect("hlc set").chars().count(), 48);
        assert_eq!(record.command, "");
        let fresh = FailureRecord::new(FailureScope::Command, FailureOperation::Run, "app");
        assert_eq!(fresh.command, "");
        assert_eq!(fresh.detail, "");
        assert_eq!(fresh.entity_id, "");
        assert_eq!(fresh.seq, None);
    }

    #[test]
    fn record_failure_at_reaches_the_global_snapshot_and_command_scope_restores() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let detail = format!("issue781-global-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        record_failure_at(record(&detail), 1_767_293_350_123);
        let snapshot = failure_snapshot();
        let found = snapshot
            .iter()
            .find(|entry| entry.detail == detail)
            .expect("the global ring holds the recorded failure");
        assert_eq!(found.at_ms, 1_767_293_350_123);
        assert_eq!(found.repeats, 1);

        let local = FailureRing::new(4);
        local.record(record("first"), 1);
        assert!(local.newest_matches("first", ""));
        assert!(!local.newest_matches("second", ""));
        assert!(!local.newest_matches("first", "cmd"));

        assert_eq!(current_command(), "");
        {
            let _outer = enter_command("outer");
            assert_eq!(current_command(), "outer");
            {
                let _inner = enter_command("inner");
                assert_eq!(current_command(), "inner");
            }
            assert_eq!(current_command(), "outer");
        }
        assert_eq!(current_command(), "");
    }

    #[test]
    fn the_class_words_map_to_the_subsystem_scopes() {
        assert_eq!(
            FailureRecord::port_class(&PortError::Store("x".into())),
            "store"
        );
        assert_eq!(FailureRecord::scope_for_class("store"), FailureScope::Store);
        assert_eq!(
            FailureRecord::scope_for_class("cluster"),
            FailureScope::Cluster
        );
        assert_eq!(
            FailureRecord::scope_for_class("remote read"),
            FailureScope::Sync
        );
        assert_eq!(
            FailureRecord::scope_for_class("export write"),
            FailureScope::Export
        );
        assert_eq!(
            FailureRecord::scope_for_class("backup file"),
            FailureScope::Backup
        );
        assert_eq!(
            FailureRecord::scope_for_class("timeout"),
            FailureScope::Command
        );
        assert_eq!(ERROR_CLASS_APP, "app");
        assert_eq!(ERROR_CLASS_REPLICATION, "replication");
        assert_eq!(ERROR_CLASS_LANE_STALLED, "lane stalled");
        assert_eq!(ERROR_CLASS_LANE_STOPPED, "lane stopped");
        assert_eq!(FAILURE_RING_LIMIT, 64);
    }
}

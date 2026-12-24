//! The backup and restore use cases (BE-73, DATA-10, D-V4-13, D-V4-16).
//!
//! DATA-10 writes the documented full-store JSON document (format version 2,
//! BE-71) to a path the operator chose and restores one into a fresh data
//! directory. The store dump lives behind [`StoreExportPort`] and the restore
//! behind [`StoreRestorePort`] (BE-72); the file read and the atomic file
//! write (a temp file beside the target, synced, then renamed over it) live
//! behind [`BackupFilesPort`] (the export writer's helper). Nothing here
//! touches a file, a path or a clock — the shell edge supplies the path and
//! the local [`ExportStamp`], so `sb-app` stays adapter-free (R5).
//!
//! **The version is checked first.** [`restore_report_from`] reads the
//! document and validates its `format_version` **before anything else**: a
//! document whose version is newer than the reader knows — or any version
//! this build does not read — answers the non-retryable
//! [`AppError::BackupFormatUnsupported`] and nothing is written (DATA-10,
//! WKT-02's rule). Format 1 and format 2 are accepted; a format-1 document
//! carries no sync section and is restored with the sync sections empty.
//!
//! **The file name is core arithmetic** (D-V4-16, ADR-0006):
//! [`suggested_backup_file_name`] builds
//! `statsbiker-backup-YYYYMMDD-HHMMSS.json` from the caller's local
//! [`ExportStamp`]. The stamp's minute display is unchanged; BE-73 gives it
//! the wall-clock second for the backup name.
//!
//! **A secret never crosses this module.** The document carries the
//! credential reference (`secret_ref`) and the key's last four characters
//! only — no key exists in the store or the document (D-V4-12, Q41 = a).

use sb_domain::ExportStamp;
use sb_ports::{
    BackupFilesPort, FULL_STORE_FORMAT_VERSION, HistoryPort, HistoryRange, HistorySort,
    RestoreReport, RideHistoryQuery, RideLogPort, StoreExportPort, StoreRestorePort,
};

use crate::error::AppError;

/// The suggested backup file name's stem (DATA-10, D-V4-13).
const BACKUP_FILE_STEM: &str = "statsbiker-backup";

/// What the backup document carries before and after a restore: its
/// `format_version` and how many rides its `rides` section lists. The facts
/// are computed from the document alone — nothing is restored yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupFacts {
    /// The `format_version` the document carries (`1` or `2`). A format-1
    /// document stays a format-1 document and is never relabelled.
    pub format_version: u32,
    /// The number of entries in the top-level `rides` array.
    pub rides: u32,
}

/// What one backup wrote (RC-05's written state for the backup flow, UI-44):
/// the file's name, its size in bytes, the document's format version and ride
/// count, and the full path written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupWritten {
    /// The file's name — the last component of `place`.
    pub file_name: String,
    /// The file's size in bytes, exactly the document's length.
    pub byte_count: u64,
    /// The `format_version` the written document carries (2).
    pub format_version: u32,
    /// How many rides the written document lists.
    pub ride_count: u32,
    /// The full path actually written: the destination the operator chose.
    pub place: String,
}

/// The save dialog's default file name for a backup (DATA-10, D-V4-13): the
/// stamp's local date as `YYYYMMDD`, its wall-clock time as `HHMMSS` and the
/// fixed stem/extension —
/// `statsbiker-backup-YYYYMMDD-HHMMSS.json`.
pub fn suggested_backup_file_name(stamp: ExportStamp) -> String {
    let date = stamp.date.to_string().replace('-', "");
    format!(
        "{BACKUP_FILE_STEM}-{date}-{:02}{:02}{:02}.json",
        stamp.hour, stamp.minute, stamp.second
    )
}

/// Dump the store through [`StoreExportPort`] and write the document
/// atomically to `destination_path` through [`BackupFilesPort`] (BE-73,
/// DATA-10).
///
/// The dump is read-only on the store: the exported document is the one the
/// documented format defines, and its `format_version` and ride count are
/// reported beside the written file. A failed write leaves no partial file
/// and no changed previous file (the file port's atomic rule); a refused
/// document is reported non-retryably before anything is written.
pub fn backup_store(
    store_export: &dyn StoreExportPort,
    files: &dyn BackupFilesPort,
    destination_path: &str,
) -> Result<BackupWritten, AppError> {
    let document = store_export.export_store()?;
    let facts = restore_report_from_document(&document)?;
    let written = files.write_document(destination_path, &document)?;
    Ok(BackupWritten {
        file_name: written.file_name,
        byte_count: written.byte_count,
        format_version: facts.format_version,
        ride_count: facts.rides,
        place: written.place,
    })
}

/// Read the backup document at `source_path` and answer its facts,
/// validating the `format_version` **before anything else** (BE-73, DATA-10).
///
/// A document whose version this build does not read — in particular a newer
/// one — answers the non-retryable [`AppError::BackupFormatUnsupported`]
/// before its other sections are read. Nothing is written.
pub fn restore_report_from(
    files: &dyn BackupFilesPort,
    source_path: &str,
) -> Result<BackupFacts, AppError> {
    let document = files.read_document(source_path)?;
    restore_report_from_document(&document)
}

/// Answer the facts of a backup document already in memory (BE-73, DATA-10).
///
/// The top-level `format_version` is validated as soon as it is read and
/// before the `rides` section is counted or required: an unsupported (newer)
/// version is refused non-retryably even if the rest of the document has a
/// shape this build does not know. Only `format_version` and the number of
/// entries in the top-level `rides` array are read; the adapter (BE-72)
/// validates every section when it restores.
pub fn restore_report_from_document(document: &str) -> Result<BackupFacts, AppError> {
    let mut cursor = JsonCursor::new(document);
    cursor.skip_whitespace();
    if cursor.peek() != Some(b'{') {
        return Err(invalid("the document is not a JSON object"));
    }
    cursor.pos += 1;
    cursor.skip_whitespace();
    if cursor.peek() == Some(b'}') {
        return Err(invalid("the document has no format_version"));
    }
    let mut format_version: Option<u32> = None;
    let mut rides_raw: Option<&str> = None;
    loop {
        let key = cursor.read_key()?;
        cursor.skip_whitespace();
        if cursor.peek() != Some(b':') {
            return Err(invalid("the document is not a JSON object"));
        }
        cursor.pos += 1;
        if key == "format_version" {
            let found_u64 = cursor.read_unsigned_integer()?;
            let found = u32::try_from(found_u64).unwrap_or(u32::MAX);
            if found_u64 != 1 && found_u64 != u64::from(FULL_STORE_FORMAT_VERSION) {
                return Err(AppError::BackupFormatUnsupported {
                    found,
                    supported: FULL_STORE_FORMAT_VERSION,
                });
            }
            format_version = Some(found);
        } else if key == "rides" {
            cursor.skip_whitespace();
            let start = cursor.pos;
            cursor.skip_value()?;
            let end = cursor.pos;
            rides_raw = Some(&document[start..end]);
        } else {
            cursor.skip_value()?;
        }
        cursor.skip_whitespace();
        match cursor.peek() {
            Some(b',') => {
                cursor.pos += 1;
                cursor.skip_whitespace();
                if cursor.peek() == Some(b'}') {
                    return Err(invalid("the document is not a JSON object"));
                }
            }
            Some(b'}') => {
                cursor.pos += 1;
                break;
            }
            _ => return Err(invalid("the document is not a JSON object")),
        }
    }
    cursor.skip_whitespace();
    if cursor.pos != cursor.bytes.len() {
        return Err(invalid("trailing content after the JSON object"));
    }
    let version = format_version.ok_or_else(|| invalid("the document has no format_version"))?;
    let rides = rides_raw.ok_or_else(|| invalid("the document has no rides section"))?;
    Ok(BackupFacts {
        format_version: version,
        rides: count_array_elements(rides)?,
    })
}

/// Restore the backup document at `source_path` into the fresh target the
/// [`StoreRestorePort`] owns (BE-73, DATA-10).
///
/// The document is read and its `format_version` validated before the port is
/// called, so a newer version is refused non-retryably without a write. The
/// port (BE-72) then validates every section inside one transaction and
/// refuses a non-empty target; a failure leaves nothing behind.
pub fn restore_into_fresh(
    store_restore: &mut dyn StoreRestorePort,
    files: &dyn BackupFilesPort,
    source_path: &str,
) -> Result<RestoreReport, AppError> {
    let document = files.read_document(source_path)?;
    let _facts = restore_report_from_document(&document)?;
    let report = store_restore.restore(&document)?;
    Ok(report)
}

/// How many rides the open store holds — the freshness gate of the restore
/// (BE-73, DATA-10): restore is into a fresh instance only.
///
/// The count is the history list (every finalised, unmerged ride) plus one
/// for an unfinished ride (`RideLogPort::unfinished_ride`). A store with a
/// tombstone only or a merged duplicate only is not fresh either? The history
/// read drops both, so a store that once held rides but holds a tombstone only
/// counts as empty on the history side; the shell's live store check reads
/// this count, and a real fresh store has neither rows nor tombstones.
pub fn restore_target_rides(
    history: &dyn HistoryPort,
    log: &dyn RideLogPort,
) -> Result<u32, AppError> {
    let query = RideHistoryQuery {
        range: HistoryRange::All,
        cutoff_epoch_ms: None,
        workout_id: None,
        sort: HistorySort::Newest,
    };
    let listed = history.list_rides(&query)?.len();
    let unfinished = usize::from(log.unfinished_ride()?.is_some());
    let total = listed.saturating_add(unfinished);
    Ok(u32::try_from(total).unwrap_or(u32::MAX))
}

fn invalid(reason: &'static str) -> AppError {
    AppError::BackupDocumentInvalid { reason }
}

/// Count the top-level elements of a JSON array slice (`[a, b, …]`); the
/// slice was already skipped as one value by [`JsonCursor::skip_value`].
fn count_array_elements(raw: &str) -> Result<u32, AppError> {
    let mut cursor = JsonCursor::new(raw);
    cursor.skip_whitespace();
    if cursor.peek() != Some(b'[') {
        return Err(invalid("the rides section is not an array"));
    }
    cursor.pos += 1;
    cursor.skip_whitespace();
    if cursor.peek() == Some(b']') {
        return Ok(0);
    }
    let mut count: u32 = 0;
    loop {
        cursor.skip_value()?;
        count = count.saturating_add(1);
        cursor.skip_whitespace();
        match cursor.peek() {
            Some(b',') => cursor.pos += 1,
            Some(b']') => {
                cursor.pos += 1;
                break;
            }
            _ => return Err(invalid("the rides section is not an array")),
        }
        cursor.skip_whitespace();
    }
    cursor.skip_whitespace();
    if cursor.pos != cursor.bytes.len() {
        return Err(invalid("trailing content after the rides array"));
    }
    Ok(count)
}

/// The smallest JSON cursor that answers the two facts of a backup document
/// without a serialiser (`sb-app` stays serde-free, R5): it walks strings
/// with escapes, nested containers, numbers and the three literals, and skips
/// every value it does not need.
struct JsonCursor<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonCursor<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            bytes: text.as_bytes(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    /// Read one object key (the text between the quotes, escapes left as
    /// written). The caller has already skipped the whitespace.
    fn read_key(&mut self) -> Result<&'a str, AppError> {
        if self.peek() != Some(b'"') {
            return Err(invalid("the document is not a JSON object"));
        }
        self.pos += 1;
        let start = self.pos;
        let end = self.scan_to_string_end()?;
        Ok(&self.text[start..end])
    }

    /// Advance past a JSON string whose opening quote is at `pos`; answers
    /// the byte offset of its closing quote.
    fn scan_to_string_end(&mut self) -> Result<usize, AppError> {
        loop {
            match self.peek() {
                Some(b'\\') => {
                    // Skip the escape and the escaped character (`\u` leaves
                    // its four hex digits as ordinary characters).
                    self.pos += 2;
                    if self.pos > self.bytes.len() {
                        return Err(invalid("unterminated string"));
                    }
                }
                Some(b'"') => {
                    let end = self.pos;
                    self.pos += 1;
                    return Ok(end);
                }
                Some(_) => self.pos += 1,
                None => return Err(invalid("unterminated string")),
            }
        }
    }

    fn skip_string(&mut self) -> Result<(), AppError> {
        if self.peek() != Some(b'"') {
            return Err(invalid("expected a JSON string"));
        }
        self.pos += 1;
        self.scan_to_string_end().map(|_| ())
    }

    fn skip_value(&mut self) -> Result<(), AppError> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'"') => self.skip_string(),
            Some(b'{' | b'[') => self.skip_container(),
            Some(b'-' | b'0'..=b'9') => self.skip_number(),
            Some(b't') => self.skip_literal(b"true"),
            Some(b'f') => self.skip_literal(b"false"),
            Some(b'n') => self.skip_literal(b"null"),
            _ => Err(invalid("the document is not valid JSON")),
        }
    }

    fn skip_container(&mut self) -> Result<(), AppError> {
        let close = match self.peek() {
            Some(b'{') => b'}',
            Some(b'[') => b']',
            _ => return Err(invalid("the document is not valid JSON")),
        };
        self.pos += 1;
        self.skip_whitespace();
        if self.peek() == Some(close) {
            self.pos += 1;
            return Ok(());
        }
        loop {
            self.skip_value()?;
            self.skip_whitespace();
            match self.peek() {
                Some(b':') => self.pos += 1,
                Some(b',') => self.pos += 1,
                Some(byte) if byte == close => {
                    self.pos += 1;
                    return Ok(());
                }
                _ => return Err(invalid("the document is not valid JSON")),
            }
            self.skip_whitespace();
        }
    }

    fn skip_number(&mut self) -> Result<(), AppError> {
        let start = self.pos;
        while let Some(byte) = self.peek() {
            match byte {
                b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E' => self.pos += 1,
                _ => break,
            }
        }
        if self.pos == start {
            return Err(invalid("the document is not valid JSON"));
        }
        Ok(())
    }

    fn skip_literal(&mut self, literal: &[u8]) -> Result<(), AppError> {
        let end = self.pos + literal.len();
        if self
            .bytes
            .get(self.pos..end)
            .is_some_and(|slice| slice == literal)
        {
            self.pos = end;
            Ok(())
        } else {
            Err(invalid("the document is not valid JSON"))
        }
    }

    /// Read an unsigned integer value (the `format_version` number).
    fn read_unsigned_integer(&mut self) -> Result<u64, AppError> {
        self.skip_whitespace();
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(invalid("format_version is not a number"));
        }
        self.text[start..self.pos]
            .parse::<u64>()
            .map_err(|_| invalid("format_version is not a number"))
    }
}

//! The local store (PLT-17, DATA-01, DATA-11, ADR-0004, ADR-0007).
//!
//! Two halves live here, each behind its own port:
//!
//! * **The SQLite database** ([`SqliteStore`], [`db`]): one file per client
//!   under the data dir (`<data-dir>/statsbiker.db`), schema versioned with
//!   `PRAGMA user_version` and numbered migrations applied in a transaction at
//!   open (Q20, ADR-0007). Migration 1 holds the typed `settings` table; the
//!   settings adapter implements `SettingsPort` (PLT-17, WKT-16, WKT-17).
//!   BE-03 moves the ride record into this same database behind `RideLogPort`.
//! * **The W1 ride file log** ([`FileRideLog`]): one file per ride, one JSON
//!   line per sample, one `sync_data` per batch (DATA-01, DATA-11), still the
//!   canonical ride record until BE-03 replaces it with the database tables.
//!
//! The on-disk format is the adapter's private business: nothing above this
//! crate can name `Record` or the SQL schema, and DATA-12's "serialisable into
//! a documented format" is satisfied by the fact that the only on-disk
//! representation *is* a documented format.

#![forbid(unsafe_code)]

mod db;
mod settings;

pub use db::{DATABASE_FILE_NAME, SqliteStore};

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use sb_domain::{DeviceId, Metric, Millis, RideId, Sample, SourceId, Watt};
use sb_ports::{Committed, Finalised, PortError, RideLogPort};
use serde::{Deserialize, Serialize};

/// The on-disk line. `#[serde(deny_unknown_fields)]` so a schema change is a
/// loud read error, not a silent default (PLT-09).
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    seq: u64,
    at_ms: i64,
    source: SourceRecord,
    #[serde(skip_serializing_if = "Option::is_none")]
    power_w: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cadence_rpm: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    heart_rate_bpm: Option<u8>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceRecord {
    device: String,
    metric: MetricRecord,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum MetricRecord {
    Power,
    Cadence,
    HeartRate,
    Speed,
}

impl From<Metric> for MetricRecord {
    fn from(m: Metric) -> Self {
        match m {
            Metric::Power => MetricRecord::Power,
            Metric::Cadence => MetricRecord::Cadence,
            Metric::HeartRate => MetricRecord::HeartRate,
            Metric::Speed => MetricRecord::Speed,
        }
    }
}

impl From<MetricRecord> for Metric {
    fn from(m: MetricRecord) -> Self {
        match m {
            MetricRecord::Power => Metric::Power,
            MetricRecord::Cadence => Metric::Cadence,
            MetricRecord::HeartRate => Metric::HeartRate,
            MetricRecord::Speed => Metric::Speed,
        }
    }
}

impl From<&Sample> for Record {
    fn from(s: &Sample) -> Self {
        Self {
            seq: s.seq,
            at_ms: s.at.as_millis(),
            source: SourceRecord {
                device: s.source.device.as_str().to_owned(),
                metric: s.source.metric.into(),
            },
            power_w: s.power.map(|w| w.value()),
            cadence_rpm: s.cadence_rpm,
            heart_rate_bpm: s.heart_rate_bpm,
        }
    }
}

impl Record {
    fn into_sample(self) -> Result<Sample, PortError> {
        Ok(Sample {
            seq: self.seq,
            at: Millis::from_millis(self.at_ms),
            source: SourceId::new(DeviceId::new(self.source.device), self.source.metric.into()),
            power: self
                .power_w
                .map(|w| Watt::new(w).map_err(|e| PortError::Disconnected(e.to_string())))
                .transpose()?,
            cadence_rpm: self.cadence_rpm,
            heart_rate_bpm: self.heart_rate_bpm,
        })
    }
}

/// A directory of ride files — the W1 ride log, kept until BE-03 moves the
/// ride record into the [`SqliteStore`] database.
#[derive(Debug, Clone)]
pub struct FileRideLog {
    root: PathBuf,
}

impl FileRideLog {
    /// Creates the directory if needed. The caller passes an application data
    /// path; this adapter has no opinion about where that is.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, PortError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root).map_err(io_error)?;
        Ok(Self { root })
    }

    fn path_for(&self, ride: &RideId) -> PathBuf {
        // Ride ids are minted by us, but a log path must never be able to
        // escape the store: keep only safe characters.
        let safe: String = ride
            .as_str()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.root.join(format!("{safe}.jsonl"))
    }

    /// FNV-1a over the file bytes: a stable content hash for duplicate
    /// detection (DATA-07) and the parity check (PLT-03) without a new
    /// dependency.
    fn content_hash(&self, ride: &RideId) -> Result<String, PortError> {
        let bytes = fs::read(self.path_for(ride)).map_err(io_error)?;
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Ok(format!("fnv1a64:{hash:016x}"))
    }
}

impl RideLogPort for FileRideLog {
    fn append(&mut self, ride: &RideId, batch: &[Sample]) -> Result<Committed, PortError> {
        if batch.is_empty() {
            return Ok(Committed::new(
                ride.clone(),
                self.last_committed(ride)?.unwrap_or(0),
            ));
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path_for(ride))
            .map_err(io_error)?;

        let mut buf = String::new();
        for sample in batch {
            let line = serde_json::to_string(&Record::from(sample))
                .map_err(|e| PortError::Disconnected(format!("encode: {e}")))?;
            buf.push_str(&line);
            buf.push('\n');
        }
        file.write_all(buf.as_bytes()).map_err(io_error)?;
        // One durability point per transaction. Without this the batch is in
        // the page cache and a power cut loses it, which is exactly the second
        // NFR-02 refuses to lose.
        file.sync_data().map_err(io_error)?;

        Ok(Committed::new(
            ride.clone(),
            batch.last().map_or(0, |s| s.seq),
        ))
    }

    fn last_committed(&self, ride: &RideId) -> Result<Option<u64>, PortError> {
        let path = self.path_for(ride);
        if !path.exists() {
            return Ok(None);
        }
        let file = fs::File::open(path).map_err(io_error)?;
        let mut last = None;
        for line in BufReader::new(file).lines() {
            let line = line.map_err(io_error)?;
            if line.trim().is_empty() {
                continue;
            }
            let record: Record = serde_json::from_str(&line)
                .map_err(|e| PortError::Disconnected(format!("corrupt line: {e}")))?;
            last = Some(record.seq);
        }
        Ok(last)
    }

    fn read(&self, ride: &RideId) -> Result<Vec<Sample>, PortError> {
        let path = self.path_for(ride);
        if !path.exists() {
            return Ok(Vec::new());
        }
        let file = fs::File::open(path).map_err(io_error)?;
        let mut out = Vec::new();
        for line in BufReader::new(file).lines() {
            let line = line.map_err(io_error)?;
            if line.trim().is_empty() {
                continue;
            }
            let record: Record = serde_json::from_str(&line)
                .map_err(|e| PortError::Disconnected(format!("corrupt line: {e}")))?;
            out.push(record.into_sample()?);
        }
        Ok(out)
    }

    fn finalise(&mut self, ride: &RideId) -> Result<Finalised, PortError> {
        Ok(Finalised {
            ride: ride.clone(),
            last_seq: self.last_committed(ride)?.unwrap_or(0),
            content_hash: self.content_hash(ride)?,
        })
    }
}

fn io_error(e: std::io::Error) -> PortError {
    PortError::Disconnected(format!("store: {e}"))
}

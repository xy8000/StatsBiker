//! Proves the real file log, not a double: write, reopen, recover, finalise.

use std::path::PathBuf;

use sb_adapter_store::FileRideLog;
use sb_domain::{DeviceId, Metric, Millis, RideId, Sample, SourceId, Watt};
use sb_ports::RideLogPort;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-{tag}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
        ));
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sample(seq: u64) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(seq as i64 * 1_000),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(Watt::new(200 + seq as u16).unwrap()),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
    }
}

#[test]
fn a_batch_survives_reopening_the_store() {
    let dir = TempDir::new("roundtrip");
    let ride = RideId::new("ride-0001").unwrap();

    {
        let mut log = FileRideLog::open(&dir.0).unwrap();
        let committed = log.append(&ride, &[sample(1), sample(2)]).unwrap();
        assert_eq!(committed.last_seq, 2);
        assert_eq!(log.last_committed(&ride).unwrap(), Some(2));
    }

    // A new process would do exactly this: reopen, ask how far the ride got.
    let log = FileRideLog::open(&dir.0).unwrap();
    assert_eq!(log.last_committed(&ride).unwrap(), Some(2));
    let restored = log.read(&ride).unwrap();
    assert_eq!(restored, vec![sample(1), sample(2)]);
}

#[test]
fn appending_continues_the_sequence_and_keeps_one_file() {
    let dir = TempDir::new("append");
    let mut log = FileRideLog::open(&dir.0).unwrap();
    let ride = RideId::new("ride-0002").unwrap();
    log.append(&ride, &[sample(1)]).unwrap();
    log.append(&ride, &[sample(2), sample(3)]).unwrap();
    assert_eq!(log.last_committed(&ride).unwrap(), Some(3));
    let entries: Vec<_> = std::fs::read_dir(&dir.0).unwrap().collect();
    assert_eq!(entries.len(), 1, "one ride, one file");
}

#[test]
fn finalise_is_stable_and_repeatable() {
    let dir = TempDir::new("finalise");
    let mut log = FileRideLog::open(&dir.0).unwrap();
    let ride = RideId::new("ride-0003").unwrap();
    log.append(&ride, &[sample(1)]).unwrap();
    let a = log.finalise(&ride).unwrap();
    let b = log.finalise(&ride).unwrap();
    assert_eq!(a, b, "DATA-02: finalising again returns the same summary");
    assert!(a.content_hash.starts_with("fnv1a64:"));
}

#[test]
fn an_unknown_ride_is_empty_not_an_error() {
    let dir = TempDir::new("empty");
    let log = FileRideLog::open(&dir.0).unwrap();
    let ride = RideId::new("never-written").unwrap();
    assert_eq!(log.last_committed(&ride).unwrap(), None);
    assert!(log.read(&ride).unwrap().is_empty());
}

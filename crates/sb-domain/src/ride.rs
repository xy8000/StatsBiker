//! The ride as an append-only time series (DATA-01, DATA-06, DATA-11).
//!
//! The model can only be appended to, in sequence, with non-decreasing time.
//! There is no update, no delete and no rewrite: a correction is a new record
//! that an adapter stores next to the original, never an edit of the original.

use crate::device::SourceId;
use crate::error::DomainError;
use crate::workout::Watt;

/// Ride-relative time in milliseconds. Ride time is what the athlete sees and
/// what the export carries; wall-clock time lives on the ride header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Millis(i64);

impl Millis {
    pub const ZERO: Millis = Millis(0);

    pub const fn from_millis(ms: i64) -> Self {
        Self(ms)
    }

    pub fn as_millis(self) -> i64 {
        self.0
    }

    pub fn saturating_add(self, ms: i64) -> Self {
        Self(self.0.saturating_add(ms))
    }
}

impl std::fmt::Display for Millis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:.3}s", self.0 as f64 / 1000.0)
    }
}

/// A stable ride identity (DATA-02). The value is minted by the application
/// from a device id and the clock port, so the domain stays free of randomness
/// and of the system clock.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RideId(String);

impl RideId {
    pub fn new(id: impl Into<String>) -> Result<Self, DomainError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(DomainError::EmptyRideId);
        }
        Ok(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for RideId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// One row exactly as the device produced it, for one source (DATA-01: no
/// averaging, no decimation, no resampling).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    /// Monotonic, gapless, starting at 1 for a ride.
    pub seq: u64,
    /// Ride-relative arrival time, from the monotonic clock port.
    pub at: Millis,
    pub source: SourceId,
    pub power: Option<Watt>,
    pub cadence_rpm: Option<u8>,
    pub heart_rate_bpm: Option<u8>,
    /// Whole km/h from a speed-capable sensor (`SourceId(device,
    /// Metric::Speed)`), exactly as the port delivered it (DEV-02, DEV-04,
    /// DATA-01, ADR-0009).
    ///
    /// Recorded raw so a speed reading is a sample with its value and not a
    /// valueless row; surfaced on no v0.1 screen and in no v0.1 average: the
    /// live screen shows power, heart rate, cadence and the two remaining
    /// times (LIVE-01) and the ride detail draws power and heart rate
    /// (DATA-04).
    pub speed_kmh: Option<u16>,
}

/// The append-only log of one ride, in memory. The durable copy is an adapter
/// (ADR-0004); this type owns the invariants both share.
#[derive(Debug, Clone)]
pub struct RideLog {
    ride: RideId,
    samples: Vec<Sample>,
    finalised: bool,
}

impl RideLog {
    pub fn open(ride: RideId) -> Self {
        Self {
            ride,
            samples: Vec::new(),
            finalised: false,
        }
    }

    /// Rebuild the in-memory log of an already recorded ride from its stored
    /// samples (DATA-01, BE-27): a recovered ride that is resumed continues
    /// the same sequence and the same non-decreasing ride time, so the next
    /// append follows the last committed sample instead of starting over.
    /// The stored samples go through [`RideLog::append`], so a corrupt
    /// sequence or a backwards timestamp is refused here, not written later.
    pub fn restore(ride: RideId, samples: &[Sample]) -> Result<Self, DomainError> {
        let mut log = Self::open(ride);
        for sample in samples {
            log.append(sample.clone())?;
        }
        Ok(log)
    }

    pub fn ride(&self) -> &RideId {
        &self.ride
    }

    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// The only mutation the log allows. `seq` must continue the log and time
    /// must not go backwards; both are programming errors, not device errors.
    pub fn append(&mut self, sample: Sample) -> Result<&Sample, DomainError> {
        if self.finalised {
            return Err(DomainError::RideAlreadyFinalised);
        }
        let expected = self.samples.len() as u64 + 1;
        if sample.seq != expected {
            return Err(DomainError::NonMonotonicSequence {
                expected,
                got: sample.seq,
            });
        }
        if let Some(last) = self.samples.last()
            && sample.at < last.at
        {
            return Err(DomainError::TimeWentBackwards {
                previous: last.at.as_millis(),
                got: sample.at.as_millis(),
            });
        }
        self.samples.push(sample);
        Ok(self.samples.last().expect("just pushed"))
    }

    pub fn last_seq(&self) -> u64 {
        self.samples.last().map_or(0, |s| s.seq)
    }

    /// Finalising is idempotent in outcome and terminal in effect (DATA-02:
    /// exactly once, immutable afterwards).
    pub fn finalise(&mut self) -> Result<Committed, DomainError> {
        self.finalised = true;
        Ok(Committed {
            ride: self.ride.clone(),
            last_seq: self.last_seq(),
        })
    }

    pub fn is_finalised(&self) -> bool {
        self.finalised
    }
}

/// Acknowledgement of a durable append. The application treats "returned" as
/// "on disk", which is what makes NFR-02's 1 s budget checkable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Committed {
    pub ride: RideId,
    pub last_seq: u64,
}

impl Committed {
    pub fn new(ride: RideId, last_seq: u64) -> Self {
        Self { ride, last_seq }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{DeviceId, Metric};

    fn sample(seq: u64, ms: i64) -> Sample {
        Sample {
            seq,
            at: Millis::from_millis(ms),
            source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
            power: Some(Watt::new(200).unwrap()),
            cadence_rpm: Some(90),
            heart_rate_bpm: None,
            speed_kmh: None,
        }
    }

    #[test]
    fn appends_in_sequence() {
        let mut log = RideLog::open(RideId::new("r1").unwrap());
        log.append(sample(1, 0)).unwrap();
        log.append(sample(2, 1000)).unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!(log.last_seq(), 2);
    }

    #[test]
    fn refuses_a_skipped_sequence() {
        let mut log = RideLog::open(RideId::new("r1").unwrap());
        log.append(sample(1, 0)).unwrap();
        assert_eq!(
            log.append(sample(3, 1000)).unwrap_err(),
            DomainError::NonMonotonicSequence {
                expected: 2,
                got: 3
            }
        );
    }

    #[test]
    fn refuses_time_travel_and_appends_after_finalise() {
        let mut log = RideLog::open(RideId::new("r1").unwrap());
        log.append(sample(1, 1000)).unwrap();
        assert!(matches!(
            log.append(sample(2, 500)),
            Err(DomainError::TimeWentBackwards { .. })
        ));
        log.finalise().unwrap();
        assert_eq!(
            log.append(sample(2, 2000)).unwrap_err(),
            DomainError::RideAlreadyFinalised
        );
    }

    #[test]
    fn an_empty_ride_id_is_refused() {
        assert_eq!(RideId::new("  ").unwrap_err(), DomainError::EmptyRideId);
    }

    #[test]
    fn a_restored_log_continues_the_stored_sequence_and_refuses_a_gap() {
        let stored = vec![sample(1, 0), sample(2, 1_000), sample(3, 2_000)];
        let mut log = RideLog::restore(RideId::new("r1").unwrap(), &stored).unwrap();
        assert_eq!(log.len(), 3);
        assert_eq!(log.last_seq(), 3);
        log.append(sample(4, 3_000)).unwrap();
        assert_eq!(log.last_seq(), 4);
        assert_eq!(
            RideLog::restore(
                RideId::new("r1").unwrap(),
                &[sample(1, 0), sample(3, 1_000)]
            )
            .unwrap_err(),
            DomainError::NonMonotonicSequence {
                expected: 2,
                got: 3
            },
            "a corrupt stored sequence is refused when the ride is restored"
        );
    }

    /// Ride-relative time reads as seconds with three decimals and a ride id
    /// reads as itself; the clock arithmetic saturates at the i64 bound.
    #[test]
    fn time_and_ride_id_display_as_text() {
        assert_eq!(Millis::ZERO.to_string(), "0.000s");
        assert_eq!(Millis::from_millis(1_500).to_string(), "1.500s");
        assert_eq!(Millis::from_millis(90_000).to_string(), "90.000s");
        assert_eq!(Millis::from_millis(-250).to_string(), "-0.250s");
        assert_eq!(
            Millis::from_millis(i64::MAX).saturating_add(1_000),
            Millis::from_millis(i64::MAX)
        );

        let ride = RideId::new("ride-1").unwrap();
        assert_eq!(ride.to_string(), "ride-1");
        assert_eq!(ride.as_str(), "ride-1");
    }

    /// The log exposes its ride, its samples and its state, and the finalise
    /// acknowledgement names the ride and its last sequence number.
    #[test]
    fn the_log_exposes_its_ride_its_samples_and_its_state() {
        let ride = RideId::new("r1").unwrap();
        let mut log = RideLog::open(ride.clone());
        assert_eq!(log.ride(), &ride);
        assert!(log.is_empty());
        assert!(!log.is_finalised());
        assert!(log.samples().is_empty());
        assert_eq!(log.last_seq(), 0);

        log.append(sample(1, 0)).unwrap();
        log.append(sample(2, 1_000)).unwrap();
        assert!(!log.is_empty());
        assert_eq!(log.len(), 2);
        assert_eq!(log.samples(), &[sample(1, 0), sample(2, 1_000)]);

        let committed = log.finalise().unwrap();
        assert_eq!(committed, Committed::new(ride.clone(), 2));
        assert_eq!(committed.ride, ride);
        assert_eq!(committed.last_seq, 2);
        assert!(log.is_finalised());
    }
}

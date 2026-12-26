//! Domain errors. One enum per crate, `#[non_exhaustive]` so an adapter cannot
//! match on variants that only exist in a later release.

/// A rule of the model was violated. Every variant is a programming error at
/// the call site, never a condition the athlete caused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DomainError {
    #[error("ride id is empty")]
    EmptyRideId,

    #[error("sample sequence {got} does not follow {expected}")]
    NonMonotonicSequence { expected: u64, got: u64 },

    #[error("sample time {got} ms precedes {previous} ms")]
    TimeWentBackwards { previous: i64, got: i64 },

    #[error("a ride cannot be appended to after it was finalised")]
    RideAlreadyFinalised,

    /// The local start stamp of an export file name (BE-38, Q32 = c) has an
    /// hour or minute outside the wall clock.
    #[error("export stamp {0} is outside the wall clock")]
    InvalidExportStamp(String),

    #[error("the ride header names ride {got}, not {expected}")]
    RideHeaderMismatch { expected: String, got: String },

    /// WKT-10, BE-25: the plan about to execute is not the plan that was
    /// previewed. A bug guard, never a condition the athlete caused — the
    /// previewed plan object is the one that starts, so a mismatch means the
    /// flow mutated or re-parsed it behind the preview's back.
    #[error("the plan to execute (checksum {got}) is not the previewed plan (checksum {expected})")]
    PlanChecksumMismatch { expected: String, got: String },

    #[error("target {0} W is outside 0..=2500 W")]
    TargetOutOfRange(u16),

    /// A base FTP outside the `150–400 W` range the athlete may enter
    /// (WKT-16, BE-79; the same bounds [`crate::FTP_MIN_W`] and
    /// [`crate::FTP_MAX_W`] carry to the pre-ride stepper and the settings
    /// screen).
    #[error("FTP {0} W is outside 150..=400 W")]
    FtpOutOfRange(u16),

    #[error("no setpoint target is being enforced")]
    NoActiveTarget,

    #[error("the ride is paused; the target may only change through resume")]
    RidePaused,

    #[error("percent target must be 0..=250 % of FTP")]
    PercentOutOfRange(u16),

    /// A SIM gear step is outside the domain's `0..=9` ten-step range
    /// (WKT-26, operator decision 2026-12-23).
    #[error("SIM gear {0} is outside 0..=9")]
    GearOutOfRange(u16),

    /// A manual ERG target of a free ride is outside the domain's documented
    /// `25..=1500 W` bounds (WKT-26, operator decision 2026-12-20).
    #[error("free-ride target {0} W is outside 25..=1500 W")]
    FreeTargetOutOfRange(u16),

    #[error("workout id is empty")]
    EmptyWorkoutId,

    #[error("repeat count {0} is outside 1..=99")]
    RepeatCountOutOfRange(u16),

    #[error("this template has no repeat group")]
    NoRepeatGroup,

    #[error("a template may declare at most one repeat group")]
    MultipleRepeatGroups,

    #[error("the template has no segments")]
    EmptyTemplate,

    #[error("a segment duration must be greater than zero")]
    ZeroDuration,

    #[error("target cadence {0} rpm is outside the valid 20..=200 rpm band")]
    CadenceOutOfRange(u8),

    #[error("invalid template: {0}")]
    InvalidTemplate(&'static str),

    /// An imported activity cannot be converted into the native ride record
    /// (SYNC-10, DATA-11, BE-82): an empty or padded source activity id, no
    /// device or no sample, a sample with no value, a gap that names no missed
    /// sample. The whole activity is refused, never partly converted.
    #[error("invalid imported activity: {0}")]
    InvalidImportedActivity(String),

    /// An imported structured workout cannot be converted into the native
    /// template model (SYNC-17, BE-85): the source delivered a construct the
    /// model cannot express (a distance-based or target-less step, a non-power
    /// target, a repeat inside a repeat, a second repeat group …). The whole
    /// workout is refused, never flattened or truncated, and the import run
    /// counts it once (WKT-13's count-only wording).
    #[error("invalid imported workout: {0}")]
    InvalidImportedWorkout(String),

    #[error("cadence window {low_rpm}..={high_rpm} rpm is invalid")]
    InvalidCadenceWindow { low_rpm: u8, high_rpm: u8 },

    #[error("a device cannot move from {from} to {to}")]
    IllegalDeviceTransition {
        from: &'static str,
        to: &'static str,
    },

    /// A per-metric source priority names the same device twice or carries an
    /// empty device id (DEV-04, BE-16): an ordering is an order of distinct
    /// devices, never a list with a duplicate.
    #[error("invalid source priority: {0}")]
    InvalidSourcePriority(&'static str),

    /// A calendar date is not a strict `YYYY-MM-DD` date the calendar has
    /// (WKT-20, BE-24).
    #[error("invalid calendar date {0:?} (expected YYYY-MM-DD)")]
    InvalidCalendarDate(String),

    /// A max HR is outside the accepted `1…=255` bpm range (ANA-12, BE-30).
    /// Max HR has no default; zero and over-255 are refused loudly.
    #[error("max HR {0} bpm is outside 1..=255 bpm")]
    MaxHrOutOfRange(u16),

    /// An age for the `220 − age` max-HR estimate is outside `20…=90` years
    /// (ANA-12, BE-30). The requirement names only the formula; outside the
    /// range the estimate is refused rather than silently clamped.
    #[error("age {0} is outside 20..=90 years for an estimated max HR")]
    MaxHrAgeOutOfRange(u8),

    /// The athlete name carries a control character (newline, tab, …): the
    /// rail foot draws the name on one line (operator request 2026-12-20).
    #[error("athlete name contains a control character")]
    AthleteNameControlChar,

    /// The athlete name is longer than the accepted character maximum.
    #[error("athlete name of {length} characters is longer than {max}")]
    AthleteNameTooLong { length: usize, max: usize },

    /// The stored plan snapshot of a ride has no block: an executed plan
    /// always has at least one block (BE-29, WKT-02).
    #[error("the executed plan snapshot has no block")]
    EmptyPlanSnapshot,

    /// A block of the plan snapshot claims a zero duration; every block
    /// executes for a positive time (BE-29, WKT-02).
    #[error("plan snapshot block {0} has zero duration")]
    SnapshotZeroDuration(u32),

    /// The snapshot blocks are not in ordinal order `0..n` (BE-29).
    #[error("plan snapshot block {expected} carries ordinal {got}")]
    SnapshotOrdinalMismatch { expected: u32, got: u32 },

    /// The snapshot's total duration is not the sum of its block durations
    /// (BE-29).
    #[error("plan snapshot total {total_s} s is not the sum of its blocks {sum_s} s")]
    SnapshotDurationMismatch { total_s: u32, sum_s: u32 },

    /// The snapshot's checksum does not name the blocks it carries (BE-29,
    /// WKT-10): a stored plan that no longer hashes to its own checksum is
    /// corrupt, never silently executed.
    #[error("the plan snapshot carries checksum {got} but its blocks hash to {expected}")]
    SnapshotChecksumMismatch { expected: String, got: String },
}

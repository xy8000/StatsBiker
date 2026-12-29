//! Errors the use cases return. One enum for the whole application layer:
//! the shell maps it to an IPC error, a test matches on it, and no adapter
//! error shape escapes unexamined.

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum AppError {
    /// The pairing code is not six ASCII digits (CLU-02): refused before any
    /// connection is attempted.
    #[error("invalid pairing code: {0}")]
    InvalidPairingCode(&'static str),

    /// A cluster operation named a device that is neither nearby, paired nor
    /// refused. Never a silent no-op.
    #[error("no cluster device with id {0}")]
    ClusterPeerNotFound(String),

    #[error(transparent)]
    Port(#[from] sb_ports::PortError),

    #[error(transparent)]
    Domain(#[from] sb_domain::DomainError),

    /// Discovery found nothing. Not an error the athlete sees as a failure:
    /// a ride may start with no device at all (DEV-05).
    #[error("no trainer answered discovery within {0} ms")]
    NoTrainer(u64),

    /// The chooser named a workout that is not in the library.
    #[error("no workout with id {0}")]
    WorkoutNotFound(String),

    /// A three-tap control was used out of order (idle → selected → running).
    #[error("cannot {action} while the session is {state}")]
    WrongSessionState {
        state: &'static str,
        action: &'static str,
    },

    /// `Next` was pressed on the last block; the ride runs forward only.
    #[error("there is no next block")]
    NoNextBlock,

    /// A notice id named by the athlete (a tap on the standing row) is not an
    /// open notice of the running ride.
    #[error("no open notice with id {0}")]
    NoticeNotFound(String),

    /// An action was requested on a notice that does not offer action slots
    /// (NTC-04): a recoverable notice has no actions at all, so no action can
    /// be activated.
    #[error("notice {0} offers no action")]
    NoticeNotActionable(String),

    /// The device registry was asked about a device it holds no entry for
    /// (DEV-05, BE-15): every state move names a registered device.
    #[error("no device with id {0} in the registry")]
    UnknownDevice(sb_domain::DeviceId),

    /// The action belongs to a planned workout: a free ride has no plan, no
    /// target, no scale and no ERG enforcement (WKT-26, BE-22).
    #[error("a free ride has no plan: {0}")]
    FreeRideHasNoPlan(&'static str),

    /// Manual SIM resistance is only available while SIM governs the ride
    /// (WKT-18, WKT-26, #346): in ERG the plan target or the free ride's
    /// manual watt target is in charge.
    #[error("manual resistance is only available in SIM")]
    GearUnavailableInErg,

    /// The manual ERG watt target belongs to a free ride in ERG mode (WKT-26,
    /// operator decision 2026-12-20): a planned ride takes its plan target and
    /// a free ride in SIM sets its manual resistance instead.
    #[error("the free-ride watt target is only available on a free ride in ERG")]
    FreeTargetUnavailable,

    /// A DEV-04 role assignment was refused (#554): the refusal carries the
    /// named reason word of the role-refusal vocabulary — another device
    /// holds control, the control device keeps it while connected, the
    /// device has no Control Point, or it does not measure the metric role
    /// (BE-16).
    #[error("role assignment refused for {device}: {reason}")]
    RoleRefused {
        device: sb_domain::DeviceId,
        reason: sb_domain::RoleRefusal,
    },

    /// DATA-01 (BE-27): the ride a crash or kill left unfinished is still
    /// waiting — the athlete must resume it or start fresh before a new ride
    /// can be created, so a second ride is never opened beside it.
    #[error("an unfinished ride ({0}) is waiting: resume it or start fresh")]
    UnfinishedRide(String),

    /// No ride was left unfinished: there is nothing to resume or to finalise
    /// as a fresh start (BE-27).
    #[error("there is no unfinished ride")]
    NoUnfinishedRide,

    /// A ride-detail read named a ride that is not stored or carries no
    /// finalisation row (DATA-04, BE-35): an unknown and an unfinished ride
    /// get the same non-retryable answer, never a half summary.
    #[error("no finalised ride with id {0}")]
    RideNotFound(String),

    /// A duplicate merge was refused by the use case before reaching the
    /// store (DATA-07, BE-41): the same ride named as primary and duplicate.
    #[error("cannot merge a ride: {reason}")]
    MergeRefused { reason: &'static str },

    /// DATA-09 (BE-42): an explicit delete was refused by the use case before
    /// reaching the store: a ride is deleted only after the explicit
    /// confirmation (Q29 = a, NFR-15).
    #[error("cannot delete the ride: {reason}")]
    DeleteRefused { reason: &'static str },

    /// SYNC-13, Q48 = c (issue 417): a requested remote delete was refused
    /// before any request or write — the destination offers no remote delete
    /// (Strava, Garmin), the ride is not `synced` there with a remote id, or
    /// no usable credential is saved. Non-retryable: the caller's choice or the
    /// ride's state must change first.
    #[error("remote delete unavailable for {destination}: {reason}")]
    RemoteDeleteUnavailable {
        destination: String,
        reason: &'static str,
    },

    /// SYNC-13, Q48 = c (issue 417): the destination answered a failed remote
    /// delete (`authRejected`, `rateLimited` or `failed`). The ride stays local
    /// and `synced` — nothing was deleted — and the athlete may retry.
    #[error("remote delete failed for {destination}: {reason}")]
    RemoteDeleteFailed {
        destination: String,
        reason: &'static str,
    },

    /// The ride-upload switch is off (SYNC-16, D-V4-8, BE-56): the upload use
    /// case reads the switch before any other port call and refuses with this
    /// non-retryable answer — zero upload attempts, nothing rendered, nothing
    /// queued.
    #[error("ride upload is off: turn ride upload on in Settings before uploading")]
    RideUploadOff,

    /// A ride that was merged into a primary (DATA-07, BE-41) is hidden from
    /// history and is not a ride of its own: it is never uploaded separately,
    /// so the destination never receives a second activity for the same
    /// recording (BE-56).
    #[error("ride {ride} was merged into {into} and is not uploaded on its own")]
    RideMerged { ride: String, into: String },

    /// The API key handed to `set_credential` is shorter than the four
    /// characters the credential record keeps as the last four (SYNC-09,
    /// BE-61, D-V4-12). Non-retryable: nothing is written to the keystore or
    /// the store.
    #[error("the API key is too short: at least 4 characters are needed")]
    ApiKeyTooShort,

    /// DATA-10 (BE-73): the backup document carries a `format_version` this
    /// build does not read — in particular one newer than the reader knows.
    /// Non-retryable: the document is not guessed at, not read as the nearest
    /// known version and not rewritten, and nothing is written to the store.
    #[error(
        "backup format version {found} is not supported by this app (it reads format version {supported}) — update the app if the file is newer"
    )]
    BackupFormatUnsupported { found: u32, supported: u32 },

    /// DATA-10 (BE-73): the file is not the documented full-store JSON
    /// document (missing `format_version`, missing `rides`, malformed JSON).
    /// Non-retryable; nothing is written.
    #[error("the backup file is not a readable full-store document: {reason}")]
    BackupDocumentInvalid { reason: &'static str },

    /// DATA-10 (BE-73): the restore command refuses without the operator's
    /// explicit confirmation (NFR-15, the delete pattern). Non-retryable;
    /// nothing is read or written.
    #[error("the restore was not confirmed: nothing was written")]
    RestoreNotConfirmed,

    /// DATA-10 (BE-73): restore is into a fresh instance only, and the open
    /// data directory already holds rides. Non-retryable; nothing is written
    /// and the open store is left untouched.
    #[error(
        "restore is into a fresh instance only: the open data directory already holds {rides} ride(s)"
    )]
    RestoreTargetNotFresh { rides: u32 },

    /// PLT-09 (BE-70, D-V4-13): the schema rollback refuses without the
    /// operator's explicit confirmation (NFR-15, the delete and restore
    /// pattern). Non-retryable; the store is not asked and nothing changes.
    #[error("the schema rollback was not confirmed: nothing was rolled back")]
    SchemaRollbackNotConfirmed,

    /// BE-79 (PLT-21): a setup input the use case refuses before writing —
    /// a max-HR pair that is not a pair, a max-HR source word other than
    /// `measured` / `estimated`. Non-retryable; nothing is written and no
    /// permission or first-run flag changes.
    #[error("setup refused: {reason}")]
    SetupRefused { reason: &'static str },
}

impl AppError {
    /// Whether the shell should offer a retry. Mirrors the port's own rule so
    /// the UI never has to understand `PortError`.
    pub fn is_retryable(&self) -> bool {
        match self {
            AppError::Port(e) => !e.is_permanent(),
            AppError::NoTrainer(_) => true,
            AppError::RemoteDeleteFailed { .. } => true,
            AppError::Domain(_)
            | AppError::WorkoutNotFound(_)
            | AppError::WrongSessionState { .. }
            | AppError::NoNextBlock
            | AppError::NoticeNotFound(_)
            | AppError::NoticeNotActionable(_)
            | AppError::UnknownDevice(_)
            | AppError::RoleRefused { .. }
            | AppError::FreeRideHasNoPlan(_)
            | AppError::GearUnavailableInErg
            | AppError::FreeTargetUnavailable
            | AppError::UnfinishedRide(_)
            | AppError::NoUnfinishedRide
            | AppError::RideNotFound(_)
            | AppError::MergeRefused { .. }
            | AppError::DeleteRefused { .. }
            | AppError::RemoteDeleteUnavailable { .. }
            | AppError::RideUploadOff
            | AppError::RideMerged { .. }
            | AppError::ApiKeyTooShort
            | AppError::BackupFormatUnsupported { .. }
            | AppError::BackupDocumentInvalid { .. }
            | AppError::RestoreNotConfirmed
            | AppError::RestoreTargetNotFresh { .. }
            | AppError::SchemaRollbackNotConfirmed
            | AppError::SetupRefused { .. }
            | AppError::InvalidPairingCode(_)
            | AppError::ClusterPeerNotFound(_) => false,
        }
    }
}

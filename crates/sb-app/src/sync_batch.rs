//! The batch manual sync of a History selection (`sync_rides`, SYNC-08 §6,
//! issue 419 BE) and the `remoteTargets` read (DATA-09, SYNC-13, issue 419).
//!
//! **One command, not a UI loop** (review 2026-12-26): [`sync_rides`] loops
//! over the requested ids in the core, at every outbound destination
//! ([`SyncDestination::ALL`]: Intervals.icu, Strava) whose `ride upload` switch
//! is on. Nothing is uploaded here — the command only queues and resets the
//! backoff, then the shell wakes the `sb-sync` runner, which loads the due
//! rows (N rides must never hold the IPC call).
//!
//! The prelude comes first, before any ride is read:
//!
//! 1. **Switch**: no outbound destination with `ride upload` on means
//!    [`SyncBatchStop::SwitchOff`] — `queued: 0`, nothing queued (SYNC-16).
//! 2. **Credential**: an active destination without a usable credential
//!    (`none`, `rejected`, no key in the keystore) stops the batch with
//!    [`SyncBatchStop::AuthRejected`] — `queued: 0`, nothing queued (SYNC-09).
//!    The key itself is never read into a state row, an audit row or an error.
//!
//! Then each requested ride (duplicates collapse to their first appearance)
//! goes through the pure gate and step rules of `sb-domain`:
//!
//! - unknown, unfinished or **tombstoned** ride → skip `notFound` (a
//!   tombstoned ride is never queued);
//! - merged duplicate → skip `merged`;
//! - per active destination: `localOnly` (no stored state) → queue it (one
//!   queue row, the `queued` state row and one audit row `queue` / `queued`
//!   with actor `manual`); `failed` → [`SyncQueuePort::reset_for_repair`]
//!   plus one audit row `repair` / `queued` with actor `manual` (the repair
//!   path of SYNC-08, without the immediate attempt); `queued`/`uploading` →
//!   left as it is, no second row and no second audit row; `synced` → skip
//!   `alreadySynced`; `conflict` → skip `conflict`.
//!
//! A ride queued at least one destination is counted once in
//! [`SyncRidesOutcome::queued`] (a pending ride counts too — it is queued); a
//! ride queued nowhere is named once in [`SyncRidesOutcome::skipped`] with the
//! skip word of the first active destination in the contract order. The
//! invariant is `queued + skipped.len() == distinct requested ids` whenever
//! no stop was reached.
//!
//! [`remote_targets`] answers the destinations that hold a remote copy of one
//! ride (state `synced` with a non-blank remote id, [`sb_domain::holds_remote_copy`])
//! in the contract order — the words the batch delete dialog offers as
//! `Also delete in …`.

use sb_domain::{
    BatchSyncStep, RideId, SyncBatchSkip, SyncBatchStop, batch_sync_gate, batch_sync_step,
    holds_remote_copy,
};
use sb_ports::{
    HistoryPort, PortError, RideLogPort, SecretPort, SyncCredentialsPort, SyncDestination,
    SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
};

use crate::error::AppError;
use crate::sync_credential::credential_state_for;
use crate::sync_repair::append_repair_audit;
use crate::sync_run::{Prelude, RunCredential, attempt_prelude, enqueue_ride};

/// The ports one batch manual sync works over (SYNC-08 §6, issue 419): the
/// finalisation index, the stored records and merge rows, the switches, the
/// credential records, the keystore and the queue.
pub struct SyncRidesPorts<'a> {
    /// The stored rides and the finalisation index (`RideLogPort`).
    pub log: &'a dyn RideLogPort,
    /// The merge rows (`HistoryPort::merged_sources`, BE-41).
    pub history: &'a dyn HistoryPort,
    /// The four switches per destination: `ride upload` off means nothing is
    /// queued for that destination (SYNC-16).
    pub switches: &'a dyn SyncSwitchesPort,
    /// The stored credential records per destination (SYNC-09).
    pub records: &'a dyn SyncCredentialsPort,
    /// The keystore: whether a saved key is readable.
    pub secrets: &'a dyn SecretPort,
    /// The queue, the per-ride state and the append-only audit log.
    pub queue: &'a mut dyn SyncQueuePort,
}

/// One requested ride the batch sync did not queue (SYNC-08 §6, issue 419):
/// the ride id and the named skip word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncRideSkip {
    /// The ride the caller named.
    pub ride_id: String,
    /// `alreadySynced`, `conflict`, `merged` or `notFound`.
    pub reason: SyncBatchSkip,
}

/// What a batch manual sync did (SYNC-08 §6, issue 419): how many rides are
/// queued after the command, which rides were skipped and why, and whether
/// the batch stopped before evaluating any ride.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncRidesOutcome {
    /// How many requested rides are queued after the command — newly queued,
    /// repaired or already pending — counted once per ride.
    pub queued: u32,
    /// One entry per ride that is queued at no active destination.
    pub skipped: Vec<SyncRideSkip>,
    /// Why the batch stopped instead of queueing: `switchOff` or
    /// `authRejected`; `None` when the batch ran.
    pub stop: Option<SyncBatchStop>,
}

/// The batch manual sync of the History selection (`sync_rides`, SYNC-08 §6,
/// issue 419 BE): queue or repair the selected rides at every outbound
/// destination whose `ride upload` is on, with one audit row per ride and
/// destination with actor `manual`. Nothing is uploaded here. See the module
/// docs for the prelude, the per-ride rules and the outcome invariant.
pub fn sync_rides(
    ports: SyncRidesPorts<'_>,
    ride_ids: &[String],
    now_ms: i64,
) -> Result<SyncRidesOutcome, AppError> {
    let SyncRidesPorts {
        log,
        history,
        switches,
        records,
        secrets,
        queue,
    } = ports;

    // 1. Switch: the active outbound destinations are the ones with
    //    `ride upload` on. None active = switchOff, nothing read per ride.
    let mut active: Vec<SyncDestination> = Vec::with_capacity(SyncDestination::ALL.len());
    for destination in SyncDestination::ALL {
        if switches
            .sync_switches(destination)?
            .is_on(SyncSwitchKind::RideUpload)
        {
            active.push(destination);
        }
    }
    if active.is_empty() {
        return Ok(SyncRidesOutcome {
            stop: Some(SyncBatchStop::SwitchOff),
            ..SyncRidesOutcome::default()
        });
    }

    // 2. Credential prelude of every active destination: no usable credential
    //    stops the whole batch before any ride is read.
    for &destination in &active {
        let view = credential_state_for(destination, records, secrets)?;
        let credential = RunCredential::new(view.state);
        if let Prelude::Stopped(_) = attempt_prelude(destination, switches, secrets, &credential)? {
            return Ok(SyncRidesOutcome {
                stop: Some(SyncBatchStop::AuthRejected),
                ..SyncRidesOutcome::default()
            });
        }
    }

    // 3. Per requested ride: the gate, then one step per active destination.
    let mut outcome = SyncRidesOutcome::default();
    let mut seen: Vec<&str> = Vec::with_capacity(ride_ids.len());
    for raw in ride_ids {
        if seen.contains(&raw.as_str()) {
            continue;
        }
        seen.push(raw.as_str());
        let ride = match RideId::new(raw) {
            Ok(ride) => ride,
            Err(_) => {
                outcome.skipped.push(SyncRideSkip {
                    ride_id: raw.clone(),
                    reason: SyncBatchSkip::NotFound,
                });
                continue;
            }
        };
        let finalised = log.finalisation(&ride)?;
        let record = log.read_record(&ride)?;
        let merged = history.merged_sources(&ride)?.merged_into.is_some();
        let is_finalised = finalised.is_some() && record.is_some();
        if let Some(skip) = batch_sync_gate(is_finalised, merged) {
            outcome.skipped.push(SyncRideSkip {
                ride_id: raw.clone(),
                reason: skip,
            });
            continue;
        }
        let (Some(finalised), Some(record)) = (finalised, record) else {
            // The gate answered `None` only when both are present.
            continue;
        };

        let mut queued_here = false;
        let mut first_skip: Option<SyncBatchSkip> = None;
        for &destination in &active {
            let state = queue
                .ride_state(&ride, destination)?
                .map(|stored| stored.state);
            match batch_sync_step(state) {
                BatchSyncStep::Queue => {
                    enqueue_ride(
                        destination,
                        log,
                        queue,
                        &ride,
                        now_ms,
                        sb_ports::SyncActor::Manual,
                    )?;
                    queued_here = true;
                }
                BatchSyncStep::Repair => {
                    let started_at_ms = i64::try_from(record.header.started_at_epoch_ms)
                        .map_err(|_| {
                            AppError::Port(PortError::Store(
                                "the ride start time is outside the supported epoch-millisecond range"
                                    .to_string(),
                            ))
                        })?;
                    queue.reset_for_repair(
                        &ride,
                        destination,
                        started_at_ms,
                        &finalised.content_hash,
                        now_ms,
                    )?;
                    append_repair_audit(queue, &ride, destination, now_ms)?;
                    queued_here = true;
                }
                BatchSyncStep::Pending => {
                    queued_here = true;
                }
                BatchSyncStep::Skip(reason) => {
                    if first_skip.is_none() {
                        first_skip = Some(reason);
                    }
                }
            }
        }
        if queued_here {
            outcome.queued = outcome.queued.saturating_add(1);
        } else {
            outcome.skipped.push(SyncRideSkip {
                ride_id: raw.clone(),
                reason: first_skip.unwrap_or(SyncBatchSkip::NotFound),
            });
        }
    }
    Ok(outcome)
}

/// The destinations that hold a remote copy of `ride` (DATA-09, SYNC-13, issue
/// 419): the outbound destinations ([`SyncDestination::ALL`]), in the contract
/// order, whose stored state is `synced` with a non-blank remote id
/// ([`sb_domain::holds_remote_copy`]). Read-only: writes nothing and makes no
/// request.
pub fn remote_targets(
    queue: &dyn SyncQueuePort,
    ride: &RideId,
) -> Result<Vec<SyncDestination>, AppError> {
    let mut targets = Vec::new();
    for destination in SyncDestination::ALL {
        let record = queue.ride_state(ride, destination)?;
        let (state, remote_id) = match &record {
            Some(record) => (Some(record.state), record.remote_id.as_deref()),
            None => (None, None),
        };
        if holds_remote_copy(state, remote_id) {
            targets.push(destination);
        }
    }
    Ok(targets)
}

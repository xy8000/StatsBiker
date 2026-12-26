//! The athlete-value sync use case (SYNC-15, NFR-45, BE-84, order 49 of the
//! v0.4 plan).
//!
//! SYNC-15: athlete values — FTP first, the exposed zone boundaries beside it —
//! are synchronised through Intervals.icu **only when the operator enables it
//! in settings**: the direction is per destination, **off by default**
//! (`off` / `download` = `intervals → local` / `twoWay`) and the destination's
//! `metadata` switch gates the whole path (D-V4-8). The rules this module owns:
//!
//! * **A remote value arrives as a proposal — never a write.** The read stores
//!   an [`AthleteValueProposal`] (the value, its source, the instant it was
//!   fetched and the local value it was compared against) and leaves
//!   [`SettingsPort`] untouched: the stored FTP is byte-for-byte the same until
//!   the athlete accepts (NFR-45: 0 silent overwrites).
//! * **Accept is a confirmed FTP write.** [`accept_athlete_value_proposal`]
//!   writes the value through [`crate::settings::Settings::set_ftp`] — the one
//!   WKT-16 path that clears `ftp_is_default` — and names the source and time
//!   of the value the athlete record now holds (`intervals`, the proposal's
//!   `fetched_at_ms`). The session half (the value applying from the next
//!   segment boundary) is `SessionHost::set_ftp`'s, the shell calls it with the
//!   same wattage.
//! * **Decline leaves the stored value untouched.** The proposal stays stored
//!   with the destination's own `updated` instant as its identity, so the same
//!   remote value is not offered again — a changed remote value is.
//! * **Two-way pushes only a locally confirmed FTP.** `download` never pushes.
//!   In `twoWay`, a locally confirmed value that is **newer** than the
//!   destination's value is pushed once per confirmation, and a value that was
//!   never confirmed locally (the 200 W default) is never pushed — it is not a
//!   confirmed value (WKT-16). A remote value that is newer, equal-timestamped
//!   or undated arrives as a proposal instead: the older local never overwrites
//!   it unasked.
//! * **Turning the direction off stops both directions, keeps what was already
//!   imported and deletes nothing.** The run makes zero requests and leaves
//!   the record and the proposal where they are.
//! * **The athlete record names the source and time** of the value it holds
//!   ([`record_local_ftp_confirmation`] and [`accept_athlete_value_proposal`]
//!   write it; [`athlete_value_state`] reads it with the conflict statement).
//! * **A conflict shows both values with their timestamps and which one would
//!   win** — [`sb_domain::compare_athlete_value`] from `sb-domain` is the one
//!   statement of the winner rule; this module does not re-derive it.
//! * **A remote value outside the WKT-16 range (`150–400 W`) is not proposed**:
//!   it could never become a confirmed FTP, and an invalid value presented as
//!   an acceptable proposal would be a lie.
//!
//! The zone boundaries the destination exposes are read and reported
//! ([`ValueSyncReport::zone_boundaries`]); the local power zones are the fixed
//! ANA-11 bands derived from the FTP, so there is no local boundary table to
//! convert them into and this card proposes the FTP only (SYNC-15: "FTP
//! first").
//!
//! No clock is read here: the run takes `now_ms`, and the athlete record's
//! instant is passed in by the caller.

use sb_domain::{
    AthleteValueConflict, AthleteValueDirection, AthleteValueSource, LocalAthleteValue,
    RemoteAthleteValue, Watt, validate_ftp,
};
use sb_ports::{
    AthleteFtpPushOutcome, AthleteFtpPushRequest, AthleteValuePort, AthleteValueProposal,
    AthleteValueReadOutcome, AthleteValueRecord, AthleteValueRequest, PortError, SecretPort,
    SettingsPort, SyncAthleteValuesPort, SyncCredentialsPort, SyncDestination, SyncSwitchesPort,
};

use crate::error::AppError;
use crate::settings::Settings;
use crate::sync_credential::{credential_reference, credential_state_for, mark_rejected_for};

/// The one destination the athlete-value path serves in this slice: SYNC-15
/// names Intervals.icu, whose documented athlete read carries the FTP and the
/// exposed zone boundaries (BE-84).
pub const ATHLETE_VALUE_DESTINATION: SyncDestination = SyncDestination::Intervals;

/// The read model of the athlete-value path for one destination
/// ([`athlete_value_state`]): the direction, the athlete record and the
/// proposal on the table, with the conflict statement when the two values
/// differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AthleteValueState {
    /// The destination the state belongs to.
    pub destination: SyncDestination,
    /// The stored direction (`off` by default).
    pub direction: AthleteValueDirection,
    /// Whether the destination's `metadata` switch is on — the gate of the
    /// whole path (D-V4-8, SYNC-16).
    pub switch_on: bool,
    /// The stored FTP of the athlete settings (the value the app holds).
    pub local_ftp_w: Watt,
    /// The athlete record: the source and time of the value the app holds;
    /// `None` while the store still holds the 200 W default (WKT-16).
    pub record: Option<AthleteValueRecord>,
    /// The proposal the athlete may accept, when one is on the table (a
    /// declined proposal is never offered again).
    pub proposal: Option<AthleteValueProposal>,
    /// Both values with their timestamps and which one would win, when the
    /// remote proposal differs from the stored FTP (SYNC-15, NFR-45).
    pub conflict: Option<AthleteValueConflict>,
}

/// What one athlete-value run did ([`sync_athlete_values`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueSyncOutcome {
    /// The direction is `off`: zero requests, nothing read, nothing written.
    Off,
    /// The destination's `metadata` switch is off: zero requests.
    SwitchOff,
    /// No usable credential is saved (or the keystore is unavailable): zero
    /// requests.
    NoCredential,
    /// The credential is marked `rejected` (a 401/403 stopped the path): zero
    /// requests.
    CredentialRejected,
    /// The destination answered and holds the same FTP the store holds: no
    /// conflict, a stale proposal cleared.
    Unchanged,
    /// A proposal is on the table (newly stored or still waiting for the
    /// athlete's answer). Nothing in the settings changed.
    Proposed,
    /// The same remote value was declined before: the local value stands and
    /// no new proposal is made.
    DeclinedBefore,
    /// `twoWay`: the locally confirmed FTP is the newer value and was pushed.
    Pushed,
    /// `twoWay`: the push was answered with a refusal (`error_text` names
    /// it); nothing was recorded as pushed.
    PushFailed,
    /// `twoWay`: this confirmation was already pushed — no second request.
    AlreadyPushed,
    /// The destination holds no FTP settings for a ride (or a zero): the local
    /// value stays, nothing is proposed, nothing is pushed.
    NoRemoteValue,
    /// The remote value is outside the WKT-16 range (`150–400 W`): it can
    /// never become a confirmed FTP, so it is not proposed.
    OutOfRange,
    /// The destination refused the credential (401/403): the credential record
    /// is marked `rejected` and nothing else changed.
    AuthRejected,
    /// Any other read failure: the local value stays as it was.
    Failed,
}

impl ValueSyncOutcome {
    /// The contract's word for the outcome.
    pub const fn word(self) -> &'static str {
        match self {
            ValueSyncOutcome::Off => "off",
            ValueSyncOutcome::SwitchOff => "switchOff",
            ValueSyncOutcome::NoCredential => "noCredential",
            ValueSyncOutcome::CredentialRejected => "credentialRejected",
            ValueSyncOutcome::Unchanged => "unchanged",
            ValueSyncOutcome::Proposed => "proposed",
            ValueSyncOutcome::DeclinedBefore => "declinedBefore",
            ValueSyncOutcome::Pushed => "pushed",
            ValueSyncOutcome::PushFailed => "pushFailed",
            ValueSyncOutcome::AlreadyPushed => "alreadyPushed",
            ValueSyncOutcome::NoRemoteValue => "noRemoteValue",
            ValueSyncOutcome::OutOfRange => "outOfRange",
            ValueSyncOutcome::AuthRejected => "authRejected",
            ValueSyncOutcome::Failed => "failed",
        }
    }

    /// Whether the run made a request to the destination.
    pub const fn made_a_request(self) -> bool {
        !matches!(
            self,
            ValueSyncOutcome::Off
                | ValueSyncOutcome::SwitchOff
                | ValueSyncOutcome::NoCredential
                | ValueSyncOutcome::CredentialRejected
        )
    }
}

/// What one athlete-value run answers ([`sync_athlete_values`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueSyncReport {
    /// The destination the run looked at.
    pub destination: SyncDestination,
    /// The direction the run read.
    pub direction: AthleteValueDirection,
    /// Whether the destination's `metadata` switch was on.
    pub switch_on: bool,
    /// What the run did.
    pub outcome: ValueSyncOutcome,
    /// The proposal on the table after the run (a declined proposal is not
    /// offered: `None` for a declined one — [`declined_before`] names it).
    pub proposal: Option<AthleteValueProposal>,
    /// The declined proposal identity that kept a proposal from being offered,
    /// when the run answered [`ValueSyncOutcome::DeclinedBefore`].
    pub declined_before: Option<AthleteValueProposal>,
    /// The athlete record after the run (unchanged unless something was
    /// pushed).
    pub record: Option<AthleteValueRecord>,
    /// The remote value the destination answered, when one was read.
    pub remote_ftp_w: Option<Watt>,
    /// The exposed zone boundaries the destination reported, in its own order
    /// (empty when it exposes none).
    pub zone_boundaries: Vec<u32>,
    /// The redacted reason line of a refusal or failure, if any.
    pub error_text: Option<String>,
}

impl ValueSyncReport {
    fn stopped(
        destination: SyncDestination,
        direction: AthleteValueDirection,
        switch_on: bool,
        outcome: ValueSyncOutcome,
    ) -> Self {
        Self {
            destination,
            direction,
            switch_on,
            outcome,
            proposal: None,
            declined_before: None,
            record: None,
            remote_ftp_w: None,
            zone_boundaries: Vec::new(),
            error_text: None,
        }
    }

    /// Whether the remote FTP arrived as a proposal the athlete may accept.
    pub fn has_proposal(&self) -> bool {
        self.proposal.is_some()
    }
}

/// The ports one athlete-value run reads and writes (BE-84, SYNC-15).
pub struct ValueSyncPorts<'a> {
    /// The destination's four-switch row (`metadata` gates the whole path).
    pub switches: &'a dyn SyncSwitchesPort,
    /// The credential record (state, reference, last four — never the key).
    pub records: &'a mut dyn SyncCredentialsPort,
    /// The athlete-value store: direction, athlete record, proposal.
    pub values: &'a mut dyn SyncAthleteValuesPort,
    /// The athlete settings: the stored FTP the remote value is compared
    /// against (and never overwritten by a run).
    pub settings: &'a dyn SettingsPort,
    /// The OS keystore: the key itself.
    pub secrets: &'a dyn SecretPort,
    /// The destination's athlete-value client (the Intervals.icu adapter in
    /// production).
    pub client: &'a dyn AthleteValuePort,
}

/// The pure decision one fetched remote value leads to (SYNC-15, NFR-45).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueDecision {
    /// The remote value equals the stored one: nothing to propose, nothing to
    /// push — a stale proposal is cleared.
    Unchanged,
    /// The remote value differs: it arrives as a proposal (the local value
    /// stays until the athlete confirms it).
    Propose,
    /// The remote value differs but the athlete already declined this exact
    /// remote value (same value, same destination timestamp): no new proposal.
    DeclinedBefore,
    /// `twoWay`: the locally confirmed FTP is the newer value and has not been
    /// pushed yet.
    PushLocal,
    /// `twoWay`: the locally confirmed FTP is the newer value and was already
    /// pushed at this confirmation.
    AlreadyPushed,
    /// The remote value is outside the WKT-16 range (`150–400 W`): it can
    /// never become a confirmed FTP, so it is not proposed.
    OutOfRange,
}

/// Decide what one fetched remote value leads to — the pure rule of SYNC-15
/// and NFR-45, unit-testable with 100 injected conflicts and no I/O.
///
/// * equal FTPs → [`ValueDecision::Unchanged`];
/// * a remote FTP outside the WKT-16 range → [`ValueDecision::OutOfRange`];
/// * `twoWay` with a **locally confirmed** record whose instant is **strictly
///   newer** than the destination's own `updated` instant → the local wins and
///   is pushed ([`ValueDecision::PushLocal`]), once per confirmation
///   ([`ValueDecision::AlreadyPushed`] after that);
/// * every other difference → the remote arrives as a proposal
///   ([`ValueDecision::Propose`]), or [`ValueDecision::DeclinedBefore`] when
///   the stored proposal carries that exact remote identity and was declined.
///
/// A value that was never confirmed locally (the 200 W default, or a record
/// whose source is `intervals`) is **never** pushed: pushing an unconfirmed
/// value would be an unasked write to the destination (WKT-16).
pub fn decide_athlete_value(
    direction: AthleteValueDirection,
    local_ftp_w: Watt,
    record: Option<&AthleteValueRecord>,
    remote_ftp_w: Watt,
    remote_updated_at_ms: Option<i64>,
    stored_proposal: Option<&AthleteValueProposal>,
) -> ValueDecision {
    if remote_ftp_w == local_ftp_w {
        return ValueDecision::Unchanged;
    }
    if validate_ftp(remote_ftp_w.value()).is_err() {
        return ValueDecision::OutOfRange;
    }
    if direction.pushes()
        && let Some(record) = record
        && record.source == AthleteValueSource::Local
        && let Some(remote_at) = remote_updated_at_ms
        && record.at_ms > remote_at
    {
        let already_pushed = record.pushed_ftp_w == Some(local_ftp_w)
            && record
                .pushed_at_ms
                .is_some_and(|pushed_at| pushed_at >= record.at_ms);
        return if already_pushed {
            ValueDecision::AlreadyPushed
        } else {
            ValueDecision::PushLocal
        };
    }
    if let Some(proposal) = stored_proposal
        && proposal.declined
        && proposal.value == remote_ftp_w
        && proposal.remote_updated_at_ms == remote_updated_at_ms
    {
        return ValueDecision::DeclinedBefore;
    }
    ValueDecision::Propose
}

/// The athlete-value state of one destination (SYNC-15, NFR-45): the
/// direction, the athlete record, the proposal on the table and — when the
/// two values differ — the conflict statement (both values, both timestamps,
/// which one would win). Nothing is written and no request is made.
pub fn athlete_value_state(
    switches: &dyn SyncSwitchesPort,
    settings: &dyn SettingsPort,
    values: &dyn SyncAthleteValuesPort,
    destination: SyncDestination,
) -> Result<AthleteValueState, AppError> {
    let direction = values.athlete_value_direction(destination)?;
    let switch_on = switches.sync_switches(destination)?.metadata;
    let stored = settings.load()?;
    let record = values.athlete_value_record(destination)?;
    let stored_proposal = values.athlete_value_proposal(destination)?;
    let proposal = stored_proposal
        .filter(|proposal| !proposal.declined)
        .filter(|proposal| proposal.destination == destination);

    let local = local_value(&stored, record.as_ref());
    let conflict = proposal.as_ref().and_then(|proposal| {
        sb_domain::compare_athlete_value(
            &local,
            &RemoteAthleteValue {
                ftp_w: proposal.value,
                power_zones: Vec::new(),
                updated_at_ms: proposal.remote_updated_at_ms,
            },
        )
    });

    Ok(AthleteValueState {
        destination,
        direction,
        switch_on,
        local_ftp_w: stored.ftp_w,
        record,
        proposal,
        conflict,
    })
}

/// Write the destination's direction (SYNC-15) and answer the stored word.
/// Turning the direction off deletes nothing: the athlete record and the
/// proposal stay where they are, and the next run makes zero requests.
pub fn set_athlete_value_direction(
    values: &mut dyn SyncAthleteValuesPort,
    destination: SyncDestination,
    direction: AthleteValueDirection,
) -> Result<AthleteValueDirection, AppError> {
    Ok(values.set_athlete_value_direction(destination, direction)?)
}

/// Parse a direction word and write it: the shell's contract edge. An unknown
/// word is a loud, permanent [`PortError::Store`] and changes nothing.
pub fn set_athlete_value_direction_by_word(
    values: &mut dyn SyncAthleteValuesPort,
    destination: SyncDestination,
    word: &str,
) -> Result<AthleteValueDirection, AppError> {
    let direction = AthleteValueDirection::parse(word).ok_or_else(|| {
        PortError::Store(format!(
            "unknown athlete value direction {word:?} (expected \"off\", \"download\" or \
             \"twoWay\")"
        ))
    })?;
    set_athlete_value_direction(values, destination, direction)
}

/// Run one athlete-value cycle for `destination` (SYNC-15, NFR-45, BE-84).
///
/// `now_ms` is the run's instant (the proposal's `fetched_at_ms` and the
/// record of a completed push); nothing here reads a clock. The stored FTP in
/// [`SettingsPort`] is **read and never written** by this function — a remote
/// value only ever arrives as a proposal.
pub fn sync_athlete_values(
    ports: &mut ValueSyncPorts<'_>,
    destination: SyncDestination,
    now_ms: i64,
) -> Result<ValueSyncReport, AppError> {
    if destination != ATHLETE_VALUE_DESTINATION {
        return Err(AppError::Port(PortError::Store(format!(
            "athlete values are synchronised through {} only (SYNC-15), not {}",
            ATHLETE_VALUE_DESTINATION.word(),
            destination.word()
        ))));
    }
    let direction = ports.values.athlete_value_direction(destination)?;
    let switch_on = ports.switches.sync_switches(destination)?.metadata;

    // 1. Direction and switch first: off (or the metadata switch off) means
    //    zero requests (SYNC-15, D-V4-8, PLT-11).
    if !direction.reads() {
        return Ok(ValueSyncReport::stopped(
            destination,
            direction,
            switch_on,
            ValueSyncOutcome::Off,
        ));
    }
    if !switch_on {
        return Ok(ValueSyncReport::stopped(
            destination,
            direction,
            switch_on,
            ValueSyncOutcome::SwitchOff,
        ));
    }

    // 2. The credential: its record's state, then the key from the keystore.
    let credential = credential_state_for(destination, ports.records, ports.secrets)?;
    match credential.state {
        sb_domain::SyncCredentialState::None => {
            return Ok(ValueSyncReport::stopped(
                destination,
                direction,
                switch_on,
                ValueSyncOutcome::NoCredential,
            ));
        }
        sb_domain::SyncCredentialState::Rejected => {
            return Ok(ValueSyncReport::stopped(
                destination,
                direction,
                switch_on,
                ValueSyncOutcome::CredentialRejected,
            ));
        }
        sb_domain::SyncCredentialState::Saved => {}
    }
    let key = match ports.secrets.read(&credential_reference(destination)) {
        Ok(Some(key)) => key,
        Ok(None) => {
            return Ok(ValueSyncReport::stopped(
                destination,
                direction,
                switch_on,
                ValueSyncOutcome::NoCredential,
            ));
        }
        Err(PortError::SecretUnavailable) => {
            return Ok(ValueSyncReport::stopped(
                destination,
                direction,
                switch_on,
                ValueSyncOutcome::NoCredential,
            ));
        }
        Err(error) => return Err(AppError::Port(error)),
    };

    // 3. The local side: the stored FTP and the athlete record.
    let stored = ports.settings.load()?;
    let record = ports.values.athlete_value_record(destination)?;

    // 4. The read — the only request of a `download` run.
    let read = ports.client.read_athlete_value(&AthleteValueRequest {
        destination,
        api_key: key.clone(),
    })?;
    match read.outcome {
        AthleteValueReadOutcome::Ok => {}
        AthleteValueReadOutcome::AuthRejected => {
            mark_rejected_for(destination, ports.records)?;
            let mut report = ValueSyncReport::stopped(
                destination,
                direction,
                switch_on,
                ValueSyncOutcome::AuthRejected,
            );
            report.error_text = read.error_text;
            return Ok(report);
        }
        AthleteValueReadOutcome::Failed => {
            let mut report = ValueSyncReport::stopped(
                destination,
                direction,
                switch_on,
                ValueSyncOutcome::Failed,
            );
            report.error_text = read.error_text;
            return Ok(report);
        }
    }
    let Some(remote) = read.value else {
        // The destination exposes no FTP (no ride settings, or a zero): the
        // local value stays and nothing is proposed or pushed.
        return Ok(ValueSyncReport {
            outcome: ValueSyncOutcome::NoRemoteValue,
            record,
            ..ValueSyncReport::stopped(
                destination,
                direction,
                switch_on,
                ValueSyncOutcome::NoRemoteValue,
            )
        });
    };

    // 5. The pure decision, then the one write it allows.
    let stored_proposal = ports.values.athlete_value_proposal(destination)?;
    let decision = decide_athlete_value(
        direction,
        stored.ftp_w,
        record.as_ref(),
        remote.ftp_w,
        remote.updated_at_ms,
        stored_proposal.as_ref(),
    );

    let mut report = ValueSyncReport {
        destination,
        direction,
        switch_on,
        outcome: ValueSyncOutcome::Unchanged,
        proposal: None,
        declined_before: None,
        record: record.clone(),
        remote_ftp_w: Some(remote.ftp_w),
        zone_boundaries: remote.power_zones.clone(),
        error_text: None,
    };

    match decision {
        ValueDecision::Unchanged => {
            // The destination caught up (or always agreed): a stale proposal
            // is no longer a conflict and is dropped.
            if stored_proposal.is_some() {
                ports.values.clear_athlete_value_proposal(destination)?;
            }
            report.outcome = ValueSyncOutcome::Unchanged;
        }
        ValueDecision::OutOfRange => {
            report.outcome = ValueSyncOutcome::OutOfRange;
        }
        ValueDecision::DeclinedBefore => {
            report.outcome = ValueSyncOutcome::DeclinedBefore;
            report.declined_before = stored_proposal;
        }
        ValueDecision::AlreadyPushed => {
            report.outcome = ValueSyncOutcome::AlreadyPushed;
        }
        ValueDecision::Propose => {
            let proposal = match stored_proposal {
                Some(existing)
                    if !existing.declined
                        && existing.value == remote.ftp_w
                        && existing.remote_updated_at_ms == remote.updated_at_ms
                        && existing.current_local == stored.ftp_w
                        && existing.destination == destination =>
                {
                    // The same proposal is still waiting: keep its fetched
                    // instant (the athlete has been looking at it since then).
                    existing
                }
                _ => ports
                    .values
                    .save_athlete_value_proposal(&AthleteValueProposal {
                        destination,
                        value: remote.ftp_w,
                        source: AthleteValueSource::Intervals,
                        fetched_at_ms: now_ms,
                        current_local: stored.ftp_w,
                        remote_updated_at_ms: remote.updated_at_ms,
                        declined: false,
                    })?,
            };
            report.outcome = ValueSyncOutcome::Proposed;
            report.proposal = Some(proposal);
        }
        ValueDecision::PushLocal => {
            let push = ports.client.push_athlete_ftp(&AthleteFtpPushRequest {
                destination,
                ftp_w: stored.ftp_w,
                api_key: key,
            })?;
            match push.outcome {
                AthleteFtpPushOutcome::Pushed => {
                    let updated = ports.values.record_athlete_value_pushed(
                        destination,
                        stored.ftp_w,
                        now_ms,
                    )?;
                    report.record = Some(updated);
                    report.outcome = ValueSyncOutcome::Pushed;
                }
                AthleteFtpPushOutcome::AuthRejected => {
                    mark_rejected_for(destination, ports.records)?;
                    report.error_text = push.error_text;
                    report.outcome = ValueSyncOutcome::AuthRejected;
                }
                AthleteFtpPushOutcome::Failed => {
                    report.error_text = push.error_text;
                    report.outcome = ValueSyncOutcome::PushFailed;
                }
            }
        }
    }
    Ok(report)
}

/// What [`accept_athlete_value_proposal`] wrote (SYNC-15, NFR-45).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptedAthleteValue {
    /// The proposal the athlete accepted.
    pub proposal: AthleteValueProposal,
    /// The athlete record after the confirmed write: the value the app now
    /// holds, its source (`intervals`) and the time it names (the proposal's
    /// `fetched_at_ms`).
    pub record: AthleteValueRecord,
    /// The athlete settings after the confirmed write (the FTP is the
    /// proposal's value, `ftp_is_default` cleared).
    pub settings: sb_ports::AthleteSettings,
}

/// Accept the proposal on the table: **an ordinary confirmed FTP write**
/// through WKT-16's path ([`Settings::set_ftp`], which clears
/// `ftp_is_default`), then the athlete record naming the source (`intervals`)
/// and time of the value, then the proposal is cleared.
///
/// Nothing is written when there is no proposal, when the proposal was already
/// declined, or when the remote value is outside the WKT-16 range — a refused
/// accept leaves the stored FTP, the record and the proposal as they were.
/// Whether the value applies from the next segment boundary is the session
/// half's (`SessionHost::set_ftp`), called by the shell with the same value.
pub fn accept_athlete_value_proposal(
    settings: &mut dyn SettingsPort,
    values: &mut dyn SyncAthleteValuesPort,
    destination: SyncDestination,
) -> Result<AcceptedAthleteValue, AppError> {
    let proposal = values.athlete_value_proposal(destination)?.ok_or_else(|| {
        AppError::Port(PortError::Store(format!(
            "{} has no athlete value proposal to accept",
            destination.word()
        )))
    })?;
    if proposal.declined {
        return Err(AppError::Port(PortError::Store(format!(
            "{}'s athlete value proposal was declined: a declined proposal is never applied \
             (SYNC-15)",
            destination.word()
        ))));
    }
    // The remote value becomes an ordinary confirmed FTP: the same range rule
    // guards it (WKT-16) — a refused value changes nothing.
    validate_ftp(proposal.value.value())?;

    let stored = Settings::new(settings).set_ftp(proposal.value)?;
    let record = values.save_athlete_value_record(
        destination,
        proposal.value,
        AthleteValueSource::Intervals,
        proposal.fetched_at_ms,
    )?;
    values.clear_athlete_value_proposal(destination)?;
    Ok(AcceptedAthleteValue {
        proposal,
        record,
        settings: stored,
    })
}

/// Decline the proposal on the table: the stored FTP, the athlete record and
/// the direction are untouched. The proposal stays stored with its identity
/// and the `declined` flag, so the same remote value is not offered again while
/// the destination still holds it (SYNC-15: "declining it leaves the stored
/// value untouched").
pub fn decline_athlete_value_proposal(
    values: &mut dyn SyncAthleteValuesPort,
    destination: SyncDestination,
) -> Result<AthleteValueProposal, AppError> {
    Ok(values.mark_athlete_value_proposal_declined(destination)?)
}

/// Record a **locally confirmed FTP** in the athlete record (SYNC-15: "the
/// athlete record names the source and time of the value it holds").
///
/// Called by the shell right after a confirmed FTP write (`Settings::set_ftp`,
/// WKT-16) so a `twoWay` run can tell a locally confirmed value from the
/// 200 W default and knows its instant. The athlete settings are not written
/// here — the caller has already written them through the confirmed path.
pub fn record_local_ftp_confirmation(
    values: &mut dyn SyncAthleteValuesPort,
    destination: SyncDestination,
    ftp_w: Watt,
    at_ms: i64,
) -> Result<AthleteValueRecord, AppError> {
    Ok(values.save_athlete_value_record(destination, ftp_w, AthleteValueSource::Local, at_ms)?)
}

/// The local side of the comparison: the stored FTP with the athlete record's
/// source and instant (the 200 W default when no record exists).
fn local_value(
    stored: &sb_ports::AthleteSettings,
    record: Option<&AthleteValueRecord>,
) -> LocalAthleteValue {
    match record {
        Some(record) => LocalAthleteValue {
            ftp_w: stored.ftp_w,
            source: record.source,
            at_ms: Some(record.at_ms),
        },
        None => LocalAthleteValue {
            ftp_w: stored.ftp_w,
            source: AthleteValueSource::Default,
            at_ms: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_testkit::InMemoryAthleteValues;

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn local_record(ftp_w: u16, at_ms: i64) -> AthleteValueRecord {
        AthleteValueRecord {
            destination: SyncDestination::Intervals,
            ftp_w: watts(ftp_w),
            source: AthleteValueSource::Local,
            at_ms,
            pushed_ftp_w: None,
            pushed_at_ms: None,
        }
    }

    #[test]
    fn outcome_words_are_the_contract_literals_and_the_prelude_makes_no_request() {
        assert!(!ValueSyncOutcome::Off.made_a_request());
        assert!(!ValueSyncOutcome::SwitchOff.made_a_request());
        assert!(!ValueSyncOutcome::NoCredential.made_a_request());
        assert!(!ValueSyncOutcome::CredentialRejected.made_a_request());
        assert!(ValueSyncOutcome::Proposed.made_a_request());
        assert!(ValueSyncOutcome::Pushed.made_a_request());
        assert_eq!(ValueSyncOutcome::Off.word(), "off");
        assert_eq!(ValueSyncOutcome::Proposed.word(), "proposed");
        assert_eq!(ValueSyncOutcome::Pushed.word(), "pushed");
        assert_eq!(ValueSyncOutcome::NoRemoteValue.word(), "noRemoteValue");
    }

    #[test]
    fn equal_values_decide_nothing_at_any_direction() {
        for direction in AthleteValueDirection::ALL {
            assert_eq!(
                decide_athlete_value(direction, watts(250), None, watts(250), Some(1), None),
                ValueDecision::Unchanged
            );
        }
    }

    #[test]
    fn download_proposes_and_never_pushes_a_confirmed_value() {
        let record = local_record(250, 5_000);
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::Download,
                watts(250),
                Some(&record),
                watts(270),
                Some(1_000),
                None
            ),
            ValueDecision::Propose,
            "download never pushes, even when the local value is the newer one"
        );
    }

    #[test]
    fn two_way_pushes_a_locally_confirmed_newer_value_once_per_confirmation() {
        let record = local_record(250, 5_000);
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::TwoWay,
                watts(250),
                Some(&record),
                watts(240),
                Some(4_000),
                None
            ),
            ValueDecision::PushLocal,
            "the locally confirmed value is newer and is pushed"
        );
        let pushed = AthleteValueRecord {
            pushed_ftp_w: Some(watts(250)),
            pushed_at_ms: Some(5_500),
            ..record.clone()
        };
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::TwoWay,
                watts(250),
                Some(&pushed),
                watts(240),
                Some(4_000),
                None
            ),
            ValueDecision::AlreadyPushed,
            "the same confirmation is not pushed twice"
        );
        // A new confirmation at the same wattage pushes again.
        let reconfirmed = AthleteValueRecord {
            at_ms: 6_000,
            ..pushed
        };
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::TwoWay,
                watts(250),
                Some(&reconfirmed),
                watts(240),
                Some(4_000),
                None
            ),
            ValueDecision::PushLocal
        );
    }

    #[test]
    fn two_way_never_pushes_an_unconfirmed_or_intervals_sourced_value() {
        // The 200 W default: no record at all.
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::TwoWay,
                watts(200),
                None,
                watts(260),
                Some(1_000),
                None
            ),
            ValueDecision::Propose,
            "the 200 W default is never pushed"
        );
        // A value that came from the destination is not a local confirmation.
        let accepted = AthleteValueRecord {
            source: AthleteValueSource::Intervals,
            ..local_record(265, 9_000)
        };
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::TwoWay,
                watts(265),
                Some(&accepted),
                watts(250),
                Some(1_000),
                None
            ),
            ValueDecision::Propose
        );
    }

    #[test]
    fn two_way_proposes_when_the_remote_is_newer_same_or_undated() {
        let record = local_record(250, 5_000);
        for remote_at in [Some(5_000), Some(6_000), None] {
            assert_eq!(
                decide_athlete_value(
                    AthleteValueDirection::TwoWay,
                    watts(250),
                    Some(&record),
                    watts(270),
                    remote_at,
                    None
                ),
                ValueDecision::Propose,
                "remote {remote_at:?}: never pushed, the remote arrives as a proposal"
            );
        }
    }

    #[test]
    fn a_declined_identity_is_not_proposed_again_but_a_changed_remote_value_is() {
        let declined = AthleteValueProposal {
            destination: SyncDestination::Intervals,
            value: watts(270),
            source: AthleteValueSource::Intervals,
            fetched_at_ms: 1_000,
            current_local: watts(250),
            remote_updated_at_ms: Some(4_000),
            declined: true,
        };
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::Download,
                watts(250),
                None,
                watts(270),
                Some(4_000),
                Some(&declined)
            ),
            ValueDecision::DeclinedBefore
        );
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::Download,
                watts(250),
                None,
                watts(270),
                Some(4_500),
                Some(&declined)
            ),
            ValueDecision::Propose,
            "the destination changed the value: it is offered again"
        );
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::Download,
                watts(250),
                None,
                watts(275),
                Some(4_000),
                Some(&declined)
            ),
            ValueDecision::Propose,
            "a different value is offered again"
        );
    }

    #[test]
    fn a_remote_value_outside_the_confirmed_range_is_not_proposed() {
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::Download,
                watts(250),
                None,
                watts(120),
                Some(1_000),
                None
            ),
            ValueDecision::OutOfRange
        );
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::Download,
                watts(250),
                None,
                watts(450),
                Some(1_000),
                None
            ),
            ValueDecision::OutOfRange
        );
        assert_eq!(
            decide_athlete_value(
                AthleteValueDirection::Download,
                watts(250),
                None,
                watts(150),
                Some(1_000),
                None
            ),
            ValueDecision::Propose,
            "the bounds themselves are valid FTPs"
        );
    }

    #[test]
    fn a_hundred_injected_conflicts_never_decide_a_silent_overwrite() {
        // NFR-45: 100 injected conflicts — remote newer, remote older, equal
        // timestamps, a remote value without a timestamp — and no decision
        // ever writes the local FTP: every one is a proposal (or, with a
        // confirmed newer local in two-way, a push of the LOCAL value).
        let mut proposals = 0;
        for index in 0..100_i64 {
            let local_at = 10_000 + index * 1_000;
            let local_ftp = 200 + (index % 20) as u16;
            let remote_ftp = 200 + ((index + 7) % 20) as u16;
            if local_ftp == remote_ftp {
                continue;
            }
            let remote_at = match index % 4 {
                0 => Some(local_at + 500),
                1 => Some(local_at - 500),
                2 => Some(local_at),
                _ => None,
            };
            let record = local_record(local_ftp, local_at);
            let decision = decide_athlete_value(
                AthleteValueDirection::TwoWay,
                watts(local_ftp),
                Some(&record),
                watts(remote_ftp),
                remote_at,
                None,
            );
            match decision {
                ValueDecision::Propose | ValueDecision::DeclinedBefore => proposals += 1,
                ValueDecision::PushLocal => {
                    assert_eq!(
                        remote_at,
                        Some(local_at - 500),
                        "a push only ever happens when the local is strictly newer"
                    );
                }
                other => panic!("unexpected decision {other:?} for conflict {index}"),
            }
            assert!(
                !matches!(decision, ValueDecision::Unchanged),
                "a differing conflict is never unchanged"
            );
        }
        assert!(proposals >= 70, "proposals: {proposals}");
    }

    #[test]
    fn the_direction_is_off_by_default_and_turning_it_off_keeps_the_data() {
        let mut values = InMemoryAthleteValues::new();
        assert_eq!(
            values
                .athlete_value_direction(SyncDestination::Intervals)
                .unwrap(),
            AthleteValueDirection::Off
        );
        set_athlete_value_direction(
            &mut values,
            SyncDestination::Intervals,
            AthleteValueDirection::Download,
        )
        .unwrap();
        record_local_ftp_confirmation(&mut values, SyncDestination::Intervals, watts(250), 1_000)
            .unwrap();
        set_athlete_value_direction(
            &mut values,
            SyncDestination::Intervals,
            AthleteValueDirection::Off,
        )
        .unwrap();
        assert_eq!(
            values
                .athlete_value_direction(SyncDestination::Intervals)
                .unwrap(),
            AthleteValueDirection::Off
        );
        assert_eq!(
            values
                .athlete_value_record(SyncDestination::Intervals)
                .unwrap()
                .expect("the record stays")
                .ftp_w,
            watts(250)
        );
    }

    #[test]
    fn an_unknown_direction_word_is_a_loud_store_error() {
        let mut values = InMemoryAthleteValues::new();
        let error =
            set_athlete_value_direction_by_word(&mut values, SyncDestination::Intervals, "both")
                .expect_err("unknown direction word");
        assert!(
            matches!(error, AppError::Port(PortError::Store(_))),
            "{error:?}"
        );
        assert_eq!(
            values
                .athlete_value_direction(SyncDestination::Intervals)
                .unwrap(),
            AthleteValueDirection::Off,
            "a refused word changes nothing"
        );
        set_athlete_value_direction_by_word(&mut values, SyncDestination::Intervals, "twoWay")
            .unwrap();
    }

    #[test]
    fn a_declined_proposal_cannot_be_accepted() {
        let mut values = InMemoryAthleteValues::new();
        let mut settings = sb_testkit::InMemorySettings::new();
        values
            .save_athlete_value_proposal(&AthleteValueProposal {
                destination: SyncDestination::Intervals,
                value: watts(270),
                source: AthleteValueSource::Intervals,
                fetched_at_ms: 1_000,
                current_local: watts(200),
                remote_updated_at_ms: Some(900),
                declined: false,
            })
            .unwrap();
        decline_athlete_value_proposal(&mut values, SyncDestination::Intervals).unwrap();
        let error =
            accept_athlete_value_proposal(&mut settings, &mut values, SyncDestination::Intervals)
                .expect_err("a declined proposal is never applied");
        assert!(
            matches!(error, AppError::Port(PortError::Store(_))),
            "{error:?}"
        );
        assert_eq!(settings.load().unwrap().ftp_w, watts(200));
        assert!(settings.load().unwrap().ftp_is_default);
    }

    #[test]
    fn accepting_writes_the_confirmed_ftp_and_names_the_source_and_time() {
        let mut values = InMemoryAthleteValues::new();
        let mut settings = sb_testkit::InMemorySettings::new();
        values
            .save_athlete_value_proposal(&AthleteValueProposal {
                destination: SyncDestination::Intervals,
                value: watts(270),
                source: AthleteValueSource::Intervals,
                fetched_at_ms: 4_000,
                current_local: watts(200),
                remote_updated_at_ms: Some(3_500),
                declined: false,
            })
            .unwrap();

        let accepted =
            accept_athlete_value_proposal(&mut settings, &mut values, SyncDestination::Intervals)
                .unwrap();

        assert_eq!(accepted.proposal.value, watts(270));
        assert_eq!(accepted.settings.ftp_w, watts(270));
        assert!(
            !accepted.settings.ftp_is_default,
            "a confirmed value is not a default"
        );
        assert_eq!(accepted.record.source, AthleteValueSource::Intervals);
        assert_eq!(
            accepted.record.at_ms, 4_000,
            "the value names the fetch instant"
        );
        assert_eq!(accepted.record.ftp_w, watts(270));
        assert_eq!(
            values
                .athlete_value_proposal(SyncDestination::Intervals)
                .unwrap(),
            None,
            "the proposal is cleared once it is applied"
        );
    }

    #[test]
    fn accepting_a_proposal_without_one_is_a_loud_error() {
        let mut values = InMemoryAthleteValues::new();
        let mut settings = sb_testkit::InMemorySettings::new();
        let error =
            accept_athlete_value_proposal(&mut settings, &mut values, SyncDestination::Intervals)
                .expect_err("nothing to accept");
        assert!(
            matches!(error, AppError::Port(PortError::Store(_))),
            "{error:?}"
        );
        assert_eq!(settings.load().unwrap().ftp_w, watts(200));
    }
}

//! Short-ride end decision (SYNC-18)

use crate::{SessionStateDto, SummaryDto};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the explicit `End workout` action answers (SYNC-18, operator decision
/// 2026-12-29): the core decides from the ride's wall clock whether the
/// athlete first chooses `discard` or `save`, or the ride finishes straight
/// away. The UI renders the dialog and sends the chosen action, never a
/// duration.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "outcome", rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum EndWorkoutDto {
    /// The ride reached five minutes of wall clock (or no decision is due):
    /// today's finish path finalised it once (DATA-02) and the summary is the
    /// answer.
    Finished { summary: Box<SummaryDto> },
    /// The ride is strictly under five minutes of wall clock, pauses
    /// included: nothing is finalised yet — the athlete answers
    /// `resolve_end_decision` with `discard` or `save`.
    DecisionRequired,
}

/// The athlete's answer to the SYNC-18 end dialog: `discard` drops the ride
/// with no trace, `save` finalises it like any other ride.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum EndDecisionDto {
    /// Drop the ride at once: not finalised, not stored, no history entry, no
    /// sync queue or audit row, no tombstone.
    Discard,
    /// Finalise the ride once (DATA-02), enqueue it per SYNC-16 and open the
    /// summary — today's finish path.
    Save,
}

/// The answer to the athlete's end decision (SYNC-18).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "outcome", rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum EndDecisionAnswerDto {
    /// `save`: the ride was finalised once (DATA-02) and enqueued for every
    /// destination whose `ride upload` switch is on (SYNC-16); the summary is
    /// the answer.
    Saved { summary: Box<SummaryDto> },
    /// `discard`: the ride left no trace and the session is back at `Idle`
    /// with no `last_finished` ride (`session` is that idle snapshot).
    Discarded { session: Box<SessionStateDto> },
}

// --- Post-ride summary: stats, zones, intervals, graph, devices, sync (RC-03) --

//! Interval signals (WKT-21, NTC-03): the countdown, boundary and workout-end
//! prompts of a running ride, each raised exactly once.
//!
//! The live read model (BE-04) feeds [`SignalTracker::observe`] on every poll
//! with the interval in execution and its remaining time. Every raised
//! [`RideSignal`] carries a ride-unique, stable `id` so the UI can consume it
//! exactly once, and the countdown signals carry their timing: `countdownMs`
//! is the span from the signal to the interval boundary and
//! `beepIntervalMs` the spacing of the four short beeps of `countdownStart`.
//! The UI therefore owns neither a signal identity nor a 1 s beep constant.
//!
//! WKT-21's two patterns:
//! - an interval of 16 s or more gets four short beeps at 1 s spacing over its
//!   last 4 s (`countdownStart`) and the long boundary beep exactly on the
//!   boundary (`intervalBoundary`, or `workoutEnd` on the final interval);
//! - an interval of 15 s or less gets `bip` at its start
//!   (`shortCountdownStart`) and the long boundary beep at its end.
//!
//! Prompts are suppressed while paused and through the 5 s resume lead-in
//! (LIVE-12): suppressed observations raise nothing and leave the interval's
//! once-only flags untouched, so a frozen clock never loses or duplicates a
//! signal. A `work`-phase notice raises no tone signal (NTC-03); the
//! `noticeTone` helper only mints one for a warm-up notice with its `tone`
//! flag set.

use std::collections::HashSet;

use sb_domain::Plan;

/// The nominal length of the long-interval countdown: the four short beeps
/// occupy the last four seconds before the boundary, 1 s apart.
pub const COUNTDOWN_MS: u32 = 4_000;
/// The spacing between the four short beeps of a `countdownStart`.
pub const BEEP_INTERVAL_MS: u32 = 1_000;
/// WKT-21: an interval of 15 s or less gets the short `bip, beeeep` pattern.
pub const SHORT_INTERVAL_MAX_S: u32 = 15;

/// The signal kinds of the IPC contract (`SignalDto.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignalKind {
    CountdownStart,
    ShortCountdownStart,
    IntervalBoundary,
    WorkoutEnd,
    NoticeTone,
}

impl SignalKind {
    /// The lower-case word the UI receives (RC-02).
    pub fn as_str(self) -> &'static str {
        match self {
            SignalKind::CountdownStart => "countdownStart",
            SignalKind::ShortCountdownStart => "shortCountdownStart",
            SignalKind::IntervalBoundary => "intervalBoundary",
            SignalKind::WorkoutEnd => "workoutEnd",
            SignalKind::NoticeTone => "noticeTone",
        }
    }
}

/// One signal the core raised, before it becomes a `SignalDto` in `sb-ipc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideSignal {
    /// Stable and unique within the ride (`<kind>-<counter>`), consumed once.
    pub id: String,
    pub kind: SignalKind,
    /// The interval the signal belongs to; `None` for `workoutEnd`.
    pub block_index: Option<usize>,
    /// The notice of a `noticeTone`; `None` for every other kind.
    pub notice_id: Option<String>,
    /// Milliseconds from a countdown signal to the interval boundary
    /// (`countdownStart` and `shortCountdownStart` only).
    pub countdown_ms: Option<u32>,
    /// Spacing of the short beeps of a `countdownStart`, in milliseconds.
    pub beep_interval_ms: Option<u32>,
}

/// What the tracker sees on one poll: the interval in execution, its full
/// duration, its remaining time, whether it is the final interval, and whether
/// prompts are currently suppressed (paused / resume lead-in).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignalTick {
    pub block_index: usize,
    pub duration_s: u32,
    pub remaining_ms: i64,
    pub is_last_block: bool,
    pub suppressed: bool,
}

#[derive(Debug)]
struct ActiveBlock {
    block_index: usize,
    is_last_block: bool,
    countdown_fired: bool,
    boundary_fired: bool,
}

/// Raises WKT-21's signals once per interval on the ride clock.
#[derive(Debug, Default)]
pub struct SignalTracker {
    next_seq: u64,
    active: Option<ActiveBlock>,
    toned_notices: HashSet<String>,
}

impl SignalTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Observe the running interval at the current ride time and return the
    /// signals that became due on this poll, in order.
    pub fn observe(&mut self, tick: SignalTick) -> Vec<RideSignal> {
        // Paused and lead-in: prompts are suppressed and the frozen clock
        // cannot cross a threshold. Leave the once-only flags alone.
        if tick.suppressed {
            return Vec::new();
        }

        let mut out = Vec::new();
        let changed = match &self.active {
            Some(active) => active.block_index != tick.block_index,
            None => true,
        };
        if changed {
            // A natural interval transition is seen as a new block index: close
            // the interval we were watching with its boundary beep if the
            // caller had not reported the boundary yet. `skip_block` clears
            // `active` first for a manual `Next`, which must not sound one.
            if let Some(previous) = self.active.take() {
                if !previous.boundary_fired {
                    let kind = if previous.is_last_block {
                        SignalKind::WorkoutEnd
                    } else {
                        SignalKind::IntervalBoundary
                    };
                    let block_index = if kind == SignalKind::WorkoutEnd {
                        None
                    } else {
                        Some(previous.block_index)
                    };
                    let signal = self.mint(kind, block_index, None, None, None);
                    out.push(signal);
                }
            }
            let mut active = ActiveBlock {
                block_index: tick.block_index,
                is_last_block: tick.is_last_block,
                countdown_fired: false,
                boundary_fired: false,
            };
            // A short interval gets its `bip` at the start of the interval:
            // the two-beep pattern is the whole interval, not just its end.
            if tick.duration_s > 0 && tick.duration_s <= SHORT_INTERVAL_MAX_S {
                active.countdown_fired = true;
                let signal = self.mint(
                    SignalKind::ShortCountdownStart,
                    Some(tick.block_index),
                    None,
                    Some(tick.duration_s * 1_000),
                    None,
                );
                out.push(signal);
            }
            self.active = Some(active);
        }

        let (countdown_due, boundary_due) = {
            let active = self
                .active
                .as_mut()
                .expect("active block was started above");
            // Long intervals: the four-beep countdown starts when the interval
            // enters its last four seconds. The threshold is crossed once; the
            // exact poll may sit a few milliseconds past it.
            let mut countdown_due = false;
            if tick.duration_s > SHORT_INTERVAL_MAX_S
                && !active.countdown_fired
                && tick.remaining_ms > 0
                && tick.remaining_ms <= i64::from(COUNTDOWN_MS)
            {
                active.countdown_fired = true;
                countdown_due = true;
            }

            // The long beep lands on the boundary itself, exactly once. The
            // final interval's boundary is the workout end (`workoutEnd`);
            // every other interval closes with `intervalBoundary`.
            let mut boundary_due = false;
            if !active.boundary_fired && tick.remaining_ms <= 0 {
                active.boundary_fired = true;
                boundary_due = true;
            }
            (countdown_due, boundary_due)
        };

        if countdown_due {
            out.push(self.mint(
                SignalKind::CountdownStart,
                Some(tick.block_index),
                None,
                Some(COUNTDOWN_MS),
                Some(BEEP_INTERVAL_MS),
            ));
        }
        if boundary_due {
            let kind = if tick.is_last_block {
                SignalKind::WorkoutEnd
            } else {
                SignalKind::IntervalBoundary
            };
            let block_index = if kind == SignalKind::WorkoutEnd {
                None
            } else {
                Some(tick.block_index)
            };
            out.push(self.mint(kind, block_index, None, None, None));
        }

        out
    }

    /// The athlete skipped the current interval with `Next` (WKT-12): forget
    /// it without a boundary beep and start the next interval cleanly.
    pub fn skip_block(&mut self) {
        self.active = None;
    }

    /// NTC-03: a warm-up notice with audio enabled raises one `noticeTone`
    /// linked by `noticeId`; a `work`-phase notice raises no tone signal.
    /// A repeated call for the same notice id never mints a second signal.
    pub fn notice_tone(
        &mut self,
        notice_id: &str,
        block_index: Option<usize>,
        phase: &str,
        tone: bool,
    ) -> Option<RideSignal> {
        if phase != "warmup" || !tone {
            return None;
        }
        if !self.toned_notices.insert(notice_id.to_owned()) {
            return None;
        }
        Some(self.mint(
            SignalKind::NoticeTone,
            block_index,
            Some(notice_id.to_owned()),
            None,
            None,
        ))
    }

    fn mint(
        &mut self,
        kind: SignalKind,
        block_index: Option<usize>,
        notice_id: Option<String>,
        countdown_ms: Option<u32>,
        beep_interval_ms: Option<u32>,
    ) -> RideSignal {
        self.next_seq += 1;
        RideSignal {
            id: format!("{}-{}", kind.as_str(), self.next_seq),
            kind,
            block_index,
            notice_id,
            countdown_ms,
            beep_interval_ms,
        }
    }
}

/// Convenience for the live read model: run one tick of the tracker for the
/// current plan block. `block_remaining_ms` is the domain clock's remaining
/// time in the interval.
pub fn observe_plan_block(
    tracker: &mut SignalTracker,
    plan: &Plan,
    block_index: usize,
    block_remaining_ms: i64,
    suppressed: bool,
) -> Vec<RideSignal> {
    let Some(block) = plan.block(block_index) else {
        return Vec::new();
    };
    tracker.observe(SignalTick {
        block_index,
        duration_s: block.duration_s,
        remaining_ms: block_remaining_ms,
        is_last_block: block_index + 1 >= plan.len(),
        suppressed,
    })
}

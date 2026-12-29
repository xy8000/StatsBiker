//! ERG fault detection and automatic resolution (ERG-01, ERG-02, ERG-03;
//! requirements §9.3, §9.4, §9.8).
//!
//! Two pure rules decide that an ERG target was not taken over:
//!
//! * **D1 — steady deviation**: after the 6 s settling window, the median of
//!   the measured power over a rolling 5 s window differs from the target by
//!   more than `B = max(10 W, 5 % of target)`, with cadence inside the
//!   configured cadence window for at least 80 % of that window;
//! * **D2 — accepted write, no response**: a write that changed the target by
//!   at least 15 W is evaluated 10 s after its acknowledgement; when the
//!   median power over the last 5 s differs from the median over the 5 s
//!   before the write by less than 5 W, the trainer said yes and did nothing.
//!
//! D2 is evaluated first for a target change: D1 waits until the D2 probe has
//! decided. Neither rule fires while the target is settling, the ride is
//! paused, the mode is SIM, the target is 0 W, the power source is stale, the
//! device is not ready, or cadence sits below the low bound of the window.
//!
//! A detected fault stays open until it clears with hysteresis (5 s back
//! inside the band) or is resolved automatically (ERG-03, §9.8): control
//! restored and the target re-applied within 2 s, then measured power inside
//! the band for 5 s. Resolution does not resume a paused ride or switch a
//! diverted ride back to ERG — those are directions of the athlete, not of
//! the fault path.
//!
//! The module is clock-free and I/O-free: callers pass ride-relative
//! [`Millis`], the samples the pump delivered and a [`FaultContext`].

use crate::execution::CadenceWindow;
use crate::mode::ControlMode;
use crate::ride::Millis;
use crate::setpoint::{Fault, FaultClass};
use crate::workout::Watt;

/// §9.2: the settling window after a target write (6 s).
pub const SETTLING_MS: i64 = 6_000;

/// §9.3: the rolling detection window (5 s of 1 Hz samples).
pub const WINDOW_MS: i64 = 5_000;

/// §9.3 D2: evaluation point after an acknowledged target change (10 s).
pub const NO_RESPONSE_AFTER_MS: i64 = 10_000;

/// §9.3 D2: the write must change the target by at least this much.
pub const NO_RESPONSE_MIN_CHANGE_W: u16 = 15;

/// §9.3 D2: "within 5 W" — a shift strictly smaller than this is no response.
pub const NO_RESPONSE_MAX_SHIFT_W: u16 = 5;

/// §9.3: a fault clears only after 5 s back inside the band.
pub const HYSTERESIS_MS: i64 = 5_000;

/// §9.8 step 4: measured power stays inside the band for 5 s.
pub const IN_BAND_CONFIRM_MS: i64 = 5_000;

/// §9.8 steps 2–3: control re-acquired and target re-applied within 2 s.
pub const AUTO_ACK_DEADLINE_MS: i64 = 2_000;

/// §9.3 D1: cadence inside the window for at least 80 % of the window.
pub const MIN_CADENCE_INSIDE_PERCENT: u8 = 80;

/// Samples older than this are irrelevant to any rule and are dropped.
const HISTORY_MS: i64 = 20_000;

/// The tolerance band `B = max(10 W, 5 % of target)`, evaluated with exact
/// integer arithmetic: `20 * |measured - target| > max(200, target)`.
///
/// For a 200 W target `B` is 10 W, so 210 W is inside and 211 W is outside;
/// for a 400 W target `B` is 20 W, so 420 W is inside and 421 W is outside.
pub fn outside_band(measured: Watt, target: Watt) -> bool {
    let diff = (i64::from(measured.value()) - i64::from(target.value())).unsigned_abs();
    diff * 20 > (target.value() as u64).max(200)
}

/// Whether `measured` sits inside the tolerance band of `target`.
pub fn inside_band(measured: Watt, target: Watt) -> bool {
    !outside_band(measured, target)
}

/// One 1 Hz power reading fed to the detector, with the cadence the same
/// sample carried (DEV-04's resolved power source).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerSample {
    pub at: Millis,
    pub power: Watt,
    pub cadence_rpm: Option<u8>,
}

/// The non-sample inputs of one evaluation: the mode, pause state, device
/// readiness, staleness of the resolved power source and the cadence window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaultContext {
    pub mode: ControlMode,
    pub paused: bool,
    pub device_ready: bool,
    pub source_stale: bool,
    pub cadence_window: CadenceWindow,
}

/// How an open fault was closed automatically (§9.8): a retry that was applied
/// and held (ERG-01), or restoration of the control sequence (ERG-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolutionBy {
    Retry,
    System,
}

/// A fault decision, clearing or automatic resolution, in ride order (ERG-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultEvent {
    Detected {
        at: Millis,
        fault: Fault,
        class: FaultClass,
        target: Watt,
        measured_w: Option<Watt>,
    },
    Cleared {
        at: Millis,
        fault: Fault,
    },
    Resolved {
        at: Millis,
        fault: Fault,
        by: ResolutionBy,
    },
}

/// A rule fired: what, when, against which target and what was measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaultDetection {
    pub at: Millis,
    pub fault: Fault,
    pub class: FaultClass,
    pub target: Watt,
    pub measured_w: Option<Watt>,
}

/// An open fault closed by the automatic path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaultResolution {
    pub at: Millis,
    pub fault: Fault,
    pub by: ResolutionBy,
}

/// What one evaluation decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FaultUpdate {
    /// The settling window ended with measured power inside the band.
    pub settled_in_band: bool,
    /// A detection rule fired (new fault or a retry that was not taken over).
    pub fault: Option<FaultDetection>,
    /// The open fault's condition cleared after 5 s inside the band.
    pub cleared: Option<Fault>,
    /// An open fault resolved automatically.
    pub resolved: Option<FaultResolution>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NoResponseProbe {
    /// Twice the median watts over the 5 s before the write (exact, avoids
    /// rounding a 4-sample median before the 5 W comparison).
    baseline2: i64,
    evaluate_at: Millis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OpenFault {
    fault: Fault,
    since: Millis,
    inside_since: Option<Millis>,
    /// Set while waiting for a re-applied target to settle before deciding
    /// again that the retry was not taken over.
    reapplied_at: Option<Millis>,
    repeat_probe: Option<NoResponseProbe>,
    control_lost: bool,
    ready_at: Option<Millis>,
    reapplied_by: Option<ResolutionBy>,
    res_in_band_since: Option<Millis>,
}

/// Track whether the device still holds control: a lost link clears the
/// re-application and in-band timers, the first ready sample records
/// `ready_at`.
fn track_control_state(open: &mut OpenFault, ctx: &FaultContext, at: Millis) {
    if !ctx.device_ready {
        open.control_lost = true;
        open.ready_at = None;
        open.reapplied_at = None;
        open.res_in_band_since = None;
    } else if open.control_lost && open.ready_at.is_none() {
        open.ready_at = Some(at);
    }
}

/// Whether a re-applied target has settled and the ERG context allows deciding
/// again.
fn retry_settled(open: &OpenFault, ctx: &FaultContext, target: Watt, at: Millis) -> bool {
    let Some(reapplied) = open.reapplied_at else {
        return false;
    };
    if at.as_millis() - reapplied.as_millis() < SETTLING_MS {
        return false;
    }
    ctx.mode == ControlMode::Erg
        && ctx.device_ready
        && !ctx.paused
        && !ctx.source_stale
        && target.value() > 0
}

/// The pure fault detector and automatic-resolution tracker of one ride.
#[derive(Debug, Clone, Default)]
pub struct FaultMonitor {
    target: Option<Watt>,
    written_at: Option<Millis>,
    samples: Vec<PowerSample>,
    probe: Option<NoResponseProbe>,
    open: Option<OpenFault>,
    events: Vec<FaultEvent>,
}

impl FaultMonitor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every detection, clearing and resolution of the ride, oldest first.
    pub fn events(&self) -> &[FaultEvent] {
        &self.events
    }

    /// The fault whose condition is still open, if any.
    pub fn open_fault(&self) -> Option<Fault> {
        self.open.map(|open| open.fault)
    }

    /// The target the monitor believes is enforced (last acknowledged write).
    pub fn target(&self) -> Option<Watt> {
        self.target
    }

    /// A new target write is being commanded (a block boundary, a scale step,
    /// `Next`, resume). A pending fault of the previous target is closed; the
    /// target itself changes when the write is acknowledged.
    pub fn on_target_command(&mut self, at: Millis, _target: Watt) {
        self.on_mode_switch(at);
    }

    /// A mode switch ends the fault of the target the ride was enforcing
    /// (operator answer 2026-12-27): the open fault is closed as cleared at
    /// `at` and a running no-response probe is dropped — a switch is a fresh
    /// start, not a retry of the old target. The target itself changes with
    /// the next acknowledged write.
    pub fn on_mode_switch(&mut self, at: Millis) {
        self.probe = None;
        if let Some(open) = self.open.take() {
            self.events.push(FaultEvent::Cleared {
                at,
                fault: open.fault,
            });
        }
    }

    /// A write was acknowledged by the trainer. The target change arms the D2
    /// probe (when it moved by at least 15 W) and restarts the settling window;
    /// a re-application while a fault is open also starts the resolution
    /// sequence of §9.8.
    pub fn on_target_acknowledged(&mut self, at: Millis, target: Watt) {
        let previous = self.target;
        let baseline2 = self.window_median2_before(at);
        self.written_at = Some(at);
        if let Some(mut open) = self.open {
            self.target = Some(target);
            open.settle_for(at);
            open.reapplied_at = Some(at);
            open.reapplied_by = Some(if open.control_lost {
                if let Some(ready) = open.ready_at {
                    let delta = at.as_millis() - ready.as_millis();
                    if delta > AUTO_ACK_DEADLINE_MS {
                        // Step 3 budget missed: restart the restoration clock.
                        open.ready_at = Some(at);
                    }
                } else {
                    open.ready_at = Some(at);
                }
                ResolutionBy::System
            } else {
                ResolutionBy::Retry
            });
            open.res_in_band_since = None;
            open.repeat_probe = None;
            if open.fault == Fault::NoResponse
                && let Some(baseline2) = baseline2
            {
                open.repeat_probe = Some(NoResponseProbe {
                    baseline2,
                    evaluate_at: at.saturating_add(NO_RESPONSE_AFTER_MS),
                });
            }
            self.open = Some(open);
            return;
        }

        self.probe = None;
        self.target = Some(target);
        if let Some(previous) = previous {
            let change = previous.value().abs_diff(target.value());
            if previous != target
                && change >= NO_RESPONSE_MIN_CHANGE_W
                && let Some(baseline2) = baseline2
            {
                self.probe = Some(NoResponseProbe {
                    baseline2,
                    evaluate_at: at.saturating_add(NO_RESPONSE_AFTER_MS),
                });
            }
        }
    }

    /// Record a fault decided outside the two detection rules (a rejected
    /// write, an exhausted ladder, a lost link). The first call opens the
    /// fault; a call while one is already open is a no-op.
    pub fn note_fault(
        &mut self,
        at: Millis,
        fault: Fault,
        target: Watt,
        measured_w: Option<Watt>,
        control_ready: bool,
    ) -> Option<FaultDetection> {
        if self.open.is_some() {
            return None;
        }
        self.probe = None;
        let class = fault.class();
        self.events.push(FaultEvent::Detected {
            at,
            fault,
            class,
            target,
            measured_w,
        });
        self.open = Some(OpenFault {
            fault,
            since: at,
            inside_since: None,
            reapplied_at: None,
            repeat_probe: None,
            control_lost: !control_ready,
            ready_at: if control_ready { Some(at) } else { None },
            reapplied_by: None,
            res_in_band_since: None,
        });
        Some(FaultDetection {
            at,
            fault,
            class,
            target,
            measured_w,
        })
    }

    /// Store one pumped sample for the rolling windows.
    pub fn observe_sample(&mut self, sample: PowerSample) {
        self.samples.push(sample);
        let newest = sample.at.as_millis();
        self.samples
            .retain(|s| newest - s.at.as_millis() <= HISTORY_MS);
    }

    /// Evaluate the rules, the hysteresis and the automatic-resolution
    /// sequence at the newest stored sample.
    pub fn evaluate(&mut self, ctx: &FaultContext) -> FaultUpdate {
        let Some(sample) = self.samples.last().copied() else {
            return FaultUpdate::default();
        };
        let Some(target) = self.target else {
            return FaultUpdate::default();
        };
        match self.open {
            None => self.evaluate_closed(ctx, sample, target),
            Some(open) => self.evaluate_open(ctx, sample, target, open),
        }
    }

    fn evaluate_closed(
        &mut self,
        ctx: &FaultContext,
        sample: PowerSample,
        target: Watt,
    ) -> FaultUpdate {
        let at = sample.at;
        let mut update = FaultUpdate::default();
        let settle_done = self
            .written_at
            .is_some_and(|written| at.as_millis() - written.as_millis() >= SETTLING_MS);

        // Applied = acknowledged and inside the band after the settling window.
        if settle_done && ctx.mode == ControlMode::Erg && ctx.device_ready && !ctx.paused {
            let measured2 = self
                .window_median2_at(at)
                .unwrap_or(i64::from(sample.power.value()) * 2);
            if !outside_band_median2(measured2, target) {
                update.settled_in_band = true;
            }
        }

        if !settle_done || !eligible(ctx, sample, target) {
            return update;
        }

        // D2 is evaluated first for target changes. D1 waits until the probe
        // has decided at 10 s, so an ignored target is `no_response`, not a
        // `deviation` one sample earlier.
        if let Some(probe) = self.probe {
            if at < probe.evaluate_at {
                return update;
            }
            self.probe = None;
            if let Some(after2) = self.window_median2_at(at) {
                let shift = (after2 - probe.baseline2).abs();
                if shift < i64::from(NO_RESPONSE_MAX_SHIFT_W) * 2 {
                    let detection = FaultDetection {
                        at,
                        fault: Fault::NoResponse,
                        class: Fault::NoResponse.class(),
                        target,
                        measured_w: Some(sample.power),
                    };
                    self.open_from_rules(at, Fault::NoResponse);
                    update.fault = Some(detection);
                    return update;
                }
            }
        }

        if let Some(measured) = self.deviation_measured(at, target, ctx) {
            let detection = FaultDetection {
                at,
                fault: Fault::Deviation,
                class: Fault::Deviation.class(),
                target,
                measured_w: Some(measured),
            };
            self.open_from_rules(at, Fault::Deviation);
            update.fault = Some(detection);
        }
        update
    }

    fn evaluate_open(
        &mut self,
        ctx: &FaultContext,
        sample: PowerSample,
        target: Watt,
        mut open: OpenFault,
    ) -> FaultUpdate {
        let at = sample.at;
        let mut update = FaultUpdate::default();

        track_control_state(&mut open, ctx, at);

        let inside = inside_band(sample.power, target);

        // ERG-03 / §9.8: an applied-and-held retry or a completed restoration
        // resolves the fault automatically, without a click.
        if self.resolve_in_band(&mut open, inside, ctx.device_ready, at, &mut update) {
            return update;
        }

        // §9.3 hysteresis: 5 s back inside the band clears the condition.
        if self.clear_in_band(&mut open, inside, at, &mut update) {
            return update;
        }

        // A re-applied target that settles outside the band is still not taken
        // over: decide again so the ladder advances (to the 15 s advisory cap).
        self.reevaluate_settled(&mut open, ctx, sample, target, &mut update);

        if update.resolved.is_none() {
            self.open = Some(open);
        }
        update
    }

    /// Auto-resolve an open fault whose applied retry (or restoration) stayed
    /// inside the band for the confirmation window.
    fn resolve_in_band(
        &mut self,
        open: &mut OpenFault,
        inside: bool,
        device_ready: bool,
        at: Millis,
        update: &mut FaultUpdate,
    ) -> bool {
        if inside && device_ready && open.reapplied_at.is_some() {
            let since = *open.res_in_band_since.get_or_insert(at);
            if at.as_millis() - since.as_millis() >= IN_BAND_CONFIRM_MS {
                let fault = open.fault;
                let by = open.reapplied_by.unwrap_or(ResolutionBy::Retry);
                self.events.push(FaultEvent::Resolved { at, fault, by });
                self.open = None;
                self.probe = None;
                update.resolved = Some(FaultResolution { at, fault, by });
                return true;
            }
        } else if !inside {
            open.res_in_band_since = None;
        }
        false
    }

    /// §9.3 hysteresis: 5 s back inside the band clears the condition.
    fn clear_in_band(
        &mut self,
        open: &mut OpenFault,
        inside: bool,
        at: Millis,
        update: &mut FaultUpdate,
    ) -> bool {
        if inside {
            let since = *open.inside_since.get_or_insert(at);
            if at.as_millis() - since.as_millis() >= HYSTERESIS_MS {
                let fault = open.fault;
                self.events.push(FaultEvent::Cleared { at, fault });
                self.open = None;
                update.cleared = Some(fault);
                return true;
            }
        } else {
            open.inside_since = None;
        }
        false
    }

    /// Decide the open fault again once a re-applied target settled, so the
    /// ladder advances (to the 15 s advisory cap).
    fn reevaluate_settled(
        &mut self,
        open: &mut OpenFault,
        ctx: &FaultContext,
        sample: PowerSample,
        target: Watt,
        update: &mut FaultUpdate,
    ) {
        let at = sample.at;
        if !retry_settled(open, ctx, target, at) {
            return;
        }
        match open.fault {
            Fault::Deviation => self.reevaluate_deviation(open, ctx, target, at, update),
            Fault::NoResponse => self.reevaluate_no_response(open, sample, target, at, update),
            _ => {}
        }
    }

    /// A re-applied `Deviation` that still deviates after settling fires
    /// again and clears the re-application.
    fn reevaluate_deviation(
        &mut self,
        open: &mut OpenFault,
        ctx: &FaultContext,
        target: Watt,
        at: Millis,
        update: &mut FaultUpdate,
    ) {
        let Some(measured) = self.deviation_measured(at, target, ctx) else {
            return;
        };
        update.fault = Some(FaultDetection {
            at,
            fault: Fault::Deviation,
            class: Fault::Deviation.class(),
            target,
            measured_w: Some(measured),
        });
        open.reapplied_at = None;
        open.res_in_band_since = None;
    }

    /// A re-applied `NoResponse` whose repeat probe no longer shifted fires
    /// again and clears the re-application.
    fn reevaluate_no_response(
        &mut self,
        open: &mut OpenFault,
        sample: PowerSample,
        target: Watt,
        at: Millis,
        update: &mut FaultUpdate,
    ) {
        let Some(probe) = open.repeat_probe else {
            return;
        };
        if at.as_millis() < probe.evaluate_at.as_millis() {
            return;
        }
        open.repeat_probe = None;
        let Some(after2) = self.window_median2_at(at) else {
            return;
        };
        let shift = (after2 - probe.baseline2).abs();
        if shift >= i64::from(NO_RESPONSE_MAX_SHIFT_W) * 2 {
            return;
        }
        update.fault = Some(FaultDetection {
            at,
            fault: Fault::NoResponse,
            class: Fault::NoResponse.class(),
            target,
            measured_w: Some(sample.power),
        });
        open.reapplied_at = None;
        open.res_in_band_since = None;
    }

    fn open_from_rules(&mut self, at: Millis, fault: Fault) {
        let class = fault.class();
        let target = self.target.unwrap_or_else(|| Watt::saturating(0));
        let measured = self.samples.last().map(|s| s.power);
        self.events.push(FaultEvent::Detected {
            at,
            fault,
            class,
            target,
            measured_w: measured,
        });
        self.open = Some(OpenFault {
            fault,
            since: at,
            inside_since: None,
            reapplied_at: None,
            repeat_probe: None,
            control_lost: false,
            ready_at: Some(at),
            reapplied_by: None,
            res_in_band_since: None,
        });
    }

    /// D1: median of the last 5 s differs from the target by more than the
    /// band, with cadence inside the window for at least 80 % of it.
    fn deviation_measured(&self, at: Millis, target: Watt, ctx: &FaultContext) -> Option<Watt> {
        let window = self.window_at(at);
        if window.len() < 2 {
            return None;
        }
        let inside_cadence = window
            .iter()
            .filter(|s| {
                s.cadence_rpm
                    .is_some_and(|c| ctx.cadence_window.contains(c))
            })
            .count();
        if inside_cadence * 100 < window.len() * usize::from(MIN_CADENCE_INSIDE_PERCENT) {
            return None;
        }
        let median2 = median2(window.iter().map(|s| s.power.value()))?;
        if outside_band_median2(median2, target) {
            Some(Watt::saturating(((median2 + 1) / 2).clamp(0, 2_500) as u16))
        } else {
            None
        }
    }

    fn window_at(&self, at: Millis) -> Vec<PowerSample> {
        let floor = at.as_millis() - WINDOW_MS;
        self.samples
            .iter()
            .filter(|s| s.at.as_millis() > floor && s.at <= at)
            .copied()
            .collect()
    }

    fn window_median2_at(&self, at: Millis) -> Option<i64> {
        let window = self.window_at(at);
        median2(window.iter().map(|s| s.power.value()))
    }

    fn window_median2_before(&self, at: Millis) -> Option<i64> {
        let floor = at.as_millis() - WINDOW_MS;
        median2(
            self.samples
                .iter()
                .filter(|s| s.at.as_millis() > floor && s.at <= at)
                .map(|s| s.power.value()),
        )
    }
}

impl OpenFault {
    fn settle_for(&mut self, _at: Millis) {
        self.inside_since = None;
    }
}

fn eligible(ctx: &FaultContext, sample: PowerSample, target: Watt) -> bool {
    ctx.mode == ControlMode::Erg
        && !ctx.paused
        && ctx.device_ready
        && !ctx.source_stale
        && target.value() > 0
        && sample
            .cadence_rpm
            .is_some_and(|c| ctx.cadence_window.contains(c))
}

fn outside_band_median2(median2: i64, target: Watt) -> bool {
    let diff2 = (median2 - i64::from(target.value()) * 2).abs();
    diff2 * 10 > i64::from(target.value()).max(200)
}

/// Twice the median: odd counts double the middle value, even counts sum the
/// two middle values, so comparisons stay exact in whole half-watts.
fn median2(values: impl Iterator<Item = u16>) -> Option<i64> {
    let mut sorted: Vec<u16> = values.collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_unstable();
    let len = sorted.len();
    if len % 2 == 1 {
        Some(i64::from(sorted[len / 2]) * 2)
    } else {
        Some(i64::from(sorted[len / 2 - 1]) + i64::from(sorted[len / 2]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    /// 1 Hz sample timestamps from `from` to `to` inclusive.
    fn steps(from: i64, to: i64) -> Vec<i64> {
        (from..=to).step_by(1_000).collect()
    }

    fn t(ms: i64) -> Millis {
        Millis::from_millis(ms)
    }

    fn ctx() -> FaultContext {
        FaultContext {
            mode: ControlMode::Erg,
            paused: false,
            device_ready: true,
            source_stale: false,
            cadence_window: CadenceWindow::default(),
        }
    }

    fn sample(at_ms: i64, power: u16, cadence: u8) -> PowerSample {
        PowerSample {
            at: t(at_ms),
            power: watts(power),
            cadence_rpm: Some(cadence),
        }
    }

    fn feed(
        m: &mut FaultMonitor,
        at_ms: i64,
        power: u16,
        cadence: u8,
        c: &FaultContext,
    ) -> FaultUpdate {
        m.observe_sample(sample(at_ms, power, cadence));
        m.evaluate(c)
    }

    fn target(m: &mut FaultMonitor, at_ms: i64, power: u16) {
        m.on_target_command(t(at_ms), watts(power));
        m.on_target_acknowledged(t(at_ms), watts(power));
    }

    #[test]
    fn the_band_is_the_larger_of_ten_watts_and_five_percent_exact() {
        // 200 W target: B = max(10, 10) = 10 W.
        assert!(inside_band(watts(190), watts(200)));
        assert!(inside_band(watts(210), watts(200)));
        assert!(outside_band(watts(189), watts(200)));
        assert!(outside_band(watts(211), watts(200)));

        // 400 W target: 5 % = 20 W wins over 10 W.
        assert!(inside_band(watts(380), watts(400)));
        assert!(inside_band(watts(420), watts(400)));
        assert!(outside_band(watts(379), watts(400)));
        assert!(outside_band(watts(421), watts(400)));

        // 100 W target: 5 % = 5 W, the 10 W floor wins.
        assert!(inside_band(watts(90), watts(100)));
        assert!(outside_band(watts(89), watts(100)));
    }

    #[test]
    fn d1_does_not_fire_during_the_settle_window_and_fires_at_its_end() {
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            let update = feed(&mut m, at, 211, 90, &c);
            assert!(update.fault.is_none(), "no fault while settling at {at} ms");
        }
        let update = feed(&mut m, 6_000, 211, 90, &c);
        let fault = update.fault.expect("D1 fires at the end of the 6 s settle");
        assert_eq!(fault.fault, Fault::Deviation);
        assert_eq!(fault.class, FaultClass::Transient);
        assert_eq!(fault.at, t(6_000));
        assert_eq!(fault.target, watts(200));
        assert_eq!(fault.measured_w, Some(watts(211)));
        assert_eq!(m.open_fault(), Some(Fault::Deviation));
    }

    #[test]
    fn d1_inside_by_one_watt_does_not_fire_and_outside_by_one_does() {
        // 200 W target, B = 10: 210 W is inside, 211 W is outside by 1 W.
        let mut inside = FaultMonitor::new();
        target(&mut inside, 0, 200);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000, 6_000] {
            assert!(feed(&mut inside, at, 210, 90, &c).fault.is_none());
        }
        assert_eq!(inside.open_fault(), None);

        let mut outside = FaultMonitor::new();
        target(&mut outside, 0, 200);
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            assert!(feed(&mut outside, at, 211, 90, &c).fault.is_none());
        }
        let update = feed(&mut outside, 6_000, 211, 90, &c);
        assert_eq!(update.fault.map(|f| f.fault), Some(Fault::Deviation));

        // 400 W target, B = 20: 420 W inside, 421 W outside.
        let mut wide = FaultMonitor::new();
        target(&mut wide, 0, 400);
        for at in [1_000, 2_000, 3_000, 4_000, 5_000, 6_000] {
            assert!(feed(&mut wide, at, 420, 90, &c).fault.is_none());
        }
        let mut wide_out = FaultMonitor::new();
        target(&mut wide_out, 0, 400);
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            assert!(feed(&mut wide_out, at, 421, 90, &c).fault.is_none());
        }
        assert_eq!(
            feed(&mut wide_out, 6_000, 421, 90, &c)
                .fault
                .map(|f| f.fault),
            Some(Fault::Deviation)
        );
    }

    #[test]
    fn d1_uses_the_window_median_to_reject_a_single_sample_spike() {
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            assert!(feed(&mut m, at, 200, 90, &c).fault.is_none());
        }
        // One 260 W spike in the 5 s window: the median stays 200 W.
        let update = feed(&mut m, 6_000, 260, 90, &c);
        assert!(
            update.fault.is_none(),
            "a single spike is not sustained deviation"
        );
        // One 250 W spike and four 200 W samples at 7 s: still inside.
        assert!(feed(&mut m, 7_000, 250, 90, &c).fault.is_none());
    }

    #[test]
    fn d1_needs_cadence_inside_the_window_for_at_least_eighty_percent() {
        let c = ctx();
        // Window samples at 2..=6 s: four of five inside the window is 80 %.
        let mut fine = FaultMonitor::new();
        target(&mut fine, 0, 200);
        for at in [1_000, 2_000, 3_000, 4_000] {
            assert!(feed(&mut fine, at, 211, 90, &c).fault.is_none());
        }
        let update = feed(&mut fine, 5_000, 211, 90, &c);
        assert!(update.fault.is_none());
        // at 6 s: samples 2..=6 contain one low cadence (50 rpm) → 4/5 = 80 %.
        let mut at_edge = FaultMonitor::new();
        target(&mut at_edge, 0, 200);
        for at in [1_000, 2_000, 3_000, 4_000] {
            feed(&mut at_edge, at, 211, 90, &c);
        }
        feed(&mut at_edge, 5_000, 211, 50, &c);
        let fired = feed(&mut at_edge, 6_000, 211, 90, &c);
        assert!(fired.fault.is_some(), "4 of 5 samples in window = 80 %");

        // Two low cadence samples in the window: 3/5 = 60 % → no fault.
        let mut below = FaultMonitor::new();
        target(&mut below, 0, 200);
        for at in [1_000, 2_000, 3_000] {
            feed(&mut below, at, 211, 90, &c);
        }
        feed(&mut below, 4_000, 211, 50, &c);
        feed(&mut below, 5_000, 211, 50, &c);
        assert!(feed(&mut below, 6_000, 211, 90, &c).fault.is_none());

        // Below the low bound outright: never a fault.
        let mut stopped = FaultMonitor::new();
        target(&mut stopped, 0, 200);
        for at in steps(1_000, 8_000) {
            assert!(feed(&mut stopped, at, 211, 59, &c).fault.is_none());
        }
    }

    #[test]
    fn neither_rule_fires_when_suppressed_by_the_environment() {
        let cases = [
            (
                "paused",
                FaultContext {
                    paused: true,
                    ..ctx()
                },
                200,
            ),
            (
                "sim",
                FaultContext {
                    mode: ControlMode::Sim,
                    ..ctx()
                },
                200,
            ),
            (
                "stale",
                FaultContext {
                    source_stale: true,
                    ..ctx()
                },
                200,
            ),
            (
                "device not ready",
                FaultContext {
                    device_ready: false,
                    ..ctx()
                },
                200,
            ),
            ("zero target", ctx(), 0),
        ];
        for (name, c, target_w) in cases {
            let mut m = FaultMonitor::new();
            if target_w > 0 {
                target(&mut m, 0, target_w);
            } else {
                target(&mut m, 0, 0);
            }
            for at in steps(1_000, 8_000) {
                let update = feed(&mut m, at, 250, 90, &c);
                assert!(
                    update.fault.is_none(),
                    "{name} must suppress detection at {at}"
                );
            }
        }
    }

    #[test]
    fn d2_fires_five_minutes_shift_strictly_under_five_watts_after_ten_seconds() {
        // Old target 185 W, new target 200 W (change 15 W, the minimum).
        let mut armed = FaultMonitor::new();
        target(&mut armed, 0, 185);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            feed(&mut armed, at, 185, 90, &c);
        }
        armed.on_target_command(t(6_000), watts(200));
        armed.on_target_acknowledged(t(6_000), watts(200));
        assert_eq!(armed.target(), Some(watts(200)));

        // After median 186 W: shift 1 W < 5 W → no_response at 16 s.
        for at in steps(7_000, 15_000) {
            assert!(feed(&mut armed, at, 186, 90, &c).fault.is_none());
        }
        let update = feed(&mut armed, 16_000, 186, 90, &c);
        let fault = update.fault.expect("D2 fires at ack + 10 s");
        assert_eq!(fault.fault, Fault::NoResponse);
        assert_eq!(fault.class, FaultClass::Transient);
        assert_eq!(fault.at, t(16_000));
        assert_eq!(armed.open_fault(), Some(Fault::NoResponse));

        // Same scenario with after median 190 W: shift exactly 5 W → not D2,
        // and 190 W is inside the 200 W band (10 W), so no D1 either.
        let mut not_fired = FaultMonitor::new();
        target(&mut not_fired, 0, 185);
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            feed(&mut not_fired, at, 185, 90, &c);
        }
        not_fired.on_target_command(t(6_000), watts(200));
        not_fired.on_target_acknowledged(t(6_000), watts(200));
        for at in steps(7_000, 16_000) {
            let update = feed(&mut not_fired, at, 190, 90, &c);
            assert!(
                update.fault.is_none(),
                "exactly 5 W of shift is not D2 at {at}"
            );
        }
    }

    #[test]
    fn d2_needs_a_target_change_of_at_least_fifteen_watts() {
        let c = ctx();
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            feed(&mut m, at, 200, 90, &c);
        }
        // Change by 10 W (< 15): no D2 probe is armed.
        m.on_target_command(t(6_000), watts(210));
        m.on_target_acknowledged(t(6_000), watts(210));
        for at in steps(7_000, 16_000) {
            let update = feed(&mut m, at, 200, 90, &c);
            assert!(
                update.fault.is_none(),
                "change below 15 W arms no D2 at {at}"
            );
        }
        assert_eq!(m.open_fault(), None);
    }

    #[test]
    fn d2_is_evaluated_before_d1_for_a_target_change() {
        // Trainer acknowledges 200 W but power stays at the old 150 W: both
        // rules are violated after the change, D2 decides first.
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 150);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            feed(&mut m, at, 150, 90, &c);
        }
        m.on_target_command(t(6_000), watts(200));
        m.on_target_acknowledged(t(6_000), watts(200));
        for at in steps(7_000, 15_000) {
            // D1 is held behind the D2 probe even after the settling window.
            assert!(
                feed(&mut m, at, 150, 90, &c).fault.is_none(),
                "D1 waits for D2 at {at}"
            );
        }
        let update = feed(&mut m, 16_000, 150, 90, &c);
        assert_eq!(
            update.fault.map(|f| f.fault),
            Some(Fault::NoResponse),
            "D2 decides before D1"
        );
    }

    #[test]
    fn a_fault_clears_only_after_five_seconds_back_inside_the_band() {
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            assert!(feed(&mut m, at, 211, 90, &c).fault.is_none());
        }
        assert!(feed(&mut m, 6_000, 211, 90, &c).fault.is_some());
        assert_eq!(m.open_fault(), Some(Fault::Deviation));

        // Power returns to 200 W at 7 s: 5 s continuously inside the band
        // completes at 12 s.
        let mut cleared_at = None;
        for at in steps(7_000, 12_000) {
            let update = feed(&mut m, at, 200, 90, &c);
            if at < 12_000 {
                assert!(update.cleared.is_none(), "not yet clear at {at}");
            } else {
                cleared_at = update.cleared;
            }
        }
        assert_eq!(cleared_at, Some(Fault::Deviation));
        assert_eq!(m.open_fault(), None);
        match m.events().last().copied() {
            Some(FaultEvent::Cleared { at, fault }) => {
                assert_eq!(at, t(12_000));
                assert_eq!(fault, Fault::Deviation);
            }
            other => panic!("expected the cleared event, got {other:?}"),
        }

        // Inside the band afterwards, no new fault reopens (including a notice
        // that was already acknowledged, §9.3).
        for at in steps(13_000, 18_000) {
            assert!(feed(&mut m, at, 200, 90, &c).fault.is_none());
        }
    }

    #[test]
    fn automatic_resolution_needs_control_restored_reapplied_and_five_seconds_in_band() {
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        // A fault opens while control is gone (link lost).
        let opened = m
            .note_fault(
                t(10_000),
                Fault::Deviation,
                watts(200),
                Some(watts(180)),
                false,
            )
            .expect("note_fault opens the fault");
        assert_eq!(opened.class, FaultClass::Transient);

        let gone = FaultContext {
            device_ready: false,
            ..ctx()
        };
        m.observe_sample(sample(10_000, 180, 90));
        assert!(m.evaluate(&gone).resolved.is_none());

        // Control restored at 11 s; target re-applied at 12 s (≤ 2 s).
        let ready = ctx();
        m.observe_sample(sample(11_000, 180, 90));
        assert!(m.evaluate(&ready).resolved.is_none());
        m.on_target_acknowledged(t(12_000), watts(200));

        // Inside the band from 12 s: resolved at 17 s, 5 s later, by system.
        for at in steps(12_000, 16_000) {
            m.observe_sample(sample(at, 200, 90));
            let update = m.evaluate(&ready);
            assert!(update.resolved.is_none(), "not yet at {at}");
        }
        m.observe_sample(sample(17_000, 200, 90));
        let update = m.evaluate(&ready);
        let resolved = update
            .resolved
            .expect("ERG-03 resolution after 5 s in band");
        assert_eq!(resolved.by, ResolutionBy::System);
        assert_eq!(resolved.at, t(17_000));
        assert_eq!(m.open_fault(), None);
        match m.events().last().copied() {
            Some(FaultEvent::Resolved { at, by, .. }) => {
                assert_eq!(at, t(17_000));
                assert_eq!(by, ResolutionBy::System);
            }
            other => panic!("expected the resolved event, got {other:?}"),
        }
    }

    #[test]
    fn a_retry_applied_and_held_resolves_silently_as_a_retry() {
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            feed(&mut m, at, 211, 90, &c);
        }
        assert!(feed(&mut m, 6_000, 211, 90, &c).fault.is_some());
        // The retry re-writes the identical target at 6.5 s.
        m.on_target_acknowledged(t(6_500), watts(200));
        // Power follows inside the band from 7 s; 5 s later (12 s) → resolved.
        let mut resolved = None;
        for at in steps(7_000, 12_000) {
            let update = feed(&mut m, at, 200, 90, &c);
            if update.resolved.is_some() {
                resolved = update.resolved;
                assert_eq!(at, 12_000);
            }
        }
        let resolved = resolved.expect("retry applied and held clears the fault");
        assert_eq!(resolved.by, ResolutionBy::Retry);
        assert_eq!(m.open_fault(), None);
    }

    #[test]
    fn a_repeat_decision_advances_the_ladder_until_the_advisory_cap() {
        // D2 keeps firing after each re-applied target: every repeat decision
        // is reported so the setpoint machine advances its ladder.
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 150);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            feed(&mut m, at, 150, 90, &c);
        }
        m.on_target_command(t(6_000), watts(200));
        m.on_target_acknowledged(t(6_000), watts(200));
        let mut decisions = 0;
        let mut at = 7_000;
        while decisions < 2 {
            let update = feed(&mut m, at, 150, 90, &c);
            if update.fault.is_some() {
                decisions += 1;
                assert_eq!(update.fault.map(|f| f.fault), Some(Fault::NoResponse));
                // Simulate the retry re-writing the identical target.
                m.on_target_acknowledged(t(at + 500), watts(200));
            }
            at += 1_000;
            assert!(at < 100_000, "repeat decision must arrive");
        }
    }

    #[test]
    fn a_new_target_command_closes_an_open_fault_as_cleared() {
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            assert!(feed(&mut m, at, 211, 90, &c).fault.is_none());
        }
        assert!(feed(&mut m, 6_000, 211, 90, &c).fault.is_some());
        assert_eq!(m.open_fault(), Some(Fault::Deviation));
        let events_before = m.events().len();

        // A block boundary commands a new target: the previous target's fault
        // is closed and does not travel into the new target.
        m.on_target_command(t(7_000), watts(230));
        assert_eq!(m.open_fault(), None);
        assert_eq!(m.events().len(), events_before + 1);
        match m.events().last().copied() {
            Some(FaultEvent::Cleared { at, fault }) => {
                assert_eq!(at, t(7_000));
                assert_eq!(fault, Fault::Deviation);
            }
            other => panic!("expected the cleared event, got {other:?}"),
        }
        assert_eq!(
            m.target(),
            Some(watts(200)),
            "the target itself changes on the ack"
        );

        // The new target is acknowledged and followed: no fault opens for it.
        m.on_target_acknowledged(t(7_500), watts(230));
        for at in steps(8_000, 15_000) {
            assert!(feed(&mut m, at, 230, 90, &c).fault.is_none());
        }
        assert_eq!(m.target(), Some(watts(230)));
        assert_eq!(m.open_fault(), None);
    }

    #[test]
    fn a_reapplication_while_control_is_lost_starts_the_ready_clock() {
        // §9.8 steps 2–3: control restored and target re-applied within 2 s.
        // A write acknowledged while the ready clock was never started starts
        // it; a write more than 2 s after ready restarts the clock.
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        let gone = FaultContext {
            device_ready: false,
            ..ctx()
        };
        m.note_fault(
            t(10_000),
            Fault::Deviation,
            watts(200),
            Some(watts(180)),
            false,
        )
        .expect("note_fault opens the fault");
        assert_eq!(m.open_fault(), Some(Fault::Deviation));
        m.observe_sample(sample(10_000, 180, 90));
        assert!(m.evaluate(&gone).resolved.is_none());

        // Acked at 11 s while the ready clock is unset: it starts at 11 s.
        m.on_target_acknowledged(t(11_000), watts(200));
        // Acked again at 14 s, more than 2 s later: the clock restarts at 14 s.
        m.on_target_acknowledged(t(14_000), watts(200));

        // Inside the band from 14 s: resolved 5 s later, by system.
        let ready = ctx();
        for at in steps(14_000, 18_000) {
            m.observe_sample(sample(at, 200, 90));
            let update = m.evaluate(&ready);
            assert!(update.resolved.is_none(), "not yet resolved at {at}");
        }
        m.observe_sample(sample(19_000, 200, 90));
        let resolved = m
            .evaluate(&ready)
            .resolved
            .expect("5 s in band after the restarted ready clock");
        assert_eq!(resolved.by, ResolutionBy::System);
        assert_eq!(resolved.at, t(19_000));
        assert_eq!(m.open_fault(), None);
    }

    #[test]
    fn note_fault_while_a_fault_is_open_is_a_no_op() {
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        assert!(
            m.note_fault(t(10_000), Fault::WriteTimeout, watts(200), None, true)
                .is_some()
        );
        let events = m.events().len();
        assert!(
            m.note_fault(t(11_000), Fault::LinkLost, watts(200), None, false)
                .is_none(),
            "the first open fault stands"
        );
        assert_eq!(m.events().len(), events, "no second detection is recorded");
        assert_eq!(m.open_fault(), Some(Fault::WriteTimeout));
    }

    #[test]
    fn evaluate_without_a_sample_or_a_target_decides_nothing() {
        let c = ctx();
        let mut m = FaultMonitor::new();
        assert_eq!(m.evaluate(&c), FaultUpdate::default(), "no sample yet");
        m.observe_sample(sample(1_000, 250, 90));
        assert_eq!(
            m.evaluate(&c),
            FaultUpdate::default(),
            "a sample with no enforced target decides nothing"
        );
        assert_eq!(m.open_fault(), None);
        assert!(m.events().is_empty());
    }

    #[test]
    fn a_window_with_a_single_sample_cannot_decide_a_deviation() {
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        let c = ctx();
        // At 6 s the 5 s window holds one sample only: no median, no fault.
        let lone = feed(&mut m, 6_000, 250, 90, &c);
        assert!(lone.fault.is_none(), "one sample is not a median");
        assert_eq!(m.open_fault(), None);
        // One sample later the window holds two and the same power fires D1.
        let fired = feed(&mut m, 7_000, 250, 90, &c);
        assert_eq!(fired.fault.map(|f| f.fault), Some(Fault::Deviation));
    }

    #[test]
    fn a_deviation_redecides_after_each_reapplication() {
        // §9.4: a retry re-writes the identical target; when the power is still
        // outside the band after its settling window, the deviation is decided
        // again so the ladder advances to the 15 s advisory cap.
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            assert!(feed(&mut m, at, 211, 90, &c).fault.is_none());
        }
        assert_eq!(
            feed(&mut m, 6_000, 211, 90, &c).fault.map(|f| f.fault),
            Some(Fault::Deviation)
        );
        // The retry writes 200 W again at 6.5 s.
        m.on_target_acknowledged(t(6_500), watts(200));
        // Power stays at 211 W: the re-applied target settles outside the band.
        for at in steps(7_000, 12_000) {
            assert!(
                feed(&mut m, at, 211, 90, &c).fault.is_none(),
                "no decision during the re-application's settling at {at}"
            );
        }
        // 6 s after the re-application (12.5 s) the deviation is decided again.
        let again = feed(&mut m, 13_000, 211, 90, &c)
            .fault
            .expect("the ladder advances on the re-decided deviation");
        assert_eq!(again.fault, Fault::Deviation);
        assert_eq!(again.at, t(13_000));
        assert_eq!(again.target, watts(200));
        assert_eq!(again.measured_w, Some(watts(211)));
        assert_eq!(
            m.open_fault(),
            Some(Fault::Deviation),
            "still the same open fault"
        );
    }

    #[test]
    fn a_retry_that_brings_the_power_back_is_not_decided_again() {
        // The re-applied target settles with the power back inside the band:
        // no repeat deviation, and 5 s in the band resolves the fault as a
        // retry (ERG-01).
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            assert!(feed(&mut m, at, 211, 90, &c).fault.is_none());
        }
        assert_eq!(
            feed(&mut m, 6_000, 211, 90, &c).fault.map(|f| f.fault),
            Some(Fault::Deviation)
        );
        m.on_target_acknowledged(t(6_500), watts(200));
        for at in [7_000, 8_000, 9_000] {
            assert!(feed(&mut m, at, 211, 90, &c).fault.is_none());
        }
        // Inside the band from 10 s; the re-application settles at 12.5 s.
        let mut resolved = None;
        for at in steps(10_000, 15_000) {
            let update = feed(&mut m, at, 200, 90, &c);
            assert!(update.fault.is_none(), "no repeat deviation at {at}");
            if at < 15_000 {
                assert!(update.resolved.is_none(), "not yet resolved at {at}");
            } else {
                resolved = update.resolved;
            }
        }
        let resolved = resolved.expect("5 s in band resolves the fault");
        assert_eq!(resolved.by, ResolutionBy::Retry);
        assert_eq!(resolved.at, t(15_000));
        assert_eq!(m.open_fault(), None);
    }

    #[test]
    fn a_retry_that_moves_the_power_without_reaching_the_target_is_no_response_no_more() {
        // The repeat probe of `no_response` asks whether the retry moved the
        // power at all: a shift of 20 W is a response even though 170 W is
        // still outside the 200 W band, so no second detection is reported.
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 150);
        let c = ctx();
        for at in [1_000, 2_000, 3_000, 4_000, 5_000] {
            feed(&mut m, at, 150, 90, &c);
        }
        m.on_target_command(t(6_000), watts(200));
        m.on_target_acknowledged(t(6_000), watts(200));
        for at in steps(7_000, 15_000) {
            assert!(feed(&mut m, at, 150, 90, &c).fault.is_none());
        }
        assert_eq!(
            feed(&mut m, 16_000, 150, 90, &c).fault.map(|f| f.fault),
            Some(Fault::NoResponse)
        );
        // The retry re-writes 200 W at 16.5 s; the trainer moves to 170 W.
        m.on_target_acknowledged(t(16_500), watts(200));
        let events = m.events().len();
        for at in steps(17_000, 27_000) {
            let update = feed(&mut m, at, 170, 90, &c);
            assert!(update.fault.is_none(), "the retry did respond at {at}");
        }
        assert_eq!(m.events().len(), events, "no second detection is recorded");
        assert_eq!(
            m.open_fault(),
            Some(Fault::NoResponse),
            "170 W is still outside the 200 W band"
        );
    }

    #[test]
    fn only_deviation_and_no_response_are_decided_again_after_a_reapplication() {
        // A write_timeout is not a detection rule: a re-applied target that
        // settles outside the band raises no deviation under it.
        let mut m = FaultMonitor::new();
        target(&mut m, 0, 200);
        let c = ctx();
        m.note_fault(t(5_000), Fault::WriteTimeout, watts(200), None, true);
        m.on_target_acknowledged(t(5_500), watts(200));
        for at in steps(6_000, 15_000) {
            let update = feed(&mut m, at, 250, 90, &c);
            assert!(update.fault.is_none(), "no re-decision at {at}");
        }
        assert_eq!(m.open_fault(), Some(Fault::WriteTimeout));
    }
}

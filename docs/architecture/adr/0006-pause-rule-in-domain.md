# ADR-0006 — The pause rule is domain policy

**Status:** accepted (architect; implements LIVE-12/WKT-12/ACT-02) · **Recorded:** 2026-12-13

## Context

Three requirement rows describe one behaviour: LIVE-12 (pause steps the target down to **20 % of the current watts, hard, no floor**, freezes the workout clock, suppresses prompts), WKT-12 (pause/resume as an intervention, forward-only ride), ACT-02 (Pause as one of the two actions that do not end the ride). A second row, LIVE-12's resume half, fixes the **5 s lead-in** that no tap cancels. The risk is that each client re-implements "20 %" and "5 s" and the two drift, which PLT-03's parity contract would then have to catch after the fact.

## Decision

1. The rule lives once, in `sb-domain/src/pause.rs`, as pure functions and one small state object: `stepped_down(Watt)` (truncating, so a 60 W target is 12 W and a value can never exceed 20 %), `Pause::on_pause`, `Pause::on_resume` (returns `Resume { target, lead_in_ends }`), `Pause::tick`, and `suppresses_prompts()`.
2. The **use case** owns the clock consequence: `RideSession::pause()` freezes ride time and `resume()` shifts the monotonic origin by the paused interval, so remaining time is identical before and after.
3. The **UI** computes nothing: it calls `pause()`/`resume()` and renders what comes back. The phone's dialog and the laptop's bar therefore cannot disagree.
4. The 20 % is taken from the **current target**, per LIVE-12's own example ("a 60 W target becomes 12 W"), not from measured power. The distinction is recorded here because it is the only place the wording could be read two ways.

## Consequences

* A pause is a setpoint write like any other, so §9.2's state machine diverts instead of holding a special case.
* Resuming writes one full target with no ramp — the 5 s lead-in is suppression of prompts, not a ramp, and the target is already enforced while the athlete settles.
* Any later change to the percentage or the lead-in is one constant in one crate, and both clients inherit it.

## References

LIVE-12, WKT-12, ACT-02, PLT-03; `crates/sb-domain/src/pause.rs`, `crates/sb-app/src/session.rs`.

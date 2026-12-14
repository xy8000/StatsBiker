# ADR-0006 — The pause rule is domain policy

**Status:** accepted (architect; implements LIVE-12/WKT-12/ACT-02) · **Recorded:** 2026-12-13

## Context

Three requirement rows describe one behaviour: LIVE-12 (pause steps the target down to **20 % of the current watts, hard, no floor**, freezes the workout clock, suppresses prompts), WKT-12 (pause/resume as an intervention, forward-only ride), ACT-02 (Pause as one of the two actions that do not end the ride). A second row, LIVE-12's resume half, fixes the **5 s lead-in** that no tap cancels. The risk is that each client re-implements "20 %" and "5 s" and the two drift, which PLT-03's parity contract would then have to catch after the fact.

## Decision

1. The rule lives once, in `sb-domain/src/pause.rs`, as pure functions and one small state object: `stepped_down(Watt)` (truncating, so a 60 W target is 12 W and a value can never exceed 20 %), `Pause::on_pause`, `Pause::on_resume` (returns `Resume { target, lead_in_ends }`), `Pause::tick`, and `suppresses_prompts()`.
2. The **use case** owns the clock consequence. **Amended 2026-12-15 (LIVE-12, 2026-12-13):** the 5 s lead-in is **not workout time**. `RideSession::resume()` writes the full target at once, records the resume at `Continue`, starts the countdown on the monotonic clock, and keeps `ride_time()` and every remaining time frozen; when `tick()` reports `LeadInComplete` at 5 000 ms the use case shifts the monotonic origin by the paused span (pause start → lead-in clear), so the resumed interval keeps the time the pause froze and no block boundary moves. `tick()` advances on the monotonic clock, never on ride time. The ride record writes the lead-in as part of the paused span and samples start at the clear.
3. The **UI** computes nothing: it calls `pause()`/`resume()` and renders what comes back. The phone's dialog and the laptop's bar therefore cannot disagree.
4. The 20 % is taken from the **current target**, per LIVE-12's own example ("a 60 W target becomes 12 W"), not from measured power. The distinction is recorded here because it is the only place the wording could be read two ways.
5. **The block model is forward only.** `sb-domain`'s plan position and `RideSession` expose exactly one block action, `Next`; there is no `Previous` and no step back (WKT-12). **LIVE-05 is withdrawn (2026-12-14):** there is no manual split, no manual interval boundary and no "lap" concept in the domain, the record or the export. The only pre-Start plan change is the whole-block repeat count (WKT-06…WKT-08) with the duration derived from it (WKT-07; WKT-28 withdrawn).

## Consequences

* A pause is a setpoint write like any other, so §9.2's state machine diverts instead of holding a special case.
* Resuming writes one full target with no ramp — the 5 s lead-in is suppression of prompts and a frozen clock, not a ramp, and the target is already enforced while the athlete settles.
* Any later change to the percentage, the lead-in or the block action is one constant in one crate, and both clients inherit it.
* The first-slice code in `crates/sb-app/src/session.rs` still shifts the clock at `Continue`; it is recorded as a known divergence in `README.md` §7 and tracked as card `t_c6b55a8f`.

## References

LIVE-12, WKT-12, WKT-06, WKT-07, WKT-08, WKT-28, ACT-02, PLT-03, NFR-12; `crates/sb-domain/src/pause.rs`, `crates/sb-app/src/session.rs`; `README.md` §2.4, §7.

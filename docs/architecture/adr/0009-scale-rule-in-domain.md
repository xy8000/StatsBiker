# ADR-0009 — The scale rule is domain policy; the start scale is an athlete value

**Status:** accepted (implements WKT-19, WKT-29, NFR-59; operator decisions 2026-12-04 and 2026-12-14) · **Recorded:** 2026-12-15

## Context

WKT-19 scales the FTP a workout is ridden at, not the plan: `effectiveFTP = baseFTP × (1 + n/100)` with `n = n₀ + d`, one 1 % step additive against the start value and never compounding, range `n` −50…+100 (50–200 % of the start FTP, Q24 closed), every `% FTP` target and ramp endpoint recomputed (the block currently running included), absolute-watt targets untouched, the plan, preview and checksum unchanged. The 2026-12-14 revision makes the **pre-ride scale the ride's start**: `n₀` is the **stored start scale** the laptop `L02` steppers write and the phone `03` shows read-only (PLT-15, PLT-17), default 100 % (`n₀ = 0`), bounded by the same range, and the ride's own steps `d` are per-ride and never written back. The in-ride stepper (WKT-29) makes the scale adjustable **at any time during a workout** — mid-block and at a boundary — on both ride screens, with the states normal / at max / at min / paused (inert) and hidden on free rides; the gauge and the graph keep their geometry. NFR-59 measures the arithmetic, the bounds, the control, the record and what the ride keeps. The risk is the same as the pause rule (ADR-0006): if each client computes the scale, the watts drift and the stored start scale becomes a second, conflicting truth.

## Decision

1. **The arithmetic and the bounds are pure domain policy.** `sb-domain` owns `effectiveFTP(baseFTP, n)` with `n = n₀ + d`, the 1 %-of-start step, the range `n` ∈ [−50, +100], and the rule that `% FTP` targets and ramp endpoints resolve to `percentage × effectiveFTP` while absolute-watt targets are untouched. A value outside the range is refused with the nearest valid value (the WKT-08 shape). `Target::resolve` takes the effective FTP from this policy; no crate recomputes the percentage.
2. **`n₀` is a stored athlete value.** The stored start scale (default 100 %, bounded 50–200 %, surviving restart) lives in the athlete record through `LocalStorePort` (PLT-17). `sb-app` reads it once at Start to set `n = n₀`; the laptop `L02` stepper writes it durably within 1 s (NFR-33); the phone `03` shows it read-only (PLT-15).
3. **`d` belongs to the ride.** `RideSession` holds `{ base_ftp, n₀, d }` with `d = 0` at Start. Every in-ride step — the WKT-29 stepper, reachable at any time the ride runs — changes `d` only. **Nothing writes `d` back to `n₀`**; the next workout starts from the stored value again.
4. **`sb-app` owns the consequences of a step.** On a step it re-resolves every `% FTP` target, including the block currently running: in ERG the setpoint follows at the next setpoint write (≤ 1 s) and a ramp is re-based from its current position, never jumped to its end; in SIM only the display changes. The plan, its checksum, the preview and the interval percentages do not change. A confirmed FTP edit (WKT-16) changes `baseFTP` from the next segment boundary and `n` carries over; the remembered start mode (WKT-17) is unaffected.
5. **The ride record keeps what was ridden.** The ride stores `baseFTP`, `n₀`, the step count (equivalently the effective FTP) at every change with a ride-relative timestamp, and the watts actually ridden; each interval records the target watts it was executed at, so a completed interval keeps the watts it was ridden at (DATA-13, §8.9). The record is self-contained months later.
6. **The UI computes nothing.** `ui/` renders the stepper (label `SCALE`, integer percent, the recomputed target in watts beside it, the live `effective FTP` in the target cell, `+` disabled at 200 % and `−` at 50 % with no error text, reachable but inert while paused, hidden on free rides) and the existing gauge and graph geometry unchanged; the step event goes through `sb-ipc` to the `RideSession` use case.

## Consequences

* One constant set and one function decide every scaled watt on both clients; the parity contract (PLT-03, NFR-12) compares what the same domain function produced.
* The stored start scale is an athlete value with a single owner (`LocalStorePort`); the in-ride stepper has no store write at all, so a ride can never rewrite the next ride's start.
* A step is a target recomputation, not a plan edit: plan checksum, template, preview and interval boundaries are untouched, and the interval table still reports the plan's percentages beside the watts ridden.
* Existing `sb-app` code passes an `effective_ftp` to `apply_target`; the pure scale policy and the `RideSession::scale_step` use case land with the v0.1 plan/execution work, and the `RideSession` record fields with DATA-13.

## References

WKT-19, WKT-29, WKT-16, WKT-17, WKT-06, WKT-07, WKT-08, PLT-15, PLT-17, PLT-03, DATA-13, NFR-33, NFR-59, Q24; `docs/requirements.md` §8.9, §14.2; `README.md` §2.5; `sb-domain/src/workout.rs`, `sb-app/src/session.rs`.

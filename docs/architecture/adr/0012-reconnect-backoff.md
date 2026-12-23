# ADR-0012 — A lost link reconnects on the backoff ladder and re-applies the target

**Status:** accepted (implements BE-18; DEV-07, DEV-05, ERG-01, ERG-03) · **Recorded:** 2026-12-18

## Context

DEV-07 requires automatic reconnect with backoff **1, 2, 4, 8 s, capped at
15 s**, re-requesting FTMS control after the reconnect, re-applying the last
target, recording every attempt (the connection log of BE-20) and never
creating a second ride or segment. The state machine of DEV-05 (BE-15) already
has `reconnecting`, the setpoint machine and fault monitor of BE-10 own the
ERG-01 retry ladder and the ERG-03 "control restored + target re-applied"
resolution, and the registry records every state move for the connection log.

## Decision

1. **The backoff policy is pure domain code.** `sb_domain::reconnect` owns
   `reconnect_delay_ms(attempt)` (1, 2, 4, 8 s, then 15 s), the
   `ReconnectLadder` state machine (`start`, `is_due`, `failed`, `succeeded`)
   and the `ReconnectAttempt` record (`device`, `attempt`, `at`, `delay_ms`,
   `outcome`, `control_reacquired`, `target_reapplied`). The ladder runs on the
   **monotonic clock**, not ride time: a paused ride freezes the ride clock
   (LIVE-12) and a link lost while paused must still be reconnected. The
   attempt's `at` is the **ride-relative** time for the connection log.
2. **The use case drives it on the 1 Hz tick and the pump.** When the control
   device is `lost` during a running ride, `SessionHost` moves the registry to
   `reconnecting` and starts the ladder. While the ladder is active that state
   is authoritative — the port's per-attempt `lost` does not overwrite it.
   Each due attempt calls `TrainerPort::connect` by id, then
   `TrainerPort::request_control` where the device holds control and reports
   control capability; only a connect that also re-acquired control counts as
   `Connected`. A connect or control failure keeps the ladder running at the
   next backoff step and is logged as `Failed { permanent }`.
3. **Re-apply goes through the ERG path, not a second write path.** After
   control is re-acquired, `RideCore::reapply_after_reconnect` writes the
   setpoint machine's target — the **20 % pause hold while paused**, nothing
   in SIM or on a read-only trainer — records the attempt in the setpoint log,
   and acknowledges it on the fault monitor. The open `link_lost` fault then
   resolves as `ResolutionBy::System` after 5 s in the band (§9.8 step 3/4),
   without a second setpoint state machine.
4. **The ride is untouched.** Reconnect never calls `GO`, `open_ride` or a
   segment boundary: the ride keeps its id, header, clock, plan cursor and
   sample sequence. The ride keeps running while the device shows
   `reconnecting`; the next pump after the reconnect appends the next
   contiguous sequence number.
5. **Every attempt is logged once, for BE-20.** `SessionHost` keeps the ride's
   `reconnect_attempts` list (also exposed by `Shell::reconnect_attempts`);
   the connection log of BE-20 serialises this list beside the setpoint
   attempts and the registry transitions, so there is no second attempt
   history.
6. **The ladder drives every device; only the control device re-acquires
   control and re-applies the target.** Each device of a running ride has its
   own ladder (`DeviceReconnect`, 1/2/4/8/15 s on the monotonic clock), armed
   on its own loss edge: the control device when the port reports its link
   lost, a sensor when its link drops or its own readings go stale (no data
   within twice the expected period, NTC-01, LIVE-06). An attempt calls
   `TrainerPort::connect(&device_id)` and nothing else — `request_control`
   and the target re-apply (`ERG-01`, `ERG-03`) belong to the device that
   holds the control role; a sensor attempt records
   `control_reacquired = false` and `target_reapplied_w = none` (DEV-10).
   A sensor's first fresh sample ends its ladder without an invented attempt
   row; a successful connect alone does not resolve its standing notice.

## Consequences

- The simulator's `Fault::Drop` followed by `Fault::Connect` exercises the
  whole ladder in CI with no radio: attempts land at 1/2/4/8/15/15 s on the
  manual clock, the target is re-applied after control is re-acquired and the
  ride stays one ride with a contiguous sample sequence.
- A dropped link now shows `reconnecting` rather than staying `lost` during a
  ride — the DEV-05 state is the honest one while the ladder runs, and the
  prior BE-15 snapshot test was updated to that state.
- The reconnect of a remembered device at app start (BE-17) stays a one-shot
  connect before the first tap; the ladder only runs while a ride is active.
- `Fault::Connect` is not permanent (`PortError::is_permanent() == false`), but
  the ladder retries every failure at the 15 s cap regardless: DEV-07 names no
  terminal reconnect state.

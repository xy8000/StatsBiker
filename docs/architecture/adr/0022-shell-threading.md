# ADR-0022 — One session owner at the shell edge; device I/O outside the state

**Status:** accepted (review #280, fix card `t_62d10de8`) · **Recorded:** 2026-12-21

## Context

The app felt sluggish everywhere and fast taps on the workout screen (five
`−` presses in a row while a ride runs) were delayed or lost. The review found
three causes **exclusively at the shell edge** — not in the hexagon and not in
the synchronous ports (ADR-0005):

1. 47 of the 50 `#[tauri::command]` handlers were synchronous, so Tauri ran
   them on the main thread and every tap blocked IPC dispatch and repaint for
   the whole command.
2. One `Arc<Mutex<ShellInner>>` covered state **and** I/O: the 1 Hz tick held
   it across one SQLite commit (`synchronous=FULL`) and a BLE reconnect
   (`CALL_TIMEOUT` 30 s), and ride commands held it across the with-response
   setpoint write and the intervention transaction.
3. The UI dropped taps: `runRideCommand` returned while `#commandBusy` was
   taken; only the mode switch had a replay.

The domain stays a synchronous state machine; no port becomes `async`; the
use cases stay ordinary calls.

## Decision

1. **No command handler runs on the Tauri main thread.** Every
   `#[tauri::command]` is `async` and calls its `Shell` method through
   `run_blocking(...)` (`tauri::async_runtime::spawn_blocking`), including the
   read commands. `scripts/check-command-registry.py` fails any synchronous
   handler by name (planted-fault self-test included). `ui/src/ipc.ts` does
   not change.

2. **State has exactly one owner thread (`sb-session`); there is no state
   mutex.** `Shell` is a handle holding a `Sender<Msg>`; `ShellInner` is a
   local `&mut` variable of the lane, which works its FIFO inbox
   (`Msg::Command(Box<dyn FnOnce(&mut ShellInner) + Send>)`, `Msg::Tick`). The
   `published: Arc<Mutex<SessionStateDto>>` snapshot stays for the 100 ms poll
   and `session_state()`, which never enters the lane. Why a lane and not a
   mutex: no lock exists that *can* be held over fsync or BLE; the order of
   ride intents is the FIFO order of the lane; and one tick remains one
   message that still runs `host.tick` + `host.pump(1)` as **one**
   transaction.

3. **The tick is a timer that posts a message.** `TickControl` holds no state:
   the timer thread waits (Condvar, lead-in aware), posts `Msg::Tick`, and
   `resume` wakes it (`signal_wake`). The lane decides `ride_active`/stop.

4. **The lane performs no blocking device I/O.** `io.rs` holds:
   * `TrainerAccess` — the one real `TrainerPort` behind its own mutex, never
     held together with state;
   * `PollCache` — the newest reading per source (no backlog) plus cached
     device state and linked devices, filled by a 100 ms poller thread
     (`sb-ble-poll`); the lane's `poll_sample`/`state`/`linked_devices` read the
     cache;
   * `sb-setpoint` — one thread, one-deep latest-wins: target tickets are
     written one at a time; a waiting ticket is replaced by a newer one, a
     running write always finishes;
   * `sb-device` — one thread, FIFO: reconnect attempts (`connect`,
     `request_control`, target re-apply) run here.
   User-initiated transitions that report their write outcome honestly (`go`,
   `start_free_ride`, `resume_unfinished_ride`, `set_control_mode`,
   `finish_ride`, `pair_device`, `forget_device`, `connect_device`,
   `scan_devices`) run the port call on the command's own `spawn_blocking`
   thread: the lane decides, the thread calls the port, the lane records the
   result — the lane is never held over the call. For `go` the rule that the
   ride header is written only after the first ack is unchanged.

5. **Two-phase synchronous APIs in `sb-app`; the ERG ladder stays in the
   core.** A target write is `prepare_*` (validate, commit the intent and its
   intervention, issue a `TargetTicket` with the ladder number) followed by
   `complete_target_write(ticket, outcome, at)` (ack → acknowledged, transient
   → retry due with §9.4 backoff, permanent → warned). A reconnect attempt is
   `prepare_reconnect(clock) -> Option<ReconnectJob>` followed by the lane
   applying the `ReconnectResult`; `record_reconnect_failure`/succeeded stay
   in the core. No new port, no `async` in `sb-app`, no domain rule moved.

6. **Ride commands answer before the BLE ack.** `step_scale`, `pause`,
   `resume` and `next_block` commit the state, the intervention row and the
   snapshot on the lane and return; the target ticket goes to `sb-setpoint`.
   `targetW` is the driver's intent, `writtenTargetW` remains the last
   acknowledged target. A transient refusal no longer rolls the intent back:
   it leaves `writtenTargetW` at the last acknowledged value, keeps the
   retry ladder in force and raises the existing notice on the ladder's own
   escalation (§8.9, WKT-19, WKT-29 amended). The pause hold keeps §9.2 rule 2
   (no hold retry while paused; resume writes the full target).

7. **Per-command deadlines in the BLE adapter.** `SetTarget`,
   `SetResistance` and `Release` wait at most 1 s for the worker,
   `RequestControl` at most 2 s, `Connect`/scan/poll keep the long deadline; a
   timeout is a transient `PortError::Timeout` into the ladder.

8. **UI: one intent FIFO and optimistic scale painting.** Ride intents
   (`scale` ±1 per tap, `pause`, `resume`, `next`, `reopen`, notice actions)
   are queued and sent in order, one command in flight; only modes stay
   latest-wins (`#pendingMode`). The sum of unconfirmed scale taps is painted
   on top of the last DTO (`scalePercent + #pendingScale`, bounds 50…200,
   paused = inert). A refusal is an ordinary answer: the failed intent type is
   cleared, the screen falls back to the last DTO, the ride stays mounted and
   the cause lands in the reserved notice box (same shape as a refused mode
   switch).

9. **Start path, multiple instances and BLE contention (#281, #282, #286).**
   * The window first: `setup` only manages a `Startup` (`startup.rs`).
     `Startup::open_bounded(data_dir, STARTUP_BUDGET = 500 ms)` runs
     `Shell::open` on a worker thread and answers `Ready(Shell)`,
     `Opening(slot)` (still opening — a second instance holds the store
     lock) or `Failed(ErrorDto)` with the readable reason. No `.expect` on
     the start path: a failed start reaches the UI error screen. Every
     command handler takes `startup.shell(STARTUP_WAIT = 2 500 ms)?` on its
     `spawn_blocking` thread; a timeout is a retryable "the store is still
     opening — another StatsBiker window may be using it".
   * The start reconnect is not in `setup`: `Shell::open`/`from_runtime`
     make no device call. Remembered devices are registered as `connecting`
     (control first) and `Shell::start_remembered_devices()` queues them to
     the `sb-device` lane; each connect/optional control request is recorded
     through `SessionHost::complete_reconnect_remembered` on the session
     lane. `go` does not wait for the radio: a `connecting` control trainer
     is treated like a `lost` one (record-only until it is `ready`).
   * Shutdown is bounded everywhere: `Drop for BleTrainer` sets a shutdown
     flag, sends `Command::Shutdown` and waits `SHUTDOWN_GRACE = 500 ms` for
     the worker's acknowledgement (the worker checks the flag in the
     remembered-device lookup loop and before every command); a missed
     grace detaches the thread. The I/O lanes, the poller, the tick timer
     and the session lane use the same bounded `done`-signal pattern.
   * Multiple instances are supported — **no single-instance plugin**.
     Every SQLite connection sets `busy_timeout(3 s)` before its pragmas;
     `journal_mode` is only set when it is not already `wal` (with a retry
     on `SQLITE_BUSY`); each migration step takes `BEGIN IMMEDIATE`, reads
     `PRAGMA user_version` inside the transaction, re-checks "newer than
     supported" under the lock and applies/skips accordingly. One ride
     belongs to one process: the store's sequence guard refuses a foreign
     sample batch non-retryably, surfaced as "this ride is being recorded by
     another StatsBiker window".
   * BLE contention is an ordinary `lost`/`degraded` device plus an honest
     note (#286): `PortError::Busy(&'static str)` is a classification made
     at the adapter (`classify_contention`, never a raw OS string). A busy
     refusal marks the device `busy` at once; three consecutive failures of
     a device that paired and worked before mark it `noAnswer`; a successful
     connect clears the note. `DeviceLineDto.contention` carries the word
     (`busy` / `noAnswer`) to the Home, pre-ride and Devices device lines,
     and the copy says another program **may** be using it — never that one
     is. A busy refusal in a command answers the same sentence as a
     retryable `ErrorDto` (the Pair failed state shows it).

## Consequences

* `sb-shell-laptop` no longer has a lock that can be held across fsync or BLE;
  the property is structural. A command waits at most the running in-memory
  transition plus the SQLite commit of the message ahead of it — never a
  device (measured in `tests/shell_threading_service.rs`, E5).
* The ride-protocol rows are unchanged: the UI still sends one `step_scale(±1)`
  per tap and the ladder target for the store is the intent in force; a
  refused write keeps the last written target in force until the ladder
  succeeds or warns.
* Tests that pinned the synchronous write outcome (existing tests of
  `pause`/`resume`/`step_scale`/`next_block` and the two refusal tests) now
  settle writes explicitly (`pump(0)` / a wait for the published setpoint)
  and assert the C4 rule: intent committed, `writtenTargetW` unchanged, retry
  armed.
* ADR-0005 is untouched: ports remain synchronous; the two-phase API is app
  orchestration.
* Follow-ups (not this ADR): a store-writer lane if E5's numbers on the
  operator device show the commit dominating; adapter-owned parallel
  connections if the start-up measurement of #281 needs them; batching a
  multi-step scale gesture into one row only by explicit operator wish.

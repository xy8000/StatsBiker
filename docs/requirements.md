# StatsBiker — requirements analysis for v1

**Status:** draft for review · **Date:** 4 December 2026 · **Supersedes:** nothing
**Companion document:** [`market-analysis.md`](market-analysis.md)

This is a requirements analysis, not a design. It states what the product must
do and how we will know it does it. Architecture, language and storage engine
are deliberately left open; the constraints that force them are in §6–§8.

---

## 1. Purpose and scope

StatsBiker is a self-hosted home-trainer application for one athlete. Its
subject is the **ride as a time series**: what the trainer and sensors produced,
second by second, and what that data means over weeks and seasons. Its second
subject is the **connection** that produces that series — the part every
competitor hides and every athlete eventually curses.

The product is delivered as two clients over one data set:

- an **app** for iOS and Android, used next to the bike in **workout mode**;
- a **laptop client** for Windows, macOS and Linux, where the **graph and
  analysis** surfaces live, and which can also control a trainer.

Both talk to a **self-hosted server** that is the system of record. A ride
started on the app appears on the laptop with the same identity and the same
samples; a workout inspected on the laptop can be ridden from the app.

**In scope for v1:** device capture and control, live graphs, a folder-based
workout library with generated previews and pre-start adjustment, durable ride
storage, analysis, sync to Intervals.icu (and read-only Garmin import where
access allows), and self-hosted operation.

**Out of scope, permanently:** maps, routes, virtual worlds, social features.
See §10.

### 1.1 How to read this document

| Layer | Meaning | Lives in |
|---|---|---|
| Capability | A lasting area of product responsibility, 5–7 total | §3 |
| Feature | A discrete, testable behaviour with a stable ID and priority | §4 |
| Story | A user-facing slice of must-have features with executable acceptance criteria | §5 |
| NFR | A measurable quality target | §6 |

Priorities: **must** = v1 cannot ship without it; **should** = designed for now,
may land in v1.x; **could** = backlog, no commitment.

Feature IDs are permanent. A feature is never renumbered; if it is dropped it is
marked withdrawn and its ID is not reused.

### 1.2 Roles

| Role | Description |
|---|---|
| **Athlete** | The single operator, on the bike or reviewing a ride. |
| **Operator** | The same person wearing the admin hat: deploys, backs up, configures sync. |
| **Tester** | Executes the Given/When/Then criteria, including fault injection. |

The product is single-user by design; multi-athlete support is an open question
(§11, Q6), not an assumption.

---

## 2. What the research changed

The market analysis (§6 of the companion document) found four things that shape
this requirements set:

1. **Device robustness is an opening, not a checkbox.** No competitor publishes
   reconnect behaviour or gap provenance. It therefore gets its own capability
   (CAP-01) with more must-have features than any other, and an NFR set with
   numbers a tester can measure.
2. **Live and post-ride graphs are usually different products.** Keeping one
   time-series model behind both is a core bet (CAP-02, CAP-05, PLT-03).
3. **Sync is where trust dies.** Intervals.icu already de-duplicates by file
   hash and accepts an `external_id`; the client-side queue, conflict policy and
   audit trail are therefore requirements, not polish (CAP-06).
4. **Workout execution is table stakes but preview and pre-start editing are
   not.** The operator's decision to make templates folder-based, pre-rendered
   and adjustable before Start is a differentiator worth specifying precisely
   (CAP-03, §8).

---

## 3. Capability map

| ID | Capability | Definition | Why it exists |
|---|---|---|---|
| CAP-01 | Ride capture and device connectivity | Acquire a complete, correctly timestamped record from trainers and sensors and keep it alive through disconnects, dropouts and protocol differences. | Every graph and every sync is only as good as the capture; device failure is the dominant real-world failure mode. |
| CAP-02 | Live view and graphs | Show the ride while it happens at the density the context allows: glanceable on the app, graphical on the laptop. | The graph is the product; the live and post-ride views must share one model or they will disagree. |
| CAP-03 | Workout library and execution | Turn a folder of templates into previewable, adjustable, executable sessions. | Trainer control is only useful if there is a workout to execute, and a preview prevents riding the wrong one. |
| CAP-04 | Ride persistence and history | Store every ride losslessly, make it addressable forever, and expose it in history and export. | Data ownership is the reason to self-host; a ride that cannot be exported is not owned. |
| CAP-05 | Analysis | Answer training questions across rides with reproducible computations over stored streams. | A graph over time is the core promise; a single-ride summary is not analysis. |
| CAP-06 | Interoperability and sync | Move rides and workout structure to and from external services without duplication, silent overwrite or lost work. | The athlete already lives in Intervals.icu and Garmin; sync failures erode trust faster than missing features. |
| CAP-07 | Platform, self-hosting and operations | Run the app and laptop client over one operator-owned data set, with mode-appropriate layouts and no cloud dependency. | Workout mode and analysis mode are different physical contexts; self-hosting is non-negotiable. |

Feature counts and v1 commitment:

| Capability | Features | must | should | could | Stories |
|---|---|---|---|---|---|
| CAP-01 | 16 | 12 | 3 | 1 | 13 |
| CAP-02 | 13 | 10 | 1 | 2 | 6 |
| CAP-03 | 17 | 14 | 2 | 1 | 8 |
| CAP-04 | 10 | 7 | 3 | 0 | 4 |
| CAP-05 | 9 | 4 | 4 | 1 | 3 |
| CAP-06 | 14 | 9 | 4 | 1 | 8 |
| CAP-07 | 13 | 10 | 3 | 0 | 4 |
| **Total** | **92** | **66** | **20** | **6** | **46** |

---

## 4. Capabilities and features

### CAP-01: Ride capture and device connectivity

**Definition:** acquire a complete, correctly timestamped record of a ride from
smart trainers and sensors, and keep that record alive through disconnects,
dropouts and protocol differences.

**Why it exists:** the time series is the product, and the connection is where
it is lost. The protocol reality (§7) makes this harder than it looks: FTMS
carries no absolute timestamp and the server is forbidden from buffering data
across a link loss, so the client is the only place a gap can be recorded
honestly.

| ID | Pri | Behaviour |
|---|---|---|
| DEV-01 | must | Discover and pair BLE trainers exposing FTMS (service `0x1826`), read Feature (`0x2ACC`), Indoor Bike Data (`0x2AD2`) and Control Point (`0x2AD9`), and report missing characteristics before the ride starts. |
| DEV-02 | must | Discover and pair BLE sensors for heart rate (`0x180D`), cycling power (`0x1818`), cadence and speed, independently of the trainer. |
| DEV-03 | should | Discover and control ANT+ FE-C trainers through an ANT+ USB stick on the laptop client, including target power and resistance pages. |
| DEV-04 | must | Assign every connected device a role (control, power, cadence, heart rate, speed), resolve each metric from an explicit priority order, and show the resolved source. |
| DEV-05 | must | Drive every device through one explicit state machine (idle, scanning, connecting, ready, degraded, reconnecting, lost, closed) and expose the current state per device. |
| DEV-06 | must | Detect a sample gap (no data within twice the expected period), keep recording everything else, mark the gap with start, end and cause, and never block the UI. |
| DEV-07 | must | Reconnect automatically with backoff (1, 2, 4, 8 s, capped at 15 s), re-request FTMS control permission, re-apply the last target, and record every attempt. |
| DEV-08 | must | Switch control mode during a ride between ERG, resistance level and free/simulation without interrupting the recording. |
| DEV-09 | must | Run trainer calibration or spin-down where supported (FTMS opcode `0x13` or the vendor procedure), show progress and result, and store it with device identity and timestamp. |
| DEV-10 | must | Keep a per-ride connection log (connect, disconnect, error codes, control timeouts, calibration results) exportable as JSON and plain text. |
| DEV-11 | should | Remember paired devices and reconnect to them at ride start, preferring the last successful role assignment. |
| DEV-12 | could | Support vendor-specific trainer services (Wahoo CPS, Tacx FE-C over BLE, Elite) behind the same device interface where FTMS is incomplete. |
| ERG-01 | must | Drive every ERG target through one setpoint state machine (requested, applied, drift, retrying, warned, diverted, resolved); re-write the same target up to three times at 1, 2 and 4 s after a transient failure, never retry a permanent error, and record every attempt with time, target, acknowledgement and outcome (§9.2, §9.4). |
| ERG-02 | must | Decide that a target was not taken over by either detection rule in §9.3 — sustained deviation beyond `max(10 W, 5% of target)` over a 5 s window after settling, or an acknowledged write that leaves measured power within 5 W of its pre-write value for 10 s — and classify the fault as transient or permanent. |
| ERG-03 | must | Acknowledge and resolve an open setpoint notice automatically within 2 s of the connection being restored and control re-acquired, once the target has been re-applied and measured power has stayed inside the band for 5 s, without a user click, recording the acknowledgement as automatic (§9.8). |
| ERG-04 | should | Write every setpoint write, retry, fault decision and notice transition to the per-ride connection log (DEV-10) with timestamps and error codes. |

**Robustness stance:** a lost control link must never stop the recording. The
system degrades from "control + record" to "record", says so on screen, and
keeps trying. A lost sensor must never invalidate the ride. Nothing is
interpolated and presented as measured.

### CAP-02: Live view and graphs

**Definition:** show the ride as it happens, at the density the context allows —
a glanceable workout screen on the app, a graph workspace on the laptop.

**Why it exists:** mid-interval, the athlete can read six numbers and nothing
else; after the ride, the same data must support exploration. Both views read
the same series so they cannot disagree.

| ID | Pri | Behaviour |
|---|---|---|
| LIVE-01 | must | Provide a workout-mode screen on the app with at most six metrics (target power, actual power, cadence, heart rate, interval remaining, total time), legible at arm's length without scrolling. |
| LIVE-02 | must | Provide a live multi-series graph on the laptop (power, heart rate, cadence, target power) with a rolling window of at least 10 minutes and the whole ride on demand. |
| LIVE-03 | must | Show target versus actual power as two visually distinct traces plus a numeric delta, updated with every sample. |
| LIVE-04 | must | Show interval progress: current block, elapsed and remaining, next target, and repeat index (for example 3 of 8). |
| LIVE-05 | must | Allow the athlete to mark a lap or interval with one action, stored with a ride-relative timestamp. |
| LIVE-06 | must | Show data freshness per source and a visible stale indicator within 2 s of a dropout. |
| LIVE-07 | should | Let the athlete choose which metrics and graphs are visible per layout, persisted per client. |
| LIVE-08 | could | Alert audibly and visually when actual power leaves the target band for more than 5 s. |
| LIVE-09 | could | Provide a read-only live view on a second device on the same network. |
| NTC-01 | must | Model every Race Mode notice with severity, cause, phase (warm-up or after the first interval), tone flag, primary and secondary action and lifecycle (raised, acknowledged, resolved), shared unchanged by app and laptop under the parity contract (§9.5). |
| NTC-02 | must | Render notices in a dedicated notice rail — a reserved, fixed-height region that exists whether or not a notice is present — so the value row and the chart plot area never move, shrink or are covered (§9.6). |
| NTC-03 | must | Sound a tone for a warm-up notice when audio is enabled, always paired with the visual notice and never as the only signal, and sound no tone once the workout has entered the first interval (§9.5). |
| NTC-04 | must | Render notice actions in three fixed slots — Pause, Aim, Sim, in that order and at equal size — and never reorder, insert or resize them when priority changes; resolve emphasis only through the theme's primary, secondary and tertiary action tokens, so no screen hard-codes primary styling (§9.7). |

### CAP-03: Workout library and execution

**Definition:** turn a folder of workout templates into previewable, adjustable,
executable sessions.

**Why it exists:** a smart trainer is only useful when something tells it what
to do. The library must be inspectable at a glance, editable before the first
pedal stroke, and honest about what will be ridden.

| ID | Pri | Behaviour |
|---|---|---|
| WKT-01 | must | Treat a configured folder as the library: every valid template file in it appears without an import step, and removing a file removes it from the library without touching ride history. |
| WKT-02 | must | Define a native template format expressing ordered segments, repeat groups, target power (absolute or % FTP), target cadence and labels. |
| WKT-03 | must | Render a thumbnail profile for every template in the library list, generated at load time from the template data. |
| WKT-04 | must | Render a full-size profile in the template detail view with segment boundaries, targets and repeat-group brackets. |
| WKT-05 | must | Generate every preview from the parsed template model at runtime; store no per-template images and permit no template to reference a hand-made profile image. |
| WKT-06 | must | Allow the repeat count of a repeat group to be changed before Start in whole blocks only, through an integer control. |
| WKT-07 | must | Allow total workout duration to be changed before Start within template-defined bounds, by selecting the whole-block repeat count that comes closest to the requested duration. |
| WKT-08 | must | Reject fractional repeat counts and out-of-range durations at the model level, returning the nearest valid value and the reason. |
| WKT-09 | must | Recompute and display estimated duration, total work (kJ) and load after every pre-start adjustment, labelled as estimates. |
| WKT-10 | must | Update the full profile and the duration and load figures within 100 ms of any pre-start adjustment, so what is shown before Start is exactly what executes. |
| WKT-11 | must | Execute the adjusted workout in ERG mode with a defined target ramp and smoothing policy, a configurable cadence window, and target changes applied at segment boundaries. |
| WKT-12 | must | Support pause and resume, skip to next block, and step back one block during execution, recording each intervention in the ride. |
| WKT-13 | should | Validate templates on load and report actionable errors (missing target, zero-length segment, malformed or multiple repeat groups, unreachable FTP reference) without hiding the rest of the library. |
| WKT-14 | should | Import ZWO, ERG and MRC files into the native model, preserving repeat groups where the source expresses them. |
| WKT-15 | could | Provide an in-app editor that writes the native format back to the folder. |
| ACT-01 | must | Route a setpoint notice's actions from the two conditions in §9.7: offer Pause as the primary action only when the workout is still in warm-up and the fault is recoverable, otherwise offer Sim as the primary action; offer Aim Mode as the secondary action in both cases; perform the chosen action in one click without dismissing the notice. |
| ACT-02 | must | Define the three actions without ending the ride: Pause stops the workout clock and releases the ERG target, keeping the notice until resume; Aim keeps the target as a displayed aim and stops ERG enforcement; Sim releases ERG into free/simulation (DEV-08). Each action is recorded as an intervention and recording continues. |

The template model, render rules and adjustment algorithm are specified in §8.

### CAP-04: Ride persistence and history

**Definition:** store every ride losslessly, make it addressable forever, and
expose it in history and export.

**Why it exists:** self-hosting is only meaningful if the data survives the
process that wrote it. A crash, a power cut or a bad migration must not cost a
ride.

| ID | Pri | Behaviour |
|---|---|---|
| DATA-01 | must | Append every sample to a durable log as it arrives, committing at least once per second, so a power cut loses at most the last uncommitted second. |
| DATA-02 | must | Finalise a ride exactly once into an immutable summary (start, end, duration, work, averages, zones, intervals, devices, gaps) with a stable ride ID. |
| DATA-03 | must | List history with date, duration, work and sync state, filterable by date range and template. |
| DATA-04 | must | Show a ride detail view with the full stream graph, interval table, device list and gap provenance. |
| DATA-05 | must | Export any ride as FIT (primary), TCX and CSV, reproducing stored samples without resampling. |
| DATA-06 | must | Keep raw samples separate from derived metrics so analysis can be recomputed after a formula change without touching the raw record. |
| DATA-07 | should | Detect and merge duplicate rides (same start and device set, or same content hash) without discarding either raw log. |
| DATA-08 | should | Allow trimming, renaming and annotating a ride as a new revision rather than mutating the raw log. |
| DATA-09 | should | Apply a retention policy (default: keep raw forever) with export-before-delete and explicit confirmation. |
| DATA-10 | must | Back up the ride store and restore it into a fresh instance with identical ride IDs and summaries. |

### CAP-05: Analysis

**Definition:** answer training questions across rides with reproducible
computations over stored streams.

**Why it exists:** a single ride is an anecdote. The product's claim is the
graph over time — power curves, zone distribution, trends, comparisons — computed
locally from data the athlete owns.

| ID | Pri | Behaviour |
|---|---|---|
| ANA-01 | must | Compute and chart a mean-maximal power curve for any date range, with durations from 1 s to 60 min. |
| ANA-02 | must | Compute time in zone from configurable zone models (FTP-based and heart-rate-based) per ride and per range. |
| ANA-03 | must | Show per-interval statistics (duration, average and max power, NP, cadence, heart rate) for every interval and repeat group. |
| ANA-04 | should | Chart fitness, fatigue and form (CTL, ATL, TSB) over a date range from stored rides. |
| ANA-05 | should | Compare two or more rides aligned by elapsed time or by interval structure. |
| ANA-06 | must | Filter any analysis by date range, template and tags, and state the active filter on the chart. |
| ANA-07 | should | Track season and career best efforts at standard durations. |
| ANA-08 | should | Expose a read-only query API for stored streams and derived metrics so analysis can be scripted. |
| ANA-09 | could | Export any chart as an image with its filter and date stamp. |

### CAP-06: Interoperability and sync

**Definition:** move rides and workout structure to and from external services
without duplication, silent overwrite or lost work.

**Why it exists:** the athlete already uses Intervals.icu and Garmin. Sync that
retries badly, duplicates a ride or overwrites an edit is worse than no sync,
because it destroys trust in the record.

| ID | Pri | Behaviour |
|---|---|---|
| SYNC-01 | must | Upload finished rides to Intervals.icu through its documented API using the activity file endpoint and the ride's stable `external_id`. |
| SYNC-02 | must | Persist a sync queue locally so a ride finished offline stays queued across restarts and uploads when connectivity returns. |
| SYNC-03 | must | Make every upload idempotent: retries and duplicate triggers must not create a second remote activity, and local state records the remote ID. |
| SYNC-04 | must | Detect duplicates before upload (already synced, same content hash) and suppress them with a visible already-synced state. |
| SYNC-05 | must | Apply an explicit conflict policy when the remote copy differs (edited remotely, deleted remotely, remote ID missing): never overwrite silently, and default to keeping local and flagging for review. |
| SYNC-06 | must | Retry failed syncs with backoff (1 m, 5 m, 30 m, 2 h, 6 h), honour HTTP 429 and `Retry-After`, and stop retrying on permanent authentication errors. |
| SYNC-07 | must | Show per-ride and per-destination sync state (queued, uploading, synced, conflict, failed) plus an audit log with timestamps and error text. |
| SYNC-08 | must | Provide a manual re-sync and repair action per ride and destination that is safe to run repeatedly. |
| SYNC-09 | must | Store service credentials encrypted at rest, never in logs, and support rotation without losing the queue. |
| SYNC-10 | should | Import activities from Garmin Connect through the free Personal API (pull-only, JSON and FIT) and de-duplicate them against local rides. |
| SYNC-11 | should | Upload rides to Strava within its application rate limits and record the upload ID. |
| SYNC-12 | should | Map fields explicitly per destination (name, description, privacy, sport type) with per-destination defaults and an opt-out per field. |
| SYNC-13 | should | Propagate deletions as tombstones so a ride deleted locally is not re-uploaded by a later replay. |
| SYNC-14 | could | Push structured workouts to Garmin through the Training API (business tier), only if that access is obtained and the terms accepted. |

**Direction of travel:** local is authoritative for rides the athlete recorded
here. A remote edit is information, not an instruction. A remote deletion is a
conflict, not a delete. This is the opposite of most "sync" buttons.

### CAP-07: Platform, self-hosting and operations

**Definition:** run the app and the laptop client over one operator-owned data
set, with mode-appropriate layouts and no cloud dependency.

**Why it exists:** the two clients exist for different physical situations. The
app is mounted on the bars; the laptop is on a desk. They must not diverge on
facts, only on presentation.

| ID | Pri | Behaviour |
|---|---|---|
| PLT-01 | must | Ship an app for iOS and Android that can capture a ride, control a trainer over BLE and run the workout-mode layout. |
| PLT-02 | must | Ship a laptop client for Windows, macOS and Linux that provides the graph and analysis layouts and can control a trainer over BLE and, where a dongle is present, ANT+. |
| PLT-03 | must | Enforce a data-parity contract: same ride ID, timestamps, sample values, interval boundaries, summary metrics and sync state on both clients, within the tolerances in §6. |
| PLT-04 | must | Provide two layouts over the same data: workout mode (large numbers, minimal chrome, no analysis panels) and analysis mode (multi-panel graphs, tables, filters), selected by context and overridable. |
| PLT-05 | must | Allow a ride to start and finish with no network connection, storing locally and syncing later, with no feature other than sync blocked. |
| PLT-06 | must | Deploy the server as a self-hosted stack (Docker Compose, persistent volume, no external service required) with documented backup and upgrade steps. |
| PLT-07 | should | Discover the server on the local network and pair a client with a short-lived code, without manual IP entry. |
| PLT-08 | must | Authenticate the single operator on every client and protect the API; no anonymous write access. |
| PLT-09 | must | Version the stored schema and migrate forward automatically, with a documented rollback and a backup taken before migration. |
| PLT-10 | should | Expose health, version and queue-depth endpoints plus structured logs for the operator. |
| PLT-11 | must | Send no telemetry and make no third-party network call by default; every outbound destination is operator-configured. |
| PLT-12 | must | Detect and state client capabilities (BLE available, ANT+ available, background recording allowed) rather than failing at the first device call. |
| PLT-13 | should | Refuse incompatible client and server versions with a clear message instead of risking data corruption. |

The layout and parity contract is specified in §8.1.

---

## 5. Stories

Every must-have feature is covered by at least one story below. A story may
cover several features; the `Covers` line is the traceability link. The
criteria are written to be executed by a tester with the listed equipment,
including where the test must inject a fault.

### 5.1 Device robustness (CAP-01)

#### ST-DEV-01 — Pair an FTMS trainer and see resolved sources
*Covers: DEV-01, DEV-02, DEV-04*

> As the athlete I want to pair my trainer once and see which device supplies
> each number so that I trust what I train on.

- **Given** an FTMS trainer is powered and advertising within range
- **When** I select it in Devices and confirm
- **Then** the client reaches `ready` within 10 s, reads the Feature characteristic, displays the supported power and resistance ranges, assigns the trainer the control role, and shows the resolved power, cadence and speed sources
- **And** if a separate power meter is also connected, the chosen priority is shown explicitly rather than inferred

#### ST-DEV-02 — Refuse control on a read-only FTMS device
*Covers: DEV-01, DEV-05, PLT-12*

> As the athlete I want to know immediately when a device cannot be controlled
> so that I do not start a workout that will not change resistance.

- **Given** a BLE device advertises service `0x1826` but has no Control Point `0x2AD9`
- **When** I select it as the trainer
- **Then** it is labelled read-only, ERG and resistance controls are disabled with a reason, recording is still allowed
- **And** starting a workout that requires ERG warns before Start rather than failing at the first target change

#### ST-DEV-03 — Trainer power cycle in the middle of an interval
*Covers: DEV-05, DEV-06, DEV-07*

> As the athlete I want a trainer hiccup to cost me seconds, not the ride.

- **Given** I am riding in ERG at 200 W with the trainer connected
- **When** trainer power is cut for 15 s and then restored
- **Then** the ride keeps recording throughout, the gap is stored with start, end and cause
- **And** the client reconnects within 10 s of the trainer advertising, re-requests control permission, re-applies 200 W, and shows `reconnecting` then `ready`
- **And** no second ride or segment is created

#### ST-DEV-04 — Heart-rate sensor dropout
*Covers: DEV-06, LIVE-06*

> As the athlete I want a dead strap to be visible but not disruptive.

- **Given** an HR sensor is paired and streaming
- **When** no HR sample arrives for 5 s
- **Then** the HR field shows a stale state within 2 s, a gap is recorded, and power and cadence keep updating
- **And** no modal dialog appears, and the stale state clears automatically when samples resume

#### ST-DEV-05 — Spin-down calibration succeeds and fails
*Covers: DEV-09*

> As the athlete I want calibration to be a guided, recorded procedure so that
> a bad calibration is not silently baked into my training.

- **Given** the trainer reports spin-down support
- **When** I start calibration
- **Then** the client shows the required warm-up, the spin-down progress and a success result, and stores the result with device ID, timestamp and target speed range
- **And** when the procedure fails or times out, it reports the trainer's reason, stores the failure, and offers retry or explicit skip
- **And** ERG cannot start until calibration succeeds or I explicitly skip it

#### ST-DEV-06 — Trainer and power meter disagree
*Covers: DEV-04, DEV-08*

> As the athlete I want to choose which power source is authoritative without
> reconnecting anything.

- **Given** the trainer and a separate power meter both report power
- **When** I set the power meter as the priority source
- **Then** every displayed and recorded power value switches to the meter within 2 s, the trainer remains the control device, and both sources stay labelled
- **And** the change is written to the ride so the source of each stream is auditable

#### ST-DEV-07 — Change control mode mid-ride
*Covers: DEV-08*

> As the athlete I want to drop out of ERG without ending the ride.

- **Given** ERG is holding 180 W
- **When** I select resistance level 30%
- **Then** the trainer receives the resistance command, ERG enforcement stops, recording continues without a gap, and the mode change is logged with a timestamp

#### ST-DEV-08 — Start with no devices
*Covers: DEV-05, PLT-12*

> As the athlete I want the app not to dead-end when a battery is flat.

- **Given** no trainer or sensor is available
- **When** I start a ride
- **Then** the client offers recording without devices and does not crash or spin
- **And** a device that appears later can be added mid-ride without ending it

#### ST-DEV-09 — Connection diagnostics after a messy ride
*Covers: DEV-10*

> As the operator I want evidence of what the link did so that I can fix the
> cause instead of guessing.

- **Given** a ride with two reconnects and one control timeout
- **When** I export diagnostics
- **Then** the JSON contains every connect and disconnect with timestamp and error code, each control command timeout, calibration results and device identifiers
- **And** the plain-text export is readable without tooling

#### ST-DEV-10 — Screen lock and backgrounding
*Covers: DEV-06, PLT-12, DATA-01*

> As the athlete I want to lock the phone on the bike and not lose the ride.

- **Given** a ride is recording
- **When** the screen locks for 2 minutes and the app is backgrounded
- **Then** recording continues where the platform permits it, and on return the gap list shows exactly which samples were missed
- **And** if the OS suspended BLE, the client says so explicitly instead of showing stale numbers as live

### 5.2 Live view (CAP-02)

#### ST-LIVE-01 — Read the workout screen at arm's length
*Covers: LIVE-01, LIVE-03, LIVE-04*

> As the athlete I want six big numbers, not a dashboard.

- **Given** a workout is running
- **When** I glance at the app from the bars
- **Then** target power, actual power, cadence, heart rate, interval remaining and total time are visible without scrolling, at a legible size
- **And** the target-versus-actual delta and the repeat index (for example 3 of 8) are visible in the same view

#### ST-LIVE-02 — Inspect the live series on the laptop
*Covers: LIVE-02, LIVE-03*

> As the athlete I want to see the shape of the effort while it is happening.

- **Given** a ride is streaming to the laptop
- **When** I open the live graph
- **Then** power, heart rate and cadence render as separate series with a target-power overlay, at a rolling window of at least 10 minutes
- **And** I can switch to the whole ride so far without stopping the recording
- **And** the newest sample appears within 200 ms of arrival

#### ST-LIVE-03 — Mark a lap and see freshness
*Covers: LIVE-05, LIVE-06*

> As the athlete I want to mark a moment and know the numbers are current.

- **Given** a ride is running with two sensors
- **When** I tap Mark lap
- **Then** a lap boundary is stored with the ride-relative timestamp and appears in the interval list immediately
- **And** each source displays the age of its last sample, with a stale badge within 2 s of a dropout

### 5.3 Workout library and pre-start adjustment (CAP-03)

#### ST-WKT-01 — Browse the library offline with real previews
*Covers: WKT-01, WKT-02, WKT-03, WKT-04, WKT-05*

> As the athlete I want to recognise a workout from its shape before opening it.

- **Given** the template folder contains 12 templates and the device is in airplane mode
- **When** I open the library
- **Then** all 12 appear, each with a profile thumbnail generated from its own segments and targets
- **And** opening one shows a full profile with segment boundaries, target lines and repeat brackets
- **And** no network request is made and no stored image is used

#### ST-WKT-02 — Change the interval count in whole blocks
*Covers: WKT-06, WKT-09, WKT-10*

> As the athlete I want 6 × 8 instead of 4 × 8 without editing the file.

- **Given** a template with a 4-repeat block of 8 minutes work and 4 minutes recovery, plus fixed warm-up and cool-down
- **When** I change the repeat count to 6
- **Then** the duration increases by exactly two work-plus-recovery blocks, the work and recovery durations are unchanged, and the warm-up and cool-down are unchanged
- **And** the profile shows six work blocks and the duration, work and load estimates update within 100 ms

#### ST-WKT-03 — A fractional interval count is impossible
*Covers: WKT-06, WKT-08*

> As the operator I want the constraint enforced in the model, not just hidden
> in the UI.

- **Given** a template with a repeat group
- **When** I type `3.5` into the repeat-count field, or send `3.5` directly to the adjustment API
- **Then** the value is rejected with a message naming the nearest valid integers (3 and 4), and no adjusted plan is produced
- **And** no code path can start a workout with a non-integer repeat count

#### ST-WKT-04 — Change the total length
*Covers: WKT-07, WKT-08, WKT-09*

> As the athlete I want to say "I have 75 minutes" and get the closest honest
> workout.

- **Given** a 60-minute template whose repeat block is 12 minutes and whose warm-up and cool-down total 16 minutes
- **When** I request 75 minutes
- **Then** the system selects the whole-block count that comes closest (5 blocks, 76 minutes), applies it, and displays both the requested and achieved duration with the 1-minute delta
- **And** the warm-up and cool-down are byte-identical to the template
- **And** requesting a duration below warm-up plus cool-down plus one block is rejected with the minimum shown

#### ST-WKT-05 — What is shown before Start is what is ridden
*Covers: WKT-10, WKT-11, WKT-12*

> As the athlete I want no surprises between the preview and the first interval.

- **Given** I have adjusted the repeat count and total duration
- **When** I press Start
- **Then** the executed segment table matches the previewed plan exactly in count, order and target
- **And** a checksum of the previewed plan equals the checksum of the executed plan
- **And** pausing, skipping forward and stepping back are each recorded as interventions with timestamps

#### ST-WKT-06 — ERG target changes at the boundary
*Covers: WKT-11, WKT-12*

> As the athlete I want the target to change when the block changes, not before
> or after.

- **Given** a workout with a 5-minute block at 200 W followed by a 5-minute block at 260 W
- **When** the boundary is reached
- **Then** the new target is sent once, within 1 s of the boundary, with the defined ramp, and the displayed target changes at the same moment
- **And** when the trainer rejects a target, the error is shown, the previous target is retained, and the recording continues

### 5.4 Failure handling in Race Mode (CAP-01, CAP-02, CAP-03)

#### ST-ERG-01 — A retry repairs the target silently
*Covers: ERG-01, ERG-02, ERG-04*

> As the athlete I want a transient trainer hiccup fixed without a notice or a
> flicker on screen.

- **Given** I am in Race Mode in the second interval at 220 W with the trainer connected and settled
- **When** the client writes 220 W, the trainer returns one operation-failed response, and the retry 1 s later is applied with measured power settling inside 5% of 220 W
- **Then** no notice is raised, the target trace and the value row do not change state, and the ride continues without a pause or gap
- **And** the connection log records both the failed write and the successful retry with timestamps, target and error code

#### ST-ERG-02 — Exhausted retries raise a warning
*Covers: ERG-01, ERG-02, NTC-01*

> As the athlete I want to be told when the trainer has stopped following the
> workout, not to discover it from a flat power trace.

- **Given** I am in Race Mode at a 220 W target, the trainer acknowledges control writes, and measured power stays at 150 W
- **When** the 10 s accepted-write check finds no change and all three retries fail
- **Then** a warning notice appears in the notice rail naming the cause (`no_response`), the target, the measured power and the attempt count
- **And** it is visible within 500 ms of the final failed attempt and no later than 15 s after the first fault decision
- **And** the workout keeps running and the ride keeps recording until I choose an action

#### ST-ERG-03 — Reconnection acknowledges without a click
*Covers: ERG-03, NTC-01*

> As the athlete I want the warning to clear itself when the trainer comes back,
> because my hands are on the bars.

- **Given** a setpoint notice is open because the trainer stopped answering
- **When** the trainer reconnects, control permission is re-acquired, the target is re-applied, and measured power stays inside the band for 5 s
- **Then** the notice is acknowledged and resolved within 2 s without any click, the tone stops, and the log records `acknowledged_by = system`
- **And** if I had chosen Pause, the notice clears but the workout remains paused until I resume
- **And** if I had chosen Aim or Sim, the automatic acknowledgement does not switch the workout back to ERG

#### ST-NTC-01 — Tone in the warm-up, no tone after the first interval
*Covers: NTC-01, NTC-03, ERG-02*

> As the athlete I want an audible nudge only while I am still warming up and
> can afford to look up.

- **Given** a setpoint fault exhausts its retries while the workout is still in the warm-up
- **When** the notice is raised with audio enabled
- **Then** a tone sounds with the visual notice, the visual notice states the same cause and actions, and muting audio leaves the visual notice unchanged
- **And** when the same fault occurs after the first work interval has begun, the notice is identical but no tone sounds
- **And** in both cases the notice is never conveyed by sound alone

#### ST-NTC-02 — A notice never moves the numbers or the graph
*Covers: NTC-02, LIVE-01, LIVE-02*

> As the athlete I want the notice to have its own place, so the number I am
> chasing does not jump when something goes wrong.

- **Given** the workout screen is showing the value row and, on the laptop, the live chart
- **When** a notice is raised, replaced by a second notice, and then resolved
- **Then** the bounding boxes of the value row and the chart plot area are identical in all four states (empty rail, notice, second notice, resolved), with zero layout shift in those regions
- **And** the notice is fully contained in the rail and overlaps neither region
- **And** the result holds on the app in portrait and landscape and on the laptop, at default and 200% text scaling

#### ST-NTC-03 — Actions keep their slots when priority flips
*Covers: NTC-04, NTC-01, ACT-01*

> As the athlete I want the buttons to stay where my thumb learned them, even
> when the app changes its mind about which one matters.

- **Given** a notice with C1 and C2 true, Pause primary, Aim secondary and Sim tertiary in slots 1, 2 and 3
- **When** C2 flips to false and Sim becomes primary, or the next notice is raised with Sim primary
- **Then** each of the three buttons keeps an identical rect — same position, order, width, height and label — and only the resolved theme variant token changes
- **And** nothing outside the action group moves: the rail height, the value row and the chart plot area keep their bounding boxes
- **And** the negative case fails: a screen that applies primary emphasis to a notice action outside the theme token is rejected by the token assertion and by review, not accepted as a visual difference

#### ST-ACT-01 — Pause is primary and Aim is secondary
*Covers: ACT-01, ACT-02, WKT-12*

> As the athlete I want the safe action first and the compromise second.

- **Given** a setpoint fault is raised during the warm-up and the trainer still answers control traffic (C1 and C2 true)
- **When** I look at the notice
- **Then** Pause is the primary action and Aim Mode is the secondary action, both reachable in one click with no confirmation dialog
- **When** I click Pause
- **Then** the workout clock stops, the ERG target is released, the notice stays in the rail, and the pause is recorded as an intervention
- **And** choosing Aim instead keeps the target displayed as an aim, stops ERG enforcement and keeps recording

#### ST-ACT-02 — Sim is primary when a condition is not met
*Covers: ACT-01, ACT-02*

> As the athlete I want the fallback to match whether pausing or holding a
> target still makes sense.

- **Given** a setpoint fault occurs after the first interval has begun (C1 false), or during the warm-up with a permanent error or a lost control permission (C2 false)
- **When** the notice is raised
- **Then** Sim is the primary action and Aim Mode is the secondary action, and Pause is not offered as the primary action
- **When** I click Sim
- **Then** ERG is released into free/simulation control, the target remains visible as a reference, the ride keeps recording, and the mode change is recorded as an intervention
- **And** a permanent fault raises the notice on first observation, without the three retries

### 5.5 Persistence and history (CAP-04)

#### ST-DATA-01 — Power cut during a ride
*Covers: DATA-01, DATA-02, DATA-06*

> As the operator I want a pulled plug to cost at most a second.

- **Given** a ride has been recording for 20 minutes
- **When** power is cut to the machine running the capture
- **Then** after restart the ride is recovered up to at most 1 s before the cut, with a recorded gap
- **And** the summary is recomputed from the recovered raw log, and no duplicate ride is created

#### ST-DATA-02 — Export and re-import without drift
*Covers: DATA-05*

> As the athlete I want the exported file to be the ride, not a summary of it.

- **Given** a finished ride with 5,400 samples
- **When** I export FIT and import it into a FIT validator or Intervals.icu
- **Then** sample count, start time, duration and average power match the local record within 0.1%
- **And** TCX and CSV exports contain the same timestamps and values

#### ST-DATA-03 — Find and inspect a ride
*Covers: DATA-03, DATA-04*

> As the athlete I want to get from "that session in March" to the gap that
> explains it in three clicks.

- **Given** 200 stored rides
- **When** I filter by date range and template and open a result
- **Then** the list updates without a full reload, and the detail view shows the stream graph, interval table, device list and every gap with its cause

#### ST-DATA-04 — Restore a backup into a clean instance
*Covers: DATA-10, PLT-09*

> As the operator I want a restore I can trust before I need it.

- **Given** a backup of a store with 200 rides
- **When** I restore it into a fresh instance with the same server version
- **Then** all 200 ride IDs and summaries are identical, and a spot-checked ride has identical samples
- **And** the restore is refused with a clear message if the backup schema is newer than the server

### 5.6 Analysis (CAP-05)

#### ST-ANA-01 — Power curve for a date range
*Covers: ANA-01, ANA-02, ANA-06*

> As the athlete I want my best efforts for a period, not for one ride.

- **Given** rides across three months
- **When** I select that range and open the power curve
- **Then** the curve shows mean maximal power from 1 s to 60 min, the active date range is printed on the chart, and changing the range recomputes it
- **And** the same range can be switched to time in zone for the selected zone model, with the model named on the chart

#### ST-ANA-02 — Interval table for a workout
*Covers: ANA-03*

> As the athlete I want to see whether each repeat actually hit the target.

- **Given** a ride with 6 repeats
- **When** I open the interval table
- **Then** each repeat shows duration, average and max power, NP, cadence and heart rate, grouped by repeat, with the target alongside
- **And** the table matches the interval boundaries recorded during the ride

#### ST-ANA-03 — Compare two rides
*Covers: ANA-05, ANA-06*

> As the athlete I want to know if the same workout is getting easier.

- **Given** two rides from the same template
- **When** I compare them aligned by interval
- **Then** power, cadence and heart rate are overlaid per interval, with the delta shown numerically
- **And** the comparison states which rides and which alignment were used

### 5.7 Sync (CAP-06)

#### ST-SYNC-01 — A finished ride uploads once, automatically
*Covers: SYNC-01, SYNC-03, SYNC-07*

> As the athlete I want to stop thinking about uploads.

- **Given** Intervals.icu is configured and the network is up
- **When** I finish a ride
- **Then** it is queued immediately, uploaded within 60 s, and marked synced with the remote ID stored
- **And** the per-ride view shows the destination, the time and the remote ID

#### ST-SYNC-02 — Finish offline, sync days later
*Covers: SYNC-02, SYNC-06*

> As the athlete I want a basement with no signal to be a non-event.

- **Given** the server has no connectivity
- **When** I finish a ride and restart the server twice
- **Then** the ride remains queued with its original timestamp, and uploads automatically when connectivity returns
- **And** no manual action is required, though a manual retry is available

#### ST-SYNC-03 — Duplicate upload is impossible
*Covers: SYNC-03, SYNC-04*

> As the operator I want a retry after a timeout to be safe.

- **Given** an upload that timed out after the remote side accepted it
- **When** the retry runs, or I press Sync twice
- **Then** only one remote activity exists, identified by the same `external_id`, and the local record points at it
- **And** the second attempt is reported as already synced, not as a new upload

#### ST-SYNC-04 — Remote copy was edited
*Covers: SYNC-05, SYNC-07*

> As the athlete I want a conflict to be shown, never silently resolved.

- **Given** a ride synced to Intervals.icu and then edited there
- **When** the next sync compares the two
- **Then** the ride is marked conflict, the differing fields are listed, local data is retained, and no upload overwrites the remote edit
- **And** I can choose keep local, keep remote metadata, or detach, and the choice is written to the audit log

#### ST-SYNC-05 — Remote copy was deleted
*Covers: SYNC-05, SYNC-13*

> As the athlete I want a remote delete to be a question, not an instruction.

- **Given** a synced ride that was deleted on Intervals.icu
- **When** sync runs
- **Then** the local ride remains, the state shows remote missing, and it is not automatically re-uploaded
- **And** re-upload happens only after an explicit repair action, which records a new remote ID

#### ST-SYNC-06 — Rate limit and server error
*Covers: SYNC-06, SYNC-07*

> As the operator I want the queue to respect the service, not hammer it.

- **Given** the destination returns HTTP 429 with `Retry-After: 120`
- **When** the sync worker sees the response
- **Then** it does not retry before 120 s, the ride stays queued, and the wait is visible
- **And** a subsequent 500 is retried on the backoff schedule, while a 401 stops retrying and asks for credentials

#### ST-SYNC-07 — Bad credentials recover cleanly
*Covers: SYNC-06, SYNC-08, SYNC-09*

> As the operator I want a wrong key to be obvious and fixable.

- **Given** an invalid API key
- **When** sync runs
- **Then** the ride is marked failed with an authentication reason, no retry storm occurs, and the key is not printed in logs
- **And** after I replace the key, manual re-sync uploads the queued ride without duplication

#### ST-SYNC-08 — Audit trail
*Covers: SYNC-07, SYNC-08*

> As the operator I want to reconstruct exactly what was sent and when.

- **Given** a ride with one failed and one successful attempt
- **When** I open its sync history
- **Then** every attempt is listed with timestamp, destination, outcome, HTTP status and error text, and the manual repair is listed as a distinct actor

### 5.8 Platform and self-hosting (CAP-07)

#### ST-PLT-01 — The same ride on both clients
*Covers: PLT-01, PLT-02, PLT-03*

> As the athlete I want the laptop to show the ride the app recorded, exactly.

- **Given** a ride recorded on the app
- **When** I open it on the laptop
- **Then** the ride ID, start time, sample count, every sample value, interval boundaries and summary match
- **And** the summary differs by no more than 0.1% where a platform-specific float path exists

#### ST-PLT-02 — Workout mode and analysis mode are different rooms
*Covers: PLT-04, LIVE-01*

> As the athlete I want the bike screen to be calm and the desk screen to be dense.

- **Given** the app and the laptop are both open on the same ride
- **When** I view the app
- **Then** it shows the workout layout with at most six metrics, no analysis panels and no chart chrome
- **And** the laptop shows the analysis layout with graphs, tables and filters
- **And** both can be overridden to the other layout, with the choice remembered per client

#### ST-PLT-03 — Self-host with no internet
*Covers: PLT-05, PLT-06, PLT-08, PLT-11*

> As the operator I want the stack to come up on an isolated network.

- **Given** a machine with Docker Compose and no internet access
- **When** I deploy the stack, record a ride and open analysis
- **Then** everything except sync works, and a network capture shows no outbound connection to any third party
- **And** sync remains queued until a destination is configured and reachable
- **And** an unauthenticated write to the API is rejected while an authenticated session from the paired client succeeds

#### ST-PLT-04 — One control authority
*Covers: PLT-03, PLT-12, DEV-05*

> As the athlete I want two clients not to fight over the trainer.

- **Given** the app holds trainer control during a workout
- **When** I open the laptop and try to set a target
- **Then** the laptop shows read-only live data and states that the app holds control
- **And** taking control requires an explicit handover, after which the app becomes read-only within 2 s

---

## 6. Non-functional requirements

Numbers are v1 targets. Each has a verification method; a target without a
method is a wish. Measurement conditions: one trainer at 1 Hz, one HR strap,
phone screen on, laptop on mains power.

| ID | Area | Requirement | Target | Verification |
|---|---|---|---|---|
| NFR-01 | Capture rate | Store every notification received; support at least 1 Hz and up to 4 Hz per source; timestamp resolution 1 ms; no resampling. | 0 samples dropped while connected | Compare source notification count with stored sample count over a 10-minute ride |
| NFR-02 | Power-loss loss | Maximum ride data lost when power is cut. | ≤ 1 s | Pull power at a random point; count recovered samples versus a parallel reference recording |
| NFR-03 | Reconnect | Time from a device advertising again to `ready`, with control re-acquired. | p50 ≤ 5 s, p95 ≤ 10 s | 20 forced power cycles; measure each |
| NFR-04 | Staleness | Time from a missed sample to a visible stale indicator. | ≤ 2 s | Disconnect a sensor; measure screen change |
| NFR-05 | Control timeout | Every control command has a bounded wait; no unbounded UI block. | 2 s timeout, ≤ 3 retries | Inject a non-responding control point |
| NFR-06 | Gap definition | A gap is declared when no sample arrives within twice the expected period; gaps are stored with cause. | 100% of gaps recorded | Fault injection: 5 s, 30 s, 5 min |
| NFR-07 | Ride length | Continuous capture without restart. | 12 h | Soak test with synthetic source |
| NFR-08 | Clock | Monotonic timestamps within a ride; wall-clock offset recorded at start; drift corrected. | ≤ 50 ms drift per hour | Compare against NTP-synced reference over 4 h |
| NFR-09 | Live latency | Sample receipt to on-screen update. | ≤ 200 ms p95 | Instrumented source with known send time |
| NFR-10 | Graph performance | Frame time with a 3-hour ride loaded at 1 Hz. | ≤ 16 ms per frame | Profiler trace while panning and zooming |
| NFR-11 | Preview performance | Thumbnail generation for 50 templates; profile update after an adjustment. | ≤ 200 ms total; ≤ 100 ms update | Stopwatch and frame trace |
| NFR-12 | Data parity | Same ride on app and laptop: sample values identical; summaries equal. | 0 differing samples; ≤ 0.1% summary | Automated comparison of exported records |
| NFR-13 | Offline tolerance | Capture and analysis without network; queue durability. | 100% local; queue survives 30 days and 10 restarts | Airplane mode for 30 days with 20 rides |
| NFR-14 | Sync latency | Ride finish to successful upload when online. | ≤ 60 s p95 | 20 rides, measured from finish event |
| NFR-15 | Retention | Default raw retention; no automatic deletion. | Indefinite by default, ≥ 10 years capacity | Restore a 10-year synthetic store |
| NFR-16 | Backup | RPO and restore time for a 5-year store. | RPO ≤ 24 h; restore ≤ 30 min | Timed restore drill |
| NFR-17 | Storage | Compressed storage per ride-hour at 1 Hz with 8 channels. | ≤ 5 MB | Measure after 100 ride-hours |
| NFR-18 | Platforms | Supported clients. | iOS 17+, Android 12+, Windows 10+, macOS 13+, Ubuntu 22.04+ | Device matrix run |
| NFR-19 | Startup | Cold start to usable workout screen; laptop to usable history. | App ≤ 2 s; laptop ≤ 5 s | Stopwatch, 10 runs |
| NFR-20 | Security | Transport and credential protection. | TLS 1.2+; credentials encrypted at rest; never logged | Log inspection and storage inspection |
| NFR-21 | Control authority | Exactly one client may hold trainer control. | 1 writer, N readers; handover ≤ 2 s | Two-client test |
| NFR-22 | No cloud dependency | Product works with no internet and no third-party account. | All features except sync | Isolated-network test |
| NFR-23 | Accessibility | Contrast, scaling, status not conveyed by colour alone. | WCAG 2.1 AA; 200% text scaling | Audit plus manual check |
| NFR-24 | Data integrity | Checksums per log segment; fsync at least every second; verify on read. | 0 undetected corruptions in fault injection | Corrupt a segment deliberately; expect detection |
| NFR-25 | API | Versioned JSON API with stable error codes. | `/v1`, documented codes | Contract tests |
| NFR-26 | Testability | Device layer can be driven by a simulated source implementing FTMS semantics and fault modes. | Simulator covers connect, drop, delay, malformed, permission loss | CI runs the story-level device tests against it |
| NFR-27 | Notice layout stability | A notice occupies its own reserved rail; the value row and the chart plot area must not move, resize or be occluded when a notice appears, is replaced, changes its primary action or disappears. | 0 layout shift in the metrics and chart regions; identical bounding boxes (0 px); no overlap | Measure element boxes and diff screenshots in four rail states (empty, notice, second notice, resolved) on app portrait and landscape and on the laptop, at 100% and 200% text, plus a priority flip |
| NFR-28 | Fault-to-notice latency | Time from the fault decision (§9.3) to a visible notice and tone onset; and from the first out-of-band evidence to the notice when retries are exhausted. | Decision to notice ≤ 500 ms p95 (1 s max); first evidence to notice ≤ 15 s p95 | Simulated trainer with scripted no-response and drift; instrument timestamps at source, decision and render |
| NFR-29 | Notice accessibility | Every tone has an equivalent visual notice; the tone is never the only signal; the visual notice is complete with audio muted; no tone after the first interval. | 100% of notices; WCAG 2.1 AA; tone ≤ 2 s, once per notice | Manual matrix with audio on and off, screen reader and 200% scaling; verify silence after the first work interval |
| NFR-30 | Action slot stability | Notice actions keep three fixed slots (Pause, Aim, Sim) in a fixed order and size; a priority flip changes only the theme variant resolved for emphasis. | Each button's rect identical before and after the flip (0 px); only the resolved theme token differs; no reorder, insert or resize | Measure all three rects across the four C1/C2 permutations and assert the computed token; review rejects any screen that hard-codes primary emphasis |

---

## 7. Protocol reality check

The three device paths are not interchangeable. This section states what each
actually gives, what it costs, and what "robust" has to mean for it. The FTMS
facts below are from the Bluetooth SIG Fitness Machine Service 1.0.1
specification [S24]; source IDs refer to the table in
[`market-analysis.md`](market-analysis.md#sources).

### 7.1 Comparison

| Dimension | BLE FTMS | ANT+ FE-C | Vendor-specific |
|---|---|---|---|
| Transport | BLE GATT, service `0x1826` | ANT 2.4 GHz, device type 17 | BLE vendor services, or FE-C over BLE |
| Hardware needed | Phone or laptop with BLE | ANT+ USB stick on laptop; ANT+ radio on some Android phones; not iOS | Same as BLE |
| Telemetry | Indoor Bike Data `0x2AD2`, flags-driven fields | 4 Hz pages | Varies |
| Control | Control Point `0x2AD9`: request control `0x00`, target power `0x05`, resistance, simulation, start/stop `0x07`/`0x08` | FE-C control pages: target power, basic resistance, simulation | Vendor opcodes |
| Calibration | Optional spin-down `0x13`; support not guaranteed | Spin-down supported by many trainers | Vendor procedure |
| Timestamps | None; client must timestamp on receipt | Page counter, no wall clock | Varies |
| Failure signature | GATT disconnect, control permission lost (`0xFF` status), command timeout | Channel search loss, message loss | Disconnect, vendor error |
| Platform reach | iOS and Android native; browser only on Chromium | Laptop-first; poor phone reach | Device-specific |
| Cost | None beyond the device | Dongle and driver; test matrix | Engineering and reverse engineering |

### 7.2 BLE FTMS — what it gives and what it costs

**Gives:** one standard service for data and control; works from a phone with no
dongle; explicit capability discovery via the Feature characteristic; a
documented control point with a response/indication path; a standard status
channel that reports control-permission loss.

**Costs and traps:**

- **No timestamps.** The specification is explicit that the service provides no
  date-time information, and that a server must not store data across a link
  loss [S24]. The client is the only place a gap can be recorded. This is why
  DEV-06 exists and why the gap record is a first-class part of the ride.
- **Control is a lease, not a property.** Control permission is granted per
  connection, can be revoked by the trainer's own UI or by another client, and
  is reported as `Control Permission Lost`. It must be re-requested after every
  reconnect (DEV-07).
- **Calibration is optional.** Spin-down is an optional opcode (`0x13`), not a
  mandatory feature; feature detection must precede the UI (DEV-09).
- **Notification rate is device-dependent.** The spec mandates no fixed sample
  rate. NFR-01 requires storing what arrives rather than assuming 1 Hz.
- **OS behaviour differs.** Background BLE on iOS, Android's power management
  and desktop adapter quirks all produce different failure modes; PLT-12
  requires stating capabilities rather than assuming them.

**What robust means here:** request control before the first command; serialise
one in-flight control command; time out at 2 s; keep only the latest target
when busy; re-request control on reconnect; treat a missing optional feature as
normal; record every disconnect with its GATT error; never show a stale value
as live.

### 7.3 ANT+ FE-C — what it gives and what it costs

**Gives:** a mature control profile with 4 Hz telemetry, low and predictable
latency, and broad trainer support. Channel search and device-number persistence
are well understood. It is the natural laptop path.

**Costs:** it needs a radio. That means an ANT+ USB stick and driver on the
laptop, an ANT+-capable Android phone at best, and no iOS path without extra
hardware. Channel configuration is more intricate than GATT, message loss must
be tolerated, and there is no pairing UX to lean on.

**What robust means here:** scan and acquire a channel with a bounded search;
persist the device number and retry it first; tolerate missed pages without
declaring a disconnect; fall back between control pages when a trainer rejects
one; keep the same state machine and gap semantics as BLE.

### 7.4 Vendor-specific paths

Older trainers and some advanced features (deep calibration, firmware-specific
modes) exist only in vendor services. Supporting them multiplies the test
matrix and ties the product to firmware behaviour that can change without
notice. They are a `could` (DEV-12): the standard path must never depend on a
vendor adapter, and a vendor adapter must be isolated behind the same interface
and feature-flagged.

### 7.5 The combined stance

"Robust" is not a protocol property; it is an application property. Across all
three paths it means:

1. one explicit state machine per device, visible to the athlete;
2. capability discovery before any control UI;
3. a timeout on every command and no unbounded wait;
4. reconnect with backoff and control re-acquisition;
5. gaps recorded with cause, never interpolated into the data;
6. a diagnostics record that survives the ride;
7. degradation to recording when control fails;
8. a simulator that can inject drop, delay, malformed and permission-loss
   faults in CI.

---

## 8. Platform contract and workout specification

### 8.1 App and laptop: one data set, two layouts

The operator's decision is settled: the product is an app **and** a laptop
client, sharing one data set, with different layouts by mode.

| Concern | Workout mode (app) | Analysis mode (laptop) | Contract |
|---|---|---|---|
| Primary use | On the bars, mid-interval | At a desk, after the ride | Context-selected, overridable |
| Metrics | ≤ 6 large numbers | Multi-panel, configurable | Same values, different density |
| Graphs | None or one minimal target trace | Full multi-series, pan/zoom | Same underlying series |
| Input | One-tap lap, pause, skip | Filters, comparisons, export | Same commands, different affordances |
| Trainer control | May hold the lease | May hold the lease | Exactly one writer (NFR-21) |
| Offline | Full capture | Full analysis of local data | Both work without network |

**Identical across clients, always:** ride ID, start and end time, every sample
timestamp and value, interval boundaries, template identity and adjusted
structure, summary metrics, gap list, device set and sync state.

**May differ:** layout, number of visible metrics, chart density, typography,
input method, and which client currently holds trainer control.

**Parity is enforced, not hoped for:** both clients read the same canonical
record from the server, or from the local queue before sync. A client may cache
but may not invent a summary. NFR-12 makes divergence a test failure.

### 8.2 Template model

A template is a file in the configured folder, parsed into this model:

```
name:      "4 x 8 threshold"
sport:     bike
ftp_ref:   280 W            # optional; % targets resolve against athlete FTP if absent
segments:
  - { type: warmup,  duration: 600 s, target: { kind: ramp, from: 50%, to: 70% }, cadence: 90 }
  - repeat: 4
    block:
      - { type: work,     duration: 480 s, target: { kind: power, value: 100% }, cadence: 95 }
      - { type: recovery, duration: 240 s, target: { kind: power, value: 55%  }, cadence: 85 }
  - { type: cooldown, duration: 360 s, target: { kind: ramp, from: 60%, to: 40% } }
```

The block above is an illustrative shape, not literal YAML syntax.

A repeat group is the only adjustable structure in v1. A template may declare at
most one adjustable repeat group: a second one is a validation error with an
actionable message, because two independent repeat controls make the duration
intent ambiguous. Templates without a repeat group have a fixed duration and a
disabled duration control.

### 8.3 Preview specification

Two renders, one source:

| Render | Where | Must show | Must not |
|---|---|---|---|
| Thumbnail | Library list | Block silhouette over time, relative height by target, repeat-group grouping, and a cadence line where the template defines cadence | Text below 12 px, axes, legends |
| Full profile | Detail view | Time axis, power axis in W and % FTP, segment boundaries, target line or ramp, repeat brackets with count, cadence as a secondary line, segment labels | Hand-placed annotations that are not derived from the model |

Both are produced by one render function `render(template, adjustments) → scene`.
The function is pure: same inputs, same scene. No per-template image is stored
or referenced (WKT-05). The test is mechanical: change a target in the file and
the preview must change; delete every cache and the preview must regenerate
identically.

### 8.4 Pre-start adjustment

Two controls, one adjusted plan:

1. **Repeat count (whole blocks).** Integer, `1..99`, default from the template.
   No fractional value exists in the model, the UI or the API (WKT-08). A
   stepper changes by one; a text field validates and returns the nearest valid
   integers on rejection.
2. **Total duration (intent).** The athlete requests a wall-clock length. The
   system selects the whole-block count whose duration is closest to the
   request, within `[warm-up + cool-down + 1 block, 8 h]`. It then displays the
   achieved duration and the delta. Warm-up and cool-down are never modified.

Precedence: the control edited last wins; the other is recomputed and shown as
derived. There is no state in which the two controls disagree about the plan.

Recomputed on every change (WKT-09): achieved duration, total work in kJ, and a
load estimate using the athlete's FTP. The load figure is labelled an estimate
because it depends on a model, not a measurement.

Everything updates within 100 ms (WKT-10). Start executes the adjusted plan
object itself, not a re-parse of the file, so preview and execution cannot
diverge.

### 8.5 Adjustment examples

| Template | Request | Result | Why |
|---|---|---|---|
| 4 × (8 min work + 4 min recovery), 16 min fixed | 6 repeats | 6 blocks, +24 min | Whole blocks only |
| Same, 16 min fixed | 75 min total | 5 blocks, 76 min, delta +1 min | Nearest whole block to 75 min |
| Same, 16 min fixed | 20 min total | Rejected; minimum 28 min | Below one block plus fixed segments |
| Same | 3.5 repeats | Rejected; nearest 3 or 4 | No fractional blocks |
| No repeat group | Any duration | Control disabled, reason shown | Nothing to scale |

---

## 9. Failure handling in Race Mode: ERG setpoint and notices

Race Mode is the brief's name for workout execution with ERG enforcement
(WKT-11): the client holds the trainer lease, writes a target power, and the
trainer is expected to hold it. This section specifies what happens when the
trainer does not take the target over. It adds one control loop (the ERG
setpoint), one notice model and one reserved layout region. It does not change
the template model (§8.2), the preview-equals-execution checksum (§8.4) or the
ride record.

The design rule is one sentence: **no wrong number, no moved graph, no silent
failure.** Detection, retry and escalation are explicit states, and every notice
has a fixed place to live.

### 9.1 Terms

| Term | Meaning |
|---|---|
| Race Mode | Workout execution with ERG enforcement: the client holds the trainer lease and writes each target power. |
| Aim Mode | The target power stays displayed and recorded as the aim, but ERG enforcement stops; the athlete controls resistance or gears. |
| Sim | Free/simulation control (DEV-08): the trainer follows simulated resistance; no target is enforced. |
| Setpoint | One target power for one segment, as written to the trainer. |
| Settling time | 6 s after a target write is acknowledged, or the end of the defined target ramp if that is later. |
| Disturbance | A setpoint fault that is permanent or survives the retry budget. A single failed write that a retry repairs is not a disturbance and raises no notice. |
| Notice | The structured message about a disturbance: cause, phase, tone flag, actions and lifecycle. |
| Notice rail | The reserved layout region that hosts notices, present whether or not a notice exists (§9.6). |

### 9.2 ERG setpoint state machine

The setpoint has seven states. A target is **applied** only when the write is
acknowledged *and* measured power is inside the band after settling;
acknowledgement alone is not application. That distinction is the whole point of
the requirement.

```
                 target change
                      │
                      ▼
 idle ──────────▶ requested ──ack + inside band after settling──▶ applied
                      │                                            │
        permanent     │                                  D1 or D2 │
        error         ▼                                            ▼
                   warned ◀──── retries exhausted ─────────── retrying
                      │                                         │  ▲
                      │                        retry 1, 2, 4 s  │  │ success
                      │                                         ▼  │
                      │                                      (retry)
        user action   │
                      ▼
                  diverted (paused | aim | sim) ──resume / new segment──▶ requested
```

| State | Meaning | Entered from | Leaves to |
|---|---|---|---|
| `idle` | No ERG target is being enforced: before Start, in Aim or Sim, or after the ride ends. | — | `requested` on the first target or on resume |
| `requested` | Target written; waiting for acknowledgement (at most 2 s) and then for the settling window (6 s). One command in flight only. | `idle`, `applied` (new target), `diverted` (resume) | `applied` once acknowledged and inside the band after settling; `retrying` on a transient error; `warned` on a permanent error |
| `applied` | Acknowledged and measured power inside the band after settling. | `requested`, `retrying` | `drift` on D1 or D2; `requested` at the next target |
| `drift` | The detection rule has fired on an applied target. No notice yet. | `applied` | `retrying` for a transient fault; `warned` for a permanent fault |
| `retrying` | Attempt *n* of 3 in progress; the athlete sees no notice. | `drift` | `applied` on success (silent close); `warned` when the budget is exhausted |
| `warned` | Notice raised; retries stopped; waiting for an action or restoration. | `retrying`, `requested` (permanent error) | `diverted` on an action; `resolved` on automatic acknowledgement |
| `diverted` | Pause, Aim or Sim chosen; notice remains until resolved. | `warned` | `idle` on Aim or Sim; `requested` on resume in ERG; `resolved` at ride end |
| `resolved` | Notice acknowledged and closed. | `warned`, `diverted` | `idle` or `requested`, according to the active mode |

Transition rules:

1. A new target replaces any pending target; the machine restarts at
   `requested` and the retry count resets. Only the latest target is ever
   applied (§7.2).
2. Pause freezes the machine and stops the retry clock; resume re-enters
   `requested` with the same target. Skip and step-back (WKT-12) behave like a
   new target.
3. A link loss suspends the machine in `drift` or `retrying` and hands recovery
   to DEV-07. On `ready`, the retry count resets and the last target is
   re-applied through `requested`.
4. Ride end closes the machine. An open notice is recorded as unresolved; no
   notice can outlive its ride.
5. Failure handling never alters the executed plan: the segment list, targets
   and checksum are exactly those previewed (§8.4). Pauses, mode changes and
   skipped blocks are recorded as interventions, as WKT-12 requires.

### 9.3 What counts as "not taken over"

Detection uses the resolved power source (DEV-04), 1 s samples, median values to
reject single-sample spikes, and two rules. The band is
`B = max(10 W, 5% of target)`.

| Rule | Name | Condition | Fault code |
|---|---|---|---|
| D1 | Steady deviation | From the end of the settling time, the median measured power over a rolling 5 s window differs from the target by more than `B`, with cadence inside the configured cadence window for at least 80% of that window. | `deviation` |
| D2 | Accepted write, no response | For a write that changes the target by at least 15 W: 10 s after acknowledgement, the median power over the last 5 s differs from the median over the 5 s before the write by less than 5 W. The trainer said yes and did nothing. | `no_response` |

D2 is evaluated first for target changes and catches the case the requirement
names — the ERG target is accepted but resistance does not change. D1 covers a
target that was applied and then drifted (wheel slip, heat, a trainer leaving
ERG on its own).

Neither rule fires, and no fault is recorded, when any of these hold:

- cadence is below the low bound of the configured cadence window (the athlete
  stopped or is spinning down);
- the target is still inside its settling time;
- the target is 0 W, the workout is paused, or the mode is Aim, Sim or
  resistance;
- the trainer reports calibration or an explicit device fault;
- the resolved power source is stale (LIVE-06).

A fault clears only after 5 s back inside the band (hysteresis). A cleared fault
does not reopen a notice that was already acknowledged.

Fault classification decides the path:

| Fault code | Signature | Class | Retry |
|---|---|---|---|
| `deviation` | D1 | transient | yes |
| `no_response` | D2 | transient | yes |
| `write_timeout` | No response or indication within 2 s | transient | yes |
| `operation_failed` | FTMS response `0x03` | transient | yes |
| `link_lost` | GATT disconnect or ANT+ channel loss | transient, delegated to DEV-07 | resume after `ready` |
| `unsupported` | FTMS response `0x01` | permanent | no |
| `invalid_parameter` | FTMS response `0x02`, or target outside the advertised range | permanent | no |
| `not_permitted` | FTMS response `0x04`, control permission lost | permanent until re-acquired | no blind retry; one re-request per DEV-07 |
| `device_fault` | Trainer-reported fault or over-temperature | permanent for the session | no |

### 9.4 Retry policy

| Parameter | Value |
|---|---|
| Initial write | One per target change |
| Response timeout | 2 s per write, as NFR-05 |
| Retries | 3, for transient faults only |
| Delay after failure | 1 s, 2 s, 4 s |
| Value re-written | The identical target; no ramp restart, no smoothing reset |
| Escalation | After the third retry fails, enter `warned` |
| Budget | At most 15 s from the first fault decision to the notice |
| Permanent faults | No retry; warn on first observation |
| Reconnect | Counter resets; DEV-07 re-applies the last target |
| Logging | Every attempt with time, target, acknowledgement or error, and outcome (ERG-04) |

Retries are deliberately silent. A 1 s hiccup must not make the graph flicker or
push a notice at an athlete mid-interval; the operator's own criteria require a
silent success case (ST-ERG-01). Silence is bounded: three attempts, 15 s, and
then the notice is mandatory. A retry never changes the target, never pauses the
clock and never writes a gap.

### 9.5 Notice model

| Field | Content |
|---|---|
| `notice_id` | Stable, unique within the ride |
| `severity` | `warning` in v1; one level, no colour-only distinction |
| `cause` | Fault code from §9.3 |
| `phase` | `warmup` or `after_first_interval`, evaluated when raised and frozen for the life of the notice |
| `tone` | True iff `phase = warmup` and audio is enabled |
| `primary_action`, `secondary_action`, `tertiary_action` | `pause` or `sim`, `aim`, and the remaining action. These set emphasis only; the three slots never move (NTC-04). |
| `target_w`, `measured_w`, `attempts` | The numbers shown to the athlete |
| `block_index` | Segment executing when the fault was decided |
| `raised_at`, `acknowledged_at`, `acknowledged_by` | Ride-relative timestamps; `acknowledged_by` is `athlete` or `system` |
| `state` | `raised`, `acknowledged`, `resolved` |

Text rules: one sentence of cause, the target and measured power, the attempt
count, and the two actions. No modal, no toast, no sheet. The notice is two
lines at default text size and wraps inside the rail at larger sizes.

Lifecycle: `raised` → `acknowledged` when the athlete activates an action or the
system acknowledges on restoration → `resolved` when the mode change is in
effect or the target is confirmed. Choosing an action acknowledges the notice but
does not close it; the rail keeps showing the chosen mode until the fault clears
or the ride ends. Automatic acknowledgement on restoration closes it directly
(§9.8). A notice cannot be dismissed without an action, because dismissal would
hide the fact that the target is not being followed.

### 9.6 The notice rail

The rail is a fixed layout slot, allocated at layout time, never created on
demand:

| Client and layout | Position | Reserved height |
|---|---|---|
| App, workout mode, portrait | Full-width band between the value row and the control bar | 64 pt |
| App, workout mode, landscape | Full-width band below the value row | 56 pt |
| Laptop, live workout layout | Full-width band at the top of the chart panel, above the plot area | 56 px |

Rules:

1. The slot exists when no notice is present and is not reclaimed. Empty space
   is the price of a stable graph.
2. Height depends only on layout and the accessibility text-size setting, never
   on notice text, cause or action labels. A text-size change is a layout
   change; a notice is not.
3. Content is clipped or wrapped inside the rail. It never overlays the value
   row or the chart.
4. One notice is visible at a time. Further notices queue behind a count badge
   inside the rail; they do not stack, scroll the page or open a panel.
5. No toast, snackbar, modal or sheet may carry a §9 notice on either client.
6. Resolution leaves the same empty slot at the same height.

NFR-27 makes this testable: identical bounding boxes and zero layout shift in
the value row and the chart plot area across the four rail states.

### 9.7 Actions and the two conditions behind "Pause is primary"

The brief names one condition and implies a second. Both are pinned here as
predicates evaluated when the notice is raised.

| Condition | Definition |
|---|---|
| **C1 — first interval not reached** | The workout clock is before the start of the first work segment: the active segment is warm-up, or no work segment has begun. A template with no warm-up makes C1 false from Start. C1 is frozen for the life of the notice. |
| **C2 — fault recoverable** | The device is `ready`, control permission is held, and the fault class is not permanent (§9.3). The trainer still answers; the retry path can be reopened by a resume. C2 is re-evaluated on every device state change. |

C1 is the operator's own condition and does double duty: it decides the tone
(§9.5) and whether Pause may be primary. C2 is this document's reading of the
second condition; it is flagged in Q12, not settled. C2 is re-evaluated while
the notice is open: if it flips to false (the link drops, permission is lost),
the notice re-routes to Sim as primary without being re-raised or re-toned.

| C1 (warm-up) | C2 (recoverable) | Primary | Secondary | Tertiary |
|---|---|---|---|---|
| true | true | **Pause** | Aim | Sim |
| true | false | **Sim** | Aim | Pause |
| false | true | **Sim** | Aim | Pause |
| false | false | **Sim** | Aim | Pause |

| Action | Clock | ERG | Target display | Ride |
|---|---|---|---|---|
| Pause | Stops; resumes where it stopped | Released; trainer set to 0 W | Target remains, marked paused | Recording continues |
| Aim | Continues | Enforcement off; resistance or gears left to the athlete | Target shown as the aim, delta still computed | Recording continues |
| Sim | Continues | ERG off; free/simulation control (DEV-08) | Target shown as a reference, not enforced | Recording continues |

Each action is one click, with no confirmation dialog: the athlete is mid-ride.
Each is recorded as an intervention with timestamp and block index, and none of
them ends the ride (ACT-02, WKT-12).

**Fixed action slots.** All three actions are always present, in the same three
slots, in the same order. Priority changes emphasis, never position.

| Slot | Action | Order | Size | Emphasis |
|---|---|---|---|---|
| 1 | Pause | First | Equal to the other slots | Theme token: `primary`, `secondary` or `tertiary` |
| 2 | Aim | Second | Equal | Theme token |
| 3 | Sim | Third | Equal | Theme token |

1. The slots are allocated when the layout is built, not when the priority is
   computed. The notice re-uses the same slots for every permutation in the
   table above.
2. A priority change writes only the resolved theme variant for each slot. It
   does not reorder, insert, remove or resize a button, and it never changes the
   action group's width.
3. No screen, component or platform style may hard-code primary emphasis.
   Emphasis is resolved from the theme's `notice.action.primary`,
   `notice.action.secondary` and `notice.action.tertiary` tokens; a screen that
   styles a primary button outside the theme fails review and the UI test.
4. Emphasis is not colour alone (NFR-23): the variant may change weight, border
   or fill, and the label never changes.
5. The action group sits inside the rail (§9.6). A flip changes nothing outside
   it: the value row and the chart plot area keep their bounding boxes.

### 9.8 Automatic acknowledgement on restoration

Restoration is a sequence, not a single event:

| Step | Condition | Budget |
|---|---|---|
| 1 | Device reaches `ready` | — |
| 2 | Control permission re-acquired (DEV-07) | ≤ 10 s, per NFR-03 |
| 3 | Last target re-applied through `requested` → `applied` | ≤ 2 s after `ready` |
| 4 | Measured power inside the band for 5 s | 5 s |
| 5 | Notice acknowledged and resolved, no click | ≤ 2 s after step 4 |

Rules:

1. Acknowledgement is automatic only when all five steps hold. A reconnected
   trainer that still ignores the target is not "restored", and the notice stays.
2. `acknowledged_by = system` and both timestamps are written to the ride; the
   tone stops at acknowledgement.
3. If the athlete chose Pause, the notice clears but the workout stays paused.
   Automatic acknowledgement never resumes a paused workout.
4. If the athlete chose Aim or Sim, the notice clears but the mode is not
   switched back to ERG. Automatic acknowledgement is not an undo.
5. If the notice was raised for a permanent fault, restoration alone does not
   acknowledge it; the target must actually be re-applied and held.

### 9.9 Worked examples

| Situation | Detection and retry | Notice |
|---|---|---|
| Warm-up, one write timeout, retry applies at 1 s | No fault decision; logged as a failed write and a successful retry | None |
| Second interval at 220 W, trainer acknowledges writes but power stays at 150 W | D2 at 10 s (`no_response`); three retries at 1, 2, 4 s; all unchanged | Warning, no tone, Sim primary, Aim secondary; resolves on restoration |
| Warm-up ramp to 140 W, trainer drops the link mid-ramp | `link_lost`; DEV-07 reconnects and re-applies on `ready` | Warning with tone if still in warm-up; if re-application holds, acknowledged by system |

### 9.10 Traceability

| Clause | Features | NFRs |
|---|---|---|
| State machine and retry policy | ERG-01, ERG-04 | NFR-05, NFR-28 |
| Detection and fault classification | ERG-02 | NFR-04, NFR-06 |
| Notice model and tone | NTC-01, NTC-03 | NFR-23, NFR-29 |
| Reserved notice rail | NTC-02 | NFR-27 |
| Action routing and semantics | ACT-01, ACT-02 | NFR-21 |
| Fixed action slots and theme-driven emphasis | NTC-04 | NFR-30 |
| Automatic acknowledgement | ERG-03 | NFR-03, NFR-28 |

Adjacent contracts: DEV-07 supplies reconnection and re-application, DEV-08 the
mode switch, WKT-11 the ERG execution policy, WKT-12 the intervention record,
LIVE-06 staleness and PLT-03 parity.

---

## 10. Explicitly out of scope

| Out of scope | Why |
|---|---|
| **Maps** | The product's subject is the time series, not geography; a map adds a tile pipeline and a rendering stack with no analytical value. |
| **Routes** | Route files, elevation profiles and course following turn the product into a navigation tool and pull the roadmap toward content. |
| **Virtual worlds and 3D** | Content-heavy, capital-intensive, and orthogonal to graphs; competing here would produce a worse Zwift and no better data product. |
| **Social features** | Feeds, clubs, kudos and leaderboards need network effects and other people's data, both of which conflict with a single-user self-hosted system. |
| **Racing and events** | Requires live multiplayer infrastructure, anti-cheat and a community; none of it improves device robustness or analysis. |
| **Training-plan generation and coaching** | The athlete may import plans and execute workouts; prescribing them is a different product with different evidence standards. |
| **Multi-sport recording** | Running, swimming and rowing have different data models; v1 is a cycling trainer product. |
| **Payments, accounts, multi-tenant hosting** | Single-user self-hosted by design; adding tenancy changes the security and data model for no v1 benefit. |

Sync to services that happen to have maps (Strava, Garmin) is in scope; building
maps is not.

---

## 11. Open questions

These are decisions for the operator, not gaps in the analysis. Each states the
options, the consequence and a recommendation where the research supports one.

**Q1. Deployment topology: server of record, or local-first peer sync?**
Options: (a) self-hosted server is authoritative, clients cache; (b) every
client keeps a full local store and peers reconcile. (a) is simpler and matches
"self-hosted"; (b) survives a dead server but needs a CRDT or per-record
versioning for rides and workouts. Recommendation: (a) for v1, with the local
queue from SYNC-02 providing offline capture. Decision needed before the data
model is fixed.

**Q2. Which sync target is first, and in which direction?**
Intervals.icu is the only target with a documented upload API and file-hash
de-duplication, so it should be first. Garmin's free Personal tier is pull-only
(activities and health into our system), while pushing structured workouts
requires the business Training API. Decide: is v1 "Intervals.icu upload plus
Garmin import", or is Garmin read-only out of v1 entirely? Recommendation:
Intervals.icu in v1, Garmin import in v1.x, Garmin workout push only if business
access is obtained.

**Q3. Which template formats must be importable?**
The native format is required. ZWO is the de-facto exchange format and Auuki
already reads it; ERG and MRC are simple and common; Intervals.icu can supply
workouts through its API. Decide which of ZWO, ERG, MRC and Intervals.icu
download are v1 musts. Recommendation: native plus ZWO in v1, ERG/MRC in v1.x.
This changes WKT-13 and WKT-14 priorities, not the model.

**Q4. How do templates reach the laptop client?**
Options: (a) the server's template folder is the single source and clients fetch
and cache; (b) each client watches a local folder and syncs by file sync (Git,
Syncthing); (c) both, with the server folder authoritative. (a) is consistent
with Q1(a) but makes the laptop dependent on the server for the library; (b)
works offline but creates two truths. Recommendation: (a) with an offline cache
and an explicit "open local folder" escape hatch. This is genuinely undecidable
from the brief because it depends on Q1.

**Q5. What is the canonical on-disk ride format?**
Options: (a) native append-only log plus FIT export; (b) FIT as the storage
format. (a) preserves exactly what arrived, including gaps and device identity,
and keeps export lossless; (b) is portable but loses provenance and makes
append-only crash safety harder. Recommendation: (a).

**Q6. Single athlete forever, or a household?**
The brief says single-user. Multi-athlete changes authentication, FTP/zone
configuration, sync credentials and every query. Recommendation: single-user for
v1, with athlete ID present in the schema so a second athlete is an additive
change rather than a migration.

**Q7. How does the laptop client get BLE and ANT+?**
Options: (a) native shell with direct BLE and USB access; (b) browser client
plus a local bridge service for BLE/ANT+. (b) reuses web UI skills but adds a
second process and a local API to secure; (a) is one artifact but a heavier
build. This affects PLT-02, DEV-03 and the test matrix. Recommendation: decide
with the architecture spike, before PLT-02 is estimated.

**Q8. Authentication: built-in or delegated?**
Options: (a) built-in single-user password plus session tokens; (b) reverse
proxy or SSO in front. (a) is self-contained and matches "no external service";
(b) fits an existing homelab identity provider. Recommendation: (a) with a
documented "behind a proxy" mode, so both work.

**Q9. Is ANT+ a v1 must or a v1.x should?**
It costs a dongle, a driver, a second device stack and a test matrix. The laptop
is the natural home for it. Recommendation: keep DEV-03 as `should` for v1 and
promote it only if the operator's trainer or power meter is ANT+ only.

**Q10. Does a stored calibration offset get applied automatically?**
Options: (a) store and display only; (b) apply a correction to recorded power.
(b) silently changes the data and makes rides incomparable across calibration
states. Recommendation: (a); if correction is ever added, it must be a new
derived stream with the raw value retained (DATA-06).

**Q11. Who owns trainer control when both clients are open?**
The lease model in NFR-21 is specified, but the default holder is a product
decision: last client to start a workout, the app always, or an explicit
handover. Recommendation: the client that started the current workout holds it
until it releases or disconnects, with a visible handover control.

**Q12. Confirm C2, the second condition behind "Pause is primary" — OPEN.**
The brief names one condition — the workout has not yet reached the first
interval (warm-up) — and says that if either of the two conditions is not met,
Sim becomes the primary action, but it does not name the second. This document
reads C2 as: **the ERG fault is recoverable — the trainer still answers control
traffic, control permission is held, and the fault class is not permanent**
(§9.7). That reading makes Pause available while pausing still means something,
and makes Sim primary when the trainer is gone or the error is permanent.
**Is C2 correct?** If the intended second condition is something else (for
example, the athlete is still pedalling, or the target is inside the trainer's
supported range), only §9.7 and ACT-01 change; the state machine, retry policy
and notice model do not. C1 is taken verbatim from the brief and is not in
question.

---

## 12. Traceability and conventions

- Feature IDs: `DEV`, `LIVE`, `WKT`, `DATA`, `ANA`, `SYNC`, `PLT`, `ERG`, `NTC`, `ACT`, two digits.
- Story IDs: `ST-<area>-<nn>`, one per executable slice; `Covers` lists features.
- NFR IDs: `NFR-<nn>`, stable for the life of the product.
- A must-have feature without a covering story is a defect in this document;
  the coverage check is mechanical and runs before the PR is opened.
- Every issue in the repository maps to one capability and embeds its feature
  table; stories are not separate issues, because 46 story issues would
  duplicate this document and go stale independently of it.

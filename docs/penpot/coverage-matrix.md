# Design ↔ requirements coverage matrix

Read-only reconciliation of the 24 Penpot frames on `Page 1` against the 141 active features
and 7 active capabilities held in OpenProject project `statsbiker` (135). Nothing in the
design file was changed; no work package was created or edited.

- **Design source:** Penpot, `Page 1`, 12 mobile frames (390×844) and 12 laptop frames (1440×900),
  plus `COMPONENTS` (24 masters) and the MARKER board. Every frame was read child by child and
  only text and named sub-boards were used as evidence.
- **Requirement source:** OpenProject types 140 (8 capabilities, of which CAP-05 is closed) and
  136 (141 active features after the 2026-12-07 analysis cut; the three withdrawn rows DEV-09,
  LIVE-08 and LIVE-09 are kept). Nine analysis features (ANA-01…ANA-09) were deleted; ANA-10,
  ANA-11 and ANA-12 moved to CAP-04, CAP-02 and CAP-07. Test work package 310 was ignored. The
  141 active feature descriptions match `docs/requirements.md` verbatim.
- **Built:** 2026-12-07; CAP-05 cut applied the same day.

## How to read a status

| Status | Meaning |
|---|---|
| **shown** | A named element or text in the listed frame renders the behaviour or its output. |
| **partial** | The frame shows part of it; the evidence column names the missing part. |
| **missing** | No frame shows it and no element implies it. Where the feature has no user surface at all the note says so, and such a row is not counted as a design gap in §4. |
| **interaction only** | A runtime behaviour a static frame cannot display; the evidence column names the frame that implies it. |
| **dropped** | The feature was deleted with the 2026-12-07 CAP-05 cut; it carries no design and no requirement. |

A frame is never credited for something it could contain. Where a rule exists only as a shape
colour, an arc or a trace (something the text cannot confirm), the row says so and does not
claim it.

## 1. The 24 frames, one line each

| Frame | Client | What it is about |
|---|---|---|
| `01 Home` | m | Athlete name, `Start workout` and `Free ride`, a `Planned` list of two sessions dated Today and Tomorrow with generated thumbnails, a paused-ride footer (`37:30 · paused`, `Resume`) and a four-slot tab bar. |
| `02 Choose workout` | m | The library as the athlete browses it: `YOUR WORKOUTS` above one own template, then `30 / 60 / 90 / 120 MINUTES` groups, each row with name, one-line description, `50 min · Z3` meta and a thumbnail profile. No footer, no start control. |
| `03 Pre-ride check` | m | Four device rows by category with `Ready` and the product as secondary text, then `FTP 225 W`, `MAX HEART RATE 185 bpm`, `SCALE 100 %`, `DURATION 60:00` steppers, an `ERG\|SIM` segmented control and a `Back` / `GO` bar. |
| `04 Workout (gauge)` | m | The live workout: block name and `INTERVAL 6 / 7` and `TARGET 203 W` in the header, a 358×280 gauge with `218 W` and `+15 W`, a notice icon in its top-right, a 12 px zone bar, `POWER / HEART RATE / CADENCE` as NOW\|AVG, `INTERVAL LEFT 08:30` / `WORKOUT LEFT 12:30`, an `ERG\|SIM` switch, and `Back` / `Pause` / `Next`. |
| `05 Summary` | m | Post-ride summary: six stats (duration with recorded/paused split, avg and max power, work, cadence, heart rate), a zone bar, an `of which SS` line, a 164-high power+HR graph with axis values, `Synced to Intervals.icu`, and `Quit` / `Done`. No zone table, no interval table, no device line. |
| `07 Free ride` | m | A ride with no plan: `Free ride` / `Manual resistance`, a gauge with `196 W` and no target or delta, stats for power, heart rate (`N.A.`), cadence, `ELAPSED 12:41` and `RESISTANCE 42 %`, an `ERG\|SIM` switch with SIM active, and `End` / `Pause`. |
| `08 Setup` | m | The first-run permission screen: five rows (Bluetooth `Granted`, Location `Denied`, Notifications / Background activity / Battery optimisation `Not asked`) each with a purpose line, `YOUR NUMBERS` with FTP and max-HR steppers, and `Back` / `Continue`. |
| `09 Settings` | m | The settings list: `ATHLETE` (heading only, with the FTP and max-HR steppers at the bottom), `DEVICES → Paired devices 3`, `SIGNALS` with Interval countdown / Workout end / Notice tones toggles, `SYNC → Intervals.icu Connected`, `WORKOUTS → Restore starter workouts`, and `Version 0.1.0`. |
| `10 Pair device` | m | `Add device`: a `NEARBY` list of three tiles (Wahoo Kickr `Trainer`, Assioma pedals `Power`, Garmin HRM `Heart rate`), each with a three-dot score and a `Pair` link, the note `Only one trainer can control at a time.`, and `Back` / `Scan again`. |
| `11 Notice dialog` | m | Frame 04 behind a dialog: severity icon, `ERG target not taken`, `The trainer accepted the target but power did not follow for 28 s.`, and two equal actions `Pause` / `Sim`. |
| `12 Sync` | m | One destination: `Intervals.icu`, `Connected · nothing synced yet`, `SYNC PER CATEGORY` with four switches (Metadata, Workout download, Workout library, Ride upload), the offline note and a destructive `Disconnect`. |
| `13 History` | m | Five ride rows (date, `1:04:12 · 512 kJ`, `synced` / `not synced` / `local only`) under `DECEMBER 2026` and a tab bar. No filter, no workout name column, no row action. |
| `L01 Workouts` | L | The laptop library: nav rail, `Workouts` / `5 sessions · 30 to 120 min`, `YOUR WORKOUTS` plus 30 / 60 / 90 / 2 HOURS groups, 108-high rows with a 420×68 preview, and `New workout` in the header. No primary action and no row start. |
| `L02 Ready to ride` | L | The laptop pre-ride check: `4 sensors ready · ERG` in the header, three bounded steppers (FTP 150–300 W, max HR 150–220 bpm, scale 90–110 %), a `MODE` ERG\|SIM segmented control, a five-row category/device/status table including `Second power — Not selected`, and `Back` / `GO`. |
| `L03 Ride` | L | The laptop live ride: power `206 W` with `+3 W vs target`, `TARGET 203 W · Z3`, HR / cadence / interval-left trio, an `INTERVALS 5/7 done` queue, a 984×484 two-axis graph with a POWER/TARGET/HEART RATE legend, a block overview strip, a five-cell session strip, and a bar with `Pause` / `Lap` / `End`, device chips and `ERG\|SIM`. |
| `L04 Summary` | L | The laptop summary: six 32/600 stats, a zone bar, a full zone table (`ZONE / TIME / SHARE / AVG W / AVG HR`, Z1–Z7 with names plus the `of which SS` note), `Synced to Intervals.icu`, and `Done` plus a `Details` header action. |
| `L05 Free ride` | L | The laptop free ride: `ELAPSED 12:41` with `AVG POWER 214 W · NO PLAN`, a 2×2 stat grid (power, heart rate `N.A.`, cadence, resistance) with averages, `No target — resistance is yours.`, and `End` / `Pause` with SIM active. No gauge, no graph. |
| `L06 Setup` | L | The laptop first-run screen: five permission rows with a 24×24 checkbox, purpose line and status (`Granted` / `Denied` / `Not asked`), `Open settings` and `!` on the denied row, `Your numbers` with two steppers, and `Continue`. |
| `L07 Settings` | L | Two-column laptop settings: `Athlete` (FTP, max HR), `Workouts` (Restore starter workouts), `Signals` (three toggles) and a full-width `Sync → Intervals.icu Connected` row. |
| `L08 Devices` | L | The laptop device table: `CATEGORY / DEVICE / CONNECTION / SIGNAL / PRIORITY`, seven rows (power, cadence, heart rate, trainer control, second power, fallback trainer, fallback power with `Not configured`), signal `Good` / `Weak`, priority `1`, and `Add device` in the header. |
| `L09 Notice dialog` | L | The laptop ride screen with a notice: a 172×24 `ERG target not taken` chip in the top bar and a 480×64 toast (`Power did not follow the target for 28 s`, `×`). No dialog and no reserved rail; the ride bar still shows `Pause` / `Lap` / `End`. |
| `L10 Sync` | L | The laptop sync screen: `Intervals.icu`, `Connected · nothing synced yet`, the same four category switches, the offline note and `Disconnect`. |
| `L11 Summary details` | L | The laptop ride detail as a graph: a 1152×520 two-axis chart with legend, one facts line (`1:04:12 · 50:00 recorded · 171 W avg · 268 W max · 512 kJ · SS 30:00 · 87 rpm · 142 bpm`) and one devices+sync line (`Wahoo Kickr · Assioma pedals · Garmin HRM · synced 12:04`). |
| `L12 History` | L | The laptop history table: `DATE / WORKOUT / DURATION / AVG W / WORK / SYNC`, six rows, `6 rides · all synced`. No filter or sort control and no per-row action. |

## 2. The matrix (141 active features; 9 dropped)

`WP` is the OpenProject work-package id; the feature id is the requirement key. Frames are named
exactly as in the layer list.

### CAP-01 — Ride capture and device connectivity

17 features · **6 shown**, 7 partial, 3 missing, 1 interaction only.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `DEV-01` | 311 | Discover and pair BLE trainers exposing FTMS (service 0x1826), read Feature (0x2ACC), Indoor… | `10`, `03`, `L02` | **partial** | Pairing tiles (10) and four Ready device rows (03/L02); no read-only label for a trainer without Control Point, no missing-characteristic report, no disabled-with-reason state. |
| `DEV-02` | 312 | Discover and pair BLE sensors for heart rate (0x180D), cycling power (0x1818), cadence and… | `10`, `03`, `L02` | **partial** | Trainer, power and heart-rate pair rows; cadence appears only as a resolved row and there is no separate cadence or speed discovery. |
| `DEV-03` | 313 | Discover and control ANT+ FE-C trainers through an ANT+ USB stick on the laptop client,… | — | **missing** | No ANT+ transport anywhere; L08's CONNECTION column only ever shows BLE. |
| `DEV-04` | 314 | Assign every connected device a role (control, power, cadence, heart rate, speed), resolve… | `L08`, `10`, `03`, `L02` | **partial** | PRIORITY column, a 'Second power' row and fallback rows (L08); no mid-ride source switch, and no screen states which power the ERG loop regulates on. |
| `DEV-05` | 315 | Drive every device through one explicit state machine (idle, scanning, connecting, ready,… | `DSN-01 · Devices — roles and states`, `DSN-02 · Reconnect — phone workout` | **shown** | `Ready` / `Not selected` / `Degraded · still recording` / `Lost · stopped, retrying` / `READ-ONLY` as one state per device row, set before Start; the ride frames add `Reconnecting · attempt 2 of 5` and `Reconnected · gap kept`. `connecting` is only implied by `reconnecting`. |
| `DEV-06` | 316 | Detect a sample gap (no data within twice the expected period), keep recording everything… | `DSN-02 · Stale — phone workout`, `DSN-02 · Gap token — phone stats`, `DSN-02 · Locked — ride continues` | **shown** | `Stale · 18 s` / `last sample 18 s ago` on the gauge and `POWER · STALE 18 s` in the stat row; `GAP 00:12 · 12 s missing · after it: live`; the locked frame states `No samples were invented while the radio was off.` |
| `DEV-07` | 317 | Reconnect automatically with backoff (1, 2, 4, 8 s, capped at 15 s), re-request FTMS control… | `DSN-02 · Reconnect — phone workout`, `DSN-02 · Gap token — phone stats` | **shown** | `Reconnecting · attempt 2 of 5`, `next try in 4 s` (attempt 2 at 4 s is the 1-2-4-8 s schedule) and, after reconnection, `target re-applied · recording never stopped`. |
| `DEV-08` | 318 | Switch control mode during a ride between ERG and SIM, in both directions and at any point,… | `04`, `07`, `L03`, `L05` | **shown** | ERG\|SIM switch in the ride bar on both clients with the active mode rendered. |
| `DEV-09` | 319 | Withdrawn 2026-12-04: calibration is not part of the product | — | **missing** | Withdrawn 2026-12-04 (no calibration) — nothing owed; excluded from gap ranking. |
| `DEV-10` | 320 | Keep a per-ride connection log (connect, disconnect, error codes, control timeouts) exportable… | `DSN-09 · Connection log — phone`, `- laptop` | **shown** | Time/source/code/message rows across two clients, `All / Connection / Setpoint` filter, and `.txt` + `.json` export in the screen's action area. |
| `DEV-11` | 321 | Remember paired devices and reconnect to them at ride start, preferring the last successful… | `03`, `L02` | **partial** | All four devices are Ready before Start, which implies a remembered pairing; no memory, preference or 'last role' state is shown. |
| `DEV-12` | 322 | Support vendor-specific trainer services (Wahoo CPS, Tacx FE-C over BLE, Elite) behind the… | — | **missing** | No vendor-service (Wahoo CPS / Tacx / Elite) surface; could, no UI owed in v1. |
| `DEV-13` | 323 | Treat a peripheral that is reachable over more than one transport | `DSN-01 · Devices — roles and states`, `L08 Devices` | **shown** | Power row carries `BLE · ANT+ · one entry, transport picked here` with `BLE` active and `ANT+ standby`, and the selected-device panel shows `Transport · BLE / ANT+`. |
| `ERG-01` | 324 | Drive every ERG target through one setpoint state machine (requested, applied, drift,… | `11` | **partial** | The notice is the outcome of a failed setpoint; no requested/applied/drift/retrying state and no attempt count. |
| `ERG-02` | 325 | Decide that a target was not taken over by either detection rule in §9.3 | `11` | **partial** | The body states the sustained-deviation rule ('power did not follow for 28 s'); transient/permanent classification is absent. |
| `ERG-03` | 326 | Acknowledge and resolve an open setpoint notice automatically within 2 s of the connection… | `11` | **interaction only** | 11 implies a notice held open on a dead target; automatic resolution without a click cannot be static. |
| `ERG-04` | 327 | Write every setpoint write, retry, fault decision and notice transition to the per-ride… | — | **missing** | No setpoint entries in any log surface. |

### CAP-02 — Live view and graphs

16 features · **8 shown**, 4 partial, 3 missing, 1 interaction only.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `LIVE-01` | 328 | Provide a workout-mode screen built around a zoned gauge | `04` | **shown** | Gauge 218 W with +15 W delta, TARGET 203 W in the header, power/HR/cadence as NOW\|AVG, interval and workout remaining, notice icon in the gauge's top-right. |
| `LIVE-02` | 329 | Provide a live graph during the workout with exactly two y-axes: the left axis is watts and… | `L03` | **partial** | Two-axis graph with W ticks left, bpm ticks right and a 0-50:00 x-axis; no >=10-minute rolling window and no whole-ride switch control. |
| `LIVE-03` | 330 | Show target versus actual power on the watt axis of the same plot | `L03` | **shown** | TARGET in the legend and a numeric '+3 W vs target' delta on the watt axis; the zone-coloured plan fill cannot be confirmed from text. |
| `LIVE-04` | 331 | Show interval progress without a text block: the multi-colour progress bar (LIVE-11) says… | `04`, `L03` | **shown** | Progress bar under the gauge, INTERVAL 6 / 7 in the header, interval/workout-left row; L03 adds '5/7 done' and the interval queue. |
| `LIVE-05` | 332 | Allow the athlete to mark an interval boundary with one action | `L03`, `L09` | **partial** | One 'Lap' control exists, laptop only, labelled with the term LIVE-05 forbids; no mobile control, no interval-list insertion, no average reset. |
| `LIVE-06` | 333 | Show data freshness per source and a visible stale indicator within 2 s of a dropout, with no… | `DSN-02 · Stale — phone workout`, `DSN-02 · Stale — laptop ride`, `DSN-02 · Stale — phone free ride` | **shown** | Per-source age in the gauge line (`Stale · 18 s`, `last sample 18 s ago`) and in the stat label (`POWER · STALE 18 s`); the free-ride frame carries the same on heart rate only. |
| `LIVE-07` | 334 | Let the athlete choose which metrics and graphs are visible per layout, persisted per client. | — | **missing** | No metric/layout picker; nothing chooses which numbers a layout shows. |
| `LIVE-08` | 335 | Withdrawn 2026-12-04 | — | **missing** | Withdrawn 2026-12-04 (no deviation alarm) — nothing owed; excluded from gap ranking. |
| `LIVE-09` | 336 | Withdrawn | — | **missing** | Withdrawn, superseded by CLU-10 — nothing owed; excluded from gap ranking. |
| `LIVE-10` | 337 | Show cadence as a number, never as a chart: the current value renders in the live stats strip… | `04`, `07`, `L03` | **shown** | CADENCE 87/88 rpm in the stat rows; L03 shows 88 rpm and AVG CADENCE in the session strip; no cadence chart anywhere. |
| `LIVE-11` | 338 | Show a multi-colour progress bar of the workout directly under the gauge (2026-12-05):… | `04`, `07` | **shown** | 12 px zone bar with a whitened completed overlay on 04; 07 has no bar at all, which WKT-26 requires (CAP-02 AC6 and CAP-03 AC7 disagree with each other here). |
| `NTC-01` | 339 | Model every Race Mode notice with severity, cause, phase (warm-up or after the first… | `11`, `L09` | **partial** | Severity icon, title, cause text and two actions; no phase field, no actionability value and no lifecycle state. |
| `NTC-02` | 340 | A notice on the app is an icon in the gauge's free upper-right space; tapping it opens a… | `04`, `11`, `L09` | **partial** | App half is correct (gauge icon opens the dialog); the laptop shows a chip plus a toast where NTC-02 requires the reserved rail. |
| `NTC-03` | 341 | Sound a tone for a warm-up notice when audio is enabled, always paired with the visual notice… | `09`, `L07`, `11` | **interaction only** | Tone categories are switchable in 09/L07 and 11 shows the visual notice; audio and the warm-up phase rule are not static. |
| `NTC-04` | 342 | Render notice actions in two fixed slots | `11` | **shown** | Pause 159 and Sim 159, equal and in that order; the 'no action group while recoverable' case is not drawn. |
| `ANA-11` | 396 | Use a seven-zone model based on % FTP in every zone view | `L04`, `05` | **shown** | Z1-Z7 with names in the L04 zone table; Sweet Spot as an 'of which' line on both summaries. |

### CAP-03 — Workout library and execution

29 features · **12 shown**, 8 partial, 4 missing, 5 interaction only.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `WKT-01` | 343 | Treat a configured folder as the library: every valid template file in it appears without an… | `02`, `L01` | **shown** | Both libraries list templates with no import step; file-removal and offline-open cannot be verified statically. |
| `WKT-02` | 344 | Define a native template format expressing ordered segments, repeat groups, target power… | `02`, `L01` | **interaction only** | The row model (name, description, meta, preview) implies a parsed template; the format itself has no surface. |
| `WKT-03` | 345 | Render a thumbnail profile for every template in the library list, generated at load time from… | `02`, `L01` | **shown** | A thumbnail preview on every row (326x72 phone, 420x68 laptop) with axis min/max labels. |
| `WKT-04` | 346 | Render a full-size profile in the template detail view with segment boundaries, targets and… | `DSN-04 · Detail — phone`, `- laptop` | **shown** | Full-size profile with segment bounds, `Power (W)` axis, FTP line and the block table; the library row and the planned row open it. |
| `WKT-05` | 347 | Generate every preview from the parsed template model at runtime; store no per-template images… | `02`, `L01` | **interaction only** | Row previews imply runtime generation from template data; the generation itself is invisible. |
| `WKT-06` | 348 | Allow the repeat count of a repeat group to be changed before Start in whole blocks only,… | — | **missing** | No repeat-count control anywhere in the 24 frames. |
| `WKT-07` | 349 | Allow total workout duration to be changed before Start within template-defined bounds, by… | `03` | **partial** | A DURATION stepper exists on the phone; no requested-vs-achieved display, no bounds, and L02 has no duration control at all. |
| `WKT-08` | 350 | Reject fractional repeat counts and out-of-range durations when the plan is built, not only in… | `03`, `L02` | **interaction only** | Steppers imply out-of-range refusal; bounded steppers (150-300 W, 150-220 bpm, 90-110 %) are drawn only on L02. |
| `WKT-09` | 351 | Recompute and display estimated duration, total work (kJ) and load after every pre-start… | `DSN-04 · Detail — phone` | **shown** | `ESTIMATE · NO RIDE YET` gives `DURATION 60:00`, `WORK 512 kJ`, `LOAD 62`, recomputed on every stepper move (`requested 60:00 · built 60:00`). |
| `WKT-10` | 352 | Update the full profile and the duration and load figures within 100 ms of any pre-start… | `03` | **interaction only** | 03 implies a live preview after an adjustment; there is no preview on 03 to compare against the executed plan. |
| `WKT-11` | 353 | Execute the adjusted workout in ERG mode with a defined target ramp and smoothing policy, a… | `04`, `L03`, `11` | **shown** | Running ERG target in the header and on L03, segment target in the queue, and the rejected-target notice with the previous target retained (11). |
| `WKT-12` | 354 | Support pause and resume, skip to next block, and step back one block during execution,… | `04`, `07`, `L03` | **partial** | Pause on every ride screen and Back/Next on 04; the laptop bar has no skip or step-back, and 07 has no skip. |
| `WKT-13` | 355 | Validate templates on load and report actionable errors (missing target, zero-length segment,… | — | **missing** | No template-error or invalid-template state; the empty-state master exists but no frame uses it. |
| `WKT-14` | 356 | Import ZWO, ERG and MRC files into the native model, preserving repeat groups where the source… | — | **missing** | No import action (could, deprioritised 2026-12-04). |
| `WKT-15` | 357 | Provide an in-app editor that writes the native format back to the folder. | — | **missing** | No editor screen; L01's 'New workout' is an entry point to a screen that does not exist (see reverse list). |
| `WKT-16` | 358 | Persist an FTP change the moment it is confirmed, and apply it to every % FTP target from the… | `03`, `09`, `L02`, `L06`, `L07` | **partial** | FTP steppers on five screens; no 200 W default label and no next-segment-boundary state. |
| `WKT-17` | 359 | Remember the control mode a workout started in | `03`, `L02` | **partial** | Mode control on both pre-start screens; nothing shows the remembered mode, its source, or that it was carried. |
| `WKT-18` | 360 | Switch the control mode during the workout, in both directions and at any point, without… | `04`, `07`, `L03`, `L05` | **partial** | In-ride switch exists on both clients; the target is never labelled 'enforced in ERG' vs 'reference in SIM'. |
| `WKT-19` | 361 | Scale the FTP the workout is ridden at, not the plan: every workout starts at n = 0 with… | `03`, `L02`, `04` | **partial** | SCALE stepper on the pre-start screens; no live effective FTP on either ride screen. |
| `WKT-20` | 362 | Provide exactly one scheduling surface: a planned workouts list that starts with today | `01` | **partial** | 'Planned' list with Today and Tomorrow rows and thumbnails; no Start on the entry, no preview screen behind it (WKT-04 missing). |
| `WKT-21` | 363 | Sound interval signals, grouped into categories the athlete switches on or off in settings… | `09`, `L07` | **shown** | SIGNALS: Interval countdown, Workout end, Notice tones, each a separate toggle on both clients. |
| `WKT-22` | 364 | End a workout without a cooldown ritual: on the last beep the trainer keeps the resistance the… | `07`, `L03`, `05` | **interaction only** | End controls and the summary imply finalise-once with the resistance retained; the trainer state is not static. |
| `WKT-23` | 365 | Show a post-ride summary that lists every statistic one under another | `05`, `L04`, `L11`, `DSN-05 · Blocks sheet — phone` | **shown** | `Blocks` sheet lists all six blocks with `BLOCK / DUR / TARGET / AVG W / CAD / HR`, flags `Threshold · faded from 12:40` with `AVG 185 W · −35 W`, and closes on `6 of 6 blocks`; the summary frames still carry stats, zone bar/table, graph and sync. |
| `WKT-24` | 366 | Ship a starter library so the first run is not empty and the three-tap path works on day one:… | `02`, `L01` | **shown** | Four starter sessions, one per 30/60/90/120 slot, listed in four groups. |
| `WKT-25` | 367 | Offer Restore starter workouts in the library settings: it re-adds any of the four that are… | `09`, `L07` | **shown** | 'Restore starter workouts' row in settings on both clients. |
| `WKT-26` | 368 | Support a free ride (2026-12-05): a session with no plan, started from the home screen,… | `07`, `L05` | **shown** | Free ride: no plan, SIM active, elapsed and resistance as stats, no zone bar, no lap control, no live graph. |
| `WKT-27` | 369 | Organise the library by the time the athlete has (2026-12-06): the library view opens with… | `02`, `L01` | **shown** | YOUR WORKOUTS above 30/60/90/120 groups on both clients; the heading text drifts ('120 MINUTES' on 02, '2 HOURS' on L01). |
| `WKT-28` | 370 | Let the planned duration be changed in five-minute steps, and scale the workout to it… | `DSN-04 · Detail — phone` | **shown** | Five-minute `DURATION` stepper bounded `45:00–90:00`, `5-minute steps · whole work blocks only`, and the `requested · built` line shows the scaled result. |
| `ACT-02` | 371 | Define the two actions without ending the ride: Pause stops the workout clock and releases the… | `04`, `07`, `11`, `L03` | **partial** | Pause and Sim/ERG controls exist; 'target stays displayed as a reference in SIM' is rendered nowhere. |

### CAP-04 — Ride persistence and history

15 features · **1 shown**, 3 partial, 10 missing, 1 interaction only.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `DATA-01` | 372 | Append every sample the device sends, at the device's own rate | — | **missing** | Storage behaviour; no user surface (internal — not a design gap). |
| `DATA-02` | 373 | Finalise a ride exactly once into an immutable summary (start, end, duration, work, averages,… | `05`, `L04` | **interaction only** | The two summary screens are the output of finalise-once; 'exactly once' cannot be static. |
| `DATA-03` | 374 | List history with date, duration, work and sync state, filterable by date range and template… | `13`, `L12` | **partial** | Rows with date, duration, work (one phone row only) and sync state; no filter or sort control, no workout column on the phone, no per-row action that reopens a ride from the phone. |
| `DATA-04` | 375 | Show a ride detail view that is a graph, not a report (2026-12-06): the whole ride's power and… | `L11` | **shown** | Whole-ride chart with W and bpm axes, one facts line, one devices+sync line; the hover cursor is interaction. |
| `DATA-05` | 376 | Export any ride as FIT (the primary export), TCX and CSV, reproducing every stored sample… | — | **missing** | No export or share action on 05, L04 or L11. |
| `DATA-06` | 377 | Keep raw samples separate from derived metrics so analysis can be recomputed after a formula… | — | **missing** | Internal (raw vs derived); no surface. |
| `DATA-07` | 378 | Detect and merge duplicate rides (same start and device set, or same content hash) without… | — | **missing** | No duplicate-merge prompt or already-merged state. |
| `DATA-08` | 379 | Allow trimming, renaming and annotating a ride as a new revision rather than mutating the raw… | — | **missing** | No trim, rename or annotate action. |
| `DATA-09` | 380 | Apply a retention policy (default: keep raw forever) with export-before-delete and explicit… | — | **missing** | No retention setting and no export-before-delete confirmation. |
| `DATA-10` | 381 | Back up the ride store and restore it into a fresh instance with identical ride IDs and… | — | **missing** | No backup or restore action. |
| `DATA-11` | 382 | Make the native append-only log the canonical ride record and every other format an export:… | — | **missing** | Internal (native log is canonical); no surface. |
| `DATA-12` | 383 | Keep every stored record serialisable into a documented, self-describing format, so a full… | — | **missing** | No full-export action. |
| `DATA-13` | 384 | Store the athlete values a ride actually used inside that ride's own record | — | **missing** | No screen names the FTP/scale snapshot a finished ride was ridden at. |
| `DATA-14` | 385 | Keep the ride complete enough for someone else to compute what we deliberately do not | `05`, `L04` | **partial** | The summaries correctly show no NP, IF or TSS; the stored 1 Hz stream has no visible surface. |
| `ANA-10` | 395 | Compute every zone, load and normalised-power figure from the values stored in the ride… | `L04` | **partial** | Zones are computed for a ride; the stored-snapshot provenance is not stated on screen. |

### CAP-05 — Analysis

0 active features · **9 dropped**, 3 rows moved to CAP-02, CAP-04 and CAP-07.

The capability is closed (2026-12-07). Its nine analysis features are listed here as
`dropped` because the matrix records what the design was reconciled against; they carry no
design gap and are excluded from every total below. ANA-10, ANA-11 and ANA-12 are counted
under their new capabilities.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `ANA-01` | 386 | Compute and chart a mean-maximal power curve for any date range, with durations from 1 s to 60… | — | **dropped** | Dropped 2026-12-07 — CAP-05 closed; analysis runs in Intervals.icu; feature and story deleted. |
| `ANA-02` | 387 | Compute time in zone from configurable zone models (FTP-based and heart-rate-based) per ride… | `L04` | **dropped** | Dropped 2026-12-07 — CAP-05 closed; analysis runs in Intervals.icu; feature and story deleted. |
| `ANA-03` | 388 | Show per-interval statistics (duration, average and max power, NP, cadence, heart rate) for… | — | **dropped** | Dropped 2026-12-07 — CAP-05 closed; analysis runs in Intervals.icu; feature and story deleted. |
| `ANA-04` | 389 | Chart fitness, fatigue and form (CTL, ATL, TSB) over a date range from stored rides. | — | **dropped** | Dropped 2026-12-07 — CAP-05 closed; analysis runs in Intervals.icu; feature and story deleted. |
| `ANA-05` | 390 | Compare two or more rides aligned by elapsed time or by interval structure, stating which… | — | **dropped** | Dropped 2026-12-07 — CAP-05 closed; analysis runs in Intervals.icu; feature and story deleted. |
| `ANA-06` | 391 | Filter any analysis by date range, template and tags, and state the active filter on the chart. | — | **dropped** | Dropped 2026-12-07 — CAP-05 closed; analysis runs in Intervals.icu; feature and story deleted. |
| `ANA-07` | 392 | Track season and career best efforts at standard durations. | — | **dropped** | Dropped 2026-12-07 — CAP-05 closed; analysis runs in Intervals.icu; feature and story deleted. |
| `ANA-08` | 393 | Expose a read-only query API for stored streams and derived metrics so analysis can be… | — | **dropped** | Dropped 2026-12-07 — CAP-05 closed; analysis runs in Intervals.icu; feature and story deleted. |
| `ANA-09` | 394 | Export any chart as an image with its filter and date stamp. | — | **dropped** | Dropped 2026-12-07 — CAP-05 closed; analysis runs in Intervals.icu; feature and story deleted. |

### CAP-06 — Interoperability and sync

16 features · **3 shown**, 4 partial, 7 missing, 2 interaction only.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `SYNC-01` | 398 | Upload finished rides to Intervals.icu through its documented API using the activity file… | `05`, `L04`, `L11` | **partial** | Destination, 'Synced' and a time (L11 'synced 12:04'); no remote ID. |
| `SYNC-02` | 399 | Persist a sync queue locally so a ride finished offline stays queued across restarts and… | `13`, `L12` | **partial** | 'not synced' and 'local only' rows imply a queue; no queue surface, no remaining-count or waiting state. |
| `SYNC-03` | 400 | Make every upload idempotent: retries and duplicate triggers must not create a second remote… | `12`, `13` | **interaction only** | 12's 'nothing synced yet' and the row states imply idempotent retry; the behaviour is not static. |
| `SYNC-04` | 401 | Detect duplicates before upload (already synced, same content hash) and suppress them with a… | `13`, `L12` | **partial** | An already-synced state per row; no duplicate detection evidence and no suppression state. |
| `SYNC-05` | 402 | Apply an explicit conflict policy when the remote copy differs (edited remotely, deleted… | `DSN-07 · Conflict — phone` | **shown** | `Sync conflict — FTP` with 285 vs 292 W, `Keep local` / `Keep remote` / `Detach`, and the audit-log note. |
| `SYNC-06` | 403 | Retry failed syncs with backoff (1 m, 5 m, 30 m, 2 h, 6 h), honour HTTP 429 and Retry-After,… | — | **missing** | No retry, backoff or remaining-wait text anywhere. |
| `SYNC-07` | 404 | Show per-ride and per-destination sync state (queued, uploading, synced, conflict, failed)… | `DSN-07 · Conflict — phone`, `DSN-07 · Audit log — laptop` | **shown** | `QUEUE` gives per-destination state (`Queued` next attempt 2 h, `Uploading` 45 s left, `Failed` HTTP 429 15:10, `Conflict`); the audit log is its own frame. |
| `SYNC-08` | 405 | Provide a manual re-sync and repair action per ride and destination that is safe to run… | — | **missing** | No per-ride re-sync or repair action. |
| `SYNC-09` | 406 | Store service credentials encrypted at rest, never in logs, and support rotation without… | `12`, `L10` | **interaction only** | 'Connected' plus Disconnect imply a stored credential; there is no credential entry, rotation or rejection state. |
| `SYNC-10` | 407 | Import activities from Garmin Connect through the free Personal API (pull-only, JSON and FIT)… | — | **missing** | No Garmin import surface (should). |
| `SYNC-11` | 408 | Upload rides to Strava within its application rate limits and record the upload ID. | — | **missing** | No Strava destination (should). |
| `SYNC-12` | 409 | Map fields explicitly per destination (name, description, privacy, sport type) with… | — | **missing** | No per-destination field mapping or opt-out. |
| `SYNC-13` | 410 | Propagate deletions as tombstones so a ride deleted locally is not re-uploaded by a later… | — | **missing** | Internal tombstone propagation; no surface. |
| `SYNC-14` | 411 | Push structured workouts to Garmin through the Training API (business tier), only if that… | — | **missing** | No Garmin workout push (could). |
| `SYNC-15` | 412 | Synchronise athlete values through Intervals.icu when the operator enables it in settings: FTP… | `12`, `L10` | **partial** | The metadata switch exists; no proposal, conflict or direction (off / intervals->local / two-way) control. |
| `SYNC-16` | 413 | Offer four independent on/off switches per destination, so the athlete decides what crosses… | `12`, `L10` | **shown** | Four independent switches plus the offline note, on both clients. |

### CAP-07 — Platform and operations

25 features · **8 shown**, 5 partial, 9 missing, 3 interaction only.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `PLT-01` | 414 | Ship the Android app first (priority 2, NFR-18) that can capture a ride, control a trainer… | all 12 mobile | **interaction only** | The twelve mobile frames are the Android app's layout; the platform itself is not visible. |
| `PLT-02` | 415 | Ship the laptop client for Linux first (priority 1, NFR-18: the operator's Linux Mint machine… | all 12 laptop | **interaction only** | The twelve laptop frames are the client's layout; the OS is not visible. |
| `PLT-03` | 416 | Enforce a data-parity contract: same ride ID, timestamps, sample values, interval boundaries,… | — | **missing** | No read-only/mirrored state, no 'controlled by <device>' marker and no handover control on any frame. |
| `PLT-04` | 417 | Provide two layouts over the same data: workout mode (large numbers, minimal chrome, no… | `04`, `L03` | **partial** | Workout mode exists on both clients; no second-layout frame exists at all. |
| `PLT-05` | 418 | Allow a ride to start and finish with no network connection, storing locally and syncing… | `13` | **partial** | 'local only' and 'not synced' rows imply offline recording; nothing states that the app works disconnected. |
| `PLT-06` | 419 | Hold a complete replica of the athlete's store on every device | — | **missing** | No replica state surface. |
| `PLT-07` | 420 | Pair two of the operator's own devices directly, with no account and no server: a QR code when… | — | **missing** | 10 pairs peripherals, not devices; no QR or six-digit device-pairing screen. |
| `PLT-08` | 421 | Trust a device only after pairing: the sync channel and the local store are closed to unpaired… | — | **missing** | No trust/pairing state for devices. |
| `PLT-09` | 422 | Version the stored schema and migrate forward automatically, with a documented rollback and a… | `09` | **partial** | 'Version 0.1.0' on 09 only; no migration, backup-before-upgrade or rollback state. |
| `PLT-10` | 423 | Expose local diagnostics | `DSN-09 · Diagnostics — phone`, `- laptop` | **shown** | Build, schema, storage, capability rows and the two log entries on one screen with `Export .txt` / `.json`. |
| `PLT-11` | 424 | Send no telemetry and make no third-party network call by default; every outbound destination… | — | **missing** | No telemetry/privacy statement; the four switches cover Intervals categories, not outbound destinations. |
| `PLT-12` | 425 | Detect and state client capabilities (BLE available, ANT+ available, background recording… | `08`, `L06` | **partial** | Permission purposes and denied consequences are stated; no BLE/ANT+/background capability matrix. |
| `PLT-13` | 426 | Refuse a peer with an incompatible data or protocol version with a clear message instead of… | — | **missing** | No incompatible-peer message. |
| `PLT-14` | 427 | Implement both clients against the single published style guide… | `11`, `L09` | **partial** | 24 shared masters exist and are used across the frames; the laptop notice is a toast and per-frame primary styling is not token-verifiable from text. |
| `PLT-15` | 428 | Get from a cold app start with the remembered devices present to the workout controlling the… | `01`, `02`, `03` | **shown** | Start workout → Choose workout → GO exists as three taps; the chooser does not highlight today's entry. |
| `PLT-16` | 429 | After a workout ends and is saved, show an explicit Quit action on the summary screen | `L04 Summary` | **shown** | `Quit` 120×40 outline at `880, 16912` beside `Connection log` and `Done`, matching `05 Summary`'s Quit/Done pair. |
| `PLT-17` | 430 | Keep athlete values | `09`, `L07` | **interaction only** | Settings values persist within the frames' state; durability across restart is not static. |
| `PLT-18` | 431 | Reach every device through one port and nothing else: the port declares discovery, the… | — | **missing** | Architectural (one device port); no surface owed. |
| `PLT-19` | 432 | Ship the product in English: every user-visible string, notice, error message, exported log… | all 24 | **shown** | Every string in all 24 frames is English and no date, number or duration uses a locale-specific format. |
| `PLT-20` | 433 | Reuse an established implementation for every protocol that has one: quorum, election and… | — | **missing** | Internal dependency choice (Raft/CRDT/mDNS); no surface. |
| `PLT-21` | 434 | Run a setup screen before any operating-system permission dialog: it states what the app is… | `08 Setup`, `L06 Setup` | **shown** | `Open settings ›` under the `Denied` Location cause on 08 (48, 250); L06 already carried it on the denied row. |
| `PLT-22` | 435 | Record without a screen: an active ride keeps recording with the screen locked, the app… | `DSN-02 · Locked — ride continues`, `08`, `L06` | **shown** | `While the screen was off` → `Recording continued · ride clock never stopped`, `Radio suspended · uploads paused, nothing dropped`, `1 gap in the record 23:36:48 – 23:37:00`, `Target re-applied`. |
| `PLT-23` | 436 | Ship a Google TV build (priority 4, NFR-18) that runs the workout layout at 10-foot density… | — | **missing** | No TV layout (could, v1.x). |
| `PLT-24` | 437 | Make the pre-ride check editable in place (2026-12-05): FTP with −5 / +5 W steppers, max HR… | `03`, `L02` | **shown** | FTP, max-HR and scale steppers, ERG\|SIM mode control and devices listed by category; step sizes and write-through are not verifiable from text. |
| `ANA-12` | 397 | Derive heart-rate zones always from the athlete's maximum heart rate, never from FTP and never… | `DSN-08 · Heart-rate zones — phone`, `- laptop` | **shown** | Z1–Z5 from max HR only, `Estimated` with `estimated from age 34`, `Estimate from age`, `Type a measured value`, and `stored as an estimate`. |

### CAP-08 — Local multi-device cluster

23 features · **0 shown**, 4 partial, 19 missing, 0 interaction only.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `CLU-01` | 438 | Discover other StatsBiker devices on the local WLAN through mDNS/DNS-SD and list each with its… | — | **missing** | No peer/mesh list; L08 lists peripherals, never other devices. |
| `CLU-02` | 439 | Admit a device only through an explicit trust step: the admitting device shows a six-digit… | — | **missing** | No six-digit code or pairing-admission screen. |
| `CLU-03` | 440 | Maintain one replicated membership table that states, for every member, its session role… | — | **missing** | No membership table with role/owner/controller. |
| `CLU-04` | 441 | Score every peripheral's link, not the device: a 1–3 value computed by its owner every 2 s… | `L08`, `10` | **partial** | A per-peripheral signal word plus bar (L08) and a three-dot score on the pairing tiles (10); no 1-3 numeral, no measurements, no refresh. |
| `CLU-05` | 442 | Treat a device whose own link to the mesh is marginal | — | **missing** | No 'no eligible Main' or marginal-reach state. |
| `CLU-06` | 443 | Require a quorum before any peripheral write, any controller grant, any election result and… | — | **missing** | No quorum state or 'no quorum' notice. |
| `CLU-07` | 444 | Grant writes per peripheral as a lease carrying the peripheral ID, the controller's device ID… | — | **missing** | No lease, controller column or fencing token. |
| `CLU-08` | 445 | Replicate settings, athlete values, the adjusted workout plan, interval boundaries, live… | — | **missing** | No replicated-plan or live-metric indicator. |
| `CLU-09` | 446 | Hand a late joiner one atomic snapshot before it renders anything live | — | **missing** | No 'joining' state. |
| `CLU-10` | 447 | Mirror every session action on every member within 1 s: start, pause, resume, skip, target… | — | **missing** | Every frame is writable; no read-only mirror, no 'controlled by', no Take over. |
| `CLU-11` | 448 | Treat leadership as continuous, not a one-time decision: heartbeat the Main every 500 ms,… | — | **missing** | No Main role badge or election state. |
| `CLU-12` | 449 | Announce role change, a peripheral link-score step change, quorum loss and restoration,… | — | **missing** | No cluster notice; there is no reserved rail on the laptop to carry one. |
| `CLU-13` | 450 | Join as a display-only member with no BLE and no trainer connection (a Google TV, a wall… | — | **missing** | No display-only member rendering. |
| `CLU-14` | 451 | Extend one session across networks | — | **missing** | Out of scope without a relay; nothing owed. |
| `CLU-15` | 452 | Publish every peripheral a device currently holds a live link to | `L08` | **partial** | Peripheral inventory with connection, priority, second-power and fallback rows; no record-only session and no mid-ride add state. |
| `CLU-16` | 453 | Let any member use a peripheral it does not own: readings stream from the owner to every… | — | **missing** | No 'via <device>' label and no proxied-stream stale state. |
| `CLU-17` | 454 | Handle two devices claiming the same physical peripheral | `10` | **partial** | 'Only one trainer can control at a time.' states the constraint; the conflict, fence and reader-fallback states are absent. |
| `CLU-18` | 455 | When an owner leaves | — | **missing** | No 'lost' peripheral or re-claim state. |
| `CLU-19` | 456 | Show mesh presence and per-peripheral state before the workout starts | `10`, `L08` | **partial** | Per-peripheral link score as three dots (10) and Good/Weak plus bar (L08); no mesh presence, no Main, no pre-Start status strip. |
| `CLU-20` | 457 | Keep a complete replica on every device | — | **missing** | No replica surface. |
| `CLU-21` | 458 | Converge on reconnection, offline changes included: rides are append-only and never merged, a… | — | **missing** | No 'replaced the local value' statement. |
| `CLU-22` | 459 | Replicate only between paired devices (PLT-07): a peer that did not complete pairing is… | — | **missing** | No pairing-scoped replication state. |
| `CLU-23` | 460 | Show replication state without blocking a ride: last successful convergence per paired device,… | — | **missing** | No replication-state strip with last convergence and pending count. |

## 3. Per-capability summary

| Capability | Features | shown | partial | missing | interaction only | dropped | shown share |
|---|---|---|---|---|---|---|---|
| CAP-01 — Ride capture and device connectivity | 17 | 6 | 7 | 3 | 1 | 0 | 35 % |
| CAP-02 — Live view and graphs | 16 | 8 | 4 | 3 | 1 | 0 | 50 % |
| CAP-03 — Workout library and execution | 29 | 12 | 8 | 4 | 5 | 0 | 41 % |
| CAP-04 — Ride persistence and history | 15 | 1 | 3 | 10 | 1 | 0 | 7 % |
| CAP-05 — Analysis | 0 | 0 | 0 | 0 | 0 | 9 | — |
| CAP-06 — Interoperability and sync | 16 | 3 | 4 | 7 | 2 | 0 | 19 % |
| CAP-07 — Platform and operations | 25 | 8 | 5 | 9 | 3 | 0 | 32 % |
| CAP-08 — Local multi-device cluster | 23 | 0 | 4 | 19 | 0 | 0 | 0 % |
| **Total** | **141** | **38** | **35** | **55** | **13** | **9** | **27 %** |

Nine CAP-05 rows are `dropped` and excluded from the active totals; ANA-10, ANA-11 and
ANA-12 are counted under their new capabilities. Three rows are withdrawn (DEV-09, LIVE-08,
LIVE-09) and are counted as `missing` only because the status vocabulary has no value for
"nothing owed"; they owe no design and are excluded from §4.

Of the 55 `missing` rows, 11 have no user surface at all (withdrawn, internal,
or explicitly out of scope in v1), so 44 are design gaps on a screen that
should exist. Every one of those is named in the matrix; §4 ranks the ten that hurt most,
but its status column pre-dates the 2026-12-10 closure batches (§7, §8).

### Weakest coverage

Ranked by the share of features with any visible evidence (`shown` + `partial`) and by the
absolute number of `missing` rows:

| Rank | Capability | Evidenced | Missing | Why it is weak |
|---|---|---|---|---|
| 1 | CAP-08 — Local multi-device cluster | 4/23 (17 %) | 19 | 19 of 23 features have no frame at all - the must-have replication rows (CLU-20 to CLU-22) are as absent as the v1.x roles; the only cluster-adjacent elements are a three-dot score on 10 and a SIGNAL column on L08. |
| 2 | CAP-04 — Ride persistence and history | 4/15 (27 %) | 10 | The summary and history are drawn, but the whole data-ownership half (export, backup, retention, trim, snapshot provenance) has no control anywhere. |
| 3 | CAP-06 — Interoperability and sync | 6/16 (38 %) | 8 | Only the happy path is drawn: no conflict, no retry, no audit log, no credential entry, no second destination. |
| 4 | CAP-07 — Platform and operations | 13/25 (52 %) | 9 | Platform facts are shown, platform guarantees are not: no read-only lease, no device pairing, no diagnostics, no second layout. |
| 5 | CAP-01 — Ride capture and device connectivity | 13/17 (76 %) | 3 | Pairing and readiness are drawn; every failure state (gap, reconnect, read-only trainer, log) is absent. |
| 6 | CAP-03 — Workout library and execution | 20/29 (69 %) | 4 | The library and the ride are well covered; preview, estimation, repeat editing and the interval table are not. |
| 7 | CAP-02 — Live view and graphs | 12/16 (75 %) | 3 | The gauge, graph and notice dialog are strong; freshness, layout choice and the lap rule are not. |

**Weakest three: CAP-08 (4/23), CAP-04 (4/15), CAP-06 (6/16).**
CAP-08 is weakest by volume (19 of 23 features have no frame) and is the one capability whose
whole subject — peers, roles, quorum — is never drawn. CAP-04 is the worst in kind: it is
`must`-heavy and missing the screens that carry the promise (export and backup), not merely
details on a drawn screen. CAP-06 draws only the connected happy path.

### Where the design is strongest

CAP-02 (11/16 evidenced) and CAP-03 (18/29): the gauge, the progress bar,
the notice dialog, the zone bar and the library grouping, starter set, restore and free ride are
all rendered with real numbers. The three-tap path PLT-15 names (`Start workout` -> `Choose
workout` -> `GO`) is drawn end to end on the phone.

## 4. The ten features whose absence hurts most

Ranked by user visibility × position on the critical path (start a ride, ride it, understand it,
trust the record).

| # | Feature | Status today | Why it hurts |
|---|---|---|---|
| 1 | `WKT-04` — Full-size template profile in a detail view | missing | There is no preview screen on either client: `01` lists a planned session and `02`/`L01` list the library, but no row leads to a view of the session's shape. WKT-20's 'one tap opens the preview with Start ready' has nothing to open, so the athlete commits to a workout without ever seeing its profile — the one screen that prevents riding the wrong workout. |
| 2 | `WKT-09` — Duration, work (kJ) and load after every pre-start adjustment | missing | `03` exposes a DURATION stepper but shows no kJ, no load and no 'estimate' label; `L02` has no duration control at all. The athlete can change the session and cannot see what the change costs, and the summary's 512 kJ appears only after the ride. |
| 3 | `WKT-23` — The interval table on the post-ride summary | shown (DSN-05) | Both summaries are drawn (`05`, `L04`) and both omit the per-block table (Block, duration, target W, avg W, avg cadence, avg HR). The summary therefore cannot answer 'which block did I fade in', which is the first question after a structured session. |
| 4 | `DEV-06` — Gap, stale-source and suspended-radio state | shown (DSN-02) | No frame shows a dropped sample, a stale value or a suspended BLE stack. A sensor that dies mid-ride leaves `04`/`L03` rendering the last number as if it were live — the exact failure DEV-06 and the robustness stance exist to prevent. |
| 5 | `LIVE-06` — Per-source freshness and sample age | shown (DSN-02) | Same family, different surface: neither the stat rows nor the device chips carry the age of the last sample, so 'is this number now or 40 seconds ago' is unanswerable while riding. |
| 6 | `SYNC-05` — Conflict policy and its screen | missing | `12`/`L10` draw only 'Connected · nothing synced yet' and `13`/`L12` only synced/pending words. A remotely edited or deleted ride has no state, no field diff and no keep-local / keep-remote / detach choice, so the 'never overwrite silently' promise has no UI to keep it. |
| 7 | `DATA-03` — History filters, and the phone's route back into a ride | partial | Neither `13` nor `L12` has a date-range or template filter, and `13` has no workout column and no row action. With 200 rides (the stated acceptance case) the list is a scroll with no way to narrow it, and a phone-only athlete cannot reopen a past ride. |
| 8 | `WKT-13` — Validate templates on load and report actionable errors | missing | No invalid-template state: a broken file fails silently, and the unused `empty-state` master is the right place for the message. The library shows no error, no reason and no path back to a valid template. |
| 9 | `DATA-05` — Export (FIT / TCX / CSV) | missing | No share or export control on `05`, `L04` or `L11`. The self-hosting argument in DATA-05/DATA-11 — 'a ride that cannot be exported is not owned' — has no affordance on any screen. |
| 10 | `PLT-03` — Read-only mirror, lease and handover | missing | No frame carries a read-only marker, a 'controlled by <device>' label or a Take over control; both clients are drawn as equally writable, which is precisely the two-writer situation CAP-07/CAP-08 exist to remove. |

Close behind: `SYNC-07`'s audit log (a failed upload cannot be explained) and `PLT-21` on
the phone (a denied permission has no route into system settings, only `L06` offers it).

## 5. The reverse direction: design elements with no requirement behind them

Each entry is a screen region, state or control that none of the 141 active features describes. The
verdict says whether I read it as an unrecorded requirement (the product needs it and the spec is
behind) or as dead UI (the spec is right and the element should go).

| # | Element | Why it has no requirement | Verdict |
|---|---|---|---|
| 1 | `Lap` control, `L03` bar (96×48) and `L09` behind the notice | No feature describes a lap, and LIVE-05 explicitly forbids one: 'there is no separate lap concept in the app, the data or the export'. The control exists only on the laptop, is absent from `04`, and nothing in the ride or summary consumes it. | **Dead UI and a spec violation.** Delete it; if a manual split is wanted it is LIVE-05's `interval boundary`, on both clients, labelled as an interval. |
| 2 | Notice toast and top-bar chip, `L09` (480×64 and 172×24) | NTC-02 allows exactly one surface per client and names the laptop's as 'the reserved rail', and CLU-12 forbids 'a modal, toast, sheet'. No feature describes a toast, and no frame contains a rail. | **Dead UI.** The laptop surface contradicts the requirement; the missing rail is a design gap, not an unrecorded feature. |
| 3 | Paused-ride footer with `Resume`, `01 Home` (`37:30 · paused`) | No feature describes leaving a ride and coming back to it from Home. WKT-12's pause is in-ride, PLT-16 says leaving mid-workout is a separate guarded path, and nothing says the ride survives as a resumable tile. | **Unrecorded requirement.** This is a real state the product will have (background recording, PLT-22) and it needs a feature, not deletion. |
| 4 | `Fallback trainer` and `Fallback power measurement — Not configured`, `L08` | DEV-04 covers two trainers connected at once and a per-metric priority; nothing describes a *designated* fallback device that is configured in advance and takes over on failure. | **Unrecorded requirement (or premature UI).** Either write the failover feature — it fits DEV-05/DEV-07 — or drop the two rows; today they promise a mechanism the spec never defines. |
| 5 | `SIGNAL` column (`Good` / `Weak` plus bar), `L08`, and the three-dot score on `10` | Peripheral link scoring is CLU-04/CLU-19, both `should` v1.x cluster features. On a single-device v1 settings screen no feature asks for link quality, and CLU-19's '1–3 as three bars' is not what is drawn (a word plus a bar here, three dots there). | **Unrecorded requirement, prematurely rendered.** Useful even without a cluster, so record it as a v1 display rule — and then draw it one way, not two. |
| 6 | Tab bar (`01`, `13`) and the five-item laptop nav rail | No feature describes the navigation model. PLT-04 fixes two layouts, not the destinations, and no requirement says what the `Ride` tab shows when no ride is running. | **Unrecorded requirement.** The information architecture is real product surface and is currently specified only by the frames. |
| 7 | `New workout` primary, `L01` header (160×40) | The only feature that could own it is WKT-15, the in-app editor, which is `could` and deprioritised. No editor screen exists in the file. | **Dead UI until WKT-15 ships.** It is the one primary action on the laptop library and it leads nowhere. |
| 8 | `Disconnect` destructive action, `12` and `L10` (358×56 / 200×40, `#FF6B6B`) | SYNC-16 describes four switches; SYNC-09 describes credential replacement. No feature describes disconnecting a destination, what happens to the queue, or whether rides stay queued. | **Unrecorded requirement.** A destructive action with undefined consequences on the sync queue is the riskiest unrecorded element in the file. |
| 9 | `Version 0.1.0` label, `09`; `5 sessions · 30 to 120 min` on `L01`; `6 rides · all synced` on `L12` | PLT-10 asks for version inside exportable diagnostics, not as a bare label; no feature asks for a library or history count line. | **Cosmetic, low value.** Keep the version (it is the only place a build is identifiable) and record it; the two count subtitles are decoration and are the first thing to drop when the header needs room. |
| 10 | `COMPONENTS` masters `search-field` and `empty-state` | No frame uses either, and no feature describes library search or an empty state. The nearest requirement is WKT-13 (template errors must not hide the rest of the library), which asks for an error state, not an empty state. | **Unrecorded requirement / dead assets.** `empty-state` is the right master for WKT-13's invalid-template case and should be used there; `search-field` has no requirement behind it at all. |

The three that matter: the **`Lap` control** and the **`L09` toast** are direct contradictions of
LIVE-05 and NTC-02 and should be removed rather than specified; the **paused-ride footer** is the
one element the product plainly needs and the spec has no row for.

## 6. Method and limits

- Every frame was read through one `execute_code` call per frame group, starting from
  `penpot.root.children` and walking only that frame's own children — no global traversal.
- Evidence is limited to text (`characters`), shape names and the named sub-boards. Colour,
  arc geometry, fill and trace shape were not measured and are never used to credit a feature;
  rows where only a visual could prove the point say so.
- Counts: 141 active features (17 / 16 / 29 / 15 / 0 / 16 / 25 / 23 by capability; nine
  CAP-05 rows dropped), 24 frames.
- Reproduce the requirement side with `cov_dump.py` + `cov_features.py` and the design side with
  the frame walk in this repository's audit scripts; the judgement table is `cov_map.py`.

## 7. Closure batch — 2026-12-10

First batch after the `DSN-01…DSN-10` build. The page now holds 79 root boards, not the 24 this
matrix was written against; the `DSN-*` frames are the surfaces the rows below cite. Two rows were
closed by editing a screen in this batch (`PLT-16`, `PLT-21`); the other eight were already covered
by `DSN-04`, `DSN-07`, `DSN-08` and `DSN-09` and are recorded here with the frame that carries them.

| Feature | Now | Frame that covers it | Why it is closed |
|---|---|---|---|
| `WKT-04` | shown | `DSN-04 · Detail — phone`, `- laptop` | Full-size profile, segment bounds, `Power (W)` axis, FTP line, block table; the library and planned rows open it. |
| `WKT-09` | shown | `DSN-04 · Detail — phone` | `ESTIMATE · NO RIDE YET`: `DURATION 60:00`, `WORK 512 kJ`, `LOAD 62`, recomputed on every adjustment. |
| `WKT-28` | shown | `DSN-04 · Detail — phone` | Five-minute stepper bounded `45:00–90:00`, `whole work blocks only`, `requested · built` line. |
| `SYNC-05` | shown | `DSN-07 · Conflict — phone` | 285 vs 292 W, `Keep local` / `Keep remote` / `Detach`, audit-log note. |
| `SYNC-07` | shown | `DSN-07 · Conflict — phone`, `DSN-07 · Audit log — laptop` | `QUEUE` per destination: Queued 2 h, Uploading 45 s, Failed HTTP 429 15:10, Conflict; audit log is its own frame. |
| `ANA-12` | shown | `DSN-08 · Heart-rate zones — phone`, `- laptop` | Zones from max HR only, `estimated from age 34`, `Estimate from age`, `Type a measured value`, stored as an estimate. |
| `DEV-10` | shown | `DSN-09 · Connection log — phone`, `- laptop` | Time/source/code/message, `All / Connection / Setpoint`, `.txt` + `.json` export. |
| `PLT-10` | shown | `DSN-09 · Diagnostics — phone`, `- laptop` | Build, schema, storage, capabilities, log entry and export on one screen. |
| `PLT-16` | shown | `L04 Summary` (edited) | `Quit` 120×40 outline at `880, 16912`, left of `Connection log` and `Done`; `05 Summary` already carried Quit. |
| `PLT-21` | shown | `08 Setup` (edited), `L06 Setup` | `Open settings ›` under the `Denied` Location cause at `48, 250`; L06 carried it on the denied row. |

Built in this batch: `L04 Summary` gained one `cmp / button-secondary` instance (`action-quit`,
resized to 120×40, label `Quit`); `08 Setup` gained one 12/600 accent text (`open-settings`), taken
out of the frame's flex flow with `layoutChild.absolute` so it sits inside the 72-high denied row
without re-flowing the permission list. Both were exported after the edit and read clean —
`Quit` sits on the same 40 baseline as its two neighbours and the link clears the row's 8 px bottom
padding. Nothing else on either frame moved; no other board was touched.

Remaining open after this batch: 59 `missing` (48 of them design gaps), 38 `partial`. By block:
CAP-01 6/8, CAP-02 4/4, CAP-03 4/9, CAP-04 10/3, CAP-06 7/4, CAP-07 9/6, CAP-08 19/4
(missing/partial). The expensive ones are left open on purpose: `DATA-05` export, `DATA-08` trim,
`DATA-10` backup, `SYNC-10/11` second destinations, `LIVE-07` layout picker, `PLT-07/08` device
pairing, `CLU-01…CLU-03` peer surface, and `WKT-23`'s interval table — each needs a screen or a
block that no master carries yet. `WKT-13` (invalid template) can use the `empty-state` master and
is the cheapest remaining item; `cmp / device-row`, `cmp / notice-card` and `cmp / notice-badge`
are still missing (`master-gaps.md`), so a row that drifts there has no master to catch it.

## 8. Closure batch two — 2026-12-10

Second batch, smaller, same rule: cite the frame that already carries the behaviour, and only
build where nothing carries it. Seven rows moved; none needed a new frame, because the
`DSN-01`/`DSN-02`/`DSN-05` batch had already built the surfaces and only this matrix was behind.

| Feature | Now | Frame that covers it | Why it is closed |
|---|---|---|---|
| `DEV-05` | shown | `DSN-01 · Devices — roles and states`, `DSN-02 · Reconnect — phone workout` | One state per device row before Start — `Ready`, `Degraded · still recording`, `Lost · stopped, retrying`, `READ-ONLY`, `Not selected` — plus `Reconnecting · attempt 2 of 5` in the ride. |
| `DEV-06` | shown | `DSN-02 · Stale — phone workout`, `· Gap token`, `· Locked` | `Stale · 18 s`, `last sample 18 s ago`, `GAP 00:12 · 12 s missing · after it: live`, and `No samples were invented while the radio was off.` |
| `DEV-07` | shown | `DSN-02 · Reconnect — phone workout` | `Reconnecting · attempt 2 of 5`, `next try in 4 s` on the 1-2-4-8 s schedule, then `target re-applied · recording never stopped`. |
| `DEV-13` | shown | `DSN-01 · Devices — roles and states` | Power row reads `BLE · ANT+ · one entry, transport picked here` (`BLE` active, `ANT+ standby`); panel shows `Transport · BLE / ANT+`. |
| `LIVE-06` | shown | `DSN-02 · Stale — phone workout`, `· laptop ride`, `· phone free ride` | Per-source age in the gauge line and in the stat label (`POWER · STALE 18 s`), not only in a notice. |
| `WKT-23` | shown | `DSN-05 · Blocks sheet — phone` | All six blocks with `BLOCK / DUR / TARGET / AVG W / CAD / HR`, the faded block called out (`−35 W`), `6 of 6 blocks`. |
| `PLT-22` | shown | `DSN-02 · Locked — ride continues` | `While the screen was off` → `Recording continued · ride clock never stopped`, `Radio suspended · uploads paused, nothing dropped`, `1 gap in the record`, `Target re-applied`. |

`WKT-13` stays open deliberately. The `empty-state` master cannot carry it as drawn: its body is
`Recorded rides will appear here.` — a history string on a workout master — and the only screen it
could sit in, `02 Choose workout`, is the populated library that carries `WKT-01/03/24/27`, so an
instance there would replace the library rather than show a state. The requirement also asks for a
reason per bad file (`missing target`, `zero-length segment`), which the master has no field for.
`WKT-13` therefore needs a library-error state frame, not an insert, and is left open. The master's
hidden `disc-removed` ellipse (48×48 at `-1665, 1600`) was left untouched.

Exports read back clean: `DSN-02 · Stale — phone free ride` renders gauge, stale line and stat labels
without overlap; `DSN-05 · Blocks sheet — phone` renders the sheet over the scrim with all six rows
and no clipped text. No board was edited in this batch, so nothing else could move.

Remaining open after this batch: 55 `missing` (44 of them design gaps), 35 `partial`, 38 `shown`,
13 `interaction only`. Still the expensive ones by design: `DATA-05/08/10` (export, trim, backup),
`SYNC-10/11` second destinations, `LIVE-07` layout picker, `PLT-07/08` device pairing and `CLU-*`.

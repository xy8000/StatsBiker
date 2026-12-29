# Design ↔ requirements coverage matrix

Read-only reconciliation of the 26 named Penpot frames on `Page 1` against the **132 counted
features** — 134 active feature IDs: nine `n/a` rows are counted nowhere and `DATA-12` shares
`DATA-10`'s row — and 8 active capabilities held in OpenProject project `statsbiker` (135).
Nothing in the design file was changed; the work-package changes of 2026-12-12 are listed in
§26. The base count read 141 until
the 2026-12-12 sweep (§18) recounted the rows from the document: 139 was the figure the matrix
could carry, because two deleted WKT rows were still inside the old sum; PLT-04's withdrawal on
the same day (§20) took the active base to **138**, the scope cut of 2026-12-12 (§21) took it to **134**, the `DATA-08` withdrawal of the same day (§22) took it to **133**, the `n/a` reclassification plus the `DATA-12` merge (§26) took it to **126**, §27 took it to **119** (four earlier withdrawals moved out of the count, three storage rows to `n/a`), and §29 takes it to **118** (`PLT-09` to `n/a`), the SYNC-17 recount of 2026-12-13 takes it to
**120**, and §33 brings CAP-09's eleven TV rows in — `TV-10` leaving CAP-07 for its own capability
— to **130**, and §34 adds the in-ride scale control row **`WKT-29`** to **131**, and §35 withdraws `LIVE-05` to **130**, §36 adds the Error reports row **`PLT-25`** (a feature, no frame yet) to **131**, and §37 adds the
short-ride dialog **`SYNC-18`** as the matrix's first `missing` row and moves **`DEV-13`** to
`backlog` (the tracker's 2026-12-20 re-plan), to **132** counted features.

- **Design source:** Penpot, `Page 1`, 12 mobile frames (390×844), 12 laptop frames (1440×900) and
  the two TV frames (1920×1080), plus `COMPONENTS` (24 masters at the 2026-12-07 build; 52 at the
  2026-12-12 sweep, §18) and the MARKER board. Every frame was read child by child and
  only text and named sub-boards were used as evidence.
- **Requirement source:** OpenProject types 140 (8 capabilities, of which CAP-05 is closed) and
  136 (132 active feature IDs after the 2026-12-07 analysis cut, the 2026-12-12 recount, PLT-04's
  withdrawal and the §21 scope cut; the eleven `withdrawn` rows `SYNC-14`, `CLU-14`, `LIVE-07`, `PLT-24`,
  `PLT-04`, `DATA-08`, `DEV-09`, `LIVE-08`, `LIVE-09`, `WKT-28` and `LIVE-05` are kept). Nine analysis features (ANA-01…ANA-09) were deleted; ANA-10,
  ANA-11 and ANA-12 moved to CAP-04, CAP-02 and CAP-07. Test work package 310 was ignored. The
  130 counted feature descriptions match `docs/requirements.md` verbatim; nine more are `n/a` (§26, §27,
  §29).
- **Built:** 2026-12-07; CAP-05 cut applied the same day.
- **Page at the 2026-12-12 sweep (§18):** 112 content boards plus `COMPONENTS` (52 library
  entries, 61 children), extent 10 368 × 59 300, 0 root-level overlaps. §19 added one sheet:
  **113 boards, extent 10 368 × 60 060.** §2 and §3 are maintained
  per batch; the frame list in §1 and the element list in §5 are the 2026-12-07 read.

## How to read a status

| Status | Meaning |
|---|---|
| **shown** | A named element or text in the listed frame renders the behaviour or its output. |
| **partial** | The frame shows part of it; the evidence column names the missing part. |
| **missing** | No frame shows it and no element implies it. A row with no user surface at all carries **`n/a`** instead (below) and is not counted as a design gap. |
| **interaction only** | A runtime behaviour a static frame cannot display; the evidence column names the frame that implies it. |
| **withdrawn** | The operator removed the feature; it carries no design and no requirement, is excluded from the active total, and is never ranked. |
| **backlog** | A `could` row with no v1 commitment and no design owed; counted as neither **shown** nor a design gap, and kept inside the counted feature total. |
| **n/a** | A feature that carries no design and is owed none: architecture, a protocol choice, internal store behaviour, or a quality claim rather than a screen. Counted in nothing — not **shown**, **partial**, **missing**, **interaction only** or **backlog** — excluded from the feature total and from every design-gap figure, and never ranked. The row is kept with its reason. |
| **dropped** | The feature was deleted with the 2026-12-07 CAP-05 cut; it carries no design and no requirement. |

A frame is never credited for something it could contain. Where a rule exists only as a shape
colour, an arc or a trace (something the text cannot confirm), the row says so and does not
claim it.

## 1. The 24 frames, one line each

With `TV1 Connect` and `TV2 Workout` (1920 × 1080) the matrix names **26 frames**. The two TV frames
are not repeated here: they were built after the 24 and are described in the added-frames table
below with the later boards, and each of them is read element by element in §2's CAP-09 section.
The page as read 2026-12-14: **170 root children — 158 boards and 12 section headings at the page
root** (`h-Home` … `h-TV`, `h-Components`; the three `DSN-15` state frames of §34 are the last
addition) — extent 6 234 × 73 136, `TV1 Connect` at `438, 62 396`
and `TV2 Workout` at `438, 63 524`
(the 112-board / 10 368 × 60 060 figure of §18 is the 2026-12-12 measurement, not this one).

| Frame | Client | What it is about |
|---|---|---|
| `01 Home` | m | Athlete name, `Start workout` and `Free ride`, a `Planned` list of two sessions dated Today and Tomorrow with generated thumbnails, a paused-ride footer (`37:30 · paused`, `Resume`) and a four-slot tab bar. |
| `02 Choose workout` | m | The library as the athlete browses it: `YOUR WORKOUTS` above one own template, then `30 / 60 / 90 / 120 MINUTES` groups, each row with name, one-line description, `50 min · Z3` meta and a thumbnail profile. No footer, no start control. |
| `03 Pre-ride check` | m | Four device rows by category with `Ready` and the product as secondary text, then read-only `FTP 225 W`, `MAX HEART RATE 185 bpm` and `SCALE 100 %` values with no Settings path and no hint, a `DURATION · FROM THE REPEAT COUNT` value of `60:00`, an `ERG\|SIM` segmented control and a `Back` / `GO` bar. |
| `04 Workout (gauge)` | m | The live workout: block name and `INTERVAL 6 / 7` and `TARGET 203 W` in the header, a 358×280 gauge with `218 W` and `+15 W`, a notice icon in its top-right, a 12 px zone bar, `POWER / HEART RATE / CADENCE` as NOW\|AVG, `INTERVAL LEFT 08:30` / `WORKOUT LEFT 12:30`, an `ERG\|SIM` switch, and `Back` / `Pause` / `Next`. **Design record (2026-12-24, #346):** the frozen frame draws the ERG state with the `%` stepper; the live product now puts the **gear stepper** (`RESISTANCE`, `n / 9`, `0…9`) in that band slot whenever SIM governs a planned ride (the ScaleStepper stays in ERG, the target readout stays `TARGET · NOT ENFORCED`) — an open record to redraw when Penpot is available again (no Penpot call made). |
| `05 Summary` | m | Post-ride summary: six stats (duration with recorded/paused split, avg and max power, work, cadence, heart rate), a zone bar, an `of which SS` line, a 164-high power+HR graph with axis values, `Synced to Intervals.icu`, and `Quit` / `Done`. No zone table, no interval table, no device line. |
| `07 Free ride` | m | A ride with no plan: `Free ride` / `Manual resistance`, a gauge with `196 W` and no target or delta, stats for power, heart rate (`N.A.`), cadence, `ELAPSED 12:41` and `RESISTANCE 42 %`, an `ERG\|SIM` switch with SIM active, and `End` / `Pause`. **Design record (2026-12-23):** the frozen frame still draws `RESISTANCE 42 %`; the live product (WKT-26 amended 2026-12-23) shows the SIM gear `RESISTANCE n / 9` with the `−`/`+` stepper step 1, `0..=9` — an open design record to redraw when Penpot is available again (no Penpot call made). **Design record (2026-12-24, #348):** the frame's greyed gauge is the no-target state only; the live screen is the workout composition without a plan/target — gauge greyed while no watt target exists and otherwise live (band, dot, delta), no progress bar at all, wide `CurrentBlock` card and topbar `Free ride · Manual …`; frozen frame to be redrawn when Penpot returns (no Penpot call made). **Design record (2026-12-24, #349):** the SIM gear stepper carries no label line — the box is 44 px like the ERG watt stepper, `/ 9` stays inline and the compact `RESISTANCE` stat cell stays; frozen frame to be redrawn when Penpot returns (no Penpot call made). |
| `08 Setup` | m | The first-run permission screen: five rows (Bluetooth `Granted`, Location `Denied`, Notifications / Background activity / Battery optimisation `Not asked`) each with a purpose line, `YOUR NUMBERS` with FTP and max-HR steppers, and `Back` / `Continue`. |
| `09 Settings` | m | The settings list: `ATHLETE` (heading only, with the FTP and max-HR steppers at the bottom), `DEVICES → Paired devices 3` and `Cluster → Pixel 8 · phone`, `SIGNALS` with Interval countdown / Workout end / Notice tones toggles, `SYNC → Intervals.icu Connected`, `PRIVACY & DATA → Privacy & data 2 of 5 granted`, `WORKOUTS → Restore starter workouts`, and a footer `Version 0.1.0 · schema 3`. |
| `10 Pair device` | m | `Add device`: a `NEARBY` list of three tiles (Wahoo Kickr `Trainer`, Assioma pedals `Power`, Garmin HRM `Heart rate`), each with a three-dot score and a `Pair` link, the note `Only one trainer can control at a time.`, and `Back` / `Scan again`. |
| `11 Notice dialog` | m | Frame 04 behind a dialog: severity icon, `ERG target not taken`, `The trainer accepted the target but power did not follow for 28 s.`, and two equal actions `Pause` / `Sim`. **Design record (2026-12-29, #413):** the frame draws the ERG case only; NTC-04 now offers the actions that do something in the control mode — in SIM the same dialog carries one full-width `Pause` slot (no `Sim`) and the body says `Choose Pause.` — an open record to redraw when Penpot is available again (no Penpot call made). |
| `12 Sync` | m | The existing `Intervals.icu` destination plus the two new entries `Strava` and `Garmin Connect` (`Not connected`), a `Field mapping` row, the four category switches, and the queue: `Strava upload` `Later · next attempt 15:10` and `Garmin Connect` `importing 12 of 40 · cancel?` (`Importing`, §27). |
| `13 History` | m | Five ride rows (date, `1:04:12 · 512 kJ`, `synced` / `not synced` / `local only`) under `DECEMBER 2026` and a tab bar. No filter, no workout name column, no row action. |
| `L01 Workouts` | L | The laptop library: nav rail, `Workouts` / `5 sessions · 30 to 120 min`, `YOUR WORKOUTS` plus 30 / 60 / 90 / 2 HOURS groups, 108-high rows with a 420×68 preview, and `New workout` in the header. No primary action and no row start. |
| `L02 Ready to ride` | L | The laptop pre-ride check: `4 sensors ready · ERG` in the header, three `cmp / stepper` instances at `264,13004` / `13100` / `13196`, 640 × 96 each (FTP 225 W · max HR 185 bpm · scale 100 %) with their bounds and no Settings path, a `MODE` ERG\|SIM segmented control, a five-row category/device/status table including `Second power — Not selected`, and `Back` / `GO`. |
| `L03 Ride` | L | The laptop live ride: power `206 W` with `+3 W vs target`, `TARGET 203 W · Z3`, HR / cadence / interval-left trio, an `INTERVALS 5/7 done` queue, a 984×484 two-axis graph with a POWER/TARGET/HEART RATE legend, a block overview strip, a five-cell session strip, and a bar with `Pause` / `Lap` / `End`, device chips and `ERG\|SIM`. **Design record (2026-12-24, #346):** the live product's laptop footer carries the gear stepper beside the mode switch when a planned ride is in SIM (ScaleStepper in ERG, `StatTarget` unchanged); the frozen frame to be redrawn when Penpot returns (no Penpot call made). |
| `L04 Summary` | L | The laptop summary: six 32/600 stats, a zone bar, a full zone table (`ZONE / TIME / SHARE / AVG W / AVG HR`, Z1–Z7 with names plus the `of which SS` note), `Synced to Intervals.icu`, and `Done` plus a `Details` header action. |
| `L05 Free ride` | L | The laptop free ride: `ELAPSED 12:41` with `AVG POWER 214 W · NO PLAN`, a 2×2 stat grid (power, heart rate `N.A.`, cadence, resistance) with averages, `No target — resistance is yours.`, and `End` / `Pause` with SIM active. No gauge, no graph. The resistance stat follows the SIM gear `n / 9` (WKT-26 amended 2026-12-23; frozen frame to be redrawn when Penpot returns). **Design record (2026-12-24, #348):** superseded by the live wide ride composition — the L03 screen without a plan (stats column with power, target when set, trio and `CurrentBlock`; live graph with playhead; footer stepper; topbar `Free ride · Manual …`); L05 is kept for the record only (no Penpot call made). **Design record (2026-12-24, #349):** the live ladder's SIM gear stepper has no label line — the box is 44 px like the ERG watt stepper, `/ 9` stays inline (no Penpot call made). |
| `L06 Setup` | L | The laptop first-run screen: five permission rows with a 24×24 checkbox, purpose line and status (`Granted` / `Denied` / `Not asked`), `Open settings` and `!` on the denied row, `Your numbers` with two steppers, and `Continue`. |
| `L07 Settings` | L | Two-column laptop settings: `Athlete` (FTP, max HR), `Workouts` (Restore starter workouts), `Signals` (three toggles), `Privacy & data 2 of 5 granted`, and full-width `Sync → Intervals.icu Connected` then `Cluster — 3 members · 2 leases · Pixel 8 controls ›` rows. |
| `L08 Devices` | L | The laptop device table: `CATEGORY / DEVICE / CONNECTION / SIGNAL / PRIORITY`, seven rows (power, cadence, heart rate, trainer control, second power, fallback trainer, fallback power with `Not configured`), signal `Good` / `Weak`, priority `1`, and `Add device` in the header. |
| `L09 Notice rail` | L | The laptop ride screen with an actionable notice in the reserved rail: a 984×56 band across the top of the chart panel (424,88) holding `cmp / notice-row` — `ERG target not taken` / `The trainer took 203 W but power did not follow for 28 s.` — and the two fixed slots `Pause` / `Sim` at 96×32. No dialog, no scrim, no top-bar chip. The plot area below is the same box as `L03`. **Design record (2026-12-29, #413):** the frame draws the ERG case; in SIM the same rail carries the `Pause` slot alone (no `Sim`) — an open record to redraw when Penpot is available again (no Penpot call made). |
| `L10 Sync` | L | The laptop sync surface: `Intervals.icu` plus `Strava` and `Garmin Connect` (`Not connected`), `Field mapping`, the four category switches, `Disconnect`, and the queue's fifth row `Garmin Connect` `importing 12 of 40 · cancel?` (`Importing`, 1152×56 at `264, 896`, §27). |
| `L11 Summary details` | L | The laptop ride detail as a graph: a 1152×520 two-axis chart, one facts line (`1:04:12 · 50:00 recorded · 171 W avg · 268 W max · 512 kJ · SS 30:00 · 87 rpm · 142 bpm`), one devices line and a `snapshot` line, plus one `Export` `cmp / button-secondary` 200×40 at 1216,812 — bottom-right, the only control on the screen. |
| `L12 History` | L | The laptop history table: `DATE / WORKOUT / DURATION / AVG W / WORK / SYNC`, six rows, `6 rides · all synced`. No filter or sort control and no per-row action. |

### Frames added since the 24 (read 2026-12-10)

The page now holds 113 root boards (§19); it held 88 before the 2026-12-11 batch, which added the ten
frames of band E (`y 50 000`–`y 54 444`). They are not repeated here: `dsn-06-history-actions.md`
carries each one with its box and its decisions — the ride-actions sheet, the trim state, the
duplicate prompt and the merged ride, retention with its confirmation, and backup & restore, the
last two on both clients. The frames below are the ones the cluster and platform rows cite; they
are read, not inferred from their names.

| Frame | Client | What it is about |
|---|---|---|
| `DSN-10 · Cluster — laptop` | L | `Cluster` settings screen: `MEMBERS` (3 rows, `ROLE` / `OWNS` / `CONTROLS` / `LINK` / `STATE`), `QUORUM` (`Quorum 2 of 3` chip and nothing else), `LEASES — one per peripheral` (3 rows with `OWNER` / `CONTROLLER` / `FENCE` / `TTL`), `REPLICATION` (3 rows with `LAST CONVERGED` / `PENDING` / `STATE`). |
| `DSN-10 · Cluster — read-only — laptop` | L | Same table as the `Mirrored` member: subtitle `controlled by Pixel 8 · phone`, `Read-only` chip, the laptop at `Mirrored` / `read-only` with `—` in `OWNS` and `CONTROLS`, every lease owned by the phone, and a dimmed `Re-claim Power meter · 4iiii` action marked `controller only`. |
| `DSN-10 · Cluster — take over — laptop` | L | Controller `silent 14 s`, TTLs down to `0.9 s left` / `0.6 s left`, `REPLICATION` at `stale`, and an enabled `Take over` action row (`LP-XPS 15`, `2 leases`, `available ›`). |
| `DSN-10 · Take over — confirm — laptop` | L | Scrim plus `cmp / notice-dialog`: `Take over control?`, `Pixel 8 · phone loses control; its 2 leases are released and its ride keeps recording on the phone.`, `Take over` / `Cancel`, and `Logs 17:42:08 · CONTROL · 0x07 · take over by LP-XPS 15 · 2 leases released`. |
| `DSN-10 · Cluster — failover — laptop` | L | `controller lost · 6 s ago`, notice `LP-XPS 15 · laptop holds control` (`took over from Pixel 8 · phone 6 s ago`), laptop promoted to `Main` / `writes`, phone `lost` / `no heartbeat` / `○○○ none`, both live leases re-owned under `fence 12`, power meter `lost` / `no samples`, tablet `snapshot 42 %`. |
| `DSN-10 · Cluster — phone` | m | The same failover state at 390: notice, `MEMBERS` / `LEASES` / `REPLICATION` as `cmp / cluster-row-phone` rows (name + meta + state), `Quorum 2 of 3` footline. |
| `TV1 Connect` | TV | 1920×1080 idle screen at `438, 62 396`: `StatsBiker · no session` over one focusable action `Start workout` (its `focus-ring`, 468 × 124 at 726, 478, 2 px `#5B8CFF`), `Last session: 2026-12-07 · 1:04:12`, `Managed from your laptop or phone`, and the roster `MEMBERS · 4 · QUORUM 3 OF 4` with `Google TV · display only · no BLE, no trainer` in it. The `Press Connect on your remote · session appears here` line the earlier reads relied on is gone (§33). |
| `TV2 Workout` | TV | 1920×1080 ten-foot workout at `438, 63 524`: `Sweet Spot 3×12`, `INTERVAL 4 / 7`, `203 W` / `TARGET 200 W` / `Z3`, full-width two-axis graph, `142 bpm` / `88 rpm` / `37:30` / `412 kJ`, `Live from MacBook · WLAN`. |
| `DSN-08 · Data & privacy — phone` / `- laptop` | m / L | `ON THIS DEVICE` (rides stored, retention, last backup, back up now), `OUTBOUND` (one switch per destination, all `Off`), `EXPORT`. The `Schema` row and the whole `MIGRATION & ROLLBACK` block were removed on 2026-12-12 (§29), and no screen states a version any more. |
| `DSN-10 · Parity — laptop` | L | The parity contract as a sheet (§19), 1440 × 760 at `0, 59 300`: three `cmp / statement-block` instances, `WHAT MUST AGREE` (the five classes), `WHERE IT IS CHECKED` (join, batch, a silent peer's return, export), `WHEN A MEMBER DISAGREES` (resync, never a merge), and one closing line. Header only; no rail, no rows. |

## 2. The matrix (132 counted features; 9 `n/a`; 11 dropped; 11 withdrawn)

`WP` is the OpenProject work-package id; the feature id is the requirement key. Frames are named
exactly as in the layer list.

### CAP-01 — Ride capture and device connectivity

**15 counted features** (1 `n/a`: `ERG-04`; `DEV-09` withdrawn) · **12 shown**, 0 partial, 0 missing, 0 interaction only, 3 backlog.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `DEV-01` | 311 | Discover and pair BLE trainers exposing FTMS (service 0x1826), read Feature (0x2ACC), Indoor… | `10`, `03`, `L02`, `DSN-01 · Device fault — laptop` | **shown** | `DSN-01 · Device fault — laptop` draws the missing-characteristic report before Start: `0x1826 Service · advertised`, `0x2ACC Feature · read`, `0x2AD2 Indoor Bike Data · read`, `0x2AD9 Control Point · missing`, the device row reads `Read-only` / `no Control Point`, and the panel states `ERG · RESISTANCE — Disabled — no Control Point` with `Target writes cannot be accepted on this trainer. Recording is unaffected.` and `RECORDING — Power + cadence · still recorded`. The pair tiles on `10` and the four Ready rows on `03`/`L02` stay. |
| `DEV-02` | 312 | Discover and pair BLE sensors for heart rate (0x180D), cycling power (0x1818), cadence and… | `10`, `03`, `L02`, `DSN-01 · Device fault — laptop` | **shown** | Discovery is per metric and independent of the trainer: `10` pairs trainer, power and heart rate; `DSN-01 · Devices — roles and states` and `- Device fault` carry a cadence row (`Wahoo cadence · BLE · last sample 3.1 s ago`) and a speed row (`Wahoo speed sensor · 0x1816 · discovered, not in use`) as separate entries, each with its own state and priority. |
| `DEV-03` | 313 | Discover and control ANT+ FE-C trainers through an ANT+ USB stick on the laptop client,… | — | **backlog** | Backlog (2026-12-12): no ANT+ transport anywhere; L08's CONNECTION column only ever shows BLE. Counted neither shown nor a design gap; no UI is owed while the operator has no ANT+ stick. |
| `DEV-04` | 314 | Assign every connected device a role (control, power, cadence, heart rate, speed), resolve… | `L08`, `10`, `03`, `L02`, `DSN-01 · Source switch — laptop ride` | **shown** | `DSN-01 · Source switch — laptop ride` switches the source mid-ride: `Displayed and recorded power` lists `Assioma Duo · ANT+ · 206 W · priority 1 · selected` above `Kickr V5 · BLE · 203 W · priority 2`, states `Switch takes effect in 1.4 s · no reconnect`, keeps `ERG regulates on Kickr V5 — control`, records `Written to the ride · 12:41:07`, and the rail announces `Power source · Assioma Duo · switched 12:41 · recording now from Assioma · ERG still on Kickr`. Two trainers stay connected in one table (Trainer control + Trainer 2). `DSN-01 · Devices — roles and states` now reads `ERG regulates on Kickr V5 · Assioma records only` — the earlier line had the meter regulating, which DEV-04 forbids (no Power Match). |
| `DEV-05` | 315 | Drive every device through one explicit state machine (idle, scanning, connecting, ready,… | `DSN-01 · Devices — roles and states`, `DSN-02 · Reconnect — phone workout` | **shown** | `Ready` / `Not selected` / `Degraded · still recording` / `Lost · stopped, retrying` / `READ-ONLY` as one state per device row, set before Start; the ride frames add `Reconnecting · attempt 2 of 5` and `Reconnected · gap kept`. `connecting` is only implied by `reconnecting`. |
| `DEV-06` | 316 | Detect a sample gap (no data within twice the expected period), keep recording everything… | `DSN-02 · Stale — phone workout`, `DSN-02 · Gap token — phone stats`, `DSN-02 · Locked — ride continues` | **shown** | `Stale · 18 s` / `last sample 18 s ago` on the gauge and `POWER · STALE 18 s` in the stat row; the gap itself is drawn **bare** — a 6 px amber dot on the phone's `gap-token` chip and the hole-plus-edges band with its dot in the laptop graph, **no label and no hint** (2026-12-13); the locked frame names the gap it kept: `1 gap in the record` · `23:36:48 – 23:37:00` · `00:12`. |
| `DEV-07` | 317 | Reconnect automatically with backoff (1, 2, 4, 8 s, capped at 15 s), re-request FTMS control… | `DSN-02 · Reconnect — phone workout`, `DSN-02 · Gap token — phone stats` | **shown** | `Reconnecting · attempt 2 of 5`, `next try in 4 s` (attempt 2 at 4 s is the 1-2-4-8 s schedule) and, after reconnection, `target re-applied · recording never stopped`. |
| `DEV-08` | 318 | Switch control mode during a ride between ERG and SIM, in both directions and at any point,… | `04`, `07`, `L03`, `L05` | **shown** | ERG\|SIM switch in the ride bar on both clients with the active mode rendered. |
| `DEV-09` | 319 | Withdrawn 2026-12-04: calibration is not part of the product | — | **withdrawn** | **Withdrawn 2026-12-04 (no calibration).** Nothing owes a design and no requirement is live; the row is kept for the record, uncounted and unranked (§27). |
| `DEV-10` | 320 | Keep a per-ride connection log (connect, disconnect, error codes, control timeouts) exportable… | `DSN-09 · Connection log — phone`, `- laptop` | **shown** | Time/source/code/message rows across two clients, `All / Connection / Setpoint` filter, and `.txt` + `.json` export in the screen's action area. |
| `DEV-11` | 321 | Remember paired devices and reconnect to them at ride start, preferring the last successful… | `03`, `L02` | **shown** | `DSN-01 · Devices — roles and states` states the memory and the last role in one line: `Remembered 2026-12-06 · last roles kept · fallback: Kickr power after 2 s`, with every remembered device `Ready` before Start — the precondition for the three-tap path (`dsn-alignment.md`). |
| `DEV-12` | 322 | Support vendor-specific trainer services (Wahoo CPS, Tacx FE-C over BLE, Elite) behind the… | — | **backlog** | Backlog (2026-12-12): no vendor-service surface and none owed in v1; FTMS is the only path drawn. Counted neither shown nor a design gap. |
| `DEV-13` | 323 | Treat a peripheral that is reachable over more than one transport | `DSN-01 · Devices — roles and states`, `L08 Devices` | **backlog** | Backlog since 2026-12-20: the tracker moved `DEV-13` to the `Backlog` version at `Low`, with the ANT+ adapter `DEV-03` still deferred, so no second transport exists to choose between and no design is owed while it sits there. Counted neither shown nor a design gap. What the frames already draw: power row carries `BLE · ANT+ · one entry, transport picked here` with `BLE` active and `ANT+ standby`, and the selected-device panel shows `Transport · BLE / ANT+`. |
| `ERG-01` | 324 | Drive every ERG target through one setpoint state machine (requested, applied, drift,… | `11`, `DSN-03 · Setpoint — laptop ride` | **shown** | `DSN-03 · Setpoint — laptop ride` runs one machine through the states with time, target, acknowledgement and outcome: `requested 213 W` -> `applied · ack 0x12 · 1.2 s` -> `drift · 38 W low · 28 s` -> `retrying · 3 of 6 · next 4 s` -> `warned · transient` -> `resolved · in band · 3.1 s`, with the schedule `0.5 · 1 · 2 · 4 · 8 s, then 15 s cap · six writes`. The rail carries the same attempt (`Retrying · write 3 of 6 · next 4 s`); `DSN-09 · Connection log` keeps the retry and timeout rows. |
| `ERG-02` | 325 | Decide that a target was not taken over by either detection rule in §9.3 | `11`, `DSN-03 · Setpoint — laptop ride` | **shown** | `DSN-03 · Setpoint — laptop ride` names both detection rules — `Sustained: 38 W low over the 5 s window after settling` and `Permanent: ack write, power within 5 W for 10 s` — and classifies the fault `transient` in the trace (`warned · transient`) and in the rail's cause line (`... for 28 s · transient`). |
| `ERG-03` | 326 | Acknowledge and resolve an open setpoint notice automatically within 2 s of the connection… | `DSN-03 · Setpoint — laptop ride` | **shown** | The rail's notice carries its own timeout on the notice dialog's caption + track pattern: `countdown` box `4020, 55499` · `120 × 26`, `Clears itself in 2 s` (11/400, ink `78.5 × 14`, right edge `4140`) over a `120 × 2` track at `4020, 55523`, fill `#F5A524`. The row is `3412, 55494` · `600 × 44`; the frame `1440 × 900`. The disappearance now reads as the 2 s running out, with no sentence and no click. Sibling overlaps 159 before and 159 after — 0 new. |
| `ERG-04` | 327 | Write every setpoint write, retry, fault decision and notice transition to the per-ride… | — | **n/a** | **n/a (2026-12-12):** log-row content is a quality claim, not a screen — the per-ride log is drawn by `DEV-10`, and this row asks for rows inside it, not a new surface. No design is owed; counted nowhere. |

### CAP-02 — Live view and graphs

**13 counted features** (`LIVE-05`, `LIVE-07`, `LIVE-08`, `LIVE-09` withdrawn) · **13 shown**, 0 partial, 0 missing, 0 interaction only.

**2026-12-14 (`t_6a7b62ad`):** `LIVE-05` withdrawn — an athlete can never split a block; the only block action is `Next` (`WKT-12`), more repeats are `WKT-06`, a scale change is `WKT-29`. The split rows drawn on ten laptop frames, the split clause on `DSN-10 · Parity — laptop` and the four `Foundations` copy lines belonged to the withdrawn feature and were removed the same day in `t_fc55c07f` (§35).

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `LIVE-01` | 328 | Provide a workout-mode screen built around a zoned gauge | `04` | **shown** | Gauge 218 W with +15 W delta, TARGET 203 W in the header, power/HR/cadence as NOW\|AVG, interval and workout remaining, notice icon in the gauge's top-right. |
| `LIVE-02` | 329 | Provide a live graph during the workout with exactly two y-axes: the left axis is watts and… | `L03`, `L03 Ride — 10 min` | **shown** | Both window states are drawn, and each axis states its span. `L03` — `WHOLE RIDE · 0:00 – 50:00`, x labels every 10:00, whole-ride segment active. `L03 Ride — 10 min` — `10 MIN · 27:30 – 37:30`, six labels every 2:00 (166.4 px, 83.2 px/min), `10 min` segment active, the same traces re-scoped 5× and clipped at 27:30, plan and zone fills re-clipped at both ends. Two axes untouched: W `0…400` left, bpm `60…200` right, 0 new overlaps. |
| `LIVE-03` | 330 | Show target versus actual power on the watt axis of the same plot | `L03` | **shown** | TARGET in the legend and a numeric '+3 W vs target' delta on the watt axis; the zone-coloured plan fill cannot be confirmed from text. |
| `LIVE-04` | 331 | Show interval progress without a text block: the multi-colour progress bar (LIVE-11) says… | `04`, `L03` | **shown** | Progress bar under the gauge, INTERVAL 6 / 7 in the header, interval/workout-left row; L03 adds '5/7 done' and the interval queue. |
| `LIVE-05` | 332 | Withdrawn 2026-12-14: manual split of an interval boundary | — | **withdrawn** | **Withdrawn 2026-12-14 (`t_6a7b62ad`): an athlete can never split a block.** The only block action on a ride screen is `Next` — skip the current block (`WKT-12`, forward only); the athlete may only set more repeats before Start (`WKT-06`), and a scaling change is not a block split (`WKT-29`). There is no manual split and no separate `lap` concept in the app, the data or the export; the ID is kept and not reused. **Design state read on 2026-12-14:** a child-by-child sweep of all 167 roots finds **0 `Split` controls** — no control shape named `split*`, no button text reading `Split`, no interaction mentioning a split (596 interactions, 0 hits). `04 Workout (gauge)` draws only the two-slot `bottom-bar-2` (`Next` 132 at 16 · `Pause` 200 at 174); `L03 Ride` draws `Pause` 168×48 at `32,20` and `Next` 144×48 at `400,20`; `L09 Notice rail` draws `Pause` only. The withdrawn feature's leftovers — result rows and copy — were removed in `t_fc55c07f` (§35): the interval-list row `6 · Split · manual · 206 W · 4:12` (`split-mark`, `split-num`, `split-name`, `split-target`, `split-duration`) on nine laptop frames (`L03 Ride`, `L03 Ride — 10 min`, `DSN-04 · Target in SIM — laptop ride`, `DSN-10 · No eligible Main — laptop ride`, `DSN-10 · Record only — laptop ride`, `DSN-10 · Cluster — peer catching up — laptop ride`, `DSN-14 · Paused — laptop`, `DSN-14 · Resuming — laptop`, `DSN-15 · Scale at min — laptop`), `Split · from Pixel 8` on `DSN-10 · Cluster — read-only ride — laptop ride`, the split clause in the parity sentence on `DSN-10 · Parity — laptop`, and four `Foundations` copy lines. After the pass: 170 roots, 626 interactions, 0 `Split` text strings and 0 `split-*` shapes. Kept for the record, uncounted and unranked. |
| `LIVE-06` | 333 | Show data freshness per source and a visible stale indicator within 2 s of a dropout, with no… | `DSN-02 · Stale — phone workout`, `DSN-02 · Stale — laptop ride`, `DSN-02 · Stale — phone free ride` | **shown** | Per-source age in the gauge line (`Stale · 18 s`, `last sample 18 s ago`) and in the stat label (`POWER · STALE 18 s`); the free-ride frame carries the same on heart rate only. |
| `LIVE-07` | 334 | Let the athlete choose which metrics and graphs are visible on the ride screen, persisted per client. | — | **withdrawn** | **Withdrawn 2026-12-12: the metric picker.** There is one ride layout with fixed metrics; nothing chooses which numbers it shows and nothing is owed. The row stays for the record, uncounted and unranked. |
| `LIVE-08` | 335 | Withdrawn 2026-12-04: no deviation alarm | — | **withdrawn** | **Withdrawn 2026-12-04 (no deviation alarm).** Nothing owes a design; kept for the record, uncounted and unranked (§27). |
| `LIVE-09` | 336 | Withdrawn: superseded by `CLU-10` | — | **withdrawn** | **Withdrawn (superseded by `CLU-10`, mirrored actions).** Nothing owes a design; kept for the record, uncounted and unranked (§27). |
| `LIVE-10` | 337 | Show cadence as a number, never as a chart: the current value renders in the live stats strip… | `04`, `07`, `L03` | **shown** | CADENCE 87/88 rpm in the stat rows; L03 shows 88 rpm and AVG CADENCE in the session strip; no cadence chart anywhere. |
| `LIVE-11` | 338 | Show a multi-colour progress bar of the workout directly under the gauge (2026-12-05):… | `04`, `07` | **shown** | 12 px zone bar with a whitened completed overlay on 04; 07 has no bar at all, which WKT-26 requires (CAP-02 AC6 and CAP-03 AC7 disagree with each other here). **2026-12-24 (#348, code change, design record):** LIVE-11 now names no bar at all on a free ride — the neutral elapsed bar of the 2026-12-20 revision is withdrawn and the component's unused `free-ride` variant is removed (no Penpot call made). |
| `LIVE-12` | 835 | Hold a paused ride as its own state: pause freezes the workout clock and every remaining time,… | `DSN-14 · Paused — phone`, `· Resuming — phone`, `· Paused — phone free ride`, `· Resuming — phone free ride`, `DSN-14 · Paused — laptop`, `· Resuming — laptop` | **shown** | Six frames in band J. Paused: scrim = frame box, card exactly centred (195, 63 122 / 720, 64 074), `37:30` frozen, `Sweet Spot · interval 6 of 7` as the only context line, `End workout` in warning `#F5A524` + `Continue` primary. The 20 % state is on the frozen screen behind the scrim — `TARGET · 20 % HOLD` / `41 W` on `04`, `TARGET · Z3 · 20 % HOLD` / `41 W` on `L03` (203 × 0.20 = 40.6 → 41); the resuming frames read `TARGET · ENFORCED IN ERG` / `203 W`. Resuming: disabled `Resuming in 3`, five-segment track with 3 lit; card → ride after 5 000 ms. `End workout` → `05 Summary` / `L04 Summary`, one click. The free ride (`07`) pauses into its own instance of the overlay — frozen `07`, no target, `12:41` and `Free ride · manual resistance` in the card — and resumes to `07`; `07`'s bar also carries `End` → `05 Summary`. Text overlaps 8/8 (phone) and 6/6 (laptop) = the base frames' own counts, 4/4 on the free-ride pair, **0 new**; body 0; 0 shapes outside; 13 interactions, 0 dangling. The 60 W → 12 W no-floor rule is stated in the row, not drawn as an extra state. The 5 s lead-in is outside the clock (LIVE-12, 2026-12-13): `37:30` holds through the whole 5 000 ms, so the resuming frames need no clock of their own and the paused figure behind the scrim stays true. |
| `NTC-01` | 339 | Model every Race Mode notice as an announcement with an 8 s cooldown and a standing state | `11`, `DSN-03 · Recoverable — phone`, `L09 Notice rail`, `DSN-03 · Setpoint — laptop ride` | **shown** | `DSN-03 · Setpoint — laptop ride` carries the announcement's fields in the rail: severity dot, cause (`target 213 W · ack 0x12 · 175 W for 28 s · transient · recoverable — no action`) and a right-hand block `PHASE · WARM-UP` / `LIFECYCLE · ESCALATED` / `TONE · on`, with no action slots while the fault is recoverable. The phone announcements name phase and actionability in the dialog and lifecycle in the cooldown line — `Warm-up · not recoverable — Pause/Sim …` with `Clears in 5 s · escalated · logs cleared automatically` on `11` and `DSN-03 · Notice dialog — phone`, `Warm-up · recoverable — no action …` with `Auto-resolving · clears in 5 s · raised` on `DSN-03 · Recoverable — phone`, whose dialog now carries one full-width `Dismiss` because Q12 allows no action while the fault is recoverable. Cooldown is the countdown line and its track; the standing state is the rail row without slots. |
| `NTC-02` | 340 | An app notice opens a dialog that takes over the 8 s announcement without pausing it | `04`, `11`, `L09 Notice rail`, `DSN-03 · Rail — laptop ride` | **shown** | App: `notice-hit` 44×44 at 322,82 in the gauge's upper-right opens `cmp / notice-dialog` (11, 358×228, no rail behind it). Laptop: the reserved rail, 984×56 at 424,88 in `L09 Notice rail` and both `DSN-03 · Rail` frames, no dialog and no scrim anywhere on the laptop. The 8 s self-close and the pixel-identical return are runtime (NFR-27's measurable), not a missing element. |
| `NTC-03` | 341 | Sound a tone for a warm-up notice when audio is enabled, always paired with the visual notice… | `09`, `L07`, `11`, `DSN-03 · Warm-up — tone and icon` | **shown** | `DSN-03 · Warm-up — tone and icon` carries `audio-on` `330, 29434` · `18 × 18` in the gauge's top-right, under the notice badge: `speaker` 7 × 13 `#A7B1C0` at `330, 29436`, `waves` 4 × 8 (1.2 px stroke) at `339, 29437`, and the `on-dot` 5 × 5 `#3DD68C` at `343, 29445` that says enabled without relying on colour alone. The visual notice is in the same frame (`1 open · warm-up ends in 1:00` at `29600`), and the tone toggles stay in `09`/`L07`. 0 new overlaps. |
| `NTC-04` | 342 | Render notice actions in two fixed slots | `11`, `L09 Notice rail`, `DSN-03 · Rail — laptop ride` | **shown** | Pause 159 and Sim 159, equal and in that order on the phone; the laptop rail carries the same two slots at 96×32 (the rail's 32 px height, style guide §9) at 772,12 and 876,12, and `DSN-03 · Rail — laptop ride` draws the recoverable case with **no action group at all** at the same 56 px rail height. |
| `ANA-11` | 396 | Moved from CAP-05 to CAP-02 (2026-12-07). Use a seven-zone model based on % FTP in every zone… | `L04`, `05` | **shown** | Z1-Z7 with names in the L04 zone table; Sweet Spot as an 'of which' line on both summaries. |

### CAP-03 — Workout library and execution

**27 counted features** · **22 shown**, 1 partial, 0 missing, 4 interaction only; the two dropped rows
`WKT-14`/`WKT-15` (deleted 2026-12-07) and the withdrawn `WKT-28` are kept below for traceability.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `WKT-01` | 343 | Treat a configured folder as the library: every valid template file in it appears without an… | `02`, `L01` | **shown** | Both libraries list templates with no import step; file-removal and local-only open cannot be verified statically. |
| `WKT-02` | 344 | Define a native template format expressing ordered segments, repeat groups, target power… | `02`, `L01` | **interaction only** | The row model (name, description, meta, preview) implies a parsed template; the format itself has no surface. |
| `WKT-03` | 345 | Render a thumbnail profile for every template in the library list, generated at load time from… | `02`, `L01` | **shown** | A thumbnail preview on every row (326x72 phone, 420x68 laptop) with axis min/max labels. |
| `WKT-04` | 346 | Render a full-size profile in the template detail view with segment boundaries, targets and… | `DSN-04 · Detail — phone`, `- laptop` | **shown** | Full-size profile with segment bounds, `Power (W)` axis, FTP line and the block table; the library row and the planned row open it. |
| `WKT-05` | 347 | Generate every preview from the parsed template model at runtime; store no per-template images… | `02`, `L01` | **interaction only** | Row previews imply runtime generation from template data; the generation itself is invisible. |
| `WKT-06` | 348 | Allow the repeat count of a repeat group to be changed before Start in whole blocks only,… | `DSN-04 · Detail — repeat 4`, `DSN-04 · Detail — duration capped`, `DSN-04 · Detail — laptop`, `02` | **shown** | `DSN-04 · Detail — repeat 4` carries an integer `REPEATS` control — value `4`, `−`/`+`, `× 10 min work block` — with the term stated under it (`+1 block = 10 min work + 4 min recovery`); the profile is redrawn to four blocks and the estimate rebuilt on the change (`74:00`, `598 kJ`, `requested 74:00 · built 74:00`, `4 blocks fit inside the 90:00 bound`). The `load 72` column was removed with the load figure on 2026-12-16 (Q18, `fixes-2026-12-16-load-figure.md`). `· duration capped` is the bound case: `3 × 17 MIN ON`, `max 84:30`, `Template max 84:30 — 90:00 was refused, not stored`, `requested 90:00 · built 84:30`. `· Detail — laptop` carries the same control (`REPEATS 3`, `× 10 min block`, `rep-dec`/`rep-inc`). Warm-up and cool-down are drawn at the same length in both repeat states, and the count only ever moves in whole blocks — there is no fractional or partial-block control. Every frame exported 2026-12-12. |
| `WKT-07` | 349 | Derive the total workout duration from the template and its repeat count, and show it as a value… | `03`, `L02`, `DSN-04 · Detail — laptop` | **shown** | 2026-12-12: the duration is read-only everywhere. `03` shows `DURATION · FROM THE REPEAT COUNT` with `requested 60:00 · built 60:00` and no bounds; `L02` shows `PLANNED DURATION` / `60 min` over `fixed by the template · not adjustable` (the `cmp / stepper` instance is replaced by a `duration-derived` board at 264, 13 392, 640 × 60); `DSN-04 · Detail — laptop` lost its `−`/`+` pair and reads `from the template · not adjustable`. No duration step remains on any surface. All three exported 2026-12-12. |
| `WKT-08` | 350 | The repeat count is bounded, and the bound is a disabled control, not a message (2026-12-12,… | `DSN-04 · Detail — laptop`, `DSN-04 · Detail — phone`, `COMPONENTS` | **shown** | 2026-12-12: `cmp / stepper` is a variant container `State = default \| at bound`; in `at bound` the `+` is `#F2F5F9` at `fillOpacity 0.35` (glyph `opacity 0.35`) with no click target, and the `−`, the value and the bounds caption are untouched. Both detail frames draw the increment disabled — laptop `rep-inc` / `rep-inc-label` 40 × 36 at `1348, 23440`, phone `inc` / `inc-label` 44 × 36 at `728, 20866`, track `#212936` and glyph `#F2F5F9` both at `0.35` — and no frame carries an error string for the control. The count on those screens stays 3 of the 1–99 range: the bound itself is the master's second variant, not a 99-block plan. |
| `WKT-09` | 351 | Recompute and display estimated duration, total work (kJ) and load after every pre-start… | `DSN-04 · Detail — phone`, `- repeat 4`, `- Planned`, `- laptop`, `DSN-04 · Pre-start — plan agrees` | **partial** | `ESTIMATE · NO RIDE YET` gives `DURATION 60:00` and `WORK 512 kJ`, recomputed on every stepper move (`requested 60:00 · built 60:00`); laptop `est-k-DURATION`/`est-v-DURATION`, `est-k-WORK`/`est-v-WORK`, phone `col-duration` and `col-work`. **Missing: `load`.** The operator decided on 2026-12-16 (Q18) that the app does not compute a workout load; the figure — the estimate column `LOAD 62`, the `before-start` column, the chart-panel sample `load 62` and `plan-meta`'s `load` — was removed from every frame and master (`fixes-2026-12-16-load-figure.md`). |
| `WKT-10` | 352 | Update the full profile and the duration and load figures within 100 ms of any pre-start… | `03` | **interaction only** | 03 implies a live preview after an adjustment; there is no preview on 03 to compare against the executed plan. (`load` is omitted per Q18, 2026-12-16 — `fixes-2026-12-16-load-figure.md`.) |
| `WKT-11` | 353 | Execute the adjusted workout in ERG mode with a defined target ramp and smoothing policy, a… | `04`, `L03`, `11` | **shown** | Running ERG target in the header and on L03, segment target in the queue, and the rejected-target notice with the previous target retained (11). |
| `WKT-12` | 354 | Support pause and resume and advance to the next block, forward only, during execution,… | `04`, `07`, `L03`, `DSN-14 · Paused — phone`, `· Resuming — phone`, `· Paused — phone free ride`, `· Resuming — phone free ride`, `· Paused — laptop`, `· Resuming — laptop` | **shown** | 2026-12-12: forward only. `L03`'s bar reads Pause · **Next** (`Pause` 168 × 48 at `32,20`, `Next` 144 × 48 at `400,20`, the outline secondary) — `Previous` is deleted and `Next` sits in the gapless slot at `400,20` with its label re-boxed to 144 wide. **No laptop ride bar carries an `End`**: the 2026-12-12 sweep removed it from all 19 (`dsn-14-paused.md` — ending a ride goes through the paused dialog's `End workout`), so the bar is `Pause` and the one block action. `04` reads **Next** / Pause in the two-slot `bottom-bar-2`, and its Pause opens the paused state rather than ending the ride; `07` is a free ride with no blocks to advance, so its bar carries `Pause` only — it opens the free-ride paused state (`12:41`). 2026-12-14 (`t_ed117041`): six laptop ride bars still carried the older block-action label — `L03 Ride — 10 min`, `DSN-04 · Target in SIM`, `DSN-10 · No eligible Main`, `DSN-10 · Record only`, `DSN-10 · Cluster — peer catching up` and `DSN-10 · Cluster — read-only ride` — and now read `Next`; the stray `Split` placeholder on `DSN-04 · Target in SIM` is deleted and its `Next` moved `584 → 400` (`fixes-2026-12-14-ride-bar-next.md`). Pause's target rule and the paused dialog are `LIVE-12`. 2026-12-12 (late): the phone bar has **no back control** — `slot-prev` (`Back`, 114 × 56 at `16, y`) is hidden on all nine `bottom-bar-3` instances, which cannot be deleted as instance children; the pair re-lays to `bottom-bar-2`'s 132 / 200 (16 · 174). Both labels are **18/600** — the two bar masters ship 18/600 and every phone bar label follows (72 of them); 13/600 was the 40-high `button-primary` label in a 56-high slot, not a bar standard. 2026-12-14 (`t_e7ed43d7`): the laptop `bottom-bar/next-block` label is **15/600 on all nine** frames that draw the slot — the eight 15/400 copies (`L03 Ride`, `L03 Ride — 10 min`, the four `DSN-10` ride frames, `DSN-14 · Paused` / `· Resuming — laptop`) were raised to the 48-high ramp, `DSN-04 · Target in SIM` was already 15/600; no 48-high 15/400 secondary button exists in the file (`fixes-2026-12-14-ride-bar-weight.md`). |
| `WKT-13` | 355 | Validate templates on load and, when an import fails, report it in a dialog that carries the… | `DSN-12 · Library error — phone`, `DSN-12 · Library error — laptop` | **shown** | Both frames carry a modal dialog over a `#000000` 0.45 scrim — 406×194 on the laptop, 358×194 on the phone — with exactly three elements: the title `Could not load 4 files`, the count line `4 of 8 templates` and the `OK` action. There is no per-file reason, file name, line or fix line anywhere on either screen: the operator dropped that requirement on 2026-12-12 (*"Der Grund muss nicht pro Datei erfolgen. Wichtig. Das gilt nur für den Import."*). The header behind the dialog reads `8 templates` with no error count, and the library under the scrim is unchanged and visible — `YOUR WORKOUTS` with the 30 / 60 / 90 / 120 groups, nothing filtered, dimmed or hidden. Both frames exported 2026-12-12. |
| `WKT-14` | 356 | ~~Import ZWO, ERG and MRC files into the native model, preserving repeat groups where the source…~~ | — | **dropped** | Deleted from the requirements on 2026-12-07, with its story (`docs/requirements.md`, CAP-03 note after `WKT-13`; Q3 re-affirmed): ZWO, ERG and MRC are not importable. The library is fed by the native format and by structured-workout import from Intervals.icu and Garmin (SYNC-17, `could`). Nothing owed. |
| `WKT-15` | 357 | ~~Provide an in-app editor that writes the native format back to the folder.~~ | — | **dropped** | Deleted from the requirements on 2026-12-07, with its story: there is no in-app editor and the library is never written from inside the app. Consequence handled on 2026-12-12: `L01`'s `New workout` primary was the entry point to that editor and is now hidden (reverse list, item 7). |
| `WKT-16` | 358 | Persist an FTP change the moment it is confirmed, and apply it to every % FTP target from the… | `03`, `09`, `L02`, `L06`, `L07` | **shown** | FTP is editable on `08`, `09`, `L02`, `L06` and `L07` (steppers) and read-only only on the phone check `03`, with no path to Settings on either check; the label states the default on `03` and `L07` (`FTP · DEFAULTS TO 200 W`), and the apply rule is drawn as `Applies from the next segment boundary` under the FTP row on `09` and `L07`. |
| `WKT-17` | 359 | Remember the control mode a workout started in | `03`, `L02` | **shown** | 2026-12-12: the carried mode is the control's own selected state, not a sentence. `03` `cmp / segmented` 358 × 44 at `16, 665` carries `ERG` filled `#5b8cff` and `SIM` unfilled; `L02` `opt-erg` 320 × 44 at `264, 13 326` filled and `opt-sim` not. The filled segment is the mode the next workout starts in, the other segment is the one-tap override, and Start offers exactly those two values. The provenance lines removed in the hint sweep only narrated it; the state they described is the segment fill. The ride's recorded mode and its source are the ride record, not a second element. |
| `WKT-18` | 360 | Switch the control mode during the workout, in both directions and at any point, without… | `04`, `07`, `L03`, `L05`, `DSN-04 · Target in SIM — laptop ride` | **shown** | `04` labels its target `TARGET · ENFORCED IN ERG` and `L03` `TARGET · Z3 · ENFORCED IN ERG`. The new `DSN-04 · Target in SIM — laptop ride` (4464, 55 400) has the mode switch on SIM and reads `TARGET · Z3 · REFERENCE IN SIM` while the interval queue keeps running — the same screen in both directions, the words swapped. **2026-12-24 (#346, code change, design record):** a planned ride in SIM now writes the SIM gear `0..=9` (selected against the momentary plan target; unknown → 2) and its band/footer stepper is the gear stepper, not the `%` scale — the frozen `04`, `L03` and `DSN-04 · Target in SIM` frames still draw the generic `DSN-04 · Target in SIM — phone` / `04` target readout and are to be redrawn when Penpot returns (no Penpot call made). |
| `WKT-19` | 361 | Scale the FTP the workout is ridden at, not the plan: every workout starts at n = n₀… | `03`, `L02`, `04`, `L03`, `DSN-15 · Scale at max — phone`, `DSN-15 · Scale after block boundary — phone`, `DSN-15 · Scale at min — laptop` | **shown** | 2026-12-14: the stored pre-ride scale is the ride's start (`n = n₀ + d`, the `L02` stepper writes `n₀`, `03` is read-only, and the ride's own steps `d` are never written back). The in-ride control is `WKT-29`: `04` shows `SCALE − 100 % +` at `16, 690` with the target `203 W` at `218, 690`; `L03` shows it in the header at `1226, 4`; both screens carry `effective FTP` (`+15 W · effective FTP 225 W` on `04`, `+3 W · effective FTP 225 W` on `L03` after the `cmp / stat-power` master was raised; `DSN-04 · Target in SIM` carries the same line) — the old `eff FTP` wording is gone. The state frames prove the rule: `DSN-15 · Scale at max — phone` reads `200 %`, target `405 W` (90 % × 450 W), delta `−187 W · effective FTP 450 W`; `DSN-15 · Scale at min — laptop` reads `50 %`, target `101 W`, delta `+105 W · effective FTP 112.5 W`; `DSN-15 · Scale after block boundary — phone` reads `80 %`, `Cool-down` / `INTERVAL 7 / 7`, target `90 W` (50 % × 180 W) and delta `+128 W · effective FTP 180 W` — the target follows both the new scale and the new block. Gauge untouched (`16, 80 · 358 × 280`, 19 shapes) and graph untouched (`424, 88 · 984 × 484`, 59 shapes). **2026-12-24 (#346, code change, design record):** on a planned ride the scale is stepped in ERG — the ScaleStepper steps aside for the gear stepper in SIM (WKT-26, WKT-18) while the scale stays in force (`effective FTP` line unchanged); the frozen scale frames (`04`, `L03`, `DSN-15`) draw the ERG state and hold. |
| `WKT-20` | 362 | Provide exactly one scheduling surface: a planned workouts list that starts with today | `01`, `DSN-04 · Planned — one tap to detail` | **shown** | The Today row on `01` now carries a `Start` chip (62×24, brand fill, at 296, 1381) beside the name; the preview behind it is `DSN-04 · Planned — one tap to detail`, which ends in `Start · 18:00 plan`. Tomorrow's row carries no action — a future session is not startable now. The old note '(WKT-04 missing)' was stale: WKT-04 has been shown since the detail pair was drawn. |
| `WKT-21` | 363 | Sound interval signals, grouped into categories the athlete switches on or off in settings… | `09`, `L07` | **shown** | SIGNALS: Interval countdown, Workout end, Notice tones, each a separate toggle on both clients. |
| `WKT-22` | 364 | End a workout without a cooldown ritual: on the last beep the trainer keeps the resistance the… | `07`, `L03`, `05` | **interaction only** | End controls and the summary imply finalise-once with the resistance retained; the trainer state is not static. |
| `WKT-23` | 365 | Show a post-ride summary that lists every statistic one under another | `05`, `L04`, `L11`, `DSN-05 · Blocks sheet — phone` | **shown** | `Blocks` sheet lists all six blocks with `BLOCK / DUR / TARGET / AVG W / CAD / HR`, flags `Threshold · faded from 12:40` with `AVG 185 W · −35 W`, and closes on `6 of 6 blocks`; the summary frames still carry stats, zone bar/table, graph and sync. |
| `WKT-24` | 366 | Ship a starter library so the first run is not empty and the three-tap path works on day one:… | `02`, `L01` | **shown** | Four starter sessions, one per 30/60/90/120 slot, listed in four groups. |
| `WKT-25` | 367 | Offer Restore starter workouts in the library settings: it re-adds any of the four that are… | `09`, `L07` | **shown** | 'Restore starter workouts' row in settings on both clients. |
| `WKT-26` | 368 | Support a free ride (2026-12-05): a session with no plan, started from the home screen,… | `07`, `L05` | **shown** | Free ride: no plan, SIM active, elapsed and resistance as stats, no zone bar, no lap control, no live graph. **2026-12-23 (code change, design record):** SIM now has ten gears `0..=9` (stepper step 1, stat `RESISTANCE n / 9`, gear `0` = no resistance) and ERG → SIM restores the remembered gear or the learned gear at or below the ERG target (unknown → 2); the frozen frames still show `RESISTANCE 42 %` and are to be redrawn when Penpot is available again (no Penpot call made). **2026-12-24 (#346, code change, design record):** the same gear control now governs a planned ride in SIM too (start in SIM, ERG → SIM against the momentary plan target, the notice `Sim` slot, learning during any SIM phase, accept-and-show on a record-only ride); the `07` / `L05` free-ride frames keep the gear note above, a planned-ride SIM frame is still to be drawn (no Penpot call made). **2026-12-24 (#348, code change, design record):** the free ride is the workout composition without a plan/target — gauge greyed only without a watt target (then band, dot, delta), no progress bar of any kind, wide `CurrentBlock` card and topbar `Free ride · Manual …`, compact `RESISTANCE` stat kept; frozen frames to be redrawn when Penpot returns (no Penpot call made). **2026-12-24 (#349, code change, design record):** the SIM gear stepper (free ride and planned ride in SIM) carries no label line — the box is 44 px like the ERG watt stepper, `/ 9` stays inline, the compact `RESISTANCE` stat cell stays; frozen frames to be redrawn when Penpot returns (no Penpot call made). |
| `WKT-27` | 369 | Organise the library by the time the athlete has (2026-12-06): the library view opens with… | `02`, `L01` | **shown** | YOUR WORKOUTS above 30/60/90/120 groups on both clients; the heading text drifts ('120 MINUTES' on 02, '2 HOURS' on L01). |
| `WKT-28` | 370 | ~~Let the planned duration be changed in five-minute steps, and scale the workout to it~~ | — | **withdrawn** | **Withdrawn 2026-12-12 with the duration control itself:** the five-minute stepper, its scaling order and its `45:00–90:00` bound are gone from `03`, `L02` and `DSN-04 · Detail — laptop`, and the requirement is marked `withdrawn` in `docs/requirements.md`. Kept for the record, uncounted and unranked (§27). |
| `WKT-29` | 840 | Offer the scale stepper on both ride screens, adjustable at any time during a workout… | `04`, `L03`, `DSN-15 · Scale at max — phone`, `DSN-15 · Scale after block boundary — phone`, `DSN-15 · Scale at min — laptop`, `DSN-14 · Paused — phone`, `· Paused — laptop` | **shown** | **2026-12-14 (`t_dad467fb`, design record `docs/penpot/fixes-2026-12-14-scale-stepper.md`, read back live):** new master `cmp / scale-stepper` (`State = default \| at max \| at min`, 190 × 56; variant container 480 × 236 at `3406, 4792`) — label `SCALE`, `btn-minus` 44 × 44, `value-slot` 86 × 44 with `value` + `unit` `%`, `btn-plus` 44 × 44; at max `glyph-plus` is dimmed `0.35`, at min `glyph-minus` is dimmed `0.35` (the WKT-08 bound shape). **Phone `04`:** the ERG\|SIM switch moves to the header (`cmp / segmented` 176 × 40 at header-local `182, 4`, frame `198, 20`); the freed band holds the stepper at `16, 690` (190 × 56) and the recomputed target beside it (`target-label` 156 × 12 at frame `218, 690`, `target-value` 156 × 44 at `218, 702`, 24/600, right); `spacer` keeps `16, 694 · 358 × 62` with `clipContent false`. **Laptop `L03`:** the `cmp / ride-topbar` master gains `cmp / scale-stepper` at `1226, 4` (190 × 56), inherited by all 17 target-bearing laptop ride frames and hidden on the two free rides; the target cell at `32, 232` stays the one readout; `cmp / stat-power` `delta` reads `+3 W · effective FTP 225 W`. **States:** normal (`SCALE − 100 % +`); `DSN-15 · Scale at max — phone` (`2400, 63000`) `200 %` + dimmed; `DSN-15 · Scale at min — laptop` (`3400, 63000`) `50 %` − dimmed; `DSN-15 · Scale after block boundary — phone` (`2820, 63000`) `80 %` with target `90 W`; the `DSN-14` paused/resuming pairs sit under the scrim (reachable but inert); 9 phone ride state clones swept; 0 new overlaps; 626 interactions, 0 dangling; 170 roots; no exports. **2026-12-24 (#346, code change, design record):** on a planned ride the stepper slot holds the gear stepper while SIM governs the ride (the ScaleStepper is shown and steps the scale in ERG only); the frozen frames draw the ERG state and hold (no Penpot call made). |
| `ACT-02` | 371 | Define the two actions without ending the ride: Pause freezes the workout clock and steps the… | `04`, `07`, `11`, `L03`, `DSN-04 · Target in SIM — laptop ride` | **shown** | Pause and Sim/ERG controls exist on both clients; `DSN-04 · Target in SIM — laptop ride` renders the rule — target `203 W` under `REFERENCE IN SIM` while the queue runs — and `04`/`L03` say `ENFORCED IN ERG` in the ERG state, so the target's role is named in both modes. |

### CAP-04 — Ride persistence and history

**10 counted features** · **9 shown**, 0 partial, 0 missing, 1 interaction only; `DATA-08` is withdrawn,
`DATA-12` is merged into `DATA-10`, and `DATA-01`, `DATA-06` and `DATA-11` are `n/a` — internal store
behaviour with no user surface (§27). Batch of 2026-12-11: `dsn-06-history-actions.md` — ten frames, band E.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `DATA-01` | 372 | Append every sample the device sends, at the device's own rate | — | **n/a** | **n/a (2026-12-12):** storage behaviour — no user surface and none owed; the ride's stored stream is drawn by `DSN-11 · File — laptop`. Counted nowhere. |
| `DATA-02` | 373 | Finalise a ride exactly once into an immutable summary (start, end, duration, work, averages,… | `05`, `L04` | **interaction only** | The two summary screens are the output of finalise-once; 'exactly once' cannot be static. |
| `DATA-03` | 374 | List history with date, duration, work and sync state, filterable by date range and template… | `13`, `L12` | **shown** | Rows carry date, duration, work and sync state (all five phone rows carry the workout line); the filter row is drawn on both: `13` `filters` `16,72` · 358 × 40 with `cmp / segmented` (`30 days`/`All`) + a template chip whose label is re-boxed and carries a `▾` (`360,80`), `L12` a 1152 × 40 row at `264,64` above the table (`segmented` + `ALL TEMPLATES ▾` + `SORT: NEWEST`, `Clear filters` hidden until a filter narrows the set). Neither list moves: phone rows stay at `144`, laptop `history-table` at `104`. Empty result: `DSN-06 · No rides match — phone`. |
| `DATA-04` | 375 | Show a ride detail view that is a graph, not a report (2026-12-06): the whole ride's power and… | `L11` | **shown** | Whole-ride chart with W and bpm axes, one facts line, one devices+sync line; the hover cursor is interaction. |
| `DATA-05` | 376 | Export any ride as FIT (the primary export), TCX and CSV, reproducing every stored sample… | `L11`, `05`, `DSN-11` ×8, `DSN-11 · File — laptop` | **shown** | `Export` 200×40 on the ride detail `L11` (1216,812); the phone entry is `05`'s header `⋯` popover (`Export ride · FIT`, 190×56 at 184,66). **Build position since issue 416 (2026-12-29):** on the laptop `Export` is a leading action of the shared shell footer (`LaptopShell` `.sb-laptop-shell__footer`), 200×44, right of `Delete…` and left of the one primary `Done` on wide `L04`; on the stored ride (`Ride details`, wide `L11`) `Delete…` · `Export` with no primary; the choice surface states `2,997 samples · 6 intervals · FTP 225 W` with FIT primary / TCX / CSV, and exporting / written / failed exist in both bands. **The file itself is now drawn** on `DSN-11 · File — laptop` (5 952, 48 700), the contract sheet written from `Exported`: `2,997 samples · 1 Hz · no resampling`, `power · cadence · heart rate per source · timestamps kept`, `one resolved source per metric · both raw sources stay in the log`, the gaps as events (`2 · 23:36:48 – 23:37:00 · 41:12 – 41:19`), `09:04 · Assioma → Kickr V5 · event + developer field`, `6 · target power per block · 200 / 210 / 225 W`, `FIT threshold_power 225 W · HR max 185 · this ride's own`, and the round trip `2,997 samples · start, duration, avg power within 0.1 %` with `TCX · CSV — same timestamps and values`. |
| `DATA-06` | 377 | Keep raw samples separate from derived metrics so analysis can be recomputed after a formula… | — | **n/a** | **n/a (2026-12-12):** raw vs derived is internal — no surface and none owed; the export sheet's `both raw sources stay in the log` is `DATA-05`'s. Counted nowhere. |
| `DATA-07` | 378 | Detect and merge duplicate rides (same start and device set, or same content hash) without… | `DSN-06` ×2 | **shown** | `cmp / dialog` names the evidence — `same start 08:12 · same three devices · content hash equal` — lists both sources with their sample counts and states `Merging keeps both raw logs; one ride then points at both`. The merged ride names both sources (`r-2432 recorded 08:12 · r-2431 imported 08:14`) and `both raw logs kept, nothing resampled`. Laptop only: the phone has no merge surface and states nothing about one. |
| `DATA-08` | 379 | Allow trimming, renaming and annotating a ride as a new revision rather than mutating the raw… | — | **withdrawn** | **Withdrawn 2026-12-12: editing rides is out of scope.** Trim, rename and annotation left the product; the phone edit sheet, the laptop edit dialog and the trim frame were deleted (§22). The history action sheet keeps delete only. OpenProject WP 379 and its story 565 are `Rejected`. |
| `DATA-09` | 380 | Apply a retention policy (default: keep raw forever) with export-before-delete and explicit… | `DSN-08 · Retention` ×2, `DSN-08 · Delete old rides` ×2 | **shown** | Three policies, `Keep raw forever` labelled `The default. Nothing is ever deleted.`, the selected policy's consequence computed (`30 rides older than 12 months · 812 MB`) and `Deleted only after an export … is written and verified — never before`. Deletion is a separate confirmation on both clients (`Exported first to rides-2026-12-12.zip — nothing is removed before that file is complete`) with an `action.destructive` slot. |
| `DATA-10` (alias `DATA-12`) | 381 | Back up the ride store and restore it into a fresh instance with identical ride IDs and… | `DSN-08 · Backup & restore` ×2 | **shown** | Restorable file (`schema 3`) with `Restore`; a newer-schema file is refused on its own row (`schema 4 is newer than this app's schema 3`); `Into a fresh instance, not merged into this store`, `Same ride IDs and summaries; samples spot-checked`, `The old store stays, so a wrong restore is a switch back`, `A replica is not a backup: a deletion replicates`, plus `Back up now`. Merged 2026-12-12: `DATA-12`'s full-export serialisation is the same act — every stored record (rides, settings, athlete values, templates, planned workouts) is serialisable into one self-describing format, so a complete export and a backup are one operation; the `EXPORT` block on `DSN-08 · Data & privacy` ×2 is its surface, and WP 383 is `Rejected` as merged. |
| `DATA-11` | 382 | Make the native append-only log the canonical ride record and every other format an export:… | — | **n/a** | **n/a (2026-12-12):** the native log being canonical is internal — no surface and none owed; the export is `DATA-05`'s sheet. Counted nowhere. |
| `DATA-13` | 384 | Store the athlete values a ride actually used inside that ride's own record | `L11` | **shown** | `Snapshot in this ride · FTP 225 W · scale 100 % (n = 0) · effective 225 W · HR max 185 · zones FTP Z1–Z7`, a line under the facts and devices lines; the export sheet already names `FTP 225 W`. |
| `DATA-14` | 385 | Keep the ride complete enough for someone else to compute what we deliberately do not | `05`, `L04`, `DSN-11 · File — laptop` | **shown** | The summaries correctly show no NP, IF or TSS, and the stored stream now has a surface: `DSN-11 · File — laptop` states `2,997 samples · 1 Hz · no resampling`, `power · cadence · heart rate per source · timestamps kept`, the gaps as recorded events and the FTP/HR values in force, then closes `No NP, IF or TSS is computed here: the stream, the FTP snapshot and the gaps are all in the file, so whoever scores it can.` |
| `ANA-10` | 395 | Moved from CAP-05 to CAP-04 (2026-12-07). Compute every zone, load and normalised-power figure… | `L04`, `L11` | **shown** | `L11` names the snapshot and the zone model it was scored with (`zones FTP Z1–Z7`) and adds the rule under it: `Zones are computed from this snapshot, not from today's FTP — a later FTP change cannot rewrite a finished ride.` The summary's zone table is the output of that computation; the snapshot line carries `effective 225 W · HR max 185`. The rule read `Zones and load are computed …` until 2026-12-16, when `load` left the sentence with the figure (Q18, `fixes-2026-12-16-load-figure.md`). |

### CAP-05 — Analysis

0 counted features · **9 dropped**, 3 rows moved to CAP-02, CAP-04 and CAP-07.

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

**16 counted features** (1 `n/a`: `SYNC-13`) · **13 shown**, 0 partial, 1 missing, 2 interaction only.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `SYNC-01` | 398 | Upload finished rides to Intervals.icu through its documented API using the activity file… | `05`, `L04`, `L11` | **shown** | Destination and state on `05`, `L04`, `L11`; `L11`'s devices line now ends `synced 12:04 · remote 8f3c2a1` — the upload ID Intervals.icu returned, kept per ride and destination. |
| `SYNC-02` | 399 | Persist a sync queue locally so a ride that has not reached its destination stays queued… | `12`, `L10`, `DSN-07 · Upload failed — retry and repair — phone`, `DSN-07 · Disconnect — queue — phone` | **shown** | The `QUEUE` block on `12` and `L10` is the queue surface: four rows with state chips (Conflict, Queued, Uploading, Queued), remaining counts and waits (`3 workouts · next attempt in 2 h`, `12 of 84 · 45 s left`, `Later · next attempt 15:10`), and `Disconnect · 2 rides unsynced` names what is at stake. `DSN-07 · Disconnect — queue — phone` states `They stay on this device as local only and upload when the queue runs again` with `Retry pending automatically · on`. |
| `SYNC-03` | 400 | Make every upload idempotent: retries and duplicate triggers must not create a second remote… | `12`, `13` | **interaction only** | 12's 'nothing synced yet' and the row states imply idempotent retry; the behaviour is not static. |
| `SYNC-04` | 401 | Detect duplicates before upload (already synced, same content hash) and suppress them with a… | `13`, `L12`, `DSN-07 · Audit log — laptop` | **shown** | The already-synced state per row on `13`/`L12`, plus the suppression entry in `DSN-07 · Audit log — laptop`: `09:04 · Intervals.icu · Ride upload · Skipped — already at destination, content hash equal (r-2418) · skipped`. Detection and the suppressed outcome are one line. |
| `SYNC-05` | 402 | Apply an explicit conflict policy when the remote copy differs (edited remotely, deleted… | `DSN-07 · Conflict — phone` | **shown** | `Sync conflict — FTP` with 285 vs 292 W, `Keep local` / `Keep remote` / `Detach`, and the audit-log note. |
| `SYNC-06` | 403 | Retry failed syncs with backoff (1 m, 5 m, 30 m, 2 h, 6 h), honour HTTP 429 and Retry-After,… | `12`, `L10`, `DSN-07 · Upload failed — retry and repair — phone`, `DSN-07 · Audit log — laptop` | **shown** | `Later · next attempt 15:10` in the queue row, `HTTP 429` with `Attempts 4 of 5` and `Next attempt 15:10` in the sheet, `The next attempt is at 15:10, in 2 h` in its body, and the audit log's `HTTP 429 — backoff 2 h, attempt 4 of 5`. The wait is stated wherever the state is; the ladder's remaining steps are not itemised on screen. |
| `SYNC-07` | 404 | Show per-ride and per-destination sync state (queued, uploading, synced, conflict, failed)… | `DSN-07 · Conflict — phone`, `DSN-07 · Audit log — laptop` | **shown** | `QUEUE` gives per-destination state (`Queued` next attempt 2 h, `Uploading` 45 s left, `Queued` later 15:10, `Conflict`; the failed state lives in `DSN-07 · Upload failed`); the audit log is its own frame. |
| `SYNC-08` | 405 | Provide a manual re-sync and repair action per ride and destination that is safe to run… | `DSN-07 · Upload failed — retry and repair — phone` | **shown** | `Retry now` and `Repair` sit side by side for the failed row, with `Repair re-uploads the ride from the local copy and resets the backoff`; the sheet belongs to one ride and one destination, so the action cannot silently re-send work the athlete has not looked at. |
| `SYNC-09` | 406 | Store service credentials encrypted at rest, never in logs, and support rotation without… | `12`, `L10`, `DSN-07 · Credential rejected — phone`, `DSN-07 · Audit log — laptop` | **shown** | `DSN-07 · Credential rejected — phone` draws the 401 on the saved key (`•••• 7f2a`, saved 2 Dec, state Paused) with `Replace key` / `Turn sync off` and `The old key is deleted when the new one is saved. Queued rides are kept.` The audit log keeps both events (`Saved key rejected — HTTP 401`, `New API key saved`) and never the key itself. |
| `SYNC-10` | 407 | Import activities from Garmin Connect through the free Personal API (pull-only, JSON and FIT)… | `12`, `L10` | **shown** | The Garmin Connect entry is drawn on both clients (`Not connected`, `Pull-only · JSON, FIT`), and the import is a queue row in the existing language: `12` `Garmin Connect` / `importing 12 of 40 · cancel?` / `Importing` (44-high row at `16, 878`, `row-import-state`); `L10` the same at `264, 896` in a 1152 × 56 `queue-row` (`row-import-q`). Progress is counted in rides, the row can be cancelled in place, and the pull is the only direction drawn. (§27) |
| `SYNC-11` | 408 | Upload rides to Strava within its application rate limits and record the upload ID. | `12`, `L10` | **shown** | Strava destination row (`Connected`) carries its identity `upload 2847193642 · ride 8f3c2a1b`; the queue row `Strava upload` states the rate limit in one line — `Later · next attempt 15:10` — with chip `Queued`. |
| `SYNC-12` | 409 | Map fields explicitly per destination (name, description, privacy, sport type) with… | `12`, `L10`, `DSN-07 · Field mapping — Strava — phone` | **shown** | Entry row `Field mapping · Strava · 3 of 4` on both clients; the mapping screen lists four fields with their source (`Name → Ride title`, `Description → Ride notes`, `Privacy → Private`, `Sport type → Ride`) and one switch each — Description off, the other three on. |
| `SYNC-13` | 410 | Propagate deletions as tombstones so a ride deleted locally is not re-uploaded by a later… | — | **n/a** | **n/a (2026-12-12):** internal tombstone propagation; no surface and none owed. Counted nowhere. |
| `SYNC-14` | 411 | Push structured workouts to Garmin through the Training API (business tier), only if that… | — | **withdrawn** | **Withdrawn 2026-12-12: Garmin workout push.** Never drawn; the direction was already reversed to import on 2026-12-07, and the operator withdrew the row rather than keep a second destination's push in scope. |
| `SYNC-15` | 412 | Synchronise athlete values through Intervals.icu when the operator enables it in settings: FTP… | `12`, `L10` | **shown** | `cmp / segmented-3` under `ATHLETE VALUES` on both clients: `Off · Download · Two-way`, Two-way active; the metadata queue row carries the proposal and the conflict (`FTP 285 vs 292 W · open ›`, chip `Conflict`). Direction is a control, not a sentence. |
| `SYNC-16` | 413 | Offer four independent on/off switches per destination, so the athlete decides what crosses… | `12`, `L10` | **shown** | Four independent switches plus the local-only note, on both clients. |
| `SYNC-17` | 837 | Import structured workouts from Garmin and Intervals.icu into the library | `12`, `L10`, `02`, `L01` | **interaction only** | A pull, not a surface: it runs behind SYNC-16's `template/library download` switch on `12`/`L10` and fills the library `02`/`L01` lists, with no manual step in its requirement.
| `SYNC-18` | 847 | A ride under five minutes asks Discard or Save when the athlete ends it | — | **missing** | **Missing (2026-12-29):** the row is new — the explicit `End workout` of the Paused card on a ride strictly under 5:00 wall clock, pauses included, raises the `Discard` / `Save` dialog on every session kind; `Discard` drops the ride at once (not finalised, not stored, nothing queued, no audit row), `Save` finalises once and syncs. No frame draws the dialog and none can be added while Penpot is off (2026-12-20); the rule lives in `docs/requirements.md` SYNC-18 and the surface is owned by the UI card. The tracker WP is #847. The hidden `action-new` on `L01` is the slot a manual `Import` action would occupy if one were specified (§13.4); nothing else is promised there. |

### CAP-07 — Platform and operations

**19 counted features** (4 `n/a`: `PLT-09`, `PLT-14`, `PLT-18`, `PLT-20`) · **15 shown**, 0 partial, 0 missing,
4 interaction only.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `PLT-01` | 414 | Ship the Android app first (priority 2, NFR-18) that can capture a ride, control a trainer… | all 12 mobile | **interaction only** | The twelve mobile frames are the Android app's layout; the platform itself is not visible. |
| `PLT-02` | 415 | Ship the laptop client for Linux first (priority 1, NFR-18: the operator's Linux Mint machine… | all 12 laptop | **interaction only** | The twelve laptop frames are the client's layout; the OS is not visible. |
| `PLT-03` | 416 | Enforce a data-parity contract: same ride ID, timestamps, sample values, interval boundaries,… | `DSN-10 · Parity — laptop`, `DSN-10 · Cluster — read-only ride — laptop ride`, `· read-only — laptop`, `· take over`, `· Take over — confirm` | **shown** | The contract is drawn as a sheet — `DSN-10 · Parity — laptop` (0, 59 300 · 1440 × 760), three `cmp / statement-block` instances: `WHAT MUST AGREE` carries the five classes with their evidence (`Ride ID — 8f3c2a1b on the laptop, on Pixel 8 and in the export`, the stamp `(10:42:07.318)`, `a proxied stream carries the owner's value`, `fixed by the plan before Start; every member reads the same boundaries and none is re-derived`, `computed once on the Main, then copied as fields`); `WHERE IT IS CHECKED` names the four points (on join — the snapshot record hash, on every batch — the HLC stamp, after a reconnection — log replayed and both sides recomputed, on export — the FIT carries the record); `WHEN A MEMBER DISAGREES` states the repair (`resync from the Main, not a merge`). The read-only ride carries the tie-in under its summary — `Ride 8f3c2a1b · these five numbers, the 1 s samples and every interval boundary are the Main's record — identical on all 3 members` — beneath a mirrored `206 W` that is the Main's field, not a second computation. The holder states are as read in §15.2/§17.2: `controlled by Pixel 8 · phone`, `Read-only`, `Mirrored` / `read-only`, every lease `CONTROLLER Pixel 8`, and a handover that releases `2 leases`. |
| `PLT-04` | 417 | Provide two layouts over the same data: workout mode (large numbers, minimal chrome, no… | `04`, `L03` | **withdrawn** | **Withdrawn 2026-12-12: one layout; no second analysis view.** The workout layout on `04` and `L03` is the only layout; no analysis frame exists and none is owed. The row stays for the record, uncounted and unranked. |
| `PLT-05` | 418 | A ride never needs a connection. It is captured and saved local only on the device that records… | `13`, `DSN-07 · Disconnect — queue — phone`, `DSN-10 · Cluster — laptop` | **shown** | `13` states the ride's own state per row — `local only` on the ride no peer holds, `synced` once it has converged — and `DSN-07 · Disconnect — queue — phone` says what a ride not yet uploaded is: `They stay on this device as local only and upload when the queue runs again.` The cluster screens state the other half (`PENDING 2 changes`, a peer `silent`), so the two words and their icons carry the whole story. No screen offers a mode to enter or leave, because there is none. |
| `PLT-06` | 419 | Hold a complete replica of the athlete's store on every device | `DSN-10 · Cluster — laptop`, `DSN-08 · Data & privacy — phone`, `- laptop`, `DSN-13 · Trusted devices — laptop` | **shown** | Per-device replica state exists (`LAST CONVERGED 0.2 s ago`, `PENDING 0 changes`, `current`) and both clients show the same store line (`Rides stored 47 · 1.2 GB`). The scope is now stated in the trust block: `Replication copies the whole store, not a subset — rides, settings, athlete values, templates, plans. Once converged, any one device runs alone.` The tablet's `snapshot 68 %` reads as a convergence in progress, not as a subset. |
| `PLT-07` | 420 | Pair two of the operator's own devices directly, with no account and no server: a QR code when… | `DSN-13 · Pair a device — phone`, `DSN-13 · Enter the code — phone`, `DSN-13 · Trusted devices — laptop` | **shown** | `DSN-13 · Pair a device — phone` (0, 57 500) is the admitting side: a 168 px QR at 111,57 624 with `Scan with the other device's camera`, the rolling six-digit code `418 907` with `rolls every 30 s · valid 120 s`, and `Pairing grants trust · unpair revokes it`, under the subtitle `no account · no server`. `DSN-13 · Enter the code — phone` (414, 57 500) is the joining side: six 40×54 cells, `Ask the other device for the code it shows.`, `Five wrong attempts cancel the code.`, `Both devices pin each other's key.`, `Cancel` / `Pair`. Unpair is per row on `DSN-13 · Trusted devices — laptop` — `Unpair` on Pixel 8 and Tab S6, none on `this device`. |
| `PLT-08` | 421 | Trust a device only after pairing: the sync channel and the local store are closed to unpaired… | `DSN-13 · Trusted devices — laptop`, `DSN-13 · Pair a device — phone` | **shown** | `DSN-13 · Trusted devices — laptop` (0, 58 400) is the trust list: `PAIRED DEVICES` with three named devices, each `paired 4 Dec · key pinned`; `REFUSED` with `ThinkPad · laptop — asked 10:41 · no code entered · Refused · not in the trust list`; then `Pairing is the only key — there is no password to lose and no account to protect.` and `The store and the sync channel are closed to an unpaired device: no rides, no settings, nothing.` The pair screen's subtitle is `no account · no server`. |
| `PLT-09` | 422 | Version the stored schema and migrate forward automatically, with a documented rollback and a… | — | **n/a** | **Internal behaviour, no surface (2026-12-12, §29).** The app migrates itself and the operator removed every trace: the `Schema` row, the `MIGRATION & ROLLBACK` block and the `schema` clause of the footer are gone from both clients, and nothing on any screen states or controls a version. The one surviving line, `Update the app to open this file`, is the restore failure state and belongs to `DATA-10`. Counted in nothing. |
| `PLT-10` | 423 | Expose local diagnostics | `DSN-09 · Diagnostics — phone`, `- laptop` | **shown** | Build, storage, capability rows and the two log entries on one screen, with one `Export` action and no format in the label. |
| `PLT-11` | 424 | Send no telemetry and make no third-party network call by default; every outbound destination… | `DSN-08 · Data & privacy — phone`, `- laptop` | **shown** | `OUTBOUND` lists the destinations only. Laptop: four `pref-row-wide` instances — `Intervals.icu`, `Planned workouts`, `Templates`, `Ride upload`, each value `Off`, 560 × 56 at `856, 120…288`. Phone: one `cmp / pref-row-phone` — `Intervals.icu` / `Off`, 358 × 48 at `16, 40868`. Both close on `No third-party call happens by default. Every destination is a switch the athlete owns; with all of them off the app is complete.` (phone `16, 40924` · 358 × 32; laptop `2344, 41760` · 560 × 48). The `Telemetry` row, its `Off` switch and every telemetry string were removed on 2026-12-12 (§28) — the row stays **`shown`** on the default-off statement, which is the visible half of the requirement, with all four destinations off. |
| `PLT-12` | 425 | Detect and state client capabilities (BLE available, ANT+ available on this device, background… | `08`, `L06`, `DSN-09 · Diagnostics — phone`, `- laptop` | **shown** | The `CAPABILITIES` block is the matrix, on both clients: `Bluetooth LE — Available` (phone: `Scan and connect to trainers and sensors`), `ANT+ — Not on this device` (`No ANT+ radio reported by the OS`), `Background recording — Allowed` (`Ride keeps recording with the screen off`), `Notifications — Granted`, closed by `Capabilities are what this device reports now. Setup asks for the permission; this screen states the result.` No device call fails blind: setup states the purpose and this screen the detected result. |
| `PLT-13` | 426 | Refuse a peer with an incompatible data or protocol version with a clear message instead of… | `DSN-13 · Incompatible peer — phone`, `DSN-13 · Trusted devices — laptop` | **shown** | `DSN-13 · Incompatible peer — phone` (828, 57 500): the code screen dimmed under a 72 % scrim, `cmp / notice-dialog` reading `Cannot join — data format`, `This device and LP-XPS 15 store different data formats, so they cannot merge. Neither is changed.`, the caption `Nothing was written · your store stays usable`, and one full-width 326×44 `Close`. The same refusal exists as the `REFUSED` row on `DSN-13 · Trusted devices — laptop`. |
| `PLT-14` | 427 | Implement both clients against the single published style guide… | `11`, `L09 Notice rail` | **n/a** | **n/a (2026-12-12):** both clients against one style guide is a quality claim, not a screen — 24 shared masters exist and are used across the frames, and token compliance is verified in CI, not by a frame. No design is owed; counted nowhere. |
| `PLT-15` | 428 | Get from a cold app start with the remembered devices present to the workout controlling the… | `01`, `02`, `03` | **shown** | Start workout → Choose workout → GO exists as three taps; the chooser does not highlight today's entry. |
| `PLT-16` | 429 | After a workout ends and is saved, show an explicit Quit action on the summary screen | `L04 Summary` | **shown** | `Quit` 120×40 outline at `880, 16912` beside `Connection log` and `Done`, matching `05 Summary`'s Quit/Done pair. |
| `PLT-17` | 430 | Keep athlete values | `09`, `L07` | **interaction only** | Settings values persist within the frames' state; durability across restart is not static. |
| `PLT-18` | 431 | Reach every device through one port and nothing else: the port declares discovery, the… | — | **n/a** | **n/a (2026-12-12):** architectural (one device port); no user surface and none owed. Counted nowhere. |
| `PLT-19` | 432 | Ship the product in English: every user-visible string, notice, error message, exported log… | all 26 | **shown** | Every string in all 26 frames is English and no date, number or duration uses a locale-specific format. |
| `PLT-20` | 433 | Reuse an established implementation for every protocol that has one: quorum, election and… | — | **n/a** | **n/a (2026-12-12):** internal dependency choice (Raft/CRDT/mDNS); no surface and none owed. Counted nowhere. |
| `PLT-21` | 434 | Run a setup screen before any operating-system permission dialog: it states what the app is… | `08 Setup`, `L06 Setup` | **shown** | `Open settings ›` under the `Denied` Location cause on 08 (48, 250); L06 already carried it on the denied row. |
| `PLT-22` | 435 | Record without a screen: an active ride keeps recording with the screen locked, the app… | `DSN-02 · Locked — ride continues`, `08`, `L06` | **shown** | `While the screen was off` → `Recording continued · ride clock never stopped`, `Radio suspended · uploads paused, nothing dropped`, `1 gap in the record 23:36:48 – 23:37:00`, `Target re-applied`. |
| `PLT-24` | 437 | Make the pre-ride check editable in place (2026-12-05): FTP with −5 / +5 W steppers, max HR… | `03`, `L02` | **withdrawn** | **Withdrawn 2026-12-12 for the phone mechanism only.** `03 Pre-ride check` keeps FTP, max HR and scale read-only — no `−`/`+`, no path to Settings; `L02 Ready to ride` carries the three steppers again (restored the same day) and they write the stored settings: one stored value behind both, and neither screen links into Settings (`PLT-15`, §22.2). |
| `ANA-12` | 397 | Moved from CAP-05 to CAP-07 (2026-12-07). Derive heart-rate zones always from the athlete's… | `DSN-08 · Heart-rate zones — phone`, `- laptop` | **shown** | Z1–Z5 from max HR only, `Estimated` with `estimated from age 34`, `Estimate from age`, `Type a measured value`, and `stored as an estimate`. |
| `PLT-25` | — | Explain a failure without a terminal: every launch that dies, panics or returns an error leaves a report on the device, the app lists and shows those reports on its own screen and exports them — on every platform | `Error reports` screen — design record only (§36; no Penpot frame, Penpot off) | **interaction only** | The capture (launch breadcrumb, uncaught-exception handler, `MainActivity.onCreate` report, Rust panic hook, `run()` error report) is runtime behaviour a static frame cannot show; the screen itself is specified in `docs/requirements.md` §8.13 and `docs/penpot/dsn-09-diagnostics.md` `Error reports` (approved 2026-12-26) and live in `ui/src/screens/ErrorReports.ts`. No frame is drawn (Penpot off since 2026-12-20) — an open design record to draw when Penpot returns. |

### CAP-08 — Local multi-device cluster

**21 counted features** (`CLU-14` withdrawn) · **21 shown**, 0 partial, 0 missing, 0 interaction only.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `CLU-01` | 438 | Discover other StatsBiker devices on the local WLAN through mDNS/DNS-SD and list each with its… | `DSN-10 · Cluster — laptop`, `- phone`, `- no quorum — laptop` | **shown** | Each member row carries its peer ID (`LP-XPS 15 · laptop · id 8f3c`, `Pixel 8 · phone · id a41f`, `Tab S6 · tablet · id b07d`, repeated on the phone twin), the header states the discovery path and its independence from the server (`on WLAN via mDNS · no server, no internet`; the 3 s expiry clause was shortened out on 2026-12-15 to fit the 176 px Compact block, `t_47a4b460`), and role, link class (`TRANSPORT` `Wired` / `Wi-Fi`) and per-peripheral owner/controller stay separate columns. The peer list is drawn with no server surface anywhere in the flow. |
| `CLU-02` | 439 | Admit a device only through an explicit trust step: the admitting device shows a six-digit… | `DSN-13 · Pair a device — phone`, `DSN-13 · Enter the code — phone`, `DSN-13 · Trusted devices — laptop` | **shown** | `DSN-13 · Pair a device — phone` shows the code on the admitting device (`418 907`, `valid 120 s`); `DSN-13 · Enter the code — phone` presents it on the joining device with `Five wrong attempts cancel the code.` and `Both devices pin each other's key.`; `DSN-13 · Trusted devices — laptop` gives the reason per refusal (`no code entered`, `not in the trust list`), `key pinned` per paired device, and `Unpairing stops replication at once, reaches every member within 2 s, and needs a new code to rejoin.` The 2 s propagation and the fifth attempt are the events behind those sentences. |
| `CLU-03` | 440 | Maintain one replicated membership table that states, for every member, its session role… | `DSN-10 · Cluster — laptop`, `- phone`, `09 Settings`, `L07 Settings` | **shown** | One table per client keeps the columns the row demands apart: `ROLE` (`Main`, `Mirrored`, `joining`, `lost`), `OWNS` (`owns Trainer`, `—`), `CONTROLS` (`controls Trainer`, `—`), `STATE` (`writes`, `read-only`, `snapshot 68 %`); the phone twin repeats it as name + `meta` (`Main · owns Trainer`). Both settings screens link in (`Cluster` / `Pixel 8 · phone`, `3 members · 2 leases · Pixel 8 controls ›`). |
| `CLU-04` | 441 | Score every peripheral's link, not the device: a 1–3 value computed by its owner every 2 s… | `DSN-10 · Cluster — laptop`, `- read-only`, `- take over`, `- failover`, `- reconverged`, `- phone`, `L08` | **shown** | The score sits next to the peripheral's own name (`Trainer · Tacx NEO 2T · ●●● · −52 dBm`, `HR strap · Polar H10 · ●●○ · −66 dBm`, nothing on the `lost` power meter) and the section line states what it is computed from and how often: `LEASES — one per peripheral · score every 2 s from RSSI, RTT p95, loss, reconnects`. A step change is drawn on the reconverged frame, where the same row reads `●●○ → ●○○`. No member row rates a device any more (the 5th column is `TRANSPORT`), and the election weight is absent by design (§8.7.1). |
| `CLU-05` | 442 | Treat a device whose own link to the mesh is marginal | `DSN-10 · No eligible Main — laptop ride`, `DSN-10 · Cluster — reconverged — laptop` | **shown** | `DSN-10 · No eligible Main — laptop ride` (2 976, 58 400) carries the `warning` standing state in the reserved rail: `No eligible Main` / `All links at reach 1 — Mirrored, recording, still owning their peripherals.`, with the topbar slot `Main · no write` and the target label `TARGET · Z3 · NOT ENFORCED` while the ride keeps counting (37:30, 512 kJ) — the last authority keeps the clock and the recording and writes nothing. The peripheral clause is drawn on `DSN-10 · Cluster — reconverged — laptop`: `HR strap · Polar H10 · ●○○` holds an ordinary `lease · Pixel 8 · 2.8 s left` row beside a `●●●` trainer, so a marginal peripheral link is still owned and controlled. |
| `CLU-06` | 443 | Require a quorum before any peripheral write, any controller grant, any election result and… | `DSN-10 · Cluster — laptop`, `- read-only — laptop`, `- take over — laptop`, `- failover`, `- no quorum — laptop` | **shown** | `DSN-10 · Cluster — no quorum — laptop` (1 488, 58 400) draws the state: a `no quorum 1 of 3` chip in danger tone, `no quorum` in the Main's `STATE` cell, a `warning` notice `No quorum · trainer no longer controlled`, halted leases (`halted`, `0.0 s left`), and a `WRITES — blocked` block carrying rule and event — `Quorum is 2 of 3 — floor(N/2)+1 · at two devices it is Main + Mirror, and only the Main holds it`, `No peripheral write, no lease grant, no election and no role change without a quorum`, `Every controller stopped writing 0.14 s after the loss · the trainer is nobody's to control`, `Each device records on with the same plan and ride ID · control resumes when quorum returns, no click`. |
| `CLU-07` | 444 | Grant writes per peripheral as a lease carrying the peripheral ID, the controller's device ID… | `DSN-10 · Cluster — laptop`, `- failover — laptop` | **shown** | `LEASES — one per peripheral` carries `PERIPHERAL` / `OWNER` / `CONTROLLER` / `FENCE` (`fence 41`) / `TTL` (`2.1 s left`). In the failover frame both live leases are re-granted under a new `fence 12`, so the fence behaves as a token rather than a label. |
| `CLU-08` | 445 | Replicate settings, athlete values, the adjusted workout plan, interval boundaries, live… | `DSN-10 · Cluster — laptop`, `- read-only — laptop` | **shown** | `DSN-10 · Cluster — proposal — laptop` (7 440, 58 400) draws the proposal surface: a `PROPOSAL — a Mirrored edit waits for the Main` block carrying the pending change (`FTP 292 W → 295 W · proposed by LP-XPS 15 at 17:42:04 · waiting 2 s`), the rule (`A Mirrored member writes nothing — the Main applies it and it lands on all 3 members in 0.2 s`), the reject path (`Rejected proposals are dropped, not merged · the local 292 W stays until the Main answers`), the queue order (`1 proposal ahead of it in the Main queue · order is the HLC stamp, not the arrival time`) and what the proposer keeps showing (`Every cell on this screen keeps 292 W until the proposal is accepted`). The replicated set is named on the sibling frames — `REPLICATION — settings, athlete values, plan, intervals, live metrics`, `STORE — complete replica on every member · 47 rides, 1.2 GB` — with `LEASES` carrying owner and controller per peripheral. |
| `CLU-09` | 446 | Hand a late joiner one atomic snapshot before it renders anything live | `DSN-10 · Cluster — laptop`, `- phone` | **shown** | `Tab S6 · tablet` sits at `role joining` with `STATE snapshot 68 %`, and `REPLICATION` shows `snapshot 1.2/1.8 MB` / `68 %`: a late joiner is drawn mid-snapshot, not yet `current`, before it renders anything live. |
| `CLU-10` | 447 | Mirror every session action on every member within 1 s: start, pause, resume, Next, target… | `DSN-10 · Cluster — read-only — laptop`, `· take over`, `· Take over — confirm`, `· failover`, `· read-only ride — laptop ride` | **shown** | `DSN-10 · Cluster — read-only ride — laptop ride` (5 952, 58 400) renders the workout layout itself as the mirror: topbar `Mirrored · Pixel 8 controls`, rail notice `Controlled by Pixel 8 · phone` / `pause, Next and target arrive within 1 s · last: Next → interval 6, 0.4 s ago` with a `2 queued` badge, `TARGET · Z3 · NOT ENFORCED`, and the two ride controls plus the ERG/SIM switch dimmed (`Pause · controller only` and `Next` in `#6b7686` on `#1b222c`; no `End` — removed from the 19 laptop ride bars on 2026-12-12, `dsn-14-paused.md`). The interval list shows the planned queue (`SWEET SPOT` 203 W · 90 % FTP 10:00, `7 Cool-down` 113 W 4:00); its `Split · from Pixel 8` row was removed 2026-12-14 (`t_fc55c07f`, §35). 2026-12-14 (`t_ed117041`): the block action reads `Next`, export `exports/next-bar-dsn10-read-only-ride-laptop-after.png`; `t_fc55c07f` export `exports/split-removal-dsn10-read-only-ride-laptop-after.png`; 2026-12-15 (`t_4f9d2049`): the rail cause line names `Next` (`last: Next → interval 6, 0.4 s ago`), export `exports/cause-next-dsn10-read-only-ride-laptop-after.png`. |
| `CLU-11` | 448 | Treat leadership as continuous, not a one-time decision: heartbeat the Main every 500 ms,… | `DSN-10 · Cluster — take over — laptop`, `- failover — laptop` | **shown** | `DSN-10 · Cluster — failover — laptop` states the loss rule (`MEMBERS · heartbeat 500 ms · lost after 3 missed beats`) and the demotion (`Pixel 8 demoted to Mirrored in 0.18 s · no election for 30 s`); the notice names cause and continuity — `took over from Pixel 8 · phone 6 s ago · same plan, 37:30 elapsed, ride 8f3c2a1b — never restarted` — and both live leases are re-granted under the new `fence 12`. |
| `CLU-12` | 449 | Announce role change, a peripheral link-score step change, quorum loss and restoration,… | `DSN-10 · Cluster — failover — laptop`, `- phone`, `— no quorum — laptop`, `— restored — laptop`, `— link step —`, `— controller change —`, `— peripheral lost —`, `— pairing request —` (laptop and phone) | **shown** | Every kind sits in a reserved **56 px band** (`notice-band` at `264,64` laptop, `16,64` phone; notice at `0,6`, 44 high). Role change (`info` `#5B8CFF`) on `— failover —` and its phone twin, quorum loss (`warning` `#F5A524`) on `— no quorum —`, restoration (`success` `#3DD68C`) on `— restored —` (`10416, 58400`). Four further kinds are drawn on new frames at `y 69 200` — link-score step (`warning`, `0` laptop / `6000` phone), controller change (`info`, `1488` / `6480`), peripheral lost (`warning`, `2976` / `6960`), pairing request (`info`, `4464` / `7440`) — each one line of copy with `cause` hidden. Tone is now a real variant: four `Tone` members, 13 instances, **0 dot overrides**; the band is the only new element (members +60, quorum +52, leases +38, replica +24; content bottom 900). The conflict frame's event is still a `statement-block`. |
| `CLU-13` | 450 | Join as a display-only member with no BLE and no trainer connection (a Google TV, a wall… | `TV2 Workout`, `TV1 Connect` | **shown** | `TV1 Connect` (`438, 62 396`) now carries the roster the TV appears in: `MEMBERS · 4 · QUORUM 3 OF 4` with `LP-XPS 15 · Main · owns Trainer`, `Pixel 8 · Mirrored · owns HR strap`, `Tab S6 · Mirrored` and `Google TV · display only · no BLE, no trainer`; the caption that explained quorum weight, ownership and eligibility is gone from the frame (§33), and the row's two facts sit in the TV's own roster line. `TV2 Workout` keeps the ten-foot workout itself (`203 W`, `TARGET 200 W`, `INTERVAL 4 / 7`, graph, `142 bpm` / `88 rpm` / `37:30` / `412 kJ`, `Live from MacBook · WLAN`) with no device row, so the TV neither owns nor controls anything. |
| `CLU-14` | 451 | Extend one session across networks | — | **withdrawn** | **Withdrawn 2026-12-12: session across networks — never a topic.** There is no relay and no server (Q1), so the row described a case the product never had; nothing owed. |
| `CLU-15` (alias `CLU-19`) | 452 | Publish every peripheral a device holds a live link to, with its capability (`control` / `read`), before the ride and during it | `DSN-10 · Cluster — laptop`, `- phone`, `- read-only`, `- take over`, `- failover`, `L02`, `03`, `DSN-10 · Record only — laptop ride` | **shown** | `OWNS` publishes what each member holds (`owns Trainer`, `owns HR strap`) and `LEASES` gives peripheral, owner, controller and TTL with the peripheral's score next to its name; every controller cell now ends in the capability — `LP-XPS 15 · control` on the trainer, `Pixel 8 · read` on the HR strap, `—` on the lost meter — on all 13 laptop cluster boards, and the phone twin repeats it inside the lease line (`lease · LP-XPS 15 · control · −52 dBm`, `· read ·`). The same two words answer the pre-ride list on both clients (`Wahoo Kickr · control`, `Assioma pedals · read`, `Garmin HRM · read` on `L02` and `03`). A Start with no trainer is drawn as `DSN-10 · Record only — laptop ride` (8 928, 69 200): topbar `Record only`, `warning` rail `No trainer · record only` / `clock and recording run · no setpoint written · a trainer that joins is controlled, no restart`, `TARGET · Z3 · NOT ENFORCED`, ERG\|SIM dimmed, and the ride's device chips reading `Power · Assioma · read` / `Heart rate · HRM · read` while the clock (37:30) and work (512 kJ) keep counting. No device-level rating is added: the mark is per peripheral, and `MEMBERS` stays device-level. |
| `CLU-16` | 453 | Let any member use a peripheral it does not own: readings stream from the owner to every… | `DSN-10 · Cluster — read-only — laptop` | **shown** | `DSN-10 · Cluster — read-only — laptop`: the read path is stated in the section line (`LEASES — one per peripheral · BLE trainer, ANT+ HR · 1 s · no local link: every stream arrives via Pixel 8`) and each proxied lease carries its owner and the owner's receipt age in the `OWNER` cell — `Pixel 8 · 0.4 s` for the trainer, `Pixel 8 · stale 2.4 s` for the HR strap — so a proxied stream that has gone stale is visible on the row while the lease itself still reads `2.8 s left`. |
| `CLU-17` | 454 | Handle two devices claiming the same physical peripheral | `DSN-10 · Cluster — laptop`, `10` | **shown** | `DSN-10 · Cluster — claim conflict — laptop` (8 928, 58 400) draws the second claimant: the header reads `Tab S6 claimed the trainer · refused 17:38:22 · Tab S6 reads now`, its member row is `Mirrored` / `claim refused`, and a `CONFLICT — two claims, one peripheral` block carries the event (`17:38:22 · Tab S6 asked for the trainer while LP-XPS 15 held fence 41 · the claim was refused`), the rule (`One controller per peripheral — the valid fence wins, the later claimant becomes a reader`), the loser's new state (`Tab S6 now reads power and cadence from LP-XPS 15 · it may claim again when the fence expires in 2.1 s`), that nothing was revoked, and the log row (`17:38:22 LEASE · trainer · claim refused (Tab S6) · fence 41 renewed by LP-XPS 15`). `10 Pair device` still states `Only one trainer can control at a time.` |
| `CLU-18` | 455 | When an owner leaves | `DSN-10 · Cluster — failover — laptop`, `- phone` | **shown** | The owner leaves and the mesh settles: `Pixel 8` goes `lost` / `no heartbeat`, its two leases are re-owned and re-controlled by `LP-XPS 15` under a new `fence 12`, the power meter no member can reach reads `lost` / `no samples` / `re-claim`, and the phone twin repeats it. (The notice names the new controller rather than the lost peripheral.) |
| `CLU-20` | 457 | Keep a complete replica on every device | `DSN-10 · Cluster — laptop`, `DSN-08 · Data & privacy — phone`, `- laptop` | **shown** | `DSN-10 · Cluster — laptop` states completeness under the quorum chip — `STORE — complete replica on every member · 47 rides, 1.2 GB · any one device works alone with the others off · a joiner is complete when its snapshot lands` — and the phone twin carries the short form (`Complete store on every member · any device works alone`) above its quorum chip. `REPLICATION` still gives last converge and pending per device, and the tablet's `68 %` is now explicitly a joiner rather than a partial store. |
| `CLU-21` | 458 | Converge when peers return, pending changes included: rides are append-only and never merged, a… | `DSN-10 · Cluster — reconverged — laptop` | **shown** | `DSN-10 · Cluster — reconverged — laptop` (4 464, 58 400): the header reads `reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8`, so the replacement is named, not silently applied; REPLICATION has all three rows `0.2 s ago · 0 changes · current` (`sending` and `2 changes` are gone); the line under the table reads `Rides append-only, never merged · deletions are tombstones · HLC 10:42:07.318, tie-break 8f3c`. |
| `CLU-22` | 459 | Replicate only between paired devices (PLT-07): a peer that did not complete pairing is… | `DSN-13 · Trusted devices — laptop`, `DSN-13 · Pair a device — phone` | **shown** | `DSN-13 · Trusted devices — laptop` scopes replication to the list: `Replication runs between paired devices only — a peer that did not pair is refused before a record moves.`, `The removed device keeps the copy it already holds — removing trust is not a remote wipe.`, `Unpair` per paired device and a `REFUSED` row for the peer that never paired. The pair screen adds `Only paired devices replicate — an unpaired one is refused.` |
| `CLU-23` | 460 | Show replication state without blocking a ride: last successful convergence per paired device,… | `DSN-10 · Cluster — laptop`, `- phone`, `— reconverged —`, `— peer catching up —` | **shown** | `REPLICATION` gives `LAST CONVERGED` (`0.2 s ago`, `0.4 s ago`), `PENDING` (`0 changes`, `2 changes`, `snapshot 1.2/1.8 MB`) and `STATE` (`current`, `sending`, `68 %`) per device, and the phone twin now carries the pending count too (`Main · 0.1 s ago · 0 pending`). The replacement is stated on `DSN-10 · Cluster — reconverged — laptop` (`reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8`). The ride side is `DSN-10 · Cluster — peer catching up — laptop ride` (10 416, 69 200): topbar `Main · Tab S6 · 2 pending · recording`, the rail still holding the window selector, and the clock, work and every control unchanged — one line in the existing status slot, no strip, no modal. |

### CAP-09 — TV client

**11 counted features** · **3 shown**, 3 partial, 0 missing, 4 interaction only, 1 backlog.

Two 1920 × 1080 frames carry the whole client — `TV1 Connect` (10 children: nine text layers and one
focus ring) and `TV2 Workout` (26 children, 94 shapes), both read child by child on 2026-12-13 — and
neither carries a component instance (§33). `TV-10` was CAP-07's `PLT-23` until 2026-12-07 (§9) and
moved here with the capability; its status follows the tracker, where the build has sat in
`Backlog` (145) as `could` since 2026-12-12.

| Feature | WP | Subject | Frames | Status | Evidence / what is missing |
|---|---|---|---|---|---|
| `TV-01` | 790 | Open the app on the TV and tap one `Connect`; the app finds the session advertised on the local… | `TV1 Connect`, `TV2 Workout` | **interaction only** | The idle frame is the state before the action — `StatsBiker · no session` above one focusable action, `Start workout`, ringed by `focus-ring` (468 × 124 at 726, 478, 2 px `#5B8CFF`) — and `TV2 Workout` is the joined session. Discovery, join and the optional admission code are runtime: no frame names an advertised session or draws a code field, and the prompt on the page is `Start workout`, not a `Connect` control — the `Press Connect on your remote · session appears here` line was removed with the 2026-12-12 hint sweep (`audit-2026-12-12-hints.md`, §33). |
| `TV-02` | 791 | Before a session is joined the TV carries `Start workout` as its only prompt, the name of the… | `TV1 Connect` | **partial** | Half the row is drawn: `Start workout` is the only prompt and nothing else on the frame is focusable. Missing: the idle screen's second half — the name of the session found on the network and the line stating what will be shown. The frame's status line reads `StatsBiker · no session`, so the only idle state on the page is the empty one, and the line that could have carried the promise was removed on 2026-12-12. |
| `TV-03` | 792 | Render the live workout as the laptop ride screen at TV scale | `TV2 Workout` | **shown** | `TV2 Workout` is the ride at ten feet: `SESSION` / `Sweet Spot 3×12`, `INTERVAL 4 / 7` with `08:30 left`, the dominant `203 W` beside `TARGET 200 W` and `Z3`, a 1728 × 520 two-axis graph (watts 0…400 on the left, 60…200 bpm and the `bpm` unit on the right, the target line with its `TARGET 200 W` label, per-block plan fill, both traces, the `POWER` / `TARGET` / `HEART RATE` legend), a four-cell strip (`HEART RATE 142 bpm`, `CADENCE 88 rpm`, `ELAPSED 37:30`, `WORK 412 kJ`), the seven-segment band `band-s1`…`band-s7` in zone colours and the source line `Live from MacBook · WLAN` — with 0 interactions and no button anywhere on the frame. Deviation from the row's strip: the fourth cell is `WORK`, and the interval's remaining time sits in the header (`08:30 left`). |
| `TV-04` | 793 | The TV never writes: no settings, no permission prompts, no local preferences, no destructive… | `TV1 Connect`, `TV2 Workout` | **interaction only** | Neither frame carries a settings row, a permission prompt, a preference or a destructive action: `TV1 Connect` holds exactly one focusable action (`Start workout` under its focus ring) and `TV2 Workout` holds none, and both frames carry 0 interactions. That a completed workout leaves nothing user-changeable on the device is runtime, not a screen. |
| `TV-05` | 794 | Join the session as a display-only member without BLE and without a trainer, consuming the… | `TV1 Connect`, `TV2 Workout` | **shown** | `TV1 Connect` names the TV in the mesh it belongs to: `MEMBERS · 4 · QUORUM 3 OF 4`, then `LP-XPS 15 · Main · owns Trainer`, `Pixel 8 · Mirrored · owns HR strap`, `Tab S6 · Mirrored` and `Google TV · display only · no BLE, no trainer`. `TV2 Workout` renders the mirrored session with no device row and no lease, so nothing on either frame gives the TV a peripheral or a control. |
| `TV-06` | 795 | Show the connection state — connected, session paused, main device gone — in the TV's status area without dialogs. | `TV1 Connect`, `TV2 Workout` | **partial** | The status area exists and two of its readings are drawn, both without a dialog: `StatsBiker · no session` on `TV1 Connect` and `Live from MacBook · WLAN` on `TV2 Workout`, the line that names the Main feeding the session. Missing: `session paused` and `main device gone` — neither state has a frame, so two of the three readings the row requires are undrawn. |
| `TV-07` | 796 | When the TV is removed from the mesh device list on a laptop or phone, the TV ends the session… | `TV1 Connect`, `TV2 Workout` | **partial** | The self-removal half is answered by the frames: `TV1 Connect` has one focusable action (`Start workout`) and `TV2 Workout` none, and neither carries an interaction, so the TV offers no way to remove itself. Missing: `Session ended` — no frame carries the string, and the idle state a removal returns to is only implied by `TV1 Connect`; the 2 s clearing on another device is runtime. |
| `TV-08` | 797 | After the Main goes `silent` or restarts the TV rejoins the same session without anyone touching it. | `TV1 Connect`, `TV2 Workout` | **interaction only** | A rejoin is a sequence, not a surface: the two frames that imply it are `TV1 Connect`'s idle state — `StatsBiker · no session` beside `Last session: 2026-12-07 · 1:04:12` — and `TV2 Workout`'s source line, which names the Main rather than a reconnect. No frame draws the silence or the restart, and the states the TV passes through are the pair TV-06 still owes. |
| `TV-09` | 798 | The TV stores nothing about rides | `TV1 Connect` | **interaction only** | Storage is not a surface; its only visible trace is `TV1 Connect`'s `Last session: 2026-12-07 · 1:04:12`, the identifier the row allows. The line also prints the ride's duration, which is more than an identifier — either the line narrows to the identifier or the row says what it may print (§33). Nothing else about the TV's storage is on either frame. |
| `TV-10` | 436 | Ship the **Google TV** build (priority 4, NFR-18) that runs the workout layout at 10-foot density… | `TV1 Connect`, `TV2 Workout` | **backlog** | Backlog (2026-12-12): the store-installable Google TV build sits in the tracker's `Backlog` (145) as `could`; the two frames are `TV-11`'s deliverable, not a store build, and no store surface, remote-navigation model or focus order beyond the single idle action is drawn. Counted neither shown nor a design gap. |
| `TV-11` | 800 | Produce two 1920×1080 frames in the Penpot file before any TV screen is built: an idle/connect… | `TV1 Connect`, `TV2 Workout` | **shown** | Both frames are the deliverable and both are drawn at 1920 × 1080: `TV1 Connect` (`438, 62 396`) is the idle/connect screen with exactly one focusable action — `focus-ring`, 468 × 124 at 726, 478, 2 px `#5B8CFF`, around `Start workout` — and `TV2 Workout` (`438, 63 524`) is the live frame with 0 interactions and no control of any kind. The live frame carries the two labelled axes (0…400 W left, 60…200 bpm right plus the `bpm` unit), the target line and its label, the per-block plan fill, both traces, the `POWER` / `TARGET` / `HEART RATE` legend, the seven-segment band in zone colours (`#5D9E99`, `#7BA76B`, `#6E7A8A`, no white overlay) and the source line, and every text box sits inside its 1920 × 1080 box. Deviation: neither frame uses a component instance (§33). |

### 21.7 Superseded

§21.3's read-only rule held for one pass only. §22 restores the three `L02` steppers (phone `03`
stays read-only) and withdraws `DATA-08`; the §21.4/§21.5 figures record that pass, not today's.

## 22. Ride editing withdrawn; the pre-ride asymmetry; axis clearance (2026-12-12)

### 22.1 `DATA-08` and every edit surface

**Withdrawn: editing rides is out of scope.** Trim, rename and annotation leave the product.
OpenProject WP **379** (`[CAP-04] DATA-08`) and its story **565** (`DATA-08 S1`) were patched to
`Rejected`, priority `Low`, with the reason appended to the description.

Deleted frames (3; page roots 118 → **115**):

| Frame | Box before deletion |
|---|---|
| `DSN-06 · Edit ride — phone` | `2976, 53600`, 390 × 844 (`edit-sheet` 390 × 340 + scrim) |
| `DSN-06 · Edit ride — laptop` | `2976, 50900`, 1440 × 900 (`cmp / dialog` 406 × 274) |
| `DSN-06 · Trim — laptop` | `0, 50900`, 1440 × 900 (trim only; removed with trim) |

`DSN-06 · Ride actions — phone` keeps only delete: the `Rename…`, `Trim…` and `Annotate…` rows and
the `Rename, trim and annotate add revision 2 …` caption were removed. The sheet shrank from
`0, 50476`, 390 × 368 to `0, 50692`, 390 × **152**; `Delete…` moved `50732 → 50780` and stays the
only action.

### 22.2 Pre-ride — phone read-only, laptop adjustable

One stored value, two presentations. Neither screen carries a Settings link or a hint.

| Frame | Box | Presentation | Value · bounds |
|---|---|---|---|
| `03 Pre-ride check` | `0, 3300`, 390 × 844 | read-only, `16, 3677` / `3749` / `3821`, 358 × 56 each | `225 W` · `185 bpm` · `100 %` |
| `L02 Ready to ride` | `0, 12900`, 1440 × 900 | three `cmp / stepper` at `264, 13004` / `13100` / `13196`, 640 × 96 each, stacked in the flex column `setup-column` (`−` 44 × 44 at 264, value slot 86 × 44 at 541, `+` 44 × 44 at 860) | `225 W` — `150 – 300 W`; `185 bpm` — `150 – 220 bpm`; `100 %` — `50 – 200 %` |

The `L02` steppers are real component instances (`isComponentInstance()` true) and write to the
stored settings. Removed copy: three `Settings ›` links on `03`, three `Set in Settings ›` links on
`L02`, and the two hints `ERG remembered from 10 Dec · set in Settings · carried` (`03`) and
`Remembered: ERG · set 10 Dec in Settings · carried from the last ride` (`L02`). The `03` values and
all six boxes are byte-identical in position; nothing else moved.

### 22.3 Axis clearance on the ride frames

The 2 px ink gap between the rail rule and the axis unit label (`Power (W)`, `bpm`) was closed by
moving the **rail rule up 8 px** and shortening the rail band 56 → 48; the unit labels, ticks,
gridlines, traces and block fills did not move. Applied to eight ride frames:

| Frame | Rule y | Rail height | Unit-label y | Clearance (box) |
|---|---|---|---|---|
| `L03 Ride` | `14143 → 14135` | 56 → 48 | 14146 | 2 → 10 |
| `DSN-01 · Source switch — laptop ride` | `55543 → 55535` | 56 → 48 | 55546 | 2 → 10 |
| `DSN-03 · Rail — laptop ride` | `32215 → 32207` | 56 → 48 | 32218 | 2 → 10 |
| `DSN-03 · Setpoint — laptop ride` | `55543 → 55535` | 56 → 48 | 55546 | 2 → 10 |
| `DSN-03 · Rail — three notices` | `32215 → 32207` | 56 → 48 | 32218 | 2 → 10 |
| `DSN-03 · Notice expanded — laptop` | `32215 → 32207` | 56 → 48 | 32218 | 2 → 10 |
| `DSN-10 · No eligible Main — laptop ride` | `58543 → 58535` | 56 → 48 | 58546 | 2 → 10 |
| `DSN-10 · Cluster — read-only ride — laptop ride` | `58543 → 58535` | 56 → 48 | 58546 | 2 → 10 |

`trace-power` stayed at `14166` and `block-fill-1` at `14420.16` on `L03` (same offsets on every
frame), so no trace, block, gridline or tick moved with the rule.

### 22.4 Verification

- Page: 115 roots (three frames gone); `0` root-level overlaps added.
- `L02`: the 16:17 read-back was `489,13004` / `13100` / `13196`, 190 × 96 — that is the
  pre-re-layout geometry; at 16:51, 34 minutes later, `526c429` moved the rows onto the 640 column,
  so a read on 2026-12-13 gives `264,13004` / `13100` / `13196`, 640 × 96 each; values and units
  `225 W`, `185 bpm`, `100 %`; bounds as above; 0 text overlaps in the frame.
- `03`: three read-only rows unchanged; text-overlap count unchanged at 2 (title/subtitle and the
  duration label/value, both pre-existing).
- Ride frames: text-overlap counts unchanged from before the edit (`DSN-03 · Setpoint` 8,
  `DSN-03 · Notice expanded` 4, the rest 1 — the pre-existing unit/tick box overlap); **0 new**.
- Counts: **98 shown / 7 partial / 14 missing / 12 interaction / 2 backlog = 133 (74 %)**, 11 dropped,
  6 carrying `withdrawn`; `WKT-17` moved to `partial` when its provenance hint was removed.

## 3. Per-capability summary

| Capability | Features | shown | partial | missing | interaction only | backlog | dropped | shown share |
|---|---|---|---|---|---|---|---|---|
| CAP-01 — Ride capture and device connectivity | 15 | 12 | 0 | 0 | 0 | 3 | 0 | 80 % |
| CAP-02 — Live view and graphs | 13 | 13 | 0 | 0 | 0 | 0 | 0 | 100 % |
| CAP-03 — Workout library and execution | 27 | 22 | 1 | 0 | 4 | 0 | 2 | 85 % |
| CAP-04 — Ride persistence and history | 10 | 9 | 0 | 0 | 1 | 0 | 0 | 90 % |
| CAP-05 — Analysis | 0 | 0 | 0 | 0 | 0 | 0 | 9 | — |
| CAP-06 — Interoperability and sync | 16 | 13 | 0 | 1 | 2 | 0 | 0 | 81 % |
| CAP-07 — Platform and operations | 19 | 15 | 0 | 0 | 4 | 0 | 0 | 79 % |
| CAP-08 — Local multi-device cluster | 21 | 21 | 0 | 0 | 0 | 0 | 0 | 100 % |
| CAP-09 — TV client | 11 | 3 | 3 | 0 | 4 | 1 | 0 | 55 % |
| **Total** | **132** | **108** | **4** | **1** | **15** | **4** | **11** | **85 %** |

Eleven rows are `dropped` and excluded from the counted totals: the nine CAP-05 analysis rows plus
`WKT-14` and `WKT-15`, deleted from `docs/requirements.md` on 2026-12-07. ANA-10, ANA-11 and ANA-12
are counted under their new capabilities, and `TV-10` is CAP-09's row — it was CAP-07's `PLT-23`
until 2026-12-07 (§9). **Eleven rows are `withdrawn`** — the four early ones `DEV-09` (calibration),
`LIVE-08` (deviation alarm), `LIVE-09` (superseded by `CLU-10`) and `WKT-28` (duration editing), the
scope cuts of §21 (`SYNC-14`, `CLU-14`, `LIVE-07`, `PLT-24`), `PLT-04` (§20), `DATA-08` (§22) and
`LIVE-05` (manual split, §35). None
of the eleven is counted, owes design work, or appears in §4. **Four rows are `backlog`** (`DEV-03`,
`DEV-12`, `DEV-13`, `TV-10`): they remain inside the 132 counted features but count as neither shown
nor a design gap (`DEV-13` joined them in §37).
**Nine rows are `n/a`** — `ERG-04`, `SYNC-13`, `PLT-14`, `PLT-18`, `PLT-20`, `DATA-01`, `DATA-06`,
`DATA-11`, `PLT-09` — kept as rows with their reason and counted in nothing: not in the 132, not in any status
column, not in a design-gap figure and never ranked.

**One row is `missing`** — `SYNC-18` (§37): the short-ride `Discard` / `Save` dialog has no frame, and
none can be drawn while Penpot is off. **Four rows are `partial`** — `TV-02`, `TV-06`, `TV-07` (the
idle screen that names the found session, and the two connection readings `session paused` and `main
device gone`) and `WKT-09` (its `load` figure is omitted: the operator decided on 2026-12-16 that
the app does not compute a workout load, so duration and work are drawn and load is not —
`fixes-2026-12-16-load-figure.md`), so the design gap is **1 missing and 4 partial** — those five
are the places where the product owes a state or a control and the design has none. Every other `must` row is drawn or is
runtime behaviour (`interaction only`), the two `should` rows that were open (`SYNC-10`, `WKT-17`)
are closed in §27, and every other remaining absence is either `withdrawn`, `n/a` or `backlog`. The
figures are counted from the rows above, not from an earlier total.

The 132 counted rows cover **134 active feature IDs**: `CLU-19` shares `CLU-15`'s row and `DATA-12`
shares `DATA-10`'s as aliases (§24, §26); the CAP-08 cell is counted from the rows — an older
header read 18 shown / 4 partial where the rows carried 19 / 3.

### Weakest coverage

Ranked by the absolute number of `missing` rows and by the share of features with any visible
evidence (`shown` + `partial`):

| Rank | Capability | Evidenced | Missing | Why it is weak |
|---|---|---|---|---|
| 1 | CAP-09 — TV client | 6/11 (55 %) | 0 | All three `partial` rows are here: TV-06's `session paused` and `main device gone` readings and TV-02's found-session idle state are undrawn, and `Session ended` (TV-07) is only implied; `TV-10` sits in `Backlog`. |
| 2 | CAP-07 — Platform and operations | 15/19 (79 %) | 0 | No `missing` row; `PLT-09`, `PLT-14`, `PLT-18` and `PLT-20` are `n/a` and the second layout is withdrawn. The four `interaction only` rows are behaviours, not screens; `PLT-25` has a design record only (§36). |
| 3 | CAP-01 — Ride capture and device connectivity | 12/15 (80 %) | 0 | No `missing` row: `DEV-09` is withdrawn, `ERG-04` `n/a`, `DEV-03`, `DEV-12` and `DEV-13` `backlog` (§37). |
| 4 | CAP-06 — Interoperability and sync | 13/16 (81 %) | 1 | The matrix's one `missing` row, `SYNC-18` (§37); `SYNC-13` is `n/a`, `SYNC-14` withdrawn, `SYNC-03` idempotence and `SYNC-17` the import pull. |
| 5 | CAP-03 — Workout library and execution | 23/27 (85 %) | 0 | No `missing` row: `WKT-28` is withdrawn, `WKT-09` `partial`. The four `interaction only` rows are behaviours, not screens. |
| 6 | CAP-04 — Ride persistence and history | 9/10 (90 %) | 0 | No `missing` row: `DATA-01`, `DATA-06` and `DATA-11` are `n/a`, `DATA-08` withdrawn and `DATA-12` merged into `DATA-10`. |
| 7 | CAP-02 — Live view and graphs | 13/13 (100 %) | 0 | No `missing` row: `LIVE-05`, `LIVE-07`, `LIVE-08` and `LIVE-09` are withdrawn; every remaining row is shown. |
| 8 | CAP-08 — Local multi-device cluster | 21/21 (100 %) | 0 | Every remaining row is shown, including the ride that keeps running while a peer catches up (`CLU-23`); `CLU-14` is withdrawn. |

The order is counted from the rows above: ranked by the evidenced share, lowest first. **1 row is
`missing`** (`SYNC-18`, CAP-06) **and four are `partial`** — `TV-02`, `TV-07`, `TV-06` in CAP-09 and
`WKT-09` in CAP-03. CAP-09 still enters the ranking first, because its design owes states it does not
draw and its evidenced share is the lowest. The 2026-12-10 first places
(CAP-04 at 5/15, CAP-06 at 7/16) no longer hold; CAP-04's missing screens were drawn in §12 and
CAP-06's DSN-07 set in §14.2.

### Where the design is strongest

`DSN-10 · Cluster — laptop` is now the densest screen in the file: three tables, four states, a
phone twin, an entry from both settings screens. Behaviourally, CAP-02 and CAP-03 remain the
strongest: the gauge, the progress bar, the notice dialog, the zone bar, the library grouping,
starter set, restore and free ride are all rendered with real numbers, and the three-tap path
PLT-15 names (`Start workout` -> `Choose workout` -> `GO`) is drawn end to end on the phone.

## 4. The six features whose absence hurt most — all six closed

Ranked by user visibility × position on the critical path (pair the devices, start a ride, ride
it, understand it, trust the record). Statuses are as of §27: **every row on this list is closed**, so
it ranks nothing open and is kept as the record of what was fixed. The critical path was drawn end
to end first — `PLT-07`/`PLT-08`/`PLT-13`, `CLU-02`/`CLU-05`/`CLU-21`/`CLU-22`, `WKT-06`, `DATA-05`,
`DATA-07` and `PLT-03` left the list in §15, §16 and §19; `LIVE-02` in §23. The decisions of
2026-12-12 took the rest off it: `PLT-04` withdrawn (one layout, §20), `PLT-05` drawn (the
`local only` / `pending` state pair), `LIVE-07` withdrawn with `SYNC-14` (§21), `DATA-08`
withdrawn (§22), `CLU-15`/`CLU-19` drawn (§24), `CLU-23` in §25, the `n/a` reclassification in §26,
and `SYNC-10` drawn in §27. Nothing here is open and nothing here is a design gap.

| # | Feature | Status today | Why it hurt — and what closed it |
|---|---|---|---|
| 1 | `DATA-03` — History filterable by date range and template (must) | shown | Closed 2026-12-12: the row is drawn on both surfaces (`13` 358 × 40 at `16,72`; `L12` 1152 × 40 at `264,64`), rows stay at `144` / `104`, and the empty result keeps its `Clear filters`. |
| 2 | `CLU-12` — The cluster notice set (should) | shown | Seven announcements in the 56 px band: role change, quorum loss, restoration, link-score step, controller change, peripheral lost and pairing request — each a `Tone` variant of `notice-row` (no dot override), one line of copy, no explanatory sentence. The conflict frame's event remains a `statement-block`. |
| 3 | `DATA-08` — Rename and annotate a ride (should) | withdrawn | **Withdrawn 2026-12-12: editing rides is out of scope.** Trim, rename and annotation left the product; the phone edit sheet, the laptop edit dialog and the trim frame were deleted (WP 379 and story 565 `Rejected`). |
| 4 | `SYNC-11` — A Strava destination (should) | shown | Closed 2026-12-12: Strava destination on `12`/`L10`, upload id on the row, `Later · next attempt 15:10` in the queue. |
| 5 | `SYNC-12` — Explicit field mapping per destination (should) | shown | Closed 2026-12-12: one mapping screen, four fields, one opt-out per field; Strava is the outbound destination, Garmin pull-only. |
| 6 | `SYNC-10` — Garmin Connect import (should) | shown | Closed 2026-12-12 (§27): the destination entry plus an import-in-progress row in the queue on both clients — `Garmin Connect` / `importing 12 of 40 · cancel?` / `Importing` at `16, 878` (`12`) and `264, 896` (`L10`). |

`ERG-04` and `PLT-14` left the list with the `n/a` reclassification (§26); `CLU-15`/`CLU-19` left it
in §24 and `CLU-23` in §25. `DEV-03` (ANT+ FE-C) and `DEV-12` (vendor services) are backlog rows, not
gaps, and `SYNC-14` is withdrawn. `WKT-13`, `DATA-05`, `DATA-07`, `PLT-12` and `PLT-03` were ranked
here in earlier revisions and are drawn.

## 5. The reverse direction: design elements with no requirement behind them

Each entry is a screen region, state or control that none of the 130 counted features describes. The
verdict says whether I read it as an unrecorded requirement (the product needs it and the spec is
behind) or as dead UI (the spec is right and the element should go).

| # | Element | Why it has no requirement | Verdict |
|---|---|---|---|
| 1 | `Lap` control, `L03` bar (96×48) and `L09` behind the notice | No feature describes a lap, and LIVE-05 forbade one: 'there is no separate lap concept in the app, the data or the export'. The control exists only on the laptop, is absent from `04`, and nothing in the ride or summary consumes it. | **Dead UI and a spec violation.** Delete it; the control has since been deleted. The "if a manual split is wanted it is LIVE-05's `interval boundary`" clause is withdrawn with `LIVE-05` on 2026-12-14 (§35): there is no manual split and the only block action is `Next` (`WKT-12`). |
| 2 | ~~Notice toast and top-bar chip, `L09` (480×64 and 172×24)~~ | **Stale as written, and the finding behind it had moved twice.** At the 2026-12-07 read `L09` did carry a toast and a chip; before this pass it carried neither — it had become a `cmp / notice-dialog` (480×228) over a full-frame scrim, i.e. a **laptop modal**, which NTC-02 line 228 forbids outright ("On the laptop the reserved rail stays and no dialog is used"). Nor was "no frame contains a rail" true: `DSN-03 · Rail` existed, but as a 320×700 right-hand side column that opened only when notices existed and narrowed the chart panel 984→680 — a layout change, which §9.6 rule 1 ("the slot exists when no notice is present and is not reclaimed") and NFR-27 (0 px movement in the chart region) forbid. | **Resolved 2026-12-11 — the element is gone, not specified.** `L09 Notice dialog` is now `L09 Notice rail`: the dialog and its scrim are deleted and the notice sits in a 984×56 reserved band at the top of the chart panel (`cmp / notice-row` + `Pause`/`Sim` at 96×32). Both `DSN-03 · Rail` frames were rebuilt the same way, so the plot box is identical to `L03` in every state. Rank 2 is kept only for traceability: this is no longer a gap. |
| 3 | Paused-ride footer with `Resume`, `01 Home` (`37:30 · paused`) | No feature describes leaving a ride and coming back to it from Home. WKT-12's pause is in-ride, PLT-16 says leaving mid-workout is a separate guarded path, and nothing says the ride survives as a resumable tile. | **Unrecorded requirement.** This is a real state the product will have (background recording, PLT-22) and it needs a feature, not deletion. |
| 4 | `Fallback trainer` and `Fallback power measurement — Not configured`, `L08` | DEV-04 covers two trainers connected at once and a per-metric priority; nothing describes a *designated* fallback device that is configured in advance and takes over on failure. | **Unrecorded requirement (or premature UI).** Either write the failover feature — it fits DEV-05/DEV-07 — or drop the two rows; today they promise a mechanism the spec never defines. |
| 5 | ~~The `LINK` column (`●●● strong`) on `DSN-10`'s member rows~~. Still standing: the `SIGNAL` column (`Good` / `Weak` plus dot), `L08`; the three-dot score on `10` | Link scoring is CLU-04/CLU-19, and both ask for a **peripheral** score: CLU-04 says "not the device" and CLU-19 says "no device-level rating is shown anywhere" (§8.7.1 fixes the rendering as three bars next to the peripheral's name). | **Partly resolved 2026-12-11.** `DSN-10` no longer rates a device: the member row's fifth column is `TRANSPORT` (`Wired` / `Wi-Fi`, CLU-01's link class) and the score moved to `LEASES`, next to each peripheral's name (`Trainer · Tacx NEO 2T · ●●●`, `HR strap · Polar H10 · ●●○`, none on the lost meter), on both clients. Two older renderings remain: `L08`'s `SIGNAL` column scores the right thing (a peripheral) but as a word plus a dot rather than three bars, and `10` still scores a pairing tile — fold both into the three-bar rendering when `L08` is next touched. |
| 6 | Tab bar (`01`, `13`) and the five-item laptop nav rail | No feature describes the navigation model. With `PLT-04` withdrawn the destinations have no requirement at all, and nothing says what the `Ride` tab shows when no ride is running. | **Unrecorded requirement.** The information architecture is real product surface and is currently specified only by the frames. |
| 7 | ~~`New workout` primary, `L01` header (160×40)~~ | The only feature that could own it was WKT-15, the in-app editor — deleted from the requirements on 2026-12-07, so no feature owns it at all. | **Resolved 2026-12-12 — hidden, not specified.** `action-new` is `visible = false` on `L01`: the laptop library's one primary action led to a screen the spec no longer has. SYNC-17's structured-workout import (v0.4, `could`) is the one feature that could own it now, but its requirement names no manual step — the import runs behind SYNC-16's `template/library download` switch — so the slot stays hidden; an `Import` action would belong there only if one is specified. |
| 8 | `Disconnect` destructive action, `12` and `L10` (358×56 / 200×40, `#FF6B6B`) | SYNC-16 describes four switches; SYNC-09 describes credential replacement. No feature describes disconnecting a destination, what happens to the queue, or whether rides stay queued. | **Unrecorded requirement.** A destructive action with undefined consequences on the sync queue is the riskiest unrecorded element in the file. |
| 9 | `Version 0.1.0` label, `09`; `5 sessions · 30 to 120 min` on `L01`; `6 rides · all synced` on `L12` | PLT-10 asks for version inside exportable diagnostics, not as a bare label; no feature asks for a library or history count line. | **Cosmetic, low value.** Keep the version (it is the only place a build is identifiable) and record it; the two count subtitles are decoration and are the first thing to drop when the header needs room. |
| 10 | `COMPONENTS` masters `search-field` and `empty-state` | No frame uses either, and no feature describes library search or an empty state. The nearest requirement is WKT-13 (template errors must not hide the rest of the library), which asks for an error state, not an empty state. | **Unrecorded requirement / dead assets.** `empty-state` is the right master for WKT-13's invalid-template case and should be used there; `search-field` has no requirement behind it at all. *(Corrected 2026-12-11: `empty-state` is used by three frames — `DSN-01 · Pair — nothing found`, `DSN-06 · No rides match — phone`, `DSN-09 · No ride logged — phone` — and was repaired; it is still not WKT-13's answer. §12.)* |

The three that matter: the **`Lap` control** was a direct contradiction of LIVE-05 and has been
deleted (and LIVE-05 itself is withdrawn on 2026-12-14, §35); the **`L09` notice surface** was a
direct contradiction to NTC-02 and is now the reserved
rail (row 2, resolved 2026-12-11); the **paused-ride footer** is the one element the product plainly
needs and the spec has no row for.

## 6. Method and limits

- Every frame was read through one `execute_code` call per frame group, starting from
  `penpot.root.children` and walking only that frame's own children — no global traversal.
- Evidence is limited to text (`characters`), shape names and the named sub-boards. Colour,
  arc geometry, fill and trace shape were not measured and are never used to credit a feature;
  rows where only a visual could prove the point say so.
- Counts: 132 counted features (15 / 13 / 27 / 10 / 0 / 16 / 19 / 21 / 11 by capability; nine rows are
  `n/a` and counted nowhere — `ERG-04`, `SYNC-13`, `PLT-14`, `PLT-18`, `PLT-20`, `DATA-01`,
  `DATA-06`, `DATA-11`, `PLT-09`; eleven rows dropped — the nine CAP-05 rows plus `WKT-14`/`WKT-15`; eleven rows
  carry `withdrawn` (§20, §21, §22, §27, §35 adds `LIVE-05`), four rows are `backlog` (§33 adds `TV-10`,
  §37 adds `DEV-13`), one row is `missing` (§37 adds `SYNC-18`), and
  `CLU-19`/`DATA-12` are
  aliases).
  The page held 112 root boards at the 2026-12-12 sweep: the 24 frames of §1 plus the
  `DSN-*` and `TV*` screens, of which the ten the cluster and platform rows cite are listed under §1.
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
| `WKT-09` | partial | `DSN-04 · Detail — phone`, `- repeat 4`, `- Planned`, `- laptop`, `DSN-04 · Pre-start — plan agrees` | `ESTIMATE · NO RIDE YET`: `DURATION 60:00`, `WORK 512 kJ`, recomputed on every adjustment. Load omitted — Q18, 2026-12-16 (`fixes-2026-12-16-load-figure.md`). |
| `WKT-28` | missing | — | Withdrawn 2026-12-12 with the duration control: no five-minute stepper, no scaling order, no bound on any surface. |
| `SYNC-05` | shown | `DSN-07 · Conflict — phone` | 285 vs 292 W, `Keep local` / `Keep remote` / `Detach`, audit-log note. |
| `SYNC-07` | shown | `DSN-07 · Conflict — phone`, `DSN-07 · Audit log — laptop` | `QUEUE` per destination: Queued 2 h, Uploading 45 s, Failed HTTP 429 15:10, Conflict; audit log is its own frame. |
| `ANA-12` | shown | `DSN-08 · Heart-rate zones — phone`, `- laptop` | Zones from max HR only, `estimated from age 34`, `Estimate from age`, `Type a measured value`, stored as an estimate. |
| `DEV-10` | shown | `DSN-09 · Connection log — phone`, `- laptop` | Time/source/code/message, `All / Connection / Setpoint`, one `Export` (§29). |
| `PLT-10` | shown | `DSN-09 · Diagnostics — phone`, `- laptop` | Build, storage, capabilities, log entry and one export action on one screen (§29). |
| `PLT-16` | shown | `L04 Summary` (edited) | `Quit` 200×40 outline at `784, 16912`, left of `Connection log` (1000) and `Done` (1216); `05 Summary` already carried Quit. |
| `PLT-21` | shown | `08 Setup` (edited), `L06 Setup` | `Open settings ›` under the `Denied` Location cause at `48, 250`; L06 carried it on the denied row. |

Built in this batch: `L04 Summary` gained one `cmp / button-secondary` instance (`action-quit`,
`200×40` since the 2026-12-12 withdrawal of the fourth action, label `Quit`); `08 Setup` gained one
12/600 accent text (`open-settings`), taken
out of the frame's flex flow with `layoutChild.absolute` so it sits inside the 72-high denied row
without re-flowing the permission list. Both were exported after the edit and read clean —
`Quit` sits on the same 40 baseline as its two neighbours and the link clears the row's 8 px bottom
padding. Nothing else on either frame moved; no other board was touched.

Remaining open after this batch: 59 `missing` (48 of them design gaps), 38 `partial`. By block:
CAP-01 6/8, CAP-02 4/4, CAP-03 4/9, CAP-04 10/3, CAP-06 7/4, CAP-07 9/6, CAP-08 19/4
(missing/partial). The expensive ones are left open on purpose: `DATA-05` export,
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
| `DEV-06` | shown | `DSN-02 · Stale — phone workout`, `· Gap token`, `· Locked` | `Stale · 18 s`, `last sample 18 s ago`, a bare amber gap marker (6 px dot on the phone's `gap-token`; hole + edges + dot on the laptop graph — no label, no hint), and the locked frame's `1 gap in the record` · `23:36:48 – 23:37:00` · `00:12`. |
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

**Corrected 2026-12-11 (§12).** Two premises in the paragraph above were wrong and one conclusion
survives for a new reason. The `empty-state` master is used — three frames instance it and override
both text lines, so "no frame uses it" was stale. The master's copy was repaired (neutral
`Nothing here yet` / `What you add appears here.`, plus an optional action slot) and its
`disc-removed` ellipse was **deleted**, not left alone: `remove()` does delete a descendant of a
*master*; it only hides a descendant of an *instance*. The conclusion — `WKT-13` needs a
library-error state frame — stands, but not because the master is unusable: a per-file reason list is
not an empty state, and the requirement says the rest of the library must stay visible.

Exports read back clean: `DSN-02 · Stale — phone free ride` renders gauge, stale line and stat labels
without overlap; `DSN-05 · Blocks sheet — phone` renders the sheet over the scrim with all six rows
and no clipped text. No board was edited in this batch, so nothing else could move.

Remaining open after this batch: 55 `missing` (44 of them design gaps), 35 `partial`, 38 `shown`,
13 `interaction only`. Still the expensive ones by design: `DATA-05/08/10` (export, trim, backup),
`SYNC-10/11` second destinations, `LIVE-07` layout picker, `PLT-07/08` device pairing and `CLU-*`.

## 9. Closure batch three — 2026-12-10

DSN-10 was built today and this batch reconciles the two blocks it was built for: all 23 CAP-08
rows and the CAP-07 rows that name a surface (`PLT-03`, `PLT-06`, `PLT-07`, `PLT-08`, `PLT-11`,
`PLT-13`, `PLT-23`). `PLT-09` was closed in the same pass because `DSN-08 · Data & privacy`
already carried it and its old evidence ("`Version 0.1.0` on 09 only") was simply wrong.

Nothing was assumed from frame names. The six `DSN-10` frames, `09 Settings`, `L07 Settings`,
`TV1 Connect`, `TV2 Workout` and both `DSN-08 · Data & privacy` frames were exported and read
child by child; the read-only run changed no board. Eighteen rows left `missing`, `PLT-09`
left `partial`, and four `partial` rows had their evidence rewritten to what is actually on the
page.

| Feature | Before | After | Frame that carries it | What on the frame proves it |
|---|---|---|---|---|
| `CLU-03` | missing | shown | `DSN-10 · Cluster — laptop`, `- phone` | `MEMBERS` with `ROLE` / `OWNS` / `CONTROLS` as separate columns; phone twin as name + `meta` |
| `CLU-07` | missing | shown | `DSN-10 · Cluster — laptop` | `LEASES` with `PERIPHERAL` / `OWNER` / `CONTROLLER` / `FENCE 41` / `TTL 2.1 s left`, re-granted at `fence 12` |
| `CLU-09` | missing | shown | `DSN-10 · Cluster — laptop`, `- phone` | `joining` + `snapshot 68 %` + `snapshot 1.2/1.8 MB`, not yet `current` |
| `CLU-18` | missing | shown | `DSN-10 · Cluster — failover — laptop` | leases re-owned under a new fence, unreachable power meter `lost` / `no samples` / `re-claim` |
| `PLT-11` | missing | shown | `DSN-08 · Data & privacy — phone`, `- laptop` | `Telemetry Off`, one switch per destination, "no third-party call … by default" |
| `PLT-23` | missing | shown | `TV1 Connect`, `TV2 Workout` | 1920×1080 ten-foot workout layout, remote-only action, `Live from MacBook · WLAN` |
| `PLT-09` | partial | shown | `DSN-08 · Data & privacy — laptop` | `Schema Version 3`, `Migrated v2 → v3`, `Roll back to version 2`, backup-before-migration rule |
| `CLU-01` | missing | partial | `DSN-10 · Cluster — laptop` | members list with `OWNS` / `CONTROLS` / `LINK`; no device ID, no wired-vs-Wi-Fi class |
| `CLU-06` | missing | partial | `DSN-10 · Cluster — laptop` (4 variants) | `Quorum 2 of 3` chip; no `no quorum` state, no majority rule on the frame |
| `CLU-08` | missing | partial | `DSN-10 · Cluster — laptop` | replicated inventory with owner + controller, `PENDING 2 changes`; artefacts never named |
| `CLU-10` | missing | partial | `DSN-10 · Cluster — read-only — laptop`, `· take over` | `controlled by Pixel 8 · phone`, `Read-only` chip, dimmed actions, `Take over` → confirm |
| `CLU-11` | missing | partial | `DSN-10 · Cluster — take over`, `· failover` | `silent 14 s`, TTL `0.9 s left`, promotion to `Main`; no same-plan/same-ride-ID statement |
| `CLU-12` | missing | partial | `DSN-10 · Cluster — failover — laptop`, `- phone`, `— no quorum —`, `— restored —` | role change, quorum loss and restoration in a 56 px band; four kinds still undrawn |
| `CLU-13` | missing | partial | `TV2 Workout`, `TV1 Connect` | display-only TV at ten feet; the TV is in no `MEMBERS` table, so quorum/Main is unstated |
| `CLU-16` | missing | partial | `DSN-10 · Cluster — read-only — laptop` | a member that owns nothing renders another device's session; no `via <device>` label |
| `CLU-20` | missing | partial | `DSN-10 · Cluster — laptop`, `DSN-08 · Data & privacy` | `LAST CONVERGED` / `PENDING` / `current` per device; completeness never stated |
| `CLU-23` | missing | partial | `DSN-10 · Cluster — laptop`, `- phone` | `LAST CONVERGED 0.2 s ago`, `PENDING 0 changes`, `STATE current/sending/stale/silent` |
| `PLT-03` | missing | partial | `DSN-10 · Cluster — read-only — laptop`, `· take over`, `· confirm` | one named holder, read-only member, explicit handover "2 leases released"; no read-only **ride** screen |
| `PLT-06` | missing | partial | `DSN-10 · Cluster — laptop`, `DSN-08 · Data & privacy` | per-device replica state and the same store line (`47 · 1.2 GB`) on both clients |

Rewritten without a status change: `CLU-15` (`OWNS` publishes what each member holds, and
`LEASES` now carries the peripheral's score next to its name), `CLU-17` (one controller per
lease with a fence). `CLU-04` and `CLU-19` were rewritten **and** re-measured on 2026-12-11:
the `LINK` column that scored the device is gone (the member row reads `TRANSPORT`), the score
moved next to each peripheral's name in `LEASES` on both clients, and both rows stay `partial`
for what is still absent (the measurements behind the score, and the in-ride status strip).

Left alone because nothing on the page shows the element the row demands: `CLU-02` (no
six-digit code anywhere — checked the whole page for a six-digit run), `CLU-05` (no `no
eligible Main`), `CLU-14` (out of scope without a relay), `CLU-21` (no replacement statement),
`CLU-22` (no pairing scope), `PLT-07` (no QR or rolling code), `PLT-08` (no trust list),
`PLT-13` (no incompatible-peer message).

**Counts.** The rows stood at 38 shown, 34 partial, 56 missing (45 design gaps) and 13
interaction only when this batch started. After: **45 shown, 45 partial, 38 missing (27 design
gaps), 13 interaction only** — 32 % of the 141 active features now have a frame that renders
them. One inherited arithmetic error was corrected on the way: `CAP-01`'s heading had said
7 partial / 3 missing since an earlier batch while its own rows count 6 / 4, so the old §3
totals were a row out. Every number above is recounted from the rows, per capability.

**Discrepancies found and left for their owners** (none edited here):

1. `dsn-10-cluster.md` §"Decisions" item 4 says the frame states the quorum as
   `floor(3/2)+1 = 2`. It does not: `sec-quorum` holds one `cmp / chip-status` (`Quorum 2 of 3`)
   and no body text. CLU-06 therefore stays `partial`. **Fixed in §10** — the doc now says the
   chip is the only quorum element on the frame.
2. `requirements.md` moved `PLT-23` to the TV block as `TV-10` on 2026-12-07 (line 508); this
   matrix still counts it inside CAP-07's 25. The totals above keep the matrix's 141 features —
   the renumbering is a requirement-side bookkeeping item, not a design one. **Carried out
   2026-12-13:** the row is `TV-10` in CAP-09, CAP-07 counts 18, and the matrix's key `PLT-23` is
   gone (§33).
3. `DSN-10 · Cluster — phone` draws two `REPLICATION` rows (laptop, tablet) where the laptop
   frames draw three (Pixel 8 `silent` is missing on the phone), and the phone `LEASES` block
   has no `FENCE` column at all.
4. `DSN-08 · Data & privacy` also carries the surface for `DATA-09` (retention, "Keep raw
   forever") and `DATA-10` (backup copy, back up now, restore). CAP-04 was not touched in this
   batch on purpose — those two rows need their own read, and both are `missing` today.
5. `SYNC-06` says `missing`, but `DSN-07 · Upload failed` carries `Repair … resets the
   backoff`. Worth a re-read next time CAP-06 is in scope.

## 10. DATA-05 export — 2026-12-10

`DATA-05` was the last CAP-04 row with no affordance at all. It is now **partial**: the action, the
three-format choice and the three states are drawn on both clients; what is not drawn is the file's
content contract (FIT laps with target power, gap events, the failover source field) and the
validator round trip, neither of which a static frame can prove.

| what | frame | box |
|---|---|---|
| action, laptop | `L11 Summary details` | `cmp / button-secondary` `Export` at 1216, 812 (abs 2704, 16912) · 200×40 |
| entry, phone | `05 Summary` | header `⋯` → `open-overlay` on `menu / Overflow — phone` (card 190×136 at 184, 66); its `Export ride · FIT` row 174×40 at 8, 8. The 190×56 `menu-popover` board was retired 2026-12-13 |
| choice + 3 states, phone | `DSN-11 · Export / Exporting / Exported / Export failed — phone` | 414/828/1242/1656, 6400 · 390×844 |
| choice + 3 states, laptop | `DSN-11 · Export / Exporting / Exported / Export failed — laptop` | 0/1488/2976/4464, 48 700 · 1440×900 |

**Why the action is on the detail.** `L04`'s band (y 812, h 40) is `Quit` 784 · `Connection log`
1000 · `Done` 1216, 200 each; a fourth action there was tried on 2026-12-10 and withdrawn on
2026-12-12 — the summary reports a ride, the detail is where it is read. `L11` has no action row, so
`Export` sits alone at 1216→1416, the content column's right edge, 48 px above the board floor.
`05`'s bar (390×88 at 756) uses 332 of its 358 px on slots 132 + 200, leaving **26 px** — less than a
tap target — so the phone entry is the header `⋯` popover, right-aligned at 184→374, and the bar
keeps its two slots.

**Surfaces.** Phone: the existing bottom sheet (45 % scrim, 390×292 card at 0,552, grabber, 18/600
title, ✕, `FORMAT` on a `cmp / segmented-3` with FIT selected, `Export FIT` 358×48). Laptop: a
406×274 dialog at 517,313 (bg `#1F2630`, 1 px `#2A3340`, radius 12) with the same anatomy and
171-wide actions. The page has no popover master, and `cmp / notice-dialog` — the only dialog
master — has a fixed head/body/two-action structure that an instance cannot host a format control
in, so the dialog was a `dialog` board cloned per state (`missing master: export-dialog`). **Since
2026-12-11 that master exists** — `cmp / dialog`, §12 — and the four states are its instances.

**The line that answers "what is in the file".** `50:00 · 2,997 samples · 6 laps · FTP 225 W ·
HR max 185` — sample count, interval boundaries and the athlete values the ride was ridden at
(DATA-13), one line, no paragraph. FIT is primary by segment order and by a single caption:
`FIT · primary — laps carry target power, gaps stay events`.

**States.** Exporting: 358×6 track at 62 % (fill 222), `1,842 of 2,997 samples · 62 %`, and a
`Cancel export` action — cancellable, because the export copies an immutable ride and abandoning it
only discards a temporary file. Written: a `#3DD68C` notice (`FIT file written` / `412 KB · 2,997
samples`), the file name `2026-12-02_0812_sweet-spot-3x10.fit`, `Files › Downloads`, then `Share` /
`Show in folder` and `Done`. Failed: a `#FF6B6B` notice (`Could not write the file` / `Downloads is
full · 412 KB needed`), `Nothing was written · the ride is unchanged`, `Retry` + `Cancel`.

**Counts.** After this batch: **45 shown, 46 partial, 37 missing (26 design gaps), 13 interaction
only** — still 32 % of the 141 active features with a frame that renders them, because a `partial`
row does not move the shown share. `DATA-05` is the only row whose status changed; `CLU-06`
stayed `partial` and its stale doc claim was corrected.

Full decisions, master gaps and the deliberately absent list: `dsn-11-export.md`.

## 11. The notice surface — 2026-12-11

Row 2 of §5 was the last unresolved "dead UI" finding on the file, and it had gone stale twice: the
toast and chip it names were already gone, replaced by a 480×228 modal on the laptop, which is a
different and worse contradiction. This section settles it against the letter of the requirement and
records what was changed. The canvas was edited — four frames rebuilt, two more given the reserved
band — and nothing else on the page moved.

### 11.1 The clauses, verbatim

**NTC-02** (`docs/requirements.md:228`):

> A notice on the **app** is an icon in the gauge's free upper-right space; **tapping it opens a
> dialog** (2026-12-05) that shows the notice's short description and its action choices — Pause and
> Sim when the fault is not recoverable, nothing but the description and a dismiss while it is
> recoverable. The dialog is the only surface allowed to cover the screen, and closing it returns to
> a screen **pixel-identical** to the one behind it: the numbers, the gauge and the progress bar never
> move, because nothing was reserved and nothing was reflowed. On the **laptop the reserved rail
> stays** and no dialog is used. This replaces the earlier "no overlay, reserved rail on both
> clients" rule. **The dialog takes over the announcement and never pauses the cooldown**
> (2026-12-08): the 8 s deadline fixed at raise is unchanged by opening, closing or dismissing it, so
> the dialog closes itself when the cooldown ends and returns the pixel-identical screen, leaving
> `cleared automatically` in the log; a fault still present lives in the phone's status row, which
> opens a fresh announcement with its own 8 s (NTC-01).

**NTC-01** (`:227`), the surface and count halves:

> The **announcement** is the notice over the live screen — the gauge icon on the app, the reserved
> rail on the laptop — carrying severity, cause, phase (warm-up or after the first interval), tone
> flag, **actionability** … A condition that outlasts the announcement is **never kept alive as a
> notice**: the **standing state** carries it in the **laptop's reserved notice rail** and the
> **phone's status row on the live screen**, without a cooldown and without action slots, until it
> clears or the ride ends…

**NTC-04** (`:230`), the lifetime of the slots:

> Render notice actions in **two fixed slots — Pause then Sim**, at equal size — whenever a notice is
> actionable, and render **no action group at all** while the fault is recoverable; never reorder,
> insert or resize a slot when actionability or emphasis changes, and keep the rail's height as the
> slots appear or disappear…

**§9.5 text rules** (`:1576-1578`):

> No toast, no sheet; the app's only covering surface is the notice dialog (NTC-02).

**§9.6 The notice rail** (`:1602-1611`), the geometry table:

> The rail is a fixed layout slot, allocated at layout time, never created on demand:
>
> | Client and layout | Position | Reserved height |
> |---|---|---|
> | App, workout mode, portrait | **Status row** — full-width band between the value row and the control bar; notices use the gauge icon and dialog (NTC-02) | 64 pt |
> | App, workout mode, landscape | **Status row** — full-width band below the value row; notices use the icon and dialog | 56 pt |
> | Laptop, live workout layout | Full-width band at the top of the chart panel, above the plot area | 56 px |

Rules 1, 4 and 5 (`:1615-1625`):

> 1. The slot exists when no notice is present and is not reclaimed. Empty space is the price of a
>    stable graph.
> …
> 4. One notice is visible at a time. Further notices queue behind a count badge inside the rail;
>    they do not stack, scroll the page or open a panel.
> 5. No toast, snackbar or sheet may carry a §9 notice on either client; the app's dialog is the only
>    surface allowed to cover the screen (NTC-02).

**NFR-27** (`:638`): "No notice may reflow the ride screen: the app shows a dialog, so the screen
behind it is identical before, during and after; the laptop keeps a reserved rail." The measurable
is 0 px movement in the metrics and chart regions across the five rail states (empty, recoverable,
actionable, queued, resolved).

**CLU-12** (`:476`): "…in the existing reserved notice rail (§9.6, style guide §9) at `info` or
`warning` severity, with no action slots, and never as a modal, toast, sheet or layout change".

The style guide repeats the same geometry (`§9`, `:261-279`): "Laptop, live workout | reserved rail |
top of the chart panel, above the plot | 56 px | 12 [padding]", "The laptop has no dialog", and
"32 px high in the laptop rail" for the two actions.

### 11.2 Every frame that shows a notice, as read 2026-12-11

Boxes are absolute page coordinates; `inst` names the component when the surface is an instance.

| Frame | Client | Surface | Box | |
|---|---|---|---|---|
| `04 Workout (gauge)` | m | gauge icon, upper-right | `notice-hit` 44×44 @ 322,4482 | board |
| `11 Notice dialog` | m | dialog over a scrim | `cmp / notice-dialog` 358×228 @ 16,5612 | inst |
| `DSN-03 · Notice dialog — phone` | m | dialog (actionable) | 358×228 @ 16,30512 | inst |
| `DSN-03 · Recoverable — phone` | m | dialog (no action group) | 358×228 @ 430,30512 | inst |
| `DSN-03 · Notice icon — phone gauge` | m | icon + `2 open · worst first` | 44×44 @ 736,29382 | board |
| `DSN-03 · Warm-up — tone and icon` | m | icon + `1 open · warm-up ends in 1:00` | 44×44 @ 322,29382 | board |
| `DSN-03 · Resolved — phone` | m | status row | 358×44 @ 16,31446, caption `1 cleared this ride` above it at 16,31430 | `notice-row` success |
| `DSN-02 · Stale — phone workout` | m | status row | 358×44 @ 16,24662 | `notice-row` warning |
| `DSN-02 · Gap token — phone stats` | m | status row | 358×44 @ 16,25586 | `notice-row` success |
| `DSN-02 · Reconnect — phone workout` | m | status row | 358×44 @ 430,24662 | `notice-row` warning |
| `DSN-02 · Stale — phone free ride` | m | status row | 358×44 @ 430,25586 | `notice-row` warning |
| `DSN-02 · Locked — ride continues` | m | status row | 358×44 @ 16,26480 | `notice-row` info |
| `DSN-11 · Exported / Export failed — phone` | m | sheet row (export result, not §9) | 358×44 @ 1258/1672,7046 | `notice-row` |
| `L03 Ride` | L | **reserved rail, empty** | band 984×56 @ 424,14088 | board `rail` |
| `L09 Notice rail` | L | rail, actionable notice + slots | band 984×56; row 740×44 @ 436,15074; `Pause` 96×32 @ 1196,15080; `Sim` 96×32 @ 1300,15080 | `notice-row` warning |
| `DSN-03 · Rail — laptop ride` | L | rail, recoverable notice, no slots | band 984×56; row 740×44 @ 436,32166 | `notice-row` warning |
| `DSN-03 · Rail — three notices` | L | rail, one visible + `3 open` | band 984×56; row 740×44 @ 1924,32166; count 70×16 @ 2814,32180 (11/400) | `notice-row` warning |
| `DSN-02 · Stale — laptop ride` | L | rail empty + freshness row in the 64 topbar | band 984×56 @ 424,27260; row 358×44 @ 1058,27182 | `notice-row` warning |
| `DSN-02 · Reconnected — laptop ride` | L | rail empty + freshness row in the topbar | band 984×56 @ 1912,27260; row 358×44 @ 2546,27182 | `notice-row` success |
| `DSN-02 · Stale — laptop free ride` | L | freshness row, no chart panel | 358×44 @ 1058,28162 | `notice-row` warning |
| `DSN-10 · Cluster — failover — laptop` | L | inline row at the content head | 1152×44 @ 6216,47680 | `notice-row` |
| `DSN-10 · Cluster — phone` | m | inline row | 358×44 @ 7552,47688 | `notice-row` |
| `DSN-11 · Exported / Export failed — laptop` | L | float (export result, not §9) | 358×44 @ 3517/5005,49107 | `notice-row` |

Before this pass the laptop had: a modal (`L09`, 480×228 + full-frame scrim) and a 320×700
right-hand side column in both `DSN-03 · Rail` frames, which narrowed the chart panel 984→680.

### 11.3 Verdicts

| Clause | Verdict before | Evidence | After |
|---|---|---|---|
| NTC-02, app half — icon + dialog, dialog the only covering surface | **obeyed** | `04` icon 44×44 in the gauge's upper-right; `11` and both `DSN-03` phone frames open `cmp / notice-dialog` | untouched |
| NTC-02, laptop half — "the reserved rail stays and no dialog is used" | **violated** | `L09 Notice dialog`: `cmp / notice-dialog` 480×228 at 480,15316 over `scrim` 1440×900, ride bar inactive behind it | **obeyed** — dialog and scrim deleted |
| §9.6 geometry — full-width band at the top of the chart panel, 56 px | **violated** | `DSN-03 · Rail`: `notice-rail` 320×700 at 1088,32160, a right-hand column, chart narrowed to 680 wide | **obeyed** — 984×56 @ 424,88 in every laptop ride |
| §9.6 rule 1 — the slot exists when empty and is not reclaimed | **violated** | no rail existed on `L03`; the `DSN-03` column appeared only when notices did | **obeyed** — `L03`, `DSN-02 · Stale/Reconnected — laptop ride` carry the empty band |
| §9.6 rule 4 — one visible at a time, the rest behind a count badge | **violated** | `DSN-03 · Rail — three notices` stacked a 236-high card plus two 44-high rows | **obeyed** — one row + `3 open` |
| §9.6 rule 5 / §9.5 — no toast, snackbar or sheet carries a §9 notice | **obeyed** (no toast existed) | no shape of 480×64 or 172×24 remains anywhere; no name matches `toast`/`snack` | still obeyed |
| NTC-04 — two fixed slots, rail height unchanged | **partial** | slots existed only in the phone dialog | **obeyed** on the laptop: `Pause` 96×32 at 772,12 and `Sim` at 876,12 inside the 56 px band; the recoverable frame draws no action group at the same height |
| NFR-27 — 0 px movement across the five rail states | **violated** | the side column moved the chart 984→680 | **obeyed** — the plot box is identical in `L03`, `L09` and both `DSN-03` frames (grid 488→1320, y 78→431 in-frame) |
| CLU-12 — cluster notices in "the existing reserved notice rail" | **not designed** | `DSN-10 · Cluster — failover` puts a 1152×44 `notice-row` at 264,80, the head of a settings content column | **unchanged** — a settings screen has no chart panel, so §9.6 defines no rail there; left open |

**Do the toast and the top-bar chip still exist?** No. Neither the 480×64 toast nor the 172×24
`ERG target not taken` chip exists on any frame; the only surfaces left on the laptop are the
reserved band and its `notice-row`. The `358×44` rows inside the 64 px topbar of the two `DSN-02
· … — laptop ride` frames are **freshness indicators** (LIVE-06, `Power stale · 18 s`), not §9
notices, and were left in place — recorded here as a residual inconsistency, because a notice-shaped
row in the top bar next to an empty rail reads as the old chip.

### 11.4 What was built

Four frames, one geometry, all on the 1440×900 laptop ride layout (which has **no 240 nav rail** —
it is full-bleed: stats at x 32, chart panel at 424, bottom bar at 812):

- **`L03 Ride`** — the empty reserved band: a `rail` board 984×56 at the top of the chart panel
  (424,88), fill `#1F2630` (`bg.raised`), top corners 12, hairline `#2A3340` at its bottom edge. The
  plot area below it is the same box as before, compressed from 396 to 353 px of grid height (the
  band costs 56 px and the axis titles move under it): ticks, grid, block fills, the plan profile and
  both traces were scaled about the 0 W baseline, so every value still reads at the same power.
- **`L09 Notice rail`** (was `L09 Notice dialog`) — the actionable announcement: `cmp / notice-row`
  740×44 at 12,6 (`ERG target not taken` / `The trainer took 203 W but power did not follow for
  28 s.`), `Pause` primary and `Sim` secondary at 96×32, both centred on the row's 28 px line. No
  dialog, no scrim, no countdown caption — the 8 s is a runtime property.
- **`DSN-03 · Rail — laptop ride`** — the recoverable state: the same band with the row at 740×44 and
  **no action group**, which is the drawing NTC-04 asked for and the file did not have.
- **`DSN-03 · Rail — three notices`** — the queued state: one row and `3 open` 11/400 at the band's
  right edge, instead of three stacked rows.
- **`DSN-02 · Stale — laptop ride`**, **`DSN-02 · Reconnected — laptop ride`** — the empty band only,
  so the chart panel keeps one geometry across every laptop ride screen.

The two `DSN-03 · Rail` frames and `L09` were rebuilt as clones of `L03` rather than re-laid by hand:
the old side column had already narrowed the chart to 680 and shifted the ticks, so a clone was the
only way to guarantee the plot box matches `L03` to the pixel. Root boards stay at **88**; the three
names referenced by other rows (`DSN-11 · Export — phone`, `L04 Summary`, `DSN-10 · Cluster —
laptop`) are untouched.

### 11.5 Counts

`NTC-02` moves **partial → shown**; `NTC-01`, `NTC-04` and `PLT-14` keep their status with corrected
evidence. The figure this section carried (**46 shown, 45 partial, 37 missing, 13 interaction only —
33 %** of 141) was a 2026-12-11 snapshot and is superseded by §18: counted from the rows, the matrix
is **97 shown · 11 partial · 19 missing · 12 interaction only — 139 active (70 %)**, plus 11
`dropped`. CAP-02 stands at 11 shown / 1 partial / 3 missing / 1 interaction of 16.

## 12. The dialog master and the empty state — 2026-12-11

Two library items that had been carried as *missing masters / gaps* were settled in one pass.
`cmp / dialog` is new; `cmp / empty-state` is repaired. No screen changed a pixel (proof in §12.2),
and one feature row — `WKT-13` — keeps its status with corrected evidence (§12.4).

### 12.1 What the four clones actually were

The four laptop export states each carried a cloned `dialog` board: 406 × 274 at `517, 313`, fill
`#1F2630`, 1 px `#2A3340` inner stroke, radius 12, `clipContent` true, 24 px side padding, title at
`24, 18`, close at `362, 18`, rule at `24, 186`, actions at `24, 202`. They differed only here:

| element | `Export` | `Exporting` | `Exported` | `Export failed` |
| --- | --- | --- | --- | --- |
| `title` 18/600 | `Export ride` | `Exporting FIT` | `Exported` | `Export failed` |
| `contents` 12/400 | samples · laps · FTP · HR max | same as Export | `50:00 · 6 laps · FTP 225 W · HR max 185` | `FIT · 2,997 samples · 6 laps · FTP 225 W` |
| `FORMAT` label + `segmented-3` + caption | **visible** | hidden | hidden | hidden |
| progress track 358×6 / fill 222×6 / line / note | — | **visible** | — | — |
| notice (`notice-row` + `notice-bg` 358×44 at 94) | — | — | **success** `#3DD68C` | **danger** `#FF6B6B` |
| `file-name` 13/600 / `file-where` 11/400 | — | — | `152` / `172` | — |
| `fail-note` 11/400 `#6B7686` | — | — | — | `152` |
| actions (171 × 48 each, at 24 and 211) | `Cancel` sec + `Export FIT` pri | `Cancel export` sec, **358 wide** | `Show in folder` sec + `Done` pri | **`Retry` pri** + `Cancel` sec |

Two details made the copies dangerous: each of `Exporting`/`Exported`/`Failed` still carried the five
hidden controls of the state it was cloned from (`fmt-label`, `fmt`, `fmt-caption`, and two 171-wide
buttons named `act-cancel`/`act-export`), and `Exporting` ended up with **two children named
`act-cancel`** — a hidden 171-wide one and the visible 358-wide `Cancel export`. A change to the
dialog was a four-place edit with one state structurally unlike the rest.

### 12.2 `cmp / dialog`

Anatomy, body-slot mechanism, the three action rows and the per-state override table are in
`component-inventory.md` ("`cmp / dialog` — added 2026-12-11"); the short version:

- **header** `head` 358 × 24 at `24, 18` — `title` 18/600 + `close` `✕` 12/600, both overridable;
- **body** an empty, named, transparent board `body` 358 × 136 at `24, 50`;
- **footer** `actions` 358 × 48 at `24, 202` carrying three mutually exclusive rows
  (secondary+primary, primary+secondary, one 358-wide) — the reversal between `Exported` and
  `Export failed` cannot live in one fixed pair;
- `cmp / notice-dialog` is **unchanged**: its flex column is exactly 228 tall with `clipContent`, and
  its body is a single 15/400 text node, so it can neither host a 40 px segment nor lose its
  countdown. It remains the phone notice dialog with 68 instances.

**The measured limit.** `appendChild` into a component copy throws `Value not valid: Cannot change
the structure of a component copy` — for the instance and for every board below it. So a nested
component cannot be overridden into the body slot; the body content is a sibling board `dialog-body`
(358 × 136 at `541, 363`) inside the same frame, holding the state's own instances and texts. This is
recorded as the mechanism, not as a workaround to be re-attempted.

**Parity.** All four frames were exported before and after the rewrite and compared at 1440 × 900:
`difference().getbbox() == None` — **0 differing pixels** on each, dialog crop included. The first
attempt differed in 509 pixels because the master and its button boards had `clipContent = false`
while the old clones clipped the 1 px strokes' outer half; with `clipContent = true` the render is
identical. Nothing moved on any of the four screens.

### 12.3 `cmp / empty-state`

Repaired rather than deprecated: three frames already instance it and override both lines, so the
master's copy was the only thing wrong — `No workouts yet` over `Recorded rides will appear here.` is
two different screens' copy in one master. It now reads `Nothing here yet` / `What you add appears
here.`, and carries an optional `action` slot (358 × 18 at `0, 148`, hidden by default, `action-label`
13/600 `#5B8CFF`). `disc-removed` — the 48 × 48 ellipse at `155, 36` — was **deleted**: `remove()`
works on a master's descendant and only hides an instance's. Its first honest use of the slot is
`DSN-06 · No rides match — phone`, where the block now carries `Clear filters` itself and the
standalone 200 × 40 button below it is gone.

### 12.4 `WKT-13`, judged again

Still **`missing`**, and still for a real reason — but the reason changed. The repaired master can
say *"there is nothing here"* once, with one title, one body and one action. `WKT-13` asks for
**actionable errors per rejected file** (`missing target`, `zero-length segment`, malformed or
multiple repeat groups, unreachable FTP reference) **without hiding the rest of the library** — that
is a list keyed by file, drawn *beside* a populated library, not an empty state. So `WKT-13` needs a
**library-error frame**: `02 Choose workout` (and `L01 Workouts` for the laptop) with the library
intact plus one row per rejected file — name, the reason in the athlete's words, and what to do — for
example `Threshold 4×8 — missing target` / `Sprint ladder — zero-length segment`. Building that frame
is the remaining work; the master is no longer the blocker, and `empty-state` is no longer cited as
the reason this row is open.

**Settled on 2026-12-12 — §13.3.** The frame now exists on both clients; the master was never the
question.

### 12.5 `cmp / empty-state` re-verified — 2026-12-12

The last unit of the design shift read the master and all its uses again, because the repair above
was never re-checked after the frames that instance it were extended. The master is unchanged and
correct: four children, `title` 15/600 `Nothing here yet`, `body` 13/400 `What you add appears
here.`, `icon` 24 × 24 at `167, 48`, `action` 358 × 18 at `0, 148` hidden — and **no `disc-removed`**,
so the deletion survived the save.

Three instances, each overriding both lines and leaving the icon and the slot alone:

| Frame | Instance name before | `action` | Strings |
| --- | --- | --- | --- |
| `DSN-06 · No rides match — phone` | `cmp / empty-state` | shown | `No rides match` / `No ride in this range used that template.` / `Clear filters` |
| `DSN-09 · No ride logged — phone` | `cmp / empty-state` | hidden | `No ride logged yet` / `This device has not finished a ride.` |
| `DSN-01 · Pair — nothing found` | `cmp / empty-state` | hidden | `No devices found` / *(body hidden 2026-12-13 — the transport hint is gone)* |

One defect, naming only: the `DSN-01` instance was the one board in the file named without the
`cmp / ` prefix, so every name-based count of the master's uses returned **two** and the inventory's
"three frames instance it" looked wrong on re-reading. It was renamed `cmp / empty-state`; its box is
unchanged (358 × 180 at page `16, 35 328`) and the frame re-exports at 390 × 844, 34,694 bytes.
`DSN-09` also carries `empty-note` — an 11/400 text, 358 × 54 at `16, 45 152`, fine print under the
block that starts `The log starts with the first ride on this device.` — not an instance of this
master, and `DSN-06`'s root `clear` at `1118, 34 420` is the header's `CLEAR` filter reset, not a
second action. Both were checked because their names look related.

No row moves: `WKT-13` is `shown` on the `DSN-12` pair (§13.3) and was never carried by this master.
Two API traps were confirmed while checking, and both had already produced a wrong answer here:
`shape.isComponentInstance` is a **method** (`!!shape.isComponentInstance` is always true — every
shape then "is" an instance) and `shape.component` is a **method** too (`shape.component.name` reads
the function's own name, `bound `). Count component uses with `shape.isComponentInstance()` and
compare `shape.component().id` to the library id, never by shape name.

## 13. `WKT-06` and `WKT-13` closed, `WKT-14`/`WKT-15` dropped — 2026-12-12

One unit over CAP-03, and two of its four rows turned out not to be builds at all.

### 13.1 The unit's premise was stale for two rows

`WKT-14` (import ZWO / ERG / MRC) and `WKT-15` (an in-app editor that writes the native format back)
were **deleted from `docs/requirements.md` on 2026-12-07**, with their stories — CAP-03's note after
`WKT-13` and Q3, re-affirmed, both say so in as many words. The matrix still carried them as
`missing` design gaps, so the overnight brief asked for two frames the spec forbids. Nothing was
built for them. Both rows are now `dropped`, struck through, with the requirement quoted, and
CAP-03's count falls from 29 to **27 active features**. This is the failure mode the "read the row's
evidence before building" rule exists for: the evidence column was right, the *status* was two days
stale.

### 13.2 `WKT-06` was already drawn — only the row was behind

No frame was built for it. `DSN-04 · Detail — repeat 4` (phone) carries the integer control —
`REPEATS`, value `4`, `−`/`+`, `× 10 min work block`, and the term spelled out underneath
(`+1 block = 10 min work + 4 min recovery`) — with the profile redrawn to four blocks and the
estimate rebuilt (`74:00`, `598 kJ`, `requested 74:00 · built 74:00`, `4 blocks fit inside
the 90:00 bound`). (The `load 72` in that list was removed on 2026-12-16 with the load figure — Q18,
`fixes-2026-12-16-load-figure.md`.) `DSN-04 · Detail — duration capped` is the bound case (`max 84:30`,
`Template max 84:30 — 90:00 was refused, not stored`), and `DSN-04 · Detail — laptop` carries the
same control as `REPEATS 3` with `rep-dec`/`rep-inc`. All three were exported again tonight and read
clean; the row moved to **shown** with those frames cited.

### 13.3 `WKT-13` — the library-error frames

**Shipped: a dialog, not a block.** The `WKT-13` row in §2 is the answer — `Could not load 4 files`
over `4 of 8 templates` and one `OK`, with no per-file reason anywhere on either screen, the operator
having dropped that requirement on 2026-12-12 (`docs/requirements.md:278`). What follows is the build
record of the earlier pass that the dialog replaced.

> **The earlier build, superseded the same day.** Two new frames, a `COULD NOT LOAD · 4 FILES` block
> above an untouched, fully visible library, one row per rejected file, each row carrying the file
> name, the reason in the athlete's words, its line and — on the phone — `nothing from this file was
> loaded`. None of it survived: 23 inline nodes per client were removed and replaced by the dialog
> (`fixes-2026-12-12-eight.md` §4). Re-read on the canvas 2026-12-14 the frames carry no `COULD NOT
> LOAD` label, no file name, no reason, no location and no fix line.

| Frame | Position | Size | Content |
|---|---|---|---|
| `DSN-12 · Library error — phone` | `414, 22 348` | 390 × 844 | header `Workouts` / `8 templates` — no error count in it; the 358×194 dialog (`Could not load 4 files` / `4 of 8 templates` / `OK`) over a 0.45 scrim, `YOUR WORKOUTS` + the 30-minute group running off the frame edge. The earlier block build (four 80-high rows, `Fix the file where it sits — the library reloads when it changes.`) was replaced the same day and is recorded, not drawn — see the `WKT-13` row |
| `DSN-12 · Library error — laptop` | `1 488, 23 272` | 1440 × 900 | nav rail with `Workouts` active; the 406×194 dialog over the same scrim, `YOUR WORKOUTS` + the 30 and 60-minute groups. The earlier four 64-high rows and their fix line are gone |

Those are the build-day boxes. Re-measured on the canvas 2026-12-14: the phone frame sits at
`0, 11 504` and the laptop at `438, 2 928`, both at their built size (390 × 844 / 1440 × 900) — the
2026-12-13 re-layout moved them; no copy pass resized them.

> **Dropped requirement, not current copy.** The four sentences below were the block's per-file
> reasons. The operator dropped the per-file reason on 2026-12-12, so neither frame carries a file
> name, a reason, a line or a fix line; the table is the record of the requirement that was
> withdrawn, not copy to apply.

The four reasons are the four failures of §8.2: zero-length segment (`threshold-2x15.yaml`,
`Segment 3 is 0:00 — give it a length, or delete it.`), two repeat groups
(`microbursts-30-30.yaml`, `Two repeat groups — a template may declare only one.`), a missing target
(`over-under-3x12.yaml`, `Segment 3 has no target — set watts or % FTP.`) and an unreachable FTP
reference (`sprint-ladder.yaml`, `Asks for FTP 300 W — the athlete FTP is 225 W. Change the file or
the FTP.`).

Two rules shaped the earlier drawing. **Semantic colour never travels as text tint alone** — the
block carried a 6 px danger dot beside the section label and a 3 px `#FF6B6B` bar down each row, with
every word in `text.primary` / `text.secondary`; the dialog keeps the rule by carrying no
colour-coded text at all. **The library is never hidden** still holds, but **the conclusion the first
pass drew from it was overturned the same day**: *"a block at the top of the library rather than a
sheet or a dialog"* is not the rule. The shipped dialog sits over a 0.45 scrim and, underneath it,
`YOUR WORKOUTS` and all four groups stay in the list — nothing filtered, reordered or trimmed. The
risk the rule names is hiding the library, and a dialog over a scrim does not hide it.

Both frames were exported after their last edit and read clean, no overlap with any other board —
**102 root boards at that 2026-12-12 pass, 0 overlaps**. That count is history, not the page: since
the 2026-12-13 re-layout the page holds **167 roots — 155 boards and 12 section headings**, 0
overlapping board pairs when re-measured pairwise on the canvas 2026-12-14. The `.yaml` names are
illustrative: §8.2 fixes the template *model* and says nothing about an extension, and the folder is
the athlete's.

### 13.4 Two defects found while reading the library

1. **The laptop nav rail showed `History` active on every screen.** `cmp / nav-rail` hard-codes the
   `active-bg` bar at the History slot (local `y 120`) and **no** frame overrode it — ten rail
   instances, all wrong, including `L01 Workouts`, `L07 Settings` and `L08 Devices`. Fixed tonight on
   `L01` and in the new frame (bar at local `y 72`, the Workouts slot, both exported). The other nine
   laptop frames still carry it. The durable fix is a rail master with **no** active bar plus one
   per-frame bar, which is a sweep-sized change: recorded here, not silently half-done.
2. **`L01`'s `New workout` primary led nowhere.** WKT-15 was deleted on 2026-12-07, so the button's
   destination no longer exists in the spec. `action-new` is now `visible = false` on `L01`. SYNC-17's
   structured-workout import is the one feature that could own it, but it names no manual step (the
   import runs behind SYNC-16's `template/library download` switch), so the slot stays hidden.

### 13.5 Counts

Counted from the rows themselves, not from the per-capability lines:
**61 shown · 38 partial · 27 missing · 13 interaction only — 139 active features**, plus 11 `dropped`
rows kept for traceability (2 in CAP-03, 9 in CAP-05). CAP-03 is now 14 shown / 8 partial / 5
interaction / 0 missing.

Several per-capability lines above still carry the numbers of the batch that wrote them and no longer
agree with their own rows (§11.5 quotes 46 / 45 / 37 / 13, which was already stale before tonight).
Recutting them is the `sweep` unit's job; tonight only CAP-03's line was touched, because CAP-03 is
the block that changed.

## 14. CAP-03 and CAP-06 partials closed — 2026-12-12

One unit, two capabilities, twelve `partial` rows. Eight were deltas on frames that already existed;
four were already drawn and only the row was behind. Three of the eight needed a control, the rest
were the words the evidence cell asked for.

### 14.1 CAP-03 — six captions, two controls, one new frame

- **`WKT-07`** — 2026-12-12: the duration became a value instead of a control. `03` shows
  `DURATION · FROM THE REPEAT COUNT` with `requested 60:00 · built 60:00` and no bounds; `L02`'s
  `cmp / stepper` instance was replaced by a `duration-derived` board (640 × 60 at `264, 13 392`) — `PLANNED
  DURATION`, `60 min`, `fixed by the template · not adjustable`; `DSN-04 · Detail — laptop` lost its
  `−`/`+` pair and its `45:00–90:00 · 5-min steps` caption. To give the phone captions room above the
  bar, the spacer between the device list and the controls went from 16 px to 1 px — the only reflow
  in the batch.
- **`WKT-12`** — 2026-12-12, forward only: `L03`'s bar reads Pause · Next — `Previous` and the
  stray `Split` placeholder are deleted, and `Next` sits in the gapless slot at 400,20 with its label
  re-boxed to 144 wide so its ink centres (472.0 on a 472.0 button centre). No `End` sits in that bar
  or any other laptop ride bar (2026-12-12 sweep, `dsn-14-paused.md`). `04`'s three-slot bar became
  the two-slot `bottom-bar-2` (`Next` 132 · `Pause` 200), and the rejected `10 min | Whole ride` window
  control left `L03`'s topbar. `07` stays without a block action on purpose: a free ride has no blocks,
  and `WKT-26` forbids a lap control there. 2026-12-14 (`t_ed117041`): the other five laptop ride bars
  that still read the older label are renamed to `Next` and `DSN-04 · Target in SIM` loses its `Split`
  placeholder (`fixes-2026-12-14-ride-bar-next.md`). 2026-12-14 (`t_e7ed43d7`): the block-action
  label is 15/600 on all nine laptop ride bars — the eight 15/400 copies were raised to the 48-high
  ramp; a sweep of every 48-high button in the file found no 15/400 secondary
  (`fixes-2026-12-14-ride-bar-weight.md`).
- **`LIVE-12` — the phone back control is gone (2026-12-12, late).** Eight ride frames still drew
  `bottom-bar-3`'s three slots: `DSN-02 · Stale — phone workout`, `· Gap token — phone stats`,
  `· Reconnect — phone workout`, `DSN-03 · Notice icon — phone gauge`, `· Notice dialog — phone`,
  `· Recoverable — phone`, `· Resolved — phone`, `· Warm-up — tone and icon`, plus `11 Notice dialog`
  — nine instances. `slot-prev` (`Back`) is hidden on every one (an instance child cannot be removed)
  and the remaining pair re-lays to 132 / 200 at 16 / 174, `slot-next` `left`, `slot-primary`
  `leftright`. Both labels are **18/600**: the masters (`bottom-bar-2`, `bottom-bar-3`) now ship 18/600
  and all 72 phone bar labels follow. `13/600` was never the bar's standard — it is the 40-high
  `button-primary` label (13 at 40, 15 at 48, 18 at 56; the laptop bar's `Pause` is 15/600 at 48) that
  the 56-high slot had inherited. Page roots stay 134, interactions 70, dangling 0.
- **`WKT-17`** — `03`: `ERG remembered from 10 Dec · set in Settings · carried`; `L02`:
  `Remembered: ERG · set 10 Dec in Settings · carried from the last ride`.
- **`WKT-18` / `ACT-02`** — `04` reads `TARGET · ENFORCED IN ERG`, `L03` `TARGET · Z3 · ENFORCED IN
  ERG`, and the new `DSN-04 · Target in SIM — laptop ride` (4 464, 55 400, cloned from `L03`, mode
  switch moved to the SIM segment) reads `TARGET · Z3 · REFERENCE IN SIM` with the queue still
  running.
- **`WKT-19`** — `+15 W · effective FTP 225 W` on `04`, `+3 W · eff FTP 225 W` on `L03`.
- **`WKT-20`** — the Today row on `01` carries a `Start` chip (62×24, brand fill, 296, 1 381); the
  preview behind it has existed since `DSN-04 · Planned — one tap to detail` was drawn, and that
  row's "(WKT-04 missing)" was two batches stale. Tomorrow's row carries no action.

### 14.2 CAP-06 — the DSN-07 batch was never folded back

`SYNC-02`, `SYNC-06`, `SYNC-08`, `SYNC-09` and `SYNC-15` were marked partial or missing although the
2026-12-11 DSN-07 batch had drawn every element the evidence cells name: the `QUEUE` block with its
four states and waits, the `HTTP 429 — backoff 2 h, attempt 4 of 5` audit line, `Retry now` /
`Repair` with the reset-backoff footnote, the rejected-key sheet with `Replace key` and the masked
key, and the `Off · Download · Two-way` control under `ATHLETE VALUES`. They are `shown` now, with
`docs/penpot/dsn-07-sync.md` as the record. Two real deltas were built:

- **`SYNC-01`** — `L11`'s devices line ends `synced 12:04 · remote 8f3c2a1`, the remote ID.
- **`SYNC-04`** — `DSN-07 · Audit log — laptop` gained an eighth row:
  `09:04 · Intervals.icu · Ride upload · Skipped — already at destination, content hash equal
  (r-2418) · skipped`, so detection and the suppressed state are drawn in one place.

### 14.3 Counts and one defect left open

CAP-03 is **22 shown / 0 partial / 5 interaction / 0 missing** of 27, CAP-06 **10 / 0 / 5 missing /
1 interaction** of 16. From the rows: **76 shown · 26 partial · 25 missing · 12 interaction only —
139 active**, plus the 11 `dropped`. §3's CAP-03 and CAP-06 lines were recut; its total and the other
capability lines, §4 and §11.5 still carry the 2026-12-10 figures — the `sweep` unit owns that pass.

**Resolved 2026-12-14 (`t_ed117041`).** The defect recorded here — a phone `Split` control painted
over `04`'s ERG/SIM switch — does not exist in the current file: a sweep of all 167 roots reads 0
`Split` controls (the only `Split` text then left was the interval-list row `Split · manual` /
`Split · from Pixel 8` and the `Foundations` copy, all removed 2026-12-14 in `t_fc55c07f`, §35),
and `04`'s switch is the `cmp · segmented` instance at
`107, 706` 176 × 40, clear of the bar at `756`.

**2026-12-14 (`t_6a7b62ad`).** The same sweep showed that the `LIVE-05` evidence cell stood on a
control that is not in the file: `04` carries `bottom-bar-2` (`Next` 132 · `Pause` 200) and `L03`
`Pause` 168×48 + `Next` 144×48, with 0 `Split` controls and 0 split interactions in all 167 roots.
**The operator's decision the same day withdrew `LIVE-05` entirely:** an athlete can never split a
block; `WKT-12` stands (the only block action is `Next`, the athlete may only set more repeats
before Start, `WKT-06`; a scale change is not a block split, `WKT-29`). The row is `withdrawn`;
the split rows and copy were removed from the design file in `t_fc55c07f` (§35).

## 15. Device trust and cluster semantics — 2026-12-12

One unit, seven `missing` rows in two capabilities, six frames. `PLT-07`, `PLT-08`, `PLT-13` and
`CLU-02` were the reason CAP-07 read 44 % and CAP-08 17 %; `CLU-05`, `CLU-21` and `CLU-22` were the
three `must`-adjacent rows those capabilities hung on. Nothing was marked `shown` on the strength of
a doc: every clause the evidence cells name is text or a control in a frame, exported and read back.

### 15.1 Pairing and trust — four new frames (`DSN-13`)

`DSN-13 · Pair a device — phone` existed as a shell (header, a QR built from 79 block shapes, and no
text at all) from the run that died at 03:31; it now carries the card and the sentences. The other
three are new. `docs/penpot/dsn-13-pairing.md` is the record.

- **`PLT-07`** — QR plus the rolling six-digit code `418 907` on the admitting device, six cells and
  `Pair` on the joining device, `Unpair` per row on the trust list. The 79-block QR is a stand-in for
  the code image, not a scannable symbol; that is a drawing, not a behaviour.
- **`PLT-08`** — `PAIRED DEVICES` / `REFUSED` / `WHAT TRUST MEANS`; the frame says the store and the
  sync channel are closed to an unpaired device and that there is no password to lose.
- **`PLT-13`** — the refusal is the phone's dialog over the code screen: `Cannot join — data version`,
  `This device runs data version 4; LP-XPS 15 reads 3 and will not merge it. Neither is changed.`
- **`CLU-02`** — the code, the 120 s window, `Five wrong attempts cancel the code.`, `Both devices pin
  each other's key.`, the reason per refusal and the 2 s removal sentence.
- **`CLU-22`** — the trust scope is the list itself: `Replication runs between paired devices only …`
  and `The removed device keeps the copy it already holds — removing trust is not a remote wipe.`

### 15.2 Cluster semantics — two new frames (`DSN-10`)

- **`CLU-05`** — `DSN-10 · No eligible Main — laptop ride`: the `warning` standing state in the
  reserved rail (`No eligible Main` / `All links at reach 1 — Mirrored, recording, still owning their
  peripherals.`), `Main · no write` in the topbar, `TARGET · Z3 · NOT ENFORCED` and the ride still
  counting. The peripheral clause rides on the reconverged table: `HR strap · Polar H10 · ●○○` holds
  an ordinary lease.
- **`CLU-21`** — `DSN-10 · Cluster — reconverged — laptop`: the replacement is named in the header
  (`FTP 292 W replaced 285 W from Pixel 8`), all three replication rows are `0 changes · current`, and
  the line under the table names append-only, tombstones, the HLC stamp and the tie-break.

### 15.3 Counts

CAP-07 is **14 shown / 6 partial / 2 missing / 3 interaction** of 25, CAP-08 **8 / 14 / 1 / 0** of 23 —
both recut here, in §2's section lines and in §3. From the rows: **83 shown · 26 partial · 18 missing
· 12 interaction only — 139 active**, plus the 11 `dropped`. §3's total row, §4 and §11.5 still carried
the 2026-12-10 figures when this section was written, and the heading's 141 was the OpenProject count,
not the row count; the `sweep` unit (§18) has since recut all three to the 139-row base.

### 15.4 Defect fixed and defects left open

Fixed: `DSN-10 · Cluster — phone`'s header was a 24 px title over a 13 px subtitle at +46 and the two
collided in ink; the instance is 20/600 at +23 and 12/400 at +50.

Left open, recorded rather than hidden:

1. **`DSN-13 · Trusted devices` has no entry point.** `09 Settings` and `L07 Settings` carry a
   `Cluster` row but no `Trusted devices` row, so the trust list is drawn and unreachable — the same
   gap `DSN-10` records for its own screen.
2. **`CLU-05`'s no-eligible-Main state has no phone twin.** `DSN-10 · Cluster — phone` shows the
   failover condition only; the phone's rail has no `No eligible Main` variant.
3. **`Q17` (pairing on an untrusted LAN) is open** in the requirements, so the frames draw option (a)
   only — the code, no physical confirmation. If the operator chooses (b) the joining screen gains a
   step and nothing else moves.
4. **`CLU-06` stays `partial`**: the reconverged frame repeats `Quorum 2 of 3` but still draws no
   `no quorum` state and no arithmetic.

## 16. The exported file and the standalone device — 2026-12-12

One unit (`partials-cap04-cap07`), five rows in two capabilities, one new board and two text lines in
existing frames. Every clause was drawn first and read back from an export; two of the five rows
turned out to be stale rather than missing, and that is recorded as such below.

### 16.1 `DSN-11 · File — laptop` — the file's content contract

Board at `5 952, 48 700`, 1440 × 900, in the fifth column of the `DSN-11` laptop row (the row's fourth
frame ends at 5 904, so 48 px stand between them). Page extent is unchanged at `7 926 × 59 300`, the
pairwise bounding-box check over all **109** root boards returns **0 overlaps**, and no frame moved.

It is a **contract sheet, not a screen**. `dsn-11-export.md` §8 says "No new screen" for export, so the
header's `back` and `menu-slot` are hidden, the title sits at 264 (the 264-when-back-hidden rule) and
the `nav-rail` is hidden: what is left is the app's type on a blank page, not a surface with a route.

Nothing on it is hand-drawn. Nine `cmp / pref-row-wide` instances (label 15/600; value 13/400,
left-aligned from `x = 644`, 772 wide), three `cmp / section-label` instances, three texts cloned from
`L04`'s `ss-note` (so the type is the file's own), and the header instance's two text overrides. Only
`y`, the two strings and the value's box were set per instance; no master was edited.

| Section | Rows |
| --- | --- |
| `RECORD` | `SAMPLES` 2,997 · 1 Hz · no resampling · `STREAM` power, cadence, heart rate per source, timestamps kept · `SERIES` one resolved source per metric, both raw sources stay in the log · `GAPS` two, as recorded events · `SOURCE CHANGE` 09:04 · Assioma → Kickr V5 · event + developer field |
| `LAPS AND TARGETS` | `LAPS` 6 · target power per block · 200 / 210 / 225 W · `THRESHOLD POWER` FIT `threshold_power` 225 W · HR max 185 · this ride's own |
| `ROUND TRIP` | `VALIDATOR` 2,997 samples · start, duration, avg power within 0.1 % · `TCX · CSV` same timestamps and values as the FIT |

Two captions carry the stance (`FIT is an export only …` / `No NP, IF or TSS is computed here …`) and
the footer names the route: `Written from the ride detail · the only export entry in the app · 412 KB on
disk, nothing else leaves.` The file name, size and sample count are the ones `DSN-11 · Exported —
laptop` already writes (`412 KB · 2,997 samples`), so the two frames cannot drift apart.

### 16.2 The three rows the sheet closes

- **`DATA-05`** — the four clauses its evidence cell named as missing are now text on a frame: laps with
  target power, the gaps as events, the source-change event plus developer field, and the validator
  round trip. The `Missing:` sentence was deleted from the row.
- **`DATA-14`** — the stored 1 Hz stream has a surface: the sample count and rate, the three channels
  per source, the gap marks, the FTP and HR in force, and the sentence that says no NP, IF or TSS is
  computed here.
- **`ANA-10`** — not on the sheet: `L11 Summary details` gained a line under the snapshot at `264, 728`,
  `Zones are computed from this snapshot, not from today's FTP — a later FTP change cannot
  rewrite a finished ride.` (The line read `Zones and load are computed …` until 2026-12-16, when
  `load` left it with the figure — Q18, `fixes-2026-12-16-load-figure.md`.) A first attempt put that line on `L04` at `280, 340` and it landed on the
  seven-segment zone bar; the export caught it, the line was removed and re-placed. That is the second
  time this unit's own export, not the read-back, was what found the collision.

### 16.3 Two rows that were stale, not missing

- **`PLT-12`** — the capability matrix it asks for has been drawn since the DSN-09 batch: on `DSN-09 ·
  Diagnostics — laptop` the `CAPABILITIES` block is four `cmp / cap-row-wide` rows at 548 / 604 / 660 /
  716 (`Bluetooth LE — Available`, `ANT+ — Not on this device`, `Background recording — Allowed`,
  `Notifications — Granted`), and on `- phone` the same four with sub-lines at 348 / 414 / 478 / 542 and
  the closing note `Capabilities are what this device reports now. Setup asks for the permission; this
  screen states the result.` The row was marked `partial` without the block being read; it is `shown`
  now with the block as its evidence.
- **`PLT-06`** — `DSN-13 · Trusted devices — laptop` gained a fifth statement in `WHAT TRUST MEANS` at
  `y 622`: `Replication copies the whole store, not a subset — rides, settings, athlete values,
  templates, plans. Once converged, any one device runs alone.` It sits on the block's 30 px pitch
  (472 / 502 / 532 / 562 / 592 / 622); the first placement at 618 broke the pitch and was moved. Placed
  here rather than on `DSN-10`: that frame's `REPLICATION` block ends at 874 in a 900 high board and has
  no line's room, while the trust list is where the peer set is defined.

### 16.4 Counts

CAP-04 is **9 shown / 2 partial / 3 missing / 1 interaction** of 15, CAP-07 **16 shown / 4 partial / 2
missing / 3 interaction** of 25; both recut in §2 and in §3, whose total row moved `59 / 38` → `64 / 33`
on the same 141 base. From the rows: **88 shown · 21 partial · 18 missing · 12 interaction only — 139
active**, plus the 11 `dropped`. §4 and §11.5 still carry the 2026-12-10 figures; the `sweep` unit owns
that pass.

### 16.5 Open, recorded rather than hidden

1. **`PLT-05`** was open here and is closed in §20. The queue stated what waits; what it lacked was
   the ride's own state. §20 gives it the operator's pair — `local only` on the ride no peer holds,
   `pending` for the changes that have not converged — as a word on the row, not a layout change.
2. **`PLT-03`** — the read-only **ride** screen it owed exists since §17.2 (`DSN-10 · Cluster —
   read-only ride — laptop ride`) and the parity contract itself was drawn in §19. **`PLT-04`** still had no
   second layout; §20 closes it as withdrawn — one layout, none to be built. **`PLT-14`** is not token-verifiable from text.
3. **`DATA-03`** (filter/sort, workout column, row reopens the ride) and **`DATA-08`** (the rename and
   annotation fields) stay `partial`; both are surfaces of their own, not lines.
4. **`PLT-06`'s sentence is laptop-only.** The phone has no trust-list frame (`15.4.1`), so the phone
   states the replica through `DSN-10 · Cluster — phone`'s `REPLICATION` rows alone.
5. **`DSN-10 · Cluster — laptop`'s header subtitle** was `visible = false` with the builder's
   placeholder `Subtitle`; the text was replaced with `3 members · one Main · quorum 2 of 3` and left
   hidden, because the four state variants each announce their own state. **Now shown** (§17.3): it
   carries `CLU-01`'s discovery sentence instead, since the row's last gap *was* that sentence.

## 17. CAP-08 partials, first half — 2026-12-12

The unit was the first half of CAP-08's fourteen `partial` rows. Three of them named exactly one missing
element in the evidence cell, two named a missing state; all five are closed here, and two more (the
notice set and the replicated-field list) moved without closing. Nothing was hand-drawn: both new states
are clones of frames that already carried the anatomy, and every new line is a text on an existing
column.

### 17.1 One new settings state — `no quorum`

`DSN-10 · Cluster — no quorum — laptop` (1 488, 58 400, cloned from the failover frame) is the state
`CLU-06` named as absent. Cloning the failover frame rather than the steady one is deliberate: it already
carries a `cmp / notice-row` at 264,80 and its three tables already tell a loss story, so the state
needed no layout invention — the replica table (label, rule, five caption texts, three rows) was the only
thing removed, and its 224 px are the `WRITES — blocked` block.

What it says: chip `no quorum 1 of 3` in danger (`#FF6B6B`), the Main's `STATE` reads `no quorum`, both
peers read `lost`, leases are `halted` / `0.0 s left`, the notice is `warning` (`No quorum · trainer no
longer controlled`), and four lines carry the arithmetic, the scope, the event and the recovery:
`Quorum is 2 of 3 — floor(N/2)+1 · at two devices it is Main + Mirror, and only the Main holds it` /
`No peripheral write, no lease grant, no election and no role change without a quorum` /
`Every controller stopped writing 0.14 s after the loss · the trainer is nobody's to control` /
`Each device records on with the same plan and ride ID · control resumes when quorum returns, no click`.

The frame has no `REPLICATION` table on purpose: nothing converges without quorum, and the `CLU-23`
evidence lives on the frames that still have peers to converge with.

### 17.2 One new ride state — the mirror renders the workout

`DSN-10 · Cluster — read-only ride — laptop ride` (5 952, 58 400) is cloned from `DSN-10 · No eligible
Main — laptop ride`, i.e. the ride layout that already has the reserved rail. `CLU-10`'s two absences are
answered by one screen: the layout itself renders with the controls inert (`Pause · controller only`
and `Next` in `#6b7686` on `#1b222c`; no `End` — removed from the 19 laptop ride bars on 2026-12-12,
`dsn-14-paused.md`; ERG | SIM dimmed) and a session action is shown arriving —
the rail reads `Controlled by Pixel 8 · phone` / `pause, Next and target arrive within 1 s · last: Next
→ interval 6, 0.4 s ago`, with a `2 queued` badge beside it, and the interval list carries the planned
queue (`SWEET SPOT` 203 W · 90 % FTP 10:00, `7 Cool-down` 113 W 4:00); its `Split · from Pixel 8` row
was removed 2026-12-14 (`t_fc55c07f`, §35). The topbar slot reads `Mirrored · Pixel 8 controls`.

### 17.3 Three rows closed by lines and cells

- **`CLU-01`** — peer IDs inside the `DEVICE` cell (`· id 8f3c`, `a41f`, `b07d`) on the laptop and the
  phone twin, plus a header subtitle that states the discovery path, its independence from the server and
  its expiry: `on WLAN via mDNS · no server, no internet · a peer leaves the list 3 s after it stops
  advertising`. This subtitle had been left hidden on purpose (§16.5.5) and is now shown, because the
  row's remaining gap *was* the discovery sentence. On 2026-12-15 the phone subtitle was shortened to
  `on WLAN via mDNS · no server, no internet` to fit the 176 px Compact header (`t_47a4b460`,
  `fixes-2026-12-15-dsn10-phone-subtitle.md`); the expiry clause is no longer drawn.
- **`CLU-04`** — the `LEASES` section line states the inputs and the cadence (`score every 2 s from RSSI,
  RTT p95, loss, reconnects`) and the score's anchor is the RSSI beside it (`●●● · −52 dBm`, `●●○ · −66
  dBm`, nothing on the lost meter). The 2 s step change is the reconverged frame's `●●○ → ●○○`.
- **`CLU-11`** — the failover header carries the loss rule (`heartbeat 500 ms · lost after 3 missed
  beats`) and the demotion (`Pixel 8 demoted to Mirrored in 0.18 s · no election for 30 s`); the notice
  cause carries the continuity (`same plan, 37:30 elapsed, ride 8f3c2a1b — never restarted`).

### 17.4 Counts

CAP-08 is **13 shown / 9 partial / 1 missing / 0 interaction** of 23 — recut in §2 and §3, whose total
row moved `64 / 33` → `69 / 28` on the same 141 base (49 %). From the rows: **93 shown · 16 partial · 18
missing · 12 interaction only — 139 active**, plus the 11 `dropped`. The page holds **110 content boards
plus `COMPONENTS`** = 111 root children, extent 10 526 × 59 300, 0 overlaps, every touched frame exported
and read back.

### 17.5 Open, recorded rather than hidden

1. **`CLU-12` is still partial, and its real gap is the rail.** Quorum loss now has a notice and the
   ride's rail shows the queue badge, but `DSN-10`'s settings layout has no chart panel, so §9.6 defines
   no rail for it and every cluster notice sits in the content column at 264,80 — the compromise §15
   already recorded. Restoration, a link-score step change, a controller change, a lost peripheral, a
   peripheral conflict and a pending pairing request still have no notice. Closing it needs either a rail
   on a settings surface or a ride-side twin of the cluster notice — a layout decision.
2. **`CLU-08` needs a proposal surface.** The replicated field classes are now named on the `REPLICATION`
   line; a Mirrored member's edit *proposed to the Main* still has nowhere to happen.
3. **The `no quorum` state has no phone twin**, and its replica table was removed rather than emptied —
   per-peer `silent` rows during a quorum loss would be a new section, not a text edit.
4. **`PLT-03`** — the read-only ride screen it owed exists (§17.2) and the parity contract (same ride
   ID, timestamps, sample values, interval boundaries, summary metrics and sync state within the §6
   tolerances) was drawn in §19.

## 18. Sweep and closing summary — 2026-12-12

The last unit of the overnight batch. It changes no frame's layout; it recounts the document from
its own rows, fixes the figures and verdicts that had drifted, promotes the one repetition the batch
left hand-drawn, and states where the design stands.

### 18.1 The count had drifted — 141 was arithmetic, not rows

§3's total row read `141 · 74 · 23 · 31 · 13 · 9` and every capability header above it had been
recut since. Counting the rows in §2 — the only place a status actually lives — gives:

| | shown | partial | missing | interaction only | dropped | active |
|---|---:|---:|---:|---:|---:|---:|
| CAP-01 | 12 | 0 | 4 | 1 | 0 | 17 |
| CAP-02 | 12 | 0 | 3 | 1 | 0 | 16 |
| CAP-03 | 21 | 0 | 1 | 5 | 2 | 27 |
| CAP-04 | 9 | 2 | 3 | 1 | 0 | 15 |
| CAP-05 | 0 | 0 | 0 | 0 | 9 | 0 |
| CAP-06 | 10 | 0 | 5 | 1 | 0 | 16 |
| CAP-07 | 16 | 4 | 2 | 3 | 0 | 25 |
| CAP-08 | 18 | 4 | 1 | 0 | 0 | 23 |
| **Total** | **98** | **10** | **19** | **12** | **11** | **139** |

The 141 came from a per-capability sum that still contained `WKT-14` and `WKT-15`, deleted from
`docs/requirements.md` on 2026-12-07. **139 is the base**: 138 requirement rows plus `PLT-23`, which
is the matrix's key for `TV-10` (renumbered 2026-12-07, §9). Checked the other way: every one of the
138 requirement rows has a matrix row, and the matrix's extra rows are the nine dropped `ANA-01…09`,
the two dropped `WKT` rows and that `PLT-23` alias.

Three figures were wrong for that reason and are corrected here: §3's total row (`141 / 74 / 23 /
31 / 13 / 9`, 52 %) is now `139 / 97 / 11 / 19 / 12 / 11`, **70 %**; §2's CAP-08 header still read
`13 shown, 9 partial` from before the two CAP-08 halves and now reads `18 / 4 / 1 / 0`; and §2's
CAP-03 header read `22 shown, 0 missing`, which no row supported — it is `21 shown, 1 missing`.

**`WKT-28` changed vocabulary, not status.** It was the only withdrawn row marked `dropped`, while
`DEV-09`, `LIVE-08` and `LIVE-09` are marked `missing` for the reason stated in §3 ("the vocabulary
has no value for nothing owed"). One convention, four rows: `WKT-28` is now `missing` with the same
note, which is what makes CAP-03's 27 add up.

### 18.2 §4 was a list of closed rows

The ten "features whose absence hurts most" were, by the sweep, nine `shown` rows and one `partial`
(`DATA-05`): `PLT-07`, `PLT-08`, `PLT-13`, `CLU-02`, `CLU-05`, `CLU-21`, `CLU-22`, `WKT-06` and
`DATA-07` have all been drawn since §15 and §16. §4 is rewritten from the open set: five unmet
`must`s (`PLT-04` second layout, `LIVE-02` window geometry, `DATA-03` history query, `PLT-03` parity
contract, `PLT-05` the local-only ride) and five `should`s (`CLU-12`, `DATA-08`, `LIVE-07`, `SYNC-11`,
`SYNC-12`). §20 then withdrew `PLT-04` and closed `PLT-05`, leaving `LIVE-02` and `DATA-03` as the
two open `must`s and six `should`s. The weakest-coverage table is re-ranked the same way — CAP-06 first on volume (5 missing,
all `should`/`could`), CAP-08 last (1 missing, out of scope) — and the two 2026-12-10 first places
(CAP-04 at 5/15, CAP-06 at 7/16) are marked as superseded rather than deleted.

Of the 19 `missing` rows, 12 owe no surface (four withdrawn, six internal, one architectural, one
out of scope): **7 are design gaps** on a screen that should exist. With the 11 `partial`s that is
18 open rows in total, and every one names its missing element in its own evidence cell.

### 18.3 One master promoted — `cmp / statement-block`

The batch left three frames carrying the same anatomy drawn by hand: a section label, a 1152 px rule
and four or five statement lines. Per the operator's rule that a third hand-drawing becomes a
component, `cmp / statement-block` now exists — 1152 × 200 at page `-1342, 3016` inside `COMPONENTS`,
six 1128-wide line slots at a 26 px pitch (lines 5 and 6 hidden in the master), a 400-wide label slot
and the rule, all 13/400 `#A7B1C0` on 12/600 for the label, over the frame's own `#2A3340` rule.

| Frame | Block at | Label | Lines |
|---|---|---|---|
| `DSN-10 · Cluster — no quorum — laptop` | 264, 660 | `WRITES — blocked` | 4 |
| `DSN-10 · Cluster — proposal — laptop` | 264, 600 | `PROPOSAL — a Mirrored edit waits for the Main` | 5 |
| `DSN-10 · Cluster — claim conflict — laptop` | 264, 650 | `CONFLICT — two claims, one peripheral` | 5 |

Each frame's own label, rule and lines were removed after the instance took their `characters`, so
every string is the original object's text, not a retyped one; the ink widths read back identical
(496/461/465/556 px on the no-quorum frame, 366…503 on the proposal, 490…561 on the conflict).
One deliberate normalisation: the no-quorum block had its own 28 px pitch and 16-high line boxes,
the other two 26 px and 20-high. The master carries one pitch, so those four lines moved 6, 4, 2 and
0 px down; the last line still ends at 804 of 900. Exported and read back on all three frames.

### 18.4 The page, read once more

- 113 root children = `COMPONENTS` + **112 content boards**; **52 library entries**; `COMPONENTS`
  has 61 children. Extent 10 368 × 59 300. **0 root-level overlaps.**
- `cmp / statement-block`: 3 instances, all three in the frames above, none nested. No stray 1×1
  shape at the origin.
- Every frame touched by the batch was exported at least once and read back; the exports in §17 and
  this section are the only evidence used for a pixel claim.

### 18.5 Where it stands

139 active rows: **97 shown, 11 partial, 19 missing, 12 interaction only**. The critical path the
product is judged on — pair two devices, start a ride, ride it, understand it, trust the record — is
drawn end to end on both clients, including the cluster's failure states. What is left is not a hole
in the flow but a second pass over its depth: the rolling window on the live graph, the history as a
query rather than a list, the parity contract stated on a read-only ride, and the tail of sync
destinations. Five `must` rows and five `should`s name the work (§4); each carries the element it
needs in its evidence cell.

§19 then drew the parity contract: the live figures are **98 shown / 10 partial / 19 missing / 12
interaction (71 %)**, four `must` rows remain, and the numbers above stay as the sweep's snapshot.
§20 took the base to **138 active: 99 shown / 8 partial / 19 missing / 12 interaction (72 %)**, with
`PLT-04` withdrawn and `PLT-05` drawn, leaving two open `must`s in §4.

What is deliberately not solved here: `CLU-12`'s rail is a layout decision (a settings surface has
no chart panel), `PLT-14` cannot be settled by reading text, `DATA-08`'s rename and annotate surfaces
are two new dialogs, and `SYNC-17`/`DEV-03` are `could` rows — whether v0.4 needs the import is Q2's
answer, not a coverage note.

## 19. The parity contract — 2026-12-12

`PLT-03` was the last open `must` on the trust path: `DSN-10 · Cluster — read-only ride — laptop ride`
had rendered a read-only live ride since §17.2, but nothing stated that the two clients hold **one
record**. The unit adds one contract sheet, one line on the ride screen, and no new master.

### 19.1 `DSN-10 · Parity — laptop` (0, 59 300 · 1440 × 760)

A sheet, not a screen. It was cloned from `DSN-10 · Cluster — read-only — laptop` for its fill and
header, keeps `cmp / screen-header` (title `Parity`, subtitle `one record, five classes — written once
by the Main, read by every member`), hides `cmp / nav-rail`, and the other 37 children were removed —
no settings row survives. Three `cmp / statement-block` instances carry the contract, each resized to
its line count (`50 + 26 k` over six slots, `line-5` hidden everywhere):

| Block at | Label | Lines |
| --- | --- | --- |
| 264, 88 · h 180 | `WHAT MUST AGREE` | 5 — ride ID, timestamps, sample values, interval boundaries, summary metrics |
| 264, 300 · h 180 | `WHERE IT IS CHECKED` | 5 — on join, on every batch, after a peer that was silent returns, on the ride screen, on export |
| 264, 512 · h 154 | `WHEN A MEMBER DISAGREES` | 4 — stale rendering, last complete record, resync not merge, one record |

The copy names values, not concepts: `8f3c2a1b` is the ride the cluster frames ride, `10:42:07.318`
the stamp the reconverged frame quotes, `206 W` the field the mirrored ride shows. Ink widths run
513–691 px of 1128 and every line reads back single-height (16 px), so nothing wraps. A `parity-caption`
text at 264, 686 closes the sheet: *parity is a property of the record, not of the screen*.

**Placement.** The `y 58 400` row has no free column (seven 1440-wide boards, `x 0…10 368`), and the
`y 47 600` row is full too — `DSN-10 · Take over — confirm — laptop` sits at `4 464, 47 600` and was
only found by the overlap test, not by the name filter. The sheet therefore opens a new row at
`y 59 300`; the page extent grows to **10 368 × 60 060**.

### 19.2 One line on the read-only ride

`DSN-10 · Cluster — read-only ride — laptop ride` gains `parity-line` at 424, 792 (984 × 14, 11/400
`#A7B1C0`): `Ride 8f3c2a1b · these five numbers, the 1 s samples and every interval boundary are the
Main's record — identical on all 3 members`. It sits in the 24 px gap between the `session` band (ends
788) and the bottom bar's top rule (812) — under the five summary cells it is about, so the claim is
attached to the numbers, not to a caption block. Nothing else moved; the export reads back unchanged
outside that band.

### 19.3 Counts

- `PLT-03` `partial` → `shown`. CAP-07 16/4/2/3 → **17/3/2/3 of 25** (68 % shown, 84 % evidenced).
- Rows: 97 shown / 11 partial → **98 / 10**; total **98 / 10 / 19 / 12 = 139 (71 %)**. §3, §4 and the
  weakest-coverage table are recut from the rows; §18.2 and §18.5 keep 97/11 as the sweep's snapshot.
- Page: **114 root children = COMPONENTS + 113 boards**; extent 10 368 × 60 060; 0 overlaps with any
  board; no stray origin shape. `cmp / statement-block` now carries six instances (three cluster
  blocks + three here); no master was added and nothing was hand-drawn twice.

### 19.4 Open

- The sheet has no entry row. Like `DSN-11 · File — laptop` it is reached from the family it explains,
  not from Settings; a `Parity` row on the cluster screen has no slot left (the `Re-claim` action row
  occupies 834).
- `PLT-04` (second layout), `PLT-05` (the local-only ride), `PLT-14` (token check) and `DATA-03` (history
  as a query) stayed `partial` here; §20 then withdrew `PLT-04` and closed `PLT-05`, so `PLT-14` and
  `DATA-03` are the two that remain open. `PLT-03` left §4 and `CLU-15` entered at rank 10.
- §1's 24-frame list and §5's element list are still the 2026-12-07 read (stated there); the parity
  sheet is the one frame added to §1's table.

## 20. "There is no offline" and PLT-04 closed — 2026-12-12

Two operator decisions of the same day, one on vocabulary and one on scope. Nothing moved: every
edit below is a text's `characters`, and each touched frame was exported and read back.

### 20.1 The vocabulary

> "Also erstmal ist 'offline' die falsche Terminologie. Das System funktioniert peer2peer. Da gibt es
> kein Online oder Offline. Local only oder pending per Icon ist genug."

The product has no server to be online to, so four words replace the old axis, each with its icon:
a ride is **`local only`** while it exists on this device alone and **`pending`** while its changes
have not reached the peers; a peer that has not reported is **`silent`**, or **`lost`** once the
heartbeat rule has called it. "Offline", "online", "no connection" and "reconnect to the server"
are gone from the frames, the requirements and the design docs.

**Inventory, before the edit.** A full walk of the 115 roots found **24** text shapes matching
`offline|online|no connection|no network|reconnect|connection lost`. Two of them were real `offline`
states (the Pixel 8 replica/member row on `DSN-10 · Cluster — failover — laptop` and `- phone`), six
were the same "fully usable offline" note, three were sentences that implied a network (the
`DSN-07` queue body, its retry row and the parity line), and thirteen were **device** reconnections —
the BLE link to a trainer or strap, a real thing the product shows and one the operator's rule does
not touch. Those thirteen stay (`DSN-02 · Reconnect`, `DSN-02 · Reconnected`, `DSN-02 · Gap token`,
the three `DSN-01` device rows, four `DSN-09` log lines).

### 20.2 What changed on the canvas

| Frame | Layer | Was | Now |
|---|---|---|---|
| `DSN-10 · Cluster — failover — laptop` | `state` (Pixel 8, REPLICATION) | `offline` | `silent` |
| `DSN-10 · Cluster — phone` | `state` (Pixel 8, MEMBERS) | `offline` | `silent` |
| `12 Sync` | `note` | Turning all four off keeps the app fully usable offline. | Turning all four off keeps the app fully usable: every ride stays local only. |
| `L10 Sync` | `offline-note` → `local-note` | same sentence | same new sentence |
| `DSN-07 · Conflict — phone` | `note` | same sentence | same new sentence |
| `DSN-07 · Upload failed — retry and repair — phone` | `note` | same sentence | same new sentence |
| `DSN-07 · Disconnect — queue — phone` | `note` | same sentence | same new sentence |
| `DSN-07 · Credential rejected — phone` | `note` | same sentence | same new sentence |
| `DSN-07 · Disconnect — queue — phone` | `body` | 2 rides are not uploaded yet. They stay on this device and sync after you connect again. Nothing is deleted. | 2 rides are not uploaded yet. They stay on this device as local only and upload when the queue runs again. Nothing is deleted. |
| `DSN-07 · Disconnect — queue — phone` | `row-label-3` | `Retry after reconnect` | `Retry pending automatically` |
| `DSN-10 · Parity — laptop` | `line-2` | After a reconnection — the pending log is replayed, then both sides recompute the summary from the same samples. | After a peer that was silent returns — the pending log is replayed, then both sides recompute the summary from the same samples. |

Eleven text strings in nine frames, plus one layer renamed. Boxes, positions, type sizes and the
state icons are unchanged: the `silent` cell keeps its dot and its danger tone, the note still wraps
to two lines in its 358 × 36 and 900 × 36 boxes, the `body` still takes three lines in 326 × 52, and
`line-2` still sets on one line in 1128 × 20. What a device does stays as it was — a trainer that
drops is still `Reconnecting · attempt 2 of 5`, because that is a radio, not a server.

### 20.3 What changed in the documents

- **`requirements.md`** — PLT-05 rewritten to a ride that never needs a connection (`local only` on
  the device, `pending` to the peers, no feature but convergence waiting); SYNC-01 `when the
  destination is reachable`; SYNC-02 `a ride that has not reached its destination stays queued`;
  PLT-17 and NFR-32 `30 days without another device`, no server in the acceptance or the method;
  CLU-03's role enum `offline` → `lost` plus the reporting state `current`/`silent`/`lost`; CLU-21
  `Converge when peers return, pending changes included`; LIVE-07 `on the ride screen`; TV-08/TV-09
  `the Main goes silent` / `rejoin`; NFR-13 `Local operation`; WKT-23 `complete from the local
  record`; §8.1 rewritten as one layout per client (phone gauge, laptop graph) instead of two modes.
  §3's counts: CAP-07 23 features, 147 active of 151 rows, 97 `must`.
- **`roadmap.md`, `story-hierarchy.md`, `style-guide.md`** — the offline-ride claim, "riding
  offline", the queued "offline ride" and the converging "offline changes" now read `local only`,
  `pending` and "a returning peer"; the `chip-status` example is `Synced, Pending, Ready`.
- **`docs/openproject/work-packages.csv`** — the ten feature rows whose text changed were re-read
  from OpenProject after the update, so the CSV stays a mirror rather than a second draft.
- **`market-analysis.md`** keeps its six "offline" mentions: they describe **competitors**
  (icTrainer's offline operation, the field's offline-first framing), not this product, and rewriting
  them would falsify the research.

### 20.4 PLT-04 closed

> "Es gibt keine andere Ansicht. Schließen."

One layout, the workout layout; a second analysis view does not exist and will not be built. The
row stays in `requirements.md` and in §2 as `withdrawn` — history, not a gap:

| Where | Now |
|---|---|
| `requirements.md` PLT-04 | `withdrawn`, "Withdrawn 2026-12-12: one layout; no second analysis view." |
| §2 CAP-07 | `PLT-04` **withdrawn**, dropped from every count and from §4 |
| OpenProject `417` | subject and description carry the `Withdrawn (2026-12-12):` line, a comment records the decision, status stays `New` |
| Stories `638` (S1) and `642` (S2) | prefixed `Withdrawn (2026-12-12): parent PLT-04 is withdrawn`; 2 stories and 6 points leave the totals |
| `roadmap.md` | v0.2 drops the second layout and its AC clause: 8 features |

### 20.5 Counts after the pass

| | shown | partial | missing | interaction | active |
|---|---:|---:|---:|---:|---:|
| CAP-07 | 18 | 1 | 2 | 3 | 24 |
| **all eight** | **99** | **8** | **19** | **12** | **138** |

**99 / 8 / 19 / 12 = 138 (72 %)**, 11 dropped, 5 withdrawn. The 19 `missing` rows still split 7
design gaps and 12 that owe no surface, so the design-gap number does not move. `PLT-05` moves
`partial → shown` — `13` states `local only` per ride and `DSN-07` states what happens to a ride
that is not uploaded — and §4 is now **eight** rows: `LIVE-02`, `DATA-03`, `CLU-12`, `DATA-08`,
`LIVE-07`, `SYNC-11`, `SYNC-12`, `CLU-15`, with two open `must`s.

### 20.6 Verification

Every one of the nine frames was exported after the edit and read back: `12 Sync`, `L10 Sync`,
`DSN-07 · Conflict`, `- Upload failed`, `- Disconnect — queue`, `- Credential rejected`,
`DSN-10 · Cluster — failover — laptop`, `- phone`, `DSN-10 · Parity — laptop`. The state reads at a
glance in each — a dot and one word on the cluster rows, the word `local only` inside the sentence
on the sync screens — and nothing else in the frame moved. No other frame was touched.

## 21. Scope cut and the read-only pre-ride check — 2026-12-12

Operator decisions applied to the matrix, `requirements.md`, the canvas and the work packages in one
pass: six rows re-cut, two moved to the backlog, and the pre-ride values made non-editable on both
clients — a half the fourth pass withdrew the same day (the phone `03` stays read-only, the laptop
`L02` returns to three steppers that write the stored settings; §22.2).

### 21.1 Withdrawals

| Row | Was | Why |
|---|---|---|
| `SYNC-14` | missing | Garmin workout push — never drawn; the direction was already reversed to import, and the second destination's push is not in scope. |
| `CLU-14` | missing | Session across networks — never a topic; no relay and no server (Q1). |
| `LIVE-07` | missing | Metric picker — one ride layout with fixed metrics; nothing to choose. |
| `PLT-24` | shown | The phone mechanism was withdrawn: `03` keeps the three values read-only with no `−`/`+`. `L02` was restored to three steppers the same day — one stored value behind both, no Settings path on either screen (`PLT-15`, §22.2). |

All four keep their rows and history in §2 and `requirements.md` with the status `withdrawn`, and
are excluded from every total and from §4.

### 21.2 Backlog

`DEV-03` (ANT+) and `DEV-12` (vendor services) move from `missing` to `backlog`: still active
features inside the 134, counted as neither `shown` nor a design gap. §3 carries the new column.

### 21.3 The pre-ride rule — third pass, superseded

The third pass made both pre-ride screens read-only and gave each value its own Settings path
(`Settings ›` on the phone, `Set in Settings ›` on the laptop). **That reading was withdrawn the
same day.** The fourth pass of 2026-12-12 (`requirements.md`, `PLT-15` and `PLT-24`) keeps the
phone check `03` read-only with no `−`/`+`, makes the laptop check `L02` adjustable by three
`stepper` instances that write the stored settings, and gives neither screen a Settings link or a
hint at the values: one stored value behind both. The canvas followed in the same pass — §22.2
records the three `L02` steppers restored as real component instances and the copy deleted (three
`Settings ›` links on `03`, three `Set in Settings ›` links on `L02`, and the two "remembered"
hints).

| Frame | Box | Value | Third pass | Live rule (fourth pass) |
|---|---|---|---|---|
| `03` | 358 × 56 at `16,3677` | `225 W` | read-only, `Settings ›` | read-only, no path |
| `03` | 358 × 56 at `16,3749` | `185 bpm` | read-only, `Settings ›` | read-only, no path |
| `03` | 358 × 56 at `16,3821` | `100 %` | read-only, `Settings ›` | read-only, no path |
| `L02` | `cmp / stepper` | `225 W` · `150 – 300 W` | read-only, `Set in Settings ›` | stepper, writes the stored value, no path |
| `L02` | `cmp / stepper` | `185 bpm` · `150 – 220 bpm` | read-only, `Set in Settings ›` | stepper, writes the stored value, no path |
| `L02` | `cmp / stepper` | `100 %` · `50 – 200 %` | read-only, `Set in Settings ›` | stepper, writes the stored value, no path |

The three `03` rows are the same read-only rows in both passes; on `L02` no read-only box and no
Settings link remains. The `L02` boxes are the `cmp / stepper` instance whose geometry §22.2 records
— that instance was re-laid out to the 640 px setup column later on 2026-12-12 (`laptop-screens.md`,
`L02`), so the `190 × 96` in §22.2's 16:17 read-back is the earlier geometry, not today's; the live
box is `640 × 96` at `264,13004`.

### 21.4 Counts

| | shown | partial | missing | interaction | backlog | active |
|---|---:|---:|---:|---:|---:|---:|
| Before | 101 | 6 | 19 | 12 | — | 138 |
| After | 100 | 6 | 14 | 12 | 2 | 134 |

**100 / 6 / 14 / 12 / 2 = 134 (75 %)**, 11 dropped, 5 carrying `withdrawn` (4 earlier withdrawals
stay counted `missing`). Design gaps fall **7 → 4** (`ERG-04`, `SYNC-10`, `SYNC-11`, `SYNC-12`).
§4 is eight rows again: `LIVE-07` and `SYNC-14` are gone and `SYNC-10` is promoted to 8.

### 21.5 Verification

Both frames were exported before and after and compared with `ImageChops.difference`. `03`:
bbox `(16, 379, 374, 577)`, **12 327 px** changed, all inside the three 358 × 56 rows. `L02`: bbox
`(489, 123, 679, 378)`, **3 233 px** changed, all inside the three 190 × 96 boxes. Zero pixels
changed outside those boxes, and 0 new overlaps (`03` 0 → 0; `L02` 1 → 1, the header over the nav
rail, unchanged).

### 21.6 Library defect — `notice-row` tone

`cmp / notice-row` has exactly **one** component with **one** variant, `Tone = warning`. Every
other tone (`success` `#3DD68C`, `info` `#5B8CFF`) is an instance override of the child
`state-dot`, so the matrix's claim is confirmed: the tone is not in the library. Reported as a
library defect; not fixed here, because adding the missing variants is a library-wide change
rather than a small one.

## 23. `LIVE-02` — the rolling window drawn, 2026-12-12

The last open `must` in CAP-02. Two states now exist, and each one's axis states its span; the
window control stays with the chart (`graph/rail`), not in the topbar.

### 23.1 What was measured first

`04 Workout (gauge)` has **no plot** — 0 boards named `graph`/`chart`, 0 `tick-*`, 0 `xlabel-*`,
0 window control in its 73 nodes. The phone shows the zoned gauge and no graph (`style-guide.md`
§10; §8.1, one layout per client), so a windowed phone axis would have to invent traces. The
phone is recorded as **not applicable**, not as a drawn delta; `LIVE-02` is a laptop row.

`L03 Ride`: `graph` 984 × 484 at `424, 14088`, plot x `488…1320` (832) by y `14166…14519` (353),
power ticks `0…400` at x 424 (56 wide, 44.14 pitch), HR ticks `60…200` in the 72 px gutter at
x 1328, six x labels at y 14531 (`0:00 … 50:00`), `window-switch` 216 × 32 at `1176, 14096`
(`10 min` / `Whole ride`, pill 100 × 28 on the right segment), `window-span` at `488, 14098`.
Ink in `trace-power` ends at x 1111.5 with `cursor` at 1112 — **now = 37:30** (`ELAPSED 37:30`).

### 23.2 The three numbers

1. Window 10:00 = 600 s, anchored at the newest sample: `27:30 – 37:30`.
2. Six x labels every 2:00 = 166.4 px (83.2 px/min) in the existing boxes: `27:30`, `29:30`,
   `31:30`, `33:30`, `35:30`, `37:30`.
3. Left edge **clipped**: samples before 27:30 are dropped and the first drawn column sits on the
   left edge at its own value. Growing from empty would contradict "newest sample on screen
   within 200 ms".

### 23.3 What was drawn

New frame `L03 Ride — 10 min` at `2976, 14000`, a clone of `L03` (1440 × 900, 146 nodes). Only
the graph's data layer and its band text changed, in place, with 0 new shapes:

- 6 `xlabel-*` strings retimed, boxes at the same x (472 / 638 / 805 / 971.2 / 1137.6 / 1304).
- `window-span` → `10 MIN · 27:30 – 37:30`; the 100 × 28 pill moved to the `10 min` segment
  (`1180, 14098`), `10 min` at `#f2f5f9`, `Whole ride` at `#a7b1c0`.
- `trace-power` (627 envelope columns) rebuilt from its own 167 columns in the window, each drawn
  as a 1 px vertical at `x' = 488 + (x − 27:30) × 5` — nearest-neighbour, no interpolated values;
  `trace-hr` re-scoped the same way (167 points); `plan-profile` clipped at both ends (34 dash
  segments kept, 95 dropped, 2 cut at the edges).
- 3 zone fills re-clipped (`457.6 / 249.6 / 124.8` wide, same colours), 2 block rules moved
  (33:00 → 3921.6, 36:00 → 4171.2), 4 fills and 4 rules that fall outside the window removed,
  `cursor` to the right edge.

### 23.4 Verification

- Page 116 roots; all 115 pre-existing roots identical in x, y, w, h and node count — **0 frames
  moved**, `L03` unchanged at 52 graph children.
- Axis changed, by numbers: x scale 16.64 → 83.2 px/min (5×); label sets `0:00…50:00` vs
  `27:30…37:30`; y tick sets identical (`0…400` / `60…200`), so exactly two y-axes remain.
- Graph diff `L03` vs `10 min`: **103 825 px changed of 476 256 (21.8 %)**, bbox `(52,10)-(964,453)`;
  inside the plot alone **99 443 of 294 528 (33.8 %)**; rail band 3 673, x-label band 692.
- Overlaps: 25 pairs on the whole-ride graph, 11 on the windowed one, **0 new** (every new pair
  is one the whole-ride graph already had). No data shape leaves the plot box.
- Exports: `docs/penpot/exports/live02-whole-ride-graph.png`, `live02-10min-graph.png`; the
  measured sheet is `docs/penpot/live-02-window.md`.

### 23.5 Counts

`CAP-02` 12 shown / 0 partial / 2 missing / 1 interaction only; the §18 table's total moves
97 → 98 shown and 11 → 10 partial. §4 loses its first row and now holds the seven it names.

## 24. One question, one word — `CLU-15` + `CLU-19` merged (2026-12-12)

Both rows asked the same thing about a different moment: whether a device can **control** a
peripheral or only **read** it, before the ride (`CLU-15`'s capability per peripheral, `CLU-19`'s
pre-start state) and during it (`CLU-19`'s strip, `CLU-15`'s record-only session). Drawn as two
rows it would have cost two masters and two wordings for one fact, so the rows are one: `CLU-15`
carries `CLU-19` as an alias, and the capability is a single word in cells that already exist.

### 24.1 The mark is a word, and it is measured

A glyph (`⚙`, `▸`, a padlock) has no meaning at 11–13 px without a legend, and this file already
refuses hue-only and dot-only semantics (a role never rests on hue, a dot is a scan aid). The two
words survive at both sizes — ink measured on a rendered probe in Source Sans Pro: `read` **21 px**
at 11/600 and **21 px** at 12/400, `control` **34 px** at 11/600 and **36 px** at 12/400. No master
was added: the mark is a suffix on a cell that already answers *who controls it*, so it repeats in
three places without a library entry (the rule that would have made a master: three repetitions of
a new geometry, not three repetitions of a word).

### 24.2 Where it is drawn

| Surface | Cell | Before | After | Ink in cell |
|---|---|---|---|---|
| `DSN-10 · Cluster — laptop` (and 12 siblings) | `CONTROLLER` | `LP-XPS 15` | `LP-XPS 15 · control` | 100 in 216 |
| same | `CONTROLLER` | `Pixel 8` | `Pixel 8 · read` | 66 in 216 |
| same, lost meter | `CONTROLLER` | `—` | `—` (no link, no capability) | 9 |
| `DSN-10 · Cluster — phone` (and 4 siblings) | lease `meta` | `lease · LP-XPS 15 · −52 dBm` | `lease · LP-XPS 15 · control · −52 dBm` | 178 in 246 |
| same | lease `meta` | `lease · LP-XPS 15 · −66 dBm` | `lease · LP-XPS 15 · read · −66 dBm` | 165 in 246 |
| `L02 Ready to ride` | `DEVICE` | `Wahoo Kickr` | `Wahoo Kickr · control` | 115 in 176 |
| `L02 Ready to ride` | `DEVICE` | `Assioma pedals` | `Assioma pedals · read` | 117 in 176 |
| `03 Pre-ride check` | device sub-line | `Garmin HRM` | `Garmin HRM · read` | 99 in 270 |

**44 cells, 0 rows moved.** The `MEMBERS` table is deliberately untouched: `OWNS` / `CONTROLS`
are per **device** (`owns Trainer`), and a capability mark there would be the device-level rating
`CLU-19` bans. The mark is per peripheral, in the table that is per peripheral.

**`read` keeps the device name.** `Pixel 8 · read` says which member reads the strap and that the
link cannot write; the section line already states the rule (`one controller, every other member
reads`), so the cell needs no caption change and no column was renamed — the delta the row carried
was 18 lease cells across six frames at the time it was written; there are 26 now.

### 24.3 The record-only session

`DSN-10 · Record only — laptop ride` at `8 928, 69 200`, 1440 × 900 — a clone of
`DSN-10 · No eligible Main — laptop ride`, the ride frame that already carries `NOT ENFORCED` and a
`warning` rail, so no shape was drawn by hand. It is a **frame**, not a state variant, because the
file draws every other ride condition as a frame (`— read-only ride —`, `— no quorum —`,
`— restored —`); a variant would have needed a second master and would still have had to swap the
chips row.

| Element | Value | Why |
|---|---|---|
| topbar right slot | `Record only` | the session mode, where the mirror frame puts `Mirrored · Pixel 8 controls` |
| rail (`notice-row · warning`) | `No trainer · record only` / `clock and recording run · no setpoint written · a trainer that joins is controlled, no restart` | `CLU-15` requires the notice to name the missing trainer; the cause line carries the three facts the requirement states |
| target | `TARGET · Z3 · NOT ENFORCED` | the third label, already used on two ride frames — the plan is shown, nothing is written |
| ERG / SIM switch | dimmed `#1b222c` / `#4a5464` | there is no trainer to take either mode |
| device chips | `Power · Assioma · read`, `Heart rate · HRM · read` (trainer chip removed) | the ride's own per-peripheral row; a peripheral with no link leaves the inventory rather than lingering |
| clock / work | `37:30`, `512 kJ`, `INTERVAL LEFT 8:30` unchanged | recording runs — the session is a ride, not a blocked start |

The chips are the during-ride surface: they sit in the bottom bar beside the controls, they do not
move when the rail notice appears, and they carry the same word as the tables. No second 24 px strip
was added — it would have duplicated this row and taken 24 px from the value column.

### 24.4 Verification

- Page **125 roots** (124 + 1), root overlaps **5** — the five standing `COMPONENTS` pairs, **0 new**;
  extent 11 856 × 70 100.
- Laptop `CONTROLLER` ink 100 / 66 / 9 px in a 216 px cell (116 / 150 / 207 clear); the 16 px gutter
  to `FENCE` is empty on all three rows. Phone `meta` ink 178 / 165 in 246, ending 52 / 65 px before
  the state column. `L02` device ink 117 / 117 / 99 / 115 in 176, 60 px clear of the status dot;
  `03` the same four strings in 270.
- Record-only frame: text-box overlaps **10**, the source frame's count; 87 text nodes against 88
  (the trainer chip removed); nothing outside the chips row, the rail and the switch changed colour.
- No new master; `cluster-row-wide` 76 instances and `cluster-row-phone` 8, unchanged.

### 24.5 Counts

`CAP-08` 21 rows (23 − `CLU-14` − the merge): **20 shown / 1 partial / 0 missing**, 95 %.
§3's total moves 133 → **132 rows** for 133 IDs, **100 shown / 4 partial / 14 missing / 12
interaction / 2 backlog (76 %)**. The step is +2 shown and −3 partial, not +1/−2, because the old
CAP-08 cell read 18/4 where its own rows carried 19/3; §21's header is corrected with it. §4 loses
`CLU-15` at rank 6 and `CLU-23` takes the place, leaving `ERG-04` and `PLT-14` close behind.

## 25. The ride keeps running — `CLU-23` closed (2026-12-12)

`CLU-23` was the last open cluster row, and the only one whose second half was about the ride rather
than the table: `REPLICATION` showed convergence, pending and state, but nothing said whether an
interrupted sync can block a ride, nor what the athlete sees while a peer is behind. Both are drawn
now — no strip, no modal, no pixel moved.

| Element | Where | Value |
|---|---|---|
| per-device state | `DSN-10 · Cluster — laptop` | `LP-XPS 15` `Main` `0.2 s ago` `0 changes` `current` · `Pixel 8` `Mirrored` `0.4 s ago` `2 changes` `sending` · `Tab S6` `joining` `—` `snapshot 1.2/1.8 MB` `68 %` |
| per-device state, phone | `DSN-10 · Cluster — phone` | `LP-XPS 15` `Main · 0.1 s ago · 0 pending` `current` · `Tab S6` `joining · 0.9/1.8 MB` `50 %` |
| replacement | `DSN-10 · Cluster — reconverged — laptop` | header `reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8` |
| mid-ride | `DSN-10 · Cluster — peer catching up — laptop ride` (10 416, 69 200) | topbar `Main · Tab S6 · 2 pending · recording`; rail still the window selector; `37:30`, `512 kJ`, `Pause` `Next` enabled (no `End` — removed from the 19 laptop ride bars on 2026-12-12, `dsn-14-paused.md`; block action renamed from the older label on 2026-12-14, `t_ed117041`); interval queue `INTERVALS` `5/7 done` · `SWEET SPOT` 203 W · 90 % FTP `10:00` · `7 Cool-down` 113 W `4:00` (the withdrawn `Split · manual` row removed 2026-12-14, `t_fc55c07f`, §35) |

**The line lives in the topbar's state slot, not the rail.** The rail takes one notice at a time
(§9.6 rule 4) and the cluster screen's band is the announcement surface (`CLU-12`); a peer catching
up is standing replication state, no tone and no cooldown, so it may not evict a warning. The slot
already carries the role word (`Main · no write`, `Mirrored · Pixel 8 controls`, `Record only`), so
the line extends it and nothing moves. `recording` is the one word that states the non-blocking
rule; `pending` is the peer vocabulary word, never `offline`.

**Phone twin.** Its `meta` carried no pending count, so the phone could not answer the row's second
element; it now reads `Main · 0.1 s ago · 0 pending` (133 px ink in 246, 97 px clear of the state
column). The joining row keeps `0.9/1.8 MB` — the snapshot substitution the laptop makes with
`snapshot 1.2/1.8 MB`.

**Verification.** 127 roots (126 + 1), root overlaps **0**, extent 11 856 × 70 100, **0 of 126
frames moved**. New frame: 89 text nodes against the source's 88, 0 text-box overlaps, 2
out-of-bounds descendants (the source's 2). Phone: one string changed, ink 133/246.

**Counts.** `CAP-08` 21 rows: **21 shown / 0 partial / 0 missing**, 100 %. §3's total: **132 rows,
103 shown / 4 partial / 11 missing / 12 interaction / 2 backlog (78 %)**, 11 dropped.

## 26. `n/a`, the `DATA-12` merge and the tracker reconciliation (2026-12-12)

**Five rows leave the design count.** `ERG-04` (setpoint log rows), `SYNC-13` (tombstones),
`PLT-14` (both clients against the style guide — a quality claim), `PLT-18` (one device port) and
`PLT-20` (Raft/CRDT/mDNS) carry no screen and are owed none. They take the new status **`n/a`**,
counted in nothing: not shown, partial, missing, interaction or backlog, not in the feature total,
and never ranked. Each row is kept with its reason. `ERG-04` was the one row counted as a design
gap; with it out, the design-gap count is **0**.

**`DATA-12` merges into `DATA-10`.** A full export is a backup: every stored record serialisable
into one self-describing format is the same act as the restore point `DATA-10` draws. `DATA-12`
stays as an alias, its evidence moves to the `DATA-10` row, and WP 383 is `Rejected` as merged.

**OpenProject.** WP 411 (`SYNC-14`), 451 (`CLU-14`), 334 (`LIVE-07`) and 437 (`PLT-24`) were set
`Rejected` with one comment each; WP 379 (`DATA-08`) was verified `Rejected`; WP 313 (`DEV-03`),
322 (`DEV-12`) and 436 (`TV-10`) moved to the new **`Backlog`** version with one comment each —
`TV-10` left `v0.6 — TV client`. The `Backlog` version did not exist and was created for this pass.

**Counts.** §3 recut: **126 counted features, 103 shown / 2 partial / 7 missing / 12 interaction /
2 backlog (82 %), 11 dropped**; five `n/a`, six `withdrawn`, eleven `dropped`. §4 drops to six rows.

## 27. The last nine rows — seven statuses and one drawing (2026-12-12)

**Seven of the nine were mis-statused, not under-designed.** `DEV-09`, `LIVE-08`, `LIVE-09` and
`WKT-28` read `missing` while their own requirement rows and subjects say *withdrawn* (calibration;
the deviation alarm; superseded by `CLU-10`; duration editing). §16–§19 had recounted them on the
old convention, so the labels outlived the decision. They now carry **`withdrawn`** like the six
before them and leave the counted base. `DATA-01`, `DATA-06` and `DATA-11` — append at the device's
rate, raw kept apart from derived, the native log canonical — have no user surface by definition and
take **`n/a`**, the §26 rule: the row stays with its reason and is counted nowhere.

**`SYNC-10` closed with one row per client.** The Garmin entry existed (`Not connected`,
`Pull-only · JSON, FIT`) and the import did not. The import is now the queue's fifth row, drawn in
the queue's own language (label / progress / state chip), not a new pattern:

| Frame | Row | Box | Text |
|---|---|---|---|
| `12 Sync` | `row-import-state` | `16, 878`, 358 × 44, chip 120 × 24 at `254` | `Garmin Connect` / `importing 12 of 40 · cancel?` / dot `#5b8cff` + `Importing` |
| `L10 Sync` | `row-import-q` | `264, 896`, 1152 × 56, chip at `1296` | the same three elements, plus the row's divider at `951` |

Both rows are a clone of the sibling `Uploading` row (`row-library-state` phone, `row-library-q`
laptop), so the chip, the dot tone and the row metrics are the queue's, not a redraw. Progress is
counted in rides (`12 of 40`), the cancellation is offered in the row itself, and the pull is the
only direction drawn — `SYNC-14`'s push stays withdrawn.

**`WKT-17` re-judged against its requirement text: `shown`.** The text asks that the mode a workout
started in be the mode the next one starts in, carried **visibly** on the pre-start screen with a
**one-tap override**, with Start offering only ERG and SIM. That is the control's own state:
`03` `cmp / segmented` 358 × 44 at `16, 665` carries `ERG` on `#5b8cff` and `SIM` unfilled; `L02`
`opt-erg` 320 × 44 at `264, 13 326` filled, `opt-sim` not. The two segments are the override and
the only two values Start can offer. The deleted provenance lines only narrated the carry; the state
they described is the fill. The ride's recorded mode and source are the ride record, not a screen.

**Verification (read back in a later call, not in the writing call).**

- `12 Sync`: 95 descendants (was 89), 43 text nodes (was 40), **1** text-box overlap — the
  pre-existing `title/subtitle` pair, unchanged. Frame `390 × 1100` (was 1056): the new row needs
  44 px, so `overline-athlete` `892 → 936`, `seg-athlete` `912 → 956`, and `action-disconnect`
  `984 → 1028` keeps its 32 px gap above and 16 px margin below. Content bottom 996.
- `L10 Sync`: 160 descendants (was 153), 71 text nodes (was 68), **8** text-box overlaps — the same
  eight `label/meta` / `label/state` pairs in the first block, untouched. Frame `1440 × 1172`
  (was 1116): `overline-athlete` `912 → 968`, `seg-athlete` `932 → 988`, `audit-link` and
  `sync-now` `1004 → 1060`, `action-disconnect` `1060 → 1116`.
- **0 new overlaps of any kind**, 0 shapes moved outside their frame, and the page is unchanged:
  **127 roots, 0 root overlaps (1 px tolerance), extent 11 856 × 70 100.**
- Page-wide: 2 `Importing` chips, 2 `importing 12 of 40 · cancel?` lines, dot `#5b8cff`.

**Counts.** §3 recut from the rows: **119 counted features, 105 shown / 0 partial / 0 missing /
12 interaction / 2 backlog (88 %), 11 dropped**; eight `n/a`, ten `withdrawn`. Series:
`103/126 (82 %) → 105/119 (88 %)`. The denominator moved because seven rows left the count — four
withdrawn, three `n/a` — and the numerator moved by two closes (`SYNC-10` drawn, `WKT-17` re-judged).
**0 design gaps**, and §4 has no open row.

## 28. Outbound telemetry removed, diagnostics kept (2026-12-12)

Two operator decisions taken in the same minute: *"Nur Telemetry muss weg"* — the app is local and
has no outbound destination, so the telemetry block goes entirely — and **diagnostics stays**:
`DSN-09 · Diagnostics` and `DSN-09 · Connection log` (phone and laptop) are not deleted; the only
thing already gone there is the `Open diagnostics` entry on the empty state.

| Frame | Layer | String | Box | Action |
|---|---|---|---|---|
| `DSN-08 · Data & privacy — phone` | `cmp / pref-row-phone` (7th) | `Telemetry` / `Off` | `16, 40 868` · 358 × 48 | row and switch removed |
| `DSN-08 · Data & privacy — laptop` | `row-telemetry` — instance of `pref-row-wide` | `Telemetry` / `Off` | `2 344, 41 520` · 560 × 56 | row and switch removed |
| `09 Settings` | `version` | `Version 0.1.0 · schema 3 · no telemetry` → `Version 0.1.0 · schema 3` | `16, 9 412` · 358 × 16 | telemetry clause cut |
| `DSN-09 · Diagnostics — laptop` | `leaves-note` | `No telemetry. The report is written …` → `The report is written …` | `2 344, 43 200` · 560 × 54 | telemetry sentence cut |

Both telemetry layers were direct children of their frame, not descendants of a component instance,
so both were removed outright. Nothing sits at `visible = false`, no master was edited and no layer
was hidden in place of a deletion.

**The gap.** Phone: the seven layers under the row moved up 56 — `Intervals.icu` row `524 → 468`,
`out-note` `580 → 524`, `sec-wk` `636 → 580`, the restore row `660 → 604`, `wk-note` `716 → 660`,
`about` `788 → 732`, `export-guarantee` `744 → 688`; every gap keeps its 8 / 24 / 12 value
(overlaps 0). Laptop: the right column moved up 56 — `out-note` `416 → 360`,
`export-guarantee` `512 → 456`, `export-label` `488 → 432`, four destination rows `176 → 120` …
`344 → 288`, so the 16 / 24 / 8 gaps under the block are unchanged; the left column (device rows,
`MIGRATION & ROLLBACK`, `about`) did not move.

**Per frame, read back.** `DSN-08 · Data & privacy — phone`: 17 → **16** children, **0** overlaps,
0 shapes outside the frame, content bottom 41 204 → 41 148. `DSN-08 · Data & privacy — laptop`:
26 → **25** children, **1** overlap — the standing `cmp / screen-header` × `cmp / nav-rail`,
240 × 64, the same pair as before the edit — 0 outside. Page: **127 roots**, and 0 text strings and
0 layer names containing "telemetry" anywhere on `Page 1`.

**`PLT-11` stays `shown`.** The screen still carries `No third-party call happens by default. Every
destination is a switch the athlete owns; with all of them off the app is complete.` with all four
destination switches at `Off`; only the telemetry half is no longer visible. Had that sentence gone
with the block the row would be `n/a`. **Counts unchanged: 119 counted, 105 shown / 0 partial /
0 missing / 12 interaction / 2 backlog (88 %)**, eight `n/a`, ten `withdrawn` — no row changed
status, so nothing is recut.

## 29. Schema out of the product, one export action, one filter family (2026-12-12)

Backlog items 1, 2 and 5, built in three commits on `Page 1` (**127 roots** before and after).

### A. No screen states a version

The sweep found **28** blocks whose text or layer name carried `schema` or `version`; **0** remain.

| Frame | Layer | Box | String before | Action |
|---|---|---|---|---|
| `DSN-08 · Data & privacy — phone` | `cmp / pref-row-phone` (3rd) | `16, 40 620` · 358 × 48 | `Schema` / `Version 3` | row removed |
| `DSN-08 · Data & privacy — phone` | `backup-note` | `16, 40 788` · 358 × 32 | `… Rollback restores the previous schema and its rides` | removed |
| `DSN-08 · Data & privacy — laptop` | `row-schema` | `1 752, 41 632` · 560 × 56 | `Schema` / `Version 3` | row removed |
| `DSN-08 · Data & privacy — laptop` | `rule-mig`, `sec-mig` | `1 752, 41 920` / `41 934` | `MIGRATION & ROLLBACK` | section heading removed |
| `DSN-08 · Data & privacy — laptop` | `row-roll-back-to-version-2` | `1 752, 41 958` · 1152 × 56 | `Roll back to version 2` / `restores the v2 store · 47 rides` | row removed |
| `DSN-08 · Data & privacy — laptop` | `row-keep-this-backup` | `1 752, 42 014` · 1152 × 56 | `Keep this backup` / `until the next migration on 12 Mar` | row removed |
| `DSN-08 · Data & privacy — laptop` | `mig-note` | `1 752, 42 084` · 1152 × 32 | `Rollback needs the backup written before the upgrade …` | removed |
| `DSN-08 · Data & privacy — laptop` | `device-note` | `1 752, 41 872` · 560 × 32 | `A backup is written before every migration …` | removed (it documented the deleted block) |
| `DSN-09 · Diagnostics — phone` | `cmp / pref-row-phone` (3rd) | `16, 42 904` · 358 × 48 | `Schema` / `v3 · migrated 12 Dec` | row removed |
| `DSN-09 · Diagnostics — laptop` | `cmp / screen-header/subtitle` | `1 812, 42 738` · 1036 × 20 | `Build, schema, storage and what this device can do` | `Build, storage and what this device can do` |
| `DSN-09 · Diagnostics — laptop` | `cmp / cap-row-wide` (3rd) | `1 752, 42 960` · 560 × 56 | `Schema` / `v3 · migrated 12 Dec 06:40` | row removed |
| `09 Settings` | `version` | `16, 9 412` · 358 × 16 | `Version 0.1.0 · schema 3` | `Version 0.1.0` |
| `DSN-08 · Data & privacy — phone` / `- laptop` | `about` | `16, 41 132` / `1 752, 42 220` | `Version 0.1.0 · schema 3 · build 2026-12-10` | `Version 0.1.0 · build 2026-12-10` |
| `DSN-08 · Backup & restore — phone` | `file-1-meta`, `file-2-meta` | `430, 53 730` / `53 790` | `47 rides · 1.2 GB · schema 3 · …` | `schema n` clause cut |
| `DSN-08 · Backup & restore — laptop` | `file-2-meta` | `264, 52 934` | `48 rides · 1.3 GB · schema 4 · …` | `schema 4` cut |
| `DSN-08 · Backup & restore — phone` | `file-2-why` | `430, 53 812` · 358 × 18 | `schema 4 is newer than this app's schema 3 — update the app first` | `Update the app to open this file` |
| `DSN-08 · Backup & restore — laptop` | `file-2-why` | `264, 52 956` · 900 × 18 | `Refused — schema 4 is newer than this app's schema 3. Update the app first.` | `Update the app to open this file` |
| `DSN-08 · Backup & restore — phone` / `- laptop` | `contains-2` | `430, 54 088` / `264, 53 268` | `The file names its own schema.` | removed |
| `DSN-13 · Incompatible peer — phone` | `notice-dialog/head/notice-title` | `884, 57 824` · 302 × 24 | `Cannot join — data version` | `Cannot join — data format` |
| `DSN-13 · Incompatible peer — phone` | `notice-dialog/notice-body` | `860, 57 860` · 326 × 80 | `This device runs data version 4; LP-XPS 15 reads 3 …` | `… store different data formats, so they cannot merge. Neither is changed.` (ink 311 × 37) |

Closing the gaps: the phone's four rows below the `Schema` row move up 56 (`Last backup` `40 676`,
`Back up now` `40 732`), `OUTBOUND` `40 844 → 40 748` keeping its 24 band, `about` `41 132 → 41 036`,
content bottom `41 052` of the 844 frame. The laptop loses 252 px: left column `row-migrated` `41 688
→ 41 632`, `row-last-backup → 41 688`, `row-backup-copy → 41 744`, `Back up now` `42 136 → 41 816`,
`about` `42 220 → 41 900` — 18 children (was 25), and the section leaves 384 px of the 900 frame
empty below `41 916`, which is the honest result of deleting a block and inventing nothing. `DSN-09`
phone 14 → 13 children (`Storage` `42 952 → 42 904`), laptop 39 → 38 (`Storage` `43 016 → 42 960`,
`Last write → 43 016`, `Integrity → 43 072`, `CAPABILITIES` `43 204 → 43 148`); the phone bottom bar
stays at `43 456`.

Kept on purpose: `Version 0.1.0` on `09 Settings` and both `about` lines (the app's own version, which
the operator asked for) and `Cannot join — data format` (a refusal is a real state). The three
`DSN-10 · Parity` sentences that say "two versions of one ride" are about copies of a record, not
about a schema.

### B. One diagnostics export

| Frame | Before | After |
|---|---|---|
| `DSN-09 · Diagnostics — laptop` | `Export .txt` 200 × 40 at `2 344, 43 024` + `Export .json` 200 × 40 at `2 552, 43 024` | one `Export` 200 × 40 at `2 344, 43 024` |
| `DSN-09 · Connection log — laptop` | `Export .txt` at `2 496, 44 498` + `Export .json` at `2 704, 44 498` | one `Export` at `2 704, 44 498` (right edge 2 904 kept) |
| `DSN-09 · Diagnostics — phone` | `Export report` 200 × 56 at `174, 43 472` | `Export` |
| `DSN-09 · Connection log — phone` | `Export log` 200 × 56 at `174, 44 472` | `Export` |

The diagnostics `export-note` (`Both files carry every entry …`) is deleted and the right column
closes 72 up (`WHAT LEAVES` `43 156 → 43 084`, `REPORT PREVIEW` `43 300 → 43 228`, preview box
`43 348 → 43 276`, `preview-foot` `43 508 → 43 436`); `preview-foot` drops its format clause and
reads `48 entries · 2 gaps · ride 8f3c…d21`. **0** strings on `Page 1` still name `.json`, `.txt` or
two formats.

### C. One control family on the empty state

`DSN-06 · No rides match — phone`, measured before and after:

| Control | Before | After |
|---|---|---|
| filter chip `cmp / interval-chip` | `124 × 24` at `16, 72` in a 124 × 40 hit, label 11/400, ink +4 | `124 × 40` at `16, 72`, label `124 × 40` 13/600, ink +10 |
| segmented label (reference) | 13/600, ink +10 | unchanged — 13/600, ink +10 |
| header action | `...` menu `40 × 40` at `316, 4`, over the header master's visible `⚙` slot `44 × 44` at `330, 18` | `...` `40 × 40` at `332, 20`, centred in the action zone; the `⚙` slot is `visible = false` |
| `Clear filters` | `358 × 18` at `16, 292`, 13/600, ink −1 | `358 × 40` at `16, 284`, 13/600, ink +10 (card `144…324` unchanged) |
| `CLEAR` (list header) | 68 × 16, 11/400 | 68 × 16, 13/600, ink bottom `34 433` = the month line's |

Swept, not spot-fixed: the same `124 × 24` chip sat on `13 History`, `DSN-06 · Rides filtered — phone`,
`DSN-06 · Ride actions — phone` and three times on `DSN-06 · Duplicate ride — laptop`, each with the
same `40 × 40` menu at `316, 4` over the same gear. All nine copies are now 40 high, 13/600, ink +10,
and the master `COMPONENTS / cmp / interval-chip` — the source of the defect, 124 × 24 with an 11/400
label — is 124 × 40 with a 40-high, 13/600 label. **10 chip objects, 10 at 40 / 13-600 / ink +10, 0 at
24 / 11-400.**

**Verification.** Roots 127. Overlapping sibling pairs, per frame, before and after: `DSN-06 · No
rides match` 2 / 2, `13 History` 2 / 2, `Rides filtered` 2 / 2, `Ride actions` 13 / 13, `Duplicate ride
— laptop` 11 / 11, `DSN-08 · Data & privacy — phone` 0 / 0, `- laptop` 1 / 1, `DSN-09 · Diagnostics
— phone` 1 / 1 (the pre-existing 4 px `sec-logs` / row touch), `- laptop` 8 / 8, `DSN-08 · Backup &
restore` phone 2 / 2, laptop 1 / 1, `DSN-13 · Incompatible peer` 6 / 6 — **0 new**.

**Counts.** `PLT-09` leaves the count (internal behaviour, no surface): **118 counted features, 104
shown / 0 partial / 0 missing / 12 interaction / 2 backlog (88 %)**, nine `n/a`, eleven dropped, ten
withdrawn. Series: `105/119 (88 %) → 104/118 (88 %)`. CAP-07 recut `17/20 (85 %) → 16/19 (84 %)`.

## 30. The repeat bound is a disabled control (2026-12-12)

`WKT-08` was written for a plan builder that *refuses* a value and shows the
reason. With a stepper there is nothing to refuse: the count steps in whole
blocks, the duration follows it, and at a bound the control is disabled. The row
was rewritten in that language and the state was drawn rather than described.

- `cmp / stepper` is a variant container `State = default | at bound` — 2
  variants at 190 × 96, container 450 × 156 at `-2348, 688` (30 px padding, inside
  the board). `at bound` changes one thing: the `+` glyph `#F2F5F9` at
  `fillOpacity 0.35` with `opacity 0.35` and no click target; `−`, value and
  bounds caption are unchanged, so `default` renders exactly what it rendered
  before. Library **52 components** (the pair counts once, as the single master
  did), `COMPONENTS` **60 children**, **3** `stepper` instances, all on
  `State = default`.
- `DSN-04 · Detail — laptop`: `rep-inc` and `rep-inc-label` 40 × 36 at
  `1348, 23440` — track `#212936` and glyph `#F2F5F9`, both `fillOpacity 0.35`;
  `rep-dec` / `rep-dec-label` stay at `1.0`.
- `DSN-04 · Detail — phone`: `inc` / `inc-label` 44 × 36 at `728, 20866`, the same
  two fills at `0.35`; `dec` / `dec-label` at `1.0`.
- **Corrected the same afternoon — the state belongs to the bound, not to 3.** `+` is dimmed at
  **99** and `−` at **1**; a count of 3 is nowhere near either, so `DSN-04 · Detail — phone`
  reverted `inc` / `inc-label` from `0.35` to `1.0` and `DSN-04 · Detail — repeat 4` draws **4**
  repeats with the `+` at `1.0`. No frame sits at 99, so no frame carries the disabled `+`; the
  variant stays in the master. `fixes-2026-12-12-eight.md` §3.
- No frame changes a string; the count on both screens stays 3 of the 1–99 range
  and the duration keeps following it. A 99-repeat plan was not drawn — 99 blocks
  of 10 min is a 17-hour workout and a 99-tooth comb, not a profile; the bound is
  the master's second variant.
- Roots **127**, master overlaps **4** (the four `nav-rail` boxes, unchanged),
  masters outside the board **1** (`cluster-row-phone-tmp`, unchanged) — **0
  new** either way. The container at `-2348…-1898` × `688…844` overlaps nothing.

**Counts.** `WKT-08` moves `interaction only → shown`: **118 counted, 105 shown /
0 partial / 0 missing / 11 interaction / 2 backlog (89 %)**, nine `n/a`, eleven
dropped, ten withdrawn. Series: `104/118 (88 %) → 105/118 (89 %)`. CAP-03 recut
`21/26 (81 %) → 22/26 (85 %)`.

## 31. The setpoint notice carries its timeout (2026-12-12)

`ERG-03` was `interaction only` because automatic resolution left no mark. It now
has one: the rail's notice carries the same caption + track the notice dialog uses
for its 8 s, set to the 2 s the setpoint takes.

- `DSN-03 · Setpoint — laptop ride` (1440 × 900): the rail's `notice-row ·
  warning` is `3412, 55494` · `600 × 44` (was 740 wide; it has no fill, so only
  the band ended earlier). To its right, `countdown` `4020, 55499` · `120 × 26`
  holds `countdown-caption` `Clears itself in 2 s` (11/400 `#A7B1C0`,
  right-aligned, ink `78.5 × 14` ending at `4140`) and `countdown-track`
  `120 × 2` at `4020, 55523`, fill `#F5A524` — the same 11/400 + 2 px anatomy as
  `cmp / notice-dialog`'s countdown, at the 2 s value. `2 s` is the remaining
  time; the track is the shrinking rule that empties with it.
- The label and cause boxes stay `160` and `344` wide at `24, 5` / `24, 25`
  (ink `156.2` and `339.1`) — the row is 140 px narrower, the text is not.
- Sibling overlap pairs on the frame: **159 before, 159 after — 0 new.** Roots
  **127**; `COMPONENTS` unchanged (the countdown is a rail element, not a master).

**Counts.** `ERG-03` moves `interaction only → shown`: **118 counted, 106 shown /
0 partial / 0 missing / 10 interaction / 2 backlog (90 %)**, nine `n/a`, eleven
dropped, ten withdrawn. Series: `105/118 (89 %) → 106/118 (90 %)`. CAP-01 recut
`12/15 (80 %) → 13/15 (87 %)`.

## 32. Audio-on is visible during the warm-up (2026-12-12)

`NTC-03` sounded a tone with nothing on screen saying so. The warm-up notice now
carries a small `audio-on` indicator, built from the parts the file already uses
— a speaker glyph and the notice badge's 5 px status dot.

- `DSN-03 · Warm-up — tone and icon` (390 × 844): `audio-on` `330, 29434` ·
  `18 × 18`, in the gauge's top-right directly under `cmp / notice-badge`
  (`322, 29382` · `44 × 44`) — the zone the athlete is already reading during a
  warm-up, not a settings corner. Children: `speaker` path `330, 29436` · `7 × 13`
  `#A7B1C0`, `waves` path `339, 29437` · `4 × 8` at 1.2 px `#A7B1C0` stroke, and
  `on-dot` `343, 29445` · `5 × 5` `#3DD68C` — the glyph says sound, the dot says
  enabled, so neither is the only signal.
- The visual half is the same frame's `notice-caption` `1 open · warm-up ends in
  1:00` (11/400, ink `136.9 × 14.24` centred at `196`); the two tone toggles stay
  in `09`/`L07`, unchanged.
- The glyph sits inside `gauge-graphic` (358 × 280 at `16, 29380`), which is the
  gauge's own drawing group: the group's box is unchanged and the indicator adds
  no sibling pair. Sibling overlap pairs on the frame: **31 before, 31 after —
  0 new.** Roots **127**; `COMPONENTS` unchanged.

**Counts.** `NTC-03` moves `interaction only → shown`: **118 counted, 107 shown /
0 partial / 0 missing / 9 interaction / 2 backlog (91 %)**, nine `n/a`, eleven
dropped, ten withdrawn. Series: `106/118 (90 %) → 107/118 (91 %)`. CAP-02 recut
`12/13 (92 %) → 13/13 (100 %)`.

## 33. CAP-09 enters the matrix — the TV client's eleven rows (2026-12-13)

This file had no CAP-09 section: `TV-01`…`TV-09` and the design row `TV-11` had no row anywhere, and
the TV build sat in CAP-07 under its old key `PLT-23`, so every figure in it counted seven
capabilities and one of the TV client's eleven features. The capability was defined on 2026-12-07
(commit `0d01fba`) and has been missing from the matrix since. This batch adds it and re-derives every
number from one listing.

**The listing.** Project 135, all statuses,
`GET /api/v3/projects/135/work_packages?pageSize=500&filters=[{"status":{"operator":"*","values":[""]}}]`,
read **2026-12-13T22:28:17+01:00**: **402 rows** — 380 `New`, 21 `Rejected`, 1 `Closed`; by type 227
user stories, 161 features, 9 capabilities (CAP-05 closed), 4 milestones, 1 task. CAP-09 holds
**eleven features** — `TV-01`…`TV-09` and `TV-11` (WP 790–798, 800) in `v0.6 — TV client`, priority
`Normal` = `should`, and `TV-10` = WP 436 in `Backlog`, priority `Low` = `could`, where it has sat
since 2026-12-12 — and **twelve `New` stories**: one under each feature, two under `TV-11` (#830
`TV-11 S1`, #831 `TV-11 S2`), and `TV-10`'s own story (#778) in `Backlog` with its feature. The card
that found the gap read 11 `New` stories at 22:11:58+01:00; #830 and #831 both exist since 2026-12-07,
so that figure counted ten of the eleven `v0.6` stories and missed one.

**The frames.** Both TV frames were re-read live on 2026-12-13 rather than from an export or a
previous note: `TV1 Connect` is 1920 × 1080 at `438, 62 396` with **10 children** — nine text layers
and one `focus-ring` (468 × 124 at 726, 478, 2 px `#5B8CFF`) — and `TV2 Workout` is 1920 × 1080 at
`438, 63 524` with **26 children and 94 shapes**. Neither frame holds a single interaction, and
**neither holds a component instance**: the two TV screens are hand-built. The file's own rule is
that a new screen is an assembly of existing masters, so that is recorded here as a defect of the two
frames, not repaired in this pass.

**The statuses, feature by feature.** `TV-01`, `TV-04`, `TV-08` and `TV-09` are `interaction only`:
the idle state and the mirrored session are drawn (`Start workout` under its focus ring,
`StatsBiker · no session`, `Last session: 2026-12-07 · 1:04:12`, `Live from MacBook · WLAN`), but the
join, the non-writing rule, the rejoin after a silent Main and the storage rule are runtime.
`TV-03`, `TV-05` and `TV-11` are `shown`: the ten-foot workout (two labelled axes, target line, plan
fill, both traces, legend, four-cell strip, seven-segment band, source line), the TV's own roster line
`Google TV · display only · no BLE, no trainer`, and the two frames that are `TV-11`'s whole
deliverable. `TV-10` is `backlog`. `TV-02`, `TV-06` and `TV-07` are **`partial`**, and they are the
first `partial` rows this file has carried since §18:

- `TV-02` — `Start workout` is the only prompt, but the idle frame's status line reads
  `StatsBiker · no session`: the found session's name and the line stating what will be shown are not
  drawn anywhere.
- `TV-06` — the status area exists and two readings are drawn without a dialog (`StatsBiker · no
  session`, `Live from MacBook · WLAN`); `session paused` and `main device gone` are not.
- `TV-07` — no self-removal control exists on either frame (one focusable action, zero interactions),
  but `Session ended` is not drawn, and the idle state a removal returns to is only implied.

**`TV-11` is `shown`, not `n/a`.** Its two frames are the deliverable and both are drawn: one focusable
action on the idle frame, zero controls and zero interactions on the live one, two labelled axes, the
target line, the plan fill, the legend, the seven-segment band in zone colours (`#5D9E99`, `#7BA76B`,
`#6E7A8A`, no white overlay) and the source line — every text box inside its 1920 × 1080 box. They are
read as `TV-11`'s own surface, not as `TV-01`/`TV-02`'s, because `TV-11` names the frames themselves and
`TV-01`/`TV-02` are the behaviours those frames show.

**Stale citations this batch corrected.** The live `TV1 Connect` no longer carries
`Press Connect on your remote · session appears here` — it was removed with the 2026-12-12 hint sweep
(`audit-2026-12-12-hints.md` lists it as a reader line) — so the old `PLT-23` evidence, §1's one-line
row and `CLU-13`'s "caption that states quorum weight" were rewritten to what the frame carries today.
`PLT-19`'s frame scope follows from 24 to 26: both TV frames are English, ticks and units included.

**The numbers.** **130 counted features, 132 active feature IDs, 110 shown / 3 partial / 0 missing /
14 interaction only / 3 backlog, 87 %** (`110 + 3` of `130`), 11 dropped, 10 withdrawn, 9 `n/a`, and
**8 active capabilities**. Series: `120 → 130` (CAP-07 gives up `TV-10`: 19 → 18 counted, 16 → 15 shown,
84 % → 83 %; CAP-09 enters with 11 counted, 3 shown + 3 partial, 55 %). Header: seven → eight active
capabilities. §1: 24 → 26 frames, with the two TV frames left in the added-frames table where they are
already described. §6's `Counts:` line follows the same rows — `15 / 14 / 26 / 10 / 0 / 15 / 18 / 21 /
11`, three `backlog` — after its own pass had recut it to 120 minutes earlier. The weakest-coverage
table ranks eight capabilities and CAP-09 takes rank 1 at
6/11 (55 %) — the only capability whose design owes states it does not draw.

**Verification.** `verify_matrix.py` (the equivalent parse written for this batch, t_94b7d48a
workspace) re-parses §2's 160 rows, recomputes every per-capability heading, the §2 heading, §3's nine
rows and its total, the three row-class sentences (`n/a`, `backlog`, `withdrawn`), the
weakest-coverage table and every WP id against the listing: **`FAILURES: 0`, 160 (feature, WP) pairs
checked**. Before the edit the same script reported 120 / 122, seven ranked capabilities and three
failures — `PLT-23`'s own row among them, because WP 436 is `TV-10` in `Backlog`: the row was both
mis-keyed and `shown`.

**Open, recorded rather than hidden.** `TV-02`'s found-session idle state, `TV-06`'s `session paused`
and `main device gone`, and `TV-07`'s `Session ended` are undrawn (three `partial` rows); `TV-09`'s
`Last session: 2026-12-07 · 1:04:12` prints a ride duration where the row allows only the session
identifier; both TV frames are hand-built with no component instance; and the page root carries twelve
section headings (`h-Home` … `h-TV`, `h-Components`) beside its 155 boards, so a frame count has to
exclude them.

## 34. The in-ride scale stepper — the rule, `WKT-29`, and the 2026-12-14 docs pass

**Operator decision (2026-12-14):** the scale stepper sets the scale for **every future target
value**, can be changed **at any time, including during a ride**, and every target — **the current
block included** — is always `FTP × current scale`; the **gauge and the graph stay unchanged**. The
design card `t_dad467fb` built the control (commit `1f2aa02`; record
`docs/penpot/fixes-2026-12-14-scale-stepper.md`); this pass landed the rule in the documents and
the tracker.

**The design, read back live on 2026-12-14.** Page `Page 1` holds **170 roots — 158 boards and 12
section headings**. New master `cmp / scale-stepper` in `COMPONENTS` (`State = default | at max |
at min`, 190 × 56, variant container 480 × 236 at `3406, 4792`): `SCALE`, `−` 44 × 44, value slot
86 × 44 (`100`, `%`), `+` 44 × 44; at max `glyph-plus` is dimmed `0.35` and at min `glyph-minus`
is dimmed `0.35` — the bound glyph is the whole state, as in `cmp / stepper{State: at bound}`. On
the phone `04 Workout (gauge)` the ERG|SIM `cmp / segmented` moved to the header (`182, 4`
header-local, frame `198, 20`) and the freed 694 band holds the stepper at `16, 690` (190 × 56)
with the recomputed target beside it (`218, 690` label, `218, 702` value, 24/600, right). On the
laptop `L03 Ride` the `cmp / ride-topbar` master gains the stepper at `1226, 4` (190 × 56) — all
17 target-bearing laptop ride frames inherit it, the two free rides hide it — and the target cell
at `32, 232` stays the one readout. Wording is unified on both clients: `SCALE`, integer value,
`%`, `effective FTP` (the laptop `cmp / stat-power` `delta` now reads `+3 W · effective FTP
225 W`). States: normal `100 %`; `DSN-15 · Scale at max — phone` (`2400, 63000`) `200 %`, target
`405 W`; `DSN-15 · Scale at min — laptop` (`3400, 63000`) `50 %`, target `101 W`; `DSN-15 · Scale
after block boundary — phone` (`2820, 63000`) `80 %`, `Cool-down` / `INTERVAL 7 / 7`, target
`90 W`; `DSN-14` paused/resuming pairs sit under the scrim (reachable, inert). **Gauge untouched**
on `04` (19 shapes, `16, 80 · 358 × 280`) and **graph untouched** on `L03` (59 shapes, `424, 88 ·
984 × 484`); 0 new overlaps; 626 interactions, 0 dangling; 9 phone ride state clones swept; no
exports.

**The documents.** `docs/requirements.md` carries a new 2026-12-14 second-pass revision note;
`WKT-19` now states the scale is adjustable at any time during a ride, that the change sets the
scale for future target values and that every `% FTP` target — the current block included — is
`FTP × current scale`, with the gauge and graph keeping their existing form; `NFR-59` gains the
in-ride adjustability, current-block and gauge/graph geometry criteria and tests; `§8.9` gains a
**Control** row and updates the Display and Graph-and-preview rows; `§14.2`'s Lifetime row gains
the in-ride control. A new row **`WKT-29`** (`must`, CAP-03, v1, WP **840**) records the control
itself — both ride screens, position, the 50–200 % bound states, paused-inert, hidden on free
rides, `d` only and never `n₀`. Counts follow: requirements carries **152 feature rows, 142
active** (**162** with the ten design features), CAP-03 28 rows; the matrix carries **131 counted
features, 133 active feature IDs, 110 shown / 3 partial / 0 missing / 14 interaction only / 3
backlog, 87 %**; CAP-03 is **27 counted, 23 shown**. Two stale share cells the verifier flagged
before the edit were corrected from the rows: CAP-02 93 % → **100 %** (14 of 14 evidenced) and
the total 84 % → **87 %**.

**The tracker.** Pre-write listing read **2026-12-14T19:22:58+01:00** (402 rows; a second read at
19:28:59 was identical), post-write listing **2026-12-14T19:29:51+01:00**: **404 rows** — 382
`New`, 21 `Rejected`, 1 `Closed`; 228 user stories, 162 features (152 `New`, 10 `Rejected`), 9
capabilities, 4 milestones, 1 task; `New` story points 907. **Added 2 rows:** WP **840**
`[CAP-03] WKT-29` (Feature, High, `v0.1 — Ride`, parent 304, description byte-equal to the CSV)
and WP **841** `[CAP-03] WKT-29 S1 — Change the scale from the ride screen at any time` (User
story, High, `v0.1 — Ride`, parent 840, 3 points). **Changed 3 rows:** WP **361** `WKT-19` —
description only (lock 6 → 7); WP **749** `WKT-19 S1` — description only (lock 1 → 2); WP **751**
`WKT-19 S2` — description only (lock 1 → 2). Field-diff across all 404 rows: **0 unrelated rows
changed**, `type`/`status`/`priority`/`version`/`parent` unchanged on every changed row; each
PATCH read back by fresh `GET` and compared byte-equal to the intended raw text. Token was used
through a `0600` netrc, shredded after the run, never printed. Milestone 461 is linked to WP 840
with a `relates` relation (id 677), so the v0.1 checkpoint gates 74 feature rows (§33's counts and
the roadmap's milestone table were recut from 73). `docs/openproject/work-packages.csv`
regenerated by `scripts/export-openproject.py` from the edited document (the HEAD script
reproduced HEAD's CSV byte for byte, sha256 `c74e3304d4a7…`); the new mirror differs from HEAD in
exactly **one changed cell** (`WKT-19` description) and **one added row** (`WKT-29`), 171 rows
total (9 capabilities + 162 features).

**Verification.** `verify_matrix.py` re-parses §2's 161 rows, every per-capability heading, §2's
heading, §3's nine rows and total, the three row-class sentences, the weakest-coverage table and
every WP id against the post-write listing: **`FAILURES: 0`, 161 (feature, WP) pairs checked
against 404 rows read 2026-12-14T19:29:51+01:00**.

## 35. `LIVE-05` withdrawn — an athlete can never split a block (2026-12-14)

**Operator decision (2026-12-14, recorded in `t_6a7b62ad`):** an athlete can **never** split a
block; `LIVE-05` (manual split) is withdrawn entirely. `WKT-12` stands: the only block action on a
ride screen is `Next` — skip the current block. The athlete may also set more repeats before Start
(`WKT-06`), and nothing else changes the plan mid-ride. A scaling change is not a block split and
does not belong in this row (`WKT-29`). The ID is kept and not reused.

**The fact, read from the canvas on 2026-12-14 before the removal (Page 1, 167 roots, 596 interactions, 0 dangling):**

- **0 `Split` controls in the file.** No control shape named `split*`, no button text `Split`, no
  interaction mentioning a split (596 interactions swept).
- `04 Workout (gauge)`: only the two-slot `bottom-bar-2` — `Next` at 16 · `Pause` at 174; nothing
  between the stats and the bar.
- `L03 Ride`: the bar is `Pause` 168 × 48 at `32,20` and `Next` 144 × 48 at `400,20`.
- `L09 Notice rail`: the bar carries `Pause` only — no block action at all.
- What was still drawn was the **result** of the withdrawn action: the interval-list row `6 · Split ·
  manual · 206 W · 4:12` (`split-mark`, `split-num`, `split-name`, `split-target`,
  `split-duration`) on **eight** laptop frames — `L03 Ride`, `L03 Ride — 10 min`, `DSN-04 · Target
  in SIM — laptop ride`, `DSN-10 · No eligible Main — laptop ride`, `DSN-10 · Record only —
  laptop ride`, `DSN-10 · Cluster — peer catching up — laptop ride`, `DSN-14 · Paused — laptop`,
  `DSN-14 · Resuming — laptop` — and `Split · from Pixel 8` on `DSN-10 · Cluster — read-only ride —
  laptop ride` (nine laptop frames in all). `DSN-10 · Parity — laptop` stated that a split made on
  any member lands at the same elapsed time on all three. Four `Foundations` style-guide lines also
  named split pieces (`bars, split-marks, ticks, QR digits`; `code cells, count badges, split
  buttons`; two line-height notes). After the scale-stepper frames landed the same sweep read
  **170 roots / 626 interactions** and found the same `Split · manual` row on a tenth laptop frame,
  `DSN-15 · Scale at min — laptop` (`split-target` `103 W`), cloned from the template before the
  withdrawal was acted on.

**The documents.** `docs/requirements.md`: `LIVE-05` goes `must → withdrawn` with the operator's
reason; CAP-02 is 17 rows / 13 `must` / 0 `should` / 0 `could` / 4 `withdrawn`; the totals are 152
rows / 96 `must` / 41 `should` / 4 `could` / **11 `withdrawn`** → **141 active features** (162 with
the ten design features); a third-pass revision note records the withdrawal. `coverage-matrix.md`:
the `LIVE-05` row is `withdrawn` (frames `—`), CAP-02 is 13 counted / 13 shown / 0 partial; §3's
total is **130 counted features, 132 active feature IDs, 110 shown / 3 partial / 0 missing / 14
interaction only / 3 backlog, 87 %**; the withdrawn, partial, weakest-coverage and §5 `Lap` lines
were recut from the rows. `dsn-01-cap01-cap02-states.md` (item 7 and its correction) and
`page-order.md` (the 2026-12-11 night bullet) now record the withdrawal as well as the missing
controls. `roadmap.md`: the "one-action interval split" clause leaves the CAP-02 summary, CAP-02
drops to 13 High / 4 Low with 13 of 17 in v0.1, and v0.1 drops from 67 to 66 features; the
OpenProject story/point totals are reconciled in `t_9c5a1877`.

**Design and tracker follow-ups.**

- `t_fc55c07f` (Penpot, Page 1) — **done 2026-12-14:** the split leftovers of the withdrawn feature
  were removed — the `Split · manual` row on **nine** laptop frames (the original eight plus
  `DSN-15 · Scale at min — laptop`), `Split · from Pixel 8` on the read-only ride (ten laptop
  frames in all), the split clause on `DSN-10 · Parity — laptop`, and the four `Foundations` copy
  lines. On each of the ten queues the five `split-*` children were deleted and the planned
  `7 Cool-down` row moved `159 → 127`, matching the ten untouched laptop ride queues; no control was
  added and the bar keeps `Pause` and the one block action `Next`. Exports:
  `docs/penpot/exports/split-removal-*.png`; record: `fixes-2026-12-14-split-removal.md`.
- `t_9c5a1877` (OpenProject): mark WP 332 `LIVE-05` withdrawn with the operator's reason, update
  the feature rows that referenced `Split`, and regenerate `docs/openproject/work-packages.csv`.

**Verification.** The §2 rows were recounted after the edit: **161 feature rows — 110 shown,
3 partial (`TV-02`, `TV-06`, `TV-07`), 0 missing, 14 interaction only, 3 backlog, 11 withdrawn, 11
dropped, 9 `n/a`**; 110 + 3 + 14 + 3 = 130 counted; §3's nine rows sum to the total
(15 / 13 / 27 / 10 / 0 / 15 / 18 / 21 / 11). `LIVE-05` appears once in `requirements.md` as a row
and carries `withdrawn`; the remaining `Split` strings in the matrix are the historical evidence and
the withdrawal record.

**Canvas after the removal (2026-12-14, `t_fc55c07f`).** Page 1 reads **170 roots · 626 interactions
· 0 dangling** before and after. An all-root text+shape sweep finds **0 `Split` text strings** and
**0 `split-*` shapes**; the 31 remaining names containing split are the two-button dialog action-row
variants `row-split` / `row-split-rev` / `void-row-split-rev`, unrelated to `LIVE-05`. Ten laptop
queues lost 5 shapes each (50 in all), their planned `7 Cool-down` row moved `159 → 127` (box
`0,127 20×18` · `24,127 160×18` · `200,127 80×18` · `288,127 56×18`), `5/7 done` and the current
`SWEET SPOT` card unchanged, 0 overlaps inside each queue and no frame moved, resized or re-linked.
`DSN-10 · Parity — laptop` `line-3` now reads `Interval boundaries — fixed by the plan before Start;
every member reads the same boundaries and none is re-derived.`; the four `Foundations` lines were
rewritten without the word. Twelve frames were exported and read back:
`docs/penpot/exports/split-removal-*.png` (`fixes-2026-12-14-split-removal.md` carries the per-frame
measurements).


## 36. PLT-25 — the Error reports screen (2026-12-26)

**Operator (2026-12-26):** „Baue bitte einen Error Capture screen für die APK (ggf. für alle
Plattformen?) Das ist ein Feature und auch als solches zu sehen." The row **`PLT-25`** is added
to CAP-07 as a feature with its own screen on both clients.

**Design record, not a frame.** Penpot has been off since 2026-12-20 (no tab, no background
mode): no frame was drawn and none is claimed. The written design source is
`docs/penpot/dsn-09-diagnostics.md` → `Error reports — PLT-25` (decisions 9–12, approved
2026-12-26) with `docs/requirements.md` §8.13 and `docs/style-guide.md`; the surface is live in
`ui/src/screens/ErrorReports.ts`.

**What the row carries.** The matrix counts `PLT-25` inside CAP-07 (19 counted features, 15
shown, 4 interaction only) and gives it **`interaction only`**: the capture at the earliest user
code (Kotlin `Application` launch breadcrumb and uncaught handler, `MainActivity.onCreate`
report, Rust panic hook, `run()` error report) is runtime behaviour no static frame can show,
and the screen (Diagnostics row `Error reports · <count>` and the startup-failure entry, a
newest-first list with kind/time/message, a selectable report detail, `Copy` · `Export` ·
`Export all` · `Delete all`, the honest empty state, the `errors` section of the diagnostics
export) has a written record but no drawn frame. Drawing the two compositions (compact 390,
laptop 1440) is an **open design record** for a later Penpot pass.

**Counts.** §3's CAP-07 row is 19 features / 15 shown / 4 interaction only; the total is **131
counted features** (15 / 13 / 27 / 10 / 0 / 15 / 19 / 21 / 11), 109 shown / 4 partial / 0
missing / 15 interaction only / 3 backlog, shown share **86 %**. The tracker WP for `PLT-25`
(and its story) is a `follow-up:` of the PR — the listing snapshot this matrix's `WP` column
reads for the other rows is the 2026-12-14 one.

## 37. SYNC-18 — the short-ride Discard/Save dialog, and the 2026-12-20 re-plan (2026-12-29)

**What the row carries.** `docs/requirements.md` gained **`SYNC-18`** (CAP-06, `must`, v0.4) on
2026-12-29: a ride strictly under 5:00 wall clock, pauses included, raises a `Discard` / `Save`
dialog on the explicit `End workout` of the Paused card, on every session kind. `Discard` drops the
ride at once — not finalised, not stored, no history entry, no upload attempt, nothing queued, no
audit row, no tombstone; `Save` finalises once (DATA-02), syncs it (SYNC-01, SYNC-16) and opens the
summary. The core decides whether the dialog is required; the UI renders it and sends the choice.

**Why the row is `missing`.** No Penpot frame draws that dialog, and the audit of the frozen file
cannot credit one: `12`/`L10` Sync draw the queue and the audit log, `04`/`07`/`L03`/`L05` the ride
bars with `Paused`, but no dialog offers `Discard` / `Save` on the end of a short ride. Penpot has
been off since 2026-12-20, so the composition (phone 390 × 844 and laptop 1440 × 900) is an open
design record for a later Penpot pass. The tracker work package is **#847**: `[CAP-06] SYNC-18 — A
ride under five minutes asks Discard or Save when the athlete ends it`, Feature, `New`, High,
v0.4 — Connect, parent CAP-06 (#307), description byte-identical to the requirement row.

**`DEV-13` moves to `backlog`.** The tracker's 2026-12-20 re-plan moved `DEV-13` (#323) from v0.3
to the `Backlog` version at `Low`; the row keeps its evidence (`DSN-01 · Devices — roles and
states`, `L08 Devices` draw the transport choice) but by the matrix's own rule a `could` row with
no v1 commitment is `backlog`, counted as neither `shown` nor a gap.

**Counts.** §3's CAP-06 row is now 16 features / 13 shown / 1 missing / 2 interaction only and
CAP-01 15 / 12 shown / 3 backlog; the total is **132 counted features** (15 / 13 / 27 / 10 / 0 /
16 / 19 / 21 / 11), 108 shown / 4 partial / 1 missing / 15 interaction only / 4 backlog, shown
share **85 %**. The `PLT-25` row's WP cell now reads `—` (no tracker WP yet is still true — the
row is not cut) and the 161 feature/work-package pairs were re-checked against the listing of
2026-12-29T19:24:42+01:00 (410 rows).

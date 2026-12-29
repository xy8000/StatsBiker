# DSN-07 — sync surface

Delivery for the design feature `DSN-07` (CAP-06, v0.4 — Connect), OpenProject WP 807.
Basis: the WP's *What must be designed* list; the two existing screens `12 Sync` and
`L10 Sync` were **extended, not duplicated**. Every number below was read back from the file;
every frame was exported once after its last edit.

## What the two screens carry now

| | phone `12 Sync` | laptop `L10 Sync` |
|---|---|---|
| header | `cmp / screen-header-phone` instance, title *Intervals.icu*, action slot `⟳` = sync now | `cmp / screen-header` instance, subtitle = the aggregate state |
| state line | `Connected · synced 4 min ago · 1 conflict` | same, as the header subtitle |
| category toggles | 4 rows, 358×56 at y 184/240/296/352 — unchanged | 4 rows, 1152×56 at y 112/168/224/280 with dividers — unchanged |
| queue | overline `QUEUE` at 16,472 + 4 state rows 358×44 at 490…666 | overline `QUEUE` at 264,408 + 4 rows 1152×56 at 428…652 with dividers |
| athlete values | `cmp / segmented-3` 358×40 at 16,700 — Off / Download / Two-way | `cmp / segmented-3` 300×40 at 264,684 |
| audit log | — (entry is the laptop link) | `Audit log ›` text link at 264,756 |
| actions | `Disconnect · 2 rides unsynced`, 16,772 | `Sync now` 200×40 at 1216,756, `Disconnect · 2 rides unsynced` at 1216,812 |

Queue rows: label 13/600 `#F2F5F9`, meta 11/400 `#A7B1C0`, state chip 120×24 right-aligned
(x 238 on the phone, x 1032 in the laptop row).

| row | state | meta |
|---|---|---|
| Metadata (FTP, max HR) | Conflict | `FTP 285 vs 292 W · open ›` |
| Workout download | Queued | `3 workouts · next attempt in 2 h` |
| Workout library | Uploading | `12 of 84 · 45 s left` |
| Ride upload | Failed | `HTTP 429 · next attempt 15:10` |

The five WP states are all visible on the screen: synced in the state line, the other four on
the rows.

*Superseded 2026-12-15: the live queue carries five rows — see the 2026-12-15 section at the end
of this file.*

## New masters

- **`cmp / sync-state-chip`** — variant container, property `State` = `Synced` · `Queued` ·
  `Uploading` · `Conflict` · `Failed`. 120×24, r999, fill `#1F2630`, dot 6×6 at 12,9, label
  12/600 at 22 `#A7B1C0`. Dot colour: synced `#3DD68C`, queued `#A7B1C0`, uploading `#5B8CFF`,
  conflict `#F5A524`, failed `#FF6B6B`. 9 instances (4 phone rows, 4 laptop rows, 1 canary that
  was deleted).
- **`cmp / segmented-3`** — 358×40, r8 `#161B22`, three 119/119/120 options, labels
  Off / Download / Two-way, active = Two-way (brand fill, `#0B1020` label). One master for both
  clients; the laptop instance is resized to 300 with 100 px options.

## Frames (band C6, page-order.md)

| frame | x, y | what it shows |
|---|---|---|
| `DSN-07 · Conflict — phone` | 0, 37 200 | `12 Sync` behind a scrim and a sheet: FTP 285 W on this device vs 292 W at Intervals.icu, `Keep local` / `Keep remote` / `Detach`, and the audit-log consequence in the body |
| `DSN-07 · Upload failed — retry and repair — phone` | 414, 37 200 | HTTP 429, next attempt 15:10 (in 2 h), attempts 4 of 5, 3 rides waiting; `Retry now` / `Repair`, footnote that repair re-uploads from the local copy and resets the backoff |
| `DSN-07 · Disconnect — queue — phone` | 828, 37 200 | what happens to the queue before the tap: 2 rides still pending, 3 queued workouts, retry pending automatically; `Keep connected` (brand) / `Disconnect` (danger) |
| `DSN-07 · Audit log — laptop` | 1488, 37 200 | 7 entries, time · destination · category · event · result, 412 entries over 7 days, `Export log` |
| `DSN-07 · Credential rejected — phone` | 0, 38 200 | HTTP 401 on the saved key, key `•••• 7f2a`, state Paused, `Replace key` / `Turn sync off` |

The four phone frames use the `12 Sync` clone as their backdrop, so the modal always shows the
queue row it came from.

## Decisions on the WP's open questions

1. **State in the switches or in a queue section?** A separate queue section. A switch answers
   "is this category on"; it cannot also answer "how far is it" or "what is waiting". The
   aggregate (`1 conflict`) sits in the state line, where a rider looks first.
2. **How is a conflict entered — ride row or sync screen?** Both, same destination: the queue
   row's meta ends in `open ›`, and the sheet is the same component set either way. A ride row in
   history opens the same sheet with the ride's own fields.
3. **Repair per ride, per destination or global?** Per ride and per destination. The sheet
   offers it for the failed row it belongs to; a global "repair" would silently re-send work the
   rider has not looked at.
4. **How to explain "retries in 2 h" without a modal?** In the row meta (`next attempt in 2 h`)
   plus the chip. No modal — a backoff is a state, not an event, so it must not interrupt.
5. **What must `Disconnect` say before it is pressed?** The queue counts and the fate of the
   data: it stays on the device as local only, uploads when the queue runs again, nothing is deleted. The label itself
   carries the count (`Disconnect · 2 rides unsynced`) so the sheet is never the first warning.

## Gaps reported, not drawn

- **`cmp / sheet`** — no master for the modal shell. The three dialogs copy the `notice-dialog`
  numbers (358 wide, r12, `#1F2630`, 16 padding, 44-high actions) but need 2–3 actions and a
  field list, which the fixed 2-action `cmp / notice-dialog` cannot carry. Recommend a sheet
  master with a 1–3 action row before a fourth dialog is drawn.
- **`cmp / toggle`** — the four category switches in both screens are still hand-drawn
  (44×24 track + 20 knob). Every screen that shows a preference redraws them.
- **`cmp / log-row`** — the audit-log table is text rows at fixed x offsets; a second table
  (per-ride log, DSN-09) would duplicate the column layout.

Returning from the audit log keeps the origin it was entered from: the sync surface keeps
Settings as its back target (and the ride details keep the same historical ride), so the audit
log's back chevron never overwrites where Sync or a ride was opened from (issue 409).

## 2026-12-12 — destinations (SYNC-10 / SYNC-11)

`12 Sync` and `L10 Sync` were extended in place; neither frame moved.

| | phone `12 Sync` | laptop `L10 Sync` |
|---|---|---|
| frame | `0, 9524` · 390 × 1056 (was 844) | `0, 19280` · 1440 × 1116 (was 900) |
| header | title `Sync` | title `Sync`, subtitle `1 conflict · 3 waiting` |
| destinations | `DESTINATIONS` 16,9604; three `cmp / list-tile` 358 × 72 at 9624 / 9704 / 9784 | `DESTINATIONS` 264,19368; three `cmp / pref-row-wide` 1152 × 56 at 19392 / 19448 / 19504 |
| categories | four `cmp / toggle-row` 358 × 56 at 9968 / 10024 / 10080 / 10136 | four 1152 × 56 at 19688 / 19744 / 19800 / 19856 |
| queue | four 358 × 44 rows at 10226 / 10270 / 10314 / 10358 | four `cmp / queue-row` 1152 × 56 at 19952 / 20008 / 20064 / 20120 |

The existing `Intervals.icu` destination stays; the two new entries are Strava and Garmin.

| destination | state | identity |
|---|---|---|
| `Intervals.icu` | Connected | `synced 4 min ago` |
| `Strava` | Connected | `upload 2847193642 · ride 8f3c2a1b` |
| `Garmin Connect` | Connected | `Pull-only · JSON, FIT` |

**One state, one truth (12-12).** Garmin read `Not connected` while its queue row said
`importing 12 of 40` — a destination that is importing is connected. Both `dest-garmin` tiles now
say `Connected` with Strava's treatment (phone dot `#3DD68C`, chip label `12/600` `#A7B1C0`;
laptop value `13/400` `#A7B1C0`), and the `Pull-only · JSON, FIT` meta stays. Neither tile moved:
phone 358 × 72 at 16,9784 (label box 246,9798 · 96 × 44), laptop 1152 × 56 at 264,19504 (value
box 564,19504 · 828 × 56). The import queue rows are untouched. Export diff, one edit each:
`12 Sync` 212 px in 32,276→306,301, `L10 Sync` 147 px in 1313,246→1341,256 — both inside the
Garmin tile, so 43/71 text nodes and 1/8 text overlaps are unchanged, roots 127 with 0 root
overlaps either side.

**Rate limit is one row, not a sentence.** The Strava queue row (`Strava upload`) carries
`Later · next attempt 15:10` under a `Queued` chip — the same label/meta/chip language as the
three older rows.

Four new `cmp / pref-row-wide` instances (three destinations plus the field-mapping entry) and
three `cmp / list-tile` instances; no new master.

### Field mapping — `DSN-07 · Field mapping — Strava — phone`

`414, 9524` · 390 × 340. Header `Field mapping`, overline `STRAVA · FIELDS SENT` at 430,9604,
four `cmp / toggle-row` 358 × 56 at 430,9624 / 9680 / 9736 / 9792.

| field | source written | opt-out |
|---|---|---|
| Name | `Ride title` | On |
| Description | `Ride notes` | **Off** |
| Privacy | `Private` | On |
| Sport type | `Ride` | On |

Only Strava is mapped: it is the outbound destination, the one place where the athlete chooses
what is sent. Garmin is pull-only — its fields arrive from Garmin, so there is no pre-import
field to opt out of.

The entry row is `Field mapping · Strava · 3 of 4` — 358 × 56 at 16,9880 on the phone and
1152 × 56 at 264,19592 on the laptop. Counts: 17 text nodes, 0 text overlaps; the frame sits
24 px right of `12 Sync` and adds no root overlap (5 before, 5 after).

## 2026-12-15 — the queue is five rows (live `12 Sync` / `L10 Sync`)

The four-row table at the top of this file is the 2026-12-04 record. Read live in `V01.1` on
2026-12-15, both frames carry five queue rows; every label and meta below is copied from the
canvas.

| row | chip | meta |
|---|---|---|
| Metadata (FTP, max HR) | Conflict | `FTP 285 vs 292 W · 1 field differs · open ›` |
| Workout download | Queued | `3 workouts · next attempt in 2 h` |
| Workout library | Uploading | `12 of 84 · 45 s left` |
| Strava upload | Queued | `Later · next attempt 15:10` |
| Garmin Connect | Importing | `importing 12 of 40 · cancel?` |

- `Ride upload` / `Failed` / `HTTP 429 · next attempt 15:10` is no longer a queue row. The 429
  state lives in `DSN-07 · Upload failed — retry and repair — phone`; `Ride upload` survives on
  the phone only as the fourth category switch (`sync-upload`, 358 × 56 at 16, 47604). The rows
  now cover Conflict, Queued, Uploading and Importing; `Failed` is not on either queue.
- Geometry (live): phone `12 Sync` (`0, 46992` · 390 × 1100) — `QUEUE` overline at 16,47676;
  five `row-*-state` boards 358 × 44 at frame-relative y 702 / 746 / 790 / 834 / 878 (page y
  47694 / 47738 / 47782 / 47826 / 47870). Laptop `L10 Sync` (`438, 54268` · 1440 × 1172) —
  `QUEUE` at 702,54916; five flex `row-*-q` boards 1152 × 56 at frame-relative y 672 / 728 / 784
  / 840 / 896 (page y 54940 / 54996 / 55052 / 55108 / 55164). Labels 13/600 `#F2F5F9`, metas
  11/400 `#A7B1C0`, chip `cmp / sync-state-chip` 120 × 24 at row-relative x 238 (phone) and 1032
  (laptop). Every meta string is present on both frames.
- **Phone metadata row meta — added 2026-12-15 (was missing).** `row-metadata-state` on `12 Sync`
  had two children only (`label` + `cmp / sync-state-chip`); no `meta` text node existed, so the
  row showed `Metadata (FTP, max HR)` + `Conflict` with no second line while `row-metadata-q` on
  `L10 Sync` carried `FTP 285 vs 292 W · 1 field differs · open ›` (702, 54970 · 900 × 14). The
  missing node was cloned from the sibling `meta` in `row-download-state` and written with the
  laptop copy: `meta`, text `FTP 285 vs 292 W · 1 field differs · open ›`, 11/400
  `sourcesanspro` `#A7B1C0` (token `color.text.secondary`), lineHeight 1.2, align left,
  verticalAlign center, growType fixed, 230 × 14 at row-relative 0, 20. Read back on the canvas:
  children `label` / `meta` / `cmp / sync-state-chip`; ink `textBounds` 179.81 × 14.24 at page
  16, 47713.78 — one line inside the 230 box (laptop ink 179.81 too), 3.74 px below the label
  ink bottom (47712.88) and 58 px left of the chip box (page x 254–374), so no overlap. Other
  four rows, both chips and the frame box (390.000009 × 1100) unchanged.
- **Not the same row on the DSN-07 phone backdrops.** The `background` board of the four DSN-07
  phone dialogs holds an older four-row clone of the sync screen (844 high, `Ride upload` /
  `HTTP 429 · next attempt 15:10`), so its `row-metadata-state` also has no meta. It is a frozen
  backdrop behind a scrim and a pre-five-row copy, not `12 Sync`; left as found.
- **`Importing` is not a drawn chip.** The chip block at `2998, 1992` holds five 120 × 24 chips
  (Synced `#3DD68C`, Queued `#A7B1C0`, Uploading `#5B8CFF`, Conflict `#F5A524`, Failed
  `#FF6B6B`); both `Importing` instances are the Uploading chip with the label overridden and
  keep the `#5B8CFF` dot. Live instance count on the two frames is 10 (5 phone, 5 laptop).

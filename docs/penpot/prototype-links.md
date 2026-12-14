# Prototype links — the clickable flow on `Page 1`

2026-12-13 22:12, updated 2026-12-14. `Page 1`, 167 root boards, 17 905 shapes. Every link is a click
interaction — `navigate-to`, `open-overlay` or `close-overlay` — on the visible control itself: a
button, a row, a tab, a nav item or the sheet's ✕/`Cancel`. Never on the screen board. The
2026-12-13 overflow-menu pass (see `menu-overlay.md`) wired 56 `menu-slot`/`menu` controls to two new
overlay boards and retired `05 Summary`'s hand-built `menu-popover`: **443 → 506** interactions. The
pause pass that followed wired **29 dead `Pause` controls** to `DSN-14 · Paused`: **506 → 535**. The
rail-and-tabs pass that followed wired **15 rail items and 11 tabs**: **535 → 561**, and the
dialog-and-sheet pass wired **35 exits** (Cancel / ✕ / primary / Done / Retry / Export): **561 →
596**. On 2026-12-14 the **30 missing documented links** were restored: **596 → 626**. The per-frame
list below is the 2026-12-14 re-read, not an edit of the previous one.

## Counts

| | interactions |
|---|---:|
| before the 2026-12-12 link pass | **5** — all on `L06 Setup`'s five permission `row-hit`s → `L07 Settings` (untouched) |
| after that pass | **70** |
| after the port pass and the dialog rounds (measured 2026-12-13, that pass) | **467** — 428 navigate · 25 open · 14 close |
| after that pass — 21 restored | **488** — 438 navigate-to · 29 open-overlay · 21 close-overlay |
| re-read at the start of the overflow-menu pass (2026-12-13 21:54) | **443** — 403 · 29 · 11 |
| after the two overflow boards | **451** — 409 · 31 · 13 |
| after the 56 visible menu slots | **507** — 409 · 85 · 13 |
| after retiring `05 Summary`'s `menu-popover` (final re-read 21:58) | **506** — 408 navigate-to · 85 open-overlay · 13 close-overlay |
| after the 29 `Pause` controls (re-read 22:10) | **535** — 437 navigate-to · 85 open-overlay · 13 close-overlay |
| after the 15 rail items and 11 tabs (re-read) | **561** — 463 navigate-to · 85 open-overlay · 13 close-overlay |
| after the 35 dialog and sheet exits (re-read) | **596** — 477 navigate-to · 85 open-overlay · 34 close-overlay |
| after restoring the 30 missing documented links (re-read 2026-12-14) | **626** — 507 navigate-to · 85 open-overlay · 34 close-overlay |
| dangling (no destination, or destination not in the tree) | **0** |
| frames carrying at least one link | **151 of 167** |

A `close-overlay` carries no destination by design: it dismisses the dialog it sits in. Only
`navigate-to` and `open-overlay` are checked against the root boards.

**The 488 record did not reproduce at the start of the overflow-menu pass — cause found, gap closed
2026-12-14.** At 21:54 on 2026-12-13 the file measured 443 — 35 navigate-to and 10 close-overlay
fewer than the record, open-overlay unchanged at 29. The cause is `t_b78b5855` (masters → flow):
moving each master's children into group blocks rebuilt those children inside every instance and
dropped the interactions that sat on them (no master carries an interaction itself). Fourteen phone
frames lost their only link, the `cmp / sheet` instances lost their exits and confirms, and sixteen
more frames lost one link each. The dialog-and-sheet pass re-established 15 of the 45 (the ten sheet
close-overlay exits and five sheet confirm navigations) while adding its own 35 links; the remaining
**30 navigate-to links** were put back on 2026-12-14 (see *Restored — 2026-12-14* below). The 488
documented set is now complete — all 488 documented links are present — and the page reads **626** =
488 + 138 post-record links from the overflow-menu, pause, rail/tabs and dialog passes. Every one of
the 30 targets existed; no row pointed at a missing shape. **0 dangling.**

## Per frame (measured, not maintained by hand)

Fresh re-read 2026-12-14 after the link restoration: **151 frames carry at least one link, 626
links in total**. Each number is that frame's own interaction count.

`01 Home` 8 · `02 Choose workout` 7 · `03 Pre-ride check` 4 · `04 Workout (gauge)` 3 ·
`05 Summary` 4 · `07 Free ride` 1 · `08 Setup` 1 · `08 Setup · Continue — phone` 1 ·
`09 Settings` 5 · `10 Pair device` 2 · `11 Notice dialog` 2 · `12 Sync` 2 · `13 History` 10 ·
`DSN-01 · Add device — laptop` 8 · `DSN-01 · Device fault — laptop` 10 ·
`DSN-01 · Devices — roles and states` 10 · `DSN-01 · Pair — failed` 2 ·
`DSN-01 · Pair — nearby and role` 1 · `DSN-01 · Pair — nothing found` 2 ·
`DSN-01 · Pair — scanning` 2 · `DSN-01 · Source switch — laptop ride` 1 ·
`DSN-02 · Gap token — phone stats` 1 · `DSN-02 · Locked — ride continues` 1 ·
`DSN-02 · Reconnect — phone workout` 1 · `DSN-02 · Reconnected — laptop ride` 1 ·
`DSN-02 · Stale — laptop free ride` 1 · `DSN-02 · Stale — laptop ride` 1 ·
`DSN-02 · Stale — phone free ride` 1 · `DSN-02 · Stale — phone workout` 1 ·
`DSN-03 · Notice dialog — phone` 2 · `DSN-03 · Notice expanded — laptop` 2 ·
`DSN-03 · Notice icon — phone gauge` 1 · `DSN-03 · Rail — laptop ride` 1 ·
`DSN-03 · Rail — three notices` 1 · `DSN-03 · Recoverable — phone` 2 ·
`DSN-03 · Resolved — phone` 1 · `DSN-03 · Setpoint — laptop ride` 1 ·
`DSN-03 · Warm-up — tone and icon` 1 · `DSN-04 · Detail — laptop` 7 ·
`DSN-04 · Detail — phone` 1 · `DSN-04 · Detail — repeat 4` 1 ·
`DSN-04 · Planned — one tap to detail` 1 · `DSN-04 · Pre-start — plan agrees` 1 ·
`DSN-04 · Target in SIM — laptop ride` 1 · `DSN-05 · Blocks sheet — phone` 2 ·
`DSN-05 · Zones — phone` 1 · `DSN-06 · Duplicate ride — laptop` 8 ·
`DSN-06 · Merged ride — laptop` 7 · `DSN-06 · No rides match — phone` 5 ·
`DSN-06 · Ride actions — phone` 4 · `DSN-06 · Rides filtered — phone` 7 ·
`DSN-07 · Audit log — laptop` 7 · `DSN-07 · Conflict — phone` 5 ·
`DSN-07 · Credential rejected — phone` 4 · `DSN-07 · Disconnect — queue — phone` 4 ·
`DSN-07 · Field mapping — Strava — phone` 1 ·
`DSN-07 · Upload failed — retry and repair — phone` 4 · `DSN-08 · Backup & restore — laptop` 8 ·
`DSN-08 · Backup & restore — phone` 1 · `DSN-08 · Data & privacy — laptop` 7 ·
`DSN-08 · Data & privacy — phone` 1 · `DSN-08 · Delete old rides — laptop` 9 ·
`DSN-08 · Delete old rides — phone` 3 · `DSN-08 · Heart-rate zones — laptop` 7 ·
`DSN-08 · Heart-rate zones — phone` 2 · `DSN-08 · Permissions — phone` 1 ·
`DSN-08 · Retention — laptop` 8 · `DSN-08 · Retention — phone` 2 ·
`DSN-09 · Connection log — laptop` 8 · `DSN-09 · Connection log — phone` 2 ·
`DSN-09 · Diagnostics — laptop` 8 · `DSN-09 · Diagnostics — phone` 2 ·
`DSN-09 · No ride logged — phone` 1 · `DSN-10 · Cluster — claim conflict — laptop` 7 ·
`DSN-10 · Cluster — controller change — laptop` 7 ·
`DSN-10 · Cluster — controller change — phone` 1 · `DSN-10 · Cluster — failover — laptop` 7 ·
`DSN-10 · Cluster — laptop` 7 · `DSN-10 · Cluster — link step — laptop` 7 ·
`DSN-10 · Cluster — link step — phone` 1 · `DSN-10 · Cluster — no quorum — laptop` 7 ·
`DSN-10 · Cluster — pairing request — laptop` 7 ·
`DSN-10 · Cluster — pairing request — phone` 1 ·
`DSN-10 · Cluster — peer catching up — laptop ride` 1 ·
`DSN-10 · Cluster — peripheral lost — laptop` 7 ·
`DSN-10 · Cluster — peripheral lost — phone` 1 · `DSN-10 · Cluster — phone` 1 ·
`DSN-10 · Cluster — proposal — laptop` 7 · `DSN-10 · Cluster — read-only ride — laptop ride` 1 ·
`DSN-10 · Cluster — read-only — laptop` 7 · `DSN-10 · Cluster — reconverged — laptop` 7 ·
`DSN-10 · Cluster — restored — laptop` 7 · `DSN-10 · Cluster — share blocked — laptop` 7 ·
`DSN-10 · Cluster — take over — laptop` 7 · `DSN-10 · No eligible Main — laptop ride` 1 ·
`DSN-10 · Parity — laptop` 7 · `DSN-10 · Record only — laptop ride` 1 ·
`DSN-10 · Take over — confirm — laptop` 9 · `DSN-11 · Export failed — laptop` 11 ·
`DSN-11 · Export failed — phone` 4 · `DSN-11 · Export — laptop` 11 ·
`DSN-11 · Export — phone` 4 · `DSN-11 · Exported — laptop` 10 · `DSN-11 · Exported — phone` 3 ·
`DSN-11 · Exporting — laptop` 10 · `DSN-11 · Exporting — phone` 3 · `DSN-11 · File — laptop` 5 ·
`DSN-12 · Library error — laptop` 1 · `DSN-12 · Library error — phone` 1 ·
`DSN-13 · Enter the code — phone` 1 · `DSN-13 · Incompatible peer — phone` 2 ·
`DSN-13 · Pair a device — phone` 1 · `DSN-13 · Trusted devices — laptop` 8 ·
`DSN-14 · Paused — laptop` 2 · `DSN-14 · Paused — phone` 2 ·
`DSN-14 · Paused — phone free ride` 2 · `DSN-14 · Resuming — laptop` 1 ·
`DSN-14 · Resuming — phone` 1 · `DSN-14 · Resuming — phone free ride` 1 · `L01 Workouts` 11 ·
`L02 Ready to ride` 8 · `L03 Ride` 2 · `L03 Ride — 10 min` 1 · `L04 Summary` 10 ·
`L05 Free ride` 1 · `L06 Setup` 11 · `L06 Setup · Continue — laptop` 6 · `L07 Settings` 10 ·
`L08 Devices` 7 · `L09 Notice rail` 2 · `L10 Sync` 8 · `L11 Summary details` 8 ·
`L12 History` 12 · `dialog / Detach — phone` 2 · `dialog / Disconnect sync — phone` 2 ·
`dialog / Forget device — laptop` 2 · `dialog / Keep local — phone` 2 ·
`dialog / Keep remote — phone` 2 · `dialog / Merge ride — laptop` 2 ·
`dialog / Repair — phone` 2 · `dialog / Replace key — phone` 2 · `dialog / Restore — laptop` 2 ·
`dialog / Turn sync off — phone` 2 · `menu / Overflow — laptop` 4 ·
`menu / Overflow — phone` 4 · `sheet / Add device — laptop` 10 ·
`sheet / Change role — laptop` 10 · `sheet / Export — laptop` 10 · `sheet / Export — phone` 4 ·
`sheet / Pair as control — laptop` 10 · `sheet / Pair as control — phone` 3.

Every frame listed under `DSN-02`/`DSN-03`/`DSN-10` above owns its link because it carries a `Pause`
control; `L09 Notice rail` and `DSN-03 · Notice expanded — laptop` carry two (the rail pair and the bar).
The four hidden menu slots and the six `DSN-14` backdrops still carry none — see below.

## Table — the links written in the passes

Shape paths are `parent>child` inside the frame; a bare name is a direct child. This table records the
rows a pass wrote deliberately, not all 626 links: the rest are a control's own back / rail / tab /
bottom-bar link, repeated per frame and listed by count above.

| frame | target shape | action | destination |
| --- | --- | --- | --- |
| `01 Home` | `cmp / screen-header-phone>action-slot` | click → navigate-to | `09 Settings` |
| `01 Home` | `button-primary / Start workout` | click → navigate-to | `02 Choose workout` |
| `01 Home` | `button-secondary / Free ride` | click → navigate-to | `07 Free ride` |
| `01 Home` | `tab-bar>tab-workouts` | click → navigate-to | `02 Choose workout` |
| `01 Home` | `tab-bar>tab-history` | click → navigate-to | `13 History` |
| `02 Choose workout` | `cmp / screen-header-phone>back-block` | click → navigate-to | `01 Home` |
| `02 Choose workout` | `cmp / screen-header-phone>action-slot` | click → navigate-to | `09 Settings` |
| `02 Choose workout` | `row-own-sweet-spot-3x10` | click → navigate-to | `03 Pre-ride check` |
| `03 Pre-ride check` | `cmp / screen-header-phone>back-block` | click → navigate-to | `02 Choose workout` |
| `03 Pre-ride check` | `cmp / screen-header-phone>action-slot` | click → navigate-to | `09 Settings` |
| `03 Pre-ride check` | `bottom-bar>slot-secondary` | click → navigate-to | `02 Choose workout` |
| `03 Pre-ride check` | `bottom-bar>slot-primary` | click → navigate-to | `04 Workout (gauge)` |
| `04 Workout (gauge)` | `bottom-bar>slot-primary` (`Pause`) | click → navigate-to | `DSN-14 · Paused — phone` |
| `04 Workout (gauge)` | `gauge>cmp / notice-badge` | click → navigate-to | `11 Notice dialog` |
| `07 Free ride` | `bar-surface>cmp / button-primary` (`Pause`) | click → navigate-to | `DSN-14 · Paused — phone free ride` |
| `DSN-14 · Paused — phone` | `cmp / dialog — form>actions>row-split>btn-1` | click → navigate-to | `05 Summary` |
| `DSN-14 · Paused — phone` | `cmp / dialog — form>actions>row-split>btn-2` | click → navigate-to | `DSN-14 · Resuming — phone` |
| `DSN-14 · Resuming — phone` | `cmp / dialog — form` | after-delay 5 000 ms → navigate-to | `04 Workout (gauge)` |
| `DSN-14 · Paused — phone free ride` | `cmp / dialog — form>actions>row-split>btn-1` | click → navigate-to | `05 Summary` |
| `DSN-14 · Paused — phone free ride` | `cmp / dialog — form>actions>row-split>btn-2` | click → navigate-to | `DSN-14 · Resuming — phone free ride` |
| `DSN-14 · Resuming — phone free ride` | `cmp / dialog — form` | after-delay 5 000 ms → navigate-to | `07 Free ride` |
| `05 Summary` | `cmp / screen-header-phone>action-slot` | click → navigate-to | `09 Settings` |
| `05 Summary` | `menu` | click → open-overlay | `menu / Overflow — phone` |
| `05 Summary` | ~~`menu-popover>item-export`~~ | retired 2026-12-13 | the board is deleted; the destination is the overlay's `item-export` row |
| `05 Summary` | `bottom-bar>slot-primary` | click → navigate-to | `13 History` |
| `05 Summary` | `bottom-bar>slot-secondary` | click → navigate-to | `01 Home` |
| `09 Settings` | `cmp / screen-header-phone>back-block` | click → navigate-to | `01 Home` |
| `09 Settings` | `hr-zones-row` | click → navigate-to | `DSN-08 · Heart-rate zones — phone` |
| `09 Settings` | `paired-devices-row` | click → navigate-to | `10 Pair device` |
| `09 Settings` | `intervals-row` | click → navigate-to | `12 Sync` |
| `09 Settings` | `privacy-data-row` | click → navigate-to | `DSN-08 · Data & privacy — phone` |
| `13 History` | `cmp / screen-header-phone>action-slot` | click → navigate-to | `09 Settings` |
| `13 History` | `tab-bar>tab-home` | click → navigate-to | `01 Home` |
| `13 History` | `tab-bar>tab-workouts` | click → navigate-to | `02 Choose workout` |
| `13 History` | `row-ride-1` | click → navigate-to | `DSN-06 · Ride actions — phone` |
| `DSN-11 · Export — phone` | `sheet>close` | click → navigate-to | `05 Summary` |
| `DSN-11 · Export — phone` | `sheet>cancel` | click → navigate-to | `05 Summary` |
| `L01 Workouts` | `cmp / nav-rail>nav-item-1` | click → navigate-to | `L03 Ride` |
| `L01 Workouts` | `cmp / nav-rail>nav-item-3` | click → navigate-to | `L12 History` |
| `L01 Workouts` | `cmp / nav-rail>nav-item-4` | click → navigate-to | `L08 Devices` |
| `L01 Workouts` | `cmp / nav-rail>nav-item-5` | click → navigate-to | `L07 Settings` |
| `L01 Workouts` | `row-own-sweet-spot-3x10` | click → navigate-to | `L02 Ready to ride` |
| `L02 Ready to ride` | `cmp / screen-header>back` | click → navigate-to | `L01 Workouts` |
| `L02 Ready to ride` | `action-back` | click → navigate-to | `L01 Workouts` |
| `L02 Ready to ride` | `action-go` | click → navigate-to | `L03 Ride` |
| `L02 Ready to ride` | `cmp / nav-rail>nav-item-1` | click → navigate-to | `L03 Ride` |
| `L02 Ready to ride` | `cmp / nav-rail>nav-item-2` | click → navigate-to | `L01 Workouts` |
| `L02 Ready to ride` | `cmp / nav-rail>nav-item-3` | click → navigate-to | `L12 History` |
| `L02 Ready to ride` | `cmp / nav-rail>nav-item-4` | click → navigate-to | `L08 Devices` |
| `L02 Ready to ride` | `cmp / nav-rail>nav-item-5` | click → navigate-to | `L07 Settings` |
| `L03 Ride` | `cmp / ride-topbar>exit` | click → navigate-to | `L02 Ready to ride` |
| `L03 Ride` | `bottom-bar>pause` | click → navigate-to | `DSN-14 · Paused — laptop` |
| `DSN-14 · Paused — laptop` | `cmp / dialog — form>actions>row-split>btn-1` | click → navigate-to | `L04 Summary` |
| `DSN-14 · Paused — laptop` | `cmp / dialog — form>actions>row-split>btn-2` | click → navigate-to | `DSN-14 · Resuming — laptop` |
| `DSN-14 · Resuming — laptop` | `cmp / dialog — form` | after-delay 5 000 ms → navigate-to | `L03 Ride` |
| `L04 Summary` | `action-details` | click → navigate-to | `L11 Summary details` |
| `L04 Summary` | `action-done` | click → navigate-to | `L12 History` |
| `L04 Summary` | `action-quit` | click → navigate-to | `L01 Workouts` |
| `L04 Summary` | `cmp / button-secondary` | click → navigate-to | `DSN-09 · Connection log — laptop` |
| `L04 Summary` | `cmp / nav-rail>nav-item-1` | click → navigate-to | `L03 Ride` |
| `L04 Summary` | `cmp / nav-rail>nav-item-2` | click → navigate-to | `L01 Workouts` |
| `L04 Summary` | `cmp / nav-rail>nav-item-3` | click → navigate-to | `L12 History` |
| `L04 Summary` | `cmp / nav-rail>nav-item-4` | click → navigate-to | `L08 Devices` |
| `L04 Summary` | `cmp / nav-rail>nav-item-5` | click → navigate-to | `L07 Settings` |
| `DSN-01 · Devices — roles and states` | `cmp / detail-panel>panel-footer>btn-forget` | click → open-overlay | `dialog / Forget device — laptop` |
| `DSN-01 · Devices — roles and states` | `cmp / detail-panel>panel-footer>btn-change-role` | click → open-overlay | `sheet / Change role — laptop` |
| `DSN-01 · Device fault — laptop` | `cmp / detail-panel>panel-footer>btn-forget` | click → open-overlay | `dialog / Forget device — laptop` |
| `DSN-01 · Device fault — laptop` | `cmp / detail-panel>panel-footer>btn-change-role` | click → open-overlay | `sheet / Change role — laptop` |
| `DSN-03 · Recoverable — phone` | `cmp / notice-dialog>actions>action-secondary` (`Dismiss`) | click → navigate-to | `DSN-03 · Resolved — phone` |
| `DSN-08 · Delete old rides — phone` | `cmp / notice-dialog>actions>action-primary` | click → navigate-to | `DSN-08 · Data & privacy — phone` |
| `DSN-08 · Delete old rides — phone` | `cmp / notice-dialog>actions>action-secondary` | click → navigate-to | `DSN-08 · Retention — phone` |
| `dialog / Detach — phone` | `card>actions>action-primary` | click → navigate-to | `DSN-07 · Disconnect — queue — phone` |
| `dialog / Detach — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Replace key — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Replace key — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Repair — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Repair — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Keep local — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Keep local — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Keep remote — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Keep remote — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Disconnect sync — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Disconnect sync — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Turn sync off — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Turn sync off — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `menu / Overflow — phone` | `scrim` | click → close-overlay | — |
| `menu / Overflow — phone` | `menu-card>item-export` | click → navigate-to | `DSN-11 · Export — phone` |
| `menu / Overflow — phone` | `menu-card>item-sync` | click → navigate-to | `12 Sync` |
| `menu / Overflow — phone` | `menu-card>item-diagnostics` | click → navigate-to | `DSN-09 · Diagnostics — phone` |
| `menu / Overflow — laptop` | `scrim` | click → close-overlay | — |
| `menu / Overflow — laptop` | `menu-card>item-export` | click → navigate-to | `DSN-11 · Export — laptop` |
| `menu / Overflow — laptop` | `menu-card>item-sync` | click → navigate-to | `L10 Sync` |
| `menu / Overflow — laptop` | `menu-card>item-diagnostics` | click → navigate-to | `DSN-09 · Diagnostics — laptop` |
| 56 frames | their own `menu-slot` / `menu` (the slot inside `cmp / screen-header`, or the phone `menu` board) | click → open-overlay | `menu / Overflow — phone` (390-wide frames) / `menu / Overflow — laptop` (1440-wide) |
| 29 controls in 25 frames | the `Pause` hit shape (see the list under this table) | click → navigate-to | `DSN-14 · Paused — phone` (11) / `DSN-14 · Paused — phone free ride` (1) / `DSN-14 · Paused — laptop` (17) |
| 11 tabs in 5 frames | `tab-bar>tab-home` · `tab-workouts` · `tab-ride` · `tab-history` — the frame's own current tab carries none (see below) | click → navigate-to | `01 Home` · `02 Choose workout` · `04 Workout (gauge)` · `13 History` |
| 15 rail items in 3 frames | `nav-ride` / `nav-workouts` / `nav-history` / `nav-devices` / `nav-settings` on `DSN-01 · Add device — laptop` and `sheet / Pair as control — laptop`; `nav-item-1…5` on `DSN-04 · Detail — laptop` | click → navigate-to | `L03 Ride` · `L01 Workouts` · `L12 History` · `L08 Devices` · `L07 Settings` |

The 29 pause rows, by frame and control path — `11 Notice dialog` and `DSN-03 · Notice dialog — phone`
carry two each (the backdrop's bar slot and the notice dialog's own `Pause` action), `L09 Notice rail`
and `DSN-03 · Notice expanded — laptop` two each (the rail's `action-pause` and the bar's `pause`):

- **phone → `DSN-14 · Paused — phone`** (11): `11 Notice dialog` `background-04>bottom-bar>slot-primary` ·
  `11 Notice dialog` `cmp / notice-dialog>actions>action-primary` · `DSN-02 · Stale — phone workout`
  `bottom-bar>slot-primary` · `DSN-02 · Gap token — phone stats` `bottom-bar>slot-primary` ·
  `DSN-02 · Reconnect — phone workout` `bottom-bar>slot-primary` · `DSN-03 · Notice icon — phone gauge`
  `bottom-bar>slot-primary` · `DSN-03 · Notice dialog — phone` `background-04>bottom-bar>slot-primary` ·
  `DSN-03 · Notice dialog — phone` `cmp / notice-dialog>actions>action-primary` · `DSN-03 · Recoverable —
  phone` `background-04>bottom-bar>slot-primary` · `DSN-03 · Resolved — phone` `bottom-bar>slot-primary` ·
  `DSN-03 · Warm-up — tone and icon` `bottom-bar>slot-primary`
- **phone free ride → `DSN-14 · Paused — phone free ride`** (1): `DSN-02 · Stale — phone free ride`
  `bar-surface>cmp / button-primary`
- **laptop → `DSN-14 · Paused — laptop`** (17): `DSN-01 · Source switch — laptop ride` ·
  `DSN-02 · Stale — laptop free ride` · `DSN-02 · Stale — laptop ride` · `DSN-02 · Reconnected — laptop
  ride` (each `bottom-bar>pause`) · `DSN-03 · Rail — three notices` · `DSN-03 · Rail — laptop ride` ·
  `DSN-03 · Setpoint — laptop ride` (each `bottom-bar>pause`) · `DSN-03 · Notice expanded — laptop`
  `ride-body>chart-column>graph>rail>action-pause` + `bottom-bar>pause` · `DSN-04 · Target in SIM —
  laptop ride` `bottom-bar>pause` · `L03 Ride — 10 min` `bottom-bar>pause` · `L09 Notice rail`
  `graph>rail>action-pause` + `bottom-bar>pause` · `DSN-10 · Cluster — peer catching up — laptop ride` ·
  `DSN-10 · No eligible Main — laptop ride` · `DSN-10 · Record only — laptop ride` · `DSN-10 · Cluster —
  read-only ride — laptop ride` (each `bottom-bar>pause`)

`DSN-10 · Cluster — read-only ride — laptop ride`'s control is labelled `Pause · controller only` and is
wired to the same paused state: the label is the cluster's state, not a different destination.

The 56 slot rows are one link each, written per frame: 51 laptop `cmp / screen-header>menu-slot`
(plus `DSN-12 · Library error — laptop`'s `header>menu-slot`) → the laptop board, and 9 phone `menu`
boards → the phone board. Four slots stay unwired because they are `visible = false`; a hidden layer
cannot be clicked. See `menu-overlay.md` for the anatomy and the reason the surface is shared.

## Rail and tabs — 2026-12-13

The card counted 10 rail items and 16 tabs; the measurement is the count of record and it found **20
dead rail items in 4 frames and 16 dead tabs in 5**. 15 rail items and 11 tabs were wired; the 15 shapes
that stayed dead are all dead by construction:

| remaining dead | shapes | why |
|---|---:|---|
| `DSN-12 · Library error — laptop` rail | 5 | its `scrim` (1440 × 900 at the frame origin) is drawn above the rail — the card records these as staying unwired |
| the frame's own tab | 5 | `01 Home`'s `tab-home`, `13 History`'s and the three `DSN-06` frames' `tab-history` carry the active colour `#5b8cff`; a tab does not link to itself |
| `COMPONENTS` master children | 5 | `cmp / nav-rail>nav-item-1…5`; an interaction written there would land on all 44 rail instances with one fixed destination |

Rail mapping, by label: `nav-ride` / `nav-item-1` → `L03 Ride` · `nav-workouts` / `nav-item-2` →
`L01 Workouts` · `nav-history` / `nav-item-3` → `L12 History` · `nav-devices` / `nav-item-4` →
`L08 Devices` · `nav-settings` / `nav-item-5` → `L07 Settings`. The three frames wired here carry
hand-built `nav` boards rather than `cmp / nav-rail` instances; the earlier rail pass skipped them, and
two of the three (`DSN-01 · Add device — laptop`, `sheet / Pair as control — laptop`) sit behind a
full-frame `scrim` like the ten overlay frames that pass already wired as copies.

Tabs, one destination per label: `tab-home` → `01 Home` · `tab-workouts` → `02 Choose workout` ·
`tab-ride` → `04 Workout (gauge)` · `tab-history` → `13 History`. 11 rows: `01 Home` 1, `13 History` 1,
the three `DSN-06` phone frames 3 each.

**`tab-ride` is the only assumption in this pass.** `coverage-matrix.md` §6 records that the navigation
model is unrecorded and that nothing says what the `Ride` tab shows when no ride is running. It follows
the rail's precedent — `nav-item-1`, labelled `Ride`, → `L03 Ride`, the laptop's live ride — so the phone
tab lands on the phone's live-ride screen `04 Workout (gauge)`, not on `03 Pre-ride check`. If the
operator wants the entry screen instead, it is 6 links (`tab-ride` in `01 Home`, `13 History` and the
three `DSN-06` frames) to change.

Verification: 535 → **561** (463 navigate · 85 open · 13 close) · **0 dangling** · no shape carries more
than one interaction · 136 of 167 frames carry a link (unchanged: the five frames already had links) ·
interactions only, so roots 167 / 17 905 shapes are unchanged and no box moved.

## Dialog and sheet exits — 2026-12-13

The card counted "roughly 55" dead exits. Measured over the 20 dialog and sheet surfaces, the exits
proper are **37**, and **35** are wired here. The rest of the card's number is the frozen screens
*behind* the sheets — their `Quit` / `Done` / `Export` / `Share` bars, which the bottom sheet covers —
plus the button labels, which ride on their button's own link.

| frame | control | action | destination |
| --- | --- | --- | --- |
| `DSN-11 · Export — phone` | `sheet>btn-full` (`Export FIT`) | navigate | `DSN-11 · Exporting — phone` |
| `DSN-11 · Export failed — phone` | `sheet>btn-1` (`Retry`) | navigate | `DSN-11 · Exporting — phone` |
| `DSN-11 · Export failed — phone` | `sheet>btn-2` (`Cancel`) · `sheet>close` (`✕`) | navigate | `05 Summary` |
| `DSN-11 · Exported — phone` | `sheet>btn-2` (`Done`) · `sheet>close` (`✕`) | navigate | `05 Summary` |
| `DSN-11 · Exporting — phone` | `sheet>close` (`✕`) | navigate | `05 Summary` |
| `DSN-11 · Export — laptop` | `cmp / dialog — form>actions>row-split>btn-1` (`Cancel`) | close-overlay | — |
| `DSN-11 · Export — laptop` | `cmp / dialog — form>actions>row-split>btn-2` (`Export FIT`) | navigate | `DSN-11 · Exporting — laptop` |
| `DSN-11 · Export failed — laptop` | `cmp / dialog — form>actions>row-split-rev>btn-1` (`Retry`) | navigate | `DSN-11 · Exporting — laptop` |
| `DSN-11 · Export failed — laptop` | `cmp / dialog — form>actions>row-split-rev>btn-2` (`Cancel`) | close-overlay | — |
| all four `DSN-11 · … — laptop` | `cmp / dialog — form>head>close` (`✕`) | close-overlay | — |
| `DSN-11 · Export — laptop` | `cmp / sheet>actions>btn-primary` (`Export log`) | navigate | `DSN-11 · Exporting — laptop` |
| `sheet / Add device — laptop` | `cmp / sheet>actions>btn-primary` (`Pair device`) | navigate | `L08 Devices` |
| `sheet / Pair as control — laptop` | `cmp / sheet>actions>btn-primary` (`Pair as control`) | navigate | `L08 Devices` |
| `sheet / Change role — laptop` | `cmp / sheet>actions>btn-primary` (`Save role`) | navigate | `DSN-01 · Devices — roles and states` |
| all four laptop sheets | `cmp / sheet>head>close` · `cmp / sheet>actions>btn-cancel` | close-overlay | — |
| both phone sheets | `cmp / sheet>head>cancel` · `cmp / sheet>head>close` | close-overlay | — |
| `DSN-10 · Take over — confirm — laptop` | `cmp / notice-dialog>actions>action-primary` (`Take over`) | navigate | `DSN-10 · Cluster — failover — laptop` |
| `DSN-10 · Take over — confirm — laptop` | `cmp / notice-dialog>actions>action-secondary` (`Cancel`) | close-overlay | — |
| `DSN-05 · Blocks sheet — phone` | `sheet>close` (`✕`) · `sheet>close-btn` (`Close`) | close-overlay | — |

**The six `cmp / sheet` instances had lost more than their links.** Three laptop sheets were titled
`Add device` and all four carried the action label `Pair device` — the overrides the record lists
(`dialogs.md` §`cmp / sheet`) were gone with the re-instantiation that took the interactions. Restored
with the links: four titles (`Export log`, `Export log`, `Pair as control`, `Change role`) and three
action labels (`Export log`, `Pair as control`, `Save role`), each read back from a later call.

**Left dead, with the reason.**

- **Behind the sheet** — the frozen screen's own bar inside the four `DSN-11 · … — phone` frames
  (`Quit` / `Done`) and inside `sheet / Export — phone` and `sheet / Pair as control — phone`
  (`Export` / `Share`, `Back` / `Pair 1 device`): the bottom sheet covers the bar, so nothing there is
  tappable. The screens themselves carry their own links where they are not covered.
- **`Next` on the two notice-dialog backdrops** (`11 Notice dialog`, `DSN-03 · Notice dialog — phone`,
  `background-04>bottom-bar>slot-next`): a block boundary is runtime, not a screen — the same reason
  `04 Workout (gauge)`'s `Next` links nowhere (see *Where the controls are not there*).
- **OS actions** — `Share` (`DSN-11 · Exported — phone`), `Show in folder` (`DSN-11 · Exported —
  laptop`): no destination inside the app.
- The `void-*` action rows inside `cmp / dialog — form` are hidden duplicates and stay hidden.

**Open, not changed: `DSN-11 · Exported — laptop`'s `Done` lands on `05 Summary`** (the phone screen)
while the state sits over `L11 Summary details`. The link resolves, so it is not dangling — but it is
the only laptop dialog exit that leaves the laptop column, and it predates this pass.

Verification: 561 → **596** (477 navigate · 85 open · 34 close) · **0 dangling** · no shape carries
more than one interaction · 137 of 167 frames carry a link (the `DSN-05 · Blocks sheet — phone` gained
its first two) · interactions only plus seven text overrides, roots 167 / 17 905 shapes unchanged, no
box moved.

## Restored — 2026-12-14 (30 links)

The 488 record (commit `1df7239`, per-frame counts plus the tables above) was reconciled against the
live page frame by frame. The drift was `t_b78b5855`'s master → flow conversion: moving each master's
children into group blocks rebuilt those children inside every instance, and the interactions that
lived on an instance child were dropped (no master carries an interaction itself). At 443 this left
35 navigate-to and 10 close-overlay links gone, open-overlay intact. The dialog-and-sheet pass put
back 15 of them (the ten `cmp / sheet` close-overlay exits and five sheet confirm navigations); the
remaining **30 navigate-to** links are re-attached here on 2026-12-14.

The phone header's hit target is now `cmp / screen-header-phone>back-block` (44 × 48 in the master;
`back` inside it holds the glyph) — the 2026-12-13 rows naming `…>back` are stale and corrected in
the table above. `DSN-07` state frames keep the header inside their `background` board, and
`DSN-12 · Library error — phone` names its instance `header`. Every destination is a live root
board; no documented row pointed at a shape that no longer exists. Destinations follow the
port-pass rules — caller / base screen, the laptop twin where one exists, and the recorded sheet rule
(`sheet / Export — phone` → `05 Summary`, matching its `— laptop` twin → `L04 Summary`):

| frame | target shape | action | destination |
| --- | --- | --- | --- |
| `02 Choose workout` | `cmp / screen-header-phone>back-block` | click → navigate-to | `01 Home` |
| `03 Pre-ride check` | `cmp / screen-header-phone>back-block` | click → navigate-to | `02 Choose workout` |
| `09 Settings` | `cmp / screen-header-phone>back-block` | click → navigate-to | `01 Home` |
| `10 Pair device` | `cmp / screen-header-phone>back-block` | click → navigate-to | `09 Settings` |
| `12 Sync` | `cmp / screen-header-phone>back-block` | click → navigate-to | `09 Settings` |
| `DSN-05 · Zones — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `05 Summary` |
| `DSN-07 · Conflict — phone` | `background>cmp / screen-header-phone>back-block` | click → navigate-to | `12 Sync` |
| `DSN-07 · Credential rejected — phone` | `background>cmp / screen-header-phone>back-block` | click → navigate-to | `12 Sync` |
| `DSN-07 · Disconnect — queue — phone` | `background>cmp / screen-header-phone>back-block` | click → navigate-to | `12 Sync` |
| `DSN-07 · Field mapping — Strava — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `12 Sync` |
| `DSN-07 · Upload failed — retry and repair — phone` | `background>cmp / screen-header-phone>back-block` | click → navigate-to | `12 Sync` |
| `DSN-08 · Backup & restore — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `DSN-08 · Data & privacy — phone` |
| `DSN-08 · Data & privacy — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `09 Settings` |
| `DSN-08 · Delete old rides — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `DSN-08 · Data & privacy — phone` |
| `DSN-08 · Heart-rate zones — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `09 Settings` |
| `DSN-08 · Permissions — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `09 Settings` |
| `DSN-08 · Retention — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `DSN-08 · Data & privacy — phone` |
| `DSN-09 · Connection log — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `DSN-09 · Diagnostics — phone` |
| `DSN-09 · Diagnostics — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `09 Settings` |
| `DSN-09 · No ride logged — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `DSN-09 · Connection log — phone` |
| `DSN-10 · Cluster — controller change — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `DSN-10 · Cluster — phone` |
| `DSN-10 · Cluster — link step — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `DSN-10 · Cluster — phone` |
| `DSN-10 · Cluster — pairing request — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `DSN-10 · Cluster — phone` |
| `DSN-10 · Cluster — peripheral lost — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `DSN-10 · Cluster — phone` |
| `DSN-10 · Cluster — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `09 Settings` |
| `DSN-12 · Library error — phone` | `header>back-block` | click → navigate-to | `02 Choose workout` |
| `DSN-13 · Enter the code — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `10 Pair device` |
| `DSN-13 · Incompatible peer — phone` | `cmp / notice-dialog>actions>action-primary` (`Close`) | click → navigate-to | `10 Pair device` |
| `DSN-13 · Pair a device — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `10 Pair device` |
| `sheet / Export — phone` | `cmp / screen-header-phone>back-block` | click → navigate-to | `05 Summary` |

Verification, re-read in a call after the writes: 167 roots, **626 interactions = 507 navigate-to ·
85 open-overlay · 34 close-overlay**, **0 dangling**, every destination id resolving against the 167
roots, **151 of 167 frames carry a link** (the 14 empty phone frames gained their first). The 488
documented set is complete — 488 of 488 — and 626 = 488 + the 138 post-record links from the
overflow-menu, pause, rail/tabs and dialog passes. Only interactions were written; no shape moved,
resized or renamed. The five visible `back-block`s that still carry no link were already unwired in
the 488 record: the four `DSN-01 · Pair … — phone` frames and `sheet / Pair as control — phone`,
whose recorded exits are their bottom-bar buttons.

## The 489 baseline — not reproducible

The 2026-12-13 reconciliation started from a recorded baseline of **489** = 439 navigate · 29 open ·
21 close. The canvas holds 467 at that point, so the deficit read as 11 nav · 4 open · 7 close. Only
**10 · 4 · 7 = 21** could be named from the record, and those are the ones above; the file now measures
**438 · 29 · 21 = 488**, exactly one navigate-to below the baseline.

The missing one is not on the canvas, and the record explains why it cannot be found:

- The documented rows include **two `End` links whose controls no longer exist** — `07 Free ride`'s
  `bar-surface>cmp / button-secondary` and `L03 Ride`'s `bottom-bar>end`. `bar-surface` holds only
  `bar-rule` and one `cmp / button-primary`; `bottom-bar` holds `top-border`, `pause`, `device-chips`,
  `cmp / segmented`, `next-block`. Both rows were removed from this file.
- Every frame that carries a rail is 5/5 wired except `DSN-12 · Library error — laptop`, which is
  behind a full-frame scrim: see below.
- Every visible `back` / `back-hit` on a wired frame resolves; no tab or bottom-bar slot is unlinked.

So 489 counted at least one link to a control that is not on the page. A baseline built from the old
rows would have wanted **490** (467 + 21 + the two `End` rows); the restorable set is **488**. The 489
sits between the two and matches neither, which is the evidence that it was a count, not a measurement.
The number to trust is the re-read of *that* pass: **488 · 0 dangling** — and the file has moved since
(the per-frame list above is the 2026-12-14 re-read: 626).

## Where the controls are not there

- **`04 Workout (gauge)` has no back and no End.** Its `header` is block name / target only, and the
  bottom bar is `Next` / `Pause` — `slot-secondary` is `Next` and links nowhere, because a block
  boundary is runtime, not a screen. `Pause` opens `DSN-14 · Paused — phone`, and the exit is that
  dialog's `End workout` → `05 Summary`.
- **`07 Free ride` has no `Next` and no `End`.** A free ride has no block to advance to, and its bar
  carries a single `Pause` (`bar-surface>cmp / button-primary`) → `DSN-14 · Paused — phone free ride`,
  the same overlay over `07`'s frozen screen at `12:41` elapsed. The way out of a free ride is that
  dialog's `End workout` → `05 Summary`; **there is no direct End on the bar** (a 2026-12-12 row here
  claimed one → `05 Summary`; the shape does not exist).
- **`L03 Ride` has no `End` either.** Its `bottom-bar` is `pause` / `device-chips` / `cmp / segmented` /
  `next-block`; `End` exists only as `btn-1` of `DSN-14 · Paused — laptop` → `L04 Summary`. The old
  `bottom-bar>end` row was removed for the same reason.
- **`05 Summary` and `13 History` keep `back` hidden — it cannot be deleted.** Both headers are
  `cmp / screen-header-phone` instances, and an instance's children refuse `remove()` (the call
  reports success, the layer stays), so `visible = false` is the recorded state: title at `x 16`,
  subtitle hidden, no interaction on a layer that cannot be tapped. Their exits are the bottom bar
  (`Done` / `Quit`), the tab bar and the gear.
- **`L03 Ride` has no `nav-rail`** — a ride is a mode, so only the topbar ✕ and `Pause` link out of it.
- **The laptop's entry screen is `L01 Workouts`.** Its 5-item rail has no Home; the phone's entry
  is `01 Home`, and nothing on the phone is named `L01 Workouts`.
- **One laptop rail is still 0 of 5, and it is not a dead flow control.** `DSN-12 · Library error — laptop`
  paints a `scrim` and a `dialog` over the whole screen: the rail is behind a modal, so it must not
  navigate, and it does not — the correct state, not a gap (the 2026-12-12 audit's "every rail is
  wired" was wrong). `DSN-04 · Detail — laptop`'s hand-built `nav` board was 0 of 5 until the
  rail-and-tabs pass and is wired now, as are `DSN-01 · Add device — laptop` and `sheet / Pair as
  control — laptop` — three hand-built rails the earlier passes had skipped (see the section above).
- The `DSN-11 · Export — phone` sheet's header carries `✕` (`sheet>close`) **and** `Cancel`
  (`sheet>cancel`) on one 22-high baseline — 336 and 264, both 12/600 — and both close to
  `05 Summary`; its single action stays `Export FIT`. The sheet's `scrim` was left unlinked on
  purpose: the exit is the header pair, not the backdrop.
- **`04 Workout (gauge)` carries `bottom-bar>slot-primary` twice** — two boards with the same name at
  the same box, both wired to `DSN-14 · Paused — phone`. Harmless to the count but it is one control
  drawn twice; recorded, not deleted.
- **Twelve `Pause` shapes stay unwired after the 2026-12-13 pause pass, every one of them by
  construction.** Five are children of masters under `COMPONENTS` (one `cmp / notice-dialog>actions>`
  `action-primary`, four `cmp / notice-card>…>action-pause`): an interaction written there lands on
  *every* instance with one fixed destination, which is how the menu pass put a laptop-overlay link on
  all 56 slots in its first batch. Six are the `Pause` controls of the `DSN-14` backdrops (`bottom-bar`
  on the four phone/laptop frames, `bar-surface` on the two free-ride frames) — each frame's `scrim` is
  a full-frame sibling drawn above the bar, so nothing behind it is tappable. One is
  `DSN-03 · Recoverable — phone`'s `cmp / notice-dialog>actions>action-primary`, which is `visible =
  false` (a hidden layer cannot be clicked). None of the twelve is a reachable control.

## Method note

`Shape.interactions` is read-only and `shape.addInteraction(interaction)` drops the destination; the
working call in Penpot 2.18.7 is **positional**: `shape.addInteraction('click', {type:'navigate-to',
destination: board, preserveScrollPosition: false})` (arity 3). Reading back `shape.interactions[0].
action.destination.id` is the check that the link is real, not just a trigger. `open-overlay` takes a
destination the same way; `close-overlay` takes **no** destination and must be verified by
`action.type` alone — a destination check on it reads as dangling when nothing is wrong.

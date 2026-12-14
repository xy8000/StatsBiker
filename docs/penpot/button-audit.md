# Button audit — Page 1 (V01)

Read-only pass over `Page 1` in three-column layout: 134 boards walked in blocks of ≤10 frames,
146 page roots total. Every button-like shape was read for name, text, box and interactions.
`COMPONENTS` (the master sheet, 126 shapes) is excluded from the counts — masters are library
parts, not destinations.

## Answer

**No.** 72 of 1,385 buttons lead somewhere — 5.2 %. The prototype is wired only on the core
happy path (01 Home → 02 → 03 → 04 → 05, plus L01/L02/L04/L06). Every DSN state screen, every
laptop nav rail outside those few frames, and every ride-state Pause is a dead end.

*2026-12-13: the largest single gap of this audit — the `menu-slot` family, 47 rows here and 60 when
re-measured — is closed; every visible slot opens the overflow menu. See §Fix next item 1 and
`menu-overlay.md`. The counts below are the audit's original state and were not recomputed.*

## Counts

| Bucket | Shapes |
|---|---|
| Buttons audited (133 boards, COMPONENTS excluded) | 1,385 |
| **Linked** (own or child carries a navigate-to) | **72** (5.2 %) |
| **Dead** — tappable, no interaction, target frame exists | **689** |
| **By design** — hidden layer, segmented control, status chip, scrim, static list row, current tab | **485** |
| **No destination exists** — in-screen action, no frame built | **88** |
| Counted separately — 31 duplicate copies stacked on a dead control, 20 compound controls (stepper/value-slot containers) | 51 |
| Interactions on the page | 89 recorded at audit; **70** on re-read 2026-12-13; **88** after the clearing pass; **127** after the dialog pass; **165** after the sheet pass (115 navigate-to · 29 open-overlay · 21 close-overlay) |
| **Dangling** (destination frame missing) | **0** |

### Dead by control family

| Family | Count |
|---|---|
| `nav-item-*` / `nav-*` rail items | 216 |
| rows that read as controls (`row-*`, `pref-row`, `cluster-row`, `device-row`, `device-table-row`) | 237 |
| `back` / `back-hit` | 62 |
| buttons (`slot-*`, `button-*`, `btn-*`, `action-*`) | 115 |
| header slots (`action-slot`, `menu-slot`) | 31 |
| `tab-*` (non-current tabs) | 11 |
| other (pause, notice action pairs) | 17 |

## Per frame

| Frame | Buttons | Linked | Dead | By design | No destination |
|---|---|---|---|---|---|
| 04 Workout (gauge) | 6 | 3 | 2 | 1 | 0 |
| 01 Home | 11 | 5 | 4 | 2 | 0 |
| 02 Choose workout | 7 | 3 | 4 | 0 | 0 |
| 03 Pre-ride check | 5 | 4 | 0 | 1 | 0 |
| 05 Summary | 9 | 4 | 0 | 5 | 0 |
| DSN-11 · Export — phone | 10 | 0 | 4 | 6 | 0 |
| DSN-11 · Export failed — phone | 11 | 0 | 5 | 6 | 0 |
| DSN-11 · Exported — phone | 11 | 0 | 4 | 6 | 1 |
| DSN-11 · Exporting — phone | 9 | 0 | 3 | 5 | 1 |
| 07 Free ride | 2 | 1 | 0 | 1 | 0 |
| DSN-02 · Stale — phone free ride | 4 | 0 | 1 | 3 | 0 |
| 08 Setup | 9 | 0 | 7 | 1 | 1 |
| 09 Settings | 19 | 5 | 8 | 6 | 0 |
| 10 Pair device | 4 | 0 | 3 | 0 | 1 |
| 11 Notice dialog | 8 | 0 | 4 | 3 | 1 |
| 12 Sync | 22 | 0 | 8 | 13 | 1 |
| L05 Free ride | 2 | 1 | 0 | 1 | 0 |
| DSN-02 · Stale — laptop free ride | 4 | 0 | 1 | 3 | 0 |
| L06 Setup | 23 | 6 | 10 | 6 | 1 |
| L01 Workouts | 13 | 5 | 5 | 3 | 0 |
| L07 Settings | 27 | 0 | 19 | 8 | 0 |
| L08 Devices | 15 | 0 | 12 | 2 | 1 |
| L02 Ready to ride | 16 | 8 | 6 | 2 | 0 |
| L03 Ride | 5 | 2 | 0 | 3 | 0 |
| DSN-10 · Cluster — peer catching up — laptop ride | 4 | 0 | 1 | 3 | 0 |
| L03 Ride — 10 min | 4 | 0 | 1 | 3 | 0 |
| DSN-04 · Target in SIM — laptop ride | 4 | 0 | 1 | 3 | 0 |
| DSN-01 · Source switch — laptop ride | 5 | 0 | 1 | 4 | 0 |
| DSN-03 · Rail — three notices | 5 | 0 | 1 | 4 | 0 |
| DSN-03 · Rail — laptop ride | 5 | 0 | 1 | 4 | 0 |
| DSN-03 · Setpoint — laptop ride | 5 | 0 | 1 | 4 | 0 |
| L09 Notice rail | 7 | 0 | 2 | 4 | 1 |
| DSN-03 · Notice expanded — laptop | 10 | 0 | 4 | 4 | 2 |
| L04 Summary | 11 | 9 | 0 | 2 | 0 |
| DSN-11 · Export — laptop | 17 | 0 | 13 | 3 | 1 |
| DSN-11 · Export failed — laptop | 18 | 0 | 13 | 4 | 1 |
| DSN-11 · Exported — laptop | 18 | 0 | 10 | 4 | 4 |
| DSN-11 · Exporting — laptop | 17 | 0 | 11 | 3 | 3 |
| L10 Sync | 34 | 0 | 19 | 14 | 1 |
| L11 Summary details | 8 | 0 | 6 | 1 | 1 |
| DSN-06 · Merged ride — laptop | 7 | 0 | 6 | 1 | 0 |
| L12 History | 16 | 0 | 11 | 5 | 0 |
| DSN-06 · Duplicate ride — laptop | 25 | 0 | 14 | 7 | 4 |
| 13 History | 15 | 4 | 5 | 6 | 0 |
| DSN-06 · Ride actions — phone | 16 | 0 | 10 | 6 | 0 |
| DSN-06 · No rides match — phone | 11 | 0 | 4 | 6 | 1 |
| DSN-06 · Rides filtered — phone | 13 | 0 | 7 | 6 | 0 |
| TV1 Connect | 0 | 0 | 0 | 0 | 0 |
| TV2 Workout | 0 | 0 | 0 | 0 | 0 |
| DSN-01 · Pair — scanning | 2 | 0 | 1 | 0 | 1 |
| DSN-01 · Pair — nearby and role | 5 | 0 | 4 | 0 | 1 |
| DSN-01 · Devices — roles and states | 28 | 0 | 23 | 2 | 3 |
| DSN-01 · Device fault — laptop | 28 | 0 | 23 | 2 | 3 |
| DSN-01 · Pair — nothing found | 3 | 0 | 1 | 1 | 1 |
| DSN-01 · Pair — failed | 2 | 0 | 1 | 0 | 1 |
| DSN-01 · Add device — laptop | 21 | 0 | 16 | 3 | 2 |
| DSN-02 · Stale — phone workout | 6 | 0 | 2 | 4 | 0 |
| DSN-02 · Gap token — phone stats | 7 | 0 | 2 | 5 | 0 |
| DSN-02 · Reconnect — phone workout | 6 | 0 | 2 | 4 | 0 |
| DSN-02 · Stale — laptop ride | 5 | 0 | 1 | 4 | 0 |
| DSN-02 · Reconnected — laptop ride | 5 | 0 | 1 | 4 | 0 |
| DSN-02 · Locked — ride continues | 7 | 0 | 4 | 2 | 1 |
| DSN-03 · Notice icon — phone gauge | 4 | 0 | 2 | 2 | 0 |
| DSN-03 · Notice dialog — phone | 8 | 0 | 4 | 3 | 1 |
| DSN-03 · Recoverable — phone | 8 | 0 | 3 | 4 | 1 |
| DSN-03 · Resolved — phone | 6 | 0 | 2 | 4 | 0 |
| DSN-03 · Warm-up — tone and icon | 4 | 0 | 2 | 2 | 0 |
| DSN-04 · Detail — laptop | 13 | 0 | 8 | 5 | 0 |
| DSN-04 · Detail — phone | 1 | 0 | 0 | 1 | 0 |
| DSN-04 · Detail — repeat 4 | 1 | 0 | 0 | 1 | 0 |
| DSN-04 · Planned — one tap to detail | 1 | 0 | 0 | 1 | 0 |
| DSN-04 · Pre-start — plan agrees | 1 | 0 | 0 | 1 | 0 |
| DSN-05 · Blocks sheet — phone | 1 | 0 | 0 | 1 | 0 |
| DSN-05 · Zones — phone | 11 | 0 | 4 | 7 | 0 |
| DSN-07 · Conflict — phone | 23 | 0 | 7 | 13 | 3 |
| DSN-07 · Upload failed — retry and repair — phone | 22 | 0 | 6 | 13 | 3 |
| DSN-07 · Disconnect — queue — phone | 22 | 0 | 6 | 13 | 3 |
| DSN-07 · Credential rejected — phone | 22 | 0 | 6 | 13 | 3 |
| DSN-07 · Audit log — laptop | 8 | 0 | 6 | 1 | 1 |
| DSN-08 · Heart-rate zones — phone | 11 | 0 | 5 | 6 | 0 |
| DSN-08 · Permissions — phone | 9 | 0 | 2 | 5 | 2 |
| DSN-08 · Data & privacy — phone | 8 | 0 | 7 | 0 | 1 |
| DSN-08 · Heart-rate zones — laptop | 11 | 0 | 10 | 1 | 0 |
| DSN-08 · Data & privacy — laptop | 26 | 0 | 24 | 1 | 1 |
| DSN-09 · Diagnostics — phone | 12 | 0 | 6 | 4 | 2 |
| DSN-09 · No ride logged — phone | 4 | 0 | 2 | 2 | 0 |
| DSN-09 · Connection log — phone | 14 | 0 | 2 | 10 | 2 |
| DSN-09 · Diagnostics — laptop | 19 | 0 | 6 | 12 | 1 |
| DSN-09 · Connection log — laptop | 22 | 0 | 6 | 15 | 1 |
| DSN-10 · Cluster — laptop | 8 | 0 | 6 | 2 | 0 |
| DSN-10 · Cluster — pairing request — laptop | 10 | 0 | 6 | 4 | 0 |
| DSN-10 · Cluster — peripheral lost — laptop | 10 | 0 | 6 | 4 | 0 |
| DSN-10 · Cluster — controller change — laptop | 10 | 0 | 6 | 4 | 0 |
| DSN-10 · Cluster — link step — laptop | 10 | 0 | 6 | 4 | 0 |
| DSN-10 · Cluster — read-only — laptop | 10 | 0 | 7 | 3 | 0 |
| DSN-10 · Parity — laptop | 7 | 0 | 6 | 1 | 0 |
| DSN-10 · Cluster — take over — laptop | 10 | 0 | 7 | 3 | 0 |
| DSN-10 · Take over — confirm — laptop | 13 | 0 | 10 | 3 | 0 |
| DSN-10 · Cluster — failover — laptop | 10 | 0 | 6 | 4 | 0 |
| DSN-10 · Cluster — no quorum — laptop | 10 | 0 | 6 | 4 | 0 |
| DSN-10 · Cluster — restored — laptop | 10 | 0 | 6 | 4 | 0 |
| DSN-10 · Cluster — phone | 13 | 0 | 10 | 3 | 0 |
| DSN-10 · Cluster — pairing request — phone | 13 | 0 | 10 | 3 | 0 |
| DSN-10 · Cluster — peripheral lost — phone | 13 | 0 | 10 | 3 | 0 |
| DSN-10 · Cluster — controller change — phone | 13 | 0 | 10 | 3 | 0 |
| DSN-10 · Cluster — link step — phone | 13 | 0 | 10 | 3 | 0 |
| DSN-08 · Retention — laptop | 8 | 0 | 6 | 1 | 1 |
| DSN-08 · Delete old rides — laptop | 17 | 0 | 12 | 3 | 2 |
| DSN-08 · Backup & restore — laptop | 9 | 0 | 6 | 1 | 2 |
| DSN-08 · Retention — phone | 3 | 0 | 2 | 0 | 1 |
| DSN-08 · Delete old rides — phone | 6 | 0 | 4 | 0 | 2 |
| DSN-08 · Backup & restore — phone | 4 | 0 | 2 | 1 | 1 |
| DSN-12 · Library error — laptop | 11 | 0 | 9 | 2 | 0 |
| DSN-12 · Library error — phone | 8 | 0 | 8 | 0 | 0 |
| DSN-13 · Pair a device — phone | 3 | 0 | 1 | 2 | 0 |
| DSN-13 · Enter the code — phone | 4 | 0 | 3 | 1 | 0 |
| DSN-13 · Trusted devices — laptop | 17 | 0 | 16 | 1 | 0 |
| DSN-13 · Incompatible peer — phone | 7 | 0 | 3 | 2 | 2 |
| DSN-10 · No eligible Main — laptop ride | 5 | 0 | 1 | 4 | 0 |
| DSN-10 · Record only — laptop ride | 5 | 0 | 1 | 4 | 0 |
| DSN-10 · Cluster — read-only ride — laptop ride | 5 | 0 | 1 | 4 | 0 |
| DSN-10 · Cluster — reconverged — laptop | 8 | 0 | 6 | 2 | 0 |
| DSN-11 · File — laptop | 25 | 0 | 23 | 2 | 0 |
| DSN-10 · Cluster — proposal — laptop | 10 | 0 | 7 | 3 | 0 |
| DSN-10 · Cluster — claim conflict — laptop | 8 | 0 | 6 | 2 | 0 |
| DSN-07 · Field mapping — Strava — phone | 10 | 0 | 1 | 9 | 0 |
| DSN-10 · Cluster — share blocked — laptop | 10 | 0 | 6 | 4 | 0 |
| DSN-14 · Paused — phone | 12 | 3 | 5 | 3 | 1 |
| DSN-14 · Resuming — phone | 13 | 1 | 6 | 3 | 3 |
| DSN-14 · Paused — laptop | 13 | 3 | 4 | 5 | 1 |
| DSN-14 · Resuming — laptop | 14 | 1 | 5 | 5 | 3 |
| DSN-14 · Paused — phone free ride | 11 | 3 | 4 | 3 | 1 |
| DSN-14 · Resuming — phone free ride | 12 | 1 | 5 | 3 | 3 |

## Dead — full inventory

Format: `layer (WxH@x,y "text")`. A layer repeats when the frame carries the control more than
once; `×n` marks n stacked copies on the same box.

- **01 Home** — tab-ride (90x56@195,864 "Ride"); action-start (62x24@296,373 "Start"); row-sweetspot (358x146@16,360 "Sweet Spot 3 × 10"); row-vo2max (358x146@16,522 "Sweet Spot 3 × 10")
- **02 Choose workout** — row-long-ride (358x146@16,1912 "The Long Ride"); row-over-under (358x146@16,1508 "Over-Under 3 × 12"); row-sweet-spot (358x146@16,1710 "Sweet Spot 3 × 20"); row-vo2max-30-15 (358x146@16,1306 "VO2max 30/15")
- **04 Workout (gauge)** — slot-secondary (132x56@16,2632 "Next ×2")
- **08 Setup** — btn-minus (44x44@16,3356 "−"); btn-minus (44x44@16,3428 "−"); btn-plus (44x44@330,3356 "+"); btn-plus (44x44@330,3428 "+"); slot-secondary (132x56@16,3500 "Back")
- **09 Settings** — action-slot (44x44@330,34694 "⚙"); btn-minus (44x44@16,34800 "−"); btn-minus (44x44@16,34856 "−"); btn-plus (44x44@330,34800 "+"); btn-plus (44x44@330,34856 "+"); cmp / pref-row-phone (358x48@16,35044 "Cluster")
- **10 Pair device** — back (44x44@16,40800 "‹"); action-slot (44x44@330,40802 "⚙"); slot-secondary (132x56@16,41556 "Back")
- **11 Notice dialog** — action-primary (159x44@32,14462 "Pause"); actions (326x44@32,14462 "Pause"); slot-next (132x56@16,14816 "Next"); slot-primary (200x56@174,14816 "Pause")
- **12 Sync** — back (44x44@16,60520 "‹"); action-slot (44x44@330,60522 "⟳"); row (358x55@16,60860 "Field mapping"); row-download-state (358x44@16,61250 "Workout download"); row-import-state (358x44@16,61382 "Garmin Connect"); row-library-state (358x44@16,61294 "Workout library"); row-metadata-state (358x44@16,61206 "Metadata (FTP, max HR)"); row-upload-state (358x44@16,61338 "Strava upload")
- **13 History** — tab-ride (90x56@195,31944 "Ride"); row-ride-2 (358x72@16,31396 "4 Dec · 18:40"); row-ride-3 (358x72@16,31476 "3 Dec · 07:05"); row-ride-4 (358x72@16,31556 "1 Dec · 19:20"); row-ride-5 (358x72@16,31636 "28 Nov · 09:15")
- **DSN-01 · Add device — laptop** — back (44x44@702,40738); nav-devices (216x40@450,40896 "◈"); nav-history (216x40@450,40848 "◷"); nav-ride (216x40@450,40752 "▮"); nav-settings (216x40@450,40944 "⚙"); nav-workouts (216x40@450,40800 "≡"); btn-cancel (160x40@902,41420 "Cancel"); cmp / device-table-row-wide (1152x52@702,40872 "Power"); cmp / device-table-row-wide (1152x52@702,40924 "Cadence"); cmp / device-table-row-wide (1152x52@702,40976 "Heart rate"); cmp / device-table-row-wide (1152x52@702,41028 "Trainer control"); device-row (512x48@902,40952 "Wahoo Kickr V5"); device-row (512x48@902,41236 "Tacx Flux S"); device-row (512x60@902,41100 "Assioma Duo"); device-row (512x60@902,41168 "Garmin HRM-Dual")
- **DSN-01 · Device fault — laptop** — back (44x44@702,41686); nav-item-1 (216x40@450,41700 "▮"); nav-item-2 (216x40@450,41748 "≡"); nav-item-3 (216x40@450,41796 "◷"); nav-item-4 (216x40@450,41844 "◈"); nav-item-5 (216x40@450,41892 "⚙"); pref-row-1 (272x56@1558,41874 "Transport"); pref-row-2 (272x56@1558,41938 "Role"); pref-row-3 (272x56@1558,42002 "Last sample"); pref-row-4 (272x56@1558,42066 "Battery"); row (272x55@1558,41874 "Transport"); row (272x55@1558,41938 "Role"); row (272x55@1558,42002 "Last sample"); row (272x55@1558,42066 "Battery"); row-cadence (808x56@702,41964 "Cadence"); row-control (808x56@702,42132 "Trainer control"); row-fallback-power (808x56@702,42356 "Fallback power"); row-fallback-trainer (808x56@702,42300 "Fallback trainer"); row-hr (808x56@702,42020 "Heart rate"); row-power (808x56@702,41908 "Power"); row-second (808x56@702,42244 "Second power"); row-speed (808x56@702,42076 "Speed"); row-trainer2 (808x56@702,42188 "Trainer 2")
- **DSN-01 · Devices — roles and states** — back (44x44@702,42634); nav-item-1 (216x40@450,42648 "▮"); nav-item-2 (216x40@450,42696 "≡"); nav-item-3 (216x40@450,42744 "◷"); nav-item-4 (216x40@450,42792 "◈"); nav-item-5 (216x40@450,42840 "⚙"); pref-row-1 (272x56@1558,42822 "Transport"); pref-row-2 (272x56@1558,42886 "Role"); pref-row-3 (272x56@1558,42950 "Last sample"); pref-row-4 (272x56@1558,43014 "Battery"); row (272x55@1558,42822 "Transport"); row (272x55@1558,42886 "Role"); row (272x55@1558,42950 "Last sample"); row (272x55@1558,43014 "Battery"); row-cadence (808x56@702,42912 "Cadence"); row-control (808x56@702,43080 "Trainer control"); row-fallback-power (808x56@702,43304 "Fallback power"); row-fallback-trainer (808x56@702,43248 "Fallback trainer"); row-hr (808x56@702,42968 "Heart rate"); row-power (808x56@702,42856 "Power"); row-second (808x56@702,43192 "Second power"); row-speed (808x56@702,43024 "Speed"); row-trainer2 (808x56@702,43136 "Trainer 2")
- **DSN-01 · Pair — failed** — slot-secondary (132x56@16,42424 "Back")
- **DSN-01 · Pair — nearby and role** — slot-primary (200x56@174,43292 "Pair 1 device"); slot-secondary (132x56@16,43292 "Back"); device-row (358x48@16,42624 "Wahoo Kickr V5"); device-row (358x48@16,43032 "Tacx Flux S")
- **DSN-01 · Pair — nothing found** — slot-secondary (132x56@16,44160 "Back")
- **DSN-01 · Pair — scanning** — slot-secondary (132x56@16,45028 "Back")
- **DSN-01 · Source switch — laptop ride** — pause (168x48@470,13084 "Pause")
- **DSN-02 · Gap token — phone stats** — slot-next (132x56@16,4368 "Next"); slot-primary (200x56@174,4368 "Pause")
- **DSN-02 · Locked — ride continues** — row-0 (302x48@44,15272 "Recording continued"); row-1 (302x48@44,15324 "Radio suspended"); row-2 (302x48@44,15376 "1 gap in the record"); row-3 (302x48@44,15428 "Target re-applied")
- **DSN-02 · Reconnect — phone workout** — slot-next (132x56@16,5236 "Next"); slot-primary (200x56@174,5236 "Pause")
- **DSN-02 · Reconnected — laptop ride** — pause (168x48@470,14032 "Pause")
- **DSN-02 · Stale — laptop free ride** — pause (168x48@470,14980 "Pause")
- **DSN-02 · Stale — laptop ride** — pause (168x48@470,15928 "Pause")
- **DSN-02 · Stale — phone free ride** — cmp / button-primary (171x56@203,16552 "Pause")
- **DSN-02 · Stale — phone workout** — slot-next (132x56@16,6104 "Next"); slot-primary (200x56@174,6104 "Pause")
- **DSN-03 · Notice dialog — phone** — action-primary (159x44@32,17066 "Pause"); actions (326x44@32,17066 "Pause"); slot-next (132x56@16,17420 "Next"); slot-primary (200x56@174,17420 "Pause")
- **DSN-03 · Notice expanded — laptop** — action-pair (256x32@890,16352 "Pause"); action-pause (124x32@890,16352 "Pause"); action-pause (96x32@1634,16144 "Pause"); pause (168x48@470,16876 "Pause")
- **DSN-03 · Notice icon — phone gauge** — slot-next (132x56@16,18288 "Next"); slot-primary (200x56@174,18288 "Pause")
- **DSN-03 · Rail — laptop ride** — pause (168x48@470,17824 "Pause")
- **DSN-03 · Rail — three notices** — pause (168x48@470,18772 "Pause")
- **DSN-03 · Recoverable — phone** — actions (326x44@32,18802 "Pause"); slot-next (132x56@16,19156 "Next"); slot-primary (200x56@174,19156 "Pause")
- **DSN-03 · Resolved — phone** — slot-next (132x56@16,20024 "Next"); slot-primary (200x56@174,20024 "Pause")
- **DSN-03 · Setpoint — laptop ride** — pause (168x48@470,19720 "Pause")
- **DSN-03 · Warm-up — tone and icon** — slot-next (132x56@16,20892 "Next"); slot-primary (200x56@174,20892 "Pause")
- **DSN-04 · Detail — laptop** — back (44x44@702,946); nav-item-1 (216x40@450,960 "▮"); nav-item-2 (216x40@450,1008 "≡"); nav-item-3 (216x40@450,1056 "◷"); nav-item-4 (216x40@450,1104 "◈"); nav-item-5 (216x40@450,1152 "⚙"); cmp / button-primary (200x40@1654,1756 "Start workout")
- **DSN-04 · Target in SIM — laptop ride** — pause (168x48@470,2716 "Pause")
- **DSN-05 · Zones — phone** — back (44x44@16,10556 "‹"); action-slot (44x44@330,10558 "⚙"); slot-primary (200x56@174,11312 "Done"); slot-secondary (132x56@16,11312 "Back")
- **DSN-06 · Duplicate ride — laptop** — nav-item-1 (216x40@450,31140 "▮"); nav-item-2 (216x40@450,31188 "≡"); nav-item-3 (216x40@450,31236 "◷"); nav-item-4 (216x40@450,31284 "◈"); nav-item-5 (216x40@450,31332 "⚙"); btn-1 (171x48@979,31631 "Primary"); btn-2 (171x48@1166,31631 "Cancel"); btn-full (358x48@979,31631 "Cancel"); row-1 (1152x56@702,31260 "02 Dec 2026"); row-2 (1152x56@702,31316 "29 Nov 2026"); row-3 (1152x56@702,31372 "26 Nov 2026"); row-4 (1152x56@702,31428 "23 Nov 2026"); row-5 (1152x56@702,31484 "19 Nov 2026"); row-6 (1152x56@702,31540 "16 Nov 2026")
- **DSN-06 · Merged ride — laptop** — back (44x44@702,32074); nav-item-1 (216x40@450,32088 "▮"); nav-item-2 (216x40@450,32136 "≡"); nav-item-3 (216x40@450,32184 "◷"); nav-item-4 (216x40@450,32232 "◈"); nav-item-5 (216x40@450,32280 "⚙")
- **DSN-06 · No rides match — phone** — tab-history (90x56@285,32812 "History"); tab-home (90x56@16,32812 "Home"); tab-workouts (90x56@106,32812 "Workouts"); action-slot (44x44@278,32058 "⚙")
- **DSN-06 · Ride actions — phone** — tab-history (90x56@285,33680 "History"); tab-home (90x56@16,33680 "Home"); tab-workouts (90x56@106,33680 "Workouts"); action-slot (44x44@278,32926 "⚙"); cmp / pref-row-phone (358x48@16,33688 "Delete…"); row-ride-1 (358x72@16,33052 "2 Dec · 08:12"); row-ride-2 (358x72@16,33132 "4 Dec · 18:40"); row-ride-3 (358x72@16,33212 "3 Dec · 07:05"); row-ride-4 (358x72@16,33292 "1 Dec · 19:20"); row-ride-5 (358x72@16,33372 "28 Nov · 09:15")
- **DSN-06 · Rides filtered — phone** — tab-history (90x56@285,34548 "History"); tab-home (90x56@16,34548 "Home"); tab-workouts (90x56@106,34548 "Workouts"); action-slot (44x44@278,33794 "⚙"); row-ride-1 (358x72@16,33920 "2 Dec · 08:12"); row-ride-2 (358x72@16,34000 "4 Dec · 18:40"); row-ride-3 (358x72@16,34080 "3 Dec · 07:05")

- **DSN-07 · Audit log — laptop** — back (44x44@702,60458); nav-item-1 (216x40@450,60472 "▮"); nav-item-2 (216x40@450,60520 "≡"); nav-item-3 (216x40@450,60568 "◷"); nav-item-4 (216x40@450,60616 "◈"); nav-item-5 (216x40@450,60664 "⚙")
- **DSN-07 · Conflict — phone** — back (44x44@16,61644 "‹"); action-slot (44x44@330,61646 "⟳"); action-detach (326x30@32,62131 "Detach — keep the ride local, stop s"); row-download-state (358x44@16,62162 "Workout download"); row-library-state (358x44@16,62206 "Workout library"); row-metadata-state (358x44@16,62118 "Metadata (FTP, max HR)"); row-upload-state (358x44@16,62250 "Ride upload")
- **DSN-07 · Credential rejected — phone** — back (44x44@16,62512 "‹"); action-slot (44x44@330,62514 "⟳"); row-download-state (358x44@16,63030 "Workout download"); row-library-state (358x44@16,63074 "Workout library"); row-metadata-state (358x44@16,62986 "Metadata (FTP, max HR)"); row-upload-state (358x44@16,63118 "Ride upload")
- **DSN-07 · Disconnect — queue — phone** — back (44x44@16,63380 "‹"); action-slot (44x44@330,63382 "⟳"); row-download-state (358x44@16,63898 "Workout download"); row-library-state (358x44@16,63942 "Workout library"); row-metadata-state (358x44@16,63854 "Metadata (FTP, max HR)"); row-upload-state (358x44@16,63986 "Ride upload")
- **DSN-07 · Field mapping — Strava — phone** — back (44x44@16,64248 "‹")
- **DSN-07 · Upload failed — retry and repair — phone** — back (44x44@16,64612 "‹"); action-slot (44x44@330,64614 "⟳"); row-download-state (358x44@16,65130 "Workout download"); row-library-state (358x44@16,65174 "Workout library"); row-metadata-state (358x44@16,65086 "Metadata (FTP, max HR)"); row-upload-state (358x44@16,65218 "Ride upload")
- **DSN-08 · Backup & restore — laptop** — back (44x44@702,34630); nav-item-1 (216x40@450,34644 "▮"); nav-item-2 (216x40@450,34692 "≡"); nav-item-3 (216x40@450,34740 "◷"); nav-item-4 (216x40@450,34788 "◈"); nav-item-5 (216x40@450,34836 "⚙")
- **DSN-08 · Backup & restore — phone** — back (44x44@16,35560 "‹"); action-slot (44x44@330,35562 "⚙")
- **DSN-08 · Data & privacy — laptop** — back (44x44@702,35578); nav-item-1 (216x40@450,35592 "▮"); nav-item-2 (216x40@450,35640 "≡"); nav-item-3 (216x40@450,35688 "◷"); nav-item-4 (216x40@450,35736 "◈"); nav-item-5 (216x40@450,35784 "⚙"); row (560x56@1294,35688 "Intervals.icu ×2"); row (560x56@1294,35744 "Planned workouts ×2"); row (560x56@1294,35800 "Templates ×2"); row (560x56@1294,35856 "Ride upload ×2"); row (560x56@702,35688 "Rides stored ×2"); row (560x56@702,35744 "Retention ×2"); row (560x56@702,35800 "Migrated ×2"); row (560x56@702,35856 "Last backup ×2"); row (560x56@702,35912 "Backup copy ×2")
- **DSN-08 · Data & privacy — phone** — back (44x44@16,36428 "‹"); action-slot (44x44@330,36430 "⚙"); cmp / pref-row-phone (358x48@16,36520 "Rides stored"); cmp / pref-row-phone (358x48@16,36576 "Retention"); cmp / pref-row-phone (358x48@16,36632 "Last backup"); cmp / pref-row-phone (358x48@16,36784 "Intervals.icu"); cmp / pref-row-phone (358x48@16,36920 "Restore starter workouts")
- **DSN-08 · Delete old rides — laptop** — back (44x44@702,36526); nav-item-1 (216x40@450,36540 "▮"); nav-item-2 (216x40@450,36588 "≡"); nav-item-3 (216x40@450,36636 "◷"); nav-item-4 (216x40@450,36684 "◈"); nav-item-5 (216x40@450,36732 "⚙"); actions (358x48@979,37031 "Cancel ×3"); btn-1 (171x48@979,37031 "Cancel ×2"); btn-2 (171x48@1166,37031 "Cancel")
- **DSN-08 · Delete old rides — phone** — back (44x44@16,37296 "‹"); action-slot (44x44@330,37298 "⚙"); action-primary (159x44@32,37756 "Cancel"); actions (326x44@32,37756 "Cancel")
- **DSN-08 · Heart-rate zones — laptop** — back (44x44@702,37474); nav-item-1 (216x40@450,37488 "▮"); nav-item-2 (216x40@450,37536 "≡"); nav-item-3 (216x40@450,37584 "◷"); nav-item-4 (216x40@450,37632 "◈"); nav-item-5 (216x40@450,37680 "⚙"); cmp / pref-row (464x56@1390,38100 "Type a measured value"); cmp / pref-row (464x56@702,38100 "Estimate from age"); row (464x55@1390,38100 "Type a measured value"); row (464x55@702,38100 "Estimate from age")
- **DSN-08 · Heart-rate zones — phone** — back (44x44@16,38164 "‹"); action-slot (44x44@330,38166 "⚙"); cmp / pref-row-phone (358x48@16,38692 "Estimate from age"); cmp / pref-row-phone (358x48@16,38748 "Type a measured value"); cmp / pref-row-phone (358x48@16,38888 "Power zones")
- **DSN-08 · Permissions — phone** — back (44x44@16,39032 "‹"); action-slot (44x44@330,39034 "⚙")
- **DSN-08 · Retention — laptop** — back (44x44@702,38422); nav-item-1 (216x40@450,38436 "▮"); nav-item-2 (216x40@450,38484 "≡"); nav-item-3 (216x40@450,38532 "◷"); nav-item-4 (216x40@450,38580 "◈"); nav-item-5 (216x40@450,38628 "⚙")
- **DSN-08 · Retention — phone** — back (44x44@16,39900 "‹"); action-slot (44x44@330,39902 "⚙")
- **DSN-09 · Connection log — laptop** — back (44x44@702,70142); nav-item-1 (216x40@450,70156 "▮"); nav-item-2 (216x40@450,70204 "≡"); nav-item-3 (216x40@450,70252 "◷"); nav-item-4 (216x40@450,70300 "◈"); nav-item-5 (216x40@450,70348 "⚙")
- **DSN-09 · Connection log — phone** — back (44x44@16,70204 "‹"); action-slot (44x44@330,70206 "⚙")
- **DSN-09 · Diagnostics — laptop** — back (44x44@702,71090); nav-item-1 (216x40@450,71104 "▮"); nav-item-2 (216x40@450,71152 "≡"); nav-item-3 (216x40@450,71200 "◷"); nav-item-4 (216x40@450,71248 "◈"); nav-item-5 (216x40@450,71296 "⚙")
- **DSN-09 · Diagnostics — phone** — back (44x44@16,71072 "‹"); action-slot (44x44@330,71074 "⚙"); cmp / pref-row-phone (358x48@16,71164 "Version"); cmp / pref-row-phone (358x48@16,71212 "Build"); cmp / pref-row-phone (358x48@16,71260 "Storage"); cmp / pref-row-phone (358x48@16,71668 "Connection log")
- **DSN-09 · No ride logged — phone** — back (44x44@16,71940 "‹"); action-slot (44x44@330,71942 "⚙")
- **DSN-10 · Cluster — claim conflict — laptop** — back (44x44@702,43582); nav-item-1 (216x40@450,43596 "▮"); nav-item-2 (216x40@450,43644 "≡"); nav-item-3 (216x40@450,43692 "◷"); nav-item-4 (216x40@450,43740 "◈"); nav-item-5 (216x40@450,43788 "⚙")
- **DSN-10 · Cluster — controller change — laptop** — back (44x44@702,44530); nav-item-1 (216x40@450,44544 "▮"); nav-item-2 (216x40@450,44592 "≡"); nav-item-3 (216x40@450,44640 "◷"); nav-item-4 (216x40@450,44688 "◈"); nav-item-5 (216x40@450,44736 "⚙")
- **DSN-10 · Cluster — controller change — phone** — back (44x44@16,45140 "‹"); action-slot (44x44@330,45142 "⚙"); cmp / cluster-row-phone (358x64@16,45296 "LP-XPS 15 · laptop · id 8f3c"); cmp / cluster-row-phone (358x64@16,45360 "Pixel 8 · phone · id a41f"); cmp / cluster-row-phone (358x64@16,45424 "Tab S6 · tablet · id b07d"); cmp / cluster-row-phone (358x64@16,45528 "Trainer · Tacx NEO 2T · ●●●"); cmp / cluster-row-phone (358x64@16,45592 "HR strap · Polar H10 · ●●○"); cmp / cluster-row-phone (358x64@16,45656 "Power meter · 4iiii"); cmp / cluster-row-phone (358x64@16,45760 "LP-XPS 15"); cmp / cluster-row-phone (358x64@16,45824 "Tab S6")
- **DSN-10 · Cluster — failover — laptop** — back (44x44@702,45478); nav-item-1 (216x40@450,45492 "▮"); nav-item-2 (216x40@450,45540 "≡"); nav-item-3 (216x40@450,45588 "◷"); nav-item-4 (216x40@450,45636 "◈"); nav-item-5 (216x40@450,45684 "⚙")
- **DSN-10 · Cluster — laptop** — back (44x44@702,46426); nav-item-1 (216x40@450,46440 "▮"); nav-item-2 (216x40@450,46488 "≡"); nav-item-3 (216x40@450,46536 "◷"); nav-item-4 (216x40@450,46584 "◈"); nav-item-5 (216x40@450,46632 "⚙")
- **DSN-10 · Cluster — link step — laptop** — back (44x44@702,47374); nav-item-1 (216x40@450,47388 "▮"); nav-item-2 (216x40@450,47436 "≡"); nav-item-3 (216x40@450,47484 "◷"); nav-item-4 (216x40@450,47532 "◈"); nav-item-5 (216x40@450,47580 "⚙")
- **DSN-10 · Cluster — link step — phone** — back (44x44@16,46008 "‹"); action-slot (44x44@330,46010 "⚙"); cmp / cluster-row-phone (358x64@16,46164 "LP-XPS 15 · laptop · id 8f3c"); cmp / cluster-row-phone (358x64@16,46228 "Pixel 8 · phone · id a41f"); cmp / cluster-row-phone (358x64@16,46292 "Tab S6 · tablet · id b07d"); cmp / cluster-row-phone (358x64@16,46396 "Trainer · Tacx NEO 2T · ●●○"); cmp / cluster-row-phone (358x64@16,46460 "HR strap · Polar H10 · ●●○"); cmp / cluster-row-phone (358x64@16,46524 "Power meter · 4iiii"); cmp / cluster-row-phone (358x64@16,46628 "LP-XPS 15"); cmp / cluster-row-phone (358x64@16,46692 "Tab S6")
- **DSN-10 · Cluster — no quorum — laptop** — back (44x44@702,48322); nav-item-1 (216x40@450,48336 "▮"); nav-item-2 (216x40@450,48384 "≡"); nav-item-3 (216x40@450,48432 "◷"); nav-item-4 (216x40@450,48480 "◈"); nav-item-5 (216x40@450,48528 "⚙")
- **DSN-10 · Cluster — pairing request — laptop** — back (44x44@702,49270); nav-item-1 (216x40@450,49284 "▮"); nav-item-2 (216x40@450,49332 "≡"); nav-item-3 (216x40@450,49380 "◷"); nav-item-4 (216x40@450,49428 "◈"); nav-item-5 (216x40@450,49476 "⚙")
- **DSN-10 · Cluster — pairing request — phone** — back (44x44@16,46876 "‹"); action-slot (44x44@330,46878 "⚙"); cmp / cluster-row-phone (358x64@16,47032 "LP-XPS 15 · laptop · id 8f3c"); cmp / cluster-row-phone (358x64@16,47096 "Pixel 8 · phone · id a41f"); cmp / cluster-row-phone (358x64@16,47160 "Tab S6 · tablet · id b07d"); cmp / cluster-row-phone (358x64@16,47264 "Trainer · Tacx NEO 2T · ●●●"); cmp / cluster-row-phone (358x64@16,47328 "HR strap · Polar H10 · ●●○"); cmp / cluster-row-phone (358x64@16,47392 "Power meter · 4iiii"); cmp / cluster-row-phone (358x64@16,47496 "LP-XPS 15"); cmp / cluster-row-phone (358x64@16,47560 "Tab S6")
- **DSN-10 · Cluster — peer catching up — laptop ride** — pause (168x48@470,20668 "Pause")
- **DSN-10 · Cluster — peripheral lost — laptop** — back (44x44@702,50218); nav-item-1 (216x40@450,50232 "▮"); nav-item-2 (216x40@450,50280 "≡"); nav-item-3 (216x40@450,50328 "◷"); nav-item-4 (216x40@450,50376 "◈"); nav-item-5 (216x40@450,50424 "⚙")
- **DSN-10 · Cluster — peripheral lost — phone** — back (44x44@16,47744 "‹"); action-slot (44x44@330,47746 "⚙"); cmp / cluster-row-phone (358x64@16,47900 "LP-XPS 15 · laptop · id 8f3c"); cmp / cluster-row-phone (358x64@16,47964 "Pixel 8 · phone · id a41f"); cmp / cluster-row-phone (358x64@16,48028 "Tab S6 · tablet · id b07d"); cmp / cluster-row-phone (358x64@16,48132 "Trainer · Tacx NEO 2T · ●●●"); cmp / cluster-row-phone (358x64@16,48196 "HR strap · Polar H10 · ●●○"); cmp / cluster-row-phone (358x64@16,48260 "Power meter · 4iiii"); cmp / cluster-row-phone (358x64@16,48364 "LP-XPS 15"); cmp / cluster-row-phone (358x64@16,48428 "Tab S6")
- **DSN-10 · Cluster — phone** — back (44x44@16,48612 "‹"); action-slot (44x44@330,48614 "⚙"); cmp / cluster-row-phone (358x64@16,48768 "LP-XPS 15 · laptop · id 8f3c"); cmp / cluster-row-phone (358x64@16,48832 "Pixel 8 · phone · id a41f"); cmp / cluster-row-phone (358x64@16,48896 "Tab S6 · tablet · id b07d"); cmp / cluster-row-phone (358x64@16,49000 "Trainer · Tacx NEO 2T · ●●●"); cmp / cluster-row-phone (358x64@16,49064 "HR strap · Polar H10 · ●●○"); cmp / cluster-row-phone (358x64@16,49128 "Power meter · 4iiii"); cmp / cluster-row-phone (358x64@16,49232 "LP-XPS 15"); cmp / cluster-row-phone (358x64@16,49296 "Tab S6")
- **DSN-10 · Cluster — proposal — laptop** — back (44x44@702,51166); nav-item-1 (216x40@450,51180 "▮"); nav-item-2 (216x40@450,51228 "≡"); nav-item-3 (216x40@450,51276 "◷"); nav-item-4 (216x40@450,51324 "◈"); nav-item-5 (216x40@450,51372 "⚙"); cmp / cluster-row-wide (1152x56@702,51990 "Re-claim Power meter · 4iiii")
- **DSN-10 · Cluster — read-only ride — laptop ride** — pause (168x48@470,21616 "Pause · controller only")
- **DSN-10 · Cluster — read-only — laptop** — back (44x44@702,52114); nav-item-1 (216x40@450,52128 "▮"); nav-item-2 (216x40@450,52176 "≡"); nav-item-3 (216x40@450,52224 "◷"); nav-item-4 (216x40@450,52272 "◈"); nav-item-5 (216x40@450,52320 "⚙"); cmp / cluster-row-wide (1152x56@702,52938 "Re-claim Power meter · 4iiii")
- **DSN-10 · Cluster — reconverged — laptop** — back (44x44@702,53062); nav-item-1 (216x40@450,53076 "▮"); nav-item-2 (216x40@450,53124 "≡"); nav-item-3 (216x40@450,53172 "◷"); nav-item-4 (216x40@450,53220 "◈"); nav-item-5 (216x40@450,53268 "⚙")
- **DSN-10 · Cluster — restored — laptop** — back (44x44@702,54010); nav-item-1 (216x40@450,54024 "▮"); nav-item-2 (216x40@450,54072 "≡"); nav-item-3 (216x40@450,54120 "◷"); nav-item-4 (216x40@450,54168 "◈"); nav-item-5 (216x40@450,54216 "⚙")
- **DSN-10 · Cluster — share blocked — laptop** — back (44x44@702,54958); nav-item-1 (216x40@450,54972 "▮"); nav-item-2 (216x40@450,55020 "≡"); nav-item-3 (216x40@450,55068 "◷"); nav-item-4 (216x40@450,55116 "◈"); nav-item-5 (216x40@450,55164 "⚙")

- **DSN-10 · Cluster — take over — laptop** — back (44x44@702,55906); nav-item-1 (216x40@450,55920 "▮"); nav-item-2 (216x40@450,55968 "≡"); nav-item-3 (216x40@450,56016 "◷"); nav-item-4 (216x40@450,56064 "◈"); nav-item-5 (216x40@450,56112 "⚙"); cmp / cluster-row-wide (1152x56@702,56730 "Take over")
- **DSN-10 · No eligible Main — laptop ride** — pause (168x48@470,22564 "Pause")
- **DSN-10 · Parity — laptop** — back (44x44@702,56854); nav-item-1 (216x40@450,56868 "▮"); nav-item-2 (216x40@450,56916 "≡"); nav-item-3 (216x40@450,56964 "◷"); nav-item-4 (216x40@450,57012 "◈"); nav-item-5 (216x40@450,57060 "⚙")
- **DSN-10 · Record only — laptop ride** — pause (168x48@470,23512 "Pause")
- **DSN-10 · Take over — confirm — laptop** — back (44x44@702,57662); nav-item-1 (216x40@450,57676 "▮"); nav-item-2 (216x40@450,57724 "≡"); nav-item-3 (216x40@450,57772 "◷"); nav-item-4 (216x40@450,57820 "◈"); nav-item-5 (216x40@450,57868 "⚙"); action-primary (220x44@934,58126 "Take over"); action-secondary (220x44@1162,58126 "Cancel"); actions (448x44@934,58126 "Take over"); cmp / cluster-row-wide (1152x56@702,58486 "Take over")
- **DSN-11 · Export failed — laptop** — back (44x44@702,65450); nav-item-1 (216x40@450,65464 "▮"); nav-item-2 (216x40@450,65512 "≡"); nav-item-3 (216x40@450,65560 "◷"); nav-item-4 (216x40@450,65608 "◈"); nav-item-5 (216x40@450,65656 "⚙"); actions (358x48@979,65955 "Cancel ×3"); btn-1 (171x48@979,65955 "Cancel ×2"); btn-2 (171x48@1166,65955 "Cancel ×2")
- **DSN-11 · Export failed — phone** — action-slot (44x44@278,65514 "⚙"); btn-1 (171x48@16,66254 "Retry"); btn-2 (171x48@203,66254 "Cancel"); slot-primary (200x56@174,66268 "Done"); slot-secondary (132x56@16,66268 "Quit")
- **DSN-11 · Export — laptop** — back (44x44@702,66398); nav-item-1 (216x40@450,66412 "▮"); nav-item-2 (216x40@450,66460 "≡"); nav-item-3 (216x40@450,66508 "◷"); nav-item-4 (216x40@450,66556 "◈"); nav-item-5 (216x40@450,66604 "⚙"); actions (358x48@979,66903 "Cancel ×3"); btn-1 (171x48@979,66903 "Cancel ×2"); btn-2 (171x48@1166,66903 "Cancel ×2")
- **DSN-11 · Export — phone** — action-slot (44x44@278,66382 "⚙"); btn-full (358x48@16,67122 "Export FIT"); slot-primary (200x56@174,67136 "Done"); slot-secondary (132x56@16,67136 "Quit")
- **DSN-11 · Exported — laptop** — back (44x44@702,67346); nav-item-1 (216x40@450,67360 "▮"); nav-item-2 (216x40@450,67408 "≡"); nav-item-3 (216x40@450,67456 "◷"); nav-item-4 (216x40@450,67504 "◈"); nav-item-5 (216x40@450,67552 "⚙"); btn-1 (171x48@979,67851 "Primary"); btn-2 (171x48@1166,67851 "Cancel ×2"); btn-full (358x48@979,67851 "Cancel")
- **DSN-11 · Exported — phone** — action-slot (44x44@278,67250 "⚙"); btn-2 (171x48@203,67990 "Done"); slot-primary (200x56@174,68004 "Done"); slot-secondary (132x56@16,68004 "Quit")
- **DSN-11 · Exporting — laptop** — back (44x44@702,68294); nav-item-1 (216x40@450,68308 "▮"); nav-item-2 (216x40@450,68356 "≡"); nav-item-3 (216x40@450,68404 "◷"); nav-item-4 (216x40@450,68452 "◈"); nav-item-5 (216x40@450,68500 "⚙"); actions (358x48@979,68799 "Cancel"); btn-1 (171x48@979,68799 "Cancel ×2"); btn-2 (171x48@1166,68799 "Cancel ×2")
- **DSN-11 · Exporting — phone** — action-slot (44x44@278,68118 "⚙"); slot-primary (200x56@174,68872 "Done"); slot-secondary (132x56@16,68872 "Quit")
- **DSN-11 · File — laptop** — nav-item-1 (216x40@450,69256 "▮"); nav-item-2 (216x40@450,69304 "≡"); nav-item-3 (216x40@450,69352 "◷"); nav-item-4 (216x40@450,69400 "◈"); nav-item-5 (216x40@450,69448 "⚙"); cmp / pref-row-wide (1152x56@702,69352 "SAMPLES"); cmp / pref-row-wide (1152x56@702,69408 "STREAM"); cmp / pref-row-wide (1152x56@702,69464 "SERIES"); cmp / pref-row-wide (1152x56@702,69520 "GAPS"); cmp / pref-row-wide (1152x56@702,69576 "SOURCE CHANGE"); cmp / pref-row-wide (1152x56@702,69688 "LAPS"); cmp / pref-row-wide (1152x56@702,69744 "THRESHOLD POWER"); cmp / pref-row-wide (1152x56@702,69856 "VALIDATOR"); cmp / pref-row-wide (1152x56@702,69912 "TCX · CSV"); row (1152x55@702,69352 "SAMPLES"); row (1152x55@702,69408 "STREAM"); row (1152x55@702,69464 "SERIES"); row (1152x55@702,69520 "GAPS"); row (1152x55@702,69576 "SOURCE CHANGE"); row (1152x55@702,69688 "LAPS"); row (1152x55@702,69744 "THRESHOLD POWER"); row (1152x55@702,69856 "VALIDATOR"); row (1152x55@702,69912 "TCX · CSV")
- **DSN-12 · Library error — laptop** — nav-item-1 (216x40@450,2856 "▮"); nav-item-2 (216x40@450,2904 "≡"); nav-item-3 (216x40@450,2952 "◷"); nav-item-4 (216x40@450,3000 "◈"); nav-item-5 (216x40@450,3048 "⚙"); action (358x48@979,3307 "OK"); row-30 (1152x108@702,3104 "VO2max 30/15"); row-60 (1152x108@702,3256 "Over-Under 3 × 12"); row-own (1152x108@702,2952 "Sweet Spot 3 × 10")
- **DSN-12 · Library error — phone** — back (44x44@16,11424 "‹"); action-slot (44x44@330,11426 "⚙"); action (326x44@32,11816 "OK"); row-long-ride (358x146@16,12336 "The Long Ride"); row-over-under (358x146@16,11932 "Over-Under 3 × 12"); row-own (358x146@16,11528 "Sweet Spot 3 × 10"); row-sweet-spot (358x146@16,12134 "Sweet Spot 3 × 20"); row-vo2max-30-15 (358x146@16,11730 "VO2max 30/15")
- **DSN-13 · Enter the code — phone** — back (44x44@16,49480 "‹"); slot-primary (200x56@174,50236 "Pair"); slot-secondary (132x56@16,50236 "Cancel")
- **DSN-13 · Incompatible peer — phone** — back (44x44@16,50348 "‹"); slot-primary (200x56@174,51104 "Pair"); slot-secondary (132x56@16,51104 "Cancel")
- **DSN-13 · Pair a device — phone** — back (44x44@16,51216 "‹")
- **DSN-13 · Trusted devices — laptop** — back (44x44@702,58610); nav-item-1 (216x40@450,58624 "▮"); nav-item-2 (216x40@450,58672 "≡"); nav-item-3 (216x40@450,58720 "◷"); nav-item-4 (216x40@450,58768 "◈"); nav-item-5 (216x40@450,58816 "⚙"); cmp / pref-row-wide (1152x56@702,58712 "LP-XPS 15 · laptop"); cmp / pref-row-wide (1152x56@702,58768 "Pixel 8 · phone"); cmp / pref-row-wide (1152x56@702,58824 "Tab S6 · tablet"); cmp / pref-row-wide (1152x56@702,58944 "ThinkPad · laptop"); cmp / pref-row-wide (1152x56@702,59270 "Pair another device"); row (1152x55@702,58712 "LP-XPS 15 · laptop"); row (1152x55@702,58768 "Pixel 8 · phone"); row (1152x55@702,58824 "Tab S6 · tablet"); row (1152x55@702,58944 "ThinkPad · laptop"); row (1152x55@702,59270 "Pair another device")
- **DSN-14 · Paused — laptop** — btn-1 (171x48@979,24143 "Primary"); btn-2 (171x48@1166,24143 "Cancel"); btn-full (358x48@979,24143 "Cancel"); pause (168x48@470,24460 "Pause")
- **DSN-14 · Paused — phone** — btn-1 (123x48@40,21475 "Primary"); btn-2 (171x48@179,21475 "Cancel"); btn-full (310x48@40,21475 "Cancel"); slot-primary (200x56@174,21760 "Pause"); slot-secondary (132x56@16,21760 "Next")
- **DSN-14 · Paused — phone free ride** — btn-1 (123x48@40,22343 "Primary"); btn-2 (171x48@179,22343 "Cancel"); btn-full (310x48@40,22343 "Cancel"); cmp / button-primary (171x56@203,22628 "Pause")
- **DSN-14 · Resuming — laptop** — btn-1 (171x48@979,25091 "Primary"); btn-2 (171x48@1166,25091 "Cancel"); btn-full (358x48@979,25091 "Resuming in 3 ×2"); pause (168x48@470,25408 "Pause")
- **DSN-14 · Resuming — phone** — btn-1 (123x48@40,23211 "Primary"); btn-2 (171x48@179,23211 "Cancel"); btn-full (310x48@40,23211 "Resuming in 3 ×2"); slot-primary (200x56@174,23496 "Pause"); slot-secondary (132x56@16,23496 "Next")
- **DSN-14 · Resuming — phone free ride** — btn-1 (123x48@40,24079 "Primary"); btn-2 (171x48@179,24079 "Cancel"); btn-full (310x48@40,24079 "Resuming in 3 ×2"); cmp / button-primary (171x56@203,24364 "Pause")
- **L01 Workouts** — nav-item-2 (216x40@450,108 "≡"); row-long-ride (1152x108@702,776 "The Long Ride"); row-over-under (1152x108@702,472 "Over-Under 3 × 12"); row-sweet-spot (1152x108@702,624 "Sweet Spot 3 × 20"); row-vo2max-30-15 (1152x108@702,320 "VO2max 30/15")
- **L03 Ride — 10 min** — pause (168x48@470,27304 "Pause")
- **L06 Setup** — nav-item-1 (216x40@450,4752 "▮"); nav-item-2 (216x40@450,4800 "≡"); nav-item-3 (216x40@450,4848 "◷"); nav-item-4 (216x40@450,4896 "◈"); nav-item-5 (216x40@450,4944 "⚙"); action-slot (120x40@1406,4916 "Open settings")
- **L07 Settings** — nav-item-1 (216x40@450,39384 "▮"); nav-item-2 (216x40@450,39432 "≡"); nav-item-3 (216x40@450,39480 "◷"); nav-item-4 (216x40@450,39528 "◈"); nav-item-5 (216x40@450,39576 "⚙"); cmp / pref-row (1152x56@702,39963 "Cluster"); row (1152x55@702,39963 "Cluster"); row (1152x56@702,39907 "Intervals.icu ×2"); row (560x56@1294,39704 "Heart-rate zones ×2"); row (560x56@1294,39760 "Privacy & data ×2"); row (560x56@702,39789 "Restore starter workouts ×2")
- **L08 Devices** — nav-item-1 (216x40@450,59572 "▮"); nav-item-2 (216x40@450,59620 "≡"); nav-item-3 (216x40@450,59668 "◷"); nav-item-4 (216x40@450,59716 "◈"); nav-item-5 (216x40@450,59764 "⚙"); cmp / device-table-row-wide (1152x56@702,59692 "Power measurement"); cmp / device-table-row-wide (1152x56@702,59748 "Cadence"); cmp / device-table-row-wide (1152x56@702,59804 "Heart rate"); cmp / device-table-row-wide (1152x56@702,59860 "Trainer control"); cmp / device-table-row-wide (1152x56@702,59916 "Second power"); cmp / device-table-row-wide (1152x56@702,59972 "Trainer"); cmp / device-table-row-wide (1152x56@702,60028 "Power")
- **L09 Notice rail** — action-pause (96x32@1634,28468 "Pause"); pause (168x48@470,29200 "Pause")
- **L10 Sync** — back (44x44@702,61406); nav-item-1 (216x40@450,61420 "▮"); nav-item-2 (216x40@450,61468 "≡"); nav-item-3 (216x40@450,61516 "◷"); nav-item-4 (216x40@450,61564 "◈"); nav-item-5 (216x40@450,61612 "⚙"); row (1152x55@702,61508 "Intervals.icu"); row (1152x55@702,61564 "Strava"); row (1152x55@702,61620 "Garmin Connect"); row (1152x55@702,61708 "Field mapping"); row-download-q (1152x56@702,62124 "Workout download"); row-import-q (1152x56@702,62292 "Garmin Connect"); row-library-q (1152x56@702,62180 "Workout library"); row-metadata (1152x56@702,61804 "Metadata (FTP, max HR)"); row-metadata-q (1152x56@702,62068 "Metadata (FTP, max HR)"); row-ride-upload (1152x56@702,61972 "Ride upload"); row-upload-q (1152x56@702,62236 "Strava upload"); row-workout-download (1152x56@702,61860 "Workout download"); row-workout-library (1152x56@702,61916 "Workout library")
- **L11 Summary details** — back (44x44@702,30226); nav-item-1 (216x40@450,30240 "▮"); nav-item-2 (216x40@450,30288 "≡"); nav-item-3 (216x40@450,30336 "◷"); nav-item-4 (216x40@450,30384 "◈"); nav-item-5 (216x40@450,30432 "⚙")
- **L12 History** — nav-item-1 (216x40@450,33036 "▮"); nav-item-2 (216x40@450,33084 "≡"); nav-item-3 (216x40@450,33132 "◷"); nav-item-4 (216x40@450,33180 "◈"); nav-item-5 (216x40@450,33228 "⚙"); row-1 (1152x56@702,33196 "02 Dec 2026"); row-2 (1152x56@702,33252 "29 Nov 2026"); row-3 (1152x56@702,33308 "26 Nov 2026"); row-4 (1152x56@702,33364 "23 Nov 2026"); row-5 (1152x56@702,33420 "19 Nov 2026"); row-6 (1152x56@702,33476 "16 Nov 2026")

## Dangling interactions

89 interactions as recorded at audit time; the live re-read on 2026-12-13 was **70 before** and
**88 after** the clearing pass; every `action.destination.id` resolves to a live board on `Page 1`.
**0 dangling.**

## What the numbers say

1. **The laptop nav rail is dead almost everywhere.** 216 dead `nav-item-*` across 43 laptop
   screens; only L01, L02, L04 and L06 have any rail item wired (5–9 links each). A reviewer
   clicking a rail item on any DSN laptop screen lands nowhere.
2. **`back` is a decoration on 62 screens.** Every DSN-0x/1x screen has a 44×44 chevron at the
   header's left edge with no interaction; the phone chevrons are visible, the laptop ones render
   as an icon-only box.
3. **Every ride-state Pause was dead — resolved 2026-12-13 22:10.** This audit counted 17
   `pause` / `slot-primary "Pause"` / `cmp / button-primary "Pause"` across DSN-02/03/10 and the ride
   frames, with only 04 Workout and the DSN-14 pair linked. The count was low: a full re-read found
   **41** `Pause` hits with no interaction (it also covers the notice dialogs' `Pause` action, the
   rail's `action-pause` pair, and the six `DSN-14` backdrops' own bars). **29 of the reachable ones are
   now wired** to `DSN-14 · Paused — phone` (11), `… — phone free ride` (1) and `… — laptop` (17) in 25
   frames; the other 12 cannot be clicked (5 masters under `COMPONENTS`, 6 behind a full-frame scrim,
   1 `visible = false`). Page links 506 → 535, 0 dangling. See `dsn-14-paused.md`, "The sweep".
4. **The DSN-11 export flow is wired from the outside only.** `05 Summary → item-export → DSN-11
   Export — phone` exists, and `close`/`cancel` return to 05 — but inside the phone frames
   `Export FIT`, `Retry`, `Cancel`, `Share`, `Done`, `Quit` (12 dead controls) and the whole
   laptop variant (13–23 dead per frame) lead nowhere.
5. **Stacked duplicate button groups on the laptop DSN-11/06/14 frames.** `actions`, `row-split`,
   `row-split-rev`, `btn-1`, `btn-2`, `btn-full` sit on the same box (e.g. 979,65955) — up to
   three copies of one Cancel, all unlinked. 31 duplicate copies counted separately above.
6. **Rows that read as controls — 237 dead.** Training rows on Home/Choose workout (only
   `row-own-sweet-spot-3x10` is linked), history rows, device rows, settings rows. `DSN-04 ·
   Planned — one tap to detail` promises exactly this and the rows are unwired.
7. **88 buttons have nowhere to go** (by design of the prototype, not a wiring bug): `Share`,
   `Show in folder`, `Export log`, `Apply retention`, `Back up now`, `Restore`, `Keep local`,
   `Keep remote`, `Repair`, `Detach`, `Turn sync off`, `Replace key`, `Pair as control`,
   `Clear filter`. In-screen actions with no outcome frame.


## The 88 with no destination — named, by action

Read-only re-read of the 53 frames that carry a non-zero count, ≤10 frames per call, `Page 1` only.
Every row below is a live shape on the canvas; box is page `WxH@x,y`. The per-frame totals equal the
`No destination` column above (88 of 88). 33 actions.

| Action | n | Controls (layer “text” · frame · box) | Needs |
|---|---|---|---|
| close / cancel (+ stacked copies) | 9 | btn-2 “Done” · 11 Exported·lt · 171x48@1166,67851; btn-full “Cancel” · 11 Exported·lt · 358x48@979,67851; btn-1 “Primary” · 11 Exporting·lt · 171x48@979,68799; btn-1 “Primary” · 06 Duplicate ride·lt · 171x48@979,31631; btn-2 “Cancel” · 06 Duplicate ride·lt · 171x48@1166,31631; action-primary “Close” · 13 Incompatible peer·ph · 326x44@32,50784; btn-full “Cancel” · 14 Paused·ph · 310x48@40,21475; btn-full “Cancel” · 14 Paused·lt · 358x48@979,24143; btn-full “Cancel” · 14 Paused·fr · 310x48@40,22343 | nothing — should not exist ×8 · nothing — dismisses the dialog |
| export | 9 | action-export “Export” · 11 Export·lt · 200x40@1654,67200; action-export “Export” · 11 Export failed·lt · 200x40@1654,66252; action-export “Export” · 11 Exported·lt · 200x40@1654,68148; action-export “Export” · 11 Exporting·lt · 200x40@1654,69096; action-export “Export” · L11 Summary details · 200x40@1654,31028; slot-primary “Export” · 09 Diagnostics·ph · 200x56@174,71828; slot-primary “Export” · 09 Connection log·ph · 200x56@174,70960; cmp / button-primary “Export” · 09 Diagnostics·lt · 200x40@1294,71404; cmp / button-primary “Export” · 09 Connection log·lt · 200x40@1654,70930 | sheet — format + progress ×9 |
| end workout | 6 | btn-1 “End workout” · 14 Resuming·ph · 123x48@40,23211; btn-full “Resuming in 3” · 14 Resuming·ph · 310x48@40,23211; btn-1 “End workout” · 14 Resuming·lt · 171x48@979,25091; btn-full “Resuming in 3” · 14 Resuming·lt · 358x48@979,25091; btn-1 “End workout” · 14 Resuming·fr · 123x48@40,24079; btn-full “Resuming in 3” · 14 Resuming·fr · 310x48@40,24079 | dialog — confirm ×3 · nothing — countdown is not a control ×3 |
| ERG/SIM mode | 5 | action-secondary “Sim” · 11 Notice dialog · 159x44@199,14462; action-sim “Sim” · L09 Notice rail · 96x32@1738,28468; action-sim “Sim” · 03 Notice expanded·lt · 124x32@1022,16352; action-sim “Sim” · 03 Notice expanded·lt · 96x32@1738,16144; action-secondary “Sim” · 03 Notice dialog·ph · 159x44@199,17066 | nothing — segmented control exists ×5 |
| detach / disconnect | 5 | action-disconnect “Disconnect · 2 rides unsynced” · 12 Sync · 358x56@16,61532; action-disconnect “Disconnect · 2 rides unsynced” · 07 Conflict·ph · 358x56@16,62400; action-disconnect “Disconnect · 2 rides unsynced” · 07 Upload failed — retry and repair·ph · 358x56@16,65368; action-disconnect “Disconnect · 2 rides unsynced” · 07 Disconnect — queue·ph · 358x56@16,64136; action-disconnect “Disconnect · 2 rides unsynced” · 07 Credential rejected·ph · 358x56@16,63268 | dialog — confirm ×5 |
| apply retention | 4 | cmp / button-primary “Apply retention” · 08 Retention·lt · 200x40@1654,39224; cmp / button-primary “Apply retention” · 08 Delete old rides·lt · 200x40@1654,37328; cmp / button-primary “Apply retention” · 08 Retention·ph · 358x48@16,40352; cmp / button-primary “Apply retention” · 08 Delete old rides·ph · 358x48@16,37748 | dialog — counts + confirm ×4 |
| back up now | 4 | cmp / pref-row-phone “Back up now” · 08 Data & privacy·ph · 358x48@16,36688; cmp / button-secondary “Back up now” · 08 Data & privacy·lt · 200x40@702,35984; cmp / button-primary “Back up now” · 08 Backup & restore·lt · 200x40@1654,35432; cmp / button-primary “Back up now” · 08 Backup & restore·ph · 358x48@16,36280 | nothing — status row updates ×4 |
| add device / pair | 3 | btn-add-device “Add device” · L08 Devices · 160x40@1638,59560; btn-add-device “Add device” · 01 Devices — roles and states · 160x40@1638,42636; btn-add-device “Add device” · 01 Device fault·lt · 160x40@1638,41688 | sheet — role + transport ×3 |
| change role | 3 | btn-change-role “Change role” · 01 Devices — roles and states · 132x40@1558,43460; btn-change-role “Change role” · 01 Device fault·lt · 132x40@1558,42512; role-second “2nd power” · 01 Add device·lt · 96x26@1246,41024 | sheet — role picker ×2 · nothing — segmented control exists |
| continue paused ride | 3 | btn-2 “Continue” · 14 Resuming·ph · 171x48@179,23211; btn-2 “Continue” · 14 Resuming·lt · 171x48@1166,25091; btn-2 “Continue” · 14 Resuming·fr · 171x48@179,24079 | nothing — skips the countdown ×3 |
| pair as control | 3 | btn-pair-control “Pair as control” · 01 Pair — nearby and role · 326x40@32,42810; btn-pair “Pair as control” · 01 Add device·lt · 200x40@1214,41420; slot-primary “Pair” · 13 Incompatible peer·ph · 200x56@174,51104 | sheet — role + transport ×3 |
| scan again / stop scan | 3 | slot-primary “Scan again” · 10 Pair device · 200x56@174,41556; slot-primary “Stop scan” · 01 Pair — scanning · 200x56@174,45028; slot-primary “Scan again” · 01 Pair — nothing found · 200x56@174,44160 | nothing — rescan ×3 |
| share | 3 | btn-1 “Share” · 11 Exported·ph · 171x48@16,67990; slot-secondary “Share” · 09 Diagnostics·ph · 132x56@16,71828; slot-secondary “Share” · 09 Connection log·ph · 132x56@16,70960 | nothing — OS share sheet ×3 |
| cancel export | 2 | btn-full “Cancel export” · 11 Exporting·ph · 358x48@16,68858; btn-full “Cancel export” · 11 Exporting·lt · 358x48@979,68799 | nothing — state change ×2 |
| check permissions | 2 | cmp / pref-row-phone “Open system settings” · 08 Permissions·ph · 358x48@16,39480; cmp / pref-row-phone “Check again” · 08 Permissions·ph · 358x48@16,39732 | nothing — OS settings · nothing — re-polls the OS |
| continue setup | 2 | slot-primary “Continue” · 08 Setup · 200x56@174,3500; btn-continue “Continue” · L06 Setup · 200x40@1654,5548 | screen — next step missing ×2 |
| export, then delete | 2 | btn-2 “Export, then delete” · 08 Delete old rides·lt · 171x48@1166,37031; action-secondary “Export, then delete” · 08 Delete old rides·ph · 159x44@199,37756 | dialog — confirm ×2 |
| forget device | 2 | btn-forget “Forget” · 01 Devices — roles and states · 132x40@1698,43460; btn-forget “Forget” · 01 Device fault·lt · 132x40@1698,42512 | dialog — confirm ×2 |
| keep connected / disconnect | 2 | action-primary “Keep connected” · 07 Disconnect — queue·ph · 159x44@32,63842; action-secondary “Disconnect” · 07 Disconnect — queue·ph · 159x44@199,63842 | dialog — confirm ×2 |
| keep local / keep remote | 2 | action-primary “Keep local” · 07 Conflict·ph · 159x44@32,62079; action-secondary “Keep remote” · 07 Conflict·ph · 159x44@199,62079 | dialog — confirm ×2 |
| merge / keep both | 2 | btn-1 “Keep both” · 06 Duplicate ride·lt · 171x48@979,31631; btn-2 “Merge into one” · 06 Duplicate ride·lt · 171x48@1166,31631 | dialog — resolve duplicate ×2 |
| back to ride / resume | 1 | button-primary “Back to ride” · DSN-02 · Locked — ride continues · 342x56@24,15612 | nothing — dismisses the sheet |
| clear filter | 1 | action “Clear filters” · 06 No rides match·ph · 358x40@16,32324 | nothing — in-place |
| dismiss notice | 1 | action-secondary “Dismiss” · 03 Recoverable·ph · 326x44@32,18802 | nothing — in-place |
| export log | 1 | export-log “Export log” · 07 Audit log·lt · 200x40@1654,61220 | nothing — OS save/share |
| pair as power only | 1 | option-power-only “Pair as power only ›” · 01 Pair — failed · 358x96@16,42004 | sheet — role + transport |
| repair | 1 | action-secondary “Repair” · 07 Upload failed — retry and repair·ph · 159x44@199,65074 | sheet — what it repairs |
| replace key | 1 | action-primary “Replace key” · 07 Credential rejected·ph · 159x44@32,62974 | sheet — re-authorise |
| restore | 1 | cmp / button-secondary “Restore” · 08 Backup & restore·lt · 132x40@1722,34758 | dialog — pick file + confirm |
| retry now | 1 | action-primary “Retry now” · 07 Upload failed — retry and repair·ph · 159x44@32,65074 | nothing — re-runs the upload |
| show in folder | 1 | btn-1 “Show in folder” · 11 Exported·lt · 171x48@979,67851 | nothing — OS file manager |
| sync now | 1 | sync-now “Sync now” · L10 Sync · 200x40@1654,62456 | nothing — in-place |
| turn sync off | 1 | action-secondary “Turn sync off” · 07 Credential rejected·ph · 159x44@199,62974 | dialog — confirm |

**By surface:** sheet 20 · dialog 24 · screen 2 · nothing 42.

Seven of the 88 are stacked leftovers (`btn-full "Cancel"`, `btn-1 "Primary"`, a second `btn-2 "Cancel"`) on
DSN-11 / DSN-06 / DSN-14 — they should not exist, not be given a destination. Three are the
`Resuming in 3` countdown, which is a label, not a control. Five are the ERG/SIM `Sim` button duplicating
the segmented control already on the same frame. That leaves 73 distinct actions with no outcome frame.

Two need a screen that is missing altogether — the step after `08 Setup` / `L06 Setup`. Twenty need a sheet
(export format + progress, pair role + transport, re-authorise, repair), 24 a confirm dialog (retention,
detach, keep local/remote, forget, end workout), and 42 are OS-level or in-place actions that need no frame.

## Cleared without a new surface — 42 of 42, 2026-12-13

Live re-read before the edit: 70 interactions, 0 dangling, 146 page roots. After: **88 interactions,
0 dangling**, same 146 roots, same 134 content boards. 18 wired · 16 duplicate/countdown controls
neutralised · 8 intentionally unlinked = **42**.

### Wired — 18 click → navigate-to

| Frame | Control | Destination |
|---|---|---|
| DSN-11 · Exported — laptop | `cmp / dialog>actions>row-split>btn-2` “Done” | 05 Summary |
| DSN-13 · Incompatible peer — phone | `cmp / notice-dialog>actions>action-primary` “Close” | 10 Pair device |
| DSN-03 · Recoverable — phone | `cmp / notice-dialog>actions>action-secondary` “Dismiss” | DSN-03 · Resolved — phone |
| DSN-11 · Exporting — phone | `sheet>btn-full` “Cancel export” | DSN-11 · Export — phone |
| DSN-11 · Exporting — laptop | `cmp / dialog>actions>row-single>btn-full` “Cancel export” | DSN-11 · Export — laptop |
| DSN-07 · Upload failed — retry and repair — phone | `sheet>action-primary` “Retry now” | 12 Sync |
| L10 Sync | `sync-now` “Sync now” | 12 Sync |
| DSN-07 · Credential rejected — phone | `sheet>action-secondary` “Turn sync off” | DSN-07 · Disconnect — queue — phone |
| DSN-07 · Disconnect — queue — phone | `sheet>action-primary` “Keep connected” | 12 Sync |
| DSN-01 · Devices — roles and states | `cmp / detail-panel>panel-footer>btn-forget` “Forget” | L08 Devices |
| DSN-01 · Device fault — laptop | `cmp / detail-panel>panel-footer>btn-forget` “Forget” | L08 Devices |
| DSN-07 · Conflict — phone | `sheet>action-primary` “Keep local” | 12 Sync |
| DSN-02 · Locked — ride continues | `button-primary` “Back to ride” | DSN-02 · Stale — phone workout |
| 10 Pair device | `bottom-bar>slot-primary` “Scan again” | DSN-01 · Pair — scanning |
| DSN-01 · Pair — scanning | `bottom-bar>slot-primary` “Stop scan” | DSN-01 · Pair — nothing found |
| DSN-01 · Pair — nothing found | `bottom-bar>slot-primary` “Scan again” | DSN-01 · Pair — scanning |
| DSN-06 · No rides match — phone | `cmp / empty-state>action` “Clear filters” | 13 History |
| DSN-01 · Pair — failed | `option-power-only` “Pair as power only ›” | 10 Pair device |

`Continue` needed no new link: the visible one on `DSN-14 · Paused` already goes to the Resuming
frame, and the Resuming pair is hidden behind the countdown slot.

### Duplicate and countdown controls — 16 neutralised

Measured limitation: the stacked rows sit inside `cmp / dialog` (and the notice actions inside
`cmp / notice-dialog` / `cmp / notice-card`) **component instances**. `remove()` on an instance
descendant reports success and the shape survives (verified: `actions` stayed at 3 children and
`btn-full` was still there). So only the two page-level copies could be truly deleted; the other 14
are **hidden and renamed `void-*`**, which removes them from the control set for the next audit.

| Frame | Layer “text” · box | Result |
|---|---|---|
| DSN-11 · Exported — laptop | `row-split-rev>btn-2` “Cancel” · 171x48@1166,67851 | hidden, renamed `void-btn-2` |
| DSN-11 · Exported — laptop | `row-single>btn-full` “Cancel” · 358x48@979,67851 | hidden, renamed `void-btn-full` |
| DSN-11 · Exporting — laptop | `row-split-rev>btn-1` “Primary” · 171x48@979,68799 | hidden, renamed `void-btn-1` |
| DSN-06 · Duplicate ride — laptop | `row-split-rev>btn-1` “Primary” · 171x48@979,31631 | hidden, renamed `void-btn-1` |
| DSN-06 · Duplicate ride — laptop | `row-split-rev>btn-2` “Cancel” · 171x48@1166,31631 | hidden, renamed `void-btn-2` |
| DSN-14 · Paused — phone | `row-single>btn-full` “Cancel” · 310x48@40,21475 | hidden, renamed `void-btn-full` |
| DSN-14 · Paused — laptop | `row-single>btn-full` “Cancel” · 358x48@979,24143 | hidden, renamed `void-btn-full` |
| DSN-14 · Paused — phone free ride | `row-single>btn-full` “Cancel” · 310x48@40,22343 | hidden, renamed `void-btn-full` |
| L09 Notice rail | `graph>rail>action-sim` “Sim” · 96x32@1738,28468 | **deleted** |
| DSN-03 · Notice expanded — laptop | `graph>rail>action-sim` “Sim” · 96x32@1738,16144 | **deleted** |
| 11 Notice dialog | `cmp / notice-dialog>actions>action-secondary` “Sim” · 159x44@199,14462 | hidden, renamed `void-sim` |
| DSN-03 · Notice expanded — laptop | `cmp / notice-card>action-pair>action-sim` “Sim” · 124x32@1022,16352 | hidden, renamed `void-sim` |
| DSN-03 · Notice dialog — phone | `cmp / notice-dialog>actions>action-secondary` “Sim” · 159x44@199,17066 | hidden, renamed `void-sim` |
| DSN-14 · Resuming — phone | `row-single>btn-full` “Resuming in 3” · 310x48@40,23211 | hidden, renamed `void-countdown` |
| DSN-14 · Resuming — laptop | `row-single>btn-full` “Resuming in 3” · 358x48@979,25091 | hidden, renamed `void-countdown` |
| DSN-14 · Resuming — phone free ride | `row-single>btn-full` “Resuming in 3” · 310x48@40,24079 | hidden, renamed `void-countdown` |

The two deletions left their 4-child rail at 3 children with the remaining positions untouched
(rail is not a flex parent); no shape on the page was moved or resized.

### Intentionally unlinked — 8, do not count again

| Frame | Control | Why |
|---|---|---|
| DSN-11 · Exported — phone | `btn-1` “Share” · 171x48@16,67990 | OS share sheet |
| DSN-09 · Diagnostics — phone | `slot-secondary` “Share” · 132x56@16,71828 | OS share sheet |
| DSN-09 · Connection log — phone | `slot-secondary` “Share” · 132x56@16,70960 | OS share sheet |
| DSN-11 · Exported — laptop | `btn-1` “Show in folder” · 171x48@979,67851 | OS file manager |
| DSN-08 · Data & privacy — phone | `pref-row-phone` “Back up now” · 358x48@16,36688 | status row updates in place |
| DSN-08 · Data & privacy — laptop | `button-secondary` “Back up now” · 200x40@702,35984 | status row updates in place |
| DSN-08 · Backup & restore — laptop | `button-primary` “Back up now” · 200x40@1654,35432 | status row updates in place |
| DSN-08 · Backup & restore — phone | `button-primary` “Back up now” · 358x48@16,36280 | status row updates in place |

### Verification

| Test | Before | After |
|---|---|---|
| Interactions on `Page 1` | 70 | **88** (70 + 18, no link replaced) |
| Dangling destinations | 0 | **0** |
| Page roots / content boards | 146 / 134 | **146 / 134** |
| Shapes deleted / hidden | — | 2 / 14 |
| Shapes moved or resized | — | **0** |
| New overlaps | — | **0** — no geometry changed; the only deletions sit in non-flex parents |

The 24 dialogs were built in the dialog pass; the 20 sheet-bucket controls and the two
`Continue setup` screens in the sheet pass (below).

## The 24 dialogs — built and wired, 2026-12-13

Ten dialog surfaces, 23 controls wired, 1 (`Keep connected`) left on its existing link.
`docs/penpot/dialogs.md` holds the anatomy and the per-surface table.

Live read before the pass: 88 interactions · 0 dangling · 144 boards. After: **127 interactions
(101 navigate-to · 16 open-overlay · 10 close-overlay) · 0 dangling · 144 boards**, 10 of them new.

| Dialog | Controls wired | Confirm → |
|---|---|---|
| `dialog / Detach — phone` | 6 — `12 Sync`, DSN-07 Conflict ×2, Upload failed, Disconnect queue, Credential rejected | `DSN-07 · Disconnect — queue — phone` |
| `dialog / Keep local — phone` | 1 — DSN-07 Conflict `Keep local` | `12 Sync` |
| `dialog / Keep remote — phone` | 1 — DSN-07 Conflict `Keep remote` | `12 Sync` |
| `dialog / Replace key — phone` | 1 — DSN-07 Credential rejected | `12 Sync` |
| `dialog / Turn sync off — phone` | 1 — DSN-07 Credential rejected | `12 Sync` |
| `dialog / Repair — phone` | 1 — DSN-07 Upload failed | `12 Sync` |
| `dialog / Disconnect sync — phone` | 1 — DSN-07 Disconnect queue | `12 Sync` |
| `dialog / Restore — laptop` | 1 — DSN-08 Backup & restore | `DSN-08 · Data & privacy — laptop` |
| `dialog / Merge ride — laptop` | 1 — DSN-06 Duplicate ride `Merge into one` | `DSN-06 · Merged ride — laptop` |
| `dialog / Forget device — laptop` | 2 — DSN-01 Devices, DSN-01 Device fault | `L08 Devices` |
| `DSN-08 · Delete old rides — phone/laptop` (existing) | 4 — 2 `Apply retention` navigate in, 2 confirms | `DSN-08 · Data & privacy — phone/laptop` |

Three departures from the audit's 24, each recorded in `dialogs.md`: the three `End workout` buttons
stay navigations (`design-decisions.md`: one tap, no confirmation); the two `Export, then delete`
slots fold into the confirm's one line, because deletion never runs before the export; DSN-07's
`action-detach` and `Repair` were missing from the 24 and are wired here.

Verification: card centre vs frame centre `dx 0 · dy 0` on 10 of 10, scrim covers the frame box on 10
of 10, pairwise bounding-box check over 144 boards **0 overlaps**, every wired control read back with
exactly **one** interaction whose destination resolves.


## The sheet bucket and `Continue setup` — built and wired, 2026-12-13

20 controls in the audit's sheet bucket: 18 were still dead and are now wired; `Repair` and
`Replace key` were already live on their dialogs from the dialog pass. Six distinct sheets (Export
phone/laptop, Add device laptop, Pair as control phone/laptop, Change role laptop) and the two
missing `Continue setup` screens. `docs/penpot/dialogs.md` holds the geometry and the per-surface
table.

| action | controls | wired to |
|---|---|---|
| export | 9 | 4 diagnostics/connection-log → 2 new sheets; `L11` → `DSN-11 · Export — laptop`; 4 `DSN-11` states → `Exporting` / choice |
| add device | 3 | `sheet / Add device — laptop` |
| pair as control | 3 | phone sheet ×2, laptop sheet ×1 |
| pair as power only | 1 | `sheet / Pair as control — phone` |
| change role | 2 | `sheet / Change role — laptop` |
| repair, replace key | 2 | existing `dialog / Repair` and `dialog / Replace key` (unchanged) |
| continue setup | 2 | `08 Setup · Continue — phone` · `L06 Setup · Continue — laptop` |

Live read after: **165 interactions** (115 navigate-to · 29 open-overlay · 21 close-overlay) · **0
dangling** · 152 boards / 164 roots (8 new) · **0 overlapping boards** · every wired control one
interaction. Each sheet's `✕`/`Cancel` is `close-overlay`; each confirm lands on the state that
shows the result.

## Wiring pass — 2026-12-13 (rail, back, rows, leftovers)

Live read before: **165 interactions** (115 navigate · 29 open-overlay · 21 close-overlay) · 0 dangling ·
164 roots / 152 boards · 0 overlapping boards. After: **489 interactions** (439 · 29 · 21) · **0
navigate-to without a destination** (the 21 close-overlay legitimately carry none) · same 164 roots /
152 boards · **0 overlaps** · no frame resized (only `COMPONENTS` is non-device size) · no row moved.

### Rail — 47 laptop frames · 235 links (+221)

The audit counted **43** laptop screens with a rail; four frames were added after it (3 sheets +
`L06 Setup · Continue — laptop`), so every rail on the page is now wired. Mapping is the label on the
item: `nav-item-1 Ride → L03 Ride`, `2 → L01 Workouts`, `3 → L12 History`, `4 → L08 Devices`,
`5 → L07 Settings`. The operator's list says "Home" for slot 1; the item is labelled `Ride`, and its
five pre-existing links (L01/L02/L04) already pointed at `L03 Ride`, so the label wins — Home is
`L01 Workouts` through slot 2. Ten of the 47 sit behind a scrim in an overlay frame (4 DSN-11 export
states, DSN-06 Duplicate ride, DSN-10 Take over confirm, DSN-08 Delete old rides, 3 sheets); they are
wired as copies, reachable once the overlay closes. Per-frame link delta is +5 on 44 frames, +4 on
`L01 Workouts` (slot 2 was the only dead one), 0 on `L02`/`L04` (already complete).

### Back — 75 controls wired

78 visible `back`/`back-hit` on the page: 75 now navigate, 3 are the glyph inside an already-wired
`back-hit` and correctly carry no link of their own. 20 more are hidden by design (phone summary and
history headers hide the chevron; the exit hangs on the tab or gear) and are not wired. Rules used:
state frame → its base screen (`DSN-10` cluster states → `DSN-10 · Cluster — laptop`, DSN-02/03 ride
states → `L03 Ride`/`04 Workout`), overlay/sheet → its caller (`sheet / Export — phone` → `05
Summary`, laptop → `L04 Summary`, the device sheets → `L08 Devices`), and the three `DSN-01 · Pair`
screens' bottom-bar `Back` → `10 Pair device`.

### Rows — 26 wired · 131 plain · 17 duplicates hidden

148 hand-built row shapes at frame level, plus 22 chevron rows nested inside boards found in the
follow-up sweep (170), and 102 master-instance rows (`pref-row*`, `device-table-row*`,
`cluster-row*`).

Wired (26 + 3 instance rows): `01 Home` ×2, `02 Choose workout` ×4, `L01 Workouts` ×4 → `DSN-04 ·
Detail — phone` / `— laptop`; `13 History` ×4 and `DSN-06 · Rides filtered` ×3 → `DSN-06 · Ride
actions — phone`; `L12 History` ×6 → `L11 Summary details`; `L07 Settings` `row-hr-zones`,
`row-privacy`, `row-sync` → their screens; instance rows `L07` Cluster → `DSN-10 · Cluster — laptop`,
`DSN-13` Pair another device → `sheet / Add device — laptop`, `DSN-08 HR` Power zones → `DSN-05 ·
Zones — phone`.

Plain (131): the sync status/queue rows (12 Sync, L10 Sync, DSN-07 ×4), device capability rows
(DSN-01 Devices/Device fault, the Add device and Change role sheets), `DSN-02 · Locked` ×4, `DSN-04 ·
Pre-start` sensors ×4, every `DSN-08 · Data & privacy` value row, the DSN-06 lists behind its sheet,
DSN-12 library-error placeholders, setup permission rows. Chevron (`›`) and hit children removed;
label, value and rules untouched. Sample proving the box did not move: `02 Choose workout /
row-long-ride` = **358×146 @ 16,1912** before and after.

Duplicates (17 → **15** since 2026-12-14): `row` hand copies sitting exactly on a `cmp / pref-row*`
instance — `DSN-11 · File` ×9, `DSN-13 · Trusted devices` ×5, ~~`DSN-08 HR — laptop` ×2~~,
`L07 Settings` ×1 — hidden and renamed `void-row`. The `DSN-08 HR` pair went with the two 464
`cmp / pref-row` copies it belonged to, which were replaced by two 1152 `cmp / pref-row-wide` copies
(`fixes-2026-12-14-hr-row-geometry.md`); their content board carries the master's own name `row`, so
the remaining 15 are the last of this class. The instance rows keep their master-owned chevron; 3 of
them are wired, the rest have no destination.

### Leftovers — 39 surplus children, 3 ✕

`fmt`, `row-split-rev`, `row-single` are hidden variants of the dialog card: 39 copies (14 / 14 / 11)
found on the page and renamed `void-*` so no audit counts them again. The `✕` (`card>head>close`)
beside `Cancel` was hidden and renamed `void-close` on the three laptop dialog cards (`Restore`,
`Merge ride`, `Forget device`); `Cancel` is `close-overlay` on all three, so the exit stays.

What was **not** possible: a real deletion. `remove()` on an instance descendant reports success and
the shape survives (re-verified on `row-single`: still in `children`, count unchanged), and this
plugin build's component proxy exposes no variant API (`Object.getOwnPropertyNames` → `constructor`
only), so `State = default | compact` cannot be created without a second master board — which would
be a duplicate master. Clean route: rebuild `cmp / dialog` once from a compact board, or add the
variant by hand in the Assets panel.

### Verification

| test | before | after |
|---|---|---|
| interactions | 165 (115 nav · 29 open · 21 close) | **489** (439 · 29 · 21) |
| navigate-to with no live destination | 0 | **0** |
| roots / boards | 164 / 152 | **164 / 152** |
| overlapping boards | 0 | **0** |
| frames resized | — | **0** |
| rows moved | — | **0** (`row-long-ride` 358×146@16,1912 unchanged) |
| shapes removed | — | chevron/hit children only (23 in the frame pass, 22 in the deeper sweep); no board, text or rule deleted |

## Re-measure — 2026-12-13, V01.1, read-only

163 boards walked (COMPONENTS and Foundations excluded), every button-like shape read for name, text
and own/child interaction. Same families and same bucket rules as the first pass; `void-*`, static
rows without a chevron, status chips, current tab, OS/status actions and compound steppers are
`by design`; a dead control whose target frame exists nowhere on the page is `no destination`.

| Bucket | first pass | re-measure | Δ |
|---|---|---|---|
| Buttons | 1,385 | **1,354** | −31 |
| Linked | 72 (5.2 %) | **475 (35.1 %)** | +403 |
| Dead | 689 | **205** | −484 |
| By design | 485 | **571** | +86 |
| No destination | 88 | **103** | +15 |
| Interactions on page | 89 | **488 · 0 dangling** | +399 |

Basis: the page carried 133 boards at the first pass and carries 163 now (10 dialogs, 6 sheets, the
DSN-14 pair and the DSN-10 states were built since), so the total moved with the file, not only with
wiring. 488 interactions sit on 475 controls; 13 hang on hit areas that are not separate controls.

### Dead — 205, by family

| Family | Dead | Where |
|---|---|---|
| buttons | 108 | Cancel 21, Pause 16, Next 12, Primary 10, Done 6, Back 5, Quit 4, … (dialog/sheet cards, DSN-11 export states, DSN-14) |
| header slots | 31 | 26 `⚙` (mostly DSN-11), 5 `⟳` (12 Sync) |
| pause | 19 | DSN-02 stale, DSN-10 cluster, ride footers |
| tabs | 16 → **5** | dead then: tab-ride 5, tab-home 4, tab-history 4, tab-workouts 3. The rail-and-tabs pass wired 11; the 5 left are a frame's own current tab |
| rows with chevron | 14 | DSN-08 Data & privacy, DSN-09 Diagnostics, DSN-10, L10 Sync |
| rail items | 10 → **5** | the 2 DSN laptop frames without a wired rail. The pass re-measured 20 in 4 frames and wired 15; the 5 left sit behind `DSN-12`'s scrim |
| chip-hit (filter) | 4 | 13 History, DSN-06 |
| back | 3 | DSN-04 Detail |

The two arrows are later recuts and they are the only rows of this snapshot that were re-measured: the
`205` total and the other rows are the 2026-12-13 re-measure's numbers, taken before the menu, pause and
rail passes. Current dead rail/tab stand at **5 + 5** (see `prototype-links.md` §"Rail and tabs").

`No destination` 103: 47 `menu-slot` (no menu overlay exists), 40 diagnostic/value rows with
`Storage / Build / Version / ANT+ / BLE / Notifications / earlier logs`, 8 delivery rows
(`Intervals.icu`, `Garmin Connect`, `Strava`), 3 retention/restore rows, 5 header/OS slots.

### Fix next, ascending cost

1. **47 `menu-slot`** — one overlay for the whole file, the largest single gap left.
   → **done 2026-12-13.** Re-measured before the work at **60** controls, not 47: 51 laptop
   `cmp / screen-header>menu-slot` + `DSN-12 · Library error — laptop`'s own `header>menu-slot` + 9
   phone `menu` boards, 4 of them `visible = false`. One overlay surface staged at both widths
   (`menu / Overflow — phone` / `— laptop`), 56 visible slots → `open-overlay` on their device's board,
   3 rows → their screens, scrim → `close-overlay`. **Dead `menu-slot`: 0.** See `menu-overlay.md`.
   The four hidden slots stay unwired by design and are not counted as dead.
2. **39 Pause controls** → `DSN-14 · Paused / Resuming`; every target exists.
3. **26 `⚙` header slots** → `L07 Settings` / `09 Settings`.
4. **≈55 dialog and sheet exits** (Cancel 21, Next 12, Primary 10, Done 6, Export/Export FIT 4,
   Retry 2) — close-overlay or advance, no new surface.
5. **16 tabs + 10 rail items** — existing frames, two laptop rails only.
   → **done 2026-12-13.** Re-measured before the work at **16 tabs in 5 frames and 20 rail items in 4
   frames**, not 10: `DSN-01 · Add device — laptop`, `DSN-04 · Detail — laptop` and
   `sheet / Pair as control — laptop` carry hand-built `nav` boards the earlier passes had skipped.
   11 tabs and 15 rail items wired, **535 → 561** interactions, 0 dangling; the 15 left are 5 `DSN-12`
   rail items behind the modal, 5 current tabs and 5 `COMPONENTS` master children. See
   `prototype-links.md` §"Rail and tabs".

No canvas change in this pass; reads and `storage` only.

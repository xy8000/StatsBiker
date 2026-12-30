# DSN-08 — athlete and settings

Built 2026-12-10 from WP 808 (`[CAP-07] DSN-08 — Design: athlete and settings surfaces`).
Screens extended in place: `09 Settings` and `L07 Settings`. Five states live in band C7.

## Decisions the WP asked for

1. **The phone is one settings list with sections** — `ATHLETE` (FTP stepper, max-HR stepper,
   boundary caption, `Heart-rate zones` entry), `DEVICES`, `SIGNALS`, `SYNC`,
   `PRIVACY & DATA`. There is no second settings screen for values; only the detail surfaces
   below are separate, and each is one tap from the list. *(Shipped realization, #497: the
   hub is five labelled sections — `ATHLETE`, `DEVICES`, `SYNC`, `PRIVACY & DATA`, `APP` —
   each one `SectionLabel` (12/600 uppercase, an `h2`) over its items. `ATHLETE` holds the
   value cards (`Athlete name`, `FTP`, `Max heart rate`, `Power zones`, `Heart-rate zones`;
   card title `h3` 15/600, value the metric-medium step); the other four sections hold
   `pref-row-phone` (358×48) / `pref-row-wide` (1152×56) rows: `Paired devices` and
   `Cluster` under `DEVICES` (the 09 master draws Cluster directly under Paired devices —
   it is a device on the WLAN; the `Connection log` row was removed 2026-12-29, #411 — the
   per-ride log is one entry under `Diagnostics` only), one row per destination (`Intervals.icu`,
   `Strava`, `Garmin Connect`) under `SYNC`, `Retention` and `Backup & restore`
   under `PRIVACY & DATA` (the second value-less, opening the Backup & restore
   dialog with its three actions, 2026-12-30), and `Diagnostics` + `Setup` under `APP`. `SIGNALS` stays reserved
   until the WKT-21 interval-signal switches exist in the UI — no empty overline is drawn.)*
2. **Retention is not a setting on the list.** It lives on `Data & privacy` together with
   backup and the outbound switches, because all three answer the
   same question ("what do you hold, and what leaves?"). `Restore starter workouts` moved to
   that screen on the phone — the list had no room left and it is a data action; `L07` keeps
   it in its Workouts block. *(Shipped realization, #497 / issue 677: on the hub `PRIVACY & DATA` is the
   section; it carries the `Retention` row (`Keep raw forever` / `12 months` / `6 months`,
   opening the Retention dialog) and the value-less `Backup & restore` row, which opens the
   Backup & restore dialog (`Back up now` primary beside `Close`; `Restore…` and
   `Restore starter workouts` as full-width body secondaries).)*
3. **Heart-rate zones are five band rows, never a chart.** Z1–Z5 at
   `50–60 / 60–70 / 70–80 / 80–90 / 90–100 %` of max HR, each row carrying the band, the
   percent range and the bpm range derived from 185 bpm. On the laptop they are a five-row
   table with a `% MAX HR` and a `BPM` column. The rows use a **neutral chip** on purpose:
   the Z1–Z7 colours belong to the power palette, and ANA-12 forbids the two models sharing
   a palette meaning.
4. **A changed FTP announces its boundary inline.** The caption
   `Applies from the next segment boundary` sits directly under the FTP/max-HR steppers on
   the phone; the laptop carries it in the header subtitle. No toast, no second dialog — the
   value stays visible while the rule is stated once.
5. **Max HR has no default.** The zones screen states `185 bpm · estimated from age 34 ·
   ±10–12 bpm typical`, offers `Estimate from age` (220 − age) and `Type a measured value`
   as two separate rows, and says that an estimate is stored as an estimate.
6. **Permissions are their own phone screen** (five rows do not fit the list). Purpose line
   under every label, a tick on granted rows, an exclamation on the denied row, `Open system
   settings` immediately below it, and `Not asked` kept neutral. The denied row says what
   stops working, not that something failed.
7. **Migration and rollback are worded for the athlete**: `Schema — Version 3`,
   `Migrated — 12 Dec 06:40, v2 → v3`, `Roll back to version 2 — restores the v2 store · 47
   rides`, and the rule that without the pre-migration backup the action is disabled and says
   why, never hidden.
8. **Outbound is a section of destinations, not fine print**: `OUTBOUND` lists the four destination
   switches (`Intervals.icu`, `Planned workouts`, `Templates`, `Ride upload`, each `Off`; the phone
   shows `Intervals.icu`), with the sentence that no third-party call happens by default and all-off
   is a complete app. There is no telemetry row and no telemetry copy: the app is local and has no
   outbound destination (2026-12-12). *(Shipped realization, #497: the hub carries the
   sentence as the footnote of its `SYNC` section under the three destination rows; the Sync
   screen itself is a follow-up.)*

## Masters added

| master | size | children | used by |
|---|---|---|---|
| `cmp / pref-row-phone` | 358×48 | label, value, chevron | 12 rows on `09 Settings` and the three phone DSN-08 frames |
| `cmp / hr-zone-row` | 358×44 | chip, name, range, pct | 5 rows in `DSN-08 · Heart-rate zones — phone` |
| `cmp / perm-row` | 358×64 | check-box, hidden check-glyph, label, purpose, state | 5 rows in `DSN-08 · Permissions — phone` |

## Frames

| frame | size | position | what it shows |
|---|---|---|---|
| `09 Settings` | 390×844 | 0, 8600 | extended: athlete steppers moved under `ATHLETE`, boundary caption, `Heart-rate zones` entry, three `pref-row-phone` rows replacing hand-drawn ones, `PRIVACY & DATA` entry, version line |
| `L07 Settings` | 1440×900 | 0, 18 300 | extended: subtitle, `Heart-rate zones` and `Privacy & data` entries under the signals block |
| `DSN-08 · Heart-rate zones — phone` | 390×844 | 0, 39 400 | max HR with its estimate state, five band rows, two change actions, power-zone separator |
| `DSN-08 · Permissions — phone` | 390×844 | 414, 39 400 | five permission rows, denied row with the route into system settings |
| `DSN-08 · Data & privacy — phone` | 390×844 | 0, 40 400 | storage, retention, backup, outbound, restore (schema row removed 2026-12-12, §29) |
| `DSN-08 · Heart-rate zones — laptop` | 1440×900 | 0, 41 400 | the same five bands as a table, the two actions as **two stacked 1152 rows** (`cmp / pref-row-wide`, `y 636` / `692`; 464-wide pair replaced 2026-12-14) |
| `DSN-08 · Data & privacy — laptop` | 1440×900 | 1488, 41 400 | two-column storage / outbound, export, back-up action (migration block removed 2026-12-12, §29) |

TV band moved to `y 42 700`; page holds 68 root boards, 0 overlaps.

## Open items (not redrawn)

- **`cmp / toggle` does not exist** — the six signal switches (three on `09`, three on `L07`)
  are still hand-drawn 44×24 pills. They render consistently, so they were left alone rather
  than replaced with a new master whose knob geometry would then differ from every existing
  switch. A toggle master should be built once and adopted on both clients in one pass.
- **`cmp / pref-row` is 464 wide** — the phone-sized row (`label` 13/400 + `value` 13/600). The old
  reading, *"its children are absolute, so it cannot be resized"*, is wrong: it is a flex row and 21
  copies are resized on it (20 × 272 on `DSN-01` / the `sheet / … — laptop` frames, 1 × 358). What
  the laptop lacked was a **wide master**; that is `cmp / pref-row-wide` (1152 × 56, `label` 15/600 +
  `value` 13/400). Since 2026-12-14 it carries the HR frame's two change actions too, so the 464
  master has **no native-width screen use left** — only resized copies
  (`fixes-2026-12-14-hr-row-geometry.md`). Whether a 272 variant should replace the resized copies is
  a library decision, not redrawn here.
- §16 of the style guide calls a two-state setting a split button; WKT-21 asks for switches
  the athlete turns on and off. The screens follow WKT-21. This conflict is recorded for the
  operator, not silently resolved.

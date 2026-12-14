# 92 header instances lost their copy — restored 2026-12-13

File `V01.1`, page `Page 1`, 167 roots / 155 boards, `Dark` active. Read-only measurement at
~22:25, restored at ~22:40. Nothing was drawn, moved or resized; the edit is `characters` on the
`title`/`subtitle` text layers and `hidden` on `back-block`/`subtitle`.

## What was broken

115 boards carry a text layer named `title`. **91 of them rendered the master's placeholder copy**
— 40 phone frames reading `Devices` / `Sub-line` (subtitle hidden), 51 laptop frames reading
`Title` / `Subtitle` (both visible). The remaining frames were intact (`07 Free ride`, `08 Setup`,
the four `DSN-01 · Pair …` hand-built headers, `DSN-04 · Detail — phone`, `DSN-14` ride frames, …).

The card measured 92 (40 + 52). The page holds **91** header layers in the placeholder state; a full
sweep for `Title` / `Subtitle` / `Sub-line` leaves 0 outside `COMPONENTS` after the fix, so a 92nd
placeholder does not exist in this file state. Every number below is 91, not 92.

Three things were lost in the same event, and they are one cause:

| lost | evidence |
|---|---|
| the instance's text override | 91 titles read the master's default copy |
| the phone's hidden `back-block` | all 39 phone headers rendered the chevron; the record keeps it hidden on 10 |
| the per-frame type size | `DSN-12 · Library error — phone` reads 24/600, its record says 15/18 |

**Cause: the `title` + `subtitle` pair was wrapped into a `title-block` board in both masters**
(`cmp / screen-header`, `cmp / screen-header-phone`). Penpot rebuilds a master's children in every
instance when its structure changes, so both masters now hold `title-block / title` and
`title-block / subtitle`, and every instance rendered the master's own copy. The wrapper is visible
in the tree: the title sits at `0,0` inside a 246×30 `title-block` that itself sits at `60,9`.
This is the failure `responsive.md` §8 warns about — *"Moving a master's children into a group block
drops their per-instance overrides … after grouping a phone header, 40 instances all rendered the
master's text"* — and it is a regression from today: `exports/dark-01-home.png` (09:48) shows
`Xy8000` + `⚙` with no chevron, `exports/l12-after.png` (16:06) shows `History` / `6 rides · all synced`.

## What was restored — 91 frames

Copy is taken from the documents, not from invention. Four classes, counted:

| class | frames | where the string comes from |
|---|---|---|
| quoted by a document | **34** | `adoption.md` §2/§3, `structure-matrix.md`, `coverage-matrix.md`, `dsn-07`/`dsn-10`/`dsn-11`/`dsn-13`, `fixes-2026-12-13-four.md`, `dsn-alignment.md`, `dsn-06` |
| documented family default | **13** | `dsn-10-cluster.md:62` — *"`cmp / screen-header` with title `Cluster` and subtitle hidden"* |
| documented on the same screen's other client | **30** | the twin frame's record (e.g. `L04` ← `05 Summary`, `DSN-06` ← `13 History`, `DSN-11` ← `05 Summary`) |
| screen-name convention, no document quotes it | **13** | the eight `DSN-08` / `DSN-09` sub-page headers below |

The 13 name-derived titles are the only ones the record does not quote. They follow the file's own
convention (a sub-page header reads its surface name — `Pair a device`, `Enter the code`, `Trusted
devices`, `Field mapping`, `Cluster`, `Parity`, `Change role`, `Add device`, `Export log`,
`Blocks`), and they are listed here so they can be vetoed line by line:

| frame | title | note |
|---|---|---|
| `DSN-05 · Zones — phone` | `Zones` | no `dsn-05` doc exists |
| `DSN-08 · Heart-rate zones — phone` / `— laptop` | `Heart-rate zones` | `dsn-08` names the surface, never the header string |
| `DSN-08 · Permissions — phone` | `Permissions` | same |
| `DSN-08 · Data & privacy — phone` / `— laptop` | `Data & privacy` | same |
| `DSN-08 · Retention — phone` / `— laptop` | `Retention` | same |
| `DSN-08 · Backup & restore — phone` / `— laptop` | `Backup & restore` | same |
| `DSN-09 · Diagnostics — phone` | `Diagnostics` | `dsn-09` calls the screen "Diagnostics", never quotes the header |
| `DSN-09 · Connection log — phone` / `— laptop` | `Connection log` | same |

Two of the name-looking frames are **not** name-derived: `DSN-08 · Delete old rides — phone`/`— laptop`
read `Data & privacy` (`dsn-06:57` — *"the same screen + confirmation dialog"*), and
`DSN-09 · No ride logged — phone` reads `Connection log` (`dsn-09:6` — *"`No ride logged yet` is its own state"* of the log).

## Back control — 10 hidden, 29 visible

`back-block` is hidden on exactly the frames the record names: `01 Home`, `05 Summary`, `13 History`
(`adoption.md` §2/§3), their clones `DSN-06 ×3` and `DSN-11 ×4`, and `responsive.md:296`'s
*"10 of the 31 phone headers put it at 0"*. The other 29 phone headers keep the master's chevron.
The nine laptop frames that hide it were intact and were not touched (`L01`, `L04`, `L06`, `L07`,
`L08`, `L12`, `DSN-06 · Duplicate ride`, `DSN-11 · File`, `L06 Setup · Continue`).

## One line left unrendered

`DSN-10 · Cluster — phone`'s subtitle. `coverage-matrix.md` §17.3 records it as shown and carries
`CLU-01`'s discovery sentence — `on WLAN via mDNS · no server, no internet · a peer leaves the list
3 s after it stops advertising` (103 characters) — and `dsn-10-cluster.md:146` records the header it
needed: *"20/600 at +23 and 12/400 at +50"*. The regression took the sizes and the box as well, so the
string now wraps over three lines inside the 246×30 block and collides with both the title and the
`State` notice under it (exported and inspected). The string is written on the layer and the layer is
left **hidden**; rendering it needs the taller header box that frame had, which is a layout decision
for the next pass, not a copy decision. Every other subtitle that the record shows renders inside its
box.

## Read-back

| frame | title | subtitle | back |
|---|---|---|---|
| `01 Home` | `Xy8000` | hidden | hidden |
| `09 Settings` | `Settings` | hidden | visible |
| `L12 History` | `History` | `6 rides · all synced` | hidden |
| `DSN-13 · Pair a device — phone` | `Pair a device` | `no account · no server` | visible |
| `DSN-10 · Parity — laptop` | `Parity` | `one record, five classes — written once by the Main, read by every member` | visible |

- 91/91 header layers read the intended copy; **0** visible `Title` / `Subtitle` / `Devices`
  placeholders remain (the six boards that read `Devices` are the devices screens: `L08`,
  `DSN-01 ×2`, `sheet / Add device`, `sheet / Pair as control`, `sheet / Change role`).
- Root boards: **167**, unchanged. No frame moved or resized — the edit is text and visibility only.
- Renders: `exports/header-restore-01-home.png`, `header-restore-09-settings.png`,
  `header-restore-l12-history.png`, `header-restore-l01-workouts.png`, `header-restore-l06-setup.png`,
  `header-restore-dsn13-pair-phone.png`.

## Open

1. **Type sizes were lost with the copy.** `DSN-12 · Library error — phone` is recorded as 15/18 title
   + 11/13 subtitle at `y 5`/`y 27`; it now renders the master's 24/600. The same class of override
   probably existed on other two-line phone headers. Re-reading and restoring per-frame sizes is its
   own pass — it changes ink, not copy, and this run deliberately stayed on `characters` + `hidden`.
2. **The `title-block` wrapper is the cause and is still in both masters.** Any future master edit
   repeats this loss; a `BP`/per-instance note or a rebuild that keeps the text a direct child would
   prevent it.
3. **`DSN-10 · Cluster — phone`'s subtitle** — see above.
4. **25 of the 91 frames carry copy that no document quotes verbatim** (13 name-derived, and 12 of the
   30 twin-derived where the twin was documented but the frame's own record is silent). They read
   plausibly and consistently, but they are not audited strings.

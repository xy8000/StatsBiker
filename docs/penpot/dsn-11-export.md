# DSN-11 — exporting a finished ride

Started 2026-12-10 from the CAP-04 backlog (`DATA-05`); re-staged onto the ride detail 2026-12-12.
One surface per client: `Export` 200×40 on `L11 Summary details` (the laptop ride detail), one
three-format choice surface and the three states (exporting / written / failed) in bands A and B.
No screen of its own — export is a step on the ride the athlete is already looking at. The phone
reaches it from `05 Summary`'s `⋯` menu: that client has no separate detail screen and no room for
a fourth action.

## Decisions the WP asked for

1. **`Export` sits on the ride detail, not in the summary's action band.** Measured, not guessed:
   - The band on `L04 Summary` (y 812, h 40) carried a fourth action on 2026-12-10 (`Export`
     664→864). That is withdrawn: `L04` reports a finished ride and its band is three actions again
     — `Quit` 784→984, `Connection log` 1000→1200, `Done` 1216→1416, 16 px gutters — and
     `action-export` is gone from the frame.
   - `L11 Summary details` carries one `Export` `cmp / button-secondary` instance, 200×40 at
     1216,812 (abs 2704,16912), label `Export`, bottom-right of the content column and 48 px above
     the board's bottom edge. `L11` has no action row, so this button is the only control under the
     graph; it is not part of a band.
   - `05 Summary`'s bottom bar (390×88 at y 756) still holds `Quit` 16→148 and `Done` 174→374 —
     26 px free, less than one 44 px tap target. The phone entry is the header `⋯` (44×44 at
     330,18): it opens the overflow menu — `menu / Overflow — phone`, card 190×136 at 184,66,
     right-aligned under the slot — whose first row is `Export ride · FIT` (174×40 at 8,8). The
     hand-built `menu-popover` (190×56 at 184,66) was that row's predecessor and was retired on
     2026-12-13 (`menu-overlay.md`). No fourth action, no third slot, `Done` does not re-flow.
2. **Three formats, FIT primary, on one `cmp / segmented-3`.** The segment control is the page's
   existing three-way choice master (358×40, 119/119/120): `FIT` selected (`#5B8CFF` on
   `#0B1020`), `TCX` and `CSV` inactive. `FIT · primary — laps carry target power, gaps stay
   events` sits under it as the only sentence; the segment order itself carries "one primary".
3. **Phone is the existing bottom sheet, laptop is the existing dialog.** The phone reuses the
   `bottom-sheet` composition from `DSN-05 · Blocks sheet — phone` — 45 % scrim, 390-wide card,
   grabber, 18/600 title, ✕ at 336, full-width 48 action, home indicator. The laptop has no popover
   master (`menu` is a 40×40 glyph button, not a surface), so the dialog is the only option; the
   page's `cmp / notice-dialog` is the dialog *language* (bg `#1F2630`, 1 px `#2A3340`, radius 12,
   18/600 title, 2 actions), but its three-part structure is fixed (head / body / two actions) and
   a component instance cannot be restructured, so the export dialog is a `dialog` board built once
   at 406×274 and cloned per state (since 2026-12-11 an instance of `cmp / dialog` — see
   `component-inventory.md`). Both clients therefore share one composition: title, one
   contents line, `FORMAT`, segment, caption, rule, actions.
4. **The choice states what leaves, not why.** One line at 11–12 px:
   `50:00 · 2,997 samples · 6 laps · FTP 225 W · HR max 185` — sample count, interval boundaries,
   and the athlete values the ride was ridden at (DATA-13). No paragraph, no format essay.
5. **The export is cancellable.** It copies an immutable, already-finalised ride; cancelling
   discards a temporary file and nothing else, so the progress state keeps a `Cancel` action.
6. **The written state carries name, size, place and next.** `2026-12-02_0812_sweet-spot-3x10.fit`,
   `412 KB · 2,997 samples`, `Files › Downloads`, then `Share` / `Show in folder` and `Done`.
7. **The failed state is one line plus retry.** `Could not write the file` /
   `Downloads is full · 412 KB needed`, `Retry` primary, `Cancel` secondary, and a `#6B7686`
   reassurance line (`Nothing was written · the ride is unchanged`) — no diagnostic dump.
8. **No new screen.** Export belongs to a ride the athlete is already looking at; the states are
   `L11` (laptop) and `05` (phone) with a surface over them, so they sit in band A and band B beside
   the screens they belong to. **Position since issue 416 (2026-12-29):** on the laptop `Export`
   is a leading action of the shared shell footer (`LaptopShell` `.sb-laptop-shell__footer` /
   `.sb-wide-action-bar`), 200 × 44 at the 44 px floor, left of the one primary on `L04`
   (`Delete…` · `Export` · `Done`) and beside `Delete…` with no primary on the stored ride `L11`
   (`Ride details`) — the detail has no action row of its own and the frozen `L11` box at
   1216,812 is the design record only.

## Action zones measured

| client | zone | box | occupied | free | entry |
|---|---|---|---|---|---|
| laptop `L11` | content, bottom-right (frame); shared shell footer since issue 416 | 1216,812 · 200×40 | 1216→1416 (200) | 264→1216 left of it, 48 below it | `Export` alone; the detail has no action row — in the build `Delete…` · `Export` sit in the window-bottom footer, no primary |
| laptop `L04` | action band | 264,812 · 1152×40 | 784→1416 (632, three 200×40 at 784 / 1000 / 1216) | 264→784 (520) | none — the export entry moved to the ride detail (2026-12-12) |
| phone `05` | header `⋯` | 330,18 · 44×44 | popover 184,66 · 190×56 | bar 16→148 + 174→374, 26 px free | one 174×40 row, `Export ride · FIT` |

`L04`'s three actions are 200 wide each at 784 · 1000 · 1216 — 16 px apart, the same rhythm as
`L11`'s content column. The inherited-`bg` artefact noted in the 2026-12-10 pass (a 120-wide `Quit`
over a 200-wide `bg`) went with the fourth action.

## The choice surface

Phone sheet 390×292 at 0,552 (frame 414,6400 → abs 414,6952); laptop dialog 406×274 at 517,313
(abs 517,49013). Both at 24/16 insets, same order:

| element | phone box (in sheet) | laptop box (in dialog) |
|---|---|---|
| title 18/600 | 16,26 · 300×26 | 24,18 · 320×24 |
| close ✕ | 336,28 · 38×22 | 362,18 · 20×24 |
| `Cancel` (phone only) | 264,28 · 64×22 | — |
| contents 11–12/400 | 16,58 · 358×16 | 24,50 · 358×16 |
| `FORMAT` (`cmp / section-label`) | 16,88 · 358×20 | 24,82 · 358×20 |
| `cmp / segmented-3` | 16,110 · 358×40 | 24,106 · 358×40 |
| caption 11/400 | 16,158 · 358×16 | 24,154 · 358×16 |
| rule | 16,190 · 358×1 | 24,186 · 358×1 |
| actions | `Export FIT` 16,206 · 358×48 | `Cancel` 24,202 + `Export FIT` 211,202 · 171×48 each |

`Cancel` sits beside the ✕ on the phone sheet: 264,28 · 64×22, 12/600 `#A7B1C0`, right-aligned
on the ✕'s 22-high baseline (both boxes y 28, h 22), 8 px gutters each side. The title's box
narrows 300 → 240 to seat the three — 16 + 240 + 8 + 64 + 8 + 38 + 16 = 390. Both `✕` and
`Cancel` close to `05 Summary`; the laptop dialog keeps its single ✕.

## States

| frame | box | what it shows |
|---|---|---|
| `DSN-11 · Export — phone` | 414, 6400 · 390×844 | scrim 45 % over `05 Summary`; sheet: `Export ride`, contents line, `FORMAT` (segment still reads `Off / Download / Two-way` — see open items), `Export FIT` |
| `DSN-11 · Exporting — phone` | 828, 6400 · 390×844 | `Exporting FIT`, 358×6 track at 62 % (fill 222), `1,842 of 2,997 samples · 62 %`, `One resolved series per metric · gaps kept as events`, `Cancel export` |
| `DSN-11 · Exported — phone` | 1242, 6400 · 390×844 | `#3DD68C` notice `FIT file written` / `412 KB · 2,997 samples`, file name, `Files › Downloads`, `Share` + `Done` |
| `DSN-11 · Export failed — phone` | 1656, 6400 · 390×844 | `#FF6B6B` notice `Could not write the file` / `Downloads is full · 412 KB needed`, `Nothing was written · the ride is unchanged`, `Retry` + `Cancel` |
| `DSN-11 · Export — laptop` | 0, 48 700 · 1440×900 | 62 % scrim over `L11`; 406×274 dialog at 517,313 — same anatomy, 171-wide actions |
| `DSN-11 · Exporting — laptop` | 1488, 48 700 · 1440×900 | over `L11`; progress at 62 %, `Cancel export` 358×48 |
| `DSN-11 · Exported — laptop` | 2976, 48 700 · 1440×900 | over `L11`; success notice, file name, `Files › Downloads`, `Show in folder` + `Done` |
| `DSN-11 · Export failed — laptop` | 4464, 48 700 · 1440×900 | over `L11`; danger notice, reason line, `Retry` + `Cancel` |

Band C10 starts at y 48 700; the phone frames sit in band A at y 6400, right of `05 Summary`.

## Edits to existing frames

| frame | change | box |
|---|---|---|
| `L04 Summary` | `Export` removed (2026-12-12); the band re-levels to `Quit` / `Connection log` / `Done`, all 200×40 at 784 / 1000 / 1216 | 784→1416 · 40 high on the 812 baseline |
| `L11 Summary details` | `cmp / button-secondary` instance `action-export`, label `Export` — the single export entry (DATA-05) | 1216, 812 → abs 2704, 16912 · 200×40 |
| `05 Summary` | header `⋯` → `open-overlay` on `menu / Overflow — phone`; its `Export ride · FIT` row (`item-export` 174×40 at 8,8) is the phone's entry. The hand-built `menu-popover` 190×56 at 184,66 was retired 2026-12-13 | card 184, 66 → abs 184, 6466 · 190×136 |
| `13 History` | no per-row `Export` (removed 2026-12-12); the row keeps `workout` at 300→270 and its sync column ends at 344, chevron flush at 358 | — |

`05 Summary` keeps its two-slot bar (`Quit` / `Done`) — the phone entry is the `⋯` menu, not a
fourth action, which is the measurement in decision 1. `L12 History` is untouched.

## Components

Instanced in the new frames: `button-primary`, `button-secondary`, `segmented-3`, `section-label`,
`notice-row` (success and danger tones), plus the full `05`/`L11` anatomy that the frames clone
(`screen-header-phone`, `screen-header`, `nav-rail`, `bottom-bar-2`, `device-chip`, `list-tile`,
`chart` and the `action-export` button on the detail).

**Missing masters (reported, not solved):** `bottom-sheet` (the phone sheet, used by `DSN-05` and 4
frames here). It is a container, so it was built from tokens and cloned; every control inside it is an
instance.

`export-dialog` **is solved** (2026-12-11): the four laptop states are now instances of `cmp / dialog`
(406 × 274, header + body slot + three action rows, anatomy in `component-inventory.md`). The body
content — the `FORMAT` label, the `segmented-3`, the progress block, the notice rows — stays as a
sibling board `dialog-body` inside each frame, because a component copy refuses `appendChild`
(`Cannot change the structure of a component copy`); that is the slot's documented mechanism, not a
regression. All four frames were exported before and after the conversion and are **pixel-identical**
(0 differing pixels at 1440 × 900).

## What is deliberately absent

- **No round-trip receipt on screen.** The acceptance test is a FIT validator matching sample count,
  start time, duration and average power; a frame can only state the counts it will write.
- **No "Open in Intervals.icu".** Export is local; upload is `SYNC-01` and has its own surface.
- **No third destination or cloud provider.** `DATA-12` full-store export is a different feature.
- **No overwrite/confirm state.** An export never mutates the ride, so there is nothing to confirm.
- **No export action on `L04` or in either summary's action band.** The ride detail is where a ride
  is read, so the action lives there; `L04`'s band stays `Quit` · `Connection log` · `Done`.
- **No format explanation paragraph.** One caption line under the segment; the formats are known
  names and the requirement is the primary one, not a comparison table.

## v0.2 deviation — Q32 = c (recorded 2026-12-18)

The operator answered Q32 as **(c)**: the export goes through the **native OS save dialog**
(`tauri-plugin-dialog` in the laptop shell), followed by the synchronous write of option (a).
Operator's words: *"Hier würde ich eigentlich gerne in den Share-Dialog des Betriebssystems fallen."*
The states above stay as the design record; the v0.2 build differs from them here:

- **The destination is chosen in the OS save dialog, not fixed.** `Files › Downloads` is replaced by
  the shell's save dialog, opened with the suggested name
  `YYYY-MM-DD_HHMM_<workout-slug>.<fit|tcx|csv>` (computed in the core,
  `ExportPreviewDto.suggestedFileName`); cancelling the dialog writes nothing and is not an error
  state.
- **No `Exporting … 62 %` state and no `Cancel export` while writing.** The write is synchronous and
  finishes in milliseconds; the export action is disabled while it runs. No percentage is drawn.
- **No `Share` and no `Show in folder` buttons.** The written state shows the success notice, the
  file name, size, sample count, the full path the athlete chose (`place`) and `Done`. The OS
  share sheet the operator named is not part of v0.2; the save dialog is the system surface the
  export goes through.
- **The failed state is kept as drawn** (`Retry` / `Cancel`, one-line reason,
  `Nothing was written · the ride is unchanged`); `Retry` re-opens the save dialog so another place
  can be chosen.
- The rest of the record stands: one export entry (the ride detail), three formats from one model,
  FIT primary, the contents line, the caption and the `DSN-11 · File` contract sheet.

## Open items (reported, not silently changed)

- **Phone in-place export is resolved** (2026-12-13): the header `⋯` opens the overflow menu
  (`menu / Overflow — phone`), whose first row is `Export ride · FIT`. That surface replaced the
  190×56 `menu-popover` board on 2026-12-13 — the board is deleted, not hidden. The two-slot bar is
  untouched; a fourth action would still need `bottom-bar-3` (114/114/114), which re-flows `Done` and
  stays ruled out.
- **The phone sheet's `FORMAT` segment — closed 2026-12-19.** The phone sheet now reads
  `FIT / TCX / CSV` with `FIT` active and the `FIT · primary — laps carry target power, gaps stay
  events` caption, matching the laptop dialog. Both clients state the native OS save dialog on the
  choice state (`Native save dialog · 2026-12-02_0812_sweet-spot-3x10.fit`); the `Exporting` frames
  are removed, the written state shows the full path chosen and a single `Done` (no `Share`, no
  `Show in folder`), and the failed state keeps `Retry` / `Cancel` with the retry returning to the
  choice state. See `fixes-2026-12-19-v02-gaps.md`.
- `13 History` rows are hand-built boards, not `cmp / list-tile` instances, and the per-row `Export`
  text that sat in them (2026-12-10) is gone with the move to the detail; a future row master only
  has to absorb the row anatomy.
- The laptop action row is now three 200-wide actions 16 px apart (784 · 1000 · 1216); the earlier
  0 px `Connection log`→`Done` join disappeared when the fourth action was withdrawn.
- `Files › Downloads` is a static destination; on iOS the share sheet decides, so the written state
  says the place generically.

## Re-staged onto the detail, 2026-12-12

The eight states were first cloned from the two summaries, so the four laptop frames still carried
`L04`'s six stat tiles, zone table and four-button band. Each laptop frame was rebuilt as: delete
every child except `scrim`, `cmp / dialog`, `dialog-body`; then clone the seven children of `L11`
back in at their own boxes, backdrop first.

| frame | removed (stale) | added |
|---|---|---|
| all four `… — laptop` | `stat-1…6`, `zone-bar`, `zone-table` (43 children), `ss-note`, `sync-state`, `action-details` (the header `Details` link), `cmp / button-secondary` (`Connection log`), `action-quit`, `action-export` at 664,812, `action-done` — 15 children, i.e. all of `L04` | `chart` 264,104 · 1152×520 · `facts` 264,648 · `devices` 264,680 · `snapshot` 264,704 · `action-export` 1216,812 · 200×40 |

The header title follows the master (`Ride complete` → `Ride details`); the subtitle is unchanged.
Dialog boxes, copy and the `cmp / dialog` instance were not touched: 517,313 · 406×274 and
`dialog-body` 541,363 · 358×136 are identical in all four states, before and after.

The four phone states needed no re-stage: node by node (depth 4, index-aware) their backdrop already
equals `05 Summary` with zero size or text differences — the sheet and its scrim are the only extra
children, and the header popover is the only missing one (correct, the sheet is open). That client
has no ride-detail screen, so `05 Summary` **is** the detail and is the screen the states sit on.

Overlaps: per laptop frame 2 → 1 intersecting sibling pairs; the remaining pair is
`screen-header` ∩ `nav-rail` (240×64 at 0,0), which every laptop frame has. All eight export again
with 0 new overlaps and the inventory diff above shows only the intended moves.

## The file's contents — one contract sheet, 2026-12-12

`DATA-05`'s evidence cell kept naming the same four holes — laps with target power, the gaps as
events, the source-change field, the FIT round trip — and no surface carried them, because the
four state frames stop at `Exported`. A fifth board answers it without becoming a screen:
`DSN-11 · File — laptop` at `5 952, 48 700`, 1440 × 900.

**Why it has no chrome.** §8 above says export adds no screen, so this board is a sheet, not a
route: `back` and `menu-slot` hidden, title at **264** (the header's 264-when-back-hidden rule),
`nav-rail` hidden. It reads as the app's type on a blank page and cannot be mistaken for a
destination. Nothing navigates to it; it exists where `DSN-11 · Exported — laptop`'s
`Show in folder` would have put the athlete.

**Nothing is hand-drawn.** Nine `cmp / pref-row-wide` instances (label 15/600; value 13/400,
left-aligned from 644, 772 wide), three `cmp / section-label` instances, three texts cloned from
`L04`'s `ss-note`, and the header's own title/subtitle overrides. No master was edited, so the
sheet costs two masters' worth of instances and no new anatomy.

| Section (y) | Rows | Values |
| --- | --- | --- |
| `RECORD` 96 | `SAMPLES` 120 · `STREAM` 176 · `SERIES` 232 · `GAPS` 288 · `SOURCE CHANGE` 344 | 2,997 at 1 Hz, no resampling · three channels per source, timestamps kept · one resolved source per metric, both raw sources in the log · two gaps as events · 09:04 Assioma → Kickr V5, event + developer field |
| `LAPS AND TARGETS` 432 | `LAPS` 456 · `THRESHOLD POWER` 512 | 6 blocks with target power 200 / 210 / 225 W · FIT `threshold_power` 225 W, HR max 185, this ride's own |
| `ROUND TRIP` 600 | `VALIDATOR` 624 · `TCX · CSV` 680 | 2,997 samples, start / duration / avg power within 0.1 % · same timestamps and values |

Captions at 752 and 776 (`FIT is an export only …`, `No NP, IF or TSS is computed here …`), footer
at 856: `Written from the ride detail · the only export entry in the app · 412 KB on disk, nothing
else leaves.` The name, size and sample count are `DSN-11 · Exported — laptop`'s own
(`2026-12-02_0812_sweet-spot-3x10.fit`, `412 KB · 2,997 samples`), so the two cannot drift.

Page root 108 → **109**, 0 overlaps, extent unchanged at `7 926 × 59 300`. Export read back after
the last edit; the first version had three sections at 96 / 376 / 544 and no `SERIES` row — the
sections were re-cut for the fifth row and the whole board re-exported.

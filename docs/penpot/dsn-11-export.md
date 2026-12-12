# DSN-11 — exporting a finished ride

Started 2026-12-10 from the CAP-04 backlog (`DATA-05`). One surface per client: `Export` as a fourth
action on `L04 Summary`, a per-row `Export` in `13 History`, one three-format choice surface and the
three states (exporting / written / failed) in bands A and B. No screen of its own — export is a
step on the two summaries and on the ride's row in history.

## Decisions the WP asked for

1. **The laptop action zone carries a fourth action; the phone one does not, so the phone entry
   lives on `13 History`.** Measured, not guessed:
   - `L04 Summary`, action band y 812, height 40 (bottom 852): `Quit` 880→1000, `Connection log`
     1016→1216, `Done` 1216→1416. Content column 264→1416. Free band 264→864 = **600 px**. A
     200×40 `cmp / button-secondary` at 664→864 keeps the 16 px gutter to `Quit` and the 40 px
     baseline; nothing in the row moves.
   - `05 Summary`, bottom bar 390×88 at y 756: slots 16→148 (132) and 174→374 (200). Used 332 of
     358, **26 px free** — less than one 44 px tap target — and the content column is flush with
     the bar (the `Zones` tile ends at 756), so there is no vertical slack either. The header's
     `action-slot` (44×44 at 314) is already the `⋯` menu. A fourth action would mean either a
     third 114-wide slot (re-flowing `Done` 200→114) or a new content row; neither is allowed, so
     the phone's entry is a per-row `Export` in the ride's own list on `13 History`, one per ride.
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
   the same two summaries with a surface over them, so they sit in band A and band B beside the
   screens they belong to.

## Action zones measured

| client | zone | box | occupied | free | fourth action |
|---|---|---|---|---|---|
| laptop `L04` | action band | 264,812 · 1152×40 | 784→1416 (632, three 200×40 at 784 / 1000 / 1216) | 264→784 (520) | none — the export entry moved to the ride detail (2026-12-12): `L11` `Export` at 1216,812 · 200×40 |
| phone `05` | bottom bar | 0,756 · 390×88 | 16→148 + 174→374 (332) | 26 px between slots | none — third slot would re-flow `Done` 200→114 |

`Quit`'s instance is 120 wide while its inherited `bg` remains 200 wide and transparent; the
measured row is unchanged. `Connection log` and `Done` meet at 1216 with no gutter — pre-existing,
left alone because closing it would move `Done`.

## The choice surface

Phone sheet 390×292 at 0,552 (frame 414,6400 → abs 414,6952); laptop dialog 406×274 at 517,313
(abs 517,49013). Both at 24/16 insets, same order:

| element | phone box (in sheet) | laptop box (in dialog) |
|---|---|---|
| title 18/600 | 16,26 · 300×26 | 24,18 · 320×24 |
| close ✕ | 336,28 · 38×22 | 362,18 · 20×24 |
| contents 11–12/400 | 16,58 · 358×16 | 24,50 · 358×16 |
| `FORMAT` (`cmp / section-label`) | 16,88 · 358×20 | 24,82 · 358×20 |
| `cmp / segmented-3` | 16,110 · 358×40 | 24,106 · 358×40 |
| caption 11/400 | 16,158 · 358×16 | 24,154 · 358×16 |
| rule | 16,190 · 358×1 | 24,186 · 358×1 |
| actions | `Export FIT` 16,206 · 358×48 | `Cancel` 24,202 + `Export FIT` 211,202 · 171×48 each |

## States

| frame | box | what it shows |
|---|---|---|
| `DSN-11 · Export — phone` | 414, 6400 · 390×844 | scrim 45 % over `05 Summary`; sheet: `Export ride`, contents line, `FORMAT` FIT/TCX/CSV with FIT selected, `Export FIT` |
| `DSN-11 · Exporting — phone` | 828, 6400 · 390×844 | `Exporting FIT`, 358×6 track at 62 % (fill 222), `1,842 of 2,997 samples · 62 %`, `One resolved series per metric · gaps kept as events`, `Cancel export` |
| `DSN-11 · Exported — phone` | 1242, 6400 · 390×844 | `#3DD68C` notice `FIT file written` / `412 KB · 2,997 samples`, file name, `Files › Downloads`, `Share` + `Done` |
| `DSN-11 · Export failed — phone` | 1656, 6400 · 390×844 | `#FF6B6B` notice `Could not write the file` / `Downloads is full · 412 KB needed`, `Nothing was written · the ride is unchanged`, `Retry` + `Cancel` |
| `DSN-11 · Export — laptop` | 0, 48 700 · 1440×900 | 62 % scrim over `L04`; 406×274 dialog at 517,313 — same anatomy, 171-wide actions |
| `DSN-11 · Exporting — laptop` | 1488, 48 700 · 1440×900 | progress at 62 %, `Cancel export` 358×48 |
| `DSN-11 · Exported — laptop` | 2976, 48 700 · 1440×900 | success notice, file name, `Files › Downloads`, `Show in folder` + `Done` |
| `DSN-11 · Export failed — laptop` | 4464, 48 700 · 1440×900 | danger notice, reason line, `Retry` + `Cancel` |

Band C10 starts at y 48 700; the phone frames sit in band A at y 6400, right of `05 Summary`.

## Edits to existing frames

| frame | change | box |
|---|---|---|
| `L04 Summary` | `Export` removed (2026-12-12); the band re-levels to `Quit` / `Connection log` / `Done`, all 200×40 at 784 / 1000 / 1216 | 784→1416 · 40 high on the 812 baseline |
| `L11 Summary details` | `cmp / button-secondary` instance `action-export`, label `Export` — the single export entry (DATA-05) | 1216, 812 → abs 2704, 16912 · 200×40 |
| `13 History` | no per-row `Export` (removed 2026-12-12); the row keeps `workout` at 300→270 and its sync column ends at 344, chevron flush at 358 | — |

`05 Summary` is untouched: the measurement in decision 1 is why. `L12 History` is untouched for the
mirror reason — no list needs a per-row action when the ride detail carries the single export entry
(2026-12-12).

## Components

Instanced in the new frames: `button-primary`, `button-secondary`, `segmented-3`, `section-label`,
`notice-row` (success and danger tones), plus the full `05`/`L04` anatomy that the frames clone
(`screen-header-phone`, `screen-header`, `nav-rail`, `bottom-bar-2`, `device-chip`, `list-tile`,
`stat-cell` internals). Instance counts per frame run 43–77 instances, zero hand-built buttons.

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
- **No export action on `L11 Summary details` / `05`.** Data detail is read-only; the ride's actions
  are on the summary and in history.
- **No format explanation paragraph.** One caption line under the segment; the formats are known
  names and the requirement is the primary one, not a comparison table.

## Open items (reported, not silently changed)

- The phone summary still has no in-place export; a phone athlete reaches export through
  `13 History` → row `Export`. If a fourth action must live on `05`, the only free geometry is to
  replace `bottom-bar-2` with `bottom-bar-3` (114/114/114), which re-flows `Done` and was ruled out.
- `13 History` rows are hand-built boards, not `cmp / list-tile` instances; the five `Export`
  labels are local text in those boards, so a future row master has to absorb them.
- The laptop action row's `Connection log`→`Done` 0 px gutter is untouched; it is visible now that
  a fourth button draws the eye along the row.
- `Files › Downloads` is a static destination; on iOS the share sheet decides, so the written state
  says the place generically.

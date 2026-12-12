# Findings audit — the canvas, 2026-12-12

Read-only pass over page `Page 1` of file `V01` (109 content boards, 50 components). Every verdict
below is read from the live document through the Penpot plugin (`penpot.root`, shape geometry,
corner radii, text bounds, stroke caps, interactions) and, where a shape could not settle a visual
claim, from a single shape export. **No design change was made in this run.**

The two earlier commits (`2b75bb3`, `bcd3913`) are not evidence: both touch only markdown/CSV.
`2b75bb3` edits `docs/penpot/component-inventory.md` (+119/−4); `bcd3913` edits five docs files.
Neither writes to the Penpot file, so the canvas below is the only record.

## The four masters that can silently revert

Read in one call, straight from `penpot.library.local.components` → `mainInstance()`.

| Master | Reading now | State |
| --- | --- | --- |
| `cmp / segmented` (176×40) | track r8; `opt-erg` TL/TR/BR/BL = **8/0/0/8**; `opt-sim` = **0/8/8/0**; the two 88-wide boards touch at x88 | holds |
| `cmp / menu` (40×40) | `dot-1/2/3` = 3×3, r1.5, centres `(11.5, 18.5) (18.5, 18.5) (25.5, 18.5)` — **horizontal**, 7 px pitch | holds |
| `cmp / switch` | name `switch`, **path empty**, 44×24, r999, knob 20×20 at `(2, 2)` — geometry holds; the inventory's "only `segmented-3` lacks the `cmp` path" is wrong, `switch` does too | holds (path off) |
| `cmp / dialog` (406×274) | r12; actions `171×48` r8 at x0/x187 (16 gap); hidden `fmt` row 119/119/120 with outer radii 8/0/0/8 · 0/8/8/0 | holds |

All five `menu` instances on the page (13 History, DSN-06 ×3, COMPONENTS) read
`y18.5 / x11.5,18.5,25.5`. The one documented revert — the earlier save of `segmented` and `menu`
lost in a plugin drop (recorded in `component-inventory.md:320`) — is not visible now; both
masters hold their post-fix values.

## The seventeen findings

| # | Frame | Finding | Verdict | Measurement |
| --- | --- | --- | --- | --- |
| 1 | `08 Setup` | white square, top-right | **fixed** | 0 white-filled shapes among the page's root children or inside `COMPONENTS`; descendants intersecting x>300, y<64 are header 358×48 + title/sub only; frame fill `#0E1116`. The deleted 100×100 `#FFFFFF` stray sat at page (0,0)–(100,100) — the frame's top-left, the only white square in the file — and is gone. |
| 2 | `01 Home` | footer Home icon smaller than siblings | **fixed** | all four icon boxes 20×20; Home glyph ⌂ 28 px, text ink width **16.8** vs ☰ **16.0**, ◎ **14.2**, History ring **17.0**; exported house 14×16 vs 15×15 / 14×16 (was 10×9 at 17 px) |
| 3 | `01 Home` | settings icon distorted | **fixed** | ⚙ 18 px in a 44×44 slot, ink width 16.1, centre x 352.0 vs slot centre 352.0 (dx 0.0); export shows a symmetric 8-tooth gear, no vertical stretch; identical to the master's action icon |
| 4 | `03 Pre-ride check` | rounded corners where ERG/SIM touch | **fixed** | `opt-erg` 179×44 at x16, r **8/0/0/8**; `opt-sim` 179×44 at x195, r **0/8/8/0**; boxes touch at 195, both inner edges 0 |
| 5 | `04 Workout (gauge)` | left yellow band rounded into green; prefers the non-round left | **fixed differently** | joints into green are now square (`strokeCapEnd` left = `square`, green start/end = `square`, right start = `square`), so the rounded transition is gone; **but both outer ends are `round`** (left start `round`, right end `round`), not the square left he asked for. The other nine gauges (11, DSN-02 ×3, DSN-03 ×5) still read round→round. |
| 6 | `04 Workout` | ERG/SIM missing in overview | **fixed** | `cmp / segmented` instance 176×40 at (107, 706), ends 746, bottom bar starts 756 — 10 px clear, visible, not hidden |
| 7 | `13 History` | three dots vertical | **fixed** | `menu` instance at (316, 4), dots at y18.5, x11.5 / 18.5 / 25.5 — horizontal, 7 px pitch, 3×3 r1.5 |
| 8 | `13 History` | split button rounding between options | **fixed** | `30 days`/`All`: `opt-erg` 88×40 r **8/0/0/8** at x0, `opt-sim` 88×40 r **0/8/8/0** at x88; inner edges 0, 0 gap |
| 9 | `13 History` | per-row Export unnecessary | **fixed** | 5 ride rows, **0** `Export` texts or buttons; `row-ride-1` ends at the chevron (x340); export now sits behind the ⋯ on the detail surface |
| 10 | `10 Pair device` | three dots look distorted | **not fixed** | all three tiles still carry the three-dot score as text: `Trainer · ●●●`, `Power · ●●●`, `Heart rate · ●●●` at 11 px (the `Trainer · ●●●` string is 67.4×16.4 ink); 0 three-dot shapes and no kebab on the frame |
| 11 | `L06 Setup` | gap Open settings → (!) too small; row should be tappable | **not fixed** | `action-slot` 704…824, warning icon board starts 840 → **16 px** gap; `row-hit` 1152×64 carries **0 interactions** (the `permission-row` master also 0), so tapping does nothing |
| 12 | `L02 Ready to ride` | split-button rounding | **fixed** | `opt-erg` 320×44 at x264, r **8/0/0/8**; `opt-sim` 320×44 at x584, r **0/8/8/0**; inner edges 0, 0 gap |
| 13 | `L03 Ride` | Previous/Skip not centred; Previous wrong | **fixed** | Pause ink centre 115.45 on button 116.0; End 300.0 on 300.0; Skip 472.0 on 472.0 (≤0.6 px). No `Previous` on the frame — bar reads Pause · End · Skip |
| 14 | `L04 Summary` | table text flush; bottom buttons unequal | **fixed** | zone table 1152 wide: first cell x16, last cell ends 1136 → 16 px both ends; bottom buttons **200×40** each at x784 / 1000 / 1216, 16 px gaps |
| 15 | `L12 History` | gap green icon → Work wrong in every row | **not fixed** | in all 6 rows the sync dot is at x960 — **14 px left of the SYNC column origin (974)**, 16 px after the WORK column's right edge (944), 8 px before `Synced` (974). The icon is not on the column it belongs to. |
| 16 | `DSN-04 · Detail — duration capped` | duration still adjustable | **not fixed** | the named frame is gone, but `DSN-04 · Detail — repeat 4` and `DSN-04 · Planned — one tap to detail` keep `dec2`/`inc2` 44×36 at parent-relative (238, 114)/(298, 114) beside `DURATION 74:00` (range `45:00–90:00`) and `60:00`. Laptop, phone Detail and 03 carry 0 duration steppers. |
| 17 | `DSN-04 · Detail — laptop` | minus in repeat control not centred | **fixed** | `rep-dec-label` 40×36: ink 10.2 wide, centre 1320.0 vs button centre 1320.0 (**dx 0.0**), vertical 0.3 px off; all six minus buttons on the four detail frames read dx 0.0, \|dy\| ≤ 0.3 |

Score: **12 fixed · 1 fixed differently · 4 not fixed**.

## Pattern

Not a wholesale undo, and not a clean pass either — **frame-local edits that stop at the named
screen and never reach its variants**.

- **The commits prove nothing.** `2b75bb3` and `bcd3913` are documentation-only. `2b75bb3` even
  records the one real revert: an earlier `segmented`/`menu` save vanished with a plugin drop and
  had to be re-applied. Both masters now read correct, so that particular undo is closed.
- **Where an edit did land, it landed once.** `DSN-04 · Detail — phone` was cleaned of the
  duration stepper, but `repeat 4` and `Planned` — the same phone detail panel, two states later —
  still carry `dec2`/`inc2`. Same for `L03`: `Previous` is gone there, yet
  `DSN-04 · Target in SIM — laptop ride` still has a `prev-block` `Previous` (144×48 at
  5064, 56232). `07 Free ride` and the `COMPONENTS` display copy still override the ERG/SIM
  options to the diagonal `8/0/8/0` · `0/8/0/8`, the defect the master no longer has.
- **Three of the four open items sit on frames nobody edited.** `10 Pair device` (phone), `L06
  Setup` and `L12 History` (laptop) are untouched; the 16 px permission-row gap is even written up
  as "structural, not a per-row nudge" (`master-gaps.md:601–607`), and its `row-hit` was left
  without an interaction.
- **The gauge fix changed one end only.** `04 Workout (gauge)` squared the yellow→green joints but
  rounded both outer tips; the nine other gauges never got the change at all.

So the operator still sees the same class of defect because each fix is a single-frame edit, not a
master-wide rule. The one case where a master *was* the vehicle (`segmented`) shows the difference:
93 option boards page-wide, only 4 still wrong, all four local overrides.

## Residual observations outside the seventeen

- `coverage-matrix.md:145` still lists `DSN-04 · Detail — duration capped` as a shown surface
  ("Every frame exported 2026-12-12"), but the board does not exist on the page.
- `coverage-matrix.md:151` says L03's bar buttons are "144×48 each"; the canvas has 168 / 168 / 144.
- `07 Free ride` `opt-erg`/`opt-sim` radii `8/0/8/0` · `0/8/0/8`; the `COMPONENTS` display copy
  repeats that override. Same defect as finding 4, different frame.
- `switch` and `segmented-3` both live at path `""`; only the latter is called out in the inventory.

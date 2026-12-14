# `DSN-08 · Heart-rate zones — laptop`: the CHANGE MAX HR pair is two 1152 `pref-row-wide` rows now (2026-12-14)

File `V01.1`, page `Page 1`, **167 roots**, **17 906 → 17 914 shapes** (page root counted, the
convention of the other `fixes-2026-12-14-*` records; children-only 17 905 → 17 913), `Dark` active,
no theme toggle issued. Card `t_0e12a35f`. Closes §Open item 5 of
`fixes-2026-12-14-row-copy.md` and answers its §Open item 4 (the divider house-style).

## The decision — option 1: stack two 1152 rows

The card offered two routes. **Option 1** — replace the two 464 copies with two 1152
`cmp / pref-row-wide` copies at the section's 56 pitch — was taken, because the 464 copies were the
wrong master in three measured ways, not only in the rule:

| | the two deleted copies · 464 `cmp / pref-row` | every other laptop row · 1152 `cmp / pref-row-wide` |
|---|---|---|
| rule | one 464 `divider` per row → the **224 px break** in a 1152 column | one 1152 `divider` at `+55` |
| label | `13/400` in a 328-wide box — the value is the heavy element | `15/600` in a 300-wide box — the label is |
| value | `13/600`, right, 120 wide at `+344` | `13/400` `#A7B1C0`, right, 852 wide at `+300` |

The 464 master is the phone-sized row (`label` `13/400` + `value` `13/600`, `component-inventory.md:71`
/ `:611`), and this frame was its **only native-width screen use**: measured after the change,
22 `pref-row` copies exist page-wide — 1 × 464 (the master's own copy on `COMPONENTS`), 20 × 272,
1 × 358 — against 35 `pref-row-wide` copies (23 × 1152, 12 × 560).

Option 2 (keep the pair side by side, re-cut the rule) would have kept the phone's type ramp on a
laptop screen, and it needed a **hand-drawn** 1152 rule outside the rows: the copy's `divider` cannot
be stretched, it is an absolute child of a `clipContent` row.

The phone stacks the same two actions (`dsn-08-athlete-settings.md` decision 5 — *"offers
`Estimate from age` (220 − age) and `Type a measured value` as two separate rows"*), so the laptop now
reads the same list: one row, one hairline, no break.

## What was changed

**Deleted — 2 copies, 10 shapes.** Both were `cmp / pref-row` at 464 × 56, `y 31 248`, each with
`void-row` (464 × 55 → `label` 328 × 16 and `value` 120 × 16) and `divider` (464 × 1 at `+55`):

| deleted shape | box (frame) | copy |
|---|---|---|
| `cmp / pref-row` `…128959a6c562` | `264, 636` · 464 × 56 | `Estimate from age` / `220 − age` |
| `cmp / pref-row` `…128959c56e0e` | `952, 636` · 464 × 56 | `Type a measured value` / `185 bpm` |

**Added — 2 copies, 18 shapes, text overrides only.** The strings are the deleted pair's own, carried
over verbatim, and they are the pair `dsn-08-athlete-settings.md` decision 5 documents:

| added shape | box (frame) | override |
|---|---|---|
| `cmp / pref-row-wide` `…1821daba8b6b` | `264, 636` · 1152 × 56 | `label` `Estimate from age`, `value` `220 − age` |
| `cmp / pref-row-wide` `…1821dade59c7` | `264, 692` · 1152 × 56 | `label` `Type a measured value`, `value` `185 bpm` |

No geometry override on either: `row` 1152 × 55, `label-block` 300 × 56 with `label` 15/600
`#F2F5F9` left (ink from frame 264), `value-block` 852 × 56 at `+300` with `value` 13/400
`#A7B1C0` right (ink ends at frame 1416), `meta` and `chevron` hidden as in the master, `divider`
1152 × 1 at `+55` **visible**.

**Moved +56** so the section keeps its gaps (8 px under the row block, 16 px under the note):

| shape | frame y before → after |
|---|---|
| `change-note` | 700 → 756 |
| `rule-power` | 740 → 796 |
| `sec-power` | 754 → 810 |
| `power-line`, `power-note` | 780 → 836 |

**Frame kept at 1440 × 900.** The content column now ends at frame `y 854`, i.e. a 46 px bottom inset
(was 102). Growing the frame to 956 was rejected: the content still fits the 900 viewport, and a
taller frame re-anchors `cmp / nav-rail` (900), `nav-edge` (900) and `rail-foot` (bottom 846) for no
reading gain.

## The house-style call — row-copy §Open item 4 (closed, nothing switched)

Measured page-wide **after** the change, over every `pref-row` / `pref-row-wide` copy (copy roots; the
masters' own copies on `COMPONENTS` included):

- **57 copies, 57 carry a `divider`, all 57 at `+55`** — no copy sits at `+56` or anywhere else;
- **55 visible, 2 hidden**, both on `L07 Settings`, both where the frame draws that line itself
  (`row-restore` → `div-workouts`, `row-sync` → `div-sync`, 1 px apart);
- **0 copies paint a divider on top of a frame rule** (checked by matching every visible divider's `y`
  against the frame's own 1 px rectangles over the row's `x` range).

So the family is already uniform and already the rule `component-inventory.md:660` states — *"hidden
on rows whose frame already draws the rule"*. Nothing was switched here; the two new rows ship their
divider **on**, which is what a row whose frame draws no rule does. The "two states" that
`fixes-2026-12-14-row-copy.md` §Open item 4 reported were `L07`'s `row-hr-zones` and `row-privacy`,
whose dividers the row-geometry pass switched on (`64a895b`).

## Verification

- **Roots 167; shapes 17 914** (17 906 + 8: −10 deleted, +18 added, page root counted).
- **Rows and their dividers, read back in the closing call** (frame-relative):

| row | box | label box · type | value box · type · ink end | divider | comp |
|---|---|---|---|---|---|
| `Estimate from age` | `264, 636` · 1152 × 56 | 300 × 56 · 15/600 | 852 × 56 @300 · 13/400 right · 1416 | 1152 × 1 @ `+55`, visible | `pref-row-wide` |
| `Type a measured value` | `264, 692` · 1152 × 56 | 300 × 56 · 15/600 | 852 × 56 @300 · 13/400 right · 1416 | 1152 × 1 @ `+55`, visible | `pref-row-wide` |

- **No 464 row left on any screen**: the only `cmp / pref-row` at 464 is the master's copy on
  `COMPONENTS`; the frame holds `0` copies of that master and `2` of `pref-row-wide`.
- The five shifted shapes read back at `756 / 796 / 810 / 836` (content bottom `854`, inside 900).
- **Pixels** (`ImageChops.difference`, both exports taken in this run, `Dark`):

| frame | size | changed bbox | differing px |
|---|---|---|---:|
| `DSN-08 · Heart-rate zones — laptop` | 1440 × 900 | `264,656 – 1416,852` | 13 811 |
| `01 Home` (control) | 390 × 844 | **`None`** | **0** |

  The bbox is the row band plus the shifted power block and nothing above `y 656`; the control frame
  is the proof the renderer held still and no frame outside this one moved.
- Exports: `exports/hr-row-geometry-{before,after}.png`,
  `exports/hr-row-geometry-control-{before,after}.png`.
- **Interactions**: the frame holds 7 (header `back`, `menu-slot`, five `nav-item`s). The two deleted
  rows carried none, and two row copies replace two row copies, so `button-audit.md`'s control count
  for the frame (11) is unchanged; only its duplicate count moves, 17 → 15.
- **Concurrent writer, recorded**: `fixes-2026-12-14-row-geometry.md`'s pass committed `64a895b` at
  08:32:55 while this card had its before-export open (08:31). It edited `L07` / `L10` /
  `DSN-08 Data & privacy` / `DSN-13` / `DSN-11` — not this frame. This card's canvas write landed at
  08:33, **after** that commit, and every read-back above is the post-both-writes state; the frame
  diff therefore contains this card's change only.

## Open, reported not fixed

1. **15 copies still name their content board `void-row`** (the 2026-12-13 audit rename). The two new
   copies carry the master's `row`. `button-audit.md`'s duplicate count is now 15 and stays a naming
   artifact; renaming those 15 would take it to 0, but that touches four other frames and a dated
   audit record, so it is filed rather than done.
2. **The 464 `pref-row` master has no screen use at its native width any more.** It survives through
   the 20 copies resized to 272 (`DSN-01` ×3 frames, two `sheet / … — laptop` frames) and one at 358.
   Whether to keep it, or build a 272 variant so a laptop-table cell stops being a resized phone row,
   is a library decision — not a canvas fix.

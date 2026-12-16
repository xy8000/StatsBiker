# Notice dialog: action labels fill the button — 2026-12-14 (measured)

File `V01.1`, page `Page 1`, 170 roots, 626 interactions. Operator finding: `Pause` in
`DSN-03 · Notice dialog — phone` sat hard left inside a full-width button.

## 1 · Before state (read first, no writes yet)

`DSN-03 · Notice dialog — phone` (`120ac365-205c-8056-8009-1011d334de40`, x 0, y 16840, 390×844),
copy `cmp / notice-dialog` (`f998ce36-32db-807c-8009-112af600356c`).

| shape | box | note |
|---|---|---|
| `action-primary` | x 32, y 17258, **326 × 44** | `layoutChild` fill × fill in the `actions` row (gap 8) |
| `label` (`Pause`) | x 32, y 17258, **159 × 44** | `parentX 0`, 15/600, `ha=center`, `va=center`, growType fixed |
| ink (`textBounds`) | x **91.73**, y 17269.98, w **38.54**, h 20.04 | ink centre 111.00 vs button centre 195.00 |

Horizontal padding: left **59.73** / right **227.73** (difference 168.00). Vertical: top 11.98 /
bottom 11.98 (already centred). The bottom-bar `Pause` (`slot-primary`, `bottom-bar-3`, button
x 24, w 171) was centred (ink centre 109.5 = button centre) and untouched.

Cause: the master's `action-primary` board is 159 wide and its label is a fixed 159-wide text
anchored at `0,0`; the board has no layout, so when the instance's `action-primary` grows to the
row width (secondary hidden, renamed `void-sim`), the button grows but the label does not.

## 2 · Master check and fix (`cmp / notice-dialog`, id `f998ce36-32db-807c-8009-1124acfaf454`)

In the master (`mainInstance` `f998ce36-32db-807c-8009-11248b409c15`, page x 2796, y 1656) both
`action-primary` and `action-secondary` are 159 × 44 with the label box at 159 × 44, so the defect
does not show in the two-button master — it is latent in its anatomy and appears on every copy that
stretches a button over 159. Fix applied once on the master:

- `action-primary` and `action-secondary`: `addFlexLayout()` → `dir row`, `justifyContent center`,
  `alignItems stretch`, gaps 0, padding 0.
- Both `label` texts: `layoutChild.horizontalSizing = 'fill'`, `verticalSizing = 'fill'`.

Master geometry is pixel-identical after the edit: `action-primary` 159 × 44, label box 159 × 44 at
`parentX/parentY 0,0`, ink x 2872.23 / w 38.54 unchanged; `action-secondary` label ink 3046.13 /
24.74 unchanged. The master change propagates to every `notice-dialog` copy through the layout
engine; no per-copy override was written.

## 3 · After state — target frame

| shape | box | note |
|---|---|---|
| `action-primary` | x 32, y 17258, 326 × 44 | unchanged |
| `label` (`Pause`) | x 32, y 17258, **326 × 44** | `parentX 0`, `hs=fill`, `vs=fill`, ha/va center kept |
| ink (`textBounds`) | x **175.73**, y 17269.98, w **38.54**, h 20.04 | ink centre 195.00 = button centre 195.00 |

Padding: left **143.73** / right **143.73** (difference **0.00**); top 11.98 / bottom 11.98.
Interactions 626 before and after, 0 dangling; roots 170 before and after.

Overlaps (visible painted area, text measured by `textBounds`, ancestor/descendant pairs excluded):
**139 before / 139 after, 0 added, 0 removed** in the target frame. A plain box-rectangle count
rises 155 → 159 only because the now 326-wide *transparent* text box crosses three background labels
behind the scrim (`caption-avg`, `average`, `unit`) and the hidden `void-sim` label — those are
box-bbox artifacts, not rendered overlaps; the label's ink pairs are still only `background-04` and
`scrim`.

## 4 · Sweep of the dialog/sheet button family

All copies of every component matching `dialog` (33 copies, **97 buttons**) and `sheet` (8 copies,
**13 buttons**) were measured: button box, label box, ink `textBounds`, left/right padding.

Before the master edit, 4 buttons in 3 frames were off-centre — all copies of `notice-dialog`, all
now fixed by the same master change (no second edit):

| frame | button | button box | label box before → after | left / right before | left / right after |
|---|---|---|---|---|---|
| `DSN-03 · Notice dialog — phone` (target) | `action-primary` `Pause` | 326 × 44 @32,17258 | 159 → 326 | 59.73 / 227.73 | 143.73 / 143.73 |
| `11 Notice dialog` | `action-primary` `Pause` | 326 × 44 @32,14654 | 159 → 326 | 59.73 / 227.73 | 143.73 / 143.73 |
| `DSN-10 · Take over — confirm — laptop` | `action-primary` `Take over` | 220 × 44 @934,50902 | 159 → 220 | 48.58 / 109.58 | 79.08 / 79.08 |
| `DSN-10 · Take over — confirm — laptop` | `action-secondary` `Cancel` | 220 × 44 @1162,50902 | 159 → 220 | 57.94 / 118.94 | 88.44 / 88.44 |

Sweep after the edit: **97 / 97** dialog buttons and **13 / 13** sheet buttons have ink centred
(`|Δcentre| ≤ 0.01`) with left = right padding and top = bottom = 11.98. The two single-action
copies that already carried a stretched label override (`DSN-03 · Recoverable — phone`
`action-secondary` 326, `DSN-13 · Incompatible peer — phone` `action-primary` 326) read the same box
after the flex fill and stay centred. No export was produced for this card (acceptance says none).

## 5 · Note for the record

`DSN-10 · Take over — confirm — laptop` is a laptop frame carrying `cmp / notice-dialog`; the
recorded rule is that the laptop has no notice dialog (phone keeps the status row and the notice
dialog). It is listed here as an open design question, not changed.

Mechanism recorded for future button masters: a button board whose label is a fixed-width text
equal to the button width looks centred at the master size and drifts on every copy that stretches
the button. Give the button board a flex layout with `label` as `fill` on both axes so the label
tracks the button instead.

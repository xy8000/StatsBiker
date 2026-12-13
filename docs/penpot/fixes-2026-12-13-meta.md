# DSN-04 · Detail — phone: meta line docked above the Start bar — 2026-12-13 (measured)

File `V01.1`, page `Page 1`, 165 roots. Frame `DSN-04 · Detail — phone` at page 0,6296, box
**390×844** (unchanged).

## Meta line into the flow

The line `4 sensors ready · ERG · FTP 225 W` (text, 358×16) sat **absolute** at frame y **704**, i.e.
52 px above the bar's top edge — the same drift the Start bar had before it was anchored.

| | before | after |
|---|---|---|
| meta `layoutChild` | `absolute: true` | **`absolute: false`**, `horizontalSizing`/`verticalSizing: fix` |
| flow order (children array, flex column) | `spacer-bottom`, `start-bar` | `spacer-bottom` → **meta** → `start-bar` |
| meta box (frame-local) | 16,**704** 358×16 | 16,**748** 358×16 |
| frame `flex.rowGap` | 0 | **8** (the documented gap; only the three flow children see it) |
| gap meta → `start-bar` | 52 | **8** |
| `spacer-bottom` | 358×772, `fill` | 358×**740**, `verticalSizing: fill` — still the pusher |
| gap `start-bar` → bottom edge | 16 | 16 |

Left inset of line and bar both **16**; widths 358 / 358.

## Relation holds at any height

Clone grown to **1200** px: spacer **1096**, meta 16,**1104** 358×16, `start-bar` 16,**1128** 358×56,
gap **8**, bar bottom inset **16**. Clone renamed `tmp-probe-1200` and removed — roots back to **165**,
one frame with the name.

## Verification

- Content children (all but the fill-less `spacer-bottom`): **0 overlaps**; flow children: **0 overlaps**.
- Frame box **390×844** before and after; **0 resized**.
- Prototype interactions **488**; roots **165**.
- No exports — numbers read from the canvas.

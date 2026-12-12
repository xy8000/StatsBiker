# DSN-04 · Pre-start — the ERG/SIM toggle

`Page 1`, 2026-12-12. The phone frame is `DSN-04 · Pre-start — plan agrees` at `0, 22 348`,
390 × 844. Every number below was read back from the file.

## The finding

The toggle was a `cmp / segmented` instance **160 × 40 at `16, 616`** — left-aligned in the content
column under a `MODE` label — with two loose copies of its own words on top of it: `mode-erg`
(`18, 618` · 78 × 36) and `mode-sim` (`96, 618` · 78 × 36). Every other ride view puts the same
control in the bottom control zone at **176 × 40**, no section label and no duplicate text:
`04 Workout (gauge)` and `07 Free ride` at `107, 706` (centred, 10 px above the 756 bar); `L03 Ride`
and `L05 Free ride` in `bottom-bar` at `1240, 24` (24 px from the right edge, centred in the 88 bar;
absolute `1240, 14 836` / `2728, 14 836`).

## The fix

`mode-label`, `mode-erg` and `mode-sim` were deleted (page-level children). The instance was resized
to **176 × 40** — its halves re-flowed to **88 / 88**, as on every other ride view — and moved to
**`107, 686`**, the phone ride anchor: centred on the 390 column, **10 px above the action row**
(`736`), the same gap `04`/`07` hold above their 756 bar. `686` is the only bottom-anchored slot
that keeps that gap: `706` would overlap `action-back` / `action-go` by 10 px.

## Numbers

| Frame | Toggle box | Parent | Right inset | Gap to bottom surface |
| --- | --- | --- | ---: | ---: |
| `DSN-04 · Pre-start` before | 160 × 40 @ `16, 616` | frame | 214 | — |
| `DSN-04 · Pre-start` after | **176 × 40 @ `107, 686`** | frame | 107 | 10 (to actions at 736) |
| `04 Workout (gauge)` | 176 × 40 @ `107, 706` | frame | 107 | 10 (to bar at 756) |
| `07 Free ride` | 176 × 40 @ `107, 706` | frame | 107 | 10 (to bar at 756) |
| `L03 Ride` | 176 × 40 @ bar-local `1240, 24` | `bottom-bar` | 24 | 24 (inside 88 bar) |
| `L05 Free ride` | 176 × 40 @ bar-local `1240, 24` | `bottom-bar` | 24 | 24 (inside 88 bar) |

Texts **34 → 31** (the three duplicates removed). Overlaps: **0 same-parent / 0 all-pairs before
and after, 0 new**. Shapes outside the frame **0**. Frame children **44 → 41**.

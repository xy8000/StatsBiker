# `DSN-10 · Cluster — phone` — subtitle shortened to fit the 176 px Compact header (2026-12-15)

Card `t_47a4b460`, found while closing `t_0f3da8d8` (`fixes-2026-12-15-phone-frame-constraints.md`
§5). Operator decision: **option A2** — shorten the copy, no header-height change.

## Decision

The subtitle of `DSN-10 · Cluster — phone` changes from

`on WLAN via mDNS · no server, no internet · a peer leaves the list 3 s after it stops advertising` (97 chars)

to

`on WLAN via mDNS · no server, no internet` (41 chars).

One canvas edit: the `subtitle` text layer
(`df578486-e5cd-803e-8009-175fed70e6d1`) inside the frame's `cmp / screen-header-phone`
instance. No box, constraint, header height or other layer changed.

## Why

At 320 the frame header is 288 wide and its `title-block` is 176 (`288 − 44 back − 16 − 8 − 44
slot`). The 97-char subtitle wrapped there to **3 lines** at 12/400 with `lineHeight 1.2` and
`verticalAlign: center`: `textBounds` frame-local `(76, 58.03)` 170.63 × 43.54, bottom **101.57**
against the 80 header floor **96** — **+5.57 px clipped** by `cmp / screen-header-phone`'s
`clipContent` — and its first line overlapped the title ink band (`37.65–64.35`) by **6.32 px**.
Type size is fixed at 12/400 (responsive.md R5), the 80 header box is preserved, and Penpot has no
ellipsis or line-clamp on a text layer, so the copy itself is what changed.

## Measured — 390 × 844 (`0, 43392`, header `16,16` 358 × 80, `title-block` `60,0` 246 × 80)

| | before | after |
|---|---|---|
| subtitle box | `0,50` 246 × 28, 12/400, 1.2, va center | same |
| subtitle text | 97 chars, 2 lines | 41 chars, **1 line** |
| `textBounds` frame-local | `(76, 65.03)` 232.49 × 29.54, bottom 94.57 | `(76, 72.03)` **210.57 × 15.54**, bottom **87.57** |
| vs header floor 96 | 1.43 inside | **8.43 inside** |
| vs title ink bottom 64.35 | 0.68 gap | **7.68 gap** |
| frame / header / title-block boxes | 390 × 844 / 358 × 80 / 246 × 80 | unchanged |

## Measured — fresh 320 × 927 clone (created, measured, deleted)

Header `16,16` 288 × 80; `title-block` `60,0` 176 × 80; title ink `76 × 37.65`, 61.27 × 26.70.

| | before (3 lines) | after (2 lines) |
|---|---|---|
| subtitle box | 176 × 28 at +50 | 176 × 28 at +50 |
| `textBounds` frame-local | `(76, 58.03)` 170.63 × 43.54 | `(76, 65.03)` **170.63 × 29.54** |
| bottom vs header floor 96 | 101.57 — **+5.57 clipped** | **94.57 — 1.43 inside** |
| vs title ink bottom 64.35 | 58.03 — **6.32 overlap** | **65.03 — 0.68 gap** |

No other overhang: the only layer whose text changed is the subtitle; the clone's 170 page roots
and the frame's `0, 43392` 390 × 844 box are unchanged, and no `TMP-` clone remains.

## Rule recorded (`responsive.md` §8)

**A subtitle that does not fit the tail width is shortened once, not per breakpoint.** Type stays
at the R5 size and the header box keeps its height; a string whose wrapped ink would leave its
block (or enter the title band) is replaced by a shorter string, applied at every width — never a
per-breakpoint rewrite. A subtitle that still fits after wrapping stays as written, as
`DSN-04 · Detail — repeat 4` does (`TEMPLATE · ADJUSTED 3 → 4 REPEATS`, 2 lines, 3 px inside its
48 header).

## Other records touched

- `dsn-10-cluster.md` — dated 2026-12-15 note with the before/after measurements.
- `coverage-matrix.md` — `CLU-01` evidence now quotes `on WLAN via mDNS · no server, no internet`;
  the 3 s expiry clause is no longer drawn on any frame (recorded in the row and in §17.3).
- `fixes-2026-12-15-phone-frame-constraints.md` §5 — marked resolved with the option-A2 outcome.

## Verification

- Write in one plugin call, read back in a separate call: `characters` equals the 41-char string,
  box 246 × 28 at +50, ink 1 line at 390.
- Fresh 320 × 927 clone created in a separate call, measured in a third and deleted in a fourth;
  page back to 170 roots with no `TMP-t47a-320`.
- Signed commit (author `lapq7f708d@magenta.de`), not pushed.

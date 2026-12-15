# DSN-04 phone siblings — the two-line header follows its frame (2026-12-14)

File `V01.1`, page `Page 1`, **167 roots**, **596 interactions**, 0 dangling. Card `t_a8d34c33`, found
while closing `t_051e3169` (`fixes-2026-12-14-dsn04-prestart-320-masters.md` §2). Frames:
`DSN-04 · Detail — phone`, `DSN-04 · Detail — repeat 4`, `DSN-04 · Planned — one tap to detail`.
No frame resized, no master edited, **no export files**. All three frames still read `390 × 844` at
`y 6296 / 7164 / 8032`.

Three things were still on the old pinned recipe, and one of them was hidden above the header row:

| where | property | before | after |
|---|---|---|---|
| frame column child `cmp / screen-header-phone` ×3 | `layoutChild.horizontalSizing` | `fix` | **`fill`** |
| header child `title-block` ×3 | `layoutChild.horizontalSizing` | `fix` (246 wide) | **`fill`** (`leftMargin 16` kept) |
| `title` / `subtitle` ×3 | `constraintsHorizontal` | `left` | **`leftright`** |
| `Planned` frame child `phase-chip` | `parentX, parentY` / `constraintsHorizontal` | `284, 6` frame-local / `left` | **`300, 22` / `right`** |

**The instance itself had to become `fill`.** With the frame's header child on `fix`, a 320 clone
keeps the whole instance at `358 × 48` (`16…374` inside a 320 frame) even when `title-block` is
`fill` — the block never gets a narrower row to size against. `fill` computes the drawn 358 at 390
(delta 0) and 288 at 320. This was not in the card; the Pre-start frame already carried it
(found by cloning before writing).

## 1 · What changed per frame

**At 390 nothing moved** — boxes read back identical:

| frame | header | `title-block` (header-local) | `title` | `subtitle` | inks (frame-local x, title / subtitle) |
|---|---|---|---|---|---|
| `DSN-04 · Detail — phone` | `16, 16` 358 × 48 | `60, 0` 246 × 48 | 246 × 18 @ `0, 5` 15/600 | 246 × 13 @ `0, 27` 11/400 | 76…188.99 / 76…197.93 |
| `DSN-04 · Detail — repeat 4` | `16, 16` 358 × 48 | `60, 0` 246 × 48 | 246 × 18 @ `0, 5` 15/600 | 246 × 13 @ `0, 27` 11/400 | 76…188.99 / 76…252.44 |
| `DSN-04 · Planned — one tap to detail` | `16, 16` 358 × 48 | `60, 0` 246 × 48 | 246 × 18 @ `0, 5` 15/600 | 246 × 13 @ `0, 27` 11/400 | 76…188.99 / 76…230.69 |

Type and copy untouched; `back-block` stays the linked hit (`back-block → 02 Choose workout`,
one per frame); `action-slot` stays visible/empty with its hidden icon.

**Baseline diff at 390 (all descendants, boxes + `textBounds`):**

- **0 painted shapes moved** except `phase-chip` (intentional, §2). `spacer-bottom` — the transparent
  `fill` spacer — re-quantised its height on the layout pass: `Detail` h `22.53 → 22` (y `709.99`
  kept); `repeat4` y `7873.72 → 7874`, h `22.53 → 22`; `Planned` y `8738.27 → 8742`, h `47.1 → 46`.
  Every following visible child stayed at its drawn y (`footer-note 748`, `start-bar 772`).
- `repeat4` `subtitle` `textBounds` re-measured: `(76, 7204.99)` 176.57 × 16.41 → `(76, 7201.47)`
  176.44 × 22.55, while its box (`246 × 13`, `y +27`), font and string are unchanged and the 358 render
  is a single line (subtitle ink rows 30–37 of 48). The metric follows the `→` glyph fallback's line box,
  not a moved glyph. Reported, not hidden.
- `Detail` and `Planned` text inks are unchanged to the second decimal.

## 2 · `Planned` — `phase-chip` was 16 px off its own label and left-anchored

Reading the frame as the card gave it (`phase-chip` at `284, 6` frame-local, `74 × 22`, `#212936`):
**the chip and `phase-label` (frame-local `300, 22`, 74 × 22) were not on the same box.** Header-local
`284, 6` is frame-local `300, 22` (header at `16, 16`), so `t_0e2f55c5`'s re-parent wrote the
header-relative numbers as frame-relative ones and the chip landed `−16, −16` from its label; the label
was never moved (`phase-label` ink centre `(337, 32.9)` matched the `300, 22` box centre, not the
chip centre `(321, 17)`). Its anchor was also `left` while the label's was `right`, so at 320 the chip
stayed at `284…358` (38 px past the frame) and the label slid to `230…304` — 54 px apart.

**Written:** `phase-chip` `setParentXY(300, 22)` and `constraintsHorizontal = right`; `phase-label`
already carried `right`. Read back at both widths:

| width | header | `phase-chip` (frame-local) | `phase-label` box | label ink |
|---|---|---|---|---|
| 390 | `16…374` | `300…374` · `22…44` | `300…374` · `22…44` | `321.32…352.68` × `25.56…40.24` |
| 320 | `16…304` | `230…304` · `22…44` | `230…304` · `22…44` | `251.32…282.68` × `25.56…40.24` |

At both widths chip and label share one box, the ink is centred in it, and the chip's right edge is the
header's right edge (frame gutter 16) — inside frame and header. This is a deliberate **+16, +16 move of
the chip at 390** (restoring its pre-adoption painted place against the label); it is the only 390 box
change. The chip covers only the empty right ends of the `title`/`subtitle` boxes — title ink ends
188.99, subtitle ink ends 230.69, chip starts 300 (clearance ≥ 69 px).

## 3 · 320 × 927 clones — measured, then deleted

Three clones at `12000, 12000 / 15600 / 19200`, resized `320 × 927`, walked by accumulated
`parentX/parentY` (cross-checked against `shape.x/y`), deleted; page back to **167 roots**, 0 `TMP-`.

| frame | header | `title-block` (header-local) | `action-slot` | painted / text boxes / text inks outside header block |
|---|---|---|---|---|
| `Detail` | `16, 16` 288 × 48 | `60…236` (**176**) | `244…288` (44) | **0 / 0 / 0** |
| `Detail — repeat 4` | `16, 16` 288 × 48 | `60…236` (**176**) | `244…288` (44) | **0 / 0 / 1*** |
| `Planned` | `16, 16` 288 × 48 | `60…236` (**176**) | `244…288` (44) | **0 / 0 / 0** |

- Title / subtitle boxes and inks all 176 wide: `title` ink 76…188.99 at 390-local, unchanged; subtitle
  `Detail` ink 76…197.93, `Planned` 76…230.69 — all inside the 176 box and the header.
- \* **`repeat4` subtitle wraps at 176.** `TEMPLATE · ADJUSTED 3 → 4 REPEATS` inks **176.44** at 11/400
  — 0.44 px wider than the 176 block — so at 320 it breaks to two lines (`…3 → 4` / `REPEATS`) instead
  of the one line drawn at 358. Its `textBounds` bottom is **64.02** against the header floor **64.00**
  (`+0.02 px`, the metric box of the wrapped line pair); rendered pixels of the 288 header run ink rows
  24–31 and 37–44 inside 0–47, so no rendered ink is lost or clipped (3 px floor margin). Recorded as a
  deviation and filed as a follow-up — the one-line 358 copy does not fit 176. **Text boxes** outside:
  **0** on all three; whole-frame shapes outside the 320 × 927 box: **0**.
- `Planned` chip verified at 320: `230…304` × `22…44`, label ink `251.32…282.68` × `25.56…40.24`,
  both inside header `16…304`, frame right edge 320.
- **Overlaps**: visible painted pairs (component instances opaque, ancestor pairs excluded) are
  **identical at 390 and 320** — `Detail` 82, `repeat4` 98, `Planned` 83; **0 new, 0 lost**. The
  `Planned` chip now coincides with its own label (`phase-chip ~ phase-label`), as at 390.
- **Links**: each frame carries its 1 interaction on `back-block → 02 Choose workout`; on the clones the
  same 1 survived; page **596 interactions / 0 dangling**.

## 4 · Not changed — inventory, master, hygiene

**The other six phone headers with the same pinned `title-block` were left as drawn.** Re-read at 390:

| frame | header instance | `title-block` | child `constraintsHorizontal` | frame layout |
|---|---|---|---|---|
| `DSN-12 · Library error — phone` | `header` (instance), `16, 16` 358 × 48 | `60, 0` 246 × 48 `fix` | `left` | **absolute** (no flex) |
| `08 Setup · Continue — phone` | `cmp / screen-header-phone` 358 × 48 | `16, 0` 290 × 48 `fix` | `left` | **absolute** |
| `DSN-13 · Pair a device — phone` | `cmp / screen-header-phone` 358 × 72 | `60, 0` 298 × 72 `fix` | `left` (boxes 246) | **absolute** |
| `DSN-13 · Enter the code — phone` | same 358 × 72 | `298 × 72` `fix` | `left` | **absolute** |
| `DSN-13 · Incompatible peer — phone` | same 358 × 72 | `298 × 72` `fix` | `left` | **absolute** |
| `DSN-10 · Cluster — phone` | `cmp / screen-header-phone` 358 × 80 | `246 × 80` `fix` | `left` | **absolute** |

These frames have **no flex layout at all** — every frame child is absolute `left` — so resizing a
frame to 320 leaves the 358-wide header instance (and every other block) overhanging; the header
recipe from §1 would not change that. Same class as the frame-level responsive gap, not the DSN-04
phone column. Recorded, no canvas change; filed as a follow-up.

**Resolved 2026-12-15** (`t_0f3da8d8`, `fixes-2026-12-15-phone-frame-constraints.md`): the six
frames are constraint-driven (`frame.flex` still null), the header instance is `leftright`, every
`title-block` is `fill`/`fill`, and the 320 × 927 clones read the header at **288** with 0 new
overhang or overlaps (one open `DSN-10` Compact subtitle wrap, §5 there). At pass start `DSN-12`
and `DSN-13` ×3 had lost the spanning `title-block` box back to the master's 30-high fixed box;
the pass restored the documented 246 × 48 / 298 × 72 boxes and the clipped subtitles.

**Master `cmp / screen-header-phone` not edited:** box `2828, 724 · 358 × 48`, `title-block` `fill`,
`title`/`subtitle` `constraintsHorizontal = left` unchanged. A master edit would reach all its
instances and widen the `DSN-13` boxes `246 → 298` (their block is 298 because `action-slot` is
hidden) — a separate decision, still open.

**Concurrency:** before the first write the board held one other running card, `t_6a7b62ad`, a
docs-only card (no Penpot write); the page had 167 roots and no `TMP-` board before, during or after
the pass. No theme toggle, no master edit, no frame resized.

## Verification

- Baseline snapshot of all 3 frames' descendants (boxes + `textBounds`) taken before the write and
  diffed in a later call: 0 painted shapes moved except `phase-chip` (+16, +16), the transparent
  `spacer-bottom` quantisation and `repeat4` subtitle `textBounds` (§1).
- Read-backs in calls separate from the writes: header instance `fill`/358, `title-block` `fill`/246,
  `title`/`subtitle` `leftright`/246 at 390; clones re-read at 320 and deleted (167 roots, no `TMP-`).
- Transient tool renders of the `repeat4` header at 358 and 288 were inspected for the wrap finding
  (not written to `docs/penpot/exports`); no export files added.
- Page 596 interactions, 0 dangling; each frame 1 link unchanged; frame boxes `390 × 844` unchanged.

## 5 · `repeat 4` at 320 — the two-line wrap is accepted (2026-12-14, `t_946064f1`)

The one deviation in §3 is settled **without a canvas change**: `DSN-04 · Detail — repeat 4`'s
subtitle keeps its copy and its type and wraps to two lines inside the 48 header at Compact.
Re-read 2026-12-14 on the page (170 roots, after the later master edits): frame `120ac365-205c-8056-8009-1026a70524d6`,
`390 × 844` at `0, 7164`; header `cmp / screen-header-phone` `16, 16` `358 × 48` `fill`;
`title-block` `fill` `246 × 48` at header-local `60, 0` (`x 76`); `title` `246 × 18` at `0, 5`
`15/600` `leftright`; `subtitle` `246 × 13` at `0, 27` `11/400` `leftright` `growType fixed`,
characters `TEMPLATE · ADJUSTED 3 → 4 REPEATS`, `textBounds` `76, 7201.47 · 176.44 × 22.55` — the
same boxes and strings §1 recorded.

| option | verdict | why |
|---|---|---|
| smaller subtitle size at 320 | **not available** | `responsive.md` §3 **R5** keeps type sizes out of the fluid set (11/12/13/16/18), and `foundations.md` records the **11 px floor** (`10/400` is flagged *below the 11 floor*). The subtitle is already at that floor — `11/400` |
| shorten or retitle the subtitle at Compact | **not taken** | product copy, not a layout value; a 320-only string would also make one screen read two ways by width. If the operator wants it, it is a copy decision for him, smallest edit: drop the `3 → ` (the 4 is already the `REPEATS` value and the title `Sweet Spot 4 × 10`) |
| accept the two-line wrap in the 48 header | **chosen** | no canvas change; rendered ink rows 24–31 and 37–44 inside 0–47 (**3 px floor margin**, nothing lost or clipped); the 358 / 390 render stays one line |

**Residual, not hidden:** the wrapped `textBounds` runs `30.97…64.02` frame-local against the header
floor `64.00` — **+0.02 px**, the metric box of the two-line pair around a `13`-high text layer. It
is a metric-box excess only: no painted pixel leaves the header. Should the operator prefer one
line at 320, the copy route above needs his word and a measured 320 re-check; the type and width
routes are ruled out by R5 and by the block arithmetic (`288 − 44 − 16 − 8 − 44 = 176`).

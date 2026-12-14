# The 23 `header` boards — classed, ten adopted (2026-12-14)

File `V01.1`, page `Page 1`, **167 roots** and **596 interactions** before and after, `Dark` active.
Card `t_0e2f55c5`, follow-up to `fixes-2026-12-14-dsn04-prestart-adoption.md` § findings 1–2.
Nothing was drawn, no frame changed box, nothing was exported: **ten hand-built `header` boards became
`cmp / screen-header-phone` instances**, thirteen stay as they are, and `adoption.md` now states the
master's sub-line slot correctly.

## 0 · The count, reconciled

A full-tree walk finds **25** boards named `header`, not 23. Two of them are already instances and are
outside this card: `DSN-12 · Library error — phone` (`header` = a `screen-header-phone` instance whose
name was overwritten) and `DSN-12 · Library error — laptop` (`header` = the laptop `screen-header`
instance). **23 hand-built boards remain**, and they are two classes:

| class | frames | verdict |
|---|---|---|
| ride header — the ride owns the screen, block name / interval / target | **13** | left as drawn, documented exception |
| screen header — the master's own anatomy, no ride content | **10** | adopted |
| other | 0 | — |

## 1 · One row per frame

Headers are `358 × 48` at `16,16` in every one of the 23 — no frame needed a size or position
exception. Boxes are parent-relative to the header; `page` marks the page-absolute text edge.

| # | frame | class | header | back | title | subtitle | chip / action to place | verdict |
|---|---|---|---|---|---|---|---|---|
| 1 | `04 Workout (gauge)` | ride | `header` 358×48 @16,16 | none | `block-name` 220×20 @0,0 15/600 `Sweet Spot 3 × 10` + `block-sub` 220×14 @0,26 12/600 `INTERVAL 6 / 7` | — (target block instead) | `target-label` 160×12 @198,0 11/400, `target-value` 160×32 @198,12 32/600 `203 W` | **keep** — ride header |
| 2 | `07 Free ride` | ride | 358×48 @16,16 | none | `title` 240×32 @0,2 24/600 `Free ride` | `sub` 240×14 @0,32 11/400 `Manual resistance` | — | **keep** — ride header |
| 3 | `DSN-02 · Stale — phone free ride` | ride | 358×48 @16,16 | none | `title` 240×32 @0,2 24/600 `Free ride` | `sub` 240×14 @0,32 11/400 | — | **keep** |
| 4 | `DSN-02 · Stale — phone workout` | ride | 358×48 @16,16 | none | `block-name` 220×20 @0,0 15/600 | `block-sub` 220×14 @0,26 12/600 | `target-label` 120×12 @238,0, `target-value` 160×32 @198,12 | **keep** |
| 5 | `DSN-02 · Gap token — phone stats` | ride | 358×48 @16,16 | none | `block-name` 220×20 @0,0 15/600 | `block-sub` @0,26 12/600 | `target-label` @238,0, `target-value` @198,12 | **keep** |
| 6 | `DSN-02 · Reconnect — phone workout` | ride | 358×48 @16,16 | none | `block-name` 220×20 @0,0 15/600 | `block-sub` @0,26 12/600 | `target-label` @238,0, `target-value` @198,12 | **keep** |
| 7 | `DSN-03 · Notice icon — phone gauge` | ride | 358×48 @16,16 | none | `block-name` 220×20 @0,0 15/600 | `block-sub` @0,26 12/600 | `target-label` @238,0, `target-value` @198,12 | **keep** |
| 8 | `DSN-03 · Resolved — phone` | ride | 358×48 @16,16 | none | `block-name` 220×20 @0,0 15/600 | `block-sub` @0,26 12/600 | `target-label` @238,0, `target-value` @198,12 | **keep** |
| 9 | `DSN-03 · Warm-up — tone and icon` | ride | 358×48 @16,16 | none | `block-name` 220×20 @0,0 15/600 `Warm-up` | `block-sub` @0,26 12/600 `INTERVAL 1 / 7` | `target-label` @238,0, `target-value` @198,12 `120 W` | **keep** |
| 10 | `DSN-14 · Paused — phone` | ride | 358×48 @16,16 | none | `block-name` 220×20 @0,0 15/600 | `block-sub` @0,26 12/600 | `target-label` `TARGET · 20 % HOLD`, `target-value` `41 W` | **keep** |
| 11 | `DSN-14 · Resuming — phone` | ride | 358×48 @16,16 | none | `block-name` 220×20 @0,0 15/600 | `block-sub` @0,26 12/600 | `target-label` `TARGET · ENFORCED IN ERG`, `target-value` `203 W` | **keep** |
| 12 | `DSN-14 · Paused — phone free ride` | ride | 358×48 @16,16 | none | `title` 240×32 @0,2 24/600 `Free ride` | `sub` 240×14 @0,32 11/400 | — | **keep** |
| 13 | `DSN-14 · Resuming — phone free ride` | ride | 358×48 @16,16 | none | `title` 240×32 @0,2 24/600 `Free ride` | `sub` 240×14 @0,32 11/400 | — | **keep** |
| 14 | `DSN-04 · Detail — phone` | screen header | 358×48 @16,16 | `back-hit` 44×44 @0,0, `navigate-to → 02 Choose workout` | `title` 114×18 @60,4 15/600 | `subtitle` 122×14 @60,26 11/400 | none | **adopted** |
| 15 | `DSN-04 · Detail — repeat 4` | screen header | 358×48 @16,16 | `back-hit` 44×44 @0,0, same destination | `title` 114×18 @60,4 15/600 | `subtitle` 178×13 @60,26 11/400 | none | **adopted** |
| 16 | `DSN-04 · Planned — one tap to detail` | screen header | 358×48 @16,16 | `back-hit` 44×44 @0,0, same destination | `title` 114×18 @60,4 15/600 | `subtitle` 155×14 @60,26 11/400 | **`phase-chip` 74×22 @284,6** (rect `#212936` r6, label `phase-label` 11/600 74×22 at frame level `300,22`) | **adopted** — chip kept as a sibling above the instance |
| 17 | `DSN-01 · Pair — scanning` | screen header | 358×48 @16,16 | `back-glyph` text 44×44 @0,0 24/600 (no link) | `title` 298×30 @60,9 24/600 `Add device` | none (master slot hidden) | none | **adopted** — one-line |
| 18 | `DSN-01 · Pair — nearby and role` | screen header | 358×48 @16,16 | `back-glyph` 44×44 24/600, no link | `title` 298×30 @60,9 24/600 | none | none | **adopted** |
| 19 | `DSN-01 · Pair — nothing found` | screen header | 358×48 @16,16 | `back-glyph` 44×44 24/600, no link | `title` 298×30 @60,9 24/600 | none | none | **adopted** |
| 20 | `DSN-01 · Pair — failed` | screen header | 358×48 @16,16 | `back-glyph` 44×44 24/600, no link | `title` 298×30 @60,9 24/600 | none | none | **adopted** |
| 21 | `sheet / Pair as control — phone` | screen header | 358×48 @16,16 | `back-glyph` 44×44 24/600, no link | `title` 298×30 @60,9 24/600 | none | none | **adopted** — instance under the scrim (index 0) |
| 22 | `08 Setup` | screen header (root) | 358×48 @16,16 | none | `title` 358×30 @0,0 24/600 `Set up StatsBiker` | **none on the canvas** (`adoption.md` §4 still quotes one) | none | **adopted** — one-line root variant |
| 23 | `08 Setup · Continue — phone` | screen header (root) | 358×48 @16,16 | none | `title` 358×30 @0,0 **18/600** | `subtitle` 358×16 @0,30 **12/400** `Step 2 of 4 · permissions` | none | **adopted** — two-line root variant |

Two rows were decided on the canvas, not from the card:

- **`08 Setup` is a one-line header.** Its second line is gone: the board holds `title` only. The
  exception `adoption.md` §4 records for it ("same two-line problem, full 358 width") no longer exists,
  so it adopts at the master's one-line default (`24/600`, subtitle hidden) like `01 Home`.
- **`08 Setup · Continue — phone` records a third pair** — `18/600` + `12/400`, neither the documented
  two-line pair nor the `20/12` pair. Per the card it is adopted at the documented pair
  (`15/600` + `11/400`), which is a **type change on that frame**, listed under deviations below.

## 2 · What was written, per class

Each adoption is one `comp.instance()` at the hand board's exact box (`16,16` 358×48), the overrides
below, and the hand board deleted in the same call — so **no frame changed height and no column
re-flowed**.

### Two-line pair — `DSN-04 · Detail — phone`, `· repeat 4`, `Planned` (3)

| element | drawn | now (instance child) | delta |
|---|---|---|---|
| block | `16, 16` 358 × 48 | `16, 16` 358 × 48 | 0 |
| back | `back-hit` 44 × **44** @ `0,0` + `navigate-to` | `back-block` 44 × **48** @ `0,0` → `back` 44 × 44 → `back-glyph` 24 × 24 @ `10, 10`, 18/600 | hit +4 h, chevron 24/600 → 18/600, ink +10 / +10 |
| `title-block` | — (the two lines sat loose in the board) | `60, 0` 246 × **48** | spans the header, so the documented offsets are block offsets |
| `title` | 114 × 18 @ `60, 4`, 15/600 | 246 × 18 @ `60, 5`, 15/600 | +132 w, +1 y · **type unchanged** |
| `subtitle` | 122 × 14 @ `60, 26`, 11/400 | 246 × 13 @ `60, 27`, 11/400 | +124 w, +1 y, −1 h · **type unchanged** |
| `action-slot` / `action-icon` | — | `314, 2` 44 × 44, icon hidden | empty slot, no link |

Per-frame copy and boxes, kept verbatim: `Detail` subtitle `122 × 14` → 246 × 13;
`repeat 4` `178 × 13` → 246 × 13 (`TEMPLATE · ADJUSTED 3 → 4 REPEATS`); `Planned` `155 × 14` → 246 × 13.
The three `title` boxes were all `114 × 18`; they widen to the master's 246, ink unmoved.

**`Planned`'s chip.** `phase-chip` (74 × 22 at `284, 6` header-local, `#212936`, r6) cannot live inside a copy, so
it was **re-parented to the frame** at `284, 6` with `layoutChild.absolute = true` (or the 16 px column would have re-flowed it), and inserted at index **1** — above the header
instance (index 0), below `phase-label` (index 2), which is where it painted before. Box, fill and
radius read back unchanged; the label never moved (`300, 22`). **Corrected 2026-12-14 by `t_a8d34c33`:**
header-local `284, 6` is frame-local `300, 22`, so that write left the chip 16 px up/left of its label
and `left`-anchored while the label was `right`-anchored; the chip was moved to frame-local `300, 22`
with `constraintsHorizontal = right` so both coincide at 390 and follow the header's right edge at
320 (`fixes-2026-12-14-dsn04-phone-header-siblings.md` §2).

### One-line pair — `DSN-01 ×4`, `sheet / Pair as control` (5)

| element | drawn | now | delta |
|---|---|---|---|
| `title` | 298 × 30 @ `60, 9`, 24/600 `Add device` | 246 × 30 @ `60, 9`, 24/600 | −52 w (box only; the ink is 124 wide) |
| back | `back-glyph` **text** 44 × 44 @ `0,0`, 24/600, **no interaction** | `back-block` 44 × 48 → `back-glyph` 24 × 24 @ `10, 10`, **18/600** | −6 type, ink +10 / +10; still unlinked — it was drawn unlinked |
| `subtitle` | — | master slot hidden (`0, 21` 246 × 16) | 0, nothing owed |

### Root variants — `08 Setup`, `08 Setup · Continue — phone` (2)

| frame | element | drawn | now | delta |
|---|---|---|---|---|
| `08 Setup` | `back-block` | — | **hidden** (root screen) | the flow closes up: `title-block` lands at `16, 9` 290 × 30 |
| `08 Setup` | `title` | 358 × 30 @ `0, 0`, 24/600 | 246 × 30 @ page **+16 / +9**, 24/600 | +16 x, +9 y · **type unchanged** (the master's optical centre, as on `13 History`) |
| `08 Setup` | `subtitle` | — | hidden | 0 |
| `08 Setup · Continue` | `title-block` | — | `16, 0` 290 × 48 | spans the header |
| `08 Setup · Continue` | `title` | 358 × 30 @ `0, 0`, **18/600** | 290 × 18 @ **+5**, **15/600** | +16 x, +5 y · **type −3** |
| `08 Setup · Continue` | `subtitle` | 358 × 16 @ `0, 30`, **12/400** | 290 × 13 @ **+27**, **11/400** | +16 x, −3 y, −3 h · **type −1** |

Both root screens sit at the master's 16 px text gutter (back hidden ⇒ `title-block.parentX = 16`),
which is exactly what `08 Setup` and `01 Home` already used.

## 3 · Left as drawn — the ride headers

Thirteen frames draw a ride header: `block-name` / `block-sub` / `target-label` / `target-value` on the
eleven workout states, and `title` 24/600 + `sub` 11/400 on the four `Free ride` states (`07`,
`DSN-02 · Stale — phone free ride`, `DSN-14 · Paused — phone free ride`, `DSN-14 · Resuming — phone free
ride`). None carries a back control, a 60 px text edge or a sub-line slot: the composition is the ride's
own, the target block is not a header slot, and `adoption.md` §7 rule 5 names it as the exception. They
are untouched — verified by re-reading each board and its children after the pass (13 boards, same
children, same boxes).

## 4 · The record corrected

`adoption.md` §7 rule 5 kept `07` / `08` off the master because it "has no sub-line slot". The master
does carry one — `subtitle` 246 × 16 at `0, 21`, hidden by default, `13/400` — and `DSN-12 · Library
error — phone`, the three `DSN-13` frames and `DSN-10 · Cluster — phone` already show and resize it.
Corrected in one place each:

| where | was | is |
|---|---|---|
| §4 table, `07 Free ride` row | "the master has no sub-line slot, and dropping the sub-line loses content" | the master **has** the slot (`subtitle`, hidden at `0,21`); `07` stays a ride header, not a sub-line screen header |
| §4 table, `08 Setup` row | two-line header, full 358 width | **removed** — the frame is one-line on the canvas and is now an instance (§3 of this file) |
| §4 closing paragraph | "`07` and `08` are the case for a `sub` slot … until the master has one, those two stay hand-built" | replaced: the slot exists, `07` stays because it is a ride header, `08` adopted |
| §6 gaps table, `no sub-line slot` | "`07 Free ride`, `08 Setup` cannot adopt it" | **closed** — the slot exists; the two-line phone header is `15/600` + `11/400` in a `title-block` spanning the header |
| §7 rule 5 | "a two-line header with a sub-line are different compositions; draw them, do not bend the master" | only a **ride** header is drawn by hand; a screen header with a sub-line is the master plus the documented two-line override |

## 5 · Counts and verification

- **Roots 167 → 167**, page shapes **17 921 → 17 976** (+55), masters **62** untouched (master re-read:
  `358 × 48`, `title-block` `60,9` 246 × 30, `title` 24/600, `subtitle` hidden `13/400` — every override
  above is per-instance).
- **0 hand-built `header` boards left in the ten**: `header`, `back-hit`, `back-glyph`, `phase-chip`
  as frame children all read back absent; each frame's first child is `cmp / screen-header-phone` at
  `16,16` 358 × 48 (the `Planned` chip is the deliberate exception at index 1).
- **Back links re-attached and read back**: three `navigate-to · 02 Choose workout` now sit on
  `back-block` (`Detail`, `repeat 4`, `Planned`); the five `Add device` headers had **no** back
  interaction on the canvas before, and none after — nothing was lost, and the pre-existing gap is
  recorded below.
- **Interactions 596 → 596** (477 navigate-to · 85 open-overlay · 34 close-overlay) and **0 dangling**:
  every `navigate-to` / `open-overlay` destination resolves. The 34 `close-overlay` actions carry no
  destination by design (closing an overlay has no target frame) and are counted, not dangling.
- **0 frames resized**: all 23 frame boxes re-read identical (`390 × 844`, same `x/y`), and the ten
  headers are the same 358 × 48 box as the boards they replaced — no column moved.
- Every coordinate above was read back in a call **separate** from the write.
- No exports, no master edit, no clone, no theme toggle.

## 6 · Findings outside this card

1. **`08 Setup · Continue — phone` carries a third sub-line pair** (`18/600` + `12/400`). The file now
   has three: `15/18 + 11/13` (DSN-04, DSN-12), `20/24 + 12/14` (DSN-13, DSN-10) and this one, which
   this pass normalised to the first. Either the ramp has two documented sub-line sizes or one of the
   two larger headers is wrong — that is a decision for the record, not for a header pass.
2. **The five `Add device` headers' back chevron is not wired.** `DSN-01 · Pair — scanning / nearby and
   role / nothing found / failed` and `sheet / Pair as control — phone` draw `‹` with no interaction, so
   the only exits are the bottom bars. Pre-existing, not introduced here — but these are the states that
   collect input, and `back` is the one control a user tries first.
3. **A scratch board from the sibling card lives on the page.** `TMP-320 · DSN-04 Pre-start` (with one
   interaction) appeared and disappeared between reads during this pass: card `t_3201ef16` is editing
   the same file. Root and interaction counts were therefore read twice; with the board absent the
   numbers are the 167 / 596 above.

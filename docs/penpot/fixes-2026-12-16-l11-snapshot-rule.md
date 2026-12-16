# `L11 Summary details` — snapshot rule loses the load word — 2026-12-16 (measured)

File `V01.1`, page `Page 1`, **170 roots**, **625 interactions**, **8 950 text layers** before and
after, **0 exports**. Operator Q18 (2026-12-16): the app computes no workout load. The load figure
was removed from the requirements, the CSV mirror, the OpenProject rows and the estimate blocks of
the DSN-04 frames; the last copy that still named load was the rule sentence under the snapshot
block of the v0.4 analysis frame `L11 Summary details`.

## 1 · Measurement before the edit (read-only)

`L11 Summary details` (`69e29dba-c200-800d-8009-0d23e6407a07`, 1440 × 900 at `438, 23880`, 8
children, 113 shapes, 47 text layers) carried the rule on one shape:

| | value |
|---|---|
| shape | `snapshot` · `17874b21-de4a-80fc-8009-15c37888cc5a` |
| box (page) | `702, 24608` · 1152 × 18 (`parentX 264`, `parentY 728`, `growType fixed`) |
| type / ink | 12 / 400, line height 1.2, fill `#A7B1C0` (`color.text.secondary`) |
| text before | `Zones are computed from this snapshot, not from today’s FTP — a later FTP change cannot rewrite a finished ride.` |
| ink before | `textBounds` 567.13 × 15.54 at `702, 24609.03` |

The frame's 47 text layers were read for `/load/i`: **0 hits**. The `load` word in the sentence was
already gone when the estimate-block pass (card `t_649d0073`, `fixes-2026-12-16-load-figure.md`)
shortened it, and no sibling copy on the frame names load. The rule now had to name the figures the
app does compute — zones and normalised power (ANA-10 after Q18) — instead of a sentence that only
spoke of zones.

## 2 · The edit

One shape, one paragraph of characters — no box, font, fill, layout or token written:

`Zones are computed from this snapshot, …`
→ **`Zones and normalised power are computed from this snapshot, not from today’s FTP — a later
FTP change cannot rewrite a finished ride.`**

`characters` only; the typographic apostrophe and em dash are the shape's own. Nothing else on
`L11 Summary details` was touched — not the `snapshot` facts line at `264, 704`, not the zone table,
not the `facts`/`devices` lines, not the header, and no other frame.

## 3 · Read-back (fresh call after the write)

| | before | after |
|---|---|---|
| box (page) | `702, 24608` · 1152 × 18 | `702, 24608` · 1152 × 18 — **unchanged** |
| box (parent) | `264, 728` · 1152 × 18 | `264, 728` · 1152 × 18 — **unchanged** |
| growType / ink | fixed · 567.13 × 15.54 | fixed · 682.49 × 15.54 — **still one line** (682.49 ≤ 1152) |
| `load` hits on the frame | 0 | 0 |
| page roots / text layers / interactive shapes | 170 / 8 950 / 625 | 170 / 8 950 / 625 |

The sentence is wider by 115.36 px and still fits its 1152-wide box on one line, so no re-flow was
owed: no sibling moved, no gap rule applied. Page-wide `/load/i` text hits are 57, all of them
`download` / `upload` / `scroll to load` / `Could not load 4 files` / `Uploading` — no load figure.

## 4 · Docs

- `docs/penpot/coverage-matrix.md` §2 `ANA-10` row — quotes the new sentence; the "v0.4 design
  leftover" note is gone; records the reading before 2026-12-16.
- `docs/penpot/coverage-matrix.md` §16.2 — the paragraph that placed the line at `264, 728` quotes
  the new sentence, names the shape id and 1152 × 18 box.
- `docs/planning/v0.1-implementation-plan.md` §6 — item 11 (the analysis frame still names load) is
  closed by this pass and removed; the two following items are renumbered.

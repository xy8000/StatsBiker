# In-ride scale stepper — 2026-12-14 (built and read back)

File `V01.1`, page `Page 1`, 167 roots before / **170 after** (3 new state frames), `Dark` active.
Operator decision of 2026-12-14: the scale stepper sets the scale used for future target values,
is changeable **at any time including during a workout**, and every target — the current block
included — is always FTP × current scale. **The gauge and the graph were not touched** (count and
box proven below). Requirements rows and OpenProject stay with the docs card `t_2b06d0ac`.

## 1 · The phone has no room — the smallest alternative

`04 Workout (gauge)` is a fixed 844-high flex column whose last free band is the 358×62
`spacer` at `16, 694`; it already carries `cmp / segmented` (176×40 at `107, 706`, 10 px above the
bar). A 190-wide stepper group plus its target readout needs ~336 px in one 44-high row, and the
only free width beside the symmetric mode switch is 91 px either side. There is no second band:
header 48 high, gauge 280 (untouched, box `16, 80 358×280`), progress bar 12, stats 274 all end
at `678`. The gauge could only be squeezed by breaking its fixed box.

**Smallest alternative, applied:** the **mode switch moves into the header** (`cmp / segmented`
176×40 at header-local `182, 4`, frame `198, 20`), where the title block's ink ends at 129 and
the old target block used to sit; the freed band then holds the **scale stepper** (190×56 at
`16, 690`) with the **recomputed target beside it** (156 wide at `218, 690`/`218, 702`). No other
control moved or resized, the gauge box is unchanged, and the target figure appears once.

The same header + band transform was swept over the nine phone ride state frames that carry the
same anatomy (list in §6), so no phone ride frame shows the old header.

## 2 · New master `cmp / scale-stepper` (COMPONENTS, 480 × 236 at container `3406, 4792`)

Variant container, property **`State = default | at max | at min`**; master board 190 × 56,
children: `label` (SCALE 11/400 `#A7B1C0`, 190×12 at `0, 0`), `btn-minus` 44×44 r8 stroke
`#46536A` at `0, 12`, `glyph-minus` `−` 18/600 at `0, 12` (44×44, centre/centre),
`value-slot` 86×44 at `52, 12` (`value` 100 24/600 right-aligned 54×44, `unit` `%` 13/400
left 28×44 at `58, 0`), `btn-plus` at `146, 12`, `glyph-plus` `+` at `146, 12`.
Same anatomy, type and strokes as `cmp / stepper` (190×96), without the pre-ride bounds line —
the ride band has no second line of air.

- `at max`: `glyph-plus` `fillOpacity 0.35` / `opacity 0.35`, minus untouched.
- `at min`: `glyph-minus` dimmed the same way, plus untouched.
- The cell is a 44×44 hit box; the bound glyph is the whole state (same convention as
  `stepper{State: at bound}`). `master clipContent=false` so the 11/400 label ink (14.2 px in a
  12-box) is not shaved.
- Library: 63 components (62 + the new set); `COMPONENTS` children 71.

## 3 · `04 Workout (gauge)` — coordinates of every new or changed shape

Frame `0, 1956 · 390×844`. All coordinates parent-relative unless marked **frame**.

| Shape | Parent | Before | After |
|---|---|---|---|
| `header` | frame | `16, 16 · 358×48` | unchanged |
| `block-name` | header | `0, 0 · 220×20` | `0, 0 · 170×20` (ink 113, no clip) |
| `block-sub` | header | `0, 26 · 220×14` | `0, 26 · 170×14` (ink 74) |
| `cmp / segmented` | header (was frame `107, 706`) | `107, 706 · 176×40` | **`182, 4 · 176×40`** (frame `198, 20`) |
| `spacer` | frame | `16, 694 · 358×62`, `clipContent true` | same box, **`clipContent false`** |
| `target-label` | spacer (was header `198, 0`) | `198, 0 · 160×12`, 11/400 | **`202, -4 · 156×12`** (frame `218, 690`), right, va centre |
| `target-value` | spacer (was header `198, 12`) | `198, 12 · 160×32`, 32/600 | **`202, 8 · 156×44`**, **24/600**, right, va centre (frame `218, 702`) |
| `cmp / scale-stepper` | spacer | — | **new instance** `0, -4 · 190×56` (frame `16, 690`) |

Band arithmetic (frame y): stats end 678 → label ink 689 (12 px air) → controls `702…746`
(54 px) → bar top `756` (10 px air). The stepper and the target block share the 44-high row
`702…746`; `SCALE` and `TARGET · ENFORCED IN ERG` share the 690–702 line; both right edges land
on `374` (16 px inset). The 4 px the band overhangs its `spacer` box upward is why
`clipContent` is false on the empty spacer; nothing sits in that gap.

## 4 · Laptop ride — `L03 Ride` via `cmp / ride-topbar` master

`cmp / ride-topbar` master gained one absolute child: **`cmp / scale-stepper` (State = default) at
`1226, 4 · 190×56`** (frame-relative on every instance; `L03` page-abs `1664, 19096`). The
master's right padding (240) was already reserved for ride metadata: name-block ends at 1200,
right margin 24 → right edge 1416. No other geometry on `L03 Ride` changed; the target cell at
`32, 232` (`TARGET · Z3 · ENFORCED IN ERG` / `203 W`) stays the one target readout on the laptop,
so the header does not repeat it.

- All 17 target-bearing laptop ride instances inherit the control (`L03 Ride`, `L03 Ride — 10 min`,
  four `DSN-10` ride states, `DSN-04 · Target in SIM`, `DSN-01 · Source switch`, three `DSN-03`
  rail frames, `L09 Notice rail`, `DSN-03 · Notice expanded`, `DSN-02` stale/reconnected, both
  `DSN-14` paused/resuming frames).
- **Free rides hide it** (`L05 Free ride`, `DSN-02 · Stale — laptop free ride`): no plan, no
  target, no scale — hidden on the instance child (`hidden = true`, `visible = false`).
- Wording: `cmp / stat-power` master `delta` reads **`+3 W · effective FTP 225 W`** (was
  `… · eff FTP 225 W`), ink 160.2 px inside its 240 box; 10 laptop frames inherit it.

## 5 · States

| State | Where it reads | Evidence |
|---|---|---|
| normal 100 % | `04` band + `L03` header | `SCALE − 100 % +`, target `203 W` beside it |
| **at a bound** | `DSN-15 · Scale at max — phone` (`2400, 63000`): `200`, variant `at max`, `glyph-plus` 0.35, target `405 W` (90 % × 450), gauge delta `−187 W · effective FTP 450 W` | plus disabled |
| | `DSN-15 · Scale at min — laptop` (`3400, 63000`): `50`, variant `at min`, `glyph-minus` 0.35, target `101 W`, delta `+105 W · effective FTP 112.5 W`, `current-sub` `101 W · 90 % FTP`, `row-0-target` `56 W`, `split-target` `103 W` | minus disabled |
| **paused, reachable but inert** | `DSN-14 · Paused — phone` / `· Resuming — phone` and `· Paused — laptop` / `· Resuming — laptop` | scrim sits above the header and band; phone backdrops re-staged in the same pass (header + band as §3), target reads `41 W` at 20 % hold |
| **right after a block boundary** | `DSN-15 · Scale after block boundary — phone` (`2820, 63000`): header `Cool-down` / `INTERVAL 7 / 7`, stepper `80 %`, target `90 W` (50 % cool-down × 180 W), delta `+128 W · effective FTP 180 W`, `INTERVAL LEFT` / `WORKOUT LEFT` `04:00` | target follows the new scale and the new block |

All three new frames are clones of the final `04` / `L03` with cloned interactions removed
(0 interactions each) and are placed in the free column right of the `DSN-14` phone block.

## 6 · Wording and siblings

- Pre-ride stays as it is: `L02` stepper `SCALE` / `100` / `%` / bounds `50 – 200 %` (three
  `cmp / stepper` instances), `03 Pre-ride check` read-only `SCALE` / `100` / `%` — **no new
  control on 03**, nothing edited there.
- Ride control uses the same words: `SCALE`, integer value, `%`; the two ride screens both say
  `effective FTP` (phone already did; laptop master raised).
- Phone ride family swept: `04`, `DSN-14` paused/resuming, `DSN-02 · Stale — phone workout`,
  `DSN-02 · Gap token — phone stats` (its missing `spacer` created at `16, 694 · 358×62`,
  absolute, then filled), `DSN-02 · Reconnect — phone workout`, `DSN-03 · Notice icon — phone gauge`,
  `DSN-03 · Notice dialog — phone`, `DSN-03 · Recoverable — phone`, `DSN-03 · Resolved — phone`,
  `DSN-03 · Warm-up — tone and icon`, `11 Notice dialog`. Free rides (`07`, stale/DSN-14 free ride
  pairs) carry no scale control.

## 7 · Verification (read back in a later call)

- **Gauge untouched** on `04`: subtree **19 shapes** before and after, box
  `16, 2036 · 358×280` (frame `16, 80`) identical.
- **Graph untouched** on `L03`: subtree **59 shapes** before and after, box
  `862, 19180 · 984×484` (frame `424, 88`) identical.
- **0 new overlaps**: sibling-pair scan over `04`, `L03` and all three state frames shows only the
  file's pre-existing pairs (gauge internals, progress bar over segments, graph furniture, stat
  values over units, bottom bar over slots). The old `spacer × segmented` overlap on `04` is gone;
  no pair involves `cmp / scale-stepper`, the moved segmented or the band target texts.
- **Links unchanged**: page **626 interactions, 0 dangling** before and after (626 = 626);
  the state clones' inherited links were removed, none added. `04` keeps 3, `L03` 2.
- **Roots 170** (167 + 3 state frames); frames' own boxes unchanged.
- **No exports** written (card asks for none).
- Read back after save: header/band/spacer boxes on all 14 phone ride frames sit at
  `16, 16 / 16, 80 / 16, 376 / 16, 404 / 16, 694 / 0, 756`; every instance text reads
  `SCALE − 100 % +` except the two state frames (`200`, `80`, `50`).

## 8 · Open findings (not fixed here)

- **`04 Workout (gauge)` carries two identical `bottom-bar-2` instances** stacked at `0, 756`
  (both visible, each with the `Pause` → `DSN-14 · Paused — phone` link — `04`'s 3 interactions
  are 2 × Pause + notice badge). Pre-existing; deleting one would drop a documented link, so it
  is reported rather than removed. The three `DSN-15` clones inherit both bars.
  **Closed 2026-12-15 (`t_7c2f5439`):** the later `57ba5785…` copy was deleted from `04` and the
  second (topmost) copy from both `DSN-15` phone clones (which inherited the duplicate; the laptop
  `DSN-15` frame carries one laptop bar). The original `17874b21…` copy stays with its documented
  `Pause` link. Page 170 roots / 625 interactions (626 minus the one duplicate link), 0 dangling,
  0 other boxes moved, `04` re-export pixel-identical (`fixes-2026-12-15-bottom-bar-duplicates.md`).
- The laptop `DSN-01`, `DSN-03` (three) and `L09` frames override `delta` with
  `+3 W vs target` — a wording family the master edit does not reach; left as found.
- State frames cloned from `DSN-04`/`L03` keep the gauge/graph drawing untouched as decided; in
  the product the live target trace re-renders with the scale (WKT-19), but this pass was told
  not to touch gauge or graph.

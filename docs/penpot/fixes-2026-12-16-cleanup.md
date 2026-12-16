# Pre-implementation cleanup — four checks, one fix, one census (2026-12-16)

File `V01.1`, page `Page 1`, read before and after through the Penpot MCP plugin. Page unchanged:
**170 roots · 19,089 shapes · 625 interactions**, no export. Each box below is a measured
read-back, not a plan. The only canvas write in this run is §4; §1–§3 were already the state of the
file and are verified here with numbers, §5 is report-only.

## 1 · `cmp / screen-header` — `menu-slot` is an instance of `cmp / menu`

| | value (measured) |
| --- | --- |
| master children | `bottom-rule` · `back` · `title-block` · `menu-slot` → `component()` = `cmp / menu` |
| master slot box | `1372, 10` · `44 × 44` |
| slot dots (in the instance) | `13.5 / 20.5 / 27.5, 20.5` · `3 × 3` — identical to `cmp / menu`'s dots |
| screen-header copies on the page | **52** (51 screen frames + 1 sample inside `COMPONENTS`) |
| copies whose `menu-slot` is a `cmp / menu` instance | **52 / 52** |
| distinct `menu-slot` boxes across the 52 | **1** — `1372, 10, 44 × 44` |
| distinct dot geometries across the 52 | **1** — `13.5,20.5,3,3｜20.5,20.5,3,3｜27.5,20.5,3,3` |
| screen headers at `0, 0` · `1440 × 64` | **51 / 51** frames (the master sits at `0, 440` on `COMPONENTS`) |
| visible / hidden slots | **47 visible** screen slots, all 47 carry `open-overlay` (47 links); **4 hidden** by design (`L06 Setup`, `L02 Ready to ride`, `DSN-11 · File — laptop`, `L06 Setup · Continue — laptop`) |

The record's "three plain 3×3 rectangles, not an instance" no longer holds: the master's `menu-slot`
is the nested component, so a dot/geometry change in `cmp / menu` reaches all 52 copies. The count is
51 frames, not eleven — the screen header now sits on every 1440-wide frame (24 main screens, the DSN
states, the four laptop sheets and `L06 Setup · Continue — laptop`), and all of them were measured.

## 2 · `cmp / device-row-tile` — `358 × 48`, fluid by constraints

Recorded before (2026-12-14): master `358 × 72`, `rule` at `0, 71`, no fluidity. Measured now:

| part | box | constraint |
| --- | --- | --- |
| master | `358 × 48` | no layout (absolute children) |
| `rule` | `0, 47` · `358 × 1` | `leftright` / `top` |
| `dot` | `16, 12` · `6 × 6` | `left` / `top` |
| `name` | `32, 8` · `214 × 20` | `leftright` / `top` |
| `meta` | `32, 30` · `214 × 16` | `leftright` / `top` |
| `state` | `246, 14` · `96 × 18` | `right` / `top` |

Fluid test — one fresh instance, resized, read, removed; page back to 170 roots / 19,089 shapes:

| instance width | `rule` | `name` / `meta` | `state` | `dot` |
| --- | --- | --- | --- | --- |
| **320** | `0 … 320` | `32 … 208` (**176** wide) | `208 … 304` (16 px inset) | `16` |
| **358** | `0 … 358` | `32 … 246` (**214**) | `246 … 342` | `16` |
| **480** | `0 … 480` | `32 … 368` (**336** wide) | `368 … 464` (16 px inset) | `16` |

Every right inset is preserved at all three widths; the 358 read-back equals the master box for box.
**8 instance roots** on the page: 4 `DSN-04 · Pre-start — plan agrees` (`leftright`), 2
`DSN-01 · Pair — nearby and role` (`leftright`), and 2 inside `sheet / Pair as control — phone` whose
own root still reads `left` (their hand-built `tile-kickr-expanded` / `tile-tacx-readonly` parents are
`left`, 358 wide). The two sheet roots are the only ones that would not follow a resized parent; left
untouched here and named as the remaining gap.

## 3 · `cluster-row-phone-tmp` — absent; nothing to delete

The stray (`358 × 64` at `−3300, 2500`, outside the board) left the file on 2026-12-12
(`component-inventory.md`). Re-counted now:

- shapes whose name contains `cluster-row-phone-tmp`: **0**
- library components with that name: **0**
- library masters whose main instance sits outside `COMPONENTS`: **0**
- `COMPONENTS` children **75**, library components **67**, page roots **170**

No delete was made or needed.

## 4 · `variantError` — cause found, 8 variant components fixed

`variantError` is the variant main instance's stored name when it is not a
`[property]=[value]` formula (plugin API: *"stores that invalid name"*). A variant main's layer name
written to the layers panel as a path-style name (`cmp / segmented`) is rejected as a formula, keeps
the layer name, and leaves `:variant-error` on the root shape; `setVariantProperty` does not clear
it. The canvas fix is to write the valid formula to the variant main instance's name — Penpot keeps
the layer name (`cmp / segmented`), rewrites the variant name and clears the error.

| master | variant | `variantError` before | formula written | after |
| --- | --- | --- | --- | --- |
| `cmp / segmented` | `Mode = ERG` | `cmp / segmented` | `Mode=ERG` | `null` |
| `cmp / segmented` | `Mode = SIM` | `cmp / segmented` | `Mode=SIM` | `null` |
| `cmp / stepper` | `State = default` | `cmp / stepper / default` | `State=default` | `null` |
| `cmp / sync-state-chip` | 5 states | `sync-state-chip` ×5 | `State=<value>` ×5 | `null` ×5 |

- **Before:** 8 variant components with a non-null `variantError` (2 segmented, 1 stepper, 5
  sync-state-chip). **After:** 0 across the whole library (`library.components.filter(c =>
  c.variantError)` → `[]`).
- **Geometry and props unchanged:** main-instance boxes still `176 × 40` (segmented), `190 × 96`
  (stepper), `120 × 24` (sync-state-chip); `variantProps` unchanged; layer names unchanged
  (`shape.name` before = after on every one).
- **Switching still works:** a fresh `cmp / segmented` instance switched `ERG → SIM → ERG`:
  `opt-erg` fill `#5B8CFF → none → #5B8CFF`, `opt-sim` `none → #5B8CFF → none`; instance removed.
- `cmp / stepper` and `cmp / sync-state-chip` were fixed as the same class of defect, though the card
  named only `segmented`.

## 5 · Hand-built copies of five families — census (report only, nothing converted)

Rules: an *instance* is a copy root whose `component()` is the family master on one of the 170 roots
(`COMPONENTS` excluded). A *hand-built copy* is a non-instance board whose direct children reproduce
the family's anatomy. "Main screens" = the 24 frames of `structure-matrix.md`.

| family | master instances | hand-built copies (all screen frames) | on the 24 main screens | where |
| --- | ---: | ---: | ---: | --- |
| `list-tile` | **23** | **10** | **4** | `03 Pre-ride check` `dev-power/cadence/hr/control` (4, `358 × 44`, `ok/status/cat/who`); `08 Setup · Continue — phone` `row-bluetooth/trainer/location` (3, `358 × 64`, `dot/name/status`); `L06 Setup · Continue — laptop` the same three (3, `1152 × 64`) |
| `segmented` | **46** | **8** | **0** | six sheet frames, all `358 × 40`: `sheet / Export — phone` 1, `— laptop` 1, `Add device — laptop` 2, `Pair as control — laptop` 1, `Pair as control — phone` 2, `Change role — laptop` 1. Six have `opt-1…3`, two have `opt-1…2`; none is bound to `segmented` or `segmented-3`. **0** hand-built ERG/SIM toggles left (no `ERG`/`SIM` text outside instances). |
| `menu` | **60** (51 nested `menu-slot` + 9 frame-level `menu`) | **0** | **0** | no board with three dot shapes, no `dot-1/2/3` outside instances, no `⋯` text glyph (only a `•••• 7f2a` password mask on `DSN-07 · Credential rejected — phone`) |
| `device-chip` | **15** | **19 boards / 56 chips** + 3 rows in the `nav-rail` master | **3 boards / 9 chips** | 19 `device-chips` boards on laptop ride frames, each a row of `device-dot-N` (6 × 6) + `device-N` text — 18 × 3 + 1 × 2 (`DSN-10 · Record only — laptop ride`) = **56 chips**; main screens `L03 Ride`, `L05 Free ride`, `L09 Notice rail` (9 chips). Also `cmp / nav-rail` → `rail-foot` draws `device-row-1…3` by hand (3 rows × 39 rail copies = 117 rendered rows) — one master drawing. |
| `chart` | **4** (`chart-panel`: 1 Wide, 3 Compact) | **31** | **4** | 18 laptop ride `graph` `984 × 484`; 6 laptop `chart` `1152 × 520` (`DSN-11` laptop ×4, `L11`, `DSN-06 · Merged ride — laptop`); 5 phone `graph` `358 × 164` (`05 Summary` + `DSN-11` phone ×4); 1 `TV2 Workout` `graph` `1728 × 520` (backlog TV client); 1 `DSN-05 · Blocks sheet — phone` `mini-plot` `334 × 34`. Main screens: `05 Summary`, `L03 Ride`, `L09 Notice rail`, `L11 Summary details`. |

Notes on the census:

- The `chart-panel` instances sit inside `profile` wrappers on the `DSN-04` phone/laptop detail frames
  (`cmp / chart-panel` copy + data siblings); those wrappers are not counted as hand-built panels.
  `DSN-04 · Target in SIM — laptop ride` is still a hand-built ride graph and needs the `chart-ride`
  archetype, as already recorded.
- Adjacent row families were **not** counted as `list-tile` copies because their anatomy is not the
  tile's: history rows (`13 History` 5 + `DSN-06` 8 = 13, `358 × 72`, six columns), workout rows
  (`02`, `L01`, `DSN-12`, 18, `name/desc/meta/preview`), sync state rows (`12 Sync` + four `DSN-07`
  frames, 17, `label/meta/cmp / sync-state-chip`), preference rows (`09`, `12`, `DSN-07`, 23,
  `label/toggle-hit`). They are row-family candidates, not list-tile copy counts.
- `segmented-3` (the separate three-option master, path empty) is an instance of its own, not a
  hand-built copy; the 8 hand-built sheet controls overlap its job.

Commit: `fix(penpot): variant name formulas cleared, cleanup items verified` (docs only — canvas
changes are recorded here; `git` shows no canvas diff).

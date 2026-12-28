# Phone header with a subtitle — title block column (2026-12-28, issue 495)

Card `t_d544b15c`, implements the design target posted on
[issue 495](https://github.com/xy8000/StatsBiker/issues/495#issuecomment-8132120817)
(`cmp / screen-header-phone`). Penpot is out of the infrastructure since 2026-12-20, so this is
a recorded deviation from the frozen master, not a Penpot edit — the style guide binds.

## Decision

The phone header's subtitle gets **its own line under the title inside the shared component**,
the same anatomy as the wide `ScreenHeader`: the row is `back` · title block · trailing action,
and the title block (`.sb-screen-header-phone__titles`) is a column of title and subtitle with
`space.1` (4) between them. The subtitle starts on the title's left edge, wraps on
`overflow-wrap: anywhere` and is **never truncated**; the header row grows past its 48 px
minimum when the block is taller than the controls.

Copy is unchanged (`screens.cluster.subtitle` stays
`on WLAN via mDNS · no server, no internet`, 41 chars); `strings.ts` is still the only copy
source. Only `Cluster` hands a subtitle to the phone header (`RideStart` keeps its sentence in
the body).

## Measures (390 × 844, Chromium on the repo CSS, design card `t_e3086964`)

| | value |
|---|---|
| page gutter G | 16 (`grid-margin` below 600, 24 from 600) |
| header inner width | 358 = 390 − 2 × 16 |
| title block | 24/600/30 + 4 + 13/400/18 → 52 (1 line) / 70 (2 lines) |
| subtitle intrinsic width | 281 px |
| block with back alone (workout / analysis) | 294 / 306 px → 1 line |
| block with back + trailing action | 230 / 254 px → 2 lines |
| header height (workout, 1-line subtitle) | 72 = 16 top inset + 56 control |
| header height (analysis, 1-line subtitle) | 68 = 16 + 52 |
| header height (2-line subtitle) | 86 = 16 + 70 |
| 200 % text scale | header 152, no overflow, nothing clipped |

## Code (same PR)

- `ui/src/components/ScreenHeaderPhone.ts` — `div.sb-screen-header-phone__titles` wraps
  `h1.__title` and `p.__subtitle`; `replaceChildren(back, titles, action)`. Props, attributes,
  `sb-action` events and the `hidden` logic are unchanged.
- `ui/src/components/ScreenHeaderPhone.css` — `__titles` flex column (`gap: space.1`,
  `flex: 1 1 auto`, `min-inline-size: 0`); title and subtitle `flex: 0 0 auto`; `min-block-size:
  space.7` and `align-items: center` stay. No `@media`, no literals, no new token.
- `ui/src/screens/Cluster.css` — `.sb-screen-cluster__header` gains `padding-block-start:
  space.4; padding-inline: grid-margin` (it carried no inset at all), and `.sb-screen-cluster__body`
  moves from the hardcoded `space.4` inset to `grid-margin` so the medium gutter (24) holds —
  required for the page-gutter gate now that the route is in its table.
- Docs: `docs/style-guide.md` §20 (phone header with subtitle), this record, and the deviation
  note in `docs/penpot/master-gaps.md`. `docs/design-system/component-contract.json` / `.md` are
  generated from the live Penpot file and are **not** hand-edited.
- Tests: `ui/src/components/ScreenHeaderPhone.test.ts` (slot order `[back, titles, action]`,
  `titles > [h1, p]`, column/wrap/no-truncate stylesheet assertions), `Cluster.test.ts` (subtitle
  inside the title block), `ui/e2e/cluster.spec.ts` (390 px geometry: subtitle under the title,
  same left edge, right edge inside the gutter, one line, `assertLayout`),
  `ui/e2e/page-gutter.spec.ts` (cluster route added to the gutter table).

## Recorded deviations / follow-ups

- **Master:** `cmp / screen-header-phone` draws the subtitle at `60, 30` overlapping the title box
  (`60, 9`, 246 × 30) and has no two-line variant; needs a variant once Penpot is back.
- **Back ↔ title gap** stays `space.2` (8) in code while the master / `master-gaps.md` say 16 and
  the wide `ScreenHeader` uses `space.4`; moving it shifts every phone title — separate decision.
- **Wrap-not-truncate supersedes the 2026-12-15 rule** ("a subtitle that does not fit is shortened
  once"): the phone header now grows instead of clipping; the shortened Cluster copy stays.

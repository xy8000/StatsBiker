# StatsBiker — style guide

**Status:** binding for both clients · **Date:** 4 December 2026, measured in the
file 13 December 2026, reviewed against `tokens.json`, the component contract and
the code on 27 December 2026
**Companion documents:** [`requirements.md`](requirements.md) (PLT-14 makes this
file a requirement; NTC-02/NTC-04 and NFR-27/NFR-30/NFR-23 test it),
[`penpot/foundations.md`](penpot/foundations.md) (the same scale read off
`V01.1`, with per-value counts and the drift list)

This is a token specification, not a mood board. Every value below is a token a
screen may reference; the values in a screen's own stylesheet are limited to
`space.*`, `radius.*`, `elevation.*`, `type.*`, `color.*`, `action.*`,
`density.*` and `motion.*`. A literal hex, point size, radius or shadow written
into a screen file is a lint failure (§12).

Why it exists: the app and the laptop client share one data set but not one
form factor. Tokens keep the facts identical and let the two densities differ
without either client inventing a second visual language.

---

## 1. Token model

Three tiers, one direction of dependency:

| Tier | Example | Who uses it |
|---|---|---|
| Primitive | `gray.900 = #12161C` | never referenced by a screen |
| Semantic | `color.text.primary = gray.900` | screens, components |
| Component | `action.primary.fill = color.accent.brand` | one component only |

Semantic tokens carry the role; component tokens carry the decision. A screen
that needs a new value adds a semantic or component token here first, in the
same PR, with a light and a dark value.

Platform mapping: Android dp = 1 token unit, laptop px = 1 token unit. The two
shipped clients are numerically identical; the reserved box heights in §9 are
therefore stated in points for the app and pixels for the laptop. (iOS is
deferred — building and signing it needs a Mac, PLT-01 — so there is no iOS
mapping yet.)

---

## 2. Colour roles

Every role has a light and a dark value. Dark is not an inversion; it is a
separate set tuned so that the chart stays readable on a dim room at 6 a.m.

| Token | Light | Dark | Use |
|---|---|---|---|
| `color.bg.canvas` | `#F7F8FA` | `#0E1116` | window and screen background |
| `color.bg.surface` | `#FFFFFF` | `#161B22` | cards, panels, value row |
| `color.bg.raised` | `#FFFFFF` | `#1F2630` | popovers, sheets, laptop side panels |
| `color.bg.subtle` | `#EEF1F5` | `#212936` | table zebra, inactive tab, pressed secondary |
| `color.border.subtle` | `#E3E6EB` | `#2A3340` | dividers, card outline, empty status-row or rail outline |
| `color.border.strong` | `#B9C0CC` | `#46536A` | input outline, secondary action border |
| `color.text.primary` | `#12161C` | `#F2F5F9` | numbers, headings, notice body |
| `color.text.secondary` | `#5A6472` | `#A7B1C0` | units, captions, axis labels |
| `color.text.disabled` | `#9AA3B0` | `#6B7686` | disabled control label |
| `color.text.inverse` | `#FFFFFF` | `#0E1116` | label on a filled action |
| `color.accent.brand` | `#1F5EFF` | `#5B8CFF` | primary fill, focus ring, selected state, wide table header band, ride-graph power trace and its playhead markers (operator decision 2026-12-29, issue #547) |
| `color.accent.on-brand` | `#FFFFFF` | `#0B1020` | label on the primary fill |
| `color.status.success` | `#1A7B4E` | `#3DD68C` | synced, passed |
| `color.status.warning` | `#9C5E00` | `#F5A524` | notice severity, stale source, last 10 s |
| `color.status.danger` | `#C22B2B` | `#FF6B6B` | conflict, failed sync, destructive action |
| `color.status.info` | `#1C6FA8` | `#57B6E8` | neutral notice, help text |
| `color.overlay.scrim` | `rgba(0,0,0,0.55)` | `rgba(0,0,0,0.60)` | dialog backdrop only (§18); generated from `scrim` `#000000` + `opacity.scrim` |
| `color.focus.ring` | `#1F5EFF` | `#5B8CFF` | 2 px ring, 2 px offset |

Rules:

1. Text on a surface is `text.primary` or `text.secondary`; no other text
   colour exists outside a status fill, where the label is `text.inverse`.
2. Contrast: text ≥ 4.5:1, graphical objects and UI boundaries ≥ 3:1, measured
   against the surface the element actually sits on (NFR-23, WCAG 2.1 AA).
3. Hue never carries meaning alone. Every status colour is paired with an icon,
   a label, a weight or a pattern (§9, §10); a test that renders the screen in
   greyscale must still be understandable.

**Measured in V01.1 (2026-12-13).** 13,864 fills carry a token, 18 are raw:
`#F5A524` ×13 and `#FF6B6B` ×1 (group fills, where a token writes nothing),
`#1B222C` ×2 (read-only surfaces, no role), `#4DA3D9` ×1, and `#6B7688` ×1 — a
typo of `text.disabled` `#6B7686`. Strokes outside the palette: `#4DA3D9` ×34
(power trace), `#F07A2E` ×33 (HR trace), `#000000` ×3. The generated layer ships the scrim as the
colour `#000000` plus `opacity.scrim` 0.55 light / 0.6 dark — the two
`rgba(0,0,0,0.55)` / `rgba(0,0,0,0.60)` values in the table above. Per-token
fill counts: `docs/penpot/foundations.md`.

---

## 3. Typography

Family: the platform UI stack (`-apple-system`/`Segoe UI Variable`/`Inter`),
with `font-feature-settings: "tnum" 1` on every number that can change while
the athlete watches it. Proportional digits are forbidden in metrics, tables and
timers: the value must not shift sideways when 179 becomes 180.

| Token | Size | Weight | Line height | Tracking | Use |
|---|---|---|---|---|---|
| `type.display.metric` | 64 | 700 | 68 (1.06) | −1% | actual power, workout mode |
| `type.metric.large` | 44 | 600 | 48 (1.09) | −0.5% | the other five workout numbers |
| `type.metric.medium` | 32 | 600 | 36 | 0 | summary tiles, history cards |
| `type.title.screen` | 24 | 600 | 30 | 0 | screen title |
| `type.title.section` | 18 | 600 | 24 | 0 | section heading (a section's h2), panel heading |
| `type.body` | 15 | 400 | 22 | 0 | prose, form labels |
| `type.body.small` | 13 | 400 | 18 | 0 | secondary rows |
| `type.label` | 12 | 600 | 16 | +2% | tab bar, chip, overline |
| `type.table` | 13 | 400 | 18 | 0 | analysis tables, tabular |
| `type.notice` | 14 | 400 | 20 | 0 | notice text in the dialog and the rail, two lines maximum |
| `type.caption` | 11 | 400 | 14 | +1% | axis labels, legend, timestamps |
| `type.unit` | 0.4 × metric size | 400 | 1 | 0 | W, rpm, bpm, mm:ss suffix — the bundled UI font ships no 500 face, so the unit sits at 400 and is set as a trailing run on the metric's baseline, never as a separate box beside it |

Rules:

1. 11 is the floor. Nothing in either client renders below `type.caption`.
2. Metric line heights are fixed, not relative: a changing value must not
   change the height of its own line box (§11, motion rule 2).
3. At 200% text scaling every token doubles; the layout reflows and the notice
   wraps inside its box — the dialog on the phone, the rail on the laptop.
   Truncation of a number or an action label is a defect (NFR-23, NFR-27).
4. No font weight below 400 and none above 700; the two extremes are reserved
   for the primary metric and the notice cause.

**Measured in V01.1 (2026-12-13).** 28 size/weight pairs across 8,089 text
layers. In use, with uses: `11/400` 1,922 · `13/400` 1,173 · `12/600` 830 ·
`12/400` 513 · `11/600` 429 · `15/600` 414 · `24/600` 331 · `13/600` 312 ·
`15/400` 311 · `18/400` 257 · `18/600` 255 · `16/600` 127 · `32/600` 109 ·
`26/400` 101 · `64/700` 37 · `16/400` 33 · `24/400` 32 · `17/600` 14 ·
`20/600` 10 · `22/600` 8 · `44/600` 6 · `10/400` 3 · `10/600` 2 · `14/400` 2 ·
`28/600` 1 · `40/600` 1 · `34/600` 1 · mixed 1.

Drift against the table above: only 11, 12, 13, 14, 15, 18, 24, 32, 44 and 64
are tokens — **301 uses sit at 10, 16, 17, 20, 22, 26, 28, 34 and 40 px**, and
16 px alone carries 160. Two layers are at 10 px, below the 11 floor (rule 1).
Line height is 1.2 on 6,008 layers (74 %), 1.25 on 1,750; the per-token values
in this table (1.06–1.25, e.g. 68 for the 64 px metric) appear nowhere.
Tracking is 0 on 8,007 layers; 82 carry 0.4–1.4 (one 6). Family is
`sourcesanspro` on all 8,037 Latin layers, not the stack above. Full sample
board: `Foundations` on `COMPONENTS`.

---

## 4. Spacing

One scale, 4-unit base. Nothing is spaced by eye.

| Token | Value | Typical use |
|---|---|---|
| `space.0` | 0 | flush |
| `space.1` | 4 | icon-to-label, chart tick gap |
| `space.2` | 8 | metric cell gutter, action gap |
| `space.3` | 12 | card inner padding (dense), notice box padding |
| `space.4` | 16 | screen margin portrait, card padding |
| `space.5` | 24 | screen margin landscape/laptop, section gap |
| `space.6` | 32 | panel gap, empty-state block |
| `space.7` | 48 | major section break |
| `space.8` | 64 | full-screen empty state |

Fixed geometry: value-row padding 16, metric gutter 8, notice box horizontal
padding 12, action gap 8, list row inset 16, chart plot inset 12.

### Page gutter — binding for every page (ISSUE-267)

Every page keeps the same margin at the left and right edge of its content:
the **page gutter** `G`, which is `--grid-margin` — `space.4` (16 px) below
600 px, `space.5` (24 px) at 600 px and above (medium and wide). Header copy,
the first and last block of the body and the primary action of a full-width bar
all start and end on `G`.

- **Compact / medium:** the page owns `G` itself (`padding-inline:
  var(--grid-margin)` on header and body).
- **Wide (≥ 1200 px):** the `LaptopShell` owns `G` once, in the content slot
  (`padding-inline: var(--space-5)`); a screen mounted inside the shell adds
  **no** inline inset of its own. A screen may cap and centre its column
  (1152 px, R2), which never reduces the gutter.
- **No bleed, no zero exception.** A route may not drop the gutter — no
  `data-bleed` mode on the shell, no negative inline margin, no compact or
  medium body without `G`. The v0.1.8 "no gutter at the sides" decision for
  Ride start / Free-ride start is superseded (operator decision 2026-12-21).
- **Full-width chrome** bars (shell header, wide footer / `.sb-wide-action-bar`,
  ride topbar, ride bottom bar) span the full main column and carry the same
  inline inset `G` in their own box, so their content lines up with the page.
- **Fixed geometry:** the ride's number column and chart sit on `G` as well;
  the frozen L03 frame's 32 px margins become 24 px (recorded deviation, §19).

**Measured in V01.1 (2026-12-13).** 1,586 gap / padding / margin values over 163
screen roots, by step: `0` 823 · `2` 12 · `4` 10 · `8` 290 · `10` 9 · `12` 28 ·
`16` 164 · `20` 3 · `24` 81 · `28` 4 · `32` 22 · `40` 25 · `48` 15 · `56` 18 ·
`64` 4 · 17 further values 17–80 (78 uses, chart and tick geometry).

All nine tokens are in use, and `8` — not `4` — is the workhorse (290). Two
values in real use are not tokens: **`40` (25) and `56` (18)**, both control
pitches used as gaps. `2` (12), `10` (9), `20` (3) and `28` (4) sit under the
ramp.

---

## 5. Radii

| Token | Value | Use |
|---|---|---|
| `radius.none` | 0 | table cells, chart plot, status row and rail |
| `radius.sm` | 4 | chip, badge, input |
| `radius.md` | 8 | action button, card, alert |
| `radius.lg` | 12 | panel, sheet top corners |
| `radius.pill` | 999 | toggle, status dot wrapper, count badge |

Notice action buttons use `radius.md`. A pill reads as a chip, not an action;
the notice's two slots are actions and must read as actions.

The **table block** is a card surface (`radius.md`, or `radius.lg` where it
sits beside a lg panel — the L04 Summary ChartPanel column) aligned to the
cards above, below and beside it; its **cells stay square** (`radius.none`,
§19) and the block keeps `elevation.0` (§6). Shared component:
`ui/src/lib/tableSurface.css` (`.sb-table-surface`, operator request
2026-12-30).

**Measured in V01.1 (2026-12-13).** 6,457 shapes carry a radius, in 15 values:
`0` 4,987 · `8` 734 · `1.5` 168 · `1` 115 · `12` 107 · `2` 98 · `999` 94 ·
`4` 68 · `6` 38 · `3` 17 · `10` 17 · `20` 6 · `16` 4 · `11` 3 · `9` 1.

**467 uses are off the five tokens.** 1.5 and 2 are the chart's own furniture
(dots, marks, chips, active bars) and are the case for a sixth step; 6, 10, 16
and 20 are cards, code cells and phone sheets; 1 is ticks and QR digits. `3` and
`11` are the focus ring's `control + 3` (`focus.md`), not a card radius — a
0-radius row takes 3, an 8-radius control takes 11. `9` appears once
(`gap-token`, `DSN-02`).

---

## 6. Elevation

| Token | Value | Use |
|---|---|---|
| `elevation.0` | none | workout mode, value row, status row and rail, tables |
| `elevation.1` | `0 1px 2px rgba(16,24,40,.06), 0 1px 3px rgba(16,24,40,.10)` | card, sticky header, laptop notice rail when populated |
| `elevation.2` | `0 4px 8px -2px rgba(16,24,40,.08), 0 12px 24px -4px rgba(16,24,40,.12)` | popover, dropdown, hovered panel |
| `elevation.3` | `0 18px 40px -8px rgba(16,24,40,.20)` | sheet, dialog |

Rules:

1. Workout mode is `elevation.0` everywhere except the laptop's populated notice
   rail (`elevation.1`) and the phone's notice dialog (`elevation.3`). Nothing
   floats over the numbers except that dialog.
2. Dark mode expresses elevation as a surface step plus a 1 px
   `color.border.subtle` outline, not a heavier shadow; shadows are invisible on
   `#0E1116` and only cost frames.
3. A dialog or sheet never appears in workout mode; the only covering surface is
   the phone's notice dialog (§9, §18).

**Measured in V01.1 (2026-12-13).** **0 shadows in 164 roots** — `elevation.1`,
`.2` and `.3` are declared here and implemented nowhere. Rule 2 is what the file
actually does, everywhere: one background step plus a 1 px border. Stroke widths
are literals, there is no `borderWidth` token: `1` on 283 shapes (border.subtle
134, border.strong 112, brand 11, danger 12, warning 7, success 4, black 3),
`1.5` on 84 icon and chart strokes, `2` on 43 (focus ring 5, trace-power 34,
code-cell 3, trace-hr 1), `1.2` on 1 (`waves`), `10` on 40 (notice-badge dot
rings).

---

## 7. The two densities

Density is a token set, not a font-size hack. Both densities render the same
facts; only the geometry differs.

| Token | `density.workout` (app) | `density.analysis` (laptop) |
|---|---|---|
| Base spacing multiplier | 1.0 | 0.75 |
| Minimum touch/click target | 56 × 56 | 32 × 32 (pointer) |
| Standard control height | 56 | 32 |
| Value-row height (portrait) | 220 | — |
| Metric block | 120 × 96 | 64 × 48 |
| Table row height | 48 | 36 |
| Chart plot inset | — (no chart) | 12 top / 16 right / 8 bottom / 12 left |
| Panel gap | 16 | 16 |
| Visible series at once | 1 (target trace only, 96 pt tall) | 6 |
| Notice lines at 100% text | 2 | 2 |
| Default text scale | 100% | 100% |
| Maximum supported text scale | 200% | 200% |

Rules:

1. Neither density truncates: at 200% the workout value row grows and the app
   scrolls between the value row and the controls, but the six numbers and the
   status row keep their bounding boxes relative to each other (NFR-27).
2. Density never changes a value, a unit, a label or an order — only size and
   spacing. A number that is 64 pt on the app and 32 px on the laptop is the same
   number (PLT-03).
3. Workout mode shows no table, no filter, no legend, no chart chrome. Analysis
   mode shows no large single-value layout.

---

## 8. Action emphasis is a theme concern

Emphasis is resolved from a theme token; a screen names the variant and nothing
else. This is the rule NTC-04 and NFR-30 test.

| Component token | Fill | Border | Label | Weight |
|---|---|---|---|---|
| `action.primary` | `color.accent.brand` | 1 px `color.accent.brand` | `color.accent.on-brand` | 600 |
| `action.secondary` | transparent | 1 px `color.border.strong` | `color.text.primary` | 600 |
| `action.tertiary` | transparent | none | `color.text.secondary` | 500 |
| `action.destructive` | `color.status.danger` | 1 px `color.status.danger` | `#FFFFFF` | 600 |
| `action.disabled` | `color.bg.subtle` | 1 px `color.border.subtle` | `color.text.disabled` | 600 |

Pressed: primary fill darkens 8%, secondary fill becomes `color.bg.subtle`.
Focus: 2 px `color.focus.ring`, 2 px offset, never a colour change of the label.

Rules:

1. **Primary and secondary never change position.** Position is layout;
   emphasis is theme. A notice's action group keeps both buttons in the
   same rects through every state change and changes only the resolved variant
   (NTC-04, NFR-30). While the ERG fault is recoverable the notice carries **no
   action group at all** — text only, the rail at the same height (§9.5, §9.7 of
   the requirements).
2. **Exactly one primary per view**, with one exception: the notice's action
   slots — Pause then Sim in ERG, Pause alone in SIM (NTC-04) — carry one primary
   and, where there is a second slot, one secondary, in the phone's dialog or
   the laptop's rail (§9).
3. A screen sets no fill, border, weight, radius or size on an action itself. It
   passes a variant name down.
4. **A primary style hard-coded outside the theme is a review failure.** A hex
   fill, a literal font weight, an inline radius or a platform button style that
   bypasses `action.*` fails the token assertion in CI and is rejected in
   review, not accepted as a visual difference.
5. Emphasis is never colour alone: the primary adds 600 weight and a 1 px
   border against the secondary's 1 px neutral border; the label text never
   changes between states.
6. The action group's width, the box's height and everything outside the group
   keep their bounding boxes when emphasis flips (§9, NFR-27).

---

## 9. The notice: announcement, cooldown, standing state

A notice has three parts, and they are not the same thing. The **announcement**
is the notice over the live screen — the gauge icon and its dialog on the phone,
the reserved rail on the laptop — carrying severity, cause, phase, tone flag and,
when the fault is not recoverable, the two actions. The **cooldown** ends every
announcement **8 s after it is raised**, at every severity, on both clients,
**without a tap**: the deadline is fixed at raise time and no tap, dialog or
setting pauses, restarts or extends it. A condition that outlasts the
announcement is **never kept alive as a notice**: the **standing state** carries
it in the phone's **status row** or the laptop's **reserved rail**, with no
cooldown and no action slots, until it clears or the ride ends, and a tap on it
opens a fresh announcement with its own 8 s. Nothing requires a tap to disappear.

Geometry is fixed at layout time and never depends on content (§9.6 of the
requirements).

| Client and layout | Box | Position | Reserved height | Horizontal padding |
|---|---|---|---|---|
| App, portrait | status row | between the value row and the control bar | 64 pt | 12 |
| App, landscape | status row | below the value row, full width | 56 pt | 12 |
| Laptop, live workout | reserved rail | top of the chart panel, above the plot | 56 px | 12 |

On the phone the reserved box is the **status row**: the standing state and the
mesh strip live in it, and the announcement does not. The announcement is a
**dialog** (§18) opened from the gauge icon: it covers the screen, **takes over
the announcement and never pauses the cooldown**, and closes itself when the 8 s
run out, returning a screen pixel-identical to the one behind it — nothing was
reserved and nothing reflowed.
The laptop has no dialog: its rail carries the announcement, the queue badge and
the standing state, and it exists in five states — empty, a **recoverable notice
with no action group**, an actionable notice, queued notice (with a count badge),
resolved — always at the same height. The phone's status row has three: empty,
standing state, and the **mesh status strip** below. Either way, empty space is
the price of a stable graph. Nothing else may carry a notice: no toast, snackbar
or sheet, and no surface but the phone's notice dialog may cover the screen.

When the cooldown ends an announcement the ride log records
**`cleared automatically`**, and the record itself stays open until its condition
clears.

### Severity levels

| Severity | Icon | Left rule | Text | Tone | Used in v1 |
|---|---|---|---|---|---|
| `info` | circle-i | 3 pt `color.status.info` | `color.text.primary` | never | yes (cluster) |
| `warning` | triangle | 3 pt `color.status.warning` | `color.text.primary` | warm-up only | yes (§9.5) |
| `error` | octagon | 3 pt `color.status.danger` | `color.text.primary` | warm-up only | reserved |

The severity is stated by the icon and the rule, not by tinting the body text;
`text.primary` keeps the notice readable at 4.5:1 on every surface.

`info` is used for cluster role and quorum state (CLU-12): a role change or a
restored quorum is information, a lost quorum is `warning`. These notices are
standing information, not announcements: they take the reserved box — the rail
on the laptop, the status row on the phone — at the same height and the same
two-line box, never a dialog, and carry **no action slots** — the two-slot group
belongs to the ERG setpoint notice (requirements §9.7) — so the box's geometry
and everything around it are unchanged when one appears.

The Cluster screen's reserved 56 px band is never empty while a session runs
(issue 697): with no notice open it shows a one-line resting status read from
`clusterStatus` (`Session healthy · all devices in sync` on `synced`, one
sentence per settled word), in the notice row's anatomy — an 8 px tone dot in
the §2 tone of its state and a `type.label` label in `color.text.primary` — with
no severity icon and no action slot; a notice replaces it in the same box
without moving anything. An `error` status outranks an open notice (issue 763):
the resting line states the fault while the notice stays queued and returns
when the status leaves `error`.

### The mesh status strip

Mesh presence and peripheral control are a **status display**, not a notice: the
athlete must know which device controls the trainer before the first interval,
not when the second one starts.

| Property | Rule |
|---|---|
| Region | The reserved box above — same position, same reserved height, same horizontal padding. It never adds a region or a row |
| Content | Device count and the Main's name; then one compact line per peripheral as `trainer ●●● · laptop → laptop` (link score as three bars, owner → controller), `HR ● · phone → phone`; a `lost` peripheral keeps its line with the `warning` icon. No device-level score, rating or ranking appears anywhere |
| Typography | `type.notice`, two lines at 100%, wrapping at larger sizes |
| Visibility | Before Start, and during the workout whenever the box holds no notice or standing state. A notice takes precedence; the strip's controller line collapses into the role badge, which is persistent chrome and never moves |
| Actions | None — the strip is read-only. Changes are made in the cluster screen, not by tapping the strip |
| Severity and tone | No severity rule, no icon except `lost`, never a tone |

Rules:

1. The strip and the notice share one box on each client — the status row on the
   phone, the rail on the laptop: switching between them changes no bounding box
   inside the value row or the chart plot area (NFR-50, NFR-27).
2. The controller of every peripheral is readable at 100% text without scrolling,
   and at 200% the strip reflows inside the reserved height rather than growing
   it (an accessibility text-size change is a layout change; content is not).
3. The strip never animates a layout: values may change, the box may not.
4. The only quality number the strip shows belongs to a **peripheral link**, and
   it is three bars, not a figure. There is no per-device quality rating, no
   ordering of devices by quality and no leaderboard, in the strip or on any
   other screen (NFR-55).

**Tone is paired with the visual, never a substitute for it.** A tone plays once
per notice, lasts ≤ 2 s, and only while the workout is in warm-up (NTC-03). The
visual notice is complete with audio muted and identical with audio on; no
notice is conveyed by sound alone (NFR-29). Muting audio changes nothing in what
the notice shows.

### Content and actions

- `type.notice`, two lines at 100%, wrapping at larger sizes; never scrolling,
  never truncating an action label.
- The action slots the control mode offers, in fixed order, present **only when
  the notice is actionable** (the fault is not recoverable): **Pause, Sim** in
  ERG (two equal slots, `(box width − 2 × padding − 8) / 2`: 159 × 44 with an
  8 px gap in the phone dialog (§18), 32 px high in the laptop rail, `radius.md`)
  and **Pause alone** in SIM (one full-width slot of the same height — Sim would
  be the no-op and is not drawn; NTC-04, 2026-12-29). Pause carries primary
  emphasis, Sim secondary; when the fault is recoverable the laptop rail renders
  text alone at the same height, and the phone's dialog renders the description
  and a dismiss control that stands in for the back gesture, with no action group.
- Only the resolved variant changes when the notice changes state; the rects do
  not (NFR-30).

---

## 10. Charts and metrics

### Series palette

Colour-blind-safe (Okabe–Ito), assigned in fixed order, never recycled within
one chart, and always paired with a dash pattern and a direct end label so hue
is not the only channel.

| Token | Light | Dark | Dash | Width | Series |
|---|---|---|---|---|---|
| `series.power` | `#1F5EFF` | `#5B8CFF` | solid | 2 | actual power (the accent blue, §14) |
| `series.hr` | `#D14A00` | `#FF7A45` | solid | 2 | heart rate |
| `series.cadence` | `#00845F` | `#1ED6A6` | solid | 2 | cadence |
| `series.target` | `#2E8FC4` | `#8FD3F2` | 6-4 dash | 2 | target power |
| `series.speed` | `#B83A86` | `#FF6FAE` | 2-3 dot | 2 | speed |
| `series.aux` | `#5B49D6` | `#D3A8FF` | 8-3 dash | 1.5 | any sixth stream |
| stale continuation | same as the trace | same as the trace | 4-4 dash | same as the trace | stale continuation of any series (§21) |

The values are the full-strength palette of 2026-12-21 (ISSUE-269): every series
keeps a contrast of at least 4.48:1 against `color.bg.surface` in both themes
(independently measured per theme), so a 1.5 px trace survives anti-aliasing.
The power/heart-rate pair the live chart draws together stays far apart under
protanopia/deuteranopia/tritanopia (ΔE ≥ 88); the two remaining close pairs are
exactly the ones with a dash pattern (`aux` 8-3, `target` 6-4), so hue is never
the only channel (§2 rule 3, §10 rule 2).

`series.power` carries the `color.accent.brand` value since 2026-12-29 (operator
finding #547): the ride-graph power trace (live ride and finished ride), its
playhead markers and the wide table header band (§19) are one blue in both themes.
The value keeps the 4.48:1 floor — 5.47:1 dark / 5.12:1 light on `color.bg.surface`,
5.98:1 dark / 4.82:1 light on `color.bg.canvas` — and separates further from the
dashed `series.target` (CIEDE2000 21.6 dark / 18.7 light, from 13.1 / 12.6).
`ui/tests/power-blue-contract.test.ts` pins the equality; the power curve reuses
`series.power` by construction.

The Summary power curve keys its `Ride` / `Max` pair with a `Ride` / `Max` legend row instead
of relying on hue alone: `Ride` is `series.power` solid 2 px with 3 px point markers, `Max` is
`series.aux` 8-3 dash 1.5 px drawn on top with no markers. No new series token is added;
`aux`'s 8-3 dash is the non-hue channel next to `series.power` (§2 rule 3, §10 rule 2).

In the design file the series colours are used as literal hex values: the Penpot document
carries no library colours, so there is nothing to bind to yet. The hex values **are** the
tokens (§2 rule: a literal is a defect only when it is not the token's value). Binding the
shapes was **declined by the operator for v1** (2026-12-06): the import of a Penpot library
buys nothing until the app themes, so the file stays on literal hex values that match the
palette exactly.

Rules:

1. Six series maximum per plot. A seventh becomes a small multiple, not a
   seventh colour.
2. Target is always the dashed trace and actual the solid trace; the pair is
   never reversed, so the two are distinguishable in greyscale and in any
   colour-vision simulation.
3. Grid `color.data.grid` = `#D5DCE6` / `#334152`, 1 px, horizontal only; axis
   line `color.border.strong`; ticks and labels `type.caption` in
   `color.text.secondary`. The grid is a structure line, not data: it stays
   below 3:1 contrast in both themes.
4. Units belong in the axis title (`Power (W)`), not on every tick.
5. No 3D, no gradients in a data fill, no drop shadows on a trace, no animation
   of a trace as it appends — samples appear at their timestamp (§11).
6. A stale source is marked on the trace end with a hollow dot and the source
   label, not by fading the whole series; on the live chart the trace continues
   **dashed 4-4** at the last value for at most 10 s (§21) and the playhead
   marker of that source is drawn hollow.
7. Stale continuation of a trace uses the same colour and width as the trace,
   dash **4-4**; `series.target` stays 6-4 and is never recycled for stale.
8. All chart colours live in `docs/design-system/tokens.json` →
   `tokens.generated.css`; `semantic.css` carries no chart colour.

### Workout mode: six numbers

Exactly six, in this order, and nothing else on the screen:

| Slot | Value | Size | Notes |
|---|---|---|---|
| 1 | actual power (W) | `type.display.metric` | signed delta to target below it, `type.body.small` |
| 2 | target power (W) | `type.metric.large` | prefixed `Target`, unit in `type.unit` |
| 3 | cadence (rpm) | `type.metric.large` | integer |
| 4 | heart rate (bpm) | `type.metric.large` | `—` when no strap, never 0 |
| 5 | interval remaining (mm:ss) | `type.metric.large` | seconds only under 60 s; last 10 s adds weight 700 and a progress ring, never colour alone |
| 6 | total time (mm:ss) | `type.metric.large` | elapsed, monotonic |

Layout: 2 × 3 portrait, 3 × 2 landscape, gutter 8, each cell one value and one
unit. The repeat index (`3 of 8`) sits in the interval cell as
`type.body.small`, not as a seventh number. One more label lives inside the cells,
never as an extra number and never as a new region: the **live effective FTP**
(`FTP 275 W`) in the target line — both ride screens show it (requirements
WKT-19, §8.9); the control mode is shown once, by
the segmented control (§16), in the screen header.

**Corrections from the first operator review (2026-12-06)** — the frame taught us
five things that the list above left ambiguous:

- **Every value carries its unit in the same row** (`218 W`, `142 bpm`, `87 rpm`).
  A bare `218` next to a bare `171` makes the athlete decode which is which; the
  unit is what tells him whether he is looking at power, heart rate or cadence.
- **Two columns need a header, but no fence.** `NOW` and `AVG` are 12/600
  `color.text.secondary`, aligned to the columns' own edges, and they sit **as the first
  line of the block**, 22 px above the first row. At 11/400 they vanish into the rows; with
  a rule under them they detach from the table and read as a caption for something else —
  both were tried and both were wrong.
- **Different kinds of row are separated by air, not by lines.** The measured rows carry a
  NOW and an AVG value; the two remaining-time rows carry one value each. Eight extra
  pixels before the first time row says that, and it survives zooming and greyscale where a
  1 px rule does not.
- **Every value in the right column shares one right edge — and every value carries its
  unit**, durations included (`02:41 min`, `18:19 min`). Watts, bpm and rpm each have a
  muted unit beside them; leaving the times bare makes them look like a different kind of
  number instead of the same table.
- **Scope is named in the label, not inferred.** Rows read `INTERVAL LEFT` and
  `WORKOUT LEFT`, not one `REMAINING` with two times: the athlete cannot afford to
  work out which of the two runs out first.
- **The interval index is labelled** — `INTERVAL 3 / 7` — so it cannot be read as a
  page count or a section number.
- **The mode control shows both modes.** A single `ERG` button states a mode but
  hides the alternative and cannot be discovered; a two-segment control
  (track `radius.full`, active segment `surface.raised`, inactive label
  `color.text.secondary`) shows what is available and what is on. The mode appears
  **once** on the screen: in that control, never also in the screen header.

---

## 11. Motion

| Token | Value |
|---|---|
| `motion.instant` | 0 ms |
| `motion.fast` | 120 ms |
| `motion.base` | 180 ms |
| `motion.slow` | 240 ms |
| `easing.standard` | `cubic-bezier(0.2, 0, 0, 1)` |
| `easing.decelerate` | `cubic-bezier(0, 0, 0.2, 1)` |
| `easing.accelerate` | `cubic-bezier(0.4, 0, 1, 1)` |

Rules:

1. **Values may animate.** A number may roll (`motion.fast`), a progress arc may
   fill (`motion.slow`), a bar may grow. The final value is set before the
   animation starts; motion is presentation of a state that is already true.
2. **Layout may not animate.** No height, width, position, reflow, rail-growth or
   value-row slide animation, ever. A layout change is `motion.instant`. In
   workout mode this is absolute: the six numbers never move because something
   else changed.
3. Nothing on the critical path waits for motion. A target change, a pause, a
   mode change and a notice render in the next frame; any transition is
   decoration on top.
4. Reduced motion: when the OS asks for it, every duration becomes
   `motion.instant` except a `motion.fast` opacity fade; no information is
   carried by movement alone.
5. Metric values update on sample arrival (NFR-09), unanimated, so a number is
   never mid-tween when the athlete reads it against the target.
6. **One busy ring, shared.** Background work draws the shared `.sb-spinner`
   (`ui/src/lib/spinner.css`, issue 499): a 16 px (`space.4`) box with a 2 px
   ring (`color.border.subtle`, brand head on top), one turn in 4 ×
   `motion.slow` = 960 ms, `transform` only. A screen positions and gates it
   through its slot class and never draws its own ring or keyframe. Reduced
   motion freezes it on the resting picture (`base.css`), so the word beside
   the ring always carries the state: Pair `Scanning`, the Sync state word,
   Cluster `Scanning` in `NEARBY` — the cluster look is always on (issue 509,
   `DISCOVERY_REFRESH_INTERVAL_MS = 5 s`), so that word and its ring stay
   until a peer appears. The start picture the delivered document paints
   before any script runs (issue 660) is that same composition — the 96 px
   brand plate, the app name and `Starting…` behind the shared ring, with the
   one `sb-start-in` opacity fade — and adds no visual value and no token.

---

## 12. Enforcement

1. Tokens live in one theme file per platform, generated from a single source;
   both clients resolve `action.*` and `series.*` from it. The chart colours
   (`series.*`, `color.data.grid`, `zone.z*.fill`) come from
   `docs/design-system/tokens.json`, which is maintained by hand while Penpot is
   offline (since 2026-12-20) — a documented exception, not a second source.
2. CI token lint rejects literals in screen code — hex colours, font sizes,
   radii, shadow values — and asserts the two notice action rects across the
   four C1/C2 permutations (NFR-30).
3. Review checklist, applied to every UI change: no hard-coded primary; no
   layout animation; no colour-only status; the reserved box present when empty
   (status row on the phone, rail on the laptop, the Cluster screen's 56 px
   notice band with its resting status line); every number tabular; the six
   workout numbers unchanged in count and order.
4. A new visual value is added here in the same PR that uses it. The style guide
   is a deliverable (PLT-14), not documentation written after the fact.

---

## 13. Zones and their colour

Zones appear in three places and must look identical in all of them: the workout
overview and preview profiles, the live zone indicator, and the post-ride and
range zone distributions (ANA-11). The model is **seven zones by `% FTP`**, with
**Sweet Spot** marked inside it.

| Zone | Name | `% FTP` | Token | Dark (`theme.dark`) | Light (`theme.light`) | Lightness rank |
|---|---|---|---|---|---|---|
| Z1 | Active recovery | < 56 | `zone.z1` | `#6E7A8A` | `#707D8D` | 1 (darkest) |
| Z2 | Endurance | 56–75 | `zone.z2` | `#5D9E99` | `#487C78` | 2 |
| Z3 | Tempo | 76–90 | `zone.z3` | `#7BA76B` | `#537348` | 3 |
| Z4 | Threshold | 91–105 | `zone.z4` | `#C4A55F` | `#705D33` | 4 |
| Z5 | VO₂max | 106–120 | `zone.z5` | `#C58A63` | `#704D36` | 5 |
| Z6 | Anaerobic | 121–150 | `zone.z6` | `#B56764` | `#6B3B39` | 6 |
| Z7 | Neuromuscular | > 150 | `zone.z7` | `#8C7BBD` | `#3F3758` | 7 (lightest) |
| **SS** | **Sweet Spot** | **88–94** | `zone.zss` | `#B27A9E` | `#3E2836` | — |

The two colour columns are the `zone.z1`…`zone.z7` / `zone.zss` values of
[`design-system/tokens.json`](design-system/tokens.json) (`theme.dark` and
`theme.light`); the core set repeats the dark hex under `zone.1`…`zone.7` /
`zone.ss`. The light theme uses its own darker ramp so the ramp keeps its order
on the light surface — the dark values are not reused there.

Rules:

1. **Sweet Spot is a band, not a zone.** It straddles the Z3/Z4 boundary at 90 %
   and is drawn as an overlay: a **dashed 1 px outline** plus the label `SS`, in
   `zone.ss`, over whichever zones it crosses. It is never substituted for a zone
   and never counted twice in a distribution.
2. **Colour is never the only cue.** Every zone reading carries its number and
   name (`Z4 threshold`, `SS 88–94 %`), in the legend, the tooltip and the table.
   A chart that is understandable only by hue fails review (NFR-23).
3. **Lightness is ordered, not decorative.** Rank 1→7 rises monotonically in
   luminance, so the sequence survives a colour-vision deficiency and a greyscale
   print; `zone.ss` is the only token outside the ramp and is always dashed.
4. **Bands, not blobs.** Distribution bars are proportional segments separated by
   a 2 px `surface` gap; a zone below 1 % is still drawn at 2 px so it is not
   invisible, and its value is in the table.
5. **One palette, three surfaces.** The same token drives the profile fill at 40 %
   opacity, the bar at 100 %, and the legend swatch; no screen mixes a hue with a
   different hue for the same zone. The zone **fills** are catalog tokens too:
   `zone.z*.fill` (RGBA, generated from `tokens.json`), one per theme.
6. **Fills are muted, not neon.** No data **fill** may use a hue more saturated
   than its zone token, and a fill is that same token at **18–22 % opacity** over
   `surface` — never a brighter variant of it. The live plan fill's 35 % (dark) /
   28 % (light) is the documented stronger-alpha departure of 2026-12-19 carried
   by the `zone.z*.fill` tokens. Traces are not fills; their palette is §10,
   which takes precedence for the six series.


### Heart-rate zones (ANA-12)

Heart-rate zones are their **own five-band ramp** `zone.h1` … `zone.h5` (amber
→ crimson, light → dark), never the `zone.z*` tokens; the two palettes never
share a surface — a block states which model it draws (ANA-12).

| Band | % max HR | Token | Dark (`theme.dark`) | Light (`theme.light`) | Lightness rank |
|---|---|---|---|---|---|
| H1 | 50–60 % | `zone.h1` | `#EBDDAB` | `#967E1C` | 1 (lightest) |
| H2 | 60–70 % | `zone.h2` | `#E2BD78` | `#A26A15` | 2 |
| H3 | 70–80 % | `zone.h3` | `#D8965C` | `#9E481C` | 3 |
| H4 | 80–90 % | `zone.h4` | `#CA7A5C` | `#923122` | 4 |
| H5 | 90–100 % | `zone.h5` | `#BE5F57` | `#7E2129` | 5 (darkest, crimson) |

The two colour columns are the `zone.h1` … `zone.h5` values of
[`design-system/tokens.json`](design-system/tokens.json) (`theme.dark` and
`theme.light`); the core set repeats the dark hex under `zone.h1` … `zone.h5`.
The ramp is its own hue family (amber → orange → crimson) — no value equals a
`zone.z1` … `zone.z7` / `zone.zss` value in its theme — and it holds the power
ramp's contrast floor against `color.bg.subtle` and `color.bg.canvas`. There
is **no `zone.h*.fill` token**: no heart-rate fill exists on any chart.

Rules:

1. **One token, four surfaces.** The same `zone.hN` token drives the bar
   segment, the legend swatch, the row chip and the share track of the
   heart-rate zone block on the finished ride page (issue #548); on Settings
   the `sb-hr-zone-row` chip takes it by `data-zone-index` — one palette means
   the same thing on every surface (rule 5 above).
2. **Never the power palette.** No `zone.z*` token — and no value of the power
   ramp — appears in a heart-rate block; an unknown band keeps the neutral
   `color.text.secondary` chip.
3. Rules 2, 4 and 5 of this section hold unchanged: colour is never the only
   cue (every band carries its tag and percent range, its bpm range, its time
   and its share), a zero-duration band keeps the bar's 2 px floor, and the
   same token drives every surface of a band.

### The live plot: two axes, never three

During a workout the graph carries **exactly two y-axes** (LIVE-02, LIVE-03):

| Axis | Title | Carries | Gridlines |
|---|---|---|---|
| Left | `Power (W)` | **actual power** (`series.power`, solid) and **plan/target power** (`series.target`, dashed) | yes, horizontal only |
| Right | `Heart rate (bpm)` | heart rate (`series.hr`, solid) | **no** — ticks and labels only |

Rules (continuing the list above):

6. **Both power traces share the left axis.** That is the point: the vertical gap
   between solid and dashed *is* the target-versus-actual delta, readable without
   arithmetic. They are never placed on separate scales.
7. **The right axis is heart rate and nothing else.** It gets ticks and labels,
   never gridlines — two gridline systems produce moiré and make the power grid
   unreadable. Its end label carries the unit (`142 bpm`).
8. **No third axis.** Cadence is not drawn on this plot: it belongs in its own
   small multiple or in the metric row. An axis added "for convenience" is a
   review failure, not a feature.
9. **Zeros are honest.** The left axis starts at 0 W; the right axis is scaled to
   the ride's observed HR range with its floor labelled, so a heart rate is never
   implied to be at the bottom of the chart.
10. **Muted, not neon.** The palette above is deliberately desaturated. No data
   surface may use a hue more saturated than its zone token, and a fill is that
   same token at **18–22 % opacity** over `surface` — never a brighter variant of
   it. A chart that needs saturation to be readable has too many series.
11. **The plan area is filled, and the fill is the zone** (LIVE-03). Below the
   plan line the area is tinted with the zone token of the plan at that moment,
   broken **exactly** at a zone boundary and nowhere else. It is quiet
   background for the block structure — the two traces stay the
   highest-contrast elements of the plot, and the fill never reads as a second
   data series.
12. **The distribution is one stacked bar plus a table** (WKT-23). One horizontal
   bar, segments in Z1→Z7 order separated by 2 px `surface` gaps, a segment never
   narrower than 2 px; directly beneath it a table of `zone · time · share`. No
   donut, no pie, no row of separate bars: a stacked bar is comparable at a fixed
   width and needs no angle estimation.
13. **Sweet Spot is not a segment.** It overlaps Z3 and Z4, so it cannot be a
   slice. It appears as one line under the table — `of which SS · 00:12:30 ·
   18 %` — in `zone.ss` with the dashed key from rule 1. Reporting it as an
   eighth segment would double-count the time it shares with Z3/Z4.

### The power gauge (app only)

The phone shows **no graph**; it shows a **zoned gauge** (LIVE-01). Revised
2026-12-05 by the operator, modelled on a Garmin watch face: the arc itself
carries the meaning, so there is **no needle and no mark for the perfect spot** —
the green middle *is* the perfect spot. The earlier needle-and-dead-band
description is superseded and removed.

- 240° arc, **yellow (`color.status.warning`) left and right**, one **large green
  (`color.status.success`) segment** in the middle. Yellow means "too little" on the
  left and "too much" on the right; the green span is the tolerance band from
  LIVE-01 (`±max(10 W, 5 % of target)`).
- **Scale: the arc spans ±15 % deviation**, so a ±5 % tolerance is a third of the
  arc and reads as a band rather than a seam. Beyond ±15 % the marker pins at the
  end; the number in the middle still carries the exact value.
- **The current value is a dot**, 5 px in `color.accent.brand` with a 2 px
  `color.bg.canvas` ring so it stays legible where it overlaps the arc. It moves
  along the arc; it is not a radial needle, and it **eases** between samples
  (`motion.fast`) without lagging the number by more than one sample.
- Numbers are never removed to make the gauge pretty: target, actual and the
  delta stay in the metric row, because the gauge shows *direction and
  magnitude*, and the numbers show the value.
- The ends are not tick-labelled. The caption under the number reads
  `target 225 W`, and no separate `on target` label is needed once the green band
  is that wide.

---

## 14. Three accents, and nothing else

Reviewed 2026-12-05: outside the zone palette the product has **three accents**, not a
palette of many. Everything else is a neutral ramp.

| Accent | Role | Where it may appear |
|---|---|---|
| **Neutral** | `color.bg.*`, `color.border.*` | every surface, divider, outline |
| **Text** | `color.text.primary`, `color.text.secondary` | every string, every number |
| **Accent** | `color.accent.brand` and `color.accent.on-brand` | primary action, focus ring, selection, the gauge dot, wide table header band (operator decision 2026-12-21, ISSUE-260, #347), the ride-graph power trace and its playhead markers (operator decision 2026-12-29, issue #547) |

**Status colours are semantic, not decorative** (`status.success/warning/danger/info`):
they may only appear where the meaning *is* the status — a sync state, a gauge zone, a
notice icon — never as a styling choice. That is what keeps "three accents" true in
practice instead of true only on an empty screen.

**Zone colours are a domain palette**, not app colours: they exist to name training
intensity (Z1–Z7, SS) and appear only on structures that describe a workout — the
progress bar, the plan fill, the zone distribution, the list pre-render.

Everything is a token. A colour that is not in §2 or §13 is a defect, and a palette
change must be one edit in the token set, not a search across screens.

## 15. The workout progress bar (LIVE-11)

- Sits directly under the gauge, full content width, **height 12**, radius 4.
- **Time-proportional**: a 20-minute block is four times as wide as a 5-minute one.
- Segment colours are the **zone colours** of the blocks it spans; two adjacent
  segments of the same zone are still separated by a 2 px `surface` gap, so the block
  structure stays readable after a palette change.
- **Completed part is whitened**: the segment's colour over a white overlay at 85 %
  (`#FFFFFF` at 85 % opacity), which leaves the hue recognisable but clearly behind the
  athlete. The boundary is a hard edge, not a gradient — a gradient would imply a
  prediction the app cannot make.
- No labels, no ticks, no scrolling. The exact times live in the `remaining` row.
- **Free ride:** no plan, no zones — no progress bar.

## 16. Steppers and segmented controls (PLT-15; scale: WKT-29)

_`PLT-24` (editable pre-ride fields) was withdrawn on 2026-12-12; the laptop
pre-ride check `L02` keeps its three steppers under PLT-15, and the scale
stepper on both ride screens is WKT-29._

- A numeric value that the athlete adjusts before a ride gets **two square hit areas**
  flanking it, 44 × 44, `radius.sm`, transparent fill, `color.border.strong` outline,
  a `−`/`+` glyph in `color.text.primary`. The value itself is `type.metric.medium`.
- Steps: **FTP ±5 W**, **max HR ±1 bpm**, **scale ±1 %**. Typing is the fallback, never
  the primary path.
- **A stepper is one group, not three parts on a shelf** (2026-12-06, operator review of
  `L06`): `−` 44, gap 8, value slot 86, gap 8, `+` 44 = **190 wide**, and that group is
  **centred in its column**. Buttons touching the value, label above the group's left
  edge, and when two steppers share a row they share one baseline — a `−` drifting to the
  column edge and a `+` drifting to the far edge is the failure this rule exists to stop.
- **A status column is a column.** When rows carry a state (`Granted`, `Denied`,
  `Not asked`), the icon sits in one fixed 16-wide box and the label starts on one fixed
  vertical line, for every row — an 8 px dot and a 16 px triangle right-aligned in
  different ways reads as three unrelated marks. Action buttons in those rows stop before
  the status column begins.
- A two-state setting is a **split button**: the current value is the label and the
  other option is the visible alternative — not a switch, not a dropdown.
- **`GO` and `Choose` look identical** (2026-12-05): same fill, same height, same radius,
  same type. Only the label differs and only the page padding around them differs. A
  second primary style for the same semantic is a review failure.

## 17. The workout list row

- Height **146**, radius 8, `color.bg.surface`, content inset 16. The row is taller than
  it looks necessary because the preview is a real graph: 16 top padding + 22 name
  + 20 metadata + 72 preview + 16 bottom = 146 exactly, so the graph is never clipped.
- Top: workout name (`type.body`, 600) at y=14 and beneath it duration and zone summary
  (`type.body.small`, `text.secondary`) at y=36.
- Below, full row width (326 × 72) at y=56: the **pre-render** — a **profile graph, not a
  bar**: the workout's power curve over time, drawn as a stepped area **in the zone
  colours** (each segment tinted by its own `% FTP`, fill at 30 %, 1.5 px stroke in the
  same colour), with a **y-axis on the left** (1 px `color.border.subtle`), a top tick
  labelled with the workout's peak in watts and a bottom tick labelled `0`, both in
  `type.caption`. The graph is the row's picture of the session; there is no icon and no
  thumbnail, and colour is information here, not decoration (it is the zone palette, which
  §14 allows on a list pre-render).

## 18. Dialog

The **only** surface that may cover the screen is a dialog: `color.overlay.scrim` over the
live screen, and a card on `color.bg.raised` with `radius.lg` and a 1 px
`color.border.subtle` outline. Nothing else floats — no toast, no snackbar, no sheet that
slides over the metrics.

- Card 358 wide (the content column), padding 16, vertically centred.
- Order: severity icon (16, semantic colour) plus its label in `type.label` on
  `text.primary`; a title in `type.title.section`; a description of at most three lines in
  `type.body` on `text.secondary`; the actions.
- Actions are **at most two**, side by side, **159 × 44** with an 8 px gap: the first is
  primary (brand), the second secondary (transparent + `border.strong`). Never three; never
  a text-only third action — the Android back gesture and the iOS swipe are the "not now"
  path, and a screen that needs a third choice has the wrong two.
- The screen behind a dialog is the real screen, dimmed — never a grey placeholder.
- Severity is carried by the icon plus the label, never by tinting the text.
- The phone's notice dialog (§9) is this dialog, with one rule of its own: it
  closes itself when the notice's 8 s cooldown ends, read or not, because the
  announcement does not wait for a tap.

## 19. The laptop shell

The laptop shows the **same features, composed differently** — not a bigger phone. One
window, one nav rail, one content area.

- Canvas **1440 × 900**, `color.bg.canvas`.
- **Nav rail**: 240 wide, full height, `color.bg.surface`, 1 px
  `color.border.subtle` on its right edge, padding 12. Items are 40 high (`radius.md`),
  16 inset, icon 20 + label `type.body`; the active item is marked by a 3 px `accent.brand`
  bar on the left edge alone, with no row fill. Sections: **Ride, Workouts, History,
  Devices, Settings**. The rail's bottom holds the **device strip** and the athlete name,
  above a 1 px divider. The strip lists every live peripheral in the order of §11's
  table — **type first, then the product**: `Trainer · Kickr`, `Power · Assioma`,
  `Heart rate · Garmin HRM` — each with a status dot (§9: colour plus word, never colour
  alone). A bare product name and a row of link-score circles is the one thing it must not
  be: the athlete cares whether his power meter is connected, not what the mesh thinks of
  it.
- **Content area**: x = 240 … 1440, padding 24, so the working column is 1176 wide.
  Screens with a single column centre it at 640 wide; screens with a graph use the full
  column. The 24 px is the page gutter of §4 (binding for every wide page, ISSUE-267):
  the content slot is its one owner, and the full-width chrome bars (header, footer,
  ride topbar, ride bottom bar) carry the same 24 px inline inset in their own box so
  their content lines up with the page.
- **Content footer**: every wide screen's single primary action sits in one footer bar
  at the window bottom edge — the shared `.sb-wide-action-bar` (surface fill, 1 px
  `color.border.subtle` top rule, 12 / 24 padding, 16 gap, one 200 × 44 primary at the
  right end on the gutter line). This is the operator decision of 2026-12-20 (ISSUE-249,
  ISSUE-258) and is the footer of Devices, Add device, Workouts (`Choose`, ISSUE-270) and
  Ready to ride (`GO`, ISSUE-271). Since issue 416 the footer may also carry **leading
  secondary / destructive actions in a fixed order before the one primary**: at most one
  `button-secondary` (200 × 44) and the destructive text action (`color.status.danger`,
  13/600, `min-block-size` 44, `.sb-wide-action-bar__footer-danger`), laid out left → right
  on the bar's 16 gap, right-aligned on the 24 px gutter with the primary last — L04 Summary
  `Delete…` · `Export` · `Done`, L11 Ride details `Delete…` · `Export` (no primary there;
  the header chevron is the way back). The footer stays **one bar, one component**: the
  `LaptopShell` footer takes the ordered list (`footerLeading` / `ScreenContext.
  setFooterAction`) and the screen never adds a second action row of its own. **History
  multi-select (issue 419)** uses the same contract: a checked row puts `Delete N…` (the
  `.sb-wide-action-bar__footer-danger` destructive text action) left and `Sync N` as the one
  primary right; with no selection the footer hides again (`label`, leading list empty). On
  the narrow composition the batch bar is the contract `BottomBarTwoAction` (`Delete N`
  secondary with a destructive label, `Sync N` primary, 56 px slots) shown in the tab bar's
  place while a selection is active. The narrow
  composition (under 1200 px) keeps the
  screen's own footer bar (`padding: 16 G`, a full-width primary) with the same anatomy
  as the wide bar (surface fill, 1 px `color.border.subtle` top rule) and **pins it to
  the bottom edge of the visible screen** (shared `.sb-compact-footer-bar`, ISSUE-438):
  the bar never scrolls out of view while the content scrolls behind it, its bottom edge
  stops at the gesture band (`--sb-inset-bottom`), and it keeps its place in the flow so
  the last content row still scrolls clear of it. It closes Ride complete (`Done` /
  `Back`), Ready to ride (`GO`), Sync (`Disconnect`) and the bottom-bar screens (Pair,
  Setup, Diagnostics, Ride); the phone tab bar sticks the same way. The Workouts screen is the
  one exception on the narrow composition (ISSUE-439): its `Choose` primary sits at the end of
  the selected workout's card — the opened detail block — not in a footer bar, so the compact
  screen is header → body only; the wide `L01` screen keeps `Choose` in the content footer
  above. *Recorded deviation:* the frozen
  `penpot/laptop-screens.md` "Bottom rule" (content footers 40 high, 48 px above the window
  bottom at the 1152 column), the L08 / DSN-01 frames (12 / 32) and the L01 / L02 frames
  (Choose in the detail panel, GO as the last body row) draw the old form; the L03 frame's
  32 px page margins also become 24 px.
- **Screen header**: 64 high inside the content area, page title in `type.title.screen` on the
  left, screen actions on the right (buttons 40 high, `radius.md`).
- **Phone screen header with a subtitle** (`cmp / screen-header-phone`, 2026-12-28, issue 495):
  one row of `back` · title block · trailing action. The title block
  (`.sb-screen-header-phone__titles`) is a column holding the title in 24/600
  (`type.title.screen`, line 30) and, `space.1` (4) below it, the subtitle in
  13/400/18 (`type.body.small`) in `color.text.secondary` — the same anatomy as the laptop
  `ScreenHeader`. The header keeps 48 (`space.7`) as its minimum and grows with its content:
  52 for a one-line title block (fits inside the 56 control height, so no visual growth at
  workout density), 70 for a two-line block. The subtitle starts on the title's left edge,
  **wraps** on `overflow-wrap: anywhere` and is **never** truncated (`white-space: nowrap`,
  `text-overflow` and `line-clamp` stay out) — a longer sentence makes the header taller
  (72 px header row inside a 16 px inset, 86 px with a trailing action), not clipped. A
  screen hands the subtitle to the component; the compact/medium page owns the gutter with
  `padding-block-start: space.4; padding-inline: grid-margin` on its own `__header` class.
  With no subtitle the header is the single-line form it always was.
- **Live ride is full screen** (2026-12-06): the rail disappears on L03 and L05 — the
  athlete is looking at a chart from two metres, and 216 px of navigation is 15 % of the
  canvas that carries no information during the effort. The ride becomes a 56-high screen header
  and a content area that spans 1440. Navigation is **locked** mid-ride: the only exits
  are the screen header chevron (700 ms hold) and leaving OS fullscreen. On the laptop the ride
  header carries the OS fullscreen toggle at its trailing end, inside the header surface
  (`cmp / ride-topbar` trailing slot): no fill at rest, `color.bg.subtle` while pressed, a 24 px
  inline-SVG expand/contract icon (`currentColor`, 1.5) in the 24 px glyph slot beside the exit
  control. The rail returns on L04, and every other screen keeps it.
  Inside the ride: a 360-wide column of numbers and the interval queue on the left, a
  984-wide chart at 424, an overview strip, a session strip, and an 88-high bottom bar
  (`Pause` the only brand fill). The notice keeps its reserved 56-high rail above the
  chart (§9) rather than becoming a third column: the band costs no plot width, and a
  mid-ride notice is written into it and clears itself after 8 s — no screen header chip and
  no toast.
- **Tables** (history, zones, devices, intervals) use `type.table` 13/400 with
  36-high rows, zebra every other row at `color.bg.subtle` at 40 %, and one
  1 px horizontal grid line. The header of every **wide** table — History,
  Devices, the Summary zone table and the Summary interval table — is a
  40-high band on `color.accent.brand` — the same blue as the ride-graph power
  trace (§10) — with its caption on
  `color.accent.on-brand` (`type.caption` 11/600 uppercase); the compact
  (phone) table keeps the neutral `color.text.secondary` caption header
  without a fill (operator decision 2026-12-21, ISSUE-260, #347).
- **The table block is a rounded card surface** (2026-12-30, operator request:
  the table edges align the edges of the other cards): the whole table block
  carries the card radius `radius.md` (8) — `radius.lg` (12) on the Summary
  column beside the ChartPanel — the card rim token on `color.bg.surface` and
  a clip so the accent band corners and the first/last row follow the radius
  (`ui/src/lib/tableSurface.css`, `.sb-table-surface`). The cells stay square
  (`radius.none`, §5) and the block stays `elevation.0` (§6): rounding the
  block changes neither. This is the recorded reading of §5/§6; the Penpot
  masters are not edited.
- **A column is one x-range, shared by its header and its cells** (2026-12-06, operator
  review of `L11`): numbers are right-aligned to the column's right edge and their header
  label is right-aligned to that same edge; text is left-aligned with its header on the
  same left edge. A header floating 40 px off its values makes the reader re-parse the
  table for every row, which is exactly what a table exists to avoid — and if the table
  is a list of five facts, it should have been a line of text instead.
- **Dialogs** keep §18 (scrim `opacity.scrim` 0.6 dark / 0.55 light, card 480 wide, two actions 216 × 40, gap 16) —
  centred, not bottom-anchored.
- Pointer affordance is allowed where the app uses gesture: hover on rows is
  `color.bg.subtle`, and a click target may be 36 high instead of 44 — but never
  smaller than 32.

## 20. Component library

The rule is one line: a pattern that exists as a component is used as an **instance**
of it, never as a local copy. A screen that draws its own stepper, status chip or screen header
is not a variation — it is a defect, filed against that screen in
[`penpot/open-fixes.md`](penpot/open-fixes.md) and fixed by placing the instance. A
change a screen genuinely needs is made in the master, so every screen receives it.

Colour, type and spacing come from §2 Colour roles, §3 Typography and §4 Spacing. A
component adds geometry and child layers, not a value outside those sections.

### Where components live, and the authoritative list

The design library is the Penpot `COMPONENTS` frame under the component path
`cmp`, with boards named `cmp / <component>` (`cmp / stepper`, `cmp / list-tile`,
…); the component asset in the library carries the bare name (`stepper`). The
library is the single source: a screen references a master and never redraws
it, and a change to a master is a change to every screen that places it. A
pattern that needs a variant gets the variant on the master; it is never
special-cased in one screen.

The authoritative list of components is the
[component-to-code contract](design-system/component-contract.md) (machine-readable
twin: [`design-system/component-contract.json`](design-system/component-contract.json)),
read from the Penpot file through the plugin API on 2026-12-16: **67 library
components** — 55 single masters plus 12 variant families holding 36 variant
boards, 91 master boards in total — with the proposed `codeName` and the
requirements each master serves. The code side is `ui/src/components/` (45
component modules on 2026-12-28). The sixteen-row table this section carried
until 2026-12-27 described the 2026-12-05 library and is superseded by the
contract; the component set of the contract and of the code are not yet
reconciled (open follow-up).

### Usage rules

1. **The stepper is one component, not a hand-built ± group.** The master is the
   `cmp / stepper` variant family in the contract (190 × 96); do not draw a `−`
   and a `+` around a text field and do not resize a placed instance by hand: a
   change to the control is a change to the master. The minus, value slot and
   plus are one group, centred in its column, and two steppers in one row share
   a baseline (§16).
2. **The mode switch appears exactly once per screen.** `cmp / segmented` has two
   options and one active segment, and that is the ERG/SIM mode switch. The
   active mode is never repeated as a chip in the screen header, a badge in the
   value row or a label in the device strip; a screen that seems to need a second
   mode indicator has the first one in the wrong place. (The contract also lists
   a three-option variant, `segmented-3` → `SegmentedControlThree`; whether it may
   appear outside the mode switch is an open follow-up.)
3. **A status is a dot or icon plus a word.** `chip-status`, the `status-label` in
   `list-tile` and the `dot` in `device-chip` are always paired with their label;
   colour alone is not a status (NFR-23). A dot without a word is a defect even
   when the colour is correct.
4. **Every stat carries its unit.** `stat-cell` has a `unit` layer for a reason:
   `42.5 km`, `218 W`, `142 bpm`. A value without a unit is not a stat and belongs
   in prose, not in a cell.
5. **A section heading is `type.title.section` 18/600** in `color.text.primary`,
   line box 24 (1.3334), tracking 0, sentence case as the catalogue writes it —
   never uppercased — and it wraps freely at 200 % text scaling. It is one
   component, `cmp / section-label` → `SectionLabel`, rendered as an `h2` naming
   the block beneath it: larger than the entry labels under it (card titles
   15/600, row labels 15/600 or 13/600) and never smaller than they are, and
   never the 24/600 screen title. It is a heading, not an overline: the 12/600
   uppercase `type.label` step belongs to captions, chips and the tab bar, never
   to the head of a section.
6. **Chips are not buttons.** `chip-status`, `interval-chip` and `device-chip`
   display state; they never take a tap, a hover or a primary fill. An action is
   `button-primary` or `button-secondary`, and a filter is neither.
7. **A Settings section is one section heading over its items.** One `SectionLabel`
   (`h2`, `type.title.section` 18/600 in `color.text.primary`, sentence case) heads
   a group of cards or `pref-row` rows; a card title is 15/600 as an `h3` — one step
   below the heading, never a second `SectionLabel` — and a card's value keeps its
   metric step (`type.metric.medium` 32/600 is a value, not an entry). The same
   heading heads a section on every other screen (Diagnostics, Error reports, Setup,
   Cluster, Devices, Pair, Home, the pre-ride check, Sync, Audit log, the finish
   summary, the workout chooser, the export flow and the dialogs' body sections): no
   screen draws its own section heading. A value that is edited in a dialog is a
   card; a single status line with one action is a `pref-row-phone` / `pref-row-wide`
   row and the row itself is the control (09 Settings, DSN-08 decision 1; #497).
8. **The busy ring is one class, not a per-screen twin.** `.sb-spinner`
   (`ui/src/lib/spinner.css`, issue 499) is the one ring for Pair (`Scan sources`
   row, device tile, sheet primary), the Sync destination line and the Cluster
   `NEARBY` scanning line (always on since issue 509: the core renews the look
   every `DISCOVERY_REFRESH_INTERVAL_MS = 5 s`, so the ring and the word stay
   until a peer appears); the screen's slot class (`sb-screen-pair__spinner`,
   `sb-screen-sync__spinner`) only positions and gates it. The ring lives under
   `ui/src/lib/` (like `button.ts`, `switch.ts`, `prefRow.ts`) because the
   component-coverage gate admits only Penpot contract codeNames under
   `ui/src/components/`; the master `cmp / spinner` is an open item while Penpot
   is off (`penpot/master-gaps.md`).

A new pattern that has no component is added to `COMPONENTS` first and recorded
in the component contract; no screen introduces the first copy.

**Checkbox (issue 419).** There is no Penpot `cmp / checkbox` master and Penpot is
off since 2026-12-20, so the pattern is recorded here: a native
`<input type="checkbox">` is the control (role, keyboard, focus ring stay the
browser's; the focus ring is the base `:focus-visible` pair `2px solid
color.focus.ring` + 2 px offset). It is a **44 × 44 hit** at every density
(NFR-63 floor; History's leading column cell is 48 px wide with the 44 px hit
centred, the compact row keeps its 72 px height beside the 314 px text column).
Its visible box is **20 × 20**, drawn by the input's own pseudo-elements:
1 px `color.border.strong` on `color.bg.surface` with `radius.sm`; checked —
and indeterminate (the `Select all` header on a partial selection, drawn with
`–`) — fills `color.accent.brand` with the mark in `color.accent.on-brand`.
The History checkbox lives in the screen stylesheet
(`.sb-screen-history__check-input`, `ui/src/screens/History.css`) as a
hand-built pattern like the `Also delete in Intervals.icu` row of issue 417;
the master becomes `cmp / checkbox` when Penpot returns. A selected row is
`color.bg.subtle` with `data-checked="true"`; focus stays its own 1 px
`color.accent.brand` rim — focus is never selection.

## 21. The ride chart draws samples, not curves

The ride chart is the one place in this product where the shape of the data *is* the
information, so it obeys arithmetic rather than taste.

- **The whole workout is on screen, always** (2026-12-06, operator decision). One chart,
  the entire session from 0:00 to the end, from the first pedal stroke to the last —
  never a moving window, never a zoom level to discover, never a second chart showing
  what the first one hid. At 50 minutes the 904 px plot gives 3.3 s per column; at 190
  minutes it gives 12.6 s per column and the layout does not change, because the width of
  the plot is fixed by the canvas, not by the length of the ride.
- **Each column is drawn from its minimum to its maximum sample.** That is what makes a
  whole ride readable at once: the shape of the session stays legible and a 5-second
  sprint still reaches its true height as a one-pixel needle, instead of being averaged
  into a shrug.
- **Raw means raw.** One vertex per sample, no spline, no bezier, no 3 s average on the
  trace. A 3 s average on a 5 s surge turns 600 W into ~450 W and rounds the shoulders
  off — two lies at once. Smoothing belongs to the readout (3 s by default, 0/1/3/5/10 s
  selectable), never to the geometry.
- **Compression keeps extremes.** Any view that must fit more samples than pixels draws
  min **and** max per column. Averaging a 12 W spike with a 5 W neighbour reads 8.5 W and
  the spike is gone across a thousand samples.
- **A dropout is stale, not instantly a gap.** Up to 2 s the trace stays solid. Past
  2 s the trace continues **dashed (4-4)** at the last value, horizontally, for at
  most **10 s**; when a new value arrives within those 10 s the gap is closed by a
  **dashed straight connector** from the last measurement to the new one. After 10 s
  without data the line simply ends — no value is held, nothing is interpolated into
  the solid trace. A skipped block (`Next`) is a gap: the trace breaks and no
  connector bridges it. (This replaces the 2026-12-06 rule "a dropout is a gap … no
  interpolation, no hold-last-value", on the operator decision of 2026-12-21,
  ISSUE-274.) Fresh samples of one channel never punch holes into the other: at a
  foreign sample's time the trace is interpolated linearly between its own two
  neighbours — the same straight line the plot draws anyway, without a null.
- **One clock for the whole chart.** All chart elements — trace, playhead, zone
  band, overview cursor and axis window — share one clock: the plan clock on a
  planned ride, the ride clock on a free ride. Every sample carries its plan-clock
  time (`planTMs`) from the core; a skipped block (`Next`) shifts the plan clock of
  every later sample, so trace, playhead, band and overview move together and the
  jump draws as a gap.
- **One plot, two axes** (2026-12-06, operator decision after two wrong turns): power and
  heart rate are drawn **in the same rectangle** — power on the **left** axis (0 → max
  (1.25 × interval peak, 400) rounded to 50 — the peak of the visible samples; the read
  DTO carries no interval peak), heart rate on the **right** axis (60–200
  bpm) with its own 72 px gutter. The HR line overlays the power area; there is no
  second lane under the zero line (it read as negative heart rate) and no second set of
  gridlines (they imply a second scale the eye then has to disentangle).
- **Every horizontal gridline carries its number** on the axis it belongs to, and every
  number sits on a gridline. A grid without labels is decoration.
- **Two layers, two voices.** The chart carries two kinds of information and they must
  not look alike: the **workout** is the plan — block tints at ~34 % and a **dashed 1.5 px
  target line at 45 %** — and the **time data** is what the athlete produced — solid 2 px
  power and 1.5 px heart rate at full strength. Anything prescribed is quiet; anything
  measured is loud. A white 2 px plan line at 55 % competes with the trace and the reader
  stops knowing which line is his ride.
- **Zone colour marks time, not height.** The plan is drawn as **one filled column per
  block**, from the 0 W baseline up to that block's target, in the block's zone colour at
  ~40 % — the shape of the workout and its intensity zones in one object, exactly as a
  Zwift-style profile reads. Horizontal bands by watt range are wrong here: they colour
  the axis, not the session. Blocks not yet ridden drop to ~22 %.
- **The cursor does not repeat the number, but it marks where it sits.** A 2 px
  vertical line marks *now* and carries **no value pill**. On the live planned graph
  two round markers (8 px, series colour, 2 px `surface` ring) sit on that line at
  the current power on the left axis and the current heart rate on the right axis;
  while that source is stale the marker is **hollow** (`surface` fill, series-colour
  ring). A missing value hides its marker; a graph without a line (out of range, the
  finished ride's detail graph) carries none. The 64 px metric slot stays the primary
  reading of the number. (This replaces the 2026-12-06 rule "no value pill and no
  dot", on the operator decision of 2026-12-21, ISSUE-275.)
- **Labels never overlap.** Interval boundaries are labelled on the x axis; where two
  labels would come within 48 px, the earlier one is dropped and the **next active**
  boundary is labelled instead, so the athlete always sees where he is going next.
- **The trace never lies flat.** ERG control holds a target, it does not erase the athlete:
  real power wobbles **±8–15 W around the target**, crossing the line back and forth,
  rarely sitting on it, with a slow drift on top. A dead-straight or hair-thin trace means
  the data is simulated, and a designer who draws one teaches the reviewer to distrust
  every other number on the screen. The wobble is tightest in a Sweet Spot block and a
  little wider at warm-up and cool-down targets.
- **The target follows the plan.** A **stepped line** at each block's target power (2 px,
  `text.primary` at 55 %), never one flat line across the ride — a flat line silently
  asserts that every block has the same target, which no real workout does. It sits above
  the block fills and below the actual trace, so the athlete reads target against actual
  at a glance.
- **Numbers do not jitter.** Tabular figures, fixed-width slots, the unit in its own
  slot. No odometer, no colour flash per sample.
- **Series colours are identity, zones are context.** Power `series.power`, target
  `series.target` dashed, HR `series.hr`; zone colour appears only as a chip, a row edge
  or the band fill — never as the colour of a trace. The power trace draws the accent
  blue of the wide table header band (§10, §14): one blue for both.
- **No legend.** Lanes are labelled in place (`POWER`, `HEART RATE`), the target band is
  labelled once at its right end, and hover names every series and value at that x.

The reasoning and its sources (TrainerRoad's smoothing applies to the number and not the
graph, intervals.icu's "as is" view, SYSTM's band, Zwift's decorative profile) are recorded
in `docs/penpot/laptop-ride-brief.md`.

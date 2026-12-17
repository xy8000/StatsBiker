# `ui/` — the web UI

Plain TypeScript and native Web Components, no framework (Q3 = a); `uplot` is
the only runtime dependency (Q4 = a). Not a crate: no Cargo manifest, no
vocabulary from the core except the DTOs in `sb-ipc`, reached through Tauri
commands.

## Toolchain

Vite builds `dist/` and Vitest runs the colocated DOM tests in happy-dom
(Q23 = a); `tsc --noEmit` is the type gate. Node >= 22.12 (CI uses Node 24).

```sh
cd ui
npm ci              # install from package-lock.json
npm run check       # tsc --noEmit (strict, DOM lib, no framework)
npm test            # Vitest + happy-dom, src/**/*.test.ts + tests/**/*.test.ts
npm run build       # type check + vite build -> dist/index.html + hashed assets
npm run dev         # Vite dev server
```

`dist/` is ignored by git and is rebuilt, never committed. The shell loads it
through `frontendDist` in `apps/laptop/src-tauri/tauri.conf.json`. CI runs the
same four commands in the `ui` job.

## Rules that hold from the first commit

* no import of `@tauri-apps/api` outside `src/ipc.ts`, so every command call is
  in one file with the DTO types next to it;
* no arithmetic on watts, durations or percentages that the core already
  decides — the 20 % pause step and the 5 s lead-in arrive as values (ADR-0006);
* no dependency direction towards the core beyond `sb-ipc`: the UI cannot make
  an adapter reachable, because it cannot name one;
* every style value is a token from `src/theme/` — `scripts/check-token-usage.py`
  rejects colour literals and unknown `var(--…)` names anywhere under `src/`;
* DOM tests live beside the module as `src/**/*.test.ts`; fixtures live in
  `ui/tests/fixtures/` (outside `src/`, so the token lint never scans them);
* no framework, no shadow DOM, light DOM only.

## Theme contract — `src/theme/base.css` (UI-02)

Three stylesheets load in this order in `src/main.ts`:

| File | Source | Carries |
|---|---|---|
| `theme/tokens.generated.css` | `docs/design-system/tokens.json` (never hand-edited) | colour, spacing, radii, type sizes, zones per theme |
| `theme/semantic.css` | hand-written | theme-scoped additions, action emphasis, elevation, motion, the two densities |
| `theme/base.css` | hand-written | reset, NFR-63 layout grid, focus ring, reduced motion |

`base.css` is held to three rules by `ui/tests/base-theme.test.ts` (the token
lint covers the rest: no literals, every `var()` resolves):

1. **only two width media queries** — `@media (min-width: 600px)` and
   `@media (min-width: 1200px)`. The only other `@media` block in the file is
   the `prefers-reduced-motion: reduce` rule of style-guide §11 rule 4.
2. **no fixed page width** — no `width` / `min-width` / `max-width` in px on a
   page container; the grid is fluid and the column count, not the element,
   changes at a breakpoint.
3. **no `font-size` literal** — every size is `var(--type-*)`.

### Breakpoints and grid (NFR-63)

| Breakpoint | Viewport | Columns | Gutter | Margin | Content @ reference | Column width |
|---|---|---:|---:|---:|---:|---:|
| Compact | `< 600 px` | 4 | 16 px | 16 px | 358 @ 390 | 77.5 |
| Medium | `600–1199 px` | 8 | 24 px | 24 px | 720 @ 768 | 69 |
| Wide | `≥ 1200 px` | 12 | 24 px | 24 px | 1392 @ 1440 | 94 |

Column width is always `(content − (columns − 1) × gutter) / columns`, never a
typed number; the test evaluates the cascade at 390 / 768 / 1440 and at the
599 / 600 / 1199 / 1200 edges. A 240 px nav rail or a 32 px ride inset reduces
the content column inside the grid (74 px columns at 1440 with the rail, as
`docs/penpot/responsive.md` §1 states); the page grid itself stays one system.

The grid is driven by four custom properties defined in `base.css` next to the
media queries that change them (`scripts/check-token-usage.py` resolves
`var()` against these as layout properties — they are not design tokens, but
literals are still banned in `base.css`):

| Property | Compact | Medium | Wide | Use |
|---|---:|---:|---:|---|
| `--grid-columns` | 4 | 8 | 12 | `grid-template-columns: repeat(var(--grid-columns), minmax(0, 1fr))` |
| `--grid-gutter` | `var(--space-4)` (16) | `var(--space-5)` (24) | `var(--space-5)` (24) | `column-gap` / `row-gap` |
| `--grid-margin` | `var(--space-4)` (16) | `var(--space-5)` (24) | `var(--space-5)` (24) | `padding-inline` of `.sb-grid` |
| `--grid-margin-tv` | `calc(var(--space-7) * 2)` (96) | — | — | reserved for the 1920 px TV surface (CAP-09, v0.6); no media query applies it |

`.sb-grid` is the page-level grid container; a child spans whole columns with
`grid-column: span N` (half span 2 / 4 / 6, full span 4 / 8 / 12).

### Focus, motion, densities

* **Focus** — `:focus-visible` draws a 2 px stroke in `var(--color-focus-ring)`
  with a 2 px offset outside the control's own box; the control is never
  resized, moved or re-filled (`docs/penpot/focus.md` R1–R2).
* **Motion** — under `prefers-reduced-motion: reduce` every
  `animation-duration` / `transition-duration` becomes `var(--motion-instant)`;
  a surface opts into the single allowed exception (a pure opacity fade at
  `var(--motion-fast)`) with the `.sb-motion-fade` class (style-guide §11
  rule 4).
* **Densities** — `semantic.css` carries both sets; `:root` defaults to the
  workout set, so a screen with no `data-density` attribute still resolves
  every density token. Control heights follow NFR-63: 56 px touch
  (`data-density="workout"`), 40 px pointer (`data-density="analysis"`), with a
  44 px `--density-target-min` floor in analysis and 56 px in workout.

## Component base, copy and transport (UI-03)

### `src/lib/element.ts` — `SbElement`

Every component in `src/components/` extends `SbElement` (light DOM, no shadow
root). The custom element itself is the component root and carries the class
`.sb-<component-kebab>`; there is no wrapper element.

| Concern | Contract |
|---|---|
| Attribute/property reflection | `static observedAttributes` lists the attributes; `static booleanAttributes` lists the presence-means-true ones (`disabled`). An attribute assignment writes the camelCase property (`data-count` → `dataCount`); a property setter reflects back via `reflectString` / `reflectBoolean` and **early-returns when the value is unchanged** (that keeps the round trip finite). |
| Rendering | `render()` is the only DOM writer. `requestRender()` coalesces any number of prop/attribute changes in one tick into a single `render()` on the next microtask; `connectedCallback` schedules one too. |
| Props | `applyProps({ label, disabled, … })` assigns through the typed property setters (so attributes reflect) and lands in the same one batched render. `undefined` values are skipped. |
| Events | `emit(name, detail)` dispatches a bubbling `CustomEvent`. User actions are `sb-action` with `{ name }` in `detail`; components never call `ipc.ts` — screens own state. |

### `src/copy/strings.ts` — the one catalogue

One English catalogue for the client (PLT-19, NFR-57), grouped by component and
screen (`components.*`, `screens.*`, `common.*`). `t("screens.home.startWorkout")`
resolves a dotted key and throws on an unknown key or a group path. No
component or screen carries literal copy; a component's default copy (for
example `components.buttonPrimary.label`, the master sample `Save`) also comes
from here. `ui/tests/fixtures/` fixtures import the catalogue the same way.

### `src/lib/format.ts` — formatting only

`formatDuration` (`mm:ss`, `h:mm:ss` from one hour on), `formatWatts`
(`218 W`), `formatKj` (`512 kJ`) and `formatPercent` (`100 %`) turn numbers
from DTOs into text; they never compute domain values (ADR-0006) and never use
a locale formatter — plain digits, identical under every OS locale. Null or
non-finite input renders `N.A.` from the catalogue.

### `src/ipc.ts` — the transport seam

`Transport` is one command call: `(command, args?) => Promise<unknown>`.
`setTransport(transport | null)` installs a transport for tests and the dev
fixture backend; `null` restores the default, the Tauri bridge. Every wrapper
(`capabilities()`, `pairTrainer(timeoutMs)`) goes through the single `invoke()`
path, and the default transport is **the only place in the UI that reads the
Tauri global** (`ui/src/ipc.test.ts` holds that count at one). Any rejection
leaves as `ErrorDto` (`message`, `retryable`).

### First contract component — `ButtonPrimary`

`src/components/ButtonPrimary.ts` + `ButtonPrimary.css` implements
`cmp / button-primary` (variant scope `default`, master 200 × 40, label
13/600): `label`, `disabled` and `action` props; host `role="button"` with
`tabindex`/`aria-disabled`; click, Enter and Space emit one bubbling
`sb-action` `{ name: action }` (default `primary`), a disabled button emits
nothing. Action emphasis comes only from `--action-primary-*` (disabled from
`--action-disabled-*`), height from `--density-control-height`; the CSS carries
no literal colour, size or duration.

## Chrome and action components (UI-04)

Five more contract components, one `src/components/<CodeName>.ts` + `.css` +
`.test.ts` each. All are light DOM (no shadow root), all props come from the
typed setters of `SbElement`, all copy from `src/copy/strings.ts`, and every
size and colour resolves from a token.

| Component | Master | Role |
|---|---|---|
| `ButtonSecondary` | `cmp / button-secondary` 200 × 40 | the alternative in a two-action group (`--action-secondary-*`) |
| `MenuButton` | `cmp / menu` 44 × 44 | the three-dot overflow affordance of a screen header |
| `ScreenHeader` | `cmp / screen-header` 1152 × 64 | laptop header: back, title + subtitle, menu slot |
| `ScreenHeaderPhone` | `cmp / screen-header-phone` 358 × 48 | phone header: back, title, subtitle, action slot |
| `FocusRing` | `cmp / focus-ring` 206 × 46 | keyboard/remote focus ring overlay (NFR-23) |

### Shared chrome helpers (`src/lib/`)

* `lib/button.ts` (`SbButton`) + `lib/button.css` — the one button behaviour
  and box behind `ButtonPrimary` and `ButtonSecondary`. A variant supplies its
  class name (`sb-button-<variant>`), its catalogue key for the master sample
  label and its default action name (`primary` / `secondary`); `render()` adds
  the shared `.sb-button` class and the variant class, so the host always
  carries both. Each variant stylesheet sets emphasis only: the enabled state
  from `--action-<variant>-*`, the disabled state from `--action-disabled-*`
  (style-guide §8). `ButtonPrimary`'s own file is now just those three fields.
* `lib/iconButton.ts` + `lib/iconButton.css` — `createIconButton(...)` returns
  a native `<button type="button">` (tabbable and keyboard-activatable by the
  browser; `aria-label` is the accessible name, the glyph span is
  `aria-hidden`). Both headers use it for their back chevron and action slot,
  so the NFR-63 sizing lives once: `--density-target-min` square (44 px
  analysis, 56 px workout).

### `ButtonSecondary`

Same props and events as `ButtonPrimary` (`label`, `disabled`, `action`;
`role="button"`, `tabindex`/`aria-disabled`; click, Enter, Space emit one
bubbling `sb-action`; disabled stays silent). Default label is the master
sample `Cancel`, default action name `secondary`. Its CSS touches only
`--action-secondary-*` and `--action-disabled-*` — never `--action-primary-*`:
position is layout, emphasis is theme (style-guide §8 rule 1).

### `MenuButton`

`cmp / menu` has no text layer, so the accessible name is the label:
`label` prop (default the catalogue's `More actions`) becomes `aria-label`,
`action` prop (default `menu`) the `sb-action` name. The host is
`role="button"` with `tabindex="0"` and holds exactly three
`.sb-menu-button__dot` spans (dot-1 … dot-3); the dots are `space-1` circles
in `currentColor` over `--color-text-secondary`, no fill or stroke of its own.
The box is `max(--density-control-height, --density-target-min)` square — 44 px
in analysis density (the master), 56 px in workout density. The contract has
the default state only: there is no disabled prop.

### `ScreenHeader` and `ScreenHeaderPhone`

The "slots" of the plan card are the masters' anatomy regions, filled from
props — a screen never projects light-DOM children into a header, because
`render()` owns the host's children. Both headers build their skeleton once
and then toggle `hidden` on the slots, so the child order is fixed (NFR-30)
and nothing is re-created on a prop change:

| Slot | `ScreenHeader` (laptop) | `ScreenHeaderPhone` |
|---|---|---|
| back | `back` boolean attribute → native `<button>`, aria-label `Back`, emits `sb-action` `{ name: "back" }`; default hidden | same |
| title | `title` prop, falls back to the master sample `Title` (`h1`) | `title` prop, falls back to the master sample `Devices` (`h1`) |
| subtitle | `subtitle` prop; empty → line hidden (the contract records it hidden on most frames, so there is no fallback) | same (ships hidden in the master) |
| trailing | the **nested `cmp / menu` master**: `<sb-menu-button>` in the menu slot; its `sb-action` `{ name: "menu" }` bubbles through the header | `action-label` turns the action button on and names it; `action-glyph` is its icon (default `⚙`), `action-name` the `sb-action` name (default `action`). Empty `action-label` → hidden. A text action (the summary's `Quit`) passes the word as the glyph. |

`ScreenHeader` carries the contract's four tokens: `--color-bg-surface` fill,
a 1 px `--color-border-subtle` bottom border, `--color-text-primary` title,
`--color-text-secondary` subtitle. `ScreenHeaderPhone` has no surface or
stroke — the contract names only `color.text.primary` and
`color.text.secondary`, so it sits on the canvas. Type follows style-guide §3:
title `--type-title-screen` 24/600 (line height 30 = 1.25), subtitle
`--type-body-small` 13/400/18. Heights are the master's: `--space-8` (64) on
the laptop, `--space-7` (48) on the phone; in workout density the header grows
to its 56 px controls rather than shrinking a target under the 44 px NFR-63
floor (recorded in `ScreenHeaderPhone.css`).

Both stylesheets carry an explicit `[hidden] { display: none }` rule: the
author `display` rules would otherwise beat the user-agent default for the
`hidden` attribute.

### `FocusRing`

The master is `docs/penpot/focus.md`'s overlay (NFR-23): 2 px stroke in
`--color-focus-ring`, 2 px outside the box, corner radius following the
control's own radius. The master has zero token bindings because its stroke is
a raw hex; the code resolves it from the token. `FocusRing` is that overlay
as an element: absolutely positioned, `pointer-events: none`, `aria-hidden`,
no `tabindex`, no role, no event of its own. `visible` (boolean attribute)
shows it — the CSS hides it while absent — and `radius` (`none` | `sm` | `md` |
`lg` | `pill`, default `md`) maps to the target control's `--radius-*` token.
The 2 px / 2 px pair is the same declaration as `:focus-visible` in
`theme/base.css` (the geometry is fixed by focus.md R2; the token lint exempts
an `outline` declaration that carries the token); the `+3` radius arithmetic
of R4 falls out of CSS, because `outline` follows `border-radius`.

### Stylesheet test helpers — `ui/tests/css-contract.ts`

The component tests read their stylesheets from disk (Vitest stubs plain CSS
imports) and share four assertions: `colourLiterals` (no `#hex` / `rgb()` /
`hsl()`), `varRefs` / `unresolvedVars` (every `var(--…)` exists in
`tokens.generated.css` + `semantic.css` + the `base.css` layout properties),
`readCss` (path relative to `ui/`) and `stripComments`. Fixtures for the
components live in `ui/tests/fixtures/`; their copy comes from `t()`.

## Bars, rows and chips (UI-05)

Seven more contract components, one `src/components/<CodeName>.ts` + `.css` +
`.test.ts` each, all light DOM and all rendered from props into fixed regions
that `render()` owns (the children are built once and then only toggled with
`hidden`, so the order of NFR-30 holds and nothing is re-created).

| Component | Master | Role |
|---|---|---|
| `BottomBarTwoAction` | `cmp / bottom-bar-2` 390 × 88 | phone bar, two slots in fixed order: `slot-secondary`, `slot-primary` |
| `BottomBarThreeAction` | `cmp / bottom-bar-3` 390 × 88 | phone bar, three slots: `slot-prev`, `slot-primary`, `slot-next` |
| `SectionLabel` | `cmp / section-label` 464 × 20 | the 12/600 uppercase overline that names the block below it |
| `ListTile` | `cmp / list-tile` 358 × 72 | row with dot, title, meta and a trailing status word |
| `DeviceChip` | `cmp / device-chip` 96 × 20 | one live peripheral: status dot + label |
| `StatusChip` | `cmp / chip-status` 120 × 24 | compact state word: `Synced`, `Pending`, `Ready` |
| `EmptyState` | `cmp / empty-state` 358 × 180 | icon, title, body and one optional action |

### Shared bar base — `lib/bottomBar.ts` + `lib/bottomBar.css`

`SbBottomBar` holds the one slot behaviour behind both masters. A variant
supplies its class name and its slot specs (`attr`, master slot name, emphasis
role, catalogue key, default action name); the base builds one native
`<button type="button">` per slot, in the master's order, once. Props per slot
are `<attr>-label` and `<attr>-action`:

* an **unset label** falls back to the master's sample from the catalogue
  (`Back` / `Finish`; `Back` / `Start` / `Next`);
* a label set to **`""` hides the slot** — the frames hide `slot-prev` on
  every bar-3 copy (LIVE-12: the phone bar has no back control);
* the sb-action **name defaults to the slot's own name** (`secondary`,
  `primary`; `prev`, `next`) and a screen overrides it (`back`, `go`,
  `pause`, `next` …). One click emits one bubbling `sb-action` with
  `{ name }`; the slots are native buttons, so the browser provides the
  keyboard activation and the label is the accessible name.

The shared CSS carries the surface strip (1 px `--color-border-subtle` top
rule, 16 px inset, 56 px `--density-control-height` slots), the 18/600 label
(`--type-title-section`; responsive.md §8: the bar ramp by control height),
the NFR-63 hit-target pseudo-element and the emphasis — primary from
`--action-primary-*`, every other slot from `--action-secondary-*`
(style-guide §8). Each variant's own CSS adds the slot layout only:
`BottomBarTwoAction` anchors the drawn pair `132 | 26 | 200` to the right edge
(`flex: 1 1 auto` + `max-inline-size: 132px`, `gap: 26px`, `flex: 0 0 200px`),
`BottomBarThreeAction` gives all three slots `flex: 1 1 0` with an 8 px gap —
114 each at 390, reproducing the master. The widths are constants, so a label
change moves nothing.

### Drawn geometry without a token step

Every colour, type size, radius and motion value resolves from a token. Four
master-drawn constants have no token step and are written as literals with a
comment naming the master, the same way `FocusRing` repeats focus.md's 2 px
ring pair: the **6 px** status dot (`ListTile`, `DeviceChip`, `StatusChip`),
the bar's **132 / 26 / 200** (`BottomBarTwoAction`), the **120 px** chip pill
minimum (`StatusChip`) and the **180 px** empty-state block (`EmptyState`).
Everything else is `var(--…)` or a `calc()` of the space scale (e.g. the 72 px
tile is `space-8 + space-2`, the 20 px chip height `space-4 + space-1`).

### `SectionLabel`

One `<h2>` overline with the `label` prop (default the master sample
`Preferences`). Style-guide §20 rule 5 fixes the style: `--type-label` 12/600,
line height 16, +2 % tracking, `text-transform: uppercase` — the DOM text
stays the sentence-case catalogue string. The host is the heading for the
block below it; the screen's `h1` is its header title. Fluid width, no fixed
page width (NFR-63).

### `ListTile`

Regions in fixed order: `.sb-list-tile__dot` (6 px, `--color-status-success`,
`aria-hidden`), `.sb-list-tile__title`, `.sb-list-tile__meta`,
`.sb-list-tile__status`, laid out in a three-column grid whose first row is the
title's line box — the dot is centred on that row, i.e. the title's cap
centre (component-inventory 2026-12-12). Props `title` (master layer `name`),
`meta`, `status` (master layer `status-label`) default to the catalogue
samples; `meta` or `status` set to `""` hides that region, and hiding `status`
hides the dot with it (a status is a dot plus a word). The `action` prop
decides the interaction: set, the row is a button (`role="button"`,
`tabindex="0"`, pointer cursor + the `--color-bg-subtle` hover of style-guide
§19, and click, Enter and Space each emit one bubbling `sb-action`
`{ name: action }`); unset, it is an inert row with no role, no tabindex and
no event.

### `DeviceChip` and `StatusChip`

Both are display-only — no role, no tabindex, no click, no hover (style-guide
§20 rule 6: chips are not buttons) — and each renders a 6 px `aria-hidden` dot
followed by its label (`label` prop, catalogue sample default: `Kickr` /
`Synced`).

* `DeviceChip`: the dot is `--color-status-success` and the 12/400 label
  `--color-text-secondary`; no fill or stroke of its own, `min-inline-size`
  96 so a `role · product` label grows instead of clipping.
* `StatusChip`: a `--radius-pill` pill in `--color-bg-raised` with the 12/600
  label in `--color-text-secondary` at x 22 (12 px inset + 6 px dot + 4 px
  gap). The contract binds only those two colours, so the dot is
  `currentColor` — the state word carries the meaning and `SyncStateChip` is
  the state-coloured family. The 120 px master width is a minimum: a short
  word keeps the stretched pill the contract notes, a longer one grows and an
  overlong one ends in an ellipsis.

### `EmptyState`

Regions in fixed order: the 24 px circle-and-slash `<svg>` (`aria-hidden`,
`stroke="currentColor"`, colour from `--color-text-secondary`), an `<h2>`
title (15/600, `--color-text-primary`), a `<p>` body (13/400,
`--color-text-secondary`) and the optional action. `title` and `body` default
to the catalogue samples; `body` set to `""` hides the line without leaving a
hole. The action is a native `<button type="button">` in
`--color-accent-brand` at 13/600, sized to `--density-target-min`, and it is
hidden until `action-label` is set (the master ships the action hidden):
one click emits one bubbling `sb-action` with `{ name: actionName }`
(`action-name`, default `action`). The block is 358 wide fluid, at least the
master's 180 high, with the 48 px top inset (`--space-7`) kept.

### Catalogue additions — `src/copy/strings.ts`

`components.bottomBarTwoAction`, `components.bottomBarThreeAction`,
`components.sectionLabel`, `components.listTile`, `components.deviceChip`,
`components.statusChip` and `components.emptyState` carry the masters'
samples. `emptyState.actionLabel` (`Clear filter`) is the sample a screen
passes when it draws the optional action — not a fallback, because the slot
ships hidden. Fixtures live in `ui/tests/fixtures/{bottom-bar-two-action,
bottom-bar-three-action,section-label,list-tile,device-chip,status-chip,
empty-state}.ts` and import their copy through `t()`.

## App shell, routes and the fixture harness (UI-06)

`src/app.ts` defines `<sb-app-shell>` — the in-memory router, the screen
registry and the render loop (PLT-15, NFR-09, NFR-31). There is no URL
routing; the screen modules live under `src/screens/` and the only query the
shell reads is the dev harness below.

### Route table and screen registry

| Route | Screen module | Screen element | Back | Placeholder until |
|---|---|---|---|---|
| `home` | `src/screens/Home.ts` | `<sb-screen-home>` | — (root) | **UI-07 (`01 Home`) — landed** |
| `choose` | `src/screens/ChooseWorkout.ts` | `<sb-screen-choose-workout>` | `home` | UI-09 (`02 Choose workout`) |
| `preRide` | `src/screens/PreRideCheck.ts` | `<sb-screen-pre-ride-check>` | `choose` | UI-10 (`03 Pre-ride check`) |
| `workout` | `src/screens/Workout.ts` | `<sb-screen-workout>` | `preRide` | UI-11…UI-14 (`04 Workout`) |
| `summary` | `src/screens/Summary.ts` | `<sb-screen-summary>` | `home` | UI-15/UI-16 (`05 Summary`) |

`ROUTE_TABLE` holds the flow order with each route's back edge; `SCREENS`
maps every route to its screen module. A **screen module** exports three
functions (plan §2.4): `mount(root, ctx)`, `update(dto)` and `unmount()`.
The shell hands `mount` its own `.sb-app-shell__screen` host and a
`ScreenContext` (`{ route, navigate }`), calls `unmount()` before mounting
the next route, and calls `update(dto)` with the DTO it delivers itself — on
`workout` that is the polled `SessionStateDto`. Screens own their state,
call the `src/ipc.ts` wrappers themselves and never touch the Tauri global.

Until a screen card lands, the five modules are placeholders built from one
shared factory (`src/screens/placeholder.ts` + `placeholder.css`): the
contract `ScreenHeaderPhone` (title, plus the back control on routes with a
parent) over the one `ButtonPrimary` that walks to the next route of the flow
`home → choose → preRide → workout → summary → home`. Each card replaces its
module's body with the real surface.

### Routing convention

* an `sb-action` bubbling from a screen whose detail carries `route` (a
  `<RouteName>`) navigates there;
* an `sb-action` named `back` follows the route table's back edge (the
  headers' back button emits exactly that, so every screen gets back for
  free);
* a screen may also call `ctx.navigate(route)` for flow logic it owns
  (e.g. after an async end-of-ride step).

Components never navigate: they emit `sb-action { name }` and the screen,
which owns the flow, decides. Navigating to the current route is a no-op.

### The 100 ms `session_state` poll (NFR-09)

While the `workout` route is mounted and the session runs, the shell calls
`sessionState()` (`src/ipc.ts`, command `session_state`) immediately on
entering the route and then every `POLL_INTERVAL_MS` (100 ms), handing each
`SessionStateDto` to the workout screen's `update(dto)`. The poll stops when
the route is left, when the session state is no longer `running`, when a
poll fails (the failure becomes the shell's error state) and when the shell
disconnects. No other route polls: everything else fetches on mount.

### `data-theme` and `data-density`

The shell mirrors its `theme` (`dark` default, `light` supported) and
`density` (`workout` default — the compact/medium density; `analysis` for the
wide laptop composition of UI-18) on `<html>` as `data-theme` /
`data-density`, where `semantic.css` and `base.css` bind them. On disconnect
the previous document values are restored.

### Fixture transport and the `?route=&fixture=` dev harness

`src/fixtures/transport.ts` builds a `Transport` that answers every wrapper
of `src/ipc.ts` from the JSON fixtures in `ui/tests/fixtures/*.json`
(`capabilities.json`, `paired.json`, `session-state.json`) and hands out a
fresh copy per call. A command without a fixture rejects with an `ErrorDto`.
It is **never** the default transport: the shell installs it only when a
`fixture` set is named on the shell element, which `main.ts` fills from the
query, and `setTransport(null)` restores the Tauri bridge when the shell
disconnects. A build of the desktop app has no query, so it always runs on
the bridge.

```txt
npm run dev                                   # then open:
http://localhost:5173/?route=home&fixture=default
http://localhost:5173/?route=workout&fixture=default

npm run build && npx vite preview --port 4173 # the built dist, same query
```

| Parameter | Values | Meaning |
|---|---|---|
| `route` | `home`, `choose`, `preRide`, `workout`, `summary` | start route (default `home`) |
| `fixture` | a set name from `FIXTURE_SETS` (`default`) | answer ipc from the fixtures for this mount |

An unknown route or fixture shows the error state with the diagnostic in its
body. `parseHarness(search)` reads the query; the shell's `route` and
`fixture` attributes are the seam tests use.

### The error state

The boot probe is `capabilities()`. When no bridge answers — no
`window.__TAURI__` and no fixture selected — the shell renders the contract
`EmptyState` (`app.error.title` / `app.error.body`) with a `Retry` action
(`app.error.retry`) that re-runs the boot; it never throws or leaves an
unhandled rejection. The same state reports an unknown fixture or route and a
failed `session_state` poll.

### Catalogue additions — `src/copy/strings.ts`

`app.error.{title, body, retry}` for the error state and the screen titles
`screens.home.title`, `screens.workout.title`, `screens.summary.title`
(`Ride complete`), `screens.chooseWorkout.choose` used by the placeholders.

## Browser harness — `e2e/` (PW-01)

The Playwright harness (Q24 = Playwright mandatory, Chromium only) runs over
the **built** `dist/` served by `vite preview` on the fixed local port 4173 —
no Tauri webview, no Rust build, no BLE, no `window.__TAURI__`. The app boots
on the UI-06 fixture transport (`?route=…&fixture=default`).

```sh
cd ui
./node_modules/.bin/playwright install chromium   # once; CI uses --with-deps
npm run build                                     # writes dist/ first
npm run e2e                                       # playwright test --config e2e/playwright.config.ts
```

`npm run e2e` does not build: the `browser` job of `.github/workflows/ci.yml`
runs `npm ci`, `npm run build`, `playwright install --with-deps chromium`,
`npm run e2e` on every PR as a merge gate (NFR-64). Re-running locally without
a rebuild serves a possibly stale `dist/`.

| File | Carries |
|---|---|
| `e2e/playwright.config.ts` | Chromium-only project, base URL `http://127.0.0.1:4173`, the `webServer` (`npm --prefix .. run preview`), traces/screenshots on failure in `e2e/test-results` (git-ignored) |
| `e2e/layout.ts` | the shared NFR-63 helper and the NFR-27 box-stability capture |
| `e2e/smoke.spec.ts` | boot with no console error, one `sb-action` home → choose, the five placeholder routes at the six widths |
| `e2e/layout.spec.ts` | the gate bites: a fixture with a 1 px overflow, clipped text and a 40 × 40 px control fails the helper |

### The six-width layout gate — `e2e/layout.ts`

`assertRouteAtSixWidths(page, route, options?)` loads
`/?route=<route>&fixture=default` at **390 / 600 / 768 / 1200 / 1440 /
1920 px** (the six widths the plan §2.4 and the PW-01 card name for NFR-63;
`docs/requirements.md` §6 still prints 1024 in place of 600 — the card is the
authority) and asserts three conditions at every width:

1. **no horizontal overflow** — `document.documentElement.scrollWidth <= window.innerWidth`;
2. **no clipped text** — `scrollHeight <= clientHeight` on every element that
   directly holds text, with a **1 px** rounding tolerance for a `line-height: 1`
   glyph box (the icon-button chevron reports 19 px of line metrics in its
   18 px box with overflow visible; it clips nothing);
3. **no control under 44 px** — every `button`, `a[href]`, input/select/textarea,
   `[role=button]`, `[role=link]`, `[role=tab]` and `[tabindex]` element is at
   least 44 × 44 px (`MIN_CONTROL_PX`).

Every later screen card (UI-07 … UI-21) adds its route by calling the helper
from its own spec — the gate is never re-implemented per screen. `collectLayoutViolations`
returns the violation list (`horizontal-overflow` | `clipped-text` |
`small-control`) for tests that inspect rather than assert.

### Notice box stability — NFR-27

`captureBoxes(page, { name: selector })` snapshots the bounding boxes,
`diffBoxes(before, after)` reports every box that moved by more than 0.01 px,
and `assertBoxesStable(page, selectors, { open, close }, label)` captures
before, during (after `open`) and after (after `close`) and fails on any
movement. UI-14 calls it around the notice dialog; the ride screen behind it
must keep 0 px movement (NFR-27).

### Rules for `e2e/`

* the harness sits outside `ui/src`, so `scripts/check-token-usage.py` does
  not scan it — it still carries **no colour literal and no unresolved
  `var(--…)`**, and it never touches `window.__TAURI__`;
* type-checking covers `e2e/` through `ui/tsconfig.json` (`npm run check`);
* specs never sleep (`waitForTimeout`): they wait on a visible locator or an
  `expect` — the Playwright config keeps `retries: 0`.

## 01 Home (UI-07)

`src/screens/Home.ts` + `Home.css` replace the `home` placeholder with the
compact/medium `01 Home` screen (`<sb-screen-home>`, PLT-15, NFR-31, WKT-20,
WKT-26, DEV-11, DATA-01). The module still exports `mount(root, ctx)`,
`update(dto)` and `unmount()`; it fetches its one read on mount through the
`homeState()` wrapper (`ipc.ts`, command `home_state`, `HomeDto` of RC-01) and
hands a delivered `HomeDto` to the element through `update()`. A failed read
renders the contract `EmptyState` with the app error copy and a `Retry`
action that re-runs the read; a late answer after `unmount()` is ignored.

What it renders, in order:

| Block | Spec | Action (`sb-action` detail) |
|---|---|---|
| `ScreenHeaderPhone` | title `Home` + the settings glyph in the trailing slot (non-functional in v0.1 — no settings screen) | `{ name: "settings" }`, no route |
| `ButtonPrimary` | `Start workout` — tap 1 of the three-tap path | `{ name: "startWorkout", route: "choose" }` |
| `ButtonSecondary` | `Free ride` (rendered only when `canFreeRide` is true) | `{ name: "freeRide", route: "workout", freeRide: true }` |
| `SectionLabel` + `ListTile` | `PLANNED`: the first `plannedToday` entry, name + `Today · mm:ss`, marked `Preselected` when its `workoutId` is `preselectedId`; the block is rendered only when something is planned today | `{ name: "openPlanned", route: "choose", workoutId }` |
| `SectionLabel` + `ListTile` rows + the §8.6 line | `DEVICES`: one inert `ListTile` per remembered device (name · role · state word) and, for every metric no `ready` line supplies (control, power, cadence, heartRate — RC-02's `missing_metrics` rule and order), `<metric> not connected — 1 more step` | none |
| banner | the unfinished-ride banner (`DATA-01`): two `ButtonSecondary` actions, rendered only when `unfinishedRideId` is set | `Resume` → `{ name: "resume", route: "workout", rideId }`; `Start fresh` → `{ name: "startFresh", route: "choose" }` |

The screen emits route-carrying `sb-action`s from the `<sb-screen-home>` host,
so the shell's routing convention navigates it with no screen-specific shell
code; a screen that is mounted standalone only emits. `HomeDto.ftpIsDefault`
is not drawn on 01 Home (no `% FTP` target is shown here; UI-08/UI-10 carry the
default-FTP label) and `PlannedEntryDto.profile` waits for the UI-08 renderer.

The default fixture set gains `ui/tests/fixtures/home-state.json` (trainer +
HR strap ready, one planned entry dated today, no unfinished ride), which the
`default` fixture transport answers for `home_state`. `ui/src/screens/
Home.test.ts` covers the read, the three entry actions, the preselect marker,
the §8.6 wording, the unfinished banner, the settings slot and the error /
retry path; `ui/tests/home-css.test.ts` holds `Home.css` to the stylesheet
contract (no colour literal, every `var()` resolves, no width media query, no
fixed page width, token font sizes and an explicit `[hidden]` rule).

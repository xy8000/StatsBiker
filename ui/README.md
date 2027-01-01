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
npm run dev         # Vite dev server on http://localhost:5173 (strictPort)
```

`dist/` is the one bundle path and is ignored by git, rebuilt, never committed.
The shell embeds it through `frontendDist` (`../../../ui/dist`) in
`apps/laptop/src-tauri/tauri.conf.json`; `cargo tauri build` builds it through
`beforeBuildCommand` (`npm ci && npm run build`), and `cargo tauri dev
--features sim` starts `npm run dev` through `beforeDevCommand` and loads
`devUrl` `http://localhost:5173` — the port `vite.config.ts` fixes with
`strictPort`. CI runs the same commands in the `ui` job; the `browser` and
`shell` jobs build `ui/dist` on their own runners too, each from the same
commands, so no job shares a mutable bundle with another.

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
path and every rejection leaves as `ErrorDto` (`message`, `retryable`).

The Tauri global is read in **exactly two places** in `ipc.ts`, both guarded by
`ui/src/ipc.test.ts`: the default transport (`window.__TAURI__.core.invoke`)
and the default system-back bridge `onSystemBack(handler)`
(`window.__TAURI__.app.onBackButtonPress`, the `app` plugin's `back-button`
event). `setBackBridge(bridge | null)` installs a fake back bridge for tests
(no Android device runs there); outside the shell the registration fails
silently and the unsubscribe is a no-op. `leaveApp()` wraps `leave_app`, the
root exit the shell asks for on `home` (issue 437).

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
* `lib/spinner.ts` + `lib/spinner.css` — `createSpinner(extraClass?)` returns
  the one shared busy ring (`<span class="sb-spinner …" aria-hidden="true">`):
  16 px box (`--space-4`), 2 px ring (`--color-border-subtle`, brand head), one
  turn in 4 × `motion.slow` = 960 ms, transform only (style-guide §11 rule 6).
  Pair (`Scan sources` row, device tile, sheet primary), Sync (destination
  line) and Cluster (`NEARBY` scanning line) use it; each screen's slot class
  positions and gates the ring. It sits in `lib/` because the
  component-coverage gate admits only Penpot contract codeNames under
  `components/` and `cmp / spinner` is an open item while Penpot is off.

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
| `preRide` | `src/screens/PreRideCheck.ts` | `<sb-screen-pre-ride-check>` | `choose` | **UI-10 (`03 Pre-ride check`) — landed** |
| `workout` | `src/screens/Workout.ts` | `<sb-screen-workout>` | `preRide` | **UI-12 + UI-13 (`04 Workout` gauge screen and control zone) — landed**; notices UI-14 |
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
* the Android system back press (hardware key / gesture) walks the very same
  edge through the shell's one `handleBack()`: `onSystemBack` subscribes to
  the `app` plugin's `back-button` event while the shell is connected, so
  `AppPlugin.kt` triggers the event instead of finishing the activity itself
  (issue 437). On `workout` it opens the guarded leave dialog (PLT-16); on
  `home` — the one route with no back edge — the shell calls `leave_app` and
  the phone finishes the activity (Android's own root back);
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
| `fixture` | a set name from `FIXTURE_SETS` (`default`, `notice`) | answer ipc from the fixtures for this mount |

An unknown route or fixture shows the error state with the diagnostic in its
body. `parseHarness(search)` reads the query; the shell's `route` and
`fixture` attributes are the seam tests use. `notice` (UI-14) answers the same
ride with one actionable, standing warning notice raised at the fixture's
`elapsedMs` (`session-state-notice.json`): `?route=workout&fixture=notice`
shows the notice dialog open with its 8 s caption and the standing row behind
it.

### The error state

The boot probe is `capabilities()`. When no bridge answers — no
`window.__TAURI__` and no fixture selected — the shell renders the contract
`EmptyState` (`app.error.title` / `app.error.body`) with a `Retry` action
(`app.error.retry`) that re-runs the boot; it never throws or leaves an
unhandled rejection. The same state reports an unknown fixture or route and a
failed `session_state` poll.

### Catalogue additions — `src/copy/strings.ts`

`app.error.{title, body, retry}` for the error state, `app.footer.version` for
the Settings version line (since v0.1.3; it was the shell footer before), and
the screen titles `screens.home.title`,
`screens.workout.title`, `screens.summary.title` (`Ride complete`),
`screens.chooseWorkout.choose` used by the placeholders.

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
| `SectionLabel` + `ListTile` rows | `DEVICES`: one inert `ListTile` per remembered device (name · role · state word) — the one device-state statement on Home (issue 555; the §8.6 `<metric> not connected — 1 more step` lines were removed from Home and stay on the pre-ride check only) | none |
| banner | the unfinished-ride banner (`DATA-01`): two `ButtonSecondary` actions, rendered only when `unfinishedRideId` is set | `Resume` → `{ name: "resume", route: "workout", rideId }`; `Start fresh` → `{ name: "startFresh", route: "choose" }` |

The screen emits route-carrying `sb-action`s from the `<sb-screen-home>` host,
so the shell's routing convention navigates it with no screen-specific shell
code; a screen that is mounted standalone only emits. `HomeDto.ftpIsDefault`
is not drawn on 01 Home (no `% FTP` target is shown here; UI-08/UI-10 carry the
default-FTP label) and `PlannedEntryDto.profile` waits for the UI-08 renderer.

The default fixture set gains `ui/tests/fixtures/home-state.json` (trainer +
HR strap ready, one planned entry dated today, no unfinished ride), which the
`default` fixture transport answers for `home_state`. `ui/src/screens/
`Home.test.ts` covers the read, the three entry actions, the preselect marker,
the device lines (a reconnecting device keeps its name · role · state line and
Home renders no `<metric> not connected — 1 more step` line, issue 555), the
unfinished banner, the settings slot and the error /
retry path; `ui/tests/home-css.test.ts` holds `Home.css` to the stylesheet
contract (no colour literal, every `var()` resolves, no width media query, no
fixed page width, token font sizes and an explicit `[hidden]` rule).

## WorkoutProfile renderer (UI-08)

`src/ride/WorkoutProfile.ts` + `WorkoutProfile.css` implement `<sb-workout-profile>`
(WKT-03, WKT-04, WKT-05; NFR-11) — a non-contract ride composite under
`src/ride/` (Q17 = a: the frames draw it, there is no Penpot master yet). One
pure function `render(profile: WorkoutProfileDto, mode: "thumbnail" | "full", width?)`
returns `{ mode, width, height, svg }`: the same input always yields the
identical SVG string (no clock, no random source, no DOM, no stored image).
`width` is the measured host width in CSS pixels for `full` (ignored by
`thumbnail`); the scene is drawn at that width with one SVG user unit = one CSS
pixel, so the labels keep their app font sizes at every panel width and the
extra width goes into the plot geometry.

| Aspect | Rendered from | Rule |
|---|---|---|
| Block width | `durationS` | proportional to the profile's total seconds (the only arithmetic is chart geometry) |
| Block height | `heightPermille` | relative to the profile's ceiling — 100 % FTP, raised to the next 25 % step when a target exceeds it (v0.1.6) |
| Zone colour | `zone` | the block's contracted ANA-11 zone word (`z1` … `z7`) mapped onto `--zone-z1` … `--zone-z7`, fill at 40 % opacity with no stroke (operator report 2026-12-19: no rim in a second colour); an unknown word falls back to `--color-border-strong` |
| Cadence line | `cadenceRpm` where non-null | `--series-cadence`; a contiguous run is one polyline, a null cadence breaks it, a lone block is a dot (40–140 rpm mapped over the plot height) |
| Repeat bracket | `repeat` | spans `blocks[firstIndex .. firstIndex + blockCount]` exactly as RC-01 defines it; the count (`×n` from the catalogue prefix) is drawn in `full` only |
| `thumbnail` | geometry only | no text element at all — no axes, no legend, nothing below the 12 px floor; 326 × 72 viewBox |
| `full` | axis layer + labels | `{width} × 240` viewBox at the measured host width (358 px fallback): the **watts** axis on the left only (`round(permille × ftpW / 1000)`, ADR-0008) in 25 % steps up to the 25 %-raster ceiling with `100 %` always present, the 100 % FTP tick marked `data-ftp="true"` and highlighted in `--color-text-primary` 600 (the `% FTP` label column is gone since v0.1.7), one horizontal gridline per tick, a subtle vertical rule at every internal interval boundary (`--color-border-subtle`) behind the bars, no short tick marks on the x axis (v0.1.7), time labels (`formatDuration`) placed greedily with a 7.2 px/char width estimate and a 10 px gap (0:00 and the total always print; interior labels that would touch or leave the plot are dropped), segment labels and the repeat count |

**Segment label rule (v0.1.7):** a label is drawn on one line when it fits its
block (`width − 2 px` with the 7.2 px/char estimate). A single-word label wider
than its block still prints on one line anchored under its block — its box may
overhang the block, but its centre stays inside the block, the box stays inside
the plot and it keeps a 6 px gap to the previously printed label (this is what
lets two short blocks labelled `Duration` and `Trapez` sit side by side on one
line). A multi-word label that does not fit on one line falls back to the
existing greedy wrap of at most two lines inside its block; anything that still
does not fit, or would touch the previous printed label, is dropped and stays
the segment's `<title>`. Time labels and the repeat bracket/count live on their
own rows above/below and never share a row with the segment labels, so the
three cannot crowd each other.

The element takes `profile` (a `WorkoutProfileDto` property) and `mode`
(`thumbnail` default, `full`; reflected to the `mode` attribute), owns its
light DOM via `render()` and re-renders on either change. In `full` mode it
feeds its measured `clientWidth` into `render()` and observes itself with a
`ResizeObserver` (when the runtime has one), re-rendering at the new width —
without layout (tests) it falls back to the 358 px panel. `render()` never
looks at the DOM, so the axes/labels are plain SVG text classes whose type
steps live in `WorkoutProfile.css` (`--type-caption` 11/400 for full-only axis
and segment labels, `--type-label` 12/600 for the repeat count, and
`[data-ftp="true"]` on the watts label in `--color-text-primary` 600).

**Zone word:** the renderer colours every block from the read contract's
`ProfileBlockDto.zone` word (ANA-11, computed in sb-domain); it carries no
height-to-zone table and no per-mille boundary logic.

Tests: `src/ride/WorkoutProfile.test.ts` (purity, measured-width geometry and
fallback, duration/target changes, thumbnail text-free, boundary rules behind
the bars and no x ticks, bracket span + count, watts-only y axis incl. 150 W /
200 W / 225 W / 300 W FTPs and heights over 100 %, the `data-ftp` mark, greedy
time-label placement, one-line `Duration`/`Trapez` and wrap/drop segment
labels, cadence runs, zone colours from the DTO zone word, escaping, empty
profile, the ≤ 100 ms render-cost check and the element's DOM behaviour with a
`ResizeObserver` stub) and `ui/tests/workout-profile-css.test.ts` (stylesheet
and SVG token contract, FTP highlight rule).

## 02 Choose workout (UI-09)

`src/screens/ChooseWorkout.ts` + `ChooseWorkout.css` implement
`<sb-screen-choose-workout>` (PLT-15 tap 2 "Choose"; WKT-03/04/05/06/07/08/09/10,
WKT-13, WKT-27). It replaces the `choose` placeholder and reads the library
through a new `ipc.ts` wrapper, `workoutLibrary()` → `WorkoutLibraryDto`
(command `workout_library`). The default fixture set gains
`ui/tests/fixtures/workout-library.json` (one own template + one starter per
30/60/90/120 slot, pre-selecting `starter-sweet-spot-3x10` — the id the home
fixture names), `choose-workout.json` (`PreRideDto`, repeat 3, 50:00 / 518 kJ)
and `set-repeats.json` (`PreRideDto`, repeat 4, 1:02:00 / 653 kJ).

| Block | Rendered from | Rule |
|---|---|---|
| Header | `ScreenHeaderPhone` | "Choose workout" + back; the shell's route table answers `back` (→ `home`) |
| `YOUR WORKOUTS` | `dto.yourWorkouts` | always first (WKT-27); a one-line empty state when the list is empty |
| Four slots | `dto.slots` matched against `SLOT_MINUTES` `[30, 60, 90, 120]` | the screen renders the four groups in that fixed order even when the DTO leaves one empty; an empty slot keeps its heading and the `Nothing for this slot` line (WKT-27) |
| Row | `WorkoutSummaryDto` | a surface card with a contract `ListTile` (name, meta line = real duration · block count · repeat count, `Preselected` word on `preselectedId`) and `<sb-workout-profile mode="thumbnail">` (WKT-03/05, no stored image). **No highlight on the pre-selected row** — the word is its only cue (operator decision 2026-12-20, PLT-15 §8.6 amended: "wenn ich auf ein workout klicke soll es highlighten, sonst nicht"). The row the athlete opens (`data-open="true"`) is the one that is marked: in the wide L01 list with the 1 px brand rim + 3 px leading bar, in the compact list with the 3 px bar on its `ListTile` — cleared again when the row is closed |
| Detail | `PreRideDto` from `chooseWorkout(id)` (`choose_workout`) | opened in place under the tapped row (tap again closes): full profile (`PreRideDto.profile`), then one row with the repeat `Stepper` left and the derived duration right (label + figure only, no caption — WKT-07 amended 2026-12-20), the estimate block (duration + work kJ only — **no load figure**, Q18 = a; WKT-09; no caption label, an 8 px padded canvas-step card since issue #656) and `Choose` (tap 2 → one routed `sb-action` `{ name: "choose", route: "preRide", workoutId }`) |
| Repeat stepper | `PreRideDto.repeat` (`count`, `min`, `max`) | one whole block per press (`step: 1`), disabled at `min` (1) and `max` (99) with no error text (WKT-08); every press calls `setRepeats(count + delta)` → `set_repeats` and the returned DTO re-renders the detail in one pass (WKT-10 asserted as `render()` called once per change). A template without a repeat group shows no stepper |
| Library-error dialog | `WorkoutLibraryDto.failedCount` / `loadedCount` (the screen derives its `libraryError` from them) | `DialogForm` on a `var(--color-overlay-scrim)` scrim over the still-visible library, shown when `failedCount > 0`: title `Could not load N files`, body `N of M templates`, one `OK` (WKT-13) — no per-file reason, no close control |
| Footer (compact, ISSUE-458) | `<sb-tab-bar active="workouts">` (`src/lib/tabBar.ts`) | the phone tab bar as the last flow child, in the Home/History order: header → body → error view → tab bar, then the fixed dialog scrims. Pinned to the bottom by the shared `.sb-compact-footer-bar` rule (sticky, `inset-block-end: var(--sb-inset-bottom)`, `margin-block-start: auto`), so the library scrolls above it; the Workouts slot is active and each slot emits the same `sb-action { name: "nav", item }` as everywhere. There is still no action footer bar — the compact `Choose` stays the last child of the open detail block (ISSUE-439). Wide L01 mounts no tab bar (the LaptopShell footer primary is its footer) |

**Pre-ride profile on the DTO (RC-02 follow-up).** `PreRideDto` carries
`profile: WorkoutProfileDto` beside `plan`, built by `sb-ipc`'s `profile_dto`
from the adjusted plan, the chosen template and the athlete's FTP. The detail
draws that profile as returned on every `choose_workout` / `set_repeats`
answer: `% FTP` × 10, absolute watts converted half-up against `ftpW`, a ramp
as the ceil-mean of its endpoints, and the repeat bracket as
`{ firstIndex, blockCount, times }` over the expanded plan — the same
projection the library row's `profile` uses. The UI does no target arithmetic
(ADR-0006); the projection tests live in
`crates/sb-ipc/tests/dto_json.rs`.

**Contract components landed here:** `src/components/Stepper.ts` (`cmp /
stepper`, 190 × 96, State = at bound | default) and `src/components/DialogForm.ts`
(`cmp / dialog — form`, card 406 × 274, split/single action rows); both
baseline entries are removed. Stepper: label/value/unit/bounds/min/max/step and
the two action names; one bubbling `sb-action { name, delta }` per press and a
native disabled `<button>` at the bound; `data-state="at bound"`. Its type
sizes follow style-guide §16 (`--type-metric-medium` value) where the master
draws 24/600 — recorded in the PR body. Operator report 2026-12-20: the
`−`/`+` cells no longer sit on a transparent 44 × 44 square with a
`--color-border-strong` rim ("ragen heraus" beside the ERG/SIM control). They
draw in the `SegmentedControl`'s look — a filled `--color-bg-subtle` block (the
`#212936` the DSN-04 detail frames use for `rep-dec`/`rep-inc`), `--radius-md`,
no rim, `--color-accent-brand` fill with the `--color-accent-on-brand` glyph
while pressed, and the glyph dimmed to `--color-text-disabled` at a bound (44 px
target kept). The label renders as the panel overline (11/400, upper-cased like
the DSN-04 `REPEATS`). Departure from style-guide §16 (radius.sm, transparent
fill, border.strong outline) recorded in the PR body; the contract JSON still
describes the Penpot master. DialogForm: title, body, optional close
control, primary/secondary labels + names; the actions are the contract
`ButtonPrimary`/`ButtonSecondary`; `role="dialog"`, `aria-modal`,
`aria-labelledby` the title.

**Dev fixture limits:** the fixture transport answers `choose_workout` and
`set_repeats` statically (every row returns the `choose-workout.json` plan;
`set_repeats` always returns repeat 4), so the dev harness shows the repeat
change once and the other rows keep the Sweet Spot numbers. DOM tests install
their own transport (`ChooseWorkout.test.ts`).

Tests: `src/screens/ChooseWorkout.test.ts` (library read, four slots in order,
empty slot lines, the `Preselected` word with every row unhighlighted, the open
mark, row meta, thumbnail rows, detail open /
close, the one-pass `set_repeats` re-render with the DTO's duration, bounds at
1 and 99, no stepper without a repeat group, `Choose` route, the WKT-13 dialog,
read error/retry, `rowMeta`, `slotHeading`, the DTO-carried profile),
`src/components/Stepper.test.ts`, `src/components/DialogForm.test.ts` and
`ui/tests/choose-workout-css.test.ts`.

## 03 Pre-ride check (UI-10)

`src/screens/PreRideCheck.ts` + `PreRideCheck.css` implement
`<sb-screen-pre-ride-check>` (PLT-15 tap 3 "GO"; WKT-07, WKT-16, WKT-17,
WKT-19, DEV-05, DEV-11, NFR-31). It replaces the `preRide` placeholder and
reads the check through a new `ipc.ts` wrapper, `preRideCheck()` →
`PreRideDto` (command `pre_ride_check`, the name BE-06 fixes). The default
fixture set gains `ui/tests/fixtures/pre-ride-check.json` (the same Sweet Spot
3 × 10 plan the chooser hands over: repeat 3, 50:00, 518 kJ, FTP 225 W, start
scale 100 %, carried mode `erg`, trainer and HR strap ready, no missing
metric).

| Block | Rendered from | Rule |
|---|---|---|
| Header | `ScreenHeaderPhone` | "Ready to ride" + back (`back` → `choose`); **no action slot and no Settings link** (PLT-15) |
| Cluster section (`__cluster`) | `cluster_state` poll (100 ms, best-effort, `CLUSTER_POLL_MS`, same cadence as the Cluster screen) → `clusterHeadWords()` / `clusterStatusMark()` / `clusterStatusTone()`; `SectionLabel` `Cluster` (`screens.preRideCheck.clusterLabel`) | the CLUSTER section below the devices (issue 736): a contract `SectionLabel` over the Cluster head's own words `word · role · quorum chip` (`Synced · Main · Quorum 1 of 2 · pair`) from the shared helper (no second copy), the quorum chip with its `data-held` flag; `no session` with its caption and role/chip/separators hidden. A tone mark in front of the untoned word (the device rows' 6 px dot, `data-tone` from `clusterStatusTone`; the shared `.sb-spinner` ring for `joining`/`syncing`), `aria-hidden` — colour never carries the state alone; no `role`/`aria-live` (same as the head). The block is one persistent DOM node, moved by `applyLayout` to the last compact block / the third side-column card (never duplicated); the answer repaints only this section, never the plan/device nodes. The separator spans stay in the accessibility tree so `ariaSnapshot()` reads the same joined line (issue 716) |
| Plan summary | `dto.name`, `dto.plan`, `dto.repeat` | the workout name over four cells: `Duration · from the repeat count` (`formatDuration(totalDurationS)` — WKT-07, no duration control), `Blocks` (`plan.blocks.length`), `Work` (`formatKj(totalWorkKj)`, **no load figure** — Q18 = a) and `Repeats` (`repeat.count`, the cell is attached only when the plan has a repeat group) |
| Value rows | `PrefRow` (`cmp / pref-row`) | `FTP` with the value `formatWatts(ftpW)` and — while `ftpIsDefault` — the label `FTP · defaults to 200 W` (WKT-16). **No `SCALE` row** (operator rule 2026-12-20: every new ride starts at 100 % of the base FTP; the pre-start screen shows no start scale), **no `MAX HR` row** in v0.1 (Q19 = a — it arrives with ANA-12 in v0.4) and no `−`/`+` control (PLT-15: the phone composition is read-only; the L02 FTP control is UI-19) |
| Control mode | `SegmentedControl` (`cmp / segmented`) | ERG \| SIM, the carried `controlMode` active (WKT-17); one tap on the idle segment overrides it. The component is stateless and emits `sb-action { name: "mode", mode }`; the screen keeps the override, re-renders the control and re-emits `sb-action { name: "mode", mode, controlMode }` **without a route** — the toggle never navigates |
| Devices | `dto.devices` + `dto.missingMetrics` | one `DeviceRow` (`cmp / device-row`, drawn at the 48 px `cmp / device-row-tile` compact geometry, issue 737) per line: name, role label as the meta line, the DEV-05 state word, tone `success` when ready, `danger` for lost/closed, `warning` otherwise. Then one §8.6 sentence per missing metric (`Heart rate not connected — 1 more step`, same wording as 01 Home), in the DTO's order; the block is attached only when `missingMetrics` is non-empty |
| `GO` (tap 3) | `ButtonPrimary` | one tap emits ONE routed `sb-action { name: "go", route: "workout", workoutId, controlMode }`; GO stays enabled with a missing metric (the `3 + 1` rule, §8.6). The footer pins GO to the bottom of a short viewport |

**The mode override and the command surface (decision, for BE-06 / UI-22).**
WKT-17 writes the control mode a workout *started* in, at Start — there is no
pre-start command in BE-06's list to persist the override, and the screen
must not invent a second source of truth. The override therefore travels in
the `go` action's detail (`controlMode`); UI-22's live wiring hands it to the
`go` command, which records it as the ride's start mode. A follow-up card
tracks adding the optional control mode to BE-06's `go`.

**Contract components landed here:** `src/components/SegmentedControl.ts`
(`cmp / segmented`, variant family Mode = SIM | ERG, 176 × 40),
`src/components/DeviceRow.ts` (`cmp / device-row`, 512 × 60 master, drawn at the 48 px compact geometry of `cmp / device-row-tile` — issue 737) and
`src/components/PrefRow.ts` (`cmp / pref-row`, 464 × 56); all three baseline
entries are removed. SegmentedControl: `mode` (`erg` default — the library
variant Mode=ERG — or `sim`), `erg-label`/`sim-label`, `action` (default
`mode`) and the group `label`; two native `<button type="button">` segments in
the fixed order ERG then SIM with `aria-pressed`, `role="group"`,
`data-mode`; a press on the active segment is silent. Its height follows the
active density (56 px workout, 40 px pointer analysis) and the analysis track
reaches the 44 px NFR-63 hit-target floor through the clickable
pseudo-element. DeviceRow: `name`/`meta`/`state` plus the `tone` override
family (`brand` default — the master's shipped state colour — `success`,
`warning`, `danger`); `""` hides the meta line or the state word with its dot.
PrefRow: `label`/`value` over the 1 px divider; display-only (no role, no
tabindex, no action).

Tests: `src/screens/PreRideCheck.test.ts` (the pre-ride read, the plan
summary, the FTP default label and the absence of the SCALE row, the read-only composition —
no stepper, no `MAX HR` text, no `−`/`+`, no Settings link — the mode toggle
without navigation and its GO detail, one DeviceRow per device with tone, the
§8.6 missing-metric lines with GO still enabled, the repeat cell optional,
read error/retry and the module lifecycle), `src/components/SegmentedControl.test.ts`,
`src/components/DeviceRow.test.ts`, `src/components/PrefRow.test.ts` and
`ui/tests/pre-ride-check-css.test.ts`.

## Ride instruments — Gauge and ZoneProgressBar (UI-11)

`src/ride/Gauge.ts` + `Gauge.css` implement `<sb-gauge>` (LIVE-01, WKT-26,
NFR-59) and `src/ride/ZoneProgressBar.ts` + `ZoneProgressBar.css` implement
`<sb-zone-progress-bar>` (LIVE-11, style-guide §15). Both are non-contract
ride composites under `src/ride/` (Q17 = a: the `04 Workout (gauge)` frame
draws them, no Penpot master exists yet) and `src/main.ts` imports them so
their CSS ships and the tags register; UI-12's 04 Workout screen mounts them.
Each module exports ONE pure geometry function (`renderGauge(input)`,
`barGeometry(input)`) plus the element; neither renderer reads a clock, a
random source or the DOM.

**Gauge** — the master's geometry (`gauge-graphic` 358 × 280): a 240° arc,
target at twelve o'clock, centre (179, 149.5), mid radius 99.5, 10 px stroke
with **square caps on every end** (finding 5, 2026-12-12). Three paths in
every state — left warning, right warning, the success band drawn last — so
the live and greyed scenes have the same SVG box, the same child count and
the same `d` strings.

| Aspect | Input | Rule |
|---|---|---|
| Tolerance band | `tolerance-w` (`LiveReadoutDto.toleranceW`, ERG-02) | **input, never computed here**: band half angle = `toleranceW / targetW / 0.15 × 120°`, so a ±5 % target makes the band a third of the arc (80°) and a ±10 W floor on a 100 W target makes it two thirds (160°) |
| Dot | `power-w`, `target-w` | at `(power − target) / target / 0.15` of the half arc, clamped to ±1 — pinned at ±15 % beyond the ends; 5 px `--color-accent-brand` with a 2 px `--color-bg-canvas` ring; a jump per sample, no needle, no easing (the stylesheet declares no transition/animation) |
| Readout | `power-w`, `effective-ftp-w` | value 64/700 (`--type-display-metric`), unit on `--type-unit` (0.4 × the metric size against the readout group's 64 px), delta line 13/400 `+15 W · effective FTP 225 W` (`formatDeltaWatts` + `formatWatts`); `N.A.` without a power reading |
| `greyed` | `greyed` attribute / property | the three arcs recolour to `--color-border-subtle` (one grey arc), the dot is hidden, the delta line is empty — nothing else changes (NFR-59 / NFR-27 shape rule) |

**ZoneProgressBar** — one flex row, 12 px high, radius 4, a 2 px gap between
segments (style-guide §15). Each segment's `flex-grow` is its `durationS`, so
widths are time-proportional (`sharePermille` is exposed by `barGeometry`);
`data-zone` carries the block's zone word and `ZoneProgressBar.css` maps
`z1` … `z7` to the zone tokens with one explicit rule each (no template-built
token name). The completed share of each segment is a
`--color-progress-overlay` sheet inside it — the new semantic token
(`rgba(255, 255, 255, 0.85)`) from §15's white overlay at 85 %, a hard edge,
no gradient. No labels, no ticks and no transition: the bar advances linearly.
`free-ride` renders one neutral elapsed bar (`--color-border-strong` on a
`--color-border-subtle` track) at `progress-permille`.

Props: Gauge reads `power-w`, `target-w`, `tolerance-w`, `effective-ftp-w`
and the boolean `greyed` (all reflected); ZoneProgressBar takes `segments`
(`LiveReadoutDto.overview` fits `{ zone, durationS }` structurally),
`progress-permille` and the boolean `free-ride`. Catalogue additions:
`components.gauge.{label,unit,effectiveFtp}` and
`components.zoneProgressBar.label`.

**Tolerance band from the read contract.** LIVE-01 requires the tolerance
`±max(10 W, 5 %)` to come from the read contract, so the gauge never computes
it. The core's one ERG-02 rule (`sb_domain::erg_tolerance`, the same function
the D1 fault decision reads) resolves it against the current target and
`LiveReadoutDto.toleranceW` carries the half-width in whole watts (`null` on a
free ride or with no target); UI-12 passes `live.toleranceW` into
`<sb-gauge tolerance-w>` and the screen holds no `max(10 W, 5 %)` of its own.

**Recorded requirement conflict — the free-ride bar.** LIVE-11 asks for "a
neutral elapsed bar" on a free ride while WKT-26 and the `07 Free ride` frame
draw no bar at all. This card's scope names the neutral bar, so
`<sb-zone-progress-bar free-ride>` renders it and UI-13 decides whether the
screen mounts the bar on a free ride.

Tests: `src/ride/Gauge.test.ts` (band = 1/3 and 2/3 of the arc, tolerance is
an input, dot position against the formula, ±15 % pinning, missing power /
target, no animation element, readout texts, greyed = same box/paths/child
count with hidden dot and no delta, reflection, purity, the element's DOM),
`src/ride/ZoneProgressBar.test.ts` (widths ∝ `durationS`, per-mille shares,
per-segment completed shares, clamping, empty plan, free ride, zone recolour
of one segment, flex-grow, overlay widths, no text, attribute reflection),
`ui/tests/ride-instruments-css.test.ts` (stylesheet and SVG token contract
for both) and two `formatDeltaWatts` cases in `src/lib/format.test.ts`.

## 04 Workout — gauge screen (UI-12)

`src/screens/Workout.ts` + `Workout.css` implement `<sb-screen-workout>` — the
compact/medium composition of the master `04 Workout (gauge)` (390 × 844, flex
column, padding 16) — and `src/ride/RideHeader.ts` + `RideHeader.css`
implement `<sb-ride-header>` (non-contract ride composite, Q17 = a: the frames
draw a ride header, not the contract `ScreenHeaderPhone`). UI-12 landed the
header, the gauge, the progress bar and the stats body; **UI-13 (the section
below) added the control zone, the paused / resuming states and the free-ride
variant**, so the UI-12 table's header target row was superseded: the target
moved to the band beside the `ScaleStepper` and the ERG|SIM switch into the
header (WKT-29, `fixes-2026-12-14-scale-stepper.md`). The notice dialog,
standing row and cooldown are UI-14.

**Concern modules.** `Workout.ts` keeps `<sb-screen-workout>` (the custom-element
class) and its registration, the screen module functions and the public export
surface; the concerns live beside it in `src/screens/workout/`, each with its own
test file — `actions.ts` (`sb-action` vocabulary and detail parsing), `clock.ts`
(`workoutClock`, `blockDurationMs`, `blockProgressPermille`, `isLastBlock`,
`planTotalMs`), `controlZone.ts` (ScaleStepper, free-ride/gear steppers, target
readout, Next | Pause bar), `dialogs.ts` (paused/resuming card, guarded leave,
short-ride end decision), `instruments.ts` (ride header, gauge inputs, zone
progress bar, metric rows), `notices.ts` (badge, standing row, 8 s dialog,
cooldown), `parts.ts` (the persistent skeleton and `workoutRenderState`),
`readouts.ts` (the DTO-derived labels, figures, hints; `GEAR_*`) and `wide.ts`
(the wide L03 blocks). `src/screens/Workout.test.ts` keeps the module-level
(lifecycle, registry) and defensive tests; the UI-12/13/14/17/20 groups named
below as `Workout.test.ts` live in the matching `workout/*.test.ts`.

What the screen renders, from the `SessionStateDto` the shell polls every
100 ms (`update(dto)`):

| Block | Source | Rule |
|---|---|---|
| ride header | `plan.blocks[blockIndex].label` (else `name`), `blockIndex + 1 / blockCount`, `targetW`, `enforcing` | the block name is the screen's `h1`; `INTERVAL n / m` 12/600; the target label (`TARGET · ENFORCED IN ERG` / `TARGET · NOT ENFORCED`) over `203 W` 32/600 at the right edge — LIVE-01 header rule, no separate target mark. Target block hidden without `targetW` (free ride) |
| gauge | `live.powerW`, `targetW`, `live.effectiveFtpW`, `live.freeRide` | UI-11 `<sb-gauge>`; `greyed` on a free ride (WKT-26). Its 358 × 280 box is the master's, at 16, 80 on the 390 frame |
| notice badge | `live.notices` | contract `NoticeBadge` (`cmp / notice-badge`) absolutely placed in the gauge's free upper-right space (gauge-local 306, 2 → 2 px top, 8 px right inset), so it never moves the gauge (NFR-27). Visible while a notice is `standing` or its `state` is not `resolved`; tone = the primary notice's severity (a standing one first); the count pill appears when more than one is open |
| zone progress bar | `live.overview[]`, `live.progressPermille`, `live.freeRide` | UI-11 `<sb-zone-progress-bar>` directly under the gauge (12 px high at 16, 376) |
| four-row / ten-number body | `live.powerW`, `live.cadenceRpm`, `live.heartRateBpm`, `live.intervalAvg`, `live.blockRemainingMs`, `live.workoutRemainingMs` | the master's `stats` block (358 × 274 at 16, 404): `NOW` / `AVG` captions 12/600, then `POWER`, `HEART RATE`, `CADENCE` each label 11/400 over a 24/600 value row (tabular) with the unit 13/400 beside it — current left, interval average right-aligned at 320 (38 px right inset); `INTERVAL LEFT` / `WORKOUT LEFT` one value each in the right column, 8 px lower (style-guide §10). A missing source reads `N.A.` with no unit and the row keeps its box (LIVE-01) |
| stale marker | `powerStale` / `powerAgeMs`, `heartRateStale` / `heartRateAgeMs`, `cadenceStale` / `cadenceAgeMs` | LIVE-06: the stale source's label becomes `POWER · STALE 18 s` (DSN-02) and its current value dims to `--color-text-secondary` (`data-stale="true"` on the row); the other rows keep updating and the marker clears on the next fresh poll (`formatAge`) |
| no graph | — | Q16 = a / LIVE-10: no `canvas`, no graph or chart element at this width; cadence is a number only. The graph belongs to the wide L03 composition (UI-20) |

**Contract components landed here** (baseline entries removed):
`NoticeBadge` (`cmp / notice-badge`, 44 × 44, Tone = danger | info | success
| warning, count pill and cleared token hidden by default), `StatPower`
(`cmp / stat-power`, 360 × 128, 64/700 value + success-coloured delta, `stale`
override), `StatTarget` (`cmp / stat-target`, 360 × 68, zone chip in the
ANA-11 zone colour + zone word), `StatTrio` (`cmp / stat-trio`, 360 × 96,
three cells), `CurrentBlock` (`cmp / current`, 360 × 72, zone bar + progress
track) and `OverviewStrip` (`cmp / overview`, 984 × 64, time-proportional
blocks + 2 × 28 cursor). They are the laptop ride readout masters (`L03
Ride`): the phone frame `04` draws its own 358 × 274 stats block, header and
zone bar (its direct children are header, gauge, progress-bar, stats, spacer,
bottom-bar), and the wide composition (UI-20) mounts the laptop set from the
same `LiveReadoutDto` / `live.overview`. `src/main.ts` imports all six and
`<sb-ride-header>` so their CSS ships.

**Recorded gaps and conflicts (PR body).**

- **Tolerance band.** LiveReadoutDto carries `toleranceW` (whole watts, the
  core's ERG-02 `max(10 W, 5 % of target)`); the screen passes it to
  `<sb-gauge tolerance-w>` via `liveToleranceW(live)` and holds no rule of
  its own — a `null` band draws no success third.
- **Header target vs the 2026-12-14 scale-stepper pass.** Card UI-12 put the
  target in the ride header at 32/600 (`LIVE-01`); the newer master moves the
  target readout into the spacer band beside the `ScaleStepper` (24/600) and
  the ERG|SIM switch into the header. UI-13 resolved it: the header carries
  the title block and the switch, the target lives in the band (see below).
- **Header name.** LIVE-04 puts the current block's name in the header; the
  `04` export itself draws the workout name, while the `DSN-15` state frames
  draw the block label. The screen uses the block label, falling back to the
  workout name.
- **Phone stat size.** The master draws the six values at 24/600
  (`--type-title-screen` at 600); `audit-2026-12-06` finding P2 proposed
  `type.metric.large` 44/600, which is the laptop six-number ramp and does not
  fit the 274-high stats block. The master's 24/600 keeps the frame's box.
- **Badge count.** The master's `DSN-03 · Warm-up` frame shows a `1` pill; the
  screen passes `count` only when more than one notice is open, so a single
  notice renders the bare badge as on `04`.
- **`screens.workout.title` / the route walk.** `app.test.ts` asserts the
  ride header's `h1` as the workout route's title (the block name) and leaves
  the route through `shell.navigate("summary")`, because the exit control
  arrives with UI-13's action bar.

Tests: `src/screens/Workout.test.ts` (the fixture render — every number in
its row, units, gauge and bar inputs; null heart rate as `N.A.` without a unit
and the row intact; the stale marker + age and a later fresh poll; the notice
badge hidden / raised / standing / counted and its click emit; the tolerance
pass-through; the free-ride greyed gauge + neutral bar; no graph element at
this width; the helpers; the module lifecycle), the six component tests
(`NoticeBadge`, `StatPower`, `StatTarget`, `StatTrio`, `CurrentBlock`,
`OverviewStrip` — DOM + stylesheet contract each), `src/ride/RideHeader.test.ts`,
`ui/tests/workout-screen-css.test.ts`, and the new `formatMetricValue`,
`formatAge`, `formatZoneLabel` cases in `src/lib/format.test.ts`.

## 04 Workout — control zone, paused/resuming and free ride (UI-13)

`src/screens/Workout.ts` + `Workout.css` gained the control zone of the same
screen (plan §3 order 17; LIVE-12, WKT-12, WKT-18, WKT-26, WKT-29, NFR-30,
NFR-63) and the contract component **`ScaleStepper`** (`cmp / scale-stepper`,
`src/components/ScaleStepper.ts` + `.css`, baseline entry removed) landed here.

| Block | Source | Rule |
|---|---|---|
| top row | `enforcing` | the ride header (`<sb-ride-header>`: block name + `INTERVAL n / m`, or `Free ride` / `Manual resistance` on a free ride) beside the ERG↔SIM `SegmentedControl` (176 × 40 at header-local 182, 4 — WKT-29 / `fixes-2026-12-14-scale-stepper.md`). Mode = `erg` while the core enforces the target, `sim` when it does not; a press sets an optimistic override and re-emits `sb-action { name: "mode", mode, controlMode }` with **no route**; the override clears when the core reports the other mode on a later poll |
| control band | `scalePercent`, `canScaleUp`, `canScaleDown`, `targetW`, `writtenTargetW`, `enforcing`, `paused` | the `ScaleStepper` (`− 100 % +` — no `SCALE` word since v0.1.6, operator report 2026-12-20) with the target readout beside it — `TARGET · ENFORCED IN ERG` / `TARGET · NOT ENFORCED` over `203 W` 24/600; while paused `TARGET · 20 % HOLD` over `writtenTargetW` (DSN-14). Detached on a free ride (WKT-29: no plan, no target, no scale) |
| action bar | — | `<sb-bottom-bar-two-action>`: `Next` (secondary 132) \| `Pause` (primary 200) at the bottom edge (frame 0, 756 · 390 × 88). Forward only — **no `Previous` anywhere** (WKT-12, NFR-30). A free ride hides `Next` and carries `Pause` only (the `07` frame) |
| paused (DSN-14) | `paused`, `elapsedMs`, `blockIndex`, `blockCount`, `plan.blocks` | a `DialogForm` over a full-frame scrim: title `Paused`, the frozen `ELAPSED` 44/600 figure from `elapsedMs` (the core freezes the clock; the screen owns no timer), the one 13/400 context line (`<block> · interval n of m`; `Free ride · Manual resistance` on a free ride), `End workout` (secondary, warning tone) and `Continue` (primary). Close hidden; `End workout` emits one routed `sb-action { name: "end", route: "summary" }` — one tap, no confirmation |
| resuming (DSN-14) | `inLeadIn`, `live.leadInRemainingMs` | the same card with the big 44/600 figure now the remaining lead-in seconds `5 … 1` from the core's `leadInRemainingMs` (one number per second, no UI timer — v0.1.8), the frozen `ELAPSED` time moved into the caption line (`ELAPSED 37:30`), the 13/400 context line, the five-segment lead-in track (`n` of 5 lit) and ONE full-width disabled primary slot `Resuming in n` — no secondary, no close, **no cancel control** (LIVE-12) |
| free ride (WKT-26) | `live.freeRide`, `elapsedMs`, `live.gearLevel` | greyed gauge, no progress bar (detached), no control band, no overview; the two remaining-time rows become `ELAPSED` and `RESISTANCE` (SIM gear `n / 9`, `N.A.` when null); header `Free ride` / `Manual resistance`; switch shows SIM; bar `Pause` only |

**`ScaleStepper`** (`cmp / scale-stepper`, 190 × 56, `State = default | at min
| at max`): label, `− | value % | +` group, no bounds line (the ride band has no
second line of air). Props `label`, `value`, `unit`, `min`/`max` (50…200),
`step`, `can-decrease` / `can-increase` (tri-state: the ride passes the DTO's
`canScaleDown` / `canScaleUp`, absent the bound derives from value vs
min/max), `decrease-name` / `increase-name`; one bubbling `sb-action
{ name, delta }` per press, a native disabled button at a bound with no error
text (WKT-08/WKT-29). The value resolves from `--type-metric-medium` (32/600,
style guide §16 binding — the master draws 24/600, the same call `Stepper`
makes and records); the bound glyph dims to `--color-text-disabled`.

**`DialogForm` additions (UI-13)**: a `bodySlot` getter — the master's body
slot, a region under the text body line the calling screen fills with its own
board (DSN-14's frozen figure, context line and lead-in track; `render()`
never clears it) — and a `primary-disabled` boolean attribute (the resuming
card's `Resuming in 3` slot). The paused card recolours the dialog's
`sb-button-secondary` slot to `--color-status-warning` from `Workout.css`
(DSN-14: the warning token, not danger red), so `ButtonSecondary` keeps its
contract emphasis everywhere else.

**Recorded conflicts (PR body).**

- **Switch position and target readout.** Card UI-13 puts the
  `SegmentedControl` "in the bottom control zone (DSN-04: 176 × 40, 10 px
  above the action row)". That is the pre-2026-12-14 `04` frame: the 78 px
  band above the bar cannot hold both the 56 px stepper and the 40 px switch.
  WKT-29 (the binding requirement, revised 2026-12-14) and
  `fixes-2026-12-14-scale-stepper.md` move the switch into the header and the
  target into the band beside the stepper; the master is followed, and
  UI-12's header target block left `RideHeader` (its props are removed).
- **Action bar component.** Card UI-13 names `BottomBarThreeAction` with a
  `Back`/exit-guard slot. LIVE-12 says the phone carries no back control (back
  is the platform gesture), WKT-12 allows one block action and the 2026-12-15
  `04` master carries one `bottom-bar-2` (`Next` | `Pause`); the bar is the
  two-slot master and the guarded mid-workout exit is UI-22's `DialogDanger`.
- **Free-ride progress bar.** LIVE-11 asks for a neutral elapsed bar, WKT-26
  and the `07` frame draw none; UI-13's card says "no zone bar", so
  `<sb-zone-progress-bar>` is detached on a free ride. The component still
  renders the neutral form for a screen that wants it.
- **Segmented height.** The `04` master draws the switch 176 × 40; the
  `SegmentedControl` follows the workout-density control height (56 px, NFR-63
  44 px floor; the 40 px analysis track uses the hit-target pseudo-element).
  The ride screen keeps the component's 56 px in the 56 px top row and fits
  the 390 × 844 frame without a scrollbar (measured: header 16…72, gauge
  88…368, bar 384…396, stats 412…676, band 677…745, bar 755…844).
- **Live commands.** Pause, Continue, Next, the scale steps and the mode
  change emit `sb-action` with their detail; the BE-06 command wrappers
  (`pause`, `resume`, `next_block`, `step_scale`, `finish_ride`) and the
  mid-workout switch arrive with UI-22, so no `ipc.ts` wrapper or fixture is
  added here.

**Helpers exported from `Workout.ts`** (tested in `Workout.test.ts`):
`isFreeRide`, `headerBlockName`, `headerTargetLabel`, `targetReadoutW`,
`modeOf`, `liveToleranceW`, `metricLabel`, `pauseContext`,
`resumeSeconds`, `leadInLit`, `noticeTone`, `isActiveNotice`, `noticeSummary`,
`WORKOUT_ACTIONS` and `LEAD_IN_SEGMENTS`.

Tests: `src/screens/Workout.test.ts` (the UI-13 groups: the header switch and
its route-free emit, the target readout and stepper bounds from
`canScaleUp`/`canScaleDown`, scale step emits and bound silence, `Next` +
`Pause` with no `Previous` in the DOM anywhere, the paused card's frozen
elapsedMs under fake timers, `End workout` one-action routed emit, `Continue`,
the resuming countdown with its disabled slot and no cancel control, the
frozen clock through 5 → 1 s, the free-ride variant's detached bar/band and
`ELAPSED`/`RESISTANCE` rows), `src/components/ScaleStepper.test.ts` (DOM +
stylesheet contract), the new `DialogForm` body-slot and `primary-disabled`
cases, `src/ride/RideHeader.test.ts` (title block, subtitle override, no
target block), `tests/workout-screen-css.test.ts` and the six-width
390 × 844 measurement above (no Playwright spec added — PW-01's harness branch
is not merged, as for UI-10/UI-11/UI-12).

## 04 Workout — notices: standing row, dialog and 8 s cooldown (UI-14)

The notice surfaces of 04 Workout (plan §3 order 18; NTC-01, NTC-02, NTC-04,
NFR-27, NFR-30, DSN-03) and three contract components landed here — **`Notice`**
(`cmp / notice-row`, `src/components/Notice.ts` + `.css`), **`NoticeDialog`**
(`cmp / notice-dialog`) and **`DialogShell`** (`cmp / dialog-shell`), all three
baseline entries removed.

| Surface | Source | Rule |
|---|---|---|
| gauge badge (`NoticeBadge`, UI-12) | `live.notices` | unchanged: up while a notice stands or is open, tone of the primary notice, count pill when more than one. Tapping it opens the running announcement again, or — once the announcement has cleared — asks for a fresh occurrence (one `sb-action { name: "reopen", noticeId }`) |
| standing status row (`<sb-notice>`) | `live.notices`, `standing === true`, open | the `Notice` row inside the **gauge's free lower band** (`fixes-2026-12-13-anchor.md`: 44 high at gauge-local 228, 8 px above the 280 px gauge box → `position: absolute; inset-block-end: 8px; inset-inline: 0`), absolutely placed, so a standing state never moves the gauge, the progress bar or the value rows. Attached only while it stands (gone when the record resolves); no cooldown, **no action slots**; a tap re-emits `sb-action { name: "reopen", noticeId }` |
| announcement dialog (`NoticeDialog` in `DialogShell`) | `live.notices`, `clearsAtMs`, `elapsedMs`, `actionability` | the shell is the fixed scrim + centred card (`min(frameW − 32, 406)`); a fresh occurrence (`noticeOccurrenceKey = id@raisedAtMs`) opens it by itself, the rider's scrim tap (`dismiss`, style-guide §18 "not now") closes it for that occurrence only, a tapped action slot (`pause` / `sim`) takes effect at once and steps the dialog aside. **Two fixed slots Pause then Sim, equal size**, while `actionability == "actionable"`; **no action group at all** while `"recoverable"` (the group is detached → zero buttons in the card) |
| 8 s cooldown | `clearsAtMs − elapsedMs` | recomputed from every 100 ms poll — the caption prints the whole seconds left rounded up (`Clears itself in 8 s · logs cleared automatically`) and the 2 px track fills `remaining / (clearsAtMs − raisedAtMs)`. Nothing the dialog does restarts, extends or freezes it (no dialog-owned timer at all); at `elapsedMs === clearsAtMs` the announcement is no longer live and the dialog closes by itself with no user action. While the DSN-14 pause card is up the dialog steps behind it and returns on resume if the 8 s still run |

**Components.** `Notice` (`cmp / notice-row`, 358 × 44, `Tone = danger | info |
success | warning`): one native `<button type="button">` row — 8 × 8 tone dot
at 8, 18, `label` 12/600 at 24, 5, `cause` 11/400 at 24, 25, `radius.none`
(style-guide §5); props `tone`, `label`, `cause`, `action`; one bubbling
`sb-action { name }` per tap. `NoticeDialog` (`cmp / notice-dialog`, 358 × 228,
column 24 + 66 + 44 + 12 + 2 + 4 × 12 + 2 × 16): head = 16 × 16 tone triangle
with the 12/600 `!` in `bg.canvas` + title 18/600; body 15/400 on
`text.secondary`; the two 44-high slots from a 2-column grid 8 px apart,
`radius.md`, emphasis only from `--action-primary-*` / `--action-secondary-*`
(NTC-04 — no hard-coded primary style); caption 11/400 over the 2 px track in
the tone colour; `role="dialog" aria-modal="true" aria-labelledby` the title;
props `tone`, `title`, `body`, `actionability`, `pause-name`, `sim-name`,
`countdown-ms` (null hides caption + track), `cooldown-ms`. `DialogShell`
(`cmp / dialog-shell`, 390 × 844): `position: fixed; inset: 0` host that paints
`--color-overlay-scrim` and centres a `cardSlot` capped at 406 px; a tap on the
scrim (never inside the card) emits `sb-action { name: dismissName }` (default
`dismiss`).

**Helpers exported from `Workout.ts`** (tested in `Workout.test.ts`):
`activeAnnouncement`, `standingNotice`, `noticeRemainingMs`,
`noticeCooldownMs`, `noticeCountdownSeconds`, `noticeOccurrenceKey`,
`NOTICE_COOLDOWN_MS` (plus `WORKOUT_ACTIONS.reopen/sim/dismiss`).

**Fixture set.** `FIXTURE_SETS` gained `notice` — `session-state-notice.json`
(the same ride with one actionable, standing warning notice raised at
`elapsedMs`, clearing 8 s later) — for the visual check and the PW-01 notice
box-stability helper: `?route=workout&fixture=notice`. The `standing` set
(`session-state-standing.json`, BE-11 follow-up) is the same record after the
8 s announcement cleared (raised 10 s before `elapsedMs`, cleared 2 s before),
so the dialog is closed and the standing row is the way back;
`reopen_notice` answers every set with a fresh occurrence at `elapsedMs`
(`clearsAtMs = raisedAtMs + 8000`, no `occurrences` field on the DTO).

**Recorded conflicts (PR body).**

- **Recoverable dialog's exit.** NTC-02 says the recoverable dialog shows
  "nothing but the description and a dismiss", style-guide §9 and the
  `DSN-03 · Recoverable — phone` frame draw a `Dismiss` control, and Q12
  forbids any action while the fault is recoverable. Card UI-14 is explicit —
  "two fixed slots Pause then Sim when `actionability == "actionable"` and
  **no action group at all** when recoverable", acceptance "recoverable
  renders zero action controls" — so the recoverable card renders no button
  at all and closes itself at `clearsAtMs` (or on a scrim tap). The DSN-03
  recoverable card is 358 × 228 at the master's fixed height; this card
  shrinks by the 56 px the detached action group occupied (content-driven
  height).
- **Caption copy.** The DSN-03 frames' phase/lifecycle captions (`Warm-up ·
  not recoverable — Pause/Sim`, `Clears in 5 s · escalated · logs cleared
  automatically`, `Auto-resolving · clears in 5 s · raised`) are not drawn:
  UI-14's card fixes the caption to `Clears itself in 8 s · logs cleared
  automatically`. `NoticeDto.phase`, `.tone` and `.state` stay unrendered here;
  the tone flag is UI-17's.
- **`DSN-03 · Resolved — phone` success row** (`1 cleared this ride`): a
  resolved record is neither standing nor announced, so the phone shows no row
  and no dialog for it (the badge's cleared token from UI-12 is the surface's
  only resolved state). Not in UI-14's scope.
- **`Notice` label step.** The contract record says `text-block/label` 12/600
  (`component-inventory.md` measured 13/600 on the 2026-12-12 variant
  masters). The contract wins: `--type-label` at 600.
- **Playwright.** The branch carries PW-01's harness (merged into `main` while
  this card was open; `main` was merged back in, see the PR body). The NFR-27
  box stability is measured by `e2e/notice.spec.ts` through
  `assertBoxesStable` at 390 × 844, the same spec asserts the two equal slots
  in the real layout and runs the workout route with a notice at the six
  widths; the DOM snapshot test in `Workout.test.ts` stays as the unit-level
  twin.

Tests: `src/components/Notice.test.ts`, `NoticeDialog.test.ts`,
`DialogShell.test.ts` (DOM + stylesheet contract), the UI-14 groups in
`src/screens/Workout.test.ts` (dialog open with copy and 8 s, the two slots in
order and equal size, slot tap emits and steps aside, recoverable = zero action
controls, the countdown closing at `clearsAtMs` with no tap, dismiss + badge
reopen without restarting the clock, fresh vs dismissed occurrence, the
standing row with no action slots, row removed on resolve, `reopen` + fresh
occurrence, badge reopen request, the box-identical open/closed snapshot, the
pause-card priority, and the helper maths), `tests/notice-components-css.test.ts`,
`tests/workout-screen-css.test.ts` and the notice fixture set in
`src/fixtures/transport.test.ts`.

Real-browser measurement (390 × 844, `?route=workout&fixture=notice`, headless
Chromium via `vite preview`): `scrollWidth 390 = clientWidth`, `scrollHeight
844 = clientHeight`; dialog card 358 × 208 at (16, 318) — centred
(y 318 … 526, centre 422); slots Pause 158 × 44 at (33, 427) and Sim 158 × 44
at (199, 427) (8 px apart); caption `Clears itself in 8 s · logs cleared
automatically`, track fill 100 %. Opening/closing by a real scrim click left
gauge-region (16, 88, 358, 280), gauge, progress bar (16, 384, 358, 12), stats
(16, 412, 358, 263.92), all five value rows, the control band and the action
bar pixel-identical — only `shellHidden` changed. The standing row rendered at
(16, 312, 358, 48) in the gauge's lower band (a wrapped cause grows the row
upward inside the free band, still clear of the gauge's ink at gauge-local
218).

**Merge with `main` (PW-01's harness).** `main` merged PW-01 (#44) and the RC
branches while this card was open; `main` was merged back into the branch
(the only textual conflict was the end of this README — both sections kept).
Running the now-present browser gate against the real screens found three
chain-level items that the stacked branches had never been measured against,
fixed here so the `browser` job is green:

- `ScaleStepper` value (`ui/src/components/ScaleStepper.css`): 32/600 at
  `line-height: 1` reported `scrollHeight 35 > clientHeight 32` at 390 px — the
  value's line box now follows the font metrics (`line-height: 1.1`), still
  inside the 44 px slot;
- `Gauge` (`ui/src/ride/Gauge.css`): the SVG stretched with its column and from
  600 px up the scaled readout overflowed its own box (`text.sb-gauge__value:
  scrollHeight 189 > clientHeight 160` at 768 px); the graphic now caps at the
  master's 358 px and centres, which is `responsive.md`'s own constraint
  ("gauge-graphic 358 wide, centred in the box");
- `e2e/smoke.spec.ts`: the placeholder-era route table (`sb-screen-header-phone
  h1` with the title `Workout`) and the unscoped `sb-empty-state` check were
  replaced by the real screens' headers (the ride header's `h1` is the running
  block's name, LIVE-01) and by the shell's own error slot
  (`sb-app-shell .sb-app-shell__error`).

`npm run e2e` (14 tests) is green locally against the built `dist/`.

## 05 Summary — stats, zone distribution, interval table (UI-15)

The first new screen since the shell (plan §3 order 19; WKT-23, PLT-16, ANA-11,
DATA-02) replaces the last placeholder module (`screens/placeholder.ts` + `.css`
are deleted; `app-shell-css.test.ts` keeps only `src/app.css`). Two contract
components landed here — **`ZoneRow`** (`cmp / zone-row`,
`src/components/ZoneRow.ts` + `.css`) and **`ZoneLegendItem`**
(`cmp / zone-legend-item`) — both baseline entries removed.

| Block | Source | Rule |
|---|---|---|
| header (`ScreenHeaderPhone`) | `finalised` | `Ride complete`, no back; the `Quit` **text action** in the trailing slot (the word is the glyph, `action-label`/`action-name` = `quit`) only once the ride is `finalised` (PLT-16, DATA-02) |
| six statistics (`__stats` > `__stat`, `data-stat`) | `durationMs`, `avgPowerW`, `maxPowerW`, `workKj`, `avgCadenceRpm`, `avgHeartRateBpm` | one under another in WKT-23 order — duration, average power, max power, work kJ, cadence, heart rate; a `null` source renders `N.A.` (never 0) and the row never collapses; 24/600 values under 11/400 overlines (52 px pitch, measured from the light 05 master) |
| zone distribution | `zones` (Z1 → Z7) | the **static** `<sb-zone-progress-bar static>`: one segment per zone in the DTO's order (a zero-time zone stays drawn), 2 px gaps, every segment floored at 2 px (style-guide §13 rule 4), **no completed overlay**; then the `ZoneLegendItem` key of the bar (one item per zone, `Z1 Active recovery` …), one `ZoneRow` per zone (`zone · time · share` on `bg.subtle` with the 4 × 14 zone chip and a share track), then the Sweet Spot line |
| Sweet Spot "of which" line (`__sweet-spot`, `data-band="ss"`) | `sweetSpot` | under the zone table, `of which SS · 20:30 · 41 %` (`mm:ss` + whole percent from `sharePermille`) in `--zone-ss` with the dashed key — **never an eighth segment**; not attached when `sweetSpot` is `null` |
| interval table (`__interval-table`) | `intervals` | six columns — Block, duration, target W, average W, average cadence, average HR — and **no deviation column**; the block is detached when `intervals` is empty (free ride); **the last block of the phone body** since 2026-12-29 (operator finding 6, v0.1.25: below the graph, details, devices and sync rows; the wide `main` column already ends with it) |
| footer | `finalised` | `Done` (`ButtonPrimary`) as the one primary action, full column width; the button is **attached only when finalised** (not merely hidden) |
| actions | `sb-action` | `done` and `quit` both emit `{ name, route: "home" }` and discard nothing (the ride is already saved, WKT-23); both are ignored while `finalised` is false |

**Components.** `ZoneRow` (`cmp / zone-row`, 358 × 44): the 4 × 14 zone chip at
the row's left edge, `name` 13/400 in `text.primary`, a 96 px share track
(96 at the 358 master, `minmax(0, 96px)` fluid) whose fill is `share-permille`
(0 … 1000 → 0 … 100 %), `time` 13/400 in `text.secondary`, `pct` 13/600 in
`text.primary` right-aligned, on `color.bg.subtle` with a 1 px
`color.border.subtle` divider; props `zone` (`data-zone`, seven explicit colour
rules for chip + fill in the power palette, neutral fallback, plus the five
heart-rate band words `h1` … `h5` on `zone.h1` … `zone.h5` with the same
fallback), `name`, `range` (the optional second label line of the heart-rate
band variant, `93–111 bpm`; hidden when empty — the power row stays one line),
`time`, `pct`, `share-permille`. `ZoneLegendItem` (`cmp / zone-legend-item`, 140 × 20): an
8 × 8 swatch (master 0, 6) + `label` 11/400 (`--type-caption`) in
`text.secondary`, one item per zone, the 140 + 8 px pitch laid out by the
screen (wraps into rows on the phone); an emptied label hides swatch and label
together. `ZoneProgressBar` gained the `static` mode: a geometry branch that
keeps every input zone (zero duration included), sets every `completedPermille`
to 0 and never draws the completed sheet; `data-state="static"`; the stylesheet
floors `.sb-zone-progress-bar[static] .sb-zone-progress-bar__segment` at
`min-inline-size: 2px`.

**Strings.** `components.zoneRow.{name,time,pct}` (the master samples),
`components.zoneLegendItem.label` (`Z1 Active recovery` — the master's `Z1
Recovery` is a placeholder, master-gaps "Zone legend"), and the
`screens.summary` group: `zonesLabel`, `intervalsLabel`, `stat.*` (the six
overlines), `sweetSpot`, `column.*` (the phone table's DSN-05 Blocks-sheet
headers `Block / Dur / Target / Avg W / Cad / HR`) and `columnName.*` (the full
WKT-23 names, each header's `aria-label`). Labels are uppercased by CSS, so the
DOM text stays sentence case (SectionLabel convention).

**Fixture.** `ui/tests/fixtures/summary.json` answers the new `ride_summary`
wrapper (`ipc.ts`; the command name BE-06 fixes, RC-03's `SummaryDto`): the
same ride the other fixtures describe — `Sweet Spot 3 × 10`, 50:00, FTP 225,
7 intervals (targets 149 / 203 / 135 / 203 / 135 / 203 / 113 W), stats 171 W /
207 W / 512 kJ / 87 rpm / 142 bpm, seven zones summing 3000 s and 1000 ‰ (z1
360 s, z2 840, z3 1620, z4 120, z5 48, z6 9, z7 3 → z6/z7 exercise the 2 px
floor), Sweet Spot 1230 s / 410 ‰, an 11-point graph, the two devices and the
`notConfigured` sync row. `transport.test.ts` expects `ride_summary` in the
wrapped-command list and uses `finish_ride` as its unfixtured example.
`ui/src/lib/format.ts` gained `formatCadence`, `formatHeartRate` and
`formatSharePercent` (per-mille → whole percent).

**Recorded conflicts / decisions (PR body).**

- **The laps sit at the bottom of the phone page (2026-12-29, operator finding
  6, v0.1.25).** The operator: *"Please move the laps at the bottom of the
  page"*. `summaryBodyBlocks` pushes the one `parts.intervals` element last —
  stats → zones → graph → details → devices → sync → intervals — in live and
  historical (stored) mode; the free-ride rule is unchanged (no interval block
  without `intervals`, so the sync block then closes the body). The wide L04
  `mainBlocks` order (chart → details → zones → intervals) already ended with
  the interval table and is unchanged. Columns and copy are untouched; the
  body-order assertions live in `Summary.test.ts` (compact live, historical,
  free ride, wide columns) and `e2e/summary.spec.ts` (document order plus the
  measured box below the sync block). WKT-23 / DSN-05 in
  `docs/requirements.md` record the order.

- **Quit's place.** `structure-matrix.md`'s 05 row draws the header's
  `Details ›` text action and a 56 px footer bar with `Quit` 132 outline +
  `Done` 210 primary — a snapshot from before PLT-16/WKT-23 were applied. The
  card (and WKT-23) put **`Quit` in the header** as the text action and `Done`
  as the one primary: the header carries `Quit`, the footer only `Done`, and
  with the secondary slot gone the primary takes the full column width (P1,
  358 × 56) like `GO` and `Continue` on the other single-action footers. The
  master's `Details ›` action (the drill-down to L11) is not part of v0.1's
  phone summary and is not drawn.
- **The 05 frame has no zone table and no interval table** (coverage matrix:
  "No zone table, no interval table, no device line"). Card UI-15 and WKT-23
  require both, so the screen composes them from the two design sources that
  do draw them: the **DSN-05 Zones — phone** frame for the `ZoneRow` stack
  (358 × 44 rows at pitch 44) and the **DSN-05 Blocks sheet — phone** for the
  interval table (headers BLOCK / DUR / TARGET / AVG W / CAD / HR, bare
  numeric cells, divider rules). The phone headers are the sheet's short
  labels; the full WKT-23 column names ride on each `<th>` as its
  `aria-label`. Column shares (`35 / 13 / 17 / 15 / 10 / 10 %`) were fitted to
  the measured text widths at 13/400 and 11/600 so all six headers and all
  seven rows stay on one line at 390 px (auto layout broke "150 W" and
  "AVG W" mid-word).
- **Legend key on the phone.** `ZoneLegendItem` is the DSN-04 laptop chart
  key; card UI-15 names it as the summary's key. It sits directly under the
  stacked bar (2 per row at 390, 7 on one row from 1200 up), so the bar's
  colours are readable without colour alone (ANA-11 rule 2).
- **Stat overlines.** The master reads `DURATION · 50:00 REC · 14:12 PAUSED`;
  RC-03's `SummaryDto` carries only `durationMs` (no recorded/paused split),
  so the row prints the duration alone (`50:00` / `h:mm:ss`).
- **No export, no load, no NP/IF/TSS, no gap list** — DATA-05 is v0.2 (Q18 = a,
  DATA-14, WKT-23); a DOM test sweeps the rendered text for them.
- **`Done` before finalise.** Both actions are gated twice: not rendered and
  not routed while `finalised` is false (PLT-16 "appearing only once the ride
  has been finalised").

**Tests.** `src/components/ZoneRow.test.ts` and `ZoneLegendItem.test.ts` (DOM
+ stylesheet contract), the `UI-15` groups in `src/ride/ZoneProgressBar.test.ts`
(static geometry, zero-time zones kept, no completed overlay, `data-state`),
`src/screens/Summary.test.ts` (the read, the six stats in order, `N.A.` for
every null, the seven bar segments Z1 → Z7 without overlays, the legend key,
the zone rows, the SS line under the table and never a segment, no SS line
when `null`, the six named columns with no deviation column, interval rows and
`N.A.` cells, no interval block on an empty list, Quit/Done only when
finalised and both routing home, the stray action ignored before finalise, no
export action, the helpers, error/retry, late answer after unmount, `update()`),
`tests/summary-screen-css.test.ts`, the format additions in
`src/lib/format.test.ts`, and `e2e/summary.spec.ts` (PW-01).

**Real-browser measurement** (390 × 844, `?route=summary&fixture=default`,
headless Chromium via `vite preview`; the horizontal layout viewport is 375
because of the scrollbar): `scrollWidth 375 ≤ innerWidth 390`, no clipped text
box anywhere, `scrollHeight 1528` (the screen scrolls; the footer sits at the
end of the flow). Header 72 high (title 24/600 + the 56 px `Quit` hit target at
x 303 … 359); stats 343 × 310 at y 88 (six rows, 52 px pitch); bar 343 × 12 at
y 454; legend 343 × 112 (4 rows of 2); zone rows 343 × 44 flush; Sweet Spot
line 343 × 18 at y 922; interval table 343 wide, header 31 high, rows 35 high
(one line each, nothing wrapped); the z6 and z7 bar segments sit on the 2 px
floor; `Done` 343 × 56. `e2e/summary.spec.ts` measures the bar's seven
segments, the 2 px gaps and widths at 390 and 1200, the SS line below the zone
table, the six table columns, the 44 px `Quit` target and that a tap on `Done`
lands on Home.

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
| `e2e/layout.ts` | the shared NFR-63 helper, the NFR-27 box-stability capture, the NFR-50 text-scale helper (`applyTextScale`) and the NFR-55 accessibility-tree reader (`collectAccessibilityTree`) |
| `e2e/smoke.spec.ts` | boot with no console error, one `sb-action` home → choose, the five routes at the six widths (each route names its header selector and h1: `sb-screen-header-phone h1` on home / choose / preRide / summary, `sb-ride-header h1` with the running block's name on workout — LIVE-01/LIVE-04) |
| `e2e/cluster.spec.ts` | Cluster-Sync-MVP + CS-12/CS-14: the six-width gate on every cluster fixture set (the CS-14 session sets included), the wide/compact rows, the session rows of the mirrored member, the drop rule and the record-only inventory |
| `e2e/notice.spec.ts` | UI-14: the notice dialog's two equal slots and its 8 s caption, the NFR-27 box stability around opening/closing it (`?route=workout&fixture=notice`), and the workout route with a notice at the six widths |
| `e2e/summary.spec.ts` | UI-15/UI-16: the summary statistics, zone table and SS line, the interval table's six columns, the ride graph, devices line and sync row, `Quit`/`Done` (`?route=summary&fixture=default`) |
| `e2e/tones.spec.ts` | UI-17: the polled `countdownStart` + `intervalBoundary` signals sound the five beeps once (a recording `AudioContext` installed by `addInitScript`, the shell's own 100 ms poll advanced with Playwright's clock), beside the screen's remaining times and progress bar, with no `<audio>` element (`?route=workout&fixture=tones`) |
| `e2e/layout.spec.ts` | the gate bites: a fixture with a 1 px overflow, clipped text and a 40 × 40 px control fails the helper |
| `e2e/cluster-session.spec.ts` | CS-14: the ride's role slot and chip strip on every member state, the acknowledgement rule (spinner, quiet `Not applied` notice, screen unchanged), the cluster notice and its queue behind an open core notice, the same controls on both members, the NFR-55 accessibility-tree sweep and the NFR-50 box measurement at 100 % and 200 % text |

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
movement. UI-14 calls it around the notice dialog (`e2e/notice.spec.ts`: the
standing row on, the badge opens the running announcement, a scrim tap closes
it — gauge, progress bar, value rows, control band and action bar keep their
boxes to 0.01 px); the ride screen behind it
must keep 0 px movement (NFR-27).

### Rules for `e2e/`

* the harness sits outside `ui/src`, so `scripts/check-token-usage.py` does
  not scan it — it still carries **no colour literal and no unresolved
  `var(--…)`**, and it never touches `window.__TAURI__`;
* type-checking covers `e2e/` through `ui/tsconfig.json` (`npm run check`);
* specs never sleep (`waitForTimeout`): they wait on a visible locator or an
  `expect` — the Playwright config keeps `retries: 0`.
### The version in the footer — `src/version.generated.ts`

The Settings screen footer shows the app name and the version the build was cut
from (`StatsBiker Version <version>`, v0.1.3: it was the app shell footer on
every route before and now closes the Settings screen only, where the
`09 Settings` frame draws it).
The version is **never** typed in the UI: it comes from the one version source,
`[workspace.package] version` in the root `Cargo.toml`, via
`ui/src/version.generated.ts` — a generated file (never hand-edit it) written by

```sh
python3 scripts/export-version.py           # from the repository root
python3 scripts/export-version.py --check   # CI: fail if it is stale
```

so the footer, the `statsbiker --version` flag and the release tag `vX.Y.Z` all
name the same number. `ui/tests/version-source.test.ts` pins the wiring: the
export equals `Cargo.toml`, and neither `tauri.conf.json` nor `package.json`
carries a second `version` field.

## Interval signals and the warm-up notice tone (UI-17)

`src/lib/tone.ts` synthesises every tone with WebAudio — no audio file, no
build asset, no `<audio>` element and no import at all (the module depends on
the DOM and WebAudio only). The 04 Workout screen feeds it each 100 ms poll's
`live.signals` and `live.notices` from its `dto` setter, and `mount()` resets
it: a mount is a fresh ride.

| `SignalDto.kind` | Sounds | Category |
|---|---|---|
| `countdownStart` (interval ≥ 16 s) | four short beeps on 880 Hz, 100 ms each, spaced by the signal's `beepIntervalMs` (1000 ms; `beep beep beep beep`) | `countdown` |
| `shortCountdownStart` (interval ≤ 15 s) | one short beep (`bip`) | `countdown` |
| `intervalBoundary` | one long beep on the boundary tone 1320 Hz, 450 ms | `countdown` |
| `workoutEnd` | one long beep on the boundary tone | `workoutEnd` |
| `noticeTone` | one 300 ms notice beep on 660 Hz, only while the linked notice is `phase: "warmup"` with `tone: true` | `notice` |

A ≥ 15 s interval is therefore five beeps (four short from the countdown start
plus the long boundary beep) and a short interval two (`bip` + boundary). The
long beep is played when the core's `intervalBoundary` signal arrives — never
scheduled by a UI timer — so it lands on the core's boundary. Every beep has
its visual counterpart already on the 04 Workout screen (the interval
remaining time and progress bar, the summary opening, the notice dialog/badge/
row), so a muted ride loses nothing (NTC-03, NFR-29).

The three category flags (`countdown`, `workoutEnd`, `notice`) persist in
`localStorage` under `statsbiker.audio.categories` (JSON booleans, all on by
default, malformed or missing → on). There is no settings screen in v0.1:
`readAudioFlags` / `writeAudioFlags` / `TonePlayer.setFlag` are the seam a
later surface calls.

Signals are consumed once. Each `SignalDto` carries the core-minted, ride-unique
`id` (`<kind>-<counter>`); `signalKey(signal)` is that id, so a duplicate inside
one poll or the same snapshot polled twice never plays twice, and a signal that
arrived while its category was off does not replay when the category comes
back on. The countdown timing also comes from the DTO (`countdownMs`,
`beepIntervalMs`), so the module owns no beep-spacing constant; a
`countdownStart` without valid `beepIntervalMs` stays silent rather than
guessing a gap. Silences are silent but consuming: a `work`-phase notice, a
`noticeTone` whose notice is not in the poll or has `tone: false`, a runtime
without `AudioContext` (happy-dom) and a context that rejects resume or node
creation all consume the signal and emit nothing.

Gap recorded in the PR body: there is no settings surface for the three
category flags yet (the flags exist for that later screen).

Tests: `src/lib/tone.test.ts` (patterns, flags, notice gate, consumed-once,
reset and the silent paths against a fake AudioContext in
`ui/tests/fake-audio.ts`), `tests/tone-module.test.ts` (source contract: no
import, no audio file, no `<audio>`), the `UI-17` group in
`src/screens/Workout.test.ts` (poll → tones wiring and the visual pairing),
`src/fixtures/transport.test.ts` for the `tones` fixture set, and
`e2e/tones.spec.ts` (PW-01).

## Wide chrome and L01 Workouts (UI-18)

At the NFR-63 wide breakpoint (`(min-width: 1200px)`, read through
`window.matchMedia` — never a layout-width read) the shell renders the
contract `LaptopShell` (`<sb-laptop-shell>`) around the `home`/`choose`
routes, sets `data-density="analysis"` on `<html>` and `data-layout="wide"` on
the shell. The laptop has no Home (Q15 = a): both routes mount the choose
screen's wide block, L01 Workouts, in the shell's content slot.

| Piece | Contract / geometry |
|---|---|
| `NavRail` (`<sb-nav-rail>`, `ui/src/components/NavRail.ts`) | five native-button items `Ride · Workouts · History · Devices · Settings` (icon + label), active = 3 px `accent.brand` leading bar alone + `aria-current="page"`; foot caption and device rows (dot + word; the athlete line was removed in v0.1.6 until a Settings name option exists); emits `sb-action { name: "nav", item }`; `collapsed` adds `.sb-nav-rail-collapsed` (64 px icon rail, 240 px expanded) |
| `LaptopShell` (`<sb-laptop-shell>`, `ui/src/components/LaptopShell.ts`) | nests the `NavRail` and the wide `ScreenHeader` (title, subtitle, menu slot) above its `contentSlot`; collapses the rail below 1440 px from the `(min-width: 1440px)` media query via the rail's class |
| L01 block (`ui/src/screens/ChooseWorkout.ts`, `data-layout="wide"`) | the library DTO as one full-width block of groups (120 min reads `2 hours` as the frame draws it) with 56 px native-button rows (name + meta + description, thumbnail right; 72 px since v0.1.3); with a row opened the list keeps its 640 px column and the detail panel takes the remaining width (`minmax(0, 640px) minmax(0, 1fr)`; 488 at 1440, 968 at 1920; the 1152 px R2 cap is gone since v0.1.6) with the same `openWorkout` / repeat stepper / `Choose` actions as UI-09; the shell's 24 px content inset is the only side margin |

`ScreenContext.wide` selects the block and `ScreenContext.setHeader` lets the
wide screen report its header copy (title `Workouts`, subtitle
`5 sessions · 30 to 120 min` from the library DTO). The compact/medium
composition below 1200 px is unchanged.

v0.1.6 removes the rail-foot athlete line (`Xy8000`) and the divider that only
separated it from the device block: the foot is the `Devices` caption plus the
device rows, and the `athlete` prop and `components.navRail.athlete` string are
gone. This follows the operator's v0.1.6 feedback; the frozen Penpot master
(`docs/design-system/component-contract.json`, `rail-foot/athlete`) still lists
the layer and is not edited while Penpot is out of the infrastructure. A later
Settings option can bring a user-chosen name back (follow-up card).

Recorded conflicts (PR body): L01 frame rows are 108 px with three text lines,
the card says 56 px rows (implemented 56 px with the description on the second
line); the frame's filter chips and `Start`/`Free ride` buttons have no DTO or
card backing (the card fixes the UI-09 `Choose`/repeat actions); style-guide
§19 draws 40 px rail items, the NFR-63 44 px floor stretches them via
`--density-target-min` and the wide `Choose` primary to 44 px so the Playwright
gate measures valid targets; the full-profile repeat count and the Stepper
value got an explicit line box (`line-height: 1` / `1.125`) because the browser
gate measures SVG/text boxes at analysis density.

Tests: `src/components/NavRail.test.ts`, `src/components/LaptopShell.test.ts`,
the UI-18 groups in `src/screens/ChooseWorkout.test.ts`, `src/app-wide.test.ts`,
`tests/choose-workout-css.test.ts` and `e2e/wide.spec.ts` (PW-01).

## Wide L02 Ready to ride (UI-19)

`preRide` joins `WIDE_ROUTES` (UI-19): at ≥ 1200 px the same
`<sb-screen-pre-ride-check>` draws its L02 composition inside the `LaptopShell`
(`data-layout="wide"`), with `data-density="analysis"`, the rail's `Ride` item
active and the `ScreenHeader` back chevron (`LaptopShell.back`, following the
route table's `preRide → choose` edge). The screen reports the header copy
through `setHeader`: `Ready to ride` and the subtitle
`2 sensors ready · ERG` (ready device count from the DTO + the control mode in
force).

| Piece | Contract / geometry |
|---|---|
| cluster section (`__cluster`) | the same cluster state (issues 696/736) as the third card of the side column, below the devices (`__wide-side > :last-child`, same surface-card geometry as `__devices`): `SectionLabel` `Cluster` over `word · role · quorum chip` from `clusterHeadWords()`, `no session` + caption instead of role/chip, quorum chip `data-held`; a tone mark (`data-tone`, 6 px dot or the shared busy ring for `joining`/`syncing`, `aria-hidden`) in front of the untoned word; best-effort 100 ms `cluster_state` poll (`CLUSTER_POLL_MS`); accessible text `Synced · Main · Quorum 1 of 2 · pair` (issue 716) |
| check column (`__wide-check`, 640) | the shared four-button FTP stepper (`<sb-ftp-stepper>`, `ui/src/lib/ftpStepper.ts` — the same component the Settings FTP dialog mounts): four labelled native step buttons **−5 / −1 / +1 / +5 W** (`aria-label` `Decrease/Increase FTP by n W`, 44 px targets) around the 86 px value slot, the label carries `· defaults to 200 W` while `ftpIsDefault` (WKT-16); each button is disabled once its delta cannot move the value (the `ftpMinW` / `ftpMaxW` bounds, WKT-08 — nothing emitted there). Neither a bounds line nor an `effective FTP` line is drawn (operator decision 2026-12-20: the internal 150–400 W range stays invisible; the effective-FTP line is dropped) — only the FTP control and the UI-10 `MODE` block; no contract `Stepper` is mounted, there is **no SCALE control** (operator rule 2026-12-20: every new ride starts at 100 %) and no `MAX HR` row (Q19 = a) |
| side column (`__wide-side`, 488) | plan · devices · cluster (third child): the plan panel (plan name + summary cells, read-only WKT-07), the devices block (`DeviceRow` lines, 48 px compact rows per issue 737 + §8.6 missing-metric sentences; the L02 frame's 56 px table rows are not re-created) and the cluster card (`__cluster`, the row above) |
| GO row | the UI-10 `GO` primary, 200 px at the right edge (44 px analysis target floor) |

The control writes through `ipc.ts`'s `saveSettings(patch: SaveSettingsDto)` →
`save_settings`: the generated `SaveSettingsDto` is a partial patch of the base
FTP in whole watts (`{ ftpW }`) — since 2026-12-20 it carries **no start-scale
field** (every new ride starts at 100 %; a legacy `startScalePercent` parses
and is ignored). The answer is the rebuilt `PreRideDto`. A press emits one
`sb-action { name: "ftpDecrease" | "ftpIncrease", delta }` and immediately
sends `{ ftpW }` — one `save_settings` per click, the step is the WKT-16
confirmation — and the screen re-renders `effectiveFtpW` / `ftpIsDefault` from
the command's answer (no domain arithmetic in the UI, ADR-0006). The newest
request wins (token-guarded); a refused save reverts to the stored value and
shows the inline alert `Could not save the setting (…)`. An explicit cancel
(`sb-action { name: "cancel" }` or `cancelEdits()`, also called by `unmount()`)
discards the pending edit and ignores its late answer without another store
write. The compact/medium composition stays read-only.

Recorded conflicts (PR body): the L02 frame draws three steppers (`FTP`,
`MAX HR`, `scale`); Q19 = a removes the `MAX HR` row and the 2026-12-20
operator rule removes the start-scale row/stepper, so the wide check holds the
one FTP control — a screen-owned composition rather than the contract `Stepper`
(operator report 2026-12-20: ±5 W alone was too coarse, so ±1 and ±5 sit beside
the value; the contract `Stepper` stays untouched for the repeat count on
Choose). The frame draws a devices table (Category · Device · Status) in the
right column; the card asks for the **plan panel beside the check**, so the
side column holds the plan panel and the devices block (DTO-backed `DeviceRow`
lines at 48 px per issue 737, not the hand-drawn Category column). The frame's `Back` text action is
the `ScreenHeader` back chevron (the shell owns the header on the laptop).
PLT-15 allows only GO, the mode control and the steppers to be pressable, so
the WKT-16 cancel arrives as an `sb-action` / `cancelEdits()`, not as a button.
The FTP bounds are 150 / 400 W (the operator decision 2026-12-20 raised the
upper limit from 300 to 400 W, internal only — the earlier `cmp / stepper`
master range `150 – 300 W` is superseded on the screens), carried on
`PreRideDto` as `ftpMinW` / `ftpMaxW` and never displayed; the `save_settings` contract is
pinned in `sb-ipc` (`SaveSettingsDto` request → rebuilt `PreRideDto` answer).
At analysis density the shared 40 px `SegmentedControl` track is stretched to
the 44 px floor on the wide screen (as in UI-18); the step buttons are 44 px
by their own CSS.

Fixtures: `ui/tests/fixtures/save-settings.json` answers `save_settings` with
FTP 230 W, the always-100 % start scale and effective FTP 230 W (the default
fixture set).

Tests: the UI-19 groups in `src/screens/PreRideCheck.test.ts` (wide layout,
the four labelled buttons and their order, one save per click with each delta,
150/400 W bounds, cancel, refused save, stale answer, guard branches),
`src/app-wide.test.ts` (L02 in the shell, header, rail, back),
`src/components/LaptopShell.test.ts` (back prop), `tests/pre-ride-check-css.test.ts`,
`src/fixtures/transport.test.ts` and `e2e/wide.spec.ts` (L02 at 1200 / 1440 /
1920 px, four buttons and no SCALE / 105, step → `save_settings` fixture,
mode → header subtitle).

## Wide L03 Ride (UI-20)

`workout` joins `WIDE_ROUTES` and is the first **full-bleed** route
(`WIDE_FULL_BLEED_ROUTES`): at ≥ 1200 px the ride owns the canvas — no
`LaptopShell`, no `NavRail`, no `ScreenHeader` — and the same
`<sb-screen-workout>` draws its L03 composition (`data-layout="wide"`) with
its own `RideTopbar` under `data-density="analysis"`. Below 1200 px the compact
`04` gauge screen is unchanged and carries **no chart element at all**
(Q16 = a). Both compositions render from the same polled `SessionStateDto` and
emit the same `sb-action`s (`pause`, `resume`, `next`, `end`, `scaleDown`,
`scaleUp`, `mode`, plus the wide `exit` and `window`).

| Piece | Contract / geometry |
|---|---|
| `RideTopbar` (`<sb-ride-topbar>`, `ui/src/components/RideTopbar.ts`) | the laptop ride header: exit glyph button (`aria-label`, emits `sb-action { name: exit }` — never navigates itself), the workout name as the `h1`, the nested contract `ScaleStepper` (hidden on a free ride, WKT-29). No clock lives in the topbar (style-guide §19) |
| stats column (`__wide-stats`, 360) | `StatPower` (64/700 power + the delta line `+15 W · effective FTP 225 W`), `StatTarget` (`TARGET · Z3 · ENFORCED IN ERG` / `20 % HOLD` over `writtenTargetW`, zone chip), `StatTrio` (HR · CADENCE · INTERVAL LEFT with `of 10:00`; free ride: RESISTANCE), `CurrentBlock` (name, `203 W · 90 % FTP`, 2 px progress). No target / block on a free ride |
| chart column (`__wide-chart`, 984) | contract `ChartPanel` (`BP = wide`, label `Live ride graph`, meta = the window span line; the `Power (W)` caption is hidden — the plot's own vertical axis titles carry the unit) wrapping `<sb-ride-graph>`, then `OverviewStrip` under it. The column and the card fill the window height (the plot's height is measured, 340 px floor). A free ride shows the neutral elapsed panel instead — no graph (WKT-26) |
| `RideGraph` (`<sb-ride-graph>`, `ui/src/ride/RideGraph.ts`) | uPlot through `ui/src/ride/uplot.ts` only: **exactly two y axes** — left `Power (W)` from 0 W with horizontal gridlines (actual power solid), right `Heart rate (bpm)` with ticks only and no gridlines; no third axis, cadence never plotted (LIVE-02, LIVE-10). The plan area is one fill series per contiguous same-zone run, tinted `--zone-zN-fill` (the zone token at 20 % over the surface, style-guide §13 rule 6) and broken exactly at zone boundaries (LIVE-03); the white dashed target line was removed at the operator's request (2026-12-19, recorded departure from LIVE-03). The live playhead marks the current elapsed time inside uPlot's plot box (`.u-over`): a bare 2 px line without a knob (operator report 2026-12-20). The 10-minute window keeps a 30 s look-back (now sits 5 % inside the left edge, clamped to 0:00 at the workout start), and the switch at the band's right end reads `10 min` and `Full workout` (the old form compared `min(10 min, workout)` with the workout's own length (`10 min` \| `50 min`), and a workout within the rolling window has no switch at all. The whole-ride x axis is a round-minute scale capped at 7 ticks (`0:00 5:00 … 30:00` for a 30-minute plan, `0:00 10:00 … 50:00` for 50 minutes; `do not add too many`); a rolling window anchored at now, a span that is not whole minutes or one without a fitting step falls back to six even splits |
| reserved notice rail | the chart's 56 px top band is reserved in every state and filled by the screen through `railSlot()` (`railSlot` / `ChartPanel.plotSlot` pattern — render() never clears it): one `Notice` row (standing notice first), an `N open` queue count and the two fixed slots Pause then Sim only while actionable; **no dialog on the laptop** (NTC-02). The band never changes height, so the stats column and the chart keep their boxes across the five rail states and the paused overlay (NFR-27) |
| `ChartPanel` (`<sb-chart-panel>`, `ui/src/components/ChartPanel.ts`) | variant family `BP = compact \| medium \| wide` (`data-bp`), `label` / `meta` / `axis-unit` text lines with `""` hiding each, and the `plotSlot()` the calling screen mounts its chart into (contract note: no plot layer of its own) |
| bottom bar (`__wide-bar`) | the one ERG\|SIM `SegmentedControl` (style-guide §20 rule 2) sits at the bar's right end (issue #789): the bar has three children `[sb-bottom-bar-two-action.__actions, div.__chips, div.__wide-bar-end]`, `Pause` (primary) leads at the left edge and `Next` beside it, all controls share one 44 px line (`min-block-size: var(--density-target-min)`). The actions box is `flex: 1 1 0` + `min-inline-size: max-content` (overrides `.sb-bottom-bar`'s `min-inline-size: 0`, keeps the Pause 200 / Next 132 slots at the 44 px floor at 1200 px); `.sb-screen-workout__wide-bar-end` is the right cluster `[sb-scale-stepper \| sb-stepper, sb-segmented-control]` with `display: flex`, `flex: 0 0 auto`, `min-inline-size: max-content`, `justify-content: flex-end`, `gap: var(--space-4)`, and grows to `flex: 1 1 0` only while the chips are shown (`.sb-screen-workout__chips:not([hidden]) ~ .sb-screen-workout__wide-bar-end`) so both side clusters are equal and `div.sb-screen-workout__chips` (`justify-content: center`, wrapped rows centred) sits on the bar's true midpoint; the stepper carries `margin-inline-end: auto` inside the cluster (16 px right of the chips) and the one ERG\|SIM switch keeps the bar's 24 px end inset; with the chips hidden the end cluster stays content-sized and the bar right-anchors as before. Issue #733's even-16-px-step / right-anchored-group rule (`flex: 1 0 auto` actions box) and the v0.1.6 "beside the mode switch" wording are superseded by #789 (stepper right of the centred chips, mode switch rightmost). The secondary slot is pinned to the master's 132 px constant (NFR-30); the switch track takes `--color-border-strong` on the bar (its border-as-fill `color.border.surface` matches the bar's own `bg.surface` fill) |
| paused state | the same DSN-14 card (`DialogForm`, 406 px, centred) over the frozen wide screen; the frozen screen keeps its target cell at the 20 % hold and its delta line (measured against the plan target — dropping it would move the power cell 24 px) |

The live trace and the plan watts come from the read DTO. `live.graph.samples`
(`LiveSampleDto`: `tMs`, `powerW | null`, `heartRateBpm | null`; cadence is
never included, LIVE-10) is bounded and already decimated/windowed to the plan
span by the core, so the screen hands it straight to `<sb-ride-graph>` and
keeps **no 1 Hz buffer** — a missed poll or a reload loses nothing the DTO
does not already carry. The plan segments are `live.overview[].targetW` (the
core computes each block's watts against the ride's effective FTP; a ramp's
target is the endpoint mean) and the `CurrentBlock` line reads the same field
(`203 W · 90 % FTP`, where `90 %` is `heightPermille / 10`, a display
conversion of the DTO's own per-mille). The screen multiplies by no FTP
(ADR-0006). The x axis of the whole ride draws round-minute labels derived from
the workout (capped at seven; the rolling window keeps six even splits,
live-02-window.md) and the heart-rate axis steps in whole bpm only.

Operator report 2026-12-19 (v0.1.3, live ride): the chart column and the live
graph now fill the window height (the plot height is measured from its box,
340 px floor, and re-measured on resize), the current state is marked by a
playhead at the elapsed time, the white dashed target line is removed, the
window switch derives its two labels from the running workout (no switch when
the workout fits the rolling window), the `Power (W)` caption above the plot is
hidden (the vertical axis titles stay and the overview strip gains no minute
scale), and the nested scale control is centred on the topbar's grid
(`ScaleStepper` block-level host, 4 px value-slot offset).

Recorded conflicts / gaps (PR body): style-guide §21 (2026-12-06) still says
"the whole workout is on screen, always … never a moving window" — LIVE-02
(2026-12-12) and `live-02-window.md` supersede it with the 10-minute rolling
window plus the whole-ride toggle, and UI-20 follows LIVE-02. The master's
window switch is 216 × 32 and the rail slots 96 × 32; the NFR-63 gate measures
44 px, so both are drawn at the 44 px floor (the UI-19 precedent).
`live-02-window.md` puts the span line (`WHOLE RIDE · 0:00 – 50:00`) inside
the rail band; the contract `ChartPanel` carries the same line as its panel
meta, so the span is the panel meta and the band is the notice rail alone.
`laptop-screens.md` L03's table draws a 56 px topbar while the contract
`RideTopbar` master is 1440 × 64 — the contract is followed. `ChartPanel`'s
Wide board is 736 × 460; in L03 the panel fills the 984 column fluidly with
its 460 px height as a floor. `chartPanel`'s `tick-*` overridable texts are
drawn by uPlot, not by DOM furniture. The `StatPower` delta stays measured
against the plan target while paused (the DSN-14 backdrop is the frozen L03).
The earlier gap — `LiveReadoutDto` carried no sample series and no per-block
watts — was closed by the follow-up card below (`LiveGraphDto` on the read,
`OverviewBlockDto.targetW`).

Tests: `src/ride/RideGraph.test.ts` (two scales / two y axes, labels
`Power (W)` and `Heart rate (bpm)`, left axis at 0, one fill series per zone
run with the zone fill colour, no dashed target line, fill/step at zone
boundaries only, 10-minute and whole-ride x-ranges, round-minute x splits
capped at seven, whole-bpm HR ticks, the playhead and its percent helper, the
selector labels derived from the workout, rail band in all five states, plot
destroyed on disconnect), `src/components/ChartPanel.test.ts`,
`src/components/RideTopbar.test.ts`, the UI-20 groups in
`src/screens/Workout.test.ts` (wide layout, rail at 0/1/2 notices, window
switch, the DTO's graph series without a buffer, paused card, free ride),
`src/app-wide.test.ts` (full-bleed workout, compact return below 1200 px),
`tests/wide-ride-css.test.ts` (token/var contract, 56 px rail, 360 : 984 grid,
uPlot imported only under `src/ride/`, zone fill tokens) and `e2e/wide.spec.ts`
(L03 at 1200 / 1440 / 1920 px, notice rail without a dialog, NFR-27 box set
across the rail states and the paused card).

## Live graph series and per-block watts (RC/BE-04 follow-up)

The read contract carries what the wide screen previously had to invent:

- `LiveReadoutDto.graph: LiveGraphDto` — `{ samples: LiveSampleDto[] }`, each
  sample `{ tMs, powerW | null, heartRateBpm | null }`. Bounded and already
  decimated/windowed to the plan span by the core; cadence is never part of
  it (LIVE-10); a missing channel is `null`, a gap stays a hole (never
  interpolated); a free ride has no plan and draws no graph (WKT-26), so its
  `samples` is empty. Because the series travels with the 100 ms poll DTO,
  the screen keeps no trace of its own: a reload or a missed poll loses
  nothing the DTO carries.
- `OverviewBlockDto.targetW: number` — the block's target in watts against
  the ride's effective FTP; a ramp's target is the mean of its resolved
  endpoint watts (the `SummaryIntervalDto` convention). The graph and the
  `203 W · 90 % FTP` line read it instead of projecting
  `heightPermille × effectiveFtpW` (ADR-0006).

`ui/src/ipc.generated.ts` regenerated; goldens `live_sample_dto.json`,
`live_graph_dto.json`, `overview_block_dto.json`, `live_readout_dto.json` and
`session_state_dto.json` updated. `planSegments(overview)` takes the overview
only (no FTP argument); the screen's `LiveSample[]` buffer is deleted. The
compact `04` gauge screen is untouched (it never plotted a trace or read
`targetW` from the overview). Session fixtures (`session-state*.json`) carry
the new `graph` series and per-block `targetW`.

Tests: `crates/sb-ipc/tests/live_readout_json.rs` (new goldens, `targetW` is a
plain number, the series holds power and heart rate keys only, a free ride's
series is empty), `ui/src/ride/RideGraph.test.ts` (plan segments take
`targetW` even when `heightPermille × FTP` disagrees; the function takes the
overview only), `ui/src/screens/Workout.test.ts` (the DTO's graph series is
handed to the graph without buffering — poll replacement, reload and no
cadence — and the block line/plan read `overview[].targetW`),
`ui/src/fixtures/transport.test.ts` (fixture series bounded to the plan span,
no cadence key, overview `targetW` values).
## Wide L04 Summary (UI-21)

`summary` joins `WIDE_ROUTES`: at ≥ 1200 px the same `<sb-screen-summary>`
draws its L04 composition (`data-layout="wide"`) inside the `LaptopShell`
under `data-density="analysis"` — the rail returns on L04 (History active) and
the shell header carries the title `Ride complete` plus the `Quit` text
action. Below 1200 px the compact 05 is unchanged and keeps the phone header's
`Quit`.

| Piece | Contract / geometry |
|---|---|
| stats column (`__wide-side`, 368 at the 1152 column) | the six stat tiles as the L04 368 × 96 cards (caption 11/400 over the value at 32/600, `type.metric.medium`), then the devices used line (one `DeviceChip` per device) and the sync rows (`StatusChip`, `Not configured` only in v0.1) |
| content column (`__wide-main`, 760) | the full-width ride graph in the contract `ChartPanel` (Wide: label `Ride graph`, meta `WHOLE RIDE · 00:00 – 50:00`, axis unit `Power (W)`) wrapping `<sb-ride-graph variant="summary">`, then the zone distribution (static `ZoneProgressBar`, legend key, the five-column L04 zone table, SS line) and the interval table — the compact blocks moved, not copied (one block per DTO field) |
| `RideGraph` summary variant | `variant="summary"` (`data-variant`): the whole ride from 0:00 to the recorded duration, exactly two y axes (left `Power (W)` from 0 W with gridlines, right `Heart rate (bpm)` observed range, ticks only), power solid + heart rate only — **no plan fill/target line, no reserved notice rail, no window switch**; six x splits, whole-bpm HR ticks; a ride without HR draws the power trace alone; no plot is built before the first sample arrives |
| `Done` / `Quit` | `Done` (`ButtonPrimary`) is the one primary at the bottom right of the content column (200 px wide, stretched to the 44 px NFR-63 floor); `Quit` is the LaptopShell header's text action reported through the new `ScreenContext.setHeaderAction(label, actionName)` — the shell hands the header's `sb-action` to the mounted screen element, which answers it exactly like the phone's Quit (both route `home`, only once `finalised`) |

Components extended: `ScreenHeader` gains `action-label` / `action-name` (a
native icon-button text action, 13/600, the word as the glyph, at the 44 px
target floor; hidden while the label is empty), `LaptopShell` passes
`actionLabel` / `actionName` through to it, and `ScreenContext` gains
`setHeaderAction`. `RideGraph` gains the `variant` prop plus
`summaryGraphScene` / `summaryGraphRange` / `summaryGraphSamples` /
`summaryGraphTotalMs` / `summaryGraphSpanText` in `Summary.ts`; catalogue
strings `screens.summary.graph.spanWhole|spanDot|spanDash`.

Recorded conflicts / gaps (PR body): `laptop-screens.md` and responsive.md
draw `L04 Summary` as a single column with no graph, no interval table and no
devices; the card asks for the two-column block with the full-width graph,
devices and sync, so the 368 + 760 two-column layout lands. The frame's
`Details ›` header action opens L11 (not v0.1) and the
`Connection log` secondary and three-button band are outside the card:
`Quit` is the one header action and `Done` the one primary (PLT-16, WKT-23).
The frame's zone bar is 16 px high; the `ZoneProgressBar` static contract bar
stays 12 px. The `Quit` button sizes to its word with the 44 px minimum
rather than the master's 120 px action box.

### Per-zone averages on the wide L04 zone table (follow-up after UI-21)

`ZoneShareDto` now carries `avgPowerW` and `avgHeartRateBpm` (`Option<u16>`,
`null` — printed `N.A.` — when the ride had no power/HR source or the zone
held no time, never 0; golden fixtures updated). The wide L04 composition
draws the five-column zone table of the frame — `ZONE / TIME / SHARE / AVG W
/ AVG HR` — as `<table class="sb-screen-summary__wide-zone-table">` with a
`<colgroup>` carrying responsive.md's plan `380 / 200 / 180 / 200 / 160`
over the 1120 inner width (`WIDE_ZONE_COLUMNS`, `wideZoneColumnWidth`,
`WIDE_ZONE_PLAN_TOTAL = 1120`), a 40 px header row in caption type,
36 px rows in `type.table`, the 16 px inset on the first/last column padding
and the numeric columns (TIME / SHARE / AVG W / AVG HR) right-aligned over
their headers. The phone 05 keeps the `ZoneRow` cards (`zone · time ·
share`); the table element is swapped by layout, never duplicated. The DTO
is filled by BE-05's summary mapper (zone seconds × the ride's own power/HR
samples — card `t_15edf90b`, not yet implemented; the derivation rule is
recorded in the `ZoneShareDto` doc comment). The integration test fixture
`ui/tests/fixtures/summary.json` carries per-zone averages; PR body notes
that `avgHeartRateBpm` is `u16` on this DTO as the card states while the
neighbouring RC-03 HR fields are `u8` (both print as `number` in TS).

Tests: `src/ride/RideGraph.test.ts` (the summary scene: whole-ride range, two
y axes, no plan/fill/target, six x splits, whole-bpm HR ticks, power-only
without HR; the element's `summary` variant without rail/band/window switch,
`setData` updates, rebuild when HR disappears, live ↔ summary switching),
`src/components/ScreenHeader.test.ts` (action slot), `src/components/LaptopShell.test.ts`
(action pass-through), the UI-21 group in `src/screens/Summary.test.ts` (L04
two-column composition with every field once, wide graph in ChartPanel Wide,
Done/Quit routing, unfinalised gating, wide ↔ compact move, helpers),
`src/app-wide.test.ts` (L04 in the shell, rail History active, header Quit
handed to the screen and routed home, compact return below 1200 px),
`tests/summary-screen-css.test.ts` (wide grid, 96 px stat cards, Done row, the
wide zone table contract) and `e2e/wide.spec.ts` (L04 at 1440 px: columns
368 | 760, 32 px stats, three uPlot axes without the notice rail, the
five-column zone table with its header row, plan widths 380 / 200 / 180 / 200
/ 160, 40 + 7 × 36 heights and right-aligned averages, Done 200 × 44 at the
right edge, Quit 44 px; NFR-63 gate at 1200 / 1440 / 1920 px; Done and Quit
both return to the library). The follow-up adds the wide zone table group to
`src/screens/Summary.test.ts` (`wideZoneCells`, `WIDE_ZONE_COLUMNS` /
`wideZoneColumnWidth`, the table's header, colgroup, rows and the `N.A.`
path) and the per-zone average contract tests to
`crates/sb-ipc/tests/summary_json.rs`.
`tests/summary-screen-css.test.ts` (wide grid, 96 px stat cards, Done row) and
`e2e/wide.spec.ts` (L04 at 1440 px: columns 368 | 760, 32 px stats, three
uPlot axes without the notice rail, Done 200 × 44 at the right edge, Quit
44 px; NFR-63 gate at 1200 / 1440 / 1920 px; Done and Quit both return to the
library).

## Live shell and guarded leave (UI-22)

The production path is the live shell: `ui/src/ipc.ts` wraps every BE-06
command (`capabilities`, `pair_trainer`, `home_state`, `workout_library`,
`choose_workout`, `set_repeats`, `pre_ride_check`, `go`, `session_state`,
`pause`, `resume`, `next_block`, `step_scale`, `set_control_mode`,
`reopen_notice`, `notice_action`, `finish_ride`, `ride_summary`,
`save_settings`) and the default transport is the Tauri bridge.
The fixture transport stays only for tests and the `?fixture=` dev route (it
now also answers `go`, `pause`, `resume`, `next_block`, `step_scale`,
`set_control_mode` and `notice_action` with the set's session snapshot,
`reopen_notice` with the snapshot whose open notice gets a fresh occurrence,
and `finish_ride` with the summary fixture).
`save_settings` now sends `{ patch }` — the Tauri command's parameter name —
and its patch type is the generated `SaveSettingsDto`.

The screens stay presenters: components and screens emit `sb-action`, and the
app shell (`ui/src/app.ts`) owns the command dispatch — one command in flight
at a time, the answer fed straight into the mounted screen:

| Action | Command | Result |
|---|---|---|
| `GO` on 03 / L02 (`preRideCheck` → `go`) | `go` with `{ controlMode }` | routes to `workout` and seeds the screen with the returned running snapshot before the 100 ms poll takes over |
| `Pause` (bar) | `pause` | paused card with the frozen `elapsedMs` and the 20 % hold |
| `Pause` / `Sim` (notice dialog slot on 04, notice rail slot on L03; ACT-02, NTC-04) | `notice_action` with `{ noticeId, action: "pause" \| "sim" }` | the notice action acts immediately (pause freezes the clock and writes the 20 % hold with a `Pause` row; sim releases once, switches to SIM and records a `ModeSwitch { to: sim }` row) and acknowledges the notice as the athlete's without closing it; recoverable notice or unknown/resolved id → non-retryable `ErrorDto` |
| `Continue` (paused card) | `resume` | resuming card for the 5 s lead-in |
| `Next` (bar) | `next_block` | next block's snapshot |
| `scaleUp` / `scaleDown` (ScaleStepper, wide topbar) | `step_scale` with `{ delta: ±1 }` | recomputed target/effective FTP from the core |
| `reopen` (standing notice row, cleared badge; NTC-01, BE-11 follow-up) | `reopen_notice` with `{ noticeId }` | snapshot whose open notice has `raisedAtMs = elapsedMs`, `clearsAtMs = raisedAtMs + 8000`; the dialog opens for the new occurrence (a visible announcement's deadline never moves; unknown/resolved id → non-retryable `ErrorDto`) |
| `mode` (in-ride ERG↔SIM SegmentedControl, 04 / L03) | `set_control_mode` with `{ mode: "erg" \| "sim" }` | the snapshot of the mode now in force (`controlMode`, `enforcing`, `writtenTargetW` null in SIM) |
| `End workout` (paused card, LIVE-12 one tap) | `finish_ride` | finalises the ride once and routes to `summary` with the returned `SummaryDto` |
| `leave` (guarded confirm, PLT-16) | `finish_ride` | same as `End workout`: the ride is saved, never discarded |
| `ride_summary` (05 / L04 mount) | `ride_summary` | summary recomputed from the stored ride |
| session stops running while `workout` is mounted | `ride_summary` | routes to `summary` as soon as the DTO resolves; stays put when no ride has finished yet |

Wiring through the shell (not the screens) keeps the 100 ms poll and the route
table in one place; the wrappers are the only `invoke()` callers and
`window.__TAURI__` is still read only in `ipc.ts` (`ipc.test.ts` guards it).

The mid-workout ERG↔SIM switch (WKT-18, §8.8; shell follow-up card t_cdbb10aa)
is one BE-06 command, `set_control_mode(mode) -> SessionStateDto`, wired
`Shell` → `SessionHost` (`crates/sb-app/src/flow.rs`). The ride carries its
control mode (`SessionStateDto.controlMode`, `erg` or `sim`; `enforcing` says
whether the target is enforced) — the segmented control reads that word rather
than guessing the mode from `enforcing`, so a paused ERG ride still reads ERG.
`erg → sim` sends one release, writes no further setpoint (pause, resume, Next
and a scale step in SIM all write nothing; the target stays as a reference and
`writtenTargetW` is `null`), keeps recording and the clock,
and appends a `ModeSwitch` intervention with ride time and block index;
`sim → erg` writes the target the plan calls for at that moment against the
effective FTP in force (while paused, the 20 % hold, restored in full on
resume) and records the reverse intervention. The stored start mode is never
rewritten (WKT-17). A trainer without simulation control refuses `sim` with the
reason and stays in ERG (§8.8 rule 5); an unknown mode word is refused before
anything is written. A ride started with a SIM override from `go` releases
instead of writing a first target.

The notice action slots (ACT-02, NTC-04, §9.7; follow-up card t_7c13b03a) are
the one command `notice_action(noticeId, action) -> SessionStateDto`, wired
`Shell` → `SessionHost::notice_action` (`crates/sb-app/src/flow.rs`). The
screen re-emits `pause` / `sim` from the notice dialog (phone) or the reserved
notice rail (laptop) with the notice's id; the shell calls `notice_action`
only when that id is present, while the plain bar `Pause` keeps calling
`pause` and the in-ride ERG↔SIM segmented control keeps calling
`set_control_mode`. The action validates that the open notice offers the slot
and then acts at once: `pause` freezes the clock, writes the 20 % hold and
records one `Pause` intervention; `sim` sends one release, switches the ride
to SIM with the target as its reference and records one `ModeSwitch { to: sim }`
intervention (a second tap is a no-op). Either action acknowledges the notice
as the athlete's without closing it. A recoverable notice (no slots) is
refused `NoticeNotActionable`, an unknown or resolved id `NoticeNotFound`, both
non-retryable `ErrorDto`s; a trainer without simulation control refuses the
`sim` slot with the reason.

The guarded mid-workout leave (PLT-16, contract `DialogDanger`): the exit
control is the wide `RideTopbar` glyph (action `exit`); on the compact layout
the shell's `back` request on the `workout` route is the same leave request
(no phone back control exists, LIVE-12 — the platform back gesture lands
here). It opens one `DialogDanger` inside a `DialogShell` — attached only
while it stands, so a ride that is not being left carries no dialog element
(the wide "no dialog on the laptop" contract of UI-20/NTC-02 stays true):

- copy: title `Leave workout?`, body "The ride keeps recording while you
  decide — nothing is lost. Leaving ends the ride now, saves it and opens the
  summary.", actions `Keep riding` (secondary) and `End ride` (primary);
- nothing is sent to the core while the card stands: the poll keeps updating
  the ride behind it, so the clock and recording continue; the card is a fixed
  overlay over the real screen and moves nothing (NFR-27);
- `Keep riding`, the scrim tap (`stay`) — the card closes, the ride keeps
  recording, no command ran;
- `End ride` — the screen emits `leave`; the shell calls `finish_ride` and
  routes to `summary` with the answer (double taps issue one command).

`DialogDanger` (`ui/src/components/DialogDanger.ts/.css`) is the contract
master 406 × 190 (`cmp / dialog — danger`): head/title 18/600, body line
15/400, the 1 px danger rule, the split action row (secondary left, primary
right, both 48 px high per the master); its baseline entry is removed from
`scripts/component-coverage-baseline.json`. The danger tone is the rule and
the primary fill recoloured through the `--action-primary-*` group.

Recorded conflicts / gaps (PR body):

- LIVE-12 and DSN-14 make `End workout` one tap with no confirmation; PLT-16
  and card UI-22 put the guarded `DialogDanger` on the exit control. Both hold:
  `End workout` stays the one-tap end of the paused card (it calls
  `finish_ride`), the guard fronts the mid-workout exit (`exit` / back).
- The mid-workout ERG↔SIM switch (WKT-18) has the `set_control_mode` command
  (follow-up card t_cdbb10aa): the GO detail's `controlMode` travels into
  `invoke("go", { controlMode })` (BE-06 follow-up, PR #81) and the ride's
  segmented control calls `set_control_mode`. The notice `Sim` slot (ACT-02)
  goes through `notice_action` instead (follow-up card t_7c13b03a), because it
  must acknowledge the notice as the athlete's and record the notice's own
  intervention path.
- `SessionStateDto.state` has only `idle`/`selected`/`running` (no
  `finished`), so a natural session end is observed as the poll leaving
  `running`; the shell then asks `ride_summary` and routes when it resolves.

Tests: `src/components/DialogDanger.test.ts` (anatomy order, split row,
catalogue defaults, hidden slots, action names, stylesheet contract),
`src/screens/Workout.test.ts` (guard open from exit/requestExit, cancel via
`Keep riding` and scrim tap, confirm emits `leave`, card stays up over poll
updates, wide topbar exit opens it without forwarding), `src/app-live.test.ts`
(the five routes rendered from a transport stubbed at the command boundary —
not the fixture table — with every ride command in sequence including the
ERG↔SIM `mode` action → `set_control_mode`, the notice `Pause`/`Sim` slots →
one `notice_action { noticeId, action }` on the dialog and on the wide rail,
the plain bar `Pause` → `pause`, the wide
and compact leave guards, cancel keeping the ride, confirm finalising once and
opening the summary, the session-finished transition and its no-summary
fallback, the standing-row `reopen` → one `reopen_notice { noticeId }` and
the dialog re-opening), `src/fixtures/transport.test.ts` (fixture answers for
the ride commands: `set_control_mode`, `notice_action`, the `standing` set and
the `reopen_notice` occurrence), `tests/…` CSS contracts and `e2e/leave.spec.ts`
(wide exit → dialog → cancel → confirm → summary; compact back request;
NFR-63 layout gate at 1440 and 390 px). The shell side is pinned by
`crates/sb-app/tests/mode_switch.rs` (release once, no further writes, target
kept as reference, interventions, paused switch, SIM start),
`crates/sb-app/tests/notice_actions.rs` (the notice action slots) and
`apps/laptop/src-tauri/tests/flow_commands.rs` (`set_control_mode` and
`notice_action` over `sb-adapter-sim`, persisted interventions, the
non-retryable refusals).

## Routes, phone tab bar and nav wiring (UI-24)

The shell gains the three v0.2 routes as placeholders and wires both
navigation surfaces to them (Q27 = a):

- `RouteName` (`src/screens/screen.ts`) gains `history`, `detail` and
  `settings`. `ROUTE_TABLE` adds `history → home` (back `home`),
  `detail → history` (back `history`) and `settings → home` (back `home`,
  issue 510: Settings is a nav/tab destination, so its back edge is static —
  the former origin memory made Back land on the Pair surface, "Add device",
  after Settings was re-entered from `pair`). `SCREENS`
  registers `screens/History.ts`, `screens/RideDetail.ts` and
  `screens/Settings.ts` — shared `screens/placeholder.ts` + `placeholder.css`
  until UI-25/UI-27/UI-30 fill them (compact: contract ScreenHeaderPhone +
  empty body, phone tab bar on `history`; wide: `data-layout="wide"` and the
  empty body inside the LaptopShell, the header title in the shell).
- Wide route map: the three routes join `WIDE_ROUTES` (inside the
  LaptopShell, not full-bleed); the active rail item is `history` on both
  `history` and `detail`, `settings` on `settings`; `detail` joins
  `WIDE_BACK_ROUTES` (L11's back chevron walks detail → history); the wide
  header title comes from `WIDE_TITLE_KEYS` with the same catalogue titles as
  the compact header.
- `NavRail` (`nav` action `{ item }`) and the phone tab bar share one handler:
  `workouts → choose`, `history → history`, `settings → settings`,
  `home → home`, `ride` → the active ride of this shell when one was started
  (`#rideActive`) and otherwise a free ride through `start_free_ride` +
  `workout` (WKT-26, Q27's "Ride → free ride / active ride"); `devices` stays
  inert (no v0.2 surface).
- The Home header gear now emits `sb-action { name: "settings", route:
  "settings" }`: the shell's generic route handler opens `settings` and its
  back returns to Home.
- `ui/src/lib/tabBar.ts` + `tabBar.css` is the non-contract phone tab bar
  (`<sb-tab-bar>`, `role="navigation"`, `active` prop): four native buttons in
  the master's fixed order Home · Workouts · Ride · History, 56 px tall with a
  1 px border.subtle top rule over bg.surface, the glyph (aria-hidden) over the
  11/400 caption label; the active slot is accent.brand on glyph and label with
  the label at 600 plus `aria-current="page"`. Each slot emits
  `sb-action { name: "nav", item }`. It is mounted on Home, History, Ride
  start and the compact 02 Choose workout (`active="workouts"`, ISSUE-458)
  only — never on the laptop composition (the wide LaptopShell has the
  NavRail). It follows the context-change card's placeholder (UI-06/UI-15)
  pattern: the
  contract's `cmp / tab-bar` master stays in `component-coverage-baseline.json`
  untouched because Q27 = a explicitly builds it as a non-contract lib module.
- `src/ipc.ts` wraps every RC-04 … RC-07 command — `ride_history`, `ride_detail`,
  `export_preview`, `pick_export_destination`, `export_ride`,
  `athlete_settings`, `save_max_hr`, `estimate_max_hr`, `duplicate_candidates`,
  `merge_rides`, `retention_state`, `retention_preview`, `save_retention_policy`,
  `delete_ride`, `delete_expired_rides` — with the payload keys the shell fixes
  (`{ query }`, `{ rideId }`, `{ request: { bpm } }`, `{ request: { age } }`,
  `{ policy }`, `{ rideId, confirmed }`, `{ policy, confirmed }`, …). The
  `src/fixtures/transport.ts` default table
  answers all fifteen from new JSON fixtures (`history.json`,
  `ride-detail.json` with the RC-05 snapshot fields and five `hrZoneTimes`,
  `export-preview.json`, `export-result.json`, `athlete-settings.json` fresh
  with `maxHrBpm: null`, `save-max-hr.json` 185 measured,
  `estimate-max-hr.json` 186 estimated, `duplicate-candidates.json`,
  `merge-rides.json`, `retention-state.json`, `retention-preview.json`,
  `save-retention-policy.json`, `delete-ride.json`,
  `delete-expired-rides.json`), plus a const path for
  `pick_export_destination`. The RC-07 data-action commands have their Tauri
  forwarders in `apps/laptop/src-tauri/src/commands.rs`, registered in
  `main.rs` and served by `service.rs`; `delete_expired_rides { policy,
  confirmed }` is the backend's own eligible-set delete
  (`DeletionReason::Retention`) UI-31 confirms.
- Layout: `.sb-app-shell__screen` is now the one flex column the compact
  screens fill, so a screen with a bottom tab bar (Home, History, Ride start,
  Workouts) pins the bar
  to the bottom of the composition (`.sb-tab-bar { margin-block-start: auto }`).

Recorded conflicts / gaps (PR body): the tab-bar master in
`docs/design-system/component-contract.md` lists 11/400 labels while
style-guide §3's `type.label` (12/600) names the tab bar, and audit P2 asks for
the active tab not being colour alone; the non-contract bar follows the drawn
frame (11/400 captions, 1 px top rule, four equal slots) and adds the 600
weight + `aria-current` on the active slot. The `cmp / tab-bar` contract entry
is deliberately left pending (Q27 = a builds the bar under `ui/src/lib/`).
The wide L11 back chevron lives in the LaptopShell ScreenHeader
(`WIDE_BACK_ROUTES`) until UI-27 draws L11's own 40 px topbar.

Tests: `src/lib/tabBar.test.ts` (slot order, glyph/label copy, active
`data-active`/`aria-current`, one bubbling `nav` action per click, never a
route), `src/screens/Home.test.ts` (gear → `{ name: "settings", route:
"settings" }`, tab bar mounted with Home active), `src/app.test.ts` (route
table/back edges, booting all three routes, settings back to home from every
origin (pair/devices/history via the tab-bar nav), detail → history, tab bar
on Home and History, tab-bar routing and
the free-ride Ride tab), `src/app-wide.test.ts` (rail routing for
workouts/history/settings/ride, active rail item, wide header titles, L11
detail back, compact bar below 1200 px), `src/ipc.test.ts` (all fourteen
wrapper payload shapes), `src/fixtures/transport.test.ts` (wrapped command list
and every new fixture answer), `tests/nav-css.test.ts` (token/var contract of
the tab bar and placeholder stylesheets, 56 px bar) and `e2e/routes.spec.ts` +
`e2e/smoke.spec.ts` (tab bar routing, Home gear → Settings → back, wide rail
routing, six-width gate on all three placeholder routes).

## 13 History — phone list, filters, empty states and delete (UI-25)

`src/screens/History.ts` + `History.css` replace the shared placeholder on the
compact/medium composition of the `history` route (the wide body was the empty
placeholder until UI-26 filled L12 History; `RideDetail` and `Settings` still
delegate to `screens/placeholder.ts`, whose now-unused `tab` option and
`.sb-screen-history` rule went with History). Drawn after `13 History`,
`DSN-06 · Rides filtered — phone`, `DSN-06 · No rides match — phone` and
`DSN-06 · Ride actions — phone`, with the 2026-12-19 Penpot pass
(`cmp / history-row`, the rebuilt `cmp / tab-bar`).

| Piece | What it is |
|---|---|
| header | contract `ScreenHeaderPhone` `History`, no back control; its trailing gear emits `{ name: "settings", route: "settings" }` (Q27 = a) |
| filter row | contract `SegmentedControl` with the drawn text override `30 days` / `All` (13/600, `erg` = 30 days active by default) + the template chip (`cmp / interval-chip` anatomy + caret) whose listbox lists `ALL TEMPLATES` and every `workouts` entry of the read |
| month line | `DECEMBER 2026` (type.caption) per month bucket of `startedAtEpochMs`, with `Clear filters` at its right end — hidden until a template filter narrows the set |
| row (`cmp / history-row`) | 72 px, `bg.surface`, radius 8: `2 Dec · 08:12` 13/400, `duration · work kJ` 15/600, workout name or `—`, the sync dot + word (`local only` 11/400), the `›` chevron; 1 px `border.subtle` dividers in the 8 px gap between rows |
| empty states | `No rides match` / `No ride in this range used that template.` + `Clear filters` while a filter hides the rows; `No rides yet` / `Finished rides appear here.` when the unfiltered read (`All`, no template) is empty and offers no action |
| row tap | emits `{ name: "openRide", route: "detail", rideId }` — the shell routes `detail` (UI-27 fills L11, UI-28 the phone's past-ride summary) |
| action sheet | `This ride`, the ride identity line (`2 Dec 08:12 · Sweet Spot 3 × 20 · 1:04:12`), the 1 px rule and one row `Delete…` (15/600 `status.danger`, 48 px) over `color.overlay.scrim`; opened by the row's `contextmenu` (right-click, the keyboard menu key, the platform long-press) or a 500 ms press held on the row |
| delete confirmation | contract `DialogShell` + `DialogDanger`: `Delete this ride?` over the consequence `Deletes this ride and its samples on this device.` (Q29 = a, DATA-09, issue 418) with `Cancel` / `Delete`; on a ride whose sync word is `synced` the dialog's `bodySlot` carries the shared opt-in row `Also delete in Intervals.icu` (off by default, Q48 = c, issue 417); confirming calls `delete_ride { rideId, confirmed: true, remote? }` — no `remote` list unless the box is ticked, reset on every open — and drops the row the tombstone answers; a refusal keeps the dialog open and shows the core's message under the card |
| loading / error | the body stays hidden until the first read lands; a failed read is the contract `EmptyState` with `app.error.*` and `Retry` (re-sends the query with the filter state in force) |

**Filter state (Q33 = a).** `#range` (`30d` default, `all`) and `#workoutId`
live in the screen across responses; every change re-sends the whole
`HistoryQueryDto` (`{ range, workoutId, sort: "newest" }`) with the other
filter untouched — the core applies range, template and sort (ADR-0006), the
phone has no sort control, and a late answer of an abandoned query is dropped
by its token. `Clear filters` appears only while a template narrows the set
(the drawn 13 History carries no Clear action at its default `30 days`) and
clears both controls to `All` + every template rather than restoring the
30-day default (the design note of 2026-12-12).

**Recorded conflicts / decisions**

- **Header gear vs the drawn `⋯`.** `13 History` draws `cmp / menu` (`⋯`,
  `open-overlay` → `menu / Overflow — phone`) over the header's trailing slot
  and links the slot to `09 Settings`; the 2026-12-19 pass wires the gear to
  `09 Settings — v0.2`. `ScreenHeaderPhone` has one trailing slot and the
  overflow menu surface (`ui/src/lib/menu.ts`) is UI-28's, with no v0.2 row
  that applies to a ride-less History list — this card carries the gear
  (`settings`) and no dead control.
- **Filter-row control height.** The frames draw 40 px controls; the contract
  SegmentedControl follows the phone density (`--density-control-height`,
  56 px) and the NFR-63 floor is 44 px, so the filter row is 56 px tall and
  the list starts 16 px lower than the frame (the same call UI-13 recorded on
  04 Workout). The chip is `min-inline-size: 140px` rather than fixed 140: the
  drawn 96 px label box fits `ALL TEMPLATES` in the Penpot font and Chromium
  sets it 2 px wider.
- **`Clear filters` copy.** The filtered frame draws the word `CLEAR`
  (13/600 `accent.brand`); the card, `DSN-06 · No rides match — phone` and
  L12 all name the action `Clear filters`, which is the label used on the
  month line and in the empty state.
- **Sheet close control.** The master draws `✕` 15/400 in a 38 × 22 box; the
  control is 44 × 44 (NFR-63 floor). The sheet's OS home indicator is not
  drawn; the bottom 16 px inset is.
- **Sync dot of `local only`.** The frame paints it a neutral grey that is not
  a semantic token; it uses `color.text.secondary` (synced = `status.success`,
  not synced = `status.warning`), and the word beside it carries the state
  (style-guide §9 / §20 rule 3).
- **The action sheet has no dedicated trigger in the drawing.** After the
  2026-12-19 pass the rows open the past-ride summary, so the sheet hangs on
  the row's context action (`contextmenu` + long-press) — the phone's standard
  per-row action gesture and reachable from the keyboard through the menu key.
- **No `⋯` on the wide block** (UI-26 fills L12 on the `history` route and
  this card's wide placeholder is gone).

Tests: `src/screens/History.test.ts` (the read on mount with the default
query, rows and month grouping, filter state kept across responses, plan-less
rows, `Clear filters` visibility and effect, both empty states, the row tap,
the action sheet from `contextmenu` and from the long press, the confirmation
and `delete_ride` with `confirmed: true`, a refused delete, the error/retry
path, the wide placeholder), `tests/history-css.test.ts` (token/var contract,
no width query, the 72 px row master, the density-height controls, the
destructive sheet row, the 44 px floor), and `e2e/history.spec.ts` (six-width
gate incl. wide, fixture rows, chip → listbox → `Clear filters`, the sheet →
confirmation → row removal, `collectLayoutViolations` empty in every state).

## L12 History — laptop table, filters, sort and merged row (UI-26)

`src/screens/History.ts` + `History.css` fill the wide (`data-layout="wide"`,
≥ 1200 px) block of the `history` route inside the `LaptopShell`; the compact
13 History composition of UI-25 is unchanged. Drawn after `L12 History`
(`responsive.md` L12, `laptop-screens.md` §L12) and the 2026-12-19 design pass
(`fixes-2026-12-19-v02-gaps.md` §4/§8).

| Piece | What it is |
|---|---|
| header | the `LaptopShell` `ScreenHeader` carries the title `History`; the screen reports the subtitle through `ScreenContext.setHeader` — `<n> rides · all synced` when every ride is synced (the drawn `6 rides · all synced`), `<n> rides · local only` on the all-local v0.2 read, otherwise the plain count |
| filter row | the same state as the phone: contract `SegmentedControl` `30 days \| All` (176 px), the template chip + listbox, the `SORT: NEWEST` / `SORT: OLDEST` chip toggling `newest ↔ oldest` (Q33 = a) and `Clear filters` hidden until a template narrows the set; every change re-sends the whole `HistoryQueryDto` with the other filter untouched and the core applies range/template/sort |
| table | the six columns `DATE / WORKOUT / DURATION / AVG W / WORK / SYNC` over the frame's `160 / 360 / 160 / 140 / 124 / 30 / 150 / 28` plan (1152 px table, `table-layout: fixed`, colgroup percentages set inline from `History.ts`): 40 px header band on `bg.subtle`, 56 px rows, 1 px `border.subtle` dividers (inset shadows), the selected row a square 1 px `accent.brand` inset outline; `N.A.` for a null `avgPowerW`/`workKj`, `—` for a plan-less workout (Q31 = a), 6 px sync dot + sync word per row |
| merged row | a non-empty `mergedFrom` marks the row with `merged from <primary> + <duplicate>…` on its own line under the workout name (both sources named, DATA-07); the row click/Enter opens the primary ride (`rideId` of the row). Q36 = b: no duplicate dialog, no `Keep both` / `Merge into one` control exists in v0.2 |
| empty / error | contract `EmptyState`: `No rides match` + `Clear filters` while a filter hides the rides, `No rides yet` on the unfiltered empty read, `app.error.*` + `Retry` for a failed read |
| navigation | every row is focusable (`tabindex="0"`, so Tab reaches all of them); `↑` / `↓` move the selected row and focus it, Enter opens the selected row on `detail` (`sb-action { name: "openRide", route: "detail", rideId }`); no export control on any row (DATA-05) and no row action sheet in the laptop composition |

**Recorded conflicts / decisions**

- **Analysis-density controls at the 44 px floor.** The frame draws the filter
  strip 40 px high; at analysis density the contract `SegmentedControl` and
  the chips are 40 px and the NFR-63 gate measures 44, so the wide filter row
  stretches the range control, both chips and `Clear filters` to
  `--density-target-min` (44 px) — the UI-25 / UI-13 call, recorded again.
- **Merged marker copy.** The 2026-12-19 frame draws `Sweet Spot 3 × 10 ·
  merged from r-2431` while the card asks the marker to name both sources:
  the marker prints `merged from <primary> + <duplicate>…` (primary first),
  matching the merged ride's `Sources · r-2432 … + r-2431 …` line.
- **DATE column format.** The card asks the DATE column from the DTO and the
  frame draws `02 Dec 2026` (zero-padded day, short month, year); the phone's
  `2 Dec · 08:12` line is unchanged.
- **Duration column.** The frame prints mixed prose (`42 min`, `1 h 30 min`);
  the table uses the shared `formatDuration` formatter (`42:00`, `1:30:00`)
  like every other screen (PLT-19/NFR-57, no locale formatter).
- **Header subtitle.** The count/sync subtitle is derived from the read
  (`all synced` only when every row is synced; the v0.2 local read prints
  `local only`), not the frame's static `6 rides · all synced`.
- **Sort chip state is not part of `Clear filters`.** Clear resets the range
  and template to `All` + every template like the phone; the sort word stays
  as chosen (it is not a filter).
- **No delete on L12.** Q29 = a puts per-ride delete on the phone action sheet
  and on the ride detail (UI-27); the laptop table rows carry no action sheet
  and no export or delete control.
- **Table width at 1200 px.** The wide column is capped at 1152 px and fluid
  below it; the colgroup percentages shrink the whole table at 1200 px
  (matching the frame's proportional column scale) without overflow.

Tests: `src/screens/History.test.ts` (L12 wide read + header copy, six
columns, N.A. cells, sort toggle with the other filters kept, wide filter
state and `Clear filters`, row click + `↑/↓`/Enter with every row focusable,
merged marker naming both sources + primary ride + no duplicate dialog, wide
empty and error states, `update()` in wide mode), `src/app-wide.test.ts` (L12
renders inside the `LaptopShell` with the count subtitle), `tests/history-css.test.ts`
(wide table geometry, selected outline, sort chip, 44 px floor, merged marker,
sync dot), and `e2e/history.spec.ts` (L12 at 1440 px: six-width gate, columns,
merged row, sort chip, template → Clear filters, keyboard navigation and the
row click to `detail`).

## L11 Ride details — graph, facts, snapshot line, Export and Delete (UI-27)

`src/screens/RideDetail.ts` + `RideDetail.css` replace the UI-24 placeholder
of the `detail` route with L11 Ride details (`laptop-screens.md` §L11,
`responsive.md` L11, `coverage-matrix.md` DATA-04 / DATA-13 / ANA-10 /
ANA-12, Q29 = a, Q35 = b). The read is `ride_detail { rideId }` (RC-05
`SummaryDto`); the shell hands the ride id opened from an L12 History row or
L04's `Details ›` through `ScreenContext.rideId` (a merged row's duplicate ids
too, `ScreenContext.mergedFrom`); a direct route mount falls back to the
newest ride of `ride_history`.

| Piece | What it is |
|---|---|
| graph | `<sb-ride-graph variant="detail">` — the whole-ride two-axis scene of the summary graph at 1152 x 520 (`DETAIL_GRAPH_HEIGHT`) with the hover cursor enabled: left `Power (W)` from 0 W, right `Heart rate (bpm)` at its observed range, one time axis, no legend, no plan fill, no cadence series |
| facts line | `50:00 · 171 W avg · 207 W max · 512 kJ · SS 20:30 · 87 rpm · 142 bpm` — `formatDuration` / `formatWatts` / `formatKj` / `formatCadence` / `formatHeartRate`, `N.A.` for a null stat; the DTO has no separate recorded duration, so `durationMs` prints once |
| sources line | only on a merged ride opened from History: `Sources · <primary> + <duplicate>… · both raw logs kept, nothing resampled` (Q36 = b) |
| devices + sync line | one `role · name` per device, then one segment per destination with its state word (`Intervals.icu not configured`); `No devices recorded` when empty |
| snapshot line | **removed from the user view 2026-12-29** (operator finding 4, v0.1.25: "should be removed because it is not needed for the user"); it read the RC-05 fields: `Snapshot in this ride · FTP 225 W · scale 100 % (n = 0, d = 0) · effective 225 W · HR max 185 (measured) · zones <zoneModel> · plan <checksum> · 2997 samples`; the values stay in the ride record (DATA-13/ANA-10) |
| rule line | **removed from the user view 2026-12-29**; it read `Zones and normalised power are computed from this snapshot, not from today’s FTP — a later FTP change cannot rewrite a finished ride.` |
| heart-rate zone block | **moved out of this block on 2026-12-29 (issue #548):** it is its own section directly after the power `zones` block, with the power block's anatomy (static bar over `h1` … `h5`, legend key, 44 px `ZoneRow` band variant / wide `BAND / BPM / TIME / SHARE` table) on the ramp `zone.h1` … `zone.h5`; `HR max not set` when the list is empty (see the section below) |
| Export | contract `ButtonSecondary` 200 x 40 (stretched to the 44 px NFR-63 floor), bottom right, emits `sb-action { name: "export", rideId }` (the flow is UI-29) |
| Delete… | Q29 = a: opens the contract `DialogDanger` in a `DialogShell` with the consequence `Deletes this ride and its samples on this device.` (issue 418); while the ride is synced at Intervals.icu with a remote id the dialog's `bodySlot` asks `Also delete in Intervals.icu` (off by default, Q48 = c, issue 417). Cancel closes without a call, confirm calls `delete_ride { rideId, confirmed: true, remote? }` (no `remote` list unless ticked) and routes back to History (`{ name: "deleted", route: "history" }`); failure shows the reason line and keeps the dialog open |
| L04 entry | the wide L04 Summary reports `Details ›` through the new `ScreenContext.setHeaderLink` (a second header text action on `ScreenHeader`, `link-label` / `link-name`); it routes `{ name: "details", route: "detail", rideId }` for a finalised ride only |

**Recorded conflicts / decisions**

- **No power-zone table, no interval table on L11.** The card fixed the
  HR-zone block as L11's only zone display. Since the v0.1.3 merge of L11 into
  the one ride screen (and issue #548, 2026-12-29) the stored ride page shows
  both distributions in reading order — the power zones and, directly after
  them, the heart-rate zone block on its own ramp — and a live summary without
  bands attaches no HR block (asserted in `Summary.test.ts`).
- **Facts line has no `50:00 recorded` slot.** `SummaryDto` carries one
  `durationMs` (end − start); the frame's `1:04:12 · 50:00 recorded` split has
  no DTO field, so the line prints `durationMs` once.
- **Merged sources line carries ids only.** `SummaryDto` has no merge fields;
  the duplicate ids travel from the clicked History row via
  `ScreenContext.mergedFrom`, so the line names `<primary> + <duplicate>…`
  and the kept-logs sentence without per-source sample counts.
- **Axis plan fills / interval boundaries.** The frame's L11 chart draws zone
  bands and dashed interval boundaries, but `SummaryDto.graph` is the
  decimated power/HR series only (the interval targets carry no zone word, and
  ADR-0006 keeps zone classification out of the UI); the detail variant draws
  the two traces with the hover cursor and no fill, like L04.
- **Export at the 44 px floor.** Frame 200 x 40, NFR-63 floor 44 → the button
  is 200 x 44 (UI-13/UI-25/UI-26 precedent); `Delete…` is a danger text
  action at the same floor, left of Export.
- **Compact `detail` composition.** L11 is a laptop frame; below 1200 px the
  route keeps the contract `ScreenHeaderPhone` (back + `Ride details` + the
  ride meta as subtitle) and stacks the same blocks in one column (the phone's
  past-ride surface is UI-28's 05 Summary historical mode).
- **Header subtitle.** The ride meta (`15 Dec 2026 · Sweet Spot 3 × 10`) is
  reported through `ScreenContext.setHeader`; the L11 frame ships the subtitle
  hidden, the card asks for the ride meta beside the title.

Tests: `src/screens/RideDetail.test.ts` (formation helpers, fixture read,
graph axes/cursor/no cadence, N.A. and `HR max not set`, five HR rows and the
empty block, merged sources, newest-ride fallback, Export / Delete… actions
and confirmation, `delete_ride { confirmed: true }`, error + retry, wide
layout), `tests/ride-detail-css.test.ts` (tokens only, 1152 column, 44 px
actions, the HR block on the zone.h1 … zone.h5 ramp, 520 px detail plot),
`src/components/ScreenHeader.test.ts` + `LaptopShell.test.ts` (link slot),
`src/screens/Summary.test.ts` (L04 Details link; the HR block lives in its own
section since issue #548),
`src/app-wide.test.ts` (History row → L11 with ride id and sources, Details ›
→ L11), and `e2e/ride-detail.spec.ts` (wide graph box, lines, HR rows,
actions, delete dialog, L04/History entries, compact composition, NFR-63 at
1200/1440/1920).

## 05 Summary as a past ride and the phone export entry (UI-28)

`src/screens/Summary.ts` gains a **historical mode** opened from a phone
13 History row, and the phone header gains the `⋯` overflow menu that carries
the one export row (`menu-overlay.md`, `fixes-2026-12-19-v02-gaps.md` §2,
DATA-03 / DATA-04 / DATA-05 entry, Q32 = c, Q35 = b). The live post-ride
summary path is unchanged: `ride_summary`, `Quit` (header text action) and
`Done` (the one primary) only once the ride is finalised.

| Piece | What it is |
|---|---|
| historical read | `ScreenContext.rideId` on the compact `summary` route (`data-mode="historical"`, `data-ride-id`): `mount` reads `ride_detail { rideId }` instead of `ride_summary`; a phone History row emits `{ name: "openRide", route: "summary", rideId }` (the wide L12 row still opens L11 `detail`) |
| blocks | the same six statistics, power-zone distribution (bar, key, ZoneRow table, SS line), heart-rate zone block (its own section after the zones, issue #548 — the wide read carries the five bands), interval table, compact graph, devices and sync rows — read-only. A live summary (empty `hrZoneTimes`) attaches no HR block |
| Back | `05 Summary — past ride`: `Quit` / `Done` are gone, the header action slot is empty and the footer band holds ONE `sb-button-secondary` `Back` (132 px, the frame's secondary slot) emitting `{ name: "back", route: "history" }`; the button's own action name is `summaryBack` so the routed re-emit is the only `back` the shell sees (a bare `back` would follow the summary's `home` edge) |
| `⋯` menu | contract `MenuButton` (label `Ride menu`) in the compact header row + the new non-contract `<sb-menu>` surface in `src/lib/menu.ts` / `menu.css`: fixed scrim (`--color-overlay-scrim`) and the 190 px card right-aligned under the slot (`inset-block-start: 66px`, `inset-inline-end: var(--grid-margin)`), `bg.raised`, `radius.md`, `elevation.2`; one native `role="menuitem"` button `Export ride · FIT`, row height at `--density-target-min`; scrim tap or Escape closes it (`MENU_CLOSE_ACTION`) |
| export action | the row emits `{ name: "export", rideId }` — the requested `rideId` in historical mode, `dto.rideId` on the live summary; UI-29 builds the flow (native save dialog through `ipc.ts`). There is no export action on any action band and none on a History row; the `⋯` and the menu exist only on the compact finalised summary (not on the wide L04) |

**Recorded conflicts / decisions**

- **`⋯` beside `Quit`, not instead of it.** The drawn `05 Summary` puts the
  `⋯` in the header action slot and `Quit` in the bottom bar; UI-15's ruling
  made `Quit` the `ScreenHeaderPhone` text action and UI-28 keeps the live
  path unchanged, so the header row is `ScreenHeaderPhone` + the `MenuButton`
  at the trailing edge. In historical mode the action slot is empty and the
  `⋯` sits at the frame's slot position.
- **Row and card height at the NFR-63 floor.** The overlay's rows are 40 px in
  the record; the phone row takes `--density-target-min` (56) and the 6 px
  row radius folds onto `radius.md` (8) — no 6 px token exists. The one-row
  card is therefore 190 x 72 at phone density (the written 190 x 56 popover
  was the 40 px row).
- **Menu card on the compact grid.** `inset-inline-end: var(--grid-margin)` is
  16 px at compact (the frame's 374 right edge) and 24 px on the medium grid;
  the vertical 66 px is the frame's slot geometry (header slot y 18 + 44 + 4).
- **Menu is phone only.** L04 keeps `Quit`, `Details ›` and `Done`; the wide
  summary renders no `⋯` menu (the LaptopShell header owns its menu slot).
- **No merged-sources line on the past-ride summary.** `SummaryDto` carries no
  merge fields and 05 has no sources block; the History row still passes its
  `mergedFrom` through the shell but the summary does not render it (L11 does).

Tests: `src/screens/Summary.test.ts` (historical read with `ride_detail` and
not `ride_summary`, same blocks, Back routing to History with no Quit / Done,
export with the requested ride id, no HR block on the live summary, the HR
block with the power-block anatomy on the stored ride, error + retry; menu
open / one row / export / scrim / Escape / unfinished ride / wide),
`src/lib/menu.test.ts` (closed renders nothing, card and rows, row action and
close action, label/rows updates), `src/screens/History.test.ts` (phone row →
`route: "summary"`), `src/app.test.ts` (phone History row → past-ride summary
→ Back → History, ride context dropped for the live summary),
`src/app-live.test.ts` (after `finish_ride` the live summary still shows Quit
and Done), `tests/menu-css.test.ts` (tokens only, scrim + 190 px card, row
floor, header row and Back width), and `e2e/summary.spec.ts` (390 px menu
open/Escape/scrim/row, History row → past ride at 390 and 768 px with the
layout gate).

## Export flow — choice, written / failed states, Cancel / Retry (UI-29)

`src/screens/ExportFlow.ts` + `ExportFlow.css` is the one shared export flow
(DATA-05, Q32 = c, DSN-11): the laptop dialog opened from L11's `Export` and
the phone's bottom sheet opened from 05 Summary's `⋯` row `Export ride · FIT`.
The owner appends `<sb-export-flow>` with the `rideId` and the `layout`
(`dialog` | `sheet`); the flow removes itself and emits
`{ name: "exportFlowClose" }` when it closes.

| Piece | What it is |
|---|---|
| choice read | `export_preview { rideId, format }` on open and on every FORMAT change (the preview carries the per-format `suggestedFileName`); the contents line `50:00 · 2,997 samples · 6 laps · FTP 225 W · HR max 185` (HR max omitted when null) |
| FORMAT | the contract `SegmentedControlThree` (`cmp / segmented-3`, new module `src/components/SegmentedControlThree.ts`, baseline entry removed): FIT / TCX / CSV, FIT active, one caption per format (`FIT · primary — laps carry target power, gaps stay events`) and the action `Export FIT` / `Export TCX` / `Export CSV` |
| destination | the state line `Native save dialog · <suggestedFileName>` (fixes-2026-12-19 §9); pressing the action first calls `pickExportDestination(suggestedFileName)`, then `exportRide(rideId, format, path)` only with a returned path — a cancelled dialog (`null`) stays in the choice state, writes nothing and is no error |
| in flight | the action is disabled (and Cancel / ✕); no progress bar, no percentage and no `Cancel export` while writing |
| written | success `Notice` (`FIT file written` / `47 KB · 2,997 samples`), file name, full path (`place`) and `Done`; no `Share` and no `Show in folder` |
| failed | danger `Notice` (`Could not write the file` / one-line reason), `Nothing was written · the ride is unchanged`, `Retry` (re-opens the save dialog with the same name and format) and `Cancel`; a failed preview read uses the same state and Retry re-reads the preview |
| compositions | `<sb-export-flow data-layout="dialog">` = 406 px centred card (Cancel + Export in the actions); `data-layout="sheet"` = 390 px bottom sheet (Cancel beside the ✕ in the header, full-width Export) — same module, same render path |

**Recorded conflicts / decisions**

- **`segmented-3` is the contract `SegmentedControlThree`** (358 × 40, 12/600,
  three equal options); the baseline entry is removed. `Sheet` / `SheetShell`
  stay pending — the card asks for one shared flow module, so the sheet
  composition lives in `ExportFlow`, like the phone tab bar and the overflow
  menu before it.
- **TCX / CSV captions are not drawn in DSN-11.** The FIT caption is the
  recorded one; the other two are set in the catalogue as
  `TCX · legacy XML — same samples and timestamps` and
  `CSV · one row per sample — same timestamps and values` (DATA-05's round-trip
  wording).
- **The phone sheet's choice state seats `Cancel` beside the ✕** (DSN-11's
  table); the laptop dialog keeps Cancel in the action row. The failed state
  carries `Retry` + `Cancel` in the actions on both compositions.
- **The dialog's FORMAT track is 46 px at analysis density** (options 44) so
  the NFR-63 layout gate holds with the dialog open; the phone sheet keeps the
  workout density (56).
- **The file size is whole KB** (`byteCount / 1024`, rounded, at least 1 KB):
  the 48 213-byte fixture exports as `47 KB`.
- **"Playwright open-state capture"** is `e2e/export-flow.spec.ts`: the wide
  dialog and the phone sheet are opened over the fixture harness, measured
  (406 px card / bottom-anchored 390 px sheet) and run through
  `collectLayoutViolations`, plus the written state through the fixture
  `export_ride` answer.

Tests: `src/screens/ExportFlow.test.ts` (choice read and contents, format
change re-reading the preview and the dialog/export payloads, cancelled
dialog, written state, failed state with Retry re-opening the dialog, the
in-flight disable with no progress / percentage / Cancel while writing,
Cancel / Escape / scrim closing without writing, both compositions, the
formatting helpers), `src/components/SegmentedControlThree.test.ts`,
`src/screens/RideDetail.test.ts` (export opens the dialog, Cancel closes,
re-open), `src/screens/Summary.test.ts` (⋯ row opens the sheet, Cancel
closes), `tests/export-flow-css.test.ts` (tokens, no media query, 406 / 390
cards, floor) and `e2e/export-flow.spec.ts`.

## Minimal v0.2 Settings — athlete block, max HR and heart-rate zones (UI-30)

`src/screens/Settings.ts` + `Settings.css` fills the `settings` route (Q28 = a,
Q35 = b, ANA-12, DSN-08) with **only** the v0.2 athlete block — no
permissions, signals, sync, backup or restore row (v0.4). Both compositions
read `athlete_settings` once on mount and render the returned
`AthleteSettingsDto`; the screen computes nothing (ADR-0006).

| Piece | What it is |
|---|---|
| FTP | `Athlete` SectionLabel, the FTP control (compact: read-only `PrefRow` with `FTP · defaults to 200 W` while `ftpIsDefault`; wide: the contract `Stepper`, 150…400 W in 5 W steps, each step one `save_settings { ftpW }` patch re-rendering the answer; a failed save falls back to the stored value), the inline boundary caption `Applies from the next segment boundary` under the control (DSN-08 decision 4), and the scale (`100 % · effective FTP 225 W`) / control-mode (`ERG` / `SIM`) read-outs |
| Max heart rate | no default (ANA-12): `not set` while `maxHrBpm` is null and no band row exists; a typed value + `Save` (or Enter) calls `save_max_hr { bpm }`; `Age · 220 − age` + `Estimate from age` calls `estimate_max_hr { age }`; the answer re-renders `185 bpm · measured` or `186 bpm · estimated` with the `±10–12 bpm typical — an estimate is stored as an estimate` note; an invalid entry shows an inline message and sends no command |
| Heart-rate zones | the `Heart-rate zones` SectionLabel and the five bands from `hrZones`: compact as the contract `HrZoneRow` rows (`cmp / hr-zone-row`, 358 × 44, 4 × 14 band chip on `zone.h1` … `zone.h5` by `data-zone-index`, `Z1` … `Z5`, bpm range, `50–60 %` … `90–100 %`), wide as the L07 table (`Zone` / `% max HR` / `BPM`); an empty `hrZones` shows the `Set a max heart rate to see the five heart-rate zones.` caption instead |

**Recorded decisions**

- **`HrZoneRow` is the contract `cmp / hr-zone-row`** (baseline entry removed).
  Since 2026-12-29 (issue #548) its chip carries the heart-rate band ramp
  `zone.h1` … `zone.h5` by `data-zone-index`, its own five-colour palette —
  never a `zone.z*` token (ANA-12 forbids the power and HR models sharing a
  palette meaning); an unknown index keeps the neutral `color.text.secondary`
  chip. Text stays `color.text.primary` / `color.text.secondary`.
- **One band definition (Q35 = b).** `hrBandTag`, `hrBandPercentRange` and
  `hrBandBpmRange` live in `src/components/HrZoneRow.ts`; L11's HR-zone time
  block (UI-27, `RideDetail.ts`) imports the same two range formatters instead
  of its own copies. Settings shows no per-ride times.
- **`AthleteSettingsDto` carries no FTP bounds** (`ftpMinW` / `ftpMaxW` are on
  `PreRideDto`): the wide stepper uses sb-domain's `FTP_MIN_W` / `FTP_MAX_W`
  (150 / 400) as local exports, recorded for a follow-up card.
- **`AthleteSettingsDto` carries no audio-category fields** (operator decision
  2026-12-19): the three WKT-21 categories stay stored athlete values
  (`sb-ports::AudioCategories`), but Q28 = a draws no signals row on the v0.2
  settings screen, so the contract omits them until a v0.4 settings screen
  reads them.
- **`save_settings` answers the rebuilt `PreRideDto`** (not a settings DTO), so
  Settings merges `ftpW` / `ftpIsDefault` / `startScalePercent` /
  `effectiveFtpW` from that answer into its DTO.
- **The `settings` placeholder stylesheet went with this card**: the last
  placeholder route is filled, `screens/placeholder.ts` / `.css` are deleted and
  `tests/nav-css.test.ts` now checks the tab bar stylesheet alone.
- **No `MAX HR` row on 03 Pre-ride check** (Q19) still holds — settings is the
  only edit surface besides the laptop FTP stepper.

Tests: `src/components/HrZoneRow.test.ts` (master regions, catalogue defaults,
attribute/property reflection, cleared cells, the five-band chip stylesheet
contract), `src/screens/Settings.test.ts` (fresh store `not set` + empty zones
+ enabled estimate, `save_max_hr` and `estimate_max_hr` payloads and
re-renders, invalid entry, refusal message, wide stepper through
`save_settings` with the failure fallback, wide band table, one stored value on
both compositions, error/Retry, lifecycle, no v0.4 row) and
`e2e/settings.spec.ts` (compact 390 and wide 1200 / 1440 / 1920 with the
NFR-63 layout gate, plus the six-width gate in `e2e/smoke.spec.ts`).

## Minimal v0.2 Settings — retention policy and delete-old-rides confirmation (UI-31)

The `PRIVACY & DATA` block fills the rest of the same minimal `settings` route
(Q28 = a, Q29 = a, Q30 = a, DATA-09, NFR-15) on both compositions. `mount`
reads `athlete_settings` and `retention_state` together; `update()` still
carries only the athlete DTO. Nothing is deleted automatically and the block
holds no export or zip action.

| Piece | What it is |
|---|---|
| Retention policy | `Privacy & data` `SectionLabel` + `Retention` title and a `role="radiogroup"` (`Retention policy`) of three native `<button role="radio">` rows: `Keep raw forever` with the caption `The default. Nothing is ever deleted.`, `12 months`, `6 months`. The stored policy is selected; picking another row calls `retention_preview { policy }` for that policy, picking the stored policy again reuses the stored preview without a call |
| Consequence line | the `retention_preview` count only — `N rides older than 12 months` / `older than 6 months`, singular `1 ride`, and `N rides · nothing to delete` for `keepForever` (no bytes anywhere, §6.6/§6.13) |
| Rule + Apply | the rule line `Nothing is deleted automatically.` and the `Apply retention` `ButtonPrimary` calling `save_retention_policy { policy }` (writing the policy deletes nothing, NFR-15); the answer re-renders the stored state. The selected policy row carries the `accent.brand` outline |
| `Delete old rides…` | a `ButtonSecondary` in `status.danger` text, disabled while the preview count is 0 or the preview is missing. It opens the contract `DialogShell` + `DialogDanger`: title `Delete N rides?` (`Delete 1 ride?`), body is the consequence `Deletes the N rides older than <12|6> months on this device.` (issue 418, composed from the count, the ride pair and the policy window), `Cancel` / destructive `Delete N rides`; no remote-delete question (Q48 = c is the single-ride delete only). `Cancel` and the scrim close it without a call; the confirm calls `delete_expired_rides { policy, confirmed: true }` — the backend runs its own eligibility query and deletes that set with `DeletionReason::Retention` (the UI sends no ride ids and does no date arithmetic, ADR-0006) — and then re-reads `retention_state`; a refused delete keeps the dialog open with the core's message |

**Recorded decisions**

- **The preview returns a count only** (RC-07, §6.13), so the delete uses the
  backend's own eligible set: `delete_expired_rides { policy, confirmed: true }`
  asks the store's eligibility query (`ended_at_ms` order, tombstones and
  merged-away duplicates included) and deletes each ride with
  `DeletionReason::Retention` at one clock instant. No `ride_history`
  round trip, no id list from the UI and no date comparison in the UI
  (ADR-0006).
- **No export or zip control in the delete path** (Q29 = a): the dialog holds
  exactly `Cancel` and the destructive confirm; the body states the
  consequence `Deletes the N rides older than <12|6> months on this device.`
  (issue 418) — no instruction to export first, and no remote-delete question
  (Q48 = c is the single-ride delete only).
- **A failed `retention_state` read is the screen error state** with Retry (the
  one read the route needs); a failed preview, apply or delete is inline: the
  preview failure keeps `Delete old rides…` disabled and the apply/delete failure
  shows the core's message in `role="alert"` copy.
- **The RC-07 data-action commands are live shell commands**: `retention_state`,
  `retention_preview`, `save_retention_policy`, `delete_ride`,
  `delete_expired_rides`, `duplicate_candidates` and `merge_rides` have Tauri
  forwarders in `apps/laptop/src-tauri/src/commands.rs`, are registered in
  `main.rs` and served by `service.rs` over the BE-41/BE-42 `sb-app` use cases.
  The fixture transport still answers them for the browser harness.
- **The fixture transport keeps the stored policy** for the session (so a route
  change and return shows the applied policy) and answers `retention_preview` /
  `save_retention_policy` for the policy asked for; `keepForever` always counts
  0 and the non-keepForever windows answer the `retention-preview.json` count
  (2) — the harness does not simulate calendar months. `delete_expired_rides`
  answers `delete-expired-rides.json` statically.
- **No v0.4 settings row was added** (Q28 = a): devices, signals, sync, backup,
  restore and permissions stay absent; `Privacy` / `Retention` now exist because
  they are the DATA-09 surface.

Tests: `src/screens/Settings.test.ts` (helpers and copy, fresh keepForever with
`0 rides · nothing to delete` and a disabled delete action, picking 12 / 6
months re-querying the preview count, `Apply retention` persisting and surviving
a re-open, failed read / preview / apply / delete and the failed state re-read
after deleting, wide composition, the
confirmation's title, requirement line, Cancel, scrim, confirm calling
`delete_expired_rides { policy, confirmed: true }` with no `ride_history`
round trip and refreshing the state, singular wording, refused delete),
`src/fixtures/transport.test.ts` (the session retention state, the
`delete_expired_rides` fixture answer and the policy
fallback) and
`e2e/settings.spec.ts` (compact 390 and wide 1440: policy rows, consequence,
Apply over a re-open, the confirmation and Cancel with the NFR-63 layout gate).

## v0.1.3 Settings redesign — cards, edit-in-place FTP, version footer

Operator report 2026-12-19 (v0.1.3): the Settings page is redesigned around
four cards of one shape, the FTP value is clickable and typed directly, and
`StatsBiker Version <version>` closes the bottom of the screen.

| Piece | What it is |
|---|---|
| Cards | `.sb-screen-settings__card` — bg.surface, 1 px border.subtle, radius.md, space-4 padding, space-3 gap — on all four sections (Athlete, Max heart rate, Heart-rate zones, Privacy & data); every section heading is the contract `SectionLabel` (the hand-built uppercase `MAX HEART RATE` paragraph is gone). Wide (≥ 1200 px) lays the cards out in a two-column grid inside the same 1152 column (each column ~568 px, the L07 athlete column's width) instead of a 560 px strip beside 592 px of empty space |
| FTP edit-in-place | one control on both compositions: the label (`FTP` / `FTP · defaults to 200 W`), a native `<button class="sb-screen-settings__ftp-value">` with the field box (`200 W`), the bounds caption `150 – 400 W`, a `<input type="number" inputmode="numeric" class="sb-screen-settings__ftp-input">` and an inline `role="alert"` message. Clicking the value opens the editor with the value focused; Enter or blur commits, Escape cancels. A whole watt in `150 … 400` writes `save_settings { ftpW }` (one patch, the answer re-renders FTP / scale / effective FTP; a failed save falls back to the stored value). Empty, fractional and out-of-bounds text shows `Enter a whole number from 150 to 400 W.` and sends nothing (the max-HR entry rule). The compact read-only `PrefRow` and the wide `Stepper` are both gone |
| Version footer | `<footer class="sb-screen-settings__footer">` at the bottom of the settings body (`margin-block-start: auto`): `StatsBiker` 600 + `Version <APP_VERSION>` tabular, caption step, 1 px border.subtle rule. `APP_VERSION` stays `src/version.generated.ts` (one version source); the app shell no longer renders a footer on every route |
| Shared text roles | captions (`__boundary`, `__maxhr-source`, `__maxhr-note`, `__zones-empty`, `__retention-rule`) and errors (`__ftp-error`, `__save-error`, `__entry-error`, `__retention-error`) use one rule each instead of per-section copies; the entry labels use the `--type-label` step (12/600 uppercase) like `SectionLabel` |

**Recorded decisions**

- **The shell footer moved into Settings** (operator: the version text belongs
  at the bottom of the Settings page; the `09 Settings` frame keeps
  `Version 0.1.0` while the laptop L07 frame draws none). One version line,
  rendered only there; the error state carries no version.
- **FTP typing accepts any whole watt in the sb-domain bounds** (`FTP_MIN_W` /
  `FTP_MAX_W` 150 / 400 W), not only multiples of the 5 W stepper step; the
  bounds message is the card's validation copy like `invalidBpm` /
  `invalidAge`. `parseFtpW` is exported and unit-tested.
- **The wide L07 560 px cap is superseded** by the two-column card grid; the
  cards are ~568 px wide, close to the frame's 560 px column, and the right
  half of the 1152 column is no longer empty.
- **Strings added** (`screens.settings.athlete`): `ftpEdit: "Edit FTP"` (value
  button accessible name), `ftpAria: "FTP in watts"` (input accessible name),
  `ftpInvalid: "Enter a whole number from 150 to 400 W."`.

Tests: `src/screens/Settings.test.ts` (`parseFtpW` bounds, the card count and
version footer, edit-in-place open / Enter save / blur save on wide / Escape
cancel / invalid entries / unchanged value / failed save fallback),
`src/app.test.ts` (no shell footer; Settings footer version),
`tests/settings-css.test.ts` (card shape, FTP field floor, version footer,
wide two-card grid) and `e2e/settings.spec.ts` (compact + wide FTP value,
click-to-edit save and invalid message, version footer, NFR-63 layout).

## One ride screen: Ride complete = Ride details (v0.1.3)

Operator report 2026-12-19 (v0.1.3): "Ride complete" (`Summary.ts`) and "Ride
Details" (`RideDetail.ts`) become one — the ride-complete screen looks like the
details screen, the separate details screen is gone, and a click on a
completed ride in History opens the ride-complete screen with the title
`Ride details` at the top. `ui/src/screens/RideDetail.ts` + `RideDetail.css`
are deleted; `ui/src/screens/Summary.ts` is the one ride screen. The `detail`
route is gone from `ROUTE_TABLE`, `SCREENS`, `WIDE_ROUTES`, `WIDE_NAV_BY_ROUTE`,
`WIDE_TITLE_KEYS` and `WIDE_BACK_ROUTES`, and `RouteName` (`screens/screen.ts`)
loses it.

| Piece | What it is |
|---|---|
| modes | `live` (`data-mode="live"`, no ride id): read `ride_summary`, header `Ride complete`, `Quit` (header text action) + `Done` (one primary) only once the ride is finalised. `historical` (`data-mode="historical"`, `ScreenContext.rideId` from a History row, compact **and** wide now): read `ride_detail { rideId }`, header `Ride details`, `Quit` / `Done` gone, the screen returns to History |
| History entry | a compact or L12 row emits `{ name: "openRide", route: "summary", rideId, mergedFrom? }` (the wide row's `route: "detail"` is gone); the shell keeps `#rideContext` for the `summary` route only, drops it when the route is left, draws the wide back chevron for the stored ride and `backTarget()` walks it to `history` |
| summary blocks | kept in both layouts: six statistics (compact list / L04 368 px tiles), the power-zone distribution (static bar, `ZoneLegendItem` key, `ZoneRow` cards or the five-column L04 table, SS "of which" line), the heart-rate zone block (its own section right after the zones, issue #548), the six-column interval table, the compact uPlot graph / the wide RideGraph in its ChartPanel, the `DeviceChip` line and the `StatusChip` sync rows |
| ride-details block | in both layouts (`__details`): the merged ride's sources line (Q36 = b, only when the row named duplicates); the RC-05 snapshot line (DATA-13) and the ANA-10 rule line were removed from the user view on 2026-12-29 (operator finding 4, v0.1.25) — the record values stay (DATA-13/ANA-10 are data rules). The heart-rate zone block left this block on 2026-12-29 (issue #548) |
| graph | compact: the phone uPlot card (164 px) unchanged; wide: `<sb-ride-graph variant="detail">` — 1152 x 520, hover cursor — inside the ChartPanel. The former `summary` variant (340 px, no cursor) is removed from `RideGraph` (two faces left: `live`, `detail`) |
| laptop actions | `Delete…` (Q29 = a, the `DialogDanger` in a `DialogShell`, body `Deletes this ride and its samples on this device.` — issue 418 — with the opt-in row `Also delete in Intervals.icu` while the ride is synced at Intervals.icu with a remote id, Q48 = c, issue 417; confirm calls `delete_ride { rideId, confirmed: true, remote? }` and routes `{ name: "deleted", route: "history" }`) and `Export` (`ButtonSecondary`, 200 x 44) sit in the wide action row beside `Done` on a live finalised ride, and alone on the stored ride. They replace the `Details ›` header link, which is gone (`SUMMARY_ACTIONS.details` removed) |
| phone actions | unchanged: `Quit` / `⋯` menu (`Export ride · FIT` → the export flow sheet) / `Done`, and `Back` on the stored ride; deletion stays on the 13 History row sheet (DATA-09) |

**Recorded decisions**

- **Snapshot line and ANA-10 rule removed from the ride page (2026-12-29,
  operator finding 4, v0.1.25).** The operator: *"should be removed because it
  is not needed for the user"*. `parts.snapshot`, `parts.rule`,
  `formatRideDetailSnapshot` and `maxHrSourceWord` (`HR_SOURCE_KEYS`), the
  `screens.rideDetail.snapshot.*` / `screens.rideDetail.rule` copy keys and
  the `__snapshot` / `__rule` CSS selectors are deleted (`__sources` keeps the
  shared paragraph style); the merged-sources line and the five-band HR-zone
  block stay in both layouts and both modes. The DTO fields and the record are
  untouched — DATA-13 and ANA-10 are data rules, not a display rule.
- **The merge is additive: no summary block was dropped.** The six statistics,
  the power-zone distribution and the interval table were the 05 Summary /
  L04 master's blocks and stay; the ride-details block brings the L11
  content. The wide content column runs chart → zones → heart-rate zones →
  ride-details → intervals (page order of the issue #548 design comment,
  2026-12-29), with the stats, devices and sync column beside it; the compact
  body runs stats → zones → heart-rate zones → graph → details → devices →
  sync → intervals.
- **No facts line.** L11's one-line facts row printed the same seven figures
  as the six statistics plus the `of which SS` line; rendering both would show
  every figure twice. `formatRideDetailFacts` and the L11 devices/sync text
  line (`formatRideDetailDevices`, `rideDetailSyncWord`) went with
  `RideDetail.ts` — the screen already draws devices as `DeviceChip` and sync
  as `StatusChip` rows in both layouts. Their strings were removed from the
  catalogue.
- **The HR-zone block follows what the read carries, with the power block's
  anatomy (issue #548, 2026-12-29).** `ride_summary` returns an empty
  `hrZoneTimes` (BE-40 fills the five bands for `ride_detail` only), so the
  live post-ride screen attaches no HR block; the stored ride always shows it —
  overline + static bar (`h1` … `h5`) + legend key + `ZoneRow` band rows
  (phone) / wide `BAND / BPM / TIME / SHARE` table, or the overline +
  `HR max not set` when the list is empty (Q35 = b, neutral-chip wording
  overturned by the operator answer of 2026-12-29).
- **The phone header keeps its title alone.** Adding the ride meta subtitle
  beside `Quit` and the `⋯` button broke `Ride complete` mid-word at 390 px;
  the meta is the laptop shell header's subtitle in both modes.
- **`summary.json` carries the RC-05 tail** (`workoutName` … `planChecksum`,
  `sampleCount: 0`, `hrZoneTimes: []`) like `summary_dto` does for the live
  read, so the fixture harness and the tests see the RC-05 tail the core
  sends.
- **The shell's header-link slot stays** (`ScreenHeader` `link-label` /
  `link-name`, `LaptopShell`, `ScreenContext.setHeaderLink`): no screen uses
  it since the details merged in, and the contract-component tests still
  cover it.
- **Coveralls**: merging removed `RideDetail.ts`'s duplicated screen plumbing
  (−333 covered lines, −179 branched); `SummaryEdge.test.ts` covers the merged
  screen's defensive paths (malformed DTO shapes, layout switches, wide error
  states, action guards) and offsets the dip.

Tests: `src/screens/Summary.test.ts` (historical `ride_detail` read, the
`Ride details` title, the wide header title + meta, the gone Details link and
`details` action, the wide action row Delete…/Export/Done, the HR-zone block
rule in both layouts), `src/screens/SummaryDetails.test.ts` (the L11 blocks on
the merged screen: meta/sources/HR-zone helpers, the detail graph face on the
wide screen, five HR rows and `HR max not set`, Export and the wide export
dialog, the delete confirmation and `delete_ride`, error / retry / lifecycle),
`src/screens/SummaryEdge.test.ts` (defensive branches), `src/app.test.ts` +
`src/app-wide.test.ts` (seven routes, no `detail` route, the History row
opening the summary as Ride details with the back chevron to History),
`src/screens/History.test.ts` (both rows emit `route: "summary"`),
`src/ride/RideGraph.test.ts` (two faces), `tests/summary-screen-css.test.ts`
(the ride-details block and L11 action floor, the 520 px detail plot) and
`e2e/summary.spec.ts`, `e2e/history.spec.ts`, `e2e/routes.spec.ts`,
`e2e/export-flow.spec.ts`, `e2e/wide.spec.ts`, `e2e/smoke.spec.ts` (History
row → summary in historical mode titled `Ride details`, the merged blocks and
the NFR-63 gate).

## Workouts list: more height per entry (v0.1.3)

Operator report 2026-12-19 (v0.1.3): "add a bit more height to the workouts to
let them render better" — the workouts list is the L01 library in
`ui/src/screens/ChooseWorkout.ts` (the laptop `home`/`choose` route; the
compact 02 Choose rows already carry the 326 x 72 thumbnail at its own size
and are unchanged).

| Piece | Before | After |
|---|---|---|
| `.sb-screen-choose-workout__wide-row` | `min-block-size: 56px` | `min-block-size: 72px` |
| `.sb-screen-choose-workout__wide-thumb` | `240 x 40` fixed strip | `inline-size: 240px; block-size: auto; aspect-ratio: 326 / 72` (240 x 53) |
| rendered profile | the 326 x 72 scene letterboxed (`xMidYMid meet`) into the 40 px box → 181 x 40 | fills the 240 px box at its own aspect → 240 x 53 |

**Recorded decisions**

- **The width stays 240 px; only the height grows.** The 326 x 72 scene at
  240 px wide is 53 px high, so the thumbnail box drops its fixed `40px`
  strip and takes the scene's own aspect. A wider thumbnail would squeeze the
  text column once the detail panel is open (640 + 488 at 1440): the
  preselected head needs ~405 px and has 352 px at 240 px wide.
- **Both heights move together.** 72 px = 53 px thumbnail + the row's 2 x 8 px
  block padding; the two text lines (name/meta over description) fit inside.
  The L01 frame draws 108 px rows with a 420 x 68 preview — the row is still
  not the frame's height, just tall enough for the profile to render.
- **No compact change.** The phone/medium row's `<sb-workout-profile>` already
  renders 326 x 72 (its master size).

Tests: `tests/choose-workout-css.test.ts` (the 72 px row and the thumbnail's
326 x 72 aspect rule, no 40 px strip) and `e2e/wide.spec.ts` (the 1440 px
library: row height >= 72, thumbnail box 240 x 53, NFR-63 layout gate).

## Bugfix v0.1.4: graph borders, contrast, playhead, skip and one clock

Operator bug report 2026-12-19/20 (v0.1.4): six items against the graph and the
workout previews.

| Item | Change |
|---|---|
| 1. Box borders in another colour | `--color-border-surface` (= `color.bg.surface`) and `--color-border-raised` (= `color.bg.raised`) in `semantic.css`; every box container (cards, dialogs, menus, chips, inputs, segmented tracks, stat cards) paints its border in the colour of its own fill. `WorkoutProfile` bars drop the contrasting `stroke` (`stroke="none"`, fill alone) so a run of red blocks no longer overlays rims. Structural rules (header/table/section dividers) keep `color.border.subtle`, action buttons keep the `--action-*-border` outlines. |
| 2. Graph colours too grey/light | `--zone-zN-fill` raised from 20 % to 35 % (dark) / 28 % (light) and defined per theme with that theme's zone hex; `--color-data-grid` raised one step (`#2E3947` / `#D9DFE8`); `OverviewStrip` block fill opacity 0.22 → 0.35. Recorded departure from style-guide §13 rule 6's 18–22 % (operator asked for more contrast). |
| 3. Playhead shows the workout time | The playhead is driven by the plan position (the core's plan clock), not the ride clock: after a skip it jumps to the next block's start. |
| 4. Skip does not jump | The `next_block` **fixture** answer now advances `blockIndex`, `blockRemainingMs`, `targetW` and the plan position (it used to echo the unchanged snapshot, so `?fixture=` showed no jump). The app-live test asserts the click replaces the block on screen. |
| 5. Indicator far too bright | `RideGraph` playhead line + knob and the `OverviewStrip` cursor use `color.text.secondary` (the graph's axis grey) instead of `color.text.primary`. |
| 6. Two time sources | New `workoutClock(dto)` (now `screens/workout/clock.ts`, re-exported by `screens/Workout.ts`) derives `{ elapsedMs, totalMs, progressPermille }` once per render pass from `blockIndex`, `live.blockRemainingMs` and the overview durations. The graph (`elapsedMs`/`totalMs`), the chart span line, the overview cursor and the compact zone bar all read this one clock, so they cannot disagree. |

**Recorded departures**: style-guide §13 rule 6 (fills 18–22 %) — the 20 % fill
read grey, the operator asked for more contrast; the contract components
`OverviewStrip`'s cursor colour (`text.secondary` instead of `text.primary`)
and the box borders of the contract cards (P1 border-as-fill rule).

Tests: `src/screens/Workout.test.ts` (`workoutClock` unit cases incl. skip,
clamping, missing/empty data; wide screen playhead + overview cursor both move
75 % → 88 % on a skip snapshot), `src/app-live.test.ts` (Next renders the next
block), `src/fixtures/transport.test.ts` (`next_block` advances the snapshot),
`src/ride/WorkoutProfile.test.ts` (bar has no stroke), `tests/border-fill-css.test.ts`
(border-as-fill contract for every box container), `tests/wide-ride-css.test.ts`
(playhead token, two-theme zone fills) and `src/components/OverviewStrip.test.ts`.

## Bugfix v0.1.6: live ride view switch, no chart labels, forward 10-minute window, footer scale

Operator bug report 2026-12-20 (v0.1.5) against the wide L03 Ride.

| Item | Change |
|---|---|
| 1. View switch: `10 min` / whole workout | The whole-workout option reads **`Full workout`** (new catalogue strings `screens.workout.wide.window10` / `windowWhole`), never the workout's duration (`90 min` read like a second window length). The `<sb-ride-graph>` click handler no longer compares the pressed option with its own `#mode` copy before emitting `sb-action { name: "window", mode }` — the screen owns the mode, and the duplicated guard could swallow a press whenever the element's copy had been forced (`whole` for a workout inside the rolling window), so the switch looked dead. |
| 2. Two labels gone | The `LIVE RIDE GRAPH` overline and the duration line at the top right (`10 MIN · 27:30 – 37:30` / `WHOLE RIDE · 00:00 – 50:00`) are removed: the screen passes `label: ""` and `meta: ""` to the contract `ChartPanel` (both hidden), and `liveGraphSpanText` plus its four `span*` strings are gone. `chartLabel` stays as the plot's `aria-label`. |
| 3. 10-minute view shows the coming minutes | `liveGraphRange("10min")` is now `{ minS: elapsedS, maxS: elapsedS + min(10 min, workout) }`: "now" sits at the left edge (the playhead at 0 %), the next ten minutes of the zone-filled plan run to the right. The window is not clamped at the plan end, so the last minutes of a ride keep a stable scale; the x axis falls back to the six even splits (`37:30 … 47:30`). |
| 4. Scale control in the footer | The `ScaleStepper` (WKT-29) moved from the `RideTopbar`'s top-right slot into the wide bottom bar, directly beside the one ERG|SIM switch: footer order `sb-bottom-bar-two-action` → `sb-scale-stepper` → `sb-segmented-control`. The one stepper element travels between the compact band and the wide footer (`ensureChildren` on both layout paths), so no second stepper exists; a free ride keeps no scale control anywhere. `RideTopbar` keeps its contract slot and the screen passes `scaleHidden: true`. **Superseded by #789**: the footer order is now `sb-bottom-bar-two-action` → `div.sb-screen-workout__chips` → `div.sb-screen-workout__wide-bar-end` `[stepper, sb-segmented-control]` (chips centred between the two equal side clusters, stepper right of the chips, ERG\|SIM rightmost). |

**Recorded departures**: WKT-29 and the L03 master place the laptop scale
control inside the `ride-topbar` (`1226, 4`) — the operator's v0.1.6 report
moves it to the footer beside the mode switch, so the contract slot is hidden
on this screen. Issue #789 moved the scale control right of the centred chips
(footer order `sb-bottom-bar-two-action` → `div.sb-screen-workout__chips` →
`div.sb-screen-workout__wide-bar-end` `[stepper, sb-segmented-control]`), so
the "beside the mode switch" order above is superseded. The 10-minute window no longer ends at the newest sample
(LIVE-02 / live-02-window.md's rolling window); the operator asked for the
coming ten minutes instead. The ChartPanel overline and meta are hidden on the
live chart (the contract component keeps both props).

Tests: `src/ride/RideGraph.test.ts` (forward range at 0:00 / 2:00 / 37:30 /
past the plan end, the `10 min` | `Full workout` options, the playhead at 0 %
in the window, every switch press emitting its action), `src/screens/Workout.test.ts`
(topbar scale hidden + footer order and value, hidden panel label/meta, the
switch toggling both ways with the playhead 75 % → 0 % → 75 %, free ride
without a stepper, the empty-screen → free-ride poll keeping the bar
identity), `tests/wide-ride-css.test.ts` (the footer stepper's flex rule) and
`e2e/wide.spec.ts` (L03 at 1440 px: hidden labels, footer order, both labels,
the switch and the 0 %/75 % playhead).

## Bugfix v0.1.6: Ride-Start-Screen hinter dem Ride-Nav-Eintrag

Operator report 2026-12-20 (v0.1.5): the Ride item in the NavRail / phone tab
bar landed on the library the athlete already saw; there was no entry between
picking a workout and a free ride.

| Item | Change |
|---|---|
| 1. New `rideStart` route | `RouteName` gains `rideStart` (back edge `home`), registered in `SCREENS`; wide route inside the LaptopShell with title `Ride`, rail item `ride` active, and compact ScreenHeaderPhone `Ride` plus the phone tab bar with the `ride` slot active. No phone header / tab bar in the wide block. |
| 2. Ride nav item | `handleNavItem("ride")` with no active ride now opens `rideStart` instead of `choose`; an active ride still returns straight to the `workout` route and starts nothing. |
| 3. Two options | `ui/src/screens/RideStart.ts/.css`: `Choose workout` (ButtonPrimary) emits `{ name: "chooseWorkout", route: "choose" }`; `Free ride` (ButtonSecondary) emits the same `{ name: "freeRide", route: "workout", freeRide: true }` action Home's entry uses, so the shell answers it with `start_free_ride` and seeds the workout route. Nothing starts on mount. |

Tests: `src/screens/RideStart.test.ts` (both options and their action
payloads, malformed/own-action guards, compact vs wide composition with the
one set of action nodes), `tests/ride-start-css.test.ts`, `src/app.test.ts`
(Ride tab opens `rideStart` without a start command, Choose workout → choose,
Free ride → `start_free_ride` + workout, active ride still reopens workout),
`src/app-wide.test.ts` (wide rail: `rideStart` in the LaptopShell, header
`Ride`, rail active, Choose workout → library), `e2e/routes.spec.ts` and the
six-width smoke case for `rideStart` in `e2e/smoke.spec.ts`.

## v0.1.6 Settings — read-only cards of one height + dialogs (FTP, Max HR, Retention)

Operator report 2026-12-20 (v0.1.5): "Die Kacheln sind nicht gleich hoch. Zudem
ist die Einstellung nicht intuitiv. Vielleicht braucht es einen Dialog fuer die
Anpassung. Und Settings visualisiert erstmal nur."

| Piece | Change |
|---|---|
| One card template | `src/screens/SettingsCard.ts` (`<sb-settings-card>`, a screen-level composite — not a contract master): `SectionLabel`, large value + unit, one caption, an optional `bodySlot` and one action button (contract `ButtonSecondary`, labels `Edit` / `Change…`). Read-only: no role, no tabindex, no click handler; the action button is the only control. |
| Equal heights | `Settings.css`: one `.sb-settings-card` box (bg.surface, border.surface, radius.md, `var(--space-4)` padding, shared `min-block-size: calc(var(--space-5) * 7)`); the sections grid is `align-items: stretch`, the wide two-column grid (under the 1152 column) adds `grid-auto-rows: 1fr`, so every row — FTP beside Max HR, the full-width zones card, Privacy & data — has the same height. Compact is one column. |
| Four cards | (1) FTP: `200` + `W`, caption `defaults to 200 W` while ftpIsDefault / `applies from the next segment boundary` otherwise, `Edit`. (2) Max heart rate: `184` + `bpm` or muted `Not set`, caption `measured` / `estimated ±10–12 bpm`, `Edit`. (3) Heart-rate zones: full width (`grid-column: 1 / -1`), the five bands on their own heart-rate ramp `zone.h1` … `zone.h5` — compact `HrZoneRow` rows, wide five band columns — display only, `Set max heart rate first` without max HR. (4) Privacy & data: `Retention · Keep raw forever` (12 / 6 months), caption `Nothing is deleted automatically.`, `Change…`. The Scale read-out and the control-mode row are removed. |
| FTP dialog | `DialogShell` + `DialogForm` (closable false): title `FTP`, number field + `−`/`+` stepper (5 W, clamped to the internal 150–400 W bounds), unit `W`, hint caption `applies from the next segment boundary` (no range figures, operator decision 2026-12-20), Cancel / Save. Inline error on an invalid entry (no command; the message names 150 to 400 W); Save calls `save_settings { patch: { ftpW } }` and the rebuilt PreRide answer re-renders the FTP card. |
| Max-HR dialog | Title `Max heart rate`; `SegmentedControl` switches `Measured` (bpm field + Save -> `save_max_hr { request: { bpm } }`) and `Estimate from age` (age field + `Estimate` -> `estimate_max_hr { request: { age } }`, the answer prints `186 bpm · estimated ±10–12 bpm` plus the typical-deviation note; Save persists and closes). A stored estimate opens in Estimate mode. |
| Retention dialog | Title `Retention`: radiogroup Keep raw forever / 12 months / 6 months, consequence line from `retention_preview { policy }` (count only), rule line, `Delete old rides…` (disabled at 0 rides) and Cancel / `Apply` -> `save_retention_policy { policy }`. `Delete old rides…` opens the existing `DialogDanger` confirmation (`Delete N rides?`, the consequence `Deletes the N rides older than <12|6> months on this device.`, Cancel / `Delete N rides` -> `delete_expired_rides { policy, confirmed: true }`) above the retention dialog. |
| Focus / Esc | Esc and Cancel close the topmost dialog without saving; Tab / Shift+Tab stay inside the open dialog (focus trap over its focusable controls); opening focuses the first field / selected policy row and closing returns focus to the card's action button. Scrim taps emit the dialog's Cancel. |

**Recorded departures**: the wide zones card uses five band columns instead of
the L07 five-row table so that all four wide rows can share one height under
`grid-auto-rows: 1fr`; the 2026-12-20 card overrides the v0.1.3 athlete block
(inline FTP edit, scale + control-mode read-outs). `estimate_max_hr` persists
the derived max HR (the backend has no dry-run), so `Estimate` already stores the
estimate and `Save` confirms/closes (or re-estimates a changed age).

Tests: `src/screens/Settings.test.ts` (card template + read-only cards,
FTP dialog open/stepper/validation/save/cancel/failure/stale answers, Max-HR
Measured + Estimate modes, Retention dialog + nested delete confirmation,
focus trap and focus restore, wide bands, error/retry, lifecycle),
`tests/settings-css.test.ts` (card template, stretch/1fr equal heights,
full-width zones card, 44 px floors, neutral palette), `tests/border-fill-css.test.ts`
(new card/input box selectors) and `e2e/settings.spec.ts` (equal card heights
measured at 1440 px, all three dialogs, NFR-63 at every width with and without a
dialog).

## Bugfix v0.1.6: History — no row highlighted at rest (hover/focus only)

Operator report 2026-12-20 (v0.1.5): "In der History ist immer der erste Eintrag
blau hinterlegt (sieht aus wie ein haengender Hover/Focus-Stil)." The L12 laptop
table selected the first ride on every render (`resolveWideSelection` fell back
to `rides[0]`), so its 1 px `accent.brand` outline looked like a stuck hover or
focus state.

| Piece | Change |
|---|---|
| No selection on load | `History.ts`: `renderWide` resets `#selectedRideId` before building the table; every row renders `data-selected="false"`. The old first-row fallback is gone. |
| Focus is the selection | `focusin` on a wide row selects it (the brand outline follows the actually focused row); `focusout` clears it (`clearWideSelection`), so moving to a filter leaves no row highlighted. Rebuilt tables (sort/filter/range) start unhighlighted. |
| Keyboard | ↑ / ↓ still move selection + focus (Enter opens the selected/focused row, opening nothing while no row is focused); an arrow with no focused row starts at the first row. |
| Hover / focus classes | `History.css`: compact `.sb-screen-history__row:hover` / `:focus-visible` and wide `.sb-screen-history__wide-row:hover td` / `:focus-visible td` take `background-color: var(--color-bg-subtle)` (style-guide §19); no row rule highlights a position or a row at rest. Compact rows gained the pointer-hover fill and transition they were missing. |

Recorded departures: the L12 frame draws `row-1` as the selected row; the
operator overrides that — the outline now means focus, not list position. The
compact row's `:focus-visible` fill sits beside the global 2 px focus ring
(focus.md R1 forbids re-filling on focus; the operator asked for the focused
entry to be the highlighted one).

Tests: `src/screens/History.test.ts` (no row highlighted on load, focus selects
and focusout clears, arrows move selection with focus, Enter opens the focused
row, rebuilt table unhighlighted, compact rows carry no highlight marker),
`tests/history-css.test.ts` (hover/focus-visible row rules, no positional
highlight rule) and `e2e/history.spec.ts` (no `data-selected="true"` row at
load; hovered row's cell fill changes and reverts at 1440 px and 390 px; the
keyboard walk still moves the selected row and Enter opens it).

## Bugfix v0.1.6: live ride — window switch, 30 s look-back, bare playhead, Next at the last block, footer, overview labels

Operator report 2026-12-20 (voice message) against the wide L03 live ride.

| Item | Change |
|---|---|
| 10 min / Full workout switch | The root cause of the swallowed clicks was the 10 Hz poll re-rendering the graph's DOM: every tick rewrote the switch buttons' `textContent` (a new text node), `aria-pressed`, classes and host attributes, and called `setSize` / `setData` on uPlot. A click whose press and release fell on two sides of a poll lost its target (measured on the built harness: 20 button child-list mutations and 10 canvas resizes per second). `RideGraph` (and `SbBottomBar`, `SegmentedControl`, `ScaleStepper`, `SbButton`, `OverviewStrip`, `Workout`'s hidden flags) now write on change through the `lib/element.ts` helpers: an unchanged poll tick produces zero DOM mutations (the e2e asserts it), `setSize` runs only on a size change and `setData` only when the aligned data truly differs. The screen's `requested === graphWindow` early return is gone — every press is answered; no guard swallows a click. |
| 30 s look-back | `liveGraphRange` in the 10-minute mode is `minS = max(0, elapsed − 30)`, `maxS = minS + min(10 min, workout)`: 30 s of the past plus the next 9:30, now at 5 % of the plot. The left edge clamps at 0:00 at the workout start (no jump); the end stays unclamped so the axis does not rescale through the last minutes. The six even x splits stay readable. |
| Playhead | `.sb-ride-graph__playhead` is a bare 2 px line — the `::before` knob/dot is removed; the node is reused across polls and only its `left` moves. |
| Next at the last block | `isLastBlock(dto)` (`blockIndex + 1 >= blockCount`) drives a new `secondary-disabled` / `primary-disabled` prop pair on the `SbBottomBar` slots (native `disabled` button, muted label, still visible). `Workout.ts` stops a stray `next` at the last block and `app.ts`'s `next` command guard returns null when `Workout.nextAvailable()` is false — the core's `NoNextBlock` can no longer put the shell into its error state. |
| Footer | `Workout.ts` passes `label: ""` to its `ScaleStepper`, so the `SCALE` word is gone in both layouts (the one stepper element travels between band and footer); the stepper's label slot is hidden and empty, leaving Next/Pause, the stepper and ERG/SIM on one 44 px line (vertically centred, measured in Playwright). |
| Overview labels | `OverviewStrip` measures the rendered segment widths and the label text (a hidden in-component probe span, character-width fallback when no layout exists) and draws `overviewLabelPlan`: the block's own label where it fits, `Block N` where it does not and the number fits, nothing where even that is too wide. Labels are re-fitted on resize; item order, zone colours and the cursor are unchanged. `tests/fixtures/session-state-dense.json` (`?fixture=dense`, 14 short blocks, last block) drives the 1200/1440 bounding-box test. |

Recorded conflicts: the style-guide / WKT-29 master draws the `SCALE` word over
the stepper and the knob on the playhead; the operator overrides both
(2026-12-20). The 10-minute window's 30 s look-back extends LIVE-02's coming-ten
-minutes window from v0.1.6; the master's `10 MIN` span line stays gone.
`SbBottomBar`'s slot specs gain an optional `<attr>-disabled` flag (a generic
addition; the contract components' slot order and boxes are unchanged).

Tests: `src/ride/RideGraph.test.ts` (look-back ranges incl. the 0:00 clamp, 5 %
playhead, write-on-change mutation-free re-render, playhead reuse/removal,
`samePlotData` branches), `src/components/OverviewStrip.test.ts`
(`overviewLabelPlan`, fit on resize, probe fallback, cursor-only updates,
plain labels without layout), `src/screens/Workout.test.ts` (Next disabled at
the last block and re-enabled off it, no `next` bubbling at the last block,
every window press answered, bogus mode ignored, no `SCALE` label, wide footer
Next disabled), `src/components/BottomBarTwoAction.test.ts` (slot disabled
prop + attribute reflection, disabled click guard), `src/lib/element.test.ts`
(write-on-change helpers), `src/app-live.test.ts` (last block: no
`next_block` call, no shell error) and `e2e/live-fixes.spec.ts` (10/10 clicks
each direction at 1280/1440 under the stopped clock with poll ticks between
clicks, zero idle graph mutations, bare playhead, footer 44 px line, denser
overview at 1200/1440, disabled Next).

## Bugfix v0.1.6: Workouts-Laptopansicht — Vollbreite für die Preview, ruhigerer Profilgraph, FTP-Achse 25 %, Repeat-Bounds weg

Operator report 2026-12-20 (voice message) against the wide L01 Workouts
composition.

| Item | Change |
|---|---|
| Full-width preview | The 1152 px R2 cap and the centred `margin-inline: auto` on `.sb-screen-choose-workout__wide-layout` are gone. The LaptopShell's 24 px content inset is the only side margin left, and with a row opened the grid is `minmax(0, 640px) minmax(0, 1fr)`: the list keeps its 640 px column and the whole extra width goes to the detail/preview panel (424 / 488 / 968 px at 1200 / 1440 / 1920). Compact/medium are unchanged. |
| Quieter preview graph (x axis) | `WorkoutProfile`'s label width estimate is now the measured 7.2 user units per character (11 px caption, 7.13 measured on "Warm-up"; the old 5.6 estimate let labels touch). Time labels are placed greedily: 0:00 (left-anchored) and the total duration (right-anchored) always print; an interior boundary prints only when its estimated box stays inside the plot and keeps a 10-unit gap to the previous label and to the total — otherwise it is dropped (the short tick stays). Segment labels must fit their block with the same estimate and keep a 6-unit gap to the previous printed one; crowded/narrow blocks keep the label as the segment `<title>`. |
| No vertical interval rules | The `__boundary` rules at every internal block boundary are gone — bar height and zone colour carry the intervals. Axis rules, horizontal gridlines (one per % FTP tick above the baseline) and the short boundary time ticks remain. |
| 25 % FTP axis | The `% FTP` axis ticks every 25 % (250 per-mille) from 0 to the ceiling; the ceiling rounds up to the 25 % raster with a 100 % minimum, so 100 % is always a labelled tick. One horizontal gridline per tick, and the W column (`round(permille × ftpW / 1000)`) labels the same heights. |
| Repeat bounds line | `ChooseWorkout` passes `bounds: ""` to the repeat `Stepper` (the contract component already hides its bounds line on `""`), so the `1 – 99` caption is gone. The contract `Stepper` itself is unchanged. |

Recorded conflicts: style-guide §10 asks for a grid at every label (kept:
horizontal gridlines at every 25 % tick) while the earlier WKT-04 renderer drew
only the 50 % and 100 % lines and full-height boundary rules; the v0.1.6
report overrides the boundary rules and asks for the 25 % ticks — the README's
UI-08 table still notes the DTO carries no label-metrics API, so the
per-character estimate is the documented stand-in (now measured on the built
SVG). `ui/e2e/wide.spec.ts` sets the 1920 viewport height to 900 while the
1920 preview is ~1050 px tall: the page scrolls vertically there (never
horizontally — `scrollWidth <= innerWidth` in every width of the panel-growth
test).

Tests: `src/ride/WorkoutProfile.test.ts` (no boundary rules + tick count, 25 %
ticks with 100 % always present, FTP 150 W / 200 W / 300 W and 225 W half-up
watts, 125 % / 130 % ceiling raster, greedy dense-plan time labels within the
plot, degenerate zero-duration block, crowded segment labels, `<title>`
fallback), `src/screens/ChooseWorkout.test.ts` (repeat stepper bounds hidden
and empty, value/unit unchanged), `tests/choose-workout-css.test.ts` (no 1152
cap, no `margin-inline: auto`, `minmax(0, 640px) minmax(0, 1fr)`),
`e2e/wide.spec.ts` (full-width content slot at 1200 / 1440 / 1920, panel grows
with the viewport while the list stays 640 px, no horizontal scroll, full
profile labels neither overlap nor leave the SVG frame at a 488 px and a
1200 px panel, no boundary elements, 25 % axis labels, hidden repeat bounds).

## Bugfix v0.1.6: Free ride — Start-Button und 5-Sekunden-Countdown vor dem Start

Operator report 2026-12-20 (voice message): a Free ride tap started the ride at
once. The planned-workout GO flow stays instant.

| Item | Change |
|---|---|
| Entry actions | `Home`'s Free ride entry and `RideStart`'s `Free ride` option both emit `route: "freeRideStart"`; the shell navigates to the new step instead of calling `start_free_ride`. `app.ts`'s `freeRide` action never starts a ride. |
| Free-ride start step (`ui/src/screens/FreeRideStart.ts/.css`) | New route `freeRideStart` (`sb-screen-free-ride-start`): the mode line `Free ride · Manual resistance` (SIM/manual resistance, WKT-26 — the same words as the DSN-14 paused card), one primary `Start` action, and a hint line. Compact: the contract `ScreenHeaderPhone` `Free ride` with the back chevron, no tab bar (a flow step; unlike 02 Choose workout, which mounts the Workouts bar, ISSUE-458); wide (≥ 1200 px): a `LaptopShell` route with the header/back chevron and the Ride rail item active, the body in a centred 480 px column. |
| Countdown | `Start` runs a visible 5 s countdown in the screen: the DSN-14 resuming card's anatomy — `Starting in` caption, 44/600 figure counting 5, 4, 3, 2, 1 (metric-large, 1.0909 line box), five-segment lead-in track lighting the seconds left. `Start` is disabled while counting. |
| Launch | The screen emits `{ name: "startFreeRide" }` on its host once, at exactly 5 000 ms (100 ms timer, `Date.now()` elapsed check — no 1 Hz tick overshoot, no 6th second). The shell answers it with `runStartFreeRide()`: `start_free_ride`, then the `workout` route with the snapshot. |
| Abort | Leaving the step (back chevron compact or wide, unmount) kills the timer in `disconnectedCallback`; a partial countdown starts nothing. `back` returns to where the step was opened from (`#freeRideOrigin`: rideStart or Home; rideStart when no origin is known). |

Recorded conflicts: the operator's "kurzer Startschritt" is a new route
(`freeRideStart`) rather than a second step state inside `rideStart`, so both
entries (Home and RideStart) reach the same screen and the wide shell carries
its own header/back chevron. The free-ride step has no phone tab bar (flow step
convention). The static fixture transport answers every poll with its planned
`session_state`, so the browser harness proves the route/step flow but not the
`data-ride="free"` word (covered by `app-live.test.ts` at the command
boundary).

Tests: `src/screens/FreeRideStart.test.ts` (compact/wide render, the 5 … 1
countdown with segment lighting, launch exactly at 5 000 ms once, second-start
guard, abort on leave/reconnect, own re-emit/malformed detail guards, module
lifecycle), `src/app.test.ts` (nine routes, free-ride step from RideStart and
Home, back origins and the no-origin fallback, no `start_free_ride` before
5 000 ms, abort on back), `src/app-live.test.ts` (Home → step → countdown →
`start_free_ride` → SIM session), `src/app-wide.test.ts` (LaptopShell step
with back chevron, full-bleed L03 after launch, wide back aborts),
`src/screens/RideStart.test.ts` / `src/screens/Home.test.ts` (route
`freeRideStart`), `src/fixtures/transport.test.ts` (`start_free_ride` answers
the free SIM session), `tests/free-ride-start-css.test.ts` and
`e2e/routes.spec.ts` + `e2e/smoke.spec.ts` (the `?route=rideStart` flow under
the Playwright clock, the new route at the six widths).

## Follow-up (v0.1.7+): Settings option for the athlete's own name (operator request 2026-12-20)

The v0.1.6 fix removed the hard-coded "Xy8000" athlete line (and its divider)
from the NavRail foot until a name option exists (PR #200). This card brings the
option and the line back — only while a name is set; there is **no default**.

| Piece | Change |
|---|---|
| Domain rule | `sb-domain/src/athlete_name.rs`: `ATHLETE_NAME_MAX_CHARS = 40` (characters, not bytes) and `normalize_athlete_name(raw) -> Result<String, DomainError>` — trims surrounding whitespace, the empty result means "no name", refuses control characters (`AthleteNameControlChar`) and more than 40 characters (`AthleteNameTooLong { length, max }`) loudly instead of cutting. |
| Store | Migration `0019_athlete_name.sql`: `ALTER TABLE settings ADD COLUMN athlete_name TEXT NOT NULL DEFAULT '' CHECK (length(athlete_name) <= 40)`; `CURRENT_SCHEMA_VERSION = 19`. `SqliteStore` reads the column as the normalised name (a stored un-normalised row is a corrupt-row `PortError::Store`, PLT-09) and refuses an un-normalised patch before the transaction. `SettingsPatch.athlete_name: Option<String>` (`Some("")` clears, `None` keeps); `AthleteSettings` gains `athlete_name` (empty on a fresh store; `Copy` → `Clone`). `InMemorySettings` mirrors the check; the settings port contract pins defaults/save/keep/clear/refuse. |
| Use case + DTO | `sb-app`: `Settings::set_athlete_name(raw)` goes through the domain rule and one partial write (FTP and its default flag untouched); `AthleteSettingsView.athlete_name`. `sb-ipc`: `AthleteSettingsDto.athleteName`, new `SaveAthleteNameDto { name }` (`ts.rs` decl order + `ipc.generated.ts`), goldens `athlete_settings_dto.json` / `athlete_settings_unset_dto.json` now carry the field and `save_athlete_name_dto.json` is new. Full-store dump (`full-store-export.md`) gains the twelfth settings column (`athlete_name`). |
| Tauri command | `save_athlete_name(request: SaveAthleteNameDto)` forwarder in `commands.rs`, registered in `generate_handler!` (42 commands; `check-command-registry.py` PASS + self-test 6/6); `service.rs` reuses the max-HR write path (renamed `write_athlete_settings`), answers the rebuilt `AthleteSettingsDto`. `apps/laptop/src-tauri/tests/athlete_settings.rs` proves trim, refuse (41 chars, newline), persistence across a reopen and the clear. |
| Settings card + dialog | `src/screens/Settings.ts`: fifth card `Athlete name` of the one `sb-settings-card` template — stored name or muted `Not set`, caption `shown in the navigation rail` only while a name is set, `Edit`; `DialogShell` + `DialogForm` with a text field (`maxlength` 40, aria-label), hint `up to 40 characters · leave empty to show no name`, inline validation message for an over-long/control-character value (no command), Cancel / Save → `save_athlete_name { request: { name } }`, stale-answer and busy guards like the FTP dialog. |
| Wide layout | `Settings.css`: the wide two-column grid keeps FTP | Max HR side by side, the full-width zones card and the Privacy & data card; the new Athlete name card spans the full raster as the top identity row (`[data-layout="wide"] .sb-screen-settings__athlete-name { grid-column: 1 / -1 }`). |
| NavRail foot | `NavRail`/`LaptopShell` carry an `athlete` prop again (attribute `athlete`), but as an opt-in: `""` attaches neither the 1 px divider nor the name line (the v0.1.6 state). While a name is set the foot draws `hr.sb-nav-rail__divider` + `span.sb-nav-rail__athlete` under the device rows (hidden when the rail is collapsed). `app.ts` reads `athlete_settings` at boot (a failing read never fails the boot) and updates the rail from the Settings screen's `athleteNameChanged` action. |
| Strings | `screens.settings.cards.athleteName.*`, `screens.settings.athleteNameDialog.*` (label, `Not set`, `shown in the navigation rail`, dialog title/field label/aria/hint/invalid/saveFailed). |
| Fixture harness | `createFixtureTransport` remembers the stored name (trimmed, like the core): `save_athlete_name` stores it and answers the settings, and every `athlete_settings` / `save_max_hr` / `estimate_max_hr` answer carries it — the `?route=settings&fixture=default` harness round-trips the name across navigation and reload. |

Recorded conflicts / decisions: the L07 Settings frame drawn before v0.1.6 had an
inline athlete block; the 2026-12-20 card keeps the read-only card + dialog
pattern and adds a fifth card. The contract `docs/design-system/component-contract.json`
still describes the Penpot rail-foot `athlete` master (Penpot is out of
infrastructure); the component now renders the athlete line only when a name is
set, with no master sample. `docs/planning/bluetooth-integration-plan.md`'s
command count moves 41 → 42 in the same commit as the new command.

Tests: `crates/sb-domain/src/athlete_name.rs` (trim/keep/empty/limit/control
character), `crates/sb-adapter-store/tests/settings_sqlite.rs` (migration 19
column, store round-trip, corrupt-row refuse, trigger/typed-column checks
updated to 19), `crates/sb-app/tests/settings.rs` (set/trim/clear/refuse), `crates/sb-ports` contract
via `sb-testkit` (item 10), `crates/sb-ipc/tests/athlete_settings_json.rs`
(`athleteName` in both goldens, `SaveAthleteNameDto` golden + TS decl),
`apps/laptop/src-tauri/tests/athlete_settings.rs` (shell round-trip/open/clear),
`ui/src/screens/Settings.test.ts` (card + dialog open/save/cancel/validation/
failure/stale/busy, helper copy), `ui/src/components/NavRail.test.ts` +
`LaptopShell.test.ts` (athlete line only while set, collapsed hides it,
no placeholder), `ui/src/app-wide.test.ts` (boot read, rail update from
`athleteNameChanged`, failing boot read), `ui/src/fixtures/transport.test.ts`
(stateful name) and `ui/e2e/settings.spec.ts` (five cards at 390, the
Athlete-name dialog with inline validation/save/Cancel/Escape, the wide rail
foot line + divider appearing and disappearing with the name).

## Bugfix v0.1.7: Workout-Profilgraph — normale Schriftgröße, nur Watt links, FTP-Marke, Intervall-Linien

Operator report 2026-12-20 (voice message) against the v0.1.7 full profile in
the workout detail (`ui/src/ride/WorkoutProfile.ts/.css`, used by
`ChooseWorkout` on L01 and the compact detail).

| Item | Change |
|---|---|
| Normal font size at every panel width | The full scene is no longer a 358 × 240 viewBox stretched into the detail panel (it grew every label 1.36×/1.79× at 488/640 px). `render(profile, mode, width?)` takes the measured host width and draws a `{width} × 240` viewBox with **1 user unit = 1 CSS px**; the `WorkoutProfile` element feeds its `clientWidth` in and re-renders on a `ResizeObserver` (falls back to 358 px without layout). Axis/segment labels stay `--type-caption` 11 px, the repeat count `--type-label` 12 px; the extra width goes into the plot geometry. `render` stays pure. |
| Watts only on the y axis + FTP mark | The `% FTP` tick column and its labels are gone (one right-anchored watts column in a 56 px gutter, `round(permille × ftpW / 1000)`). The 100 % FTP tick — the athlete's current `ftpW` — carries `data-ftp="true"` and is highlighted with `--color-text-primary` semibold; no new colour token. A zero/non-finite `ftpW` omits the y labels (defensive). |
| Interval rules back, x ticks gone | A 1 px `--color-border-subtle` vertical rule at every internal block boundary, drawn behind the bars; the short `--tick` strokes at every block change on the x axis are removed. The baseline rule and the 0:00 / total time labels stay. |
| Segment labels and repeats | Segment labels prefer one line: fit its block -> one line; a single-word label wider than its block may overhang anchored under it (centre inside the block, box inside the plot, 6 px gap to the previous printed label) — so `Duration` and `Trapez` sit side by side on one line; otherwise the existing two-line wrap inside the block; otherwise dropped to the segment `<title>`. Time labels, the repeat bracket/count and segment labels keep their own rows and never share one. Full rule recorded under UI-08 above. |

Recorded conflicts / decisions: operator decision overrides `docs/requirements.md`
§8.3 ("power axis in W and % FTP") — the row and a 2026-12-20 revision note are
amended in the same PR, and ADR-0008 gains a dated amendment (watts axis
required stands; the `% FTP` fallback for a zero FTP is gone). Style-guide §10
rule 3 asks for ticks/labels in `type.caption` `text.secondary`; the FTP tick
uses `text.primary` 600 as the operator asked ("die FTP leicht highlighten")
and the interval rules use `color.border.subtle` behind the bars (style-guide
§10 says gridlines horizontal only — the operator explicitly asked for the
interval strokes back). The compact/phone panel and the text-free thumbnail are
unchanged (the 326 × 72 thumbnail keeps its own fixed scene).

Tests: `src/ride/WorkoutProfile.test.ts` (width geometry and 358 px fallback,
no x ticks + boundary rules behind bars, watts-only axis, `data-ftp` mark and
FTP changes, one-line `Duration`/`Trapez`, wrap/drop, single-line labels at a
1200 px panel, ResizeObserver re-render, no-ResizeObserver fallback),
`tests/workout-profile-css.test.ts` (FTP highlight rule, tokens) and
`e2e/wide.spec.ts` (boundary/tick counts, watts-only labels, `data-ftp` tick,
11 px / 12 px computed font sizes and 1:1 `getScreenCTM` scale at 1200 / 1440 /
1920, no text overlaps or spill at 1440 / 2152).

## Bugfix v0.1.7: Settings — Power zones | Heart-rate zones and the shared four-button FTP stepper

Operator report 2026-12-20 (Settings: zones + FTP dialog). Three bullets, one
component library:

- *"Bitte lege nach rechts die Herzfrequenzzonen untereinander und nach links
  die Wattzonen untereinander — gleiche Hoehe, genauso wie vorher, kein
  Freiraum."*
- *"Bei der Edit-Maske FTP in den Settings bitte noch die +-Werte +1 +5
  ergaenzen, bitte nutze die gleiche Komponente wie beim Workout und passe auf,
  dass sie ueber die gesamte Breite der Karte laeuft."*
- *"hoer auf, Komponenten doppelt zu entwickeln."*

| Piece | Change |
|---|---|
| Core power zones | `sb-domain/src/zone.rs`: `power_zone_ranges(ftp)` builds the seven fixed ANA-11 zones (Z1 Active recovery … Z7 Neuromuscular) with the style-guide §13 `% FTP` rows derived from `ZONE_LOWER_BOUNDS_PERMILLE` (lower bounds 56/76/91/106/121/151 %; `< 56 %`, `56–75 %`, … `> 150 %`) and the watt ranges at the athlete's FTP, half-up like `Target::resolve`; `sweet_spot_range(ftp)` is the named Sweet Spot band (88–94 %, never an eighth zone). `AthleteSettingsView` carries `power_zones` / `sweet_spot`; `AthleteSettingsDto` gains `powerZones` (`PowerZoneDto { zone, name, percentRange, wattRange }`) and `sweetSpot` (`PowerBandDto { name, percentRange, wattRange }`); goldens `athlete_settings_dto.json` / `athlete_settings_unset_dto.json` updated, new `power_zone_dto.json` / `power_band_dto.json`; `ipc.generated.ts` regenerated; the three athlete-settings fixtures carry the new fields. |
| Settings zones row | `Settings.ts/.css`: two cards of one `sb-settings-card` template in the same grid row on the laptop — left `Power zones`, right `Heart-rate zones` (compact: stacked, same DOM order) — stretched to one height (`align-items: stretch`) with `grid-auto-rows: auto` so the taller zones row does not pad the other rows (no free space); both `<slot>`s and lists fill the card (`flex: 1 1 auto`, 44 px row floor) so the shorter HR list stretches under its 5 rows. Power rows: zone-coloured 4 × 14 chip (`--zone-z1` … `--zone-z7`), `Z1 Active recovery`, `% FTP` range and watt range in a shared subgrid so the columns line up, then the Sweet Spot band line `Sweet Spot · 88–94 % · 198–212 W` in `--zone-ss` with the dashed 8 px key (`data-band="ss"`). HR card: the same vertical `HrZoneRow` list on both compositions (the old five-column wide band grid is removed), neutral palette (Q35 = b). |
| Shared FtpStepper | `ui/src/lib/ftpStepper.ts/.css` (`<sb-ftp-stepper>`, a non-contract shared module beside `tabBar` / `menu`; the component-coverage gate admits only Penpot contract codeNames under `ui/src/components/`, and the contract snapshot is frozen while Penpot is off). `FTP_STEPS = [-5, -1, 1, 5]`, `ftpStepGlyph`, `ftpStepLabel` (`Decrease/Increase FTP by n W`). Display mode = the wide pre-ride check's value slot (86 px, metric-medium 32/600, unit 13/400); `editable` mode = Settings' number field + unit growing across the full dialog card width. Buttons at `--density-target-min` (44 px analysis / 56 px phone), disabled when the clamped result equals the current value (WKT-08), one bubbling `sb-action { name, delta }`. One row `[−5][−1] · slot · [+1][+5]` with `flex-wrap: wrap`: on a narrow card `[+1][+5]` wraps right-aligned under the field. |
| PreRideCheck | Mounts `<sb-ftp-stepper>` (display mode) in the wide L02 check column; its own `__wide-ftp` / `__ftp-step` markup and CSS are removed. `FTP_STEPS` / `ftpStepGlyph` / `ftpStepLabel` are re-exported from the shared module. |
| Settings FTP dialog | Mounts the same `<sb-ftp-stepper editable>` (label hidden, `input` events bubble to the screen draft); the single `−/+ 5` buttons and their CSS/copy (`ftpDialog.aria/decrease/increase`) are removed; `focusInput()` keeps the number field as the dialog's first focus. Bounds stay 150–400 W, never printed; the inline invalid message still names the range. |
| Strings | `components.ftpStepper.inputAria` (`FTP in watts`), `screens.settings.cards.powerZones.{label, join}` (`Power zones`, ` · `). |

Recorded conflicts / decisions: style-guide §16 asks for a 190 px `−` / value /
`+` FTP stepper with ±5 W only; the operator explicitly asked for the
pre-ride four-button ±1 / ±5 stepper in the Settings FTP dialog as well (same
component, full card width), so §16's FTP step sentence is superseded on both
screens. `docs/requirements.md` WKT-16 already says the step buttons stop at
the bounds and does not fix step sizes; ANA-11 ("Sweet Spot … always shown and
labelled wherever zones appear") now holds in Settings too — no requirement row
was overridden. `FtpStepper` lives under `ui/src/lib/` rather than
`ui/src/components/` because `check-component-coverage.py` rejects any module
in `components/` that is not a Penpot contract codeName, and the contract file
(`docs/design-system/component-contract.json`) is generated from the frozen
Penpot file (Penpot out of infrastructure 2026-12-20); adding a fake codeName
or editing the generated contract would be worse than the `lib/` placement the
other non-contract shared modules already use. The old wide five-band column
layout of the HR zones card (UI-30) is superseded by the vertical list the
operator asked for.

Tests: `crates/sb-domain/src/zone.rs` (seven rows at 225 W, half-up watt
ranges, lower bounds, Sweet Spot band), `crates/sb-app/tests/settings.rs`
(view carries power zones + Sweet Spot at 200 / 225 W),
`crates/sb-ipc/tests/athlete_settings_json.rs` + `athlete_settings_mapping.rs`
(goldens, seven zones, band not a zone, TS decls),
`ui/src/lib/ftpStepper.test.ts` (helpers, display/editable modes, attribute
round-trip, bounds, actions, guards), `ui/src/screens/Settings.test.ts`
(six cards, power rows/ranges/Sweet Spot, vertical HR list on wide, helpers,
FTP dialog four-button stepper ±1/±5/bounds, null guards),
`ui/src/screens/PreRideCheck.test.ts` (shared stepper in the wide check),
`ui/tests/settings-css.test.ts` + `ui/tests/ftp-stepper-css.test.ts` +
`ui/tests/pre-ride-check-css.test.ts`, `ui/src/app-wide.test.ts`,
`ui/e2e/settings.spec.ts` + `ui/e2e/wide.spec.ts`.

## Bugfix v0.1.7: Moduswechsel SIM↔ERG — Ablehnung wird ein Hinweis, kein Absturz

Operator report 2026-12-20 (v0.1.7): *"Ich kann zum SIM-Mode wechseln. Wenn
ich dann allerdings wieder zum ERG zurueck gehe, crasht die App: 'no device
connected'. Bitte achte darauf, dass ich von ERG aus wieder zu SIM zurueck
laufen kann."*

| Piece | Change |
|---|---|
| `app.ts` | `rideCommandFor` marks the `mode` / bare `sim` actions as mode switches; `runModeCommand` runs `set_control_mode` and on a rejection hands the ErrorDto to the mounted screen (`Workout.rejectMode`) instead of calling `#fail`. The shell error state is never entered for a mode switch: the ride screen stays mounted, the 100 ms poll keeps running, the route stays `workout`. Other ride commands (`pause`, `resume`, `next_block`, `step_scale`, `notice_reopen`, `notice_action`) keep their `#fail` path. |
| `screens/Workout.ts` | `rejectMode(error)` drops the optimistic `#modeOverride` (the switch falls back to `modeOf(dto)`) and stores a local `#modeHint` from `modeHintFor(error)`: `warning` for the core's device refusals — DEV-05 `no device connected` → cause `Trainer not connected`, DEV-01 read-only / `FTMS … missing` → `Trainer is read-only`, §8.8 rule 5 without simulation control → `Trainer does not support SIM` — and `danger` for any other failure (a real write fault on a connected trainer), whose cause is the core's own message. Headline `Mode not changed`. The hint clears on the next mode request, on a core mode change (`dto` setter) and on a tap (`dismissModeHint` action, local, nothing sent to the core). |
| Hint surface | The existing reserved notice box, never a new surface (style-guide §9): phone = the `sb-notice` standing row inside the gauge's free lower band (same slot as a standing core notice, which takes precedence while it is open); laptop = the reserved rail's `rail-notice` row with `railState = recoverable` and no action slots (NTC-02: no dialog on the laptop). A tap on the row dismisses the local hint; a core standing notice keeps its `reopen` action. |
| Strings | `screens.workout.modeError.{label, noDevice, readOnly, simUnsupported, unknown}`. |
| Fixture transport | New set `no-device` (`?route=workout&fixture=no-device`): a planned ERG ride with no trainer; `set_control_mode sim` answers the SIM snapshot and is remembered by the harness (so the poll agrees), `set_control_mode erg` rejects with `NO_DEVICE_MODE_ERROR` (`unsupported: no device connected`). `withControlMode(session, mode)` builds the mode snapshot. |
| Backend | Unchanged: the core rule stands — ERG → SIM without a control channel is a pure mode change (`release_to_sim_without_control`), SIM → ERG without a trainer/control channel or on a read-only trainer is refused (DEV-05/DEV-01), a trainer without simulation control refuses SIM and stays in ERG. |

Recorded decisions: no requirement row is overridden — the behaviour implements
DEV-08 / WKT-18 and §8.8 rule 5 ("with the reason on screen") without the shell
crash; `docs/requirements.md` is unchanged. The refused switch is a local
hint, not a core notice record (no `NoticeDto` is invented, no ride-log row
is written — the core records nothing for a refused switch either). Tone
mapping: `warning` for the three device refusals, `danger` for a genuine write
fault — the same `Notice` contract tones, no new colours. The hint does not
auto-expire: the screen owns no clock of its own, so it stays until dismissed,
the next switch attempt or a core mode change.

Tests: `ui/src/app-live.test.ts` (refused SIM → ERG with DEV-05 and refused
ERG → SIM without simulation control: `error` null, error view hidden, route
`workout`, screen mounted, poll keeps running under fake timers, switch back
on the DTO's mode, hint label/cause; a later accepted switch clears the hint;
a real write fault shows the danger hint without a crash),
`ui/src/screens/Workout.test.ts` (`modeHintFor` mapping; `rejectMode`
fallback + status row + local dismiss; danger hint cleared on next request or
core mode change; standing core notice precedence; wide rail hint + dismiss),
`ui/src/fixtures/transport.test.ts` (the `no-device` set: ERG → SIM allowed and
remembered, SIM → ERG rejected with DEV-05) and `ui/e2e/mode-switch.spec.ts`
(phone 390 and laptop 1440 over `?fixture=no-device`: ERG → SIM works, SIM → ERG
shows the hint without crash or dialog, tap dismisses, layout gate passes).

## Bugfix v0.1.7: Ride-Start design pass and the one shared 5 s lead-in countdown

Operator report 2026-12-20 (v0.1.7): *"Wo befinde ich mich auf der Ride-Seite,
und dann kann ich Workout oder Freeride waehlen — das sieht fuer mich ein
bisschen unpassend aus."*, *"die normalen 5 Sekunden Countdown sollten hier
einfach wieder verwendet werden"* and *"Hoer auf, Komponenten doppelt zu
entwickeln."*

| Piece | Change |
|---|---|
| Shared `LeadInCountdown` | `ui/src/lib/leadInCountdown.ts/.css` (`<sb-lead-in-countdown>`, a non-contract shared module beside `ftpStepper` / `tabBar` / `menu` — the component-coverage gate admits only Penpot contract codeNames under `ui/src/components/`, and the contract is frozen while Penpot is off). One DSN-14 anatomy: 12/600 uppercase caption, 44/600 figure (`line-height: 1.0909`, style-guide §3's 48 px box), optional 13/400 context line, five-segment track (4 px pills, `--color-accent-brand` lit). Two modes: **controlled** (`caption` / `figure` / `context` / `seconds`; `0` hides the track — the 04 Workout paused/resuming card, DTO-driven, no timer) and **self-running** (`self-running`; `start()` counts `seconds` 5 … 1 on a 100 ms interval, emits `sb-lead-in-complete` once at the exact ms mark, `stop()` / `disconnectedCallback` abort and reset). `segments` (default 5) and `surface` (the DSN-14 card surface for the free-ride step) are props; `leadInLit(seconds, segments?)` is the one segment helper. |
| `screens/Workout.ts/.css` | The paused / resuming card's own caption / figure / context / lead-in markup and CSS are gone; the dialog body slot carries `<sb-lead-in-countdown>` (caption `ELAPSED`, the frozen figure, `pauseContext(dto)`, `seconds = resuming ? resumeSeconds(live) : 0`). `leadInLit` and `LEAD_IN_SEGMENTS` moved to the shared module; the `Resuming in n` disabled primary slot stays the dialog's own label. |
| `screens/FreeRideStart.ts/.css` | The screen's private 100 ms timer, own markup and CSS classes are gone; it mounts `<sb-lead-in-countdown self-running surface>` with caption `Starting in` and `seconds = 5`, calls `start()` on the `Start` press and turns the single `sb-lead-in-complete` event into the one `startFreeRide` action. Leaving the step still aborts (the component's `disconnectedCallback`), a second press and a repeated completion are ignored; 5 s exact, launch exactly once at 5 000 ms. |
| `screens/RideStart.ts/.css` | Design pass: the header carries the title `Ride` plus the one-line explanation `Choose a workout or ride freely.` — as the LaptopShell header subtitle on the laptop (`ScreenContext.setHeader`) and as the intro line under the phone header on compact (the phone header's subtitle slot is a row beside the title, so it stays hidden). The two bare stacked buttons become two **choice cards** in one grid (one column on the phone, two equal columns of the wide 1152 content column, `grid-auto-rows: auto` + `align-items: stretch`): Settings card geometry (surface, 1 px `border-surface`, `radius-md`, `calc(space-5 × 7)` floor, space-4 inset), 18/600 title, 13/400 caption, and the contract `ButtonPrimary` / `ButtonSecondary` pinned to the card's bottom as the only control (Settings' non-interactive-card rule). One screen-local `rideStartOptions()` / `createOption()` builder draws both cards; no new component. Wide buttons reach the 44 px analysis floor. |
| Strings | `screens.rideStart.{subtitle, workoutTitle, workoutCaption, freeRideTitle, freeRideCaption}`. |

Recorded decisions / deviations: no `docs/requirements.md` row is overridden
(the ride-start layout and the countdown reuse implement the operator report;
LIVE-12's 5 s lead-in and WKT-26 are untouched). The card body named
`ui/src/components/` for the shared countdown; it lives in `ui/src/lib/`
because `check-component-coverage.py` rejects any module in `components/`
that is not a codeName of the frozen Penpot-generated contract — the same
placement as `ftpStepper`, `tabBar` and `menu`. The card wording described the
resuming card as caption `Resuming in` + big 5 … 1; in the DSN-14 master that
text is the disabled primary slot and the body shows `ELAPSED` + the frozen
time + the same five-segment track, so the shared component renders caption /
figure / context / track and both call sites keep their own visible content.
The caption line box follows style-guide §3 (16 px for 12/600; the old Workout
copy used 14 px) — +2 px inside the dialog card, same 44/48 figure metrics.
FreeRideStart keeps its 480 px wide column (not part of this report).

Tests: `ui/src/lib/leadInCountdown.test.ts` (helpers, controlled props and
track states, custom segments, guards, self-running 5 … 1 count, single
completion at 5 000 ms, stop / disconnect reset, surface/self-running flags),
`ui/tests/lead-in-countdown-css.test.ts` (token contract plus the
de-duplication proof: no legacy lead-in / paused selectors in any screen file,
only the component defines and creates the track and segments, both usage
sites mount it), `ui/src/screens/Workout.test.ts`,
`ui/src/screens/FreeRideStart.test.ts`, `ui/src/screens/RideStart.test.ts`,
`ui/src/app.test.ts` + `app-wide.test.ts`, `ui/tests/ride-start-css.test.ts` /
`free-ride-start-css.test.ts` / `workout-screen-css.test.ts`,
`ui/e2e/ride-start.spec.ts` (390 / 1200 / 1440 cards, header copy, layout
gate), `ui/e2e/routes.spec.ts`, `ui/e2e/workout-paused.spec.ts`,
`ui/e2e/wide.spec.ts`.

## Bugfix v0.1.7: Free Ride — Watt-Graph, ERG-Ziel, gleiche Bedienelemente (UI)

Operator decision 2026-12-20 (v0.1.7): *"Es gibt kein geplantes Workout, aber
zeichne doch einfach die Wattzahl, die gefahren wurde, in einem Graphen — nur
ohne Workout."*, *"beim Freeride stand eigentlich immer bei SIM; schalte ich
ihn auf ERG, kann ich dann Wattzahl einstellen … mit den gleichen Komponenten
… und wichtig: auch hier muss der Graph einfach angezeigt werden"* and
*"hoer auf, Komponenten doppelt zu entwickeln."*

| Piece | Change |
|---|---|
| `ride/RideGraph.ts` | The live graph gained a `free` boolean prop (`<sb-ride-graph free>`): it draws the ridden watts only — the screen passes `plan: []` and the scene never draws a plan fill, zone band or target trace; `freeRideRange(elapsedMs)` is a rolling 10-minute window that ends at the ride time (0:00 … 10:00 until the ride passes ten minutes, then it slides; "now" sits at the right edge); the window switch is off (`data-window="off"`, `data-mode="free"`), the x-range follows `freeRideRange`, the playhead is never drawn (`syncPlayhead` skips the free face; superseded by the v0.1.8 free-ride fix below: the playhead now runs with the ride time), and the reserved notice rail stays. The two axes (`Power (W)` / `Heart rate (bpm)`), grid and time labels are the unchanged live graph's. |
| `screens/Workout.ts` — wide | The free ride's chart column is the normal composition `ChartPanel` (Wide) + `<sb-ride-graph>` (+ the reserved notice rail) — the "No plan" elapsed panel is gone; `OverviewStrip` stays off. Stats column: `StatPower` + `StatTrio` in SIM (third cell `RESISTANCE`, as before); in ERG the `StatTarget` cell stands in the planned target position (`TARGET · ENFORCED IN ERG`, no zone chip, `TARGET · 20 % HOLD` / `writtenTargetW` while paused) and the trio's third cell reads `ELAPSED` (the core reports no resistance in ERG). `CurrentBlock` stays off on a free ride. |
| `screens/Workout.ts` — controls | The footer and the compact band reuse the shared contract `<sb-stepper>` (no new control component) as the free ride's one manual control, travelling between band and footer like the `ScaleStepper` (which stays hidden — no plan): in **SIM** it is the manual gear (`RESISTANCE`, value from `live.gearLevel`, unit `/ 9`, step 1, bounds `0..=9` mirroring `sb_domain::gear`, no bounds line); in **ERG** it is the manual watt target (label hidden, value from `dto.targetW`, unit `W`, bounds `"freeTargetMinW – freeTargetMaxW W"`, `min`/`max`/`step` straight from the DTO's `freeTargetMinW/MaxW/StepW`), and the compact band shows the target readout beside it (`headerTargetLabel` / `targetReadoutW` — the planned band's readout). The compact/phone screen keeps the greyed gauge and draws no graph (LIVE-01, LIVE-02). With no DTO value for the mode's control (e.g. a trainer without resistance), the stepper and its band are detached and the action bar takes the `auto` margin (`data-free-stepper="false"`). Mode switch stays the same `SegmentedControl` (header on the phone, footer on the laptop) and the header sub line follows the mode (`Manual resistance` / `Manual target`); the paused card's context reads `Free ride · Manual target` in ERG. |
| `app.ts` | `rideCommandFor` maps the screen's `freeTargetUp`/`freeTargetDown` re-emit to `set_free_target { targetW }` and `resistanceUp`/`resistanceDown` to `set_gear { gear }`. The screen adds the stepper's `delta` (the DTO's step) to the DTO's current value and re-emits the absolute value — the command signature takes an absolute value; the stepper disables the buttons at the DTO bounds and the core validates; the display always follows the DTO (command answer / poll). Non-whole values are dropped, never sent. |
| Strings | `screens.workout.manualTarget` (`Manual target`); `screens.workout.wide.freeRideNote` removed with the panel. |
| Fixture transport | The `free` set (`?route=workout&fixture=free`) mirrors the core: `set_control_mode` remembers SIM ↔ ERG (first SIM → ERG opens the target at `effectiveFtpW`, ERG hides `gearLevel`), `set_free_target` / `set_gear` store the value while their mode is in force, `start_free_ride` resets to the SIM baseline, `session_state` answers the current snapshot. `tests/fixtures/session-state-free.json` now carries a 31-point ridden-watts trace for the graph. |

Recorded decisions / deviations: no `docs/requirements.md` row is overridden by
this UI slice — the parent card already amended `WKT-26`, `LIVE-02`, `LIVE-11`,
`WKT-29` and §8.8 for the operator decision; the compact/phone free ride keeps
the greyed gauge (LIVE-01) and draws no graph, as the card instructs and
`LIVE-02` records ("the compact app keeps the greyed gauge"). The free ride's
resistance stepper has no DTO bounds/step fields (only the ERG target got
`freeTargetMinW/MaxW/StepW`), so `GEAR_MIN/MAX/STEP` (0 / 9 / 1, matching
`sb_domain::resistance`) and `RESISTANCE_STEP_PERCENT` (5) live as documented
screen constants. The resistance stepper shows its `RESISTANCE` label (the
planned `ScaleStepper` hides its label because the target readout names it; in
SIM nothing else labels the control beside it, and the compact `RESISTANCE`
stat row is a readout) — **superseded by issue 349 (section at the end of this
file): the gear stepper carries no label line either.** On the compact screen in ERG the `RESISTANCE` stat row
reads `N.A.` (the core reports no resistance in ERG) while the band stepper
shows the watt target. No new component was added: the contract `<sb-stepper>`,
`ChartPanel`, `RideGraph`, `SegmentedControl`, `StatTarget`, `StatTrio`,
`StatPower` and the existing bar are reused.

Tests: `ui/src/screens/Workout.test.ts` (compact SIM/ERG free ride: stepper
props from the DTO and bounds/step mirror, target readout beside it, missing
resistance hides the band, one stepper element across SIM ↔ ERG, step
emissions with the absolute value and malformed actions dropped, 20 % hold
while paused; wide free ride: `ChartPanel` + free `RideGraph` with no overview
strip / playhead / window switch, SIM `RESISTANCE` third cell, ERG target cell
plus `ELAPSED` third cell, missing resistance / NaN elapsed guards),
`ui/src/ride/RideGraph.test.ts` (`freeRideRange`, free scene with no plan runs
even when a plan is passed, no playhead/window switch, attribute form, switch
back to the planned face), `ui/src/app-live.test.ts` (`set_gear` /
`set_free_target` wiring through the shell, malformed actions dropped),
`ui/src/fixtures/transport.test.ts` (the stateful `free` set),
`ui/tests/wide-ride-css.test.ts`, `ui/tests/border-fill-css.test.ts` and
`ui/e2e/free-ride.spec.ts` (wide 1440 SIM and ERG over `?fixture=free`: graph
drawn with a real canvas box, no plan strip/playhead/window switch,
resistance and target steppers, target cell, layout gate; phone 390: greyed
gauge, no graph, the same stepper in the band, ERG target readout).

## Bugfix v0.1.8: Ride-Start + Free-Ride-Start randlos, Countdown-Zahl zentriert

Operator report 2026-12-20 (voice message, v0.1.8): *"ich wuerde allerdings an
den Raendern gerne keinen Platz mehr haben"*, *"Wenn ich auf Freeride klicke,
bekomme ich noch mal den Startscreen. Der ist zu klein"* and *"wenn ich das
starte, geht der Countdown von fuenf runter, die Zahl bitte zentrieren, nicht
linksbuendig"*.

| Piece | Change |
|---|---|
| Shared `.sb-option-card` | New `ui/src/lib/optionCard.css` (non-contract shared module beside `leadInCountdown`): the Settings card geometry both start screens draw — surface, 1 px `border-surface`, `radius-md`, `calc(space-5 × 7)` floor, space-4 inset, 18/600 `.sb-option-card__title`, 13/400 `.sb-option-card__caption`, bottom-pinned `.sb-option-card__action`. RideStart's old private `__option-title/-caption/-action` rules moved here unchanged; neither screen carries its own card look. |
| `screens/RideStart.ts/.css` | The cards keep `sb-option-card sb-screen-ride-start__option` (the screen hook for tests/e2e); the wide body drops the 1152 px cap and `margin-inline: auto` and instead cancels the LaptopShell main's 24 px inset (`margin-inline: calc(var(--space-5) * -1)`, `inline-size: auto; align-self: stretch`), so the two cards run rail edge → window edge with the 16 px `--space-4` gap at 1200, 1440 and 1920. |
| `screens/FreeRideStart.ts/.css` | Wide: the narrow 480 px centred column is gone. The body fills the window the same way and draws ONE `.sb-option-card` (`sb-screen-free-ride-start__card`) with the title `Free ride`, the mode line `Free ride · Manual resistance`, the hint, the countdown and the `Start` primary across the card width (action pinned to the card bottom). Compact keeps the direct column under the phone header (no card, no second title). The same nodes travel between the two compositions (`ensureChildren`), one render pass per change. |
| Shared `LeadInCountdown` | New opt-in boolean attribute `centered` (`ui/src/lib/leadInCountdown.ts/.css`): `.sb-lead-in-countdown[centered] { text-align: center }` centres the readout text (caption, figure, context) in its card. FreeRideStart passes `centered: true`; the 04 Workout paused/resuming dialog card sets nothing and keeps the DSN-14 start alignment. |

Recorded decisions / deviations: no `docs/requirements.md` row is changed —
the document carries no row for the two start screens' card width (checked
LIVE-12, DSN-14, WKT-26, NFR-63), so there is nothing to bring in line.
NFR-63's general wide grid margin (24 px; 96 px on a 1920 TV) conflicts with
the operator's 0-gutter request for these two start screens only; the card
explicitly asks for 0 px at 1920 as well, so the screens cancel the inset
locally (LaptopShell itself and every other route keep their margins).
`centered` centres the whole readout (caption + figure + context), not the
figure alone: a centred figure under a left caption read as a layout slip, and
the acceptance only pins the figure's centre to the card centre (±1 px), which
holds either way.

Tests: `ui/tests/option-card-css.test.ts` (new: token contract + the card
geometry), `ui/tests/ride-start-css.test.ts` (two-column grid, shared card
classes, edge-to-edge rule: no 1152 cap, no auto centring),
`ui/tests/free-ride-start-css.test.ts` (no own card look, full-bleed body, no
480 px cap, bottom-pinned action), `ui/tests/lead-in-countdown-css.test.ts`
(`[centered]` rule, default start alignment, only FreeRideStart opts in),
`ui/src/lib/leadInCountdown.test.ts` (`centered` toggle/reflection),
`ui/src/screens/FreeRideStart.test.ts` (compact column without card/title, wide
card order incl. title, node carry-over compact ↔ wide, reorder repair),
`ui/src/screens/RideStart.test.ts` (shared card classes),
`ui/e2e/ride-start.spec.ts` (edge-to-edge at 1200/1440/1920 measured against
the rail and viewport, 16 px gap, FreeRideStart wide card + centred countdown
figure measured over a text range).

## Bugfix v0.1.8: Free Ride — Laufzeit in SIM+ERG, Playhead ab 0:00, keine Grenz-Zeile

Operator report 2026-12-20 (voice message, v0.1.8) on the laptop free ride:
*"dann startet der Graf, aber ich vermisse die Zeit. Wie läuft die, steht
einfach nirgends, ich vermisse die horizontale Bar, also nein, die vertikale
Bar, die beschreibt, wo ich mich gerade befinde, der sollte eigentlich bei Null
direkt loslaufen"* and *"Da steht 25 bis 1500 Watt unten unter der Wattzahl,
weg damit, das hat da nichts zu suchen, ich weiß nicht, warum Du das wieder
rein gebaut hast, bitte, mach sowas nicht erneut."*

| Piece | Change |
|---|---|
| `screens/Workout.ts` — wide trio | The free ride's third `StatTrio` cell is `ELAPSED` in **SIM and ERG** (it read `RESISTANCE` in SIM, so the ride time stood nowhere on the wide screen). Value is `formatDuration(dto.elapsedMs)` (same guard as ERG: N.A. when not finite), ticked by every poll. The manual resistance is still the footer stepper (`RESISTANCE · − 42 % +`). The compact 04 already showed `ELAPSED` and `RESISTANCE` rows and is unchanged. |
| `ride/RideGraph.ts` | `syncPlayhead` draws the 2 px line on the free face too (`this.#variant === "live" ? playheadPercent(this.#elapsedMs, range) : null` — `!this.#free` removed). With `freeRideRange` unchanged the playhead starts at 0:00 at the left edge of the rolling 10-minute window (0 %), reaches 50 % at 300 s and stays at the right edge once the window slides past ten minutes. No window switch on the free face. |
| `screens/Workout.ts` — free steppers | Both free-ride `<sb-stepper>` instances pass `bounds: ""` (the ERG watt target and the SIM resistance): the `25 – 1500 W` / `0 – 100 %` line under the value is gone from the footer and the compact band; the limits stay as `min`/`max` on the stepper (buttons still stop at them). `freeTargetBounds` / `resistanceBounds` (only ever fed that line) are deleted. |
| Docs | `docs/requirements.md`: sixth-pass revision note; `WKT-26` (playhead on the free graph, `ELAPSED` third cell in both modes, no bounds line on either free stepper) and `LIVE-02` (free-ride playhead sentence). `LIVE-11` is unchanged (the neutral elapsed bar row describes the phone). |

Recorded decisions / deviations: no new component, no CSS change, no DTO
change. `docs/requirements.md` WKT-26 previously read "no playhead/plan target"
and "in SIM the manual resistance … is the control and the third stat cell" —
the operator report overrides both, amended in the same PR. `LIVE-02`'s 10-min
window semantics on a free ride are unchanged (the window ends at the ride
time; the playhead therefore sits at the right edge once ten minutes have
passed). `WKT-07`/`WKT-16` already establish that stepper bounds are not
displayed; the free-ride steppers now follow the same rule.

Tests: `ui/src/screens/Workout.test.ts` (SIM wide trio ELAPSED 12:41 → 12:42
after a DTO poll; bounds `""`, `.sb-stepper__bounds` hidden/empty, no
`0 – 100 %` / `25 – 1500 W` / `40 – 900 W` text; ERG trio ELAPSED; missing
resistance keeps ELAPSED and drops the stepper; playhead attribute `100`),
`ui/src/ride/RideGraph.test.ts` (free playhead 0 % at 0:00, 50 % at 300 s, 100 %
at 11:00 still in the DOM; free scene draws the playhead at the ride time),
`ui/e2e/free-ride.spec.ts` (wide SIM + ERG and phone: playhead box 2 px wide
and visible, `data-playhead="100"`, ELAPSED `12:41` in the trio, bounds hidden
and absent from the bar; layout gate at 1440/390 still clean).

## Bugfix v0.1.8: Workout-Übersicht — Repeats und Dauer in einer Reihe, „from the repeat count“ weg

Operator report 2026-12-20 (voice message, v0.1.8) on the workout overview
(the `02 Choose workout` detail, phone and laptop):
*„Nun sind wir auf der Workout-Section, bei dem Workout-Overview, und dort ist
mir aufgefallen, dass Repeats und [Duration] immer noch in zwei Reihen stehen.
Bitte [pack] sie in eine Reihe, so dass sie nebeneinander stehen, und bei
[Duration] ‚from the repeat count‘ bitte auch, das ist klarer unnötiger Text —
entfernen.“*

| Piece | Change |
|---|---|
| `screens/ChooseWorkout.ts` | The detail's content is now `profile → setup → estimate → choose`; `__setup` is a row wrapper holding the hidden-able `__controls` (repeat `Stepper`) first and `__derived` (label + value) second. The caption node is gone (`__derived-caption` removed). |
| `screens/ChooseWorkout.css` | `__setup` is a flex row (`align-items: flex-start`, `justify-content: space-between`, `flex-wrap: wrap` as the 320 px escape) so the two blocks share their top edge. `__derived` right-aligns (`margin-inline-start: auto`, `text-align: end`). Compact duration uses `--type-title-screen` (24/600, the estimate step) so `50:00` and a stepped `1:02:00` fit beside the 190 px `Stepper` at 390 px (190 + 16 + 103 = 309 of 326); the wide panel (`[data-layout="wide"]`) keeps `--type-metric-medium` (32/600) matching the stepper value. The `__derived-caption` rule is removed. |
| `copy/strings.ts` | `screens.chooseWorkout.durationCaption` removed. The pre-ride plan-summary cell `Duration · from the repeat count` is a different screen and stays (out of scope; noted in the PR body). |
| Docs | `docs/requirements.md`: seventh-pass revision note, `WKT-07` (one row, no caption), §8.4 item 2, DSN-04 detail wording; `docs/openproject/work-packages.csv` regenerated. |

Recorded conflicts / deviations: the 320 px acceptance cannot hold with the
contract `Stepper`'s fixed 190 px group at the 32 px metric step — the compact
column is 241 px there and `190 + 8 + 76` needs 274 px — so the row wraps below
~360 px (no overflow, derived stays right) while 390 / 600 / 768 / 1200 / 1440 /
1920 measure on one line. The phone duration step drops from the metric step
(32/600) to the screen-title step (24/600) for the same fit reason at 390 with
a stepped duration; the laptop panel keeps 32/600. The compact profile is
unchanged, the estimate block and `Choose` are unchanged.

Tests: `ui/src/screens/ChooseWorkout.test.ts` (caption node null, detail text
without the caption, `__setup` children order and detail-content child order,
derived children label + value only), `ui/tests/choose-workout-css.test.ts`
(setup flex row + align/space-between/wrap, derived right alignment, no
caption rule, compact vs wide type steps), `ui/e2e/choose-workout-row.spec.ts`
(390 / 600 compact and 1200 / 1440 wide: top edges within 4 px, stepper left
of duration, right edge inside the column, no overflow, no caption, one repeat
step `1:02:00` keeps the row, layout gate clean).

## Bugfix v0.1.8: FTP-Stepper — ±Zellen in ERG/SIM-Schrift, Watt mittig zwischen den Buttons

Operator report 2026-12-20 (voice message, v0.1.8) on the laptop pre-ride
check (`L02 Ready to ride`):
*„Jetzt bin ich auf der Ready-to-ride-… die −5, −1, +1, +5 sind dick und fett,
während die ERG [Labels] nicht fett sind. Bitte passe das entsprechend an, so
dass dort die gleiche Schriftart, in gleicher Größe und dementsprechend nicht
fett …“* and *„[Zudem] ist Watt nicht in der Mitte … die Wattzahl steht nur
linksbündig, die muss in die Mitte zwischen die Buttons, so wie vorher.“*

| Piece | Change |
|---|---|
| `lib/ftpStepper.css` — controls row | The plus pair's `margin-inline-start: auto` is now scoped to `.sb-ftp-stepper[editable] .sb-ftp-stepper__group-plus` (it exists for the editable wrap on a narrow dialog card only). On the display row `justify-content: space-between` alone puts the 86 px value slot exactly between the two equal 96 px button pairs: at 1440 the slot↔pair gaps are 176.8 / 176.7 px (before: value 368…454, +1 at 808), at 1920 181 / 181 px, at 1200 158.6 / 158.6 px. |
| `lib/ftpStepper.css` — step cells | The four −5 / −1 / +1 / +5 cells carry the ERG/SIM segmented-control label typography and cell look (the look the contract `Stepper` adopted on 2026-12-20): 44 × 44 (the contract `Stepper`'s fixed cell at both densities, NFR-63 floor), `--color-bg-subtle` fill, `--radius-md`, `border: 0` (no `color.border.strong` rim), glyph `--type-small` 13/600 (`font-family: inherit`, `--type-body-small-line-height`), `--color-text-secondary` at rest, `--color-accent-brand` fill with `--color-accent-on-brand` while pressed, `--color-text-disabled` at a bound (cell fill stays). The 18/600 `--type-title-section` glyph, the transparent fill and the `--radius-sm` rim are gone. Display value slot (86 px, metric-medium 32/600) and editable input (`bg.raised`, 44 px high) unchanged in typography. |
| Both mounts | Wide pre-ride check and the Settings FTP dialog mount the one component, so both change together; at 390 px the phone dialog now keeps field + pairs on one row (96 + 8 + 96 + 8 + 96 = 304 of 309) with the field centred between the pairs, at 320 px it wraps as before (minus pair + field / plus pair right-aligned, no overflow). |
| Docs | `docs/requirements.md` says nothing about the FTP step buttons' visual style — no amendment, `work-packages.csv` unchanged. Style-guide §16 still draws the generic stepper as transparent bordered cells with a `color.text.primary` glyph; the operator report overrides that for the FTP control exactly as the 2026-12-20 contract-`Stepper` departure did — recorded here and in the PR body, the guide is not edited. |

Recorded deviations: style-guide §16 cell look (see above). At 320 px the
editable dialog still wraps to two rows (minus pair + field on the first row,
plus pair right-aligned on the second) — the display stepper is wide-only
(the phone pre-ride check is the read-only `PrefRow`), so the value-centring
acceptance applies to the wide pre-ride check and the wide Settings dialog
(measured) and to the 390 px phone dialog (one row, equal gaps); the 320 px
row shows the field visible without horizontal overflow. No DTO, copy or
TS change — CSS plus tests only.

Tests: `ui/tests/ftp-stepper-css.test.ts` (value-centring contract: plus auto
margin only under `[editable]`, `space-between`; cell typography/colours:
44 px, `border: 0`, `--radius-md`, `--color-bg-subtle`,
`--color-text-secondary`, `--type-small`, 600, active accent pair,
`[disabled]` text-disabled; no `--type-title-section` / `--color-border-strong`),
`ui/e2e/ftp-stepper.spec.ts` (pre-ride 1440 + 1920: bounding-box assertion
value-slot↔−1 gap = value-slot↔+1 gap ±1 px, number+unit centre on the button
midpoint ±1 px, 44 × 44 cells, computed font family/size/weight/rest colour
equal to the idle SIM option, pressed background/colour equal to the accent
tokens, layout gate; Settings FTP dialog 1440 + 1920: same centring and cell
style, bound state dims `−5`/`−1` to text.disabled while the fill stays;
phone dialog 390 one row centred, 320 wrapped with the field visible and the
layout gate clean).

## Bugfix v0.1.8: Moduswechsel SIM → ERG im Ride — kein stiller Ausfall mehr

Operator report 2026-12-20 (voice message, 03:00, v0.1.8) on the laptop ride:
*„In der Haupt-View angekommen kann ich zu SIM wechseln und dann nicht mehr
zurück zu ERG. Der Button führt zu keinem Fehler, aber ich kann nicht drücken,
ich weiß nicht warum, ich kriege überhaupt kein Feedback.“*

Ursache (Zustandsbeweis, kein Core-Fehler — der Rust-Roundtrip ist im
Service-Test `a_planned_ride_round_trips_erg_sim_erg_through_the_shell` und im
erweiterten `a_free_ride_switches_to_erg_and_sets_its_manual_target_without_sim`
belegt):

| Stelle | Was passierte |
|---|---|
| `ui/src/app.ts` `runModeCommand` | `if (this.#commandBusy) return;` — ein Modus-Tap, der während eines anderen Kommandos kam (im Free Ride der Gang-Stepper, `set_gear`), wurde **still** verworfen: kein `set_control_mode`, kein Fehler, kein Hinweis. |
| `ui/src/screens/Workout.ts` `#modeOverride` | Der Tap setzte den Override optimistisch auf ERG; gelöscht wurde er nur, wenn der Poll einen **anderen** Core-Modus meldete (`dto`-Setter). Blieb der Core in SIM (Modus änderte sich nie), blieb der Override für immer stehen. |
| `SegmentedControl.onClick` | Das aktive Segment emittiert nichts — der Schalter malte ERG aktiv, also schluckte jeder weitere Klick auf ERG jede Eingabe. Ergebnis: Anzeige ERG, Core SIM, kein Feedback. |

| Piece | Change |
|---|---|
| `app.ts` — `#pendingMode` / `#endCommand()` | Ein Modus-Tap während `#commandBusy` wird gemerkt (zuletzt gewünschter Modus gewinnt) und im `finally` **jedes** Ride-Kommandos nachgereicht, sobald der Ride-Screen noch gemountet ist; ein Tap = ein Kommando (der Screen stoppt die Propagation des Segmented-Control-Events, `Workout.ts` `mode`-Zweig). `boot()` leert den Slot. |
| `app.ts` — Antwort maßgeblich | Nach `SCREENS.workout.update(snapshot)` beendet `Workout.confirmMode()` den Override; nennt die Antwort einen anderen Modus als angefragt, läuft `Workout.rejectMode({ message: "", retryable: false })` — der Hinweis „Mode not changed / The switch was refused“ statt eines stillen No-ops. |
| `Workout.ts` — Hinweis sichtbar | Der Modus-Hinweis nimmt die reservierte Status-Zeile (phone) bzw. den Rail (laptop) **solange er steht**, auch wenn eine Core-Notice steht (v0.1.8: „ich kriege überhaupt kein Feedback“); Schließen per Tap gibt die Zeile an die Core-Notice zurück, ebenso ein Core-Moduswechsel. Die Notice bleibt im Badge gezählt. |
| `Workout.ts` — `confirmMode()` | Neu (Klasse + Modul-Export, wie `rejectMode`): beendet den optimistischen Override nach der Shell-Antwort; ohne Override ein No-op. |

Kein Segment-Klick auf das bereits aktive Segment erzeugt einen Request
(`SegmentedControl` früh-return; Tests in `Workout.test.ts` und
`app-live.test.ts`).

Recorded conflicts: die Priorität „stehende Core-Notice vor Modus-Hinweis“
(Test `keeps the standing core notice ahead of a refused-mode hint`, v0.1.7)
ist umgedreht — der Hinweis gewinnt, solange er steht, und gibt die Zeile beim
Schließen zurück. Die Kern-/Service-Pfade waren korrekt und bleiben
unverändert (nur Tests dort). Keine `docs/requirements.md`-Änderung (die
Anforderung „kein stiller Ausfall“ / WKT-18 deckt das Verhalten bereits),
`work-packages.csv` unverändert.

Tests: `ui/src/app-live.test.ts` (Modus-Tap während laufendem `set_gear`
wird nachgereicht und der Core schaltet wirklich; verworfener Tap, wenn der
Ride-Screen vorher verlassen wird; Antwort mit altem Modus wird als Hinweis
benannt; aktives Segment ohne Request), `ui/src/screens/Workout.test.ts`
(aktives Segment inert, `confirmMode()` beendet den Override, Hinweis schlägt
stehende Notice und gibt zurück), `apps/laptop/src-tauri/tests/control_mode_service.rs`
(geplanter ERG→SIM→ERG-Roundtrip und Free Ride SIM→ERG→SIM→ERG mit manuellem
Ziel 250 W).

## Bugfix v0.1.8: Pause → Continue — Countdown-Zahl 5-4-3-2-1 groß

Operator report 2026-12-20 (voice message, 03:56, v0.1.8): *„Bei Pause und
Continue ist mir noch aufgefallen, dass du da wieder einen anderen [Stil]
verwendest für die Zeit für den Countdown, der ist aber ok — mir fehlt nur die
Zahl 5-4-3-2-1, so wie vorher, das hat mir sehr gut gefallen.“*

The resuming card (5 s lead-in after `Continue`) reuses the one shared
`<sb-lead-in-countdown>` (DTO-driven mode, no UI timer) with three values
changed in `renderPauseCard`:

| Piece | Change |
|---|---|
| `ui/src/screens/Workout.ts` — `renderPauseCard` | Resuming: the big 44/600 figure is `String(resumeSeconds(live))` — the remaining seconds `5`, `4`, `3`, `2`, `1` from the core's `leadInRemainingMs`, the same figure the free-ride start shows. The frozen `ELAPSED` time stays visible in the caption line (`ELAPSED 37:30`). `seconds` keeps lighting `n` of the 5 track segments; the one disabled primary slot stays `Resuming in n`. Paused (no lead-in) is unchanged: caption `ELAPSED`, big frozen figure, no track, `Continue` / `End workout`. |
| `ui/src/screens/Workout.test.ts` | Resuming asserts the figure 5 … 1 as the core's `leadInRemainingMs` moves, the caption `ELAPSED 37:30`, the lit segments and the disabled slot; fallbacks (missing live readout → 5, missing elapsed clock → `ELAPSED N.A.`); paused unchanged. |
| `ui/e2e/workout-paused.spec.ts` | Resuming fixture (3000 ms): caption `ELAPSED 37:30`, figure `3`, context line, 3-of-5 track, `Resuming in 3` slot, six-width gate. |
| `docs/requirements.md` + `docs/openproject/work-packages.csv` | Eighth-pass revision note; `LIVE-12` amended (resuming card shows the remaining seconds large, frozen time in the caption; paused card unchanged). Regenerated with `scripts/export-openproject.py`. |

Recorded conflict: the frozen Penpot master `docs/penpot/dsn-14-paused.md`
draws `ELAPSED` over `37:30` on the Resuming frame as well (only the button
row changes). The operator report asks for the big `5 … 1` figure there, so the
resuming card now shows the count figure and moves the frozen time into the
caption; the paused frame keeps the master's `ELAPSED` / `37:30` exactly.

## Bugfix v0.1.8: LaptopShell ist fensterhoch — NavRail-Fuß bleibt im Fenster

Operator report 2026-12-20 (voice message, 04:23, v0.1.8): *„Wenn ich in den
Settings den Namen festgelegt habe, läuft auf der linken Seite [die] Bar unten
raus, das heißt, die Höhe passt nicht mehr. Bitte achte darauf, dass das nicht
passiert — generell, finde vielleicht sogar die Root Cause, warum das
passieren konnte, und passe es dementsprechend an.“*

Root Cause (gemessen, 1440 x 900, `?route=settings&fixture=default`, 40-Zeichen-
Name): `.sb-laptop-shell { min-block-size: 100dvh }` und `.sb-nav-rail
{ min-block-size: 100% }` setzten nur eine Mindesthöhe. Die Shell wuchs mit dem
Inhalt (Settings-Karten höher als das Fenster, dazu die mehrzeilige
Athleten-Namenszeile im Fuß), `.sb-nav-rail__foot { margin-block-start: auto }`
pinnte den Fuß ans Dokumentende: Dokument/Rail 1199 px bei 900 px Fenster, Fuß
1062…1187, Athletenzeile 1151…1187 — unter der Fensterkante.

| Piece | Change |
|---|---|
| `ui/src/components/LaptopShell.css` | `.sb-laptop-shell { block-size: 100dvh; min-block-size: 0; overflow: hidden }`; `.sb-laptop-shell__main { min-block-size: 0 }`; `.sb-laptop-shell__header { flex: 0 0 auto }`; `.sb-laptop-shell__content { flex: 1 1 0; min-block-size: 0; overflow-block: auto }` — Header und Rail stehen fest, nur die Inhaltsspalte scrollt in sich. |
| `ui/src/components/NavRail.css` | `.sb-nav-rail { block-size: 100%; min-block-size: 0; overflow-block: auto }` (statt `min-block-size: 100%`), `.sb-nav-rail__body { min-block-size: 0 }`, `.sb-nav-rail__foot { flex: 0 0 auto }` — der Fuß sitzt am Fensterrand, die Namenszeile bricht vollständig um und wird nie abgeschnitten; die Rail scrollt nur, falls Einträge + Fuß den Fensterplatz je übersteigen. |
| `ui/src/screens/Summary.css`, `ui/src/screens/PreRideCheck.css` | `[data-layout="wide"] { min-block-size: 0 }`: in der LaptopShell-Inhaltsspalte (die jetzt der Scrollbereich ist) fordert der weite Screen keine zweite Fensterhöhe mehr an; die kompakte `min-block-size: 100dvh` bleibt. |
| `ui/src/components/LaptopShell.test.ts`, `NavRail.test.ts`, `ui/tests/summary-screen-css.test.ts`, `ui/tests/pre-ride-check-css.test.ts` | Stylesheet-Vertrag gepinnt (Fensterhöhe, `overflow-block: auto`, Header fest, Fuß `flex: 0 0 auto`, Wide-Override). |
| `ui/e2e/shell-height.spec.ts` | Neu: 40-Zeichen-Name bei 1440 x 900 und 1280 x 720 (`scrollHeight == innerHeight`, Rail-Höhe == Fensterhöhe, Fuß-Unterkante ≤ Fensterkante, alle fünf Rail-Einträge ohne Scrollen erreichbar, Namenszeile 2 Zeilen ungeklippt, Inhaltsspalte scrollt und letzter Block erreichbar); alle weiten Routen (home, choose, history, settings, rideStart, preRide, summary) scrollen in der Inhaltsspalte; kompakte Phone-Ansicht (390 x 844) scrollt weiter das Dokument. |

Recorded conflicts: keine — die kompakte Phone-Ansicht bleibt unverändert
(`.sb-app-shell { min-block-size: 100dvh }`). Bei 1280 px ist die Rail
eingeklappt (64 px) und blendet die Namenszeile laut NavRail-Vertrag aus; die
Shell ist dort genauso fensterhoch. Nebenbeobachtung (nicht Teil dieses Fixes,
kein Fehler): im Browser-Harness (nicht in Playwright) nimmt die klassische
Scrollbar der Inhaltsspalte 15 px Breite — die Spalten sind fluide.

## Bugfix v0.1.8: Settings-Zonen — gleicher Zeilenabstand Power/HR, nicht auseinanderziehen

Operator report 2026-12-20 (voice message, 04:23, v0.1.8): *„Weiterhin in den
Settings: die Power Zones und die Herz-[Rate-]Zones [sollen] passen, bitte
liste die Zonen mit gleichem Abstand, das heißt bei den Herz-Zonen sind es
weniger Zonen. Pass aber trotzdem auf, dass sich die Zonen nicht
auseinanderziehen.“*

Gemessen (1440 x 900, `?route=settings&fixture=default`, Max HR gemessen 185,
HR-Zonen-Liste sichtbar): Die Herz-Zonen-Karte ist mit der Power-Zonen-Karte im
`align-items: stretch`-Paar gleich hoch (400 px). `.sb-screen-settings__zone-list
{ flex: 1 1 auto }` und `.sb-screen-settings__zone-item { flex: 1 1 0 }` ließen
die fünf HR-Zeilen die volle Kartenhöhe teilen: 67,6 px pro Zeile (Liste 338 px)
statt 44 px wie die sieben Power-Zeilen. Die Power-Liste hatte dasselbe Problem
im Ansatz (`grid-auto-rows: minmax(44px, 1fr)` + `flex: 1 1 auto`): sie wuchs
mit, sobald die Karte höher war als ihr Inhalt.

| Piece | Change |
|---|---|
| `ui/src/screens/Settings.css` | `.sb-screen-settings__power-list { grid-auto-rows: 44px; flex: 0 0 auto }` (feste 44-px-Tracks statt `minmax(44px, 1fr)`), `.sb-screen-settings__zone-list { flex: 0 0 auto }`, `.sb-screen-settings__zone-item { flex: 0 0 auto; min-block-size: 44px }`. Der Karten-Slot (`flex: 1 1 auto`) und die gleich hohe Kartenpaarung bleiben; der freie Platz der kürzeren HR-Liste steht unter der Liste in der Karte (Wert nach dem Fix: HR-Liste 220 px = 5 x 44, 135 px Freiheit unter der Liste), nicht zwischen den Zeilen. |
| `ui/tests/settings-css.test.ts` | Stylesheet-Vertrag: feste 44-px-Tracks (`grid-auto-rows: 44px`), kein `minmax(...)`/`1fr`, kein `flex: 1 1 0`/`1 1 auto` auf Zone-Liste und Zone-Item. |
| `ui/e2e/settings.spec.ts` | Der weite Zonen-Test prüft statt „Listen füllen die Karten“ jetzt: alle 7 Power- und 5 HR-Zeilen 44…45 px, Listen 7 x 44 / 5 x 44, Kartenpaar gleich hoch, Freiheit unter der HR-Liste > 24 px. Neuer Test `the zone rows keep one 44 px pitch with Max HR set — wide 1440 and compact 390` misst die Zeilenhöhen bei 1440 und 390 mit gesetztem Max HR (185, fünf HR-Bänder) plus NFR-63-Layout-Gate. |

Recorded conflicts: keine — die kompakte Phone-Ansicht war nie gestreckt
(HR-Zeilen dort schon 44 px, Kartenhöhe 282 px) und bleibt unverändert; die
Wide-Kartenpaarung bleibt gleich hoch (Entscheidung 2026-12-20: „gleiche Höhe,
kein Freiraum“ bezog sich auf die Grid-Zeilen, nicht auf die Zeilen der Liste).
Der alte Assert `zonesCard.bottom - zonesLastRow.bottom <= 24` (Listen füllen
die Karte) war die Beschreibung des Fehlers und wurde durch die neuen
Zeilenmaße ersetzt.

## Device routes and the device IPC surface (UI-32, BLE plan order 10)

The two pairing routes of the v0.3 BLE plan exist from UI-32 (DEV-01,
DEV-02, DEV-05, PLT-12, PLT-19; `docs/planning/bluetooth-integration-plan.md`
order 10), wired through the shell, the nav rail, the IPC layer and the
fixture harness — with placeholder screens until UI-33 (Pair device) and
UI-34 (L08 Devices) fill them:

- `RouteName` (`src/screens/screen.ts`) gains `pair` and `devices`.
  `ROUTE_TABLE` adds `pair` with no static back edge — the shell remembers
  the origin like settings (`#pairOrigin`, home when booted straight into
  `pair`) — and `devices → home`. `handleNavItem` gains `case "devices"`, so
  the NavRail's Devices item opens the route instead of being inert.
- Wide route map: `pair` and `devices` join `WIDE_ROUTES` (inside the
  LaptopShell); `WIDE_NAV_BY_ROUTE` maps both to the `devices` rail item
  (recorded decision: the Add device flow `DSN-01 · Add device — laptop`
  belongs to the Devices section), `WIDE_TITLE_KEYS` gives the frame titles
  (`screens.pair.title` = `Add device` — the `10 Pair device` phone header
  and the laptop frame header — and `screens.devices.title` = `Devices`),
  and `pair` joins `WIDE_BACK_ROUTES` (a flow step with the ScreenHeader back
  chevron; `devices` is a rail destination without one).
- `src/screens/Pair.ts` + `Pair.css` and `src/screens/Devices.ts` +
  `Devices.css` are the placeholders: compact/medium the contract
  `ScreenHeaderPhone` (title, back) over the screen's own body, wide only the
  body (the LaptopShell owns header and rail; the wide body caps at the 1152
  content column and requests no second viewport height). No copy, no read
  and no control until UI-33/UI-34 fill them.
- `src/ipc.ts` gains the device wrappers with the command names and payload
  keys RC-08/RC-09 fix: `scanDevices(timeoutMs)` → `scan_devices
  { timeoutMs }`, `pairDevice(deviceId)` → `pair_device { deviceId }`,
  `forgetDevice(deviceId)` → `forget_device { deviceId }`, `devicesState()`
  → `devices_state`, `connectionLogPreview(format)` →
  `connection_log_preview { format }`, `exportConnectionLog(rideId, format,
  destinationPath)` → `export_connection_log { rideId, format,
  destinationPath }`, `setSourcePriority(metric, order)` →
  `set_source_priority { metric, order }`, `setDeviceRole(deviceId, role)` →
  `set_device_role { deviceId, role }`; `ConnectionLogFormat` is
  `json | text`. The old silent first-trainer pick is gone from the wire
  surface (D-BLE-4, BE-48) — `src/ipc.test.ts` guards that no wrapper or
  command name revives it.
- Fixtures: `ui/tests/fixtures/devices-state.json` (DevicesDto mirroring the
  RC-08 golden: capabilities, Kickr control + Assioma power, four priority
  rows, four resolved rows), `scan-result.json` (all four kinds: trainer,
  heartRate, cyclingPower, speedCadence) and `connection-log-preview.json`
  (RC-09 golden shape, 14 entries). `src/fixtures/transport.ts` answers
  `devices_state`, `scan_devices`, `pair_device`/`forget_device` (the static
  rebuilt DevicesDto — the harness does not advance state),
  `set_device_role` (the device lines of the devices read),
  `connection_log_preview`, `export_connection_log` (the preview log written
  to the Downloads path the fixture dialog returns) and `set_source_priority`
  (the set's session snapshot).

Recorded decisions / conflicts: the card named only the three fixtures; the
`set_device_role` and `export_connection_log` fixture answers are derived
from the devices read and the preview fixture instead of adding two more JSON
files. The Settings entry that navigates to `pair` (the Devices card) lands
with UI-35 and the wide Devices `Add device` action with UI-34 — the DOM
tests exercise both entry shapes through the generic routed `sb-action`. The
frames draw no placeholder body state, so the placeholders follow the UI-24
precedent (header + empty body, no invented copy). The plan's ordering rule
names no new tokens and no component contract change — the token and
component-coverage gates stay untouched.

Tests: `src/screens/Pair.test.ts` and `src/screens/Devices.test.ts`
(compact/wide compositions, `wide` reflection, module lifecycle),
`tests/device-routes-css.test.ts` (token/var contract, no `@media`, no fixed
page width, `[hidden]`, header inset, 1152 wide column), `src/app.test.ts`
(eleven routes and back edges, nav `devices` → devices, Settings entry →
pair → back to origin, devices → pair → back, direct-boot fallback to home,
fixture boot of both placeholders), `src/app-wide.test.ts` (WIDE_ROUTES,
rail Devices → devices with header and active item, pair inside the
LaptopShell with back chevron and origin return, wide ↔ compact switch),
`src/ipc.test.ts` (all eight payload shapes, no first-trainer pick),
`src/fixtures/transport.test.ts` (derived command order and the new fixture
answers) and `e2e/routes.spec.ts` + `e2e/smoke.spec.ts` (wide rail Devices,
wide pair with back, compact pair, six-width NFR-63 gate on both routes).

## Pair device (UI-33, BLE plan order 11)

The `pair` surface is filled from the frozen record (`10 Pair device`,
`DSN-01 · Pair — scanning / nearby and role / nothing found / failed`,
`sheet / Pair as control — phone`, `DSN-01 · Add device — laptop` and the two
laptop sheets) with Penpot out of the infrastructure: the written docs
`docs/penpot/dsn-01-pair-copy.md`, `dsn-01-cap01-cap02-states.md`,
`responsive.md` §DSN-01 pairing and `docs/style-guide.md` are the design
input. The screen computes nothing (ADR-0006) — every state is an answer of
the UI-32 wrappers:

| Piece | Where | What it is |
|---|---|---|
| Pair screen | `src/screens/Pair.ts` + `Pair.css` | `ScreenPair` (`sb-screen-pair`), phases `loading`, `scanning`, `nearby`, `nothing`, `failed`, `unavailable`, `paired`; module `mount`/`update`/`unmount` |
| Capability state | `PrefRow` rows in a card | `BLE` / `ANT+` from the capability matrix of the one capability read (`diagnostics().capabilities`, UI-46; the copy of `capabilities.json` that still answers the shell boot probe states nothing) at mount — `Available` or `Not available on this device` (PLT-12); `ble: false` disables `Scan again`, shows the reason and never calls `scan_devices` |
| Scan | `scanDevices(12000)` + `stopScan()` | scanning state (animated indeterminate progress line + `If a sensor is missing` tip card, `Stop scan`) renders before the answer; `Stop scan` calls `stop_scan` and renders the partial list the pending scan answers; `Scan again` re-runs the scan (re-reads `diagnostics()` first when that read itself failed) |
| Nearby list | one `ListTile` per `DiscoveredDeviceDto` | name, kind word (`Trainer` / `Heart rate` / `Power` / `Speed and cadence`), `Pair`; an already-paired device reads `Paired` and is inert; the master's `Only one trainer can control at a time.` note at the foot |
| Trainer confirm | `DialogShell` + `DialogForm` (406 px card) | a controllable device opens `Pair as control` (`<name> · role Control`); Cancel / close / scrim / Escape close without sending; `pair_device(id)` runs only on confirm |
| Sensor pair | direct | a non-controllable tile calls `pair_device(id)` at once |
| Connected device | `DeviceRow` from the `pair_device` answer | name, kind word, state word + tone; when the answer carries no row for the id the tile is marked `Paired` in the nearby list |
| Nothing found | `EmptyState` + note | `No devices found` (body hidden since the copy pass), `Nearby · scan finished`, the 60 s note at the foot, `Scan again` |
| Failed | `ErrorDialog` (`sb-error-dialog`) | titled error dialog (F3, device report): `Scan failed` / `Pairing failed` / `Connection failed`, the reason sentence of the device-failure vocabulary (`screens.pair.reason.<word>`, never the raw `ErrorDto.message`), `Retry` + `Scan again` for a retryable pair/connect, `Scan again` alone otherwise; no dead option rows; a pair still pending at the 95 s UI deadline moves to the dialog with the `timeout` reason |
| 3 + 1 entry | `PreRideCheck.ts` | missing-metric lines are native buttons (`min-block-size: var(--density-target-min)`); a tap emits a routed `openPair` action to `pair`; `ScreenContext.origin` (from the shell's `#pairOrigin`) marks the pre-ride entry and a successful pair emits a routed return to `preRide`, whose mount re-reads `pre_ride_check` |
| Fixture sets | `src/fixtures/transport.ts` | `default` (nearby), `pair-empty` (nothing found), `pair-failed` (rejected scan, `PAIR_SCAN_ERROR`), `pair-no-ble` (`diagnostics-no-ble.json`: capability matrix `ble: notOnThisDevice`, `ant: available`; UI-46), `pair-scanning` (pending scan) + `scan-result-empty.json` |

Recorded decisions / conflicts (frozen record vs. the DTOs and the v0.1.6
style):

- `DiscoveredDeviceDto` carries no signal word and no transport list, and
  there is no `LinkScore` component — the tiles show name, kind and `Pair`
  (the three-bar link score of `10 Pair device` waits for a DTO field
  `follow-up:`).
- The drawn `Pair as control` / `Add device` sheets collected ROLE
  (`Control` / `Power` / `Second`) and TRANSPORT (`BLE` / `ANT+`);
  `pair_device` carries only `deviceId` and the discovery DTO has no
  transport list (DEV-13 one entry per peripheral), so the sheet confirms
  the control role the core assigns (`<name> · role Control`, the laptop
  sheet's line) — recorded as `follow-up:` for a role/transport command
  payload.
- `DSN-01 · Pair — failed` draws `PAIRING FAILED`, `WHAT YOU CAN DO` and a
  `Pair as power only ›` row opening the role sheet. No command carries a
  power-only pair and no DTO carries the "kept capabilities" sentence, so the
  dead row is not rendered (dsn-01-pair-copy §5's rule); since F3 the failure
  is the titled error dialog over the real screen (operator: „Schöner Dialog
  (Fehler)") instead of the `EmptyState`. Recorded deviation from style-guide
  §18: the guide's severity icon above the title has no slot in the contract
  `DialogForm` (the same deviation as the question dialog), so severity is
  carried by the title (`Pairing failed` …) alone.
- The copy pass records the hint body / note at 12/400; the token set has
  11/400 (caption) and 13/400 (`type.body.small`), so both use
  `--type-small` (the 60 s note wraps to two lines at 390, unclipped).
- `10 Pair device` footer is the contract `BottomBarTwoAction`
  (`Back` | `Scan again` / `Stop scan`); wide `Add device` is the route
  inside the LaptopShell with `Scan again` in the screen's own actions row
  and a two-column tile grid (the Settings card rhythm), not the drawn
  560 px modal over L08 — UI-32's route decision stands.
- Wording gaps: `Scan failed` / `Pairing failed` / `Bluetooth not available`
  titles and `Searching for devices` caption are composed from the catalogue
  (the frozen frames draw no `ble: false` state; the label of the scanning
  frame is not recorded) — `follow-up:` for a copy pass with Penpot.

Tests: `src/screens/Pair.test.ts` (capability state, scan order/payload,
scanning before the answer, `ble: false` never scanning, mixed kinds, inert
paired tile, trainer sheet only confirming `pair_device`, cancel/scrim/
Escape/close, sensor direct pair, connected row from the answer (ready and
not-ready), nothing-found note, `Scan again` recovery for scan / capabilities
/ pair failures, `Stop scan`, stale/unmounted answers, wide composition and
`wide` switch with the sheet open, pre-ride routed return),
`src/screens/PreRideCheck.test.ts` (missing line is a button, `openPair`
routed action), `src/app.test.ts` (3 + 1 walk preRide → pair → preRide with
the re-read check), `src/fixtures/transport.test.ts` (the four `pair-*`
sets), `tests/device-routes-css.test.ts` + `tests/pre-ride-check-css.test.ts`
(token/var contract, 44 px floor), `e2e/pair.spec.ts` (six-width NFR-63 gate
for `default`, `pair-empty`, `pair-failed`, `pair-no-ble`, `pair-scanning`;
nearby list + confirm sheet flow; sensor direct pair; nothing found / failed
/ capabilities-only / scanning flows; wide Add-device + confirm sheet at
1440).

Visual review (built `dist/`, 390×844 and 1440×900): every Pair state sits in
the same chrome as Home / Settings — one `ScreenHeaderPhone` / LaptopShell
header, one `BottomBarTwoAction` / actions row, the same surface cards
(`bg.surface`, `border.surface`, `radius.md`), the same `ListTile` /
`DeviceRow` / `EmptyState` / `DialogForm` components; screenshots beside
Home (390) and Settings (1440) were checked before the PR.

### Pair scan fix (ISSUE-235)

| Piece | Where | What it is |
|---|---|---|
| Presence filter | `crates/sb-adapter-ble/src/radio.rs`, `ble.rs` | `Radio::advertising_peripherals()` only lists peripherals that delivered a real advertisement event (`RssiUpdate` / manufacturer / service data) since `start_scan`; `btleplug`'s synthetic `DeviceDiscovered`/`ServicesAdvertisement` burst is ignored. `peripherals()` stays the adapter cache for `connect` (DEV-11). `discover()` always calls `stop_scan` (also on cancel and errors), and `FakeRadioHandle::stop_advertising` models a cached, switched-off device |
| Real cancel | `sb-ports::ScanCancel`, `TrainerPort::scan_cancellable` (default body = `scan`; `PORT_METHODS = 10`), `BleTrainer` waits in 100 ms slices, `SessionHost::scan_devices_cancellable`, `Shell::stop_scan` (cancel handle outside `ShellInner`), Tauri command `stop_scan` | `Stop scan` ends the running scan promptly and the pending `scan_devices` answers what advertised so far (a short scan, not an error). The shell mutex still spans the scan (review: accepted for this fix) |
| Animated progress | `Pair.css` | `@keyframes sb-pair-scan` slides a 40 % fill with a transform only, timed `calc(var(--motion-slow) * 5)`; no fixed 61 % width. The global `prefers-reduced-motion` rule collapses it to the resting 40 % fill; `role="progressbar"` stays without `aria-valuenow` |
| Stop scan UI | `Pair.ts` | `Stop scan` calls `stop_scan` once (double-press guard, re-enabled if the cancel fails) and keeps the pending answer; module `unmount()` releases a running scan; `Scan again` is the only button outside scanning |
| Tile state | `Pair.css` | the discovered tiles hide `ListTile`'s green status dot; `Pair` is `color.text.primary`, `Paired` `color.text.secondary` (issue #19 frame-10) |

Deliberate deviations recorded: `screens.pair.nothing.label` is
`Nearby · scan finished` (no `· 12 s`: an early Stop did not run 12 s; the
frozen `DSN-01` copy says `NEARBY · SCAN FINISHED · 12 S`), and the tile dot /
`Pair` colour follow issue #19's finding. Tests:
`crates/sb-adapter-ble/tests/radio.rs`
(`a_cached_peripheral_that_is_not_advertising_is_not_offered_by_a_scan`,
`stop_scan_ends_the_wait_early_and_answers_the_devices_seen_so_far`,
`a_pre_cancelled_scan_answers_at_once`),
`apps/laptop/src-tauri/tests/device_pairing_service.rs`
(`stop_scan_ends_the_running_scan_early_and_the_next_scan_runs_again`),
`Pair.test.ts` (stop invokes `stop_scan` once, partial list renders, failed
cancel re-enables, unmount cancel), `transport.test.ts` (`pair-scanning`
`stop_scan` answers the pending scan), `device-routes-css.test.ts` (animation,
no 61 %, hidden dot), `e2e/pair.spec.ts` (computed animation, reduced-motion
resting fill, Stop scan → nothing found, new label).

## Devices (UI-34, BLE plan order 12)

The wide L08 (`sb-screen-devices`) replaces the UI-32 placeholder body inside
the `LaptopShell` (UI-32 already routed `devices`, the rail item and the
`devices_state` / `set_device_role` / `set_source_priority` / `forget_device`
wrappers). Design source is the frozen record — `dsn-01-cap01-cap02-states.md`
(`DSN-01 · Devices — roles and states`), `laptop-screens.md` §L08,
`responsive.md` §`L08 Devices`, the L12 History table rhythm and the UI-09
Choose-Workout detail panel idiom. The screen computes nothing (ADR-0006):
every word comes out of the `DevicesDto` answer and every mutation is a
command followed by a `devices_state()` re-read.

| Piece | Where | What it is |
|---|---|---|
| Screen | `src/screens/Devices.ts` + `Devices.css` | `ScreenDevices` (`sb-screen-devices`); wide composition at ≥ 1200 px (`data-layout="wide"` from the shell), compact keeps the UI-32 placeholder body (gap S1) |
| Header / toolbar | `LaptopShell` + `ScreenHeader` | title `Devices` from the shell; the screen body carries the toolbar row with the `Add device` primary (`ButtonPrimary`, 160 px, 44 px floor, opens the `pair` route) |
| Table | `.sb-screen-devices__table` | five columns `CATEGORY / DEVICE / CONNECTION / SIGNAL / PRIORITY`, measured plan 260 / 300 / 300 / 220 / 72 at the 1152 table (capped fill: extra width goes to CONNECTION, 1200 narrows the three text columns together), 40 px header band on `accent.brand` (`.sb-table-band`, ISSUE-260), 56 px rows, one row per `DevicesDto.devices` |
| Row | native `<button>` + five cells | `Category` = `kind` word (`Trainer` / `Power` / `Heart rate` / `Speed and cadence`), `Device` = name over the role word, `Connection` = state word + dot at the `kind`/`control` tone (`Ready` success, `Not ready` warning, `Disconnected`/`Error` danger), `Signal` = three bars + `Good` / `Fair` / `Poor` / `Unknown` (never a number, `signal_word` thresholds), `Priority` = `CONTROL` / `READ-ONLY` / `PRIORITY n`; a read-only line labels `Read-only · FTMS without Control Point` and `ERG disabled` |
| Detail panel | `.sb-screen-devices__panel` (320 px beside the table) | `DSN-01 · Devices — roles and states`: title, `<kind> · <role>` meta, `FTMS CHARACTERISTICS` with the six entries and `present` / `missing` verdicts from `missingCharacteristics`, `ERG · RESISTANCE` (`Enabled` / `Disabled` + `readOnlyReason` + the reason body), `RECORDING` line (`Power + Cadence · still recorded`), `SOURCE PRIORITY` per measurable metric (`rank n`, resolved source, `Set as measurement source` → `set_source_priority(metric, [id, …rest])`), footer `Change role` + `Forget` |
| Regulation line | `.sb-screen-devices__regulation` | `ERG regulates on <control device> · <power source> records only` assembled from `devices` + `resolved` (DEV-04); rendered only when a control device exists |
| Change role sheet | `DialogShell` + `DialogForm` (406 px) | `Change role` / `<name> · currently <role>` / `ROLE` radio list of every role the device can hold in the fixed order control, power, cadence, heart rate, speed (`control` disabled while another device holds it, caption naming the holder; the control trainer lists `Control` only; `Save role` disabled until a different role is chosen and while saving; the refusal line prints the catalogue sentence chosen from `ErrorDto.copyKey`/`reason`, never the wire message); Cancel / close / scrim / Escape close without sending; `set_device_role(deviceId, role)` on confirm — see “Change role sheet rule (issue 554, DEV-04)” below |
| Forget dialog | `DialogDanger` in a `DialogShell` | `Forget device?` / `<name> is removed from this device and reconnects only after pairing again.` / Cancel + `Forget device`; `forget_device(deviceId)` only on confirm; Cancel sends nothing |
| Empty / error | `EmptyState` | `devices-empty`: `No devices yet` / `Paired devices appear here.` with `Add device` still in the toolbar; a failed read is the `EmptyState` error with `Retry` |
| Fixture sets | `src/fixtures/transport.ts` | `devices-empty` (`tests/fixtures/devices-empty.json`) and `devices-fault` (`tests/fixtures/devices-fault.json`: read-only Kickr, Assioma power meter, HR strap, speed-and-cadence sensor with `good`/`fair`/`unknown`/`poor`) |

Recorded decisions / conflicts (frozen record vs. the DTOs, the gaps of the
plan §6 and the v0.1.6 style):

- **S1 — no compact Devices surface**: below 1200 px the route keeps the UI-32
  placeholder body; the frozen record has no phone composition for L08 and
  the card leaves that to the operator.
- **S4 — two verdict words only**: the characteristic list renders
  `present` / `missing` from `missingCharacteristics`; the three-value
  `advertised` / `read` / `missing` wording of the DSN-01 frame has no DTO
  backing in the port.
- **S5 — read-only copy**: the row uses the catalogue's
  `Read-only · FTMS without Control Point`; the core's protocol phrase
  (`FTMS Control Point missing`) is the panel's reason line, not the row.
- **S7 — two-trainer / fallback rows**: the regulation line names the one
  control device and the power source; the `second trainer` / `fallback`
  states of the design frame stay open.
- Signal words are sentence case in the UI (`Good` / `Fair` / `Poor` /
  `Unknown`) although the DTO carries the lowercase wire words
  (`good`/`fair`/`poor`/`unknown`); headers and priority cells are uppercased
  by CSS (`text-transform`), the catalogue keeps the readable casing.
- Priority editing is the drawn selection (`Set as measurement source` moves
  the device to the front of the metric's order) — there is no drag handling
  and no `set_source_priority` payload beyond `{ metric, order }`.
- The `Change role` sheet's options, disabled rows, caption and refusal copy
  follow the role-assignment rule of DEV-04 (issue 554) — see the section
  below; the core (`DeviceRegistry::assign_role`) remains the gate for every
  refusal, and its named reason word (`sb_domain::RoleRefusal`) selects the
  catalogue sentence printed inline in the sheet.
- The `Add device` primary sits in the screen's toolbar row (wide `Add
  device` is the `pair` route inside the LaptopShell, UI-33's decision), not
  in the header bar.
- Recorded `follow-up:` items: `DeviceRowDto` carries no transport list,
  battery level, last-sample time or firmware line (the panel shows the
  roles/states the DTO has); no `roleOptions` field — the sheet derives the
  options from the capability flags; the table has no sort/filter because
  the DTO carries two-to-four rows in registry order.

### Change role sheet rule (issue 554, DEV-04)

- **Options** — `roleOptions(line, devices)` returns `{ role, disabled }` in
  the core's fixed order control, power, cadence, heart rate, speed: the
  control trainer lists `Control` only (no hand-over between two connected
  trainers); every other device lists `Control` first when the line is
  control-capable (`control` capability), **disabled** while another row of
  the DTO holds `control`; then every metric role its capability flags report
  (a metric the line does not report is hidden, never disabled); the current
  role always sits at its canonical position. No `state` / `ready` gating: a
  lost control holder keeps `Control` until it is forgotten.
- **Captions** — one sentence under the list (`roleCaption`, hidden when
  empty): `caption.controlKept` for the control trainer, `Control is held by
  <holder>.` (`caption.controlHeldPrefix` + name) for a control-capable
  trainer beside a holder, `caption.singleMetric` for a single-role device.
  The visible caption is the radiogroup's `aria-describedby`
  (`#sb-screen-devices-role-caption`); the attribute is removed while hidden.
- **Copy** — `screens.devices.roleSheet.caption.{controlKept,controlHeldPrefix,singleMetric}`
  and `screens.devices.roleSheet.refused.{controlHeld,controlKept,metricMissing,notControllable,unknown}`.
  `roleRefusalKey` / `roleRefusalText` map a refused `set_device_role` by
  `ErrorDto.copyKey` then `reason`, with `refused.unknown` as the fallback;
  the wire `ErrorDto.message` never reaches the sheet. The vocabulary, the
  core rule (promotion when no holder, holder keeps Control, metric and
  control capabilities) and the DEV-04 requirement note shipped on the core
  side (BE PR #560, `sb_domain::RoleRefusal`).
- **Frozen-record deviation** — `sheet / Change role — laptop` draws a `ROLE`
  `segmented`, but `cmp / segmented` is the two-option ERG/SIM mode switch
  (style-guide §20 rule 2) and `segmented-3` has three options, no disabled
  state and no per-option reason; the sheet offers one to five roles, so the
  radio list stays (same row pattern as the Settings retention list).
  Recorded drifts kept: body line 15/400 (style-guide §18 `type.body`,
  frame 13/400), actions 44 px (NFR-63 floor, frame 48), no rule drawn,
  card height is an instance override — measured at 1280 × 800: 406 wide
  centred, 1 option 260, 1 option + caption 282, 2 options 312, 3 options +
  caption 386, 5 options + caption + 2-line error ≤ 530, no page scroll.
- **Radio state** — selected = accent border + `bg.subtle` fill + accent ring
  with an 8 px dot (NFR-23, never colour alone); refused = native `disabled`
  + `aria-disabled="true"`, disabled label and ring, no dot, skipped by Tab;
  `setRoleDraft` ignores a refused or unknown role. The row `data-signature`
  carries the disabled set and the caption, so a re-read with a changed
  holder rebuilds the rows; selection still repaints in place (UI-34
  Chromium trap).
- **Fixture set** — `devices-roles` (`tests/fixtures/devices-roles.json`):
  control trainer, second control-capable trainer (Control disabled +
  caption), power-and-cadence meter, HR strap, cadence-and-speed sensor.
  `createFixtureTransport` remembers `set_device_role` / `forget_device` for
  this set only (the core's one-holder rule and refusal words mirrored), so
  forgetting the holder frees the second trainer's `Control` in the re-read.
  `e2e/devices.spec.ts` at 1280 × 800 drives the holder caption, the
  forgotten holder, the promotion (`data-role="control"`, Priority `CONTROL`)
  and the closing sheet; the `default` fixture's three rows keep their
  singleton sheets (`[Control]`, `[Power]`, `[Heart rate]`).
- **Tests** — `src/screens/Devices.test.ts` (the issue 554 describe: options
  per device shape, disabled Control click guard, captions and
  `aria-describedby`, promotion save payload + `devicesChanged` re-emit, the
  `devices-roles` harness flow and its refusal words),
  `tests/fixtures/devices-roles.json` in the `transport.test.ts` set array.

Tests: `src/screens/Devices.test.ts` (wide/compact composition, five columns
and cell words, signal bars, priority cell, panel characteristics and
missing verdicts, ERG enabled/disabled + reason, recording line, regulation
line, source priority rows and order payload, role sheet options/draft/busy/
refusal/Save/Cancel/scrim/Escape/close, forget dialog confirm/cancel, empty
state, error + retry, stale answers and stale rejections for every command,
`Array.isArray` fallbacks, `deviceMetrics`, unknown actions, Escape stack),
`src/fixtures/transport.test.ts` (the two new fixture sets),
`tests/devices-css.test.ts` (token/var contract, no media query, column plan,
44 px floor, no-at-rest-highlight), `e2e/devices.spec.ts` (wide gate at
1200 / 1280 / 1440 / 1920 and the forced 1024 wide query — measured column
widths `260 / 300 / 300 / 220 / 72` and 56 px rows, detail panel 320 px
beside an 808 px table, `devices-fault` read-only row and verdicts,
`devices-empty` + `Add device` → pair → back, role sheet, forget dialog,
priority press, the compact placeholder at 390).

Visual review (built `dist/`, 1440×900 beside Settings and History, plus
1280 and 1920): header title 24/600 in all three screens; the L08 header
band is 40 px and the rows 56 px like L12 History; content capped at 1152 px
and centred (264 px inset at 1440, 268 px at 1280, 504 px at 1920 — same cap
as History); `scrollWidth === innerWidth` at every width; the detail panel
is the 320 px surface card beside the table (`808 + 24 + 320 = 1152`) and
uses the Choose-Workout detail-panel geometry (`bg.surface`,
`border.surface`, `radius.md`).


## Settings devices card and connection log (UI-35, BLE plan order 13)

> **Superseded 2026-12-29 (#411):** the `Connection log` card, its dialog, its
> handlers, state, helpers and copy were removed from Settings. The `LOGS`
> section of Diagnostics is the single entry (`Sync` and `Connection log — last
> ride`, same export dialog); the hub's `DEVICES` section keeps `Paired devices`
> and `Cluster`. The record below describes the UI-35 shape that shipped.

The Settings route gains the two BLE-plan cards of order 13 in the existing
v0.1.6 read-only card template (`SettingsCard`, one `DialogShell` + `DialogForm`
dialog like FTP / Max HR) — no new component under `ui/src/components/`, no
new dialog type, no diagnostics screen (D-BLE-5).

| Piece | Where | What it is |
|---|---|---|
| Settings reads | `src/screens/Settings.ts` (`load()`) | `Promise.all([athlete_settings, retention_state, devices_state, connection_log_preview("json")])` — one failing read (incl. `devices_state` or `connection_log_preview`) is the screen error state with `Retry`; both new cards stay hidden until their read arrives |
| Devices card | `.sb-screen-settings__devices` (`SettingsCard`) | value from `devices_state()`: `N paired · BLE available` while the capability matrix of the one capability read (`diagnostics().capabilities`, UI-46) says the `ble` row is available, else the muted capability line `BLE not available on this device` (PLT-12); caption `remembered devices reconnect at app start`; one action: compact `Pair device` → `pair` (S1: there is no compact Devices screen), wide `Manage…` → the L08 `devices` screen — the route travels in the emitted `sb-action { name: "openDevices", route }` |
| Connection log card | `.sb-screen-settings__connection-log` (`SettingsCard`) | value from `connection_log_preview("json")`: `<N> entries · last ride <date>` or the muted `No ride logged yet` (null-ride shape, DSN-09 item 6); caption `written where you choose · nothing is uploaded` (DSN-09 item 8); one `Export…` action → the export dialog |
| Connection log dialog | `DialogShell` + `DialogForm` (`.sb-screen-settings__connection-log-shell`, 406 px card) | choice state: body repeats the preview value, two option rows sharing the retention-policy row box — `Export JSON` (`every entry with its raw payload and device id`) and `Export text` (`the same lines as the screen, readable without tooling`, DSN-09 item 3), footer `Cancel` (row-single). Pressing an option calls `pick_export_destination(suggestedFileName)` FIRST and `export_connection_log(rideId, format, path)` only with a returned path; a cancelled save dialog (`null`) leaves the dialog open in the choice state, writes nothing and shows no error; while the save dialog/write is in flight both options are disabled and Cancel / Escape / scrim are ignored (no progress percentage, no cancel while writing) |
| Written state | `.sb-screen-settings__export-result` | file name (13/600), `2 KB · 14 entries` meta (size · entry count), the full written path (`place`, wraps anywhere) and the one primary `Done` (row-single); Done / Escape / scrim close and focus returns to the card action. No Share and no Show in folder (Q32 = c) |
| Failed state | `.sb-screen-settings__error-text` + footer `Retry` / `Cancel` | the core's one-line reason as the only error line; `Retry` re-opens the save dialog with the same format; `Cancel` closes without another write |
| Null preview | both the card and the dialog | the card reads `No ride logged yet` (muted); the card action still opens the dialog, whose body repeats `No ride logged yet` and whose `Export JSON` / `Export text` options are disabled — nothing can be picked or written |
| Strings | `src/copy/strings.ts` `screens.settings.cards.devices.*`, `screens.settings.cards.connectionLog.*`, `screens.settings.connectionLogDialog.*` | every label, caption and status word above |

Recorded decisions / conflicts:

- **S2 (plan §6) — placement after the v0.1.6 redesign:** the older `09
  Settings` frame draws a `paired-devices-row` into `10 Pair device`; the
  shipped Settings is the operator's v0.1.6 read-only card design, so both new
  cards use the one `SettingsCard` template (label, value + unit, caption, one
  action) and change only in a `DialogShell` + `DialogForm` dialog.
- **Card order:** the existing cards keep their sequence and typography; the
  Devices and Connection log cards sit as one half-width pair between
  `Heart-rate zones` and `Privacy & data`, which stays the closing card before
  the version footer. Wide grid (`grid-auto-rows: auto`): `Athlete name` (full
  row), `FTP | Max heart rate`, `Power zones | Heart-rate zones`, `Devices |
  Connection log`, `Privacy & data`. Both new cards keep the template floor
  (`calc(--space-5 * 7)` = 168 px); the sentence values wrap to two lines at
  the half-width laptop card, so that pair is 220 px to the FTP row's 184 px
  (each grid row keeps its own height — the zones row precedent). Compact is
  one column in the same DOM order.
- **Action choice:** compact opens `pair` (S1: no compact Devices surface
  exists); wide opens the L08 `devices` screen (UI-34). `pair` remembers
  Settings as its origin (`#pairOrigin`), so back returns to Settings.
- **Value wrapping:** `text-wrap: balance` on the two sentence-value cards
  keeps the Connection log date `2026-12-16` whole at the laptop half-width
  card instead of breaking it after the hyphen.
- **`last ride <date>` source (recorded gap):** `ConnectionLogPreviewDto`
  (RC-09) carries no ride date; the UI reads the date prefix of the core's
  `suggestedFileName` (`YYYY-MM-DD_HHMM_connection-log.<ext>`, A-BLE-6) instead
  of formatting a date itself. `follow-up:` the preview DTO should carry the
  ride's local start stamp (or formatted date) so the card never parses a file
  name.
- **Disabled actions on the null preview:** acceptance says the actions are
  disabled; the two export actions (`Export JSON` / `Export text`) are the
  disabled controls inside the dialog, the card action stays reachable so the
  state is visible (DSN-09 item 6).
- **Rendered size line:** whole kilobytes by the ExportFlow rule
  (`formatExportFileSize`), so `2214 bytes` reads `2 KB` — the same wording
  as the ride export dialog.

Tests: `src/screens/Settings.test.ts` (UI-35 describe: helper formatting incl.
null/malformed DTOs, both cards from the fixture reads, capability + no-ride
states, hidden-until-read + ignored/cleared actions, routed compact/wide
Devices action, failed `devices_state` / `connection_log_preview` as screen
error with Retry, dialog choice state + focus, Export JSON call order
(`pick_export_destination` first) + written state, Export text format,
cancelled save dialog, failed write + Retry/Cancel, failed save dialog,
in-flight busy guards, stale answers after fresh read/unmount, Escape/scrim/
Cancel close, unknown option word and preview turning null),
`tests/settings-css.test.ts` + `tests/border-fill-css.test.ts` (shared option
row box at the 44 px floor, export result/path styles, `text-wrap: balance`),
`e2e/settings.spec.ts` (eight cards + DOM order at 390, Devices | Connection
log pair geometry and Privacy closing row at 1440, the export dialog through
`?route=settings&fixture=default` at 390 and 1440, Devices card → `pair` →
back and → wide `devices`), `e2e/smoke.spec.ts` (settings at six widths).

## Bugfix v0.1.9: Devices/Bluetooth truthfulness and UI/UX pass (ISSUE-234)

Operator report on v0.1.9: the rail foot showed three green sample devices
(`Trainer · Kickr`, `Power · Assioma`, `Heart rate · HRM`) whatever was
plugged in, and the Devices/Bluetooth surfaces needed a UI/UX pass. The
architecture/UI review on #234
(`https://github.com/xy8000/StatsBiker/issues/234#issuecomment-7904537378`) is
the target image; the Pair surface work (scan animation, `Stop scan`, no green
tile dot, `Pair` label in `text.primary`) landed with ISSUE-235 (#239).

| Piece | Where | What it does |
|---|---|---|
| Rail-foot rows from real state | `src/app.ts` (`refreshRailDevices`), `src/lib/deviceRail.ts` | Reads `devices_state()` once when a wide route is entered or the layout switches to wide (no polling at rest) and passes `laptop.devices` on every layout pass — always a real value, `[]` when nothing is live. A failed read leaves the rail foot without rows: never the shell error state, never the component's samples. A bubbling `sb-action { name: "devicesChanged" }` (Pair after `pair_device`; Devices after `set_device_role` / `set_source_priority` / `forget_device`) triggers one re-read; a late answer after a newer read or a disconnect is dropped. |
| Row wording + tone | `src/lib/deviceRail.ts`, `src/components/NavRail.ts/.css` | One row per live link only: state `ready` (tone `success`) and `degraded` (tone `warning`); `lost` / `closed` and transient states stay on L08 Devices. Label `<kind> · <advertised name> · <state word>` (`Trainer · Wahoo Kickr · Ready`, `Speed and cadence · Wahoo cadence · Degraded`), kind via `deviceKindLabel`, state via `deviceStateLabel`. The dot carries the tone as `data-tone` (three rules over the existing `--color-status-success/warning/danger` tokens; default stays success) and the word always travels beside it (§20 rule 3). |
| Empty rail foot | `src/components/NavRail.ts/.css` | `devices: []` hides the whole DEVICES block (caption and list) — never a placeholder or a sample row. With an athlete name set and no rows the name renders alone without the divider; the divider appears only between strip and name. `defaultNavDevices()` stays as the contract component's own fallback for isolated tests. |
| Structured `devices` prop | `src/components/NavRail.ts`, `src/components/LaptopShell.ts` | `readonly { label: string; tone: "success" \| "warning" \| "danger" }[]`; `LaptopShell.devices` passes it through (`null` keeps the rail's own sample). **Contract extension recorded, not hand-edited**: `docs/design-system/component-contract.json` is generated from Penpot and Penpot is off — the prop extension is recorded here (the ScreenHeader `link-label` precedent). |
| Truthful state words | `src/copy/strings.ts` (`screens.home.deviceState.lost`, `screens.preRideCheck.deviceState.lost`), `src/screens/PreRideCheck.ts` (`deviceTone`) | A remembered device that did not answer reads `Not connected` (warning), not `Lost` in danger: at rest nothing retries (`reconnect_remembered` runs once at app start), so the athlete's word is `Not connected`. The DTO/log state word stays `lost`; `closed` stays danger. Home (already warning-tinted), the pre-ride check, Pair's connected row and the Devices table now agree. |
| Devices meta line | `src/screens/Devices.ts` (`deviceMetaText`, `devicePanelMetaText`) | The Device cell prints a second line only when it adds information: the read-only label, otherwise the role word only when it differs from the kind word (`Power / Assioma Duo`, no second `Power`; `Heart rate / Garmin HRM`). `data-role` still carries the role; the detail panel meta line follows the same rule (`Trainer · Control`, `Power`). |
| Compact `devices` → Pair | `src/app.ts` (`#syncScreen`), `src/screens/Devices.ts/.css` | Below 1200 px the shell mounts the compact Pair surface for the `devices` route (the same screen Settings routes to on compact); the UI-32 placeholder branch, its phone header and its CSS are gone, so resizing an open L08 window lands on Pair instead of a blank screen. Wide still mounts `sb-screen-devices` (`data-layout="wide"`). |
| Fixture | `tests/fixtures/devices-fault.json` | The remembered-but-switched-off heart-rate strap is `state: "lost"` (was `idle`), so the fixture shows the realistic rest state: `Not connected` in warning, and absent from the rail foot. |

Recorded deviations / conflicts:

- **At-rest `lost` word:** DEV-05 keeps the state `lost` in the DTO, registry
  and connection log, and the DSN-01 in-ride frame words it `Lost · stopped,
  retrying` (DEV-07 retry during a ride). At rest the display word is
  `Not connected` in warning; the in-ride frames keep their copy.
- **Rail wording:** §19 draws `type · product`; ISSUE-234 adds the state word
  (`<kind> · <name> · <state>`) and lists only live links (`ready`,
  `degraded`). Long names wrap (`overflow-wrap: anywhere`), never truncate.
- **L08 vs frame (kept as recorded in UI-34):** CONNECTION shows the DEV-05
  state word (not the frame's `BLE` transport), SIGNAL keeps the three bars +
  word, no `Fallback trainer` / `Fallback power measurement` rows exist.
- **Compact `devices`:** no compact Devices design exists; the compact entry is
  `pair`.

Tests: `src/lib/deviceRail.test.ts` (mapping, tones, non-live states, missing
DTO), `src/components/NavRail.test.ts` (structured rows + tones, hidden strip,
athlete-only foot, tone coercion), `src/components/LaptopShell.test.ts`,
`src/app-wide.test.ts` (real rows in the rail, failed read → no rows and no
error, lost device absent, `devicesChanged` single re-read, stale answer
dropped, compact ↔ wide `devices` switch), `src/app.test.ts` (compact
`devices` mounts Pair), `src/screens/Devices.test.ts` (meta rules, `Not
connected` warning, `devicesChanged` after each command, wide-only lifecycle),
`src/screens/PreRideCheck.test.ts` + `Home.test.ts` (lost word/ton), CSS tests
`tests/devices-css.test.ts`, `tests/device-routes-css.test.ts`,
`e2e/devices.spec.ts` (rail rows at the wide widths, `devices-fault` rail +
`Not connected`, compact Pair) and `e2e/smoke.spec.ts` (devices at six widths).

Before/after screenshots: `fix #234` PR body (1440×900, 1280×900, 1920×900;
`devices-fault` at 1440; compact `devices` at 390; wide Pair at 1440), measured
in Chromium: `scrollWidth === clientWidth` at every width, smallest control
44 × 44 px wide / 56 × 56 px compact, 0 clipped text (the PW-01 gate).

## HR-Tracker UI: sensor panel, strap pair flow (ISSUE-236)

The HR-backend card (`fix/issue-236-hr-backend`, PR #241) added
`DeviceRowDto.sensor` (`SensorFactsDto | null`) and
`DiscoveredDeviceDto.ready`; the architecture/UI review on #236
(`https://github.com/xy8000/StatsBiker/issues/236#issuecomment-7909598583`, §3
and §6) is the target image for this UI pass.

| Piece | Where | What it does |
|---|---|---|
| Sensor detail panel | `src/screens/Devices.ts` (`sensorFacts`, `createSensorSection`), `src/screens/Devices.css` (`__sensor*`) | For `row.kind !== "trainer"` the panel shows a `SENSOR` block instead of `FTMS CHARACTERISTICS`, `ERG · resistance` and the `RECORDING` line: `Measurement` (catalogue word per kind — `Heart Rate Measurement · 0x2A37`, `Cycling Power Measurement · 0x2A63`, `Cycling Speed and Cadence Measurement · 0x2A5B`), `Body sensor location` (`0x2A38` word) and `Battery` (through `formatPercent`). A `null` fact reads `Not reported` (never `N.A.`, which means "no measurement"); without a `sensor` object only the measurement row remains. Same card geometry, typography, tokens and word-beside-value rule as the trainer panel; label secondary, value primary; values wrap instead of truncating. The trainer branch is byte-identical, `SOURCE PRIORITY` and the two footer actions (`Change role` / `Forget`) stay. No `Connect` in the panel. |
| Pair tile states | `src/screens/Pair.ts` (`tileState`, `tileStatusLabel`, `connectingLabel`, `chooseDevice`), `src/screens/Pair.css` | Unpaired ⇒ `Pair`; remembered and connected now (`paired && ready`) ⇒ `Paired`, inert; remembered but not connected (`paired && !ready`) ⇒ `Connect`, which calls `pair_device(id)` on the registered id without the confirm sheet, with the caption `Connecting <Name>` while in flight. The `Connect`/`Pair` word is `text.primary`, `Paired` `text.secondary`; the tile's green dot stays hidden (ISSUE-235). |
| Strap guidance | `src/screens/Pair.ts` (`render`), `src/copy/strings.ts` | The `IF A SENSOR IS MISSING` tip card also renders in the `nothing` state (a sleeping strap produces exactly that empty result), with the strap copy "A chest strap only wakes when it is worn: wet the electrodes or press its button, then scan again." A failed `Connect` reads `Connection failed`; a failed pair/connect of a `heartRate` strap carries the secure-connection hint line ("...switch it to the open connection type (double-press it — three blinks)...") as the error dialog's note line (F3). The `Only one trainer can control at a time.` note only renders when at least one tile is controllable. |
| Fixtures | `tests/fixtures/devices-state.json`, `devices-fault.json`, `scan-result.json` | `devices-state`: a live Garmin strap `HRM-Pro Plus:123456` (`heartRate`, `ready`, `sensor { batteryPercent: 85, bodyLocation: "chest" }`, first HR priority, resolved `heartRate`); `devices-fault`: the same strap `lost` with its facts (Devices `Not connected`, absent from the rail foot); `scan-result`: `HRM-Pro Plus:123456` `paired: true, ready: false` (the `Connect` tile) beside a connected `Wahoo TICKR` (`paired: true, ready: true`). `src/fixtures/transport.ts` adds the `pair-connect-failed` set (rejected `pair_device` with the `deviceRejected` reason → `Connection failed` dialog + strap hint note). The scan fixture now uses the same ids as `devices_state` (`ble:11:22:33:44:55:66` Assioma Duo), so the static default `pair_device` answer carries the paired row. |

Recorded deviations / conflicts (from the #236 review §4):

- **DSN-01 Devices panel is trainer-shaped** (`dsn-01-cap01-cap02-states.md` §1).
  The sensor branch is a deliberate extension; the trainer branch is unchanged.
  `docs/design-system/component-contract.json` is untouched (Penpot is off);
  the extension is recorded here instead.
- **Tip card in the "nothing found" frame** — the frozen frame draws no card
  there; the 60 s line stays as frozen. A sleeping strap creates that exact
  result, so the guidance is shown in both states.
- **Tip-card copy** — "Turn the sensor on" is wrong for a chest strap (no
  switch); the new sentence replaces it (`dsn-01-pair-copy.md` §4 follow-up).
- **Frozen 60 s copy stays** ("A found device disappears after 60 s...") — for
  a strap it is misleading; left to a follow-up, as the review decided.
- **New words, no new token:** `Connect`, `Connecting`, `Connection failed`,
  `Not reported`, `Sensor`, `Measurement`, `Body sensor location`, `Battery`,
  the seven location words and the three measurement lines live in
  `src/copy/strings.ts`.
- **Q35 = b kept:** the live Summary shows no HR zone times; zones stay in the
  stored ride detail.
- **`SensorFactsDto` on `DeviceRowDto`** (not `DeviceLineDto`), so Home /
  pre-ride / session fixtures did not move.
- **Secure hint on failed `Connect` too:** the review words it for a failed
  `pair` of a strap (`failedFrom === "pair"`); the same GATT refusal happens on
  the `Connect` of a remembered HRM 200/600 in the secure connection type, so
  the line renders for both paths (`failedKind === "heartRate"`).

Tests: `src/screens/Devices.test.ts` (sensor panel rows, `Not reported` cases,
no FTMS/ERG/recording words, `sensor: null` ⇒ measurement only, trainer panel
unchanged), `src/screens/Pair.test.ts` (`Connect` tile calls `pair_device`
without the sheet, `Connecting <Name>` caption, `Paired` inert, tip card in
the `nothing` state, secure hint only for a `heartRate` strap, trainer note
suppressed for a strap-only list), `src/fixtures/transport.test.ts` (new set +
ready fields), `src/app-wide.test.ts`, `e2e/devices.spec.ts` (strap panel at
1440, fault strap `Not connected`), `e2e/pair.spec.ts` (`Connect` tile,
connection flow, refused connect with hint).

## Live values per device and the value-type overview (ISSUE-238)

The backend card (`feat/238-device-readings`, PR #244) added the command
`device_readings {}` → `DeviceReadingsDto` (`devices[]` one row per registry
device with the newest value per metric it supplies, `values[]` the five
value types in fixed order, `ergRegulatesOn` as `<device>:power`). The UI
target image is the #238 review comment
(`https://github.com/xy8000/StatsBiker/issues/238#issuecomment-7912452946`,
§5).

| Piece | Where | What it does |
|---|---|---|
| Wrapper + fixtures | `src/ipc.ts` (`deviceReadings`), `tests/fixtures/device-readings*.json`, `src/fixtures/transport.ts` | `device_readings` wrapper after `devicesState`; the default fixture has the `devices-state` ids (Wahoo Kickr 205 W / 88 rpm, Assioma Duo 218 W, HRM-Pro Plus:123456 stale 18 s, speed absent, ERG target 148 W on the Kickr, `ergRegulatesOn` = Kickr); `devices-fault` gets its own readings (lost strap, degraded cadence pod with a stale speed), `devices-empty` an empty answer, and the new set `devices-stale` answers every metric stale or never delivered. |
| Poll | `src/screens/Devices.ts` (`DEVICES_POLL_MS`, `startPolling`/`pollReadings`/`applyReadings`) | 1 Hz `device_readings` only while the route is open and the table has rows; one request at a time; the timer starts with the first row list and stops when it empties (`Forget`) or the element disconnects (`unmount`). An answer whose `state` disagrees with the rendered `devices_state` row triggers exactly one `devices_state()` re-read. A failed poll changes nothing (no EmptyState). A poll that repeats the same displayed values skips the re-render (`readingsSignature`: ages matter only while stale) so keyboard focus and hover survive. |
| Value-type strip | `src/screens/Devices.ts` (`renderValues`, `createValueCell`), `Devices.css` (`__values`, `__value-*`, `__stale*`) | `VALUE TYPES` over five tiles (Power, Cadence, Heart rate, Speed, Target) in the DTO's fixed order: value + unit (`W`, `rpm`, `bpm`, `km/h`; target `W` for ERG / `%` for SIM), resolving device (`<device> · ERG`/`SIM` for the target), the third line `Wahoo Kickr · 205 W` on the POWER tile only when `ergRegulatesOn` is another device than the resolved power source and both carry a fresh value, and `● STALE n s` (6 px warning dot + shared `common.stale` word, age via `formatAge`). Stale or absent reads `—` in `text.secondary`; no frozen number, no success tone. Hidden on the empty/error surfaces and before the first answer. |
| Table `Live` column | `src/screens/Devices.ts` (`createLiveCell`), `Devices.css` (`__live-cell`, `__live-value`) | Sixth column, fixed 152 px, at index 2 (`Category · Device · Live · Connection · Signal · Priority`). One `span[data-metric][data-stale]` per metric (`205 W`, `88 rpm`), joined by ` · `; stale metrics and never-delivered metrics print `—`; a device that is not connected (`ready`/`degraded` are the live states) prints one `—` without `data-metric`; `data-live="ok|stale|absent|offline"` on the cell. |
| Panel `LIVE` block | `src/screens/Devices.ts` (`createLiveSection`), `Devices.css` (`__live*`) | Directly under the panel head, before FTMS characteristics / the sensor block: `LIVE` + one row per metric (label from `roleLabel`, value + unit or `—`, stale row `—` + `● STALE n s`). Only for `ready`/`degraded` devices with at least one metric; a lost device keeps its old panel without the block. |
| Copy | `src/copy/strings.ts` | `screens.devices.columns.live`, `live.absent` (`—`), `live.separator` (` · `), `values.*` (label, five type words, units, modes), `panel.live`; the stale word moved to `common.stale` and the ride (`Workout.ts`) prints the same key — no second word. No literal in TS/CSS. |

Recorded deviations / conflicts (from the #238 review §2/§5):

- **L08 gains a sixth column** (E7): the frozen frame and the 2026-12-15
  `responsive.md` section stay as the drawing record; the new dated section
  above holds the measured plan (Chromium: 216 / 246 / 152 / 246 / 220 / 72 at
  1152; the review's arithmetic sketch said 216 / 252 / 240 — flexbox's
  iterative cap rule gives 246 / 246).
- **`—` instead of `N.A.`** everywhere on L08 (style-guide §3/§10; the ride
  keeps `N.A.`).
- **Speed on this one surface** (ADR-0009 rule 5): `LiveReadoutDto`,
  `SampleDto` and `SummaryDto` get no speed field; only `DeviceReadingsDto`
  carries it.
- **New words, no new token, no new component under `src/components/`**: the
  strip, tiles, markers and panel block are screen composites in
  `Devices.ts`/`Devices.css`, styled from the existing tokens.
- **`device-readings.json` aligns its ids with `devices-state.json`** (the
  golden uses `ble:22:33:44:55:66:77` / `Garmin HRM`; the UI fixture uses the
  default set's `ble:44:55:66:77:88:99` / `HRM-Pro Plus:123456` so the rows,
  the strip and the panel describe the same three devices).
- **Follow-ups (PR body):** a rate mode change (e.g. 1 Hz → slower) is not
  configurable; the strip has no compact form (the route is wide-only).

Tests: `src/screens/Devices.test.ts` (helpers and states for cell/tile/
secondary power/target, strip order and values, stale `—` + STALE, absent and
lost devices, panel LIVE block, 1 Hz poll with fake timers, busy skip, no
poll without devices, empty-table stop, one `devices_state` re-read on a state
mismatch, failed poll keeps values, unchanged poll does not rebuild the
table), `src/fixtures/transport.test.ts` (new set + wrapped command),
`tests/devices-css.test.ts` (new column plan, strip/marker tokens, no success
tone on live surfaces), `e2e/devices.spec.ts` (six columns at 1200/1280/1440/
1920 and forced-wide 1024, strip values, panel LIVE blocks, `devices-stale`,
`devices-fault` live states, `devices-empty` strip hidden).

Screenshots (Chromium, 1440×900 plus 1280/1920, before = `origin/main` c322de6,
after = this branch) are in the PR body and attached to card `t_ac1976e8`.

## Devices round 3: wide footer, no ⋯, per-source scan status (ISSUE-249)

Operator decisions recorded in #249 (2026-12-21, chat) and the review comment
are the specification; this pass follows the decisions where they override the
review (a real footer on Devices and Add device instead of a body action row,
and a per-source scanning state with an own animated bar per source).

| Piece | Where | What it does |
|---|---|---|
| One wide footer | `src/components/LaptopShell.ts/.css` (footer props: `footerLabel`, `footerAction`, `footerDisabled`), `src/screens/screen.ts` (`ScreenContext.setFooterAction`), `src/app.ts` | The LaptopShell owns the one footer action bar under the content scroll area: 1152 px column, 1 px `border.subtle` rule, one contract `ButtonPrimary` 200 px wide at the `--density-target-min` 44 px floor, right-aligned, bottom edge on the L04 y 852 baseline of the 900 frame (`margin-block-end: var(--space-7)`). Hidden while no label is set, so only screens with a primary action draw it; the shell resets it on route changes and on the error state and forwards a footer `sb-action` to the mounted screen (like the header action). |
| Devices L08 | `src/screens/Devices.ts/.css` | The top-row toolbar (`__toolbar` / `__add`) is gone; the screen writes `Add device` / `addDevice` into the shell footer on every render and clears it on `unmount`. The footer action is handled like a child component's action (`event.target === this && "route" in detail` guard) and re-emits the routed `{ name: "addDevice", route: "pair" }`. |
| Pair wide | `src/screens/Pair.ts/.css` | The `__wide-actions` row is gone; the wide composition writes `Scan again` / `Stop scan` (and its disabled state while cancelling or pairing) into the shell footer through `setFooterAction`. The compact composition keeps the contract `BottomBarTwoAction`. |
| No ⋯ in wide headers | `src/components/ScreenHeader.ts` (`menu` prop, default true; `menu=false` detaches the menu slot and its button), `src/components/LaptopShell.ts` (`menu` prop, default false) | Every wide route renders no `sb-menu-button`; the phone Summary overflow (`lib/menu.ts`) is untouched. `menu` is an additive prop; `component-contract.json` stays as it was (Penpot is off). |
| Per-source scan status | `src/screens/Pair.ts` (`PAIR_SCAN_SOURCES`, `scanSourceState`, `renderScan`), `Pair.css` (`__scan*`), `src/copy/strings.ts` (`screens.pair.scanStatus`) | A `SCAN STATUS` section with four rows (Trainer, Heart rate, Power, Speed and cadence — the existing `screens.pair.kind` words). While the scan window is open each row is `scanning` with its own 4 px indeterminate bar (`__progress-track` / `__progress-fill`, the ISSUE-235 transform animation, 40 % resting fill under the global `prefers-reduced-motion` rule) under the `Searching for devices` caption; once the answer is in every row reads `Found` or `Not found` with no bar (also shown in the `nothing` state). The single progress line stays for the in-flight `pair_device` (`Pairing` / `Connecting`) only. Deriving found/not-found is a presentation projection on the scan answer (`ScanResultDto` carries no per-source progress field yet). |

Recorded deviations / conflicts:

- **Wide footer vs the review's "Wide-Action-Zeile direkt unter dem Header"**:
  the operator decision (2026-12-21) overrides it — both screens get the
  bottom footer instead; the review's L08 header-band `Add device` (160×40)
  stays a drawing record.
- **Wide footer is a LaptopShell region, not a screen composite**: one footer
  implementation for both screens (and later ones), same `ButtonPrimary` and
  same 200 × 44 geometry (review asked for one width/height for both
  primaries); the screens only write label/action/disabled.
- **No ⋯ on any wide route, default off**: the `menu` prop exists so a future
  route with a real overflow can turn it on; `docs/penpot/menu-overlay.md` and
  the L08/DSN-01 frames keep the ⋯ as a drawing record.
- **Review §1.2 (rail foot "No devices connected" / nowrap status word) and
  §1.3 (pair-nothing body, tip card only while scanning) are not part of this
  card**: the operator's round-3 answer is the footer, the per-source scanning,
  removing the ⋯ and consistency ("the main design complaint is the missing
  footer — nothing else for now"); those review points stay open as
  follow-up work.
- **New words, no new token, no new component under `src/components/`**: the
  scan status words (`Scan status`, `Scanning`, `Found`, `Not found`) live in
  `strings.ts`; the per-source block is a screen composite in `Pair.ts`.

Tests: `src/components/ScreenHeader.test.ts` (menu default true, `menu=false`
detaches the slot, attribute form), `src/components/LaptopShell.test.ts` (menu
off by default, footer hidden until a label is set, label/action/disabled
reflection, footer action bubbles, stylesheet), `src/screens/Devices.test.ts`
(footer writer calls, routed Add device from a forwarded footer action, clear
on unmount, no toolbar), `src/screens/Pair.test.ts` (per-source rows and states
in scanning / nearby / nothing, `scanSourceState`, footer writer in wide,
Stop scan / disabled state, unmount clear), `src/app-wide.test.ts` (Devices /
Pair shell footer end to end, Stop scan cancels the scan, hidden on History,
no ⋯), `tests/device-routes-css.test.ts` + `tests/devices-css.test.ts`,
`e2e/devices.spec.ts` (footer geometry at 1200/1280/1440/1920, Add device in
the footer routes Pair and back, no ⋯, `devices-empty`), `e2e/pair.spec.ts`
(per-source scanning bars running, reduced-motion resting 40 %, Stop scan →
Not found per source, wide footer, no wide actions row).

Screenshots (Chromium, before = `origin/main` 400fa98, after = this branch):
1440×900, 1280×900 and 1920×900 for Devices and Add device plus
`devices-empty` and the wide `pair-scanning` state, in the PR body and
attached to card `t_8728c5c2`.

## Findings A (UI) v0.1.11: Scan-sources animation, Ride-start card, footer bar, flush header (ISSUES 255 / 257 / 258 / 262)

Specification = issues #255, #257, #258, #262 and the review comments on
them (card `t_fe1ed1b3`). Four commits, one per issue, plus a test-only
coverage commit.

- **#255 — scanning animation on the `Scan sources` rows** (`Pair.ts`,
  `Pair.css`): the scanning state moves from ISSUE-249's per-discovery-kind
  block onto the capability (`Scan sources`) rows. The contract `PrefRow` is
  untouched: a screen-local `<li class="sb-screen-pair__source">` wraps it
  and hosts its 4 px indeterminate track (`__source-track` /
  `__source-fill`), attached only while the row is in the `scanning` state.
  An available source (BLE) reads `Scanning` while the scan window runs and
  returns to `Available` afterwards; an unavailable source (ANT+ on this
  platform) keeps `Not available on this device` in every phase and never
  carries a track or an animation (the CSS animation is gated on
  `[data-state="scanning"]`). `PAIR_SCAN_SOURCES`, `scanSourceState`,
  `ScanSourceState`, the `__scan*` CSS and the `screens.pair.scanStatus`
  copy group are removed; `screens.pair.capability.scanning` is the one new
  word. Reduced motion rests on the existing global `base.css` collapse
  (no new `@media`). Deviation: the frozen `DSN-01 · Pair — scanning` drew
  one global bar and ISSUE-249 drew the per-kind rows — both replaced by
  the operator's 2026-12-21 decision.
- **#257 — Ride-start card clipped left** (`LaptopShell.ts/.css`, `app.ts`,
  `RideStart.css`, `FreeRideStart.css`, `e2e/layout.ts`): the wide
  Ride-start and Free-ride-start bodies cancelled the shell inset with
  `margin-inline: calc(var(--space-5) * -1)`. The inset lived on the main
  column while the scrollport is its child `.sb-laptop-shell__content`, so
  the body sat 24 px outside the scrollable box: the left 24 px of the
  `Workout` card were clipped and the right 24 px became dead scroll space
  (scrollWidth 1176 / clientWidth 1152 at 1440). `LaptopShell` gained a
  `bleed` boolean prop (reflected to `data-bleed="true"` on the content
  slot; `.sb-laptop-shell__content[data-bleed="true"] { padding-inline: 0 }`)
  and `app.ts` sets it for the new `WIDE_BLEED_ROUTES = ["rideStart",
  "freeRideStart"]`. Both screen stylesheets drop the negative margin; a CSS
  test forbids negative inline margins in wide screen rules. `e2e/layout.ts`
  gained the `inner-overflow` violation kind (any auto/scroll scrollport with
  scrollWidth > clientWidth + 1 px; the ride graph chart is excluded) with a
  "gate bites" fixture in `e2e/layout.spec.ts`. Measured before → after at
  1440: content x 264 / w 1152 / scrollWidth 1176 → x 240 / w 1200 /
  scrollWidth 1200, card x 240 = content x, title starts at x 257 fully
  visible.
- **#258 — footer is the Workout bottom bar** (`lib/wideActionBar.css`,
  `LaptopShell.ts/.css`, `Workout.ts/.css`): one shared box rule set
  `.sb-wide-action-bar` (surface fill, 1 px `border.subtle` top rule,
  `padding: var(--space-3) var(--space-6)`, 16 px gap) is mounted by both the
  LaptopShell footer and the L03 Ride bottom bar; the ride's own wide-bar
  rule keeps only `flex: 0 0 auto`. The footer loses its 1152 cap, auto
  centring and 48 px bottom gap: it spans the main column (rail edge to
  window edge) at the window bottom edge, its 200 × 44 primary at the right
  end (32 px inset). Measured at 1440: footer 240..1440 × 69 high, bottom
  900; primary 1208..1408 × 44, bottom 888; computed background, top rule,
  padding and gap identical to `.sb-screen-workout__wide-bar`. Deviation:
  `docs/penpot/laptop-screens.md` "Bottom rule" (40 high, 48 px above the
  bottom, 1152 column) and the L08/DSN-01 frames are overruled by the
  operator (2026-12-21).
- **#262 — flush header bar** (`LaptopShell.css`): `.sb-laptop-shell__main`
  loses `padding-block-start` and `padding-inline`; the 24 px inset moves
  onto `.sb-laptop-shell__content`, so the `ScreenHeader` is the first child
  at y 0 spanning rail edge → window edge (240..1440 at 1440, 64..1280 at
  1280) while every screen keeps the 1152 content column (x 264 at 1440) and
  the page title keeps its inner 24 px. The content scrollport starts at
  y 80 (was 104) and stays free of horizontal overflow. Deviation:
  style-guide §19 / `laptop-screens.md` drew the header inside the content
  area — overruled by the operator (2026-12-21).

Tests: `src/screens/Pair.test.ts` (Scan-sources states/words, track only on
the scanning row, both available sources, late rejection, paired-tile press),
`tests/device-routes-css.test.ts` (source track/fill, animation gated on
`[data-state="scanning"]`, exactly two animation declarations, no `__scan*`),
`src/components/LaptopShell.test.ts` (bleed prop + CSS, content inset,
shared footer bar, no second box rule set), `src/app-wide.test.ts` (bleed on
rideStart/freeRideStart, cleared on choose, Scan-sources states), 
`tests/ride-start-css.test.ts` + `tests/free-ride-start-css.test.ts` (no
negative margin, wide-screen negative-margin ban across `src/screens/*.css`),
`src/components/BottomBarThreeAction.test.ts` (shared bar fallback arms),
`e2e/pair.spec.ts` (Scan-sources animation + unavailable row + reduced
motion), `e2e/ride-start.spec.ts` (card inside the bleed scrollport, zero
inner overflow), `e2e/shell-chrome.spec.ts` (#262 header flush at 1280 and
1440 over home/history/settings/devices), `e2e/footer-bar.spec.ts` (#258
computed-style comparison footer vs ride bar + geometry at
1200/1280/1440/1920), `e2e/layout.spec.ts` (inner-overflow fixture),
`e2e/devices.spec.ts` (new footer geometry).

Screenshots (Chromium, before = `origin/main` fcff0af, after = this branch):
`pair-scanning` at 390 and 1440, `rideStart` 1440, `devices` 1440,
`workout` 1440, `history` 1440, `settings` 1280; attached to card
`t_fe1ed1b3` (the GitHub API has no image upload, so the PR body carries the
measured box values and the attachments live on the card).

## Findings B (UI) v0.1.12: table inline inset, accent table header, error Details (ISSUES 259 / 260 / 261)

Three operator findings from the v0.1.11 release feedback, one PR.

- **#259 — table cells keep a small inline inset** (`Devices.css`,
  `History.css/.ts`, `Summary.css/.ts`):
  - Devices: `__header-cell` / `__cell` carry `padding-inline: var(--space-1)`
    (4 px inner gutter), the first and last columns widen the outer edge to
    `var(--space-4)` (16 px). The `priority` column keeps its 16 px end inset
    (no `padding-inline-end: 0`) and is 84 px wide with no start gutter so
    `PRIORITY` / `CONTROL` (59 px measured) fit; measured widths at 1440:
    216 / 240 / 152 / 240 / 220 / 84 (1200: 216 / 208 / 152 / 208 / 220 / 84).
    The 4 px inner gutter keeps the detail-open 808 px table wrapping
    `HRM-Pro` / `Plus:123456` as before (the string needs 104.4 px; 8 px
    gutters left 97.3).
  - History wide: `thead th` and `.sb-screen-history__wide-cell` share
    `padding-inline: var(--space-4)` so header and row edges line up; the
    chevron cell keeps `0 var(--space-4)` (its column grew 28 → 36 px and the
    spacer shrank 30 → 22 px, table total stays 1152).
  - Summary interval table: `th, td` `padding-inline: var(--space-2)` (8 px
    both sides). The column shares moved to 26.5 / 15 / 18.5 / 16.5 / 12 /
    11.5 % so the 358 px phone table keeps every header and number intact
    beside the padding (Chromium-measured: TARGET 49 px, AVG W 42.4, `10:00`
    37.5, CAD 26.4, three-digit values 24.8); the block column absorbs the
    remainder and wraps long labels at spaces. Wide zone table already had
    the 16 px edge inset — unchanged.
- **#260 — table header band uses the existing accent pair** (`Devices.css`,
  `History.css`, `Summary.css`): the three wide header bands take
  `background-color: var(--color-accent-brand)` and
  `color: var(--color-accent-on-brand)`. Hover/focus rows keep the neutral
  `var(--color-bg-subtle)` fill and the selected row keeps its 1 px
  `accent.brand` outline, so all three states read differently. No new token,
  no colour literal (`--color-accent-brand` is the only accent token in the
  catalogue). **Recorded deviations:** style-guide §2 (`color.bg.subtle` =
  table band) and §19 ("sticky 40-high header on `color.bg.subtle`") and §14
  (accent.brand limited to primary action / focus ring / selection / gauge
  dot) are deliberately widened to the table header band on the operator's
  2026-12-21 request; the frozen L04/L08/L12 frames lose their neutral
  `#212936` header fill. **Finding #347 folds the rule in:** the band is now
  ONE shared sheet `ui/src/lib/tableBand.css` (`.sb-table-band`, the
  `wideActionBar.css` precedent) mounted by History (L12 thead), Devices (L08
  flex header row), the Summary wide zone table and the Summary interval
  table (L04/L11) — the fourth place, which had been left without the band;
  the screen sheets keep only their layout, and the one band value replaces
  the three diverging copies (letter-spacing 0.01 / 0.02 em, line-height
  1.2728 / 40 px). The interval table is ONE element in both compositions:
  `Summary.ts` toggles the class on its `thead` with `data-layout`, so the
  phone table keeps the neutral `color.text.secondary` caption header (the
  DSN-05 Blocks-sheet header, and on the phone `Done` is the one brand
  surface); the wide interval table also takes the 16 px outer inset of the
  wide tables (ISSUE-259). The style guide now records the band in §2, §14
  and §19.
- **#261 — error screen Details toggle** (`app.ts`, `app.css`,
  `copy/strings.ts`, `fixtures/transport.ts`): a native
  `<button type="button">` labelled `Details` (`Hide details` when open,
  `aria-expanded`, `aria-controls` → the block id) sits beside the
  EmptyState — never inside it — inside `.sb-app-shell__error-details`. The
  `<pre class="sb-app-shell__details-text">` is hidden until toggled,
  selectable (`user-select: text`), wraps anywhere and prints:
  `Error:` the full `ErrorDto.message` verbatim, `Retryable:` yes/no,
  `Action:` the command that failed (`capabilities`, `go`, `pause`,
  `resume`, `next_block`, `step_scale`, `finish_ride`, `session_state`,
  `start_free_ride`, `resume_unfinished_ride`, `start_fresh`,
  `notice_action`, `reopen_notice`, `set_free_target`, `set_gear`,
  `boot` for the boot-side failures), `Route:` the route at failure time,
  `Version:` `APP_VERSION`, `Time:` the ISO time captured in `#fail`.
  `#fail(token, error, action)` stores action, route and time once; `Retry`
  (boot) clears the open state. `ErrorDto` keeps `{ message, retryable }` —
  no wire change, golden fixtures and `ipc.generated.ts` untouched.
  `?fixture=error` rejects `capabilities` with
  `CAPABILITIES_ERROR = unsupported: characteristic not found` so the state
  is reachable in the harness.
  **Follow-ups (recorded, not in this PR):** `follow-up:` an optional
  `details: Option<String>` on `ErrorDto` for a backend technical chain (the
  block would print an extra `Detail:` line); `follow-up:` the wrapper copy
  still calls every `#fail` a bridge outage (`app.error.title`) — split the
  heading for device/command failures; `follow-up:` style-guide §2/§14/§19
  docs pass for the accent header band (closed by finding #347, which records
  the band in those sections).

Tests: `tests/devices-css.test.ts` (ISSUE-259 padding rules + no
`padding-inline-end: 0`, accent header + neutral hover), `tests/history-css.test.ts`
(wide cell insets, chevron inset, accent header), `tests/summary-screen-css.test.ts`
(interval padding, zone-table accent header), `tests/app-shell-css.test.ts`
(details toggle 44 px floor + selectable text block), `src/app.test.ts`
(error details DOM: toggle/aria, command failure fields, retry clears,
mounted beside the EmptyState), `src/fixtures/transport.test.ts` (error set
rejects capabilities), `src/screens/Summary.test.ts` (new column shares),
`e2e/devices.spec.ts` / `e2e/history.spec.ts` / `e2e/summary.spec.ts`
(`measureTableEdges` gate: first/last text edges ≥ 12 px inside the table,
header/row cell edges equal, header fill ≠ hover fill ≠ rest fill, selected
outline carries the header accent; new Devices widths), `e2e/error-details.spec.ts`
(six-width layout gate collapsed + expanded, text contents, `user-select`,
Enter/Space keyboard toggle, Retry clears), `e2e/layout.ts`
(`measureTableEdges` helper).

Screenshots (Chromium, before = `origin/main` a2391e7, after = this branch):
devices / history / summary wide zone table / summary phone interval table
at normal, hover and selected; error screen normal and with expanded details
at 1440 and 390; attached to card `t_7abda9a8`.

## Graph fixes — ISSUE-269 (colours), ISSUE-274 (lines/stale/one clock), ISSUE-275 (playhead markers)

- **One token source for the charts (ISSUE-269):** `series.power/hr/target/cadence/speed/aux`,
  `color.data.grid` and the zone fills `zone.z1.fill` … `zone.z7.fill` live in
  `docs/design-system/tokens.json` (generated to `tokens.generated.css`); `semantic.css`
  carries no chart colour and redefines none. `tokens.json` is maintained by hand while
  Penpot is offline (recorded in `scripts/export-tokens.py`'s sibling note, style-guide
  §12 rule 1). Series values are the 2026-12-21 palette (contrast ≥ 4.48:1 both themes).
  `scripts/check-tokens.py` (the live Penpot drift check) is expected red until Penpot is
  back — accepted departure, not wired into CI.
- **Series geometry (ISSUE-274):** `ui/src/ride/series.ts` (pure, no DOM/uPlot) builds the
  common x list (range bounds, plan block boundaries +1 ms, both channels' samples, stale
  endpoints, now), the solid columns (foreign x interpolated linearly — no `null` holes),
  the dashed 4-4 stale columns (straight connector for a 2–10 s gap, 10 s horizontal hold
  then end for longer gaps, open-tail hold on the plot clock, hard cut at a `Next` jump)
  and both axis ranges. `liveGraphScene` adds the two stale series after the solid ones,
  `spanGaps` stays unset.
- **One clock (ISSUE-274, backend):** `LiveSampleDto.planTMs` (Option<i64>) from the core.
  `RunningWorkout.plan_offsets` records `(start_ride_ms, plan_start − ride_start)` at every
  block change (`live::plan_time_of`); `next_block` adds the skipped remainder, a natural
  boundary keeps the offset, and a resume seeds the table from the restored block position
  (the table itself is not persisted — recorded limitation). `LiveSample`/`LiveSampleDto`
  golden files and `ipc.generated.ts` regenerated.
- **Playhead markers (ISSUE-275):** the live graph's power axis is explicit
  (`[0, max(1.25 × visible peak, 400) rounded to 50]`) and returned in
  `scene.axisRanges`; `syncPlayhead` drives two `.sb-ride-graph__marker` dots (8 px,
  series token fill, 2 px `surface` ring, hollow while the source is stale, hidden without
  a value or a line) from `markerPercent()`; the detail face carries none. Workout passes
  `powerW`/`heartRateBpm`/`powerStale`/`heartRateStale`.
- **Recorded departures:** frozen Penpot masters (LIVE-02 window, DSN-04 chart frames) draw
  neither stale dashes nor playhead dots; the §21 "a dropout is a gap" and "no dot" rules
  of 2026-12-06 are replaced by the operator decisions of 2026-12-21 (both quoted in the
  style guide). The §21 power-axis peak is the peak of the visible samples — the read DTO
  carries no interval peak.
- **Tests:** `src/ride/series.test.ts`, `src/ride/RideGraph.test.ts` (scene/marker tests,
  unchanged-poll DOM test), `tests/wide-ride-css.test.ts` (marker rules, chart tokens moved
  out of semantic.css), `crates/sb-app/tests/live_readout.rs` (Next skip offsets),
  `crates/sb-app/src/live.rs` (`plan_time_of`), `crates/sb-ipc/tests/live_readout_json.rs`
  (golden + field list), `e2e/live-fixes.spec.ts` (markers on the line, Next moves line and
  markers together), `e2e/free-ride.spec.ts` (markers on the free ride).

## Sync route, ipc surface and fixtures (UI-36, v0.4 implementation plan order 19)

The sync route of the v0.4 Connect plan exists from UI-36 (SYNC-07, SYNC-16,
PLT-19, NFR-63; `docs/planning/v0.4-implementation-plan.md` order 19), wired
through the shell, the IPC layer and the fixture harness — with a placeholder
screen until UI-37 … UI-41 fill the DSN-07 composition:

- `RouteName` (`src/screens/screen.ts`) gains `sync`. `ROUTE_TABLE` adds `sync`
  with no static back edge — the shell remembers the origin like settings,
  `freeRideStart` and `pair` (`#syncOrigin`, cleared on disconnect): entered
  from Settings the back returns to `settings`, a direct boot falls back to
  `home` — in the wide composition the same edge (home when no origin is
  known; the laptop's home is L01 Workouts). `WIDE_ROUTES` gains `sync`,
  `WIDE_NAV_BY_ROUTE` maps it to the `settings` rail item (the surface is
  reached from Settings), `WIDE_TITLE_KEYS` carries `screens.sync.title` =
  `Sync` (the 2026-12-12 extension of `docs/penpot/dsn-07-sync.md`:
  `title Sync`), and `sync` joins `WIDE_BACK_ROUTES` (a flow step with the
  ScreenHeader back chevron). There is no `sync` nav item — the route is
  reached from Settings (a later card's entry) and the harness `?route=sync`.
- `src/screens/Sync.ts` + `Sync.css` are the placeholder: compact/medium the
  contract `ScreenHeaderPhone` (`Sync`, back) over the screen's own body, wide
  only the body (the LaptopShell owns header and rail; the wide body caps at
  the 1152 content column and requests no second viewport height, the content
  slot is the scroll area). No copy, no read and no control until UI-37 —
  so the fixture shell boots the route with no console error.
- `src/ipc.ts` gains the nine sync wrappers with the command names and payload
  keys RC-10 / RC-11 fix: `syncSwitches()` → `sync_switches`,
  `setSyncSwitch(kind, enabled)` → `set_sync_switch { kind, enabled }`,
  `syncStatus()` → `sync_status`, `syncNow()` → `sync_now`,
  `setCredential(apiKey)` → `set_credential { apiKey }`, `syncAudit(rideId)`
  → `sync_audit { rideId }` (`null` for the whole log, an id for one ride —
  the `rideId` key is always sent, matching the `Option<String>` parameter of
  the shell), `repairRide(rideId)` → `repair_ride { rideId }`,
  `syncConflict(rideId)` → `sync_conflict { rideId }`,
  `resolveConflict(rideId, choice)` → `resolve_conflict { rideId, choice }`.
  `SyncSwitchKind` is the four RC-10 words; `ConflictChoice` the three RC-11
  choices (`keepLocal | keepRemoteMetadata | detach`). The generated answer
  types (`SyncSwitchesDto`, `SyncStatusDto`, `SyncAuditDto`,
  `SyncConflictDto`, `SyncCredentialDto`, `SyncQueueRowDto`,
  `SyncAuditEntryDto`, `SyncSwitchDto`, `ConflictFieldDto`,
  `SetCredentialDto`, `ResolveConflictDto`) are re-exported from `ipc.ts`.
  The key is input only: the only wrapper that carries it is `set_credential`
  and its answer (and every other sync answer) is a DTO whose credential
  record is `saved` / `lastFour` / `state`.
- Fixtures: `ui/tests/fixtures/sync-switches.json` (the RC-10 golden shape,
  four rows, `rideUpload` on so it agrees with the status fixture),
  `sync-status.json` (the RC-11 golden status: one queued `ride-7f3a` row,
  credential `saved` / `7f2a`, the same four switches, next attempt
  1797445320000), `sync-audit.json` (the golden audit: one automatic upload
  and one manual repair) and `sync-conflict.json` (the golden `remoteEdited`
  conflict: `name`, `Sweet Spot 60` vs `Sweet Spot`). None of them carries a
  key. `src/fixtures/transport.ts` answers the nine commands from those four
  fixtures (static — the harness does not advance state; the answers are
  `sync_switches`, `set_sync_switch`, `sync_status`, `sync_now`,
  `set_credential`, `sync_audit`, `repair_ride`, `sync_conflict`,
  `resolve_conflict`).

Recorded decisions / conflicts:

- **`sync_switches` has no shell command yet (BE-62 gap, follow-up):** RC-10
  fixes `sync_switches {}` → `SyncSwitchesDto`, but BE-62 only landed
  `sync_status`, `set_sync_switch`, `set_credential`, `sync_now`,
  `repair_ride`, `sync_audit`, `sync_conflict`, `resolve_conflict` and
  `disconnect` in `apps/laptop/src-tauri/src/commands.rs` (the switches are
  read through `sync_status.switches`). The wrapper is on the wire per the
  card; the shell command needs its own follow-up card before UI-37 calls it
  against the real bridge.
- **Q49 = a / Q50 = c / Q51 = a / Q42 = a** shape the cards that build the
  screen, not this placeholder: the one `Ride upload` switch row, the
  one-time `Upload the N earlier rides?` question, the keep-the-rows
  switch-off and the Disconnect semantics (the shell's `disconnect` command
  exists; its wrapper lands with UI-41).
- The frame's first header read `Intervals.icu`; the 2026-12-12 extension
  renamed it `Sync`, which is the title the catalogue carries. The plan names
  four fixtures only, and the nine command answers are derived from them
  instead of adding five more JSON files (the UI-32 precedent). No new tokens
  and no component-contract change — the token and component-coverage gates
  stay untouched.

Tests: `src/screens/Sync.test.ts` (compact/wide compositions, `wide`
reflection, skeleton, module lifecycle, no command of its own),
`tests/sync-screen-css.test.ts` (token/var contract, no `@media`, no fixed
page width, no font-size literal, `[hidden]`, header inset, 1152 wide
column), `src/app.test.ts` (twelve routes and back edges, `isRoute("sync")`,
fixture boot of the placeholder, Settings entry → sync → back to origin,
direct-boot fallback to home), `src/app-wide.test.ts` (WIDE_ROUTES, wide sync
inside the LaptopShell with the Settings rail item active and the back
chevron, wide → compact switch), `src/ipc.test.ts` (all nine payload shapes,
the five switch words and three choices, the declared answer types),
`src/fixtures/transport.test.ts` (derived command order, the four sync
fixture answers, no key in any answer or fixture file) and
`e2e/routes.spec.ts` + `e2e/smoke.spec.ts` (compact and wide sync, Settings
rail item active, back to home, six-width NFR-63 gate on the route).

## Sync screen — L10 Sync / 12 Sync (UI-37, v0.4 implementation plan order 20)

`ui/src/screens/Sync.ts` + `Sync.css` replace the UI-36 placeholder with the
DSN-07 surface for this slice (SYNC-07, SYNC-16, SYNC-02, SYNC-06; Q49 = a,
Q50 = c, Q51 = a). Built from the written record (`docs/penpot/dsn-07-sync.md`
2026-12-12 titles/headers, the 2026-12-15 five-row queue) since Penpot is out
of the infrastructure.

- **Header**: title `Sync`. Compact: the contract `ScreenHeaderPhone` with back
  and the `⟳` action slot (glyph = accessible name `Sync now`); wide: the
  LaptopShell header — `setHeader("Sync", <aggregate state line>)` and the
  `Sync now` text action via `setHeaderAction`. Both run `sync_now()` then
  re-read `sync_status()`.
- **State line / destination line**: the aggregate `1 conflict · 3 waiting`
  (or the state word when nothing waits) is the wide header subtitle and the
  phone body line; the destination line prints `Intervals.icu`, the state word
  with its 6 px tone dot and `synced HH:MM` from `lastSyncedAtEpochMs`.
- **Switches**: ONE row (`Ride upload`) — Q49 = a; the DTO, contract and store
  keep all four rows. It is the contract `ToggleRow` (`ui/src/components/`) with
  the non-contract switch control `ui/src/lib/switch.ts` (the card's
  "`cmp / toggle`-shaped switch — no master exists"; the contract `Switch`
  family stays pending in `scripts/component-coverage-baseline.json` with that
  reason). Switching off writes `set_sync_switch` and keeps the queued rows
  (Q51 = a).
- **Q50 = c prompt**: switching on calls `sync_earlier_count()` first; `0` →
  write the switch; `N > 0` → the one reusable question dialog
  `ui/src/lib/questionDialog.ts` (`<sb-question-dialog>`, DialogShell around
  DialogForm: title = the question, body = the consequence, primary/secondary
  answers, no close control, `cancel-name` for the scrim/Escape "no answer"
  exit) asks `Upload the N earlier rides?` with `Upload` / `Keep local`. The
  switch is written only after the answer; `Keep local` writes it on and
  queues nothing; `Upload` writes it on and calls
  `enqueue_earlier_rides("upload")`; Escape or a scrim tap leaves it off.
- **Queue**: `Queue` section label, one contract `QueueRow` per
  `SyncQueueRowDto` — label = `workoutName` (em dash on a free/plan-less ride),
  meta = `<date> · HTTP 429 · next attempt HH:MM · N attempts` (each part only
  when the DTO carries it),  nested contract `SyncStateChip` (the five D-V4-9
  words). Empty queue → the quiet `Nothing waiting to upload` line. The
  conflict row's sheet and its open action are UI-40's.
- **No `Disconnect`**: UI-41 owns the sheet (Q42 = a).
- **Loading / error**: contract `EmptyState`; Retry re-reads `sync_status()`.

New contract components (baseline entries removed): `SyncStateChip`,
`QueueRow`, `ToggleRow`. New non-contract modules under `ui/src/lib/`:
`switch.ts` (44 × 24 track in a 44 × 44 hit target), `questionDialog.ts`.
`lib/format.ts` gains `formatClockTime` (24-hour `HH:MM`, the operator
convention).

Shell seam for Q50 (this PR): BE-62's service comment names the earlier-rides
prompt as UI-37's and points at `earlier_ride_count` /
`enqueue_earlier_rides`, but exposed no command. This PR adds the two thin
commands `sync_earlier_count` (→ `u32`) and `enqueue_earlier_rides { answer }`
(→ `SyncStatusDto`) in `apps/laptop/src-tauri/src/{service,commands}.rs` and
`main.rs`, covered by a default-build test in `tests/sync_run_service.rs`
(`check-command-registry.py`: 61 commands).

Recorded decisions / conflicts:

- **Four switch rows vs Q49 = a**: the card's acceptance text and the
  2026-12-04/12-12 masters draw four rows; Q49 = a (2026-12-22, binding)
  shows `Ride upload` only. One row is rendered; the DTO still carries four.
- **`synced 4 min ago` vs `synced HH:MM`**: the masters print a relative age;
  the DTO carries only `lastSyncedAtEpochMs` and no clock, so the screen prints
  the 24-hour clock time (`synced 15:10`).
- **Header action**: the phone ⟳ slot and the wide `Sync now` text action are
  one action name (`syncNow`); the wide header is the LaptopShell's (the
  DSN's 200 × 40 body `Sync now` is not drawn separately).
- **`Disconnect`** is not drawn (UI-41, Q42 = a).

Tests: `src/screens/Sync.test.ts` (compact content, one switch row, queue
rows / chips / metas, empty queue, `sync_now` + re-read, switch off, switch on
with 0 / N earlier rides, Upload / Keep local / Escape / scrim, action errors,
loading / error + Retry, wide header writers, late answers and input guards),
`src/components/SyncStateChip.test.ts`, `QueueRow.test.ts`,
`ToggleRow.test.ts`, `src/lib/switch.test.ts`,
`src/lib/questionDialog.test.ts`, `src/lib/format.test.ts` (`formatClockTime`),
`tests/sync-screen-css.test.ts`, `e2e/sync.spec.ts` (compact 390 + wide 1440,
layout gate) and the updated `e2e/routes.spec.ts` sync test.

## Credential surface — key entry and the rejected state (UI-38, v0.4 implementation plan order 21)

`ui/src/lib/credentialDialog.ts` + `credentialDialog.css` (non-contract
composition, the question dialog's pattern: contract `DialogShell` around the
contract `DialogForm`, one content region in its body slot) and the credential
line on `ui/src/screens/Sync.ts` + `Sync.css` implement the credential surface
inside the Sync screen (SYNC-09, Q41 = a, `DSN-07 · Credential rejected`).

- **Trigger line** (under the destination, before the switch row): `API key`
  + the credential record's value — `•••• 7f2a` (saved, from `lastFour`),
  `No key saved` (`none`), or `HTTP 401 · Paused · •••• 7f2a` (rejected, in
  the danger tone) — and one native text action (`Save key` / `Replace key`,
  44 px target floor) that opens the surface. It emits the `syncCredential`
  action; the screen answers it.
- **Empty state** (`state: none`, or `entry` after `Replace key`): `No key
  saved` (none only), the purpose line, ONE masked `<input type="password">`
  field (`autocomplete="off"`, aria-label `API key`) and the primary
  `Save key`. `Save key` reads the key through the dialog's `keyValue`, clears
  the field at once and calls `set_credential { apiKey }`; the answer's
  `SyncStatusDto` re-renders `•••• <lastFour>` on the dialog and the line.
  Enter in the field presses `Save key`.
- **Saved state** (`state: saved`): `•••• 7f2a`, the purpose line, `Replace
  key` (primary, turns the surface into the entry form) and `Turn sync off`
  (secondary).
- **Rejected state** (`state: rejected` — `DSN-07 · Credential rejected`):
  `HTTP 401` (danger tone) · `Paused`, `•••• 7f2a`, the consequence line and
  `Replace key` / `Turn sync off`.
- **`Turn sync off`** calls `set_sync_switch("rideUpload", false)` (via the
  screen's existing switch write), closes the surface and re-reads
  `sync_status()`; Q51 = a keeps the queued rows.
- **Keystore unavailable** (Q41 = a): the DTO carries no keystore flag, so the
  refusal comes from the core — `set_credential` answers the non-retryable
  `secret store unavailable`. The screen maps that to the catalogue line (`This
  key cannot be saved here: no system keystore is available…`), keeps `none`
  and the entry form, and the still-present `Save key` is the retry. Any other
  refusal (e.g. `the API key is too short…`) is printed as the core worded it.
- **The key never lingers**: no event detail carries it, no `console` call
  prints it, `clearKey()` empties the field before the call, and the fixture
  record holds only `saved` / `lastFour` / `state`.
- Close control, scrim tap and Escape emit `credentialClose` and detach the
  surface without a command.

Fixtures: `ui/tests/fixtures/sync-status-rejected.json` and the
`?fixture=sync-rejected` set (`sync_status` / `sync_now` / `enqueue_earlier_rides`
/ `repair_ride` / `resolve_conflict` answer the rejected status; `set_credential`
answers the saved default so the replace-key flow lands on `•••• 7f2a`).

Recorded decisions / conflicts:

- **No drawn credential entry on `12 Sync` / `L10 Sync`**: the trigger line is
  added under the destination line; the `DSN-07 · Credential rejected` frame is
  honoured as the dialog's rejected state.
- **`HTTP 401` comes from the catalogue**: `SyncCredentialDto` carries `saved`
  / `lastFour` / `state` only — no HTTP status — so the rejected state prints
  the master's `HTTP 401` (SYNC-06's permanent auth stop).
- **`Turn sync off` acts directly**: the master's `dialog / Turn sync off —
  phone` confirm is not drawn; the card says the action calls
  `set_sync_switch("rideUpload", false)`.
- **The dialog lifts its own two actions to the 44 px floor** (NFR-63): the
  contract button is 40 px at the wide analysis density.
- **No new token, no component-contract change**; the token and
  component-coverage gates stay untouched.

Tests: `src/lib/credentialDialog.test.ts` (the three states, props/attributes,
the single masked field, `keyValue`/`clearKey`, refusal, saving, close paths
and Escape), `src/screens/Sync.test.ts` (credential helpers, the trigger line,
empty → save → `•••• <lastFour>`, no console/DOM key leak, empty field, the
keystore refusal + retry, the core's own refusal, rejected state, `Replace key`
from rejected, `Turn sync off` + kept queue, close paths, double-press and
busy guards, stray actions, late answers, wide composition),
`tests/credential-dialog-css.test.ts` (token/var contract, `[hidden]`, field
and trigger geometry), `src/fixtures/transport.test.ts` (`sync-rejected` set,
no key material in the fixtures) and `e2e/sync.spec.ts` (compact saved +
replace, compact rejected, wide rejected, layout gate).

## Audit log and the ride's sync state on History and the ride detail (UI-39, v0.4 implementation plan order 22)

Order 22 implements SYNC-07's audit log and the per-ride sync state on the
written record (`docs/penpot/dsn-07-sync.md`, the 2026-12-15 responsive.md
`DSN-07 · Audit log — laptop` measure, `docs/requirements.md` SYNC-01 /
SYNC-05 / SYNC-07):

- **The audit log route (`audit`)** — `ui/src/screens/AuditLog.ts` +
  `AuditLog.css` (`<sb-screen-audit-log>`, `mount/update/unmount`):
  - **wide** (inside the LaptopShell, its back chevron returns to the route it
    was entered from and its header reads `Sync`): the `Audit log` section
    heading with the right-aligned count (`<N> entries` from `SyncAuditDto.totalCount`),
    the five-column table `TIME / DESTINATION / CATEGORY / EVENT / RESULT`
    over the frame's 1152 column plan (128/178/218/508/120 px shares; 48 px
    rows, 40 px header band, 1 px rules, the 38 px gap before RESULT) and
    `Export log` (contract `ButtonSecondary`, 200 px, 44 px floor) at the
    bottom right;
  - **compact**: the contract `ScreenHeaderPhone` `Audit log` with the back
    control and a stacked row per entry carrying the same five fields;
  - every row prints the time (`HH:MM`), the destination (`Intervals.icu`),
    the category, the event with `HTTP <status>` and the redacted error text
    when the DTO has them, the result (outcome word) and the actor word —
    `manual` is drawn distinctly (brand toned badge, `data-actor="manual"`).
    The core's category/event/outcome words map through the catalogue with
    an as-is fallback; no credential can appear in a row (the DTO carries
    none, `D-V4-12`);
  - **40 entries per page** with the load-more control (`N more entries`,
    44 px target floor), `scroll to load` in the card's words;
  - **`Export log`**: `sync_audit_preview { rideId }` supplies the core's
    suggested file name (`YYYY-MM-DD_HHMM_sync-audit-log.txt`), the existing
    `pick_export_destination { suggestedFileName }` is the native save dialog
    (a cancelled dialog writes nothing and is not an error) and the new
    `export_sync_audit { rideId, destinationPath }` writes the plain text.
    The written state names file, size, rows and the full path; a failure
    prints the core's line with `Retry`;
  - **empty / loading / error**: the contract `EmptyState` for the reads (one
    failing read — `sync_audit` or `sync_audit_preview` — is the screen error
    state with `Retry`); an empty log reads `Nothing recorded yet…` (whole
    log) or `No entries for this ride yet` (per-ride) and offers no export.
- **Entry points**: the laptop Sync screen's `Audit log ›` text link
  (`audit-link`, UI-39: hidden on the phone, whose column has no audit entry)
  reads the whole log (`sync_audit { rideId: null }`); the ride detail /
  historical summary's upload facts row carries `Audit log ›` with the ride id
  (`sync_audit { rideId }`) and a per-ride export names the ride in the export
  header. The route is in `WIDE_ROUTES` (LaptopShell, Settings rail item lit),
  `WIDE_NAV_BY_ROUTE`, `WIDE_TITLE_KEYS`, `WIDE_BACK_ROUTES` and
  `SCREENS`; `ROUTE_TABLE.audit.back` is `null` with the `#auditOrigin`
  origin rule (the route it was entered from, `sync` when unknown).
- **`L12 History` SYNC column**: the five ride words of
  `HistoryRideDto.syncState` (`localOnly`, `pending`, `synced`, `conflict`,
  `failed`) map through `screens.history.sync.*`; the 8 px / 6 px dot takes the
  sync-state chip's tones (`local only` neutral, `pending` info blue,
  `synced` success, `conflict` warning, `failed` danger — style-guide §9).
  The row action sheet still keeps `Delete…` only and no row carries an export.
- **`L11 Ride details` / historical summary**: `SummaryDto.uploads` renders
  one row per destination (`uploads`: `Intervals.icu`, `remote 8f3c2a1` or
  `not uploaded yet`, the upload time `2 Dec · 08:12` and the per-ride
  `Audit log ›` link) under the destination state line (`dto.sync`); the sync
  block attaches when either list is non-empty. The compact and wide layouts
  share the block.
- **Backend surface added with the card** (the card names the plain-text
  writer and the save dialog; the commands did not exist yet):
  - `crates/sb-adapter-export/src/sync_audit.rs` — the plain-text writer in the
    connection-log writer's shape (`# statsbiker sync audit log v1` header,
    optional `# ride <id>`, `# entries N`, one escaped tab-separated line per
    row: at_ms, destination, category, event, outcome, http status, actor,
    error text);
  - `crates/sb-app/src/sync_audit_export.rs` — the core's suggested name
    (`YYYY-MM-DD_HHMM_sync-audit-log.txt` from the caller's `ExportStamp`) and
    the export read (`read_sync_audit_for_export`);
  - `sb-ipc` types `SyncAuditPreviewDto` and `SyncAuditExportDto` (golden JSON
    in `tests/golden/sync_audit_{preview,preview_empty,export}_dto.json`,
    `tests/sync_audit_export_json.rs`, `ts.rs` + `tests/ts_export.rs` +
    regenerated `ui/src/ipc.generated.ts`);
  - shell methods `sync_audit_preview` / `export_sync_audit_to`, Tauri commands
    `sync_audit_preview` and `export_sync_audit` in `commands.rs` + `main.rs`
    (`check-command-registry.py` green), service test in
    `apps/laptop/src-tauri/tests/sync_run_service.rs`;
  - `ui/src/ipc.ts` wrappers `syncAuditPreview` / `exportSyncAudit`, fixture
    transport entries and the `synced` fixture set (`sync-audit-full.json`,
    `sync-audit-preview-full.json`, `history-synced.json`,
    `ride-detail-synced.json`) plus the default `sync-audit-preview.json`.
- **Shared words**: `destinationLabel` / `stateWordLabel` moved to
  `ui/src/lib/syncWords.ts` (re-exported by `Sync.ts`) so the Sync screen, the
  audit view and the summary's upload facts print the same words.

Recorded conflicts / decisions:

- **Wide header title `Sync`**, the `Audit log` section heading + count in the content
  column (the frame's `overline-log` / `count`), since the frame is a view of
  the sync surface; the Sync screen's link is the laptop entry only (DSN-07:
  the phone column has no audit log entry).
- **`412 entries over 7 days` is printed as `412 entries`**: the RC-11
  `SyncAuditDto` carries `totalCount` only — no window length and no cap
  field (the frame's 500-entry hint is not on the canvas). The 7-day span and
  the cap hint would need a DTO field (follow-up).
- **The load-more control pages in DTO order** (append order, oldest first,
  as the frame lists its rows): 40 rows at a time, `N more entries` button —
  the DSN-09 wording shape (`N earlier entries — scroll to load`) is replaced
  because the DTO returns the log oldest-first.
- **`sync_audit_preview` / `export_sync_audit` are new commands** (like RC-09's
  `connection_log_preview` / `export_connection_log`): the UI may neither pick
  a path nor build a date (ADR-0006, D-V4-16).
- **The export has no format choice**: one plain-text `Export log` (the card
  names a plain-text writer only; no JSON variant is drawn).
- **Per-ride audit entry**: the card names `auditRead(rideId)` for the
  per-ride list; it is the `Audit log ›` link on each upload row of the ride
  details / summary (the DSN-07 conflict frame's per-ride log is UI-40's).
- **The summary's upload facts live in the existing sync block** (under the
  destination state line) rather than a new block: WKT-23 says the summary
  carries the sync state per destination, and the wide side column already
  holds it.

Tests: `src/screens/AuditLog.test.ts` (the text helpers, compact + wide rows
with all five fields and the distinct manual actor, the 40-entry page and the
load-more control, the empty states, the error state + Retry, loading + late
answers, the export dialog/write/cancel/failure + Retry, the setter and
unmount paths), `tests/audit-log-css.test.ts` (token/var contract, no media
query or physical width, `[hidden]`, the wide frame table and the 44 px
controls), `src/screens/History.test.ts` (the five sync words per row),
`src/screens/Summary.test.ts` (the upload facts, the `not uploaded yet` case,
the audit link's routed action, the wide side column),
`src/screens/Sync.test.ts` (the laptop-only `Audit log ›` link),
`src/app.test.ts` + `src/app-wide.test.ts` (the route, the origin back edges,
the per-ride context, the Settings rail item),
`src/fixtures/transport.test.ts` (the two new wrappers and the `synced` set;
the fixture carries no key material), `e2e/audit.spec.ts` (compact + wide audit
view, the 44 px Export log and the written state, the five History words, the
ride details' upload facts → per-ride audit) and the new `audit` route in
`e2e/smoke.spec.ts` (six-width NFR-63 gate).

## Conflict sheet and upload-failed retry-and-repair sheet (UI-40, v0.4 implementation plan order 23)

`ui/src/lib/conflictSheet.ts` + `conflictSheet.css` and
`ui/src/lib/uploadFailedSheet.ts` + `uploadFailedSheet.css` (non-contract
compositions, the question / credential dialog pattern: contract `DialogShell`
around the contract `DialogForm`, content in its body slot) and their wiring
on `ui/src/screens/Sync.ts` implement the two DSN-07 sheets (SYNC-05, SYNC-06,
SYNC-08).

- **Entry rows.** A `conflict` queue row carries `action: openConflict`; a
  `failed` row `action: openFailed` (the contract `QueueRow` turns into a
  button, role `button` / tabindex 0). Both rows' meta ends in `open ›`
  (DSN-07 2026-12-15). Every other state stays an inert row.
- **Conflict sheet** (`DSN-07 · Conflict — phone`, wide as the same dialog):
  the row's ride id reads `sync_conflict { rideId }` first (the sheet attaches
  only on a record; a refusal lands on the screen's action-error line) and
  then renders: the reason line (`The copy at Intervals.icu was edited` /
  `The ride at Intervals.icu is missing`), every differing `fields` row
  (`FIELD` / `ON THIS DEVICE` / `AT INTERVALS.ICU` — `field`, `localValue`,
  `remoteValue` verbatim), the audit-log consequence line (`The choice is
  written to the audit log.`) and the choices `Keep local` (primary dialog
  action), `Keep remote` (secondary) and `Detach` (a quiet full-width 44 px
  text action in the body slot). Each sends `resolve_conflict { rideId, choice }`
  with the contract literal `keepLocal` / `keepRemoteMetadata` / `detach`; the
  sheet closes on the core's answer and the answered status re-renders the
  screen; a refusal stays in the sheet as its failure line. `remoteMissing`
  prints the reason plus the note that only a repair uploads the ride again
  and shows the empty-fields line (the three choices stay available — the
  card lists them on the sheet). Close control, scrim tap and Escape emit
  `conflictClose` and write nothing.
- **Upload-failed sheet** (`DSN-07 · Upload failed — retry and repair —
  phone`): opens from the `failed` row with no extra read. The body line is
  `HTTP 429 · next attempt HH:MM (in 2 h)` from the row's `httpStatus`,
  `nextAttemptAtEpochMs` and the clock (a permanent failure with no scheduled
  attempt reads `no automatic attempt`); the body slot carries `Attempts 4`
  (the row's `attempts`) and `3 rides waiting` (the status's `queuedCount`),
  the repair footnote (`Repair re-uploads the ride from the local copy and
  resets the backoff.`) and the refusal line. `Retry now` (primary) calls
  `sync_now`; `Repair` (secondary) calls `repair_ride { rideId }`; both close
  on the answered status and re-render it. No progress bar, no percentage, no
  job type. Close control, scrim tap and Escape emit `failedClose` and write
  nothing.
- **Fixture set** `?fixture=sync-sheets` (`ui/tests/fixtures/sync-status-sheets.json`):
  a `conflict` row `ride-7f3a` (whose `sync_conflict` answer is the golden
  `sync-conflict.json`) and a `failed` row `ride-9c2b` (HTTP 429, 4 attempts,
  `queuedCount: 3`); the static `sync_now` / `repair_ride` / `resolve_conflict`
  answers return the status, so a sheet closes on its action.

Recorded decisions / conflicts:

- **The conflict sheet's three choices**: the card names `Keep local` /
  `Keep remote` (metadata) / `Detach`; the DSN-07 frame draws `Keep local` +
  `Keep remote` in the two-action row and `Detach` as the quiet text action
  (`action-detach`, wired to a `dialog / Detach` confirm). The card wins for
  the choice count, so `Detach` sits as a 44 px full-width text action above
  the row and calls `resolve_conflict` directly — no second confirm dialog.
- **Field names print verbatim**: `ConflictFieldDto.field` is the core's word
  (`name`, `startTime`, …); no field-name mapping catalogue exists, so the
  sheet prints it as the DTO carries it (the master's `FTP` sample has no DTO
  bearer).
- **`remoteMissing` keeps the three choices**: the DTO doc says only a repair
  re-uploads such a ride; the sheet states that in its note. The core's
  `resolve_conflict` accepts every literal for an open conflict.
- **`in <wait>` is computed in the UI**: D-V4-16 says the core computes the
  waits, but `SyncQueueRowDto` carries only `nextAttemptAtEpochMs` (no
  remaining-wait field), so `remainingWaitText` derives `2 h` / `15 min` /
  `30 s` from that instant and `Date.now()`. A core-supplied wait field would
  remove the subtraction.
- **`Attempts 4`, not `Attempts 4 of 5`**: the master prints `of 5` from the
  5-step `RETRY_LADDER`; the DTO carries `attempts` only, so the sheet prints
  the count without the cap.
- **Button order**: `DialogForm` renders secondary left, primary right, so
  `Repair` sits left of `Retry now` (the frame draws `Retry now` at x 32 and
  `Repair` at x 199); the two-action row and the emphasis are the contract's.
- **`HTTP <status>` is the row's `httpStatus`** (unlike UI-38's rejected
  credential, which prints the master's `HTTP 401` because its DTO carries no
  status); a row without a status drops the part and prints the attempt line.
- **No History entry for the sheets in this card**: DSN-07 decision 2 names
  the ride row in history as a second entry; UI-39 kept `Delete…` only on the
  History row action sheet, and UI-40's card scopes the two sheets to the Sync
  screen. `follow-up:` a History conflict/failed row opening the same sheets.
- **Both sheets lift their own actions to the 44 px floor** (NFR-63): the
  contract button is 40 px at the wide analysis density. No new token, no
  component-contract change; the component-coverage baseline is untouched.

Tests: `src/lib/conflictSheet.test.ts` (helpers, composition, every field
row, remoteMissing, busy / failure / clear, the three choice actions, detach
while busy, close / scrim / Escape), `src/lib/uploadFailedSheet.test.ts`
(wait formatting, status line variants, attempts / queued text, composition,
no progress / percentage, blank defaults, busy / failure / clear, actions and
close paths), `src/screens/SyncSheets.test.ts` (actionable rows, row meta,
`sync_conflict` read, the three `resolve_conflict` literals, refusal and late
answers, `sync_now` / `repair_ride { rideId }`, double press, close paths,
wide composition, sheet exclusivity), `tests/sync-sheets-css.test.ts` (token
contract, `[hidden]`, focus ring, 44 px floor, no progress style),
`src/fixtures/transport.test.ts` (`sync-sheets` set) and
`e2e/sync-sheets.spec.ts` (compact + wide both sheets, 44 px controls, layout
gate).

## Disconnect sheet — queue counts and the fate of the data (UI-41, v0.4 implementation plan order 24)

`ui/src/lib/disconnectSheet.ts` + `disconnectSheet.css` (non-contract
composition, the sheets' pattern: contract `DialogShell` around the contract
`DialogForm`, content in its body slot), the `disconnect()` wrapper in
`ui/src/ipc.ts` (`disconnect {}` → `SyncStatusDto`, BE-62) and the entry
button on `ui/src/screens/Sync.ts` implement SYNC-16's `Disconnect`
(Q42 = a).

- **Entry button** (`DSN-07 12 Sync` / `L10 Sync` `action-disconnect`): a
  native `<button class="sb-screen-sync__disconnect">` in a footer pinned to
  the bottom of the body's content column — full column width at 56 px on the
  phone, a 200 px block on the 44 px floor at the wide right edge. Its label
  carries the queue count from `SyncStatusDto.queuedCount`:
  `Disconnect · 2 rides unsynced` (singular `1 ride unsynced`), plain
  `Disconnect` when nothing waits (DSN-07 decision 5 — the sheet is never the
  first warning). Destructive emphasis tokens (`--action-destructive-*`);
  disabled while `disconnect` runs.
- **The sheet** (`DSN-07 · Disconnect — queue — phone`, wide as the same
  dialog): opens with no extra read. The body line is the count-driven
  fate-of-the-data copy (`2 rides are not uploaded yet. They stay on this
  device as local only and upload when the queue runs again. Nothing is
  deleted.`; singular `1 ride is not uploaded yet. It stays …`; nothing
  waiting `Nothing is waiting to upload. Every ride stays on this device as
  local only. Nothing is deleted.`). The three fact rows of the master print
  the two counts from `sync_status` and the queue's retry rule: `Rides still
  pending` ← `queuedCount`, `In conflict` ← `conflictCount`, `Retry pending
  automatically` → `on`. The footnote names the reconnect rule
  (`Reconnecting needs the API key again; queued rides upload when ride
  upload is back on.`). `Keep connected` (primary, brand) emits
  `disconnectKeepConnected`; the close control, a scrim tap and Escape emit
  `disconnectClose` — nothing is sent or written. `Disconnect` (secondary,
  toned danger by the sheet's stylesheet) emits `disconnectConfirm`; the
  screen calls `disconnect()` exactly once (double-press guard), closes the
  sheet on the core's answer and renders the answered status — the credential
  line reads `No key saved`, the `Ride upload` switch is off, the queue rows
  stay (Q42 = a: the key is deleted, the switches are off, the queue and
  every ride stay). A refusal stays in the open sheet as its failure line; a
  late answer is dropped after unmount.
- **Fixture transport** answers `disconnect` from the set's own status
  (`disconnectedStatusAnswer`: credential `none`, all four switches off,
  queue rows and counts kept) — `?route=sync&fixture=sync-sheets` shows the
  cleared credential and the kept queue behind the closed sheet.

Recorded decisions / conflicts:

- **One sheet, no second confirm**: the master draws a second confirm
  (`dialog / Disconnect sync — phone`, danger primary, `Cancel`); the card
  makes the sheet's own `Disconnect` the confirm that calls the command (the
  UI-40 Detach precedent). The sheet carries that confirm dialog's title
  `Disconnect Intervals.icu?`.
- **The second count is `conflictCount`, not `3 queued workouts`**: the
  DSN-07 frame's counts (`2 rides still pending`, `3 queued workouts`) come
  from its frozen four-row backdrop (workout download / library rows); in
  this slice `SyncStatusDto` carries `queuedCount` (the core's queue rows) and
  `conflictCount` only (one destination, ride uploads only, D-V4-2). The
  sheet prints those two.
- **`Retry pending automatically` reads `on`**: the master's third row; it
  states the queue's retry rule (SYNC-02: the queue retries by itself, no
  manual action). After a disconnect the attempts stop until ride upload is
  on again and the key is saved — the footnote states that half.
- **Button order**: `DialogForm` renders secondary left, primary right, so
  `Disconnect` sits left of `Keep connected` (the frame draws `Keep
  connected` at x 32 and `Disconnect` at x 199). The two-action row, the close
  control and the emphasis are the contract's; `Disconnect` is the secondary
  slot recoloured to `color.status.danger` from the sheet's stylesheet (the
  End-workout precedent), no new token and no component-contract change.
- **UI-37's "no Disconnect control" assertions are updated**: UI-37's card
  scoped the sheet out of its own DOM; `Sync.test.ts` and `e2e/sync.spec.ts`
  now assert the `Disconnect · N rides unsynced` button instead.
- **`disconnect` joins the ipc surface**: the plan's "no `disconnect` command
  in the contract (Q42 open)" was written while Q42 was open; BE-62 shipped
  the `disconnect {}` command (answers `SyncStatusDto`), and this card adds
  its `ipc.ts` wrapper and fixture answer.
- **No `Disconnect` entry on the History row**: DSN-07 decision 5 only asks
  the sync screen's queue surface for it; the credential acts stay on the
  Sync screen.

Tests: `src/lib/disconnectSheet.test.ts` (count normaliser, the three body
shapes, composition / rows / footnote, zero counts, busy / failure / clear,
keepConnected / confirm / close / scrim / Escape),
`src/screens/SyncDisconnect.test.ts` (button label, the sheet's two counts,
keepConnected sends nothing, the single `disconnect` call and the cleared
status with the queue kept, refusal stays, double-press guard, late answers
after unmount, no-status and closed guards, wide composition, loading / error
footer), `src/screens/Sync.test.ts` (label helper + button in the compact
composition), `tests/sync-sheets-css.test.ts` (`disconnectSheet.css` token
contract, hairline rules, danger secondary, 44 px floor),
`tests/sync-screen-css.test.ts` (the footer and destructive button),
`src/fixtures/transport.test.ts` (`disconnect` in the wrapped-command list and
in every sync set) and `e2e/sync-disconnect.spec.ts` (compact + wide, layout
gate, the cleared status behind the closed sheet).

## Free ride: the gear stepper carries no label line (ISSUE-349)

Operator report after the v0.1.15 build: *„Zudem re-designe bitte die
Resistance-Auswahl, sodass sie nicht höher als die Watt-Anzahl ist. Es ist
eigentlich klar, dass hier Resistance eingestellt wird."* The shared
`<sb-stepper>` in the compact band and in the wide footer lost its `RESISTANCE`
overline: the label box and the 4 px gap (18 px) are gone, so the gear stepper
is the same **190 × 44 px** box as the ERG watt stepper and the compact band
keeps its **56 px** in both modes (wide: the same footer slot, the stepper at
the same `y`; phone: stepper `y` 701 and band `y` 689 in SIM and in ERG alike).
The unit `/ 9` stays inline in the 86 px value slot, the control group
`− | value | +` and the empty bounds line are unchanged.

| Piece | Change |
|---|---|
| `components/Stepper.ts` | New non-visual prop `name` (attribute `name`, default `""`): the accessible subject of the two controls. `controlName()` reads `name`, else the label, else the bare verb (`Decrease` / `Increase`). No markup, no CSS, no master change — the contract `cmp / stepper` still describes the labelled master and `docs/design-system/component-contract.*` is untouched (the prop has no visual layer). |
| `screens/Workout.ts` | The SIM gear branch passes `label: ""` and `name: t("screens.workout.metric.resistance")`; the ERG manual-watt branch passes `label: ""` and `name: t("screens.workout.metric.power")` — the same element switches modes, so the subject moves with it (`Increase RESISTANCE` in SIM, `Increase POWER` in ERG, never a stale `RESISTANCE` on the watt target). Both ride kinds use this branch: a planned ride in SIM carries the same label-less gear stepper (WKT-26, #346). |
| Strings | Unchanged. `screens.workout.metric.resistance` stays — the compact `RESISTANCE` stat cell still prints it (operator decision Q1 with #348). |
| Doku | `docs/requirements.md` (fourth revision, `WKT-26`, §8.8), `docs/penpot/coverage-matrix.md` (design records `07`, `L05`, `WKT-26` — no Penpot call), `docs/openproject/work-packages.csv` regenerated. |

Tests: `src/components/Stepper.test.ts` (`name` sets the accessible names while
the label stays hidden, the label loses to `name`, clearing removes the
attribute, the attribute form writes the prop, an unlabelled stepper without a
name falls back to the bare verb), `src/screens/Workout.test.ts` (free ride SIM
compact and wide, ERG → SIM round trip, planned ride SIM compact and wide:
`label === ""`, `name`, hidden label line, `/ 9`, `Increase RESISTANCE` /
`Increase POWER`), `src/app-live.test.ts` (the shell's gear stepper: label line
hidden, `name`, unit), `e2e/free-ride.spec.ts` (wide and phone bounding boxes —
190 × 44 in SIM and ERG, same `y`, band 56 px; the six NFR-63 widths in SIM and
ERG). Screenshots: `docs/penpot/exports/issue-349-freeride-{wide,phone}-{sim,erg}-*.png`.

## Settings — Backup & restore row and dialog (UI-42 / issue 677, v0.4 plan order 34, Feature-Creep-geschnitten)

The operator's Feature-Creep decision of 2026-12-24 trimmed card UI-42 to the
Export/Import entry points on the shipped Settings, and issue 677 made the
entry read like the other Settings options: **`Backup & restore` is the
second `pref-row-phone` (358×48) / `pref-row-wide` (1152×56) row of
`PRIVACY & DATA`** under `Retention`, with its value column hidden (no DTO
holds a backup status or last-backup fact) and opening one **`Backup &
restore` dialog** (`DialogShell` + `DialogForm`, the Retention dialog's
pattern: 358 wide @390 / 406 wide @1440, 18/600/24 title, 13/400/18 caption,
13/600 action labels). The dialog holds the DATA-10 sentence once as its
caption (`A replica is not a backup: a deletion replicates.`), `Back up now`
as the one **primary** beside `Close` (secondary) in the action row, and
`Restore…` + `Restore starter workouts` as two full-width secondary rows in
the body column. `Back up now` / `Restore…` close the dialog and mount
`<sb-backup-flow mode="backup|restore">` (UI-44, the export flow's pattern);
`Restore starter workouts` calls BE-74 in place and shows the `added` /
`kept` counts (`2 added · 3 kept`) or its one-line error inside the dialog.
The hub keeps **five `sb-settings-card`s** (ATHLETE only) and **nine pref
rows**; the old `Backup & restore` card and its three-button `bodySlot`
composition are gone. The retention entry on `Privacy & data` is unchanged.

**Recorded deviation (S2):** the wired Settings is the v0.1.6 card grid +
dialogs, not the `09 Settings` / `L07 Settings` list of the Penpot masters;
the row and its dialog live in that composition. **Cut and deliberately NOT
built:** the `OUTBOUND` section and four destination switches (the one `Ride
upload` switch lives on the Sync screen, Q49 = a), any second Sync entry (the
Sync card is the one entry, `openSync`), storage facts, and every
schema/version row (UI-43 is dropped; PLT-09's rollback is
`docs/architecture/migrations.md` + the `rollback_schema` command). No switch
command and no further IPC type is added. No file under
`ui/src/components/` changed for issue 677 and no new token was added.

**Contract for UI-44:** the screen appends one
`<sb-backup-flow mode="backup|restore">` element (`sb-screen-settings__backup-flow`)
on the host when `Back up now` or `Restore…` is pressed inside the dialog
(the dialog closes first; one overlay at a time), replaces it on a second
press and removes it when the flow emits `sb-action { name: "backupFlowClose" }`
(`BACKUP_FLOW_TAG` / `BACKUP_FLOW_CLOSE_ACTION` exported from
`src/screens/Settings.ts`); the flow itself owns its dialog/sheet, its reads
and its close. Closing the flow focuses the `Backup & restore` row; a
wide/compact layout switch re-attaches the mounted element.

**BE-74 had no command yet:** `restore_starter_workouts {}` was added to the
shell (`Shell::restore_starter_workouts`, `commands.rs` + `main.rs`), the wire
`StarterRestoreDto { added, kept }` to `sb-ipc` (+ `starter_restore_dto`,
`ui/src/ipc.generated.ts` regenerated), the `ipc.ts` wrapper
`restoreStarterWorkouts()` and the `restore-starter-workouts.json` fixture
(`2 added · 3 kept` in the default set). The shell refreshes the template
library and the §8.6 pre-selection after a restore while the host is not
running.

| Piece | Change |
|---|---|
| `src/screens/Settings.ts` | the `openBackup` row action and the `backup` dialog state (`openBackupDialog`, `openBackupFromDialog`, `renderBackupDialog`, `closeDialog("backup")`, `focusDialog("backup")`, `restoreFocus("backup")`, `topShell` arm), `starterRestoreText`, `openBackupFlow`/`removeBackupFlow`/`closeBackupFlow` (focus returns to the row), `runRestoreStarters` (busy guard, stale-answer token, dialog-only guard), `BACKUP_FLOW_TAG` / `BACKUP_FLOW_CLOSE_ACTION` / `BackupFlowMode`. |
| `src/screens/settings/parts.ts` | `backupRow` in `createSettingsRowSet` (`sb-screen-settings__backup`, `value: ""`, `action: openBackup`) after `retentionRow`; the `backupShell`/`backupForm` (`sb-screen-settings__dialog-form`), caption hint, `__backup-actions` column with the two `__backup-action` secondaries, `__starter-status` and `__starter-error` (`role="alert"`). |
| `src/screens/Settings.css` | `__backup-actions` as a column (`gap: var(--space-2)`), `inline-size: 100%` + `--density-target-min` floor on the two body actions, `__starter-status` and `__starter-error` (the shared error style); no `@media`, no literals. |
| `src/copy/strings.ts` | `screens.settings.rows.backup` (`Backup & restore`), `screens.settings.backupDialog.*` (`title`, `replica` — the DATA-10 sentence's one home —, `close`, `backupNow`, `restore`, `restoreStarters`, `added`, `kept`, `join`, `restoreStartersFailed`); the `cards.backup.*` group and `screens.backupFlow.backup.replica` are deleted. |
| `src/screens/BackupFlow.ts` | the backup state drops the duplicate replica note paragraph (lead, no-key note, destination line, confirm and report text unchanged). |
| `src/screens/settings/actions.ts` | `SETTINGS_ACTIONS.openBackup` / `backupClose` and the fifth `SettingsDialog` member `backup`. |
| `src/ipc.ts` + `ipc.generated.ts` | `restoreStarterWorkouts()` (`restore_starter_workouts`) and the regenerated `StarterRestoreDto`. |
| `src/fixtures/transport.ts` + `tests/fixtures/restore-starter-workouts.json` | the default set answers `restore_starter_workouts` with 2 added / 3 kept (ids mirror the five starter seeds). |
| `crates/sb-ipc`, `apps/laptop/src-tauri` | `StarterRestoreDto` + mapping + golden, `ShellInner/Shell::restore_starter_workouts`, the Tauri command and its `generate_handler!` entry, `tests/starter_restore_service.rs`. |
| `docs/architecture/README.md` | the `sb-ipc` and `sb-shell-laptop` rows name the new DTO and command. |

Tests: `src/screens/Settings.test.ts` (five cards + order, nine rows,
`PRIVACY & DATA` rows `[Retention, Backup & restore]` with the backup row
value-less, `data-last`, `role="button"`, `openBackup`; the row → dialog →
flow journey: dialog title/caption/Close/Back up now/Restore…/Restore starter
workouts, the three buttons' disabled states while busy, flow
mount/replace/close/focus/self-removal/layout reattach, reopen reset, close
during a pending call, pending-read guards, starter counts, malformed answer
zeros, failure line, late-answer guards, the `restored: true` re-read, the
Feature-Creep absence assertions: no OUTBOUND/toggle row, one Sync entry, no
schema/migrated/storage words),
`src/screens/settings/parts.test.ts` (nine rows, two privacy rows),
`src/screens/BackupFlow.test.ts` (the replica sentence is no longer in the
flow), `tests/settings-css.test.ts` (dialog body column + 44 px action floor),
`src/fixtures/transport.test.ts` (the wrapped-command list),
`e2e/settings.spec.ts` (compact 390 and wide 1440: row, dialog, flow modes,
counts, retention unchanged, NFR-63 layout gate with the dialog open, the
1152×56 wide row),
`crates/sb-ipc/tests/starter_restore_json.rs` (golden + mapping),
`apps/laptop/src-tauri/tests/starter_restore_service.rs` (missing starter
re-added, edited copy byte-identical, chooser lists all five, second call adds
nothing).

## Backup and restore flow (UI-44, v0.4 plan order 36)

One shared `<sb-backup-flow mode="backup|restore">` dialog (`src/screens/BackupFlow.ts`
+ `BackupFlow.css`, the export flow's pattern, Q32 = c) mounted by the Settings
`Backup & restore` dialog (UI-42 / issue 677) in both compositions: a 406 px card
centred on the dialog family's scrim.

**Backup** reads `backup_preview` for the core's name
(`statsbiker-backup-YYYYMMDD-HHMMSS.json` — the UI formats no date, D-V4-16), shows
the whole-document scope and `A backup carries no API key — sync asks for it
again.` (D-V4-12); the DATA-10 sentence lives once, in the Settings `Backup &
restore` dialog's caption. `Back up now`
opens the native OS save dialog through `pickExportDestination(suggestedFileName)`
and calls `backupStore(path)` only with a returned path; a cancelled dialog writes
nothing and is not an error. Written state: success Notice `Backup written`
(`3.9 MB · 47 rides`), file name, full path (`place`), `Done`. Failed state: danger
Notice with the reason, `Nothing was written · the store is unchanged`, `Retry`
(the save dialog again with the same name) and `Cancel`. No progress percentage, no
Share, no Show in folder.

**Restore** offers `Choose file…` which opens the native OS open dialog
(`pickBackupFile` → the new `pick_backup_file` command), then reads the document's
facts with `restorePreview(path)` — `format_version` and ride count, nothing
written. The confirmation renders the source path, `Format version 2 · 47 rides`,
the fresh-instance rule (`Into a fresh instance, not merged into this store.`,
DATA-10), `Same ride IDs and summaries; samples spot-checked.`, the destructive
statement (`Restoring replaces this app's store; a store that already holds rides
is refused.`) and the no-key note; `Cancel` plus the primary `Restore`. Confirm
calls `restoreBackup(path, true)` and renders the report (`Backup restored`,
`Format version 2 · 47 rides · 8 templates`, the store-settings line, the skipped
operational count when any, `Done`). A document whose `format_version` is newer is
refused by the core before any write and the refusal renders the core's message
naming the found and the supported version (`Could not read that backup` +
`Choose another file…` / `Cancel`); a restore refusal (e.g. the store holds rides)
renders `Could not restore the backup` with `Retry` / `Cancel`. Closing (Done,
Cancel, ✕, scrim, Escape) emits `sb-action { name: "backupFlowClose", restored }`;
`restored: true` after a successful restore makes Settings re-read its data (the
store was replaced).

**Wire surface added here (BE-73 had none of these three on the wire):**
`backup_preview {}` → `BackupPreviewDto { suggestedFileName }` (`Shell::backup_preview`,
`sb_app::suggested_backup_file_name` over the shell edge's `local_backup_stamp`),
`restore_preview { sourcePath }` → `RestorePreviewDto { formatVersion, rides }`
(`Shell::restore_preview` → `sb_app::restore_report_from`; a newer version is the
non-retryable `BackupFormatUnsupported` naming both versions), and `pick_backup_file {}`
(the native OS open dialog, `#[cfg(feature = "shell")]` like
`pick_export_destination`, `None` on cancel). Both DTOs have golden JSON in
`crates/sb-ipc/tests/golden/`; `ui/src/ipc.generated.ts` was regenerated with
`cargo run -q -p sb-ipc --example export_ts`; `check-command-registry.py` is green
with the three commands in `generate_handler!`.

**Recorded conflicts / deviations:**
- The `DSN-08 · Backup & restore — phone / — laptop` masters are full screens
  (a restorable-file list with a per-row `Restore`, a refused newer row, the
  `WHAT A BACKUP CONTAINS` block); the wired Settings is the v0.1.6 card grid +
  dialogs (S2 deviation recorded by UI-42), so the flow is one dialog and the
  document is chosen in the OS open dialog — the card's scope (UI-44) governs.
- The masters' rows speak of a `schema` number; the backup document carries
  `format_version` (1 or 2), and the card asks for the format version. The
  refusal is the core's message (`backup format version 3 is not supported by
  this app (it reads format version 2) …`), not the master's `schema 4 is newer
  than this app's schema 3` — the 2026-12-12 §29 copy pass already cut the schema
  clause from the frames.
- `The old store stays, so a wrong restore is a switch back` is **not** claimed:
  the core restores into the open data directory and refuses while it holds any
  ride (`RestoreTargetNotFresh`); the confirmation states the fresh-instance rule
  instead and promises only what the report proves (`Same ride IDs and summaries;
  samples spot-checked.`).
- One composition for both Settings layouts (the 406 px dialog), no phone sheet:
  the Settings composition mounts dialogs, not sheets.

| Piece | Change |
|---|---|
| `src/screens/BackupFlow.ts` | `BackupFlow` element, `BACKUP_FLOW_ACTIONS`, `BackupFlowMode`, `BackupFlowState`; helpers `normaliseBackupFlowMode`, `formatBackupFileSize`, `backupWrittenCause`, `backupDestinationLine`, `restoreFactsLine`, `restoreReportCause`, `restoreSkippedLine`; states choose / confirm / written / failed; busy and stale-answer guards. |
| `src/screens/BackupFlow.css` | fixed overlay + scrim, 406 px raised card, header/close, lead/note/facts/destructive/place typography, rule, 44 px action floor. |
| `src/screens/Settings.ts` | imports `./BackupFlow` (registers the element) and re-reads the screen data when the flow closes with `restored: true`. |
| `src/copy/strings.ts` | `screens.backupFlow.*` (backup + restore states, facts, report, refusal and failure copy). |
| `src/ipc.ts` | `backupPreview`, `pickBackupFile`, `backupStore`, `restorePreview`, `restoreBackup` + the four DTO re-exports. |
| `src/fixtures/transport.ts` + `tests/fixtures/{backup-preview,backup-result,restore-preview,restore-result}.json` | the default set answers the five commands; the new `backup-newer` fixture set refuses `restore_preview` with `BACKUP_NEWER_ERROR` (names format version 3 and 2). |
| `crates/sb-ipc`, `apps/laptop/src-tauri` | `BackupPreviewDto` / `RestorePreviewDto` + mappings + goldens, `ShellInner`/`Shell::backup_preview` / `restore_preview`, the three Tauri commands and their `generate_handler!` entries, `tests/backup_preview_service.rs`. |
| `docs/architecture/README.md` | the `sb-ipc` and `sb-shell-laptop` rows name the new DTOs and commands. |

Tests: `src/screens/BackupFlow.test.ts` (21: helpers; the preview-driven choice
state; the dialog-then-write call order; the written state and Done; the cancelled
dialog; the failed write and Retry; a failed preview read; in-flight and late-answer
guards; Cancel / Escape / scrim / ✕; the restore choose state; a cancelled open
dialog; facts → confirm → `restore_backup(path, true)` → report; the report's
settings and skipped lines; the newer-format refusal naming the version and
`Choose another file…`; a restore refusal and Retry; the mode switch),
`src/screens/Settings.test.ts` (the `restored: true` re-read, and not without it),
`src/ipc.test.ts` (the five wrapper payloads and DTO names),
`src/fixtures/transport.test.ts` (the wrapped-command list, the `backup-newer`
set), `tests/backup-flow-css.test.ts` + `tests/border-fill-css.test.ts` (the card's
border is its own fill), `e2e/settings.spec.ts` (backup written state, restore
confirm + report, the newer-format refusal at 390 px and the wide 1440 px walk),
`crates/sb-ipc/tests/backup_json.rs` (goldens + the no-key/no-progress negative
contract), `apps/laptop/src-tauri/tests/backup_preview_service.rs` (the core name
from the shell clock, the v1/v2 facts, an empty/missing/malformed path, the
newer-format refusal with the store untouched).

## Diagnostics — phone and laptop (UI-45, v0.4 implementation plan order 39)

The `diagnostics` route (`src/screens/Diagnostics.ts` + `Diagnostics.css`,
`<sb-screen-diagnostics>`) after `DSN-09 · Diagnostics — phone` / `— laptop`
(`docs/penpot/dsn-09-diagnostics.md`, approved 2026-12-24, Q39; PLT-10,
PLT-12; Q52 = a). One screen with sections, not tabs (DSN-09 decision 1):

- **Build and storage** — five fact rows from `DiagnosticsDto`: build version,
  schema version (`schemaVersion`; the frame no longer draws it but the
  requirement governs, plan §6 item 20), database size, free space and the
  library counts. Sizes are formatted by the screen (D-V4-16): `412 MB`,
  `1.6 GB`, `500 KB`.
- **Capabilities** — the four rows of PLT-12 in fixed order (`ble`, `ant`,
  `backgroundRecording`, `notifications`; Q52 = a — no replication row in
  v0.4), each row a dot **and** a word: `Available`, `Not on this device`,
  `Allowed`, `Denied`, `Not asked`. The dot carries the tone per state
  (`data-state`), the word never rests on hue alone (DSN-09 decision 4). The
  note under the matrix states that setup asks for the permissions before the
  first ride.
- **Logs** — the sync summary (`syncSummary`: `Intervals.icu · Synced · 1
  queued · last synced 19:41`, or `Not configured` while the DTO's
  `syncSummary` is null) and the connection-log entry (`Connection log — last
  ride`: `<N> entries · last ride <date>` or `No ride logged yet` with what
  the log will hold, DSN-09 decision 6). The entry opens the existing
  connection-log export (UI-35 / BE-51): `pick_export_destination` with the
  preview's suggested name, then `export_connection_log` — choice JSON / text,
  written state, failure with `Retry`; the entry is disabled in the null-ride
  shape.
- **Cluster log (issue 639, PLT-20, CLU-01)** — one read-only row between the
  connection-log row and the error-reports row (`data-kind="clusterLog"`,
  `screens.diagnostics.logs.clusterLog`): `<N> entries · newest <HH:MM>` from
  `DiagnosticsDto.clusterLog { entries, total }`, or `No cluster events yet`.
  It opens a read-only `DialogShell` + `DialogForm` (title `Cluster log`,
  subtitle `newest first · local only · nothing uploaded`, one `Close`
  button, no export, nothing uploaded) with one line per entry newest first
  (`HH:MM:SS · <event> · <device name>[ · <detail>]`, event vocabulary
  `screens.diagnostics.clusterLog.events.*`: `link restored`, `link lost`,
  `paired`, `pairing refused`, `unpaired`, `sync` with the CLU-23 state
  words; issue 670 adds `dial failed`, `session formed`, `session adopted`,
  `leader changed` and `join refused`; issue 738 adds `session fault`,
  `pairing started`, `pairing code rejected`, `session quorum`,
  `session member` and `session permit`). The line prints the entry's state
  word (`screens.diagnostics.clusterLog.states.*`: the four CLU-23 words,
  `held`/`lost`, `joined`/`left`, `granted`/`renewed`/`refused`/`failed`/
  `released`) and its cause word (`reason`, issue 670) for every kind: the
  link-lost cause, the link-restored origin, the dial failure, the
  leader-change basis, the refusal word and the issue 738 details. The cause
  maps `screens.diagnostics.clusterLog.reasons.*` (`clusterLogReasonWord`)
  and prints a detail tail after the first `, ` verbatim (`keepalive
  silence, last seen 6 s ago`, `wrong code, 9 attempts left`), so a
  `weight_election` basis prints `weight election` and a
  `refused: <refusal word>` cause composes both words from the catalogue; an
  unmapped cause still prints as-is. The core ring keeps 256 entries in memory
  (`CLUSTER_LOG_LIMIT`), the
  DTO carries the newest 50 and the total; a ring larger than the view prints
  `showing newest 50 of <n>` and every list carries the quiet note `Cleared
  when the app restarts.`. The empty dialog names the hint line `Link changes,
  pairing attempts and sync state changes appear here while the app runs.`
  Every line wraps (`overflow-wrap: anywhere`), so the dialog is six-width
  safe.
- **Report export** — `Export report` on the phone opens the format choice (a
  non-contract composite: no `cmp / sheet` master exists, plan §6 item 20);
  the laptop draws both buttons (`Export JSON` / `Export text`) in the `EXPORT`
  block. The `EXPORT` block sits in the row content box (#410): `Export JSON`
  starts on the label edge and `Export text` closes on the value edge, the two
  buttons sharing the 528 px content width evenly (`flex: 1 1 0`,
  `min-inline-size: 200px`, gap `space.2` = 8 → 260 px each at 1440, 244 px each
  at 1200; 44 px tall, label 13/600). Each calls `pick_export_destination` with the screen-built suggested
  name (`statsbiker-diagnostics-YYYYMMDD-HHMMSS.<json|txt>`) and writes with
  `export_diagnostics { format, destinationPath }`, rendering `Written <file> ·
  <size> · <path>` or the core's line with `Retry`; a cancelled dialog writes
  nothing and is not an error. Nothing is uploaded (DSN-09 decision 8).
- **Wide (≥ 1200 px)** — the frame's two columns (1152 px, 32 px gap): left
  build/storage + capabilities with the note, right logs, export, `WHAT LEAVES`
  and the six-line report preview (`REPORT PREVIEW` box) built from the DTO.
- **Entry from Settings** — the shipped Settings grid has a `Diagnostics` card
  (`Open…`, no value row) in both widths, emitting `{ name: "openDiagnostics",
  route: "diagnostics" }` (DSN-09 acceptance: "a tester opens diagnostics from
  settings"). The route remembers its origin like `sync` (`#diagnosticsOrigin`,
  home on a direct boot); the wide route sits in the LaptopShell with the
  Settings rail item lit and the back chevron.

**Wire surface:** `src/ipc.ts` gains `diagnostics {}` → `DiagnosticsDto` and
`export_diagnostics { format, destinationPath }` → `DiagnosticsReportDto` (the
RC-12 types are re-exported; `screens.diagnostics.*` + the Settings card copy
in the catalogue; fixture `tests/fixtures/diagnostics.json` plus the two report
answers — the fixture transport answers the format that was asked for).

**Recorded conflicts / deviations:**
- The free-space sample of the frame (`1.6 GB`) is matched by the fixture; the
  formatter is binary (`1.6 GB` = 1.6 GiB, `412 MB` = whole MiB above 100 MiB)
  rather than the frame's mixed decimal sample.
- The phone frame's two-slot bottom bar carries no recorded secondary label;
  the screen shows the one primary `Export report` (the secondary slot is
  hidden). The wide `EXPORT` block has two format buttons where the frame
  draws one `Export` primary — DSN-09's own note: "the laptop needs no sheet
  because both formats are buttons".
- No `diagnostics_preview` command exists (RC-12 ships only `diagnostics` and
  `export_diagnostics`), so the screen builds the save dialog's suggested name
  from the local clock; the answer's `fileName`/`place` come from the chosen
  path.
- The wide render lists no `load more` control: the only list on the screen is
  the four-row capability matrix; the `124 earlier entries — scroll to load`
  pattern belongs to the connection-log / audit-log views.
- The on-screen preview is a six-line summary built from the DTO; the complete
  report is the exported file (DEV-10 parity by construction in BE-78).

Tests: `src/screens/Diagnostics.test.ts` (36: helpers; every compact section
and row; the dot + state word per capability; `No ride logged yet` and
`Not configured`; the error state's Retry re-read; the wide two columns,
buttons, WHAT LEAVES and preview; the phone format choice → save dialog →
`export_diagnostics` → written state in both formats; a cancelled dialog; a
failed write with Retry; the laptop buttons; the connection-log dialog choice
→ `export_connection_log` → written state / cancelled / failed with Retry;
late answers dropped after unmount / disconnect; the flipped capability on the
next read), `tests/diagnostics-css.test.ts` (no colour literal, resolved
tokens, no font-size literal, no `@media`, no physical width, `[hidden]`, the
wide frame, the dot-state rules and the 44 px controls), `src/app.test.ts` +
`src/app-wide.test.ts` (routes, mount titles, the Settings card entry and the
origin back edge in both widths), `src/screens/Settings.test.ts` (the card's
`openDiagnostics → diagnostics` in both widths, the card list),
`src/fixtures/transport.test.ts` (the wrapped-command list),
`e2e/diagnostics.spec.ts` (compact 390 and wide 1440: every section, both
exports, the preview, the layout gate; the Settings entry in both widths plus
`e2e/smoke.spec.ts` six-width route gate).

## The capability rows wherever they are stated (UI-46, v0.4 implementation plan order 40)

The capability statement on every surface that states one comes from the
**one capability read**: `diagnostics().capabilities` — the five-row matrix of
PLT-12 (`ble`/`ant`/`backgroundRecording`/`notifications`/`localNetwork` with
their state words, BE-78 / RC-12, DSN-09 approved 2026-12-24, Q39; PLT-12;
Q52 = a — no replication row in v0.4; `localNetwork` is the cluster's LAN
discovery permission, issue #494). No screen reads the bare `capabilities()`
probe or `DevicesDto.capabilities` for a statement any more.

| Piece | Where | What it is |
|---|---|---|
| Shared helpers | `src/lib/capabilities.ts` (+ `capabilities.test.ts`) | `capabilityLabel` / `capabilityStateWord` / `capabilityStateOf` / `capabilityStateText` (moved from `Diagnostics.ts`, which re-exports them for UI-45's exports) + `capabilityRowState(rows, row)` and `capabilityAvailable(rows, row)`: `available` / `allowed` read as usable, every other state (`notOnThisDevice`, `denied`, `notAsked`, unknown) or a missing / malformed list as not available |
| Pair surface | `src/screens/Pair.ts` | mounts with `diagnostics()` instead of `capabilities()`; the `Scan sources` `BLE` / `ANT+` rows and the `ble` scan gate derive from `DiagnosticsDto.capabilities` through `capabilityAvailable`; the catalogue words stay the pair surface's own (`Available` / `Scanning` / `Not available on this device`, dsn-01-pair-copy §3). `screen.capabilities` is the derived `{ ble, ant }`, `screen.capabilityRows` the raw rows; `Scan again` after a failed capability read re-reads `diagnostics()` |
| Settings `Devices` card | `src/screens/Settings.ts` | `load()` reads `diagnostics()` alongside the four existing reads (`Promise.all`; a failed diagnostics read is the screen error state); `devicesCardValue(devices, capabilityRows)` and `renderDevicesCard` take the BLE statement from the matrix (`N paired · BLE available` / muted `BLE not available on this device`), never from the `devices_state` DTO's own `capabilities` copy. `screen.capabilities` carries the rows |
| Diagnostics screen | `src/screens/Diagnostics.ts` | unchanged behaviour: the five rows of the DTO with `Background recording`, `Notifications` and `Local network` and their dot + word, compact and wide (UI-45); re-exports the shared helpers |
| Fixtures | `src/fixtures/transport.ts`, `tests/fixtures/diagnostics-no-ble.json` | `pair-no-ble` now answers a `diagnostics` answer with `ble: notOnThisDevice`, `ant: available` (the devices_state fixture still carries `capabilities.ble: true`, proving the one source); `capabilities-no-ble.json` is deleted; `capabilities.json` keeps answering the shell boot probe |
| Truth guard | `tests/capability-truth.test.ts` | scans the production sources under `ui/src`: no screen hard-codes `ble: true` / `ant: true` / `ble: false`; no screen calls or imports the `capabilities()` probe; Pair and Settings both call `diagnostics()` and `capabilityAvailable(`; the shell boot probe in `app.ts` awaits `capabilities()` and discards the answer; the helpers live in `lib/capabilities.ts` only |

**Recorded decisions / boundaries:**
- The shell boot probe stays `capabilities()` in `app.ts`: it is a bridge
  liveness check whose answer is discarded — it states nothing, so it is no
  second source. The Tauri command and `CapabilitiesDto` stay in the RC
  contract; `DevicesDto.capabilities` stays in the DTO and only feeds the L08
  `stateSignature` cache key (no statement).
- The pair surface keeps its own state words (`Not available on this device`)
  while the diagnostics matrix prints `Not on this device` (DSN-09): the
  statement is read from the matrix, the copy belongs to each approved
  surface (UI-33 / UI-45).
- Settings has no tolerant capability read: a failed `diagnostics` read puts
  the screen into its error state with `Retry`, exactly like the other four
  reads — a guessed `BLE available` line would be the second truth.
- `capabilities-no-ble.json` was only the UI-33 pair override and is removed
  with the switch to the diagnostics read.

Tests: `src/lib/capabilities.test.ts` (the words, the row lookup, the usable
states, malformed lists), `src/screens/Pair.test.ts` (the rows from the
diagnostics matrix, the flipped capability re-render, no `capabilities` probe
call), `src/screens/Settings.test.ts` (`devicesCardValue` with matrix rows
against a stale `devices_state` copy, the muted line, the flipped capability
via `screen.capabilities`, the failed diagnostics read as error state, the
`diagnostics` call in the one-shot read test), `tests/capability-truth.test.ts`
(the source scan), `src/fixtures/transport.test.ts` (`pair-no-ble` diagnostics
matrix), `e2e/capabilities.spec.ts` (compact 390 and wide 1440: the pair rows,
the Settings Devices card on the flipped matrix, the five diagnostics rows
including `Background recording`, `Notifications` and `Local network`, layout gate).

## The setup screen — 08 Setup / L06 Setup (UI-47, v0.4 implementation plan order 43)

The `setup` route is the first-run step (PLT-21, §8.11) and re-openable from
the Settings `Setup` card, in both compositions. Gated on DSN-08 approval
(Q39 = c, approved 2026-12-24); **Q47 = a** — the screen renders only the
permission rows `setup_state` returns. On the Linux laptop that is **none**
(`permissionRows: []`), so the screen draws the athlete block and `Continue`
only — never a checkbox for a permission it cannot request.

| Piece | Where | What it is |
|---|---|---|
| Contract wrappers | `src/ipc.ts` | `setupState()` → `setup_state {}`, `askPermission(row)` → `ask_permission { row }`, `completeSetup(ftpW, maxHrBpm, maxHrSource)` → `complete_setup { ftpW, maxHrBpm, maxHrSource }` (RC-13 names, BE-79 shell commands), `openPermissionSettings(row)` → `open_permission_settings { row }` (BE-94 shell command, UI-51 — the route into the OS settings screen); `SetupDto` / `SetupAthleteDto` / `SetupPermissionRowDto` re-exported from the generated module |
| Route and first-run entry | `src/app.ts`, `src/screens/screen.ts` | `RouteName` gains `"setup"`; `ROUTE_TABLE` has `back: null` (it remembers its origin: Settings when re-opened from its card, Home on the first-run entry — `#setupOrigin`); `WIDE_ROUTES` / `WIDE_NAV_BY_ROUTE` (`settings` item lit) / `WIDE_TITLE_KEYS` (`screens.setup.title`) / `WIDE_BACK_ROUTES`; `boot()` reads `setupState()` after the boot probe and, while it answers `firstRun: true` and the requested route is `home`, enters `setup` as the entry step (the read never fails the boot; a second start answers `firstRun: false` and boots on its route) |
| Screen | `src/screens/Setup.ts` / `Setup.css` | `<sb-screen-setup>`: the purpose block (only when rows exist — §8.11 "Order"), the permission rows as the contract `ListTile` (the 08 Setup master's own fix takes the `10 Pair device` list tile; the laptop reuses the same tile so the status column cannot drift), the `YOUR NUMBERS` block (FTP and max HR on the contract `Stepper`), `Continue` (`complete_setup`, then leaves through the shell's `back` edge). Compact: `ScreenHeaderPhone` (title, no back per 08) + the frame's two-slot bottom bar `Back` / `Continue`. Wide (L06): the shell header + the single 1152 px column with flat 64 px rows and the two steppers side by side; `Continue` is the LaptopShell footer primary (`setFooterAction`, ISSUE-249) |
| Permission rows | `Setup.ts` (`permissionRow`, `requestPermissionSettings`), `Setup.css` | The core's purpose line (`SetupPermissionRowDto.purpose`, RC-13 — no UI duplicate) is the tile's meta; a `denied` row prints what stops working in its place and offers `Open settings` beside `Retry` (UI-51, §8.11 "offers the route into system settings and a retry"). `Open settings` calls `open_permission_settings { row }` and on the answer re-reads `setup_state()`, so a grant made in the OS settings screen turns the row `granted` and removes both actions; a refusal leaves the row and prints the reason on the error line; `Retry` asks again (`ask_permission { row }`). A `granted` or `notAsked` row keeps no action — the row's own tap raises that one permission (`ask_permission { row }`). The dot is recoloured per state from the screen CSS (`denied` danger, `notAsked` warning; `granted` keeps the component's success green); the state word always stands beside it. **Issue 431: the denied row is ONE box** — the row element itself carries the tile's 8 px-radius surface and both actions sit inside it, under the tile's 16 px text inset (below the text on the phone, inside the box); the laptop composition keeps one flat 64 px row with the tile shrinking and the actions at its end in the same row. A granted or not-asked row stays the bare tile |
| Athlete values | `Setup.ts` (`changeFtp`, `changeMaxHr`, `commitFtpDraft`, `commitMaxHrDraft`, `writeFtp`, `writeMaxHr`), `Stepper.ts/.css` | **Issues 432 + 433 (operator findings 2026-12-26) and issue 460 finding 9:** FTP and max HR are both the contract `Stepper` in its editable mode — the value slot is a native number field (`inputmode="numeric"`, aria-label, 32/600 `--type-metric-medium`, a rimless `color.bg.subtle`/`radius.md` cell like the − / + controls), the ± cells step beside it (±5 W FTP, ±1 bpm max HR) and a typed value applies on its own after a ~500 ms pause — issue 460 finding 9 removed the `Set` cell (Enter and blur commit at once, ± drops a pending pause; see `## Setup numbers — editable Stepper` below). FTP: 150–400 W whole watts, WKT-16's bounds kept invisible (operator rule 2026-12-20), `defaults to 200 W` shown while `ftpIsDefault`, each typed commit/step writes `save_settings { patch: { ftpW } }` and takes `ftpW` / `ftpIsDefault` from the `save_settings` answer. Max HR: 1…=255 through `save_max_hr`, the field always available — a fresh store has **no** max HR (ANA-12), so the field is empty and both cells stay off until a value exists (nothing is invented); the caption prints `not set` / `measured` / `estimated ±10–12 bpm` from the `AthleteSettingsDto` answer. An out-of-range whole number shows the inline message after the pause (`screens.settings.ftpDialog.invalid` / `screens.setup.numbers.invalidBpm`) and writes nothing; partial/non-numeric text stays silent |
| Settings entry | `src/screens/Settings.ts`, `Settings.css` | the `Setup` card (`Open…`, no value row) in the same card grid, full-raster row in the wide layout (`.sb-screen-settings[data-layout="wide"] .sb-screen-settings__setup`); its action emits `{ name: openSetup, route: "setup" }`; Settings keeps its own origin when returning from setup (issue 344 rule) |
| Copy | `src/copy/strings.ts` | `screens.setup.*` (title, purpose, sections, loading/error, the five row labels, the three state words, the five denied consequences, `Open settings`, `Retry`, the number labels and the `not set` / `measured` / `estimated ±10–12 bpm` captions, `invalidBpm`, the three failure prefixes) and `screens.settings.cards.setup` |
| Fixtures | `src/fixtures/transport.ts`, `tests/fixtures/setup-state{,-first-run,-rows}.json` | `setup_state` / `ask_permission` / `complete_setup` / `open_permission_settings` in the default table; sets `first-run` (`firstRun: true`, no rows — `?fixture=first-run` boots into setup) and `setup-rows` (RC-13's three rows granted / denied / notAsked with a stored athlete block — `?route=setup&fixture=setup-rows`). The harness remembers `complete_setup` (first run done, values stored) and grants the asked `ask_permission` row and the row sent through `open_permission_settings` (the grant a return from the OS settings screen makes) for the session |

**Recorded conflicts / deviations:**
- **The denied row's route into OS settings** (`Open settings`, UI-51) calls
  `open_permission_settings { row }` (BE-94) and re-reads `setup_state()`. No
  Linux host offers such a route and on the Linux laptop (the v0.4 shipping
  target, D-V4-1) `permissionRows` is always empty anyway (Q47 = a), so no
  denied row appears there; a refused call on a platform without the route
  leaves the row and shows the error line (non-retryable `ErrorDto` from the
  core). The settings screen itself is the OS's, so the grant is the
  operator's device acceptance.
- The frames' stepper bounds lines (`150 – 300 W` on L06, `150 – 220 bpm`)
  are stale against WK-16's 150–400 W and ANA-12's 1…=255; WK-16's 150–400 is
  the range and both bounds lines stay hidden (the operator's 2026-12-20 rule
  keeps the internal bounds invisible).
- **08 Setup's `PERMISSIONS` header** is drawn on the phone frame and not on
  L06: the screen follows the frames (compact renders the section label, the
  wide composition lets the purpose block name the rows).
- **The purpose block** (§8.11 "Order" and the card's scope) is required even
  though the explanatory-text sweep removed the header subtitle; it is rendered
  only when the platform raises rows (with none, the screen is the athlete
  block and `Continue` only).
- The exported `08 Setup` frame draws a `Back` secondary beside `Continue`
  while the structure matrix's 2026-12-06 read calls `Continue` a floating
  single button: the screen follows the newer export (the frame's two-slot
  bar).
- The `08 Setup · Continue` / `L06 Setup · Continue — laptop` overlay frames
  draw a second step ("Step 2 of 4 · permissions") with no requirement row
  behind it; PLT-21 is one setup step, and the card's scope ends at `Continue`
  calling `complete_setup` — the overlay is not built (**follow-up** if a
  second step is wanted).
- `PermissionRowPhone` / `PermissionRowLaptop` (contract `cmp / perm-row` and
  `cmp / permission-row`) stay baselined-pending: the 08 Setup master itself
  replaced its permission rows with the `10 Pair device` list tile
  (`open-fixes.md` item 12) and the audit recommended the same for L06; both
  widths mount the contract `ListTile` instead.
- The Settings `Setup` card is a grid addition (the shipped Settings is the
  card grid, DSN-08 decision 1 record); the frame `L07` has no Setup entry.
- **The denied row's action placement (issue 431, operator finding
  2026-12-26)**: DSN-08's phone note reads "`Open system settings`
  immediately below it", and UI-51 first drew the two actions as a separate
  row under the tile. The operator's finding on Android v0.1.20 was that the
  actions must be in the same row/box as the permission row; the row is now
  one box (phone: surface + 8 px radius on the row element, actions inside it
  under the tile's text; laptop L06: one flat 64 px row with the actions at
  the tile's end). `ListTile` keeps no action slot — the row composes the
  contract tile inside the screen's own box.
- **The editable `Stepper` and the aligned max-HR block (issues 432 + 433,
  operator findings 2026-12-26)**: DSN-08 draws the max-HR block without a
  value as a screen-drawn input box (border, 18/600, separate `bpm` span) and
  the FTP block as the contract stepper. Both blocks are now the same contract
  `Stepper` in a new opt-in editable mode (`editable`, `set-label`,
  `set-name`, `input-label`, `disabled`): the value slot is the number field
  (rimless `color.bg.subtle` cell, `radius.md`, 32/600 `--type-metric-medium`),
  the ± cells step and the typed value applies after a ~500 ms pause (issue 460
  removed the `Set` cell) — a departure from
  style-guide §16's outlined stepper cells the component already recorded on
  2026-12-20. The caption line reserves its height while empty so the two
  blocks keep one height and one caption line in every state (Playwright:
  blocks 80 / 80 px, value-cell top 18 / 18, label bottom 14 / 14, caption top
  66 / 66 at 390 / 600 / 768 / 1200 px, both states).

Tests: `src/screens/Setup.test.ts` (33: the helpers; the no-rows shape (Q47 =
a); the denied row as ONE box — title, meta, state word and both actions in
the same row element, the granted / not-asked rows the bare tile (issue 431);
the three rows with purpose, state word and the denied explanation, the
denied row's `Open settings` beside `Retry` and the no-action granted /
not-asked rows (UI-51); `ask_permission` on a row tap and on the denied
`Retry`; `open_permission_settings` on `Open settings` with the `setup_state`
re-read turning the row `granted` (UI-51); the refusal line that keeps the
row; the busy guard; both steppers' commands and captions; the typed max-HR
entry (invalid, valid, Enter, other keys); `Continue` with a stored and a
fresh athlete block, a half max-HR pair, the refusal; loading → error → Retry;
late answers after unmount (both actions and the writes); wide footer primary
and the wide denied actions; wide ↔ compact switch),
`tests/setup-css.test.ts` (no colour literal, resolved tokens, no font-size
literal, no `@media`, no physical width, `[hidden]`, the state-dot rules, the
44 px floor controls with the shared action row, the denied-row box surface /
inset / wide single-row rules, the wide frame),
`src/app.test.ts` + `src/app-wide.test.ts`
(the route, mount title, Settings card entry and origin back edge compact and
wide, the first-run boot redirect, `Continue` → complete_setup → Home and the
second start skipping setup), `src/screens/Settings.test.ts` (the `openSetup`
action in both widths and the card list), `src/fixtures/transport.test.ts`
(the wrapped-command list and the two setup sets, plus the
`open_permission_settings` grant), `e2e/setup.spec.ts` (compact 390 rows walk
with `Retry` and the `Open settings` walk + first run, the FTP/max-HR text
fields with the debounced auto-apply, Enter/blur flush and the invalid FTP
message (issues 432 / 433 / 460), the
YOUR NUMBERS geometry walk at 390 / 600 / 768 / 1200 px in both states (issues
432 / 433), the denied-row box geometry walk at 390 / 600 / 768 / 1200 px
(issue 431), wide 1440 via the Settings card, layout gate) and the setup route
in `e2e/smoke.spec.ts`'s six-width gate.

## The Strava destination row and the Field mapping sheet (UI-48, v0.4 implementation plan order 46)

The Sync screen's destination list gains its second destination — `Strava`
(SYNC-11) — and the `Field mapping · Strava · 3 of 4` entry row opening the
Field mapping sheet (SYNC-12, `DSN-07 · Field mapping — Strava — phone`).
Gated on DSN-07 approval (Q39 = c, approved 2026-12-24); BE-80 (Strava
upload) and BE-81 (the per-destination field mapping) are on `main`.

| Piece | Where | What it is |
|---|---|---|
| Contract | `crates/sb-ipc`, `ui/src/ipc.generated.ts` | `SyncDestinationRowDto { destination, state, lastSyncedAtEpochMs, queuedCount, remoteId, rideId }` and `FieldMappingDto { destination, fields[{ field, source, enabled }], enabledCount, fieldCount }` (+ `FieldMappingFieldDto`); `SyncStatusDto` gains `destinations: SyncDestinationRowDto[]` (Intervals.icu first, then Strava — `sb_app::SyncDestinationView` from the same read as the primary destination) and `fieldMapping: FieldMappingDto \| null` (the Strava mapping); golden JSONs updated; `ipc.generated.ts` regenerated |
| Core | `crates/sb-app/src/sync_status.rs` | `sync_status` reads every outbound destination (`SyncDestination::ALL`) through the same ports and the same D-V4-9 word rule: its own credential record, queue rows, conflicts, upload instant and newest upload (`synced_rides`, ordered by `uploaded_at_epoch_ms` descending, ties by the smaller ride id). **Fix:** the upload instant is now filtered by destination — the audit log is one table for both destinations, so a Strava upload row is never read as the Intervals.icu instant |
| Shell | `crates/sb-shell-core/src/{service,commands,lib}.rs` | `set_field_mapping { destination, field, enabled }` → `FieldMappingDto` (`Shell::set_field_mapping` over `sb_app::FieldMappingSettings::set_field_by_word`; an unknown destination or field word is a non-retryable refusal that writes nothing; nothing is uploaded and the runner is not woken — a changed mapping applies to the next attempt, BE-81); `sync_status` and `probe_credential` attach the Strava mapping, so every status answer carries it; command registered in `generate_handler!` (`check-command-registry.py` green, 80 commands) |
| Screen | `src/screens/Sync.ts` / `Sync.css` | the `Destinations` overline (`SectionLabel`) over the rows of `sync_status.destinations`: the existing Intervals.icu row (credential line, spinner, tone, `synced HH:MM`) and the Strava row (its own state word, tone bubble and the identity line of its newest upload `upload 2847193642 · ride 8f3c2a1b`, `synced HH:MM` before the first upload, nothing when neither); the `Field mapping · Strava · 3 of 4` entry row (native button on the 44 px floor, brand text action), hidden when the status carries no mapping record; wide rows take the laptop master's 56 px |
| Sheet | `src/lib/fieldMappingSheet.ts` / `fieldMappingSheet.css` | non-contract `<sb-field-mapping-sheet>` (DialogShell + DialogForm, no action row): the `Strava · Fields sent` overline (uppercased by SectionLabel → `STRAVA · FIELDS SENT`), four contract `ToggleRow` rows in the DSN-07 order (Name `Ride title`, Description `Ride notes`, Privacy `Private`, Sport type `Ride` — label from the catalogue, meta = the core's source value), the count line `3 of 4 fields sent`, a refusal line. A press bubbles `FIELD_MAPPING_ACTIONS.toggle { checked }` from the row's switch; the field word rides the row's `data-field`; close control / scrim / Escape emit `close` |
| Copy | `src/copy/strings.ts` | `screens.sync.destination.strava` (`Strava`), `screens.sync.destinations.*` (`Destinations`, `upload`, `ride`), `screens.sync.fieldMapping.*` (entry, title, `Fields sent` overline, `of`, `fields sent`, the four field words, `Close`); the source values beside each field are data from the core's mapping record, not copy |
| Fixtures | `src/fixtures/transport.ts`, `tests/fixtures/sync-status*.json`, `diagnostics*.json` | `destinations` and `fieldMapping` on the three sync status fixtures (the default set's Strava row is `synced` with `upload 2847193642 · ride 8f3c2a1b`), `fieldMapping: null` on the diagnostics summaries; `set_field_mapping` in the default table and `createFixtureTransport` remembers each opt-out, so the harness's count follows the toggle (the core's refusals stay in the core's tests) |

**Recorded conflicts / deviations:**
- **The destination rows keep the screen's own row markup** (`__destination`
  with `data-destination`) rather than the contract `ListTile` / `PrefRow`:
  the Intervals.icu row carries the credential action (UI-38), the busy
  spinner and the tone bubble (V17-3/V17-4) that those read-only components
  cannot host, and both rows must read the same. The `Destinations` overline is
  the contract `SectionLabel`.
- **Two destinations, not the frame's three**: `Garmin Connect` is UI-49's
  tile (BE-83/BE-84 are not on `main`), so the list renders the rows
  `sync_status.destinations` carries — Intervals.icu and Strava.
- **The sheet prints the count** (`3 of 4 fields sent`) under the four rows;
  the 2026-12-12 frame draws the four rows and the overline only and leaves
  the count to the entry row (`Field mapping · Strava · 3 of 4`). Both print
  the core's `enabledCount` / `fieldCount`.
- **The sheet has no action row** (the frame draws none): the close control,
  a scrim tap and Escape close it; each switch writes at once and the count
  follows the core's answer.
- **The Intervals.icu row still prints the top-level status fields** (so the
  probe override of V17-3 applies to it); the `destinations` list row for
  Intervals.icu repeats the same facts, and the two can never disagree inside
  one read.
- **The source values** (`Ride title`, `Ride notes`, `Private`, `Ride`) are
  BE-81's core constants, sent as data; the catalogue carries the field words
  and the count words.
- **Follow-up (not this card):** the Strava credential entry — `set_credential`
  writes the Intervals.icu key only, so a Strava key has no UI yet; the
  destination row's identity line is what the screen can print today.

Tests: `src/lib/fieldMappingSheet.test.ts` (the helpers, the composition —
one `sb-dialog-shell`, the title, the hidden contract actions, the overline,
the four rows in the DSN-07 order with labels, source values and switch
states, the count line, the hidden refusal; a switch press asks for its own
field's opposite value; the close control, the scrim and Escape; a changed
mapping and the busy / failure props, `clear()`),
`src/screens/SyncFieldMapping.test.ts` (the helpers, both destinations from
`sync_status` with their states and the `upload … · ride …` identity line, the
Strava state words and tones, no Strava row without the DTO row, the
`Field mapping · Strava · 3 of 4` entry with no extra read, the sheet's four
rows and count, the hidden entry without a mapping, the toggle calling
`set_field_mapping { destination, field, enabled }` with the count following
in the sheet and the entry row, a refused write staying in the sheet, the busy
guard and the late answer after unmount, close without a write, a toggle event
with no field word), `tests/sync-screen-css.test.ts` (the destination list and
the 44 px entry row on the brand token, the wide 56 px rows),
`tests/sync-sheets-css.test.ts` (the field mapping sheet stylesheet: no
colour literal, resolved tokens, no font-size literal, no `@media`, `[hidden]`,
the 56 px row, the count and the refusal line),
`src/fixtures/transport.test.ts` (the command list),
`e2e/sync.spec.ts` (compact 390: both destinations, the entry row, the sheet,
the toggle driving the count to `4 of 4` behind the open sheet, the close; wide
1440: the 56 px rows and the sheet), `crates/sb-app/tests/sync_destinations.rs`
(the destination list per destination, the audit filter, the newest upload),
`crates/sb-ipc/tests/sync_core_contract_json.rs` + `sync_surface_mapping.rs`
(golden JSON, the two counts) and
`apps/laptop/src-tauri/tests/sync_destination_list_service.rs` (the shell:
defaults, toggle, refusal, restart, and a Strava upload's identity on its own
row only).

## The ATHLETE VALUES control, the proposal dialog and the Garmin destination tile (UI-49, v0.4 implementation plan order 50)

The Sync screen gains the `ATHLETE VALUES` block (SYNC-15, NFR-45) — the
`Off / Download / Two-way` control that writes the athlete-value direction,
the athlete record line and the proposal entry row opening the proposal dialog
— and the pull-only `Garmin Connect` destination tile with its queue row
(SYNC-10). Gated on DSN-07 approval (Q39 = c, approved 2026-12-24); BE-83
(Garmin Connect import) and BE-84 (athlete-value sync) are on `main`.

| Piece | Where | What it is |
|---|---|---|
| Contract | `crates/sb-ipc`, `ui/src/ipc.generated.ts` | `AthleteValuesDto { destination, direction, switchOn, localFtpW, record, proposal, conflict }` (+ `AthleteValueRecordDto`, `AthleteValueProposalDto { destination, valueW, source, fetchedAtEpochMs, currentLocalW, remoteUpdatedAtEpochMs }`, `AthleteValueConflictDto`, `AthleteValueRunDto { outcome, errorText, values }`) and `GarminImportDto { destination, state, lastRunAtEpochMs, importedCount, duplicateCount, unparsableCount, failedCount }`; `SyncStatusDto` gains `athleteValues: AthleteValuesDto \| null` and `garminImport: GarminImportDto \| null`; golden JSONs added (`athlete_values_dto.json`, `athlete_value_record_dto.json`, `athlete_value_proposal_dto.json`, `athlete_value_conflict_dto.json`, `athlete_value_run_dto.json`, `garmin_import_dto.json`) and the status goldens updated; `ipc.generated.ts` regenerated (`export_ts`) |
| Core | `crates/sb-app/src/import_run.rs` | `GarminImportView` + `garmin_import_state(records, secrets, audit)`: a read model, not a queue — the credential record (`credential_state_for(SyncDestination::Garmin, …)`) and the append-only `import_audit` log filtered to Garmin, the last run = the entries at `max(at_ms)` with per-outcome counts. The state word (D-V4-9): a `Rejected` credential → `failed`; a last run with `imported + duplicate == 0` and `unparsable + failed > 0` → `failed`; a `Saved` credential or any run → `synced`; otherwise `notConfigured`. No request, no write, no clock |
| Shell | `crates/sb-shell-core/src/{service,commands,lib}.rs` | `set_athlete_value_direction { direction }` → `AthleteValuesDto`, `accept_athlete_value_proposal {}` → `AthleteValuesDto`, `decline_athlete_value_proposal {}` → `AthleteValuesDto`, `sync_athlete_values {}` → `AthleteValueRunDto` (each over the BE-84 `Shell::…` seam and its read after the write; an unknown direction word is refused non-retryably and writes nothing); `sync_status` and `probe_credential` attach the athlete-value read and the Garmin record, so every status answer carries them; commands registered in `generate_handler!` (`check-command-registry.py` green, 84 commands) |
| Screen | `src/screens/Sync.ts` / `Sync.css` | the `ATHLETE VALUES` block under the queue: the contract `SectionLabel`, the contract `SegmentedControlThree` (`Off` / `Download` / `Two-way`) with the DTO's direction active (`Download` is the default when the path is enabled — the requirement governs over the frame's `Two-way` active, plan §6 item 1), its track raised to `calc(var(--density-target-min) + 2px)` so the bounded track still measures ≥ 44 px, the athlete record line (`FTP 250 W · Local · 09:12` / `FTP 200 W · Default`), and the proposal entry row (`Intervals.icu proposes FTP 270 W · Review ›`, native button on the 44 px floor, brand text action). The whole block is hidden when the status carries no `athleteValues` record. The `Garmin Connect` destination tile sits in the destination list after Strava: its own state word with the tone bubble and the fixed `Pull-only · JSON, FIT` identity line; its queue row (`sb-queue-row[data-destination="garmin"]`, appended after the ride rows, non-interactive, no `data-ride-id`) prints the last run's counts (`2 imported · 1 duplicate · last import 09:30`) |
| Dialog | `src/lib/athleteValueDialog.ts` / `athleteValueDialog.css` | non-contract `<sb-athlete-value-dialog>` (DialogShell + DialogForm, `Accept` / `Decline` on the 44 px floor): the `Intervals.icu · Proposed value` overline (uppercased by SectionLabel → `INTERVALS.ICU · PROPOSED VALUE`), the proposed value as the big figure (`270 W`, `--type-metric-medium`), the meta line (`Source Intervals.icu · fetched 09:30 · updated 09:29`), the conflict statement with both sides (`250 W · Local · 09:12` / `270 W · updated 09:29`), the newer word and the winner line (NFR-45 — the local value stays until the athlete accepts), the accept note and a refusal line. `Accept` / `Decline` bubble `ATHLETE_VALUE_ACTIONS.accept` / `.decline`; close control / scrim / Escape `close` |
| Copy | `src/copy/strings.ts` | `screens.sync.athleteValues.*` (label `Athlete values`, `Off`, `Download`, `Two-way`, `FTP`, `W`, `Default`, `Local`, `proposes FTP`, `Review ›`, the dialog block), `screens.sync.destination.garmin` (`Garmin Connect`), `screens.sync.destinations.pullOnly` (`Pull-only · JSON, FIT`), `screens.sync.garmin.*` (the count words and `last import`); the numbers, source words and timestamps are data from the core's record, not copy |
| Fixtures | `src/fixtures/transport.ts`, `tests/fixtures/sync-status*.json`, `diagnostics*.json` | `athleteValues` and `garminImport` on the three sync status fixtures (the default set carries direction `download`, the local 250 W record, the 270 W proposal with its conflict and a `synced` Garmin run of 2 imported / 1 duplicate; the rejected set reads `off` / default 200 W / no proposal and `notConfigured`; the sheets set reads `twoWay` / no proposal), `null` on the diagnostics summaries; the four commands in the default table and `createFixtureTransport` remembers the direction, the accept and the decline so the harness's control, record line and proposal row follow (the core's refusals stay in the core's tests) |

**Recorded conflicts / deviations:**
- **The direction control moves the `metadata` switch with it**: a press
  chains `set_sync_switch("metadata", direction !== "off")`, then
  `set_athlete_value_direction { direction }`, then one `sync_athlete_values {}`
  when the direction reads (`download`, `twoWay`); `Off` makes no read and
  deletes nothing (SYNC-15). A second press while the chain runs is ignored;
  a refusal writes the action-error line and the control keeps the stored
  direction.
- **The `Download` segment is the default when the path is enabled** — the
  DSN-07 frame `12 Sync` draws `Two-way` active; SYNC-15 requires
  `intervals → local` (`Download`) as the default, the requirement governs
  (plan §6 item 1). The screen renders whatever direction word the core's
  record carries (`off` = index 0, `download` = index 1, `twoWay` = index 2);
  the status fixture's `download` record is what the harness draws.
- **The Garmin tile's state word follows D-V4-9's three words**
  (`Not configured` / `Synced` / `Failed`) rather than the frame's
  `Connected`/`Importing`: the import run is synchronous and the read model
  has no in-flight counter, so there is no `Importing` state to draw. The
  frame's `importing 12 of 40 · cancel?` meta is not drawn; the queue row
  prints the last run's counts instead.
- **The Garmin queue row is only drawn when there is something to say**: a
  `notConfigured` record with no run draws the tile (with `Not configured`)
  and no queue row, so the queue's empty line is not suppressed by a
  placeholder row. The row carries no `data-ride-id` and no action.
- **The proposal dialog's `Decline` keeps the stored value** and the screen
  re-renders the record the core answers; the entry row disappears because
  the core's declined proposal carries the remote identity and is not offered
  again (BE-84). A refused accept stays in the open dialog with the refusal
  line.
- **The dialog prints the proposal's source as the destination's display
  name** (`Intervals.icu`) through the same `athleteValueSourceLabel` the
  record line uses; `default` / `local` print `Default` / `Local` (the
  catalogue).
- **No credential is rendered anywhere** on the tile, the queue row or the
  dialog: the Garmin record carries no key (BE-83/84 keep the secret in the
  keystore), and the fixture's dummy key never enters a DTO.

Tests: `src/screens/SyncAthleteValues.test.ts` (the direction, record and
proposal helpers; the control's labels, active segment and hidden block; the
`metadata` switch + direction + read chain on `Two-way`; `Off` making no read;
the active-segment press ignored; the busy guard with a pending answer; the
action error on a refused direction; a failed run's redacted reason; the
dialog's value, meta, both conflict sides, statements and note; `Accept` /
`Decline` through the commands with the record following; a refused accept
staying open; close and Escape writing nothing; no dialog without a proposal;
the Garmin tile's state word, tone and identity line, its queue row's meta,
the failed state, neither without a record, the `notConfigured` tile with no
row and the wide composition),
`src/lib/athleteValueDialog.test.ts` (the overline, meta, conflict sides,
newer/winner words; the composition, hidden conflict, hidden note, the three
actions, the failure line and `busy`, `clear()`),
`tests/sync-screen-css.test.ts` (the athlete block, the raised control track,
the 44 px proposal row on the brand token),
`tests/sync-sheets-css.test.ts` (the athlete-value dialog stylesheet: no
colour literal, resolved tokens, no font-size literal, no `@media`,
`[hidden]`, the 44 px action row, the value / conflict / failure rules),
`src/fixtures/transport.test.ts` (the command list),
`e2e/sync-athlete-values.spec.ts` (compact 390: the block, the active
`Download` segment on the floor, the record line, the entry row opening the
dialog with the conflict statement, `Accept` updating the record, the Garmin
tile and its queue row; `Decline` keeping the stored 250 W; wide 1440: the
block, the control on the floor, the tile at 56 px, the dialog open with no
layout violation), `e2e/sync.spec.ts` + `e2e/routes.spec.ts` +
`e2e/sync-disconnect.spec.ts` (the ride-row counts scoped to
`sb-queue-row[data-ride-id]`, the three destination tiles),
`crates/sb-app/tests/garmin_import.rs` (the Garmin record per state, the last
run's counts, the audit filter), `crates/sb-ipc/tests/sync_core_contract_json.rs`
+ `sync_surface_mapping.rs` + `sync_probe_json.rs` + `diagnostics_contract_json.rs`
+ `ts_export.rs` (the goldens, the DTO mapping, the exported type names) and
`apps/laptop/src-tauri/tests/athlete_values_surface_service.rs` (the shell:
`sync_status` carrying both records, the direction command's composition, an
unknown word refused, the run proposing without writing the stored FTP, the
accept writing it, the decline leaving it, the Garmin record per state).

## Android edge-to-edge safe area — the UI contract (issue 430, card t_8fa66706)

The phone shell calls `enableEdgeToEdge()` (targetSdk 37), so every screen
draws under the status bar and the gesture bar. Operator finding on v0.1.20:
the Setup heading sat behind the status bar and the bottom action bar behind
the gesture bar. This is the UI half of #430; the Kotlin WindowInsets bridge
is the Android card directly behind it (`t_395e53df`, `Closes #430`).

| Piece | Where | What it is |
|---|---|---|
| Viewport | `index.html` | `viewport-fit=cover` in the viewport meta (without it the WebView reports no safe area at all) |
| Contract vars | `src/theme/base.css` (`:root`) | `--sb-inset-top: max(env(safe-area-inset-top, 0px), var(--sb-android-inset-top))`, `--sb-inset-bottom: max(env(safe-area-inset-bottom, 0px), var(--sb-android-inset-bottom))` — the contract names are the maximum of Chromium's `env()` safe area and the Android source variables (`--sb-android-inset-*`, 0 px default) the Kotlin bridge writes inline on `<html>` (issue 457: max, not sum — no double padding and no 0 px write that erases a real `env()`); an inline `--sb-inset-*` (tests, future surfaces) still wins — plus `--sb-viewport-block: calc(100dvh - var(--sb-inset-top) - var(--sb-inset-bottom))` |
| Shell | `src/app.css` (`.sb-app-shell`) | `padding-block-start: var(--sb-inset-top)`, `padding-block-end: var(--sb-inset-bottom)`: the one place the system bars are reserved, for every screen; the canvas fill still reaches the frame edges |
| Compact footer bars (ISSUE-546) | `src/lib/compactFooterBar.css`, `src/lib/tabBar.css` | the pinned compact footer bar (Summary, Pre-ride check, Pair, Setup, Diagnostics, Workout, phone tab bar) reaches the viewport bottom: `position: sticky; inset-block-end: 0` pins the border box to the screen edge, a transparent `border-block-end: var(--sb-inset-bottom) solid transparent` keeps the controls clear of the gesture band and paints the surface fill through it (background-clip default border-box), and a matching `margin-block-end: calc(var(--sb-inset-bottom) * -1)` keeps the flow footprint and every caller's padding box (controls) unchanged. The 56 px phone tab bar adds the inset to its `block-size` (`calc(56px + var(--sb-inset-bottom))`) so the border never shrinks its slots; `[data-layout="wide"]` resets pin, margin, border and fill |
| Full-height screens | `src/screens/{ChooseWorkout,Workout,PreRideCheck,Summary}.css` | `min-block-size: var(--sb-viewport-block)` instead of `100dvh`: a `100dvh` screen inside the padded shell overflows the viewport by both insets and pushes its pinned footer back under the gesture bar |
| Shell guard | `src/app.test.ts` | boot, navigation and layout switches never clear or overwrite the two inline custom properties on `<html>` |

**Contract with the Android card (part 2):** `SafeArea.kt` installs the
WindowInsets listener on the activity's **decor view** (issue 457; it is the
view that receives the window insets and dispatches them unchanged while
`decorFitsSystemWindows` is false), returns the insets unconsumed, reads
`WindowInsetsCompat.Type.systemBars() | Type.displayCutout()` and calls
`document.documentElement.style.setProperty('--sb-android-inset-top', '<N>px')`
/ `'--sb-android-inset-bottom'` on every inset change. The first document is
covered by a JS interface (`window.__sbSafeArea`) plus one value-independent
document-start script that pulls the current values (issue 457: the insets
can only arrive after the decor is attached, which is after the first
`loadUrl`); every later change goes in through `evaluateJavascript`. The page
side takes `max(env(), var(--sb-android-inset-*))`, so neither source can
erase the other and nothing is counted twice. `env(safe-area-inset-*)` alone
is not enough: Android WebView before M144 reports 0 unless it is fullscreen
(ionic-team/capacitor#8651, tauri-apps/tauri#14240, both cited in #430). On
every surface without a safe area both sources are 0 px, so desktop (laptop
shell, Playwright's 390 x 844) is unchanged. Diagnostics log under the logcat
tag `StatsBikerSafeArea` (attach environment, system-bar/cutout/union insets
per change, WebView arming order — never in the UI).

**ISSUE-546 (operator finding 2026-12-29 on v0.1.25):** the pinned compact
footer bar used to stop at `--sb-inset-bottom` above the screen edge, so the
gesture band below it showed the shell canvas — "the footer has room UNDER
it". The shared `.sb-compact-footer-bar` rule now locks the bar to the viewport
bottom: the sticky offset is `inset-block-end: 0` (sticky pins the border box
to the screen edge — Chromium measures the offset against the border box, not
the margin box), the controls stay clear of the gesture band through a
transparent bottom border of `--sb-inset-bottom` (the surface fill paints
under it), and a matching negative `margin-block-end` keeps the flow footprint
and every caller's padding box unchanged. The shell's
`padding-block-end: var(--sb-inset-bottom)` stays (no double padding: the
border box lands inside the band the shell reserved). Only the fixed 56 px
phone tab bar required a caller-side term
(`block-size: calc(56px + var(--sb-inset-bottom))`); the `BottomBarTwoAction`
hosts, the screen footers (Summary, Pre-ride check) and the wide
`[data-layout="wide"]` reset are unchanged / reset as before.

**Recorded follow-ups (out of this card, no new cards):**
- Fixed-position overlays are laid out against the viewport, not the shell:
  the phone export/backup sheets (`position: fixed; inset: 0` with the card at
  the bottom) and the row menus can still end under the gesture bar once a
  real inset exists; they need the same two variables in their own padding.
- The wide (≥ 1200 px) `LaptopShell` is `block-size: 100dvh`: on a wide
  device that reports insets it would overflow by both bands; it needs the
  same `--sb-viewport-block`.

Tests: `tests/safe-area.test.ts` (`viewport-fit=cover` + the NFR-63 device
width, the two inset names and the `env()` 0 px fallback in `base.css`, the
derived `--sb-viewport-block`, and the four full-height screens using it
instead of `100dvh`), `tests/base-theme.test.ts` (the `:root` values),
`tests/app-shell-css.test.ts` (the shell padding and no `env()` in `app.css`),
`tests/{pre-ride-check,summary-screen,workout-screen}-css.test.ts` (the
changed viewport floor), `src/app.test.ts` (the inline custom properties
survive boot and navigation), `e2e/safe-area.spec.ts` (390 x 844: nothing
reserved without insets; Setup heading moves down by the top inset and
Continue ends above the bottom band; Home tab bar above the band; Ready-to-
ride keeps GO in the frame with no document scroll; layout gate clean in both
states).

## Imported templates in the library — source, source removed, the refused count (UI-50, v0.4 implementation plan order 53)

The chooser list (02 Choose workout / L01 Workouts) marks an imported template
with its source and a `source removed` state, offers the Intervals.icu import
control only while the `template/library download` switch is on, and reports a
run's refused workouts as the **count only** dialog (WKT-13's shape). Ungated
(Q44 = a: no release gate); BE-86's run is on `main`.

| Piece | Where | What it is |
|---|---|---|
| Contract | `crates/sb-ipc`, `ui/src/ipc.generated.ts` | `WorkoutSummaryDto` gains `importSource: string \| null` (`intervals` for an imported template) and `sourceRemoved: boolean`; `WorkoutLibraryDto` gains `importEnabled: boolean` (the `template/library download` switch); new `WorkoutImportRunDto { total, added, updated, keptEdited, unchanged, removed, restored, refused, stop }` (the BE-86 run; `refused` is a count only, `stop` is the `WorkoutImportStop` word or `null`); `library_dto_with_imports` + `LibraryImports` / `LibraryRowImport` take the provenance keyed by template id, `library_dto` keeps its signature and reads as no imports; `workout_import_run_dto` maps the run; goldens `workout_import_run_dto.json`, `workout_library_imported_dto.json`, and the two library goldens carry the new fields; `ipc.generated.ts` regenerated (`export_ts`) |
| Shell | `crates/sb-shell-core/src/{service,commands,lib}.rs`, `crates/sb-adapter-store/src/templates.rs` | `workout_library` reads the import provenance from the template files' `import` blocks through the new read-only `TemplateFolder::open_existing_in_data_dir` (no directory, no seed — a read has no side effect) and the `template/library download` switch; `import_workouts_now {}` → `WorkoutImportRunDto` over BE-86's `Shell::import_workouts_now` seam, and the seam reloads the in-memory library from the folder after the run (a running ride is never rebuilt), so the next library read lists the imported rows and a `source removed` mark without a restart; command registered in `generate_handler!` (`check-command-registry.py` green, 88 commands) |
| Screen | `src/screens/ChooseWorkout.ts` / `ChooseWorkout.css` | the import control (`sb-button-secondary`, `Import from Intervals.icu`) is attached above YOUR WORKOUTS **only** while `importEnabled` is true and removed otherwise, so no import control exists in the DOM with the switch off; an imported row renders a provenance line (`__provenance`, `data-import-source`, `data-source-removed`) with the source word and, for a deleted source, the `Source removed` state word in the `status.warning` tone — compact rows and the wide L01 row alike; a refused run opens its own scrim + `DialogForm`: `Could not load 2 workouts` over `2 of 9 workouts` (M = the source's delivered total), one `OK`, never a per-workout reason; a failed call is the screen's read error with Retry; a second press while a run is in flight is ignored; both dialogs keep their actions on the 44 px floor at analysis density and the import control does too |
| Copy | `src/copy/strings.ts` | `screens.chooseWorkout.importLabel` (`Import from Intervals.icu`), `importSources.intervals` (`Intervals.icu`), `sourceRemoved` (`Source removed`), `importRefusal.*` (`Could not load`, `workout`/`workouts`, `of`, `OK`) — count words singular/plural; the counts and source words are data |
| Fixtures | `src/fixtures/transport.ts`, `tests/fixtures/workout-library.json`, `workout-library-imported.json`, `workout-import-run.json`, `workout-import-refusal.json` | the default library carries `importEnabled: false` and `importSource: null` / `sourceRemoved: false` on every row; the new `imported` set (`?route=choose&fixture=imported`) has the switch on, two imported rows (one `sourceRemoved: true`) and an `import_workouts_now` answer of 2 refused of 9; `import_workouts_now` in the default table answers a clean run |

**Recorded conflicts / deviations:**
- **The refusal dialog reuses WKT-13's copy shape** (`Could not load N …`
  over `N of M …`) with `workouts` as the unit: WKT-13's `M` is a template-file
  count, here `M` is the run's `total` (the structured workouts the source
  delivered). The dialog stays count-only — no workout name, no reason
  (WKT-13 dropped the per-file reason on 2026-12-12; SYNC-17 says the refusal
  is reported the same way).
- **An imported row sits under YOUR WORKOUTS**: BE-85's conversion sets no
  `slotMinutes` and `starter: false`, so WKT-27's partition puts it there (a
  template not bound to a time slot). No frame draws an imported row — the
  library list is a signed-off v0.1 surface (the card's gate) and Penpot is
  off; the provenance line uses the existing caption token and the status
  warning tone.
- **No new design strings for the stop words**: a run that stops early
  (`stop`: `switchOff`, `noCredential`, `credentialRejected`, `authRejected`,
  `rateLimited`, `failed`) leaves the library list as the core answered —
  nothing refused, no dialog.

**Recorded follow-ups (out of this card, no new cards):**
- `follow-up:` a template copy / delete surface does not exist for any
  template yet (WKT-14: no in-app editor); imported templates are ordinary
  library files, so nothing is special-cased here — the copy/delete/preview
  surface is its own card.
- `follow-up:` the stop word of an early-stopped import run has no on-screen
  message on the library; the DTO carries it (`stop`) for the sync screen to
  surface.

Tests: `crates/sb-ipc/tests/workout_import_json.rs` (run DTO golden + every
stop word, `library_dto_with_imports` provenance golden and the no-provenance
default), `crates/sb-adapter-store/tests/imported_templates.rs` (the read-only
folder creates and seeds nothing), `apps/laptop/src-tauri/tests/workout_import_service.rs`
(`the_library_read_marks_imported_rows_with_their_source_and_the_source_removed_state`
over the real store, folder and fake server), `src/screens/ChooseWorkout.test.ts`
(the source word, the `Source removed` state, wide rows, no import control
with the switch off, the import run + library re-read, the count-only dialog
singular/plural, late answers dropped, a failed call as the read error),
`src/fixtures/transport.test.ts`, `e2e/imported-templates.spec.ts` (compact
390 and wide 1440: provenance, the import control, the refusal dialog, the
switch-off default set, the NFR-63 six-width gate).

## Setup numbers — editable Stepper (issues 432 + 433, operator findings 2026-12-26; issue 460 finding 9)

Operator (Android v0.1.20): *"Max HR looks off."* and *"Idk, why i need to
click 'SET' after once set i cannot change the value with a text-box. This is
needed. Same for FTP i do not want to spam '+' 100 times."* Both blocks of
`YOUR NUMBERS` are now one control: the contract `Stepper` in a new opt-in
editable mode, so the FTP value and the max-HR value can be typed at any time
(also after a value is stored), the ± cells step beside the field and the
`Set` cell (or Enter in the field) committed it. **Issue 460 finding 9 removed
the `Set` cell**: a typed value now applies on its own after a ~500 ms pause
(`SETUP_COMMIT_DEBOUNCE_MS`), Enter and blur commit at once and drop the
pending pause, ± still steps immediately and drops the pause, and partial or
non-numeric text writes nothing and prints nothing while the athlete is still
typing. An out-of-range whole number shows the inline message only once the
pause has run out (no message spam).

| Piece | Where | What it is |
|---|---|---|
| Component | `src/components/Stepper.ts` / `Stepper.css` | Opt-in props, all defaulting to the contract anatomy: `editable` (the value slot is a native number field, `inputmode="numeric"`, `value` may be a string incl. `""` = no value so both cells stay off), `set-label` (one more 44 x 44 cell `Set` appended to the control group while non-empty; emits `sb-action { name: setName }`; Setup no longer passes it — issue 460 removed the cell from the screen, the opt-in prop stays for other editable steppers), `set-name` (default `set`), `input-label` (field aria-label, falls back to `name`, then `label`), `disabled` (field + every cell off). The field is drawn as the cells are — `border: 0`, `border-radius: var(--radius-md)`, `background-color: var(--color-bg-subtle)` — at `--type-metric-medium` 32/600 over the 36 px line box. The step cells get `flex: 0 0 auto` so they keep 44 px beside a growing field. `parseStepperText` accepts a whole number of at most six digits only |
| Screen | `src/screens/Setup.ts` / `Setup.css` | Both blocks call `applyProps` with `editable: true`, `inputLabel` (`FTP in watts` / `Max heart rate in bpm`), `disabled: #maxHrBusy` on max HR (no `setLabel` / `setName`: issue 460 removed the `Set` cell and the `setupFtpSet` / `setupMaxHrSet` actions). FTP draft `#ftpDraft`, max-HR draft `#maxHrDraft` (`null` = show the stored value); `parseFtpDraft` = whole watts 150–400 (WKT-16, WKT-16's bounds stay invisible), the refusal text is the Settings dialog's `screens.settings.ftpDialog.invalid`; max HR uses `parseBpmDraft` / `screens.setup.numbers.invalidBpm`. Each `input` event restarts the ~500 ms pause (`onFtpInput` / `onMaxHrInput`); after it a whole value in range and different from the last written/stored one commits, a whole value outside the range shows the inline message, partial or non-numeric text writes nothing and prints nothing. Enter/blur flush at once (`flushFtpDraft` / `flushMaxHrDraft`); ± drops the pause and uses a valid draft as its base; a refused write drops the draft back to the stored value. Steps and typed commits go through `writeFtp` (`save_settings { patch: { ftpW } }`) and `writeMaxHr` (`save_max_hr { request: { bpm } }`, source `measured`). The screen-drawn max-HR entry (input, `bpm` span, `Set` button) and its CSS are gone. The caption line keeps its reserved height (`calc(var(--type-caption) * 1.2728)`) while its text is empty so both blocks share one height in every state |
| Copy | `src/copy/strings.ts` | `screens.setup.numbers.ftpAria` (`FTP in watts`); the existing `maxHrAria`, `invalidBpm` are reused (`set` is removed with the `Set` cell — issue 460) |
| Tests | `src/components/Stepper.test.ts`, `src/screens/Setup.test.ts`, `tests/setup-css.test.ts`, `e2e/setup.spec.ts` | Stepper editable mode (field, attr/aria fallbacks, empty value = both cells off, input event → value attr + bounds, Set action + default name, disabled, reflection, CSS look, `parseStepperText`); Setup (fake timers: a typed FTP/max-HR value writes once after the ~500 ms pause, partial texts write nothing, out-of-range numbers show the message only after the pause and write nothing, Enter/blur flush, ± drops the pause and steps from the draft, pending/busy/token guards, unmount cancels the pause, refused write reverts, `parseFtpDraft`); e2e: the typed text applies through the harness after the pause (no `Set` cell), the invalid FTP message and the geometry walk below |

**Recorded conflicts / decisions:**
- The contract `Stepper` is extended (opt-in props only, existing screens render
  byte-identical DOM) instead of drawing a second stepper in the screen — the
  operator's "do not build components twice" and the card's "align the max-HR
  block to the FTP stepper" both point at one component. The editable field
  and the `Set` cell carry the filled `color.bg.subtle`/`radius.md` cell look
  the component recorded on 2026-12-20 (departure from style-guide §16's
  outlined stepper cell).
- **Issue 460 finding 9 removed the `Set` cell** without touching the contract:
  `Stepper` only appends the cell while `set-label` is non-empty, so Setup
  simply stops passing `setLabel` / `setName` (`SETUP_ACTIONS.ftpSet` /
  `maxHrSet` and `screens.setup.numbers.set` are gone). No fork of the
  component.
- DSN-08 draws no field at all inside the stepper; the field occupies the
  value slot (the previous screen card reached its typed entry by hiding the
  stepper when no max HR existed).
- The empty caption line is reserved so the two blocks keep one height also
  when the `defaults to 200 W` caption has cleared (the caption text still
  clears on the first confirmed value, as before).

**Playwright geometry (both blocks, both states, 390 / 600 / 768 / 1200 px):**
blocks 80.0 / 80.0 px · value cell top 18.0 / 18.0 · label bottom 14.0 / 14.0 ·
caption top 66.0 / 66.0 at every width and for `setup-rows` (max HR set) and
`first-run` (max HR unset); no horizontal overflow (`scrollWidth - innerWidth
<= 0`). Screenshots: `docs/penpot/exports/issue-432-433-setup-before-390.png`,
`issue-432-433-setup-390.png`, `issue-432-433-setup-first-run-390.png`,
`issue-432-433-setup-1440.png`.

## Per-provider Sync sections — key/token, options and Disconnect per provider (issue 455, Operator findings 1-4)

- One `section.sb-screen-sync__provider[data-destination]` per provider —
  Intervals.icu, Strava, Garmin Connect — under the `Destinations` overline.
  Each section owns its destination row (name, state word with tone bubble and
  spinner, `synced HH:MM` / the newest upload's identity / `Pull-only · JSON,
  FIT`), its credential line (`API key` / `OAuth access token` / `Personal API
  key`, `Save key` / `Replace key` or `Save token` / `Replace token`) and its
  own `Disconnect`. A provider the status does not carry is not drawn.
- Each provider's options hang INSIDE its own section: Intervals.icu keeps
  ATHLETE VALUES and the `Ride upload` switch, Strava its
  `Field mapping · Strava · 3 of 4` entry (and its sheet), Garmin Connect has
  neither (pull-only). The old global credential line, the global Field mapping
  entry, the ATHLETE VALUES block and the upload switch are gone from the
  content flow.
- Connect: `Save key` / `Save token` calls `set_credential { destination, apiKey }`
  for that provider only, closes the dialog and probes it via
  `probe_credential { destination }`; `accepted` keeps the answered status,
  `rejected` shows `HTTP 401 · Paused · ••••` and the `failed` state word in
  that row, a network/other failure the `failed` word plus the redacted reason
  on the action-error line — the other providers' rows stay untouched.
- The one global bottom `Disconnect` footer (UI-41, ISSUE-438) is removed;
  each section carries its own `Disconnect · N rides unsynced` (from that
  destination's queue count; hidden while it holds no credential) opening
  `<sb-disconnect-sheet>` scoped to the provider: title `Disconnect
  Intervals.icu?` / `Disconnect Strava?` / `Disconnect Garmin Connect?`, that
  provider's counts and its own footnote, confirm calls
  `disconnect { destination }`.
- Credential dialog copy per provider (`credentialCopyOf`): label, title,
  purpose, field label/placeholder, rejected line and action words; only
  Intervals.icu's dialog offers `Turn sync off` (the `rideUpload` switch).
- Per-destination credential records come from the BE DTO: `SyncStatusDto.credential`
  (Intervals.icu), `SyncDestinationRowDto.credential` (Strava),
  `GarminImportDto.credential` (Garmin Connect) — `state`/`saved`/`lastFour`
  only, never a key character.
- New helpers: `providerOf`, `SYNC_PROVIDERS`, `credentialRecordOf`,
  `credentialLineLabel`, `credentialSaveLabel`, `credentialReplaceLabel`,
  `credentialCopyOf`, `disconnectTitle`, `disconnectFootnote`,
  `destinationCounts`, `destinationStateOf`, `displayedDestinationState`.
- The e2e specs scope their selectors per
  `section.sb-screen-sync__provider[data-destination=…]` (Playwright strict
  mode); the Garmin queue row is `.sb-screen-sync__garmin-row` and no longer
  carries `data-destination` (that attribute names one provider section).
- Tests: `src/screens/SyncProviders.test.ts` (new, per-provider sections,
  connect/probe/disconnect, helpers), the updated `Sync.test.ts`,
  `SyncDisconnect.test.ts`, `SyncFieldMapping.test.ts`,
  `SyncAthleteValues.test.ts`, `lib/disconnectSheet.test.ts`,
  `ipc.test.ts`, `fixtures/transport.test.ts`,
  `tests/sync-screen-css.test.ts`, `tests/compact-footer-bar-css.test.ts`,
  `e2e/sync.spec.ts`, `e2e/sync-disconnect.spec.ts`,
  `e2e/sync-athlete-values.spec.ts`, `e2e/routes.spec.ts`,
  `e2e/safe-area.spec.ts` and the new `e2e/sync-providers.spec.ts`.
- Recorded conflicts: the `12 Sync` master draws one global `action-disconnect`
  footer and the Strava/Garmin tiles without their own controls; issue 455 and
  the review's target design replace that with one section per provider. The
  DTO still carries no per-destination conflict count beyond the queue rows —
  `destinationCounts` counts the Strava/Garmin queue rows for their sheets,
  Intervals.icu keeps the status's aggregate `queuedCount`/`conflictCount`.

## Unfinished-ride offer at the top + gated start paths (issue 462, finding 11)

A ride a crash or kill left unfinished is recovered at shell start (DATA-01,
BE-27); `go` and `start_free_ride` refuse with `AppError::UnfinishedRide`
("an unfinished ride (<id>) is waiting: resume it or start fresh") until the
athlete resumes it or starts fresh. The UI makes that a visible blocking state
on every start path; the core's refusal stays the backstop unchanged.

- **One shared block** `<sb-unfinished-ride-offer>`
  (`ui/src/lib/unfinishedRideOffer.ts` + `.css`, non-contract like the tab bar
  and the menu): the copy (`components.unfinishedRideOffer.title/body/resume/
  startFresh`), the surface box and the two contract `ButtonSecondary` actions
  emitting the bubbling `sb-action` `resume` / `startFresh`. The `ride-id`
  prop reflects the waiting ride id (`data-ride-id` for e2e). The buttons never
  call a command: the screen that mounts the offer re-emits the same routed
  actions Home always emitted (`resume` → `{ route: "workout", rideId }`,
  `startFresh` → `{ route: "choose" }`), so the shell keeps its one handler.
  The module also carries `fetchUnfinishedRideId()` (the tolerant
  `home_state().unfinishedRideId` read the start screens make on mount) and
  `unfinishedRideIdFromError()` (reads the ride id out of the core's
  refusal text — `ErrorDto` carries no code).
- **01 Home** (`screens/Home.ts`): the offer is the FIRST block of the body —
  offer → actions → planned → devices — and while it waits the start entries
  are inoperable: `Start workout` disabled, `Free ride` disabled (and absent,
  `canFreeRide` is already false), the planned tile carries no action.
- **The start screens** (`ChooseWorkout`, `PreRideCheck`, `RideStart`,
  `FreeRideStart`) each read `home_state` on mount (tolerant: a failed read
  counts as "none waiting") and, while `unfinishedRideId !== null`, show the
  offer in place of their selectable content — no library rows / detail /
  `Choose` (wide footer primary hidden; ISSUE-458's phone tab bar stays), no
  plan / mode control / devices / GO (footer hidden, GO disabled), no option
  cards (the `ride` tab bar stays), no countdown / `Start` — and emit no
  `openWorkout` / `choose` / `set_repeats` / `importWorkouts` / `go` / `mode` /
  `ftpDecrease` / `ftpIncrease` / `chooseWorkout` / `freeRide` /
  `startCountdown` action. A stray action is dropped.
- **The shell** (`app.ts`): `#unfinishedRideId` remembers the waiting ride
  (`home_state` read right before a start command, or the ride id in the core's
  refusal). `runGo` and `runStartFreeRide` read `home_state` first: a waiting
  ride never reaches `go` / `start_free_ride` — the shell routes Home, whose
  offer is visible at the top (already on Home → the screen is re-mounted for
  a fresh read). A racing refusal (`unfinishedRideIdFromError`) becomes the
  same offer, never the shell error state. `runResumeUnfinishedRide` clears the
  marker and lands on `workout`; `runStartFresh` clears it and, when already on
  the gated chooser, re-mounts the screen so its `home_state` read lets the
  library through (otherwise it navigates to `choose` as before).
- **Boot flow**: a deep link to `choose` / `preRide` / `rideStart` /
  `freeRideStart` boots into the gated screen showing the offer; Home boots
  with the offer above the actions. No raw `unfinished ride … is waiting`
  message reaches the shell error state from these paths.
- **Fixtures**: `ui/tests/fixtures/home-state-unfinished.json` (the default
  home DTO with `unfinishedRideId: "ride-2026-12-15-01"`, `canFreeRide: false`)
  and the `unfinished` fixture set (`?route=home&fixture=unfinished`), whose
  harness answers `home_state` from a remembered ride id and clears it after
  `resume_unfinished_ride` / `start_fresh` (like the core). `FIXTURE_SETS`
  gained `unfinished`; `fixtureUnfinishedRideId()` is exported for the tests.
- **Tests**: `Home.test.ts` (block order, disabled entries, offer actions),
  gate tests in `ChooseWorkout.test.ts` / `PreRideCheck.test.ts` /
  `RideStart.test.ts` / `FreeRideStart.test.ts` (offer shown, no command, no
  start action; wide compositions; tolerant read), `app-live.test.ts` (GO and
  `start_free_ride` blocked, racing refusal → offer, Start fresh re-read,
  Resume from a gated chooser), `fixtures/transport.test.ts` (the `unfinished`
  set), `tests/border-fill-css.test.ts` (the moved box), and the e2e
  `e2e/unfinished-ride.spec.ts` (Home top offer, gated Workouts tab + Start
  fresh reload, deep-linked pre-ride/Ride start/free-ride step, wide chooser,
  Resume into the ride).
- Recorded: the `AppError` variant is `UnfinishedRide(String)` (the review
  note's `UnfinishedRideWaiting`); `ErrorDto` has no error code, so the shell
  matches the refusal text. The offer keeps the existing secondary-secondary
  button pair (the view keeps its one primary on `Start workout`).

## Settings hub in five sections + pref rows (issue 497)

Design source: the UI/UX pass comment on #497 (based on `docs/penpot/dsn-08`),
the 09/L07 master, `docs/style-guide.md` §20 rule 7 and
`docs/design-system/component-contract.json` (`pref-row-phone`, `pref-row-wide`).

- **Five labelled sections** (`section.sb-screen-settings__section`
  `data-section="athlete|devices|sync|privacy|app"`, `aria-labelledby` ->
  `<sb-section-label id="sb-settings-section-<key>">`): ATHLETE holds the five
  value/display cards of one `sb-settings-card` template; DEVICES holds the
  `Paired devices` and `Cluster` rows (the `Connection log` row was removed
  2026-12-29, #411 — the per-ride log is one entry under `Diagnostics` only);
  SYNC holds one row
  per destination (Intervals.icu, Strava, Garmin Connect; `SYNC_PROVIDERS`
  order, `credentialSummaryText`) plus the DSN-08 decision 8 note
  (`screens.settings.sections.syncNote`); PRIVACY & DATA holds the `Retention`
  row and the value-less `Backup & restore` row (issue 677: the row opens the
  Backup & restore dialog); APP holds the `Diagnostics` and `Setup` rows. A
  section whose rows are all hidden hides whole (never an empty overline).
- **Two new contract components** (`cmp / pref-row-phone` 358x48,
  `cmp / pref-row-wide` 1152x56; baseline entries removed):
  `ui/src/components/PrefRowPhone.ts/.css`, `PrefRowWide.ts/.css` share
  `ui/src/lib/prefRow.ts` (`PrefRowBase`: label/value/action props with the
  ListTile button semantics — `role="button"`, `tabindex="0"`, click / Enter /
  Space emit one bubbling `sb-action`). The row is the control: the old card
  buttons, their verb labels and the five captions (`remembered devices
  reconnect at app start`, `Devices on this WLAN`, `Build, app facts, ...`,
  `The first-run step and the athlete values`, the connection-log rule) are
  gone from the hub; the connection-log rule line moved into the export dialog
  (`screens.settings.connectionLogDialog.rule`), the sync sentence is the SYNC
  footnote. All `SETTINGS_ACTIONS` names, dialogs, flows and routes are
  unchanged; the rows emit the same names the buttons did and focus returns to
  the row that opened a dialog.
- **`SettingsCard`**: the title is an `h3` 15/600 (`color.text.primary`, line
  height 1.4667) instead of a second `SectionLabel`; `lines` and
  `credential-state` (issue 456) were removed with the Sync card; geometry
  unchanged.
- **Row rebuild on layout switch**: `createRowSet()` builds the eight rows as
  `sb-pref-row-phone` (compact) or `sb-pref-row-wide` (wide, meta/chevron never
  rendered); `applyLayout` rebuilds them when `data-layout` flips. The last
  visible row of each group gets `data-last` (no divider). The wide ATHLETE
  card pairing is pinned once in `Settings.css` (`grid-column` / `grid-row` for
  `athlete-name` across the raster, `ftp` | `max-hr`, `power-zones` | `zones`),
  never left to grid auto-flow.
- **Value shortening**: the connection-log row this hub once carried printed
  `<N> entries · <DD Mon>` (`14 entries · 16 Dec`); since #411 that wording and
  its helpers live on the Diagnostics screen (`diagnosticsConnectionLogText`).
- **Recorded conflicts**: the phone master draws the chevron at 16/400 but the
  type scale has no 16 px step — `PrefRowPhone.css` uses `var(--type-body)`
  (15 px) for the glyph. The wide row keeps the master's hidden meta and
  chevron (not rendered). `SIGNALS` stays reserved (no WKT-21 switches exist).
  The hub's rows are 48/56 px including the 1 px divider (`min-block-size`
  `space-7` / `space-7 + space-2`).
- **Tests**: `PrefRowPhone.test.ts`, `PrefRowWide.test.ts` (DOM + stylesheet
  contract), `Settings.test.ts` rewritten for the five sections / 6 cards /
  8 rows / row rebuild / per-destination credential state, cluster + app tests
  updated, `tests/settings-css.test.ts` rewritten, and the e2e suite
  (`settings`, `capabilities`, `cluster`, `routes`, `sync-disconnect`,
  `diagnostics`, `setup`) on the new selectors plus the 358x48 / 1152x56 row
  box checks. Follow-up screens (not in this PR): Setup, Devices, Sync,
  Cluster, Diagnostics sub-surfaces.

## Start deadline (#507, F1) — `Starting…` never stands alone

- **The hang**: `boot()` awaited `capabilities()` → `athlete_settings()` →
  `setup_state()` with no bound (`invoke()` has no timeout) and returned
  silently on a superseded/disconnected token. An IPC answer that never
  arrives left `data-boot="pending"` and the quiet `Starting…` line up forever,
  with no error and no way out but leaving the app.
- **The deadline**: one `BOOT_DEADLINE_MS` (8 s) per boot. Each read is raced
  against it; past it the existing error state shows with `Retry`
  (`retryable: true`) and its message names the read that never answered
  (`the start did not finish within 8000 ms — athlete_settings did not
  answer`), the same read as the details block's `Action:` line. Number: the
  shell's own bounds are `STARTUP_BUDGET` 0.5 s + `STARTUP_WAIT` 2.5 s per
  command (`crates/sb-shell-core/src/startup.rs`), so 8 s sits above even three
  full waits in a row; the measured normal boot in the harness (three reads,
  fixture transport, happy-dom) is 6 ms.
- **Diagnosis on the device**: while the hint is up the shell root carries
  `data-boot="pending"` and `data-boot-step="<pending read>"` (updated as the
  boot advances); the deadline error names the same read. No new screen, no
  start animation (#508).
- **Superseded boots**: a newer boot ends the older one's deadline, so the
  older boot stops at its pending read without touching the hint, the error
  state or the newer boot's route. `#fail` no longer carries its own
  stale-token check — every caller checks `#bootToken` and a superseded boot
  never fails (dead code that the old silent-return path used to cover).
- **Tests**: `app-boot.test.ts` — deadline during `athlete_settings` (hint
  pending with `data-boot-step`, error + `Retry` at 8 s, `Retry` boots again),
  deadline during `setup_state`, a boot superseded by a newer one, and the
  normal boot keeping the 300 ms hint and leaving no timer behind.
  `app-live.test.ts`'s `flush` default goes 20 → 30 turns: the deadline race
  costs one microtask turn per start read.

## Start surface with the app logo (#508, F1.1) — the quiet line becomes the start screen

- **What replaced what**: the bare `<p class="sb-app-shell__boot-hint">Starting…</p>`
  (issue 281) is now `.sb-app-shell__start` — the brand plate (`<img alt="">`,
  96 px = `calc(var(--space-8) * 1.5)`), the app name `StatsBiker` (`app.name`,
  `--type-title-screen` 24/600, line-height 1.25) and the `Starting…` line
  (`app.boot.starting`, 13/400) with the shared `.sb-spinner` 16 px ring in
  front of it (`createSpinner("sb-app-shell__start-ring")`, 8 px gap). Same
  300 ms gate (`data-boot="pending"`), same `data-boot-step` diagnosis. No new
  string, no new component, `check-component-coverage.py` untouched.
- **Composition**: one flex column centred in `--sb-viewport-block`, padded by
  `--grid-margin`, block height 184 px (96 + 32 + 30 + 8 + 18), status line
  `role="status"`, nothing focusable, no background of its own (the shell
  paints `--color-bg-canvas`). Wide is the same composition: **no LaptopShell
  before `#booted`** — `applyLayout` keeps the flat shell for the start
  surface and the failed-start view (no rail, no route title; both come from
  the reads that are still running) and mounts the laptop composition past
  `#booted` as before.
- **Motion**: one new keyframe rule in `app.css`, `sb-start-in` (opacity only,
  `var(--motion-fast)` 120 ms, `var(--easing-decelerate)`), started when
  `hidden` drops (so from 300 ms). The ring keeps its own `sb-spin` turn
  (960 ms) from `lib/spinner.css` — no second ring, no logo pulse. Reduced
  motion comes from the global `base.css` rule (duration `motion.instant`,
  one iteration): the surface snaps in and the ring rests with its brand head;
  no `@media` in `app.css`.
- **Never an overlay**: the surface is a flow sibling of the error view (`no
  position`, `no z-index`); `render()` hides it in the same pass that shows
  the #507 error, so the error and its `Retry` can never be covered.
- **Logo asset**: the icon master `apps/phone/src-tauri/icons/icon.png`
  (512×512, sha256 `f9ce064bc0c9…`, the 512 px render of
  `docs/brand/statsbiker-icon.svg`) is copied byte-identical to
  `ui/src/assets/start-logo.png` and imported as a Vite asset URL — the
  webview cannot read `apps/*/src-tauri/icons/`. The mark is the `#0E1116`
  rounded tile with the `#1F5EFF` arc-and-interval glyph; it is shown
  unchanged, no redraw, no radius, no rim, no filter and does not theme. The
  same SVG drives the Tauri icon sets and every Android launcher mipmap.
- **Tests**: `app-boot.test.ts` (the 300 ms gate + deadline tests moved to
  `.sb-app-shell__start`, new issue-508 describe: child order, `alt=""`,
  shared ring `aria-hidden`, `role="status"`, no focusable child, error state
  never inside the surface, wide pre-boot without `sb-laptop-shell`/rail/
  header and the laptop shell after `#booted`, wide error state outside the
  LaptopShell), `tests/app-shell-css.test.ts` (viewport block, no overlay,
  plate from `--space-8`, one keyframe, no `sb-spin` copy), new
  `tests/app-start-logo.test.ts` (sha256 + 512×512 pin), and
  `e2e/start-surface.spec.ts` (stalled fake bridge: plate 96×96, block
  184 px, centred, 390/320 compact and 1440/1280 wide without a LaptopShell,
  NFR-63 layout gate, and `prefers-reduced-motion: reduce` resting picture
  with zero running animations).
- **Recorded conflicts / out of scope**: no Penpot master exists (Penpot is
  off since 2026-12-20); the Android system splash (`ic_launcher`) is OS
  level; the missing glyph and the non-theming plate are operator decisions.

## Ride-start card buttons across the card width (#511, F4)

- **Cause**: `.sb-option-card__action` (`ui/src/lib/optionCard.css`) is a
  `display: flex` row and the contract button inside it is `display: inline-flex`
  (`ui/src/lib/button.css`); with no flex-grow the button kept its intrinsic
  max-content width (the 200 px button master), so `Choose workout` and
  `Free ride` sat as small pills inside the card instead of spanning it.
- **Fix**: one rule beside the action row — `.sb-option-card__action > * {
  flex: 1 1 auto }`. No literal width, no token change, no component change:
  the one child grows across the action row, which is the card's content box
  (card width − 2 × 1 px border − 2 × space-4 padding). Covers both RideStart
  compositions (compact one column, wide two equal columns). The wide
  FreeRideStart card already stretched its `Start` through its own
  `.sb-screen-free-ride-start__actions > * { inline-size: 100% }` column and
  is left untouched (its `__actions` div is shared with the compact layout, so
  it cannot take the `__action` class without changing compact spacing).
- **Tests**: `ui/tests/option-card-css.test.ts` pins the rule (flex grow, no
  literal width); `ui/e2e/ride-start.spec.ts` measures every option card's
  button against its card box (width = card width − 34 px, left edge = card
  edge + 17 px) at 390, 1200, 1440 and 1920 px, and the shared
  `CARD_INSET_PX` constant replaces the literal 34 the free-ride `Start`
  assertion carried.

## Cluster rows carry their action on the row (#513, F6)

- **Cause**: the cluster screen appended `<div class="sb-screen-cluster__row-actions">` to the row's
  `<li>` beside a full-width row component (`flex: 1 1 100%` in a `flex-wrap: wrap` container), so
  the action bar always wrapped onto a second line — at 390 the NEARBY `<li>` was 358 × 129
  (65 row + 64 bar), at 1440 1087 × 108 (56 + 52). The bar exists only once a device is found, so
  on the screen the button spawned a new row.
- **Fix — the contract rows gained an action slot** (`actionSlot` getter on `ClusterRowPhone` and
  `ClusterRowWide`): a persistent, empty `<div class="…__action">` in the row's trailing area beside
  the state word. The screen appends its `sb-button-secondary` actions there; `render()` never
  clears the slot and `:empty` collapses it, so an action-less row measures as before.
  - Phone row grid: `"dot name trail" / ". meta trail" / "rule rule rule"`; the trail (`state` then
    the action slot) takes an `auto` track and the name/meta column absorbs the width.
  - Wide row: the last (state) track becomes `minmax(min-content, 1.2fr)` and the row names its
    seven areas (`dot name role owns controls fence trail`). The named areas also fix a
    pre-existing drift: a collapsed slot is `display: none`, so auto-placement shifted the cells
    after it one track left — a row with an empty `fence`/`controls` drew its state word one column
    short of the right edge. Every cell keeps its column now (DSN-10 decision 2).
  - NFR-63: the action keeps the 56 px workout control height (44 px floor at analysis density via
    `.sb-screen-cluster__row-action`); at compact widths it takes the dense inline padding
    (`--space-2`), so the text column keeps 78 px at 390 beside `Disconnect` + `Unpair`.
- **Measured** (`?route=cluster&fixture=cluster`, Playwright):
  | | before | after |
  |---|---|---|
  | 390 NEARBY `Pair…` | 358 × 129 (65 + 64), button on its own line | 358 × 81, name 215 px, button 59.8 × 56 flush right |
  | 390 PAIRED `Disconnect` + `Unpair` | 358 × 129 (65 + 64) | 358 × 113, name 78 px (1 line), meta 4 lines, buttons 98.9 / 66.8 inside the row |
  | 390 rows without action | 65 | 65 |
  | 1440 NEARBY | 1087 × 108 (56 + 52) | 1102 × 69, name 242 px, button 75.8 × 44 flush right |
  | 1440 PAIRED | 56 + 52 | 1102 × 69, owns wraps to 2 lines (131.5 px), buttons 114.9 / 82.8 in the state column |
  | 1440 rows without action | 56 | 56 |
- **Docs**: `docs/penpot/master-gaps.md` — the Penpot masters carry no action column and the
  contract json/md is read from Penpot (which is off), so the slot is a code-side addition like
  `DialogForm.bodySlot`.
- **Tests**: `ClusterRowPhone.test.ts` / `ClusterRowWide.test.ts` (slot is persistent across a
  re-render, trail order, CSS contract), `Cluster.test.ts` (the action is a child of the row
  component and the `<li>` has exactly one child), `ui/e2e/cluster.spec.ts` (six-width gate: action
  inside the row box, trailing edge flush, ≥ 44 px, right of the state word, name/meta not clipped,
  action-less rows 64 / 56 px).
- **Recorded deviation**: `cluster-mvp-plan.md` 4.1 names only `Unpair` on a PAIRED DEVICES row and
  `Connect`/`Disconnect` on NEARBY; the screen keeps the existing `Disconnect`/`Connect` + `Unpair`
  pair on a paired row (a paired peer has no NEARBY action, so dropping `Disconnect` would remove
  the disconnect control entirely). Not changed in this card.

## Cluster pairing progress and failure reason (#515, F8)

- **Cause verified on origin/main**: `#enterBusy` only disabled the six cells and the primary (the
  label stayed `Pair`, the catalogue's `enterCode.busy` `Pairing…` was never used); the joiner's
  result was read from `ErrorDto.message` with `lower.includes("cancel" | "invalid" | "expire")`
  and an unknown message went through verbatim; a successful `cluster_pair_with_code` closed the
  dialog without any outcome; every action failure (`cluster_start_pairing`, connect, disconnect,
  unpair) landed in `parts.actionError`, a paragraph at the page foot — behind an open dialog; the
  admitting side had no notice at all until the dialog vanished.
- **Contract**: `ClusterStateDto.pairingOutcome` (`{ state, attemptsLeft, reason }`, issue 515 BE
  PR #526) is the only source of state words now — `refusalForMessage` (message-text matching) is
  gone, replaced by `refusalForOutcome` (a `refused` outcome with reason `data version` /
  `protocol version`) and `pairingOutcomeLine(outcome, side)`.
- **Joining side** (`Enter the code`): primary reads `Pairing…` beside the shared busy ring
  (`createSpinner("sb-screen-cluster__spinner")`, appended to `.sb-dialog-form__primary` after two
  microtask hops like the Pair sheet, ISSUE-272) while `cluster_pair_with_code` runs; the inline
  line reads `Wrong code — try again. 4 attempts left.` (`attemptsLeft`, `1 attempt left` in the
  singular), `The code expired — …`, `The code is no longer valid — …` (cells + primary disabled),
  `Pairing failed` for `failed` / `refused` with another reason / a rejected command; a version
  refusal opens the DSN-13 `Cannot join — data / protocol version` dialog.
- **Admitting side** (code panel): `wrong code` shows the remaining attempts under the code while
  the session runs; when the session ends with a reason the panel stays open with it (`The code
  expired — start a new code to pair.`, `The code was cancelled — start a new code to pair.`,
  `Refused — <reason>.`, `Pairing failed`) and one `Close` (`clusterClosePairing`, sends nothing).
  The operator's own `Cancel` / Escape closes the dialog locally before `cluster_cancel_pairing`
  goes out, so the core's own `cancelled` outcome is never read back as a reason; a failed cancel
  brings the dialog back with its failure line.
- **Action failures at the control**: a failed row action (`connect` / `disconnect` / `unpair`)
  renders an `<li role="alert">` line directly under its row inside the list; a failed
  `cluster_start_pairing` opens the same notice dialog as the version refusal (`Pairing failed`,
  the `ErrorDto.message`, one `Close`, no footer line); a failed `cluster_cancel_pairing` shows in
  the code panel. The page-foot `.sb-screen-cluster__action-error` paragraph is gone.
- **Reduced motion**: `Cluster.css` carries no `@keyframes` and no `animation:` — the ring is the
  shared `.sb-spinner` and its resting picture is the global `base.css` `prefers-reduced-motion`
  rule (style-guide §11 rule 4); the word `Pairing…` / the outcome line carries the meaning.
- **Copy** (`ui/src/copy/strings.ts`): `screens.cluster.enterCode.attemptOne/attemptOther`; new
  `screens.cluster.pairing.endedCancelled/endedExpired/endedRefused`; `enterCode.wrong`, `expired`,
  `cancelled`, `failed`, `busy` are consumed at last.
- **Fixture harness**: `cluster_pair_with_code` answers the contract outcome — `418907` pairs
  (`paired`), any other code is `wrong code` with the remaining attempts and the fifth cancels the
  session; `cluster_cancel_pairing` answers `cancelled`; new set `?route=cluster&fixture=cluster-wrong-code`
  shows the admitting panel with a wrong code.
- **Tests**: `Cluster.test.ts` (outcome helpers, wrong / expired / cancelled / failed / refused
  lines, busy word + ring + ring removal, admitting outcome live and at session end, `Close` sends
  nothing, own cancel stays silent, failed cancel line, row failure line under its row, notice
  dialog for `Pair a device`, no page-foot paragraph, fixture outcomes), `tests/cluster-css.test.ts`
  (spinner slot, no animation here, base.css reduced-motion rule), `ui/e2e/cluster.spec.ts`
  (six-width gate on the new `cluster-wrong-code` set, compact wrong-code dialog + layout gate).
- **Docs**: `docs/penpot/dsn-13-pairing.md` (the admitting-side words and the action-failure
  places), `docs/planning/cluster-mvp-plan.md` §4.4.

## Connecting state from one shared device status model (device report F2)

- **One model, every surface** — `ui/src/lib/deviceStatus.ts` (+ `deviceStatus.css`) is the
  single DEV-04 role / DEV-05 state vocabulary and the single "connecting" presentation:
  `deviceRoleLabel`, `deviceStateLabel`, `deviceTone`, `deviceStateBusy` (`connecting` /
  `reconnecting`) and `createDeviceStatus` (`{ state?, word?, busy?, wordClass? }` →
  `<span class="sb-device-status">` with the state word beside the shared busy ring
  `.sb-spinner` while busy). The ring is `aria-hidden`; the word carries the state
  (style-guide §20 rules 3 and 8, §11 rule 4). The catalogue tables stay once under
  `screens.preRideCheck.deviceRole` / `deviceState`; `screens.home.deviceRole` /
  `deviceState` (the second copy) are gone.
- **Surfaces**: L08 Devices table (connection cell: dot + shared status, word class
  `.sb-screen-devices__connection-word`), L02 pre-ride check and Pair (`DeviceRow` gained the
  boolean `busy` prop → ring beside `.sb-device-row__state`, word class kept), 01 Home
  (`ListTile` gained `status-busy`), laptop rail foot (`NavRail` row gained optional DEV-05
  `state`, passed through `LaptopShell`). Ride start stays without its own device strip (the
  required "Ride Übersicht" is the pre-ride check, per the operator).
- **Rail foot**: `railDeviceRows` now lists `connecting` and `reconnecting` rows in warning
  beside `ready` / `degraded`, so the strip stays visible while the core establishes the
  linked devices; `lost` / `closed` / `idle` / `scanning` stay off the rail.
- **Tests**: `src/lib/deviceStatus.test.ts` (mapping, busy states, word + ring DOM),
  `tests/device-status-css.test.ts` (inline-flex layout, no local motion, base.css
  reduced-motion rule, exactly one exported mapping / one string table),
  `src/lib/deviceRail.test.ts` (busy rows listed), `NavRail.test.ts` / `DeviceRow.test.ts` /
  `ListTile.test.ts` / `LaptopShell.test.ts` (ring + word, attribute routes, equal-write
  no-ops), `Devices.test.ts` / `PreRideCheck.test.ts` / `Home.test.ts` / `app-wide.test.ts`
  (a `connecting` DTO row renders word + ring; ready rows draw none), fixture set
  `devices-connecting` + `ui/e2e/devices.spec.ts` (Devices table + rail foot at
  1200 / 1440 / 1920 px through `assertLayout`).
- **Out of scope**: a DTO attempt/since addition (the F1 BE card delivered none) and the
  Ride start screen strip.

## Pair failure dialog and bounded wait (device report F3)

- **`ui/src/lib/errorDialog.ts` (+ `errorDialog.css`)** — the one shared error dialog
  (`<sb-error-dialog>`, the `questionDialog` composition pattern): contract `DialogShell`
  (scrim + centred card) around contract `DialogForm` (title, reason body, optional note
  line in `bodySlot`, the two action slots, no close control). Props `title`, `body`,
  `note`, `primary-label` / `primary-name`, `secondary-label` / `secondary-name`,
  `cancel-name` (scrim tap / Escape). No motion of its own; the actions carry the 44 px
  floor (`--density-target-min`) at analysis density.
- **`ui/src/screens/Pair.ts`** — the `failed` phase renders that dialog over the real
  screen instead of the `EmptyState`: title `Scan failed` / `Pairing failed` /
  `Connection failed`; body from the core's nine-word device-failure vocabulary
  (`pairReasonKey` / `pairReasonText` read `copyKey` → `reason` → `unknown`, the raw
  `ErrorDto.message` never renders); `Retry` (`pair_device(id)` again) + `Scan again`
  when the reason is retryable and the failed device is known, `Scan again` alone
  otherwise; the chest-strap secure hint is the dialog's note line. The wait is bounded:
  `PAIR_FAILURE_DEADLINE_MS = 95 s` (the core's 90 s lane wait lets its own named
  `timeout` answer arrive first) moves a pending pair to the failed dialog with the
  `timeout` sentence and drops the late answer (`pairTimeoutError`); the timer is cleared
  on settle, new attempt, `begin()` and unmount. `applyPairAnswer` reports `paired` only
  for a ready row — a missing or non-ready (`lost` / `degraded`) row stays on the nearby
  list with the tile offering `Connect`.
- **Fixtures / e2e**: `PAIR_SCAN_ERROR` (`unknown`) and `PAIR_CONNECT_ERROR`
  (`deviceRejected`, not retryable) carry the BE contract's `reason` + `copyKey`;
  `e2e/pair.spec.ts` asserts the dialog title, the vocabulary sentence, the strap note
  and the six-width NFR-63 gate on the open dialog.
- **Tests**: `src/lib/errorDialog.test.ts` (defaults, composition, note show/hide,
  attribute round-trip incl. null props, action / scrim / Escape emission),
  `src/screens/Pair.test.ts` (reason mapping incl. the nine words, rejected pair →
  dialog with reason + Retry/Scan again, retry re-runs the same device, non-retryable →
  `Scan again` alone, pending past the 95 s deadline → failed dialog with `timeout` and
  a dropped late Ok, unmount clears the deadline, Ok with a non-ready row → not
  `paired`, no-motion / 44 px CSS contract).

## Cluster rows: refused-row undo and the pairing refusal note (CLU-02, issue 544)

- **`ui/src/screens/Cluster.ts`** — a refused-only row offers `Forget`
  (`screens.cluster.actions.forget`, sent through the existing `cluster_unpair` with
  its deviceId) and, when the peer is in NEARBY, `Pair…` beside it (the code dialog
  opens for the same device); a refused row without a nearby peer offers `Forget`
  alone. A refusal entry whose `deviceId` matches a paired row is a note in that
  row's meta (`refused — <reason> · asked <time>`) — not a second device and never
  a demotion of the paired state/pin; its `Unpair` stays. The REFUSED section and
  list render only refused-only entries. A NEARBY row of an unpaired peer offers
  `Pair…` even when it carries a refusal reason, and a paired peer's nearby row
  keeps its paired state (`connected` / `not reachable`) — the refusal note lives
  on the paired row. `asked <time>` is meta beside the reason word.
- **`ui/src/fixtures/transport.ts`** — `cluster_unpair` also drops the refused row
  and clears the nearby `refusedReason`, so `?route=cluster&fixture=cluster-refused`
  forgets plausibly.
- **Tests**: `src/screens/Cluster.test.ts` (refused-only vs. refusal-beside-pairing
  helpers, refused row `Forget` and `Pair…` actions, forget flow up to removing the
  REFUSED section, paired refusal note keeping state + `Unpair`, failed `Forget`
  line under its refused row, fixture transport forget), `e2e/cluster.spec.ts`
  (refused set actions at the layout gate).

## One blue for the ride-graph power trace and the wide table header band (issue #547)

Operator finding 2026-12-29 in v0.1.25 (item 2): "Ride graph (after Finishing &
during workout) is using other blue than the table highlight. align please".

- **The one blue is `color.accent.brand`** (`#5B8CFF` dark / `#1F5EFF` light):
  it already carries the primary fill, the focus ring, the selection state and
  the wide table header band (style-guide §2/§14/§19, operator decision
  2026-12-21, ISSUE-260). `series.power` in `docs/design-system/tokens.json`
  now carries that same value in both theme sets and both resolved views, so
  the chart keeps its series identity token (§10, chart colours in the catalog,
  §10 rule 8 / §12 rule 1) and the power curve reuses `series.power` by
  construction. The reverse (repainting `color.accent.brand`) was rejected: it
  would repaint every primary action, focus ring and selection in the app for a
  chart complaint.
- **`ui/src/theme/tokens.generated.css`** regenerated with
  `python3 scripts/export-tokens.py` (`--check` green: 74 tokens per theme,
  `--series-power: #5B8CFF` dark / `#1F5EFF` light). No screen or component
  code changed: `uplot.ts` `plotTheme().power` already resolves
  `--series-power` (the wide live graph and the L11/L04 finished-ride graph),
  `RideGraph.css` draws both playhead markers with `var(--series-power)`,
  `tableBand.css` draws History L12, the Devices header, the Summary wide zone
  table and the interval table with `var(--color-accent-brand)`.
- **Measured on the built page** (Chromium, 1440 × 900, computed styles):

  | Theme | `.sb-table-band` (Summary wide zone table) | power marker fill (live graph) | resolved `--series-power` = `--color-accent-brand` |
  |---|---|---|---|
  | dark | `rgb(91, 140, 255)` | `rgb(91, 140, 255)` | `#5b8cff` |
  | light | `rgb(31, 94, 255)` | `rgb(31, 94, 255)` | `#1f5eff` |

- **Contrast / neighbours** (WCAG 2.1, measured from the token values):
  series.power on `color.bg.surface` 5.47:1 dark / 5.12:1 light (the §10
  4.48:1 floor), on `color.bg.canvas` 5.98:1 / 4.82:1; dashed `series.target`
  on canvas 11.50:1 / 3.38:1 (§2 rule 2 graphical 3:1 floor). The two blues
  of one chart separate further: CIEDE2000 power ↔ target 21.6 dark / 18.7
  light (was 13.1 / 12.6); power ↔ heart rate stays far apart (47.9 / 51.4
  normal, ≥ 53.3 under the Machado protan/deutan/tritan matrices). Zone fills
  are untouched (`zone.z*.fill`, 35 % / 28 % alpha, §13 rule 6).
- **Tests**: `ui/tests/power-blue-contract.test.ts` pins the equality in
  `tokens.json` (sets and resolved), in `tokens.generated.css` (both theme
  blocks), the consumer wiring (`uplot.ts` seam, `RideGraph.css` markers,
  `tableBand.css` band) and the contrast/separation floors;
  `ui/e2e/power-blue.spec.ts` reads the computed background of the band and of
  the live power marker on the built page in dark and light and asserts they
  are the same resolved blue.
- **Style guide**: §2 (`color.accent.brand` use), §10 (series table value and
  the accent alignment paragraph), §14 (accent usage list), §19 (band bullet),
  §21 (series identity bullet) updated in the same PR. `docs/requirements.md`
  untouched (no OpenProject CSV regeneration).
- **Observed, recorded, not changed here**: style-guide §10 says every series
  keeps ≥ 4.48:1 against `color.bg.surface`; light `series.target` `#2E8FC4`
  already measures 3.59:1 on `#FFFFFF` before this change (it keeps its 3:1
  graphical floor on canvas). Out of scope for #547.


## Heart-rate zone block — the power-block anatomy on the HR ramp (issue #548, 2026-12-29)

Operator finding 3 of v0.1.25: *„Also The HR-Zones are rendered compleatly
different than the watt-zones. I would like to render the HR-Zones the same as
the watt-zones (including Bar-Chart and table)"*. The design comment on #548
(2026-12-29) is the written target; `HrZoneTimeDto.sharePermille` (PR #573)
is the one new DTO field.

| Piece | What it is |
|---|---|
| section | `sb-section-label` (`screens.rideDetail.hrZones.label`, `Time in heart-rate zones`) + the block classes `sb-screen-summary__hr-zones sb-screen-summary__zone-block` — the power `zones` block and the HR block share `__zone-block`, `__zone-bar`, `__legend`, `__zone-table`; the HR section is its own compact body block (`hr-zones`) and wide `mainBlocks` entry directly after `zones` |
| bar | the contract `<sb-zone-progress-bar static>` on the band words `h1` … `h5` (`hrZoneBarSegments`: `durationMs / 1000`), time-proportional, 2 px surface gaps, the static 2 px floor for a zero-duration band |
| legend | one `<sb-zone-legend-item>` per band, `zone="h{index}"`, label `Z1 50–60 %` … (`hrZoneBandTitle` = `hrBandTag` + `hrBandPercentRange`) |
| phone table | one `<sb-zone-row>` per band — the same contract component as a power zone with the new optional `range` slot: two-line label (`Z1 50–60 %` 13/400 `text.primary` over `93–111 bpm` 11/400 `text.secondary`), share track and share text from `sharePermille` (`formatSharePercent`), time from `durationMs`; 44 px rows on `bg.subtle` |
| laptop table | the wide table (`sb-screen-summary__wide-zone-table sb-screen-summary__wide-hr-zone-table`): four columns `BAND / BPM / TIME / SHARE` on the plan 380 / 240 / 200 / 180 (`WIDE_HR_ZONE_COLUMNS`, `wideHrZoneColumnWidth`), 40 px `.sb-table-band` header, 5 × 36 px rows, 16 px inset on BAND and SHARE, BAND/BPM start-aligned and only TIME/SHARE right-aligned tabular — **no AVG W / AVG HR** (the DTO carries no per-band averages) |
| palette | `zone.h1` … `zone.h5` in `docs/design-system/tokens.json` (dark `#EBDDAB` → `#BE5F57`, light `#967E1C` → `#7E2129`), regenerated into `ui/src/theme/tokens.generated.css`; the rules live one explicit selector per word in `ZoneProgressBar.css`, `ZoneLegendItem.css`, `ZoneRow.css`; `HrZoneRow.css` takes the same five by `data-zone-index`. No `zone.z*` token and no `zone.h*.fill` token anywhere near the HR block |
| states | five bands → overline + bar + key + table; stored ride with `hrZoneTimes: []` → overline + `HR max not set`, no bar / key / table; live summary (empty list) → no HR block attached; a live read that carries bands renders the block like the stored one |
| values | DTO only (ADR-0006): `durationMs`, `sharePermille`, `lowPercent/highPercent`, `lowBpm/highBpm`; the palette key is `h{index}` (the DTO has no band word); the UI computes no zone arithmetic — `sharePermille` is never recomputed from `durationMs` |

**Recorded conflicts / decisions**

- **Record overturned.** ANA-12's palette sentence, the Q35 = b / UI-27
  "neutral chips, no zone colour" wording (requirements design notes, v0.2
  plan lines 218–225, `docs/planning/v0.2-implementation-questions.md` Q35),
  the `HrZoneRow` comments and the neutral-chip CSS test were amended in the
  same PR; `docs/requirements.md` gained an eighth-pass revision paragraph and
  `docs/openproject/work-packages.csv` was regenerated.
- **Wide main-column order moved.** The issue #548 design comment fixes the
  wide page order as graph → power curve → zones → heart-rate zones → details →
  laps, so the wide `mainBlocks` now push `details` after the two zone blocks
  (it was chart → details → zones → intervals since issue #552). The interval
  table still closes the column; the #552 assertions in `Summary.test.ts` and
  `e2e/summary.spec.ts` were updated to the new order.
- **`tokenCount` arithmetic.** The design comment names `countsBySet.zone`
  8 → 13 and `tokenCount` 115 → 120, but also asks for the five tokens in
  `sets["theme.dark"]` and `sets["theme.light"]` (they need the two ramps).
  The file's own invariant `tokenCount = sum(countsBySet)` (see
  `scripts/check-tokens.py`) therefore lands at 130 with `theme.dark` /
  `theme.light` at 46 each. `resolved_view` in `check-tokens.py` now applies
  the sets in `SET_ORDER` (shared sets first, the theme's own set last) so a
  theme override — the light HR ramp over the dark echo in the shared `zone`
  set — resolves to the theme's value when the Penpot catalogue comes back.
- **Palette measured, not assumed.** The five values are the design comment's
  table; `tests/summary-screen-css.test.ts` pins all ten (dark + light) in
  `tokens.generated.css`, pins the absence of `zone.h*.fill` and asserts no
  HR value equals a `zone.z*` value in its theme.
- **`sb-hr-zone-row` stays the Settings contract row** (DSN-08) and gains the
  same five chip colours by `data-zone-index` — one palette means the same
  thing on every surface (style-guide §13 rule 5).
- **No neue fachliche Core-Regel**: the share rule (`hr_zone_shares_permille`
  + `sharePermille`) shipped with PR #573 and carries its `sb-domain` /
  `sb-ipc` fachliche tests already; this card is UI only.

**Tests**

`src/components/ZoneRow.test.ts` (the `range` slot, the label wrapper, the
five `h1` … `h5` chip / share-fill rules), `src/components/ZoneLegendItem.test.ts`
(the five HR swatch rules), `src/ride/ZoneProgressBar.test.ts` (the five band
segments, a zero-duration band kept with `flex-grow 0`),
`src/components/HrZoneRow.test.ts` (the chip ramp by `data-zone-index`),
`tests/summary-screen-css.test.ts` (shared `__zone-block`, the wide HR table
rules, the `zone.h1` … `zone.h5` token pin in both themes, no fill token),
`src/screens/Summary.test.ts` (block anatomy, legend labels, two-line rows,
`sharePermille` from the DTO with a deliberately disagreeing duration ratio,
the zero-duration band, the wide four-column table, the empty state without
bar / key / table, no HR block on the live summary, the helper functions),
`src/screens/SummaryDetails.test.ts` and `src/screens/Summary.test.ts`
(body order), `src/app-wide.test.ts` (wide historical: 7 + 5 rows), and
`ui/e2e/summary.spec.ts` (the HR block at 390 and 1440: 5 segments ≥ 2 px with
2 px gaps, swatch colours equal the computed `--zone-h*` tokens and differ from
the power ramp, 44 px rows, the wide table's 40 px band / 36 px rows / 16 px
edges, layout gate at both widths).

## Devices & sync — one ride-log section (issue #550, 2026-12-29)

Operator finding 5 of v0.1.25: *„Please re-design \"Power · KICKR CORE 87A9
/ Heart rate · fenix 7X / Intervals.icu / Conflict / Intervals.icu / remote
i228993824 / 28 Dec · 17:54 / Audit log ›\" using a ui/ux-expert that is
aligning this to the current board / page"*. The design comment on #550
(2026-12-29) is the written target; this card is UI only.

| Piece | What it is |
|---|---|
| section | one `<section class="sb-screen-summary__ride-log">` replaces the old `__devices` + `__sync` sections on the phone body and in the laptop side column: a `sb-section-label` overline (`screens.summary.rideLog.label`, `Devices & sync`), the device chips line and the destination rows. Attached only when at least one device, sync entry or upload exists |
| device line | the existing contract `sb-device-chip` per `DeviceLineDto` (`deviceChipLabel` = `role · name`), in a `<ul class="sb-screen-summary__device-list">` carrying `aria-label = screens.summary.devicesUsed`; the line is omitted when `devices` is empty (the `ul` is detached, never an empty list) |
| destination rows | one row per destination — the union of `sync[]` and `uploads[]` (`summaryRideLogRows`), keyed and printed through `destinationLabel` because the read names `Intervals.icu` in the sync entry and the word `intervals` in the upload entry; the destination prints once (the old second `Intervals.icu` line is gone) |
| state chip | the contract `sb-sync-state-chip` on the DTO's state word verbatim (replaces `sb-status-chip`): `synced` success dot, `uploading` accent, `conflict` warning, `failed` danger, `queued` / `pending` / `localOnly` / `notConfigured` neutral dot with the word always present. `STATE_LABELS` gained the three ride words `components.syncStateChip.notConfigured|localOnly|pending` (`Not configured`, `Local only`, `Pending`) — neutral dot, no new variant; `sync[].state` from the core is `notConfigured | localOnly | pending | synced | conflict | failed` and `queued`/`uploading` only render from a hand-built DTO (the chip supports all eight) |
| row grid | `grid-template-columns: minmax(0, 1fr) auto auto`, areas `"label chip audit" / "meta meta audit"`: destination 13/600 `text.primary` (`--type-small`, the `sb-queue-row` label ramp), facts 11/400 `text.secondary`, `Audit log ›` in the trailing cell spanning both lines — never wrapped onto its own line |
| facts line | `rideLogFacts(upload)`: `uploadRemoteText` joined with `uploadTimeText` by the new key `screens.summary.uploads.join` (`remote 8f3c2a1 · 28 Dec · 17:54`); no upload entry → `not uploaded yet`, no time; an upload without a remote id → `not uploaded yet` plus the time |
| audit link | native `<button type="button">` `screens.summary.uploads.auditLink`, 13/600 `accent.brand`, `min-block-size` / `min-inline-size: var(--density-target-min)` (56 px phone, 44 px laptop), focus `2px solid var(--color-focus-ring)` offset 2; emits `{ name: "auditLog", route: "audit", rideId }`; `aria-label` = `auditLabel` + `join` + destination (`Audit log for this ride · Intervals.icu`); attached only when the ride id is known and the destination has an upload entry |
| surfaces | phone: rows on `color.bg.subtle` with the 1 px `color.border.subtle` bottom rule (last row keeps it, as the zone table does), `min-block-size: var(--density-target-min)` (56 px at workout density), section gap `--space-3` (12 px). Laptop: the device line and the rows in ONE 368 px card (`color.bg.surface`, `1px solid var(--color-border-surface)`, `--radius-md`, `padding: var(--space-4)` = 16) under the stat tiles; the rows drop the `bg.subtle` fill inside the card and keep the bottom rule |
| states | `synced` / `conflict` / `failed` / `uploading` / `queued` / `pending` / `localOnly` / `notConfigured` render their word on the contract chip; `notConfigured` never reads as an error (WKT-23); `not uploaded yet` with no upload entry; no devices → no device line; nothing at all → no section |

**Recorded conflicts / decisions**

- **Word map lives in `SyncStateChip.ts`, not `StatusChip.ts`.** The card text
  names `sb-sync-state-chip`; its `STATE_LABELS` gained the three ride words and
  `SyncStateChip.css` needed no change (the neutral dot is the base
  `currentColor`). `Summary.ts`'s local `SYNC_STATE_KEYS` + `syncStateLabel`
  were deleted (name clash with the chip's export); the copy keys
  `screens.summary.syncLabel` and `screens.summary.syncState` became dead and
  were removed from `strings.ts` — one catalogue for the words.
- **`data-destination` is the printed destination** (`Intervals.icu`), not the
  raw DTO word (`intervals` on the upload entry): the unified row has one
  identity, and the union is keyed on the same value. `data-state` carries the
  DTO state word.
- **`sb-status-chip` stays the contract component** (`ui/src/components/StatusChip.ts`,
  registered in `main.ts`, swept by `coverage-gaps-components.test.ts`); no
  screen references it after this card — a follow-up candidate, not deleted here.
- **Page order unchanged.** The design comment's order names the power curve
  (#551) and heart-rate zones (#548); the ride log replaces devices + sync in
  place — compact: stats → zones → hr-zones → graph → details → ride-log →
  intervals; wide side: stats → ride-log. Wide main order stays as #548 fixed
  it (graph → zones → hr-zones → details → intervals).
- **Row height is the density token, never a literal** (`workout` 56 px,
  `analysis` 44 px) — the layout gate measures the audit link and row rects at
  all six widths.
- **No neue fachliche Core-Regel**: the row union, the state fallback and the
  facts line are UI projections of the read contract (ADR-0006); this card is
  UI only.

**Tests**

`src/components/SyncStateChip.test.ts` (all eight state words with their
labels), `src/screens/Summary.test.ts` (the one section with overline, device
line and one row per destination; the destination printed once; every state
word on the chip; the facts line in all three shapes; the audit action payload
and accessible names; devices-empty, upload-only and nothing-at-all; the wide
side card; the `summaryRideLogRows` / `rideLogFacts` / `rideLogState` /
`rideLogDestination` helpers; body and wide-side order), `src/screens/SummaryDetails.test.ts`,
`src/screens/SummaryEdge.test.ts`, `src/app.test.ts` (the audit link still
routes to the audit screen), `tests/summary-screen-css.test.ts` (the grid
areas, the density floor, the phone row surface and rule, the wide card, the
absence of the old `__sync` / `__upload-list` rules) and `ui/e2e/`:
`summary.spec.ts` (overline, row, `not uploaded yet`, the 56 px row floor and
the 358 px column at 390; block order before the laps), `audit.spec.ts` (the
upload facts, the ≥ 44 × 44 audit target and the destination in its accessible
name), `wide.spec.ts` (the 368 px card, 44 px row, no horizontal overflow at
1440).

## Power curve card on the finished-ride page (issue #551, 2026-12-29)

Operator finding 2026-12-29 in v0.1.25 ("5) Please add a power Curve"), verified on
issue #551. The binding spec is the **design comment on #551**
(issuecomment-8183870519, 2026-12-29); the data comes from the merged BE contract
(PR #557, DATA-15): `SummaryDto.powerCurve: PowerCurvePointDto[]` = `{ durationS,
bestPowerW }`, ascending, always an array (empty without power), carried by
`ride_detail` and the post-ride `summary`. The design places and styles the card
and adds no arithmetic; this card is UI only.

| Piece | What it is |
|---|---|
| pure builders | `src/ride/PowerCurve.ts` (no DOM element): `powerCurveHasCurve` (the `>= 2` points gate), `powerCurveData` (DTO points as returned, no gap fill, no extrapolation, no zero padding), `powerCurveCeiling` + `powerCurveYSplits` (peak rounded up to the next 50 W step, `207 W ⇒ 250 W`, floor one step), `powerCurveTickLabel` / `powerCurveDurationText` / `powerCurveSpanText` (the five labels and `1 s – 45:00`), `powerCurveOptions(points, width, height)` with `POWER_CURVE_SPLITS` (13 standard durations), `POWER_CURVE_X_RANGE = [1, 3600]`, `POWER_CURVE_STEP_W = 50`, `POWER_CURVE_WIDE_HEIGHT = 260`, `POWER_CURVE_WIDE_FALLBACK_WIDTH = 726` |
| chart | mounted through the one chart wrapper `src/ride/uplot.ts` (`createPlot`, `plotTheme().power`) with its own `ResizeObserver`, exactly like `mountGraph`. One series (`series.power`, `width: 2`, `points: { show: true, size: 3, width: 0 }`, no `fill`, no paths/spline), `legend.show: false`, `cursor.show: false`. x scale `{ time: false, distr: 3, log: 10, range: [1, 3600] }` with `splits: POWER_CURVE_SPLITS`, an identity `filter` (uPlot's base-10 default `log10AxisValsFilt` would drop marks) and `values` returning `1 s, null, 10 s, null, null, 1 min, null, null, 10 min, null, null, null, 60 min`. y scale linear `[0, ceiling]`, gridlines every 50 W on `color.data.grid`, every gridline labelled, axis titles `Duration` / `Power (W)` (reuses `screens.summary.graph.powerAxis`) |
| compact | `<section class="sb-screen-summary__power-curve">` right after the ride graph block in the phone body: `sb-section-label` overline `Power curve` (`screens.summary.powerCurve.label`), then `<div class="sb-screen-summary__power-curve-card">` (the ride graph card's anatomy: `color.bg.raised`, `--radius-md`, `padding: var(--space-2)`, `gap: var(--space-2)`) holding `.sb-screen-summary__power-plot` (342 × 164 = `SUMMARY_GRAPH_HEIGHT`, `role="img"`, `aria-label="Power curve"`, `data-series="power"`). Overline → card gap `--space-3` (12 px), body gap 24 px |
| ride graph overline | in the same pass the compact ride graph block gained the same overline (`screens.summary.graph.label` = `Ride graph`) above a new `.sb-screen-summary__graph-card` wrapper — previously `.sb-screen-summary__graph` was itself the raised card. The plot element, its classes and selectors are unchanged |
| laptop | main column directly under the ride graph's `sb-chart-panel` (16 px = the `wide-main` gap): `<section class="sb-screen-summary__wide-power-curve">` holding its own contract `<sb-chart-panel>` (`bp="wide"`, `label = Power curve`, `meta = 1 s – 45:00`, `axis-unit = Power (W)`), plot `.sb-screen-summary__power-plot` 726 × 260 (half the graph's 520). The panel measures ≈322 px: the scoped rule `.sb-screen-summary__wide-power-curve .sb-chart-panel[data-bp="wide"] { min-block-size: 0 }` lifts the contract Wide floor (460 px) for this panel only |
| gate | attached only when `powerCurve.length >= 2` (`powerCurveHasCurve`). `powerCurve: []` (free ride / no power source) or a single point attaches no overline, no card, no axes and mounts no plot — the ride graph block stays as before |
| copy | `screens.summary.powerCurve.label` (`Power curve`), `.durationAxis` (`Duration`), `.seconds` (` s`), `.minutes` (` min`); reused `screens.summary.graph.label` (`Ride graph`), `.powerAxis` (`Power (W)`), `.spanDash` (` – `). No literal unit string in the screen or the builder |
| tokens | none added: `series.power`, `color.data.grid`, `color.border.strong`, `color.text.secondary`, `color.bg.raised`, `radius-md` all exist |

**Recorded conflicts / decisions**

- **Laptop panel height vs the contract Wide variant.** The design wants
  `sb-chart-panel` (Wide) ≈322 px with a 726 × 260 plot; `ChartPanel.css` floors
  Wide / Medium at `min-block-size: 460px` and the component has no height prop
  (heights live in the uPlot options). The scoped rule under
  `.sb-screen-summary__wide-power-curve` lifts the floor for this panel only —
  the contract component and its stylesheet are untouched.
- **Page order.** The design's full order lists zones / HR zones / details before
  laps and assumes the #548 HR block and #550 devices & sync block splits; this
  tree already carries both, and the card is inserted **directly under the ride
  graph only** on both layouts (compact: stats → zones → hr-zones → graph →
  power-curve → details → ride-log → intervals; wide main: graph → power-curve →
  zones → hr-zones → details → intervals). Zones and details were not moved.
- **Tick labels are not `formatDuration`.** `formatDuration` prints `mm:ss` /
  `h:mm:ss` (`1 s ⇒ 00:01`, `60 s ⇒ 01:00`), while the design wants `1 s`,
  `10 s`, `1 min`, `10 min`, `60 min`. The labels are built from the
  `seconds` / `minutes` catalogue keys plus the number; the `>= 60 s` part of
  the laptop span meta uses `formatDuration` (`2700 s ⇒ 45:00`), giving
  `1 s – 45:00`.
- **uPlot log-axis `filter`.** For `distr: 3, log: 10` uPlot defaults the axis
  filter to `log10AxisValsFilt`, which drops some of the 13 custom splits. The x
  axis passes an identity filter so every standard-duration mark renders; only
  the `values` nulls suppress the eight unlabelled labels.
- **Degenerate y ceiling.** The design only defines
  `ceil(max(bestPowerW) / 50) × 50`; an empty or all-zero curve would give
  `[0, 0]`. `powerCurveCeiling` floors at one step (50 W) so the axis keeps a
  positive span; tested.
- **`PowerCurvePointDto` re-exported from `ui/src/ipc.ts`.** Only `ipc.ts`
  touches `ipc.generated.ts` (Q5 = b); the point DTO was added to its
  `export type { … }` list rather than importing the generated module from the
  chart builder.
- **No neue fachliche Core-Regel**: the mean-max curve and the DATA-15 contract
  shipped with PR #557 (`sb-domain::power_curve`); this card renders the DTO
  (ADR-0006) — UI only.
- **Compact graph block restructure.** `summary-screen-css.test.ts` pinned the
  raised-card rule on `.sb-screen-summary__graph`; the rule now sits on the
  shared `.sb-screen-summary__graph-card, .sb-screen-summary__power-curve-card`
  selector and the test pins both card classes plus the two plot classes.

**Tests**

`src/ride/PowerCurve.test.ts` (the gate for 0 / 1 / 2 points and null; the DTO
points plotted as returned with no 3600 s padding; the ceiling 250 / 300 / 50
floor and the 50 W ladder; the 13 splits and the five labels; the covered spans;
the options shape — log x scale fixed to `[1, 3600]`, both axis titles, the two
axes, the identity filter and the five-label `values`, one `series.power` line
with 3 px markers, no fill, no cursor, no legend, width floor and height),
`src/screens/Summary.test.ts` describe "summary power curve card (issue 551)"
(overline + raised card directly under the ride graph, the ride graph overline,
the plotted values and scales against the fixture, the empty / single-point
gate, the two-point mount, the wide ChartPanel with meta `1 s – 45:00` and
726 × 260, the wide empty gate, the curve's own `ResizeObserver`), plus the
existing order / plot-count assertions in `Summary.test.ts`,
`SummaryDetails.test.ts`, `SummaryEdge.test.ts`,
`tests/summary-screen-css.test.ts` (both card rules, both plot heights, the
260 px wide plot, the lifted Wide panel floor) and `ui/e2e/`:
`summary.spec.ts` (a new test measuring the card at 390 px — 24 px body gap,
12 px overline gap, 180 px card, 342 × 164 plot, one canvas, two axes — plus
the overline and block order), `wide.spec.ts` (the power panel: label, meta,
axis unit, 726 × 260 plot, two axes, ≈322 px panel, 16 px gap under the graph
panel).

## Delete confirmations — the opt-in `Also delete in Intervals.icu` row (Q48 = c, issues 417 / 418)

The single-ride delete confirmations of 05 Summary / L11 Ride details (laptop `Delete…`)
and 13 History (row sheet `Delete…`) state the consequence instead of sending the
athlete off to export: title `Delete this ride?`, body `Deletes this ride and its
samples on this device.`, buttons `Cancel` (secondary) / `Delete` (destructive). The
Settings retention confirmation keeps the same wording pattern
(`Deletes the N rides older than <12|6> months on this device.`) and asks no
remote-delete question.

| piece | behaviour |
| --- | --- |
| `src/lib/deleteRemoteOption.ts/.css` | the one reusable opt-in row (`<label class="sb-delete-remote-option">` + native checkbox + caption), 44 px NFR-63 row box at both densities; owns no state, sends nothing — the owner reads `input.checked` and resets it to off on every open |
| contract `DialogDanger` | gained a `bodySlot` between the body line and the tone rule (the DialogForm `bodySlot` precedent); `render()` never clears it and `.sb-dialog-danger__slot:empty { display: none }` keeps the master's 190 px box while nothing asks |
| gate | `remoteDeleteAvailable(dto)` in `Summary.ts` (the `sync[]` row for Intervals.icu reads `synced` **and** the `uploads[]` row carries a remote id) and `historyRemoteDeleteAvailable(ride)` in `History.ts` (`syncState === "synced"` — the projected Intervals.icu ride word); no option, no row in the slot, no question |
| payload | `deleteRide(rideId, true, checked ? ["intervals"] : undefined)` → `delete_ride { rideId, confirmed: true }` by default (zero remote calls, Q48 = c) and `{ rideId, confirmed: true, remote: ["intervals"] }` only when ticked |
| failure | the core's retryable message shows in the dialog's alert line, the dialog stays open and the ticked box survives so `Delete` retries |
| copy | `screens.rideDetail.delete.body` / `.remoteOption`, `screens.history.delete.body` / `.remoteOption` and `screens.settings.retentionDialog.delete.body` (prefix + suffix) — no catalogue entry carries `export in the ride detail first` any more (`src/copy/strings.test.ts` pins it) |

**Recorded gaps.** The `remoteTargets` read field the #417 review prescribes
(`HistoryRideDto.remoteTargets` / both outbound destinations in `SummaryDto.sync`)
is not on `main`: the gate therefore reads the per-ride facts the DTOs already carry,
which name Intervals.icu only. The Strava info line (`On Strava — remove it there`)
of the review's decision 1 cannot be drawn until a read names the ride's Strava
upload facts — recorded in the PR body, not silently dropped. Strava and Garmin are
never remote-delete targets (SYNC-13).

**Tests.** `src/lib/deleteRemoteOption.test.ts`, `src/components/DialogDanger.test.ts`
(slot order, the screen's row surviving a re-render, the `:empty` rule),
`src/screens/Summary.test.ts` (not synced → no row and no `remote`; synced → row off
by default, ticked → `remote: ["intervals"]`, cancel resets, failure keeps the dialog
open, `remoteDeleteAvailable` table), `src/screens/SummaryDetails.test.ts`,
`src/screens/History.test.ts` (the same gate on `syncState`, the payload both ways),
`src/screens/Settings.test.ts` (the retention consequence line, no checkbox),
`src/copy/strings.test.ts` and `ui/e2e/`: `summary.spec.ts` (`?fixture=synced`,
1440), `history.spec.ts` (`?fixture=synced`, 390, layout gate with the dialog open),
`settings.spec.ts`.

## Cluster-Sync replication status — REPLICATION table, reconverged line, HLC line (CLU-23, DSN-10 approved 2026-12-29)

- **`ui/src/screens/Cluster.ts` / `Cluster.css`** — a `REPLICATION` section (the
  replication part of DSN-10 only; the session frames MEMBERS/QUORUM/LEASES,
  read-only, take-over, failover, proposal and claim conflict stay unbuilt because
  there is no session — cluster-sync plan §2 and §6 point 6). One row per paired
  peer: the state word (`current` / `pending` / `stale` / `blocked`, unknown word
  printed unchanged), the `<n> pending` count and the last convergence. Wide rows
  print the bare 24-hour clock (`10:42:07`, `—` when never converged) under the
  section's column caption `LAST CONVERGED · PENDING · STATE`; compact rows carry
  the meta line `LAST CONVERGED 10:42:07 · n pending` (self-describing, one line
  at 390 px). With no paired peer the section shows the honest note `No paired
  device yet — replication runs only between paired devices.` in the slot of the
  list.
- **No replaced-value line (2026-12-29 operator decision, plan §10.12)** — a newer
  scalar simply applies: the `reconverged … · FTP 292 W replaced 285 W from Pixel
  8` header/compact line and the HLC line under the table are removed together
  with the DTO's `lastReplaced` field and its `strings.ts` keys. The wide header
  subtitle is always the discovery sentence; the per-peer rows above stay the
  one replication status surface (CLU-23: last convergence per paired device and
  the pending count).
- **`WHAT TRUST MEANS`** — the MVP sentence `Rides and settings do not move yet —
  this is the trust and connection surface.` (`screens.cluster.trust.mvp`) is
  gone; the sixth statement is the DSN-10 / coverage-matrix scope sentence
  `screens.cluster.trust.replication`.
- **`ui/src/lib/format.ts`** — `formatClockTimeSeconds` (`HH:MM:SS`) and
  `formatClockTimeMillis` (`HH:MM:SS.mmm`) for the convergence clock and the HLC
  stamp.
- **`ui/src/ipc.ts`** — re-exports `ClusterHlcDto` and `ClusterReplicationDto`
  from `ipc.generated.ts`; the generated contract carries no `lastReplaced`
  (`ClusterReplacedValueDto` is gone).
- **Fixtures** — the default `cluster-state.json` carries the converged peer
  without any replaced-value field; `cluster-state-connected.json` carries
  `current` + `stale`; the new
  `cluster-replication` set (`?route=cluster&fixture=cluster-replication`) carries
  `pending` with 3 pending and `blocked` with 2 pending and no convergence yet;
  empty / refused / pairing / wrong-code have no paired peer and stay unchanged.
- **Recorded deviations** — (1) DSN-10 draws relative times (`0.2 s ago`,
  `reconverged 2 s ago`); the DTO carries `lastConvergedAtMs`, so the table
  prints the 24-hour clock (card wording) and only the reconverged sentence
  carries the age. (2) The wide convergence cell is the bare clock under a
  caption line rather than `LAST CONVERGED 10:42:07` inside the cell: the
  `cmp / cluster-row-wide` `owns` track is ~150 px at 1440 (141 px at 1200) and
  the labelled form wrapped the row to 61 px, failing the issue-513 56 px row
  rhythm gate. (3) `ClusterReplicationDto.state` is the contract's four-word
  enum; DSN-10's session-era `sending` / `68 %` words do not occur.
- **Tests**: `src/screens/Cluster.test.ts` (the four state words, pending count,
  LAST CONVERGED clock / dash, per-state rows, compact meta, wide table under the
  discovery subtitle, empty note, row rebuild on state change, trust copy),
  `src/lib/format.test.ts`, `src/fixtures/transport.test.ts` (the new set),
  `e2e/cluster.spec.ts` (six-width gate over the new `cluster-replication` set,
  wide table, empty state).

## Cold start paints first; the shell state exists before the window (issue 563, supersedes #507/#508/#543)

- **The finding (v0.1.26, Pixel 9, ADB)**: the page ran ~100 ms after the
  process started and sent `capabilities` before `AppState` was managed, so
  the cold first invoke died without reaching the command and without an
  answer; the UI's own 20 s deadline was the only thing that ever fired. Root
  cause: Tauri 2.11's `setup` creates the configured window before the user
  hook, and our hook blocks up to `STARTUP_BUDGET` (500 ms) before
  `app.manage(AppState)`.
- **UI**: `boot()` paints the requested route on the FIRST render
  (`#booted = true`, phase mark `first-paint`, `reflectString("route", …)`,
  `requestRender()`) and only then reads `capabilities`, `athlete_settings`
  and `setup_state` behind the painted screen, applying their answers when
  they land. The 300 ms hint gate (`#bootHintTimer`, `data-boot`,
  `data-boot-step`) and the `.sb-app-shell__start` surface (`start-logo.png`,
  `app.boot.starting`, `createSpinner` import, its app.css block and
  `tests/app-start-logo.test.ts`) are deleted — the app shows its real screen
  at once. `BOOT_READ_DEADLINE_MS` (20 s) stays as a REPORT bound only: an
  unanswered read records one failed start (`#recordStuckStart` →
  `record_boot_failure`, phase trail ending `deadline-fired`) and the painted
  screen stays — no error state, no dialog, no unmount; a read that answers
  later is still applied. A read that *fails* (a rejection from the core)
  still enters the error state with `Retry`.
- **Wide**: `#applyWideLayout` mounts the LaptopShell (rail, header, title) on
  that first render too; the flat shell is kept only for the failed-start
  view (`#fail` clears `#booted`).
- **Shell/core**: both `tauri.conf.json` files carry `"create": false` on
  their window, and `sb_shell_core::run` builds it in the setup hook AFTER
  `app.manage(commands::AppState(startup))`, so an early read gets
  `Startup::Opening` (waits ≤ `STARTUP_WAIT`, or the retryable
  `STILL_OPENING` error) instead of a missing state.
  `crates/sb-shell-core/tests/window_after_state.rs` pins both halves from
  their one source (the two config files + the body of `run`).
- **Runtime bump**: `tauri 2.11.6 → 2.13.1`, `tauri-runtime-wry 2.14.0`,
  `wry 0.58.2`, `tao 0.38.0`, `tauri-build 2.8.1`, `tauri-plugin-dialog 2.9.0`
  (the Android cold-start IPC fixes of wry #1891/#1895 and tauri
  #16169/#16510). Workspace MSRV follows the highest requirement: 1.94.
- **Launch breadcrumb (PLT-25, side finding of the same evidence)**: the
  shell appends the process's launch line to `errors/launch.log` when the pid
  is not in the file yet (`sb_adapter_export::error_reports::
  ensure_launch_breadcrumb`, called from `error_hook::record_launch_breadcrumb`
  in `run`'s setup) — the Kotlin `SbApplication.onCreate` line stays the
  earliest one on the phone, one process never leaves two lines, and the
  laptop (no Kotlin layer) gets its first line. On the Error reports screen
  the Launch row's one-line message is now the NEWEST breadcrumb line (the
  same start the row's time reads), never the oldest line the file still
  holds.
- **Tests**: `src/app-boot.test.ts` (issue-563 describes: route screen
  mounted before any read answers, no deadline dialog with the screen kept
  past 20 s, all three answers applied behind it, a late answer after the
  budget, the wide LaptopShell on first render, the wide failed-start view,
  one report budget per read and a superseded boot),
  `src/screens/ErrorReports.test.ts` (newest launch breadcrumb line on the
  Launch row), `tests/app-shell-css.test.ts` (the start surface's rules are
  gone), `ui/e2e/first-paint.spec.ts` (stalled bridge: Home/compact and
  LaptopShell/wide paint at once, no splash, no dialog; past 20 s exactly one
  `record_boot_failure` and the screen still stands) — replaces
  `e2e/start-surface.spec.ts`.

## History multi-select and batch actions (UI, issue 419 — 2026-12-26 review round)

The binding spec is the review comment of 2026-12-26 on issue 419. The screen stays one
component (`src/screens/History.ts` / `History.css`) in both compositions.

| piece | where | notes |
| --- | --- | --- |
| Selection model | `History.ts` (`#checkedIds`, `#anchorId`, `checkedIds` getter, `pruneSelection`, `toggleChecked`, `selectRange`, `selectAllVisible`, `clearSelection`) | The filter applies first: `render()` and `syncBatchChrome()` prune the set to the ids of the current read; select-all only ever touches the filtered rows (the header checkbox / compact `Select all` toggle, `Ctrl/Cmd+A` always marks); a filter change drops hidden ids, a sort change keeps the set, `Clear filters` resurrects nothing, an empty list empties the selection. |
| Pointer / keyboard | `handleCheckClick`, `handleRowClick`, `handleWideNavigation`, `handleSelectAllKey`, `handleRowSpace`, `onKeyDown` | Row click / Enter opens the ride; checkbox click toggles; Ctrl/Cmd-click toggles without opening; Shift-click selects the anchor range in the current sort order (Ctrl/Cmd adds); ↑/↓ move focus, Space toggles the focused row, Shift+↑/↓ extends, Escape clears the selection first, then listbox / sheet / dialog. |
| Checkbox | `.sb-screen-history__check-input` (`History.css`) | Native `<input type="checkbox">`, fixed 44 × 44 hit (`inline-size`/`block-size` literals per the review geometry), 20 × 20 drawn box (`::before`/`::after`), `:checked` and `:indeterminate` fill `--color-accent-brand` with the `--color-accent-on-brand` mark; focus ring is the base 2 px pair. No Penpot `cmp / checkbox` exists and Penpot is off — the pattern is recorded in style-guide §20. |
| Wide column plan | `WIDE_COLUMNS` in `History.ts` | `Checkbox 48 · DATE 152 · WORKOUT 356 · DURATION 152 · AVG W 132 · WORK 116 · Spacer 18 · SYNC 140 · Chevron 38 = 1152`. Header checkbox `Select all` (`aria-label`), indeterminate on a partial selection; the 44 px hit sits in the cell's flow with `-2.25 px` block margins (the band stays 40); the header cell stays a static `th` so the band's top edge is the `.sb-table-surface` rim over the checkbox column too. Row 56. |
| Selection visuals | `data-checked="true"` on `tr` / compact row button, `data-selected` stays focus | Checked cells / row fill `--color-bg-subtle`; the 1 px `--color-accent-brand` rim stays the focus state (`data-selected`) — focus ≠ selection. |
| Count line / result line | `.sb-screen-history__selection` (compact), `.sb-screen-history__wide-selection` (wide, beside `Clear filters`), `.sb-screen-history__result` | `N selected` + `Clear selection` only while a selection is active (compact also carries the `Select all` text action); result line above the list: `Queued 3 rides` · `2 queued · 1 already synced` · `1 of 3 failed: <reason>` (danger tone); stop words `Nothing was queued: ride upload is off.` / `… the Intervals.icu key was rejected.` |
| Batch bar (wide) | `setFooterAction` (issue 416 footer contract) | `Delete N…` leading danger text action (`variant: "danger"`, `.sb-wide-action-bar__footer-danger`) + `Sync N` primary; hidden (empty label, empty leading) with no selection; `Sync N` disabled when no checked ride is `localOnly` / `pending` / `failed`. |
| Batch bar (compact) | contract `BottomBarTwoAction` (`sb-compact-footer-bar`) | `Delete N` destructive secondary label | `Sync N` primary, 56 px slots; shown in the tab bar's place while a selection is active (tab bar hidden). |
| Batch delete | `openBatchDelete`, `confirmBatchDelete`, `renderDeleteDialog` | `deleteRides(ids, true, remote?)` → `delete_rides { rideIds, confirmed, remote? }`. Dialog reuses `DialogDanger` (#417): `Delete 3 rides?`, `Deletes 3 rides and their samples on this device.`, primary `Delete 3` (single ride keeps `Delete this ride?` / `Delete`), opt-in row `Also delete in Intervals.icu (2 of 3 synced)` only while at least one checked ride lists `intervals` in `HistoryRideDto.remoteTargets` (batch), `remote` sent only when ticked. Deleted rows drop, failed rows stay **checked**, result line `1 of 3 failed: <reason>`; a whole-batch refusal keeps the dialog open with the core message. |
| Batch sync | `runBatchSync`, `syncResultLine`, `skipReasonWord` | `syncRides(ids)` → `sync_rides { rideIds }`; selection cleared, result line set, `ride_history` re-read with the line kept (`reload(true)`); skip words `already synced`, `conflict`, `merged`, `not found` grouped in order, an unknown reason printed as-is. |
| IPC / fixtures | `src/ipc.ts` (`deleteRides`, `syncRides` + type re-exports), `src/fixtures/transport.ts` | The fixture transport answers `ride_history` with the query's template filter applied and derives `delete_rides` / `sync_rides` from the active set's own history fixture (`remote` option honoured on a ride with `intervals` in `remoteTargets`); DOM tests install their own transport for partial failures and stop states. |
| Copy | `src/copy/strings.ts` (`screens.history.selection.*`, `screens.history.batch.*`) | All words in the catalogue; compose the counts in code (`ride`/`rides` from `wide.rideOne`/`rideOther`). |

**Recorded deviations / decisions**

- Compact batch bar geometry: the contract `BottomBarTwoAction` gives the secondary ≤ 132 px
  and the primary 200 px at the right edge (responsive.md §8, 56 px slots) instead of the
  review's "two 171 × 56 slots"; the contract component was kept (one bottom bar, shown in
  the tab bar's place while a selection is active — the tab bar has no selection state of its
  own).
- The result line survives the sync-triggered `ride_history` re-read (otherwise the answer
  would vanish at once) and clears on the next user read, filter or sort change.
- The single-ride delete dialog keeps the #417 gate (`syncState === "synced"`); the batch
  dialog uses `HistoryRideDto.remoteTargets` as the review's Voraussetzung line asks. The
  `remoteTargets` read landed with the #419 BE PR (#600).
- `Escape` clears the selection before closing the listbox / sheet / dialog (review line), so
  a dialog open over a selection takes two presses.
- The fixture transport's `ride_history` now applies the query's template filter (it was
  static before); the existing history e2e assertions still hold and the filter invariant is
  reachable in the browser harness.

**Measured in Chromium (Playwright, `ui/e2e/history.spec.ts`)**

- 1440 px: table 1152 wide at x 264, thead band 40, rows 56, checkbox cell 48, row checkbox
  hit 44 × 44, header checkbox hit 44 × 44, checked cell fill differs from the rest row, the
  wide footer shows `Delete 1…` / `Sync 1` (then `Delete 2…` / `Sync 2`) and hides again when
  the header checkbox clears the selection.
- 390 px: checkbox hit 44 × 44, row button 314 wide (358 − 44), row 72 high, count line
  `1 selected` / `2 selected`, compact batch bar `Delete 1` | `Sync 1` in place of the tab bar,
  batch delete confirmation drops both fixture rows.
- NFR-63 six-width gate with a selection active (390 / 600 / 768 / 1200 / 1440 / 1920): no
  horizontal overflow, no clipped text, no control under 44 px; the batch bar is visible in the
  footer (wide) or as the compact bottom bar.

**Tests**: `src/screens/History.test.ts` (selection model, filter invariant, modifier clicks,
keyboard incl. Ctrl+A / Shift+arrows / Space / Escape order, header indeterminate states,
footer reporting incl. the synced-only disabled Sync, batch delete payload + remote option +
partial failure + refusal, batch sync result lines / stop words / skips / refusal),
`tests/history-css.test.ts` (checkbox hit + box, checked fill, band stays 40, batch chrome),
`src/fixtures/transport.test.ts` (batch answers from the fixture set, wrapped-command list),
`e2e/history.spec.ts` (the three browser tests above).

## Short-ride end decision — the Discard/Save dialog after `End workout` (SYNC-18, issue #588, 2026-12-29)

- **`ui/src/ipc.ts`** — two wrappers over the BE card's commands:
  `endWorkout()` (`end_workout`, tags `EndWorkoutDto`) and
  `resolveEndDecision(decision)` (`resolve_end_decision`, payload
  `{ decision }`, tags `EndDecisionAnswerDto`). Both types are re-exported from
  the generated `ipc.generated.ts`; the UI holds no five-minute constant, no
  duration check and no clock of its own (ADR-0006) — the core decides from the
  ride's wall clock.
- **`ui/src/app.ts`** — `End workout` on the paused card calls `end_workout`:
  `{ outcome: "finished", summary }` opens the summary exactly as before (a
  ride of five minutes or more); `{ outcome: "decisionRequired" }` calls
  `Workout.requestEndDecision()` and nothing else is sent. The dialog's two
  actions reach the shell as `discard` / `save`: `resolve_end_decision` answers
  `{ outcome: "saved", summary }` (summary route, seeded like today) or
  `{ outcome: "discarded", session }` (poll stopped, `home` route — Home on the
  phone, the workout chooser on the laptop — no summary). The guarded leave
  (`leave`) keeps calling `finish_ride` and never raises the dialog.
- **`ui/src/screens/Workout.ts` / `Workout.css`** — the DSN-14 paused pattern
  again: a `DialogForm` (`closable: false`) inside a `DialogShell`
  (`.sb-screen-workout__end-shell`, z-index 4, attached only while it stands).
  Two actions and no third: `Discard` in the secondary slot, in the DSN-14
  warning token (like `End workout`), `Save` primary; both keep the contract
  buttons' size and emphasis rules, and the wide analysis-density floor
  (`min-block-size: var(--density-target-min)`) like the paused card. While it
  stands the paused scrim is hidden, so ONE dialog is on screen. The shell's
  `dismiss-name` is `endDecisionDismiss`, which the screen swallows: a backdrop
  tap does nothing.
- **Copy** — `screens.workout.endDecision.*`: title `Ride under five minutes`,
  body `Discard removes the ride — it is not saved and not synced. Save keeps
  the ride and syncs it as usual.`, `Discard`, `Save`.
- **`ui/src/fixtures/transport.ts`** — every set answers `end_workout`
  (`finished`) and `resolve_end_decision` (`saved`); the new `short` set (the
  paused card) answers `end_workout: { outcome: "decisionRequired" }` and
  mirrors the dialog answers (`discard` → idle session, `save` → summary).
- **Tests**: `src/screens/Workout.test.ts` (short-ride describe: absent until
  asked, one dialog with the two actions and no close in compact and wide,
  Discard/Save re-emitted once each, backdrop tap ignored, idempotent open, no
  threshold constant in `Workout.ts`/`app.ts`), `src/app-live.test.ts` (the
  dialog on `decisionRequired`, Discard → Home with no summary, Save → summary,
  the long ride's `end_workout` → summary with no dialog),
  `src/app-edge-paths.test.ts` (busy guard, refusals and late answers for
  `end_workout` / `resolve_end_decision`, guarded leave still on
  `finish_ride`), `src/fixtures/transport.test.ts` (`short` set),
  `e2e/short-ride.spec.ts` (the dialog at 390 and 1440, the six-width NFR-63
  gate, Discard → Home, Save → summary).
- **Recorded**: `End workout` no longer emits a `route: "summary"` detail —
  whether the summary opens is the core's answer, not the screen's. The guarded
  leave dialog keeps its `finish_ride` path (PLT-16 / SYNC-18 "unchanged
  paths").

## Cluster link state — `Connected through cluster · <Device name>` (SYNC-16, CLU-23, 2026-12-29)

The Intervals.icu destination row of the Sync screen reads the replicated
`link: SyncLinkDto` on its `SyncDestinationRowDto` (owner gate landed in
`sb-app`/`sb-shell-core`; the DTO carries `ownerDeviceId`, `ownerDeviceName`,
`connectedThroughCluster`, `ownedHere`, `canConnectHere`).

- **Owner as before** — `connectedThroughCluster: false`: the key entry
  (`Save key` / `Replace key`), the credential line and `Disconnect` behave
  exactly as today; no cluster line, no takeover action.
- **A paired peer owns the link** — `Connected through cluster · <Device name>`
  (`screens.sync.link.*` joined with `screens.sync.line.separator`) is drawn
  inside the Intervals.icu section, the key entry and `Disconnect` are disabled
  with the inline hint naming the owner device, and `Connect on this device`
  sits underneath. The destination state word and `synced HH:MM` stay the
  converged upload state from the DTO.
- **Takeover** — `Connect on this device` opens the credential dialog in
  takeover mode (`takeover` + `owner-name` props on `lib/credentialDialog.ts`):
  title `Connect on this device`, the purpose line states that it drops the
  connection on `<Device name>`, `No key saved` is not drawn. `Save key` calls
  the existing `set_credential { destination: "intervals", apiKey }` (connect and
  takeover are the same command; the key never travels between devices), then
  `probe_credential { destination }`. While the write runs the action reads
  `Connecting…` (`data-link-state="pending"`); on success the answer's status
  names this device as owner and the row shows connected on this device.
- **Replicated configuration stays editable on every paired device** — the
  `Ride upload` switch row, the SYNC-15 `ATHLETE VALUES` control, the Field
  mapping entry and the switches are ordinary controls with no lock; only the
  credential and the link controls of a non-owner are disabled.
- **History sync word** — unchanged: every history row prints
  `ride.syncState` from the `ride_history` DTO, which is the converged
  cluster-wide upload state (Q61 words; `pending` while the owner is offline).
  No new word.
- **Fixtures** — `ui/tests/fixtures/sync-status-cluster.json` (non-owner: no
  local credential, `link.ownerDeviceName: "Pixel 8"`, `connectedThroughCluster:
  true`, `canConnectHere: true`) plus the `sync-cluster` fixture set
  (`?route=sync&fixture=sync-cluster`). The fixture harness mirrors the core:
  `set_credential` for Intervals.icu on a cluster-read status answers a status
  whose link is owned here, and `disconnectedStatusAnswer` writes the unowned
  link record.
- **Tests** — `ui/src/screens/SyncCluster.test.ts` (owner row, peer-owned row
  with device name, disabled Disconnect on a stored record, unowned link,
  takeover confirm + copy, takeover pending, failed save, take-over action
  ignored when not offered, replicated controls editable, helper guards),
  `ui/src/fixtures/transport.test.ts` (`sync-cluster` set),
  `ui/e2e/sync-cluster.spec.ts` (390 px: read-only row + editable controls,
  takeover walk, NFR-63 layout gate).

## Cluster session screen — MEMBERS, QUORUM, LEASES, KNOWN and the notice band (CS-12, DSN-10)

- **`ui/src/screens/Cluster.ts` / `Cluster.css`** — the session block of the
  Cluster screen from `ClusterStateDto.session`, drawn above `THIS DEVICE`
  (DSN-10 order):
  - the reserved **56 px notice band** (`sb-screen-cluster__band`) holding one
    visible row — a notice while one is open, the resting status line otherwise
    (issue 697), never a stack; `data-kind` and `data-severity` carry the
    DTO words, the label is the `screens.cluster.session.notice.<kind>` string.
    Ten kinds are worded (the eight drawn DSN-10 kinds, `no_eligible_main` and
    `record_only`); an unknown kind prints as-is. With no notice open the
    band's second persistent row `.sb-screen-cluster__resting` shows one line
    derived from `clusterStatus` in the notice row's anatomy (8 px tone dot +
    `type.label` label), `band[data-state]` reads `notice` / `resting` /
    `empty`.
  - **`MEMBERS`** — one row per member: the role word, the presence word, the
    transport word and the owned kinds (`Trainer, Heart rate`, `—` when none).
    No weight, reach or score: the view carries none by construction (NFR-55).
  - **`QUORUM`** — the `Quorum 2 of 3` chip (`Quorum 1 of 2 · pair` at N = 2),
    the `held` / `no quorum` word, `This device · Main` and the drop rule's
    `reconnecting cluster` word while `session.reconnecting`.
  - **`LEASES`** — one row per peripheral: three score bars (4/8/12 px, filled
    by `lease.score`, `aria-label` `link score N of 3`), the owner with the
    capability word and `· via <device>` on the proxied path, the active permit
    as `permit · fence <n> · <x> s left` or `no permit` while nothing is
    written, and the row state word (`permit` / `lost` / `halted` / `stale`);
    `lost` reads `lost · re-claim` as words — the cluster re-claims the
    peripheral itself, so there is no button (Q65 = a). An empty inventory
    prints the record-only note instead of rows.
  - **`KNOWN`** (Q66 = b, read-only) — one row per published remembered device:
    the name, the role word, the source-priority rank when the role has one
    (`priority 1`; `control` reports `null` and prints none) and
    `remembered by <member>`. No control affordance and no bars.
  - without a session the screen prints the session empty-state note and draws
    none of the four sections.
- **Helpers exported from `Cluster.ts`** — `roleWord`, `presenceWord`,
  `capabilityWord`, `leaseStateWord`, `permitTtlText`, `quorumChipText`,
  `noticeText`, `deviceKindWord`, `ownsText`.
- **Copy** — `screens.cluster.session.*` (sections, roles, presence, quorum,
  reconnecting, scoreLabel/scoreOutOf, lease.*, known.*, capability.*,
  ttlLeft, via, notice.<kind>).
- **No new command** (the registry stays at 8), no `cluster_take_over`, no Rust
  change — the session and KNOWN DTOs landed with CS-03 and CS-08.
- **Fixtures** — `cluster-state.json` carries one `known` row (control,
  priority `null`); `cluster-state-connected.json` carries two (control with
  `null`, heart-rate with priority 1); the other sets keep `known: []`.
- **Tests** — `ui/src/screens/Cluster.test.ts` describe "Cluster session block
  (CS-12 …)": the word helpers and pass-throughs, the pre-ride state (members,
  pair chip, lease without an active permit, read-only KNOWN,
  empty band), the running state (active permit with fence and TTL, TTL
  rebuild on the 1 Hz tick, three members, two KNOWN rows), the notice band
  (one notice, newest kind, every kind worded, cleared to hidden), reconnecting
  cluster / no quorum / lost peripheral, record-only inventory with the
  `record_only` notice and the empty KNOWN list, the no-session empty state,
  the wide rows with both KNOWN shapes, and a failover + claim conflict.
  `ui/e2e/cluster.spec.ts` — the six-width gate and the wide/compact row
  counts now include the three session rows (8), the section labels start with
  `Members`, `Quorum`, `Leases`, `Known`.

## Ride surfaces: role slot, controls, notices, chips (Cluster-Session CS-13, CLU-10, CLU-12, CLU-19, PLT-03, 2026-12-30)

The ride screen reads the `session` block of the shell's 100 ms `cluster_state`
read (`CLUSTER_POLL_MS = 100`, issue 692; no new command) and shows the cluster facts on the same workout layout
every member has — no read-only mirror, no `Take over` row or dialog (Q16 = c,
Q18 = c, Q65 = a).

- **`ui/src/screens/workout/cluster.ts`** (new) — the pure mapping and the
  surfaces: `roleSlotText` (the five CS-13 states `Main`,
  `Mirrored · <device> leads`, `Main · no write`, `Record only`,
  `reconnecting cluster`, plus the Cluster screen's `joining` / `display only`
  for the remaining contract roles), `clusterChips` (one chip per live lease:
  score 1–3 as three
  bars, `<Kind> · <name> · <capability>`, `· via <device>` while proxied),
  `sessionClusterNotice` (all ten session notice kinds through the Cluster
  screen's one-line copy `noticeText` — one notice of one kind reads the same
  in the band and the rail; severity → tone, no action),
  `notAppliedClusterNotice`, `queuedClusterNotice`
  (the local `not applied` notice wins while it stands), `pendingActionOf` /
  `pendingControl` / `pendingAcknowledged` (the acknowledgement rule), and the
  DOM writers `renderRoleSlot` / `renderClusterChips`. `isRecordOnly` reads the
  DTO's `recordOnly` flag (the core owns the CLU-15 rule).
- **`ui/src/app.ts`** — a 100 ms `cluster_state` read beside the 100 ms ride poll
  while the workout route is mounted (`CLUSTER_POLL_MS`, one read in flight,
  best effort: a failed read keeps the last session and never touches the
  ride's poll or recording). On a non-Main session a ride command
  (`pause`/`resume`/`next_block`/`step_scale`/`set_free_target`/`set_gear`/
  `set_control_mode`) first calls `Workout.beginPending(...)`; the scale tap
  skips the optimistic scale buffer and the mode switch skips its optimistic
  override — nothing is applied before the answer.
- **`ui/src/screens/Workout.ts` / `Workout.css`** — the wide L03 topbar row
  gained `.sb-screen-workout__role`: an absolutely positioned role/state slot
  (right-aligned, 13/400 secondary copy) inside the 64 px topbar row, so it
  moves nothing in any of the five states (NFR-27, NFR-50). The bottom bar
  carries `.sb-screen-workout__chips` centred between the actions cluster and
  the `.sb-screen-workout__wide-bar-end` cluster (`[stepper, ERG | SIM]`) —
  stepper right of the chips, ERG | SIM at the bar's right end; hidden when
  the inventory has none (issue #789 placement); both the slot and the chips
  hide without a session, so a standalone ride keeps its bar. The pending ring (`.sb-screen-workout__pending`,
  the shared `createSpinner` + `Applying…`) is overlaid on the pressed control
  — the Pause/Next slot, the scale stepper, the free stepper or the mode
  switch — and takes no layout space. `beginPending` arms a 5 s timer
  (`ACK_TIMEOUT_MS`); the polled DTO clears the wait when it shows the asked
  state, the timer clears it with one quiet `Not applied` notice and the screen
  unchanged. `dismissClusterNotice` (a tap on the row) clears the local notice;
  a session cluster notice is a read-only status row whose tap emits the inert
  `clusterNotice` word and never reopens an announcement.
- **`ui/src/screens/workout/notices.ts`** — `showClusterNoticeRow` (phone
  reserved row) and `showRailClusterNotice` (wide rail, 56 px kept, Pause/Sim
  slots hidden): a cluster notice queues behind an open ERG setpoint notice or
  standing state in both compositions and takes the box only when none stands.
- **Copy** — the shared session vocabulary (role, kind, capability, score
  label, `via`, the ten notice sentences) is the Cluster screen's catalogue
  `screens.cluster.session.*` / `screens.cluster.words.join` (CS-12), reused
  here so both surfaces name the same facts the same way; the ride's own words
  live under `screens.workout.cluster.*` (`no write`, `leads`, `Record only`,
  `reconnecting cluster`, `Applying…`, `Not applied`).
- **Tests** — `ui/src/screens/workout/cluster.test.ts` (role words, chips,
  notices, the acknowledgement rule, the wide slot/chips in the DOM, the notice
  queueing behind an ERG notice, the ring on each control, the ~5 s timeout
  with the quiet notice and the screen unchanged, the phone reserved row, role
  change clearing a pending press), `ui/src/app-live.test.ts` (the 1 Hz read,
  one read in flight, a non-Main scale and mode press held until the answer,
  the best-effort failure keeping the ride mounted).
- **Recorded conflicts / decisions** — (1) the role/state slot is the L03 wide
  topbar slot the CS-13 scope names; the phone's 04 composition has no topbar
  and its 844 frame fits only if nothing grows, so the compact screen keeps the
  `data-cluster-role` attribute for tests/e2e and the phone surface stays the
  reserved notice row plus the cluster screen (CS-12/CS-14 may revisit).
  (2) `Stop` / `Ride end` keep their existing paths (`end_workout` /
  `finish_ride`): the shell routes to the summary on the answer, so there is no
  screen left to spin on; the pending ring covers the in-ride controls.
  (3) A late command answer after the 5 s notice is painted as the core sends
  it; the quiet notice stays until the athlete taps it (the notice is local
  feedback, not a replicated state).

## Cluster-Session CS-14 — the browser proof: six-width gate, NFR-50 boxes, NFR-55 tree (CLU-10, CLU-12, CLU-19, PLT-03, NFR-50, NFR-55, 2026-12-30)

The proof card of the session slice: no product code, the browser evidence over
the built `ui/dist` for the cluster screen's session rows and the ride's cluster
surfaces.

- **Fixtures** — `ui/tests/fixtures/cluster-state-mirror.json` (this device is
  the Pixel 8: `role: mirrored`, the pair's Main LP-XPS 15 owns the trainer
  with an active permit `fence 7` and a proxied `read` heart-rate row
  `via LP-XPS 15`), `cluster-state-reconnecting.json` (the drop rule:
  `reconnecting: true`, one `lost` trainer row, no known row) and
  `cluster-state-record-only.json` (`recordOnly`, no lease, no known row, the
  `record_only` warning notice).
- **Fixture sets** (`ui/src/fixtures/transport.ts`, `FIXTURE_SETS` + `FIXTURES`)
  — `cluster-mirror`, `cluster-reconnecting`, `cluster-record-only` (the three
  cluster states on the default ride snapshot) and the two NFR-50 notice states
  `cluster-queued` (the `standing` ride's standing ERG notice with the
  `cluster-connected` session, so the cluster's `role_change` notice is queued
  behind it) and `cluster-resolved` (`resolvedNoticeAnswer(sessionStateStandingFixture)`
  — the new harness helper that marks a set's live notices `resolved` — with
  the default session). The four NFR-50 states share the `session-state` ride
  data, so the box measurement diffs the cluster surface alone.
- **`ui/e2e/cluster.spec.ts`** — the six-width NFR-63 gate now runs over
  `cluster-mirror`, `cluster-reconnecting` and `cluster-record-only` as well;
  a new test reads the session rows on the phone and the laptop against the
  one Devices table (issues 632–638) and the LEASES table: the pair chip
  `Quorum 1 of 2 · pair`, `held`, the three Devices rows of the mirrored
  member (this device `Pixel 8 · phone` with role `Mirrored` at the laptop
  width, the Main `LP-XPS 15 · laptop` with role `Main`, the remembered
  `Garmin HRM`), the permitted trainer row (`permit · fence 7 · <x> s left`,
  `permit`, `link score 3 of 3`) and the proxied read row (`LP-XPS 15 · read ·
  via LP-XPS 15`, `no permit`, `link score 2 of 3`), `reconnecting cluster`
  with the `lost · re-claim` row (no button, no `Take over`), and the
  record-only band `No trainer · record only` (the band keeps its 56 px on the
  laptop) with the empty-inventory note and no session empty state.
- **`ui/e2e/cluster-session.spec.ts`** (new) — the ride's cluster surfaces in
  the browser:
  - the wide role/state slot (`Main`, `Mirrored · LP-XPS 15 leads`,
    `Record only`, `reconnecting cluster`, hidden without a session) and the
    bottom-bar chips (one per live lease, three score bars with
    `aria-label="link score N of 3"`, `<Kind> · <name> · <capability>`,
    `· via <device>` on the proxied row, no chip for a `lost` lease);
  - the acknowledgement rule on the Mirrored member at 390 and 1440: the press
    rings the pressed slot (`Applying…`, `data-pending="pause"`), nothing is
    applied optimistically, and after ~5 s the ring stops with one quiet
    `Not applied` notice (`no acknowledgement from the Main · the screen stays
    as it was`) in the rail / phone row while every measured box is unchanged;
  - the cluster notice standing in the reserved rail (`Role changed · a new
    Main holds the session`, no action slots, `data-rail="recoverable"`) and
    in the phone's reserved row, its queue behind the standing ERG notice
    (`cluster-queued`: the rail keeps `ERG target not taken`, the cluster
    notice does not appear) and the cleared `resolved` rail with the chips
    still in place;
  - the same controls on both members at 390 and 1440 (identical control
    inventory, no read-only attribute, no `Take over`);
  - **NFR-55** — the full Chromium accessibility tree (CDP
    `Accessibility.getFullAXTree`, names and descriptions) of every screen
    route, the five cluster states and the eight ride states carries
    no `rating`, `rank`, `weight`, `scoreboard`, `leaderboard` or `winner`;
    the strip's only score text is its `link score N of 3` label (CLU-19's
    per-peripheral link score, never a device rating).
- **`ui/e2e/layout.ts`** — `applyTextScale(page, factor)` writes the doubled
  `--type-*` size tokens inline on the root (style-guide §3 rule 3: at 200 %
  text scaling every token doubles), and `collectAccessibilityTree(page)` reads
  the Chromium accessibility tree over CDP for the NFR-55 sweep.
- **NFR-50 measured boxes** (`cluster-session.spec.ts`, the five states
  `cluster-empty` / `default` / `cluster-queued` / `cluster-connected` /
  `cluster-resolved`, 0.01 px tolerance, **0 px movement in all six runs**):

  | view | text | boxes held identical across the five states (px) |
  |---|---|---|
  | portrait 390 × 844 | 100 % | gauge `358 × 280` at (16, 88) · zone bar `358 × 12` at (16, 384) · value rows `358 × 263.92` at (16, 412), power row `320 × 43.98` at (16, 432) · control band `358 × 56` at (16, 689) · action bar `390 × 89` at (0, 755) |
  | portrait 390 × 844 | 200 % | gauge `358 × 280` at (16, 168) · zone bar at y 464 · value rows `358 × 499.92` at (16, 492), power row `320 × 87.98` at (16, 528) · control band `358 × 135.95` at (16, 991.92) · action bar unchanged at (0, 755) |
  | landscape 844 × 390 | 100 % | gauge `796 × 280` at (24, 88) · zone bar `796 × 12` at (24, 384) · value rows `796 × 263.92` at (24, 412), power row `758 × 43.98` at (24, 432) · control band `796 × 56` at (24, 675.92) · action bar `844 × 89` at (0, 301) |
  | landscape 844 × 390 | 200 % | gauge `796 × 280` at (24, 168) · zone bar at y 464 · value rows `796 × 499.92` at (24, 492), power row `758 × 87.98` at (24, 528) · control band `796 × 135.95` at (24, 991.92) · action bar unchanged at (0, 301) |
  | laptop 1440 × 900 | 100 % | stats column `364.28 × 360` at (24, 88) · power cell `364.28 × 110` · target cell `364.28 × 58` at (24, 214) · chart column `995.70 × 725` at (420.28, 88) · chart panel `995.70 × 645` · **chart plot area `961.70 × 555` at (437.28, 165)** · rail band `961.70 × 56` at (437.28, 101) · overview `995.70 × 64` at (420.28, 749) |
  | laptop 1440 × 900 | 200 % | stats column `364.28 × 972` at (24, 88) · power cell `364.28 × 268` · target cell `364.28 × 140` at (24, 372) · chart column `995.70 × 972` at (420.28, 88) · chart panel `995.70 × 892` · **chart plot area `961.70 × 802` at (437.28, 165)** · rail band `961.70 × 56` at (437.28, 101) · overview `995.70 × 64` at (420.28, 996) |

  The chips row appears (empty → strip → notice → resolved) inside the footer
  the ScaleStepper already sizes (its 56 px box sets the footer height at
  100 % text), so the chart column, the plot area and the stats column keep
  their boxes; the phone's cluster notice is the reserved row inside the
  gauge's free band, so the value rows never move.
- **Recorded — the compact 04 ride carries no chips strip**: the chips row is
  the wide L03 bottom-bar row (CS-13 decision 1: the phone's 844 px frame
  holds no topbar and no second bar; the compact screen keeps
  `data-cluster-role` and the reserved notice row, the Cluster screen carries
  the inventory). The phone box measurement therefore covers the value rows
  and the reserved notice row, and the NFR-50 "strip" states on the phone are
  the role attribute and the notice row; CLU-19's during-ride strip is drawn
  on the laptop ride only — flagged for the operator's review of the first
  runnable slice.
- **Tests** — `ui/src/fixtures/transport.test.ts` (the five new sets and the
  resolved-notice helper), `ui/e2e/cluster.spec.ts` (the extended six-width
  gate and the session-rows test), `ui/e2e/cluster-session.spec.ts` (the six
  tests above). No Rust change, no new command (the registry stays at 8).

## Cluster link indicator — three bars, no Connect/Disconnect, no `not reachable` (issue 633)

Operator finding 2 on the v0.1.27 Cluster screen (the paired row flickered between `not reachable`
and `connected` and carried a manual `Connect` button):

- **One shared indicator** — `ui/src/lib/linkBars.ts` + `.css`: three bars 4 px wide, 2 px gap,
  heights 6 / 10 / 14 px, bottom-aligned, 16 × 14 px box, filled `color.accent.brand` / empty
  `color.text.disabled`. `createLinkBars(level, label)` returns the `role="img"` wrapper with the
  three `aria-hidden` bars; `deviceLinkLabel(level)` reads `link strength N of 3` / `no link`
  (`screens.cluster.link.*`), `scoreLinkLabel(score)` reads `link score N of 3`. It is drawn by the
  wide CONNECTION cell (`ClusterRowWide.connectionSlot`), the compact trail
  (`ClusterRowPhone.connectionSlot`), the LEASES score column and the ride strip chips (CS-13).
- **No connection word, no manual switch** — `Connect` and `Disconnect` leave the Cluster screen
  (pairing is the only switch, CLU-02/CLU-22); `cluster_connect` / `cluster_disconnect` stay
  registered and are never called; `screens.cluster.words.connected`, `words.notReachable`,
  `actions.connect`, `actions.disconnect` are removed. `ClusterDeviceRow.connection` / `reachable`
  become `linkLevel: number | null` (paired rows only; `—` in the wide CONNECTION cell and no bars
  in the compact trail on this-device, nearby-only, refused-only and remembered rows).
- **Flicker stays in the core** — the screen renders `ClusterPairedPeerDto.linkLevel` and
  `clusterState` (both debounced in `sb-cluster`: 5 s silence for lost, two consecutive 2 s
  recomputes for a down step) and keeps no timer; the raw `connected` flag is not in a row's render
  signature, so a 1 Hz flap does not repaint the row (DOM test in `Cluster.test.ts`, e2e across all
  fixtures).
- **Contract additions** — `connectionSlot` on both row components (persistent, never cleared,
  `:empty` collapses), recorded in `docs/penpot/master-gaps.md` convention like `actionSlot`;
  `ClusterRowWide`'s `owns` cell holds the slot beside the text prop.
- **Docs** — `CLU-19` last clause and `NFR-55` amended in `docs/requirements.md`; the dated
  `2026-12-30` section appended in `docs/penpot/dsn-10-cluster.md`; OpenProject CSV regenerated.
- **Tests** — `ui/src/lib/linkBars.test.ts` (clamp, labels, bars, stylesheet contract);
  `ui/src/screens/Cluster.test.ts` (every level 0…3 from the fixtures wide + compact, `—` on
  unpaired rows, the flapping-`connected` DOM test, unpair-only actions, forbidden words across all
  fixtures); `ui/e2e/cluster.spec.ts` (no connection word / button on every fixture at 390 and
  1440, paired bars label, `Unpair` only).

## Choose workout estimate card — caption gone, smaller box (issue #656)

Operator finding 2 on the v0.1.27 Choose workout detail: „Workout View: `ESTIMATE · NO RIDE YET` please remove this and shrink down the box a bit".

- **Caption node removed** — the `<sb-section-label>` above the Duration / Work
  cells and its copy key `screens.chooseWorkout.estimateLabel` are gone; the
  card holds the `.sb-screen-choose-workout__estimate-row` with the two cells
  (`data-estimate="duration|work"`) only. No dead string stays in `strings.ts`.
- **Smaller card** — `padding: var(--space-2)` (8 px, was `--space-3` 12 px) in
  compact and in the wide panel, the stacked `gap` (8 px, only the label row
  needed it) is dropped and the row gap drops to `--space-2`: the compact box is
  66 px tall at 390 px instead of 96 px. The canvas-step fill
  (`--color-bg-canvas`), `--radius-md` and the `margin-inline: var(--space-4)`
  content-column inset of the v0.1.7 pass stay — the cells still sit on the
  same column as `Choose`.
- **Tests** — `ui/src/screens/ChooseWorkout.test.ts` (no `<sb-section-label>`
  in the card, the row is the only child, the two `data-estimate` cells stay),
  `ui/tests/choose-workout-css.test.ts` (8 px padding compact + wide, no gap in
  the card rule) and `ui/e2e/footer-bar.spec.ts` (the card at 390 px: no
  caption, two cells, x 32 / width 326 on the content column, height ≤ 72 px).

## Laptop start picture before the first frame (issue #660)

Operator finding 6 in the v0.1.27 round: the laptop window's own webview
background is white and the first frames are an empty canvas. The design
comment on issue #660 (read-only design card: the comment on
  https://github.com/xy8000/StatsBiker/issues/660) names the target picture and
  the mechanism; this section records what the UI half implements.

- **Composition** (`ui/index.html`, `ui/src/app.css`): one centred column on
  `color.bg.canvas` — the 96 px brand plate (`calc(var(--space-8) * 1.5)`), the
  app name `StatsBiker` (`app.name`, `--type-title-screen` 24/600, 30 px line
  box, `color.text.primary`), 8 px later the `Starting…` line
  (`app.boot.starting`, `--type-small` 13/400, 18 px line box,
  `color.text.secondary`) with the shared `.sb-spinner` ring (16 px, 8 px gap,
  `aria-hidden`) in front of the word. Block height 96 + 32 + 30 + 8 + 18 =
  **184 px**; `role="status"` on the status line; nothing focusable, no
  button, no link, no rail, no header, no footer, no version string, no
  progress and no second ring. Dark and light come from the tokens only — no
  `[data-theme]` rule of its own. The layer is `position: fixed; inset: 0`
  with the opaque canvas fill and `overflow: hidden`, so a window shorter than
  the column clips it instead of scrolling.
- **Plate**: the icon master `docs/brand/statsbiker-icon.svg` inlined unchanged
  (the rounded-square `rx=116` background of issue 684 and both `#1F5EFF` mark
  paths), no
  radius, rim, filter or shadow, it does not theme. `ui/index.html` sits
  outside `scripts/check-token-usage.py` (which walks `ui/src`), so
  `ui/tests/start-picture.test.ts` pins the inline SVG to the master, the
  `width`/`height` attributes to 96 px (the dev-server gap before the
  stylesheet lands holds the plate; a presentation attribute cannot read a
  custom property, the CSS rule does the token arithmetic) and the `Starting…`
  literal to `t("app.boot.starting")` — the one string #563 deleted and this
  card puts back in `ui/src/copy/strings.ts`.
- **Motion**: the one `sb-start-in` keyframe (opacity 0 → 1, `var(--motion-fast)`
  120 ms, `var(--easing-decelerate)`, one iteration, `both`) on the column; the
  ring turns from the shared `ui/src/lib/spinner.css` rule (960 ms, linear,
  infinite, `transform` only). Nothing but `transform` and `opacity` animates
  (style-guide §11 rules 1–2) and no layout animation exists. Reduced motion is
  the global `theme/base.css` rule: every duration becomes `motion.instant`,
  one iteration → the column appears whole and the ring rests with its brand
  head at 12 o'clock; no `@media` in `app.css`.
- **Mechanism** (and the #563 relationship): the picture is a static node in
  the delivered document — the first webview frame, before any JavaScript
  runs — and `mount()` removes it with `root.replaceChildren(shell)` in the
  same synchronous statement that appends `<sb-app-shell>`, i.e. before
  `app.ts`'s `boot()` paints the requested route. No timer, no promise, no
  read, no gate, no `app.ts` change: the #563 invariants hold by construction —
  first paint is never delayed (0 ms), `.sb-app-shell__start` / the 300 ms
  `#bootHintTimer` / `data-boot` stay deleted, the failed-start error state
  with `Retry` is never covered (the picture is out of the DOM before any read
  is asked and has no `z-index`), and the picture is not an overlay. The
  picture is on screen only for the webview's load-and-evaluate window; on a
  warm start that can be a single frame or nothing, and the pre-window store
  wait (≤ `STARTUP_BUDGET`) is not covered on purpose.
- **Window fill**: `apps/laptop/src-tauri/tauri.conf.json` carries
  `app.windows[0].backgroundColor = "#0E1116"` (the dark `color.bg.canvas`
  token, pinned to `docs/design-system/tokens.json` by the same test) so the
  webview's default white is never the first frame; the window is still built
  by the setup hook (`create: false`, issue 563). The Android/phone config is
  unchanged — the phone shares `index.html` and shows the same picture behind
  the OS splash.
- **Tests**: `ui/tests/start-picture.test.ts` (document pins, SVG master pin,
  string pin, `backgroundColor` pin, the picture's CSS contract), `ui/tests/
  app-shell-css.test.ts` (the shell sheet's only keyframe is `sb-start-in`,
  opacity only; no `sb-app-shell__start`, no `z-index`, no `sb-spin` copy),
  `ui/src/main.test.ts` (`mount(root)` replaces a pre-existing picture with the
  shell), `ui/src/app-boot.test.ts` (no `.sb-start-picture` in the shell on
  the first paint or in the failed-start error state), `ui/e2e/first-paint.spec.ts`
  (the served document ships the picture; with the built module script held
  back the picture is 96 px plate / 184 px column centred at 320 and 1440 px
  with no overflow and no control; after release the shell mounts and the
  picture count is 0; a rejecting bridge shows `Retry` with count 0; with
  `prefers-reduced-motion: reduce` the resting picture with zero running
  animations) — the three #563 tests of that spec stay untouched.
- **Recorded deviations**: the design card's §8 wording asked for the
  `width`/`height` attributes to equal `calc(var(--space-8) * 1.5)`; the
  attributes carry the resolved `96` and the token arithmetic lives in the
  `app.css` rule (custom properties do not resolve in presentation
  attributes). The status word sits in its own `<span
  class="sb-start-picture__word">` (the #508 shape, named as the design
  comment's snippet had bare text): the turning ring's transformed box is
  scrollable overflow of the 18 px flex line, which the NFR-63 clipped-text
  gate reads as 2 px of clipped text unless the line holds no text node. Penpot is off (2026-12-20) — no master; the anchors are the
  #508 comment on issue 508 and this design comment. The design's
  `docs/style-guide.md` sentence landed in §11 rule 6 (one sentence, no new
  value, no new token).
## Laptop fullscreen: exit on ride end and F11 toggle (issue 794)

The operator reported that ending a workout on the laptop left the window
fullscreen: the ride header's toggle was the only control, and it disappeared
with the screen. The shell now owns the window's fullscreen state; the ride
toggle asks for a change and mirrors the answer.

- **One owner — `ui/src/app.ts`** — `#fullscreen` plus `#fullscreenWanted` /
  `#fullscreenOrder` / `#fullscreenQueue` serialise every `set_fullscreen`
  request (the last ticket wins, a refusal changes nothing and never enters the
  shell's error state). The accepted state lands on the host as
  `data-fullscreen="true|false"` (e2e/DOM handle; `render()` never touches it).
  The route setter calls `#deactivateFullscreen()` when `workout` is left for
  any other route (guarded leave → summary, end-decision discard → home, the
  poll's session-stopped summary, mirrored-member home, nav/back); `#fail`
  calls it too when the mounted screen is `workout` (the error state unmounts
  the screen with the route unchanged). `#syncScreen`'s wide↔compact flip is
  deliberately NOT an exit. A window that was never fullscreen sends nothing.
- **The screen is a stateless presenter** — `ui/src/screens/Workout.ts` drops
  `#fullscreen` and its `setFullscreen` call; the wide header toggle emits
  `sb-action { name: "fullscreen" }` (`WORKOUT_ACTIONS.fullscreen`,
  `ui/src/screens/workout/actions.ts`) and the shell answers with
  `Workout.reflectFullscreen(on)` (module state read by
  `syncFullscreenButton`; a compact screen builds no wide parts). A ride
  mounted while the window is already fullscreen (F11 on another route)
  renders pressed.
- **F11 app-wide** — a shell `keydown` listener on `window` toggles fullscreen
  on every route (ride, home, summary, error state, open dialogs); modified
  combos (`ctrl`/`alt`/`meta`/`shift`), `repeat` and already `defaultPrevented`
  events pass through, and F11 types no character so text inputs need no
  exception. **Esc is not bound** — the report asks for F11 only and `Escape`
  belongs to the dialogs/sheets. In a desktop-Chrome preview of the fixture
  harness the browser itself owns F11; Playwright and the Tauri WebKitGTK
  window deliver the keydown to the page.
- **No Rust change** — `set_fullscreen { fullscreen }` already accepts both
  directions and is stateless (`crates/sb-shell-core/src/commands.rs`).
- **Decisions recorded** — exit guard in the shell, not `Workout.unmount()`
  (the screen's `unmount()` also runs on a wide↔compact layout flip and F11
  needs an owner outside the ride screen); Esc not bound; no fixture/`ipc.ts`/
  `strings.ts` change.
- **Tests** — `ui/src/screens/workout/wide.test.ts` (toggle emits the action
  and calls no command; `reflectFullscreen` flips pressed/label/path; compact
  screen builds no wide parts), `ui/src/app-live.test.ts` (header toggle, F11
  on the ride and on other routes, ignored keydowns, refusal, every exit path:
  guarded leave, end-discard, poll-stopped summary, `#fail`, route change,
  windowed leave sends nothing, fresh mount unpressed, the held-request
  serialisation and the stale refused answer), `ui/e2e/fullscreen.spec.ts`
  (F11 and the toggle on the built harness, exit on the guarded leave, F11 on
  the summary).

## Laptop ride fullscreen toggle (issue #658)

Operator finding 4 on v0.1.27: „Please add a fullscreen button while riding on a
laptop". The shell half landed in PR #664 (`set_fullscreen { fullscreen }` → `()`,
registered in the shell's handler list); this is the UI half.

- **Wrapper and fixture** — `setFullscreen(fullscreen)` in `ui/src/ipc.ts`
  (`invoke<void>("set_fullscreen", { fullscreen })`), a stateless fixture answer
  `set_fullscreen: null` in `ui/src/fixtures/transport.ts` and the command entry in
  `transport.test.ts`'s wrapped-command list. `ipc.generated.ts` is unchanged (the
  command answers no DTO).
- **The control** — one glyph button `.sb-screen-workout__fullscreen` in the
  contract `RideTopbar`'s trailing slot (since issue 691; see the section below on
  `## Laptop ride header: fullscreen toggle in the topbar (issue 691)`). It is
  built with the shared `createIconButton` (44 px target through
  `--density-target-min` at analysis density), has `type="button"`, `aria-pressed`
  (`false` → `true`), and its accessible name comes from the catalogue
  `screens.workout.fullscreen` (`Fullscreen` / `Exit fullscreen`). Pressed carries
  `--color-bg-subtle`, the glyph (an inline SVG four-corner-bracket pair) carries
  `--color-text-primary` — tokens only.
- **State** — the screen flips `#fullscreen` only after `set_fullscreen` resolves;
  a refusal (the Android phone's non-retryable `ErrorDto`, no desktop window) is
  swallowed like `set_screen_awake` and leaves the button and the screen unchanged.
  The compact phone composition does not render the button.
- **Recorded conflict** — superseded by issue 691: the #658 workaround (a
  screen-level sibling beside the topbar, pressed fill `--color-bg-raised`, text
  glyphs `⤢` / `⤡`) is gone; the contract `RideTopbar` now carries the
  `trailingSlot` the control lives in (see the next section).
- **Tests** — `ui/src/ipc.test.ts` (wrapper payload both ways),
  `ui/src/fixtures/transport.test.ts` (wrapped command + stateless ack),
  `ui/src/screens/workout/wide.test.ts` (toggle over the fixture transport, refused
  call leaves the screen unchanged, no button in the compact composition),
  `ui/tests/wide-ride-css.test.ts` (top-row rule, pressed fill, 44 px icon-button
  box, role inset) and `ui/e2e/wide.spec.ts` (the button on the L03 ride: label,
  `aria-pressed`, click toggles both ways). The six-width gate (`e2e/smoke.spec.ts`,
  `e2e/workout-paused.spec.ts`) measures the button at 1200/1440/1920.

## Laptop ride header: fullscreen toggle in the topbar (issue 691)

Operator finding on v0.1.29: the fullscreen button sat beside the header on the
page canvas (black in the dark theme) and its `⤢` / `⤡` text glyphs were the wrong
metaphor. The control moved into the ride header and the icon pair was replaced.

- **Placement — `RideTopbar.trailingSlot`** — `ui/src/components/RideTopbar.ts`
  gains a consumer-owned trailing slot (`trailingSlot` getter, built once by
  `ensureParts()`, never cleared by `render()`, reachable before connect — the
  `DialogForm.bodySlot` / `LaptopShell.contentSlot` pattern). Region order stays
  fixed (NFR-30): exit → name → scale host → trailing slot. No new attribute or
  prop; an empty slot renders nothing. `ui/src/screens/Workout.ts::ensureWideParts`
  appends the existing `createIconButton` button into the slot, so the top row
  holds only the `sb-ride-topbar` and the absolute cluster role slot. The
  header's `--color-bg-surface` is the button's backdrop at rest and its 1 px
  bottom hairline now runs the full window width. CSS in `RideTopbar.css`:
  `.sb-ride-topbar__trailing` is a flex row pinned by `margin-inline-start: auto`,
  reset to `0` by `.sb-ride-topbar__scale:not([hidden]) + .sb-ride-topbar__trailing`
  when the nested scale control is visible (the ride always hides it, WKT-29).
- **Surface and pressed state** — the `Workout.css` base rule declares no
  background (the header shows through) and keeps `--radius-sm` (the exit
  control's own corner); pressed is `[aria-pressed="true"]` with
  `background-color: var(--color-bg-subtle)` — a step from `bg.surface` in both
  themes (`bg.raised` equals `bg.surface` in light theme), never a rim or shadow.
  No new transition: `base.css` zeroes transition durations under reduced motion.
- **Icon** — one inline `<svg class="sb-screen-workout__fullscreen-icon">`
  (`viewBox 0 0 24 24`, `fill: none`, `stroke: currentColor`, `stroke-width: 1.5`,
  `aria-hidden`, `focusable="false"`) with one `<path>`; `fullscreenIcon()` and
  the two `d` consts live in `Workout.ts`. Enter brackets on the 4/20 frame, exit
  brackets on the 8/16 frame. The 24 × 24 box is `display: block` so the shared
  glyph span adds no baseline slack. `createIconButton` widened to
  `glyph: string | Node` (a string still sets `textContent`); `screens.workout.fullscreen.glyph`
  / `exitGlyph` were deleted from `strings.ts` (a `d` string is not copy); `label`
  / `exitLabel`, the 44 px button and `aria-pressed` are unchanged.
- **Recorded conflicts** — (1) the frozen `docs/design-system/component-contract.*`
  record is the Penpot master read (Penpot paused) and draws no trailing control:
  the code-side extension is recorded here, neither file is edited, no baseline
  entry moves (RideTopbar is a landed module). (2) style-guide §19's 56-high
  header vs the contract's 64 px `cmp / ride-topbar` is the existing recorded
  deviation, untouched; one sentence was added to §19 naming the trailing toggle.
- **Tests** — `ui/src/screens/workout/wide.test.ts` (placement inside the
  topbar, SVG/path `d` states, refused call, compact absence),
  `ui/src/components/RideTopbar.test.ts` (trailing slot order, persistence across
  renders, reachable before connect, stylesheet rules), `ui/src/lib/iconButton.test.ts`
  (string and Node glyphs), `ui/tests/wide-ride-css.test.ts` (no base fill,
  `bg.subtle` pressed, 24 px icon box, no `bg-raised`, role inset) and
  `ui/e2e/wide.spec.ts` (containment on the header surface and RIDE_BOXES
  stability at 1200/1440/1920); the six-width gate in `smoke.spec.ts` /
  `workout-paused.spec.ts` measures the button at every width.

## One Sync page per connection (issue 657, 2026-12-30)

Operator finding in v0.1.27: clicking a connection in Settings showed every provider. Each
Settings SYNC row now opens the shared Sync screen scoped to its connection.

- **Decision — the provider rides the route context, not route names.** A Settings SYNC row's
  action carries the word beside the route: `{ name: "openSync", route: "sync", provider:
  "intervals" | "strava" | "garmin" }` (`Settings.ts::openSyncSurface`, read from the clicked
  row's `data-destination`). The shell stores it (`#syncProvider`) and hands it to the mounted
  screen as `ScreenContext.provider` — the same pattern as the `summary` route's
  `rideId`/`mergedFrom` context. There is still ONE `sync` route, ONE `SCREENS.sync` module and
  no per-provider route names in `ROUTE_TABLE` / `SCREENS` / `WIDE_ROUTES` /
  `WIDE_NAV_BY_ROUTE` / `WIDE_TITLE_KEYS` (three routes would have tripled every pinned map and
  the six-width smoke list for one shared screen, and the back edge, the `#syncOrigin` memory,
  the audit detour and the settings rail highlight already key on `sync`). The word is validated
  with `isSyncProvider()`; an unknown word is treated as absent.
- **What a scoped page draws.** Title = the connection's catalogue name (`Intervals.icu` /
  `Strava` / `Garmin Connect`) in the phone `ScreenHeaderPhone` and in the wide LaptopShell
  header; only that provider's `section.sb-screen-sync__provider[data-destination]` is visible —
  the other two stay in the DOM but `hidden`, their options inside them; the `DESTINATIONS`
  overline is hidden (no list to name); the state line (phone) and wide subtitle is that
  connection's own state word; the `QUEUE` rows are the ones whose `destination` matches, and the
  Garmin import row shows on the Garmin page only. `Sync now`, the credential surface, Field
  mapping, ATHLETE VALUES, the disconnect sheet and the wide `Audit log ›` link are shared and
  unchanged — one `makeProvider()` builder, one `renderProvider()` renderer, no copied screens.
- **Back returns to Settings** (the existing `#syncOrigin` rule). The audit detour keeps the
  provider context as well as the origin: Settings → Intervals.icu → Audit log → Back lands on
  the same scoped page.
- **Direct mount = the unscoped page.** `?route=sync` (dev harness, e2e), `navigate("sync")`, or
  the audit log's back edge with no known origin mounts `sync` without a provider: the page then
  draws every connection in `SYNC_PROVIDERS` order with the aggregate state line and the full
  queue — the behaviour before issue 657. `app.test.ts` and `Sync.test.ts` pin both shapes.
- **Tests** — `ui/src/screens/Settings.test.ts` (each row's action carries its own provider),
  `ui/src/screens/Sync.test.ts` (`one Sync page per connection`), `ui/src/app.test.ts` (three
  Settings rows, unknown word, direct mount), `ui/src/app-wide.test.ts` (wide header title, audit
  detour), `ui/e2e/routes.spec.ts` (Settings entry + audit detour titles), `ui/e2e/sync.spec.ts`
  (the new test: each Settings row opens only its own connection, compact 390 + wide 1440).

## Cluster screen: members vs. not in the cluster, big cluster status, link bars only (issue 668, 2026-12-30)

The UI half of #668 per the design comment on the issue (the source of truth; nothing drawn in
Penpot).

- **`ui/src/screens/Cluster.ts` / `Cluster.css`** — the big cluster status head
  (`.sb-screen-cluster__status`, `data-status` / `data-mark`, `role="status"` on the word, the
  16 px mark box with the tone dot or the shared `.sb-spinner` ring for `joining` / `syncing`, the
  role word + quorum chip subline or the `no session` caption). It reads ONE core-owned field,
  `ClusterStateDto.clusterStatus` (never the raw `clusterState`; the UI keeps no timer) and its
  nodes persist across the 1 Hz poll, so a settled word never flickers. Below it the fixed order:
  status head -> notice band -> `Cluster members` (from `session.members[]`: own row `this device`,
  role word, bars from the paired peer, `Unpair`) -> `Not in the cluster` (this device when not in
  the membership table, paired non-members, nearby-only, refused-only) -> `Leases` -> `Remembered`
  (read-only, from `session.known`, after `Leases`). The `STORE —` line was removed in issue 693. The per-device state word,
  the 8 px state dot and the wide `STATE` column are gone; the three bars stay. Helpers:
  `clusterStatusWord`, `clusterStatusMark`, `clusterMemberRows`, `clusterNotInClusterRows`,
  `clusterRememberedRows`; `clusterDeviceRows` and `clusterStateWord` are removed.
- **`ui/src/copy/strings.ts`** — `screens.cluster.sections.members` / `notInCluster` /
  `remembered`, `status.noSession` / `status.noSessionLine`, `words.priority` /
  `words.rememberedBy`; `sections.devices`, `columns.state`, `session.empty`, `quorum.held` and
  `words.remembered` removed. Issue 763: the eight head display words are sentence-case
  (`No session yet`, `Joining`, `Reconnecting cluster`, `No quorum`, `Synced`, `Syncing`,
  `Degraded`, `Error`) with the new key `screens.cluster.status.joining` (`roles.joining` stays
  the ROLE cell word); the lowercase contract words remain in `data-status` and the Diagnostics
  cluster log.
- **`ui/src/theme/base.css`** — `--cluster-member-columns` and `--cluster-nonmember-columns`,
  consumed by the caption rows and the rows of each list; the per-row dot is hidden on both lists
  and the dot track dropped.
- **Fixtures** — `ui/tests/fixtures/cluster-state-paired-only.json` (the live Pixel capture:
  paired and connected, `session: null`, `clusterStatus: "no session"`) and
  `ui/tests/fixtures/cluster-state-nonmember.json` (a formed session with a paired peer outside
  the membership table), wired as `?route=cluster&fixture=cluster-paired-only` /
  `cluster-nonmember` in `ui/src/fixtures/transport.ts` and the name list in `transport.test.ts`.
- **Docs** — `docs/penpot/dsn-10-cluster.md` carries the dated issue-668 section (rows 632–639);
  `docs/requirements.md` amends CLU-23 and CLU-19 and `python3 scripts/export-openproject.py`
  regenerates `docs/openproject/work-packages.csv`.
- **Tests** — `ui/src/screens/Cluster.test.ts` (word/mark table, empty `clusterStatus` renders no
  head, the head node identity while `clusterState` flips, membership split, no repetition,
  remembered placement, collisions across both lists, no per-device state word), the component
  tests unchanged (`ClusterRowWide` / `ClusterRowPhone` keep the `state` prop, collapsed with
  `""`), `ui/tests/cluster-css.test.ts`, `ui/src/fixtures/transport.test.ts`, and
  `ui/e2e/cluster.spec.ts` (six-width gate incl. the two new sets, head, both lists, per-list
  caption alignment, no state word on any row, the Pixel capture).

## Rounded table surfaces aligned to the card edges (operator request 2026-12-30)

One shared table-block component — `ui/src/lib/tableSurface.css` (`.sb-table-surface`,
side-effect imported like `.sb-table-band`, non-contract because
`docs/design-system/component-contract.json` names no table-surface component) — rounds every
table block so its outer edges and corner radius read the same as the cards above, below and
beside it.

- **Owned by the component**: `box-sizing: border-box` + `inline-size: 100%` (outer edge on the
  cards' x), `border-radius: var(--radius-md)` with the `.sb-table-surface-lg` opt-in
  (`var(--radius-lg)`), `background-color: var(--color-bg-surface)`, `overflow: hidden` (the
  `.sb-table-band` header's top corners, the first/last row, row hover fills and the History
  selected-row outline clip to the radius; no table header is sticky), and the 1 px rim in the
  card rim token `var(--color-border-surface)` (no highlighted rim, v0.1.4 rule).
- **Rim without column shrink**: the rim is an inset `outline` (`outline-offset: -1px`), not a
  `border`. A border would shrink the content box by 2 px and, with `border-collapse: collapse`,
  shift the first column; an inset `box-shadow` sits below the cells and is covered by the accent
  band / hover fills. The outline paints over the cells, follows the radius, and leaves every
  column width and edge (ISSUE-259) untouched.
- **Migrated surfaces** (`sb-table-surface` added to the table element; the per-screen
  `inline-size: 100%` copies removed):
  - History wide table — `ui/src/screens/History.ts` `.sb-screen-history__wide-table` (md).
  - Summary — `Summary.ts` `.sb-screen-summary__wide-zone-table` (power and HR-zone tables) and
    `.sb-screen-summary__interval-table` (one element for phone and wide) **lg**, matching the
    `radius.lg` ChartPanel column they sit in.
  - Devices — `Devices.ts` `.sb-screen-devices__table`, the `role="table"` element itself (md).
  - Cluster — `Cluster.ts` `.sb-screen-cluster__devices-table` (both lists) and
    `.sb-screen-cluster__leases-table`, the `role="table"` elements themselves in wide, the same
    rounded blocks on the phone (md).
  - AuditLog — `AuditLog.ts` `.sb-screen-audit-log__table` in the wide wrapper (md).
- **Recorded style-guide conflict / reading**: `docs/style-guide.md` §5 lists `radius.none` for
  "table cells" and §6 lists `elevation.0` for tables. Rounding the table **block** changes
  neither: the cells stay square and the block stays flat — the guide now carries the reading in
  §5 and §19 (one line each). `docs/penpot/*` is untouched.
- **Measured edges** (Chromium, built `ui/dist`, 2026-12-30; table block edge x vs the card /
  column it aligns to, computed `border-top-left-radius`):

  | Screen | Width | Table block (left … right) | Aligned to | Radius |
  |---|---|---|---|---|
  | Summary (phone interval table) | 390 | 16.0 … 374.0 | stats column 16.0 … 374.0 | 12 px |
  | Summary (zone + interval tables) | 1200 | 459.1 … 1176.0 | ChartPanel 459.1 … 1176.0 | 12 px (panel 12 px) |
  | Summary (zone + interval tables) | 1440 | 656.0 … 1416.0 | ChartPanel 656.0 … 1416.0 | 12 px (panel 12 px) |
  | History (wide table) | 1200 | 88.0 … 1176.0 | wide column 88.0 … 1176.0; chips 8 px | 8 px |
  | History (wide table) | 1440 | 264.0 … 1416.0 | wide column 264.0 … 1416.0; chips 8 px | 8 px |
  | Devices (wide table) | 1200 | 88.0 … 1176.0 | value grid 88.0 … 1176.0; value cards 8 px | 8 px |
  | Devices (wide table) | 1440 | 264.0 … 1416.0 | value grid 264.0 … 1416.0; value cards 8 px | 8 px |
  | Cluster (phone tables) | 390 | 16.0 … 374.0 | section column 16.0 … 374.0 | 8 px |
  | Cluster (device + lease tables) | 1200 | 113.0 … 1151.0 | section column 113.0 … 1151.0; ClusterBlock 8 px | 8 px |
  | Cluster (device + lease tables) | 1440 | 289.0 … 1391.0 | section column 289.0 … 1391.0; ClusterBlock 8 px | 8 px |
  | AuditLog (wide table) | 1200 | 104.0 … 1160.0 | overline band 104.0 … 1160.0 | 8 px |
  | AuditLog (wide table) | 1440 | 280.0 … 1400.0 | overline band 280.0 … 1400.0 | 8 px |

  History, Devices and AuditLog have no table at 390 px (History and AuditLog are list
  compositions on the phone, the Devices route mounts the compact Pair surface there); Summary
  and Cluster carry a table at every measured width.
- **Tests**: DOM assertions in `History.test.ts`, `Summary.test.ts`, `Devices.test.ts`,
  `Cluster.test.ts`, `AuditLog.test.ts` (every table element carries `sb-table-surface`, Summary
  also `sb-table-surface-lg`); `ui/tests/table-surface-css.test.ts` (CSS contract via
  `css-contract.ts`: no colour literals, every `var()` resolves, the surface pins radius / fill /
  rim / clip / border-box / full width, every screen imports the sheet, no screen keeps a copy);
  `ui/e2e/table-surface.spec.ts` (edges + computed radius per table family at 390 / 1200 / 1440).

## Live Settings refresh (issue 692)

- **Settings polls while mounted** (`ui/src/screens/Settings.ts`, `SETTINGS_POLL_MS = 100`):
  `athlete_settings` and `cluster_state` every 100 ms; `retention_state` and `sync_status`
  every tenth tick (1 s — the keystore read and retention preview are too costly at 10 Hz).
  One refresh in flight, a hidden document skips the tick, `unmount()` clears the timer and
  bumps the module tokens so a late answer is dropped. A failed poll keeps the last values
  (`retention_state`, `sync_status`) and never sets the screen error state; `cluster_state` is
  the exception since issue 759 — a failed poll flips the Cluster row to failed and the next
  good tick recovers (see the issue 759 section). The UI keeps no store: it re-reads the
  existing commands and renders the DTOs.
- **Dialog guard** — `applyRefreshed(dto, retention)` deep-compares with the rendered DTOs:
  unchanged is a no-op; a changed value while a dialog or save is open stays pending and is
  applied when the dialog closes, so a poll never closes an open dialog or overwrites a draft.
- **`CLUSTER_POLL_MS = 100`** in both `app.ts` (ride cluster block) and `Cluster.ts` (Cluster
  screen) so cluster status/role meets the issue 692 p95 ≤ 200 ms control-path target.
- **Tests**: `Settings.test.ts` (replicated FTP change visible within one poll, open dialog
  guard, unchanged poll renders nothing, hidden document skip, unmount stops the poll, slow
  retention/sync cadence); `Cluster.test.ts` advances by the constant.

## Settings — the Cluster row is always present (issue 759)

Design source: the issue 759 brief and the UI/UX ack on #759 (written record; Penpot paused
since 2026-12-20).

- **Always-present row**: the `Cluster` row of the DEVICES section never hides. It carries
  `data-state` `pending` / `failed` / `ready` and its value is `clusterRowValue()` in
  `ui/src/screens/settings/cards.ts`: `Checking…` while the `cluster_state()` read is
  unanswered, `Could not read` when it failed, else the answered value `N paired · M connected`
  (or `No paired devices`) with the optional ` · <clusterStatusWord>` status-word suffix.
- **Contract change**: `Paired devices` keeps hide-until-answered; the DEVICES section is
  never hidden whole. A failed `cluster_state` poll flips the row to failed
  (`data-state="failed"`, `Could not read` in `--color-status-danger`, `Settings.css`) and the
  next good tick restores the answered value; `retention_state` / `sync_status` keep their last
  values on a failed poll (issue 692). No tolerant read sets the screen error state.
- **Row interaction**: the row stays the `PrefRow` control (`role="button"`,
  `tabindex="0"`, `action="openCluster"`, 48 px compact / 56 px wide ≥ 44) and always routes
  to the Cluster screen; with a broken read the Cluster screen shows `Could not read the
  cluster state` + `Retry`.
- **Tests**: `Settings.test.ts` pins the pending state (held fixture: `data-state="pending"`,
  `Checking…`, section standing, `openCluster` route) and the failed-poll flip with the
  next-tick recovery; `e2e/settings.spec.ts` covers the failed row and the route to the
  Cluster error state. Pending has no e2e — the fixture answers in a microtask, so the DOM
  test pins it.

## Mounted refresh on Home, Pre-ride check and ChooseWorkout (issue 714)

- **One shared helper** (`ui/src/lib/mountedRefresh.ts`, `MOUNTED_REFRESH_MS = 100`):
  `Home.ts` (`home_state`), `PreRideCheck.ts` (`pre_ride_check`, beside the existing
  `cluster_state` poll) and `ChooseWorkout.ts` (`workout_library`) re-read their own DTO while
  mounted with the Settings (issue 692) pattern — one request in flight, a hidden document skips
  the tick, `unmount()` clears the timer and bumps the token so a late answer is dropped, an
  unchanged DTO (same JSON) causes no render, and a failed poll keeps the last values with no
  error state. Settings keeps its own verified refresh unchanged.
- **Local state kept**: Pre-ride check keeps a one-tap control-mode override and a pending
  wide FTP edit (the polled DTO waits until the edit is cancelled or refused); ChooseWorkout
  keeps an open detail, an in-flight repeat edit and the import refusal dialog; Home and
  ChooseWorkout restore focus across a changed repaint (a rebuilt row regains focus through its
  workout id).
- **Audio flags (defect 4)**: no audio-control surface exists in the UI, so no audio-surface
  work was added here; the `ui/src/lib/tone.ts` flags stay local storage only.
- **Tests**: `tests/mounted-refresh.test.ts` (helper branches) and a per-screen describe in
  `Home.test.ts`, `PreRideCheck.test.ts` and `ChooseWorkout.test.ts` (replicated change within
  one poll, unchanged no render, hidden skip, one in flight, unmount late-answer drop, failed
  poll keeps values, focus and local edit/dialog guards).

## Cluster notice band — the resting status line (issue 697)

- **With no notice open the reserved 56 px band shows a status, never an empty box.** The band
  `.sb-screen-cluster__band` holds exactly one visible row: the notice `.sb-screen-cluster__notice`
  while `session.notice` is set, otherwise the resting row `.sb-screen-cluster__resting` (a second
  persistent sibling, appended after the notice row in fixed order). Both toggle `hidden`; nothing
  is added, removed or reordered, so the band keeps its 56 px and a notice arriving or clearing
  shifts nothing.
- **Copy** (`screens.cluster.session.resting.*`, one line per settled `clusterStatus` word):
  `synced` → `Session healthy · all devices in sync`; `syncing` → `Catching up · changes are on
  their way`; `joining` → `Joining · the session snapshot is on its way`; `no quorum` → `No
  quorum · recording continues, writes wait`; `reconnecting` → `Reconnecting · the session keeps
  running here`; `degraded` → `Degraded · a device is behind, data may lag`; `error` → `Sync
  error · an exchange with a device failed`. Unknown words print as-is; `""` and `no session`
  while a session exists leave both rows hidden (`band[data-state="empty"]`). No second copy:
  `restingText` mirrors `noticeText`.
- **Attributes**: `band[data-notice]` is unchanged (`""` without a notice, `notice.kind` with
  one); `band[data-state]` is `notice` | `resting` | `empty`; `resting[data-status]` is the settled
  word (absent when hidden). The dot tone is the head's own map (`synced` success; `joining` /
  `syncing` info; `no quorum` / `reconnecting` / `degraded` warning; `error` danger; unknown
  neutral) — tokens only, no ring, no `role`/`aria-live` (the head is the live region).
- **Error precedence (issue 763):** an `error` status outranks an open notice — the resting row
  (`Sync error · an exchange with a device failed`) takes the band, the notice row hides with an
  empty label, and `band[data-notice]` keeps the queued kind until the status leaves `error`.
  Every other status keeps notice-first; no node is added, removed or reordered.
- **Tests**: `Cluster.test.ts` (resting word table + head/band agreement, notice ↔ resting swap
  with node identity and one visible row, `empty`/`no session`/unknown words, node identity over
  four 1 Hz repaints), `tests/cluster-css.test.ts` (resting tokens, label type, band 56 px, no
  animation), `e2e/cluster.spec.ts` (resting line on `cluster-mirror` and `cluster-reconnecting`,
  notice wins on `cluster-record-only`, band height 56 at both widths, 0 px band/members shift).

## Cluster row rhythm (issue 727)

- **One row box for every Cluster list row** (device wide, device phone, lease, remembered):
  `padding-block: var(--space-2)` (8/8), `padding-inline: var(--space-4)` (16, style-guide §4
  "list row inset 16"), a 1 px `--color-border-subtle` divider **on the row's bottom edge** (the
  `DeviceRow` pattern), min-block-size 56 wide / 64 compact — so every row type is 56 / 64 px at
  rest and an action row grows only by its density control height (44 wide → 61, 56 compact → 73).
- **Contract row components untouched (recorded conflicts).** The screen hides the `ClusterRow*`
  in-row `__rule` (`.sb-screen-cluster__list .sb-cluster-row-wide__rule, …-phone__rule { display:
  none }`) and draws `border-block-end` on the row host; the phone list grid override drops the
  `rule` area row (`grid-template-areas: "name trail" "meta trail"`), since the hidden rule's
  area row would otherwise keep its 4 px row-gap. The row action buttons lose the compact
  `padding-inline: 8` override, so the contract `sb-button-secondary` keeps its master 16 px
  padding at both densities (the same `Unpair` label was 66.8 px on the phone vs 82.8 px wide;
  now the same width at both); the row's 16 px inset is the only action inset and the button's
  right edge is flush with the row's content edge (16 px inside the rule).
- **Screen-level rows and lines take the same inset.** `.sb-screen-cluster__columns` (wide
  caption) gets `padding-inline: var(--space-4)`; the lease caption `.sb-screen-cluster__lease-columns`
  and the wide `.sb-screen-cluster__lease-row` move from an 8 px to the 16 px column gap the device
  tables use; `.sb-screen-cluster__lease-row`, `.sb-screen-cluster__remembered`, `__empty`,
  `__scan`, `__action-error` and `__session-empty` get `padding-inline: var(--space-4)`; the wide
  remembered row sets `gap: 0` so it is the 56 px box (was 57). `__loading` stays centred.
- **Remembered on the shared table surface.** The `Remembered` list is wrapped in
  `div.sb-screen-cluster__remembered-table.sb-table-surface` like the other three list blocks
  (style-guide §19 "the table block is a rounded card surface"); the section is still attached
  only while there are remembered rows.
- **Table cards end on the divider.** Every device, lease and remembered table card's bottom edge
  is its last row's bottom edge (before: the device card showed an 8 px strip under the last
  `__rule`, which sat inside the row box).
- **Before / after (built `ui/dist`, fixture `cluster`, 390 × 844 / 1440 × 900):**

  | | before 390 / 1440 | after 390 / 1440 |
  |---|---|---|
  | row heights (no action / action) | 65, 81 / 61, 69 | 64, 73 / 56, 61 |
  | text left (row / lease / remembered / caption) | 16 / 289 | 32 / 305 |
  | action button padding / width (`Unpair`) | 8, 66.8 / 16, 82.8 | 16, 82.8 / 16, 82.8 |
  | divider vs row box bottom | 9 px above | on the bottom edge |
  | clipped text / horizontal overflow | 0 / none | 0 / none |

  Measured after at 600/768: rows 64/73, text left 40; at 1200/1920: rows 56/61, text left
  129 / 545. Screen column height: 993 compact (was 1018), 876 wide (was 906).
- **Empty-note copy (issue 727):** the 16 px inset left a 326 px content box at 390 and the old
  53-char note (`No other StatsBiker device on this local network yet.`, 342.1 px) wrapped to two
  lines (52 px), breaking the issue 499 no-layout-shift switch by 18 px. `screens.cluster.emptyNearby`
  is now `No other device on this local network yet.` (271.9 px → one 18 px line, 34 px box = the
  `Scanning` line, same top) — verified at 390/600/1440; `local network` kept per the issue 516 record.
- **Unchanged:** page gutter, `.sb-screen-cluster__body` padding, status head, band, section gap
  (24), section rule, `DeviceRow` (Pair / Pre-ride check screens are untouched), the token files
  and the component sheets/baseline.
- **Tests:** `ui/tests/cluster-css.test.ts` (rhythm test: host inset + bottom-edge divider,
  hidden rules, two-row phone areas, the screen-level insets, lease 16 px gaps, wide remembered
  gap 0, no compact action padding override), `ui/src/screens/Cluster.test.ts` (remembered list on
  the surface block in both layouts, none when `known` is empty), `ui/e2e/cluster.spec.ts` (six-
  width row action test: button flush with the row content edge, exact 64/56 and 73/61 heights;
  `nearbyLine` inset check; new "one row box" test: button padding 16 + width parity across
  densities, every table card ends on its last row, one text left edge for row/caption/lease/
  remembered, remembered on `.sb-table-surface`).
## Long device names — one-line truncation (issue 732)

- **One shared rule**: `ui/src/lib/nameCell.{css,ts}` (`.sb-name-cell` = `min-inline-size: 0`,
  `overflow: hidden`, `text-overflow: ellipsis`, `white-space: nowrap`; `writeNameCell(el, name)`
  writes the text, adds the class and repeats the full name in `title`; `clearNameCell` undoes it).
  The accessible name is the text itself and stays complete — no `aria-label`.
- **Surfaces**: `DeviceRow` (pre-ride, Pair connected), `ClusterRowWide` name text,
  `ClusterRowPhone` name, `DeviceChip` label (via its own `render()` override over
  `DotLabelChip`), the cluster remembered and lease names, the Devices L08 device cell, panel title
  and priority name, and `ListTile` device titles through the new opt-in `truncate-title` boolean
  (Home device line, Pair scan tile). Workout and permission ListTile titles keep wrapping.
- **Recorded conflict**: style-guide §7 rule 1 (the "nothing truncates" reading in the component
  headers) is superseded for device names by issue 732; NFR-63 ("the title truncates before a
  control moves") is the authority. The four component header comments were updated.
- **Deliberate exclusions**: the NavRail rail-foot label (`kind · name · state` ends in the state
  word — style-guide §20 rule 3), the ScreenHeaderPhone subtitle, and prose lines that embed the
  name (DeviceRow meta, cluster `__remembered-meta`, `__lease-owner` / `__lease-permit`): at 390 px
  the remembered row is 73 px and the lease row 101 px with the 47-char name because of those
  sentences, not the name cell.
- **Tests**: `tests/name-cell-css.test.ts`, `src/lib/nameCell.test.ts`, the per-surface assertions
  in the component/screen test files, and `e2e/long-device-name.spec.ts` (long name written into
  the mounted name cell: row height equals the stock height, ellipsis active, `title` carries the
  name, no layout violation at 390 / 1200 / 1440).

## Summary power curve — Ride / Max and the 6 h ladder (issue #788)

- **Spec**: the Architect comment on #788 (binding) plus the operator feedback of 2027-01-01
  (dense 1-2-3-5 ladder in the BE — 23 durations 1 s … 6 h, 60 s explicit, whole minutes after
  60 s; the ride's own length appended as the final point when off-ladder; the mean-max caption).
  BE half merged in PRs #791 and #793 (`SummaryDto.powerCurveMax`, `powerCurve` on the dense
  ladder + ride-length endpoint). UI only: `ui/src/ride/PowerCurve.ts`, `ui/src/ride/uplot.ts`,
  `ui/src/screens/Summary.ts` / `Summary.css`, `ui/src/copy/strings.ts`, fixtures, tests, e2e.
- **Piece list**:
  - `uplot.ts` `PlotTheme.aux` = `cssToken("--series-aux", "CanvasText")` (no token changes).
  - `PowerCurve.ts`: `powerCurveData(ride, max)` → `[x, ride]` or `[x, ride, max]` over the
    sorted union of durations with `null` gaps; `powerCurveXMax` (max duration of both, clamped
    `[1, 21600]`); `powerCurveXTicks` (the six family durations `1, 10, 60, 600, 3600, 21600`
    ≤ xMax plus the end label when off-family); `powerCurveTickLabel` (never null; `1 s`,
    `10 s`, `1 min`, `10 min`, `1 h`, `6 h`, else duration text); `powerCurveDurationText`
    (`N s` under 60 s, `N h` for whole hours, else `formatDuration` → `5400 → "1:30:00"`);
    `powerCurveYStep` (first of 50/100/200/500 W with ≤ 6 intervals, 500 fallback),
    `powerCurvePeakW`, `powerCurveCeiling`/`powerCurveYSplits` over both curves;
    `powerCurveSpanText(ride, max)` over the union; `powerCurveOptions(ride, max, w, h)` with
    `scales.x = { time: false, distr: 3, log: 10, range: [1, xMax] }`, x `filter` identity,
    `values` = tick labels, y splits = step ladder, series `Ride` (`theme.power`, 2 px, 3 px
    markers) + `Max` (`theme.aux`, 1.5 px, `dash [8, 3]`, `points.show: false`) only when
    `powerCurveHasCurve(max)`.
  - `Summary.ts`: reads `dto.powerCurveMax` (missing / empty → `[]`); `powerCurveHasCurve`
    still gates the card on the ride's own curve (Max never alone); screen-owned DOM legend
    `ul.sb-screen-summary__power-legend` (items `Ride`, `Max`; swatches `data-series="ride"` /
    `"max"`, `aria-hidden="true"`) and caption `p.sb-screen-summary__power-caption`
    (`screens.summary.powerCurve.caption` = `Best average power per duration (mean-max).`);
    one persistent legend + caption node per screen moved between layouts — compact card
    children `[legend?, plot, caption]`, wide section children `[legend?, sb-chart-panel,
    caption]`; wide meta `powerCurveSpanText(ride, max)`.
  - `Summary.css`: legend/caption caption-type rules (`--type-caption` 11/400, line-height
    1.2728, `--color-text-secondary`), 16 × 2 px swatches (`--series-power` solid;
    `--series-aux` `repeating-linear-gradient` 8/11 px dash), wide section flex column
    `gap: var(--space-2)` with 16 px inline padding on legend + caption.
- **Amended #551 decisions** (recorded, not silent):
  - the fixed `1 s … 60 min` x domain and the 13 standard-duration tick marks are dropped for
    the data-derived xMax (clamped 6 h) with six family labels plus an end label;
  - the every-50 W gridline is replaced by the escalating 50/100/200/500 W step (≤ 6 intervals);
  - one series → two series (`Ride` / `Max`) with a screen-owned DOM legend above the plot and
    the mean-max caption under it (uPlot `legend.show` stays `false`);
  - measured boxes: compact graph card 180 px unchanged, power card 202 px per the Architect
    spec **+ 22 px for the caption** = 224 px (8 + 14 + 8 + 164 + 8 + 14 + 8); wide section =
    legend 14 + 8 + panel ≈322 + 8 + caption 14, panel top = section top + 22, section top =
    graph panel bottom + 16; plot sizes 342 × 164 compact / 726 × 260 wide unchanged.
  - the 27-duration ladder of the Architect spec was superseded by the BE operator clarification
    (23 durations, 60 s explicit, whole minutes after 60 s); fixtures carry the 16 ride
    durations up to the 50:00 ride (`3000 s`) and the 23 Max durations to `21600 s`.
- **Design conflicts settled in §0/operator thread**: `powerCurveDurationText(5400) = "1:30:00"`
  (`formatDuration`), `7200 → "2 h"`, `21600 → "6 h"`; the wide legend inset goes on the legend
  and caption (never the section, so the 726 × 260 plot pin holds); `xMax` is the max duration
  over both arrays clamped `[1, 21600]`; `powerCurveData` returns 2 columns without Max (uPlot
  needs `series.length === data.length`).
- **Fixtures**: `ui/tests/fixtures/{summary,summary-synced,ride-detail,ride-detail-synced}.json`
  — `powerCurve` 16 durations 1 s 207 W … 3000 s 170 W, `powerCurveMax` 23 durations 1 s 320 W
  … 21600 s 148 W (peak 320 → y step 100, ceiling 400, splits 0/100/200/300/400; xMax 21600;
  ticks `1 s`, `10 s`, `1 min`, `10 min`, `1 h`, `6 h`; wide meta `1 s – 6 h`). No transport
  change.
- **Tests**: `ui/src/ride/PowerCurve.test.ts` (xMax clamp, ticks + end labels, duration text,
  union span, 2/3-column data, step ladder, ride + max series options), the `Summary.test.ts`
  power-curve describe (legend/caption order, absent legend on empty/missing Max, 3-column
  data, wide section children + meta), `ui/tests/summary-screen-css.test.ts` (legend/caption
  CSS), `ui/tests/power-blue-contract.test.ts` (`aux: cssToken("--series-aux")`, `series.aux`
  4.48 floor), `ui/e2e/summary.spec.ts` (224 px power card, 180 px graph card, legend row 14 px,
  swatches, caption), `ui/e2e/wide.spec.ts` (meta, section gap 16, panel top +22, legend/caption
  16 px inset, caption 8 px under the panel).

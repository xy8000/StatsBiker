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

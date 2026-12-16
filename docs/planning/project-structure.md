# StatsBiker — monorepo project structure

**Status:** adopted 2026-12-16 (operator answers in the companion) · **Date:** 2026-12-16 · **Branch:** `docs/project-structure` (stacked on `docs/requirements-server-wording`)
**Companion:** [`project-structure-questions.md`](project-structure-questions.md) — the decisions this proposal cannot make for the operator.
**Scope:** the layout of the one repository before implementation starts. No code changes, no Penpot writes, no exports.
**Inputs read:** `docs/requirements.md` (revision 2026-12-15), `docs/architecture/README.md` and ADR-0001…ADR-0006, `docs/design-system/component-contract.md` + `.json`, `docs/design-system/tokens.json`, `docs/penpot/responsive.md` §1–§4, `docs/penpot/tokens.md` §13, `docs/style-guide.md`, `README.md`, and the trees of `origin/main` and this branch.

---

## 0. Where the tree stands today — two lines, not one

The repository is one Git repository but not yet one tree: the architecture baseline and the design-system work sit on two divergent lines from merge-base `1f2aa02`.

| Line | Commits vs the merge-base | What only it carries |
|---|---|---|
| `origin/main` | **9 ahead** of the merge-base, 73 behind this branch | `docs/architecture/` (README + 6 ADRs), the Cargo workspace (`Cargo.toml`, `Cargo.lock`, 10 crates under `crates/`), `scripts/arch-rules.py`, `scripts/check-architecture.sh`, `.github/workflows/architecture.yml`, `ui/` (`ui/README.md`, `ui/dist/index.html`) |
| `docs/requirements-server-wording` (this branch's parent) | **73 ahead** of the merge-base, 9 behind `main` | design-system work (`docs/design-system/tokens.json`, `component-contract.md` + `.json`), `scripts/check-tokens.py`, the responsive and cleanup passes, the requirements revisions including `NFR-64` |

Consequences that shape everything below:

- **No tree today has both** the workspace and the design system. The PR carrying this document is stacked on `docs/requirements-server-wording` (PR #27, base `main`) so its diff is these two files only; question **Q1** asks the operator how the two lines are merged.
- The **CI workflow is only on `main`**. A PR stacked on `docs/requirements-server-wording` runs no workflow until the lines meet.
- The architecture baseline calls `ui/` a placeholder with "no Cargo manifest" and "npm toolchain"; the design system now supplies the tokens and the 67-component contract the UI must implement. This proposal places both in the same layout.
- `README.md` still says "No application code exists yet"; on `main` a W1 baseline of 10 crates exists. That line is stale on either line.

This proposal never changes a requirement. Where a statement below cites a requirement, the requirement governs; where a decision is the operator's, it is a numbered question in the companion file.

---

## 1. Target directory tree

`[G]` generated — never hand-edited · `[H]` hand-written source · `[B]` build output — not committed · `[E]` evidence, committed but not a build input.

```
StatsBiker/
├── Cargo.toml                          [H] workspace: members = ["crates/*", "apps/*/src-tauri"]
├── Cargo.lock                          [G] committed (binaries in the workspace)
├── rust-toolchain.toml                 [H] pin the toolchain (edition 2024, rust-version 1.85)
├── LICENSE-MIT, LICENSE-APACHE         [H] to add — Q12
├── README.md, .gitignore               [H]
│
├── .github/workflows/
│   ├── architecture.yml                [H] hexagon gate (exists on main)
│   ├── ci.yml                          [H] rust tests + coverage, ui, design, e2e (proposed)
│   ├── platforms.yml                   [H] Linux / Windows / Android builds (proposed — Q10)
│   └── licences.yml                    [H] §13 pins + product licence check (proposed — Q12/NFR-60)
│
├── crates/                             [H] libraries only — the hexagon, no binaries
│   ├── sb-domain/                      L0  pure ride model, pause rule, setpoint machine
│   ├── sb-ports/                       L1  TrainerPort, RideLogPort, ClockPort, PortError
│   ├── sb-app/                         L2  use cases (pairing, RideSession)
│   ├── sb-testkit/                     L2  doubles + the shared port-contract suite (dev-only)
│   ├── sb-ipc/                         L3  the JSON DTO surface for UI ↔ core
│   ├── sb-adapter-ble/                 L3  btleplug / FTMS behind TrainerPort
│   ├── sb-adapter-store/               L3  append-only native log
│   ├── sb-adapter-sync/                L3  destination policy (transport W5)
│   ├── sb-adapter-export/              L3  CSV today; FIT/TCX W4
│   ├── sb-adapter-bridge/              L3  planned W2 — not in the tree yet
│   ├── sb-adapter-sim/                 L3  planned W2 — fault simulator (NFR-26)
│   └── sb-cluster/                     L3  planned W6 — openraft + CRDT + mDNS behind ports
│
├── apps/                               [H] layer 4 — composition roots and binaries
│   ├── laptop/
│   │   └── src-tauri/                  sb-shell-laptop (today: crates/sb-shell-tauri — Q2)
│   │       ├── Cargo.toml, build.rs, tauri.conf.json
│   │       ├── icons/
│   │       ├── src/                    main.rs, lib.rs, commands.rs, wire.rs, clock.rs
│   │       └── tests/                  composition tests, three_tap.rs (behind `sim`)
│   ├── phone/
│   │   └── src-tauri/                  sb-shell-phone; gen/android committed [H] (requirements §15)
│   ├── tv/
│   │   └── src-tauri/                  sb-shell-tv (v0.6) — display-only
│   └── node/                           optional headless node — not created before v0.5 (Q11)
│
├── ui/                                 [H] the one web UI package — not a Cargo crate
│   ├── package.json                    [H]
│   ├── package-lock.json               [G] committed
│   ├── tsconfig.json, vite.config.ts, index.html
│   ├── src/
│   │   ├── ipc.ts                      [H] the only file importing @tauri-apps/api
│   │   ├── ipc.generated.ts            [G] generated from sb-ipc (if Q5 = generate)
│   │   ├── theme/
│   │   │   ├── tokens.generated.css    [G] from docs/design-system/tokens.json
│   │   │   └── base.css                [H] theme/density selectors, reset, grid
│   │   ├── components/                 [H] one module per contract codeName (67)
│   │   ├── screens/                    [H] screen modules (Home, Ride, History, …)
│   │   ├── copy/strings.ts             [H] the one string catalogue (PLT-19, NFR-57)
│   │   └── lib/                        [H] formatting, breakpoints, grid helpers
│   ├── tests/                          [H] DOM/unit tests or colocated *.test.ts
│   ├── e2e/                            [H] browser e2e, only if Q9 = both
│   └── dist/                           [B] build output — placeholder removed when ui builds
│
├── docs/
│   ├── planning/                       [H] this analysis
│   ├── architecture/                   [H] README.md + adr/ (from main)
│   ├── design-system/                  tokens.json [G], component-contract.json/.md [G]
│   ├── penpot/                         [H]/[E] design working notes and evidence exports
│   ├── openproject/                    work-packages.csv [G], migration.md [H]
│   ├── requirements.md, roadmap.md, story-hierarchy.md, style-guide.md, market-analysis.md
│
├── scripts/                            [H] python for logic, bash as thin gate wrappers
│   ├── check-architecture.sh           gate: cargo metadata | arch-rules.py
│   ├── arch-rules.py                   the layer table + R1–R7 + --self-test + --check-docs
│   ├── check-tokens.py                 Penpot ↔ tokens.json drift, --write regenerates
│   ├── export-tokens.py                tokens.json → ui/src/theme/tokens.generated.css
│   ├── check-token-usage.py            token lint: generated ∪ semantic tokens, no literals
│   ├── read-components.py              Penpot → component-contract.json/.md (Q8)
│   ├── check-component-coverage.py     contract codeNames ↔ ui/src/components + token set
│   ├── component-coverage-baseline.json pending components ratchet for the coverage gate
│   ├── penpot_mcp.py                   shared Penpot MCP client (local reads only, Q7)
│   └── export-openproject.py           requirements.md → docs/openproject/work-packages.csv
│
└── target/                             [B] ignored
```

**Top-level rule.** `crates/` holds libraries only (no `src/main.rs`, `publish = false`). Every binary and every composition root lives under `apps/`. `ui/` is a package, not a crate, and has no Cargo manifest. Nothing else appears at the top level.

---

## 2. The crate graph and the allowed direction

The hexagon is already decided (PLT-18, NFR-56, ADR-0002) and already enforced on `main` by `scripts/check-architecture.sh` → `scripts/arch-rules.py`. This proposal keeps the ten crates as they are and adds only the crates the requirements already name, plus the app shell crates that `apps/` introduces.

```
L4  apps/*/src-tauri ── composition root ── the only crates that may name tauri (ADR-0001)
      │
      ├── sb-ipc (serde) ──────────────────────┐
      ├── sb-adapter-ble (btleplug) ───────────┤
      ├── sb-adapter-store (serde) ────────────┤
      ├── sb-adapter-sync ─────────────────────┤   L3: adapters + UI contract
      ├── sb-adapter-export ───────────────────┤   (radio only in sb-adapter-*, R6)
      ├── sb-adapter-bridge (W2) ──────────────┤
      ├── sb-adapter-sim (W2) ─────────────────┤
      ├── sb-cluster (W6) ─────────────────────┤
      │                                        │
L2    ├── sb-app ───────── use cases ──────────┤
      │     │                                  │
L1    │     ├── sb-ports ──────────────────────┤
      │     │      │                           │
L0    │     │      └── sb-domain ◀────────────┘   every edge ends here
      │     └── sb-domain
      └── sb-testkit  (dev-dependency only, never in a binary)
```

| Crate | Layer | Allowed internal deps | Allowed third-party deps (pinned in `Cargo.lock`) | State |
|---|---|---|---|---|
| `sb-domain` | 0 | **none** | `thiserror` | on `main` |
| `sb-ports` | 1 | `sb-domain` | `thiserror` | on `main` |
| `sb-app` | 2 | `sb-domain`, `sb-ports` | `thiserror` | on `main` |
| `sb-testkit` | 2 | `sb-domain`, `sb-ports` | — (the port-contract suite lives here) | on `main` |
| `sb-ipc` | 3 | `sb-domain`, `sb-app` | `serde` | on `main` |
| `sb-adapter-ble` | 3 | `sb-domain`, `sb-ports` | `thiserror`, `btleplug`, `tokio`, `tokio-stream` (`tokio` behind the `ble` feature) | on `main` |
| `sb-adapter-store` | 3 | `sb-domain`, `sb-ports` | `thiserror`, `serde`, `serde_json` | on `main` |
| `sb-adapter-sync` | 3 | `sb-domain`, `sb-ports` | — | on `main` |
| `sb-adapter-export` | 3 | `sb-domain`, `sb-ports` | — | on `main` |
| `sb-adapter-bridge` | 3 | `sb-domain`, `sb-ports` | — | planned W2 (PLT-18) |
| `sb-adapter-sim` | 3 | `sb-domain`, `sb-ports` | — | planned W2 (NFR-26) |
| `sb-cluster` | 3 | `sb-domain`, `sb-ports` | openraft + a CRDT crate + mDNS (pinned at W6, §13) | planned W6 (CAP-08) |
| `sb-shell-laptop` (today `sb-shell-tauri`) | 4 | the layer 0–3 crates it composes: `sb-domain`, `sb-ports`, `sb-app`, `sb-ipc`, `sb-adapter-store`, `sb-adapter-ble` (+ `sb-adapter-bridge`, `sb-adapter-sync`, `sb-adapter-export` when wired) | `tauri`, `tauri-build` | on `main` as `sb-shell-tauri`; rename in Q2 |
| `sb-shell-phone` | 4 | same core set as the laptop shell | `tauri`, `tauri-build` | not created |
| `sb-shell-tv` | 4 | `sb-domain`, `sb-ports`, `sb-ipc`, `sb-cluster` only — **no store adapter, no radio** | `tauri`, `tauri-build` | not created (v0.6) |
| `sb-shell-node` (optional) | 4 | core + adapters + `sb-cluster` — **no tauri** | — | only if Q11 = yes |

**The direction rule, as the checker enforces it (`scripts/arch-rules.py`):**

| Rule | Fails when | Why |
|---|---|---|
| R1 exact allowlist | a crate depends on a workspace crate not in its `internal` set | stops an outer crate leaking sideways (e.g. `sb-app` → `sb-adapter-store`) |
| R2 layer order | a crate depends on a crate of the same or an outer layer | one direction only: 0 → 1 → 2 → 3 → 4. Shells are all layer 4, so **no shell may depend on another shell** |
| R3 dependency set | a third-party crate is not in that crate's `external` set | stops the domain's dependency set growing past `{thiserror}` |
| R4 dev edges | a dev-dependency is not `sb-testkit` (or the small dev-external allowlist) | test doubles only; NFR-64's "test-only dependency only through a table entry" |
| R5 source tokens | a banned token appears in code (doc comments excluded) | `serde`, `async`, `tokio`, `std::fs`, `Instant`, `btleplug`, `tauri` in the inner crates |
| R6 NFR-56 | any crate outside `sb-adapter-*` names a radio stack, normal or dev | radios live behind the port only |
| R7 completeness | a workspace member is missing from the `TABLE` | a new crate cannot bypass the layer design |

The gate is itself tested: `scripts/check-architecture.sh --self-test` plants four violations, and CI plants a fifth (a dev-dependency in `sb-domain`, R4 — NFR-64). What it does not catch is unchanged from §3 of the architecture README: a technology leaking through a port's *behaviour*, a pure-but-wrong domain function, or a mislayered module inside an allowed crate.

**Adding a crate is the existing checklist, not a judgement call:** pick the layer → add it to `TABLE` in `scripts/arch-rules.py` with its `internal`/`external` allowlists → add its row to the table in `docs/architecture/README.md` in the same commit → `scripts/check-architecture.sh` must pass. The three app shell crates and `sb-cluster`/`sb-adapter-sim`/`sb-adapter-bridge` enter the table when they enter the tree; R7 fails until then. Whether the README table should be machine-checked against `TABLE` is **Q14**.

**The cluster crate** is the only layer-3 crate with a runtime: it reaches the network through its own adapter boundary and behind ports, as ADR-0005 requires, so `sb-app` gains no async colouring when W6 lands (architecture README §5).

**`ui/` is not in the crate graph.** Its only edge is the DTOs of `sb-ipc` over Tauri commands; it cannot name an adapter because it has no path to one (`ui/README.md` rules hold unchanged).

---

## 3. Where each thing lives

### 3.1 The Tauri shells — `apps/<device>/src-tauri`

Each shipped client is one thin Tauri v2 application crate under `apps/`, one directory per device, with the Tauri convention `src-tauri/` + `tauri.conf.json` inside it:

- `apps/laptop/src-tauri` — the desktop client (Linux first, then Windows; PLT-02). It is today's `crates/sb-shell-tauri`, moved and (if Q2 says so) renamed `sb-shell-laptop`.
- `apps/phone/src-tauri` — the Android client (PLT-01; iOS deferred). Its `gen/android` project (signing, `AndroidManifest.xml`, permissions) is **source, not build output** (requirements §15) and is committed and reviewed like code. Background recording (PLT-22) lives here as the Android foreground service / iOS background mode.
- `apps/tv/src-tauri` — the TV client (v0.6, CAP-09). Display-only: no store adapter, no radio crate, no local ride state; links `sb-ipc` and the cluster member transport only.
- `apps/node/` — **optional**, headless cluster node (Q11; requirements Q15 asks whether a screenless device may be Main). If built: a plain binary crate with no `tauri` and no `ui`, composed from the same core and adapter crates, placed at layer 4.

What a shell may contain: `main.rs` (the one place a window/runtime is started), `lib.rs` with the composition function `wire()`, Tauri commands that forward to `sb-app`, the `SystemClock` runtime adapter, the Tauri config and icons, and integration tests. **A shell contains no use-case logic, no arithmetic, and no copy that belongs to a screen.** Its Cargo features follow the existing pattern: `shell` (the webview window, off by default so the workspace builds without webkit2gtk), `ble` (threads the BLE feature through), `sim` (swaps the simulator in for the e2e path).

### 3.2 The web UI — `ui/`

One npm package at the top level, shared by every shell. It carries the whole presentation layer: the workout layout in its two densities (style-guide §7), the three responsive breakpoints (NFR-63: compact `< 600`, medium `600–1199`, wide `≥ 1200`; 4/8/12 columns, gutter 16/24/24, margin 16/24/24 — 96 on TV), and the 1920 TV surface at 10-foot density.

| Path | Contents | Rule |
|---|---|---|
| `ui/src/ipc.ts` | every Tauri command call and its DTO types | the **only** file that imports `@tauri-apps/api` (`ui/README.md`) |
| `ui/src/ipc.generated.ts` | DTO types generated from `sb-ipc` | only if Q5 chooses generation; never hand-edited |
| `ui/src/theme/tokens.generated.css` | CSS custom properties for Dark and Light | generated from `docs/design-system/tokens.json`; never hand-edited |
| `ui/src/theme/base.css` | `[data-theme]` / `[data-density]` selectors, reset, grid primitives | hand-written; references only tokens |
| `ui/src/components/<CodeName>.{ts,css,test.ts}` | one module per contract `codeName` (67 today) | name is the contract `codeName` verbatim |
| `ui/src/screens/` | one module per screen surface | composes components; computes no watts, durations or percentages (ADR-0006) |
| `ui/src/copy/strings.ts` | every user-visible string of the client | one catalogue per client (NFR-57, PLT-19) |
| `ui/src/lib/` | formatting, breakpoint and grid helpers, chart wrappers | no domain arithmetic |
| `ui/dist/` | the built bundle the shell loads (`frontendDist`) | build output, ignored; the committed placeholder goes when the first real build lands |

The `ui/` package is npm with a committed `package-lock.json` (the architecture table already says "npm toolchain"). One package is enough until a second JavaScript package exists; a root-level JS workspace is not introduced pre-emptively.

### 3.3 Design tokens and the component contract — `docs/design-system/`

Both machine-readable design artifacts stay where the design-system work put them; `docs/penpot/` stays the working record and `docs/style-guide.md` stays the binding specification (PLT-14). No move is proposed: `scripts/check-tokens.py` points at `docs/design-system/tokens.json` (`TOKENS_FILE`), and `docs/design-system/component-contract.md` and `docs/penpot/tokens.md` link these paths — a move is churn with no build benefit, because the files document a live design source rather than being compiled by a crate.

| Artifact | Lives at | Source | Regenerated by |
|---|---|---|---|
| Token catalog | `docs/design-system/tokens.json` | Penpot file **V01.1**, `penpot.library.local.tokens` — 63 distinct names / 93 entries in 4 sets (`core` 25, `zone` 8, `theme.dark` 30, `theme.light` 30), themes Dark and Light | `python3 scripts/check-tokens.py --write` |
| Component contract | `docs/design-system/component-contract.json` + `.md` | Penpot V01.1 board `COMPONENTS` — 67 library components (55 single masters + 12 variant families over 36 variant boards = 91 master boards), 67 unique `codeName`s | `python3 scripts/read-components.py` (Q8 = a) |
| Token drift gate | `scripts/check-tokens.py` | reads the Penpot catalog through the Penpot MCP server and compares with `tokens.json` (missing / added / changed / theme / resolved) | run by hand; no live read in CI (Q7 = a) |
| Code-facing tokens | `ui/src/theme/tokens.generated.css` + `ui/src/theme/semantic.css` | `docs/design-system/tokens.json` (`resolved.Dark` / `resolved.Light`, 63 names each) plus the hand-written semantic layer | `python3 scripts/export-tokens.py`; lint `scripts/check-token-usage.py` |
| Code-facing components | `ui/src/components/<CodeName>.ts` | hand-written against the contract record | `python3 scripts/check-component-coverage.py` |

**Two facts the UI has to live with, measured on 2026-12-16, not decided here:**

1. The token catalog and the style guide do not agree on the full set: 23 token names the style guide references (`action.*` 5, `density.*` 2, `elevation.0…3` 4, `motion.*` 4, `series.aux|cadence|speed` 3, `color.data.grid`, `radius.full`, `type.body.small`, `type.unit`, `color.overlay.scrim`) do not exist in `tokens.json` under that spelling — the catalog carries the last one as bare `scrim` — and the shared `zone.*` set duplicates the theme-scoped `zone.z*` (only the `zone.z*` are bound). The catalog's token types (`color`, `fontSizes`, `spacing`, `borderRadius`, `opacity`) cannot hold density multipliers, elevation shadows or motion durations at all. The source of truth is **Q6**.
2. `docs/style-guide.md` §20 still describes "the sixteen components"; the contract lists 67. The contract is the generated, current record; §20 is a hand-written table that predates the variant families and the later masters. A follow-up card should align §20 (and the stale counts in `docs/penpot/responsive.md` § preamble) with the generated artifacts; it is not part of the structure.

### 3.4 Docs, OpenProject mirror and evidence

`docs/penpot/` holds design working notes and `docs/penpot/exports/` (~13 MB of PNG screenshots). They are **evidence**, committed and versioned with the repo but never read by a build or a test. `docs/openproject/work-packages.csv` is generated from `docs/requirements.md` by `scripts/export-openproject.py` and is never hand-edited.

### 3.5 Scripts

Python for logic, bash as a thin gate wrapper. `check-*` scripts are gates (exit non-zero on failure, print one line per violation); `export-*` scripts write generated files. The existing pair `check-architecture.sh` + `arch-rules.py` is the model; every new gate gets a `--self-test` or a fixture test.

---

## 4. Generated vs hand-written files

**The rule:** a file whose name contains `.generated.`, or whose header names a source and a regenerate command, is never edited by hand. The generator and its command live in the file header or in the README of its directory. A generated file that is committed is listed in CI: regenerating it must produce no diff.

| Artifact | Kind | Generated from | By | Committed? |
|---|---|---|---|---|
| `docs/design-system/tokens.json` | generated | Penpot V01.1 token catalog | `scripts/check-tokens.py --write` | yes |
| `docs/design-system/component-contract.json` / `.md` | generated snapshot | Penpot V01.1 `COMPONENTS` board | `scripts/read-components.py` (live read; not in CI, Q7 = a) | yes |
| `ui/src/theme/tokens.generated.css` | generated | `docs/design-system/tokens.json` | `scripts/export-tokens.py` | yes |
| `ui/src/ipc.generated.ts` | generated | `sb-ipc` DTOs (ts-rs derive) | `cargo run -p sb-ipc --example export_ts` | yes |
| `docs/openproject/work-packages.csv` | generated | `docs/requirements.md` | `scripts/export-openproject.py` | yes |
| `Cargo.lock`, `ui/package-lock.json` | generated | dependency solver | `cargo`, `npm` | yes |
| `apps/phone/src-tauri/gen/{android,apple}` | generated once, then source | Tauri mobile init | Tauri CLI, reviewed like code (requirements §15) | yes |
| `docs/penpot/exports/*.png` | exported evidence | Penpot frames | Penpot export | yes, not a build input |
| `ui/dist/`, `target/` | build output | the build | bundler / cargo | **no** (ignored; remove the tracked `ui/dist/index.html` placeholder once a ui build exists) |
| everything else under `crates/`, `apps/*/src-tauri/src`, `ui/src`, `docs/`, `scripts/`, `.github/` | hand-written | — | — | yes |

Three fields in the generated design artifacts are never trusted as hand input: `generatedAt`, `file.name`, and the regenerate line. If a value looks wrong, change the Penpot file (or the generator) and regenerate — never patch the JSON.

---

## 5. Tests per layer

The hexagon fixes where a test sits as firmly as it fixes where code sits. NFR-64 makes the layers a merge gate: pure domain unit tests, adapter tests against the simulator through the identical port-contract suite, an end-to-end test of the three-tap path (PLT-15), a coverage floor of **≥ 80 % line coverage on `sb-domain`, `sb-ports`, `sb-app`**, and no test-only dependency that is not in the rules table.

| Layer | Crate / package | Unit tests | Integration / contract tests | Gate |
|---|---|---|---|---|
| 0 | `sb-domain` | `#[cfg(test)] mod tests` beside the code — pure, no I/O, no clock read, no runtime (NFR-64) | `crates/sb-domain/tests/` for cross-module invariants | ≥ 80 % lines |
| 1 | `sb-ports` | in-module: pure helpers, `PortError::is_permanent` | — (traits carry no behaviour) | ≥ 80 % lines |
| 2 | `sb-app` | in-module helpers | `crates/sb-app/tests/*.rs` behind the ports through `sb-testkit` doubles only (today `tests/slice.rs`, 9 tests) | ≥ 80 % lines |
| 2 | `sb-testkit` | tests of the doubles | **`src/contract.rs` — the port-contract suite**, one entry per port trait; no assertion about any transport | run by every adapter |
| 3 | `sb-ipc` | — | `crates/sb-ipc/tests/` JSON round-trip / golden DTO tests (the shape the UI depends on) | must pass |
| 3 | `sb-adapter-ble` | in-module (FTMS parser) | `tests/port_contract.rs` calls the `sb-testkit` suite against the adapter | contract suite; no line floor |
| 3 | `sb-adapter-store` | in-module | `tests/port_contract.rs` + `tests/file_log.rs` (reopen, recover, finalise) | contract suite |
| 3 | `sb-adapter-sync`, `-export` | in-module | `tests/port_contract.rs` + policy/export fixtures | contract suite |
| 3 | `sb-adapter-sim` (W2) | fault-mode unit tests | `tests/port_contract.rs` — the same suite; scripted fault modes (connect, drop, delay, malformed, permission loss — NFR-26); CI runs the feature-level device tests against it | contract suite |
| 3 | `sb-cluster` (W6) | in-module | cluster-port contract + multi-process rig tests | contract suite |
| 4 | `apps/<device>/src-tauri` | in-module | `tests/wire.rs` composition tests; `tests/three_tap.rs` — the three-tap path over `sb-adapter-sim` through the shell's `sim` feature (NFR-64) | CI `e2e` |
| — | `ui/` | `ui/src/**/<CodeName>.test.ts` (DOM/unit, jsdom-class runner) | token lint; responsive assertions at the six widths 390 / 768 / 1024 / 1200 / 1440 / 1920 (NFR-63) if a browser harness is adopted (Q9) | CI `ui` |
| — | `scripts/` | `arch-rules.py --self-test` (4 planted violations) | fixture tests for `check-tokens.py` (`--from-dump`), the CSS exporter, `check-token-usage.py`, `check-component-coverage.py`, `read-components.py`; `arch-rules.py --check-docs` | CI `architecture` / `design` |

Fixture data lives in `crates/<crate>/tests/fixtures/` (Rust) and `ui/tests/fixtures/` (UI); no fixture is shared across layers by relative path.

**Why the contract suite lives in `sb-testkit`:** R4 allows a dev-dependency only on `sb-testkit`. Putting one generic contract function in `sb-testkit::contract` and calling it from each adapter's own `tests/port_contract.rs` gives "the identical suite once per adapter" (NFR-56, NFR-64) without adding a new test-only crate or widening a single allowlist.

---

## 6. CI jobs

All jobs run on GitHub-hosted Linux runners unless stated. No job needs the Penpot MCP endpoint, a secret, or a device; the only system libraries are the ones the `ble-adapter` and `shell` jobs already install (BlueZ over D-Bus, webkit2gtk 4.1).

| Workflow | Job | Runs | Gate for |
|---|---|---|---|
| `architecture.yml` | `architecture` | `scripts/check-architecture.sh`; `--self-test`; planted `serde` in `sb-domain` (R3); **planted dev-dependency in `sb-domain` (R4)** — added per NFR-64 | PLT-18, NFR-56, NFR-64 |
| `architecture.yml` | `test` | `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (includes the port-contract suite once per adapter); `cargo llvm-cov` coverage floor ≥ 80 % lines for `sb-domain`, `sb-ports`, `sb-app` | NFR-64 |
| `architecture.yml` | `ble-adapter` | `cargo check -p sb-adapter-ble --features ble` with `libdbus-1-dev`, `pkg-config` | PLT-18 / NFR-56 adapters separable |
| `architecture.yml` | `shell` → matrix over `apps/*/src-tauri` | `cargo check -p sb-shell-<device> --features shell` with webkit2gtk 4.1, gtk3, appindicator, rsvg, ssl | ADR-0001 |
| `ci.yml` | `ui` | `npm ci` in `ui/`; `tsc --noEmit`; lint (script + style); unit tests; production build; **token lint** — no literal hex/size/radius/shadow outside `tokens.generated.css` | PLT-14, NFR-63, NFR-64 |
| `ci.yml` | `design` | regenerate `tokens.generated.css` from `tokens.json` and fail on diff; run `check-component-coverage.py` (every contract `codeName` has a `ui/src/components/` module, every module is in the contract); validate every token a component references exists in the code token set (the union of Q6) | PLT-14, NFR-30 review evidence |
| `ci.yml` | `e2e` | `cargo test -p sb-shell-<device> --features sim --test three_tap` over `sb-adapter-sim` | NFR-64, PLT-15, NFR-31 |
| `platforms.yml` | `linux`, `windows`, `android` | build/check per target (Windows and Android — Q10 decides whether per PR or on tags/dispatch) | NFR-18 |
| `licences.yml` | `licences` | dependency inventory with version + licence per §13 row; a newer upstream is reported, not failed (NFR-60); repo licence files present; no consensus/CRDT/mDNS protocol code outside the named dependencies (NFR-60 lint, the NFR-56 shape) | NFR-60, PLT-20 |
| `docs` (optional) — maybe a job in `ci.yml` | `docs` | regenerate `docs/openproject/work-packages.csv` with `scripts/export-openproject.py` and fail on diff | OpenProject mirror hygiene |

**Not in CI** (Q7): the live Penpot drift check (`scripts/check-tokens.py` without `--from-dump`). It resolves a Penpot MCP URL that carries a user token from local config and needs the operator's Penpot instance. The CI-side design checks above are all repo-internal.

**PR gate and merge:** every PR to `main` runs `architecture` → `test` (rust) → `ui` → `design` → `e2e` on Linux; a red job blocks merge and release (NFR-64). `main` is never pushed directly; commits are signed; PR titles use conventional commits.

**Pinning and caching:** `rust-toolchain.toml` pins the toolchain; `Cargo.lock` and `ui/package-lock.json` are committed; `rust-cache` for Cargo, `setup-node` cache keyed on `ui/package-lock.json` for npm.

---

## 7. Naming conventions

| Thing | Convention | Example |
|---|---|---|
| Crate package / directory | `sb-<layer>` or `sb-<role>-<mechanism>`, kebab-case, directory name = package name | `sb-domain`, `sb-ports`, `sb-app`, `sb-testkit`, `sb-ipc`, `sb-adapter-ble`, `sb-cluster` |
| Adapters | `sb-adapter-<mechanism>`, never the vendor or library name | `sb-adapter-ble` (not `sb-adapter-btleplug`), `sb-adapter-store`, `sb-adapter-sim` |
| Shells / apps | directory `apps/<device>/src-tauri`, package `sb-shell-<device>` | `apps/laptop/src-tauri` → `sb-shell-laptop` |
| Rust modules / files | snake_case; tests `tests/<behaviour>.rs`, the contract test always `tests/port_contract.rs` | `sb-domain/src/pause.rs`, `sb-adapter-store/tests/file_log.rs` |
| UI components | the contract `codeName` verbatim, PascalCase, one module per name | `ui/src/components/ScreenHeader.ts`, `BottomBarTwoAction.ts`, `ScaleStepper.ts` |
| UI screens | PascalCase module under `ui/src/screens/`, named after the surface, not the frame id | `ui/src/screens/Home.ts`, `Ride.ts` |
| CSS custom properties | token name with dots → dashes, no prefix | `color.text.primary` → `--color-text-primary`; `type.title.screen` → `--type-title-screen`; `space.4` → `--space-4`; `radius.lg` → `--radius-lg`; bare `scrim` → `--scrim` |
| Theme / density hooks | attribute selectors on the root element | `[data-theme="dark"|"light"]`, `[data-density="workout"|"analysis"]` |
| CSS classes | `sb-<component-kebab>` | `.sb-screen-header`, `.sb-bottom-bar-3` |
| Breakpoint media queries | the three NFR-63 numbers only | `@media (min-width: 600px)`, `@media (min-width: 1200px)` |
| Tauri commands / DTOs | commands verb_noun in `sb-ipc`; TS wrappers mirror the Rust names | `open_ride`, `apply_target` → `openRide()`, `applyTarget()` in `ui/src/ipc.ts` |
| Scripts | `check-*` = gate (non-zero exit), `export-*` = generator; python + thin bash wrapper | `check-architecture.sh`, `check-tokens.py`, `export-openproject.py` |
| Branches | `docs/`, `arch/`, `design/`, `feat/`, `fix/`, `chore/` | `docs/project-structure` |
| Commits / PR titles | conventional commits, signed, author email as configured | `docs(planning): monorepo project structure and open questions` |
| Version | **one** product version: `[workspace.package] version` mirrors into each app manifest and `ui/package.json`; `publish = false` everywhere; tags `v0.x.y` | `0.1.0` today; v0.1 … v0.6 per requirements |
| Vocabulary | terms from `docs/requirements.md` and the design contract (`scale`, `local cluster`, `notice`, `session authority`) | never "server", "offline", or a synonym from `docs/penpot` working notes |

---

## 8. How the apps relate inside the monorepo

There is **one core, one UI, one version and one lockfile**, and one thin composition root per delivered client. The clients are not alternative code bases and they share no source by copy: they share it by dependency.

| App | Release | Shell crate | Core crates it links | UI surface | Cluster role | State today |
|---|---|---|---|---|---|---|
| **Laptop** | v0.1+ — Linux first, then Windows (PLT-02) | `apps/laptop/src-tauri` (`sb-shell-laptop`; today `sb-shell-tauri`) | full core: domain, ports, app, ipc, store, ble (+ bridge W2, sync W5, export W4) | analysis density; wide breakpoint; graph views | Main, Mirror, or controller | W1 baseline on `main` |
| **Phone** | v0.1+ — Android first, iOS deferred (PLT-01) | `apps/phone/src-tauri` (`sb-shell-phone`) | full core + store + ble; Android foreground service for background recording (PLT-22) | workout density; compact breakpoint; gauge | Main, Mirror, or controller | not created |
| **TV** | v0.6 (CAP-09; Google TV build `TV-10` is `could`/Backlog) | `apps/tv/src-tauri` (`sb-shell-tv`) | `sb-ipc` + cluster member transport only — **no store, no radio, no ride state** (TV-04, TV-05, TV-09) | 10-foot density at 1920×1080; one focusable action idle, none live | display-only member (CLU-13) | not created; two frames `TV1`/`TV2` already exist |
| **Node** (optional) | v0.5+ only if built (Q11; requirements Q15) | `apps/node` (`sb-shell-node`) | full core + adapters + cluster; **no tauri, no ui** | none | peripheral host; Main only if Q15 allows a screenless Main | not created; optional |

Rules that hold across the apps:

1. **No app depends on another app.** R2 forbids same-layer edges; anything two apps share moves down into `crates/` or `ui/`.
2. **One UI build serves every app.** The differences are the density attribute, the breakpoint and which shell commands exist — never a forked stylesheet or a copied component. TV is the strictest case: it reuses the laptop ride screen at TV scale (CAP-09) with the actions removed.
3. **Each app chooses its adapters at its own composition root.** The laptop composes store + direct BLE (+ bridge in W2); the phone composes store + direct BLE + the background service; the TV composes neither store nor radio; an optional node composes the adapters but no shell.
4. **A capability is a feature or a crate, not a fork.** The `ble` feature keeps the async runtime out of the default build; `shell` keeps webkit2gtk out of `cargo test --workspace`; `sim` swaps `sb-adapter-sim` in for the e2e path. Platform-specific permissions and manifests live in that app's `tauri.conf.json` and `gen/` project.
5. **Release order in the tree follows the requirements:** desktop first, then mobile (requirements §15, "a note, not a requirement"); TV only after the cluster (v0.6); a headless node only after the cluster and only if Q11/Q15 say yes.

---

## 9. Gaps observed while reading (not resolved here)

These are defects in existing documents or files, surfaced by the read and **not** part of the layout decision. They are listed so they do not ride silently:

1. `docs/style-guide.md` §20 ("the sixteen components") is stale against the 67-component contract; its §1/§12 token list and `docs/design-system/tokens.json` disagree on 23 token names and two spellings (detail in §3.3 and Q6).
2. `docs/design-system/component-contract.md` says the JSON and markdown are "generated from the same data", but no generator script is in the tree (Q8).
3. The repository has no `LICENSE` file although `Cargo.toml` declares `MIT OR Apache-2.0` (Q12).
4. `README.md` says "No application code exists yet" while `main` carries the 10-crate W1 baseline.
5. `ui/dist/index.html` is a tracked placeholder inside a path `.gitignore` lists as build output (`dist/`); it should be untracked when the first real `ui` build lands.
6. `docs/penpot/responsive.md` header counts (52 library entries) predate the 67-component contract; `docs/penpot/tokens.md` already records the same supersession for the 67→93 token count.
7. The two lines of the repository (main vs this branch) both carry work the other lacks; until Q1 is answered no CI runs on a tree that has both.

---

## 10. What the first implementation cards would change (no code here)

In order, each a small PR on the merged trunk once Q1 is answered:

1. **`arch/apps-layout`** — add `apps/` to the workspace members, move `crates/sb-shell-tauri` to `apps/laptop/src-tauri` (rename to `sb-shell-laptop` if Q2 says so), update `TABLE` + the architecture README table, fix `frontendDist`, keep the `shell` job green.
2. **`design/tokens-to-ui`** — `scripts/export-tokens.py`, `ui/src/theme/tokens.generated.css`, the `design` CI job and the token lint (depends on Q6/Q7).
3. **`ui/package-skeleton`** — `ui/package.json`, tsconfig, bundler config, `tests/` layout, the `ui` CI job (depends on Q3/Q4/Q5).
4. **`ci/merge-gate`** — the `ci.yml` additions for `ui`, `design`, `e2e` and the coverage floor, the R4 planted-dependency step in `architecture.yml`, the `licences` job (depends on Q9/Q10/Q12).
5. **`crates/adapter-sim`** — `sb-adapter-sim` + the `sb-testkit` port-contract suite extraction, both as their own table change (W2).

Nothing above is started by this card.

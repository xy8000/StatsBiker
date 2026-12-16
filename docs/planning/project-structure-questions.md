# Project structure — questions and operator answers

**Status:** answered (2026-12-16) · **Date:** 2026-12-16 · **Companion:** [`project-structure.md`](project-structure.md)
**How this was answered:** by number in chat, e.g. `Q3 = a, Q4 = a`. The operator's answers of 2026-12-16 are recorded under **Answer** in each section; the recommendations were the proposal's assumptions until then. Python is fine for the scripts.

---

### Q1. Which branch is the trunk once the two lines meet?

**Answer (2026-12-16):** (a) — `main` is the trunk (PR #27 merged); every new card branches from `main`.

The repository has two divergent lines from merge-base `1f2aa02`: `main` is 9 commits ahead (architecture baseline, Cargo workspace, 10 crates, `ui/`, `scripts/arch-rules.py` + `check-architecture.sh`, `.github/workflows/architecture.yml`), and `docs/requirements-server-wording` is 73 commits ahead (design-system tokens and component contract, Penpot responsive work, the requirements revisions including `NFR-64`) and 9 behind `main`. The CI workflow exists only on `main`, so a PR stacked on the docs branch runs no CI.

**Options**
- **(a)** Merge PR #27 (`docs/requirements-server-wording` → `main`) first; `main` becomes the trunk; this PR and every new card rebase onto `main`.
- **(b)** Keep stacking new PRs on `docs/requirements-server-wording` (this PR is already stacked there) and merge the chain into `main` in one go at the end.
- **(c)** Rebase `docs/requirements-server-wording` onto `main` now (resolving the docs/penpot overlaps if any), then open/re-target this PR and PR #27 against `main`.

**Trade-offs.** (a) is one operator merge and then everything is normal, but #27 is a large PR to merge blind and the order of the 73 commits is lost if squashed. (b) keeps each PR's diff tiny and reviewable but leaves CI dark on the design-system stack and defers every conflict to the end. (c) gives CI immediately on every stacked PR and a clean history, at the cost of a rebase and a force-push of a branch that is already on the remote.

**Recommendation:** (a) — merge #27, then `main` is the only trunk; rebase this PR on `main` after (its diff stays two files). If #27 is not ready to merge, (c) unblocks CI now.

**Blocks:** every implementation card; the first PR that has to touch both `crates/` and the design system; whether `.github/workflows/architecture.yml` runs on the structure PRs at all.

---

### Q2. One Tauri shell per app under `apps/`, or one multi-target shell crate?

**Answer (2026-12-16):** (b) — one shell per app under `apps/laptop|phone|tv/src-tauri`; `sb-shell-tauri` is renamed `sb-shell-laptop` and moved to `apps/laptop/src-tauri`.

The baseline has one shell crate, `crates/sb-shell-tauri` (composition root, `tauri.conf.json`, `icons/`). The product has laptop (Linux, Windows), phone (Android; iOS deferred) and TV (v0.6) clients, plus possibly a headless node (Q11). Tauri's mobile projects add a `gen/android` (and later `gen/apple`) directory beside `tauri.conf.json`; the TV app needs a different application id, no store, no radio crate and a different window/permission set.

**Options**
- **(a)** One shell crate (`sb-shell-tauri`) with per-app configs and feature flags for every target.
- **(b)** One thin shell crate per delivered app under `apps/<device>/src-tauri` — `sb-shell-laptop`, `sb-shell-phone`, `sb-shell-tv` (and `sb-shell-node` only if Q11 = yes); each layer 4 in the architecture table; `sb-shell-tauri` is renamed/moved to `apps/laptop/src-tauri`.
- **(c)** (b) but keep the laptop crate named `sb-shell-tauri` and only name new ones `sb-shell-phone`, `sb-shell-tv`.

**Trade-offs.** (a) means one Cargo.toml, one CI entry and no rename, but one crate cannot naturally produce two Android applications (TV vs phone) with separate ids/permissions, and the TV's "no store, no radio" rule would become feature-flag hygiene inside a crate that also links both. (b) makes "which crate may compose what" visible in the crate graph and in `arch-rules.py` (R2 stops two shells depending on each other); cost is three layer-4 entries in the table, a CI matrix and a rename commit. (c) saves the rename and the doc churn; the odd name `sb-shell-tauri` then sits beside `sb-shell-phone`, which describes the same mechanism — a naming asymmetry that will be fixed later anyway.

**Recommendation:** (b). Rename in the same commit that creates `apps/`; four small table rows are cheaper than a TV crate that must be trusted not to link the store.

**Blocks:** the `apps/` tree and workspace `members`, `TABLE` in `scripts/arch-rules.py`, the `shell` CI job (single or matrix), and the first phone/TV card.

---

### Q3. Which UI stack for `ui/` — plain TypeScript, or a component framework?

**Answer (2026-12-16):** (a) — plain TypeScript + native Web Components; no framework, no ADR.

Requirements §15 fixes the web view (Tauri v2), not the code inside it. Today `ui/` is a placeholder HTML file; the baseline calls it "TypeScript/HTML". The UI must implement 67 contract components, a two-density layout, three breakpoints, 10-foot TV density and a live 1 Hz screen — with all state and arithmetic already in the Rust core over `sb-ipc`.

**Options**
- **(a)** Plain TypeScript + native Web Components (custom elements): no framework runtime, each contract `codeName` becomes one component class (`sb-screen-header`, …); small DOM helpers for rendering.
- **(b)** Svelte 5 (compiled, no virtual DOM, small runtime) with components mirroring the contract `codeName`s.
- **(c)** React 19 + a JSX toolchain.
- **(d)** Lit (small Web Components base class).

**Trade-offs.** (a) has zero runtime dependency and maps 1:1 to the contract, but re-rendering 67 components and the live screen by hand is more code and needs discipline for state updates; custom elements require a hyphenated tag name that differs from the PascalCase `codeName`. (b)/(c)/(d) buy reactivity and tooling at the cost of a dependency the core does not control, a framework-specific test setup, and — for (c) — the largest bundle. The real determinant is NFR-10 (≤ 16 ms/frame on a 3-hour, 10,800-sample ride) and NFR-63 (six widths, no fixed page widths), which none of the options meets by assertion.

**Recommendation:** a **one-day spike** (its own card) against NFR-10 and NFR-63 with the 3-hour chart and one fluid row; default to **(a)** if it passes, otherwise **(b)**. The component contract and tokens are framework-neutral, so no design work depends on this.

**Blocks:** `ui/package.json` and tsconfig, the component file pattern, the `ui` CI job's lint/test plugins, and the first component card.

---

### Q4. Which chart renderer draws the ride graph?

**Answer (2026-12-16):** (a) — uPlot.

The ride chart (`cmp / chart-panel` family, `ChartPanel`) draws a 3-hour ride at 1 Hz, two y-axes (power left with actual + target, heart rate right), a zone-tinted plan fill, a dashed target line and live 1 Hz updates; NFR-10 sets ≤ 16 ms/frame while panning and zooming, and the TV reuses the same chart at 10-foot scale.

**Options**
- **(a)** uPlot — a small canvas time-series library, one dependency; verify version, licence and maintenance against §13/PLT-20's tests in the spike.
- **(b)** A hand-written Canvas2D renderer for this one chart shape.
- **(c)** A general charting library (ECharts, Chart.js, D3).

**Trade-offs.** (a) gives axes, zoom, cursor and tooltips from a maintained library (which is what §15's measured argument wants: a chart library instead of a hand-built one), but its look must be themed entirely through the tokens and its licence/release status must pass the §13 three tests; it adds one entry to `ui`'s dependency list. (b) is fully controlled and dependency-free but is exactly the "chart work hand-built" the Slint rejection weighed, and re-implements axes/zoom badly. (c) is heavy in bytes and draws with its own defaults; its cost is theming a two-axis plot entirely through the tokens.

**Recommendation:** (a) in the same spike as Q3; fall back to (b) only if the library fails licence/maintenance or the 16 ms target. The renderer is behind `ui/src/components/ChartPanel` so swapping it later touches one module.

**Blocks:** the UI dependency list (`ui/package.json`), `ChartPanel` implementation, and the live-view card (W2).

---

### Q5. Does the UI's typed IPC layer get generated from `sb-ipc`, or is it hand-mirrored?

**Answer (2026-12-16):** (b) — `ts-rs` generated TypeScript types, committed, with a CI freshness check.

`sb-ipc` is the only place a ride becomes JSON and the only contract the UI sees. The TS types in `ui/src/ipc.ts` must match the Rust DTOs exactly; today nothing enforces that.

**Options**
- **(a)** Hand-written `ui/src/ipc.ts` as the single mirror, plus JSON fixture tests in `crates/sb-ipc/tests/` and a TS test that consumes the same fixtures (no new Rust dependency).
- **(b)** Generate TS types from the Rust DTOs (`ts-rs` derive on `sb-ipc` types, or `tauri-specta` for commands + types) into `ui/src/ipc.generated.ts`, committed; `ui/src/ipc.ts` keeps only the hand-written command wrappers; CI regenerates and fails on diff.
- **(c)** A checked-in JSON Schema generated from `sb-ipc`, with TS types produced from it.

**Trade-offs.** (a) keeps the domain/ipc allowlists untouched (R3 stays `{serde}`) and is transparent, but the same shape is written twice and drifts silently at the first rename. (b) makes drift a build failure and documents the boundary in one place; cost is one new derive dependency in `sb-ipc`'s allowlist (a table change in the same commit, per the adding-a-crate checklist) and a generation step in CI. (c) is another moving part for the same benefit as (b).

**Recommendation:** (b) with the smaller-footprint generator (ts-rs if commands stay plain functions; `tauri-specta` only if command signatures also need typing); generated file committed, CI checks freshness.

**Blocks:** `sb-ipc`'s external allowlist in `arch-rules.py`, the `ui` CI job's generation step, and the shape of `ui/src/ipc.ts`.

---

### Q6. What is the single source of truth for design tokens — the Penpot catalog or the style guide?

**Answer (2026-12-16):** (b) — generated Penpot tokens plus a hand-written semantic layer, with token lint.

`docs/design-system/tokens.json` holds **63 distinct names / 93 entries** in 4 sets (`core` 25, `zone` 8, `theme.dark` 30, `theme.light` 30) read from Penpot V01.1, with types `color`, `fontSizes`, `spacing`, `borderRadius`, `opacity`. `docs/style-guide.md` references **23 token names that are not in the catalog under that spelling** — `action.*` (5), `density.*` (2), `elevation.0…3` (4), `motion.*` (4), `series.aux|cadence|speed` (3), `color.data.grid`, `radius.full`, `type.body.small`, `type.unit`, and `color.overlay.scrim` (catalog: bare `scrim`) — and the shared `zone.*` set duplicates the theme-scoped `zone.z*` names (only the `zone.z*` are bound; the shared eight are referenced by no master and no shape). Penpot's token types cannot hold density multipliers, elevation shadows or motion durations at all, so the catalog cannot become the whole set without a plugin change.

**Options**
- **(a)** Penpot is the single source: add every missing token to V01.1 (where its type allows) and re-export before UI work starts; hand-written CSS only composes component tokens from generated ones.
- **(b)** Two layers: generated Penpot tokens (`docs/design-system/tokens.json` → `tokens.generated.css`) **plus** a hand-written semantic layer (`ui/src/theme/semantic.css`) for the tokens Penpot cannot carry (`action.*`, `density.*`, `elevation.*`, `motion.*`, `type.unit`, `type.body.small`, `series.*` extras), with the style guide as the normative list; token lint validates every name against the union. Rename `scrim`→`color.overlay.scrim` and decide whether shared `zone.*` stays.
- **(c)** The style guide is the single source: a hand-written `tokens.json` in the repo is authoritative, Penpot V01.1 is kept as a design mirror.

**Trade-offs.** (a) is the cleanest single door but needs Penpot work before any screen and cannot express density, elevation or motion tokens in the current plugin build. (b) ships immediately and keeps the Penpot export honest for what it covers; cost is two files and a documented split, and a lint that knows both. (c) turns the drift check into a one-way comparison and lets the Penpot file fall behind the guide silently.

**Recommendation:** (b), with the naming defects (`scrim`, shared `zone.*`) fixed in a separate design card, not this one.

**Blocks:** `ui/src/theme/*`, the token lint in the `ui` job, and `scripts/export-tokens.py`'s input shape.

---

### Q7. Does the Penpot drift check run in CI?

**Answer (2026-12-16):** (a) — no live Penpot read in CI.

`scripts/check-tokens.py` compares `tokens.json` with the live Penpot catalog through the Penpot MCP server. The MCP URL carries a user token and is resolved from local config (`PENPOT_MCP_URL` or `config.yaml`); the Penpot instance is the operator's own and is not reachable from a GitHub-hosted runner.

**Options**
- **(a)** No live Penpot read in CI. CI checks repo-internal consistency: `tokens.json` → `tokens.generated.css` regenerates to no diff; component coverage; token lint. Drift against Penpot stays a local/pre-PR script run, as today.
- **(b)** Commit a snapshot of the Penpot catalog (`docs/design-system/penpot-dump.json`) and run `scripts/check-tokens.py --from-dump` in CI against it; refreshing the dump is a deliberate design-card step.
- **(c)** Self-hosted runner with access to the Penpot MCP endpoint and the token as a secret.

**Trade-offs.** (a) needs no secret and no network; drift between Penpot and `tokens.json` is caught only when someone runs the script. (b) makes the comparison reproducible in CI and gives a diff-able record, but the dump can itself go stale until refreshed — it moves the honesty problem one file over. (c) is the real live gate and the most operational surface: a secret in CI, a runner on the LAN, and a self-hosted runner to maintain.

**Recommendation:** (a) now; (b) only if the operator wants a CI-visible drift signal before a self-hosted runner exists.

**Blocks:** the `design` CI job's exact steps, and whether a dump snapshot is committed.

---

### Q8. Should the component contract get a reproducible generator and a code-coverage gate?

**Answer (2026-12-16):** (a) — `scripts/read-components.py` plus a component-coverage check.

`docs/design-system/component-contract.md` says the JSON and the markdown are generated from the same read of V01.1 `COMPONENTS` and "cannot drift apart", but no generator script exists in the tree — the 2026-12-16 read was a live Penpot pass written to disk. The contract carries 67 components with 67 unique `codeName`s (55 single masters + 12 variant families over 36 boards), which makes a 1:1 mapping to `ui/src/components/` checkable.

**Options**
- **(a)** Add `scripts/read-components.py` (Penpot MCP → `component-contract.json` and `.md`), commit it; add `scripts/check-component-coverage.py` to CI: every contract `codeName` has a `ui/src/components/` module, every module is in the contract, every token a component names exists in the code token set.
- **(b)** Keep the contract as a manual read snapshot (re-read when the design changes); CI checks only that each code component exists for a contract name, without a generator.
- **(c)** No automation: the contract is documentation and review checks coverage.

**Trade-offs.** (a) makes "the two cannot drift apart" true in the repository and turns the contract into a gate the UI cannot silently ignore; it needs the Penpot read logic written once (the same MCP client `check-tokens.py` already has). (b) is half the work but the contract's own rebuild claim stays a claim. (c) is cheapest and will drift within two cards.

**Recommendation:** (a). The generator lives beside `check-tokens.py` and shares its MCP helper; the coverage check is a pure JSON read and needs no Penpot.

**Blocks:** the `design` CI job and the claim in §Sources and method of the contract; the first `ui/src/components/` card.

---

### Q9. Which harness runs the three-tap end-to-end test (NFR-64)?

**Answer (2026-12-16):** (a) — Rust integration e2e over the `sim` feature.

NFR-64 requires "an end-to-end test of the primary three-tap path (PLT-15)" and says it "runs over the simulator through the shell's `sim` feature". The three-tap path is `Start workout` → `Choose workout` → `GO` (NFR-31). The UI is a web view; the core is Rust; `sb-adapter-sim` is W2.

**Options**
- **(a)** A Rust integration test at the shell/use-case level — `apps/<device>/src-tauri/tests/three_tap.rs` behind the `sim` feature, driving the composition root and `sb-adapter-sim` with no webview; UI logic is tested separately in `ui/` DOM tests.
- **(b)** A real webview/browser e2e — Playwright against the UI dev server with a mocked IPC, or Tauri WebDriver (`tauri-driver`); needs webkit2gtk and a WebDriver on the runner.
- **(c)** Both: (a) is the merge gate; (b) is a smaller, non-blocking or nightly job for pixel/DOM assertions.

**Trade-offs.** (a) is fast, headless, deterministic and matches NFR-64's phrase "through the shell's `sim` feature"; it does not prove a rendered button was clickable. (b) proves the real screen but is slow, needs more system packages and is flakier (webview animations, focus); no Mac for iOS. (c) gets both at the cost of two harnesses to keep alive.

**Recommendation:** (c): (a) in the PR gate now, (b) added when the first ride screen exists and limited to the three-tap path and the six-width responsive assertion. If only one is wanted, (a).

**Blocks:** where the e2e test lives, the `sim` feature of the shell crates, the CI job list and runner packages.

---

### Q10. What is the platform CI matrix for v1 — every PR or releases only?

**Answer (2026-12-16):** (b) — Linux + Windows + Android on every PR.

NFR-18's operator order is **1 Linux, 2 Android 12+, 3 Windows 10+, 4 Google TV (v0.6), 5 iOS 17+ (deferred)**; the baseline builds desktop first and has no Android toolchain in CI today (only `cargo check` for BLE and for the shell feature).

**Options**
- **(a)** Linux is the merge gate on every PR (fmt, clippy, tests, coverage, architecture, ui, design, e2e, shell check); Windows and Android run on release tags and on manual dispatch until the phone work starts.
- **(b)** Linux + Windows + Android on every PR.
- **(c)** Linux only in CI; Windows and Android are built by hand until a release exists.

**Trade-offs.** (a) keeps PRs fast and still catches cross-platform breakage before a release, but a Windows-only or Android-only compile error lands on `main` and is found at the tag. (b) is the strictest reading of "every platform actually built" but adds Android SDK/NDK setup (several minutes per run) to every PR, mostly for a crate set that is still W1 and desktop-first. (c) is cheapest and lets platform rot accumulate invisibly — Windows and Android are the platforms with the least local development.

**Recommendation:** (a): Linux gate + a `platforms` workflow on tags/dispatch (Windows `cargo check`/bundle; Android `cargo check -p sb-shell-phone --target aarch64-linux-android` once the phone shell exists). Revisit (b) when the phone shell lands.

**Blocks:** `.github/workflows/platforms.yml`, CI minutes, and how early the operator wants Android/Windows kept green.

---

### Q11. Is a headless cluster node a binary in this workspace?

**Answer (2026-12-16):** (b) — reserve `apps/node` for v0.5, no crate now.

Requirements Q15 is open: whether a screenless device (a headless mini-PC on Ethernet) may be Main. Separately, the monorepo could carry `apps/node` — a binary with the core and adapter crates and the cluster crate, no `tauri`, no `ui` — as a "peripheral host / session node". Nothing in v1 requires it; CAP-08 is v0.5 (`should`), and the single-device product is complete without any cluster member.

**Options**
- **(a)** No node in the workspace: the only apps are laptop, phone, TV. If Q15 closes "Main must have a screen", a headless device is not built at all.
- **(b)** Reserve `apps/node` for v0.5: create it with the cluster work, composed from `crates/` with no Tauri and no UI, layer 4 in the table.
- **(c)** Add a `--headless` mode/feature to the laptop shell instead of a separate binary.

**Trade-offs.** (a) keeps the workspace to the three committed clients and nothing speculative; the layout still leaves `apps/` open if the decision changes. (b) gives a clean home and makes the "no shell in the core" rule visibly true, but it is work with no v1 consumer and its role depends on Q15. (c) avoids a fourth crate but puts a server-ish mode inside a desktop app that has a webview and a user-visible window, which is the kind of "two products in one binary" the layer split exists to prevent.

**Recommendation:** (b) — reserve the position, do not create the crate until the CAP-08 (v0.5) card and Q15 answer exist. Until then no `apps/node` directory and no Cargo member.

**Blocks:** nothing before v0.5; when it does, the workspace members, the architecture table, and the answer to requirements Q15.

---

### Q12. Which licence does the product carry, and do we add the licence files?

**Answer (2026-12-16):** (a) — MIT OR Apache-2.0, both licence files, `licences` CI job.

`Cargo.toml` declares `license = "MIT OR Apache-2.0"` and `publish = false`, but the repository has no `LICENSE` file. NFR-60 requires every §13 row to be a pinned dependency with its licence file so an audit can answer "which consensus library, which version, which licence"; the repository is private at present.

**Options**
- **(a)** Keep `MIT OR Apache-2.0`, add `LICENSE-MIT`, `LICENSE-APACHE` (and `NOTICE` if needed), and a CI `licences` job that lists each §13 pin with version and licence and checks the repo files exist.
- **(b)** Pick one licence (MIT **or** Apache-2.0), update `Cargo.toml`, add the one file.
- **(c)** Leave the metadata as-is with no files until the repo is ever made public.

**Trade-offs.** (a) matches the declared metadata and the Rust ecosystem default, costs two files and one job; nothing about it is public-facing while the repo is private. (b) is simpler but changes a declared value in every crate manifest for no gain unless there is a reason to prefer one. (c) is fine for a private repo and leaves a trap the day it opens or a dependency audit is run.

**Recommendation:** (a).

**Blocks:** the `licences` CI job (NFR-60), and any future public release decision.

---

### Q13. Do the design evidence exports stay in this repository?

**Answer (2026-12-16):** (c) — prune exports no document cites.

`docs/penpot/exports/` holds ~13 MB of PNG screenshots (before/after evidence for Penpot changes) and every clone carries them; `docs/penpot/` also carries the working notes. The application monorepo also carries `docs/requirements.md`, `docs/penpot/` and the OpenProject mirror.

**Options**
- **(a)** Keep everything in one repository, as now: design notes and evidence live beside the requirements they justify.
- **(b)** Keep the notes in `docs/`, move the PNG exports to a separate artifact store/repo or Git LFS.
- **(c)** Prune exports that no document cites, keep the rest.

**Trade-offs.** (a) is zero effort and keeps every claim traceable to its screenshot; cost is clone size growing with each design pass. (b) shrinks clones but breaks the relative links in 16 `docs/penpot/*.md` files and adds an external store to back up. (c) needs a link audit and throws away evidence the operator may want to re-read.

**Recommendation:** (a) for now — the repository is private and 13 MB is small; revisit if the clone becomes slow or a mirror is needed.

**Blocks:** nothing in implementation; only clone size and whether these paths can be linked from docs/PRs.

---

### Q14. Should the crate table in `docs/architecture/README.md` be machine-checked against `scripts/arch-rules.py`?

**Answer (2026-12-16):** (b) — CI compares the README crate table with `TABLE` in `arch-rules.py`. Python is fine for the scripts.

The allowed dependency direction is written twice: the `TABLE` dict in `scripts/arch-rules.py` (what the gate enforces) and the crate table in `docs/architecture/README.md` §1 (what a reader is told). The README's checklist already says both change in the same commit, but nothing fails when they don't.

**Options**
- **(a)** Single source: `arch-rules.py` gains `--write-docs` / `--check-docs` to render the crate table from `TABLE`; the README section is replaced by generated text; CI runs `--check-docs`.
- **(b)** Keep the hand-written table and add a CI consistency check that parses the README table and compares it with `TABLE`.
- **(c)** Status quo: a review convention only.

**Trade-offs.** (a) ends drift by construction but turns a prose document into partly generated output; the table prose (baseline column, descriptions) must live in the script or a sidecar. (b) keeps the README hand-written and still fails the build on a mismatch; parsing a markdown table is more brittle than rendering one. (c) already works today (the architecture gate passes and the table matches) and fails silently at the first second change.

**Recommendation:** (b) — the README stays readable and hand-written, and the check is one script mode over the table it already owns the truth for.

**Blocks:** the `architecture` CI job's steps and the "adding a crate" checklist; no runtime code.

# StatsBiker

[![Coverage Status](https://coveralls.io/repos/github/xy8000/StatsBiker/badge.svg)](https://coveralls.io/github/xy8000/StatsBiker)
[![Quality Gate Status](https://sonarcloud.io/api/project_badges/measure?project=xy8000_StatsBiker&metric=alert_status)](https://sonarcloud.io/dashboard?id=xy8000_StatsBiker)

Self-hosted home-trainer application for one athlete: a robust connection to
smart trainers and sensors, the ride as a graph over time, folder-based workouts,
and sync to the services you already use — without maps, routes or virtual
worlds.

**Status: active v0.1 development.** The laptop app (Linux) and the Android app
are on `main` and ship as 0.1.x patch releases — the newest one is whatever the
[Releases](https://github.com/xy8000/StatsBiker/releases) page lists — as a
Linux tarball, a Linux AppImage and a signed Android APK (see
[Releases and versioning](#releases-and-versioning)).

## Documents

- [`docs/market-analysis.md`](docs/market-analysis.md) — what the market does
  well, what it costs, and where it fails this product's priorities.
- [`docs/requirements.md`](docs/requirements.md) — capabilities, features,
  non-functional targets with verification methods, protocol reality check,
  scope boundaries and open decisions. Deliberately at capability and feature
  level: each feature carries its own measurable rule.
- [`docs/style-guide.md`](docs/style-guide.md) — design tokens, the two
  densities, action emphasis, the notice region, chart and metric rules, motion.
  Binding on both clients (PLT-14); the token values live in
  [`docs/design-system/tokens.json`](docs/design-system/tokens.json) and the
  component-to-code map in
  [`docs/design-system/component-contract.md`](docs/design-system/component-contract.md).
- [`docs/brand/README.md`](docs/brand/README.md) — the app-icon master
  (`statsbiker-icon.svg`, rounded-square `#0E1116` tile), the shipped icon sizes, the
  headless-Chromium render procedure and the Android launcher wiring decisions.
- [`docs/architecture/README.md`](docs/architecture/README.md) — the architecture
  documentation in arc42 form: goals and constraints, context, solution strategy,
  building blocks (crate table and layers), runtime and deployment views,
  cross-cutting concepts, risks and glossary. Decisions on record are the ADRs in
  [`docs/architecture/adr/`](docs/architecture/adr/); the two contract documents
  are [`full-store-export.md`](docs/architecture/full-store-export.md) (format 3)
  and [`migrations.md`](docs/architecture/migrations.md) (schema version,
  pre-migration backup, rollback).
- [`docs/roadmap.md`](docs/roadmap.md) — the release plan (0.x minors: v0.1 Ride,
  v0.2 History & Export, v0.3 Every trainer, v0.4 Connect, v0.5 Local cluster, v0.6
  TV client; there is no 1.0) and [`docs/planning/`](docs/planning/) — the
  per-slice plans and question logs.
- [`CHANGELOG.md`](CHANGELOG.md) — what changed in each release, generated from
  the conventional commits since the previous tag.

## Shape of the product

- an **Android app** for workout mode next to the bike (PLT-01; iOS is deferred —
  building and signing it needs a Mac, PLT-01);
- a **laptop client** (Linux first, Windows next — PLT-02; macOS is not a target
  while no Mac exists) for graphs and analysis;
- a **local cluster** over the home WLAN, so laptop and phone can be open at once
  (v0.5 — the single-device product is complete without it): one device leads the
  session, each peripheral is published by the device holding its radio, exactly
  one device controls each peripheral, and the others mirror the session.
- **No server.** The product is peer-to-peer: every device holds a complete
  local replica of rides, settings, athlete values, templates and planned
  workouts, and paired devices converge directly over the home WLAN
  (PLT-06, CLU-20…CLU-23).

Every client keeps that complete local replica, so any device can be used alone
with the others switched off. All devices share one data set: the same ride, the
same samples, the same intervals, the same sync state. Only the layout differs.

## Run the laptop app (Linux)

Linux x86_64 is the first release target (PLT-02); Windows follows. The Android
app ships as its own APK ([Run the Android app](#run-the-android-app)); macOS is
not a target while no Mac exists.

### Install from a release

Every release is published on the
[Releases](https://github.com/xy8000/StatsBiker/releases) page as
`statsbiker-<version>-linux-x86_64.tar.gz` together with its `.sha256`
checksum; the same release carries the Linux AppImage
(`statsbiker-<version>-linux-x86_64.AppImage` plus `.sha256`) and the signed
Android APK (`statsbiker-<version>-android-arm64-v8a.apk` plus `.sha256`). The
tarball holds the `statsbiker` binary, this README and the two licence files.

Runtime libraries — Tauri v2 links the system webview, and the BLE trainer
adapter talks to BlueZ over D-Bus:

```sh
sudo apt-get install -y libwebkit2gtk-4.1-0 libgtk-3-0 libdbus-1-3
# Ubuntu 24.04 and newer name the GTK 3 package libgtk-3-0t64.
```

Download, verify, unpack and start it. The block resolves the newest release
tag from the Releases page instead of pinning a version number, so it does not
go stale on the next release:

```sh
# Latest published tag, read from the /releases/latest redirect:
tag="$(curl -fsSL -o /dev/null -w '%{url_effective}' \
  https://github.com/xy8000/StatsBiker/releases/latest | sed 's#.*/tag/##')"
# With the GitHub CLI instead:
#   tag="$(gh release view --json tagName -q .tagName -R xy8000/StatsBiker)"
version="${tag#v}"
name="statsbiker-${version}-linux-x86_64"
base="https://github.com/xy8000/StatsBiker/releases/download/${tag}"
curl -LO "${base}/${name}.tar.gz" -LO "${base}/${name}.tar.gz.sha256"
sha256sum -c "${name}.tar.gz.sha256"
tar -xzf "${name}.tar.gz"
./"${name}"/statsbiker
```

The binary reports the version it was built from:

```sh
./"${name}"/statsbiker --version     # StatsBiker <version>
```

That is the number the release tag `v<version>` names and the number the app's
footer shows (`StatsBiker  Version <version>`). The AppImage is the same binary
in Tauri's single-file bundle (`chmod +x`, then start it; `--version` reports the
same version); it is built and verified by the release workflow too. Verify the
AppImage download with `sha256sum -c` before starting it.

The app keeps its data under `~/.local/share/de.lpeters3.statsbiker` (the
platform data directory of its `de.lpeters3.statsbiker` identifier; `$XDG_DATA_HOME`
honoured): the local database is `statsbiker.db` there and the workout
templates are ordinary JSON files in `workouts/` (below). Nothing is sent
anywhere unless you configure it: a ride is uploaded only to sync destinations
you switch on (Intervals.icu, Strava, Garmin Connect — all off by default,
SYNC-16), and the cluster talks only over the local WLAN to paired devices on
its trust channel. The cluster listener uses TCP 47820: on a Linux firewall with
default-deny incoming, allow it (`sudo ufw allow 47820/tcp`) before pairing from
the phone — see [Cluster device management](#cluster-device-management).

### Build and run from source

Prerequisites (Debian/Ubuntu names): Rust stable, Node >= 22.12 (CI uses 24),
the Tauri v2 system libraries, and the Tauri CLI (`cargo install tauri-cli
--version "^2" --locked`, which provides `cargo tauri`):

```sh
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev libssl-dev libdbus-1-dev pkg-config
cargo install tauri-cli --version "^2" --locked
```

The shell's Tauri CLI configuration is
[`apps/laptop/src-tauri/tauri.conf.json`](apps/laptop/src-tauri/tauri.conf.json):

| Setting | Value | Meaning |
|---|---|---|
| `build.frontendDist` | `../../../ui/dist` | the built UI bundle the window embeds, read at compile time |
| `build.devUrl` | `http://localhost:5173` | the `ui/` Vite dev server (`strictPort` is fixed in `ui/vite.config.ts`) |
| `build.beforeDevCommand` | `npm run dev` with `cwd: ../../../ui` | `cargo tauri dev` starts the UI dev server |
| `build.beforeBuildCommand` | `npm ci && npm run build` with `cwd: ../../../ui` | `cargo tauri build` builds the UI bundle first |
| `build.features` | `["shell"]` | every Tauri CLI cargo call builds the window; `sim` / `ble` are added per command |
| `bundle.active` | `false` | no `.deb` / `.rpm` / `.AppImage` packages; the runnable binary is the artifact |

Build the Linux desktop binary with the built UI (from the shell crate; the
workspace binary lands in `target/release/`):

```sh
cd apps/laptop/src-tauri

# the release build: window + the real BLE trainer -> target/release/sb-shell-laptop
cargo tauri build --features ble

# device-free build: window + the deterministic simulator
cargo tauri build --features sim
```

`cargo tauri build` alone builds the window with no trainer adapter (every
trainer call reports `Unavailable`). With `bundle.active: false` the bundling
step is skipped: `target/release/sb-shell-laptop` is the runnable artifact
(`--version` prints `StatsBiker <version>`). The equivalent plain-cargo build —
the path `.github/workflows/release.yml` packages as the release tarball — is:

```sh
(cd ui && npm ci && npm run build)
cargo build --release -p sb-shell-laptop --features shell,ble,custom-protocol
./target/release/sb-shell-laptop
```

`custom-protocol` is Tauri's production switch and the plain-cargo path must
name it: `tauri::is_dev()` is `!cfg!(feature = "custom-protocol")`, and while
dev the window loads `build.devUrl` (`http://localhost:5173`) instead of the
embedded `ui/dist` — a release binary without the feature opens a white window
with `Could not connect to localhost: Connection refused`. `cargo tauri build`
sets the `tauri/custom-protocol` feature itself. `--version` cannot tell the
two builds apart; only starting the window does.

**Dev loop** — the `ui` dev server plus `cargo tauri dev` with the `sim`
feature for a device-free run:

```sh
cd apps/laptop/src-tauri
(cd ../../../ui && npm ci)         # once: installs Vite and the UI dependencies
cargo tauri dev --features sim     # starts `npm run dev` on :5173, the window loads devUrl
```

`beforeDevCommand` starts the dev server and Tauri waits for `devUrl`
(`http://localhost:5173`) before opening the window. Without `sim`,
`cargo tauri dev` runs with no trainer (`Unavailable`); `--features ble` needs
the BlueZ D-Bus headers and a radio. The UI's fixture harness
(`http://localhost:5173/?route=…&fixture=…`) is documented in
[`ui/README.md`](ui/README.md).

**One bundle path.** `ui/dist` is the only place the web bundle is built, by
`npm run build` (`outDir: "dist"` in `ui/vite.config.ts`); it is gitignored and
never committed. `cargo tauri build` produces it through `beforeBuildCommand`;
the `ui`, `browser` and `shell` CI jobs and the release build each run
`npm ci && npm run build` in `ui/` on their own runner, so no job consumes or
overwrites another job's bundle. `cargo check -p sb-shell-laptop --features
shell` (the `shell` job) embeds the `ui/dist` of the same checkout at compile
time.

**Manual check of the Linux desktop build (PLT-02).** Build the device-free
binary (`cargo tauri build --features sim`), start
`target/release/sb-shell-laptop` with no arguments and confirm the cold start
reaches the app's start surface with no setup screen and no error state: the
`L01 Workouts` laptop library in the default 1440 px window (the laptop has no
Home — the library is the entry, Q15 = a) and `01 Home` once the window is
narrowed below 1200 px; `--version` prints `StatsBiker <version>`. The window
must show that UI from the embedded `ui/dist` with no request to
`http://localhost:5173` — a white window reading `Could not connect to
localhost` means the build lacks `custom-protocol`. CI checks the shell
features against the built bundle on ubuntu-latest but cannot open a webview
window.

Feature switches of `sb-shell-laptop` (`apps/laptop/src-tauri/Cargo.toml`):

| Command | What you get |
|---|---|
| `--features shell,ble,custom-protocol` | the release build: window + BLE trainer (btleplug), embedded `ui/dist` (plain cargo; `cargo tauri build` adds `custom-protocol` itself) |
| `--features shell,ble` | window + BLE trainer, but the window still loads `devUrl` — a dev build, not shippable |
| `--features shell,sim` | window + deterministic simulator, no radio — a device-free run (plain cargo: add `custom-protocol`) |
| `--features shell` | window only; every trainer call reports `Unavailable` |
| no features | no window at all: builds and prints a note, which is what `cargo test` uses |

## Run the Android app

The Android client (`apps/phone/`, `sb-shell-phone`, PLT-01) is published with
every release as `statsbiker-<version>-android-arm64-v8a.apk` together with its
`.sha256` checksum. The APK is `arm64-v8a`, `minSdkVersion 24`, built with the
radio (`--features shell,ble`), signed with the release keystore and checked by
the APK launch gate before it is published (16 KB page alignment, JNI symbols,
embedded UI, signature). Mobile distribution is sideload only: install the APK
on the phone; the setup screen explains the Bluetooth, location and
notification permissions before the OS asks for them (PLT-21).

The same tag resolution as for the laptop tarball above, then the APK:

```sh
tag="$(curl -fsSL -o /dev/null -w '%{url_effective}' \
  https://github.com/xy8000/StatsBiker/releases/latest | sed 's#.*/tag/##')"
version="${tag#v}"
name="statsbiker-${version}-android-arm64-v8a.apk"
base="https://github.com/xy8000/StatsBiker/releases/download/${tag}"
curl -LO "${base}/${name}" -LO "${base}/${name}.sha256"
sha256sum -c "${name}.sha256"
adb install "${name}"
```

The generated Android project is committed source under
`apps/phone/src-tauri/gen/android/` (requirements §15); the package identifier
is `de.xy8000.statsbiker`. `apps/phone/README.md` documents the crate, the build
and the device-acceptance checklist.

## Cluster device management

Laptop and phone find each other on the home WLAN: mDNS on the laptop and the
Android NSD bridge on the phone list the peers; pairing uses a rolling six-digit
code (SPAKE2, certificate pinning) and the trust list keeps paired and refused
peers on the **Cluster** screen (`ui/src/screens/Cluster.ts`), with the
per-peer replication state read from `cluster_state` (no separate command).

**Firewall (TCP 47820).** The laptop's cluster listener uses TCP 47820 (mDNS
discovery 5353/udp). A Linux firewall with default-deny incoming (`ufw`,
`firewalld`) drops the phone's pairing connection, so the other device does not
answer on port 47820 and pairing only works the other way round (code entered on
the laptop). Allow the port — `sudo ufw allow 47820/tcp` (optionally scoped to
the LAN: `sudo ufw allow from 192.168.0.0/24 to any port 47820 proto tcp`) or
`sudo firewall-cmd --add-port=47820/tcp --permanent && sudo firewall-cmd --reload`
— then retry the code-on-phone pairing. `ss -ltn | grep 47820` shows
`0.0.0.0:47820` and `[::]:47820` when the app is listening (a `127.0.0.1:47820`
line would be a bind problem, not the firewall). The app's pairing-failure hint
(`Pairing failed — unreachable`) says the same: the other device did not answer
on port 47820 — a firewall there may block incoming connections: allow TCP 47820
(e.g. `sudo ufw allow 47820/tcp`); or pair the other way round: show a code on
this device and enter it on the other device, so the other device connects to
this one (outbound is allowed). On the phone's `Enter the code` dialog an
`unreachable` failure offers that bypass as its action (`Show a code on this
device`), the laptop then types the phone's code and dials out to it; the
diagnostics `pairingRefused` reason marks a timeout-only dial as
`unreachable via … · timed out`.

The cluster runs on protocol version 3 (`CLUSTER_PROTOCOL_VERSION` in
`crates/sb-ports/src/cluster.rs`); a peer on any other version is refused with
`protocol version` before any replication frame flows. The architecture is in
[`docs/architecture/README.md`](docs/architecture/README.md) §6.4 and the plan
in [`docs/planning/cluster-sync-plan.md`](docs/planning/cluster-sync-plan.md).

## Workout template files

The folder `<data-dir>/workouts/` **is** the workout library (WKT-01, WKT-02):
one template per `.json` file, every valid file appears without an import step,
and deleting a file removes its workout without touching ride history. The
folder is fixed to `<data-dir>/workouts/` in v0.1 — it is the folder the app
configures; a setting to point the library at another folder is deferred and
does not exist yet. A file whose name ends in `.json` is a template; other
files and subdirectories are ignored. The **file name is the template's id** —
`my-threshold-4x8.json` is the workout `my-threshold-4x8`.

On the first start of a fresh data store the four starter sessions are written
into the folder once as ordinary files, so a fresh install is never empty
(removing a starter keeps it removed; `Restore starter workouts` is v0.4).

The native format is **JSON v1**. Unknown fields are rejected at every level, so
a typo fails loudly; a template written for a newer version fails to load rather
than being guessed at:

```json
{
  "version": 1,
  "name": "My Threshold 4 x 8",
  "description": "Four eight-minute threshold blocks.",
  "sport": "bike",
  "starter": false,
  "slot_minutes": null,
  "segments": [
    { "type": "warmup", "label": "Warm-up", "duration_s": 600,
      "target": { "kind": "ramp", "from": "50%", "to": "70%" }, "cadence_rpm": 90 },
    { "label": "Threshold", "repeat": 4,
      "block": [ { "type": "work", "label": "Work", "duration_s": 480,
                   "target": { "kind": "power", "value": "100%" } } ],
      "between": { "type": "recovery", "label": "Recovery", "duration_s": 240,
                   "target": { "kind": "power", "value": "55%" } } },
    { "type": "cooldown", "label": "Cool-down", "duration_s": 360,
      "target": { "kind": "power", "value": "50%" } }
  ]
}
```

| Field | Meaning |
|---|---|
| `version` | required, must be `1` |
| `name` | required, display name |
| `description` | optional, one line for the library row |
| `sport` | required, `bike` |
| `starter`, `slot_minutes` | optional; a starter row groups under its slot (30 / 60 / 90 / 120) |
| `segments` | required, ordered list of a **segment** or a **repeat group** |
| segment | `type` (`warmup` · `work` · `recovery` · `steady` · `cooldown`), `duration_s` (> 0, seconds), `target`, optional `label`, `cadence_rpm` (20–200) |
| repeat group | `repeat` (1–99), `block` (the segments of one repetition), optional `label`, `between` (the segment placed between repetitions); **at most one** per template |
| target | `{ "kind": "power", "value": "90%" }` or `{ "kind": "power", "value": 200 }` (watts), or `{ "kind": "ramp", "from": …, "to": … }` with the same two value forms |

A file that fails to parse or validate — a missing or unknown `version`, an
unknown field, a second repeat group, a zero duration, a target or cadence out
of range, a name that is empty — is **counted**, not described: the library
reports `N of M templates` (WKT-13) and keeps every valid template visible. The
architecture note is [ADR-0017](docs/architecture/adr/0017-workout-template-files.md).

## Releases and versioning

- **One version source:** `[workspace.package] version` in the root
  [`Cargo.toml`](Cargo.toml). Every crate inherits it
  (`version.workspace = true`), so `env!("CARGO_PKG_VERSION")` — Tauri's
  `package_info.version` and `statsbiker --version` — reports it;
  `apps/laptop/src-tauri/tauri.conf.json` carries no `version` of its own (Tauri
  falls back to the Cargo.toml version); `ui/src/version.generated.ts` is
  exported from the same manifest by `scripts/export-version.py` and rendered in
  the shell footer; `Cargo.lock` repeats it for every workspace member and the
  bump rewrites those lines too.
- **Numbering:** 0.1.1, 0.1.2, 0.1.3, … — the PATCH number increments
  automatically on every release (the newest tag is on the Releases page;
  `gh release view --json tagName` or `git tag --sort=-v:refname | head -1`
  reports it). MINOR and MAJOR are never touched automatically: a minor bump is
  a manual dispatch (`bump=minor` or an explicit `version` such as `0.2.0`),
  and a MAJOR bump is
  refused unless the dispatch carries the explicit operator approval
  `approve_major=true`. The product is 0.x minors only
  ([`docs/requirements.md`](docs/requirements.md) §1); there is no 1.0.
- **Cutting a release:** Actions → **release** → *Run workflow* with the default
  `bump=patch`. `.github/workflows/release.yml` then:
  1. resolves the next version with `scripts/release-version.py`;
  2. writes `Cargo.toml`, `Cargo.lock`, `ui/src/version.generated.ts` and the
     new `CHANGELOG.md` entry (from the conventional commits since the previous
     tag, `scripts/release-notes.py`);
  3. creates the release commit `chore(release): vX.Y.Z` on a
     `release/vX.Y.Z` branch through GitHub's GraphQL `createCommitOnBranch`
     mutation (`scripts/release-pr.py`) — GitHub signs the commit, so it is a
     verified commit — and opens the release PR against `main` (main is
     protected; an unsigned bot push or any direct push is rejected);
  4. the PR's workflow runs start in *approval-required* state (a PR opened
     with `GITHUB_TOKEN` is not auto-run): a user with write access approves
     the runs in the merge box, waits for the required checks and merges the
     PR;
     *Prerequisite:* the repository must allow Actions to open pull requests
     (Settings → Actions → General → Workflow permissions → **Allow GitHub
     Actions to create and approve pull requests**; API:
     `PUT /repos/{owner}/{repo}/actions/permissions/workflow` with
     `can_approve_pull_request_reviews=true`). It is an Actions setting, not a
     change to the branch protection or the ruleset; while it is off the PR
     step fails naming that setting and deletes the half-made branch;
  5. after the merge, cuts nothing itself — cut the signed annotated tag on the
     merged `main` commit locally and push it
     (`git fetch origin && git tag -s -m "vX.Y.Z" vX.Y.Z origin/main && git push origin refs/tags/vX.Y.Z`);
     the tag push runs the `build` and `release` jobs (the `version` job is
     skipped). `build` builds the Tauri app in release mode
     (`--features shell,ble,custom-protocol`, so the window embeds `ui/dist`
     and does not ask for a dev server) on Ubuntu, packages
     `statsbiker-<version>-linux-x86_64.tar.gz` plus its `.sha256`, builds and
     verifies the AppImage, and checks that the packaged binaries report the
     tag's version; the `android` job builds the phone shell's radio APK
     (`--features shell,ble`, `aarch64`, `--apk`), signs it with the release
     keystore, runs `scripts/apk_launch_test.py` on it and uploads
     `statsbiker-<version>-android-arm64-v8a.apk` plus its `.sha256`;
     `release` publishes the GitHub Release `vX.Y.Z` with the tarball, AppImage,
     APK, their checksums and the generated notes. A red `build` or `android`
     job blocks the publish (NFR-64).
- **Dispatch inputs:** `bump` (`patch` default, `minor`, `major`), `version`
  (explicit `X.Y.Z` for a manual minor/major), `approve_major` (the operator
  approval a major bump needs), `rebuild_tag` (rebuild and publish an existing
  tag without a version change).
- **Tag-driven rebuild:** pushing a `v*` tag runs the build and publish jobs
  for that tag (the `paperless_scanner` pattern); the build refuses a tag whose
  name is not the version in `Cargo.toml`, so tag and source cannot disagree.
- `scripts/export-version.py --check`, `scripts/release-version.py --self-test`,
  `scripts/release-notes.py --self-test` and `scripts/release-pr.py --self-test`
  run in the `design` job of `.github/workflows/ci.yml` on every pull request.

## Coverage

The **80 % line coverage** gate runs inside GitHub Actions itself. The
`coverage` job of [`.github/workflows/ci.yml`](.github/workflows/ci.yml) measures the Rust
workspace and the UI, then
[`scripts/check-coverage.py`](scripts/check-coverage.py) sums the `LH`/`LF`
line records of both LCOV reports and **fails the job below 80.0 % total line
coverage** (worst files are printed so the gap is actionable):

- **Rust** — the same workspace test set as `cargo test --workspace`:
  `cargo llvm-cov --workspace --lcov --output-path lcov-rust.info`
  (`llvm-tools-preview` via `dtolnay/rust-toolchain`, `cargo-llvm-cov` via
  `taiki-e/install-action`).
- **UI** — `npm run coverage` in `ui/` (`vitest run --coverage`, v8 provider,
  `@vitest/coverage-v8`, see `ui/vite.config.ts`) writes
  `ui/coverage/lcov.info` with repo-relative `ui/src/...` paths.
- **Exclusions** are explicit and minimal: only generated files
  (`ui/src/ipc.generated.ts`, `ui/src/version.generated.ts`,
  `ui/src/theme/*.generated.css`) — no product code. Records outside the
  listed roots (`crates/`, `apps/`, `ui/src/`) are ignored, and tests are
  never weakened to reach the number.
- **Locally:** `cargo llvm-cov --workspace --lcov --output-path lcov-rust.info`
  (requires `cargo install cargo-llvm-cov`), `cd ui && npm ci && npm run
  coverage`, then
  `python3 scripts/check-coverage.py --min 80 lcov-rust.info ui/coverage/lcov.info`
  (`--self-test` plants the fixtures). The gate is repeated in the `design`
  job's self-test.
- **Reporting:** the same job uploads both gated LCOV reports to
  [Coveralls](https://coveralls.io/) (`coverallsapp/github-action@v2`,
  `files: lcov-rust.info ui/coverage/lcov.info`) for history, dashboards and
  PR comments. Coveralls is the reporting side only — the hard **80 % gate**
  is the `check-coverage.py` step before it, and the public repo needs no
  `COVERALLS_REPO_TOKEN` secret (the action uses the built-in
  `GITHUB_TOKEN`).
- **Rejected routes:** PRs #128 (Codecov) and #129 (SonarCloud coverage) were
  closed — the coverage gate lives in the workflow itself. SonarQube Cloud's
  coverage service is not used.

## Static analysis (SonarQube Cloud)

[`.github/workflows/sonar.yml`](.github/workflows/sonar.yml) scans the tree
with SonarQube Cloud on every pull request and on `main`, into the project
`xy8000_StatsBiker` (the badge above). It is a CI-based analysis: the scan
imports the Rust and UI lcov reports for the quality gate's `new_coverage`
condition; the app's own Kotlin under
`apps/phone/src-tauri/gen/android/**/de/xy8000/**` is excluded from coverage
measurement (`sonar.coverage.exclusions`) because it runs only on Android,
but stays in analysis scope; the 80 % line gate stays in the `coverage` job
of ci.yml. It authenticates through **GitHub OIDC**, not a stored token:
`SonarSource/sonarqube-auth-action@v1.2` exchanges the job's identity token
(`id-token: write`) for a short-lived, project-scoped token and exports it as
`SONAR_TOKEN` for `SonarSource/sonarqube-scan-action@v9` right after it. The
analyzer scope (Rust `crates/`, `apps/`, the UI under `ui/src`, the test roots
and the exclusions for generated files) is in
[`sonar-project.properties`](sonar-project.properties); the toolchain step
installs Cargo, which the CI-based Rust analysis requires.

Settings on the SonarQube Cloud side that the workflow depends on but cannot
set itself:

- the SonarQube Cloud **GitHub App** stays installed on the repository and the
  project stays **bound** to it (the auth action only issues tokens for a
  project bound to the repo);
- **Automatic Analysis is OFF** (Administration → Analysis method) — it is
  mutually exclusive with CI-based analysis, and it was the path that stopped
  rescanning on 2026-12-19;
- **secretless analysis** is enabled for the organization; without it the
  exchange fails and the scan step needs a repository secret `SONAR_TOKEN`
  instead.

The `sonar (SonarQube Cloud scan)` job and SonarQube Cloud's own
`SonarQube Cloud Code Analysis` check can be added to branch protection once
the first scan has run green; until then they are advisory.

## Deliberately out of scope

Maps, routes, 3D worlds, racing, social feeds. See
[`docs/requirements.md` §10](docs/requirements.md#10-explicitly-out-of-scope).

## Contributing

Everything lands through a pull request; `main` is never pushed to directly.
Commits are signed and use conventional messages.

`main` is protected by branch protection (card t_48f576ac):

- **Pull request required** — no direct pushes. The repository has one account,
  so the PR gate itself requires no approving review
  (`required_approving_review_count: 0`).
- **Required status checks, strictly up to date** — every check below must be
  green and the PR branch must be up to date with `main` (`strict: true`):
  - `.github/workflows/ci.yml` — `design and generated-contract gates`,
    `ui (types, DOM tests, build)`,
    `browser (Playwright, six-width layout gate)`, `e2e (three-tap over sim)`,
    `coverage (80 % line gate)`
  - `.github/workflows/architecture.yml` — `hexagon gate`, `workspace tests`,
    `ble adapter (btleplug)`, `shell sim (no radio)`,
    `tauri shell (sb-shell-laptop)`
  - `.github/workflows/licences.yml` — `licence files and dependency inventory`
  - `.github/workflows/platforms.yml` — `linux (check)`, `windows (check)`,
    `android (check, aarch64-linux-android)`
  - `.github/workflows/sonar.yml` — `sonar (SonarQube Cloud scan)` (advisory
    until the first run is green on `main`, see *Static analysis* above)
- **Signed commits** — `required_signatures` is enabled; every commit on
  `main` must carry a verified signature.
- `enforce_admins` stays `false`, so the operator can still bypass the gate
  when needed.

A local operator script (not in this repository: `statsbiker_bundle_merge.sh`
on the operator's host) collects the open, conflict-free PRs into one bundle PR
and merges it with plain `gh pr merge --merge` only after `gh pr checks --watch`
reports every check green — no `--admin` and no direct push to `main`.

The release workflow (`release.yml`) does not push its release commit
(`chore(release): vX.Y.Z`) to `main`: a bump dispatch creates the release
commit on `release/vX.Y.Z` through the GitHub GraphQL `createCommitOnBranch`
mutation (GitHub signs it, so `required_signatures` accepts it) and opens a
release PR. The PR's workflow runs need a write-access user to approve them
(`GITHUB_TOKEN`-opened PRs start in approval-required state); after merging,
the signed tag is cut locally on the merged `main` commit and its push runs
only `build` and `release`. No bypass actor is added to the protection or the
ruleset.

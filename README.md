# StatsBiker

Self-hosted home-trainer application for one athlete: a robust connection to
smart trainers and sensors, the ride as a graph over time, folder-based workouts,
and sync to the services you already use — without maps, routes or virtual
worlds.

**Status: early development.** The UI and the laptop shell are on `main`; the
laptop app is the first runnable client and ships as 0.0.x patch releases (see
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
  Binding on both clients (PLT-14).
- [`CHANGELOG.md`](CHANGELOG.md) — what changed in each release, generated from
  the conventional commits since the previous tag.

## Shape of the product

- an **app** (iOS/Android) for workout mode next to the bike;
- a **laptop client** (Windows/macOS/Linux) for graphs and analysis;
- a **local cluster** over the home WLAN, so both can be open at once (v1.x — the
  single-device product is complete without it): one device
  leads the session, each peripheral is published by the device holding its radio,
  exactly one device controls each peripheral, and the others mirror the session;
- a **self-hosted server** that converges their data.

Each client keeps a complete local store, so both are useful with no server and
no network. Both share one data set: the same ride, the same samples, the same
intervals, the same sync state. Only the layout differs.

## Run the laptop app (Linux)

Linux x86_64 is the first release target; Windows and Android follow.

### Install from a release

Every release is published on the
[Releases](https://github.com/xy8000/StatsBiker/releases) page as
`statsbiker-<version>-linux-x86_64.tar.gz` together with its `.sha256`
checksum. The tarball holds the `statsbiker` binary, this README and the
licences.

Runtime libraries — Tauri v2 links the system webview, and the BLE trainer
adapter talks to BlueZ over D-Bus:

```sh
sudo apt-get install -y libwebkit2gtk-4.1-0 libgtk-3-0 libdbus-1-3
# Ubuntu 24.04 and newer name the GTK 3 package libgtk-3-0t64.
```

Download, verify, unpack and start it:

```sh
version=0.0.1
name="statsbiker-${version}-linux-x86_64"
base="https://github.com/xy8000/StatsBiker/releases/download/v${version}"
curl -LO "${base}/${name}.tar.gz" -LO "${base}/${name}.tar.gz.sha256"
sha256sum -c "${name}.tar.gz.sha256"
tar -xzf "${name}.tar.gz"
./"${name}"/statsbiker
```

The binary reports the version it was built from:

```sh
./"${name}"/statsbiker --version     # StatsBiker 0.0.1
```

That is the number the release tag `v0.0.1` names and the number the app's
footer shows (`StatsBiker  Version 0.0.1`).

The app keeps its data under `~/.local/share/de.lpeters3.statsbiker` (the
platform data directory of its `de.lpeters3.statsbiker` identifier; `$XDG_DATA_HOME`
honoured); rides are written to `rides/` there. Nothing leaves the machine.

### Build and run from source

Prerequisites (Debian/Ubuntu names): Rust stable, Node >= 22.12 (CI uses 24),
and the Tauri v2 system libraries:

```sh
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev libssl-dev libdbus-1-dev pkg-config
```

```sh
# 1. the web UI — ui/dist is the shell's frontendDist, read at compile time
(cd ui && npm ci && npm run build)

# 2. the laptop app: the window plus the real BLE trainer
cargo build --release -p sb-shell-laptop --features shell,ble
./target/release/sb-shell-laptop
```

Feature switches of `sb-shell-laptop` (`apps/laptop/src-tauri/Cargo.toml`):

| Command | What you get |
|---|---|
| `--features shell,ble` | the release build: window + BLE trainer (btleplug) |
| `--features shell,sim` | window + deterministic simulator, no radio — a device-free run |
| `--features shell` | window only; every trainer call reports `Unavailable` |
| no features | no window at all: builds and prints a note, which is what `cargo test` uses |

`ui/` has its own dev loop (`npm run dev`) documented in
[`ui/README.md`](ui/README.md).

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
- **Numbering:** 0.0.1, 0.0.2, 0.0.3, … — the PATCH number increments
  automatically on every release. MINOR and MAJOR are never touched
  automatically: a minor bump is a manual dispatch (`bump=minor` or an explicit
  `version` such as `0.1.0`), and a MAJOR bump is refused unless the dispatch
  carries the explicit operator approval `approve_major=true`. The product is
  0.x minors only ([`docs/requirements.md`](docs/requirements.md) §1).
- **Cutting a release:** Actions → **release** → *Run workflow* with the default
  `bump=patch`. `.github/workflows/release.yml` then:
  1. resolves the next version with `scripts/release-version.py`;
  2. writes `Cargo.toml`, `Cargo.lock`, `ui/src/version.generated.ts` and the
     new `CHANGELOG.md` entry (from the conventional commits since the previous
     tag, `scripts/release-notes.py`) in one commit;
  3. commits `chore(release): vX.Y.Z`, tags that commit `vX.Y.Z` and pushes
     `main` and the tag;
  4. builds the Tauri app in release mode (`--features shell,ble`) on Ubuntu,
     packages `statsbiker-<version>-linux-x86_64.tar.gz` plus its `.sha256`,
     and checks that the packaged binary's `--version` names the tag's version;
  5. publishes the GitHub Release `vX.Y.Z` with those files and the generated
     notes.
- **Dispatch inputs:** `bump` (`patch` default, `minor`, `major`), `version`
  (explicit `X.Y.Z` for a manual minor/major), `approve_major` (the operator
  approval a major bump needs), `rebuild_tag` (rebuild and publish an existing
  tag without a version change).
- **Tag-driven rebuild:** pushing a `v*` tag runs the build and publish jobs
  for that tag (the `paperless_scanner` pattern); the build refuses a tag whose
  name is not the version in `Cargo.toml`, so tag and source cannot disagree.
- `scripts/export-version.py --check`, `scripts/release-version.py --self-test`
  and `scripts/release-notes.py --self-test` run in the `design` job of
  `.github/workflows/ci.yml` on every pull request.

## Deliberately out of scope

Maps, routes, 3D worlds, racing, social feeds. See
[`docs/requirements.md` §10](docs/requirements.md#10-explicitly-out-of-scope).

## Contributing

Everything lands through a pull request; `main` is never pushed to directly.
Commits are signed and use conventional messages.

The one exception is the release commit (`chore(release): vX.Y.Z`): the release
workflow writes it to `main` itself — it only bumps the version source, the
files derived from it and `CHANGELOG.md`, and tags it.

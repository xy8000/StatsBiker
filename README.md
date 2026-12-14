# StatsBiker

Home-trainer application for one athlete, running entirely on the athlete's own
devices: a robust connection to smart trainers and sensors, the ride as a graph
over time, folder-based workouts, and sync to Intervals.icu — without maps,
routes or virtual worlds.

**Status: architecture baseline.** The requirements analysis is in
[`docs/requirements.md`](docs/requirements.md); the Rust workspace, the hexagonal
crate graph and the Tauri web-UI shell are the baseline in
[`docs/architecture/README.md`](docs/architecture/README.md).

## Documents

- [`docs/market-analysis.md`](docs/market-analysis.md) — what the market does
  well, what it costs, and where it fails this product's priorities.
- [`docs/requirements.md`](docs/requirements.md) — capabilities, features,
  non-functional targets with verification methods, protocol reality check,
  scope boundaries and open decisions. Deliberately at capability and feature
  level: each feature carries its own measurable rule.
- [`docs/roadmap.md`](docs/roadmap.md) — the 0.x release sequence and the
  features in each release.
- [`docs/style-guide.md`](docs/style-guide.md) — design tokens, the two
  densities, action emphasis, the notice region, chart and metric rules, motion.
  Binding on both clients (PLT-14).
- [`docs/architecture/README.md`](docs/architecture/README.md) — workspace
  layout, the enforced hexagonal boundary and the architecture decision records.

## Shape of the product

- an **app** for **Android** (iOS is deferred) for workout mode next to the bike;
- a **laptop client** for **Linux first**, then **Windows** (macOS is not a
  target) for graphs and analysis;
- a **local cluster** over the home WLAN (v0.5 — the single-device product is
  complete without it): one device leads the session as the Main, each peripheral
  is published by the device holding its radio, exactly one device controls each
  peripheral (NFR-21), and the others mirror the session.

Every device keeps a complete replica of the athlete's store (PLT-06) — the same
ride, the same samples, the same intervals, the same sync state; only the layout
differs. The local cluster over the home WLAN is how the devices stay in sync:
paired devices converge directly with each other (CAP-08, CLU-20…CLU-23), with
no central server and no cloud (NFR-22). Rides are append-only and never merged,
scalar values resolve last-writer-wins on a hybrid logical clock, deletions
travel as tombstones, and the versioned peer protocol refuses an incompatible
peer instead of half-syncing (NFR-25). One device alone — no peer, no internet —
is complete and usable (PLT-05, PLT-17).

## Deliberately out of scope

Maps, routes, 3D worlds, racing, social feeds. See
[`docs/requirements.md` §10](docs/requirements.md#10-explicitly-out-of-scope).

## Contributing

Everything lands through a pull request; `main` is never pushed to directly.
Commits are signed and use conventional messages.

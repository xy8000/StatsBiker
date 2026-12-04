# StatsBiker

Self-hosted home-trainer application for one athlete: a robust connection to
smart trainers and sensors, the ride as a graph over time, folder-based workouts,
and sync to the services you already use — without maps, routes or virtual
worlds.

**Status: requirements phase.** No application code exists yet. The first
deliverable is the analysis that decides what gets built.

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

## Deliberately out of scope

Maps, routes, 3D worlds, racing, social feeds. See
[`docs/requirements.md` §10](docs/requirements.md#10-explicitly-out-of-scope).

## Contributing

Everything lands through a pull request; `main` is never pushed to directly.
Commits are signed and use conventional messages.

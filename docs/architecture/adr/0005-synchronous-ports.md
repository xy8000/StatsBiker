# ADR-0005 — Ports are synchronous; the runtime is an adapter detail

**Status:** accepted (architect; follows from ADR-0002 and ADR-0003) · **Recorded:** 2026-12-13

## Context

`btleplug` is async, and so will the bridge, the HTTP sync client and the cluster be. The product's inner layers are state machines over a time series: they have no concurrency of their own and no reason to be coloured `async`. A port that returned a `Future` would push an executor, a `Send` bound and a runtime into every crate above it — including the domain, which ADR-0002 forbids any runtime.

## Decision

1. Every port method is **synchronous** and returns `Result<T, PortError>`.
2. An adapter that needs an executor owns one privately. `sb-adapter-ble` runs one worker thread with a current-thread `tokio` runtime; each port call sends a command and blocks on its own reply channel. The runtime is created and dropped inside that crate.
3. `tokio` is an **optional** dependency behind the `ble` feature, so `cargo test --workspace` builds no runtime, needs no radio, and the domain's tests are plain `#[test]`.
4. Timeouts are part of the port's contract (2 s per write, §9.4), not of the caller's `select!`. An expired read is `Ok(None)`, not an error, so DEV-06's gap decision stays in the use case.

## Consequences

* One blocking boundary instead of async everywhere: the shell may call a use case from a command thread and the UI never sees a task.
* `sb-adapter-ble`'s carrier has a fixed cost (~150 lines) and a hard rule: no `await` above it, no future in a signature.
* A very chatty adapter would pay a channel hop per call. BLE is 1 Hz sample delivery and 2 s write timeouts, so the hop is irrelevant; the cluster (v0.5) needs a streaming shape, which is a *new* port — `DiscoveryPort`, `TrustPort`, `ReplicationPort`, `SessionAgreementPort`, `SessionStatePort` — and pull-shaped like `TrainerPort`, not an async one.
* A test of the domain or of a use case needs no `#[tokio::test]` and no runtime; the contract suite runs the same way against every adapter (NFR-56, NFR-64).

## References

ADR-0002, ADR-0003; `docs/requirements.md` §9.4 (2 s), DEV-06; `crates/sb-adapter-ble/src/ble.rs`, `crates/sb-ports/src/trainer.rs`.

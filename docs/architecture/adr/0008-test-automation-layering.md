# ADR-0008 — Test automation is part of the architecture

**Status:** accepted (NFR-64, the operator's "test automation is part of the product, not optional") · **Recorded:** 2026-12-15

## Context

NFR-64 makes automated tests a product requirement: every feature ships with tests enforced in CI as a merge gate — unit tests for the domain, adapter tests against the simulated device (NFR-26), an end-to-end test of the primary three-tap path (PLT-15), a coverage floor, and a failing test blocking release. The hexagon (ADR-0002) already shapes what a test may touch: the domain has no I/O, no clock and no runtime; the use cases see only ports; an adapter is reachable only through its port. A test strategy that ignores those layers would undo the boundary at the first mock: an adapter imported into a use-case test, or a file opened in a domain test, is a layer violation even if the production code stays clean. The operator's reminder is explicit: domain tests without I/O, adapter tests behind the ports, and **no test-only dependency added to the domain allowlist without an entry in the rules table**.

## Decision

1. **Test layers are the hexagon's layers.** (a) *Domain unit tests* live in `sb-domain` (`#[cfg(test)]` or `tests/`), use `std` assertions only, and have no I/O, no clock read, no runtime and no `#[tokio::test]`; R5 scans test code as well, so this is enforced, not agreed. (b) *Use-case tests* live in `sb-app/tests/` and use `sb-testkit` doubles only (`FakeTrainer`, `InMemoryLog`, `ManualClock`, one double per port as the port lands). (c) *Adapter tests* run one parameterised **port-contract suite**, kept in `sb-testkit`, against each adapter through its trait — `sb-adapter-ble`, `sb-adapter-sim` (NFR-26), `sb-adapter-store`, `sb-adapter-sync`, `sb-adapter-export`, `sb-cluster` — plus each adapter's own crate-level tests (`file_log.rs`). (d) *End to end*: the primary three-tap path (PLT-15, §8.6) is driven through the composition root in `sb-shell-tauri/tests/` with the `sim` feature: `sb-adapter-sim` behind `TrainerPort`, the file store in a temporary data directory, and `sb-ipc` DTOs — the same surface the webview consumes; no radio, no real trainer, no network, no sleep, no browser.
2. **The layers keep their dependency rules in tests.** R4 allows an internal dev-dependency only on `sb-testkit`; R1/R2 refuse an adapter edge wherever it appears. An adapter test may use its own crate and dependencies, never widen an inner crate's allowlist. The double that a use case sees is a `sb-testkit` type, never an adapter.
3. **A test-only dependency is a rules-table change.** `scripts/arch-rules.py`'s `TABLE` carries a per-crate `dev_external` set (empty today for every crate, including `sb-domain`); R4 fails the build on any dev-dependency not listed there. Adding one — e.g. `proptest` to the domain — requires an entry in the table in `scripts/arch-rules.py` **and** a row in the crate table of `docs/architecture/README.md` in the same commit, with the reason. The self-test (`--self-test`, 5/5) and the CI planted-violation step plant a dev-dependency in `sb-domain` to prove the gate bites.
4. **CI is the merge gate.** The `test` job runs `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`; a failing test blocks the merge and the release. The coverage floor is **≥ 80 % line coverage on `sb-domain`, `sb-ports` and `sb-app`**, reported by the coverage tool the `test` job pins; every adapter passes its port-contract suite in full. The architecture job keeps the gate, its self-test and the two planted violations.
5. **A feature without tests is not done.** A feature row is accepted only with the tests of its layer: a domain rule with a pure unit test, a use case with a `sb-testkit` test, an adapter with the shared contract suite, and the primary path with the three-tap e2e. A test that asserts nothing is a review defect and does not count toward the floor.

## Consequences

* Domain tests stay runnable on any machine with no radio, no webview, no runtime and no network — the same property that makes the domain pure makes its tests fast.
* The simulated source `sb-adapter-sim` is a real adapter behind `TrainerPort` (NFR-26), so the contract suite and the three-tap e2e exercise the same port every real adapter signs, and the simulator's fault modes (connect, drop, delay, malformed, permission loss) are reusable by both.
* The `sb-shell-tauri` table gains `sb-adapter-sim` as an optional dependency behind the `sim` feature in the same commit that adds the e2e test; R1/R3 require that table change.
* No test-only dependency exists in the domain today; the rule makes the first one an explicit, reviewed decision instead of a drive-by.
* The gate proves edges and tokens, not behaviour: a pure-but-wrong domain function is caught by the unit tests; a coverage drop or a missing test by the floor and review.

## References

NFR-64, NFR-26, NFR-56, NFR-02, NFR-12, NFR-31, PLT-15; `README.md` §2.8, §3; `scripts/arch-rules.py` (rule R4, `dev_external`); `.github/workflows/architecture.yml`; `sb-app/tests/slice.rs`.

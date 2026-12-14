# ADR-0002 — Hexagonal architecture, enforced in CI

**Status:** accepted (operator: *enforced, not documented and hoped for*) · **Recorded:** 2026-12-13

## Context

The operator's hard requirement is a hexagonal (ports and adapters) architecture whose boundary is a build failure. PLT-18 states the device-port half of this in requirement language; NFR-56 makes the boundary measurable and names the mechanism — *"a dependency-lint rule in CI that fails the build on a forbidden import edge (and a second run proving it fails on a deliberately planted import)"*.

## Decision

1. Five layers, dependencies only inwards: **domain (0) → ports (1) → application (2) → adapters and IPC (3) → shell (4)**. `sb-testkit` sits beside the application layer as a dev-only crate.
2. Each crate declares an **exact allowlist** of internal and third-party dependencies. An unlisted edge fails — a new dependency is a table change in the same commit, never a drive-by.
3. The rules are checked by `scripts/check-architecture.sh` over `cargo metadata --no-deps` plus a source-token scan, and run as the first CI job. The gate is itself covered by `--self-test` (four planted violations) and by a CI step that plants a real violation and fails the job if the gate passes.
4. A crate missing from the table fails the check (rule R7), so the architecture cannot grow a crate by accident.

## Consequences

* The domain cannot reach the world: no I/O, no clock, no runtime, no serde. That is not a style preference; it is what makes the domain testable without a device and without a runtime (see the W1 slice).
* Adapters become swappable by construction: `sb-adapter-ble`, a future bridge adapter and the fault simulator implement the same trait and pass the same contract suite.
* The gate is deliberately coarse where it must be: it proves *edges and tokens*, not behaviour. A legitimate but ugly port still needs review — `README.md` §3 says so plainly rather than overclaiming.

## References

PLT-18, NFR-56; `docs/requirements.md` §15 ("a radio or a protocol above its port"); `README.md` §2–§3; `scripts/arch-rules.py`.

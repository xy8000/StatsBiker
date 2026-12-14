# ADR-0003 — One port for every device

**Status:** accepted (operator, 2026-12-04; Q7 closed) · **Recorded:** 2026-12-13

## Context

PLT-18 requires that every device is reached through **one port and nothing else**, that all BLE and ANT+ code lives in adapters, and that no UI, chart, notice, workout-execution or analysis module may import a radio stack or a platform Bluetooth API — *"a boundary violation is a build failure, not a review note"*. Q7 is closed on the same decision. DEV-03 (ANT+) and DEV-12 (vendor services) are backlog adapters behind the same port; the laptop's BLE path is a bridge adapter behind it as well.

## Decision

1. `sb-ports::TrainerPort` is the only way to reach a device — trainer or sensor: discovery, per-device state (DEV-05), target writes, release, sample pulls, disconnect, and the link-quality readings the cluster scores (CLU-04). A sensor connects with `control == false`; control is a capability, not a second port. (Amended 2026-12-15: the original consequence proposed a separate sensor port; PLT-18 says one port, so the trait covers every device kind.)
2. Implementations live in `sb-adapter-*` and nowhere else. `sb-adapter-ble` is the direct BLE implementation; `NoRadio` is the same port in a build without a radio; `sb-adapter-sim` is the fault simulator (NFR-26). `sb-adapter-bridge` is a declared slot for a browser-hosted client (PLT-18); on the Linux-first Tauri path the core is in-process, so `sb-adapter-ble` is the laptop's device path.
3. The port speaks **domain types** (`Watt`, `DeviceId`, `DeviceState`), never a transport type. A characteristic UUID, a GATT error or a `CoreBluetooth` handle cannot cross the boundary, so no code above the port can depend on one.
4. Rule **R6** fails the build if any crate outside `sb-adapter-*` names `btleplug` or another radio library — as a normal dependency or a dev-dependency. `NFR-56`'s "0 forbidden imports anywhere outside the adapter directories" is that rule.

## Consequences

* Adding ANT+ (DEV-03) or a vendor path (DEV-12) is a new adapter crate; no screen, no use case and no chart changes. This is the *stated reason* the requirements keep those rows `could`.
* The port is the seam for the fault simulator, so NFR-26's injection happens at the same contract every real adapter signs.
* `sb-testkit` runs the identical port-contract suite against every adapter, including the simulator (NFR-56, NFR-64).

## References

PLT-18, NFR-56, Q7, DEV-01/DEV-03/DEV-05/DEV-12; `README.md` §2.2.

# ADR-0003 — One port for every device

**Status:** accepted (operator, 2026-12-04; Q7 closed) · **Recorded:** 2026-12-13

## Context

PLT-18 requires that every device is reached through **one port and nothing else**, that all BLE and ANT+ code lives in adapters, and that no UI, chart, notice, workout-execution or analysis module may import a radio stack or a platform Bluetooth API — *"a boundary violation is a build failure, not a review note"*. Q7 is closed on the same decision. DEV-03 (ANT+) and DEV-12 (vendor services) are backlog adapters behind the same port; the laptop's BLE path is a bridge adapter behind it as well.

## Decision

1. `sb-ports::TrainerPort` is the only way to reach a trainer: discovery, per-device state (DEV-05), target writes, release, sample pulls, disconnect.
2. Implementations live in `sb-adapter-*` and nowhere else. `sb-adapter-ble` is the direct BLE implementation; `NoRadio` is the same port in a build without a radio; the bridge and the fault simulator arrive as sibling adapters in W2.
3. The port speaks **domain types** (`Watt`, `DeviceId`, `DeviceState`), never a transport type. A characteristic UUID, a GATT error or a `CoreBluetooth` handle cannot cross the boundary, so no code above the port can depend on one.
4. Rule **R6** fails the build if any crate outside `sb-adapter-*` names `btleplug` or another radio library — as a normal dependency or a dev-dependency. `NFR-56`'s "0 forbidden imports anywhere outside the adapter directories" is that rule.

## Consequences

* Adding ANT+ (DEV-03) or a vendor path (DEV-12) is a new adapter crate; no screen, no use case and no chart changes. This is the *stated reason* the requirements keep those rows `could`.
* The port is the seam for the fault simulator, so NFR-26's injection happens at the same contract every real adapter signs.
* Sensors (DEV-02, heart rate and power) will need their own port beside `TrainerPort`; the rule that survives is "one port per device *kind*, all radio above none".

## References

PLT-18, NFR-56, Q7, DEV-01/DEV-03/DEV-05/DEV-12; `README.md` §2.2.

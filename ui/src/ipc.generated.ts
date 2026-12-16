// Generated file - do not edit by hand.
// Source: crates/sb-ipc/src/lib.rs (the DTOs derive ts_rs::TS).
// Regenerate: cargo run -p sb-ipc --example export_ts > ui/src/ipc.generated.ts
// Freshness:  cargo test -p sb-ipc --test ts_export (CI fails on diff)
// Do not add command wrappers here; hand-written wrappers live in ipc.ts.

export type SampleDto = { seq: number, tMs: number, powerW: number | null, cadenceRpm: number | null, heartRateBpm: number | null, };

export type RideStateDto = { rideId: string, elapsedMs: number, targetW: number | null, 
/**
 * §9.2 state name, lower-case, as the UI's status strip shows it.
 */
setpoint: string, paused: boolean, enforcing: boolean, samples: number, };

export type ErrorDto = { message: string, retryable: boolean, };

export type CapabilitiesDto = { ble: boolean, ant: boolean, platform: string, };

export type PairedDto = { deviceId: string, control: boolean, power: boolean, cadence: boolean, elapsedMs: number, };

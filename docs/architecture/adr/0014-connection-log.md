# ADR-0014 — The connection log is a projected ride record with JSON and plain-text exports

**Status:** accepted (implements BE-20; DEV-10, ERG-04) · **Recorded:** 2026-12-18

## Context

DEV-10 requires a per-ride connection log (connect, disconnect, error codes,
control timeouts) that is exportable as JSON and plain text; the text form must
be readable without tooling, and neither export can omit an entry the other
contains. ERG-04 requires every setpoint write, retry, fault decision and
notice transition to be written into that log with timestamps and error codes.
The ride record (BE-03), the setpoint attempt log (BE-09), the fault monitor's
events (BE-10), the notice transition log (BE-11), the DEV-05 device registry
(BE-15) and the DEV-07 reconnect attempts (BE-18) already record those events
in their own state machines. DEV-10 has no v0.1 screen surface: diagnostics
(PLT-10) is v0.4, so the export is a store/use-case call.

## Decision

1. **One typed entry, projected from the existing events.** `sb_domain::
   connection_log` defines `ConnectionLogEntry { at, event }` with
   `ConnectionLogEvent` covering `DeviceState`, `SetpointWrite`, `Fault`,
   `Notice` and `Reconnect`. Constructors (`from_setpoint_attempt`,
   `from_fault_event`, `from_notice_log_entry`, `from_reconnect_attempt`,
   `device`) copy the same rows the state machines hold — no second source of
   truth and no event minted at a call site.

2. **The use case projects once and writes through the ride record.**
   `SessionHost` keeps per-source cursors and projects each new event into its
   in-memory `connection_log` in ride-relative time, chronologically merged
   (`sync_connection_log_in_memory`); `persist_connection_log` appends the new
   rows through `RideLogPort::append_connection_entry`, one transaction per
   row, like an intervention. The ride's lifetime is the window: pre-ride
   pairing transitions are excluded, mid-ride connects, drops and reconnects
   are included. Device transitions carry an epoch timestamp; the projection
   converts it to ride-relative time with the clock delta at the immediate
   sync. `finish` projects the last events before finalising.

3. **Migration 8 adds the insert-only `ride_connection_log` table.** STRICT
   columns `ride_id`, `at_ms` (>= 0), `kind` (CHECK over the five kinds) and
   `fields` — the canonical tab-separated `key=value` payload of the entry's
   own `fields()` list — plus the by-ride index and the insert-only triggers
   of ADR-0004. `RideRecord` gains `connection_log`, read back in stored
   order; the finalise content hash covers it. The header `schema_version`
   stays 1 (additive, empty for older rides).

4. **One canonical line format drives storage, text and parity.** The module
   documents `<at_ms>\t<kind>\t<field>=<value>...` with a fixed field order
   per kind and `\\`, `\t`, `\n`, `\r` escaping inside values (spaces stay
   verbatim, so `cleared automatically` is readable). `ConnectionLogEntry::
   fields()` is the single field list; the store's `fields` column, the
   plain-text line and the JSON object's `fields` map all read it, so an
   export cannot drift from the record.

5. **Both exports live in `sb-adapter-export` and read one entry list.**
   `export_connection_log(ride, entries, ConnectionLogFormat::{Json,Text})`
   renders both formats from the same `&[ConnectionLogEntry]`: the text export
   is a comment header plus one canonical line per entry, the JSON export is
   `{"version":1,"ride":...,"entries":[{"atMs":..,"kind":..,"fields":{..}}]}`.
   No serde is needed (the adapter stays dependency-free); `parse_text` reads
   the text back for the parity tests. Entries are identified by their
   canonical `(atMs, kind, fields)` values, so set parity between the two
   exports is exact.

6. **The export is a store call on the shell service.** `Shell::
   export_connection_log(ride_id, "json"|"text")` reads the stored record
   through `RideLogPort::read_record` and calls the exporter; `Shell::
   connection_log()` exposes the in-memory projection for tests and later
   diagnostics. The shell may now depend on `sb-adapter-export` (layer 3 →
   layer 4 allowed; table updated). There is no UI entry point in v0.1 — plan
   §6 records that gap.

## Consequences

- A ride that touched a setpoint, a fault, a notice, a device state or a
  reconnect carries those rows in its record; a ride with none has an empty
  log and still exports a valid header / empty JSON array.
- Control timeouts appear as `fault=write_timeout` in the fault decision; the
  device's own refusal code is in the setpoint row (`code=2`, `permanent=true`).
- The simulator tests drive the whole shell: the stored log of a finished ride
  exported as JSON and text parses back to the same entries the in-memory log
  held, with exact set parity.

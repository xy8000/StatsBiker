# sb-adapter-export

Ride and diagnostic exports (DATA-05, DEV-10). Every ride export is derived from
the domain `ExportModel` of BE-31 and nothing reads an export back (ADR-0004).

## Ride export formats

Both writers consume one `sb_domain::ExportModel` — one resolved series per
metric, the recorded gaps, the source changes, the plan laps and the ride's own
snapshot — so timestamps and values cannot drift between them.

| Format | Entry point | Status | Shape |
|---|---|---|---|
| CSV | `to_csv(&ExportModel)` | implemented (BE-36) | Header `t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh`, one row per resolved export row (one row per timestamp any resolved series carries). An empty cell means the ride carried nothing for that metric at that timestamp; missing metrics are never written as `0`. |
| TCX | `to_tcx(&ExportModel)` | implemented (BE-36) | Garmin `TrainingCenterDatabase` v2 activity, `Sport="Biking"`. `<Id>` is the ride start; one `<Lap>` per plan block (`StartTime`, `TotalTimeSeconds`) with the trackpoints of its window; a free ride or plan-less legacy ride has **no `Lap` element** and carries its trackpoints in one `<Track>` under the activity (Q31 = a). A trackpoint has `Time` (UTC, equal to the CSV `t_ms` offset), optional `HeartRateBpm` and `Cadence`, and an `ActivityExtension/v2` `TPX` element with `Watts` (and `Speed` in m/s when the ride carried a speed reading). No `Position`; missing metrics are omitted. |
| FIT | `to_fit(&ExportModel)` | implemented (BE-37) | FIT Protocol 2.0 activity file written through the `rustyfit` encoder (BSD-3-Clause; `fit-encoder` 0.2 was evaluated and rejected because it cannot emit the standard session `threshold_power` field or developer fields on `event` messages). `file_id` activity with the ride start; one `record` per resolved export row (`timestamp` in UTC seconds, power W, cadence rpm, HR bpm, speed as `m/s × 1000` where the row carried it — missing metrics omitted); `session` with `threshold_power` = the ride's `effective_ftp_w`, the averages/maxima of the resolved series (omitted when absent) and `num_laps`; one `lap` per plan block with `target_power` (W) in a developer field, none for a free or plan-less ride (Q31 = a); timer start/stop events plus one `user_marker` event per stored gap (duration ms in `data`) and one `user_marker` event per source failover with developer fields `source_metric`, `source_old`, `source_new`, `source_time_ms`; session developer fields `base_ftp`, `start_scale`, `step_count`, `zone_model`; `activity` envelope. Declared under the StatsBiker developer application id. |

`export(&ExportModel, Format)` dispatches all three formats to bytes: CSV and
TCX as UTF-8 text (`to_csv`, `to_tcx`), FIT as the binary file (`to_fit`).

## Export file write (BE-38)

`write` is the Q32 = c export destination: `write_export(&ExportModel, Format, &Path)`
renders the model and writes the bytes synchronously and atomically to exactly
the path the athlete chose in the OS save dialog — a temp file
(`.<name>.sb-export-<pid>-<n>.tmp`) in the destination's own directory, flushed
and synced, then renamed over the target. A re-export replaces the file in one
rename; a failed write removes the temp file and returns the permanent
`PortError::ExportWrite`, so no temp or partial file is ever left behind and a
previous export at that path stays whole. `WrittenExport` reports the file's
name, its size in bytes and the full path written (`place`). The fixed
`<data-dir>/exports/` destination is gone.

The writers are pure functions: no I/O, no clock, no file access. CSV and TCX
are written by hand (no external XML or date crate; TCX timestamps from Unix
epoch milliseconds with the proleptic Gregorian calendar), and stored integer
readings are written verbatim (no resampling, no interpolation, no rounding of
power/cadence/heart rate). Speed is converted from the stored km/h to TCX's
metres per second with millimetre-per-second precision and to FIT's
`m/s × 1000` integer scale.

## FIT library lookup (BE-37)

- **`fit-encoder = "0.2"`** — 0.2.0, MIT OR Apache-2.0, no normal dependencies on
  std targets. Evaluated as the planned writer and **rejected**: it models the
  session message without the standard `threshold_power` field and has no raw
  field path into a session, and it cannot attach developer fields to `event`
  messages. The plan's fallback applies, so no `fit-encoder` dependency is
  pinned.
- **`rustyfit = "0.11"`** — 0.11.3, BSD-3-Clause, `no_std` encode + decode; the
  writer of this crate (Protocol 2.0, developer fields on session, lap and
  event messages) and the CRC-checking decoder in the tests.
- **`embedded-io = "0.7"`** — 0.7.1, MIT OR Apache-2.0; the `Write + Seek` sink
  trait the `rustyfit` encoder writes into (implemented locally by `VecSink`).
- **`fitparser = "0.12"`** — 0.12.0, MIT, **dev-dependency only**; the
  independent decoder of the round-trip tests (never linked into the product).

## FIT round-trip tests

`tests/ride_export_fit.rs` builds stored rides, derives the `ExportModel` and
decodes the written FIT bytes with `fitparser` 0.12 (an independent decoder,
dev-dependency only) plus `rustyfit`'s decoder with CRC validation on: sample
count, start time, duration, average power within 0.1 %, `threshold_power`,
lap target-power developer fields, gap events, failover developer fields, the
snapshot developer fields, the zero-lap rule for free/plan-less rides and the
no-fabricated-value rule for missing HR/cadence/speed.

## Connection-log exports

`connection_log` holds the DEV-10 JSON and plain-text exports of the one
`ConnectionLogEntry` list (`export_connection_log`, `parse_text`, BE-20).

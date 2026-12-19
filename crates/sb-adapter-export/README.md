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
| FIT | `export(&ExportModel, Format::Fit)` | `Unavailable` until BE-37 | Primary export, lands with BE-37. |

`export(&ExportModel, Format)` dispatches CSV and TCX; FIT answers
`PortError::Unavailable` until BE-37 replaces that arm.

The writers are pure functions: no I/O, no clock, no external XML or date
crate. TCX timestamps are formatted from Unix epoch milliseconds with the
proleptic Gregorian calendar, and stored integer readings are written verbatim
(no resampling, no interpolation, no rounding of power/cadence/heart rate).
Speed is converted from the stored km/h to TCX's metres per second with
millimetre-per-second precision.

## Connection-log exports

`connection_log` holds the DEV-10 JSON and plain-text exports of the one
`ConnectionLogEntry` list (`export_connection_log`, `parse_text`, BE-20).

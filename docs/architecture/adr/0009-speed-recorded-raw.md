# ADR-0009 — A speed reading is recorded raw and surfaced on no v0.1 surface

**Status:** accepted (decides the BE-13 follow-up t_99d13f80; implements DEV-02, DEV-04, DATA-01) · **Recorded:** 2026-12-18

## Context

DEV-02 requires cycling speed to be discovered and paired as a sensor
independent of the trainer, and DEV-04 assigns a connected device a **speed**
role beside control, power, cadence and heart rate. `Metric::Speed`,
`DeviceRole::Speed` and `SampleTick.speed_kmh` exist since BE-13: the BLE
cycling-speed-and-cadence link and the simulator's `SimSensorKind::SpeedCadence`
both deliver `SampleTick { source: SourceId(device, Metric::Speed), speed_kmh:
Some(kmh), .. }` through `TrainerPort::poll_sample`.

Above the port the reading had nowhere to go. `sb_domain::Sample` carried
power, cadence and heart rate only, so `SessionHost::pump` built a `Sample`
that could not hold the number; migration 2 admitted `metric = 'speed'` in
`ride_samples` but had no column for the value, so a speed tick would have
been appended as a row naming a metric and carrying no reading at all. The
summary, the ride graph and the IPC DTOs have no speed field either.

Two ways out were on the table: **add the field through the whole stack**
(domain `Sample` → store migration → summary → DTOs), or **declare speed not
recorded in v0.1** and drop `speed_kmh` at the use-case boundary — which would
also let the port field go again.

What the requirements actually say decides the split between "recorded" and
"shown":

| Requirement | What it asks for | Speed value? |
|---|---|---|
| DEV-02, DEV-04 | the **sensor** is paired and given a role; each metric is resolved from a priority and the resolved **source** is shown | the device, not a number |
| DATA-01 | **every sample the device sends**, at the device's own rate, appended to the durable log | **yes — the value is the sample** |
| DATA-11, DATA-12, DATA-14 | the native log is canonical, self-describing, complete enough for an external service; the app does not compute what it does not surface | stored, not derived into a readout |
| LIVE-01, LIVE-02, LIVE-10 | the live screen carries **ten fixed numbers** — power, heart rate and cadence current/interval average, plus the two remaining times — and the graph has **exactly two axes**, power and heart rate | no |
| DATA-04 | the ride detail draws the **power and heart-rate streams** | no |
| DATA-02 | the summary is start, end, duration, work, averages, zones, intervals, devices, gaps; the summary struct's averages are power, cadence and heart rate | no average speed, no distance |

Dropping `speed_kmh` would decide the wrong half. DATA-01 is a **must** and
does not distinguish metrics: a speed tick is a sample the device sent, and an
app that turns it into a row with `metric = 'speed'` and no value records that
a sample happened while losing what it said. It would also take back BE-13's
port contract and the `sensor_port_contract` entry that proves a DEV-02 speed
sensor delivers a reading.

Showing it is the half nothing asks for. Adding `speed_kmh` to the live
readout, the summary average or the graph would either invent a number the
operator never put in the requirements (LIVE-01 fixes the ten numbers on the
screen, DATA-02 the summary's fields) or add a DTO field no screen renders.

## Decision

1. **The reading is recorded in the ride record.** `sb_domain::Sample` gains
   `speed_kmh: Option<u16>` — whole km/h, exactly what `SampleTick` delivers;
   `SessionHost::pump` copies it; migration 4 adds the nullable
   `ride_samples.speed_kmh` column (CHECK 0..255) and the store round-trips
   it. `RideRecord`, the content hash and the CSV export of
   `sb-adapter-export` carry it too, because an export that reproduces "every
   stored sample without resampling" (DATA-05) may not drop a stored value.
2. **No v0.1 surface shows it.** No field is added to `SummaryDto`,
   `LiveReadoutDto`, the ride graph or `SampleDto`: LIVE-01's ten numbers,
   LIVE-02's two axes, LIVE-10's cadence rule, DATA-04's ride detail and
   DATA-02's summary field list name what each surface carries, and none of
   them names speed. `SampleDto` is the row the live view plots and documents
   the omission at its `From<&Sample>` projection.
3. **No derived speed figure.** No average speed, no distance and no
   speed-based zone: the app computes no derived metric a requirement does not
   name (DATA-06, DATA-14). An average would also need a rule for the samples
   that carry none, which no requirement defines.
4. **BE-16 resolves the speed source, not a speed value.** The `speed` role
   and its per-metric priority live where DEV-04 puts them — on the device
   registry and the resolved-source surface. When that arrives it reads the
   same `Metric::Speed` samples; it does not need a new field for this
   decision.
5. **When a screen is required to show speed, it enters the UI contract with
   that screen's requirement** — a `LiveReadoutDto` or `SampleDto` field then
   is not a v0.1 change and is not made here.

## Consequences

* The raw log is complete: a ride with a CSC sensor keeps its speed series,
  and v0.2's FIT/TCX export (DATA-05) can reproduce it without a schema
  change.
* Migration 4 is `ALTER TABLE ride_samples ADD COLUMN` — in place, no table
  rebuild, existing rows read back as NULL (they were recorded before a speed
  column existed), and the insert-only triggers of ADR-0004 stay on the table.
* The CSV header gains a `speed_kmh` column: `t_ms,power_w,cadence_rpm,
  heart_rate_bpm,speed_kmh`. It is an export of the canonical record, not a
  screen, so it follows DATA-05 rather than LIVE-01.
* Summary, live readout and their DTOs are unchanged; the summary remains
  recomputable from the raw log (DATA-06) and an average-speed figure could be
  added later without touching the store.

## References

DEV-02, DEV-04, DATA-01, DATA-02, DATA-04, DATA-05, DATA-06, DATA-11, DATA-12,
DATA-14, LIVE-01, LIVE-02, LIVE-10; ADR-0004, ADR-0007; `README.md` §2.3.

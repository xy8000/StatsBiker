# ADR-0008 — The full profile carries a watts axis beside % FTP

**Status:** accepted (implements §8.3, WKT-04) · **Recorded:** 2026-12-17

**Amended 2026-12-20 (operator revision of §8.3):** the full profile now draws
the watts axis **only** — the `% FTP` tick column beside it is removed
(*"die Wattzahl nur links. Die Prozentzahlen sind eigentlich egal."*), and the
100 % FTP tick (the athlete's `ftpW`) is highlighted on the watts axis. The
decision below stands: the watts axis is required and `WorkoutProfileDto.ftpW`
labels it. The zero-FTP edge case changes accordingly: a zero/non-finite
`ftpW` omits the y labels altogether, because there is no `% FTP` axis left to
fall back to.

## Context

§8.3's preview table says the **full profile** "Must show … power axis in W and
% FTP", and WKT-04 ("targets") is the requirement it serves. RC-01's
`WorkoutProfileDto` carries only `blocks` (`ProfileBlockDto` with
`heightPermille`, no watts) and `repeat`; it names no FTP. UI-08 therefore had
to draw the full profile's `% FTP` axis alone, and the gap was recorded as a
follow-up question: is a watts tick axis required, or does `% FTP` alone
satisfy WKT-04 and §8.3?

Two options were on the table: **(a)** declare `% FTP` sufficient and record the
deviation from §8.3, or **(b)** require the watts axis and extend the read
contract so the renderer can label it.

Option (a) was rejected. §8.3 is explicit — "power axis in W and % FTP" — and
no operator revision of that row exists; deciding `% FTP` alone satisfied it
would leave a must requirement unmet while shipping the screen that claims it.
The counter-cost of (b) is one integer per profile: WKT-16 fixes the athlete's
FTP as always present (entered by hand, **200 W default** when unset, flagged
as default), so no optional-value semantics are needed and the axis can always
be labelled.

## Decision

1. **A watts tick axis is required.** The full profile draws a W axis alongside
   the existing `% FTP` axis. The thumbnail is unchanged — no text, no axes
   (WKT-03, §8.3).
2. **The read contract gains one field:** `WorkoutProfileDto.ftpW: u16` — the
   athlete's **base FTP in watts that `heightPermille` was computed against**.
   It is the same name and type as `PreRideDto.ftpW`. `ProfileBlockDto` is not
   extended: per-block `targetW` is rejected because it duplicates the single
   conversion `heightPermille` already encodes, would drift from the drawn
   height on rounding for absolute targets, and cannot express a ramp whose
   height is the mean of its two endpoints.
3. **The core owns the value.** `sb-ipc::profile_dto(plan, template, ftp)`
   already receives the FTP as a `Watt`; it stamps `ftp_w: ftp.value()`. It is
   the only profile builder — `workout_summary_dto`, `planned_entry_dto`,
   `library_dto` and `pre_ride_dto` all go through it — so every producer
   inherits the field in one change. The FTP itself is resolved by the use case
   / shell from the athlete settings (BE-01), including the WKT-16 200 W
   default; the UI resolves nothing.
4. **The renderer only labels.** In `full` mode it converts the same tick
   heights it already draws on the `% FTP` axis into `W` labels by the linear
   relation `round(permille × ftpW / 1000)`. It performs no per-block target
   arithmetic.

## Edge cases

* **No FTP set / missing athlete profile.** WKT-16 resolves the athlete FTP to
  the **200 W default** before the profile is built, so `ftpW` is `200` and
  never absent. The "is default" state stays where it already is
  (`HomeDto.ftpIsDefault`, `PreRideDto.ftpIsDefault`); `WorkoutProfileDto` adds
  no flag and the watts axis is drawn like any other.
* **FTP change.** Profile DTOs are rebuilt from the settings on the next read;
  `ftpW` is the FTP in force at that read. `% FTP` targets keep their height
  and the W labels change; absolute-watt targets are re-converted to per-mille
  against the new FTP by `target_permille`, so drawn height and W labels stay
  consistent. A mid-ride scale step or FTP edit does not rescale the preview
  profile (§8.9, WKT-19): `ftpW` is the base FTP the heights were computed
  against, never `effectiveFtpW`.
* **Zero FTP.** A zero cannot reach a profile through the resolved path (the
  200 W default); `target_permille` already returns 0 for a zero FTP. If a zero
  ever arrives defensively, the renderer omits the W tick labels and keeps the
  `% FTP` axis — it never draws a `0 W` axis.
* **Range.** `u16` watts, the same width as `PreRideDto.ftpW`.

## Consequences

* `sb-ipc` adds `ftp_w` to `WorkoutProfileDto` in `profile_dto`; the generated
  TS (`ui/src/ipc.generated.ts`) is regenerated and the profile goldens gain
  `"ftpW"`. No signature changes.
* UI-08's `full` mode gains the W tick labels beside the `% FTP` labels; the
  thumbnail stays text-free. The zone-word extension of `ProfileBlockDto`
  (ANA-11, BE-02) is independent and unaffected.
* Every preview consumer (library rows, planned entries, pre-ride check) gets
  the field automatically, with no second builder to keep in sync.

## Amendment (issue #324) — ramp endpoints in the contract

Decision 2 rejected a per-block `targetW` and noted that `ProfileBlockDto`
"cannot express a ramp whose height is the mean of its two endpoints". Issue
#324 showed the cost on screen: every starter's warm-up ramp was drawn as a
flat step at its mean, and the live plan and the ride screen's current-block
text repeated the mean. The contract therefore carries the endpoints while
`heightPermille` / `targetW` stay the mean:

* `ProfileBlockDto.fromPermille` / `toPermille: u32` — the target's endpoints
  against `ftpW` in per-mille (steady: `from == to == height`), filled by
  `sb-ipc::profile_dto` from `TargetSpec::permille_range_of`.
* `OverviewBlockDto.fromPermille`, `toPermille`, `fromW`, `toW` — the same
  endpoints for the live plan; the watts resolve against the ride's own
  `FtpScale` (`resolve_spec`, the same call as the runtime's
  `momentary_target`), never against the rounded `effectiveFtpW`, so the
  plan fill and the ride screen show the exact target the trainer receives.
* The zone word, `heightPermille`, `targetW` (and `SummaryIntervalDto.target_w`
  and `Plan::total_work_kj`) keep their mean semantics: one block stays one
  zone, one strip bar, one progress segment, one work estimate.
* The renderer still does no domain arithmetic: it draws a ramp as a slope
  between the two DTO heights and prints the DTO endpoints as text. The
  dashed target line stays removed (operator decision 2026-12-19); the plan
  shape is the zone fill's top edge.

## References

§8.3, §8.9; WKT-03, WKT-04, WKT-16, WKT-19; RC-01; ADR-0006.

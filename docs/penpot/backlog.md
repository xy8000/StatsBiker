# Backlog — review findings, deferred by the operator

Each item is a decision already taken about **what** should change; none is drawn yet.
When one is built, move it out of this file into the matrix row it closes.

## 1. `DSN-06 · No rides match — phone`: controls not one family
The buttons and the filter row on the empty history state are still not one family — same defect
class as `L12 History` before its 24/16 band fix. Measure the header action, the filter chips and
the `Clear filters` button; one height, one type size, one baseline.

## 2. Schema version is an internal detail — the athlete must not see or control it
Operator: *"Das soll der Nutzer nicht steuern oder sehen können. Er weiß ja noch nicht mal was ein
Schema ist."*

- Remove every schema/version control and every version label from the product surfaces.
- The app migrates to the newest schema itself and that is the end of it.
- The **only** place a version may appear is the failure path: an import whose file needs a newer
  schema shows one dialog line — `Update the app to open this file` — and nothing else.
- Check every other screen for the same leak: `DSN-08 · Data & privacy` has an entire section about
  versions — reduce it to the failure line above; the incompatible-peer dialog (`DSN-13`) keeps its
  message, since refusing a peer is a real state, but it must not print schema numbers.

## 3. `DSN-08 · Data & privacy`: the version section collapses
Covered by item 2 — the section goes, the failure line stays. Report what remains on the screen
afterwards; if it leaves a hole, the neighbouring rows close it.

## 4. ~~`Outbound telemetry` — delete the whole block~~ — **done 2026-12-12**
~~Operator: *"Das kannst du komplett streichen. Ist ja nur eine lokale app."* Remove the row, its
switch and any copy that implies outbound traffic. `PLT-11` stays `shown` through the remaining
statement (no third-party call by default) — or becomes `n/a` if nothing visual is left; decide from
what the screen still shows.~~
Built: the `Telemetry` row and its switch are gone from `DSN-08 · Data & privacy` on both clients,
and the two telemetry strings are gone from `09 Settings` and `DSN-09 · Diagnostics — laptop`.
`PLT-11` stays **`shown`** on the surviving `No third-party call happens by default.` line
(coverage matrix §28).

**Standing decision, same minute — Diagnostics stays.** *"Nur Telemetry muss weg"* is about outbound
telemetry only. `DSN-09 · Diagnostics` (phone, laptop) and `DSN-09 · Connection log` (phone, laptop)
are **not** deleted; the only thing that had already gone is the `Open diagnostics` entry on the
empty state. Do not re-open either decision.

## 5. Diagnostics export: one action, one format
`Export to .json` / `.txt` becomes **`Export`**. There will not be two formats — it will most likely
be a ZIP. No format picker, no extension in the label.

## Consequences to check while building
- `NFR`/requirement rows that name schema versions or telemetry switches.
- The `SYNC-10` Garmin import failure state (item 2's dialog line belongs there).
- `PLT-11` evidence in the coverage matrix after the telemetry block is gone.

# Backlog — review findings, deferred by the operator

Each item is a decision already taken about **what** should change; none is drawn yet.
When one is built, move it out of this file into the matrix row it closes.

## 1. ~~`DSN-06 · No rides match — phone`: controls not one family~~ — **done 2026-12-12**
~~The buttons and the filter row on the empty history state are still not one family — same defect
class as `L12 History` before its 24/16 band fix. Measure the header action, the filter chips and
the `Clear filters` button; one height, one type size, one baseline.~~
Built: chip `124 × 24` / 11-400 → `124 × 40` / 13-600 ink +10 (one baseline with the segmented),
header action moved to `332, 20` with the gear slot hidden, `Clear filters` `358 × 18 → 358 × 40`.
Swept to nine more copies on four frames plus the master (§29C).

## 2. ~~Schema version is an internal detail — the athlete must not see or control it~~ — **done 2026-12-12**
~~Operator: *"Das soll der Nutzer nicht steuern oder sehen können. Er weiß ja noch nicht mal was ein
Schema ist."*~~ Built: 28 blocks named `schema`/`version`, 0 left. `DSN-08` lost its `Schema` row and
its whole `MIGRATION & ROLLBACK` block on both clients, `DSN-09` its `Schema` row and the word in the
subtitle, `09 Settings` reads `Version 0.1.0`, the restore failure keeps one line —
`Update the app to open this file` — and `DSN-13` refuses without numbers (`Cannot join — data
format`). `PLT-09` went to `n/a` (no surface). List in §29A.

## 3. ~~`DSN-08 · Data & privacy`: the version section collapses~~ — **done with item 2**
~~Covered by item 2 — the section goes, the failure line stays. Report what remains on the screen
afterwards; if it leaves a hole, the neighbouring rows close it.~~ Built: the neighbouring rows close
the hole (left column −56, `Back up now` `42 136 → 41 816`, `about` `42 220 → 41 900`); the laptop
frame keeps 384 px empty below `41 916` and nothing was invented to fill it (§29A).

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

## 5. ~~Diagnostics export: one action, one format~~ — **done 2026-12-12**
~~`Export to .json` / `.txt` becomes **`Export`**. There will not be two formats — it will most likely
be a ZIP. No format picker, no extension in the label.~~ Built: one `Export` on `DSN-09 · Diagnostics`
and `DSN-09 · Connection log`, phone and laptop; the `.txt` button, the two-format note and the
format clause in `preview-foot` are gone (§29B).

## Consequences to check while building
- `NFR`/requirement rows that name schema versions or telemetry switches.
- The `SYNC-10` Garmin import failure state (item 2's dialog line belongs there).
- `PLT-11` evidence in the coverage matrix after the telemetry block is gone.
## 6. Eight operator findings on existing frames — **done 2026-12-12**
Remove the `requested 60:00 · built 60:00` caption on `03`; move `Planned duration` into the
stepper value column on `L02`; `DSN-04` `+` back to `default` (bound is 99/1); `DSN-12` inline
errors → dialog, library cleared; `DSN-07` 401 sentence in plain language; `DSN-10` header→`MEMBERS`
to the 60 px band rhythm; `DSN-03 · Setpoint` notice bar uncut (rail 48 → 56); `DSN-04 · Target in
SIM` window control out of the notice band. Boxes, old → new strings and the per-frame counts:
`fixes-2026-12-12-eight.md`.

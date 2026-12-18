# ADR-0018 — The planned list: local entries, today-first preselect, unavailable entries stay listed

**Status:** accepted (implements BE-24; WKT-20, §8.6, §8.10, PLT-15) · **Recorded:** 2026-12-18

## Context

WKT-20 asks for one scheduling surface — a planned workouts list that starts
with today — and makes that list the source of PLT-15's pre-selected workout:
the **first entry dated today**; when none is dated today, the **last workout
ridden**; when neither exists, the **first template in the library** (§8.6,
§8.10). Intervals.icu sync is v0.4, so BE-24 is the local half: planned entries
in the SQLite store of BE-01, the today-forward list, the preselect rule and
the last-ridden value.

The open points were: where the two stored values live (the planned entries
and the last workout ridden), where "today" is decided, what happens on screen
to an entry whose template file was deleted after it was planned, and where the
preselect rule lives so the home read and the chooser cannot disagree.

## Decision

1. **Planned entries and last-ridden are typed rows of the client database**
   (migration 11, `0011_planned_entries.sql`, Q20/ADR-0007):
   `planned_entries (id, workout_id, planned_on)` and a one-row
   `last_ridden (id = 1, workout_id)`. The template itself stays an ordinary
   file of `<data-dir>/workouts/` (ADR-0017), so an entry names it by id and
   `planned_on` is a local calendar date (`YYYY-MM-DD`, shape-checked in SQL
   and validated as a real date on read — `2026-02-30` is a loud corrupt-row
   error). The list is a schedule the athlete edits, not an append-only ride
   record: no insert-only triggers.

2. **One layer-1 port owns the planned list's stored state.**
   `PlannedEntryPort` (`sb-ports/src/planned.rs`): `add_planned_entry`,
   `planned_entries_from(from)` (every entry dated `from` or later, ordered by
   date ascending with the row id as the stable order inside one date),
   `last_ridden` and `set_last_ridden`. `PlannedEntry` is a domain `WorkoutId`
   plus a domain `CalendarDate`; the SQLite adapter is `sb-adapter-store`, the
   test double and its contract are `sb-testkit::InMemoryPlanned`.

3. **"Today" is read at the shell edge, never inside the domain or the use
   case.** `CalendarDate` is a pure domain value with strict `YYYY-MM-DD`
   parsing and chronological ordering. The shell's `local_date(epoch_ms)`
   converts the injected clock's wall-clock instant to the **local** calendar
   date via `chrono` (the one new dependency of the layer-4 shell, declared in
   the architecture table) — a planned date is the day the athlete is in, not
   a UTC day — and passes it to the use cases, which keeps tests deterministic
   under `ManualClock`.

4. **The list and the preselect rule live in `sb-app/src/planned.rs`.**
   `planned_from(port, library, from)` returns `PlannedRow { workout_id, date,
   available }` ordered by date; an entry whose template is missing from the
   library is **kept in the list** with `available: false` — never dropped.
   `preselect_workout(port, library, today)` applies §8.6/§8.10 in one place:
   today's first **available** entry, else the last workout ridden while its
   template is still in the library, else the first template of the library.
   An unavailable entry is skipped by steps 1 and 2 because the pre-selected
   row is the one tap 2 confirms; it stays listed and `choose` refuses it. An
   entry dated later than today is listed but never pre-selected.

5. **The last workout ridden is written at ride start.** `Shell::go` writes the
   started workout id through `record_last_ridden` right after the header and
   before the first ride tick, beside the mode-memory write of WKT-17. A free
   ride has no workout id and writes nothing.

6. **The wire keeps the entry listed as unavailable.** `PlannedEntryDto` gains
   `available: bool`; an unavailable entry carries its workout id as the name,
   zero duration and blocks and an empty profile, and the home screen renders
   it as an inert tile (`Unavailable`) — not choosable, not hidden.
   `HomeDto.plannedToday` is filled from the today-forward list (today's
   entries, in list order), and both `home_state` and `workout_library`
   recompute the pre-selection before answering.

## Consequences

- A deleted template file leaves the planned row visible and inert instead of
  silently removing the session from the day; re-creating the file (same id)
  makes the row choosable again.
- `chrono` is part of the shell's dependency set and of `scripts/arch-rules.py`
  / this README's crate table as a third-party dependency of layer 4 only; the
  domain, ports and use cases remain clock- and timezone-free.
- Intervals.icu sync (v0.4) will add rows through the same port; the remote
  dedupe and the source switch belong to that card.

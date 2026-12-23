# ADR-0017 — The library is the folder: JSON v1 template files, counted failures, seeded starters

**Status:** accepted (implements BE-23; WKT-01, WKT-02, WKT-13, WKT-24; Q21 = a, Q22 = a) · **Recorded:** 2026-12-18

## Context

WKT-01 makes **a configured folder** the library: every valid template file in
it appears without an import step, and removing a file removes it from the
library without touching ride history. "Configured folder" means **the folder
the app configures**: v0.1 fixes it to `<data-dir>/workouts/` and an
athlete-facing setting to point the library at another folder is deferred to a
later version (2026-12-18, BE-23 follow-up amending WKT-01/Q21 — see Decision
1 and Consequences). WKT-02 asks for a native format
(ordered segments, repeat groups, target power absolute or `% FTP`, target
cadence, labels) and — since 2026-12-16 — a **`version` field in every file**:
a file without one, or with a version the app does not know, fails validation
like any other invalid file. WKT-13 counts files that fail validation and shows
the **count only** (`Could not load 4 files` over `4 of 8 templates`) without a
per-file reason and without hiding the rest of the library. WKT-24 requires the
five starter sessions of §8.12 as ordinary native templates, not special-cased
built-ins.

The operator answered the two open questions on 2026-12-16: **Q21 = a** (JSON
v1, one template per file in `<data-dir>/workouts/`, `deny_unknown_fields`, the
§8.2 model, parsing and validation in a layer-3 adapter behind a library-source
port so `sb-domain` and `sb-app` stay serde-free) and **Q22 = a** (the five
starters are seeded into the folder on first run as ordinary files; deleting
one removes it from the library, `Restore starter workouts` is WKT-25 in v0.4).
BE-23 implements them.

The open points were: where the file's identity comes from, how the starter
seed runs "once" without turning the starters into built-ins, where the
validator lives so no §8.2 rule is restated in a second place, and how the
counts reach the WKT-13 dialog.

## Decision

1. **The folder is the library and the file name is the identity.**
   `<data-dir>/workouts/*.json` — every file whose name ends in `.json`
   (case-insensitive) is one template; other files and subdirectories are
   ignored. The file's **stem is the `WorkoutId`**
   (`starter-sweet-spot-3x20.json` → `starter-sweet-spot-3x20`), so the id
   survives an edit of the display name and matches the ids the built-in
   starter set already uses. Dropping a file in adds the template; deleting it
   removes the template and never touches the store (WKT-01). v0.1 fixes the
   folder to `<data-dir>/workouts/`; "configured folder" means the folder the
   app configures, and an athlete-facing setting to point the library at
   another folder is **deferred to a later version** — no v0.1 card defines
   one, so no settings column is added, no port takes a path, and `wire()`
   passes only the data directory. The deferral is recorded in WKT-01, Q21 and
   the Consequences below.

2. **The native format is JSON v1 with a required `version` and
   `deny_unknown_fields` at every level.** One object per file:
   `version` (must be `1`), `name`, `sport` (`bike` — the only sport v0.1
   knows), `segments`, and the optional `description`, `starter`,
   `slot_minutes`. A segment is `type` (`warmup` | `work` | `recovery` |
   `steady` | `cooldown`), `duration_s` (whole seconds), `target` and optional
   `label`, `cadence_rpm`; a repeat group is `repeat`, `block`, optional
   `label`, `between`. A target is `{ "kind": "power", "value": "90%" | 200 }`
   or `{ "kind": "ramp", "from": …, "to": … }`, where a JSON number is absolute
   watts and a `"NN%"` string is a percentage of FTP. A missing or unknown
   `version` is refused and counted — a newer format is never guessed at
   (WKT-02). The schema is documented on `sb_adapter_store::templates` and in
   the README.

3. **Parsing is the adapter's, validity is the domain's, counting is the
   adapter's.** `sb-adapter-store` owns the file shape (serde DTOs, private to
   the adapter) and builds a `WorkoutTemplate` through
   `WorkoutTemplate::new`, which runs the domain's `validate`. No §8.2 rule is
   restated in the adapter; the domain gained only what §8.2 names and the
   model lacked — the **target-cadence band 20…=200 rpm**
   (`CADENCE_MIN_RPM`/`CADENCE_MAX_RPM`, `DomainError::CadenceOutOfRange`).
   A file that fails to parse or validate increments `LibraryLoad.failed`; the
   reason (`TemplateFileError`) stays inside the adapter, because WKT-13 shows
   the count only.

4. **One layer-3 port, one adapter.** `sb-ports` gains
   `LibrarySourcePort::load() -> Result<LibraryLoad, PortError>` where
   `LibraryLoad { templates, failed }`; `sb-adapter-store` implements it with
   `TemplateFolder` and is the **only** crate that gains `serde` and
   `serde_json` (`TABLE` in `scripts/arch-rules.py` and the README crate table
   change in the same commit, Q14 = b). `WorkoutLibrary::load(&dyn
   LibrarySourcePort)` in `sb-app` becomes the production constructor and keeps
   `loaded_count()` / `failed_count()`; `WorkoutLibrary::new` (in memory) and
   `WorkoutLibrary::starter()` stay for tests and report `failed = 0`.
   `sb-testkit` gains `InMemoryLibrary` so the use case is testable with no
   folder.

5. **Loaded order is deterministic: starters by time slot, then own files by
   name.** Loaded templates are sorted by `(not starter, slot_minutes, file
   name)`, so a fresh library lists the five starters by slot — 30; 60 twice,
   the 60 group ordered by file name (Norwegian 4 × 4 before Over-Under
   3 × 12); 90; 120 — and `preselect_default()` still yields the
   30-minute starter that the three-tap path and `tests/three_tap.rs` expect;
   the athlete's own files follow in file-name order.

6. **The starter seeds are ordinary files, written once per starter identity.**
   The five sessions of §8.12 are embedded in `sb-adapter-store` as native
   files (`STARTER_SEEDS`) and written into the folder for every starter whose
   identity (the seed's file stem) is not yet recorded in the store's ledger
   `library_seed_starters` (migration 27, #335; amended 2026-12-24) — a fresh
   store gets all five, a store seeded before a starter was added gets exactly
   that starter once on the next open, and the migration backfills the four
   pre-#285 identities when the migration-10 `library_seed` row is present.
   A file that already exists is never overwritten (`create_new`), and the
   identity is recorded even then: deleting a seeded file keeps it deleted on
   the next open (WKT-01, WKT-25 is v0.4), while a fresh store gets the five
   again. `library_seed` stays as the legacy "was seeded" marker (the
   format-1 export's `library_seed` section). A test pins the loaded seeds to
   `sb_domain::starter_templates()` field for field, so the embedded files
   and the built-in reference set cannot drift. `wire()` loads the library
   from the folder at app start; the library is not hot-reloaded while the
   app runs.

7. **The counts travel in the DTO.** `WorkoutLibraryDto` carries
   `loadedCount` and `failedCount` (`library_dto` reads them off the library),
   so the WKT-13 dialog has its `N of M templates` from the contract and no
   dev-only property; `loadedCount + failedCount` is the number of template
   files the library attempted to read. `ui/src/ipc.generated.ts` is
   regenerated and the fixture library carries both counts.

8. **No network in the load path.** The load is one `read_dir`, one
   `read_to_string` per `.json` file and one `serde_json` parse. The adapter's
   dependency allowlist is `{rusqlite, serde, serde_json}` and the gate bans
   `reqwest` in it, so the property is structural.

## Consequences

- `sb-adapter-store` gains `serde`/`serde_json`; the gate and the README table
  carry the two new edges. `sb-domain`, `sb-ports` and `sb-app` stay
  serde-free.
- Migration 10 adds one table with no data column (`library_seed`, presence of
  the row is the marker); migration 27 adds the per-starter identity ledger
  `library_seed_starters` (one row per seeded seed stem, backfilled with the
  four pre-#285 identities for a store carrying the migration-10 marker), so a
  later-added starter is written once on upgrade and a deleted starter stays
  deleted (#335); the store tests' `user_version` assertions move to 27.
- A library is read once at `wire()`; a file added while the app runs appears
  on the next start. There is no file watcher in v0.1 and no import step.
- §8.2's `ftp_ref` was dropped by the follow-up decision of 2026-12-18
  (operator: option 2): it is removed from the §8.2 model, the file schema and
  the domain template, so a file carrying `ftp_ref_w` fails like any other
  unknown field (`deny_unknown_fields`) and `% FTP` resolves against the
  athlete's effective FTP only (WKT-16, WKT-19).
- **The workouts-folder setting is deferred, not implied.** WKT-01's
  "configured folder" and Q21's answer were amended on 2026-12-18 to mean the
  folder the app configures, fixed to `<data-dir>/workouts/` for v0.1. A
  setting that lets the athlete point the library at another folder needs its
  own card: a stored path setting (a migration plus `AthleteSettings` /
  `SettingsPatch` / `SettingsPort`), a documented rule for a missing
  non-default folder (never created silently), starter-seed semantics for a
  second folder, and a settings surface to change it. Until then an athlete
  cannot relocate the library, and that gap is recorded rather than worked
  around.
- `starter: bool` and `slot_minutes` are fields of the file, not of a
  hard-coded list: a starter is an ordinary template whose row groups under its
  slot, and an athlete's file can be copied, edited or deleted like any other.

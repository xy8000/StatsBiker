# Moving the capabilities and features into OpenProject

`work-packages.csv` in this folder is a complete, generated extract of the
requirements document: **9 capabilities and 160 feature rows** (150 capability-table
rows — 140 active, 10 withdrawn — plus the ten design features), one row each,
ready for OpenProject's work-package CSV import.

It is generated from `docs/requirements.md` — when the document changes, the CSV
is regenerated, never hand-edited.

## There is no connection to an OpenProject instance in this environment

Nothing has been created anywhere. This folder holds the **data and the mapping**,
so the import is a mechanical step once the instance exists. Two ways to finish:

1. **You import it yourself** — OpenProject → *Project settings → Work packages →
   Import*, upload the CSV, map the columns once, done.
2. **I push it over the API** — needs the instance URL and an API token with write
   access to the target project. Then the same 169 rows are created through
   `/api/v3/work_packages`, and the parent links are set in a second pass.

## Column mapping

| CSV column | OpenProject field | Notes |
|---|---|---|
| `Type` | Type | `Capability` for the eight, `Feature` for the rest. **Both type names must exist** in the instance, or be mapped to what it calls them (e.g. `Phase`/`Task`). |
| `ID` | — (custom field, optional) | Kept as its own column so the external ID survives; it is also the Subject prefix, so nothing is lost if the field is not created. |
| `Subject` | Subject | Always `ID — short title`. Never renamed without keeping the ID. |
| `Parent` | Parent | The capability ID. Import capabilities **first**, or the parent lookup fails. |
| `Description` | Description | Markdown, with the full feature text as it stands in the requirements document. |
| `Priority` | Priority | `must → High`, `should → Normal`, `could → Low`, `withdrawn → Low`. The document states priority per **feature**; a capability row carries `Normal`, the instance default, because a container's urgency is the sum of its features and the document makes no claim at that level. A design feature takes the document's own rule: `High` while its surface sits on the v0.1/v0.2 critical path, `Normal` otherwise, which is read off the version it is versioned in. Receiving instance must have these three priorities (the defaults do). |
| `Status` | Status | `New`, or `Rejected` for the ten withdrawn features — the ID is kept so nothing is silently reused. A capability carries `Closed` when its row in the §3 capability map is marked `(closed)` — `CAP-05` today, closed 2026-12-07 — and `New` otherwise: the map marker is the document's own statement that the capability is retired, so the mirror follows the document instead of asserting a status for the container. |
| `Milestone` | Version / Milestone | `v1` for must, `v1.x` for should and could, `–` for withdrawn. A design feature carries the version it is versioned in (`v0.1 — Ride`, `v0.2 — History & Export`, …), because the document versions it with the implementation features it unblocks. **`Backlog` is not one of these values:** the column carries a version, not a decision, so a backlog row (`DEV-03`, `DEV-12`, `TV-10`) is written `v1.x` here and marked `**Backlog (<date>):**` in its own text instead — the `Backlog` version exists in OpenProject only, and the marker is what makes the deferral visible in the mirror. A **capability** row carries `–` too, but for the opposite reason to a withdrawal: the document versions features, not containers — CAP-08 holds both `must` and `should` rows, CAP-09 lands in `v0.6` — so no single release is asserted for a capability, and the tracker holds none (a capability row is a container, its children carry the releases). |
| `Labels` | Labels | `cap-0N` plus the priority, so a capability's children can be filtered in one click; a design feature is labelled `cap-0N, design`. |
| `References` | — (custom field, optional) | NFR and section references (`NFR-27`, `§8.11`, `DATA-13`). A design feature lists the features it gates — the `blocks` relation of §4 — in the same column. Where a custom field is not wanted, they are already inside the description. |

## What deliberately does **not** move

- **NFRs (60 of them) and open questions.** They are cross-cutting, not work
  packages: an NFR belongs to no single capability, and a question is not work.
  They stay in `docs/requirements.md` §6 and §11, and features reference them in
  the `References` column. Importing 60 NFRs as work packages would create a
  backlog nobody can close.
- **The verification detail.** §5 and each NFR's test column stay in the document;
  the work package describes what must be true, the document keeps how it is
  proven.
- **Closed decisions.** They are recorded in §11 and the changelog; they are not
  tasks.

## Two things to check before the import

1. **Type and status names.** OpenProject rejects unknown types and statuses
   rather than creating them. `Capability` almost certainly does not exist yet —
   either create it in *Administration → Work package types* or map the column to
   an existing type.
2. **Markdown in descriptions.** OpenProject renders Markdown in descriptions by
   default (`Setting → System settings → Markdown`); the feature text uses
   `**bold**`, `code` and em dashes, which render correctly when that setting is
   on.

If the import happens, the CSV stays in the repo as the snapshot of what was
imported, with the commit hash of the document it was generated from.

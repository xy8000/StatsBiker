# Moving the capabilities and features into OpenProject

`work-packages.csv` in this folder is a complete, generated extract of the
requirements document: **9 capabilities and 164 feature rows** (154 capability-table
rows — 143 active, 11 withdrawn — plus the ten design features), one row each.

It is generated from `docs/requirements.md` — when the document changes, the CSV
is regenerated with `python3 scripts/export-openproject.py`, never hand-edited. It
is a **mirror**: it restates the scope the document defines and the tracker holds.
It is the source of neither, and it is not an upload file (see below).

## The instance, and what it holds

The project exists and is populated. It is **project 135 (`statsbiker`)** on the
operator's own OpenProject instance, reached from this container **over the LAN
address only**: the service name is kept as the `Host` header the reverse proxy
routes on, and every call pins that name to `192.168.0.251` with `--resolve`. The
public DDNS path is a hairpin from inside the container — it answers once and then
times out for minutes — so it is never used for a read or a write. The service name
itself lives in the operator's host configuration and is deliberately not written
into this repository; what a reader of this file needs is the rule, not the name.

```bash
H=$OP_HOST                         # the Host header the proxy routes on
ip=192.168.0.251                   # the LAN address every call is pinned to
# API token from the operator's 0600 token file into a 0600 netrc — never on argv
(umask 077; printf 'machine %s\n login apikey\n password %s\n' "$H" \
   "$(cat "$OP_TOKEN_FILE")" > /tmp/op.netrc)
C="curl -4 -k -s --max-time 5 --resolve $H:443:$ip --netrc-file /tmp/op.netrc"
$C "https://$H/api/v3/statuses"     # ~35 ms on every call
shred -u /tmp/op.netrc
```

Read on **2026-12-13T21:44:16+01:00**, listed with the all-status filter from the
audit rule below:

| work packages | `New` | `Rejected` | `Closed` |
|---|---|---|---|
| **400** | 381 | 18 | 1 |

By type: **9 `Capability`**, **161 `Feature`**, **225 `User story`**, **4 `Milestone`**
(M1–M4) and 1 `Task`. The hierarchy is **Capability → Feature → User story**; the nine
capabilities are #302–#309 plus #789 (CAP-01 … CAP-09) and their direct children run
18, 19, 30, 17, **0**, 19, 26, 24, 11 in that order — CAP-05 has none because it is
closed (#306, status `Closed`).

These numbers are a snapshot: statuses move as the board is worked. Any count quoted
from this file is worth nothing without the date it was read, and the audit rule below
makes that date part of the report.

## How the rows got there — the API, not a CSV import

The CSV was never the upload. The project was filled through the REST API
(`POST /api/v3/projects/135/work_packages`), and the result says so:

- every one of the 386 feature and story rows carries a **`[CAP-0N] ` subject prefix**
  (`[CAP-03] WKT-28 — …`) that the CSV's `Subject` column never has — the CSV writes
  the bare `ID — title` and keeps the parent in its own column;
- **225 of the 400 rows are user stories**, and the CSV holds no stories at all.

What a create needs on this instance: `_links.type` (`Capability` 140, `Feature` 136
and `User story` 138 are all enabled for project 135), `_links.status` (`New` is 133
and the default), `_links.priority` (`Low` 139, `Normal` 140, the default, `High` 141),
the parent as `_links.parent`, and `description` as `{"raw": "…"}` — a bare string
answers `201` and stores an **empty** body. `Capability` is not flagged `isMilestone`,
which is what lets it be a parent at all. Every later `PATCH` carries the row's own
`lockVersion`; a stale one answers `409` and nothing is written.

Consequence for the reader: importing this CSV through *Project settings → Work
packages → Import* would create a second, flat set of rows — there is no
de-duplication. The CSV is what an audit **diffs against** the tracker; it is not an
input to it.

## Withdrawal convention

A feature is withdrawn when **both** halves hold:

1. its status is `Rejected`, and
2. its subject carries the withdrawal marker — normally `Withdrawn <date>: <reason>`,
   e.g. `[CAP-03] WKT-28 — Withdrawn 2026-12-12: the planned duration is not adjustable`.

That is what `scripts/export-openproject.py` generates — `withdrawn → Status: Rejected,
Priority: Low, Milestone: –`, with the marker kept in the subject — and what
`docs/requirements.md` §3 means by "counts exclude the eleven withdrawn rows": the rows
stay because a feature ID is never reused, they are only counted out of the active set.

Both halves are needed because either alone lies: a `New` row carrying a marker reads
as live scope, and a `Rejected` row without one reads as a decision with no reason.
Four `Rejected` rows need care when auditing, as read on the date above: **#565
`DATA-08 S1`** carries no marker at all — its parent feature holds the withdrawal — and
three carry the **date-less** marker form: `Withdrawn — superseded by CLU-10` on **#336
`LIVE-09`**, `Withdrawn: …` on the two PLT-04 stories **#638 / #642**. So a check that
only asks for the word `Withdrawn` reports one row (#565), while a strict
`Withdrawn <date>:` check reports those three as well.

## Priority and version on stories — and on `Rejected` rows

The document states priority **per feature**, so a story has no priority claim of its own: it
carries its feature's priority and version, with the MoSCoW mapping above applied at the
feature. That inheritance is defined **across a live edge only**, because on a `Rejected` row
the two fields mean something else:

- `Low` on a `Rejected` feature is the **withdrawal encoding** (`withdrawn → Low`), not a rank.
  The document's own tables give a withdrawn row no MoSCoW cell at all, so nothing may read that
  `Low` as "least urgent" and no story below it is lowered to agree with it.
- A rejected story **keeps the priority it carried when it was cut**. Read 2026-12-13T21:49+01:00
  the project holds nine story rows under a `Rejected` feature: eight are `Rejected` themselves,
  and seven of those carry exactly their feature's pre-withdrawal priority — PLT-04 `must` → High
  (#638, #642), LIVE-07 `should` → Normal (#639, #641), PLT-24 `must` → High (#780), WKT-28
  `must` → High (#782, #783); the eighth, **#565 `DATA-08 S1`**, was created already rejected and
  carries `Low`. Points follow the same line: the rejected rows keep the cut scope's points
  (#638 3, #639 3, #641 2, #642 3, #780 5, #565 5), while #782/#783 carry none because they were
  created already rejected — an incomplete record, not a zero estimate.
- **A live story under a `Rejected` feature is an exception that carries its reason on the row.**
  #781 `PLT-24 S2` stays `New`, High, v0.4 under the withdrawn PLT-24 because PLT-24's own row
  keeps the rule the story delivers ("Devices stay listed by category with their state and name,
  which the check keeps"); its `## Decision 2026-12-13` says so, and its priority is not inherited
  from the `Low` below it for the reason above.

**Audit consequence.** The invariant *"every story's priority and version equal its feature's"* is
checked over live edges: `version` everywhere, `priority` only where the feature is not `Rejected`.
On the 2026-12-13 read, every story whose feature is live agrees on **both** fields — 0 mismatched
priorities and 0 mismatched versions — and the only story rows that differ from their feature's
priority are those nine, all of them under a `Rejected` feature.

## Audit rule: list with an all-status filter

On this instance both `Rejected` (status 146) and `Closed` (144) carry
`isClosed: true`, and a project listing **without** a status filter omits closed rows:

```
GET /api/v3/projects/135/work_packages?pageSize=500
  → 381 rows, and `total` says 381 too — every one of them New
```

So a bare listing sees 381 of 400 and reports the smaller number as the project's
size: the closed 19 are not merely off the page, they are outside `total`. That is what
makes the mistake so convincing — the listing looks complete and self-consistent.
Every audit must list with the wildcard status filter:

```bash
$C --get "https://$H/api/v3/projects/135/work_packages" \
   --data-urlencode 'pageSize=500' \
   --data-urlencode 'filters=[{"status":{"operator":"*","values":[""]}}]'
```

and report the result as **"400 rows = N `New` + M `Rejected` + K `Closed`"** together
with the date it was read. Those five numbers — total, the three status counts, the
date — are the header of an audit; a count without them is not comparable with the next
one.

This has already cost one false bug report: a filterless listing showed 390 of the
then-398 rows, and "six features have no row" (t_60937203) was wrong — all six existed
and were `Rejected`.

Two further traps in the same audit:

- **Read one page of 500, do not paginate.** `offset` is a *page number*, not an item
  offset, so an `offset` computed from "rows already seen" re-reads page 1 forever and
  reports a plausible subset. Compare `len(elements)` with `total` and say both.
- **A CSV `Milestone` cell is a document release label, not the instance's version
  name.** The column carries `v1`, `v1.x` and the design-feature versions; the
  instance's versions are named `v0.1 — Ride` … `v0.6 — TV client`, plus `Backlog`.
  The two have never been reconciled in this file, so that column is not diffed
  literally against the tracker.

## Column mapping

| CSV column | OpenProject field | Notes |
|---|---|---|
| `Type` | Type | `Capability` for the nine (the eight active ones plus the closed CAP-05), `Feature` for the rest. **Both type names must exist** in the instance, or be mapped to what it calls them (e.g. `Phase`/`Task`). |
| `ID` | — (custom field, optional) | Kept as its own column so the external ID survives; it is also the Subject prefix, so nothing is lost if the field is not created. |
| `Subject` | Subject | Always `ID — short title`. Never renamed without keeping the ID. The tracker prefixes `[CAP-0N] `; the CSV does not. |
| `Parent` | Parent | The capability ID. A parent lookup fails unless the capability row exists first. |
| `Description` | Description | Markdown, with the full feature text as it stands in the requirements document. |
| `Priority` | Priority | `must → High`, `should → Normal`, `could → Low`, `withdrawn → Low`. The document states priority per **feature**; a capability row carries `Normal`, the instance default, because a container's urgency is the sum of its features and the document makes no claim at that level. A design feature takes the document's own rule: `High` while its surface sits on the v0.1/v0.2 critical path, `Normal` otherwise, which is read off the version it is versioned in. A **story** carries its feature's priority, and on a `Rejected` row the field is not a rank — see *Priority and version on stories — and on `Rejected` rows* above. Receiving instance must have these three priorities (the defaults do). |
| `Status` | Status | `New`, or `Rejected` for the eleven withdrawn features — the ID is kept so nothing is silently reused, and the subject carries the `Withdrawn …` marker (see the convention above). A design feature is `Specified` once the operator approved it: its block carries a bold approval sentence that names the design id and the transition (`**DSN-10 approved 2026-12-29 on the operator's directive („DSN-10 freigeben“). Status New → Specified. …**`), and `New` otherwise. The exporter derives that cell from the sentence, not from the word "approved" — an approval of one section (DSN-09's PLT-25 Error reports note) leaves the design feature `New`. A capability carries `Closed` when its row in the §3 capability map is marked `(closed)` — `CAP-05` today, closed 2026-12-07 — and `New` otherwise: the map marker is the document's own statement that the capability is retired, so the mirror follows the document instead of asserting a status for the container. The exporter derives that cell from the marker rather than hard-coding a value, so the CSV and the tracker agree on CAP-05: a retired capability's status **is** mirrored, not waived as a container field. |
| `Milestone` | Version / Milestone | `v1` for must, `v1.x` for should and could, `–` for withdrawn. A design feature carries the version it is versioned in (`v0.1 — Ride`, `v0.2 — History & Export`, …), because the document versions it with the implementation features it unblocks. **`Backlog` is not one of these values:** the column carries a version, not a decision, so a backlog row (`DEV-03`, `DEV-12`, `TV-10`) is written `v1.x` here and marked `**Backlog (<date>):**` in its own text instead — the `Backlog` version exists in OpenProject only, and the marker is what makes the deferral visible in the mirror. A **capability** row carries `–` too, but for the opposite reason to a withdrawal: the document versions features, not containers — CAP-08 holds both `must` and `should` rows, CAP-09 lands in `v0.6` — so no single release is asserted for a capability, and the tracker holds none (a capability row is a container, its children carry the releases). |
| `Labels` | Labels | `cap-0N` plus the priority, so a capability's children can be filtered in one click; a design feature is labelled `cap-0N, design`. |
| `References` | — (custom field, optional) | NFR and section references (`NFR-27`, `§8.11`, `DATA-13`). A design feature lists the features it gates — the `blocks` relation of §4 — in the same column. Where a custom field is not wanted, they are already inside the description. |

## What deliberately does **not** move

- **The 64 NFRs (`NFR-01` … `NFR-64`) and the open questions.** They are
  cross-cutting, not work packages: an NFR belongs to no single capability, and a
  question is not work. They stay in `docs/requirements.md` §6 and §11, and features
  reference them in the `References` column. Importing 64 NFRs as work packages would
  create a backlog nobody can close.
- **The verification detail.** §5 and each NFR's test column stay in the document;
  the work package describes what must be true, the document keeps how it is
  proven.
- **Closed decisions.** They are recorded in §11 and the changelog; they are not
  tasks.

## What the instance must offer

1. **Types** `Capability`, `Feature`, `User story` — and `Milestone` for the four
   checkpoints. All four must be *enabled for the project*, not merely present on the
   instance, and `Capability` must not be flagged as a milestone type or every create
   with a parent fails with `Parent cannot be a milestone.`
2. **Statuses** `New`, `Specified`, `Rejected`, `Closed` must exist in the project. On this instance
   `Rejected` (146) and `Closed` (144) carry `isClosed: true`, which is the whole reason
   for the audit filter above; `Specified` is 135.
3. **Priorities** `Low`, `Normal`, `High` (the defaults).
4. **Markdown rendering** for descriptions (`Setting → System settings → Markdown`);
   the feature text uses `**bold**`, `code` and em dashes.

## The CSV stays as the snapshot

The CSV stays in the repo as the snapshot of the document it was generated from and
as the artefact an audit diffs against; the commit that changes it is the commit that
changed the document. It is never the tracker's source of truth — a disagreement
between the two is resolved by reading `docs/requirements.md`, and the tracker records
the status it actually holds.

## Status follows the board

Feature status is no longer a constant `New`: `scripts/sync_openproject_progress.py`
derives it from the execution board and writes it to the tracker. For every feature in
version `v0.1 — Ride`, its cards come from the §4 coverage table in
`docs/planning/v0.1-implementation-plan.md` (`main` counts as done; the `UI-xx … UI-xx`
ranges and "every screen card" are read as the UI cards the plan names) and the Hermes
board database `/opt/data/kanban/boards/statsbiker/kanban.db` says which of those cards
are `done`: a feature whose cards are all done is set to `Closed`, one with an open card
stays `New`, and `Rejected`/`Closed` rows are never touched — only the status field is
patched, never subject, description, parent, version or priority. A v0.1 feature with no
row in §4 (the `DSN` design features and the hand-titled design-system umbrella) stays
`New` and is printed in the run's report. The operator or the agent runs the script after
a card that completes a feature is merged (and at the latest before a release
checkpoint): `python3 scripts/sync_openproject_progress.py` is a dry-run that prints the
counts and the rows it would move, `--apply` writes them under an exclusive lock so only
one writer runs at a time, and a second `--apply` changes nothing. The CSV's `Status`
column is not part of this and is never hand-edited — it is generated from
`docs/requirements.md` by `scripts/export-openproject.py`.

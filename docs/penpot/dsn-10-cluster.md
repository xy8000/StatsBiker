# DSN-10 — cluster states

Started 2026-12-10 from WP 810 (`[CAP-08] DSN-10 — Design: cluster states (quorum, lease,
read-only, failover)`). First half delivered: the surface that carries cluster state and its
three tables. The ride-side states (read-only mirror, `Take over`, failover) are the next unit.

## Decisions the WP asked for

1. **Cluster state lives on one laptop screen and in the ride's own top bar — not a strip and
   not a sheet.** A strip cannot hold four facts per member (role, owner, controller, state) at
   1440 without truncating the names, and a sheet hides the very table you compare across
   members. The screen is reached from Settings; the ride adds nothing (CLU-12, NFR-27: no
   layout change from a notice). The role word the WP asks for ("how a member that is also the
   Main shows its own role without adding chrome") belongs to the ride's existing top bar, which
   already has a name slot and an action slot — that is the next frame, not new chrome.
2. **One row geometry for members, leases and replication.** The three tables are the same
   thing — five facts about one entity in a fixed grid — so they share `cmp / cluster-row-wide`
   and differ only in the section caption that names the columns. Three near-identical masters
   would drift apart on the first correction; one master keeps the columns aligned down the page
   so a name in MEMBERS sits directly above the same device in REPLICATION.
3. **A role never rests on hue.** Every row carries the dot, the role word (`Main`, `Mirrored`,
   `joining`, `lost`) and a state word (`writes`, `read-only`, `snapshot 68 %`, `re-claim`).
   The dot is the scan aid, not the message.
4. **Quorum wording follows CLU-06 literally.** `Quorum 2 of 3`, with the majority stated as
   `floor(3/2)+1 = 2`, and the joining tablet explicitly not counted until its snapshot lands —
   otherwise a reader could believe a third live member is already voting.
5. **A lost peripheral is a row state, not only a notice.** `lost` + `re-claim` in the lease
   table says what can be done where the operator is looking; the reserved-rail notice
   (CLU-12) still announces the same event — that notice lives on the ride frames, next unit.
6. **Replication is a table, not a bar.** Per device: last successful convergence, the number of
   changes still to send, and the state word. A progress bar would hide the pending count that
   CLU-23 asks for.

## Master added

| master | size | children | used by |
|---|---|---|---|
| `cmp / cluster-row-wide` | 1152×56 | rule, dot, name, role, owns, controls, fence, state | 3 member rows, 3 lease rows, 3 replication rows on `DSN-10 · Cluster — laptop` |

Declared on the page, made a component, then moved onto `COMPONENTS` at (−1416, 1200). Note for
the next build: a master's children keep the offsets they were given while the master still sat
at its temporary page position — move the master first, then position the children, or every
instance clips them.

## Frame

| frame | size | position | what it shows |
|---|---|---|---|
| `DSN-10 · Cluster — laptop` | 1440×900 | 0, 47 600 | MEMBERS (3), QUORUM (`Quorum 2 of 3` + the majority rule), LEASES (trainer, HR strap, power meter `lost`), REPLICATION (Main current, Mirror sending 2, tablet joining 68 %) |

`cmp / screen-header` with title `Cluster` and subtitle hidden, `cmp / nav-rail` with the active
marker moved to Settings by per-instance `active-bar` visibility. Band C9 starts at y 47 600;
the TV band stays at 45 600 and needed no move. Page holds 74 root boards, 0 overlaps, the frame
exports clean.

## Open items (reported, not silently changed)

- **The ride-side states are not drawn yet**: the read-only mirror with `controlled by <device>`,
  its disabled control affordances, `Take over` and its confirmation, the failover frame (role
  change notice, new Main, replication catching up) and the phone twin of this table.
- **No entry point yet.** `09 Settings` and `L07 Settings` need a `Cluster` row into this screen;
  it belongs in the same pass as the mirror frames.
- **The rail's active row is an instance override.** The master still ships `active-bar` on
  History; every screen that is not History moves it per instance. A `cmp / nav-rail` variant per
  section would be the fix, and is not in this master.
- **`cmp / chip-status` is sized by its text** (120 for three characters). `Quorum 2 of 3` fits;
  `Quorum 2 of 3 · restored` would clip, so the restoration wording belongs in the notice.
- **No bottom bar on the laptop cluster screen** — by design: cluster state is read-only here and
  has no action of its own; `Take over` is a ride action, not a cluster-table action.

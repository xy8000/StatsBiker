# Cluster-Session — open questions (Q62–Q67)

**Status:** **Q62, Q63, Q64, Q66 and Q67 answered** (2026-12-29 — the `Answer (2026-12-29):` line under
each question); **Q65 is still open** (`Status: open`; the operator: "Too big of a question") and it
blocks CS-10 and CS-13. Nothing here is answered by the plan.
**Answers:** answer by number in chat — e.g. `Q62 = a, Q63 = a`. The answer is recorded under the
question as an `Answer (<date>): …` line; the recommendation stays as the evidence.
**Companion:** [`cluster-session-plan.md`](cluster-session-plan.md) (spec, contract, cards CS-01…CS-18).
**Numbering:** continues at **Q62** — Q61 is the last number in the repo
([`cluster-sync-questions.md`](cluster-sync-questions.md)). Q15–Q23 (`docs/requirements.md` §11) and
Q60 are still open and are **re-surfaced at the bottom** — not renumbered, not answered here. Q58 is
answered **(a)** (2026-12-29, the cluster-link decisions of 2026-12-29) and Q61 is answered (2026-12-29);
both stay in the re-surfaced section as a record.
**What this file is not:** a plan, a card list or code; no Kanban card is filed by this file. Each
question has a `Blocks:` line; no card decides one of these questions itself.

**Not asked again (one line each):**

- **Session identity** — `session_id` is a 32-hex value created when the session forms; `ride_id` is
  created at Start and is the same on every member (CLU-08). A session exists before the ride because
  CLU-19 shows presence before Start. Plan §4.8.
- **How a session comes into being** — automatically on an `Accepted` trust channel between two paired
  devices; no `cluster_start_session` command (plan §4.8).
- **The command count** — one new command (`cluster_take_over`), registry 8 → 9 (plan §4.6).
- **Migration number** — not fixed here: `0037` is taken on `main` (`0037_ride_discard.sql`, 2026-12-29),
  so the CS-03 card re-checks the next free number on `main` and in open PRs before pushing. The tables
  are device-local and go into full-store-export §9.2 in the same commit, format stays 3 (plan §4.5).
- **Frame size and chunking** — `SessMsg` chunks of 1900 raw bytes (hex) under the 4 KiB frame limit;
  `SESSION_MAX_MESSAGE_BYTES = 1 MiB`; same arithmetic as `REP_CHUNK_RAW_BYTES` (plan §4.2).
- **The internal weight** — never a DTO field, never a screen node; `reach` is not in the DTO either
  (NFR-55 by construction, plan §4.6).
- **Whether the 4 KiB frame limit and the ride lane survive** — yes; the session lane never blocks the
  ride lane (PLT-05, plan §4.3).

---

### Q62. Which maintained CRDT library carries the replicated session state (§13.2 / PLT-20)?

**Status: answered.**

**Answer (2026-12-29):** **(a)** — operator: "I follow your recommendation". `loro = "1.21"` carries the
replicated session state; no MSRV move.

CLU-08 says the replicated session state is carried "by the maintained CRDT/state-synchronisation
implementation named in §13 (PLT-20)". §13.2 names Automerge, Loro, `yrs` and Yjs, with their licences
and releases read 2026-12-04. The workspace MSRV is 1.88; `automerge` 0.13.0 on crates.io declares
Rust **1.90**. `loro` is at 1.21.4 (MIT), `yrs` at 0.28.2 (MIT).

**Options**

- **(a) `loro` 1.21** — MIT, pure Rust, synchronous (no runtime needed inside the CRDT), the most active
  of the Rust candidates (§13.2); the snapshot for a late joiner is `export(ExportMode::Snapshot)`,
  which is exactly CLU-09's atomic snapshot. Cost: `loro-internal`, `loro-kv-store`, `delta`, `ctor`,
  `xxhash-rust` enter `Cargo.lock`.
- **(b) `yrs` 0.28** — MIT, the Rust port of Yjs, same family of guarantees, fewer crates pulled; less
  active, and the snapshot/encode API is the Yjs binary format documented in terms of Yjs types.
- **(c) `automerge` 0.13** — MIT, the most common name in the field; its crate now requires Rust 1.90,
  so choosing it means raising the workspace MSRV from 1.88 (and the `rust-version` line every crate
  inherits) — a change of its own.

**Trade-offs.** (a) is the closest fit to CLU-09's snapshot and needs no MSRV move, at the cost of a
larger dependency subtree; (b) is the leaner alternative but the project has fewer recent releases;
(c) is the best-known name but buys a toolchain bump for no requirement. All three are MIT.

**Recommendation:** **(a)** `loro = "1.21"`, pinned in `Cargo.lock` with its licence next to the
dependency.

**Blocks:** CS-01 (the pin), CS-09 (the session-state card).

---

### Q63. May the Raft library (`openraft`, async) run inside `sb-cluster` — and is the async ban lifted for that crate?

**Status: answered.**

**Answer (2026-12-29):** **(a)** — operator: "I follow your recommendation". `openraft` 0.10 + `tokio`
inside `sb-cluster` behind the `session` feature; the async ban is lifted for `sb-cluster` only;
`sb-ports` / `sb-app` / `sb-ipc` stay synchronous.

PLT-20 / §13.1 require a maintained Raft implementation; the only Rust row is `openraft` 0.10.2
(MIT OR Apache-2.0, MSRV 1.88). `openraft` is async (`futures-util`); it is runtime-agnostic
(`openraft-rt`) and its runtime adapter `openraft-rt-tokio` plus `tokio` would be ours. Today
`scripts/arch-rules.py` bans `tokio`, `async` and `futures` in `sb-cluster`; the `sim` graph is
runtime-free because `--features sim` never enables `sb-cluster`. ADR-0005 §2 already permits an
adapter to own an executor privately.

**Options**

- **(a) `openraft` + `tokio` inside `sb-cluster`, behind a `session` feature** (the plan §4.4): the ban
  is lifted for that one crate (externals gain `openraft`, `loro`, `tokio`, `futures-util`; the README
  crate table and the async sentence change in the same commit); the session frames ride the existing
  trust connection without a crate boundary; the `sim` graph stays runtime-free.
- **(b) a new layer-3 crate `sb-cluster-session`** that owns `openraft`, `loro` and the runtime, with
  `sb-cluster` staying synchronous: cleaner per-crate role, but the session needs the write side of the
  existing TLS connection, so a new port (frame sink) has to be cut between the two crates, plus a
  workspace member, an arch-rules row and a README row — more boundary, more code.
- **(c) stop and take it back to §13** — no session slice until the requirement names a synchronous
  option, or the operator accepts a second executor crate.

**Trade-offs.** (a) is the smallest honest change and matches what ADR-0005 already allows inside an
adapter; the cost is that `sb-cluster` becomes the second crate that names `tokio`. (b) keeps the LAN
adapter exactly as it is today but pays for a boundary the session does not need. (c) is honest and
stalls the whole cluster session.

**Recommendation:** **(a)** — lift the ban for `sb-cluster` only, behind the `session` feature, and
keep `sb-ports` / `sb-app` / `sb-ipc` synchronous.

**Blocks:** CS-01 (the dependency gate), and with it every Rust session card CS-04…CS-11.

---

### Q64. Does a member that restarts mid-session rejoin the same session by itself?

**Status: answered.**

**Answer (2026-12-29):** **(a)** — operator: "Yes". A member that restarts mid-session rejoins the same
session automatically; guard: a session whose state is `finished` is never rejoined.

CLU-09 defines the late joiner's snapshot and TV-08 says a TV rejoins the same session after the Main
restarts, but nothing says what a **phone or laptop** does when its own app restarts (crash, OS kill, an
update). Today nothing identifies "the session I was in" after a restart.

**Options**

- **(a) Rejoin automatically** — `cluster_session_meta` keeps `session_id`; on start the member reads it,
  rejoins the same session as `joining` and takes a snapshot; one ride, no second session, no user
  action.
- **(b) Explicit `Rejoin session`** — the cluster screen offers the old session (name, members, state)
  and the athlete taps once; no silent rejoin into a session whose ride the athlete may have finished
  on another device.
- **(c) The restart ends this device's participation** — the athlete presses Start again on a new
  session; simplest, but the ride on this device would need a new ride id or a resumed ride.

**Trade-offs.** (a) is the behaviour the requirement's late-joiner clause already implies and needs one
table; the risk is a phone that was forgotten in a pocket rejoining a session the athlete ended
elsewhere (the session's `finished` state covers it: a finished session is not rejoined). (b) is more
predictable but adds a prompt and a state. (c) loses the cluster guarantee for a restart.

**Recommendation:** **(a)**, with one guard: a session whose state is `finished` is never rejoined.

**Blocks:** CS-03 (`cluster_session_meta` and its columns), CS-05 (the join path), CS-09 (snapshot on
rejoin).

---

### Q65. What does `Take over` grant — and who decides it?

**Status: open.** *(asked again 2026-12-29 — operator: "Too big of a question"; no option picked, still
open, and it blocks CS-10 and CS-13.)*

CLU-10: "offers one `Take over` action that requests an explicit handover of session authority (PLT-03,
≤ 2 s)". PLT-03: "an explicit handover makes the previous holder read-only within 2 s". DSN-10's
confirmation dialog asks `Take over control?` and names who loses control. What is not fixed is who
grants it.

**Options**

- **(a) The quorum grants it** — the requester asks the quorum for a new session fence; the quorum
  grants it; the incumbent is `Mirrored` within 200 ms and the handover is done (≤ 2 s). No consent
  step on the incumbent.
- **(b) The incumbent consents** — the request goes to the Main, which may accept or refuse; a busy or
  unreachable Main makes `Take over` fail.
- **(c) `Take over` takes the controller lease only**, not the Main role — the athlete gains the trainer
  with a new fenced lease while the Main keeps the session clock and the plan.

**Trade-offs.** (a) is one rule, matches PLT-03's "explicit handover" and the DSN-10 dialog (which
already tells the athlete who loses control), and cannot be blocked by the device that is the problem
(the phone in the athlete's hand against a Main on the sofa). (b) fails exactly when it is needed.
(c) splits authority from control in a way the requirement does not describe — CLU-07 allows a
non-owner controller, but PLT-03 speaks of the trainer lease, not of the role.

**Recommendation:** **(a)**.

**Blocks:** CS-10 (`Take over` runtime), CS-13 (the dialog's wording).

---

### Q66. Does "devices synchronised" mean only the live-linked peripherals (CLU-15), or also the remembered device list?

**Status: answered.**

**Answer (2026-12-29):** **(b)** — operator wording, verbatim: "Q66: Yes" (read as: yes, the remembered
device list is shown on every member too, not only the live-linked peripherals). The remembered device
list is published as a read-only `KNOWN` section on every member (names, roles, priority; no control, no
score); `remembered_devices` stays device-local in the store replication (the cluster-link decisions of
2026-12-29 keep it local) — the read-only `KNOWN` section rides the session state.

The operator asked for the devices to be synchronised and shown on all devices ("Ich will die devices
synchronisieren"). CLU-15 publishes **only** peripherals a member currently holds a live link to, and
the sync plan's cut 4 keeps `remembered_devices`, `source_priority`, `trainer_gear_watts` and
`last_ridden` device-local. So a phone shows the laptop's trainer only while the laptop is connected to
it — not the trainer the laptop has forgotten and paired before.

**Options**

- **(a) Live-linked peripherals only, as CLU-15/CLU-18 are written** — the inventory is the mesh's
  present state; the remembered list stays local. A disconnected peripheral is absent, not greyed.
- **(b) Also publish the remembered device list** as a read-only `KNOWN` section on every member (names,
  roles, priority — no control, no score), next to the live inventory.
- **(c) Publish remembered devices as inventory rows marked `not connected`** — one table, but an
  inventory row that is not physically held contradicts CLU-15 ("exists only while some member
  physically holds it") and the inventory's own rule that a stale row must not linger.

**Trade-offs.** (a) is the requirement as written and the smallest slice; (b) is additive and useful
("what does the laptop know that I could pair here?") but is a new section, a new replicated list and a
second meaning for the word "devices" on screen; (c) blurs the inventory and would make `lost` and
`not connected` the same row.

**Recommendation:** **(a)** for this slice; (b) can be a later additive card if the operator wants the
remembered list visible on every member.

**Blocks:** CS-08 (what the inventory publishes), CS-12 (the cluster screen's LEASES section).

---

### Q67. If the slice runs long, where is the split point?

**Status: answered.**

**Answer (2026-12-29):** **(a)** — operator: "I follow your recommendation". Split at the stop point:
v0.1.28 ships the session core and the surfaces (orders 1–14); failover, owner-loss/claim and the NFR
trial loops land in v0.1.29.

The plan has 18 cards and a stop point after order 14 (the session core and both surfaces, i.e. the
operator's A-on-laptop / B-on-phone scenario). Phase 4 (failover, owner loss, the trial loops) follows
the stop point. v0.1.28 is the target; v0.1.27 is the next release.

**Options**

- **(a) Split at the stop point** — v0.1.28 ships the session core and the surfaces (the scenario works,
  including `Take over` and mirrored actions); failover, owner-loss/claim and the NFR measurement cards
  land in v0.1.29.
- **(b) No split** — the v0.1.28 release card waits until all 18 cards are merged; the stop point is a
  review, not a release gate.
- **(c) Cut features instead of a release** — drop the remote `Take over` from v0.1.28 (Q65 would be
  moot) and keep the rest of the slice in one release.

**Trade-offs.** (a) gets the operator's feature out and keeps every requirement row open where the
requirement says it must be (CLU-11 is a `should`, and no `must` row of CAP-08 is in this slice —
CLU-20…CLU-22 are done); the cost is a v0.1.28 whose failover is not yet delivered. (b) is one
complete release but holds the feature for the longest tail. (c) cuts the one action the requirement
names in CLU-10 and leaves a Mirrored device with no way back.

**Recommendation:** **(a)** — the stop-point review decides; if the review is happy, keep (b).

**Blocks:** CS-18 (the v0.1.28 release card), the orchestrator's chaining of CS-15…CS-17.

---

## Still open in the repo — re-surfaced, not answered here

These are open in `docs/requirements.md` §11 or in `cluster-sync-questions.md` (Q58 and Q61 are answered
there — 2026-12-29 — and are kept below as the record). The plan is written against the stated
assumption; nothing here re-decides them. Each `Blocks:` line names the card that would change if the
answer differs.

### Q15 — May a device with the best connection but no screen be Main? (`docs/requirements.md` §11, **OPEN**)

Plan assumption: **(a) as the requirement encodes it** — any member may be Main, including one owning
nothing; the role badge and the strip name the Main. No code path for "Main must have a screen".
**Blocks:** CS-07 (eligibility needs no screen criterion), CS-12 (member row shows the role only).

### Q16 — May the operator force Main manually? (§11, **OPEN**)

Plan assumption: **no override in this slice** — PLT-03's explicit handover (`Take over`, Q65) is the
only manual path. If the answer is (a), a second command (`cluster_make_main` + a visible `auto`
restore) is a new card, not an edit of CS-03.
**Blocks:** nothing in this slice; a later command card.

### Q17 — How is pairing and trust established on an untrusted LAN? (§11, **OPEN**)

Plan assumption: **unchanged** — CLU-02 is built (code + pinning + 120 s + five attempts) and this
slice adds no pairing step. A pending pairing request appears as a notice kind (CLU-12).
**Blocks:** nothing in this slice.

### Q18 — May the Mirrored device pause? (§11, **OPEN**)

Plan assumption: **CLU-10 as written** — Mirrored is read-only apart from `Take over`. The proposal
path carries a forwarded action already, so option (b) `Pause · controller only` is a small addition
(a command variant + one enabled control) rather than a redesign.
**Blocks:** CS-13 (one control enabled on a Mirrored device), CS-03 if the DTO needs a `canForwardPause`
flag.

### Q19 — Does a Mirrored device keep the session alive when Main drops? (§11, **OPEN**)

Plan assumption: **(a) as written** — the survivor records, does not control, re-elects when quorum
allows; at N = 2 nothing is granted.
**Blocks:** CS-15 (the N = 2 Main-lost path).

### Q20 — What happens when the owner device sleeps or backgrounds the app? (§11, **OPEN**)

Plan assumption: **(a) for the inventory** — a peripheral leaves the inventory when the owner's app is
suspended and returns on foreground; **plus the existing Android foreground service** during an active
ride (`RideRecordingService`, PLT-22) so a locked phone mid-ride keeps its links. A `suspended` row
state and a background-BLE capability row (PLT-12) are not added unless the answer is (b).
**Blocks:** CS-08 (row state `suspended`), CS-07 (background-BLE capability in the report).

### Q21 — May the mesh use a peripheral over a lossy link, with a visible quality warning? (§11, **OPEN**)

Plan assumption: **(b) without a floor and without a dismissible warning** — the peripheral is
published, the stream and the lease row carry the proxied label and the provenance is recorded; a
score-1 link stays usable (Q23). If (a) is chosen, the publication gate moves into CS-08.
**Blocks:** CS-11 (the proxied label / the provenance), CS-07 (a floor).

### Q22 — May a TV-class device be Main while owning nothing, and what if its only owner drops? (§11, **OPEN**)

Plan assumption: **(a) as written** — authority stays where the election put it; the notice says the
trainer is gone; the session continues record-only.
**Blocks:** CS-15 (the owner-of-nothing Main losing its owner).

### Q23 — May a peripheral with a link score of 1 still be owned and controlled? (§11, **OPEN**)

Plan assumption: **(a) as written** — yes, with the one-bar score visible before Start; the lease
separates who writes from how good the link is.
**Blocks:** CS-07 (eligibility), CS-12 (the one-bar row is drawn, not blocked).

### Q58 — Does the CRDT clause of §13.2 / PLT-20 cover store replication or only the session state? (`cluster-sync-questions.md`, **ANSWERED 2026-12-29: (a)**)

**Answer (2026-12-29): (a)** — operator, 2026-12-29 (the cluster-link decisions): store replication
stays the CLU-21 delta exchange with HLC/LWW; no CRDT library for the store (`loro` stays session-only,
Q62 = a). The session state is CRDT-carried as planned.
**Blocks:** nothing — CS-01 pins `loro` for the session state only.

### Q60 — May tombstones be cleaned up later? (`cluster-sync-questions.md`, **OPEN**)

Plan assumption: **untouched** — the session slice writes no tombstone.
**Blocks:** nothing in this slice.

### Q61 — What word does the History carry for a ride that arrived via the cluster? (`cluster-sync-questions.md`, **ANSWERED 2026-12-29**)

**Answer (2026-12-29):** the History reads one cluster-wide upload state — the per-ride upload state and
the remote ID converge across the paired devices; a ride no destination holds reads `local only`; no new
word (`cluster-sync-plan.md` §10.10). A session ride is still recorded locally on every member under the
same ride id.
**Blocks:** nothing in this slice.

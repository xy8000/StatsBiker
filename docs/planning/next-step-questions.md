# Next-step questions — what comes after v0.2 (Q37–Q47)

**Status:** **answered — Q37–Q47 all decided 2026-12-22** — answered by letter in chat (`Q37 = a`, `Q39 = c`, …); each decided question carries its `**Answer (2026-12-22):**` line (Q39, Q42, Q44, Q46 and Q47 were answered later the same day, after the plan and the first cards were written). **Q46's answer (a) was overridden on 2026-12-24** — Android/APK is part of the App round, plan [`android-apk-plan.md`](android-apk-plan.md); Q53–Q57 are in [`android-apk-questions.md`](android-apk-questions.md). The v0.4 Linux plan is written from these answers: [`v0.4-implementation-plan.md`](v0.4-implementation-plan.md) · **Companion:** [`v0.4-implementation-plan.md`](v0.4-implementation-plan.md) (the ordered cards) and [`v0.4-implementation-questions.md`](v0.4-implementation-questions.md) (the new questions the plan opened, Q48+). Every card or step a question blocks is named under **Blocks**; the original recommendation and trade-offs stay below each answer for the record.
**Numbering:** continues the v0.2 questions ([`v0.2-implementation-questions.md`](v0.2-implementation-questions.md)) — Q27–Q36 were v0.2, so these are **Q37–Q47**; Q48+ continue in [`v0.4-implementation-questions.md`](v0.4-implementation-questions.md). The requirements document's own Q15–Q23 (cluster) are a different, still open series and are not reopened here.
**Inputs read:** [`roadmap.md`](../roadmap.md) §v0.3 — Every trainer, §v0.4 — Connect, §`Backlog`, §Design gates and deviations 4, 6, 7; [`requirements.md`](../requirements.md) CAP-01 (DEV-03, DEV-12, DEV-13), CAP-03 (WKT-25), CAP-04 (DATA-10), CAP-06 (SYNC-01…SYNC-17), CAP-07 (PLT-01, PLT-05, PLT-09…PLT-12, PLT-15, PLT-21, PLT-22, PLT-24), DSN-07/08/09, §7.3, §8.10, §8.11, §11 (Q2, Q9), §6 NFR-14/NFR-20/NFR-32/NFR-62/NFR-64; the v0.2 plan §5 (what it does not cover) and §6 (gaps found while reading); `docs/penpot/dsn-07-sync.md`, `dsn-08-athlete-settings.md`, `dsn-09-diagnostics.md`, `coverage-matrix.md`; `docs/openproject/work-packages.csv`; the tree on `main` at `f5b86d8`.
**What this file is not:** an implementation plan, a card list or code. No kanban card is filed by this file.

---

## 1. Which step is next, and what the smallest sensible next slice is

### 1.1 v0.3 — Every trainer cannot be built and cannot be accepted

v0.3 is next in the roadmap (`roadmap.md` §v0.3, OpenProject 143): **5 features, 1 story, 3 points** — and only **one** of the five is live.

| Row | State | Why it is not work |
|---|---|---|
| DEV-13 | must, live | One peripheral reachable over more than one transport is **one entry** the operator assigns a transport to. Its acceptance is **CAP-01 AC9**: "a peripheral reachable over BLE **and ANT+** is one entry the operator assigns to one device". |
| DEV-09 | withdrawn | Calibration is not part of the product. |
| LIVE-07, LIVE-08, LIVE-09 | withdrawn | Metric picker, deviation alarm, … — no work, no points. |
| DEV-03, DEV-12 | `Backlog` (`could`) | ANT+ FE-C adapter and vendor trainer services — left v0.3 on 2026-12-12, commit to no release. |

DEV-13's own roadmap sentence says it: the ANT+ half of its acceptance depends on the adapter **DEV-03** describes. DEV-03 is `could` in `Backlog` and the operator **has no ANT+ stick** (Q9; §7.3). Roadmap deviation 4 states the consequence plainly: DEV-13 "needs the second transport that only arrives with the ANT+ adapter (DEV-03); **there is nothing to choose between on a BLE-only client**."

The tree agrees. `sb-ports::DiscoveredTrainer` carries `id`, `name`, `controllable` — no transport field — and `sb-adapter-ble` is the only radio adapter; the ANT+ side of PLT-18 is a port contract with no implementation. So no v0.3 card exists that can ship and be accepted: the choice is to pull DEV-03 back (Q37 = b) or to move to the release that can be built (Q37 = a).

### 1.2 The next buildable step is v0.4 — Connect

v0.4 (`roadmap.md` §v0.4, OpenProject 140): **29 features, 40 stories, 173 points** — **27 live**, with SYNC-14 (Garmin workout push) and PLT-24 (editable pre-ride fields) withdrawn.

| Capability | Live features in v0.4 | Count |
|---|---|---|
| CAP-06 | SYNC-01…SYNC-13, SYNC-15, SYNC-16, SYNC-17 (SYNC-14 withdrawn) | 16 |
| CAP-04 | DATA-10 (backup and restore) | 1 |
| CAP-03 | WKT-25 (restore starter workouts) | 1 |
| CAP-07 | PLT-01, PLT-05, PLT-09, PLT-10, PLT-11, PLT-12, PLT-15, PLT-21, PLT-22 (PLT-24 withdrawn) | 9 |
| **Total** | | **27 live + 2 withdrawn** |

Theme: the ride leaves the machine and workouts come back in. Its one account is the operator's Intervals.icu (Q2: Intervals.icu only); its "ships when" list is CAP-06 AC1–AC9, SYNC-17, CAP-07 AC1/AC2/AC3/AC5/AC8/AC9, CAP-04 AC7 (DATA-10).

The base it builds on is what v0.1 and v0.2 leave:

- **Already in the tree:** `sb-adapter-sync` holds the pure sync policy — `external_id()` (`statsbiker:<ride id>`, SYNC-01/03), the retry ladder 1 m / 5 m / 30 m / 2 h / 6 h (SYNC-06) and `outcome_for` (401/403 stop, 429/5xx retry); `sb-ipc` `SyncStateDto` carries `notConfigured` per destination; `sb-adapter-export` writes FIT / TCX / CSV from the v0.2 `ExportModel` — the file SYNC-01 would upload; the whole store becomes serialisable through the v0.2 plan's BE-43 (the DATA-12 clause), which is the format DATA-10's backup has to be.
- **Not in the tree:** any HTTP client or TLS dependency (`Cargo.toml` has none; `tokio` is the BLE adapter's optional dependency only), a sync queue or sync-state table, a credential store, a settings surface beyond the minimal v0.2 route, any Android build, any diagnostics screen, any transport model for DEV-13.

### 1.3 The smallest sensible next slice: the sync core, headless

**One finished ride is queued, uploaded to Intervals.icu, recorded and retried — with no screen and no second device:**

- **SYNC-02** — a persisted queue in the store: a ride not yet accepted stays queued across restarts and uploads with its original timestamp;
- **SYNC-01** — the upload to Intervals.icu's activity file endpoint with the stable `external_id` from `sb-adapter-sync`;
- **SYNC-03** — idempotent retry: no second remote activity, the remote id recorded, "already synced" after a timed-out-but-accepted upload;
- **SYNC-04** — duplicate suppression before upload (already synced, same content hash);
- **SYNC-06** — the existing ladder and 429 / `Retry-After` handling, stop on permanent auth errors;
- **SYNC-07** — per-ride and per-destination state plus the audit log (attempt, timestamp, destination, outcome, HTTP status, error text);
- **SYNC-09** — the credential encrypted at rest, never logged, rotation without losing the queue;
- and **SYNC-16**'s ride-upload switch **off by default**, so the app stays local-only until the operator turns it on.

It is the smallest slice that is *sensible* because:

- it is the release's theme and the one outcome that does not exist today — the ride in Intervals.icu, where the analysis the operator uses actually runs (CAP-05 is closed);
- it needs no new screen: SYNC-01, SYNC-03 and SYNC-16 sit under no design feature (DSN-07 gates SYNC-02, 04, 05, 06, 07, 08, 09 — Q39); the headless part is a port, an adapter, a migration, the fake HTTP server and tests over a temp store;
- it carries the two mechanisms every later v0.4 feature hangs on — the persisted queue and the credential store. Strava, Garmin, athlete values and repair are additions to the same queue, not new mechanisms;
- it is testable with no network, no account and no platform build, like the v0.1 and v0.2 headless slices.

**What the slice is not:** the whole of CAP-06 (no conflict view SYNC-05, no repair UI SYNC-08, no athlete values SYNC-15, no Strava SYNC-11/12, no Garmin import SYNC-10, no workout import SYNC-17 — Q43), and not the beta platform work (PLT-01 Android, PLT-21 setup, PLT-22 background recording) or the migration/backup spine (PLT-09, DATA-10). Those two are legitimate *first* slices in their own right and Q38 offers them.

---

## 2. The questions

### Q37. Which release is the next step — v0.3 — Every trainer or v0.4 — Connect?

**Answer (2026-12-22): (a)** — v0.4 — Connect is the next step; v0.3 — Every trainer stays an empty release with DEV-13 parked with DEV-03 (no ANT+ stick).

v0.3 is next in the roadmap (2027-09-30 → 2028-01-31) but holds **one live feature** (DEV-13) whose acceptance CAP-01 AC9 needs a peripheral reachable over BLE *and* ANT+. Its ANT+ half is the adapter DEV-03 describes, which is `could` in `Backlog` since 2026-12-12 and the operator has no ANT+ stick; roadmap deviation 4 says there is nothing to choose between on a BLE-only client (§1.1).

**Options**
- **(a)** The next step is **v0.4 — Connect**. v0.3 stays in the roadmap as a recorded release with no work: DEV-13 is parked with DEV-03 in `Backlog` until a second transport exists.
- **(b)** Pull **DEV-03** (ANT+ FE-C) out of `Backlog` and build v0.3 first — the adapter behind the device port, then DEV-13's one-entry transport choice.
- **(c)** Build DEV-13's transport-neutral half now on the BLE-only client (a device entry that names its transport and lets the operator pick) and accept CAP-01 AC9 with one transport.

**Trade-offs.** (a) starts the release that is actually buildable on the base v0.2 is completing; it formally empties v0.3, and PLT-18 / §7.3 already keep DEV-13 as "an adapter behind the same device port" so it lands later without UI changes. (b) needs hardware the operator does not own (an ANT+ USB stick) and a radio adapter before any sync work — the opposite of the operator's own 2026-12-12 backlog decision. (c) writes a transport picker with one option and cannot test the rule that identity across transports is never assumed by the app — the acceptance would be tautological.

**Recommendation:** **(a)**.

**Blocks:** the next-step plan and every card in it — the first is the sync-core slice (SYNC-01…SYNC-04, SYNC-06, SYNC-07, SYNC-09); the OpenProject v0.3 version (143) and the DEV-13 row.

---

### Q38. What is the first slice of v0.4 — the sync core, the migration/backup spine, or the beta platform?

**Answer (2026-12-22): (a)** — the first slice is the **sync core, headless**: SYNC-01…SYNC-04, SYNC-06, SYNC-07, SYNC-09 and SYNC-16 behind ports; no screen in the slice.

v0.4 is 27 live features and 173 points; the three coherent ways in are different in size, risk and what can be verified in this container.

**Options**
- **(a)** **The sync core, headless** (§1.3): persisted queue, Intervals.icu upload, idempotent retry and backoff, per-ride state + audit log, credential store — SYNC-01…SYNC-04, SYNC-06, SYNC-07, SYNC-09 behind ports; no screen.
- **(b)** **The migration and backup spine**: PLT-09 (schema version, backup before a migration, documented rollback) and DATA-10 (restore into a fresh instance, newer-schema backup refused) on the full-store format the v0.2 plan's BE-43 defines, plus WKT-25 (`Restore starter workouts`) — the one v0.4 feature with no dependency at all.
- **(c)** **The beta platform**: PLT-01 Android release build, PLT-21 setup screen, PLT-22 background recording, PLT-12 capability rows and PLT-10 diagnostics — the M3 clauses that need no destination.

**Trade-offs.** (a) is the release's theme, needs no screen and no platform build, and everything in CAP-06 hangs off the queue and the credential. (b) is smaller and needs no account and no network, and makes every later migration safe (v0.4 adds several) — but it does not move a ride off the machine, and a restore can only be exercised against data v0.2 produces. (c) is the largest and the least provable here: the local CI mirror names *windows / android cargo check: cross targets not installed* as not runnable, GitHub Actions is billing-blocked, and the container has no Android SDK or device — the beta's own acceptance clause (CAP-07 AC1, Android release build) cannot be verified locally (Q46).

**Recommendation:** **(a)**.

**Blocks:** the v0.4 plan order; the first cards of whichever slice is chosen (sync core: SYNC-01 first).

---

### Q39. Design gate — are DSN-07, DSN-08 and DSN-09 approved for the v0.4 surfaces?

**Answer (2026-12-22): (c) — no design approval.** DSN-07, DSN-08 and DSN-09 are **not** signed off. Only what the design gate does not hold is ungated: **SYNC-01, SYNC-03 and SYNC-16**. Every card whose surface DSN-07 gates — SYNC-02, SYNC-04, SYNC-05, SYNC-06, SYNC-07, SYNC-08, SYNC-09 — is planned in §3 of the v0.4 plan and carries `Gated on DSN-07 approval (Q39 = c)`; the cards DSN-08 and DSN-09 gate (PLT-09, PLT-11 / PLT-10, PLT-12) carry the same line naming their DSN. The ungated head is carded first; a later approval only lifts the gate lines.

**Answer (2026-12-22, later the same day): DSN-07 approved.** The operator lifted the DSN-07 gate ("Ja — DSN-07 freigeben"); **DSN-08 and DSN-09 stay not signed off**. The DSN-07-gated cards were worked on the long-lived branch `feat/v04-connect` ahead of sign-off and land on `main` at a stop point.

**Answer (2026-12-24): DSN-08 and DSN-09 approved.** The operator approved **DSN-08** („Ja — DSN-08 freigeben und Export/Import-Karten anlegen") and asked that **DSN-09** be checked against the requirement before sign-off („Bitte DSN 09 selber prüfen und anschließend freigegeben"). The review of DSN-09 against its `What must be designed` / `What the design must decide` / `Acceptance` in `docs/requirements.md` and against the answered question Q52 = a reads `docs/penpot/dsn-09-diagnostics.md` as **approved as delivered with the recorded deviations** (the two deviations the review found — the missing schema row and sync state row — are recorded in `v0.4-implementation-plan.md` §6; the requirement governs). **No DSN is left unsigned**: all v0.4 cards whose gate names DSN-07, DSN-08 or DSN-09 are cardable (their own **Depends on** and any remaining `Open question:` still apply).

Roadmap §Design gates: "no implementation story starts on a surface whose design feature is not approved" — a DSN moves from `New` to `Specified` only on the operator's sign-off. v0.2 rested design (Q4 = a) and needed no sign-off; v0.4 does. The written deliveries exist:

| Design | Version | Gates | Written record | Status (`work-packages.csv`) |
|---|---|---|---|---|
| DSN-07 | v0.4 | SYNC-02, SYNC-04, SYNC-05, SYNC-06, SYNC-07, SYNC-08, SYNC-09 | `docs/penpot/dsn-07-sync.md` (`12 Sync`, `L10 Sync`, 5 frames) | `New` |
| DSN-08 | v0.1 (spans to v0.4) | PLT-17, ANA-12, PLT-09, PLT-11, WKT-16, DATA-09 | `docs/penpot/dsn-08-athlete-settings.md` (`09`/`L07 Settings`, `Data & privacy`, permissions, HR zones) | `New` |
| DSN-09 | v0.1 (spans to v0.4) | PLT-10, DEV-10, ERG-04, PLT-12 | `docs/penpot/dsn-09-diagnostics.md` (diagnostics, connection log) | `New` |

The records carry known deviations: no `cmp / sheet` and no `cmp / toggle` master (both hand-drawn); DSN-07's phone dialog backdrops still hold the old four-row queue; `Importing` is the Uploading chip with an overridden label; DSN-08 records the style-guide §16 conflict (two-state setting as split button vs WKT-21's switches — the screens follow WKT-21); and `Disconnect` is drawn with no owning requirement (Q42). **SYNC-01, SYNC-03 and SYNC-16 are under no design gate at all**, but the queue, state, audit and credential features of the sync slice are.

**Options**
- **(a)** **Approve DSN-07, DSN-08 and DSN-09 as delivered** (with the recorded deviations and Q42's `Disconnect` wording) → the sync, settings and diagnostics surface cards may start.
- **(b)** **Approve DSN-07 only** now — it gates the sync-core slice; DSN-08 and DSN-09 get their own sign-off when the settings and diagnostics cards are due.
- **(c)** No approval yet: the next step runs only what is ungated (the pure sync policy, SYNC-01 and SYNC-03) and no card in the slice that needs the queue, state or credential store starts until DSN-07 is signed off.

**Trade-offs.** (a) unlocks every v0.4 screen card at once and treats the written record as the design deliverable; cost is signing off three surfaces from one reading. (b) puts the sign-off where it actually bites — DSN-07 is the one that gates the slice — and leaves DSN-08/09 to be read with their own cards; nothing in the headless slice waits for them. (c) is the gate applied literally and stops the next slice at its first card, because SYNC-02, 04, 06, 07 and 09 are all on DSN-07's gate list.

**Recommendation:** **(b)** — approve DSN-07 now; DSN-08 and DSN-09 when their cards are due.

**Blocks:** DSN-07 gates SYNC-02, SYNC-04, SYNC-06, SYNC-07, SYNC-09 → the sync-core slice; DSN-08/09 gate the v0.4 settings and diagnostics cards (PLT-09, PLT-10, PLT-11, PLT-12).

---

### Q40. When does the first slice start — after v0.2 is complete, or earlier?

**Answer (2026-12-22): (a)** — start now: v0.2 is complete (Q27–Q36 answered and shipped; BE-44 e2e green) and the board is empty.

v0.2 is in flight: the plan on PR #110 (28 cards) is not merged, Q27–Q36 are unanswered, and the v0.1 tail (BE-24…BE-28) and the first v0.2 cards are landing on `main` (which is at `f5b86d8`, merged through BE-23).

**Options**
- **(a)** The next plan is derived only once Q27–Q36 are answered and v0.2 has reached its last stop point (order 28, e2e rehearsal green); the first v0.4 card starts then — one release at a time, as v0.1 → v0.2.
- **(b)** Derive the next plan once Q37–Q47 are answered, but start its first card only after v0.2's backend slice is done (order 19).
- **(c)** Start the headless sync slice in parallel with v0.2 now; the two trees share only `Cargo.lock`, `scripts/arch-rules.py` and migration numbers.

**Trade-offs.** (a) keeps one card chain live at a time and avoids two chains over the same files and migration sequence (the v0.2 plan §2.4 names `sb-ipc/src/lib.rs`, `sb-ports` and the migration folder as hotspots; §6.11 is a numbering collision inside v0.2 itself); the cost is idle time between v0.2's last card and the first v0.4 card. (b) saves nothing over (a) in file collisions and still collides, because order 19 of v0.2 is exactly where its migrations and store are being written. (c) runs two chains over the same migration numbers and the same port crate simultaneously — the collisions the v0.2 plan tells workers never to run in parallel.

**Recommendation:** **(a)**.

**Blocks:** the next-step plan's derivation and the sync-core slice; Q27–Q36 are its precondition.

---

### Q41. How is the Intervals.icu API key held at rest (SYNC-09)?

**Answer (2026-12-22): (a)** — the Intervals.icu API key sits in the **OS keystore behind a `SecretPort`** (Linux Secret Service / gnome-keyring / libsecret on the laptop; Android Keystore later); the store keeps only a reference plus the key's last four characters (`•••• 7f2a`); no plain-text fallback — with no keystore the key is not saved and sync asks again.

SYNC-09 says "store service credentials encrypted at rest, never in logs, and support rotation without losing the queue" and NFR-20 repeats "credentials encrypted at rest; never logged" — neither names a mechanism. The clients are the Linux laptop (Tauri) and, from PLT-01, Android; the store is SQLite in the data directory; there is no server and no login (Q1, Q8).

**Options**
- **(a)** **OS keystore behind a port**: Linux Secret Service (gnome-keyring / libsecret) on the laptop, Android Keystore on the phone; the core talks to a `SecretPort`, the store keeps only the reference and the key's last four characters (`•••• 7f2a`, as the `dsn-07` credential-rejected frame draws it). When no keystore is available the key is not saved and sync asks for it again — no plain-text fallback.
- **(b)** **App-managed encryption with an operator passphrase**: the key is encrypted with a key derived from a passphrase (Argon2id) that the operator types; the same code on every platform, no OS service needed.
- **(c)** **Encrypted file with the key beside it**: the key is encrypted into a file in the data directory with a per-install key stored next to it (0600) — nothing else changes.

**Trade-offs.** (a) is the standard answer and the only one that gives real protection on Android; the key is unlocked by the login session, so the athlete types no second password for a single-user app. The cost is a platform dependency behind the port, a fake keystore in tests, and a "keystore unavailable" state on a headless Linux machine. (b) is portable with one code path and testable everywhere; the cost is a passphrase the athlete must type whenever the store is unlocked, on the path where a ride is supposed to just upload. (c) protects nothing against anyone who copies the data directory — the lost laptop or the synced folder is the threat SYNC-09 names, and this hands the key to it.

**Recommendation:** **(a)**.

**Blocks:** SYNC-09 card; the sync-core slice's adapter boundary; the credential states of the sync settings screen (`DSN-07 · Credential rejected`).

---

### Q42. What does `Disconnect` do — the drawn action no requirement owns?

**Answer (2026-12-22): (a)** — `Disconnect` deletes the stored credential and returns all four switches to **off**; the queue and every ride stay, each ride falls back to `local only`, nothing is deleted locally or remotely; reconnecting needs the key again, and rides that were pending upload upload when `ride upload` is back on. The rule is written into SYNC-16.

`12 Sync` and `L10 Sync` draw `Disconnect · 2 rides unsynced`, and `DSN-07 · Disconnect — queue — phone` draws the confirmation with the copy "They stay on this device as local only and upload when the queue runs again". SYNC-16 describes four switches and SYNC-09 describes key rotation; **no feature describes disconnecting a destination** — `coverage-matrix.md` item 8 calls it "the riskiest unrecorded element in the file". DSN-07's acceptance does ask the question: "disconnecting a destination states what happens to the queue first."

**Options**
- **(a)** **Write it into SYNC-16** as the design means it: `Disconnect` deletes the stored credential and returns all four switches to **off**; the queue and every ride stay, each ride falls back to `local only`, and nothing is deleted locally or remotely; reconnecting needs the key again, and rides that were pending upload when ride upload is back on.
- **(b)** `Disconnect` only switches the four switches off and keeps the key; reconnect is one tap, and the key goes only through `Replace key` (SYNC-09).
- **(c)** Drop the button: a destination is off only through the four switches; `12 Sync` and `L10 Sync` lose `Disconnect`.

**Trade-offs.** (a) is what the drawn sheet says, deletes the secret when the athlete says stop, keeps every ride and states the queue's fate. (b) keeps the credential of a destination the athlete has just said to disconnect — the one thing `Disconnect` normally means to remove — and makes the drawn sheet wrong. (c) is honest but loses a drawn control the design's own acceptance speaks about.

**Recommendation:** **(a)**.

**Blocks:** the SYNC-16 and SYNC-09 wording; the sync settings screen card (`12 Sync` / `L10 Sync`, `Disconnect` sheet).

---

### Q43. Which destinations are in the next slice — and in the beta?

**Answer (2026-12-22): (a)** — **Intervals.icu ride upload only** in this slice; Strava (SYNC-11, SYNC-12), Garmin import (SYNC-10), workout import (SYNC-17) and athlete values (SYNC-15) follow later in v0.4 as their own slice.

Q2 closed **Intervals.icu only** and put Garmin import (SYNC-10), Strava upload (SYNC-11) and structured-workout import (SYNC-17) into v0.4 with the rest of the sync work. Each destination brings its own credential, its own rate limit (SYNC-11) and its own import format (SYNC-10: JSON and FIT).

**Options**
- **(a)** **Intervals.icu ride upload only** in the sync slice and the beta; Strava (SYNC-11, SYNC-12), Garmin import (SYNC-10) and workout import (SYNC-17) follow inside v0.4 once the upload path is proven end to end.
- **(b)** **Intervals.icu + Strava uploads** together in the slice; Garmin and SYNC-17 after.
- **(c)** All of CAP-06 in one slice — four destinations, metadata, planned workouts, library download, athlete values.

**Trade-offs.** (a) is Q2's decision and gives one path with one credential, one rate limit and one conflict policy to get right; every later destination becomes an adapter on the proven queue. (b) doubles the credential and rate-limit work before the first upload is proven, and adds nothing to the mechanism. (c) is release-sized (16 features) and cannot be proven against any real destination in this container.

**Recommendation:** **(a)**.

**Blocks:** the sync-core slice's scope; SYNC-10, SYNC-11, SYNC-12, SYNC-15 and SYNC-17 cards and the v0.4 plan's destination order.

---

### Q44. `SYNC-17` is `could` and yet sits in v0.4's "ships when" — is it a gate?

**Answer (2026-12-22): (a)** — **not a gate**: the SYNC-17 clause is struck from v0.4's "ships when"; SYNC-17 stays `could` in v0.4 and is built last if at all.

`roadmap.md` §v0.4 "Ships when these hold" carries a **SYNC-17** clause (structured workouts imported from Garmin and Intervals.icu, matched by source workout id, updated in place, refused constructs counted). SYNC-17's priority in `requirements.md` is **`could`** — the word the document uses for backlog — and SYNC-16's `template/library download` switch, off by default, is what it runs behind.

**Options**
- **(a)** **Not a gate**: remove the SYNC-17 clause from v0.4's "ships when"; SYNC-17 stays `could` in v0.4 and is built last if at all; M3 (463) does not require it.
- **(b)** **Keep it as a gate**: v0.4 ships when SYNC-17 holds — then raise its priority to `should` (or `must`) in `requirements.md`, because a `could` row cannot fail a release.
- **(c)** Move SYNC-17 to `Backlog` with DEV-03, DEV-12 and TV-10.

**Trade-offs.** (a) keeps the priority honest and agrees with SYNC-16's own rule that the app is fully functional with Intervals.icu never configured; the cost is that the library stays the shipped defaults for longer. (b) makes the roadmap sentence true and the row's priority false for as long as it reads `could`. (c) removes the only path by which the library grows (Q3: no editor, no ZWO/ERG/MRC import) from every release.

**Recommendation:** **(a)**.

**Blocks:** the v0.4 plan order and milestone M3's definition; the SYNC-17 card; one edit to roadmap §v0.4 "ships when".

---

### Q45. How is the sync slice verified against Intervals.icu — where does the real account end and the fake begin?

**Answer (2026-12-22): (a)** — the test suite runs against a **local fake HTTP server** behind the client interface; the operator does one manual acceptance pass with his own key on the `sim` build (a finished ride uploads, appears in Intervals.icu, the remote id is shown); the key never appears in the repo or in logs.

SYNC-01 uploads to Intervals.icu's documented activity endpoint with the stable `external_id`. There is no Intervals.icu key in this environment, the repo's tests run without a network (sim e2e, Playwright harness), and a key must never enter the repo, the environment or the logs (SYNC-09, NFR-20).

**Options**
- **(a)** The suite runs against a **local fake HTTP server** behind the client interface: response codes, 401/403 stop, 429 with `Retry-After`, 5xx retry, timeouts, "already synced" answers, duplicate suppression. The operator does **one manual acceptance pass** with his own key on the `sim` build — a finished ride uploads, appears in Intervals.icu, the remote id is shown on the ride — and the result is recorded in the card; the key never appears in the repo.
- **(b)** (a) **plus a redacted replay**: one real Intervals.icu request and response captured as a test fixture (URL, headers and body with athlete id and key redacted) so the fake keeps the real response shape.
- **(c)** A live network test in the repo's suite, skipped unless an Intervals.icu key is present in the environment.

**Trade-offs.** (a) matches how every other test here works and cannot leak a secret; the only risk is contract drift against the real API, caught by the one manual pass. (b) is (a) with a fixture for that drift — a little more evidence of the real shape, at the cost of one stored payload that must be reviewed for redaction. (c) puts a live secret into a test job and makes the suite depend on the network and on the operator's account.

**Recommendation:** **(a)**, with the redacted capture of (b) only if the first live upload's shape differs from the documented one.

**Blocks:** the SYNC-01 card and the acceptance of the sync-core slice; SYNC-09.

---

### Q46. How is the Android build (PLT-01) proved while GitHub Actions is billing-blocked and this container cannot build it?

**Answer (2026-12-22): (a)** — Android last, blocked until the build can be verified on a machine with the SDK/NDK and a device (the Actions `android (check)` job is green again as of 2026-12-22, but the container has no SDK/NDK/device); M3's Android clause is reported unverified until then.

**Answer (2026-12-24): the earlier (a) is overridden.** Operator 2026-12-24 (CET): „Bitte bei App incl. APK Erstellung." The Android client and an installable APK now belong to this round: PLT-01 is no longer "Android last, blocked", and the v0.4 Linux plan's "out of this plan: PLT-01" (D-V4-1) is superseded for the Android slice. Its own plan is [`android-apk-plan.md`](android-apk-plan.md) (12 cards, orders 55–66, after the App block): the phone shell `sb-shell-phone`, the Android build in GitHub Actions — the `android (check)` cross-compile and a new `android (apk)` job that produces the APK — the APK as a release asset, signing, and the proof split as: **what GitHub Actions proves** (the APK builds; `aapt2`/`apksigner` assert package, version and signer) and **what only the device proves** (install, start, one ride, BLE control — the operator's manual acceptance at the stop point after order 66). Open questions: Q53–Q57 in [`android-apk-questions.md`](android-apk-questions.md). The old answer stays below for the record.

CAP-07 AC1 makes the beta's acceptance "Android release build captures and controls, Linux client runs the graph and ride-detail layouts, and the phone path from cold start to controlling the trainer is at most three taps". PLT-01 is that build. Here: the local CI mirror `/opt/data/scripts/statsbiker_local_ci.sh` names *windows / android cargo check: cross targets not installed* as NOT runnable; GitHub Actions is billing-blocked (operator rule 2026-12-17: run CI locally, merge without CI when green); there is no Android SDK, NDK or device in the container.

**Options**
- **(a)** **Android last, blocked until it can be verified**: every v0.4 feature that is provable on the Linux client and the webview build lands first; the PLT-01 card is written and blocked on an environment that can compile and run the Android target (Actions unblocked, or a machine with the SDK/NDK and a device); M3's Android clause is reported unverified until then, not claimed.
- **(b)** The operator provides a build environment in this container or on an attached device (Android SDK/NDK installed, ADB device reachable) so PLT-01 is provable here and becomes an ordinary card.
- **(c)** Drop the Android build from the beta: v0.4 ships on the Linux laptop only and PLT-01 leaves v0.4.

**Trade-offs.** (a) keeps the roadmap's own build order (desktop first, mobile after — NFR-18), lets the CAP-06 and PLT-10…PLT-22 work proceed locally, and claims no unverified beta; the cost is that M3 cannot close here. (b) is the only way PLT-01 is verified locally and needs an environment the operator sets up; nothing prevents it later. (c) changes M3 and drops the beta's phone.

**Recommendation:** **(a)**.

**Blocks:** the PLT-01 card and the v0.4 slice order; milestone M3 (463), CAP-07 AC1.

---

### Q47. What does the setup screen show on a client with no OS permission dialogs (PLT-21, `08 Setup` / `L06 Setup`)?

**Answer (2026-12-22): (a)** — **platform rows only**: one setup screen and one first-run step on both clients showing only the permission rows the platform actually raises (**Linux: none**) plus the `YOUR NUMBERS` block (FTP, max HR) and `Continue`; the laptop never shows a checkbox for a permission it cannot request.

PLT-21 asks for a setup screen **before any operating-system permission dialog**: each permission a row with a purpose line and a checkbox — Bluetooth scan/connect, location where the platform requires it for scanning, notifications, background activity, battery-optimisation exemption — with a denied row saying what stops working. `08 Setup` and `L06 Setup` draw all five rows on both clients (`Granted` / `Denied` / `Not asked`). On the Linux laptop none of these is a runtime dialog: BLE goes through BlueZ, and DSN-09's capability rows already state what the device reports (`Available` / `Not on this device`). No document says what the laptop's setup screen shows when the platform has nothing to ask.

**Options**
- **(a)** **Platform rows only**: one setup screen and one first-run step on both clients, showing only the permission rows the platform actually raises (Android: the five; Linux: none), plus the `YOUR NUMBERS` block (FTP, max HR) and `Continue`; the laptop never shows a checkbox for a permission it cannot request.
- **(b)** All five rows on the laptop too, marked `Not asked` / `Not applicable on this platform` with their purpose lines — one screen for both clients, with rows for an action that cannot happen.
- **(c)** No setup screen on the laptop: PLT-21 is the Android first-run step, and the laptop keeps the athlete block in settings only.

**Trade-offs.** (a) is one screen and one first-run step, and follows DSN-09's rule that a screen states what the device reports rather than what a platform might ask. (b) is literal about "five rows" but offers checkboxes that raise no dialog, which PLT-21's own rule ("the checkbox is an explicit, motivated act" before a system dialog) cannot honour. (c) drops the laptop's first-run explanation of the athlete values and leaves FTP / max HR entry to settings.

**Recommendation:** **(a)**.

**Blocks:** the PLT-21 card (both setup compositions, `08 Setup` / `L06 Setup`) and the PLT-12 capability rows card.

---

## 3. Recorded, not asked here

Carried from the v0.2 plan §5–§6 and the design record so they are not lost; none is a decision this file needs.

1. **Migration numbering (§6.11 of the v0.2 plan).** BE-24 and BE-25 both claimed `0011`; v0.2's migrations take the next free number once the tail settles, and the v0.4 sync tables take numbers after v0.2's. A sequence, not a question.
2. **`ANA-10`'s "normalised-power figure" (§6.10).** DATA-14 forbids the app to compute NP / IF / TSS; the wording is a requirements inconsistency for a separate docs card. It does not touch v0.4.
3. **The `01 Home` paused-ride tile (`Resume`)** — `coverage-matrix.md` item 3: no feature describes leaving a ride and coming back to it from Home. It belongs to PLT-22 (background recording) and must be settled — a new feature row or the tile removed — before that card is planned.
4. **`Disconnect`** (item 8) — raised as Q42; **SYNC-17 vs "ships when"** — Q44; **DEV-13 vs ANT+** — Q37.
5. **Design masters that do not exist**: `cmp / sheet` (reported since DSN-07, needed by every 2–3-action dialog), `cmp / toggle` (six signal switches hand-drawn, four sync switches hand-drawn) and a `cmp / log-row` for a second log table. Recorded in the DSN records; no card is blocked on them.
6. **Stale design text**: the DSN-07 phone dialog backdrops still hold the four-row queue and `Ride upload / Failed`; `Importing` is the Uploading chip with a label override; the `12 Sync` `ATHLETE VALUES` control draws `Two-way` active while SYNC-15 makes `intervals → local` (`Download`) the default when enabled. The requirement governs.
7. **Style-guide conflict** (DSN-08 open item): §16 calls a two-state setting a split button, WKT-21 asks for switches; the screens follow WKT-21. Recorded for the operator, not silently resolved.
8. **History's sync word after v0.4.** The v0.2 plan fixes `syncState = localOnly` on history rows (PLT-05 wording); SYNC-07's per-destination states replace it. No question until a history card is planned.
9. **State of the tree at the time of writing:** `main` is at `f5b86d8` (merged through BE-23); the v0.2 plan (PR #110) and Q27–Q36 are open; the v0.1 tail BE-24…BE-28 and the first v0.2 cards are the only work in flight.

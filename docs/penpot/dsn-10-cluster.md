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
4. **Quorum wording follows CLU-06 literally.** `Quorum 2 of 3`, with the majority the requirement
   defines as `floor(3/2)+1 = 2`. The frame carries the chip only — the arithmetic and the
   `no quorum` state are not drawn, so **CLU-06 stays partial**, not shown.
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

**2026-12-11 — the `LINK` column was a spec violation and is gone.** CLU-04 scores a
peripheral, not a device, and CLU-19 forbids a device-level rating anywhere; the member row's
fifth cell read `●●● strong` / `●●○ good` / `●○○ weak` / `○○○ none`, i.e. a device rating inside
the very table that bans it. The fifth column is now `TRANSPORT` — `Wired` for `LP-XPS 15 ·
laptop`, `Wi-Fi` for the phone and the tablet, `—` for a `lost` member — which is CLU-01's link
class, not a score. The score itself moved to the peripheral: `LEASES` names it after each
peripheral's name, `Trainer · Tacx NEO 2T · ●●●` and `HR strap · Polar H10 · ●●○`, with none on
the `lost` power meter; the phone twin's lease rows carry the same bars. 30 cells changed across
the five laptop frames; no row moved (member rows still at y 47716 / 47772 / 47828) and no frame
outside DSN-10 changed.

## Frame

| frame | size | position | what it shows |
|---|---|---|---|
| `DSN-10 · Cluster — laptop` | 1440×900 | 0, 47 600 | MEMBERS (3), QUORUM (`Quorum 2 of 3` chip only), LEASES (trainer, HR strap, power meter `lost`), REPLICATION (Main current, Mirror sending 2, tablet joining 68 %) |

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

## Second half delivered 2026-12-10 — mirror, take over, failover, phone, entry rows

Grid reused from the first frame: content column x 264, width 1152 (rail 240 + 24 + 24), section
label 12/600 `#A7B1C0` at y with its 1 px rule at y+24, captions 11/600 `#6B7686` at y+36, rows at
y+52/+56 on a 56 pitch, section gap 10. Rows are `cmp / cluster-row-wide` instances throughout.

| frame | box | what it shows |
|---|---|---|
| `DSN-10 · Cluster — read-only — laptop` | 1488, 47 600 · 1440×900 | header subtitle `controlled by Pixel 8 · phone`, `Read-only` chip beside the quorum chip, LP-XPS 15 `Mirrored` / `read-only`, all leases owned by the phone |
| `DSN-10 · Cluster — take over — laptop` | 2976, 47 600 · 1440×900 | controller silent 14 s (member + replication rows `stale`, TTLs down to 0.9/0.6 s), enabled `Take over` action row (`available ›`) |
| `DSN-10 · Take over — confirm — laptop` | 4464, 47 600 · 1440×900 | scrim over the same surface, `cmp / notice-dialog` 480×214 at 480,344: `Take over control?`, who loses control, and the log line |
| `DSN-10 · Cluster — failover — laptop` | 5952, 47 600 · 1440×900 | `info` notice `LP-XPS 15 · laptop holds control`; LP-XPS 15 promoted to Main, Pixel 8 `lost`, both live leases re-owned by the laptop, Tab S6 snapshot 0.9/1.8 MB at 50 % |
| `DSN-10 · Cluster — phone` | 7536, 47 600 · 390×844 | failover condition on 390: notice, three sections, `cmp / cluster-row-phone` rows (name + meta + state) |

**Disabled treatment** (mirror): the action row and its dot are set in `#6B7686`, the label and
state words at 55 % opacity, no chevron; enabled actions are `#F2F5F9` label with the state word in
`#5B8CFF` and a trailing `›`. The header menu dots drop to 35 % opacity. No text states the mode —
the `Read-only` chip and the dimmed row carry it.

**Log line the confirmation promises:** `17:42:08 · CONTROL · 0x07 · take over by LP-XPS 15 ·
2 leases released`.

**New master:** `cmp / cluster-row-phone` (358×64, dot/name/meta/state/rule) on `COMPONENTS` — the
six-column table cannot hold name + three facts at 390.

**Entry rows:** `Cluster` as a `cmp / pref-row-phone` instance at 16,368 (358×48) in the DEVICES
section of `09 Settings` (the three lower section gaps went 24→16 so the footer stays inside the
frame and the version line sits at 812); `Cluster` as a `cmp / pref-row` instance at 264,603
(1152×56) under Sync in `L07 Settings`.

Re-exported all three after the text fix. The `L07` row's value box went 820 → 836 (right edge
1136 → 1152, i.e. 1416 on the frame) so the trailing `›` lands on the same column as the sibling
rows; at 820 the chevron sat 16 px short of the row edge. The row stays 1152 wide, the value ink
ends at 1152 with no clipping, and nothing crosses the frame.

## Two semantics frames — 2026-12-12 (`CLU-05`, `CLU-21`)

The cluster tables described who may write, `no eligible Main` and convergence only in this doc.
Both are drawn now, one per requirement, and neither invents a control: the condition is shown, the
remedy belongs to the election.

| frame | box | what it shows |
|---|---|---|
| `DSN-10 · No eligible Main — laptop ride` | 2976, 58 400 · 1440×900 | `warning` standing state in the reserved rail at 3 400, 58 488: `No eligible Main` / `All links at reach 1 — Mirrored, recording, still owning their peripherals.`; topbar right slot `Main · no write`; target label `TARGET · Z3 · NOT ENFORCED` |
| `DSN-10 · Cluster — reconverged — laptop` | 4 464, 58 400 · 1440×900 | header `reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8`; REPLICATION all three rows `0.2 s ago · 0 changes · current`; one line under the table: `Rides append-only, never merged · deletions are tombstones · HLC 10:42:07.318, tie-break 8f3c` |

**Why the notice is on the ride and the statements are on the table.** CLU-05's last clause is a
warning notice, and §9 allows a notice on exactly one laptop surface — the 56 px reserved rail above
the chart. The eligibility facts behind it (marginal ⇒ `Mirrored`, keeps owning and publishing,
election skipped) are not notices; they ride in the same rail's two lines because a table cannot be
opened mid-effort without leaving the ride. The frame therefore states the whole rule in the one
place the operator is looking.

**`NOT ENFORCED` is the third target label.** `ENFORCED IN ERG` and `REFERENCE IN SIM` describe the
two modes; when the last authority keeps the clock but writes no peripheral, neither is true — the
mode is still ERG and the target is still the plan, and nothing is being sent. The label says which
of the three applies instead of leaving ERG selected with a stale promise in it.

**Convergence is stated, not implied by zeros.** `0 changes` on three rows only says nothing is
pending; CLU-21 asks for the replacement to be named, so the subtitle names the value, both numbers
and the device, and the line under the table names the mechanism (append-only, tombstone, HLC and
tie-break). A silently discarded edit without that statement is a defect by the requirement's own
wording.

**Header fix carried here.** `DSN-10 · Cluster — phone` had a 24 px title over a 13 px subtitle at
+46 and the two collided in ink; the instance is now 20/600 at +23 and 12/400 at +50. No other
DSN-10 frame changed and no row moved.

**2026-12-14:** both were re-applied and the subtitle was given a box. The pair ends at `+64` and the
12/400 subtitle of CLU-01's discovery sentence — `on WLAN via mDNS · no server, no internet · a peer
leaves the list 3 s after it stops advertising`, 97 chars — wraps to **two** lines (28 px) in the
246 box, so the header is now **358×80** (`16…96`), the subtitle sits at `+50` and shows, the
`notice-band` moved `64 → 96`, and the thirteen siblings below it moved `+12` (`MEMBERS` 160, last
row `712…776`, `store-line` `818…834`, 10 px to the floor). This frame is the one that moved;
`fixes-2026-12-14-header-sizes.md` has the per-child table and the before/after exports.

**2026-12-15 — subtitle shortened for Compact (`t_47a4b460`).** At 320 the frame's header is 288
wide and its `title-block` 176 (`288 − 44 back − 16 − 8 − 44 slot`). The 97-char CLU-01 subtitle
wrapped there to **3 lines** — ink frame-local `(76, 58.03)` 170.63 × 43.54,
bottom **101.57** against the 80 header floor 96 (+5.57 px clipped by the header's `clipContent`)
and 6.32 px into the title ink band. With type fixed at 12/400 (R5), the 80 header kept and no
ellipsis/line-clamp in Penpot, the operator chose option A2: the subtitle is now
`on WLAN via mDNS · no server, no internet` (41 chars). At 390 it is **1 line** — ink
`76–286.57 × 72.03–87.57` (210.57 wide, centred in the 28 px box at +50, 7.68 px below the title
ink). On a fresh 320 × 927 clone it is **2 lines** — ink `(76, 65.03)` 170.63 × 29.54, bottom
**94.57**, **1.43 px inside** the 96 floor, 0.68 px below the title ink. The header stays 358 × 80
at 390 and 288 × 80 at 320; no other layer moved. Rule recorded in `responsive.md` §8
(`fixes-2026-12-15-dsn10-phone-subtitle.md`).

## Two states the rows named as absent — 2026-12-12 (`CLU-06`, `CLU-10`)

Both new boards are clones of a sibling that already carried the anatomy — no shape was drawn by hand,
and no new master was needed. `DSN-10 · Cluster — no quorum — laptop` comes from the failover frame
(it already has a notice at 264,80 and its tables tell a loss story); `DSN-10 · Cluster — read-only
ride — laptop ride` comes from `DSN-10 · No eligible Main — laptop ride` (the ride layout that already
has the reserved rail).

| frame | box | what it shows |
|---|---|---|
| `DSN-10 · Cluster — no quorum — laptop` | 1 488, 58 400 · 1440×900 | header `no quorum · 1 of 3 members reachable`; `warning` notice `No quorum · trainer no longer controlled` / `2 of 3 peers silent 1.4 s · writing stopped 0.14 s ago`; MEMBERS: Main `no quorum` with peer IDs, both peers `lost`; chip `no quorum 1 of 3` in `#FF6B6B`; leases `halted` / `0.0 s left`; `WRITES — blocked` with the majority rule, the N = 2 rule, the stop and the recovery |
| `DSN-10 · Cluster — read-only ride — laptop ride` | 5 952, 58 400 · 1440×900 | topbar `Mirrored · Pixel 8 controls`; rail `Controlled by Pixel 8 · phone` / `pause, Next and target arrive within 1 s · last: Next → interval 6, 0.4 s ago` + `2 queued`; `Pause · controller only` and `Next` (no `End` — removed from all 19 laptop ride bars on 2026-12-12, `dsn-14-paused.md`) and the ERG \| SIM switch dimmed; interval list `INTERVALS` `5/7 done` · `SWEET SPOT` 203 W · 90 % FTP `10:00` · `7 Cool-down` 113 W `4:00` (the withdrawn `Split · from Pixel 8` row removed 2026-12-14, `t_fc55c07f`) |

**Why the replica table had to go on the `no quorum` frame.** The failover layout is full to its 16 px
bottom padding, so the four lines CLU-06 needs had nowhere to land. Replication is the one section whose
subject is stopped by a quorum loss — nothing converges with one member reachable — so its 224 px became
`WRITES — blocked`, and the CLU-23/CLU-20 evidence stays on the frames that still have peers. The
section label was renamed rather than duplicated: `sec-replica` is `WRITES — blocked` and the five
caption texts and three rows are gone.

**Why the mirror is a ride, not a table.** CLU-10 asks for the workout layout itself rendered read-only.
The settings-sheet mirror (`- read-only — laptop`) states who controls the lease but never shows the
ride; the ride clone shows the same lease facts from the athlete's side — the controls that would write
are inert, the target is `NOT ENFORCED`, and the last mirrored action is named in the rail and in the
interval list. `Pause · controller only` is the only label that grew: a disabled button with no reason
is a defect, and the take-over frame already uses that wording for its dimmed `Re-claim`.

## Open, after this batch

- **`CLU-05`'s peripheral-with-a-link-score-of-1 clause is not on the ride frame.** It is a lease
  fact and lives in the LEASES table, whose rows carry the score after the peripheral's name; the
  ride shows only that no write leaves the device. A cluster-table companion state would show
  `Trainer · Tacx NEO 2T · ●○○` with an ordinary lease row.
- **The election's re-run at reach 2 is motion, not a state.** `without waiting for the cooldown`
  cannot be a static frame; the rail's wording stops at `No eligible Main`.
- **`DSN-10 · Cluster — phone` still shows the failover condition while its MEMBERS table lists the
  tablet as `joining`.** Consistent within itself, but the phone twin has no no-eligible-Main state.


## CAP-08 second half, part 2 — 2026-12-12 (`CLU-08`, `CLU-13`, `CLU-16`, `CLU-17`, `CLU-20`)

Five rows closed without a new master. Two frames are clones of a sibling that already carried the
anatomy (the no-quorum recipe: keep the tables, replace the last section with a text block) and the
rest are string edits on rows that already existed.

| frame | box | what it shows |
|---|---|---|
| `DSN-10 · Cluster — proposal — laptop` | 7 440, 58 400 · 1440×900 | clone of `- read-only — laptop`; subtitle `FTP edit proposed by this device · held for Pixel 8 · Main`; the REPLICATION section is `PROPOSAL — a Mirrored edit waits for the Main` with five lines — the pending change (`FTP 292 W → 295 W · proposed by LP-XPS 15 at 17:42:04 · waiting 2 s`), the rule, the reject path, the queue order (HLC stamp, not arrival) and what the proposer keeps showing. The three replica rows and their five captions are gone from this frame, not hidden. |
| `DSN-10 · Cluster — claim conflict — laptop` | 8 928, 58 400 · 1440×900 | clone of `Cluster — laptop` with its hidden subtitle shown (`Tab S6 claimed the trainer · refused 17:38:22 · Tab S6 reads now`); Tab S6's member row is `Mirrored` / `claim refused`; `CONFLICT — two claims, one peripheral` carries the event, the fence rule, the loser's reader state, that nothing was revoked and the log row. Same REPLICATION → block replacement as the proposal frame. |

**Why the blocks replace REPLICATION and not the lease table.** A proposal and a conflict are both
events about *the store* and about *one peripheral*, and in both frames the replication column is the
only section whose subject is the thing that changed. Removing it costs the frame nothing: `CLU-20`,
`CLU-23` and `CLU-09` stay evidenced on the four frames that still carry the table.

**The `STORE` line.** `CLU-20` needed the completeness statement and every section on the cluster
frames is full to its 16 px bottom padding, so the line sits in the 44 px between the quorum chip and
`LEASES` on `Cluster — laptop` and on its two clones: `STORE — complete replica on every member · 47
rides, 1.2 GB · any one device works alone with the others off · a joiner is complete when its
snapshot lands`. The phone twin carries the short form above its chip. This is a deliberate violation
of the section order (a store fact inside the quorum block); the alternative was a fifth section that
no frame has room for.

**Protocol and refresh went into the section line, the capability column did not.** `CLU-15`'s
`LEASES` line now reads `BLE trainer, ANT+ HR · republished every 1 s · one controller, every other
member reads`, and the read-only frame adds `no local link: every stream arrives via Pixel 8`. A real
per-row `CAPABILITY` column would have to be renamed on 18 lease cells across six frames; it is the
row's remaining delta, together with the record-only session.

**`CLU-16` is a cell, not a label.** The proxied lease keeps its OWNER cell and gains the receipt age
in it (`Pixel 8 · 0.4 s`), and the HR strap row shows the stale case (`Pixel 8 · stale 2.4 s`) while
its TTL still reads `2.8 s left` — the lease is alive, the stream from the owner is not.

**`CLU-13` is drawn on `TV1 Connect`, not on the cluster screen.** Adding a fourth member to
`Cluster — laptop` would have changed quorum to 3 of 4 on every cluster frame; the idle TV shows the
roster it belongs to instead — `MEMBERS · 4 · QUORUM 3 OF 4`, three devices plus `Google TV · display
only · no BLE, no trainer` and the caption that states quorum weight, no ownership and no eligibility.
The TV has no session, which is exactly the state in which presence is read.

**Verification.** 113 root children (COMPONENTS + 112 boards), 0 root overlaps, extent 10 368 × 59 300.
Exports: proposal, claim conflict, `Cluster — laptop`, `Cluster — read-only — laptop`, `Cluster —
phone`, `TV1 Connect` — all render; the conflict frame's first pass had its block on the section label
(it was cloned from a frame whose sections sit 50 px lower) and was re-placed before the export that
counts.

**Open after this batch.**
- `CLU-12`: **closed for the three announcements below** — the cluster screen now carries a
  reserved 56 px band, and role change, quorum loss and restoration sit in it. Still not drawn:
  a link-score step change, a controller change, a lost peripheral, a pending pairing request
  (and the conflict frame still states its conflict as a `statement-block`, not a notice).
- `CLU-19`: the in-ride strip is still absent — every ride frame in this file has a notice in the
  56 px rail, and §9.6 says the strip yields to it, so the strip itself needs a ride frame with no
  notice. **Closed 2026-12-12 in *The capability word and the record-only session* below**: the
  bottom-bar chips carry the per-peripheral fact during the ride.
- `CLU-23`: **closed 2026-12-12** — the mid-ride peer state is drawn on
  `DSN-10 · Cluster — peer catching up — laptop ride`, one line in the topbar status slot; see
  *The peer catching up* below.
- `CLU-15`: per-row capability column and the record-only session. **Both drawn 2026-12-12**, see
  *The capability word and the record-only session* below.

## The 56 px notice band — `CLU-12` (2026-12-12)

*Amended 2026-12-31 (issue 697): with no notice open the band shows a resting status line —
see the 2026-12-31 block at the end of this file.*

The cluster screen had no reserved band. The role-change notice sat at `264,80` — a floating
`cmp / notice-row` at the head of the content column — and quorum loss was the same shape. Each
frame now carries `notice-band` at `264,64` · 1152 × 56 (`#161B22`, 1 px `#2A3340` at `y 55`, the
ride rail's anatomy) with the notice at band `0,6` (1152 × 44). `sec-members` stays at `124`: the
band occupies the 60 px the notice already reserved, so **no row moves**.

| Announcement | Frame | Tone (`state-dot`) | String |
| --- | --- | --- | --- |
| role change | `DSN-10 · Cluster — failover — laptop` | **info** `#5B8CFF` | `LP-XPS 15 · laptop holds control` / `took over from Pixel 8 · phone 6 s ago · same plan, 37:30 elapsed, ride 8f3c2a1b — never restarted` |
| role change (phone twin) | `DSN-10 · Cluster — phone` | **info** `#5B8CFF` | `LP-XPS 15 holds control` / `took over 6 s ago from Pixel 8 · phone` |
| quorum loss | `DSN-10 · Cluster — no quorum — laptop` | **warning** `#F5A524` | `No quorum · trainer no longer controlled` / `2 of 3 peers silent 1.4 s · writing stopped 0.14 s ago` |
| restoration | `DSN-10 · Cluster — restored — laptop` (new) | **success** `#3DD68C` | `Quorum restored · trainer controlled again` / `Tab S6 · tablet answered 0.2 s ago · writes resumed, no click · the ride never stopped recording` |

**Tone is a variant since 2026-12-12.** The library's `notice-row` now holds four `Tone` members —
`warning` `#F5A524`, `success` `#3DD68C`, `info` `#5B8CFF`, `danger` `#FF6B6B` — each carrying the
8 × 8 `state-dot` in its own master. All five copies were re-pointed with `switchVariant(0, tone)`;
the five hand-coloured dots they carried are gone and every copy inherits the dot from its variant.

**New frame `DSN-10 · Cluster — restored — laptop`** at `10416, 58400` (1440 × 900), cloned from
`— no quorum —` so the band notch exists. Its rows are set to the post-restore state, otherwise the
notice would contradict the table: `member-0` state `writes`, `Tab S6` role `Mirror` / state
`current`, quorum chip `quorum 2 of 3` with a green dot and label, both leases `lease` /
`2.9 s left`, `Power meter` still `lost`, `WRITES — resumed` with the four statement lines rewritten
to the resumed state.

### The four further kinds — `CLU-12` (2026-12-12)

The band holds **one** notice, so each kind gets its own frame rather than a stack: eight new boards in
a free row at `y 69 200`, one 56 px band each. Laptop: `— link step —` at `x 0`, `— controller change —`
`1488`, `— peripheral lost —` `2976`, `— pairing request —` `4464`; phone twins at `6000 / 6480 / 6960 /
7440`. Band `264,64` · 1152 × 56 laptop / `16,64` · 358 × 56 phone, notice at `0,6`, 44 high.

| Kind | Tone | Copy (one line; `cause` hidden) |
| --- | --- | --- |
| link-score step (degrades) | `warning` `#F5A524` | `Trainer link stepped down · 2 bars` |
| controller change | `info` `#5B8CFF` | `Pixel 8 now controls the trainer` (laptop) / `Trainer control moved to LP-XPS 15` (phone) |
| peripheral lost | `warning` `#F5A524` | `Power meter lost · no samples` |
| pairing request | `info` `#5B8CFF` | `Pairing request · Garmin Edge 530` |

The band is the only element added to the content column: `members` +60, `quorum` +52, `leases` +38,
`replication` +24; the `STORE —` line moves +44 and every section keeps its heading, rule and rows.
Content bottoms at **900** (laptop) and **822** (phone); frames stay `1440 × 900` and `390 × 844`.
The state under the notice is edited to agree with it: the trainer lease reads `●●○ · −71 dBm` on the
link-step pair, and the laptop's controller-change frame moves `Trainer · CONTROLLER` from `LP-XPS 15`
to `Pixel 8` (member `CONTROLS` follows).

**Verified by numbers.** 8 notices, 0 dot overrides, dots `#F5A524` ×4 / `#5B8CFF` ×4; label widths
1104 / 334 inside their rows; **0 new root overlaps** (the five standing `COMPONENTS` pairs are the
only pairs on the page). Library `notice-row` instances **5 → 13**.

**Verification by pixels** (`ImageChops`, full frame): `— failover —` bbox `(264,64)-(1416,120)`,
**64 512** px — exactly the 1152 × 56 band; `— no quorum —` the same box and count; `— phone —`
`(16,64)-(374,125)`, **20 322** px; `— restored —` `(264,41)-(1416,804)`, **75 850** px (header
subtitle, band, chip, three rows, statement block). Page roots **118**, new root overlaps **0**
(the five existing pairs are `COMPONENTS` × the five boards it overlaps, unchanged).

## The capability word and the record-only session — `CLU-15` + `CLU-19` (2026-12-12)

`OWNS` said what a member holds and `LEASES` said who owns and who controls, but neither said
whether that link can **write**. `CLU-19` asked the same question for the moment before Start, and
`CLU-15` for a ride with no trainer. Both are one fact with two tenses, so the matrix rows are one
(`CLU-15`, alias `CLU-19`) and the drawing is one word.

**The word is `control` / `read`, appended to the controller cell.** Not a glyph: at 11–13 px a
gear, an arrow or a padlock needs a legend, and this file already refused hue-only and dot-only
semantics. The two words were measured on a rendered probe in the regular and caption cuts —
`read` 21 px at 11/600 and at 12/400, `control` 34 / 36 px — so both sit inside every cell that
carries them with room to spare.

| Surface | Cell | Rendering | Ink in cell |
|---|---|---|---|
| laptop `LEASES` ×13 boards | `CONTROLLER` | `LP-XPS 15 · control`, `Pixel 8 · read`, `—` | 100 / 66 / 9 in 216 |
| phone `LEASES` ×5 boards | lease `meta` | `lease · LP-XPS 15 · control · −52 dBm` | 178 / 165 in 246 |
| `L02 Ready to ride` | `DEVICE` | `Wahoo Kickr · control`, `Assioma pedals · read` | 115 / 117 in 176 |
| `03 Pre-ride check` | device sub-line | `Wahoo Kickr · control`, `Garmin HRM · read` | 115 / 99 in 270 |

**44 cells, 0 rows moved, no new column and no new master.** The cell already answers *who controls
it*; for a read-only peripheral the honest answer is a member that reads, so the name stays and the
capability follows it. Renaming 26 `CONTROLLER` cells to a `CAPABILITY` column would have re-typed
the same data and lost the controller; the section line already states the rule (`one controller,
every other member reads`), so the cells can carry the exception. `MEMBERS` is untouched by design —
`owns Trainer` is per device, and a mark there would be the device-level rating `CLU-19` bans.

**`DSN-10 · Record only — laptop ride`** at `8 928, 69 200` (1440 × 900), cloned from
`DSN-10 · No eligible Main — laptop ride` — the ride frame that already has `NOT ENFORCED` and a
`warning` rail, so no shape was drawn by hand and no master was needed.

| Element | Value |
|---|---|
| topbar right slot | `Record only` |
| rail notice | `No trainer · record only` / `clock and recording run · no setpoint written · a trainer that joins is controlled, no restart` |
| target | `TARGET · Z3 · NOT ENFORCED` (unchanged from the clone) |
| switch | ERG / SIM dimmed `#1b222c` / `#4a5464` |
| chips | `Power · Assioma · read`, `Heart rate · HRM · read` — the trainer chip removed |
| clock | `37:30`, `512 kJ`, `INTERVAL LEFT 8:30` unchanged |

**Why a frame and not a variant.** Every other ride condition in this file is a frame
(`— read-only ride —`, `— no quorum —`, `— restored —`), and the state differs in the chips row, the
rail, the switch tone and the topbar slot — four edits a variant cannot reach. Cloning the
no-eligible-Main frame kept the rail at `3400, 58488` and every stat box where they were.

**The chips are the during-ride surface.** `CLU-19` asks the facts to stay visible during the
workout. The ride already has a per-peripheral row — the bottom-bar chips with their state dots — so
the capability word goes there rather than into a second 24 px strip that would duplicate it and take
height from the value column. The chips do not move when the rail notice appears, which is the
"yields to a notice without moving anything" clause. On the three-chip ride frames the word does not
fit: `device-chips` is 304 px wide with 16 px to the mode switch, and `Trainer · Kickr · control`
adds 60 px — those frames keep their chips unmarked and the state is drawn once, on the record-only
frame where nothing can be written.

**Verified by numbers.** 125 roots (124 + 1); root overlaps 5 (the standing `COMPONENTS` pairs),
**0 new**; extent 11 856 × 70 100. Cell ink as tabled, 16 px gutter to `FENCE` empty; `L02` device
ink ends 60 px before the status dot. Record-only frame: 10 text-box overlaps — the source frame's
count — 87 text nodes against 88. `cluster-row-wide` 76 instances and `cluster-row-phone` 8,
unchanged; exports of `Cluster — laptop`, `Cluster — phone`, `L02`, `03` and the new frame all read
back clean.

## The peer catching up — `CLU-23` (2026-12-12)

`REPLICATION` said what converges; nothing said what a ride does while a peer is still behind it.
`DSN-10 · Cluster — peer catching up — laptop ride` at `10 416, 69 200` (1440 × 900) is a clone of
`L03 Ride` — no shape drawn by hand, no master, no row moved — plus one text in the topbar's
state slot. Every ride frame in this file so far was a *condition* (mirror, no quorum, record only);
this is the ordinary ride with a cluster fact on it.

| Element | Value |
|---|---|
| topbar slot | `Main · Tab S6 · 2 pending · recording` (13/400 `#A7B1C0`, right-aligned to the 24 px inset) |
| ride | `WHOLE RIDE · 0:00 – 50:00` / `Whole ride` in the rail, `37:30`, `512 kJ`, `Pause` `Next` enabled (no `End` — removed from all 19 laptop ride bars on 2026-12-12, `dsn-14-paused.md`), `ERG` active, `TARGET · Z3 · ENFORCED IN ERG` |
| rail | untouched: no `notice-row`, the window selector keeps its slot |

**One line in the status slot, not in the rail.** §9.6 allows one notice at a time in the rail and
the cluster screen's 56 px band is the announcement surface (`CLU-12`). A peer catching up is
standing replication state — no tone, no cooldown, no action — so it may not evict a warning. The
topbar's state slot already carries the role word on every cluster ride (`Main · no write`,
`Mirrored · Pixel 8 controls`, `Record only`); the line extends that slot, so the rail stays free
for a notice and nothing on the ride moves.

**The non-blocking word is `recording`.** One word, the same word the kept freshness row uses
(`last sample 18 s ago · recording continues`); it is a state, not a sentence, and it is the fact
that answers *does the sync hold the ride*. `pending` is the peer vocabulary word — never
`offline`. Measured: 194 px ink in the 200 px slot, 6 px clear of its left edge, 0 px from the right.

**The tables, measured.** Laptop `REPLICATION` (rows at 48 306 / 48 362 / 48 418): `LP-XPS 15`
`Main` `0.2 s ago` `0 changes` `current`; `Pixel 8` `Mirrored` `0.4 s ago` `2 changes` `sending`;
`Tab S6` `joining` `—` `snapshot 1.2/1.8 MB` `68 %`. Phone twin (rows at 48 236 / 48 300):
`LP-XPS 15` `Main · 0.1 s ago · 0 pending` `current`; `Tab S6` `joining · 0.9/1.8 MB` `50 %`.

**The phone twin gained the one field it lacked.** Its `meta` read `Main · 0.1 s ago` — no pending
count, so the phone could not answer the row's second element. It now reads
`Main · 0.1 s ago · 0 pending` (133 px ink in 246, 97 px clear of `current`); the joining row keeps
its megabytes because a joiner sends a snapshot rather than a change list — the same substitution
the laptop makes with `snapshot 1.2/1.8 MB`.

**Verified by numbers.** 127 roots (+1), root overlaps **0**, extent 11 856 × 70 100 unchanged,
**0 of 126 frames moved** (every root box compared). New frame: 89 text nodes against the source's
88 (the one added line), 0 text-box overlaps (source 0), 2 descendants outside bounds (the
source's 2). Exports of the new frame and the phone twin read back clean.

**Open.** The phone ride has no cluster frame — its 64 pt status band carries the `ERG | SIM` switch,
so a second line there is a layout decision, not a copy edit; the phone's replication evidence stays
its table. The twin also disagrees with itself: `MEMBERS` reads `Tab S6 · joining · snapshot 42 %`
and `REPLICATION` `50 %` (pre-existing, untouched).
## The band rhythm after the header is 60 px (2026-12-12)

Six sibling laptop frames (`failover`, `no quorum`, `restored`, `pairing request`, `peripheral lost`,
`controller change`) put the first section label **61 px below the header's `bottom-rule`**
(`61 487 → 61 548`) — 60 px after the header's last pixel. `DSN-10 · Cluster — laptop` had 1 px
(`47 663 → 47 664`), so `MEMBERS` sat on the rule.

That frame could not simply take the 60: its content was 810 px against the 776 px left under the
header, 50 px more than every sibling. The surplus was the `STORE — complete replica on every
member · 47 rides, 1.2 GB · …` line in the quorum gap (20 px line + 8 + 16 = 44) plus 6 px of
loose gaps. It is removed — a mechanism sentence (`why`), and its place between `QUORUM` and
`LEASES` had no reading.

After the shift every band offset equals `failover`: members `47 724`, quorum `47 954`, leases
`48 026`, replication `48 260`, last row `48 484` (16 px above the floor). 36 nodes moved, 93 text
nodes, 5 text-box overlaps — the sibling's five 200-wide caption boxes.

**Open:** `Cluster — read-only` and `Cluster — take over` repeat the 1 px gap and cannot take the
60 either — their `cluster-row-wide` already ends at `48 490`, so +60 pushes it 50 px through the
floor. Both need the row dropped or the frame re-cut.

## Share failure, and the gap family — 2026-12-12

A file newly shared into the cluster cannot reach a peer, so syncing stops. The state is
`DSN-10 · Cluster — share blocked — laptop` at `8 928, 61 424` · 1440 × 900, cloned from
`— link step —` — the sibling that already carries the 56 px band and the full overview. No shape was
drawn by hand and no row moved. It is a frame of its own because `Cluster — laptop` cannot take the
band: its last row ends at 884, 16 px above the floor, so a 56 px band would push the table through it
— the same reason each CLU-12 kind has its own frame.

| Element | Value |
| --- | --- |
| band notice | `cmp / notice-row`, **warning** variant (`state-dot` `#F5A524`) |
| label | `Sync stopped · 4 shared files not sent` |
| cause (visible) | `Tab S6 · 0.3 GB free · the 1.4 GB of new files do not fit — sync cannot continue` |
| REPLICATION section line | `REPLICATION — stopped · 4 shared files, 1.4 GB · Tab S6 has 0.3 GB free` |
| replica rows | Pixel 8 and Tab S6 `blocked`; Tab S6 pending `snapshot stops 1.2/1.8 MB` |

The reason is in both places the operator named — the app notice's cause line and the overview's
REPLICATION line — and it is the same two numbers in both (`0.3 GB free`, `1.4 GB needed`), not two
paraphrases. The band sits at `264,64` · 1152 × 56 with the notice at `0,6` · 1152 × 44 (the CLU-12
anatomy), so `MEMBERS` stays at 124 and the rows keep their drawn y.

**Verified by numbers.** 128 roots (+1), **0 root overlaps** (the new frame ends at x 10 368, 48 px
clear of `— peer catching up`); label ink 190.4 px in a 1104 box, cause 349.8 in 1128, section line
361.3 in 760; no row resized. The three frames below keep their rows too.

## The discovery state in the NEARBY section — 2026-12-28 (`CLU-01`, issue 499; always on, issue 509)

The NEARBY section gets one status line in the slot of the empty note, and the state behind it
comes from the contract, not from UI arithmetic. The scan is always on: the look is refreshed on
a background interval of ~5 s instead of settling after 3 s (operator finding F2 in v0.1.24:
*„Cluster Scan should always be on. (use a background interval 5 Seconds or so to refresh here)"*).

- **Contract**: `ClusterStateDto.discovery` (`scanning` | `settled`, last field), mapped 1:1 from
  `ClusterSnapshot.discovery` / `ClusterStateView.discovery` (`ClusterDiscoveryState` in
  `sb-ports`). `scanning` while the discovery look is younger than
  `DISCOVERY_REFRESH_INTERVAL_MS = 5000` (issue 509, replaces the 3-s `DISCOVERY_SETTLE_MS`);
  `settled` only when a read finds the look older than that.
- **Why an interval and not a 3-s settle**: CLU-01 guarantees a peer appears and disappears
  within 3 s (`PEER_TTL_MS = 3_000`), and mDNS is one continuous browse from service start, so
  there is no window that ever finishes scanning. The look is renewed on the background interval,
  so the contract reads `scanning` for the whole lifetime of the service — the NEARBY slot keeps
  ring + `Scanning` until a peer appears.
- **Where the interval lives**: the constant `DISCOVERY_REFRESH_INTERVAL_MS` is in `sb-ports`,
  the rule in the core (`sb-cluster` service): `refresh_discovery` renews the look once it is an
  interval old, `scan_discovery` re-arms it at once, and `snapshot` reads the word against the
  injected clock. The driver is the shell's existing 1 Hz `sb-cluster` lane
  (`crates/sb-shell-core/src/cluster.rs`, `CLUSTER_POLL_INTERVAL`), which calls
  `refresh_discovery()` on every pass — no new thread and no UI timer: a hidden screen must not
  stop the scan, and the UI computes no state (ADR-0006, plan §5.5, §5.6).
- **Commands**: `cluster_scan` stays (registered) — it re-arms the look at once and answers the
  full `ClusterStateDto`; the UI still calls it on mount of the cluster route and on `Retry`, so
  the page does not wait up to 5 s for the next lane pass. The 100 ms `cluster_state` poll
  (`CLUSTER_POLL_MS`) renews the look when the interval has passed. No manual Scan button.
- **Visibility rule**: the status line shows the shared spinner and the word `Scanning` while
  `discovery` is `scanning` and `nearby` is empty — with the always-on look that is the whole
  time until a peer appears; the quiet `No other device on this local network yet.` shows
  only if the core reports `settled` (the look was not refreshed for an interval); found rows
  win.
- **Status line** (`.sb-screen-cluster__scan`, issue 499): in the slot of the empty note —
  `display: flex; align-items: center; gap: var(--space-2)`, then the shared busy ring
  (`ui/src/lib/spinner.css`: 16 px box, 2 px ring, brand head, 4 × `motion.slow` = 960 ms,
  transform only) and the word `Scanning` (`screens.cluster.scanning`, 13/400/18
  `--color-text-secondary`, the same type block as the note). The state is set before the
  list-signature early return, so the 100 ms poll draws a word change without a list change. Wide
  and compact draw the same line from the same section parts; the rows
  (`ClusterRowWide`/`ClusterRowPhone`) and the Settings → Cluster row are untouched; the
  loading phase without a DTO keeps its `Looking for devices on this local network…` paragraph.
- **No layout shift**: both notes are one line, 18 px high, at 390 and 1440 (the 16 px ring
  sits inside the 18 px line); the switch is a content change, `motion.instant`. Reduced
  motion freezes the ring on its resting picture through the global `base.css` rule — the
  word carries the state (style-guide §11 rule 4); `Cluster.css` adds no `@keyframes`.
- **Open item**: the DSN-10 frames for the scanning state are not drawn — Penpot is off since
  2026-12-20; the status line reuses the slot and the type of the existing empty note.
- **Open item (shared ring)**: the master `cmp / spinner` is not drawn either, so the one
  ring is a `ui/src/lib/spinner.*` module (like `button.ts`, `prefRow.ts`) rather than a
  `ui/src/components/` contract component — see `penpot/master-gaps.md`.

## Discovery freshness and dropped adverts — 2026-12-28 (`CLU-01`, issue 514)

Operator finding F7 in v0.1.24: *„Laptop is not detecting Phone. Phone can detect laptop. Pairing
is not working"*. The desktop adapter aged every peer out 3 s after the `ServiceResolved` event
arrived (`crates/sb-cluster/src/discovery/linux.rs`), but `mdns-sd` 0.23.1 emits `ServiceResolved`
only when a record is first accepted into its cache and re-queries the browse on a doubling
schedule (1, 2, 4, 8, 16, 32, 63 s …) with no new event for a live record — a live peer was hidden
between two events, and `dial_peer` could not pair a peer that was not in `NEARBY`. On the
operator's network a continuous 70 s browse produced resolved events at 26/49 ms and 16.0 s only
while the laptop advert stayed alive throughout.

- **Rule**: a peer stays listed for as long as its **advertised record** is fresh, not 3 s after
  the resolved event. The receiver keeps an entry until `mdns-sd` reports `ServiceRemoved`
  (goodbye or record expiry) and re-verifies each cached peer's records on a
  `RECORD_VERIFY_INTERVAL_MS = 1000` tick (`ServiceDaemon::verify`, deadline
  `RECORD_VERIFY_TIMEOUT_MS = 1500`): the device's answer refreshes the record TTL, no answer
  within the deadline makes `mdns-sd` flush the record and report `ServiceRemoved`. One tick plus
  one deadline stays inside `PEER_TTL_MS = 3000` (CLU-01 appear/leave ≤ 3 s). A removal re-arms
  the browse so a returning device resolves again within 3 s instead of waiting for the backoff.
- **Android**: the Kotlin `ClusterDiscovery` dropped its `STALE_MS = 60_000` timer — the phone's
  mirror of the same defect (a live peer vanished after a minute without a new `onServiceFound`);
  `onServiceLost` is the platform's record-loss signal, the peer map is the live list.
- **Dropped adverts are never silent**: `parse_txt` / `peer_from_parts` answer an
  `AdvertIgnoreReason` (`missing id`, `missing platform`, `unknown platform`, `invalid proto`,
  `invalid data`, `no address`), the adapter records `IgnoredAdvert { fullname, reason, seen_at_ms }`
  (bounded, one row per fullname, cleared when the advert resolves as a device) and the
  diagnostics report export carries one `cluster_advert` entry per dropped advert. No new DTO
  field, no new screen: `DiagnosticsDto` is unchanged, the reason is in the exported diagnostics
  report (`export_diagnostics`).


## Network word is `local network` — 2026-12-28 (`CLU-01`, issue 516)

Operator correction F9 in v0.1.24: *„F9 WIFI ist auch Quatsch. Kann ja auch ein PC sein. Daher nur
local network."* The cluster copy had named the network `WLAN` / `mDNS` / `Wi-Fi`; the one term is
now **`local network`** — not `WLAN`, not `LAN`, not `mDNS`, and not `Wi-Fi`, because the other
device can be a wired PC. The subtitle keeps the no-server/no-internet promise (CLU-01, PLT-08)
without the discovery mechanism. `TRANSPORT` keeps `Wired` / `Wi-Fi`: that is CLU-01's link class
of the device itself, not the name of the network.

- `screens.cluster.subtitle`: `on local network · no server, no internet` (41 chars — the same
  length as the 2026-12-15 wording, so the 1-line measurement at 390 and the 2-line fit at 320
  above are unchanged).
- `screens.cluster.loading`: `Looking for devices on this local network…`.
- `screens.cluster.emptyNearby`: `No other device on this local network yet.` (271.9 px at 13/400
  in the 326 px row-content box at 390, one 18 px line beside `Scanning`).
- `screens.cluster.trust.lan`: `No server, no account, no internet — both devices are on the
  same local network.`.

## One Devices table, captioned columns, state words — 2026-12-30 (`CLU-01`, `CLU-23`, issues 632–638)

The operator's 2026-12-30 review of the built screen: a device appeared three times (NEARBY,
PAIRED DEVICES, REPLICATION), the wide table printed a caption row over nothing, `pending` was not
wanted, `WHAT TRUST MEANS` was "compleatly over the top", `Wired`/`Wi-Fi` is known to the user and
technical ids are noise. The screen now follows the one-table layout of issue 632:

- **One device table, one row per device.** Section order: notice band (when a session runs) →
  `Devices` → `Leases`; the session's quiet line (`reconnecting cluster`) sits under
  LEASES. The `Devices` section line carries the label on the left and the quorum chip (with its
  `held` / `no quorum` word) and the cluster state word on the right. Rows: this device → paired
  (DTO order) → nearby-only → refused-only → remembered-only (KNOWN); a device appears exactly
  once (a paired peer that is also discovered is one paired row, a refused-only peer that is also
  discovered is one refused row, a remembered entry already listed is skipped).

2026-12-31 (issue 693): the STORE — line is removed from the built screen (operator decision).
- **Columns (wide).** Caption row `DEVICE · ROLE · CONNECTION · STATE · PAIRED` (11/600 uppercase
  `color.text.secondary`, one 16 px line, 8 px above the first row); the caption cells and the row
  slots share one grid definition, the `--cluster-row-columns` layout custom property of
  `theme/base.css` (measured at 1102 px content: 8 / 242 / 121 / 151 / 151 / 151 / 181, gap 16).
  DEVICE = `name · platform` plus an optional second line `this device` / `id d47e`; ROLE = the
  session role word (`Main`, `Mirrored`, `joining`, `lost`, `display only`), `—` in no session;
  CONNECTION = the connection state (the three-bar link indicator of issue 633 lands in the
  follow-up UI card); STATE = the cluster state word, `—` on unpaired rows; PAIRED =
  `paired 27 Dec 2026` / `not paired` / `remembered` / `refused 03:53 · <reason>`; the trailing
  track carries the action and no caption. `role="table"`, `columnheader`, `row` and `cell` make
  the light-DOM rows a table to assistive tech. Compact keeps the `ClusterRowPhone` list with the
  name line `Pixel 8 · phone`, the meta line (`this device` / `paired …` / `not paired` /
  `remembered` / `refused …`) and the state word in the trail; no caption row.
- **`REPLICATION` merges into the STATE column.** Vocabulary `synced` · `syncing` · `degraded` ·
  `error` (lowercase, `screens.cluster.states.*`); the mapping lives in the core and the DTO
  carries `ClusterPairedPeerDto.clusterState` and the aggregate `ClusterStateDto.clusterState`
  (`null` when nothing is paired) — the UI computes no state. Mapping, first match wins:

  | condition | word |
  |---|---|
  | `replication.state == blocked` | `error` |
  | no link (debounced presence of issue 633, 5 s silence) | `degraded` |
  | `replication.state == stale` | `degraded` |
  | `replication.state == pending` or `pendingCount > 0` | `syncing` |
  | `replication.state == current`, `pendingCount == 0`, link live | `synced` |

  The aggregate is the worst of the paired rows (`error` > `degraded` > `syncing` > `synced`).
  No `pending` count, no convergence clock and no wire word (`current`, `pending`, `stale`,
  `blocked`) is rendered; the clock and the count move to the Diagnostics cluster log (issue 639).
  The row's 8 px dot takes the state colour (`success` / `info` / `warning` / `danger`,
  `text.disabled` on unpaired rows) and the word is always present.
- **`WHAT TRUST MEANS` is dropped** (issue 636); the trust model stays in CLU-02/CLU-20/CLU-22 and
  DSN-13 (decision 8 added there). The pairing dialog keeps `Pairing grants trust · unpair revokes
  it` (`pairing.trustLine`) and `Both devices pin each other's key.` (`enterCode.pin`); the row's
  `key pinned` suffix goes (it did not fit the PAIRED track).
- **No transport word** (issue 637): `Wired`, `Wi-Fi`, `Unknown` and the TRANSPORT column copy
  leave the cluster screen; the DTO field stays, the platform word (`laptop` / `phone`) stays in
  the DEVICE cell, and the network keeps the name `local network`.
- **Short id only on a name collision** (issue 638): the display name collision is computed over
  the one device list (exact, trimmed, no case folding); a unique name renders no id, a colliding
  name renders `id <short>` on every row of that name that carries a short id (wide: the DEVICE
  second line, `this device · id d47e` when both apply; compact: appended to the meta line). A
  remembered row carries no short id in the DTO and never invents one.
- **`LEASES`** gains its own caption row in the same style (`Peripheral · Owner · Permit · State`
  on the `--cluster-lease-columns` tracks; the score bars carry their `link score N of 3`
  aria-label instead of a caption).
- **Open items**: the connection indicator (three bars, no `Connect`/`Disconnect`, no
  `not reachable`) is the follow-up UI card (issue 633); the DSN-10 frames are not redrawn
  (Penpot is off), the written record above is the source.

## 2026-12-30 — connection bars on the device rows, no Connect/Disconnect, no `not reachable` (issue 633)

Operator finding 2: the paired row flickered between `not reachable` and `connected` and carried a
manual `Connect` button. The record above (`TRANSPORT` column, "no device-level rating") is
amended for the Cluster screen only; the peripheral scores on `LEASES` and the ride strip stay as
drawn.

- **Auto-connect, no manual connect or disconnect.** A paired peer that is reachable on the local
  network connects without a click; the core redials a dropped link (1 → 2 → 4 → 8 → 15 s cap,
  reset on a successful connection). `Connect` and `Disconnect` both leave the screen; pairing is
  the only switch (CLU-02 / CLU-22). `cluster_connect` / `cluster_disconnect` stay registered in
  the command registry, the screen never calls them.
- **One three-bar indicator for device rows and peripheral scores.** Bars 4 px wide, 2 px gap,
  heights 6 / 10 / 14 px, bottom-aligned, 16 × 14 px box; filled `color.accent.brand`, empty
  `color.text.disabled`; one shared module (`ui/src/lib/linkBars.*`) draws it for the wide
  `CONNECTION` cell, the compact row trail, the `LEASES` score column and the ride strip chips.
  Levels 0–3 on paired rows come from the DTO's `linkLevel` (the cluster link's own measurements
  on the CLU-04 1–3 scale: RTT p95 ≤ 30 ms / loss ≤ 0.5 % / no reconnect in 5 min → 3; ≤ 80 ms /
  ≤ 2 % / at most one reconnect → 2; worse → 1; no link → 0), flagged `wired` when both ends are
  wired. This-device, nearby-only, refused-only and remembered rows show `—` (no link to show);
  compact shows bars on paired rows only. No connection word anywhere: the row's word is the
  `STATE` word of #635.
- **Accessibility.** The bars are `aria-hidden`, the wrapper is `role="img"` with the catalogue
  label `link strength 1|2|3 of 3` / `no link` (device rows) or `link score N of 3` (peripheral
  scores); no rating words, no number other than "N of 3", and the device list is never ordered by
  strength. `CLU-19` and `NFR-55` carry the matching amendment in `docs/requirements.md`.
- **Flicker rule lives in the core, not the UI.** Connected → lost only after 5 s without an
  answered keepalive (`LINK_LOST_SILENCE_MS`), lost → connected on the first answered keepalive;
  the level steps down only after two consecutive 2 s recomputes and up on the first one; level 0
  only by the lost rule. The UI renders the debounced `linkLevel` and `clusterState` and keeps no
  timer; the raw `connected` flag never reaches a row's render signature, so a flapping flag does
  not repaint. A link flap never raises a notice (the 56 px band stays reserved for the CLU-12
  kinds).
- **Requirements:** `CLU-19` last clause amended (three bars on a device row allowed, without a
  word and without a number); `NFR-55` exception added with the five permitted labels.

## 2026-12-30 — cluster members vs. not in the cluster, the big cluster status, link bars only (issue 668)

Design target picture: the comment on issue #668 (2026-12-30). The single flat `Devices` list of
#632 and the per-device sync word of #635 are amended for the Cluster screen; the frames stay
undrawn (Penpot is paused) and this record is the source.

- **#632 (one row per device / one `Devices` table) — changed.** The one flat `Devices` list is
  replaced by two labelled lists: `Cluster members` (one row per entry of the replicated session
  membership table, `session.members[]`) and `Not in the cluster` (this device when its row is not
  in the membership table, paired non-members, nearby-only, refused-only). One row per device
  holds across both lists; a member is never repeated in `Not in the cluster` and a paired
  non-member never appears in `Cluster members`. Remembered peripherals (`session.known`, sensors
  in a member's local store — not cluster peers) leave the device lists and return to their own
  read-only `Remembered` section after `Leases`.
- **#633 (three link bars, no Connect/Disconnect, no `not reachable`, flicker rule in the core) —
  kept.** The bars stay and now also draw on a cluster member row (from the paired peer's
  `linkLevel`; `—` on this device, nearby-only and refused-only rows). The 8 px per-row state dot
  is hidden on both lists and the dot track dropped from the two grids; the core-side debounce
  precedent is extended by the head settle latch (`ClusterStateDto.clusterStatus`).
- **#634 (captioned columns) — changed.** Captions per list: `Device · Role · Connection` for
  `Cluster members` and `Device · Paired · Connection` for `Not in the cluster`; the `State`
  caption and its column are gone. `Leases` captions unchanged. The two wide grids live once in
  `ui/src/theme/base.css` (`--cluster-member-columns`, `--cluster-nonmember-columns`).
- **#635 (one cluster state instead of replication `pending`) — changed.** The aggregate word
  moves from the Devices line to a big cluster status head at the top of the screen, reading ONE
  core-owned field `ClusterStateDto.clusterStatus` (never the raw `clusterState`, which stays in
  the DTO for the Diagnostics cluster log). It prints one of eight settled words — `No session
  yet`, `joining`, `reconnecting cluster`, `no quorum`, `synced`, `syncing`, `degraded`, `error` —
  with a 16 px mark (tone dot, or the shared `.sb-spinner` ring for `joining` / `syncing`) and a
  subline (`roleWord` + the quorum chip; the `no session` caption). The per-device `clusterState`
  word is no longer rendered on the Cluster screen; the row shows the role word and the three bars
  only. `CLU-23` is amended accordingly (one cluster status at the top; per-device sync state only
  in the Diagnostics cluster log) and `CLU-19` notes the member-row bars.
- **#636 (drop `WHAT TRUST MEANS`) — unchanged.** The one trust sentence stays in the pairing dialog.
- **#637 (no transport word) — unchanged.**
- **#638 (short id only on a name collision) — kept.** Collisions are computed over the union of
  both device lists (exact, trimmed, no case fold); remembered rows carry no short id.
- **#639 (Diagnostics cluster log) — unchanged.** It keeps the per-peer replication detail the
  Cluster screen no longer shows. Issue 738 enriches the log's entries (new kinds, causes and
  detail tails); the Diagnostics decision itself is unchanged.
- **Copy:** `screens.cluster.sections` `members` / `notInCluster` / `remembered` (replacing
  `sections.devices`), `status.noSession` / `status.noSessionLine` (replacing `session.empty`),
  `words.priority` / `words.rememberedBy` for the Remembered row meta; `columns.state`,
  `session.quorum.held` and `words.remembered` removed.
- **Tests:** `ui/src/screens/Cluster.test.ts` (word/mark table, empty `clusterStatus` hides the
  head, head node identity while `clusterState` flips, membership split incl. this-device in/out,
  no repetition, remembered placement, collisions across lists, no per-device state word),
  `ui/tests/cluster-css.test.ts` (head tokens, hidden dots, list grid vars, no `@keyframes`),
  `ui/src/fixtures/transport.test.ts` (the two new sets), `ui/e2e/cluster.spec.ts` (six-width gate
  on the two new sets, head, both lists, caption alignment per list, no state word on any row).

## 2026-12-31 — the notice band's resting status line (issue 697)

Operator report: under `syncing` the band was sometimes just a gray box — there should always be
a status, maybe a positive one. The reserved 56 px band (`CLU-12`) is never empty while a session
runs: with no notice open it holds a **resting status line** derived from `dto.clusterStatus` in
the notice row's own anatomy (8 px tone dot + `type.label` 12/600 label in `text.primary`, gap 8),
no severity icon, no action slot, no ring (the head already runs the shared ring for `joining` /
`syncing`, style-guide §11 rule 6).

**One row — notice or resting line, never a stack.** A second persistent row
`.sb-screen-cluster__resting` sits beside `.sb-screen-cluster__notice` in fixed order; the band
toggles `hidden` on the two siblings, so a notice arriving or clearing swaps words only — 56 px
band, 0 px shift (NFR-53 node identity). `band[data-state]` = `notice` | `resting` | `empty`.

| `clusterStatus` | key | string | dot token | tone |
| --- | --- | --- | --- | --- |
| `synced` | `screens.cluster.session.resting.synced` | `Session healthy · all devices in sync` | `--color-status-success` | success |
| `syncing` | `screens.cluster.session.resting.syncing` | `Catching up · changes are on their way` | `--color-status-info` | info |
| `joining` | `screens.cluster.session.resting.joining` | `Joining · the session snapshot is on its way` | `--color-status-info` | info |
| `no quorum` | `screens.cluster.session.resting.noQuorum` | `No quorum · recording continues, writes wait` | `--color-status-warning` | warning |
| `reconnecting` | `screens.cluster.session.resting.reconnecting` | `Reconnecting · the session keeps running here` | `--color-status-warning` | warning |
| `degraded` | `screens.cluster.session.resting.degraded` | `Degraded · a device is behind, data may lag` | `--color-status-warning` | warning |
| `error` | `screens.cluster.session.resting.error` | `Sync error · an exchange with a device failed` | `--color-status-danger` | danger |

An unknown word prints as-is with the neutral dot (`--color-text-disabled`); an empty or
`no session` word while a session exists leaves both rows hidden (`band[data-state="empty"]`).
Without a session the band stays out of the DOM (unchanged). No frame is redrawn — Penpot is
paused since 2026-12-20; this record is the source.

## 2026-12-31 (issue 696) — the pre-ride check's one-line cluster state

The `03 Pre-ride check` and `L02 Ready to ride` compositions now carry one quiet line of the
session's cluster state above the plan (compact) / above the two columns (wide). It is one DOM
block, `.sb-screen-pre-ride-check__cluster`, moved by `applyLayout` — never duplicated — and
rendered from `clusterHeadWords()` (the Cluster screen head's own helper, so the wording cannot
drift): `word · role · quorum chip`, e.g. `Synced · Main · Quorum 1 of 2 · pair`, the chip a
bordered `type.label` 12/600 chip with `data-held` (`false` → warning border) like the head's
`.sb-screen-cluster__quorum-chip`.

- **No session:** the word `No session yet` plus its `noSessionLine` caption, role, chip and the
  two separators hidden — the line grows to the two-line caption; the plan/device blocks sit
  lower by the line's height only.
- **No status dot and no spinner** on this line; the word carries the state (same as the head's
  word, without the head's mark). No `role`/`aria-live` on the block (same as the head).
- **Poll:** the shell's best-effort 100 ms `cluster_state` read (`CLUSTER_POLL_MS`, same cadence
  as the Cluster screen) on the `preRide` route; each answer repaints only this line, the plan and device nodes
  keep their identity.
- **Accessibility:** the two ` · ` separator spans are ordinary visible nodes (not
  `aria-hidden`), so `ariaSnapshot()` of the block reads `Synced · Main · Quorum 1 of 2 · pair`
  at 390 and 1440 (issue 716; before the fix the tree read `syncedMain Quorum 1 of 2 · pair`).
- **Tokens:** word `--color-text-primary` 13/600, role/separators/caption
  `--color-text-secondary`, chip `--color-border-subtle` border and `--color-text-primary`,
  8 px gap to the plan (compact) / 24 px to the grid (wide); no `@media`, no colour literal.
- **Boxes (measured 390 × 844 / 1440 × 900):** the line is 358 × 26 at (16, 88) compact and
  1152 × 26 at (264, 104) wide with a session (`358 × 58` / `1152 × 40` in `no session`); the
  rest of the check and the footer bars are unchanged (details in `ui/README.md`).
- No frame redrawn — Penpot is paused since 2026-12-20; this record is the source.

## 2026-12-31 — one row box for the cluster lists (issue 727)

Every Cluster list row — device wide, device phone, lease, remembered — now shares one box:
`padding-block: var(--space-2)` (8/8), `padding-inline: var(--space-4)` (16, style-guide §4
"list row inset 16"), a 1 px `--color-border-subtle` divider on the row's bottom edge
(`DeviceRow` precedent), min-block-size 56 wide / 64 compact. An action row grows by its density
control only (44 wide → 61, 56 compact → 73). The wide caption row carries the same 16 px inline
inset; the lease caption and wide lease row use the device tables' 16 px column gap; the empty /
scan / row-failure / session-empty lines take the 16 px inset; the compact row-action padding
override (8 px) is removed so the contract button keeps its master 16 px padding at both
densities. The `Remembered` list sits on the shared `.sb-table-surface` block like the other
three lists, and each table card now ends on its last row's bottom edge (the contract `__rule`
is hidden in the lists, the row host draws the divider — recorded conflict; the phone list grid
areas drop the rule row). No Penpot frame is redrawn — Penpot is paused since 2026-12-20; this
record is the source.
- The 16 px inset made the old 53-char empty note (342.1 px) wrap to 52 px in the 326 px compact
  box and broke the issue 499 switch by 18 px → the copy drops the redundant `StatsBiker` (the app's
  own Cluster screen, title `Cluster`, subtitle `on local network · no server, no internet`);
  `local network` is kept per the 2026-12-28 issue 516 record. The "No layout shift" bullet stands
  unchanged: both notes are one 18 px line, 34 px box, at 390.

## 2026-12-31 (issue 736) — the pre-ride cluster is a CLUSTER section below the devices

The one-line cluster state moves below the devices section and gains its own overline, a tone
mark and (wide) a card — superseding the issue 696 placement ("above the plan / above the two
columns", "no status dot and no spinner"). Design source stays the written record (Penpot
paused since 2026-12-20).

- **Placement:** compact body order is `plan → values → mode → devices → cluster` (last block,
  16 px under the devices list — the compact body gap tightened from 24 to 16 px so the check
  still fits the 390 × 844 inset viewport, safe-area test); wide is the third card of the side
  column `plan → devices → cluster` (grid is the layout's only child; same surface card geometry
  as `__devices`). One persistent DOM node, moved by `applyLayout` — never duplicated.
- **Section:** contract `SectionLabel` `Cluster` (new key `screens.preRideCheck.clusterLabel`,
  the `Devices` sibling) over one wrapping flex line: a tone mark (6 px dot on the DeviceRow
  columns; the shared `.sb-spinner` ring for `joining`/`syncing`), the untoned word in the
  DeviceRow name step (`--type-body` 15/600), role, quorum chip, then the `no session` caption.
  The mark is `aria-hidden`; the word always carries the state (§20 rule 3).
- **One tone mapping:** `clusterStatusTone()` in `screens/Cluster.ts` next to `clusterStatusMark`
  (`synced` success; `no quorum`/`reconnecting`/`degraded` warning; `error` danger; else
  neutral). The section carries `data-tone` beside `data-status`; the Cluster head's dot
  selectors switch to `data-tone` from the same helper (visual-neutral, one table).
- **Boxes (measured 390 × 844 / 1440 × 900; remeasured after issue 737's 48 px device rows):**
  compact `default` cluster 597–651 (104 px clear of the footer at 755), `cluster-empty` 597–685
  (70 px clear; the two-line caption ends at 685), document 844; with the safe-area insets
  (32 top + 24 bottom → 788 usable) compact `default` cluster 629–683 and `cluster-empty`
  629–717 (caption bottom 717, 14 px clear of the pinned footer bar at 731), document 844
  (no scroll) on both. The `no session` state is the tight case: the 8 px compact body bottom
  padding is what makes it fit — with the 24 px padding the body was 637 px in the 627 px frame
  (document 854, 10 px scroll, body bottom 741 under the footer); the footer pins unchanged;
  wide `default`
  card 460–548 (88 px, grid 104–548), `cluster-empty` card 460–564 (104 px, grid 104–564),
  `reconnecting` card 460–568 (108 px). The `reconnecting` chip wraps to its own line at 390
  (row 46, section 597–671 without insets).
- No frame redrawn — Penpot is paused since 2026-12-20; this record is the source.

## 2027-01-01 — the Settings entry row is always present with its read state (issue 759)

The `Cluster` row in the DEVICES section of Settings no longer waits for its `cluster_state()`
read to answer: it is always present and names its read state. No frame redrawn — Penpot paused
since 2026-12-20; this record is the source.

- **Always-present entry row:** the row keeps the `cmp / pref-row-phone` (358×48) and
  `cmp / pref-row` (1152×56) boxes; its `data-state` is `pending`, `failed` or `ready` and its
  value is `Checking…` (pending), `Could not read` (failed, in `--color-status-danger`) or the
  answered `N paired · M connected` / `No paired devices` with the optional
  ` · <clusterStatusWord>` suffix. `Paired devices` still hides until its read answers; the
  DEVICES section never hides whole.
- **Failed poll:** a failed `cluster_state` poll flips the row to `failed` (`Could not read`),
  and the next good tick restores the answered value; `retention_state` / `sync_status` keep
  their last values.
- **Boxes (measured 390 × 844 / 1440 × 900):** row 358×48 at 390 and 1152×56 at 1440 in both
  the default and the `cluster-permission` fixture; no clipping, no horizontal overflow; the
  row routes to the Cluster screen, which shows `Could not read the cluster state` + `Retry`
  when the read fails.

## 2027-01-01 — the error status outranks a notice (issue 763)

The Cluster screen's head words are sentence-case display words (the lowercase contract words stay
in `data-status`, `band[data-status]` and the Diagnostics cluster log), and the reserved 56 px band
gives a settled `error` status precedence over an open notice. No frame redrawn (Penpot paused
since 2026-12-20); this record is the source.

- **Head words (`clusterStatus` → display word):** `no session` → `No session yet`; `joining` →
  `Joining` (new key `screens.cluster.status.joining`; `roles.joining` stays the ROLE cell word);
  `reconnecting` → `Reconnecting cluster`; `no quorum` → `No quorum`; `synced` → `Synced`;
  `syncing` → `Syncing`; `degraded` → `Degraded`; `error` → `Error`. `data-status`, `data-mark`
  and `data-tone` keep the raw lowercase word; the pre-ride line inherits the same words
  (`Synced · Main · Quorum 1 of 2 · pair`).
- **Band precedence:** error status row > open notice > resting row > empty. While
  `clusterStatus === "error"` and a notice is open, the resting row
  (`screens.cluster.session.resting.error` = `Sync error · an exchange with a device failed`)
  takes the band; the notice row hides, its label empties and the notice stays queued
  (`band[data-notice]`), returning when the status leaves `error`. Every other status keeps
  notice-first. No new DOM node, no CSS change.
- **Boxes (unchanged; 390 × 844 / 1440 × 900):** head 99 px; band 358 × 56 compact and
  1104 × 56 wide.

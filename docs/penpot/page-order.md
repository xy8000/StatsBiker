# Page order — three columns, one flow read top to bottom

`Page 1`, re-laid 2026-12-13. 146 root boards: 66 phone (390 × 844), 65 laptop (1440 × 900), the
two TV frames (1920 × 1080), `COMPONENTS`, and 12 group headings (`h-<group>`, 32 high).

| column | x | width | gap |
|---|---|---|---|
| **Phone** | 0 | 390 | 24 between frames |
| **Laptop** | 438 | 1440 (TV 1920) | 48 between frames |
| **COMPONENTS** | 2 406 | 2 600 | 48 right of the widest laptop row (the TV) |

Every frame sits in exactly one column, so the page is no longer a set of bands: a group is a heading
plus the phone stack and the laptop stack that hang under it, and both stacks start at the same `y`.

| group | heading y | phone | phone y | laptop | laptop y |
|---|---|---|---|---|---|
| **Home** | 36 | 1 | 92–936 | 1 | 36–936 |
| **Workout** | 936 | 13 | 992–12 252 | 5 | 936–5 628 |
| **Ride** | 12 252 | 14 | 12 308–24 436 | 18 | 12 252–29 268 |
| **Summary** | 29 268 | 1 | 29 324–30 168 | 2 | 29 268–31 116 |
| **History** | 31 116 | 4 | 31 172–34 620 | 3 | 31 116–33 912 |
| **Settings** | 34 620 | 7 | 34 676–40 728 | 6 | 34 620–40 260 |
| **Cluster** | 40 728 | 13 | 40 784–52 044 | 21 | 40 728–60 448 |
| **Sync** | 60 448 | 6 | 60 504–65 440 | 2 | 60 448–62 568 |
| **Export** | 65 440 | 4 | 65 496–68 944 | 5 | 65 440–70 132 |
| **Diagnostics** | 70 132 | 3 | 70 188–72 768 | 2 | 70 132–71 980 |
| **TV** | 72 028 | — | — | 2 | 72 108–74 316 |
| **Components** | 36 | — | — | — | 92–4 692 |

The two TV frames keep their own small group at the bottom of the laptop column, under their own
heading, and were not deleted: the TV never starts a session, it mirrors one driven from the laptop
or phone.

## Verification of this pass

- **134 frames moved by setting page `x`/`y` only**, in 15 blocks of 8–9, each block read back
  before the next was sent (the interrupted pass had left no frame in its target column — every one
  of the 134 had a new coordinate).
- Pairwise bounding-box check over all **146** roots: **0 overlaps**. Nearest seam is one 0 px edge
  (Workout phone stack → the `Ride` heading at `12 252`), where the phone column is the taller of the
  two; every other group boundary clears its neighbour.
- Every box kept its `w × h`: the size multiset is unchanged — 64 × `390×844`, 1 × `390×1100`,
  1 × `390×340`, 63 × `1440×900`, 1 × `1440×1172`, 1 × `1440×760`, 2 × `1920×1080`,
  1 × `2600×4600`, plus the 12 new `32`-high heading texts. No frame was resized.
- Children untouched: on 10 sampled frames (`01 Home`, `L03 Ride`, `05 Summary`, `L12 History`,
  `09 Settings`, `DSN-10 · Cluster — laptop`, `L10 Sync`, `DSN-11 · File — laptop`,
  `DSN-09 · Diagnostics — phone`, `TV2 Workout`) the direct child counts match the pre-move counts
  and the first child still sits at its old local offset (`16,16`, `0,0`, TV `96,72`).
- **70 interactions · 0 dangling** (61 in the phone half, 9 in the laptop half), every destination
  id resolved against the 146 roots.
- New extent **5 006 × 74 316** (was `11 856 × 64 524`): 6 848 px narrower, because the old band
  layout spread rows sideways; 9 792 px taller.

## History — the band layout this replaced


## Why this order

The mobile and laptop bands follow the same sequence, so a reader can compare the two
platforms line by line: **first run → home/workouts → choose workout → pre-ride check →
ride → summary → history → settings / pairing / sync**. `08 Setup` / `L06 Setup` open the
band because setup is the launch gate — it shows once, before the rider can reach anything
else. `09 Settings` / `L07 Settings` close it because settings are reached from a running
app, not from the first run, and pairing and sync hang off that screen.

`11 Notice dialog` and `L09 Notice rail` sit in the **ride** group: the phone dialog only exists
over a ride, and its backdrop is the gauge at `INTERVAL 6 / 7`; `L09` is the laptop's rail state on
the same ride, with no backdrop at all. That is also where the `DSN-03` notice states belong, and
they follow it.

The DSN band repeats the mobile band's order and puts each feature's frames beside the
screen they describe, in the order the state is reached — never sorted by DSN number:

| DSN group | Beside | Reached as |
|---|---|---|
| `DSN-04` workout detail | `02 Choose workout` | library tile → detail → adjust repeats → adjust duration → hands to the pre-ride check |
| `DSN-02` connection loss | `04 Workout (gauge)` / `07 Free ride` | drop → reconnecting → gap kept → screen locked |
| `DSN-03` notices | `11 Notice dialog` | first tone at warm-up → icon → dialog → recoverable → resolved |
| `DSN-05` summary states | `05 Summary` | summary in the screen, then the blocks and zone sheets drilled from it |
| `DSN-01` pairing | `10 Pair device` | scan → nearby list and role → nothing found → failed → devices table → laptop add device |
| `DSN-07` sync states | `12 Sync` / `L10 Sync` | queue state → conflict → failed upload → disconnect → credential rejected → audit log |
| `DSN-08` athlete and settings | `09 Settings` / `L07 Settings` | athlete values and zones → an estimate from age → permissions → data, retention, backup and rollback |
| `DSN-09` diagnostics and the connection log | `09 Settings` / `05 Summary` / `L04 Summary` | build and capabilities → the last ride's log → its traffic → export; no ride yet is its own state |

`DSN-01` is last in the DSN band even though pairing happens early in a rider's life, because
the screen it belongs to — `10 Pair device` — is the last-but-one screen of the mobile band
and the page must not jump backwards. Pairing is a settings action that the first run also
links to; the states live with the screen, not with the calendar.

**TV goes at the very bottom.** The TV never starts anything: `TV1 Connect` says *"Press
Connect on your remote · session appears here"* and *"Managed from your laptop or phone"*.
It is an output of a session the phone or laptop drives, so it reads after the flow that
produces it. Putting it at the top would make the page open on a screen that cannot be the
first thing a rider touches.

## A1 · Mobile — first run — y 0 … 844

Setup is the launch gate: shown once, before anything else.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `08 Setup` | 0 | 0 | 390×844 |

## A2 · Mobile — home — y 1100 … 1944

Home is the only screen with both ride entry points: Start workout and Free ride.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `01 Home` | 0 | 1100 | 390×844 |

## A3 · Mobile — choose workout — y 2200 … 3044

Reached from Home > Start workout.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `02 Choose workout` | 0 | 2200 | 390×844 |

## A4 · Mobile — pre-ride check — y 3300 … 4144

Reached from the picked workout; devices must read Ready before Start.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `03 Pre-ride check` | 0 | 3300 | 390×844 |

## A5 · Mobile — ride — y 4400 … 6168

Two ride variants from Home plus the in-ride notice overlay.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `04 Workout (gauge)` | 0 | 4400 | 390×844 |
| 2 | `07 Free ride` | 414 | 4400 | 390×844 |
| 3 | `11 Notice dialog` | 0 | 5324 | 390×844 |

## A6 · Mobile — summary — y 6400 … 7244

Shown when the ride ends, one tap before History.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `05 Summary` | 0 | 6400 | 390×844 |

## A7 · Mobile — history — y 7500 … 8344

Every finished ride lands here; the ring back to Home.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `13 History` | 0 | 7500 | 390×844 |

## A8 · Mobile — settings, pairing, sync — y 8600 … 10 368

From Settings: paired devices, then the Intervals.icu link.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `09 Settings` | 0 | 8600 | 390×844 |
| 2 | `10 Pair device` | 414 | 8600 | 390×844 |
| 3 | `12 Sync` | 0 | 9524 | 390×844 |

## B1 · Laptop — first run — y 10 700 … 11 600

Same one-time setup gate as the phone.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `L06 Setup` | 0 | 10 700 | 1440×900 |

## B2 · Laptop — workouts (entry) — y 11 800 … 12 700

The laptop has no Home; Workouts is the library that starts the flow.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `L01 Workouts` | 0 | 11 800 | 1440×900 |

## B3 · Laptop — ready to ride — y 12 900 … 13 800

Reached from the picked workout; the plan is confirmed here.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `L02 Ready to ride` | 0 | 12 900 | 1440×900 |

## B4 · Laptop — ride — y 14 000 … 15 880

Workout ride, free ride, and the in-ride notice state.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `L03 Ride` | 0 | 14 000 | 1440×900 |
| 2 | `L05 Free ride` | 1488 | 14 000 | 1440×900 |
| 3 | `L09 Notice rail` | 0 | 14 980 | 1440×900 |

## B5 · Laptop — summary — y 16 100 … 17 000

Summary, then its detail breakdown in one tap.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `L04 Summary` | 0 | 16 100 | 1440×900 |
| 2 | `L11 Summary details` | 1488 | 16 100 | 1440×900 |

## B6 · Laptop — history — y 17 200 … 18 100

Finished rides, newest first.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `L12 History` | 0 | 17 200 | 1440×900 |

## B7 · Laptop — settings, devices, sync — y 18 300 … 20 180

Devices (roles, pairing) sits beside Settings; Sync is the Intervals.icu link.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `L07 Settings` | 0 | 18 300 | 1440×900 |
| 2 | `L08 Devices` | 1488 | 18 300 | 1440×900 |
| 3 | `L10 Sync` | 0 | 19 280 | 1440×900 |

## C1 · DSN-04 workout detail → `02 Choose workout` — y 20 500 … 24 172

Library tile > detail > adjust repeats or duration > hands to the pre-ride check.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-04 · Planned — one tap to detail` | 0 | 20 500 | 390×844 |
| 2 | `DSN-04 · Detail — phone` | 414 | 20 500 | 390×844 |
| 3 | `DSN-04 · Detail — repeat 4` | 0 | 21 424 | 390×844 |
| 4 | `DSN-04 · Detail — duration capped` | 414 | 21 424 | 390×844 |
| 5 | `DSN-04 · Pre-start — plan agrees` | 0 | 22 348 | 390×844 |
| 6 | `DSN-04 · Detail — laptop` | 0 | 23 272 | 1440×900 |

## C2 · DSN-02 connection loss → `04 Workout (gauge)` / `07 Free ride` — y 24 400 … 29 052

Drop > reconnect > gap kept > screen locked; the laptop mirrors the same states.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-02 · Stale — phone workout` | 0 | 24 400 | 390×844 |
| 2 | `DSN-02 · Reconnect — phone workout` | 414 | 24 400 | 390×844 |
| 3 | `DSN-02 · Gap token — phone stats` | 0 | 25 324 | 390×844 |
| 4 | `DSN-02 · Stale — phone free ride` | 414 | 25 324 | 390×844 |
| 5 | `DSN-02 · Locked — ride continues` | 0 | 26 248 | 390×844 |
| 6 | `DSN-02 · Stale — laptop ride` | 0 | 27 172 | 1440×900 |
| 7 | `DSN-02 · Reconnected — laptop ride` | 1488 | 27 172 | 1440×900 |
| 8 | `DSN-02 · Stale — laptop free ride` | 0 | 28 152 | 1440×900 |

## C3 · DSN-03 notices → `11 Notice dialog` — y 29 300 … 32 972

Warm-up tone/icon first, then icon, dialog, recoverable, resolved, then the laptop rails.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-03 · Warm-up — tone and icon` | 0 | 29 300 | 390×844 |
| 2 | `DSN-03 · Notice icon — phone gauge` | 414 | 29 300 | 390×844 |
| 3 | `DSN-03 · Notice dialog — phone` | 0 | 30 224 | 390×844 |
| 4 | `DSN-03 · Recoverable — phone` | 414 | 30 224 | 390×844 |
| 5 | `DSN-03 · Resolved — phone` | 0 | 31 148 | 390×844 |
| 6 | `DSN-03 · Rail — laptop ride` | 0 | 32 072 | 1440×900 |
| 7 | `DSN-03 · Rail — three notices` | 1488 | 32 072 | 1440×900 |

## C4 · DSN-05 summary states → `05 Summary` — y 33 200 … 34 044

The summary content lives in `05 Summary` itself; only the two drill-down sheets remain as
DSN frames. `DSN-05 · Summary — phone` (x = 0) was merged into `05 Summary` on 2026-12-09 —
devices chips, the `ZONES` section label and the Zones tile now sit in the screen's 640–756
band, and its zone bar was rebuilt with seven segments — and the duplicate was deleted.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-05 · Blocks sheet — phone` | 414 | 33 200 | 390×844 |
| 2 | `DSN-05 · Zones — phone` | 828 | 33 200 | 390×844 |

## C5 · DSN-01 pairing → `10 Pair device` — y 34 300 … 37 048

Scan > nearby list and role > nothing found > failed > devices table > laptop add device.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-01 · Pair — scanning` | 0 | 34 300 | 390×844 |
| 2 | `DSN-01 · Pair — nearby and role` | 414 | 34 300 | 390×844 |
| 3 | `DSN-01 · Pair — nothing found` | 0 | 35 224 | 390×844 |
| 4 | `DSN-01 · Pair — failed` | 414 | 35 224 | 390×844 |
| 5 | `DSN-01 · Devices — roles and states` | 0 | 36 148 | 1440×900 |
| 6 | `DSN-01 · Add device — laptop` | 1488 | 36 148 | 1440×900 |

## C6 · DSN-07 sync states → `12 Sync` / `L10 Sync` — y 37 200 … 39 044

The sync screens carry the states in place; only the modal and the log need their own frames,
in the order the rider meets them: conflict on the metadata row, the failed upload with its
next attempt, disconnect with the queue it leaves behind, the rejected credential, and the log
that records all of it.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-07 · Conflict — phone` | 0 | 37 200 | 390×844 |
| 2 | `DSN-07 · Upload failed — retry and repair — phone` | 414 | 37 200 | 390×844 |
| 3 | `DSN-07 · Disconnect — queue — phone` | 828 | 37 200 | 390×844 |
| 4 | `DSN-07 · Audit log — laptop` | 1488 | 37 200 | 1440×900 |
| 5 | `DSN-07 · Credential rejected — phone` | 0 | 38 200 | 390×844 |

## C7 · DSN-08 athlete and settings → `09 Settings` / `L07 Settings` — y 39 400 … 42 300

Settings carries the values and the entries; the three phone screens and two laptop screens
hold what does not fit the list: the zones derived from max HR, the permission rows, and the
data surface with retention, migration, rollback and the outbound stance. Both clients get the
same two detail surfaces; the phone has the third because permissions are a full screen there.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-08 · Heart-rate zones — phone` | 0 | 39 400 | 390×844 |
| 2 | `DSN-08 · Permissions — phone` | 414 | 39 400 | 390×844 |
| 3 | `DSN-08 · Data & privacy — phone` | 0 | 40 400 | 390×844 |
| 4 | `DSN-08 · Heart-rate zones — laptop` | 0 | 41 400 | 1440×900 |
| 5 | `DSN-08 · Data & privacy — laptop` | 1488 | 41 400 | 1440×900 |

## C8 · DSN-09 diagnostics and the connection log — y 42 700 … 45 544

Diagnostics is one screen with sections, not tabs: build and schema, storage, the capability
matrix and the way into the logs. The connection log exists once per ride and gets one frame
per client; the fourth state is the log before any ride. Export sits on the screen itself so
the report is always one tap from the facts it contains.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-09 · Diagnostics — phone` | 0 | 42 700 | 390×844 |
| 2 | `DSN-09 · Diagnostics — laptop` | 1488 | 42 700 | 1440×900 |
| 3 | `DSN-09 · Connection log — phone` | 0 | 43 700 | 390×844 |
| 4 | `DSN-09 · Connection log — laptop` | 1488 | 43 700 | 1440×900 |
| 5 | `DSN-09 · No ride logged — phone` | 0 | 44 700 | 390×844 |

## D1 · TV — y 45 600 … 46 680

Last: the TV never starts a session, it mirrors one driven from laptop or phone.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `TV1 Connect` | 0 | 45 600 | 1920×1080 |
| 2 | `TV2 Workout` | 1968 | 45 600 | 1920×1080 |

## E · CAP-04 data surfaces — y 50 000 … 54 444

Two groups, both reached from a screen that already existed: the ride's own actions hang off
`13 History`, the data settings hang off `DSN-08 · Data & privacy`. Read left to right, the
action first and the state it produces second.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-06 · Ride actions — phone` | 0 | 50 000 | 390×844 |
| 2 | ~~`DSN-06 · Trim — laptop`~~ | 0 | 50 900 | 1440×900 — **deleted 2026-12-12** |
| 3 | `DSN-06 · Duplicate ride — laptop` | 1488 | 50 900 | 1440×900 |
| 4 | `DSN-06 · Merged ride — laptop` | 0 | 51 800 | 1440×900 |
| 5 | `DSN-08 · Retention — laptop` | 1488 | 51 800 | 1440×900 |
| 6 | `DSN-08 · Backup & restore — laptop` | 0 | 52 700 | 1440×900 |
| 7 | `DSN-08 · Delete old rides — laptop` | 1488 | 52 700 | 1440×900 |
| 8 | `DSN-08 · Retention — phone` | 0 | 53 600 | 390×844 |
| 9 | `DSN-08 · Backup & restore — phone` | 414 | 53 600 | 390×844 |
| 10 | `DSN-08 · Delete old rides — phone` | 828 | 53 600 | 390×844 |

The phone row holds three frames because the pair is policy → confirmation → backup: the
retention screen and its confirmation sit together, the backup screen closes the row.

## F · CAP-01 and CAP-02 states — y 55 400 … 56 300

Three laptop frames, one row, in the order the state is reached: the device table's fault state before
Start, a source switch inside a ride, and the ERG setpoint machine on that same ride. None has a route of
its own — each is a variant of `DSN-01 · Devices — roles and states` or `L03 Ride` built from the same
masters, so the header, the nav rail, the ride bar and the device chips sit on the same pixels as the
screen they extend.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-01 · Device fault — laptop` | 0 | 55 400 | 1440×900 |
| 2 | `DSN-01 · Source switch — laptop ride` | 1 488 | 55 400 | 1440×900 |
| 3 | `DSN-03 · Setpoint — laptop ride` | 2 976 | 55 400 | 1440×900 |

Read left to right as one attempt: what the trainer cannot do → what the rider may change mid-ride → how
the ERG target is driven when it is not taken.

## Not in the flow

| board | x | y | why it stays |
|---|---|---|---|
| `COMPONENTS` | −2 600 | 0 | the 38 masters; a library, not a screen |
| `MARKER — MCP edits land here` | −2 600 | −200 | canary for edits that land at the origin |

Both sit at negative `x`, left of every band, and were not touched.

## The rule for the next frame

**Insert beside its screen, never at the origin.** `(0, 0)` is `08 Setup` — a new frame
dropped there lands on the first screen of the flow and hides it.

1. Find the screen the frame belongs to by name (`01 Home`, `03 Pre-ride check`,
   `DSN-02 …`) and open that group's band.
2. If the last row of the group has a free column (phones: `x = 414` empty; laptops and TV:
   `x = 1488` / `1968` empty), put it there at the same `y` as its row.
3. Otherwise add a row directly under the group's last row at
   `y = last row y + row height + 80`, and push every band below down by
   `row height + 80`, keeping their starts on multiples of 100.
4. Never widen a band sideways past two columns and never resize a frame to fit — a frame
   that does not fit its column gets a row of its own.
5. After any insert, re-run the pairwise bounding-box check over all root boards and the
   band-containment check over the board list; an insert that overlaps a neighbour is not
   finished.

## Verification of this pass

- 55 boards moved by setting page `x`/`y`; all 55 read back at the coordinates listed above.
- Pairwise bounding-box check over all 57 root boards: **0 overlaps**.
- Band containment check: every frame lies inside its own band's `y` range — **0 outside**.
- `penpot.root.children.length` was read twice, 10 s apart, at 57 before the first move, and
  is 57 after.
- One export per band, content unchanged: `01 Home` (A), `L02 Ready to ride` (B),
  `DSN-04 · Detail — phone` (C), `TV2 Workout` (D).

### 2026-12-09 — DSN-07 added

- 5 frames appended as group C6 (row 37 200: three phones + the audit-log laptop; row 38 200:
  the credential frame), the TV band moved from 37 400 to 39 400 and left otherwise untouched.
- Pairwise bounding-box check over all 63 root boards: **0 overlaps** (`COMPONENTS` touches
  `01 Home`, `02 Choose workout` and `08 Setup` at exactly `x = 0`, zero-width intersection).
- Band containment check: every frame inside its band's `y` range — **0 outside**; page extent
  3 888 × 40 480.
- `penpot.root.children.length` 63 before and after the moves.

### 2026-12-10 — DSN-08 and DSN-09 added

- DSN-08 (group C7, 5 frames) added at 39 400 / 40 400 / 41 400; DSN-09 (group C8, 5 frames)
  added at 42 700 / 43 700 / 44 700, the TV band moved from 42 700 to 45 600 and left otherwise
  untouched.
- Pairwise bounding-box check over all 72 root boards: **0 overlaps**.
- Band containment check: every frame inside its band's `y` range — **0 outside**; page extent
  3 888 × 46 680.
- `penpot.root.children.length` 72 boards after the insert (73 with the root frame); three new
  masters on `COMPONENTS` — `cmp / log-row`, `cmp / log-row-wide`, `cmp / cap-row-wide`.

### 2026-12-11 — CAP-04 data surfaces (band E)

- 10 frames appended as band E: row 50 000 (2 phones), 50 900 and 51 800 (2 laptops each),
  52 700 (2 laptops), 53 600 (3 phones). Nothing below moved — nothing was there.
- Pairwise bounding-box check over all 97 root boards: **0 overlaps**. The first pass had one:
  `DSN-06 · Trim — laptop` (1440 wide, `x 0`) and `DSN-08 · Backup & restore — phone` (390
  wide) were both at `y 50 900`; the two phone frames of the last row moved to `y 53 600`
  (`x 0 / 414 / 828`) and the check came back clean.
- A stray root text `Open settings ›` (160×16 at `0, 0`, a builder's scratch) was removed in the
  same pass; it was the only non-board child on the page and it overlapped `08 Setup`.
- Band containment check: all 10 new frames inside `50 000 … 54 444` — **0 outside**; page
  extent `7 926 × 54 444` (the width is `DSN-10`'s five-column failover row, unchanged).
- `penpot.root.children.length` 88 before the batch, 97 after (10 added, 1 junk removed).
- One export per frame, read back after the last edit to each: all ten listed in
  `dsn-06-history-actions.md`, plus `L11 Summary details` and both `DSN-08 · Data & privacy`
  frames after their text edits.

### 2026-12-11 (night) — CAP-01 device states, CAP-02 window and split

- 3 frames appended as band F, one row at `y 55 400`, three laptop columns; nothing below moved
  (the page ended at 54 444).
- Pairwise bounding-box check over all 100 root boards: **0 overlaps**; band containment: all three
  inside `55 400 … 56 300`; page extent `7 926 × 56 300`.
- Three stray 1×1 `cc-caption` texts at `(0, 0)` — debris from plugin `createText` calls that failed
  before the shape was re-parented — were removed in the same pass. `penpot.root.children.length`
  is 100 and every child is a board.
- Edits to existing frames: `L03 Ride` (window switch in the ride bar's right slot, `Split` in the
  bottom bar, the manual split row inserted in the interval list), `04 Workout (gauge)` (`Split`
  between the stats and the bar, set `layoutChild.absolute` so the frame's flex column does not
  reflow it), `DSN-01 · Devices — roles and states` (`ERG regulates on Kickr V5 · Assioma records
  only` — the old line had the meter regulating, which DEV-04 forbids), `laps → intervals` in
  all eight `DSN-11` export frames, and the three phone notice frames that now carry the
  `NTC-01` fields.
- **Corrected 2026-12-14 (`t_6a7b62ad`):** the two `Split` edits recorded above are not in the
  file — a child-by-child read of all 167 roots finds 0 `Split` controls on `L03` and `04` (`04`'s
  bar is `bottom-bar-2`, `Next` 132 · `Pause` 200; `L03`'s is `Pause` 168×48 at `32,20` + `Next`
  144×48 at `400,20`). The operator withdrew `LIVE-05` the same day (no block split; `Next` only,
  `WKT-12`); the split leftovers (the interval-list rows on ten laptop frames including `DSN-15 ·
  Scale at min — laptop`, the parity sentence and the `Foundations` copy) were removed in
  `t_fc55c07f` (170 roots, 626 interactions, 0 `Split` text strings, 0 `split-*` shapes).
- Exports read back after the last edit: the three band-F frames, `L03 Ride`, `04 Workout (gauge)`,
  `DSN-01 · Devices — roles and states`, `DSN-11 · Export — phone` and `- laptop`, `11 Notice
  dialog` and `DSN-03 · Recoverable — phone`.

## G · DSN-13 pairing and cluster semantics — y 57 500 … 59 300

The band below `F` was empty from 56 300 down; six frames take it in two rows — three phone columns
at `57 500` and three laptop columns at `58 400`. `DSN-13 · Pair a device — phone` was the shell
left at `0, 57 500` by the run that died at 03:31; it stays where it was and grew its card in place.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-13 · Pair a device — phone` | 0 | 57 500 | 390×844 |
| 2 | `DSN-13 · Enter the code — phone` | 414 | 57 500 | 390×844 |
| 3 | `DSN-13 · Incompatible peer — phone` | 828 | 57 500 | 390×844 |
| 4 | `DSN-13 · Trusted devices — laptop` | 0 | 58 400 | 1440×900 |
| 5 | `DSN-10 · No eligible Main — laptop ride` | 2 976 | 58 400 | 1440×900 |
| 6 | `DSN-10 · Cluster — reconverged — laptop` | 4 464 | 58 400 | 1440×900 |

- Frames 4–6 leave the 1 488 column of their row empty on purpose: `Trusted devices` and the ride
  are 1 440 wide, and a fourth 1 440 column would end at 7 344 with the pasted clones' shadows
  crossing the right frame's left edge. Empty columns cost nothing; overlaps cost an export.
- Pairwise bounding-box check over all 107 content boards: **0 overlaps**; every frame inside
  `57 500 … 59 300`; page extent `7 926 × 59 300`.
- `penpot.root.children.length` is 108, of which one is `COMPONENTS` and 107 are frames; no stray
  `(0, 0)` shape was left behind (two `createText` calls failed mid-build: one shape was re-parented
  into its frame, one was removed).
- Edits to existing frames: `DSN-13 · Pair a device — phone` (card 358×272 → 352, title 24 → 20,
  subtitle shown at 12/400, five card texts, `WHAT PAIRING DOES`), `DSN-10 · Cluster — phone`
  (header 20/600 + 12/400), `DSN-10 · Cluster — reconverged — laptop` (cloned from
  `DSN-10 · Cluster — laptop`: subtitle, the tablet's role and state in both tables, the replication
  rows, the HR strap's `●○○`, one caption line).
- Exports read back after the last edit: all six frames.

### 2026-12-12 — two more cluster states in band G

`DSN-10 · Cluster — no quorum — laptop` at `1 488, 58 400` and `DSN-10 · Cluster — read-only ride —
laptop ride` at `5 952, 58 400` take the two columns that band G left free (frames 4–6 skip `1 488`) and
the last free column of the laptop row. Both are clones moved as a board (`+1 488 / +10 800` and
`+2 976 / 0`); every child kept its page-absolute coordinates, which is what made the move a one-line
change instead of a re-lay.

- Band G laptop row now reads `0 · Trusted devices`, `1 488 · no quorum`, `2 976 · No eligible Main`,
  `4 464 · reconverged`, `5 952 · read-only ride`; the phone row at `7 536` is untouched and no 1440
  column ends beyond `7 392`.
- Page: **111 root children — `COMPONENTS` + 110 boards**; 0 overlaps; extent `10 526 × 59 300`.
  `DSN-10` is now ten boards: six at `47 600` and four at `58 400`.
- Exports read back after the last edit: `no quorum`, `read-only ride`, `Cluster — laptop`,
  `Cluster — failover`, `Cluster — reconverged`, `Cluster — phone`.

### 2026-12-12 — the export file sheet (`DSN-11 · File — laptop`)

One board, `5 952, 48 700`, 1440 × 900, in the **fifth column of the `DSN-11` laptop row** at
`48 700` (that row already holds four 1440 frames at `0 / 1 488 / 2 976 / 4 464` and ends at
`5 904`, so 48 px stand between it and this one). It is the row's only free space: a new row would
have to open at `49 680` and collide with band E at `50 000`.

That breaks the two-column rule for bands, deliberately and in the same way `DSN-10`'s failover row
already does (six frames in a row, out to `7 926`): 1 440-wide frames do not fit two to a band, and
nothing below moved. The page extent is unchanged — `7 926 × 59 300` — so the board adds no width
beyond what `DSN-10 · Cluster — phone` already set.

- `penpot.root.children.length` **109**, all boards, no stray shape.
- Pairwise bounding-box check over all 109 root boards: **0 overlaps**.
- Export read back after the last edit (the board was re-cut once, for the fifth row and the
  corrected section pitch).
- The board carries no `nav-rail` and no `back`: it is a contract sheet, not a screen — see
  `dsn-11-export.md`'s last section for why.

## H · DSN-10 cluster states — y 58 400 … 60 140

The row added beside band G is one laptop row of eight, out to `11 856`, and the parity sheet
closes it a row below. The eight columns already stood at a 48 px gutter; only the parity sheet moved
(0, 59 300 → 0, 59 380), so it no longer touches the row above.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-13 · Trusted devices — laptop` | 0 | 58 400 | 1440×900 |
| 2 | `DSN-10 · Cluster — no quorum — laptop` | 1 488 | 58 400 | 1440×900 |
| 3 | `DSN-10 · No eligible Main — laptop ride` | 2 976 | 58 400 | 1440×900 |
| 4 | `DSN-10 · Cluster — reconverged — laptop` | 4 464 | 58 400 | 1440×900 |
| 5 | `DSN-10 · Cluster — read-only ride — laptop ride` | 5 952 | 58 400 | 1440×900 |
| 6 | `DSN-10 · Cluster — proposal — laptop` | 7 440 | 58 400 | 1440×900 |
| 7 | `DSN-10 · Cluster — claim conflict — laptop` | 8 928 | 58 400 | 1440×900 |
| 8 | `DSN-10 · Cluster — restored — laptop` | 10 416 | 58 400 | 1440×900 |
| 9 | `DSN-10 · Parity — laptop` | 0 | 59 380 | 1440×760 |

## I · DSN-10 link and ride states — y 60 500 … 62 324

Ten frames that arrived as one ragged row at `69 200` — phones at `6 000 / 6 480 / 6 960 / 7 440`
(90 px apart, off the 414 grid) and a 1 098 px hole before the two ride states. Re-cut as the phone
row over the laptop row, on the page's own grid: phones at `0 / 414 / 828 / 1 242`, laptops at
`0 / 1 488 / 2 976 / 4 464 / 5 952 / 7 440`.

| # | frame | x | y | size |
|---|---|---|---|---|
| 1 | `DSN-10 · Cluster — link step — phone` | 0 | 60 500 | 390×844 |
| 2 | `DSN-10 · Cluster — controller change — phone` | 414 | 60 500 | 390×844 |
| 3 | `DSN-10 · Cluster — peripheral lost — phone` | 828 | 60 500 | 390×844 |
| 4 | `DSN-10 · Cluster — pairing request — phone` | 1 242 | 60 500 | 390×844 |
| 5 | `DSN-10 · Cluster — link step — laptop` | 0 | 61 424 | 1440×900 |
| 6 | `DSN-10 · Cluster — controller change — laptop` | 1 488 | 61 424 | 1440×900 |
| 7 | `DSN-10 · Cluster — peripheral lost — laptop` | 2 976 | 61 424 | 1440×900 |
| 8 | `DSN-10 · Cluster — pairing request — laptop` | 4 464 | 61 424 | 1440×900 |
| 9 | `DSN-10 · Record only — laptop ride` | 5 952 | 61 424 | 1440×900 |
| 10 | `DSN-10 · Cluster — peer catching up — laptop ride` | 7 440 | 61 424 | 1440×900 |

### 2026-12-12 — the lower bands re-spaced

`DSN-10 · Cluster — proposal / claim conflict / restored` (7 440 / 8 928 / 10 416 at `58 400`),
`DSN-10 · Parity` (0, `59 300`) and the ten frames at `69 200` were laid edge to edge: parity touched
the row above at 0 px, the phone block at `6 000` sat off the 414 grid 90 px apart, and a 1 098 px
hole split the row. The gutter rule applied here is the page's own: **48 px between two 1 440-wide
frames and between two rows of a band, 24 px between two 390-wide frames, and more than that between
bands** (here 360 px, `60 140` → `60 500`).

- 11 boards moved by setting page `x`/`y` only; read back at the coordinates above.
- Per-band minimum gap: H **48**, I **48** (laptops) / **24** (phones); between bands 360.
- Pairwise bounding-box check over all 127 root boards: **0 overlaps**; every box kept its `w × h`
  (`DSN-10 · Parity — laptop` 1440 × 760, all others 1440 × 900 / 390 × 844).
- Bands A–G untouched — no frame above `y 58 400` changed coordinate. Page extent `11 856 × 62 324`
  (was `11 856 × 70 100`): the void under `60 140` closed.
- `penpot.root.children.length` 127 before and after. Known, documented exceptions left alone:
  `COMPONENTS` touches the band-A left edge at `x = 0` (zero-width, 0.00016 px in the box maths),
  and the phone-over-laptop rows of G start 56 px apart.

### 2026-12-12 — band E rows re-spaced

Band E's rows sat flush: `50 900 / 51 800 / 52 700 / 53 600`, 900-high frames, so three row seams
were **0 px** — closer than the 48 px row gutter the I-band pass set. Rows 3–5 moved down by 48, 96
and 144 px: `51 848`, `52 796`, `53 744`; rows 1–2 (`50 000`, `50 900`) did not move. Every E seam now
reads 48 px, the phone row ends at `54 588`, and band F at `55 400` is untouched (812 px clear).

- 7 frames moved by setting page `y` only; no frame resized, no child re-parented (a moved frame's
  header still sits at frame `+16`).
- Band E: `9` frames, min row gap `24` (phones), min stack gap `48` (was `0`). Page-wide overlaps
  **0**; root count 127 unchanged.

### 2026-12-12 — band J, the paused ride

Four frames under `DSN-14`: phones at `0 / 414, 62 700` (390 × 844), laptops at `0 / 1 488,
63 624` (1440 × 900). The phone row sits 80 px under the 844-high row above, the laptop row
80 px under the phone row, and the band starts 376 px under band I's last bottom (`62 324`) —
above the 320 px band gap and on a multiple of 100. The band's own width is 2 928, the laptop
two-column extent; page roots **128 → 132**, page height **64 524**.

- 4 frames added by clone-and-move; no frame above `y 62 700` moved.
- Pairwise bounding-box check over the 132 roots: **0 overlaps**; the nearest seam is 80 px
  (phone row → laptop row), the nearest band seam 376 px.

Two free-ride phones were added beside them on 2026-12-12 (`DSN-14 · Paused — phone free ride` at
`828, 62 700` and `· Resuming — phone free ride` at `1 242, 62 700`, both 390 × 844, cloned from
`07`): the phone row is now four across, inside the band's 2 928 laptop extent, so width and height
do not move. Page roots **132 → 134**, pairwise overlap over the 134 roots **0**.




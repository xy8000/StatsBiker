# Explanatory-text sweep — 2026-12-12

Rule applied: text carries only what the visual cannot — units, counts, names,
states, error reasons. A sentence that explains the screen or addresses the
reader is a defect.

Scope: page `Page 1`, 118 roots, 6381 text nodes, 1424 unique strings, 773 with
two or more words, 428 prose-bearing strings reviewed.

Reason codes: **shows** restates what the visual shows · **reader** instructs or
addresses the reader · **why** explains mechanism, provenance or UI behaviour ·
**dup** repeats a state the row already carries.

## Removed — 73 nodes, 58 unique strings, 41 frames

### 08 Setup
- `Permissions and your numbers — once.` — why
- `Connect to the trainer and the sensors` — why

### L06 Setup
- `Permissions and your numbers` — why
- `Connect to the trainer and the sensors` — why

### L07 Settings
- `Athlete values, signals, permissions and data` — why

### L08 Devices
- `Sensors, fallbacks and priority` — why

### DSN-09 · Diagnostics — laptop
- `Build, schema, storage and what this device can do` — why

### 10 Pair device
- `Only one trainer can control at a time.` — why

### 12 Sync / L10 Sync / DSN-07 ×3
- `Turning all four off keeps the app fully usable: every ride stays local only.` — why
  (the `local only` state stays in the row)

### L05 Free ride / DSN-02 · Stale — laptop free ride
- `No target — resistance is yours.` — why

### COMPONENTS
- `What you add appears here.` — reader

### TV1 Connect
- `Press Connect on your remote · session appears here` — reader
- `A display-only member counts toward quorum, owns nothing and cannot be elected Main · it renders what the Main sends.` — why

### DSN-01 · Source switch — laptop ride
- `The trainer stays in control; the meter is display and record only.` — why

### DSN-01 · Pair — scanning
- `ANT+ FE-C trainers pair on the laptop, through its USB stick.` — why
- `One trainer controls at a time. The role is chosen on the tile, not later.` — why
- `Wake it and scan again. A trainer that another app still holds stays hidden.` — reader

### DSN-01 · Pair — nearby and role
- `Control takes ERG and resistance. Power alone cannot.` — why
- `Roles are set here, once. The devices table repeats them and allows a change.` — why

### DSN-01 · Devices — roles and states
- `One state per row · set here, not mid-ride.` — why
- `BLE · ANT+ · one entry, transport picked here` — why
- `Only needed for trainers without a speed source` — why
- `Compare a second meter on the ride graph` — reader

### DSN-01 · Device fault — laptop
- `Missing characteristics, read-only and disabled — decided before Start` — why
- `One state per row · this trainer measures only.` — why
- `BLE · ANT+ · one entry, transport picked here` — why
- `Compare a second meter on the ride graph` — reader

### DSN-01 · Pair — nothing found
- `Wake the sensor — a blinking LED means it is advertising.` — reader
- `Close the app that still holds it — a paired trainer is hidden.` — reader
- `Move within two metres; a strap under a jersey drops first.` — reader

*Resolved 2026-12-13: all three sentences removed; their three bullet ellipses (`step-dot-0/1/2`,
6 × 6 `#F5A524`) were left behind and became the frame's only visible content below the empty
state. The `checklist` board is gone and the empty state carries one line again —
see `component-inventory.md`.*

### DSN-01 · Pair — failed
- `Keeps watts and cadence; ERG stays off and resistance stays yours.` — why

### DSN-01 · Add device — laptop
- `Same roles as on the phone — chosen once, shown in the table below` — why
- `One entry for BLE and ANT+; control is exclusive.` — why

### DSN-02 · Locked — ride continues
- `No samples were invented while the radio was off.` — why

### DSN-03 · Warm-up — tone and icon
- `Tone on · plays once, the visual stays put` — why

### DSN-04 · Detail — laptop
- `The plan is fixed when you press Start · pre-ride check edits devices, not the plan` — why
- `every change redraws within 100 ms` — why

### DSN-04 · Detail — phone / Detail — repeat 4 / Planned — one tap to detail
- `Opens the pre-ride check · plan is fixed at Start` — why
- `follows the repeat count` — why
- `Same screen as the library row — no second plan source` — why
- `Opened from the planned list · one tap` — why
- `Start is ready here; the pre-ride check runs next` — why

### DSN-04 · Pre-start — plan agrees
- `enforced in ERG` — why
- `GO starts the 60:00 plan shown above` — shows
- `One plan, one source: the detail screen` — why
- `Same numbers as the detail — nothing rebuilt here` — shows

### DSN-07 · Upload failed — retry and repair — phone
- `Repair re-uploads the ride from the local copy and resets the backoff.` — why

### DSN-07 · Audit log — laptop
- `The log keeps 500 entries per destination; older entries are dropped. Every retry and every manual action is recorded here.` — why

### DSN-08 · Permissions — phone
- `The app asks before the first ride, one dialog at a time. A denied row says what stops working and where to change it.` — why
- `You may ride with fewer permissions. The app names the feature that is off instead of failing at the first device call.` — why

### DSN-09 · Diagnostics — phone / No ride logged — phone / Connection log — laptop
- `Capabilities are what this device reports now. Setup asks for the permission; this screen states the result.` — why
- `The same log opens from the ride: Summary → ⋯ → Connection log. An export carries every entry plus the raw payload.` — reader
- `The log starts with the first ride on this device. It records every connect, disconnect, error code, control timeout and setpoint decision — and it never leaves the phone by itself.` — why
- `The screen holds the one-line record; both exports hold every entry plus the raw payload, so nothing on screen is missing from the file.` — why

### DSN-12 · Library error — laptop / phone
- `Fix the file where it sits — the library reloads when it changes.` — reader

### DSN-13 · Pair a device — phone
- `Pairing grants trust · unpair revokes it` — why
- `Rides and settings replicate between the two devices.` — why
- `Only paired devices replicate — an unpaired one is refused.` — why
- `Scan with the other device’s camera` — reader

### DSN-13 · Enter the code — phone / Incompatible peer — phone
- `Ask the other device for the code it shows.` — reader
- `Both devices pin each other’s key.` — why

## Edited, not deleted
- `PLAN · FROM THE DETAIL` → `PLAN` — the provenance clause was the hint; the label stays.
- `Tap a row to inspect that block · 6 of 6 blocks` → `6 of 6 blocks` — instruction out, count kept.

## Kept as borderline (flagged to the operator)
- `Three ten-minute blocks at 90 % FTP.` and the five sibling workout blurbs — content of the
  workout entry, not chrome; would need a product decision, not a copy fix.
- `ERG remembered from 10 Dec · set in Settings · carried`,
  `requested 60:00 · built 60:00 · whole work blocks only` — owned by findings item 6. (`Set in
  Settings ›` on `L02` is gone: the three links were deleted with §22.2's fourth pass on 2026-12-12,
  and a 2026-12-13 read of the frame finds only the nav rail's own `Settings` label.)
- `Nothing was written · the ride is unchanged`, `Nothing was written · your store stays usable` — result state.
- `Deleted only after the export is written and verified — never before.` and the retention/backup
  promises — conditions the screen cannot show.
- `DSN-10 · Parity` claim rows and `DSN-11 · File` rationale — documentation sheets, not product surfaces.
- `fixed by the template · not adjustable`, `from the template · not adjustable` — state.
- `Degraded · still recording`, `Clears itself in 8 s · logs cleared automatically`,
  `A found device disappears after 60 s unless its role is set.` — state with a timer.

## Kept by class — nothing else changed
- 1424 unique strings after the sweep: 566 names, 274 count/unit, 260 state,
  65 error reasons, 259 data rows. `local only`, `pending`, `silent`, `lost`,
  `not synced`, `read-only` all survive.

## Verification
- `DSN-04 · Pre-start`: diff bbox (16,100)-(308,813), 3 629 px changed. Dot boxes
  (302,22613,6,6)→(302,22611,6,6) on all four rows; dot ink centre 265.5,
  label `Ready` cap-height ink centre 265.85 → 0.35 px.
- `DSN-02 · Stale — laptop ride`: diff bbox (463,147)-(1400,557), 68 162 px changed.
- `DSN-02 · Reconnected — laptop ride`: same transform applied; boxes read back.
- `L12 History`: filter band diff (280,64)-(752,104), 17 501 px changed; nothing outside the row.
## Operator follow-up, same day — three strings

- `03 Pre-ride check` — `requested 60:00 · built 60:00` (358×13 at `16, 4013`), a **dup** of the
  `60:00` in `DURATION · FROM THE REPEAT COUNT` 64 px above (`y 3905–3949`). The earlier pass had
  kept it as "findings item 6"; the operator removed it. 34 → 33 text nodes.
- `DSN-07 · Credential rejected — phone` — body **rewritten**, not removed:
  `Intervals.icu answered HTTP 401 for the saved API key. Sync is paused for all categories until a
  new key is saved.` → `Intervals.icu refused the saved key.` / `Sync stays paused until a new one is
  saved.` Reason codes **why** (mechanism) and a status code the athlete cannot act on; one fact
  line plus at most one consequence line, same 326×52 box.
- `DSN-12 · Library error` (both clients) — the four per-file reasons left the screen with the
  inline block; the dialog carries a count only (`4 of 8 templates`). See
  `fixes-2026-12-12-eight.md` §4 for the open `WKT-13` question.

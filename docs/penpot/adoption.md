# Rail and header adoption — nine laptop rails, seven phone headers

`Page 1`, 2026-12-09. Every box below was read from the file before the change and read
back after it; every verdict is an export hash, not an impression. Masters live in
`COMPONENTS` under `path = cmp`.

| | replaced | left alone | already an instance |
|---|---|---|---|
| Laptop rails (1440 × 900) | **9** | 3 | — |
| Phone headers (390 × 844) | **7** | 4 | 1 (`10 Pair device`) |

The operator's go-ahead was *"Ja — alle neun Screens auf den Rail-Master umstellen."* Nine
is right for the laptops: twelve frames in the band, three of them are full-bleed rides or a
dialog over one, and those three never had a rail to replace.

## 1 · Inventory before — laptop rails

All nine hand copies were 240 × 900 at `0,0`, fifteen children, the same three device rows
(`Trainer · Kickr`, `Power · Assioma`, `Heart rate · HRM`, all three dots `#3DD68C`) and the
same athlete `Xy8000`. **No screen needed a device or athlete override** — the rows had not
drifted. What had drifted is the active mark and the child naming:

| frame | box | rail child | kids | naming generation | active mark before |
|---|---|---|---|---|---|
| `L01 Workouts` | 0,11800 | `nav` | 15 | `nav-item-1…5` | Workouts: `active-bar` + `#212936` fill |
| `L02 Ready to ride` | 0,12900 | `nav` | 15 | `nav-item-1…5` | Ride: bar + `#212936` |
| `L04 Summary` | 0,16100 | `nav` | 15 | `nav-item-1…5` | History: bar + `#212936` |
| `L06 Setup` | 0,10700 | `nav` | 15 | `nav-ride / -workouts / -history / -devices / -settings`, divider `nav-footer-div` | Ride: bar + `#212936` |
| `L07 Settings` | 0,18300 | `nav` | 15 | old naming | Settings: bar + `#212936` |
| `L08 Devices` | 1488,18300 | `nav` | 15 | old naming | Devices: bar + `#212936` |
| `L10 Sync` | 0,19280 | `nav` | 15 | `nav-item-1…5` | Settings: bar + `#212936` |
| `L11 Summary details` | 1488,16100 | `nav` | 15 | `nav-item-1…5` | History: bar + `#212936` |
| `L12 History` | 0,17200 | `nav` | 15 | `nav-item-1…5` | History: bar + `#212936` |

Two generations exist and they are not the same drawing. `L06`, `L07`, `L08` name their items
after the section, call the divider `nav-footer-div`, set every `label` and the `athlete` to
line-height **1.2**, top-align the athlete, and draw the `active-bar` **square**. The other
six name the items `nav-item-1…5`, use **1.25**, centre the athlete and draw a **2 px-rounded**
bar. The masters' own numbers (`1.25`, centred) are the newer generation's.

Left alone, because there is no rail on them at all:

| frame | children | why |
|---|---|---|
| `L03 Ride` | 9 — `ride-topbar`, stats, queue, graph, overview, session, `bottom-bar` | full-bleed ride, the ride owns the canvas |
| `L05 Free ride` | 5 — `ride-topbar`, elapsed, stats, hint, `bottom-bar` | full-bleed ride |
| `L09 Notice rail` | 11 — ride copy + `rail` 984×56 + `cmp / notice-row` + two slots | rail at the top of the chart panel, no dialog |

## 2 · Inventory before — phone headers

Every phone header that exists is **358 × 48 at `16,16`** — no size and no position
exception. They differ in content, and three of them are not a screen header at all:

| frame | header | title | back | action | verdict |
|---|---|---|---|---|---|
| `01 Home` | `header` | `Xy8000` at 0,9 300×30 | none | `settings-hit` 314,2 44×44, glyph `⚙` 18/600 | replaced |
| `02 Choose workout` | `header` | `Choose workout` 60,9 298×30 | `back-hit` 0,0 44×44, glyph 18/600 in 24 box at 10,10 | — | replaced |
| `03 Pre-ride check` | `header` | **`Ready to ride`** 60,9 298×30 | same | — | replaced |
| `04 Workout (gauge)` | `header` | `block-name` 0,0 220×20 + `block-sub` `INTERVAL 6 / 7` 0,26 + `target-label` + `target-value` `203 W` 32/600 | none | — | **exception** |
| `05 Summary` | `header` | `Ride complete` 0,9 220×30 | none | — | replaced |
| `07 Free ride` | `header` | `Free ride` 0,2 240×32 + `sub` `Manual resistance` 0,32 | none | — | **exception** |
| `08 Setup` | `header` | `Set up StatsBiker` 0,0 358×30 + `sub` `Permissions and your numbers — once.` 0,30 | none | — | **exception** |
| `09 Settings` | `header` | `Settings` 60,9 298×30 | `back-hit` | — | replaced |
| `10 Pair device` | `cmp / screen-header-phone` | `Add device` | master back | empty slot | already adopted |
| `11 Notice dialog` | — | — | — | — | no header; `background-04` + scrim + `cmp / notice-dialog` |
| `12 Sync` | `header` | `Intervals.icu` 60,9 298×30 (title first, back second) | `back-hit` | — | replaced |
| `13 History` | `header` | `History` 0,0 300×30 | none | — | replaced |

`03`'s header says `Ready to ride`, not `Pre-ride check`: the string was carried over
verbatim, because the screen's title is the screen's copy, not the frame's name. It is the
one place where the frame name and the rendered title disagree, and it was already like that.

## 3 · What was replaced, per frame

Each replacement is one master instance at the hand copy's exact box, the screen's state set
as an override, and the hand copy removed in the same call. Rail instances keep the child
name `cmp / nav-rail` (the name `DSN-01` already used); header instances keep
`cmp / screen-header-phone`.

### Laptops

| frame | instance | active section carried | overrides | export |
|---|---|---|---|---|
| `L01 Workouts` | 0,0 240×900 | Workouts | `nav-item-2 / active-bar` visible | exact |
| `L02 Ready to ride` | 0,0 240×900 | Ride | `nav-item-1 / active-bar` visible | see §5 |
| `L04 Summary` | 0,0 240×900 | History | `nav-item-3 / active-bar` visible | exact |
| `L06 Setup` | 0,0 240×900 | Ride | `nav-item-1 / active-bar` visible | normalised |
| `L07 Settings` | 0,0 240×900 | Settings | `nav-item-5 / active-bar` visible | normalised |
| `L08 Devices` | 0,0 240×900 | Devices | `nav-item-4 / active-bar` visible | normalised |
| `L10 Sync` | 0,0 240×900 | Settings | `nav-item-5 / active-bar` visible | exact |
| `L11 Summary details` | 0,0 240×900 | History | `nav-item-3 / active-bar` visible | exact |
| `L12 History` | 0,0 240×900 | History | `nav-item-3 / active-bar` visible | exact |

Nothing else is overridden: a fresh instance of the master with only "unhide bar *n*" set
exports to the same bytes as each of the nine placed instances. Device rows and athlete are
the master's own and read back correctly on all nine.

**Ambiguity, `L06 Setup`:** the hand copy marked **Ride** active on the setup gate, which is
not a rail section. The file's own choice was carried over rather than re-decided — setup is
a modal first-run gate, and none of the five sections describes it. If the gate should show
no section at all, hide all five bars; that is a one-line change per frame, not a re-draw.

### Phones

| frame | instance | title carried | back | action | spill |
|---|---|---|---|---|---|
| `01 Home` | 16,16 358×48 | `Xy8000`, title moved to x=0 | hidden | `settings-hit` clone at 330,1118 (the slot's box) | none |
| `02 Choose workout` | 16,16 358×48 | `Choose workout` | master back | — | none |
| `03 Pre-ride check` | 16,16 358×48 | `Ready to ride` | master back | — | none |
| `05 Summary` | 16,16 358×48 | `Ride complete`, x=0 | hidden | — | none |
| `09 Settings` | 16,16 358×48 | `Settings` | master back | — | none |
| `12 Sync` | 16,16 358×48 | `Intervals.icu` | master back | — | none |
| `13 History` | 16,16 358×48 | `History`, x=0, y 0 → 9 | hidden | — | none |

"Spill: none" is measured: every other child of each frame was exported before and after and
is byte-identical. `12 Sync` and `13 History` are static frames (no layout), so the instance
had to be pinned with `setParentXY(…, 16, 16)` — on a flex frame the layout places it.

**`01 Home`'s action cannot go inside the slot.** Penpot refuses structural changes to a
component copy (`Cannot change the structure of a component copy`), so a child cannot be
appended to `action-slot`. The settings hit was cloned from the hand header and placed at the
slot's exact box (314,2 inside the header = 330,18 in the frame, `layoutChild.absolute`), one
z-index above the instance. It renders in the slot; it is not *in* the instance. The same
build step is needed for any future screen whose header carries an action.

## 4 · Exceptions left alone

| frame | what the master cannot hold | why not forced |
|---|---|---|
| `04 Workout (gauge)` | a ride header: block name, `INTERVAL 6 / 7`, `TARGET`, `203 W` | the master is a screen header — title, back, one 44 × 44 action slot. Adopting it would delete the interval and target |
| `07 Free ride` | `Free ride` at 0,2 **plus** `Manual resistance` at 0,32 | a **ride** header (the ride owns the screen; no back, no 60 px text edge). The master *does* carry the sub-line slot — `subtitle`, hidden at `0, 21` — but a ride header is a different composition, so it stays drawn (2026-12-14) |
| `11 Notice dialog` | nothing — it has no header at all | backdrop (`background-04`) + scrim + `cmp / notice-dialog`; a header would sit under the scrim |
| `10 Pair device` | — | already a `cmp / screen-header-phone` instance (adopted 2026-12-08); left untouched |

The twelve other ride headers (`DSN-02 · Stale — phone free ride / phone workout`, `DSN-02 · Gap token —
phone stats`, `DSN-02 · Reconnect — phone workout`, `DSN-03 · Notice icon / Resolved / Warm-up`,
`DSN-14 · Paused / Resuming — phone` and `· Paused / Resuming — phone free ride`) are the same case as
`04` and `07` and stay hand-drawn.

**The sub-line slot exists and the record was wrong about it (corrected 2026-12-14).**
`cmp / screen-header-phone` carries a hidden `subtitle` — 246 × 16 at `0, 21`, `13/400` — and
`DSN-12 · Library error — phone`, the three `DSN-13` frames and `DSN-10 · Cluster — phone` already show
and resize it. A **screen** header with a sub-line is therefore the master plus the documented two-line
override — `15/600` in an 18-high box at `+5` over `11/400` in a 13-high box at `+27`, with the
`title-block` resized to span the header (`60, 0` 246 × H) — and not a reason to hand-build the header.
`08 Setup` adopted on that basis the same day (it had lost its second line and was a one-line header),
and `08 Setup · Continue — phone` adopted as its two-line twin.
See `fixes-2026-12-14-header-class-audit.md` for the 23 boards, their classes and the per-frame delta.

## 5 · Verification

Method: every frame, every child and every replaced part was exported to PNG inside the file
and hashed (`FNV-1a` over the PNG bytes). The same shape exports to the same bytes twice, so
hash equality is pixel equality. For each laptop the *control* was the hand copy with the
active item's `#212936` fill cleared — i.e. what the master's design says the rail should look
like once the bar is the only state marker (`master-gaps.md` §1).

| frame | hand copy | control (hand minus active fill) | master instance | verdict |
|---|---|---|---|---|
| `L01 Workouts` | not recorded | `6c50d6f0` | `6c50d6f0` | **exact** |
| `L04 Summary` | `a747af3e` | `301f6b94` | `301f6b94` | **exact** |
| `L10 Sync` | `5e17339f` | `2fa0b711` | `2fa0b711` | **exact** |
| `L11 Summary details` | `a747af3e` | `301f6b94` | `301f6b94` | **exact** |
| `L12 History` | `a747af3e` | `301f6b94` | `301f6b94` | **exact** |
| `L02 Ready to ride` | not recorded | not measured | `58d23b39` | instance = fresh master + state; control lost to a helper bug (see below) |
| `L06 Setup` | `bdb4bece` | `f22e5d42` | `58d23b39` | normalised |
| `L07 Settings` | `f25ad310` | `c0574da9` | `2fa0b711` | normalised |
| `L08 Devices` | `846f8f3e` | `552c7dd8` | `e18e353c` | normalised |

`L01` and `L02` were the first two frames through the loop, before the hand-copy hash was
added to the tool; `L01` still has its control, `L02` does not. What survives for `L02` is the
stronger check below (placed instance = fresh master instance with the same one override) plus
the fact that its hand copy is the same generation as `L01` and `L04`, both of which matched
byte for byte. The three History-active rails (`L04`, `L11`, `L12`) are byte-identical copies
of each other, which is why one hash repeats.

**The five exact rows are the win**: replacing the hand copy with the instance changes the
rail's pixels by exactly the active item's background and by nothing else — same edge, same
five rows, same device dots, same athlete.

**The three normalised rows** differ by more than the active item. The enumerated property
diff (`L07`, all children, two levels) is 14 items, and all of them are the master's own
numbers replacing the older copy's:

| what | hand copy | master |
|---|---|---|
| `label` line-height, all five items | 1.2 | 1.25 |
| `athlete` line-height / vertical align | 1.2 / top | 1.25 / center |
| `active-bar` radius | 0 (square) | 2 |
| `active` item fill | `#212936` | none — the bar is the only state marker |

The bar radius is active-item styling. The line-height changes move text baselines by
**≤ 0.5 px** on the five labels and **≈ 1 px** on the athlete name — sub-pixel antialiasing,
no glyph moves off its line. They are the master's metrics winning over a hand-drawn copy, not
a content change, and they were deliberately **not** overridden back: freezing a 1.2
line-height into three instances would make those rails drift from the master they were just
adopted into.

**Phones.** Measured on `03 Pre-ride check` by decoding both header exports and diffing pixels:
**1 120 of 17 184 header pixels differ (6.5 %), bounding box x 20…196, y 14…36**, and the
whole difference is two things:

1. the back control — hand `‹` 18/600 in a 24 box at 10,10 inside a 44 hit area at 0,0,
   master `‹` 20/400 centred in a 44 box at 0,2: the chevron renders **2 px lower**, 2 pt
   larger and 200 weight lighter;
2. the title — master `title` leaves `verticalAlign` unset (top) where the hand copies used
   `center`, so the 24 pt line sits **0.6 px** lower. Same for all seven.

Neither is a spill: no other pixel in the 390 × 844 frame moved, and no other child hash
changed. `13 History` adds one measurable item — its title sat at y=0 and the master centres
it at y=9, so `History` moved **9 px down** into the header's optical centre.

Exports inspected by eye after the last write: `L02`, `L07`, `01 Home`, `02 Choose workout`,
`13 History` — rail footers, active bars, gear action and titles all render as intended.

## 6 · Gaps this pass found in the masters

| master | gap | consequence today |
|---|---|---|
| `cmp / nav-rail` | active-item background: the first build had no slot; a hidden `active-bg` was added on 2026-12-08 | closed by the operator's bar-only decision on 2026-12-09 (`master-gaps.md`, "The active nav marker — bar only"): `active-bg` stays hidden and unused, and the bar is the only marker |
| `cmp / screen-header-phone` | `title` has `verticalAlign` unset while every hand copy used `center` | 0.6 px title drop on all seven |
| `cmp / screen-header-phone` | ~~no sub-line slot~~ → **closed 2026-12-14**: the master carries a hidden `subtitle` (246 × 16 at `0, 21`, `13/400`) and three frames already show it | a two-line screen header is the master plus the documented override (`15/600` at `+5`, `11/400` at `+27`, `title-block` spanning); only a *ride* header stays drawn |
| `cmp / screen-header-phone` | `action-slot` cannot receive children through the API | actions must sit at the slot's box, outside the instance |
| `cmp / nav-rail` | two naming generations still exist in the file (`nav-item-N` vs `nav-ride…`) | only in `DSN-02` / `DSN-03` laptop frames, which are outside this pass |

## 7 · The rule for new screens

1. **Never draw a rail or a phone header by hand.** Instance `cmp / nav-rail` at `0,0`
   240 × 900 (it is the frame's second child, above `cmp / screen-header`) and
   `cmp / screen-header-phone` at `16,16` 358 × 48 (first child, in the flex flow — or pinned
   with `setParentXY` on a frame without layout).
2. **The section is an override, not a fill.** Unhide exactly one `active-bar` inside the
   matching `nav-item`; hide the other four. Do not add a background fill — the bar is the
   state marker.
3. **The frame's copy is the instance's copy.** Title text, whether the back control exists
   (`back.hidden = true` for root screens, with `title.parentX = 0`), and the three device
   rows plus athlete stay as overrides on the instance. Prefer no override where the master
   already says it.
4. **An action goes at the slot's box.** Instance children cannot be added
   (`Cannot change the structure of a component copy`): clone the action, place it at
   header + 314,2, `layoutChild.absolute = true` on a flex frame, one z-index above the
   header.
5. **Only a screen header uses the header master — and a sub-line is not a reason to draw one.** A
   ride header (block name, interval, target; or `Free ride` + `Manual resistance`) is a different
   composition: draw it, do not bend the master, and say so in the doc that lists the exceptions. A
   **screen** header with a sub-line is *not* an exception — the master carries a hidden `subtitle`,
   so show it and apply the documented pair: `15/600` in an 18-high box at `+5` over `11/400` in a
   13-high box at `+27`, with the `title-block` resized to span the header (`60, 0` 246 × H). The
   `20/600` + `12/400` pair belongs only to the frames that already record it (`DSN-13`, `DSN-10`),
   and those headers are 72 / 80 high, not 48.
6. **Verify by export, not by eye.** Export the frame and each child before and after, hash
   the PNG bytes, and demand equality everywhere except the part you meant to change. A diff
   outside the active item is a regression, not a win.

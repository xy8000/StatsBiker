# Dialogs — the confirm surfaces over a screen that stays visible

`Page 1`, 2026-12-13. Ten dialog surfaces, 23 controls wired, page link count **88 → 127**, 0 dangling.
The audit's dialog family was 24 controls; this run wires 23 and leaves `Keep connected` on its
existing link to `12 Sync` (it is the safe exit, not a confirm).

## Why an overlay and not a state frame

Every one of these actions happens **while the screen behind it still matters** — the sync queue,
the conflict values, the retention consequence, the file list. A state frame would replace the
context the decision is about, so each dialog is its own board the size of the device frame:
scrim `#000000` at 0.6 over the full frame box, card centred, screen visible beneath. Opening it is
`click → open-overlay`; `Cancel` is `close-overlay`, which returns to the frame it was opened from
with no destination to maintain.

That is the recipe `DSN-14` already used, with one difference: the pause card is staged *inside* the
ride frame because there is one pause; these ten boards exist once and are opened from 16 controls.

## Anatomy

A title that names the action, **one** line of consequence, at most two actions, `Cancel` always
present. No explanatory prose. Irreversible actions put the consequence in the button
(`Delete 30 rides`, `Keep 285 W`, `Forget device`), never `OK`.

| slot | phone (390) | laptop (1440) |
|---|---|---|
| scrim | 390 × 844, `#000000` 0.6 | 1440 × 900 |
| card | `cmp / notice-dialog` instance, 358 × 164 at (16, 340) | `cmp / dialog` instance, 406 × 190 at (517, 355) |
| title | `notice-title` 18/600 | `head>title` 18/600 |
| line | `notice-body` 15/400 secondary | `body>line` 15/400 secondary |
| confirm | `action-primary` 159 × 44, danger `#FF6B6B` + white label | `row-split>btn-2` 171 × 48, danger |
| cancel | `action-secondary` 159 × 44, outlined | `row-split>btn-1` 171 × 48, outlined |

Card centre is the frame centre to the pixel (`dx 0 · dy 0` on all ten). The card is sized to its
content — the 164 phone height is 16 + 24 + 12 + 40 + 12 + 44 + 16.

## The ten surfaces

| surface | x, y | sources | confirm → |
|---|---|---|---|
| `dialog / Detach — phone` | 0, 72 816 | 12 Sync · DSN-07 Conflict ×2 · Upload failed · Disconnect queue · Credential rejected | `DSN-07 · Disconnect — queue — phone` |
| `dialog / Replace key — phone` | 0, 73 684 | DSN-07 Credential rejected | `12 Sync` |
| `dialog / Repair — phone` | 0, 74 552 | DSN-07 Upload failed | `12 Sync` |
| `dialog / Keep local — phone` | 0, 75 420 | DSN-07 Conflict | `12 Sync` |
| `dialog / Keep remote — phone` | 0, 76 288 | DSN-07 Conflict | `12 Sync` |
| `dialog / Disconnect sync — phone` | 0, 77 156 | DSN-07 Disconnect queue | `12 Sync` |
| `dialog / Turn sync off — phone` | 0, 78 024 | DSN-07 Credential rejected | `12 Sync` |
| `dialog / Restore — laptop` | 438, 74 364 | DSN-08 Backup & restore | `DSN-08 · Data & privacy — laptop` |
| `dialog / Merge ride — laptop` | 438, 75 312 | DSN-06 Duplicate ride | `DSN-06 · Merged ride — laptop` |
| `dialog / Forget device — laptop` | 438, 76 260 | DSN-01 Devices · DSN-01 Device fault | `L08 Devices` |

The phone stack sits 48 under `DSN-09 · No ride logged — phone` (24 between boards, phone column
`x 0`); the laptop stack sits 48 under `TV2 Workout` (48 between boards, laptop column `x 438`).

## The retention confirm already existed

`DSN-08 · Delete old rides — phone` / `— laptop` were already the confirm state: a scrim, a card and
a `Delete 30 rides?` title. They were half-built — two buttons both labelled `Cancel` on the phone,
five lines of prose in the laptop's `dialog-body`, and a `Body slot · insert content here` placeholder
left visible. Repaired in this pass rather than duplicated:

- phone: title `Delete 30 rides?`, line `Exported first to rides-2026-12-12.zip · 812 MB`,
  primary `Delete 30 rides` (`#FF6B6B`), secondary `Cancel`, countdown caption and track hidden,
  card 358 × 164 at (16, 340).
- laptop: same copy in `cmp / dialog` at 406 × 190, `dialog-body` (five prose lines) deleted,
  `row-split-rev` and `row-single` hidden, `btn-1 Cancel` → Retention, `btn-2 Delete 30 rides` → Data & privacy.

`Apply retention` on `08 Retention — phone` / `— laptop` now navigates to those two frames (they were
dead); the confirm buttons inside them carry the result hop.

## What changed against the audit's 24

| audit row | n | what this run did |
|---|---|---|
| detach / disconnect | 5 | wired to `dialog / Detach — phone` |
| `action-detach` on DSN-07 Conflict (not in the 24) | 1 | wired to the same dialog |
| apply retention | 4 | 2 navigate to the existing confirm, 2 are the confirm's own buttons |
| keep local / keep remote | 2 | one dialog each — the consequence differs, the anatomy does not |
| keep connected / disconnect | 2 | `Keep connected` kept its link; `Disconnect` gets a dialog |
| turn sync off | 1 | wired, replacing its old link to Disconnect-queue |
| forget device | 2 | wired to one laptop dialog |
| merge / keep both | 2 | `Merge into one` → dialog; `Keep both` → `L12 History` |
| restore | 1 | wired |
| repair | 1 | wired (the audit had it as a sheet; it confirms, it does not collect input) |
| export, then delete | 2 | **folded** — deletion never runs before the export, so the export is named in the one line and the two slots now carry `Cancel` |
| end workout | 3 | **not built** — `design-decisions.md`: *End workout ends on one tap, no confirmation*; they keep their `05 Summary` / `L04 Summary` links |

## Verification

| test | before | after |
|---|---|---|
| interactions on `Page 1` | 88 (all navigate-to) | **127** — 101 navigate-to · 16 open-overlay · 10 close-overlay |
| dangling destinations | 0 | **0** |
| boards / roots | 134 / 146 | **144 / 156** |
| new boards | — | 10, all in their device column |
| card centre vs frame centre | — | **dx 0 · dy 0** on 10 of 10 |
| scrim covers the frame | — | 10 of 10 (390 × 844 / 1440 × 900 at 0, 0) |
| pairwise overlap over 144 boards | 0 | **0** |
| controls with more than one interaction | 0 | **0** |

Every wired control was read back by path and reports exactly one interaction with a destination id
that resolves to a live board (`docs/penpot/prototype-links.md` keeps the full table).

## Open

- ~~The laptop confirm shows its `✕` beside `Cancel`~~ — **closed 2026-12-13**: the rebuilt
  `cmp / dialog` has no `close` child, so one exit per dialog, the `Cancel` button.
- The tone lives on the master now (see *The master rebuilt*). `#FF6B6B` / `#F5A524` are still hex on
  the variant masters, not tokens: this plugin build's `applyToken` records nothing on a freshly
  created shape (applied, `shape.tokens` stays `{}`), so the three new masters are the only
  fill-bearing shapes on the page that a theme switch will not repaint.

## The sheets — six surfaces, 20 controls, 2026-12-13

The audit's sheet bucket held 20 controls across seven actions; `Repair` and `Replace key` had already
become confirm dialogs in the pass above, so this run builds **six new sheets** and wires **18** dead
controls; the two earlier links were re-read, not replaced. Phone sheets are the `DSN-11 · Export —
phone` composition (390-wide card from the bottom, grabber, title, `✕` + `Cancel`, rule, full-width
action, home indicator); a bottom sheet is the wrong surface on the laptop, so those four are the
406-wide centred card the dialogs use.

| sheet | x, y | sources | confirm → |
|---|---|---|---|
| `sheet / Export — phone` | 0, 78 892 | DSN-09 Diagnostics · Connection log | `DSN-11 · Exporting — phone` |
| `sheet / Export — laptop` | 438, 77 208 | DSN-09 Diagnostics · Connection log | `DSN-11 · Exporting — laptop` |
| `sheet / Add device — laptop` | 438, 78 156 | L08 Devices · DSN-01 Devices · Device fault | `L08 Devices` |
| `sheet / Pair as control — phone` | 0, 79 760 | Pair — nearby and role · Incompatible peer · Pair — failed (`Pair as power only`) | `DSN-01 · Pair — scanning` |
| `sheet / Pair as control — laptop` | 438, 79 104 | DSN-01 Add device · `Pair as control` | `L08 Devices` |
| `sheet / Change role — laptop` | 438, 80 052 | DSN-01 Devices · Device fault | `DSN-01 · Devices — roles and states` |

`Add device` and `Pair as control` are the two that collect input: `ROLE` (`Control` / `Power` /
`Second`) and `TRANSPORT` (`BLE` / `ANT+`). The two export sheets take `TXT` / `CSV` / `JSON` with one
caption; the log copy is `42 entries · 12:40–13:02`. Each sheet closes with `close-overlay`, so it
returns to whichever screen opened it. The five export entries inside the flow do not open a sheet —
`L11` goes to `DSN-11 · Export — laptop`, the four laptop states step to `Exporting` (and back to the
choice from `Exporting`).

## `Continue setup` — the missing step

`08 Setup` and `L06 Setup` both stopped at `Continue` with nothing after it. One screen per column:
`08 Setup · Continue — phone` (0, 80 628) and `L06 Setup · Continue — laptop` (438, 81 000). Minimal
content — `Step 2 of 4 · permissions`, `Bluetooth · Granted`, `Trainer · Kickr · Paired`,
`Location · Not asked`, one `Continue` action (→ `01 Home` / `L01 Workouts`). The laptop frame is
`L06` with its header and rail kept and the rest removed; the rail's active bar moves from History to
Ride.

## Verification, after the sheet pass

| test | before | after |
|---|---|---|
| interactions on `Page 1` | 127 | **165** — 115 navigate-to · 29 open-overlay · 21 close-overlay |
| dangling destinations | 0 | **0** |
| boards / roots | 144 / 156 | **152 / 164** |
| new boards | — | 8 — 6 sheets + 2 setup screens |
| scrim covers the frame | — | 6 of 6 (390 × 844 / 1440 × 900 at 0, 0, 0.6) |
| card centre vs frame centre | — | `dx 0 · dy 0` on the four laptop cards; phone sheets bottom-flush (`dx 0`, bottom 0) |
| pairwise overlap over 152 boards | 0 | **0** |
| controls with more than one interaction | 0 | **0** |

New frames sit in their device column with the gutter rule: phone `x 0`, 24 between boards; laptop
`x 438`, 48 between boards.

The cloned backdrops carried two stale `btn-forget` links (Add device, Change role), removed before
the totals were taken.

## `cmp / sheet` — the master, and six adoptions, 2026-12-13

Operator: *"Bitte erstelle einen Master."* The six sheets were hand-built cards; `cmp / sheet` now
carries the anatomy all six share and every sheet is one of its instances.

**The scrim is not in the master.** It is a full-bleed layer over the frame and the API refuses to
nest one in a copy; it stays the frame's second-to-last child on all six.

The master is a variant group (`Breakpoint`), two 390/406 variants, built in the file's own tokens:

| slot | phone (390) | laptop (406) |
|---|---|---|
| card | 390 wide, `#161B22`, square, bottom-flush | 406 wide, `#1F2630`, radius 12, centred |
| grip | `grabber` 36 × 4 + `home-indicator` 36 × 4 | — |
| title | 20/600 `#F2F5F9` at 16, 26 | 18/600 at 24, 18 |
| close / cancel | `✕` 336, 28 · `Cancel` 264, 28 | `✕` 362, 18 |
| line | one line, 13/400 `#A7B1C0` at 16, 58 | 13/400 at 24, 50 |
| rule | 358 × 1 `#2A3340` | 358 × 1 |
| action row | one `btn-action` 358 × 48, `#5B8CFF` | `btn-cancel` 171 × 48 outlined + `btn-primary` 171 × 48 |

**Adoption** is one instance per sheet at the old card's box, the card removed in the same step. What
is not shared anatomy — the section labels, the `segmented` groups and the captions — could not go
*inside* the copy (`Cannot change the structure of a component copy`), so those children were lifted
out of the card into the frame at their exact coordinates, above the instance. The bottom-anchored
children (`rule`, action row, `home-indicator`) are pinned per instance to their old coordinates,
because the cards are 272 / 380 tall on the phone and 276 / 324 on the laptop. Data as overrides:
`title`, `line`, the action label, and the one interaction each on `close`, `cancel`/`btn-cancel` and
the primary.

| sheet | instance box | lifted into the frame | overrides |
|---|---|---|---|
| `sheet / Export — phone` | 390 × 272 at 0, 79 464 | `FORMAT`, `segmented`, caption | `Export log` · `Diagnostics · 42 entries · 12:40–13:02 · app 1.4.2` · `Export log` |
| `sheet / Export — laptop` | 406 × 276 at 955, 77 520 | `FORMAT`, `segmented`, caption | same three |
| `sheet / Add device — laptop` | 406 × 324 at 955, 78 444 | `ROLE`, `segmented` ×2, `TRANSPORT` | `Add device` · `Wahoo Kickr V5 · found · BLE and ANT+` · `Pair device` |
| `sheet / Pair as control — phone` | 390 × 380 at 0, 80 224 | `ROLE ON THIS DEVICE`, `segmented` ×2, `TRANSPORT`, caption | `Pair as control` · `Wahoo Kickr V5 · BLE and ANT+` · `Pair as control` |
| `sheet / Pair as control — laptop` | 406 × 276 at 955, 79 416 | `ROLE`, `segmented`, caption | `Pair as control` · `Wahoo Kickr V5 · role Control` · `Pair as control` |
| `sheet / Change role — laptop` | 406 × 276 at 955, 80 364 | `ROLE`, `segmented`, caption | `Change role` · `Assioma Duo · currently Power` · `Save role` |

| test | before | after |
|---|---|---|
| instances of `cmp / sheet` | — | **6 of 6**; 0 hand-built cards left |
| instance box vs old card box | — | **identical on 6 of 6** (`dx 0 · dy 0`) |
| card child at the old coordinate | — | **39 of 39** (`title`, `line`, `rule`, action row, grip) |
| interactions on `Page 1` | 165 | **165** — 115 navigate-to · 29 open-overlay · 21 close-overlay |
| dangling destinations | 0 | **0** |
| boards / roots | 152 / 164 | **152 / 164** |
| pairwise overlap over 152 boards | 0 | **0** |

Open: the master holds the chrome only. A sheet that needs a form field set cannot carry it inside
the copy, so the segmented groups stay frame-level siblings above the instance — the same limit the
header master has for actions. The two variants differ in width only; the height is an instance
override, so a new sheet is a resize and three text overrides, not a redraw.

**Restored 2026-12-13 (dialog-and-sheet pass).** Re-reading the six sheets for the dead-exit sweep
found the links and part of the overrides gone: every `✕` / `cancel` / `btn-cancel` / primary carried
no interaction, three titles read `Add device` and all four laptop action labels read `Pair device` —
the re-instantiation that dropped the links took the text with them. Both are back: **16 links**
(12 `close-overlay`, 4 `navigate-to` — Export → `DSN-11 · Exporting — laptop`, Add device and Pair as
control → `L08 Devices`, Change role → `DSN-01 · Devices — roles and states`) and the overrides the
table above lists. Read back in a later call; `prototype-links.md` keeps the rows.

## The master rebuilt — 2026-12-13

**What was surplus.** `cmp / dialog` carried five children the dialogs never show: `head / close`
(the second exit), `body / slot-hint` (a placeholder string), `body / fmt` (the FIT/TCX/CSV
segmented control) and two alternate action rows, `actions / row-split-rev` and
`actions / row-single`. Ten of its twelve instances hid three or four of them as `void-*` copies —
14 `void-fmt`, 14 `void-row-split-rev`, 11 `void-row-single` page-wide, `void-close` on the three
`dialog / …` laptop frames.

**Why a rebuild and not a delete.** `remove()` on an instance descendant is still a no-op in this
build, and the component proxy still has no `addVariantProperty`; the surplus could only go by
replacing the master. Three masters now, one anatomy:

| master | tone | instances |
| --- | --- | --- |
| `cmp / dialog` | accent `#5B8CFF`, rule `#2A3340` | 1 — `dialog / Merge ride — laptop` |
| `cmp / dialog — warning` | `#F5A524` on the rule and the confirm | 1 — `dialog / Restore — laptop` |
| `cmp / dialog — danger` | `#FF6B6B` on the rule and the confirm | 3 — `Forget device`, `Delete 30 rides` (laptop), `DSN-08` laptop |

406 × 190 at `517, 355`, fill `#1F2630`, 1 px inner `#2A3340`, radius 12, clip on. Anatomy, and
nothing else: `head / title` (18/600, 320 × 24 at `0, 0`), `body / line` (15/400 secondary,
358 × 40 at `0, 0`), `rule` (358 × 1 at `24, 96`), `actions / row-split` (`btn-1` 171 × 48 outlined
`Cancel` at `0, 0`, `btn-2` 171 × 48 filled at `187, 0`). 13 shapes per instance, no hidden child.

**The old anatomy is not deleted, it is a second master.** `cmp / dialog — form` is the previous
406 × 274 three-row master, unchanged and still bound to its eleven instances — `DSN-11 · Export`
×4, `DSN-06 · Duplicate ride`, `DSN-14 · Paused`/`Resuming` ×6. `DSN-11` needs `fmt` **visible**
and `row-split-rev` / `row-single` as live alternatives, and the pause cards are 358 × 274; a
190-high master would have reflowed all eleven. Its remaining `void-*` copies are its own business
and are counted below, not as dialog leftovers.

| frame | master | box before → after | `void-*` before → after | links |
| --- | --- | --- | --- | --- |
| `dialog / Merge ride — laptop` | `cmp / dialog` | 406 × 190 @ 517, 355 → identical | 4 → **0** | `btn-1` close-overlay · `btn-2` → DSN-06 Merged ride |
| `dialog / Restore — laptop` | `cmp / dialog — warning` | identical | 4 → **0** | `btn-1` close-overlay · `btn-2` → DSN-08 Data & privacy |
| `dialog / Forget device — laptop` | `cmp / dialog — danger` | identical | 4 → **0** | `btn-1` close-overlay · `btn-2` → L08 Devices |
| `DSN-08 · Delete old rides — laptop` | `cmp / dialog — danger` | identical | 3 → **0** | `btn-1` close-overlay *(was navigate-to Retention)* · `btn-2` → DSN-08 Data & privacy |

The seven `dialog / … — phone` frames are **not** on this master: they instantiate
`cmp / notice-dialog` at 358 × 164 (padding 16, action row 44, no rule) and already carried **0**
`void-*`. One master cannot serve both breakpoints without moving every child — 358/24+358 inner
against 406/24+358, 44 against 48 — so the phone cards stay where they are; the two masters are the
two breakpoints of the same pattern, not two drawings of it.

Rewired by the swap: 8 links across the four frames (2 each). `DSN-08` laptop's `Cancel` used to
navigate to `DSN-08 · Retention`; it is now `close-overlay` like every other `Cancel`, so the page
reads 437 navigate-to · 29 open-overlay · 22 close-overlay instead of 438 / 29 / 21.

| test | before | after |
| --- | --- | --- |
| interactions on `Page 1` | 488 — 438 nav · 29 open · 21 close | **488** — 437 · 29 · 22 |
| dangling destinations | 0 | **0** |
| `void-*` inside the 12 dialog frames | 15 | **0** |
| `void-*` on the page | 73 | **58** |
| instance box vs card box | — | **identical on 4 of 4** (`dx 0 · dy 0`) |
| shapes per dialog instance | 19 | **13** |
| pairwise overlap over 164 roots | 0 | **0** |
| boards / roots | 152 / 164 | **152 / 164** |

Exported `dialog / Restore — laptop` after the swap: title, one line, warning rule, outlined
`Cancel`, filled confirm, no `✕`.

Open: the tone fills on the three masters are hex, not token-bound — `applyToken` on a shape created
in this session leaves `shape.tokens = {}` (tried five times, all four sets), so a theme switch will
not repaint them. Everything else on the page is still bound.

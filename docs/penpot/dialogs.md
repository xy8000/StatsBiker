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

- The laptop confirm still shows its `✕` in the head (`cmp / dialog` master) beside a `Cancel`
  button — two exits, same meaning. The master is used by the pause dialog too, so removing it is a
  master decision, not a local one.
- `#FF6B6B` on the confirm and `#46536A` on the cancel border are instance overrides of the
  `notice-dialog` / `dialog` action slots, not tokens: neither master carries a danger variant.

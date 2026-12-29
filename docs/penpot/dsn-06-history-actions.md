# DSN-06 — ride actions, duplicates and the data surfaces (2026-12-11)

One batch over the six CAP-04 rows that had no control anywhere: `DATA-07` duplicate merge,
`DATA-08` trim/rename/annotate, `DATA-09` retention with export-before-delete, `DATA-10`
backup/restore, `DATA-12` full export, `DATA-13` the athlete snapshot inside the ride.
Ten state frames, all in band E (`y 50 000`–`y 54 444`), and three text edits on screens that
already existed (`L11 Summary details`, `DSN-08 · Data & privacy` ×2).

Read the rows first: `DSN-08 · Data & privacy` already carried `Retention` and `Back up now`
as entries with no destination, and `L11`'s facts line already named the four averages. What
was missing was the surface behind each entry and one line inside the ride.

## Decisions

1. **Ride actions belong to the ride, not to the list.** The phone opens a sheet on the ride's
   own row (`Rename`, `Trim`, `Annotate`, `Delete`) with the ride's identity in its header, not
   a global menu. Cross-client: the laptop acts on the ride detail, where the chart is.
2. **Editing makes a revision, never an edit of the raw log.** Trim is drawn as two handles on
   the recorded axis with the discarded spans shaded, and the frame states the rule once:
   `saves revision 2, raw revision 1 stays`. Rename and annotate follow the same rule, which is
   why the sheet's caption carries it instead of three separate sentences.
3. **Duplicate detection names its evidence.** One line: same start, same three devices,
   content hash equal. Both sources are listed with their sample counts, and the note says the
   merge keeps both raw logs. The merged ride then lists its two sources
   (`r-2432 recorded 08:12 · r-2431 imported 08:14`) and states that nothing was resampled —
   which is DATA-05's resolved-series rule seen from the store side.
4. **Retention is a policy screen; deleting is a dialog.** The screen offers
   `Keep raw forever` (the default, and it says so), `12 months` and `6 months`, and computes
   the consequence of the selected policy (`30 rides · 812 MB`). Deletion is a separate,
   explicit confirmation that states the export is written first, and its action is the
   `action.destructive` variant (`#FF6B6B` fill, `#FFFFFF` label) with a danger severity icon.
   The phone uses the same two-step shape: policy screen, then `cmp / notice-dialog`.
5. **A restore is a switch, not a merge.** The backup screen says a restore lands in a fresh
   instance with the same ride IDs and summaries and spot-checked samples, that the old store
   stays, and that a file whose schema is newer than the app is refused with the reason on the
   row (`Not restorable` + a sentence). It also states the one thing DATA-10 was decided for:
   `A replica is not a backup: a deletion replicates.`
6. **DATA-12 has no action, on purpose.** Building the exporter is out of v1 scope
   (2026-12-04), so the design states the guarantee instead: an `EXPORT` block in the laptop's
   right column and one caption on the phone, both naming what the store must be able to dump —
   rides, settings, athlete values, templates, planned workouts — and that no record is locked
   in. A button that ships a format nobody can validate would be the lie here.
7. **DATA-13 is one line inside the ride.** `Snapshot in this ride · FTP 225 W · scale 100 %
   (n = 0) · effective 225 W · HR max 185 · zones FTP Z1–Z7` sits under the devices line on
   `L11`, so the ride names the values it was ridden at and the zone model it was scored with.
   It deliberately does not promise a history view — there is no athlete-value timeline.

## Frames

| frame | size | position | what it adds |
|---|---|---|---|
| `DSN-06 · Ride actions — phone` | 390×844 | 0, 50 000 | sheet over `13 History`: this ride, `Delete…` only since 2026-12-12 (Rename/Trim/Annotate removed; sheet 390 × 152) |
| ~~`DSN-06 · Trim — laptop`~~ | 1440×900 | 0, 50 900 | **deleted 2026-12-12** — editing rides is out of scope |
| `DSN-06 · Duplicate ride — laptop` | 1440×900 | 1488, 50 900 | `L12` + `cmp / dialog`: reason line, both sources, `Keep both` / `Merge into one` |
| `DSN-06 · Merged ride — laptop` | 1440×900 | 0, 51 800 | `L11` of the merged ride: both sources named, `both raw logs kept, nothing resampled` |
| `DSN-08 · Retention — laptop` | 1440×900 | 1488, 51 800 | three policies, consequence card, `NEVER DELETED` block, `Apply retention` |
| `DSN-08 · Delete old rides — laptop` | 1440×900 | 1488, 52 700 | the same screen + confirmation dialog, `Cancel` / `Export, then delete` |
| `DSN-08 · Backup & restore — laptop` | 1440×900 | 0, 52 700 | restorable file, refused newer-schema file, how a restore lands, `WHAT A BACKUP CONTAINS`, `Back up now` |
| `DSN-08 · Retention — phone` | 390×844 | 0, 53 600 | the same three policies and consequence, `Apply retention` |
| `DSN-08 · Delete old rides — phone` | 390×844 | 828, 53 600 | `cmp / notice-dialog`: severity icon, `Delete 30 rides?`, `Cancel` / `Export, then delete` |
| `DSN-08 · Backup & restore — phone` | 390×844 | 414, 53 600 | restorable file with `Restore`, refused newer-schema file, restore rules, `Back up now` |

Page holds **97 root boards**, no overlap pair (checked pairwise by box, not by eye).

## Edits on existing screens

| screen | edit |
|---|---|
| `L11 Summary details` | new `snapshot` line at 264,704 (1152×18, 12/400 `#A7B1C0`) |
| `DSN-08 · Data & privacy — phone` | `export-guarantee` caption at 16,744 (358×32, 11/400 `#6B7686`) |
| `DSN-08 · Data & privacy — laptop` | `EXPORT` heading at 848,488 and two-line guarantee at 848,512 (560 wide, 11/400 `#A7B1C0`) |

The laptop guarantee first landed at 264,686 and collided with the rollback caption already
there — moved into the right column, where OUTBOUND's note ends at 460 and 500 px were free.
That is the kind of collision a read-back never shows; the export did.

## Ride-details actions in the shared footer — issue 416 (2026-12-29)

The frozen `L11` frame draws `Delete…` and `Export` as a row inside the page body; the review
of 2026-12-26 found them 786 px (live `L04`) and 914 px (stored `L11`) below the fold, in an
action row of their own instead of the shell footer. The build therefore moves them into the
one wide footer (`LaptopShell` / `.sb-laptop-shell__footer` / `.sb-wide-action-bar`,
style-guide §19):

- wide `L04` `Ride complete` (live, finalised): shared footer at the window bottom, right
  aligned on the 24 px gutter, left → right `Delete…` (danger text action,
  `.sb-screen-summary__delete`, 13/600, ≥ 44 target) · `Export` (`button-secondary`, 200 × 44)
  · `Done` (`button-primary`, 200 × 44 — the one primary); `Quit` stays the header text action;
- wide `L11` `Ride details` (stored ride): the same footer with `Delete…` · `Export` and no
  primary — the header chevron is the way back;
- compact unchanged: bottom bar `Done` / `Back`, `Delete…` / `Export` in the `⋯` menu;
- no `.sb-screen-summary__wide-actions` in the body any more; the footer contract carries
  optional leading secondary / destructive actions before the one primary (the groundwork the
  batch actions of issue 419 build on).

## History multi-select and batch actions — issue 419 (2026-12-29)

Penpot is off since 2026-12-20, so this record is the design source for the multi-select pass
(the review comment of 2026-12-26 on issue 419 is the binding spec: Zielbild and
Umsetzungsanforderungen).

**Zielbild — wide `L12`.** A leading checkbox column joins the table on the review's column
plan over the 1152 column: **Checkbox 48 · DATE 152 · WORKOUT 356 · DURATION 152 · AVG W 132 ·
WORK 116 · Spacer 18 · SYNC 140 · Chevron 38 (= 1152)**. The cell is 48 px with a 44 × 44 hit
(the drawn box is 20 × 20: 1 px `color.border.strong`, `radius.sm`, `color.bg.surface`; checked
and indeterminate fill `color.accent.brand` with the `color.accent.on-brand` mark — the same
box anatomy as the `Also delete in Intervals.icu` row of issue 417). The header checkbox
carries `Select all` and the indeterminate state on a partial selection; the row stays 56 high,
the head band 40 (`type.caption` 11/600 uppercase on `color.accent.brand`, `.sb-table-band`).
A selected row is `data-checked="true"` on `color.bg.subtle`; focus stays the square 1 px
`color.accent.brand` rim (`data-selected`) — focus ≠ selection.

**Zielbild — compact `13 History`.** The same checkbox before each row: a 44 × 44 hit in the
358 px row, the text column the remaining 314 px, the row still 72 high. The filter block
carries a `Select all` text action (44 px target); the count line (`3 selected`, 13/400
`color.text.secondary`, tabular) with `Clear selection` (13/600 `color.accent.brand`, ≥ 44)
appears under the filters only while a selection is active — wide draws the same pair right
of `Clear filters`.

**Selection model.** `#checkedIds` (Set) plus `#anchorId` (the last toggled/clicked row);
focus stays `#focusedId` (`#selectedRideId`). Click a row body opens the ride; a checkbox
click toggles; Ctrl/Cmd-click on a row toggles without opening; Shift-click selects the range
from the anchor in the current sort order (replacing; Ctrl/Cmd makes it additive) and the
clicked row becomes the new anchor. Keyboard: ↑/↓ moves focus, Space toggles the focused row,
Shift+↑/↓ extends the selection and moves focus, Enter opens, `Ctrl/Cmd+A` marks every
**filtered** row while the focus is in the screen and no listbox / sheet / dialog is open,
Escape clears the selection first, then the listbox / sheet / dialog. **The filter applies
first:** the selection is pruned to the ids of the current read on every render (range /
template / DTO change drop the hidden ids), select-all only takes the filtered rows, a sort
change keeps the set (the range follows the new order), `Clear filters` resurrects nothing,
an empty list empties the selection and opening a ride unmounts History (selection gone).

**Batch bar.** Wide: the shared shell footer (`.sb-wide-action-bar`, issue 416) — left the
destructive text action `Delete 3…` (`color.status.danger`, 13/600, `.sb-wide-action-bar__footer-danger`,
≥ 44), right `Sync 3` as the one primary (200 × 44). Compact: the contract
`BottomBarTwoAction` in the tab bar's place — Secondary `Delete 3` (destructive label), Primary
`Sync 3`, 56 px slots. `Sync N` counts the selection and is disabled when no checked ride can
be queued or repaired (`localOnly` / `pending` / `failed`); `Delete N…` is always active for
N > 0. With no selection the footer hides and the tab bar returns.

**Words and states.** `Delete N…` / `Sync N` with `1 ride` / `N rides` where the count reads as
a phrase (`Delete 3 rides?`, `Deletes 3 rides and their samples on this device.`, `Delete 3`).
Result line above the list (13/400, errors in `color.status.danger`): `Queued 3 rides` ·
`2 queued · 1 already synced` · `1 of 3 failed: <reason>`; it clears on the next read or filter
change. The batch delete confirmation reuses the #417 `DialogDanger`: title `Delete 3 rides?`
(single ride keeps `Delete this ride?`), the #417 consequence body, the opt-in row
`Also delete in Intervals.icu (2 of 3 synced)` only while at least one checked ride has
`intervals` in `HistoryRideDto.remoteTargets` (off by default, payload `remote` only when
ticked), buttons `Cancel` / `Delete 3`. Partial delete: `deleted` rows leave the list and the
selection, `failed` rows stay listed **and checked**, the result line names the first failure.
Batch sync clears the selection, prints the result line and re-reads `ride_history` (rows show
`pending`); the stop words read `Nothing was queued: ride upload is off.` / `Nothing was queued:
the Intervals.icu key was rejected.`

## Masters

Adopted: `screen-header`, `screen-header-phone`, `nav-rail`, `dialog`, `notice-dialog`,
`section-label`, `button-primary`, `button-secondary`, `pref-row-phone` (4× on the actions
sheet), `chip-status` (built, then removed as redundant with the "The default." caption).

Hand-built, and therefore reported rather than redrawn twice:

- **`radio-row`** — a 16 px radio (ring `#46536A` 1 px / `#5B8CFF` 1.5 px + 8 px dot), label
  and caption on one 56 (laptop) or 64 (phone) row. Used by `DSN-08 · Retention` both clients.
- **`file-row`** — name, meta line, right-hand action or refusal flag. Used 2× on each
  backup frame; the phone's `Restore` sits in a transparent 88×44 hit board.
- **`button-destructive`** — no master: the destructive action is a `button-primary` or a
  `notice-dialog` slot with its fill and label overridden to `#FF6B6B` / `#FFFFFF`
  (style guide §8 `action.destructive`). Two frames depend on the override.
- **`dialog-body`** — both dialogs carry a separate 358×136 body board at 541,363, because a
  component instance cannot host content. `cmp / dialog`'s own `slot-hint` is hidden.

## Adoption, counted

Frame-level `cmp / …` children: actions 1 (+4 sheet rows), trim 4, duplicate 3, merged 2,
retention laptop 4, delete laptop 5, backup laptop 4, retention phone 2, delete phone 3,
backup phone 2. Everything with a master is an instance; the boards above are the only
hand-drawn patterns, and each is named here so it can become a master.

## History filter row — `DATA-03` (2026-12-12)

**Measured before building.** Both history surfaces already carried the controls; what the
laptop did not have was a row. `13 History` had `filters` at `16,72` · 358 × 40 with a
`cmp / segmented` (176 × 40, `30 days` / `All`) and a `cmp / interval-chip` (124 × 40 since 2026-12-12, §29) inside a
124 × 40 `chip-hit`. `L12 History` had the same three chips pinned in the 1440 header at
`972 / 1104 / 1236, 12` — a fixed x that collides with the header title at 1200 (the title box
is 796 wide from 324, ending 1120; the chips start at 972).

| Frame | Row box | Range control | Template control | Sort | List |
| --- | --- | --- | --- | --- | --- |
| `13 History` | `16,72` · 358 × 40 | `cmp / segmented` 176 × 40 (`30 days` active / `All`) | `cmp / interval-chip` 124 × 40 in a 124 × 40 hit, 13/600, label re-boxed `250…350` right, `▾` at `360,80` · 12 × 24 | — | rows at `144`, `month` at `120`: **unmoved** |
| `L12 History` | `264,64` · 1152 × 40 | `cmp / segmented` 176 × 40 at row `16,0` | `cmp / interval-chip` 140 × 40 at row `208,0`, 13/600, `▾` at `580,72` | `cmp / interval-chip` 124 × 40 at row `364,0` (`SORT: NEWEST`) | `history-table` at `104`: **0 rows moved** |

The laptop row takes the 40 px that already separated the 64-high header from the table at 104, so
the table does not shift. Its three header chips were moved into the row; the `30 DAYS` chip was
dropped because the range is now the segmented (one less `interval-chip` on the frame, one more
`segmented`). A `clear-filters` 13/600 action sits at row `1032…1152,12`, **hidden** — it is shown
only when a filter narrows the set, exactly like the empty state's own action, and it clears both
controls rather than restoring a default.

**Verification by pixels** (`ImageChops`, full-frame PNG):
`13 History` bbox `(275,84)-(372,95)`, **458** changed px — the chip label and the caret.
`L12 History` bbox `(280,20)-(1360,104)`, **21 865** changed px — header `972…1360, 12…52`
(three chips out) and the row `280…745, 64…104` (segmented + two chips + caret). No other region.

**Empty result.** `DSN-06 · No rides match — phone` still carries `cmp / empty-state` with
`No rides match`, `No ride in this range used that template.` and the `Clear filters` action shown
on its own 358 line; not touched by this pass.

### The template chip's label overflowed — fixed 2026-12-12

Measured on `13 History`: `chip-hit` and `cmp / interval-chip` were `124 × 40` at `250, 72`; the
`label` box was the full `124` wide with `align: right`, so `ALL TEMPLATES` ink ran
`285.2 … 374.0` — its right edge **on the chip edge, 0 px of the documented 8 px inset** — and the
`tmpl-caret` (`360, 80` · 12 × 24, 11 px) sat over the last 7.5 px of the label.

The row has room: `segmented` ends at 192, the chip began at 250, so **58 px of slack** sat between
them. The chip was widened to the same anatomy `L12 History` already uses: **8 px inset + 96 px
label box + 8 px + 20 px caret + 8 px = 140 px**. Now: `chip-hit` / chip / `bg` `140 × 40` at
`234, 72`; `label` `96 × 40` at chip-local `8, 0`, ink `245.6 … 334.4`; `tmpl-caret` `20 × 40` at
`346, 72`, 13 px, ink `359.5 … 366`; right inset **8 px**. Gap to the segmented is 42 px, so the
widen did not touch it. Text overlaps: **10 same-parent / 11 all-pairs before and after, 0 new**;
shapes outside the frame **0**.

## Edit surfaces — rename, note, trim (`DATA-08`, 2026-12-12) — **withdrawn**

**Withdrawn the same day: editing rides is out of scope.** The operator removed trim, rename and
annotation, so all three frames below were deleted from `Page 1` (roots 118 → 115) and the history
action sheet keeps only `Delete…`. OpenProject WP 379 and its story 565 are `Rejected`, priority
`Low`, with the reason in the description. What follows records the deleted surfaces; none of them
exists in the file now.

Two new state frames, cloned one-to-one from the two detail surfaces so that neither base frame
loses what it is evidence for (`05 Summary` carries the phone's export popover, `L11 Summary
details` the export button). Page roots **117** at the time of the build.

| Frame | At | Surface |
| --- | --- | --- |
| `DSN-06 · Edit ride — laptop` | `2976, 50900` · 1440 × 900 | `cmp / dialog` 406 × 274 at `517,313` + a `dialog-body` sibling 358 × 136 at `541,363` |
| `DSN-06 · Edit ride — phone` | `2976, 53600` · 390 × 844 | `edit-scrim` 390 × 844 (`#000000` 45 %) + `edit-sheet` 390 × 340 at `0,504` |

**The dialog's `body` slot cannot host a text field.** `instance.appendChild` into a copy throws
`Cannot change the structure of a component copy`, and the master's only nested control is the
hidden `fmt` (a `segmented-3`), so a field would have to be added to the master — which would put
a rename field inside all six dialogs. The fields are therefore drawn in the documented sibling
`dialog-body` at the slot's box, exactly as the four `DSN-11` states draw theirs.

| Part | Box (parent-relative) | Content |
| --- | --- | --- |
| `dialog-body / field-name` | `0,0` · 358 × 36 | `NAME` 11/600 `#6B7686`, value `Sweet Spot 3 × 10` 15/600 |
| `dialog-body / field-note` | `0,42` · 358 × 44 | `NOTE`, placeholder `Add a note — saved with the revision` 13/400 `#6B7686` |
| `dialog-body / trim-row` | `0,92` · 358 × 24 | `TRIM` · `full ride · 1:04:12` · `Trim  ›` (13/600 `#5B8CFF`) |
| `dialog-body / revision-note` | `0,122` · 358 × 14 | `Saves revision 2 · raw revision 1 stays readable` |
| dialog actions | `row-split` | `Cancel` / `Save revision` |

Phone sheet, local boxes: `grabber` 36 × 4 at `177,10`, `title` `Edit ride` 18/600 at `16,24`,
`close` at `344,28`, `rule` at `16,56`, `field-name` 358 × 44 at `16,68`, `field-note` 358 × 52 at
`16,120`, `trim-row` 358 × 28 at `16,180`, `revision-note` at `16,216`, `btn-cancel` and
`btn-save` 171 × 40 at `16,282` / `203,282`. The two buttons are hand-drawn boards (bg + label) —
the library's 200-wide button masters cannot shrink to 171 without their `bg` overhanging.

**What the trim action promises, in one line:** trimming writes `revision 2` and leaves `raw
revision 1` readable — the ride log is never mutated in place. Rename and note carry the same rule,
which is why the sheet states it once, under the fields, rather than three times.

**Verification by pixels** (`ImageChops`, full frame): phone bbox `(0,0)-(390,844)`,
**305 121** changed px — the scrim covers the frame, the sheet `0,504…844` is the drawn object.
Laptop bbox `(265,312)-(1253,668)`, **112 882** changed px, of which **110 003** are inside the
dialog box `517…923 × 313…587`; 2 837 are the facts line at `265…718, 653…667` and 42 the chart
trace at `951…1252, 312…350` — the clone re-rendered those two texts, no box moved (facts still
`264,648`, chart still `264,104`). New root overlaps: **0**.

## Still open

- **`DATA-08` is withdrawn** (2026-12-12): editing rides is out of scope, trim/rename/annotation
  are gone and the two frames plus the trim frame were deleted. WP 379 and story 565 are `Rejected`.
- **Merge is laptop-only.** The phone's duplicate arrives through an import and is merged on the
  laptop; the phone states nothing about it. That is a decision, not an omission — the phone's
  history row has 26 px of slack, the same reason `DATA-05` exports from the row.
- **`nav-rail` defaults to History active.** The two new settings frames switch the bar to
  `Settings` by override; `DSN-08 · Data & privacy`, `DSN-09` and `L07 Settings` still light
  `History`, which is wrong on every one of them. Fix the master, then drop the overrides.
- **`cmp / pref-row` is 464 wide with absolute children**, so the laptop's list rows are still
  hand-built at 1152. Same finding as `dsn-08-athlete-settings.md`, still open.

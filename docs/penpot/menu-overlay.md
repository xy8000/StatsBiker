# The overflow menu — one surface for the 60 `⋯` slots

2026-12-13. The click audit's largest single gap: `47 menu-slot` (re-measured today: **60** controls —
51 laptop `menu-slot` in `cmp / screen-header` plus `DSN-12`'s `header>menu-slot`, 9 phone `menu`
boards) with no destination, because no menu surface existed. This pass builds one.

**State of the pass: partial.** The two overlay boards and their 8 internal links are on the canvas
and were read back before the transport dropped. Wiring the 60 slots did **not** run: the plugin tab
unbound mid-pass (`No Penpot sessions are connected` on two calls after `the plugin connection
closed`), so the operator has to reconnect — *File → MCP server → Connect* in the Penpot tab (and
click into the window if it slept). Resume with **§Resume**.

## The surface

One menu, staged at both device widths — the same rule as the ten dialogs in `dialogs.md`: an
overlay board is the size of the device frame, so a single board cannot open over both a 390 and a
1440 screen. One anatomy, two boards.

| | phone | laptop |
|---|---|---|
| board | `menu / Overflow — phone` 390 × 844 at `0, 67 060` | `menu / Overflow — laptop` 1440 × 900 at `438, 72 236` |
| scrim | `scrim` 390 × 844, `#000000` at **opacity 0.6** (the dialog family's value) | `scrim` 1440 × 900, same |
| card | `menu-card` 190 × 136, `#161B22`, r8, at **184, 66** | `menu-card` 190 × 136 at **1226, 60** |
| rows | `item-export` / `item-sync` / `item-diagnostics`, 174 × 40 r6 at `8, 8 · 48 · 88` | same |
| label | `item-label` 150 × 40 at `12, 0`, 13/600 `#F2F5F9`, `va: center` | same |

The card is **right-aligned under the slot**, 8 px below it: phone `menu` is 44 × 44 at `330, 18` →
`374 − 190 = 184`, `18 + 44 + 4 = 66` (the geometry `05 Summary`'s hand-built `menu-popover` already
had); laptop `menu-slot` is 40 × 40 at `1376, 12` → `1416 − 190 = 1226`, `12 + 40 + 8 = 60`.

Anatomy is **adopted, not invented**: it is the old `05 Summary` `menu-popover` (`#161B22`, r8, one
174 × 40 row at 8,8, label 13/600 at x12) promoted to the file's only menu surface. The hand-built
popover is therefore a duplicate and is removed in §Resume.

`menu` is 40 × 40 in the style guide as a *glyph button*; this is its surface, and the style guide's
"never a substitute for a visible control" still holds — every row here is a destination that has no
visible control in the screen's own header.

## The rows

Three rows, identical in meaning on both clients, all leading to frames that exist:

| row | phone → | laptop → |
|---|---|---|
| `Export ride · FIT` | `DSN-11 · Export — phone` | `DSN-11 · Export — laptop` |
| `Sync` | `12 Sync` | `L10 Sync` |
| `Diagnostics` | `DSN-09 · Diagnostics — phone` | `DSN-09 · Diagnostics — laptop` |

- `Export` is the recorded purpose of the phone summary's `⋯` (see `dsn-11-export.md` §1: the phone
  has no detail screen and the bar has 26 px free). It is the one row that belongs to a ride.
- **Deviation, recorded:** a shared surface carries the export row on every screen that has a `⋯`,
  including device and sheet screens where no ride is being looked at. A per-screen row set would
  need a variant API this plugin build does not expose (`comp` is `constructor`-only), and two
  hand-built menus are the defect this pass removes. No `⋯` sits on a ride in progress (`L03`/`L05`
  lost their slot in the 2026-12-12 pass; `04`/`07` never had one), so the wrong-row case cannot be
  reached mid-ride.
- `Settings` is deliberately **not** a row: both clients already carry it as a visible control
  (phone `action-slot` gear, laptop rail item 5), and a menu row for it would be the substitute the
  style guide forbids.

## Close behaviour

| exit | how | state |
|---|---|---|
| scrim tap | `scrim` → `close-overlay` on both boards | **wired, read back** |
| `Escape` | product behaviour, documented here | **not prototypable** — Penpot's interactions are click / mouse-enter / after-delay; there is no key trigger, so nothing is drawn for it and no link is claimed |
| row tap | `navigate-to` the row's screen | **wired, read back** (6 links) |

## Counts

| | interactions |
|---|---:|
| before the pass (measured 2026-12-13) | **443** — 403 navigate-to · 29 open-overlay · 11 close-overlay, on 106 frames |
| after the two boards (this state) | **451** — 409 · 31 · 13 |
| after wiring the 56 visible slots (target) | **507** — 409 · 85 · 13 |

The 60 slots are 56 visible + 4 hidden. A hidden layer cannot be a click target, so the four
`visible = false` slots (`L06 Setup`, `L02 Ready to ride`, `DSN-11 · File — laptop`,
`L06 Setup · Continue — laptop`) stay unwired **by design** and are reported, not counted as dead.

## Resume

1. Reconnect the tab, then read `penpot.root.children.length` (**expect 167** — 165 + the two new
   boards) and the two overlay boards by name before any write.
2. Re-collect every shape named `menu-slot` or `menu` outside `COMPONENTS` and the two overlays.
   **Skip any that already carries an `open-overlay`** — the dropped call may have applied some of
   its first 20.
3. Wire each visible slot to the overlay of its own device width (`root.width < 600` → phone):

```js
e.shape.addInteraction('click', { type: 'open-overlay', destination: dest, preserveScrollPosition: false });
// read back: e.shape.interactions[0].action.type === 'open-overlay' && ...destination.id === dest.id
```

4. Delete `05 Summary`'s `menu-popover` (frame child, not a component copy — `remove()` works) after
   its `menu` slot is wired: it is the second hand-made version of this surface, and it ships
   permanently visible over the summary, which is the state the overlay replaces.
5. Verify: every `menu-slot`/`menu` control carries `open-overlay` with the right destination; count
   `N interactions · 0 dangling`; assert the two new boards overlap no other root (they sit 48 below
   the last board in their column: phone column bottom was 67 012, laptop column 72 188).
6. Update `prototype-links.md` (counts + the new table rows), `button-audit.md` (the `menu-slot`
   family drops out of `no destination`: 47 → 0), and `open-fixes.md` item 9 if the slots move.

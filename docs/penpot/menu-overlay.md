# The overflow menu — one surface for the 60 `⋯` slots

2026-12-13. The click audit's largest single gap: `47 menu-slot` (re-measured today: **60** controls —
51 laptop `menu-slot` in `cmp / screen-header` plus `DSN-12`'s `header>menu-slot`, 9 phone `menu`
boards) with no destination, because no menu surface existed. This pass builds one.

**State of the pass: complete** (re-read 2026-12-13 21:58). The pass ran in two parts: the two overlay
boards and their 8 internal links went on the canvas in the first run, which then lost the plugin tab
(`No Penpot sessions are connected`; `hermes mcp test penpot` stayed green — the tab, not the server).
The resumed run wired the 56 visible slots, retired the duplicate popover and verified the counts.
**56 of 56 visible slots carry `open-overlay` with their own device's board; 0 dead; 0 dangling;
0 overlaps; 506 interactions** (`408 navigate-to · 85 open-overlay · 13 close-overlay`).
See **§Resume** for what the resumed run actually did.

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
| after the two boards (first run) | **451** — 409 · 31 · 13 |
| after the 56 visible slots | **507** — 409 · 85 · 13 |
| after retiring `05 Summary`'s `menu-popover` | **506** — 408 · 85 · 13 |
| dangling / dead `menu-slot` (re-read) | **0 / 0** |

The last row is one navigate-to below the slot target, and it is the popover's own
`menu-popover>item-export` link leaving with the board it sat on. That row was the hand-built predecessor
of the overlay's `Export ride · FIT` row, so the destination is still reachable — from the row that
replaces it. 56 slots × 1 `open-overlay` is exactly the 85 − 29 = 56 growth.

The 60 slots are 56 visible + 4 hidden. A hidden layer cannot be a click target, so the four
`visible = false` slots (`L06 Setup`, `L02 Ready to ride`, `DSN-11 · File — laptop`,
`L06 Setup · Continue — laptop`) stay unwired **by design** and are reported, not counted as dead.

## Resume

**Done 2026-12-13 21:54–21:58** — the record of what the resumed run found and did.

1. Read back before writing: `penpot.root.children.length` = **167**, both boards present at their
   recorded boxes, `scrim` carrying `close-overlay`, the 3 rows carrying `navigate-to`.
   Interactions re-measured **451 · 409 / 31 / 13**, i.e. the in-flight batch of 20 from the dropped
   run had applied **nothing** (every `menu-slot`/`menu` read `interactions: []`).
2. Wired 56 visible slots to their device's overlay, one `addInteraction('click', {type:
   'open-overlay', destination, preserveScrollPosition: false})` each. Device is the width of the
   slot's root frame (`< 600` → phone). **Trap hit and repaired:** the first batch walked `COMPONENTS`
   as a frame and wired the `menu-slot` inside the `cmp / screen-header` master — removed with
   `interaction.remove()` and re-verified (`COMPONENTS` subtree: 0 interactions). An interaction on the
   master would have put a laptop-overlay link on every instance.
3. Deleted `05 Summary`'s `menu-popover` (board 190 × 56 at `184, 24846`, one `item-export` child):
   `05 Summary` children 19 → 18, 0 `menu-popover` left in the file.
4. Verified: **506** interactions, **0 dangling** (every `navigate-to`/`open-overlay` destination is a
   shape still in the tree), 56 visible slots each with exactly 1 `open-overlay` naming its device,
   4 hidden slots with none, 0 rectangle overlaps between the two overlay boards and the other 165
   roots, `COMPONENTS` subtree clean.
5. Docs: this file, `prototype-links.md` (counts + per-frame re-read + the menu rows), `button-audit.md`
   (the `menu-slot` family leaves `no destination`: 47 → 0).

**Not verifiable from inside the plugin:** the row taps navigate away and the scrim closes, but a
runtime click on a row inside an overlay cannot be triggered through MCP; the links are proven by
read-back, not by a click. `Escape` stays product behaviour — see §Close behaviour.

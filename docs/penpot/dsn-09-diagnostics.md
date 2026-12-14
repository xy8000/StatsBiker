# DSN-09 — diagnostics and the connection log

Built 2026-12-10 from WP 809 (`[CAP-07] DSN-09 — Design: diagnostics and connection log`).
No screen existed; five frames were built from masters in band C8. Reachability into the ride
was added to `05 Summary` and `L04 Summary` rather than by drawing a second log.

## Decisions the WP asked for

1. **Diagnostics is one screen with sections, not tabs.** Build, storage, capabilities and
   the two log entries fit one scroll on both clients; tabs would hide half the facts behind a
   second tap on the one screen an operator opens *because* something is wrong. The export sits
   in the screen's own action area (phone footer bar, `EXPORT` block on the laptop), so the file
   is one action from the facts it contains.
2. **The per-ride log is one frame per client and is reached from three places.** From the ride:
   `L04 Summary` carries a `Connection log` secondary action beside `Done`, and on the phone the
   summary header's overflow (`⋯`) opens the ride menu that holds it. From diagnostics:
   `Connection log — last ride`. All three lead to the same two frames (`Connection log — phone`,
   `Connection log — laptop`); the log is never duplicated into the summary.
3. **Screen versus export.** The screen shows the one-line record: time, source, code, message.
   The export adds the raw payload and the device ID. Both files (`.txt`, `.json`) carry every
   entry — DEV-10 forbids one format omitting a line the other has — and the text file is the
   same lines as the screen, readable without tooling.
4. **The capability matrix belongs in diagnostics, not setup.** Setup (PLT-21) asks for the
   permission *before* the first ride; diagnostics states what the device reports *now*:
   `Available`, `Not on this device`, `Allowed`, `Granted`. Different questions, different
   screens, and each row carries a dot **and** a word — the state never rests on hue alone.
5. **A long log stays readable by shape, not by truncation.** Fixed column widths, 44 px rows
   (phone 56 px with the message on its own line), a fixed header row and filter, and
   `124 earlier entries — scroll to load` at the bottom. Nothing is collapsed into a summary
   that hides an error; the file is the complete record.
6. **`No ride logged yet` is its own state.** DEV-10's log begins with the first ride, so the
   empty frame names what the log will hold (connect, disconnect, error code, control timeout,
   setpoint decision) instead of showing zeros, and offers the way back to diagnostics.
7. **The setpoint log is a filter, not a second screen.** ERG-04 writes every setpoint write,
   retry, fault decision and notice transition into DEV-10's per-ride log, so `Setpoint` is one
   of the three filter segments on the same surface — two screens over one record would drift.
8. **Nothing is uploaded.** `WHAT LEAVES` states it in the interface: the report is written where
   the operator chooses and nothing is uploaded, and the JSON keeps the payload the screen does not
   show.

## Masters added

| master | size | children | used by |
|---|---|---|---|
| `cmp / log-row` | 358×56 | rule, time, source, code, msg | 9 rows in `Connection log — phone` |
| `cmp / log-row-wide` | 1152×44 | rule, time, source, code, msg | 13 rows in `Connection log — laptop` |
| `cmp / cap-row-wide` | 560×56 | rule, dot, label, state, hidden chevron | 6 build/storage rows and 4 capability rows on `Diagnostics — laptop`, 2 log rows |

All three were declared on the page, made components, and moved onto `COMPONENTS`; a board first
created inside `COMPONENTS` cannot be converted (`appendChild` refuses a nested shape), so the
order is create → `createComponent` → move into the library board.

## Frames

| frame | size | position | what it shows |
|---|---|---|---|
| `DSN-09 · Diagnostics — phone` | 390×844 | 0, 42 700 | build, storage, four capability rows, the log entry and the export bar (schema row removed 2026-12-12, §29) |
| `DSN-09 · Diagnostics — laptop` | 1440×900 | 1488, 42 700 | the same facts in two columns, a preview of the report, one `Export` action (§29) |
| `DSN-09 · Connection log — phone` | 390×844 | 0, 43 700 | ride line, `All / Connection / Setpoint`, nine entries ending in the disconnect, export bar |
| `DSN-09 · Connection log — laptop` | 1440×900 | 1488, 43 700 | 13 entries in four columns, the `0x05` write rejection and the control timeout, one `Export` (§29) |
| `DSN-09 · No ride logged — phone` | 390×844 | 0, 44 700 | the empty log and what it will hold; **no route out since 2026-12-12** — the `Open diagnostics` button (200×40 at 16, 45 224) is `visible = false`, kept as an instance, and the diagnostics/connection-log frames are untouched |

`05 Summary` gained a visible `⋯` in the header action slot (hidden placeholder until now);
`L04 Summary` gained the `Connection log` secondary action at 1016, 16 912. TV band moved to
`y 45 600`; page holds 72 root boards, 0 overlaps, all five frames exported.

## Open items (reported, not silently changed)

- **`cmp / toggle` and `cmp / sheet` still do not exist.** The phone export is one primary action
  (`Export report`) that opens a format sheet, and that sheet is not drawn: no sheet master
  exists (reported since DSN-07). The laptop needs no sheet because both formats are buttons.
- **The phone capability matrix reuses `cmp / perm-row`.** Its leading checkbox reads as a
  permission, which is nearly right on `08 Setup` but wrong for `ANT+ — Not on this device`.
  A `cmp / cap-row` (phone, 358×56, dot instead of checkbox) should be built in the same pass as
  the toggle master; until then the row carries a status word that no state relies on.
- **`cmp / pref-row-phone`'s value slot is 124 wide.** Rows carrying `412 MB · 1.6 GB free` were
  widened per instance to 232. The master should take a flexible value slot.
- **Raw detail exists only in the file.** BLE advertisements, GATT status bytes and the setpoint
  ramp curve are not shown on screen. DEV-10 asks for entries, not packets; if the operator wants
  a raw mode it is a new state, not a resize of this one.
- **The ride-side entry on the phone is an overflow, not a row.** `05 Summary` is full (bottom bar
  `Quit` / `Done`), so the log sits behind `⋯`. If the operator prefers a visible row, the summary
  needs a second action row and a taller frame — a layout decision, not a fix.

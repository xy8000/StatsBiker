# DSN-09 — diagnostics and the connection log

Built 2026-12-10 from WP 809 (`[CAP-07] DSN-09 — Design: diagnostics and connection log`).
No screen existed; five frames were built from masters in band C8. Reachability into the ride
was added to `05 Summary` and `L04 Summary` rather than by drawing a second log.

## Decisions the WP asked for

1. **Diagnostics is one screen with sections, not tabs.** Build, storage, capabilities and
   the two log entries fit one scroll on both clients; tabs would hide half the facts behind a
   second tap on the one screen an operator opens *because* something is wrong. The export sits
   in the screen's own action area (phone footer bar, `EXPORT` block on the laptop), so the file
   is one action from the facts it contains. **Amended 2026-12-29 (#410):** the laptop `EXPORT`
   block sits in the same content box as the rows — `Export JSON` starts on the label edge, the
   two buttons share the 528 px content width evenly (260 each at 1440, 244 each at 1200, gap
   `space.2` = 8), height 44, `Export text` closes on the value edge. It never stops short of
   the content edge.
2. **The per-ride log is one frame per client and is reached from three places.** From the ride:
   `L04 Summary` carries a `Connection log` secondary action beside `Done`, and on the phone the
   summary header's overflow (`⋯`) opens the ride menu that holds it. From diagnostics:
   `Connection log — last ride`. All three lead to the same two frames (`Connection log — phone`,
   `Connection log — laptop`); the log is never duplicated into the summary. **Amended
   2026-12-29 (#411):** the `LOGS` section under Diagnostics is the single entry — the Settings
   hub carries no `Connection log` row, and `09`/`L07` lost it with its dialog, handlers, state
   and copy. `LOGS` lays the overline `LOGS` over the `Sync` and `Connection log — last ride`
   rows; the export dialog stays there.
3. **Screen versus export.** The screen shows the one-line record: time, source, code, message.
   The export adds the raw payload and the device ID. Both files (`.txt`, `.json`) carry every
   entry — DEV-10 forbids one format omitting a line the other has — and the text file is the
   same lines as the screen, readable without tooling.
4. **The capability matrix belongs in diagnostics, not setup.** Setup (PLT-21) asks for the
   permission *before* the first ride; diagnostics states what the device reports *now*:
   `Available`, `Not on this device`, `Allowed`, `Granted`. Different questions, different
   screens, and each row carries a dot **and** a word — the state never rests on hue alone.
   **Amended 2026-12-28 (issue #494):** the matrix gains the fifth row `localNetwork` — the
   cluster's LAN discovery permission: `allowed` where the platform has no such permission to ask
   for (the Linux laptop's mDNS, Android below API 37) and `allowed` / `denied` / `notAsked` from
   Android 17 (API 37) `ACCESS_LOCAL_NETWORK` on. The setup rows of PLT-21 stay setup-only — the
   matrix is the one capability truth (UI-46). The frames below predate the row and stay
   read-only.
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
   show. *(Shipped realization, #497: the sentence is the rule line of the Connection log export
   dialog (`screens.settings.connectionLogDialog.rule`), not a caption on a hub card.)*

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

## Error reports — PLT-25 (amended 2026-12-26, **approved 2026-12-26**)

**Operator (2026-12-26), verbatim:** „Kein PR apk. Baue bitte einen Error Capture screen für die
APK (ggf. für alle Plattformen?) Das ist ein Feature und auch als solches zu sehen. Implementieren
und Release" — after the v0.1.19 release APK passed `scripts/apk_launch_test.py` T1–T6 yet died on
the phone before the first frame with no visible error. **Penpot is off (2026-12-20): no frame is
drawn; this written record is the design source** (with `docs/requirements.md` §8.13, `PLT-25` and
`docs/style-guide.md`). The open design record for a later frame is stated in §1's matrix row.

**Decision 9 — its own screen, not a third list inside Diagnostics.** The Error reports screen
opens when the store failed (`Startup::Failed`): its commands (`error_reports`,
`clear_error_reports`, `export_error_reports`, and the writer `record_boot_failure` the failed
start calls) read and write the error-report directory through their own
port and never wait for the shell. Diagnostics therefore carries one **entry row**
`Error reports · <count>` under `LOGS`, and the startup-failure state (the shell's error view)
carries an `Error reports` button beside `Retry` and `Details`. Settings reaches the screen through
its Diagnostics entry in the `App` section — no second Settings entry.

**Decision 10 — newest first, one line per report, the full text one tap away.** The list row is
the kind word (`Launch`, `Android crash`, `Rust panic`, `Start error`), the time
(`YYYY-MM-DD HH:MM`, 24-hour, device timezone, `Unknown time` without one) and the one-line message
(the report's `message:` line, else its first line, cut at 140 characters; the launch breadcrumb,
one line per process start, names its newest line — the start the row's time reads — not the
oldest one still in the file). The newest report is
open by default; tapping a row shows the full report text in a selectable monospace panel, so
nothing has to leave the device to be read.

**Decision 11 — one action row, `Copy` · `Export` · `Export all` · `Delete all`.** `Copy` copies
the selected report's text. `Export` writes the selected report and `Export all` writes all reports
as one `.txt`, both through the existing save dialog and atomic write, showing the same written
line as the diagnostics export (`Written <file> · <size> · <path>`). `Delete all` is the
destructive action and goes through the shared danger confirmation; only the confirmation calls
`clear_error_reports`. Nothing is uploaded.

**Decision 12 — honest empty state and a bounded store.** `No error reports` with what would
leave a report (a failed launch, a crash, a start error). The store holds at most 10 files and
256 KB in total, oldest deleted first — on both the Kotlin and the Rust writer, and the reader
applies the same ten-report / 256 KB cap.

**Diagnostics export.** `Export diagnostics` (JSON + text) gains the `errors` section: one entry
per report with `file_name`, `kind`, `timestamp_ms` and the verbatim text. With no report the
export is unchanged.

**Compositions (NFR-63, style guide).**

- **Compact 390:** `ScreenHeaderPhone` `Error reports` with back; one action row (buttons wrap,
  each at the 44 px floor); the report list (56 px rows — kind + time on the first line, the
  message on the second); the `REPORT TEXT` section with the selectable `<pre>`; status/error line
  left. The empty state replaces list and detail. The delete
  confirmation is `DialogShell` + `DialogDanger`.
- **Wide 1440:** inside the `LaptopShell` (header `Error reports`, Settings rail item lit, back
  chevron), two columns: action row + list + status/error line left, the report detail right; the
  `<pre>` is no longer height-capped on the wide screen. Opened from the startup-failure state
  there is no LaptopShell, so the screen draws its own `ScreenHeaderPhone` with back. No new
  master is owed; the screen uses
  the contract components (`ScreenHeaderPhone`, `ButtonPrimary`, `ButtonSecondary`, `EmptyState`,
  `SectionLabel`, `DialogShell`, `DialogDanger`).

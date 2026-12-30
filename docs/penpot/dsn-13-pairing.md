# DSN-13 — pairing, trust and incompatible peers

Started 2026-12-12 from the `gaps-plt-clu` unit of the overnight shift. Closes `PLT-07`, `PLT-08`,
`PLT-13` and `CLU-02`, and gives `CLU-22` the trust scope it was missing. `CLU-05` and `CLU-21`
land on the cluster screens and are recorded in `dsn-10-cluster.md`.

## Decisions

1. **Pairing is one screen with two sides, not a wizard.** The admitting device shows a QR and a
   six-digit code in one card; the joining device has one screen with six cells and one primary.
   There is no third step and no account: PLT-08 says the trust is the pairing and there is
   nothing central to log in to, so a wizard would imply an account to create.
2. **Both secrets live on the same card.** PLT-07 offers the QR "when a camera is available,
   otherwise a six-digit code that rolls" — an either/or. Drawing them in one card, QR above and
   `OR TYPE THIS CODE` below, is what the either/or looks like at 390: the operator reads one
   screen and picks the path their hardware supports. The two are not alternatives to explain in
   a caption; they are two controls with one caption each.
3. **The code is a value, not a control.** `418 907` at 34/600 with 6 px tracking, centred, with
   `rolls every 30 s · valid 120 s` under it. CLU-02 fixes the window at 120 s; the roll period is
   the rotation the same requirement implies. No countdown ring: the two numbers are the state.
4. **The trust list is a settings screen, not a dialog.** `PAIRED DEVICES` / `REFUSED` /
   `WHAT TRUST MEANS`, rows on `cmp / pref-row-wide` with `Unpair` on the trailing edge. A dialog
   could not hold the three statements PLT-08 and CLU-22 need, and unpairing is routine
   maintenance, not a modal decision.
5. **`Unpair` sits on the row it belongs to.** The row's device is the object of the verb, so the
   link lands at x 1316–1416, right-aligned on the content column's right edge, and the row's
   `value` box was narrowed from 852 to 720 so the two never collide. `this device` has no link:
   a device cannot revoke itself.
6. **The incompatible peer is refused in the phone's dialog.** §18 allows one surface to cover the
   screen and §9 gives the phone the dialog; the refusal is an acknowledgement, not a standing
   state, so the notification rail is the wrong home. The card is 358 wide with one full-width
   `Close` (326 × 44) — a second action would invent a choice CLU-05/PLT-13 do not offer.
7. **`Q17` is still open, so the code is the only secret.** The screen says `Pairing grants trust ·
   unpair revokes it` and nothing more. No physical-confirmation step was drawn: option (b) in
   Q17 is not decided, and a frame that shows it would settle an open operator question.
8. **Unpairing stops the connection; the other device keeps its own data.** Recorded on
   2026-12-30 (issue 636) while the cluster screen's `WHAT TRUST MEANS` block was dropped: this
   is the one trust-model sentence no other record carried (CLU-22 governs the behaviour), and
   the pairing dialog keeps the `Pairing grants trust · unpair revokes it` line of decision 7.

## Frames

| frame | box | what it shows |
|---|---|---|
| `DSN-13 · Pair a device — phone` | 0, 57 500 · 390×844 | header `Pair a device` / `no account · no server`; card 358×352 with the 168 QR at 111,57 624, `Scan with the other device's camera`, `OR TYPE THIS CODE`, `418 907`, `rolls every 30 s · valid 120 s`, `Pairing grants trust · unpair revokes it`; `WHAT PAIRING DOES` with three lines |
| `DSN-13 · Enter the code — phone` | 414, 57 500 · 390×844 | `Enter the code` / `shown on LP-XPS 15 · laptop`; card 358×184 with six 40×54 cells at 52 pitch from 459 (four filled, the fifth carrying the brand border and a 2 px caret), `Ask the other device for the code it shows.`, `Five wrong attempts cancel the code.`, `Both devices pin each other's key.`; `Scan a QR code instead ›`; `bottom-bar-2` with `Cancel` / `Pair` |
| `DSN-13 · Trusted devices — laptop` | 0, 58 400 · 1440×900 | `Trusted devices` / `paired devices replicate · everything else is refused`; `PAIRED DEVICES` (LP-XPS 15 `this device · Main · current`, Pixel 8 and Tab S6 `paired 4 Dec · key pinned` with `Unpair`), `REFUSED` (`ThinkPad · laptop — asked 10:41 · no code entered · Refused · not in the trust list`), `WHAT TRUST MEANS` with five statements, `Pair another device ›` |
| `DSN-13 · Incompatible peer — phone` | 828, 57 500 · 390×844 | the code screen dimmed under a 72 % scrim and `cmp / notice-dialog` at 844,57 808: `Cannot join — data version`, `This device runs data version 4; LP-XPS 15 reads 3 and will not merge it. Neither is changed.`, `Nothing was written · your store stays usable`, one 326×44 `Close` |

All four export clean at 1080 px wide (phone) and 1440 (laptop); no frame overlaps another,
`penpot.root.children.length` is 108 (107 frames + `COMPONENTS`) after the batch.

## Defect fixed in passing

`DSN-10 · Cluster — phone` shipped its header as a 24 px title over a 13 px subtitle at y +46,
so `Cluster` and `controller lost · 6 s ago` collided in ink. The instance is now 20/600 at 47 623
and 12/400 at 47 650 — the pair `DSN-13 · Pair a device` was built with. No other frame changed.

**2026-12-14:** the pair was re-applied after the copy regression (it had fallen back to the
master's 24/600 + 13/400 at `0`). Because `20/600 at +23` and `12/400 at +50` end at `+64`, the
48-high header cannot hold them: all three `DSN-13` phone frames now carry a **358×72** header with
`title-block` `60,0` 298×72 — which also restores this frame's own 16 px gutter to `pair-card` at
`104`. `fixes-2026-12-14-header-sizes.md`.

## What the frames deliberately do not show

- **No separate wrong-attempt frame — the feedback is inline in the existing dialog.** The rule
  stays a caption on the joining screen; CLU-02's fifth-attempt rule is a runtime event, and the
  outcome the contract carries (`pairingOutcome`, issue 515) adds one line to the same six-cell
  dialog instead of a fourth frame: `wrong code` with the remaining attempts
  (`Wrong code — try again.`), `expired` (`The code expired — ask the other device for a new code.`),
  `cancelled` (`The code is no longer valid — ask the other device for a new code.`),
  `refused` with its reason, and `failed` with one defined failure reason word (`host not found`,
  `invalid code`, `unreachable`, `no answer`, `bad reply`, `refused`, `link dropped`) — one
  sentence each; an `unknown` failure opens the error dialog and states explicitly that the cause
  is unknown (issue 542). While the code is sent the primary reads `Pairing…` with
  the shared busy ring (style-guide §11, resting picture on the word under reduced motion). The
  admitting side reads the same outcome under its code: the remaining attempts on a wrong code and
  the cancel/refusal reason when the session ends. Its words are `Wrong code — try again. 4 attempts
  left.` (the joining sentence with the remaining attempts, `1 attempt left` in the singular),
  `The code expired — start a new code to pair.`, `The code was cancelled — start a new code to
  pair.`, `Refused — <reason>.` and the named failure line (`Pairing failed — <reason>.`, with
  `unknown` stated explicitly in the error dialog). When the session ended the panel stays with
  the reason and one `Close`; the operator's own `Cancel` closes it without a line (the core still
  records `cancelled`). An action that fails is stated where its control is: a row action's message
  sits under its row, `Pair a device` reuses this same notice dialog (`Pairing failed`, the reason,
  one `Close`, no footer line), a `cluster_cancel_pairing` failure sits inside the code panel.
- **No QR scanner view.** The joining side offers `Scan a QR code instead ›` as a link; the camera
  surface is the OS's, and PLT-07's camera clause is about which secret exists, not about a
  viewfinder.
- **No unpair confirmation.** PLT-07 makes unpairing a revocation; CLU-22 says the removed device
  keeps its copy, so the action is reversible by pairing again. A modal would be ceremony over a
  non-destructive action — the two states are the `Unpair` link and the `REFUSED` row.
- **The peer's own screen after a refusal.** `DSN-13 · Incompatible peer` is that screen; the
  laptop side of the same event is the `REFUSED` row, and the row is where the operator acts.

## Open, recorded rather than hidden

- **`Q17` (pairing on an untrusted LAN)** is open in the requirements. If option (b) is chosen the
  joining screen gains a physical confirmation and the `Five wrong attempts` caption moves to the
  admitting side; nothing else changes.
- **`DSN-13 · Trusted devices` is not reachable from a drawn row.** `L07 Settings` and `09
  Settings` have no `Trusted devices` row; the `Pair another device ›` row on this frame points at
  `DSN-13 · Pair a device`, which exists, but the list itself needs an entry in Settings — the same
  gap `DSN-10` records for `Cluster`.
- **The trust list carries no `device id`.** The pair screen names the laptop only as
  `LP-XPS 15 · laptop`; CLU-02 pins keys per device and the list says `key pinned`, but the
  fingerprint itself is not drawn. `L11`'s `remote 8f3c2a1` is the Intervals.icu id, not a key.

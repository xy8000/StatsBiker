// Q48 = c (issue 417): the one opt-in row a delete confirmation asks — the
// checkbox `Also delete in Intervals.icu`, off by default.
//
// Non-contract composition under `ui/src/lib/`: the row itself only. The
// calling screen appends it into the contract DialogDanger's `bodySlot` while
// the ride is synced at Intervals.icu with a remote id (DATA-09); without the
// option the slot stays empty and the dialog is the plain confirmation.
//
// The row is a `<label>`, so the caption toggles the box as well; the box is
// a native `<input type="checkbox">` (keyboard, focus ring and the 44 px
// touch target come from the browser and the row box — no custom control).
// The row owns no state and sends nothing: the owner reads `input.checked`
// when it builds the `delete_ride { rideId, confirmed, remote }` payload and
// resets it to `false` every time the dialog opens (Q48 = c: the default
// path makes no remote call).

import "./deleteRemoteOption.css";

/** The one destination a remote delete can be sent to (SYNC-13, Q48 = c):
 * Intervals.icu's activity delete. Strava has no delete-activity operation in
 * its public API and Garmin is pull-only, so both are never offered. */
export const DELETE_REMOTE_DESTINATION = "intervals";

/** The row class the screens and the tests address. */
export const DELETE_REMOTE_OPTION_CLASS = "sb-delete-remote-option";

/** One delete confirmation's opt-in row. */
export interface DeleteRemoteOption {
  /** The `<label>` row the dialog's question slot takes. */
  readonly row: HTMLLabelElement;
  /** The native checkbox the owner reads on confirm (starts unchecked). */
  readonly input: HTMLInputElement;
}

/** Build the opt-in row with the catalogue label the screen passes in. */
export function createDeleteRemoteOption(label: string): DeleteRemoteOption {
  const row = document.createElement("label");
  row.className = DELETE_REMOTE_OPTION_CLASS;

  const input = document.createElement("input");
  input.type = "checkbox";
  input.className = "sb-delete-remote-option__input";
  input.checked = false;

  const caption = document.createElement("span");
  caption.className = "sb-delete-remote-option__label";
  caption.textContent = label;

  row.append(input, caption);
  return { row, input };
}

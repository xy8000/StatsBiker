// issue 286 / DEV-14 (F4): the note one device line carries.
// The protocol word travels on `DeviceLineDto.contention`; the connection
// limit sentence travels on `DeviceLineDto.connectionLimit` and comes from the
// core, which names the adapter as the limit with the links observed — the UI
// never writes that sentence itself. Only the contention suspicion has its
// copy in the one string catalogue, and it never claims another program for
// certain.

import { t } from "../copy/strings";

/** The readable contention sentence of one wire word, or "" for none. */
export function contentionLabel(word: string | null | undefined): string {
  if (word === "busy") return t("common.bluetoothContention.busy");
  if (word === "noAnswer") return t("common.bluetoothContention.noAnswer");
  return "";
}

/** The device line's note: the adapter's connection limit (DEV-14, F4) when
 * the core named it, else the contention suspicion — "" for none. */
export function deviceNoteLabel(line: {
  contention?: string | null;
  connectionLimit?: string | null;
}): string {
  if (line.connectionLimit) return line.connectionLimit;
  return contentionLabel(line.contention);
}

// issue 286 / DEV-14 (F4) / issue 553: the notes a device listing carries.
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

/** The one contention hint of a page of device lines (issue 553): the first
 * device carrying a contention word supplies the sentence and the word, and
 * null answers when no device carries one — the hint prints once per page, no
 * count copy, never beside every device row. */
export function contentionNote(
  lines: readonly { contention?: string | null }[]
): { word: string; label: string } | null {
  for (const line of lines) {
    const word = line.contention ?? "";
    const label = contentionLabel(word);
    if (label !== "") return { word, label };
  }
  return null;
}

/** The device line's own note: the adapter's connection limit (DEV-14, F4)
 * when the core named it, else "" — the contention suspicion is page-level
 * (issue 553), so the two facts have different homes. */
export function deviceLimitNote(line: {
  contention?: string | null;
  connectionLimit?: string | null;
}): string {
  return line.connectionLimit ?? "";
}

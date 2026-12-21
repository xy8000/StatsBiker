// issue 286: the catalogue copy of a Bluetooth contention note on a device line.
// The protocol word travels on `DeviceLineDto.contention`; the sentence lives
// in the one string catalogue and never claims another program for certain.

import { t } from "../copy/strings";

/** The readable contention sentence of one wire word, or "" for none. */
export function contentionLabel(word: string | null | undefined): string {
  if (word === "busy") return t("common.bluetoothContention.busy");
  if (word === "noAnswer") return t("common.bluetoothContention.noAnswer");
  return "";
}

// cmp / device-row -> DeviceRow (contract: docs/design-system/
// component-contract.json; master 512 x 60, drawn at the 48 px compact
// geometry of cmp / device-row-tile 358 x 48, issue 737; overridable text name 16/600,
// meta 13/400, state 12/600; tokens color.accent.brand, color.border.subtle,
// color.status.success, color.text.primary, color.text.secondary).
//
// One remembered device line of the pre-ride check (DEV-05, DEV-11, PLT-15;
// component-inventory 2026-12-11): a 6 px status dot on the name's cap centre,
// the name 16/600 in color.text.primary, the meta line 13/400 in
// color.text.secondary under it, the state word 12/600 right-aligned, and the
// full-width 1 px color.border.subtle rule at the bottom. The master is
// fill-less — a screen places the row on its surface. Fluid width (NFR-63):
// 512 is the master board, the row stretches to its column.
//
// Props:
//   name    [name]  default the catalogue sample `Wahoo Kickr V5`.
//   meta    [meta]  default `Trainer · FTMS · Control Point`; "" hides the line.
//   state   [state] default `available`; "" hides the word and the dot — a
//                   status is a dot plus a word, never a dot alone (§20 rule 3).
//   busy    boolean attribute: the device's link is being established, so the
//           shared busy ring (`.sb-spinner`, ui/src/lib/deviceStatus.ts) sits
//           beside the state word (§20 rule 8). The word stays the meaning.
//   tone    the semantic tone of the state word and the dot: `brand` (the
//           master's shipped state colour, color.accent.brand), `success`
//           (Ready — the master's dot, and the state word in the same tone),
//           `warning`, `danger`. Reflected as `data-tone`.
//
// The state tone is an override family, not a contract variant
// (component-inventory 2026-12-14: the master ships accent.brand and the
// DSN-04 rows override Ready to status.success); the word always travels with
// the colour.

import "./DeviceRow.css";
import { t } from "../copy/strings";
import { applyDeviceStatus } from "../lib/deviceStatus";
import { SbElement, setHiddenIfChanged, type BoolProps, type TextProps } from "../lib/element";
import { writeNameCell } from "../lib/nameCell";

export type DeviceTone = "brand" | "success" | "warning" | "danger";

const TONES: readonly DeviceTone[] = ["brand", "success", "warning", "danger"];

function normaliseTone(value: string | null | undefined): DeviceTone {
  const next = String(value ?? "").trim().toLowerCase();
  return (TONES as readonly string[]).includes(next) ? (next as DeviceTone) : "brand";
}

interface DeviceRowParts {
  dot: HTMLSpanElement;
  name: HTMLSpanElement;
  meta: HTMLSpanElement;
  state: HTMLSpanElement;
  status: HTMLSpanElement;
}

export class DeviceRow extends SbElement {
  static readonly observedAttributes = ["name", "meta", "state", "tone", "busy"];
  static override readonly booleanAttributes = ["busy"];

  static override readonly textProps: TextProps = {
    name: t("components.deviceRow.name"),
    meta: t("components.deviceRow.meta"),
    state: t("components.deviceRow.state")
  };

  static override readonly boolProps: BoolProps = {
    busy: false
  };

  declare busy: boolean;
  declare meta: string;
  declare name: string;
  declare state: string;

  #tone: DeviceTone = "brand";
  #parts: DeviceRowParts | null = null;

  get tone(): DeviceTone {
    return this.#tone;
  }

  set tone(value: string) {
    const next = normaliseTone(value);
    if (next === this.#tone) return;
    this.#tone = next;
    this.reflectString("tone", next);
    this.requestRender();
  }

  /** The name actually rendered: the prop or the master sample. */
  get displayName(): string {
    return this.name;
  }

  /** The meta line actually rendered: the prop or the master sample. */
  get displayMeta(): string {
    return this.meta;
  }

  /** The state word actually rendered: the prop or the master sample. */
  get displayState(): string {
    return this.state;
  }

  protected render(): void {
    this.classList.add("sb-device-row");
    this.dataset.tone = this.#tone;
    const parts = this.ensureParts();

    this.writeSlots(parts, { name: this.name, meta: this.meta });
    writeNameCell(parts.name, this.name);

    const stateHidden = this.state === "";
    setHiddenIfChanged(parts.state, stateHidden);
    // The shared status line (state word + busy ring while connecting;
    // ui/src/lib/deviceStatus.ts, §20 rules 3 and 8): drawn into the
    // persistent host so a re-render keeps the ring node (issue 731).
    applyDeviceStatus(parts.status, { word: this.state, busy: this.busy });
    setHiddenIfChanged(parts.dot, stateHidden);
  }

  private ensureParts(): DeviceRowParts {
    if (this.#parts !== null) return this.#parts;

    const dot = document.createElement("span");
    dot.className = "sb-device-row__dot";
    dot.setAttribute("aria-hidden", "true");

    const name = document.createElement("span");
    name.className = "sb-device-row__name";

    const meta = document.createElement("span");
    meta.className = "sb-device-row__meta";

    const state = document.createElement("span");
    state.className = "sb-device-row__state";
    const status = document.createElement("span");
    status.className = "sb-device-status";
    state.append(status);

    this.replaceChildren(dot, name, meta, state);
    this.#parts = { dot, name, meta, state, status };
    return this.#parts;
  }
}

if (!customElements.get("sb-device-row")) {
  customElements.define("sb-device-row", DeviceRow);
}

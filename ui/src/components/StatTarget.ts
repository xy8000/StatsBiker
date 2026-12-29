// cmp / stat-target -> StatTarget (contract: docs/design-system/
// component-contract.json; single master 360 x 68; overridable text
// text-block/label "TARGET · Z3 · ENFORCED IN ERG" 11/400, text-block/value
// "203 W" 32/600, zone-block/zone-label "Z3" 12/600; tokens
// color.text.primary, color.text.secondary, zone.z3; requirements LIVE-01,
// LIVE-03, ANA-11, ERG-01, WKT-29).
//
// The laptop ride's target cell (L03 Ride, stats column): label 200 x 16;
// value 220 x 40 at 0, 20 (32/600, tabular); the zone block at the right —
// a 4 x 40 zone-colour chip at 240, 20 and the zone word 12/600 at 252, 28
// (component-inventory 2026-12-12). The chip carries the ANA-11 zone colour
// and the word travels with it (style-guide §20 rule 3: colour is never the
// only cue), so the zone reading is legible in greyscale.
//
// Props (`""` hides the region; defaults are the master's sample copy):
//   label  [text-block/label]      `TARGET · Z3 · ENFORCED IN ERG`
//   value  [text-block/value]      `203 W`
//   zone   [zone-block/zone-label] the ANA-11 zone word (`z3`, or the drawn
//          `Z3`); "" hides the whole zone block. The word is printed through
//          formatZoneLabel and drives the chip colour via data-zone; an
//          unknown word prints unchanged and takes the neutral chip colour.

import "./StatTarget.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";
import { formatZoneLabel } from "../lib/format";

interface StatTargetParts {
  label: HTMLSpanElement;
  row: HTMLSpanElement;
  value: HTMLSpanElement;
  zone: HTMLSpanElement;
  chip: HTMLSpanElement;
  zoneLabel: HTMLSpanElement;
}

export class StatTarget extends SbElement {
  static readonly observedAttributes = ["label", "value", "zone"];

  #label = t("components.statTarget.label");
  #value = t("components.statTarget.value");
  #zone = t("components.statTarget.zone");
  #parts: StatTargetParts | null = null;

  get label(): string {
    return this.#label;
  }

  set label(value: string) {
    const next = textProp(value);
    if (next === this.#label) return;
    this.#label = next;
    this.reflectString("label", next);
    this.requestRender();
  }

  get value(): string {
    return this.#value;
  }

  set value(value: string) {
    const next = textProp(value);
    if (next === this.#value) return;
    this.#value = next;
    this.reflectString("value", next);
    this.requestRender();
  }

  /** The ANA-11 zone word (`z3`); "" hides the zone block. */
  get zone(): string {
    return this.#zone;
  }

  set zone(value: string) {
    const next = textProp(value);
    if (next === this.#zone) return;
    this.#zone = next;
    this.reflectString("zone", next);
    this.requestRender();
  }

  /** The zone word actually rendered (the drawn uppercase form). */
  get displayZone(): string {
    return formatZoneLabel(this.#zone);
  }

  protected render(): void {
    this.classList.add("sb-stat-target");
    this.dataset.zone = this.#zone.trim().toLowerCase();
    const parts = this.ensureParts();

    parts.label.hidden = this.#label === "";
    parts.label.textContent = this.#label;

    parts.value.hidden = this.#value === "";
    parts.value.textContent = this.#value;

    // With no zone word the chip and the word are both hidden; the label and
    // value keep the cell's box (NFR-59 shape rule — the row never collapses).
    const zoneHidden = this.#zone === "";
    parts.zone.hidden = zoneHidden;
    parts.zoneLabel.textContent = zoneHidden ? "" : this.displayZone;
  }

  private ensureParts(): StatTargetParts {
    if (this.#parts !== null) return this.#parts;

    const label = document.createElement("span");
    label.className = "sb-stat-target__label";

    const row = document.createElement("span");
    row.className = "sb-stat-target__row";

    const value = document.createElement("span");
    value.className = "sb-stat-target__value";

    const zone = document.createElement("span");
    zone.className = "sb-stat-target__zone";

    const chip = document.createElement("span");
    chip.className = "sb-stat-target__zone-chip";
    chip.setAttribute("aria-hidden", "true");

    const zoneLabel = document.createElement("span");
    zoneLabel.className = "sb-stat-target__zone-label";

    zone.append(chip, zoneLabel);
    row.append(value, zone);
    this.replaceChildren(label, row);

    this.#parts = { label, row, value, zone, chip, zoneLabel };
    return this.#parts;
  }
}

if (!customElements.get("sb-stat-target")) {
  customElements.define("sb-stat-target", StatTarget);
}

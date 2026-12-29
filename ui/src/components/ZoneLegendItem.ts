// cmp / zone-legend-item -> ZoneLegendItem (contract: docs/design-system/
// component-contract.json; master 140 x 20; overridable text label 11/400;
// tokens color.text.secondary, zone.z1).
//
// One item of a zone-colour key (ANA-11, WKT-23): the 8 x 8 swatch bound to
// the zone colour and the zone's number and name beside it (`Z1 Active
// recovery`), 11/400 in color.text.secondary. The master-gaps record fixes
// the geometry: swatch 8 x 8 at 0, 6 (its centre on the row's vertical centre
// at 10), label 124 wide at 16, 0 on the same y as its siblings; a key is
// built from instances of this item, never from hand-placed dots. The
// canonical zone names replace the master's placeholder `Z1 Recovery`.
//
// Colour is never the only cue (style-guide §13 rule 2, NFR-23): the label
// always carries the zone word and name beside the swatch.
//
// Props:
//   zone    the ANA-11 power zone word `z1` … `z7` or the ANA-12 heart-rate
//           band word `h1` … `h5`; colours the swatch through `data-zone`
//           (reflected). Default `z1` (the master).
//   label   [label] default the catalogue sample `Z1 Active recovery`;
//           "" hides the item (a swatch alone names nothing).

import "./ZoneLegendItem.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

function normaliseZone(value: string | null | undefined): string {
  return String(value ?? "").trim().toLowerCase();
}

interface ZoneLegendItemParts {
  swatch: HTMLSpanElement;
  label: HTMLSpanElement;
}

export class ZoneLegendItem extends SbElement {
  static readonly observedAttributes = ["zone", "label"];

  #zone = "z1";
  #label = t("components.zoneLegendItem.label");
  #parts: ZoneLegendItemParts | null = null;

  get zone(): string {
    return this.#zone;
  }

  set zone(value: string) {
    const next = normaliseZone(value) || "z1";
    if (next === this.#zone) return;
    this.#zone = next;
    this.reflectString("zone", next);
    this.requestRender();
  }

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

  protected render(): void {
    this.classList.add("sb-zone-legend-item");
    this.dataset.zone = this.#zone;
    const parts = this.ensureParts();

    parts.label.hidden = this.#label === "";
    parts.label.textContent = this.#label;
    parts.swatch.hidden = this.#label === "";
  }

  private ensureParts(): ZoneLegendItemParts {
    if (this.#parts !== null) return this.#parts;

    // 8 x 8 swatch (master 0, 6) — a colour key, never the only cue.
    const swatch = document.createElement("span");
    swatch.className = "sb-zone-legend-item__swatch";
    swatch.setAttribute("aria-hidden", "true");

    const label = document.createElement("span");
    label.className = "sb-zone-legend-item__label";

    this.replaceChildren(swatch, label);
    this.#parts = { swatch, label };
    return this.#parts;
  }
}

if (!customElements.get("sb-zone-legend-item")) {
  customElements.define("sb-zone-legend-item", ZoneLegendItem);
}

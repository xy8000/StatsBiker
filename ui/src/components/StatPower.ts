// cmp / stat-power -> StatPower (contract: docs/design-system/
// component-contract.json; single master 360 x 128; overridable text label
// "POWER · NOW" 11/400, value "206" 64/700, unit "W" 24/600, delta
// "+3 W · effective FTP 225 W" 15/400; tokens color.status.success,
// color.text.primary, color.text.secondary; requirements LIVE-01, LIVE-03,
// LIVE-06).
//
// The laptop ride's tier-1 power cell (L03 Ride, stats column at x 32): label
// 160 x 16 at 0, 0; value 232 x 72 at 0, 24 (64/700, tabular); unit 40 x 32 at
// 109.34, 56 (24/600, on the value's baseline); delta 240 x 24 at 0, 104 in
// color.status.success (the +3 W line of the light and dark L03 exports).
// Fluid width (NFR-63): 360 is the master board, the cell fills its column.
//
// `stale` is an override family, not a contract variant (LIVE-06, DSN-02
// Stale — laptop ride: the value and the delta dim to color.text.secondary
// while the label carries `· STALE <age>`). The screen composes that label
// text; the component only recolours.
//
// Props (`""` hides the region; the defaults are the master's sample copy):
//   label   [label]  `POWER · NOW`
//   value   [value]  `206`
//   unit    [unit]   `W`
//   delta   [delta]  `+3 W · effective FTP 225 W`
//   stale   boolean  reflected to `data-stale`

import "./StatPower.css";
import { t } from "../copy/strings";
import { SbElement, type BoolProps, type TextProps } from "../lib/element";

interface StatPowerParts {
  label: HTMLSpanElement;
  figure: HTMLSpanElement;
  value: HTMLSpanElement;
  unit: HTMLSpanElement;
  delta: HTMLSpanElement;
}

export class StatPower extends SbElement {
  static readonly observedAttributes = ["label", "value", "unit", "delta", "stale"];
  static override readonly booleanAttributes = ["stale"];

  static override readonly textProps: TextProps = {
    label: t("components.statPower.label"),
    value: t("components.statPower.value"),
    unit: t("components.statPower.unit"),
    delta: t("components.statPower.delta")
  };

  static override readonly boolProps: BoolProps = {
    stale: { mode: "attribute" }
  };

  declare delta: string;
  declare label: string;
  declare unit: string;
  declare value: string;

  #parts: StatPowerParts | null = null;

  protected render(): void {
    this.classList.add("sb-stat-power");
    this.dataset.stale = this.stale ? "true" : "false";
    const parts = this.ensureParts();

    this.writeSlots(parts, { label: this.label, value: this.value, unit: this.unit, delta: this.delta });
  }

  private ensureParts(): StatPowerParts {
    if (this.#parts !== null) return this.#parts;

    const label = document.createElement("span");
    label.className = "sb-stat-power__label";

    const figure = document.createElement("span");
    figure.className = "sb-stat-power__figure";

    const value = document.createElement("span");
    value.className = "sb-stat-power__value";

    const unit = document.createElement("span");
    unit.className = "sb-stat-power__unit";

    figure.append(value, unit);

    const delta = document.createElement("span");
    delta.className = "sb-stat-power__delta";

    this.replaceChildren(label, figure, delta);
    this.#parts = { label, figure, value, unit, delta };
    return this.#parts;
  }
}

/** `stale` also takes the untyped attribute strings (a markup-written flag). */
export interface StatPower {
  get stale(): boolean;
  set stale(value: boolean | string | null);
}

if (!customElements.get("sb-stat-power")) {
  customElements.define("sb-stat-power", StatPower);
}

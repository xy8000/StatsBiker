// cmp / chart-panel -> ChartPanel (contract: docs/design-system/
// component-contract.json; variant family BP = Wide | Medium | Compact, boxes
// 736 x 460 / 552 x 460 / 358 x 240; overridable text panel-label 11/600
// "PROFILE · 88 % FTP", panel-meta 11/400 "60:00 · 3 × 10", axis-power-unit
// 11/400 "Power (W)"; tokens color.bg.surface, color.border.subtle,
// color.text.secondary; requirement WKT-04, DSN-04).
//
// The chart's furniture as a card: the panel label (overline at the top left),
// the panel meta line at the top right, the axis unit caption and — in the plot
// slot — whatever chart the screen draws. The contract note is explicit: "no
// plot/trace layer; the profile curves are frame children drawn beside the
// panel". The slot is therefore the DialogForm `bodySlot` mechanism: built
// once, exposed as `plotSlot`, never cleared by render(), so a chart element
// mounted into it survives every re-render of its host.
//
// The card itself is `color.bg.surface`, radius lg (12) and the 1 px
// `color.border.subtle` hairline (contract tokens of the Wide variant). Width
// is fluid (NFR-63): the board box is the variant's reference size — the
// `min-block-size` below keeps the variant's height as its floor, the panel
// fills its column.
//
// Props (the master's layer names in brackets):
//   bp         `BP` variant: `compact` (library default) | `medium` | `wide`;
//              reflected to `data-bp`.
//   label      [panel-label]  default the catalogue sample; "" hides it.
//   meta       [panel-meta]   default the catalogue sample; "" hides it.
//   axis-unit  [axis-power-unit] default `Power (W)`; "" hides it.
//
// [hidden] is honoured explicitly for the three text lines.

import "./ChartPanel.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

export type ChartPanelBp = "compact" | "medium" | "wide";

const BP_VALUES: readonly ChartPanelBp[] = ["compact", "medium", "wide"];
const DEFAULT_BP: ChartPanelBp = "compact";

function normaliseBp(value: string | null | undefined): ChartPanelBp {
  const next = String(value ?? "").trim().toLowerCase();
  return (BP_VALUES as readonly string[]).includes(next) ? (next as ChartPanelBp) : DEFAULT_BP;
}

interface ChartPanelParts {
  readonly header: HTMLDivElement;
  readonly label: HTMLSpanElement;
  readonly meta: HTMLSpanElement;
  readonly axisUnit: HTMLParagraphElement;
  readonly plot: HTMLDivElement;
}

export class ChartPanel extends SbElement {
  static readonly observedAttributes = ["bp", "label", "meta", "axis-unit"];

  #bp: ChartPanelBp = DEFAULT_BP;
  #label = t("components.chartPanel.label");
  #meta = t("components.chartPanel.meta");
  #axisUnit = t("components.chartPanel.axisUnit");
  #parts: ChartPanelParts | null = null;

  get bp(): ChartPanelBp {
    return this.#bp;
  }

  set bp(value: string) {
    const next = normaliseBp(value);
    if (next === this.#bp) return;
    this.#bp = next;
    this.reflectString("bp", next);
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

  get meta(): string {
    return this.#meta;
  }

  set meta(value: string) {
    const next = textProp(value);
    if (next === this.#meta) return;
    this.#meta = next;
    this.reflectString("meta", next);
    this.requestRender();
  }

  get axisUnit(): string {
    return this.#axisUnit;
  }

  set axisUnit(value: string) {
    const next = textProp(value);
    if (next === this.#axisUnit) return;
    this.#axisUnit = next;
    this.reflectString("axis-unit", next);
    this.requestRender();
  }

  /**
   * The plot slot: the region the calling screen fills with its chart. Built
   * once; render() never clears it.
   */
  get plotSlot(): HTMLElement {
    return this.ensureParts().plot;
  }

  protected render(): void {
    this.classList.add("sb-chart-panel");
    this.dataset.bp = this.#bp;
    const parts = this.ensureParts();

    parts.label.hidden = this.#label === "";
    parts.label.textContent = this.#label;
    parts.meta.hidden = this.#meta === "";
    parts.meta.textContent = this.#meta;
    parts.axisUnit.hidden = this.#axisUnit === "";
    parts.axisUnit.textContent = this.#axisUnit;
  }

  private ensureParts(): ChartPanelParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("div");
    header.className = "sb-chart-panel__header";

    const label = document.createElement("span");
    label.className = "sb-chart-panel__label";

    const meta = document.createElement("span");
    meta.className = "sb-chart-panel__meta";

    header.append(label, meta);

    const axisUnit = document.createElement("p");
    axisUnit.className = "sb-chart-panel__axis-unit";

    const plot = document.createElement("div");
    plot.className = "sb-chart-panel__plot";

    this.replaceChildren(header, axisUnit, plot);
    this.#parts = { header, label, meta, axisUnit, plot };
    return this.#parts;
  }
}

if (!customElements.get("sb-chart-panel")) {
  customElements.define("sb-chart-panel", ChartPanel);
}

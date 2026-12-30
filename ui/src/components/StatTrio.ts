// cmp / stat-trio -> StatTrio (contract: docs/design-system/
// component-contract.json; single master 360 x 96; overridable text cell-0..2
// label/value/sub at 11/400, 32/600, 12/400; tokens color.text.primary,
// color.text.secondary; requirements LIVE-01, LIVE-04, LIVE-10).
//
// The laptop ride's three-cell stat row (L03 Ride, stats column): cells at
// x 0 / 124 / 248, each 112 wide — label 112 x 16, value 112 x 40 at 0, 18,
// sub 112 x 18 at 0, 60 (component-inventory 2026-12-12). The master's cells
// are HEART RATE / CADENCE / INTERVAL LEFT; cadence is a NUMBER, never a chart
// (LIVE-10), and a missing source reads `N.A.` with no sub line (LIVE-01).
//
// Props — the nine overridable texts, `""` hides that line:
//   cell0Label / cell0Value / cell0Sub   master sample HEART RATE / 148 / bpm
//   cell1Label / cell1Value / cell1Sub   master sample CADENCE / 88 / rpm
//   cell2Label / cell2Value / cell2Sub   master sample INTERVAL LEFT / 8:30 / of 10:00

import "./StatTrio.css";
import { t } from "../copy/strings";
import { SbElement, textWord } from "../lib/element";

interface TrioCellText {
  label: string;
  value: string;
  sub: string;
}

type CellIndex = 0 | 1 | 2;
type CellField = keyof TrioCellText;

interface TrioCellParts {
  root: HTMLDivElement;
  label: HTMLSpanElement;
  value: HTMLSpanElement;
  sub: HTMLSpanElement;
}

const CELL_INDEXES: readonly CellIndex[] = [0, 1, 2];

const ATTRIBUTES: Record<CellIndex, Record<CellField, string>> = {
  0: { label: "cell-0-label", value: "cell-0-value", sub: "cell-0-sub" },
  1: { label: "cell-1-label", value: "cell-1-value", sub: "cell-1-sub" },
  2: { label: "cell-2-label", value: "cell-2-value", sub: "cell-2-sub" }
};

export class StatTrio extends SbElement {
  static readonly observedAttributes = CELL_INDEXES.flatMap((index) => [
    ATTRIBUTES[index].label,
    ATTRIBUTES[index].value,
    ATTRIBUTES[index].sub
  ]);

  #cells: Record<CellIndex, TrioCellText> = {
    0: {
      label: t("components.statTrio.cell0.label"),
      value: t("components.statTrio.cell0.value"),
      sub: t("components.statTrio.cell0.sub")
    },
    1: {
      label: t("components.statTrio.cell1.label"),
      value: t("components.statTrio.cell1.value"),
      sub: t("components.statTrio.cell1.sub")
    },
    2: {
      label: t("components.statTrio.cell2.label"),
      value: t("components.statTrio.cell2.value"),
      sub: t("components.statTrio.cell2.sub")
    }
  };

  #parts: Record<CellIndex, TrioCellParts> | null = null;

  get cell0Label(): string {
    return this.#cells[0].label;
  }

  set cell0Label(value: string) {
    this.#write(0, "label", value);
  }

  get cell0Value(): string {
    return this.#cells[0].value;
  }

  set cell0Value(value: string) {
    this.#write(0, "value", value);
  }

  get cell0Sub(): string {
    return this.#cells[0].sub;
  }

  set cell0Sub(value: string) {
    this.#write(0, "sub", value);
  }

  get cell1Label(): string {
    return this.#cells[1].label;
  }

  set cell1Label(value: string) {
    this.#write(1, "label", value);
  }

  get cell1Value(): string {
    return this.#cells[1].value;
  }

  set cell1Value(value: string) {
    this.#write(1, "value", value);
  }

  get cell1Sub(): string {
    return this.#cells[1].sub;
  }

  set cell1Sub(value: string) {
    this.#write(1, "sub", value);
  }

  get cell2Label(): string {
    return this.#cells[2].label;
  }

  set cell2Label(value: string) {
    this.#write(2, "label", value);
  }

  get cell2Value(): string {
    return this.#cells[2].value;
  }

  set cell2Value(value: string) {
    this.#write(2, "value", value);
  }

  get cell2Sub(): string {
    return this.#cells[2].sub;
  }

  set cell2Sub(value: string) {
    this.#write(2, "sub", value);
  }

  protected render(): void {
    this.classList.add("sb-stat-trio");
    const parts = this.ensureParts();

    for (const index of CELL_INDEXES) {
      const cell = this.#cells[index];
      const cellParts = parts[index];
      cellParts.label.hidden = cell.label === "";
      cellParts.label.textContent = cell.label;
      cellParts.value.hidden = cell.value === "";
      cellParts.value.textContent = cell.value;
      cellParts.sub.hidden = cell.sub === "";
      cellParts.sub.textContent = cell.sub;
    }
  }

  #write(index: CellIndex, field: CellField, input: string): void {
    const next = textWord(input);
    if (next === this.#cells[index][field]) return;
    this.#cells[index][field] = next;
    this.reflectString(ATTRIBUTES[index][field], next);
    this.requestRender();
  }

  private ensureParts(): Record<CellIndex, TrioCellParts> {
    if (this.#parts !== null) return this.#parts;

    const build = (index: CellIndex): TrioCellParts => {
      const root = document.createElement("div");
      root.className = "sb-stat-trio__cell";
      root.dataset.cell = String(index);

      const label = document.createElement("span");
      label.className = "sb-stat-trio__label";

      const value = document.createElement("span");
      value.className = "sb-stat-trio__value";

      const sub = document.createElement("span");
      sub.className = "sb-stat-trio__sub";

      root.append(label, value, sub);
      return { root, label, value, sub };
    };

    const zero = build(0);
    const one = build(1);
    const two = build(2);
    this.replaceChildren(zero.root, one.root, two.root);
    this.#parts = { 0: zero, 1: one, 2: two };
    return this.#parts;
  }
}

if (!customElements.get("sb-stat-trio")) {
  customElements.define("sb-stat-trio", StatTrio);
}

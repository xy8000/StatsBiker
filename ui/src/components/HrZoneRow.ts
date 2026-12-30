// cmp / hr-zone-row -> HrZoneRow (contract: docs/design-system/
// component-contract.json; master 358 x 44; overridable text name 13/400,
// range 13/400, pct 13/400; tokens color.text.primary,
// color.text.secondary).
//
// One heart-rate band row (ANA-12, Q35 = b, DSN-08): the 4 x 14 band chip,
// the band tag (`Z1` … `Z5`), the bpm range (`93–111 bpm`) and the percent
// range (`50–60 %`, right-aligned). The band index drives the chip through
// the five-colour heart-rate ramp `zone.h1` … `zone.h5` (style-guide §13
// "Heart-rate zones") — its own palette, never the power `zone.z*` tokens;
// an unknown index keeps the neutral color.text.secondary chip.
//
// The band definition is ONE place for the whole UI (Q35 = b): the DTO's
// `index` / `lowPercent` / `highPercent` / `lowBpm` / `highBpm` become text
// through `hrBandTag`, `hrBandPercentRange` and `hrBandBpmRange`. Both this
// component (UI-30 Settings) and L11's HR-zone time block (UI-27, RideDetail)
// use them — Settings prints the percent range, L11 prints the stored time in
// the right-hand cell — and the UI computes no band bound itself (ADR-0006).
//
// Props (the master's layer names in brackets):
//   index        the DTO's band index 1 … 5 -> the tag `Z1` … `Z5` [name].
//   low-percent  the band's lower percent edge (50 … 90).
//   high-percent the band's upper percent edge (60 … 100) [pct].
//   low-bpm      the band's lower bpm edge, derived by the core.
//   high-bpm     the band's upper bpm edge [range].
//   name         [name]  default the catalogue sample `Z1`; "" hides it.
//   range        [range] default the catalogue sample `93–111 bpm`; "" hides it.
//   pct          [pct]   default the catalogue sample `50–60 %`; "" hides it.
//
// The defaults are the master's sample band (Z1 · 50–60 % · 93–111 bpm), so a
// bare element renders the master; a screen passes the DTO's numbers and the
// three labels follow. `name` / `range` / `pct` stay overridable (the
// contract's overridable text) and an empty string hides its cell.
//
// Fluid width (NFR-63): 358 is the master board, the row stretches to its
// column. Row height 44 px is the frame's row box (not an interactive
// control — the row carries no role and no action).

import "./HrZoneRow.css";
import { t } from "../copy/strings";
import { SbElement, nullableTextWord } from "../lib/element";

/** The band's tag: `Z1` … `Z5` (the shared band definition of Q35 = b). */
export function hrBandTag(index: number): string {
  return `${t("components.hrZoneRow.tagPrefix")}${index}`;
}

/** The band's percent range as Settings prints it: `50–60 %`. */
export function hrBandPercentRange(lowPercent: number, highPercent: number): string {
  const dash = t("components.hrZoneRow.enDash");
  return `${lowPercent}${dash}${highPercent}${t("components.hrZoneRow.percentSuffix")}`;
}

/** The band's bpm range: `93–111 bpm`. */
export function hrBandBpmRange(lowBpm: number, highBpm: number): string {
  const dash = t("components.hrZoneRow.enDash");
  return `${lowBpm}${dash}${highBpm}${t("components.hrZoneRow.bpmSuffix")}`;
}

function toNumber(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  if (typeof input === "number") return Number.isFinite(input) ? input : null;
  const text = String(input).trim();
  if (text === "") return null;
  const value = Number(text);
  return Number.isFinite(value) ? value : null;
}

/** The number behind a label cell: finite, else null. */
function finiteOrNull(value: number | null): number | null {
  return value !== null && Number.isFinite(value) ? value : null;
}

interface HrZoneRowParts {
  chip: HTMLSpanElement;
  name: HTMLSpanElement;
  range: HTMLSpanElement;
  pct: HTMLSpanElement;
}

export class HrZoneRow extends SbElement {
  static readonly observedAttributes = [
    "index",
    "low-percent",
    "high-percent",
    "low-bpm",
    "high-bpm",
    "name",
    "range",
    "pct"
  ];

  #index = 1;
  #lowPercent = 50;
  #highPercent = 60;
  #lowBpm = 93;
  #highBpm = 111;
  // Label overrides: null keeps the band-derived label, "" hides the cell.
  #name: string | null = null;
  #range: string | null = null;
  #pct: string | null = null;
  #parts: HrZoneRowParts | null = null;

  get index(): number {
    return this.#index;
  }

  set index(input: number | string | null) {
    const parsed = toNumber(input);
    if (parsed === null) return;
    const next = Math.trunc(parsed);
    if (next === this.#index) return;
    this.#index = next;
    this.reflectString("index", String(next));
    this.requestRender();
  }

  get lowPercent(): number {
    return this.#lowPercent;
  }

  set lowPercent(input: number | string | null) {
    const parsed = finiteOrNull(toNumber(input));
    if (parsed === null || parsed === this.#lowPercent) return;
    this.#lowPercent = parsed;
    this.reflectString("low-percent", String(parsed));
    this.requestRender();
  }

  get highPercent(): number {
    return this.#highPercent;
  }

  set highPercent(input: number | string | null) {
    const parsed = finiteOrNull(toNumber(input));
    if (parsed === null || parsed === this.#highPercent) return;
    this.#highPercent = parsed;
    this.reflectString("high-percent", String(parsed));
    this.requestRender();
  }

  get lowBpm(): number {
    return this.#lowBpm;
  }

  set lowBpm(input: number | string | null) {
    const parsed = finiteOrNull(toNumber(input));
    if (parsed === null || parsed === this.#lowBpm) return;
    this.#lowBpm = parsed;
    this.reflectString("low-bpm", String(parsed));
    this.requestRender();
  }

  get highBpm(): number {
    return this.#highBpm;
  }

  set highBpm(input: number | string | null) {
    const parsed = finiteOrNull(toNumber(input));
    if (parsed === null || parsed === this.#highBpm) return;
    this.#highBpm = parsed;
    this.reflectString("high-bpm", String(parsed));
    this.requestRender();
  }

  get name(): string {
    return this.#name ?? hrBandTag(this.#index);
  }

  set name(value: string | null) {
    const next = nullableTextWord(value);
    if (next === this.#name) return;
    this.#name = next;
    if (next !== null) this.reflectString("name", next);
    this.requestRender();
  }

  get range(): string {
    return this.#range ?? hrBandBpmRange(this.#lowBpm, this.#highBpm);
  }

  set range(value: string | null) {
    const next = nullableTextWord(value);
    if (next === this.#range) return;
    this.#range = next;
    if (next !== null) this.reflectString("range", next);
    this.requestRender();
  }

  get pct(): string {
    return this.#pct ?? hrBandPercentRange(this.#lowPercent, this.#highPercent);
  }

  set pct(value: string | null) {
    const next = nullableTextWord(value);
    if (next === this.#pct) return;
    this.#pct = next;
    if (next !== null) this.reflectString("pct", next);
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-hr-zone-row");
    this.dataset.zoneIndex = String(this.#index);
    const parts = this.ensureParts();

    const name = this.name;
    parts.name.hidden = name === "";
    parts.name.textContent = name;

    const range = this.range;
    parts.range.hidden = range === "";
    parts.range.textContent = range;

    const pct = this.pct;
    parts.pct.hidden = pct === "";
    parts.pct.textContent = pct;
  }

  private ensureParts(): HrZoneRowParts {
    if (this.#parts !== null) return this.#parts;

    const chip = document.createElement("span");
    chip.className = "sb-hr-zone-row__chip";
    chip.setAttribute("aria-hidden", "true");

    const name = document.createElement("span");
    name.className = "sb-hr-zone-row__name";

    const range = document.createElement("span");
    range.className = "sb-hr-zone-row__range";

    const pct = document.createElement("span");
    pct.className = "sb-hr-zone-row__pct";

    this.replaceChildren(chip, name, range, pct);
    this.#parts = { chip, name, range, pct };
    return this.#parts;
  }
}

if (!customElements.get("sb-hr-zone-row")) {
  customElements.define("sb-hr-zone-row", HrZoneRow);
}

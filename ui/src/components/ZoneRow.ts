// cmp / zone-row -> ZoneRow (contract: docs/design-system/
// component-contract.json; master 358 x 44; overridable text name 13/400,
// time 13/400, pct 13/600; tokens color.bg.subtle, color.border.subtle,
// color.text.primary, color.text.secondary, zone.z1).
//
// One row of the zone distribution table of 05 Summary (WKT-23, ANA-11): the
// 4 x 14 zone-colour chip at the row's left edge, the zone's number and name
// (`Z1 Active recovery`), a share track filled in the same zone colour, the
// time in that zone (`05:00`) and the share (`10 %`, 13/600, right-aligned),
// on color.bg.subtle with a 1 px color.border.subtle rule at the bottom
// (component-inventory 2026-12-15, DSN-05 Zones - phone). Fluid width
// (NFR-63): the 358 is the master board, the row stretches to its column.
//
// Colour is never the only cue (style-guide §13 rule 2, NFR-23): the row
// always carries the zone word and name beside the colour.
//
// Props:
//   zone            the ANA-11 zone word `z1` … `z7`; colours the chip and the
//                   share fill through `data-zone` (reflected).
//   name            [name]  default the catalogue sample `Z1 Active recovery`.
//   time            [time]  default the sample `05:00`; "" hides the cell.
//   pct             [pct]   default the sample `10 %`; "" hides the cell.
//   share-permille  the share of zoned time, per-mille 0 … 1000, drawn as the
//                   share track's fill; default 100 (the sample's 10 %).

import "./ZoneRow.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

const MAX_PERMILLE = 1000;

function normaliseZone(value: string | null | undefined): string {
  return String(value ?? "").trim().toLowerCase();
}

function toNumber(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  if (typeof input === "number") return Number.isFinite(input) ? input : null;
  const text = String(input).trim();
  if (text === "") return null;
  const value = Number(text);
  return Number.isFinite(value) ? value : null;
}

function clampPermille(value: number): number {
  return Math.min(MAX_PERMILLE, Math.max(0, value));
}

interface ZoneRowParts {
  chip: HTMLSpanElement;
  name: HTMLSpanElement;
  share: HTMLSpanElement;
  fill: HTMLSpanElement;
  time: HTMLSpanElement;
  pct: HTMLSpanElement;
}

export class ZoneRow extends SbElement {
  static observedAttributes = ["zone", "name", "time", "pct", "share-permille"];

  #zone = "z1";
  #name = t("components.zoneRow.name");
  #time = t("components.zoneRow.time");
  #pct = t("components.zoneRow.pct");
  #sharePermille = 100;
  #parts: ZoneRowParts | null = null;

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

  get name(): string {
    return this.#name;
  }

  set name(value: string) {
    const next = value ?? "";
    if (next === this.#name) return;
    this.#name = next;
    this.reflectString("name", next);
    this.requestRender();
  }

  get time(): string {
    return this.#time;
  }

  set time(value: string) {
    const next = value ?? "";
    if (next === this.#time) return;
    this.#time = next;
    this.reflectString("time", next);
    this.requestRender();
  }

  get pct(): string {
    return this.#pct;
  }

  set pct(value: string) {
    const next = value ?? "";
    if (next === this.#pct) return;
    this.#pct = next;
    this.reflectString("pct", next);
    this.requestRender();
  }

  get sharePermille(): number {
    return this.#sharePermille;
  }

  set sharePermille(input: number | string | null) {
    const parsed = toNumber(input);
    if (parsed === null) return;
    const next = clampPermille(parsed);
    if (next === this.#sharePermille) return;
    this.#sharePermille = next;
    this.reflectString("share-permille", String(next));
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-zone-row");
    this.setAttribute("data-zone", this.#zone);
    const parts = this.ensureParts();

    parts.name.hidden = this.#name === "";
    parts.name.textContent = this.#name;

    const timeHidden = this.#time === "";
    parts.time.hidden = timeHidden;
    parts.time.textContent = timeHidden ? "" : this.#time;

    const pctHidden = this.#pct === "";
    parts.pct.hidden = pctHidden;
    parts.pct.textContent = pctHidden ? "" : this.#pct;

    parts.fill.style.setProperty("width", `${this.#sharePermille / 10}%`);
  }

  private ensureParts(): ZoneRowParts {
    if (this.#parts !== null) return this.#parts;

    // 4 x 14 zone-colour chip (cmp / zone-row master, row-local 0, 15).
    const chip = document.createElement("span");
    chip.className = "sb-zone-row__chip";
    chip.setAttribute("aria-hidden", "true");

    const name = document.createElement("span");
    name.className = "sb-zone-row__name";

    // The 96-wide share track and its zone-coloured fill.
    const share = document.createElement("span");
    share.className = "sb-zone-row__share";
    share.setAttribute("aria-hidden", "true");
    const fill = document.createElement("span");
    fill.className = "sb-zone-row__share-fill";
    share.append(fill);

    const time = document.createElement("span");
    time.className = "sb-zone-row__time";

    const pct = document.createElement("span");
    pct.className = "sb-zone-row__pct";

    this.replaceChildren(chip, name, share, time, pct);
    this.#parts = { chip, name, share, fill, time, pct };
    return this.#parts;
  }
}

if (!customElements.get("sb-zone-row")) {
  customElements.define("sb-zone-row", ZoneRow);
}

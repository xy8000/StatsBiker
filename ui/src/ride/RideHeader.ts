// <sb-ride-header> — the ride header of 04 Workout (plan §3 order 16/17,
// UI-12 + UI-13; LIVE-01 header rule, LIVE-04 "the screen header carries the
// current block's name and the repeat index", WKT-29). A non-contract ride
// composite (Q17 = a): the frames draw a ride header that is not the contract
// ScreenHeaderPhone — `04 Workout (gauge)`'s `header` 358 x 48 (header-class-
// audit 2026-12-14, row 1) — so it lives under ui/src/ride/.
//
// Anatomy (fixes-2026-12-14-scale-stepper §3, the newest 04 header):
//   - `block-name` 170 x 20 at 0, 0 — 15/600 in color.text.primary, rendered
//     as the screen's h1 (the ride owns the screen; there is no screen title);
//   - `block-sub` 170 x 14 at 0, 26 — 12/600 in color.text.secondary, the
//     drawn `INTERVAL 6 / 7` (LIVE-04: the interval index is labelled so it
//     cannot be read as a page count), or a subtitle supplied by the screen
//     (the free ride's `Manual resistance`, WKT-26);
//   - the header's right-hand space carries the ERG|SIM mode switch
//     (`cmp / segmented` 176 x 40 at header-local 182, 4) — the screen
//     composes the switch beside this header, not inside it.
//
// Recorded change against UI-12 (PR body): UI-12's card put the target block in
// this header at 32/600 (LIVE-01). The 2026-12-14 scale-stepper pass and
// WKT-29 moved the target readout into the band beside the ScaleStepper
// (24/600, at 218, 690) and the mode switch into the header, because the
// 78 px band above the bar cannot carry both the 56 px stepper and the 40 px
// switch; UI-13 implements that master and the target block left RideHeader.
//
// Props (`""` / null hides the region; the numbers come from the DTO):
//   block-name    [block-name]   the current block's name
//   block-index   the 1-based interval number
//   block-count   the plan's block count
//   subtitle      [block-sub]    overrides the computed interval line (free
//                                ride: `Manual resistance`); "" falls back

import "./RideHeader.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

function toNumberOrNull(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  if (typeof input === "number") return Number.isFinite(input) ? input : null;
  const text = String(input).trim();
  if (text === "") return null;
  const value = Number(text);
  return Number.isFinite(value) ? value : null;
}

interface RideHeaderParts {
  name: HTMLHeadingElement;
  interval: HTMLParagraphElement;
}

export class RideHeader extends SbElement {
  static readonly observedAttributes = ["block-name", "block-index", "block-count", "subtitle"];

  #blockName = "";
  #blockIndex: number | null = null;
  #blockCount: number | null = null;
  #subtitle = "";
  #parts: RideHeaderParts | null = null;

  get blockName(): string {
    return this.#blockName;
  }

  set blockName(value: string) {
    const next = textProp(value);
    if (next === this.#blockName) return;
    this.#blockName = next;
    this.reflectString("block-name", next);
    this.requestRender();
  }

  get blockIndex(): number | null {
    return this.#blockIndex;
  }

  set blockIndex(input: number | string | null) {
    const next = toNumberOrNull(input);
    if (next === this.#blockIndex) return;
    this.#blockIndex = next;
    if (next === null) this.removeAttribute("block-index");
    else this.reflectString("block-index", String(next));
    this.requestRender();
  }

  get blockCount(): number | null {
    return this.#blockCount;
  }

  set blockCount(input: number | string | null) {
    const next = toNumberOrNull(input);
    if (next === this.#blockCount) return;
    this.#blockCount = next;
    if (next === null) this.removeAttribute("block-count");
    else this.reflectString("block-count", String(next));
    this.requestRender();
  }

  get subtitle(): string {
    return this.#subtitle;
  }

  set subtitle(value: string) {
    const next = textProp(value);
    if (next === this.#subtitle) return;
    this.#subtitle = next;
    this.reflectString("subtitle", next);
    this.requestRender();
  }

  /** The computed interval line, or `""` when the index is unknown. */
  get intervalText(): string {
    const index = this.#blockIndex;
    const count = this.#blockCount;
    if (index === null || count === null || index < 1 || count < 1) return "";
    return `${t("components.rideHeader.interval")} ${Math.round(index)} / ${Math.round(count)}`;
  }

  /** The sub line actually rendered: the subtitle prop, else the interval line. */
  get subText(): string {
    return this.#subtitle !== "" ? this.#subtitle : this.intervalText;
  }

  protected render(): void {
    this.classList.add("sb-ride-header");
    const parts = this.ensureParts();

    parts.name.hidden = this.#blockName === "";
    parts.name.textContent = this.#blockName;

    const sub = this.subText;
    parts.interval.hidden = sub === "";
    parts.interval.textContent = sub;
  }

  private ensureParts(): RideHeaderParts {
    if (this.#parts !== null) return this.#parts;

    const title = document.createElement("div");
    title.className = "sb-ride-header__title";

    const name = document.createElement("h1");
    name.className = "sb-ride-header__name";

    const interval = document.createElement("p");
    interval.className = "sb-ride-header__interval";

    title.append(name, interval);
    this.replaceChildren(title);

    this.#parts = { name, interval };
    return this.#parts;
  }
}

if (!customElements.get("sb-ride-header")) {
  customElements.define("sb-ride-header", RideHeader);
}

// <sb-ride-header> — the ride header of 04 Workout (plan §3 order 16, UI-12;
// LIVE-01 header rule, LIVE-04 "the screen header carries the current block's
// name and the repeat index"). A non-contract ride composite (Q17 = a): the
// frames draw a ride header that is not the contract ScreenHeaderPhone —
// `04 Workout (gauge)`'s `header` 358 x 48 (header-class-audit 2026-12-14,
// row 1) — so it lives under ui/src/ride/.
//
// Anatomy (04 Workout (gauge), header at frame 16, 16):
//   - `block-name` 220 x 20 at 0, 0 — 15/600 in color.text.primary, rendered
//     as the screen's h1 (the ride owns the screen; there is no screen title);
//   - `block-sub` 220 x 14 at 0, 26 — 12/600 in color.text.secondary, the
//     drawn `INTERVAL 6 / 7` (LIVE-04: the interval index is labelled so it
//     cannot be read as a page count);
//   - the target block at the right edge: `target-label` 160 x 12 at 198, 0 —
//     11/400 in color.text.secondary (`TARGET · ENFORCED IN ERG`) — over
//     `target-value` 160 x 32 at 198, 12 — 32/600 in color.text.primary
//     (`203 W`), the target in watts of LIVE-01 "the target in watts stands in
//     the screen header, never repeated in the list". No separate target mark.
//
// Recorded conflict (PR body): the newer 2026-12-14 scale-stepper pass moves
// the target readout into the spacer band beside the ScaleStepper (24/600)
// and puts the ERG|SIM switch into the header. Card UI-12 names the target in
// the header at 32/600, so this header implements that; UI-13's control card
// owns the band and the mode switch.
//
// Props (`""` / null hides the region; the numbers come from the DTO):
//   block-name    [block-name]   the current block's name
//   block-index   the 1-based interval number
//   block-count   the plan's block count
//   target-label  [target-label] the enforcement words (`TARGET · ENFORCED IN ERG`)
//   target-w      [target-value] the target in watts, printed `203 W`

import "./RideHeader.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";
import { formatWatts } from "../lib/format";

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
  targetLabel: HTMLParagraphElement;
  targetValue: HTMLParagraphElement;
}

export class RideHeader extends SbElement {
  static observedAttributes = [
    "block-name",
    "block-index",
    "block-count",
    "target-label",
    "target-w"
  ];

  #blockName = "";
  #blockIndex: number | null = null;
  #blockCount: number | null = null;
  #targetLabel = "";
  #targetW: number | null = null;
  #parts: RideHeaderParts | null = null;

  get blockName(): string {
    return this.#blockName;
  }

  set blockName(value: string) {
    const next = value ?? "";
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

  get targetLabel(): string {
    return this.#targetLabel;
  }

  set targetLabel(value: string) {
    const next = value ?? "";
    if (next === this.#targetLabel) return;
    this.#targetLabel = next;
    this.reflectString("target-label", next);
    this.requestRender();
  }

  get targetW(): number | null {
    return this.#targetW;
  }

  set targetW(input: number | string | null) {
    const next = toNumberOrNull(input);
    if (next === this.#targetW) return;
    this.#targetW = next;
    if (next === null) this.removeAttribute("target-w");
    else this.reflectString("target-w", String(next));
    this.requestRender();
  }

  /** The interval line actually rendered, or `""` when the index is unknown. */
  get intervalText(): string {
    const index = this.#blockIndex;
    const count = this.#blockCount;
    if (index === null || count === null || index < 1 || count < 1) return "";
    return `${t("components.rideHeader.interval")} ${Math.round(index)} / ${Math.round(count)}`;
  }

  /** The target value actually rendered, or `""` without a target (free ride). */
  get targetText(): string {
    return this.#targetW === null ? "" : formatWatts(this.#targetW);
  }

  protected render(): void {
    this.classList.add("sb-ride-header");
    const parts = this.ensureParts();

    parts.name.hidden = this.#blockName === "";
    parts.name.textContent = this.#blockName;

    const interval = this.intervalText;
    parts.interval.hidden = interval === "";
    parts.interval.textContent = interval;

    parts.targetLabel.hidden = this.#targetLabel === "";
    parts.targetLabel.textContent = this.#targetLabel;

    const target = this.targetText;
    parts.targetValue.hidden = target === "";
    parts.targetValue.textContent = target;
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

    const target = document.createElement("div");
    target.className = "sb-ride-header__target";

    const targetLabel = document.createElement("p");
    targetLabel.className = "sb-ride-header__target-label";

    const targetValue = document.createElement("p");
    targetValue.className = "sb-ride-header__target-value";

    target.append(targetLabel, targetValue);
    this.replaceChildren(title, target);

    this.#parts = { name, interval, targetLabel, targetValue };
    return this.#parts;
  }
}

if (!customElements.get("sb-ride-header")) {
  customElements.define("sb-ride-header", RideHeader);
}

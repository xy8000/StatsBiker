// cmp / overview -> OverviewStrip (contract: docs/design-system/
// component-contract.json; single master 984 x 64; overridable text
// ov-label-0..6 at 11/400; tokens color.text.primary, color.text.secondary,
// zone.z1, zone.z2, zone.z3; requirements LIVE-04, LIVE-11).
//
// The laptop ride's block overview strip (L03 Ride, under the chart): one
// time-proportional segment per plan block, muted in its ANA-11 zone colour
// with the block label 11/400 under it, and the 2 x 28 position cursor at the
// plan progress (component-inventory 2026-12-12: `block-0…6` + `ov-label-0…6`
// at y 12 / 36, `position` 2 x 28). The contract calls it the laptop
// counterpart of the phone's zone progress bar.
//
// Props:
//   blocks             one entry per block `{ label, zone, durationS }` —
//                      LiveReadoutDto.overview fits it structurally. A block
//                      with durationS <= 0 is skipped (it would have no width).
//   progress-permille  plan progress 0 … 1000 per-mille; null hides the cursor.
//
// The blocks carry no interaction, no labels beyond the DTO's own words and
// no transition: the cursor advances with the sample (LIVE-11).

import "./OverviewStrip.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

export interface OverviewBlockInput {
  /** The block's short label (`WU`, `SS`, `CD`, …). */
  readonly label: string;
  /** The ANA-11 zone word `z1` … `z7`. */
  readonly zone: string;
  /** The block's duration in seconds — its width share of the strip. */
  readonly durationS: number;
}

function toPermilleOrNull(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  if (typeof input === "number") return Number.isFinite(input) ? input : null;
  const text = String(input).trim();
  if (text === "") return null;
  const value = Number(text);
  return Number.isFinite(value) ? value : null;
}

function blockSignature(blocks: ReadonlyArray<OverviewBlockInput>): string {
  return blocks
    .map((block) => `${block.label}:${block.zone}:${block.durationS}`)
    .join("|");
}

interface OverviewStripParts {
  blocksHost: HTMLSpanElement;
  cursor: HTMLSpanElement;
}

export class OverviewStrip extends SbElement {
  static observedAttributes = ["progress-permille"];

  #blocks: ReadonlyArray<OverviewBlockInput> = [];
  #signature = "";
  #progressPermille: number | null = null;
  #parts: OverviewStripParts | null = null;

  get blocks(): ReadonlyArray<OverviewBlockInput> {
    return this.#blocks;
  }

  set blocks(value: ReadonlyArray<OverviewBlockInput> | null) {
    const next = Array.isArray(value)
      ? value.map((block) => ({
          label: String(block.label ?? ""),
          zone: String(block.zone ?? ""),
          durationS: Number(block.durationS)
        }))
      : [];
    const signature = blockSignature(next);
    if (signature === this.#signature) return;
    this.#blocks = next;
    this.#signature = signature;
    this.requestRender();
  }

  get progressPermille(): number | null {
    return this.#progressPermille;
  }

  set progressPermille(input: number | string | null) {
    const next = toPermilleOrNull(input);
    if (next === this.#progressPermille) return;
    this.#progressPermille = next;
    if (next === null) this.removeAttribute("progress-permille");
    else this.reflectString("progress-permille", String(next));
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-overview-strip");
    this.setAttribute("role", "img");
    this.setAttribute("aria-label", t("components.overviewStrip.label"));
    const parts = this.ensureParts();

    parts.blocksHost.replaceChildren(
      ...this.#blocks
        .filter((block) => Number.isFinite(block.durationS) && block.durationS > 0)
        .map((block) => this.blockChild(block))
    );

    const cursorHidden = this.#progressPermille === null;
    parts.cursor.hidden = cursorHidden;
    if (!cursorHidden) {
      const clamped = Math.min(1000, Math.max(0, this.#progressPermille ?? 0));
      parts.cursor.style.setProperty("inset-inline-start", `${clamped / 10}%`);
    }
  }

  private ensureParts(): OverviewStripParts {
    if (this.#parts !== null) return this.#parts;

    const blocksHost = document.createElement("span");
    blocksHost.className = "sb-overview-strip__blocks";

    const cursor = document.createElement("span");
    cursor.className = "sb-overview-strip__cursor";
    cursor.hidden = true;

    this.replaceChildren(blocksHost, cursor);
    this.#parts = { blocksHost, cursor };
    return this.#parts;
  }

  private blockChild(block: OverviewBlockInput): HTMLSpanElement {
    const item = document.createElement("span");
    item.className = "sb-overview-strip__item";
    item.setAttribute("data-zone", block.zone.trim().toLowerCase());
    // Time-proportional width (LIVE-11): the item's flex-grow is the block's
    // duration in seconds.
    item.style.setProperty("flex-grow", String(block.durationS));

    const fill = document.createElement("span");
    fill.className = "sb-overview-strip__block";
    fill.setAttribute("aria-hidden", "true");

    const label = document.createElement("span");
    label.className = "sb-overview-strip__label";
    label.textContent = block.label;

    item.append(fill, label);
    return item;
  }
}

if (!customElements.get("sb-overview-strip")) {
  customElements.define("sb-overview-strip", OverviewStrip);
}

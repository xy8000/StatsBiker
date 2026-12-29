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
// Labels fit their segment (operator report 2026-12-20: a dense plan drew
// overlapping / clipped labels; decision: "Kürzel nur wo sie passen, bei
// Platzmangel durchnummeriert 'Block 1, Block 2 …', Rest weglassen"):
//   - a block whose own label fits its segment (text width + padding <= the
//     rendered item width) keeps that label;
//   - a block whose label does not fit is numbered instead — `Block N`
//     (1-based over the visible blocks) — when the number fits;
//   - where neither fits the label stays empty (the segment still draws).
// The decision is `overviewLabelPlan`, a pure function over the measured
// widths; the element measures its rendered items and a hidden text probe
// (canvas-free, inside its own light DOM), and re-fits when the strip is
// resized. Without layout information (happy-dom, zero width) the block labels
// are rendered as given.
//
// The blocks carry no interaction, no labels beyond the DTO's own words and
// no transition: the cursor advances with the sample (LIVE-11).

import "./OverviewStrip.css";
import { t } from "../copy/strings";
import {
  SbElement,
  setAttributeIfChanged,
  setHiddenIfChanged,
  setTextIfChanged
} from "../lib/element";

export interface OverviewBlockInput {
  /** The block's short label (`WU`, `SS`, `CD`, …). */
  readonly label: string;
  /** The ANA-11 zone word `z1` … `z7`. */
  readonly zone: string;
  /** The block's duration in seconds — its width share of the strip. */
  readonly durationS: number;
}

/** The block shape the label planner reads. */
export type OverviewLabelBlock = Pick<OverviewBlockInput, "label">;

/** Total horizontal air (left + right) a label needs inside its segment. */
export const OVERVIEW_LABEL_PAD_PX = 4;

/** Fallback character width of the 11/400 caption when no probe can measure. */
export const OVERVIEW_CHAR_WIDTH_PX = 6.6;

function defaultTextWidth(text: string): number {
  return text.length * OVERVIEW_CHAR_WIDTH_PX;
}

/**
 * The label each visible block shows, given the rendered segment widths:
 * the block's own label when it fits, else `Block <n>` when that fits, else
 * an empty label. Blocks without layout width show nothing.
 */
export function overviewLabelPlan(
  blocks: ReadonlyArray<OverviewLabelBlock>,
  widthsPx: ReadonlyArray<number>,
  measure: (text: string) => number = defaultTextWidth
): string[] {
  return blocks.map((block, index) => {
    const width = widthsPx[index] ?? 0;
    const available = width - OVERVIEW_LABEL_PAD_PX;
    const fits = (text: string): boolean =>
      text !== "" && available > 0 && measure(text) <= available;
    const label = String(block.label ?? "").trim();
    if (fits(label)) return label;
    const numbered = `${t("components.overviewStrip.block")} ${index + 1}`;
    return fits(numbered) ? numbered : "";
  });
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
  probe: HTMLSpanElement;
}

interface OverviewBlockRef {
  readonly item: HTMLSpanElement;
  readonly label: HTMLSpanElement;
}

export class OverviewStrip extends SbElement {
  static readonly observedAttributes = ["progress-permille"];

  #blocks: ReadonlyArray<OverviewBlockInput> = [];
  #signature = "";
  #progressPermille: number | null = null;
  #parts: OverviewStripParts | null = null;
  #blockRefs: OverviewBlockRef[] = [];
  #renderedSignature = "";
  #labelsKey = "";
  #observedWidth = -1;
  #resize: ResizeObserver | null = null;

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
    if (!this.classList.contains("sb-overview-strip")) this.classList.add("sb-overview-strip");
    setAttributeIfChanged(this, "role", "img");
    setAttributeIfChanged(this, "aria-label", t("components.overviewStrip.label"));
    const parts = this.ensureParts();
    this.observeResize();

    const visible = this.#blocks.filter(
      (block) => Number.isFinite(block.durationS) && block.durationS > 0
    );
    const signature = blockSignature(visible);
    if (signature !== this.#renderedSignature) {
      this.#renderedSignature = signature;
      this.#labelsKey = "";
      this.#blockRefs = visible.map((block) => this.blockChild(block));
      parts.blocksHost.replaceChildren(...this.#blockRefs.map((ref) => ref.item));
    }
    this.applyLabels(visible);

    const cursorHidden = this.#progressPermille === null;
    setHiddenIfChanged(parts.cursor, cursorHidden);
    if (!cursorHidden) {
      const clamped = Math.min(1000, Math.max(0, this.#progressPermille ?? 0));
      const left = `${clamped / 10}%`;
      if (parts.cursor.style.getPropertyValue("inset-inline-start") !== left) {
        parts.cursor.style.setProperty("inset-inline-start", left);
      }
    }
  }

  disconnectedCallback(): void {
    if (this.#resize !== null) {
      this.#resize.disconnect();
      this.#resize = null;
    }
  }

  /**
   * Fit the labels to the rendered segments. The strip is rebuilt only when
   * its blocks change and the labels are only written when the plan (or the
   * strip width) changed — a 10 Hz progress update touches the cursor alone.
   */
  private applyLabels(blocks: ReadonlyArray<OverviewBlockInput>): void {
    const refs = this.#blockRefs;
    const width = Math.max(
      0,
      Math.round(this.clientWidth > 0 ? this.clientWidth : this.getBoundingClientRect().width)
    );
    let labels: string[] = blocks.map((block) => block.label);
    if (width > 0) {
      const widths = refs.map((ref) => ref.item.getBoundingClientRect().width);
      labels = overviewLabelPlan(blocks, widths, (text) => this.measureText(text));
      setTextIfChanged(this.#parts?.probe as HTMLSpanElement, "");
    }
    this.#observedWidth = width;
    const key = `${width}:${labels.join("|")}`;
    if (key === this.#labelsKey) return;
    this.#labelsKey = key;
    refs.forEach((ref, index) => setTextIfChanged(ref.label, labels[index] as string));
  }

  /** The rendered width of one label string: a hidden probe span, or the estimate. */
  private measureText(text: string): number {
    const probe = this.ensureParts().probe;
    setTextIfChanged(probe, text);
    const width = probe.getBoundingClientRect().width;
    return width > 0 ? width : text.length * OVERVIEW_CHAR_WIDTH_PX;
  }

  private observeResize(): void {
    if (this.#resize !== null || typeof ResizeObserver === "undefined") return;
    this.#resize = new ResizeObserver(() => {
      const width = Math.round(this.clientWidth);
      if (width === this.#observedWidth) return;
      this.requestRender();
    });
    this.#resize.observe(this);
  }

  private ensureParts(): OverviewStripParts {
    if (this.#parts !== null) return this.#parts;

    const blocksHost = document.createElement("span");
    blocksHost.className = "sb-overview-strip__blocks";

    const cursor = document.createElement("span");
    cursor.className = "sb-overview-strip__cursor";
    cursor.hidden = true;

    const probe = document.createElement("span");
    probe.className = "sb-overview-strip__probe";
    probe.setAttribute("aria-hidden", "true");

    this.replaceChildren(blocksHost, cursor, probe);
    this.#parts = { blocksHost, cursor, probe };
    return this.#parts;
  }

  private blockChild(block: OverviewBlockInput): OverviewBlockRef {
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

    item.append(fill, label);
    return { item, label };
  }
}

if (!customElements.get("sb-overview-strip")) {
  customElements.define("sb-overview-strip", OverviewStrip);
}

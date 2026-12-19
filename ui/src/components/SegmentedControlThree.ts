// cmp / segmented-3 -> SegmentedControlThree (contract: docs/design-system/
// component-contract.json; master 358 x 40, overridable texts opt-1..3/Text
// 12/600, tokens color.accent.brand, color.accent.on-brand, color.bg.surface,
// color.text.secondary).
//
// The three-option segmented control (UI-29's FORMAT FIT / TCX / CSV). Light
// DOM, class `.sb-segmented-control-three` on the host: a role="group" with
// the accessible name, holding three native <button type="button"> segments
// with aria-pressed, in the master's fixed order opt-1, opt-2, opt-3. The
// track is bg.surface with a 1 px border.subtle outline and radius 8; the
// active segment is accent.brand with the accent.on-brand label (12/600), the
// idle segments stay transparent with the text.secondary label.
//
// Props (the master's layer names in brackets):
//   selected      index of the active segment, 0 | 1 | 2 (default 0); reflected
//                 to `selected` and `data-selected` once it differs from 0.
//   first-label   [opt-1/Text]  default the catalogue sample `Off`.
//   second-label  [opt-2/Text]  default the catalogue sample `Download`.
//   third-label   [opt-3/Text]  default the catalogue sample `Two-way`.
//   action        sb-action name emitted on a change (default `segment`).
//   label         the accessible name of the group (default `Options`).
//
// Stateless view, like Stepper and SegmentedControl: a press on an idle
// segment emits ONE bubbling `sb-action` `{ name: action, index }` and the
// owner holds the value; a press on the active segment emits nothing.

import "./SegmentedControlThree.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

const DEFAULT_ACTION = "segment";
const SEGMENTS = [0, 1, 2] as const;

export type SegmentIndex = (typeof SEGMENTS)[number];

export function normaliseSelected(value: unknown): SegmentIndex {
  const next = Number(value);
  if (next === 1 || next === 2) return next;
  return 0;
}

export class SegmentedControlThree extends SbElement {
  static observedAttributes = [
    "selected",
    "first-label",
    "second-label",
    "third-label",
    "action",
    "label"
  ];

  #selected: SegmentIndex = 0;
  #firstLabel = "";
  #secondLabel = "";
  #thirdLabel = "";
  #action = "";
  #label = "";
  #options: HTMLButtonElement[] = [];

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
  }

  get selected(): SegmentIndex {
    return this.#selected;
  }

  set selected(value: string | number) {
    const next = normaliseSelected(value);
    if (next === this.#selected) return;
    this.#selected = next;
    if (next === 0) this.removeAttribute("selected");
    else this.reflectString("selected", String(next));
    this.requestRender();
  }

  get firstLabel(): string {
    return this.#firstLabel;
  }

  set firstLabel(value: string) {
    const next = value ?? "";
    if (next === this.#firstLabel) return;
    this.#firstLabel = next;
    this.reflectString("first-label", next);
    this.requestRender();
  }

  get secondLabel(): string {
    return this.#secondLabel;
  }

  set secondLabel(value: string) {
    const next = value ?? "";
    if (next === this.#secondLabel) return;
    this.#secondLabel = next;
    this.reflectString("second-label", next);
    this.requestRender();
  }

  get thirdLabel(): string {
    return this.#thirdLabel;
  }

  set thirdLabel(value: string) {
    const next = value ?? "";
    if (next === this.#thirdLabel) return;
    this.#thirdLabel = next;
    this.reflectString("third-label", next);
    this.requestRender();
  }

  get action(): string {
    return this.#action || DEFAULT_ACTION;
  }

  set action(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#action) return;
    this.#action = next;
    if (next === "") this.removeAttribute("action");
    else this.reflectString("action", next);
    this.requestRender();
  }

  get label(): string {
    return this.#label;
  }

  set label(value: string) {
    const next = value ?? "";
    if (next === this.#label) return;
    this.#label = next;
    this.reflectString("label", next);
    this.requestRender();
  }

  /** The accessible name actually rendered: the prop or the catalogue default. */
  get displayLabel(): string {
    return this.#label || t("components.segmentedControlThree.label");
  }

  /** The label rendered in each segment (prop or catalogue sample). */
  get displayLabels(): readonly [string, string, string] {
    return [
      this.#firstLabel || t("components.segmentedControlThree.first"),
      this.#secondLabel || t("components.segmentedControlThree.second"),
      this.#thirdLabel || t("components.segmentedControlThree.third")
    ];
  }

  protected render(): void {
    this.classList.add("sb-segmented-control-three");
    this.setAttribute("role", "group");
    this.setAttribute("aria-label", this.displayLabel);
    this.setAttribute("data-selected", String(this.#selected));

    const labels = this.displayLabels;
    const options: HTMLButtonElement[] = [];

    for (const index of SEGMENTS) {
      const option = document.createElement("button");
      option.type = "button";
      option.className = "sb-segmented-control-three__option";
      option.setAttribute("data-option", String(index));
      const active = index === this.#selected;
      option.classList.toggle("sb-segmented-control-three__option-active", active);
      option.setAttribute("aria-pressed", active ? "true" : "false");

      const label = document.createElement("span");
      label.className = "sb-segmented-control-three__label";
      label.textContent = labels[index] ?? "";
      option.append(label);

      options.push(option);
    }

    this.replaceChildren(...options);
    this.#options = options;
  }

  private readonly onClick = (event: Event): void => {
    const target = event.target as Node | null;
    if (target === null) return;
    for (const index of SEGMENTS) {
      const option = this.#options[index];
      if (option === undefined || !option.contains(target)) continue;
      if (index === this.#selected) return;
      this.emit("sb-action", { name: this.action, index });
      return;
    }
  };
}

if (!customElements.get("sb-segmented-control-three")) {
  customElements.define("sb-segmented-control-three", SegmentedControlThree);
}

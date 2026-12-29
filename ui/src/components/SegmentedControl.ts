// cmp / segmented -> SegmentedControl (contract: docs/design-system/
// component-contract.json; variant family Mode = SIM | ERG, master 176 x 40;
// overridable text opt-erg/Text "ERG" and opt-sim/Text "SIM" at 13/600;
// tokens color.accent.brand, color.accent.on-brand, color.bg.surface,
// color.border.subtle, color.text.secondary).
//
// The one control of the ERG/SIM mode switch (WKT-17, WKT-18, DEV-08; style
// guide §20 rule 2: the mode switch appears exactly once per screen). Light
// DOM, class `.sb-segmented-control` on the host: a role="group" carrying the
// accessible name, holding the two segments as native <button type="button">
// controls with aria-pressed, in the master's fixed order ERG then SIM
// (NFR-30). The track is the surface with a 1 px border.subtle outline and
// radius 8; the active segment is accent.brand with the accent.on-brand label
// (13/600), the idle segment is transparent with the text.secondary label.
//
// Props (the master's layer names in brackets):
//   mode       the active segment, `erg` (the library default Mode=ERG) or
//              `sim`; reflected to the `mode` attribute and `data-mode`.
//   erg-label  [opt-erg/Text]  default the catalogue sample `ERG`.
//   sim-label  [opt-sim/Text]  default the catalogue sample `SIM`.
//   action     sb-action name emitted on a change (default `mode`).
//   label      the accessible name of the group (default `Control mode`).
//
// Stateless view, like Stepper: a press on the idle segment emits ONE
// bubbling `sb-action` `{ name: action, mode }` and the screen owns the value;
// a press on the already active segment emits nothing. The 40 px analysis
// height reaches the 44 px NFR-63 hit-target floor through the clickable
// pseudo-element; in workout density the track is 56 px (the control height
// of the density, like the action buttons).

import "./SegmentedControl.css";
import { t } from "../copy/strings";
import {
  SbElement,
  setAttributeIfChanged,
  setClassIfChanged,
  setTextIfChanged,
  textProp
} from "../lib/element";

/** The two control modes of the segmented switch (WKT-17: ERG or SIM only). */
export type ControlMode = "erg" | "sim";

const DEFAULT_ACTION = "mode";
const MODES: readonly ControlMode[] = ["erg", "sim"];

interface SegmentedParts {
  erg: HTMLButtonElement;
  sim: HTMLButtonElement;
  ergLabel: HTMLSpanElement;
  simLabel: HTMLSpanElement;
}

/** Any DTO or attribute spelling of the mode normalised to the two values. */
export function normaliseMode(value: string | null | undefined): ControlMode {
  return String(value ?? "")
    .trim()
    .toLowerCase() === "sim"
    ? "sim"
    : "erg";
}

export class SegmentedControl extends SbElement {
  static readonly observedAttributes = ["mode", "erg-label", "sim-label", "action", "label"];

  #mode: ControlMode = "erg";
  #ergLabel = "";
  #simLabel = "";
  #action = "";
  #label = "";
  #parts: SegmentedParts | null = null;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
  }

  get mode(): ControlMode {
    return this.#mode;
  }

  set mode(value: string) {
    const next = normaliseMode(value);
    if (next === this.#mode) return;
    this.#mode = next;
    this.reflectString("mode", next);
    this.requestRender();
  }

  get ergLabel(): string {
    return this.#ergLabel;
  }

  set ergLabel(value: string) {
    const next = textProp(value);
    if (next === this.#ergLabel) return;
    this.#ergLabel = next;
    this.reflectString("erg-label", next);
    this.requestRender();
  }

  get simLabel(): string {
    return this.#simLabel;
  }

  set simLabel(value: string) {
    const next = textProp(value);
    if (next === this.#simLabel) return;
    this.#simLabel = next;
    this.reflectString("sim-label", next);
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
    const next = textProp(value);
    if (next === this.#label) return;
    this.#label = next;
    this.reflectString("label", next);
    this.requestRender();
  }

  /** The accessible name actually rendered: the prop or the catalogue default. */
  get displayLabel(): string {
    return this.#label || t("components.segmentedControl.mode");
  }

  /** The label rendered in the ERG segment (prop or catalogue sample). */
  get displayErgLabel(): string {
    return this.#ergLabel || t("components.segmentedControl.erg");
  }

  /** The label rendered in the SIM segment (prop or catalogue sample). */
  get displaySimLabel(): string {
    return this.#simLabel || t("components.segmentedControl.sim");
  }

  /** The segment the press would select: the idle option, or null. */
  get idleMode(): ControlMode | null {
    for (const mode of MODES) {
      if (mode !== this.#mode) return mode;
    }
    return null;
  }

  protected render(): void {
    if (!this.classList.contains("sb-segmented-control")) this.classList.add("sb-segmented-control");
    setAttributeIfChanged(this, "role", "group");
    setAttributeIfChanged(this, "aria-label", this.displayLabel);
    setAttributeIfChanged(this, "data-mode", this.#mode);

    const parts = this.ensureParts();
    // Write-on-change: the rider's 10 Hz poll re-renders the switch; rewriting
    // the option labels or attributes on every tick replaced the text nodes
    // under the pointer (the click could miss its target).
    setTextIfChanged(parts.ergLabel, this.displayErgLabel);
    setTextIfChanged(parts.simLabel, this.displaySimLabel);

    this.paintOption(parts.erg, "erg");
    this.paintOption(parts.sim, "sim");
  }

  private paintOption(option: HTMLButtonElement, mode: ControlMode): void {
    const active = mode === this.#mode;
    setClassIfChanged(option, "sb-segmented-control__option-active", active);
    setAttributeIfChanged(option, "aria-pressed", active ? "true" : "false");
  }

  private ensureParts(): SegmentedParts {
    if (this.#parts !== null) return this.#parts;

    const erg = this.createOption("erg");
    const ergLabel = erg.firstElementChild as HTMLSpanElement;
    const sim = this.createOption("sim");
    const simLabel = sim.firstElementChild as HTMLSpanElement;

    this.replaceChildren(erg, sim);
    this.#parts = { erg, sim, ergLabel, simLabel };
    return this.#parts;
  }

  private createOption(mode: ControlMode): HTMLButtonElement {
    const option = document.createElement("button");
    option.type = "button";
    option.className = `sb-segmented-control__option sb-segmented-control__option-${mode}`;
    option.dataset.option = mode;

    const label = document.createElement("span");
    label.className = "sb-segmented-control__label";
    option.append(label);
    return option;
  }

  private readonly onClick = (event: Event): void => {
    const parts = this.#parts;
    if (parts === null) return;
    const target = event.target as Node | null;
    if (target === null) return;

    let next: ControlMode | null = null;
    if (parts.erg.contains(target)) next = "erg";
    else if (parts.sim.contains(target)) next = "sim";
    if (next === null || next === this.#mode) return;

    this.emit("sb-action", { name: this.action, mode: next });
  };
}

if (!customElements.get("sb-segmented-control")) {
  customElements.define("sb-segmented-control", SegmentedControl);
}

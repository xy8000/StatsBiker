// SbBottomBar — the one bar structure behind the two phone bottom-bar masters
// (cmp / bottom-bar-2 -> BottomBarTwoAction, cmp / bottom-bar-3 ->
// BottomBarThreeAction; plan §3 order 05).
//
// Both masters are a 390 x 88 phone bar: a surface strip with a top rule and
// two or three action slots whose labels are 18/600 (responsive.md §8: the bar
// ramp by control height — 40 -> 13, 48 -> 15, 56 -> 18). The variant decides
// the slot list, the slot layout and which slot is the primary; the slot
// behaviour lives here, the shared box and emphasis in lib/bottomBar.css, the
// per-variant layout in the component stylesheet.
//
// Each slot is a native <button type="button"> in the light DOM, built once and
// kept: render() owns the host's children and never re-creates a slot, so the
// fixed slot order (NFR-30) holds across every prop change and a label change
// moves nothing. The buttons are keyboard-reachable and keyboard-activatable
// by the browser (Enter and Space fire a click); the label text is their
// accessible name. A click emits one bubbling `sb-action` with
// `{ name: <slot action> }` — the slot's own name unless a screen overrides it.
//
// Props per slot, derived from the slot's `attr`:
//   <attr>-label   string. Unset -> the master's sample from the catalogue;
//                  set to "" -> the slot is hidden (the frames hide slot-prev
//                  on every bar-3 copy, LIVE-12: the phone has no back).
//   <attr>-action  string. The sb-action name; default the slot's own name.

import "./bottomBar.css";
import { t, type StringKey } from "../copy/strings";
import { SbElement, setHiddenIfChanged, setTextIfChanged, textWord } from "./element";

/** Emphasis of a slot: the one brand fill, or an outlined secondary. */
export type BarSlotRole = "primary" | "secondary";

export interface BarSlotSpec {
  /** Attribute stem: `<attr>-label` and `<attr>-action`. */
  attr: string;
  /** The master's slot layer name, used in the slot's own class name. */
  slot: string;
  /** Emphasis of the slot (style-guide §8). */
  role: BarSlotRole;
  /** Catalogue key of the master's sample label. */
  labelKey: StringKey;
  /** sb-action name when no `<attr>-action` prop is set. */
  action: string;
}

interface BarSlotParts {
  button: HTMLButtonElement;
  label: HTMLSpanElement;
}

export abstract class SbBottomBar extends SbElement {
  /** Root class of the variant, e.g. `sb-bottom-bar-two-action`. */
  abstract readonly baseClass: string;
  /** The master's slots in their fixed order, left to right. */
  abstract readonly slotSpecs: readonly BarSlotSpec[];

  #labels = new Map<string, string>();
  #actions = new Map<string, string>();
  #disabled = new Set<string>();
  #parts: BarSlotParts[] | null = null;

  /** The label rendered for a slot: the prop, or the catalogue sample. */
  protected labelFor(attr: string): string {
    const spec = this.specFor(attr);
    return this.#labels.get(attr) ?? t(spec.labelKey);
  }

  protected setLabel(attr: string, value: string): void {
    const spec = this.specFor(attr);
    const next = textWord(value);
    if (next === this.labelFor(attr)) return;
    if (next === t(spec.labelKey)) this.#labels.delete(attr);
    else this.#labels.set(attr, next);
    this.reflectString(`${attr}-label`, next);
    this.requestRender();
  }

  /** The sb-action name a slot emits: the prop, or the slot's own name. */
  protected actionFor(attr: string): string {
    return this.#actions.get(attr) ?? this.specFor(attr).action;
  }

  /** Whether a slot is disabled (`<attr>-disabled`): the native button is
   *  `disabled`, so it is still visible but cannot be activated (the ride's
   *  `Next` at the last block — operator report 2026-12-20). */
  protected disabledFor(attr: string): boolean {
    return this.#disabled.has(attr);
  }

  protected setDisabled(attr: string, value: boolean): void {
    this.specFor(attr);
    const next = Boolean(value);
    if (this.disabledFor(attr) === next) return;
    if (next) this.#disabled.add(attr);
    else this.#disabled.delete(attr);
    this.reflectBoolean(`${attr}-disabled`, next);
    this.requestRender();
  }

  protected setAction(attr: string, value: string): void {
    const next = textWord(value);
    if (next === this.actionFor(attr)) return;
    if (next.trim() === "") {
      this.#actions.delete(attr);
      this.removeAttribute(`${attr}-action`);
    } else {
      this.#actions.set(attr, next);
      this.reflectString(`${attr}-action`, next);
    }
    this.requestRender();
  }

  protected render(): void {
    if (!this.classList.contains("sb-bottom-bar")) this.classList.add("sb-bottom-bar");
    if (!this.classList.contains(this.baseClass)) this.classList.add(this.baseClass);
    const parts = this.ensureParts();
    this.slotSpecs.forEach((spec, index) => {
      const part = parts[index];
      if (!part) return;
      const hidden = this.#labels.get(spec.attr) === "";
      // Write-on-change: the ride screen re-applies its props every 100 ms poll,
      // and rewriting the slot labels each time replaced their text nodes under
      // the pointer; only a real label change touches the DOM now.
      setHiddenIfChanged(part.button, hidden);
      setTextIfChanged(part.label, hidden ? "" : this.labelFor(spec.attr));
      const disabled = this.#disabled.has(spec.attr);
      if (part.button.disabled !== disabled) part.button.disabled = disabled;
    });
  }

  private ensureParts(): BarSlotParts[] {
    if (this.#parts) return this.#parts;

    const parts = this.slotSpecs.map((spec) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = `sb-bottom-bar__slot sb-bottom-bar__slot--${spec.role} ${this.baseClass}__${spec.slot}`;
      button.addEventListener("click", () => {
        if (this.#disabled.has(spec.attr)) return;
        this.emit("sb-action", { name: this.actionFor(spec.attr) });
      });

      const label = document.createElement("span");
      label.className = "sb-bottom-bar__label";
      button.replaceChildren(label);

      return { button, label };
    });

    this.replaceChildren(...parts.map((part) => part.button));
    this.#parts = parts;
    return parts;
  }

  private specFor(attr: string): BarSlotSpec {
    const spec = this.slotSpecs.find((candidate) => candidate.attr === attr);
    if (!spec) {
      throw new Error(`${this.baseClass}: unknown slot ${attr}`);
    }
    return spec;
  }
}

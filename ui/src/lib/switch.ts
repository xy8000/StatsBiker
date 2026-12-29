// <sb-switch> — the 44 x 24 on/off switch of the sync toggle rows (UI-37,
// SYNC-16, Q49 = a; `docs/penpot/dsn-07-sync.md` gap `cmp / toggle`).
//
// Non-contract control under `ui/src/lib/` like the tab bar and the menu (the
// card names it a non-contract control and the DSN-07 gaps record that the
// category switches are hand-drawn 44 x 24 tracks with a 20 px knob — no
// adopted master of their own). The component contract's `Switch` family has
// the same On/Off tokens and its UI module lands with its own screen card;
// this control carries only the geometry and the stateless behaviour the sync
// screen needs.
//
// Stateless, the SegmentedControl rule: the screen owns the value from its
// DTO and the switch only reports the next one. Props:
//   checked  boolean attribute — the visible On/Off state (the screen passes
//            the DTO's `enabled`; a press sends `!checked`);
//   label    the control's accessible name (aria-label); default the
//            catalogue sample `Ride upload`;
//   name     the sb-action name of a press (default `toggle`); the detail is
//            `{ name, checked: <the value the press asks for> }`.
//
// The host renders ONE native <button type="button" role="switch"> — the
// 44 x 44 hit target the NFR-63 gate measures carries the 44 x 24 track
// centred inside it — so Enter and Space work without a key handler.

import "./switch.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "./element";

const DEFAULT_ACTION_NAME = "toggle";

interface SwitchParts {
  readonly control: HTMLButtonElement;
  readonly track: HTMLSpanElement;
  readonly knob: HTMLSpanElement;
}

export class SbSwitch extends SbElement {
  static readonly observedAttributes = ["checked", "label", "name"];
  static override readonly booleanAttributes = ["checked"];

  #checked = false;
  #label = t("components.switch.label");
  #actionName = "";
  #parts: SwitchParts | null = null;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
  }

  get checked(): boolean {
    return this.#checked;
  }

  set checked(value: boolean) {
    const next = Boolean(value);
    if (next === this.#checked) return;
    this.#checked = next;
    this.reflectBoolean("checked", next);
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

  /** The sb-action name of a press; `""` falls back to `toggle`. */
  get name(): string {
    return this.#actionName || DEFAULT_ACTION_NAME;
  }

  set name(value: string) {
    const next = textProp(value);
    if (next === this.#actionName) return;
    this.#actionName = next;
    if (next === "") this.removeAttribute("name");
    else this.reflectString("name", next);
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-switch");
    const parts = this.ensureParts();
    parts.control.setAttribute("aria-checked", this.#checked ? "true" : "false");
    parts.control.setAttribute("aria-label", this.#label);
    parts.control.dataset.state = this.#checked ? "on" : "off";
  }

  private ensureParts(): SwitchParts {
    if (this.#parts !== null) return this.#parts;

    const control = document.createElement("button");
    control.type = "button";
    control.className = "sb-switch__control";
    control.setAttribute("role", "switch");

    const track = document.createElement("span");
    track.className = "sb-switch__track";
    track.setAttribute("aria-hidden", "true");

    const knob = document.createElement("span");
    knob.className = "sb-switch__knob";
    knob.setAttribute("aria-hidden", "true");

    track.append(knob);
    control.append(track);
    this.replaceChildren(control);
    this.#parts = { control, track, knob };
    return this.#parts;
  }

  private readonly onClick = (): void => {
    this.emit("sb-action", { name: this.name, checked: !this.#checked });
  };
}

if (!customElements.get("sb-switch")) {
  customElements.define("sb-switch", SbSwitch);
}

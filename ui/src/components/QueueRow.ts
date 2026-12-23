// cmp / queue-row -> QueueRow (contract: docs/design-system/
// component-contract.json; master 1152 x 56: text-block/label 13/600 in
// color.text.primary, text-block/meta 11/400 in color.text.secondary and the
// nested sync-state-chip instance right-aligned; tokens color.bg.raised,
// color.border.subtle, color.text.primary, color.text.secondary).
//
// Light DOM, class `.sb-queue-row` on the host: the flex row (text block,
// nested `<sb-sync-state-chip>`) over the 1 px structural divider — the
// PrefRow shape. render() toggles `hidden` and updates `textContent`; the
// consumer never projects children.
//
// Props:
//   label   [text-block/label]  default the catalogue sample.
//   meta    [text-block/meta]   default the catalogue sample; "" hides it.
//   state   the chip's state word (default `queued`, the master's sample).
//   action  sb-action name. Set => the row is a button (role="button",
//           tabindex 0; click, Enter and Space emit one bubbling `sb-action`
//           `{ name: action }`, the ListTile rule — the conflict row of the
//           sync screen opens its sheet this way). Unset => an inert row.
//
// The chip is display-only (style-guide §20 rule 6); only the row carries the
// action.

import "./QueueRow.css";
import "./SyncStateChip";
import { SyncStateChip } from "./SyncStateChip";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

interface QueueRowParts {
  text: HTMLDivElement;
  label: HTMLSpanElement;
  meta: HTMLSpanElement;
  chip: SyncStateChip;
}

export class QueueRow extends SbElement {
  static observedAttributes = ["label", "meta", "state", "action"];

  #label = t("components.queueRow.label");
  #meta = t("components.queueRow.meta");
  #state = t("components.queueRow.state");
  #action = "";
  #parts: QueueRowParts | null = null;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
    this.addEventListener("keydown", this.onKeydown);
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

  get meta(): string {
    return this.#meta;
  }

  set meta(value: string) {
    const next = value ?? "";
    if (next === this.#meta) return;
    this.#meta = next;
    this.reflectString("meta", next);
    this.requestRender();
  }

  get state(): string {
    return this.#state;
  }

  set state(value: string) {
    const next = value ?? "";
    if (next === this.#state) return;
    this.#state = next;
    this.reflectString("state", next);
    this.requestRender();
  }

  get action(): string {
    return this.#action;
  }

  set action(value: string) {
    const next = value ?? "";
    if (next === this.#action) return;
    this.#action = next;
    if (next === "") this.removeAttribute("action");
    else this.reflectString("action", next);
    this.requestRender();
  }

  /** True when the row carries an action and is therefore a button. */
  get activatable(): boolean {
    return this.#action !== "";
  }

  protected render(): void {
    this.classList.add("sb-queue-row");
    const parts = this.ensureParts();

    if (this.#action === "") {
      this.removeAttribute("role");
      this.removeAttribute("tabindex");
    } else {
      this.setAttribute("role", "button");
      this.setAttribute("tabindex", "0");
    }
    parts.text.setAttribute("data-activatable", this.activatable ? "true" : "false");

    const hidden = this.#meta === "";
    parts.meta.hidden = hidden;
    parts.meta.textContent = hidden ? "" : this.#meta;
    parts.label.textContent = this.#label;
    parts.chip.applyProps({ state: this.#state });
  }

  private ensureParts(): QueueRowParts {
    if (this.#parts !== null) return this.#parts;

    const text = document.createElement("div");
    text.className = "sb-queue-row__text";

    const label = document.createElement("span");
    label.className = "sb-queue-row__label";
    const meta = document.createElement("span");
    meta.className = "sb-queue-row__meta";

    text.append(label, meta);

    const chip = document.createElement("sb-sync-state-chip") as SyncStateChip;
    chip.classList.add("sb-queue-row__chip");

    const row = document.createElement("div");
    row.className = "sb-queue-row__row";
    row.append(text, chip);

    const divider = document.createElement("div");
    divider.className = "sb-queue-row__divider";
    divider.setAttribute("aria-hidden", "true");

    this.replaceChildren(row, divider);
    this.#parts = { text, label, meta, chip };
    return this.#parts;
  }

  private readonly onClick = (): void => {
    if (this.#action === "") return;
    this.emit("sb-action", { name: this.#action });
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (this.#action === "") return;
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    this.emit("sb-action", { name: this.#action });
  };
}

if (!customElements.get("sb-queue-row")) {
  customElements.define("sb-queue-row", QueueRow);
}

// cmp / notice-row -> Notice (contract: docs/design-system/component-contract.json;
// variant family Tone = danger | info | success | warning, 358 x 44;
// overridable text text-block/label "Stale · 18 s" (12/600) and
// text-block/cause "last sample 18 s ago" (11/400); tokens color.accent.brand,
// color.status.danger, color.status.success, color.status.warning,
// color.text.primary, color.text.secondary).
//
// The row that carries a notice where it outlasts its announcement (NTC-01):
// the phone's standing status row inside the gauge's free lower band and the
// laptop's reserved rail row. It reads the same notice record as the
// announcement, owns no cooldown and renders NO action slots (NTC-04) — the
// only affordance is the row itself, which emits one bubbling `sb-action
// { name: action }` on tap/click so the screen can ask for a fresh
// announcement (its 8 s).
//
// Anatomy (component-inventory 2026-12-12, `cmp / notice-row`): a 44 x 44
// `state-hit` carrying the 8 x 8 tone dot at 8, 18; `label` at 24, 5 and
// `cause` at 24, 25. The whole row is one native <button type="button">, so
// the 44 px row is the real control and the global :focus-visible ring reaches
// it. The tone colour is the leading dot only; the text stays text.primary /
// text.secondary (style-guide §9 "the severity is stated by the icon and the
// rule, not by tinting the body text").
//
// Geometry literals (44, 8, 24, 18) are the master's drawn boxes with no token
// step — the FocusRing / NoticeBadge precedent. Every colour and type step
// resolves from the token layer.
//
// Props (the master's layer names in brackets):
//   tone     `warning` (the library default Tone=warning) | `danger` | `info` |
//            `success`; reflected to `data-tone`. info is accent.brand (the
//            variant's token list — there is no status.info in the record).
//   label    [text-block/label]   default the catalogue sample `Stale · 18 s`;
//            "" hides the line.
//   cause    [text-block/cause]   default the catalogue sample `last sample 18 s
//            ago`; "" hides the line.
//   action   the sb-action name a tap emits (default `notice`); the standing
//            row of 04 Workout passes `reopen`.

import "./Notice.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";
import type { NoticeTone } from "./NoticeBadge";

const TONES: readonly NoticeTone[] = ["danger", "info", "success", "warning"];
const DEFAULT_ACTION = "notice";

function normaliseTone(value: string | null | undefined): NoticeTone {
  const next = String(value ?? "").trim().toLowerCase();
  return (TONES as readonly string[]).includes(next) ? (next as NoticeTone) : "warning";
}

interface NoticeParts {
  button: HTMLButtonElement;
  dot: HTMLSpanElement;
  text: HTMLSpanElement;
  label: HTMLSpanElement;
  cause: HTMLSpanElement;
}

export class Notice extends SbElement {
  static readonly observedAttributes = ["tone", "label", "cause", "action"];

  #tone: NoticeTone = "warning";
  #label = t("components.notice.label");
  #cause = t("components.notice.cause");
  #action = DEFAULT_ACTION;
  #parts: NoticeParts | null = null;

  get tone(): NoticeTone {
    return this.#tone;
  }

  set tone(value: string) {
    const next = normaliseTone(value);
    if (next === this.#tone) return;
    this.#tone = next;
    this.reflectString("tone", next);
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

  get cause(): string {
    return this.#cause;
  }

  set cause(value: string) {
    const next = textProp(value);
    if (next === this.#cause) return;
    this.#cause = next;
    this.reflectString("cause", next);
    this.requestRender();
  }

  get action(): string {
    return this.#action;
  }

  set action(value: string) {
    const next = value && value.trim() !== "" ? value : DEFAULT_ACTION;
    if (next === this.#action) return;
    this.#action = next;
    this.reflectString("action", next);
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-notice");
    this.dataset.tone = this.#tone;
    const parts = this.ensureParts();

    parts.label.hidden = this.#label === "";
    parts.label.textContent = this.#label;
    parts.cause.hidden = this.#cause === "";
    parts.cause.textContent = this.#cause;
    parts.text.hidden = parts.label.hidden && parts.cause.hidden;
  }

  private ensureParts(): NoticeParts {
    if (this.#parts !== null) return this.#parts;

    const button = document.createElement("button");
    button.type = "button";
    button.className = "sb-notice__button";
    button.addEventListener("click", () => {
      this.emit("sb-action", { name: this.#action });
    });

    const dot = document.createElement("span");
    dot.className = "sb-notice__dot";
    dot.setAttribute("aria-hidden", "true");

    const text = document.createElement("span");
    text.className = "sb-notice__text";

    const label = document.createElement("span");
    label.className = "sb-notice__label";

    const cause = document.createElement("span");
    cause.className = "sb-notice__cause";

    text.append(label, cause);
    button.append(dot, text);
    this.replaceChildren(button);

    this.#parts = { button, dot, text, label, cause };
    return this.#parts;
  }
}

if (!customElements.get("sb-notice")) {
  customElements.define("sb-notice", Notice);
}

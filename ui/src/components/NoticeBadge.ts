// cmp / notice-badge -> NoticeBadge (contract: docs/design-system/
// component-contract.json; variant family Tone = danger | info | success |
// warning, 44 x 44; overridable text notice-icon/mark "!" (18/600),
// count-badge-label "2" (12/600) hidden, cleared-num "1" (11/600) hidden;
// tokens color.bg.canvas, color.bg.raised, color.status.danger,
// color.status.success, color.status.warning, color.text.secondary).
//
// The phone notice affordance of 04 Workout (NTC-01, NTC-02, NFR-29; the 04
// frame draws it in the gauge's free upper-right space, 44 x 44 at gauge-local
// 306, 2). A native <button type="button"> inside the light DOM host, so the
// 44 px box is a real control and the global :focus-visible ring reaches it.
// One click emits one bubbling `sb-action` `{ name: action }`; the screen or
// the notice surface decides what opens (NTC-02).
//
// Anatomy (component-inventory 2026-12-12, `cmp / notice-badge`):
//   - icon 26 x 26 at 9, 9: the 23 x 21 triangle filled in the tone colour and
//     the mark `!` 18/600 in color.bg.canvas over it — the only visible text
//     of the default state;
//   - count pill 20 x 20 radius 10 at 25, -4 in color.bg.raised, its label
//     12/600 in the tone colour — hidden until `count` is set;
//   - cleared token 22 x 22 radius 11 at 9, 9 in color.bg.raised, its number
//     11/600 in color.text.secondary — shown instead of the icon when
//     `cleared` (DSN-03 Resolved).
//
// Tone = info recolours the triangle to color.text.secondary (the variant's
// tokens carry no status.info; `DSN-03 · Warm-up` drew #A7B1C0 by hand —
// component-inventory 2026-12-12). The word always travels with the colour
// (style-guide §20 rule 3): the badge's accessible name is the catalogue's.
//
// Props (the master's layer names in brackets):
//   tone           `warning` (the library default Tone=warning) | `danger` |
//                  `info` | `success`; reflected to `data-tone`.
//   count          [count-badge-label] open notices, 0 or null hides the pill.
//   cleared        the DSN-03 Resolved state: the icon is replaced by the
//                  cleared token.
//   cleared-count  [cleared-num] default the catalogue sample `1`.
//   action         sb-action name emitted on click (default `notice`).
//   label          the accessible name (default the catalogue's `Notices`).

import "./NoticeBadge.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

/** The four tone variants of `cmp / notice-badge` (contract property Tone). */
export type NoticeTone = "danger" | "info" | "success" | "warning";

const TONES: readonly NoticeTone[] = ["danger", "info", "success", "warning"];
const DEFAULT_ACTION = "notice";

function normaliseTone(value: string | null | undefined): NoticeTone {
  const next = String(value ?? "").trim().toLowerCase();
  return (TONES as readonly string[]).includes(next) ? (next as NoticeTone) : "warning";
}

/** A positive whole count, or null (nothing to show). */
function toCount(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  const value = typeof input === "number" ? input : Number(String(input).trim());
  if (!Number.isFinite(value)) return null;
  const whole = Math.round(value);
  return whole > 0 ? whole : null;
}

interface NoticeBadgeParts {
  button: HTMLButtonElement;
  icon: HTMLSpanElement;
  mark: HTMLSpanElement;
  count: HTMLSpanElement;
  cleared: HTMLSpanElement;
}

export class NoticeBadge extends SbElement {
  static readonly observedAttributes = ["tone", "count", "cleared", "cleared-count", "action", "label"];
  static override readonly booleanAttributes = ["cleared"];

  #tone: NoticeTone = "warning";
  #count: number | null = null;
  #cleared = false;
  #clearedCount: number | null = null;
  #action = DEFAULT_ACTION;
  #label = "";
  #parts: NoticeBadgeParts | null = null;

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

  get count(): number | null {
    return this.#count;
  }

  set count(input: number | string | null) {
    const next = toCount(input);
    if (next === this.#count) return;
    this.#count = next;
    if (next === null) this.removeAttribute("count");
    else this.reflectString("count", String(next));
    this.requestRender();
  }

  get cleared(): boolean {
    return this.#cleared;
  }

  set cleared(input: boolean | string | null) {
    const next = input === true || input === "" || input === "true" || input === "cleared";
    if (next === this.#cleared) return;
    this.#cleared = next;
    this.reflectBoolean("cleared", next);
    this.requestRender();
  }

  get clearedCount(): number | null {
    return this.#clearedCount;
  }

  set clearedCount(input: number | string | null) {
    const next = toCount(input);
    if (next === this.#clearedCount) return;
    this.#clearedCount = next;
    if (next === null) this.removeAttribute("cleared-count");
    else this.reflectString("cleared-count", String(next));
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

  /** The accessible name: the label prop or the catalogue default. */
  get displayLabel(): string {
    return this.#label || t("components.noticeBadge.label");
  }

  /** The number the cleared token shows: the prop or the master sample `1`. */
  get displayClearedCount(): string {
    return this.#clearedCount === null
      ? t("components.noticeBadge.clearedCount")
      : String(this.#clearedCount);
  }

  protected render(): void {
    this.classList.add("sb-notice-badge");
    this.setAttribute("data-tone", this.#tone);
    this.setAttribute("data-state", this.#cleared ? "cleared" : "active");
    const parts = this.ensureParts();

    parts.button.setAttribute("aria-label", this.displayLabel);
    parts.mark.textContent = t("components.noticeBadge.mark");

    parts.icon.hidden = this.#cleared;

    const clearedHidden = !this.#cleared;
    parts.cleared.hidden = clearedHidden;
    parts.cleared.textContent = clearedHidden ? "" : this.displayClearedCount;

    const countHidden = this.#count === null;
    parts.count.hidden = countHidden;
    parts.count.textContent = countHidden ? "" : String(this.#count);
  }

  private ensureParts(): NoticeBadgeParts {
    if (this.#parts !== null) return this.#parts;

    const button = document.createElement("button");
    button.type = "button";
    button.className = "sb-notice-badge__button";
    button.addEventListener("click", () => {
      this.emit("sb-action", { name: this.#action });
    });

    const icon = document.createElement("span");
    icon.className = "sb-notice-badge__icon";
    icon.setAttribute("aria-hidden", "true");

    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("class", "sb-notice-badge__triangle");
    svg.setAttribute("viewBox", "0 0 23 21");
    svg.setAttribute("focusable", "false");
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("class", "sb-notice-badge__triangle-path");
    path.setAttribute("d", "M 11.5 2 L 21.5 19.5 L 1.5 19.5 Z");
    svg.append(path);

    const mark = document.createElement("span");
    mark.className = "sb-notice-badge__mark";

    icon.append(svg, mark);

    const count = document.createElement("span");
    count.className = "sb-notice-badge__count";
    count.hidden = true;

    const cleared = document.createElement("span");
    cleared.className = "sb-notice-badge__cleared";
    cleared.hidden = true;

    button.append(icon, count, cleared);
    this.replaceChildren(button);

    this.#parts = { button, icon, mark, count, cleared };
    return this.#parts;
  }
}

if (!customElements.get("sb-notice-badge")) {
  customElements.define("sb-notice-badge", NoticeBadge);
}

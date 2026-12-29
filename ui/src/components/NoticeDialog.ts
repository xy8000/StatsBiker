// cmp / notice-dialog -> NoticeDialog (contract: docs/design-system/
// component-contract.json; single master 358 x 228; overridable text
// head/severity-icon/mark "!" (12/600), head/notice-title (18/600),
// notice-body (15/400), actions/action-primary/label "Pause" (15/600),
// actions/action-secondary/label "Sim" (15/600), countdown-caption (11/400)
// "Clears itself in 8 s · logs cleared automatically"; tokens color.accent.brand,
// color.accent.on-brand, color.bg.canvas, color.bg.raised, color.border.strong,
// color.border.subtle, color.status.warning, color.text.primary,
// color.text.secondary).
//
// The phone notice dialog of 04 Workout (NTC-01, NTC-02, NTC-04, NFR-27,
// NFR-30, DSN-03): severity mark, title, body, the action slots the notice
// carries and the cooldown caption with its 2 px track. It is the card only —
// the scrim and the centring belong to DialogShell, which nests this card.
//
// Column arithmetic of the master (component-inventory "Why cmp /
// notice-dialog was not converted"): 24 (head) + 66 (body) + 44 (actions) +
// 12 (caption) + 2 (track) + 4 x 12 (gaps) + 2 x 16 (padding) = 228.
//
// Action slots (NTC-04, NFR-30): "a notice offers only actions that do
// something in the current control mode" — the core sends the list
// (`["pause", "sim"]` in ERG, `["pause"]` in SIM) and this component renders
// EXACTLY those slots, in that order, deriving no slot from the mode itself.
// Two slots sit in equal columns ((card − 2 x padding − 8) / 2 = 159 x 44 at
// 358), 8 px apart; one slot takes the full width of the same 44 px row
// (`data-count="1"`). radius.md (style-guide §9 "the notice's slots are
// actions and must read as actions"). The group is present ONLY while the
// notice is actionable (`actionability == "actionable"` and a slot is named);
// a recoverable notice renders NO action group at all — the group is detached,
// so no action control exists in the DOM and the card is just the description
// (style-guide §9). Emphasis resolves only through the theme's
// --action-primary-* / --action-secondary-* tokens: the first slot is primary,
// any second slot secondary, so no screen hard-codes primary styling (NTC-04).
// Each slot emits its own bubbling `sb-action { name }`; the calling screen
// supplies the names (`pause`, `sim` on the ride).
//
// Cooldown (NTC-01, NTC-02): the caption prints the whole seconds left,
// rounded up, from the `countdown-ms` the screen computes (clearsAtMs −
// elapsedMs) and the 2 px track fills `countdown-ms / cooldown-ms`. The
// component owns no clock: when the screen's number reaches 0 the screen
// closes the dialog — opening, reading or dismissing it never restarts,
// extends or freezes the deadline.
//
// Props (the master's layer names in brackets):
//   tone           `warning` (library default) | `danger` | `info` | `success`;
//                  reflected to `data-tone`; colours the severity triangle and
//                  the track fill (style-guide §9 severity table).
//   title          [head/notice-title]        default the catalogue sample.
//   body           [notice-body]              default the catalogue sample.
//   actionability  `actionable` (default — the master draws both slots) |
//                  `recoverable` (no action group).
//   actions        the slots the notice offers, in order: `"pause sim"` (the
//                  master's default, ERG) or `"pause"` (SIM, NTC-04). Read as
//                  the DTO's `actions` list; an empty list renders no group.
//   pause-name     sb-action name of the Pause (primary) slot (default `pause`).
//   sim-name       sb-action name of the Sim (secondary) slot (default `sim`).
//   countdown-ms   ms left on the 8 s announcement; null hides the caption and
//                  its track (the confirm-dialog shape the shell nests).
//   cooldown-ms    the announcement's total window (clearsAtMs − raisedAtMs),
//                  the track's denominator (default 8000).

import "./NoticeDialog.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";
import type { NoticeTone } from "./NoticeBadge";

/** `recoverable` renders no action group; `actionable` renders the slots `actions` names. */
export type NoticeActionability = "actionable" | "recoverable";

const TONES: readonly NoticeTone[] = ["danger", "info", "success", "warning"];
const DEFAULT_PAUSE_NAME = "pause";
const DEFAULT_SIM_NAME = "sim";
const DEFAULT_COOLDOWN_MS = 8000;
/** The master's two slots: Pause then Sim (ERG, NTC-04). */
const DEFAULT_ACTIONS: readonly string[] = ["pause", "sim"];

let titleSequence = 0;

function normaliseTone(value: string | null | undefined): NoticeTone {
  const next = String(value ?? "").trim().toLowerCase();
  return (TONES as readonly string[]).includes(next) ? (next as NoticeTone) : "warning";
}

function normaliseActionability(value: string | null | undefined): NoticeActionability {
  return String(value ?? "").trim().toLowerCase() === "recoverable" ? "recoverable" : "actionable";
}

/** The slot list of the `actions` prop: `"pause sim"` or `["pause"]` → words. */
function normaliseActions(value: string | readonly unknown[] | null | undefined): string[] {
  const words: readonly unknown[] = Array.isArray(value)
    ? value
    : typeof value === "string"
      ? value.split(/[\s,]+/)
      : [];
  const slots: string[] = [];
  for (const word of words) {
    const slot = String(word ?? "")
      .trim()
      .toLowerCase();
    if (slot === "" || slots.includes(slot)) continue;
    slots.push(slot);
  }
  return slots;
}

/** A slot's label: the catalogue word of the two known actions, else the slot. */
function slotLabel(slot: string): string {
  if (slot === "pause") return t("components.noticeDialog.pause");
  if (slot === "sim") return t("components.noticeDialog.sim");
  return slot;
}

interface NoticeDialogParts {
  head: HTMLDivElement;
  severity: HTMLSpanElement;
  mark: HTMLSpanElement;
  title: HTMLHeadingElement;
  body: HTMLParagraphElement;
  actions: HTMLDivElement;
  /** The slot list the action group currently draws; rebuilt only on change. */
  slotsKey: string;
  caption: HTMLParagraphElement;
  track: HTMLDivElement;
  fill: HTMLSpanElement;
}

export class NoticeDialog extends SbElement {
  static readonly observedAttributes = [
    "tone",
    "title",
    "body",
    "actionability",
    "actions",
    "pause-name",
    "sim-name",
    "countdown-ms",
    "cooldown-ms"
  ];

  #tone: NoticeTone = "warning";
  #title = t("components.noticeDialog.title");
  #body = t("components.noticeDialog.body");
  #actionability: NoticeActionability = "actionable";
  #actions: string[] = [...DEFAULT_ACTIONS];
  #pauseName = "";
  #simName = "";
  #countdownMs: number | null = DEFAULT_COOLDOWN_MS;
  #cooldownMs = DEFAULT_COOLDOWN_MS;
  #titleId = `sb-notice-dialog-title-${++titleSequence}`;
  #parts: NoticeDialogParts | null = null;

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

  get title(): string {
    return this.#title;
  }

  set title(value: string) {
    const next = value ?? "";
    if (next === this.#title) return;
    this.#title = next;
    this.reflectString("title", next);
    this.requestRender();
  }

  get body(): string {
    return this.#body;
  }

  set body(value: string) {
    const next = value ?? "";
    if (next === this.#body) return;
    this.#body = next;
    this.reflectString("body", next);
    this.requestRender();
  }

  get actionability(): NoticeActionability {
    return this.#actionability;
  }

  set actionability(value: string) {
    const next = normaliseActionability(value);
    if (next === this.#actionability) return;
    this.#actionability = next;
    this.reflectString("actionability", next);
    this.requestRender();
  }

  /**
   * The slots the notice offers, in their fixed order (NTC-04, NFR-30). The
   * screen hands over the DTO's `actions` list — `["pause", "sim"]` in ERG,
   * `["pause"]` in SIM — and the dialog draws exactly those slots.
   */
  get actions(): readonly string[] {
    return this.#actions;
  }

  set actions(value: string | readonly string[] | null | undefined) {
    const next = normaliseActions(value);
    if (next.join(" ") === this.#actions.join(" ")) return;
    this.#actions = next;
    this.reflectString("actions", next.join(" "));
    this.requestRender();
  }

  get pauseName(): string {
    return this.#pauseName || DEFAULT_PAUSE_NAME;
  }

  set pauseName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#pauseName) return;
    this.#pauseName = next;
    if (next === "") this.removeAttribute("pause-name");
    else this.reflectString("pause-name", next);
    this.requestRender();
  }

  get simName(): string {
    return this.#simName || DEFAULT_SIM_NAME;
  }

  set simName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#simName) return;
    this.#simName = next;
    if (next === "") this.removeAttribute("sim-name");
    else this.reflectString("sim-name", next);
    this.requestRender();
  }

  /** Milliseconds left on the announcement; null hides caption and track. */
  get countdownMs(): number | null {
    return this.#countdownMs;
  }

  set countdownMs(input: number | string | null) {
    if (input === null || input === undefined || input === "") {
      if (this.#countdownMs === null) return;
      this.#countdownMs = null;
      this.removeAttribute("countdown-ms");
      this.requestRender();
      return;
    }
    const value = typeof input === "number" ? input : Number(String(input).trim());
    if (!Number.isFinite(value)) return;
    const next = Math.max(0, value);
    if (next === this.#countdownMs) return;
    this.#countdownMs = next;
    this.reflectString("countdown-ms", String(next));
    this.requestRender();
  }

  /** The announcement's total window in ms — the track's denominator. */
  get cooldownMs(): number {
    return this.#cooldownMs;
  }

  set cooldownMs(input: number | string) {
    const value = typeof input === "number" ? input : Number(String(input).trim());
    if (!Number.isFinite(value)) return;
    const next = Math.max(1, value);
    if (next === this.#cooldownMs) return;
    this.#cooldownMs = next;
    this.reflectString("cooldown-ms", String(next));
    this.requestRender();
  }

  /** Whole seconds the caption prints: what is left, rounded up (0 at the end). */
  get countdownSeconds(): number {
    if (this.#countdownMs === null || this.#countdownMs <= 0) return 0;
    return Math.ceil(this.#countdownMs / 1000);
  }

  /** The track fill as a 0…1 share of the cooldown. */
  get countdownShare(): number {
    const ms = this.#countdownMs;
    if (ms === null) return 0;
    const share = ms / this.#cooldownMs;
    return Math.min(1, Math.max(0, share));
  }

  /** The caption the master draws, with the seconds left in the middle. */
  get countdownCaption(): string {
    return `${t("components.noticeDialog.clearsIn")} ${this.countdownSeconds} ${t(
      "components.noticeDialog.clearsSuffix"
    )}`;
  }

  protected render(): void {
    this.classList.add("sb-notice-dialog");
    this.setAttribute("role", "dialog");
    this.setAttribute("aria-modal", "true");
    this.setAttribute("aria-labelledby", this.#titleId);
    this.setAttribute("data-tone", this.#tone);
    this.setAttribute("data-actionability", this.#actionability);
    const parts = this.ensureParts();

    parts.title.id = this.#titleId;
    parts.title.hidden = this.#title === "";
    parts.title.textContent = this.#title;
    parts.mark.textContent = t("components.noticeDialog.mark");

    parts.body.hidden = this.#body === "";
    parts.body.textContent = this.#body;

    // NTC-04 / NFR-30: the dialog draws the slots the notice carries — one
    // (`pause`) in SIM, two (`pause`, `sim`) in ERG, none while recoverable
    // (the group is detached, so no control is left in the DOM).
    const slots = this.#actionability === "actionable" ? this.#actions : [];
    this.renderSlots(parts, slots);
    if (slots.length > 0) {
      if (parts.actions.parentElement !== this) this.insertBefore(parts.actions, parts.caption);
    } else if (parts.actions.parentElement === this) {
      parts.actions.remove();
    }

    const hasCountdown = this.#countdownMs !== null;
    parts.caption.hidden = !hasCountdown;
    parts.track.hidden = !hasCountdown;
    parts.caption.textContent = hasCountdown ? this.countdownCaption : "";
    parts.fill.style.setProperty("width", `${(this.countdownShare * 100).toFixed(2)}%`);
  }

  /** Draw exactly `slots`, in the given order: first primary, rest secondary. */
  private renderSlots(parts: NoticeDialogParts, slots: readonly string[]): void {
    const key = slots.join(" ");
    if (key === parts.slotsKey) return;
    parts.slotsKey = key;
    parts.actions.replaceChildren(
      ...slots.map((slot, index) => this.createSlot(slot, index === 0))
    );
    parts.actions.setAttribute("data-count", String(slots.length));
  }

  private createSlot(slot: string, primary: boolean): HTMLButtonElement {
    const button = document.createElement("button");
    button.type = "button";
    const variant = primary ? "primary" : "secondary";
    button.className = `sb-notice-dialog__slot sb-notice-dialog__slot-${variant}`;
    button.setAttribute("data-slot", slot);
    button.textContent = slotLabel(slot);
    button.addEventListener("click", () => {
      this.emit("sb-action", { name: this.slotActionName(slot) });
    });
    return button;
  }

  /** The sb-action name a slot emits: the configured name, else the slot. */
  private slotActionName(slot: string): string {
    if (slot === "pause") return this.pauseName;
    if (slot === "sim") return this.simName;
    return slot;
  }

  private ensureParts(): NoticeDialogParts {
    if (this.#parts !== null) return this.#parts;

    const head = document.createElement("div");
    head.className = "sb-notice-dialog__head";

    // The 16 x 16 severity mark of style-guide §18: the tone triangle with the
    // 12/600 `!` in color.bg.canvas.
    const severity = document.createElement("span");
    severity.className = "sb-notice-dialog__severity";
    severity.setAttribute("aria-hidden", "true");

    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("class", "sb-notice-dialog__triangle");
    svg.setAttribute("viewBox", "0 0 16 16");
    svg.setAttribute("focusable", "false");
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("class", "sb-notice-dialog__triangle-path");
    path.setAttribute("d", "M 8 2 L 15 14 L 1 14 Z");
    svg.append(path);

    const mark = document.createElement("span");
    mark.className = "sb-notice-dialog__mark";

    severity.append(svg, mark);

    const title = document.createElement("h2");
    title.className = "sb-notice-dialog__title";

    head.append(severity, title);

    const body = document.createElement("p");
    body.className = "sb-notice-dialog__body";

    const actions = document.createElement("div");
    actions.className = "sb-notice-dialog__actions";

    const caption = document.createElement("p");
    caption.className = "sb-notice-dialog__caption";

    const track = document.createElement("div");
    track.className = "sb-notice-dialog__track";

    const fill = document.createElement("span");
    fill.className = "sb-notice-dialog__fill";
    track.append(fill);

    this.replaceChildren(head, body, actions, caption, track);
    this.#parts = {
      head,
      severity,
      mark,
      title,
      body,
      actions,
      slotsKey: "",
      caption,
      track,
      fill
    };
    return this.#parts;
  }
}

if (!customElements.get("sb-notice-dialog")) {
  customElements.define("sb-notice-dialog", NoticeDialog);
}

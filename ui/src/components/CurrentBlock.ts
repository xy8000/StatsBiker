// cmp / current -> CurrentBlock (contract: docs/design-system/
// component-contract.json; single master 360 x 72; overridable text
// main-row/name-block/current-name "SWEET SPOT" 15/600,
// main-row/name-block/current-sub "203 W · 90 % FTP" 12/400,
// main-row/current-duration "10:00" 18/600; tokens color.accent.brand,
// color.bg.raised, color.border.subtle, color.text.primary,
// color.text.secondary, zone.z3; requirements LIVE-04, WKT-12, WKT-29).
//
// The current-block card of the laptop ride's interval queue (L03 Ride): a
// zone-coloured 3 x 72 bar on the left edge, the block name 15/600 with its
// target line 12/400 under it, the block duration 18/600 at the row end, and
// the block progress track (328 x 2 at 16, 56) with its accent.brand fill
// (component-inventory 2026-12-12). The card sits on color.bg.raised with the
// 1 px color.border.subtle outline.
//
// `zone-bar`, `progress-track` and `progress-fill` are shape layers of the
// master and carry no text; the contract's three overridable texts are the
// props below.
//
// Props (`""` hides a text line):
//   name              [current-name]      default the master sample `SWEET SPOT`
//   sub               [current-sub]       default `203 W · 90 % FTP`
//   duration          [current-duration]  default `10:00`
//   zone              the ANA-11 zone word driving the bar colour (`z3`);
//                     an unknown word takes the neutral border colour
//   progress-permille block progress 0 … 1000 per-mille; null hides the fill
//                     (the track keeps its box, NFR-59 shape rule)

import "./CurrentBlock.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

function toPermilleOrNull(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  if (typeof input === "number") return Number.isFinite(input) ? input : null;
  const text = String(input).trim();
  if (text === "") return null;
  const value = Number(text);
  return Number.isFinite(value) ? value : null;
}

interface CurrentBlockParts {
  zone: HTMLSpanElement;
  name: HTMLSpanElement;
  sub: HTMLSpanElement;
  duration: HTMLSpanElement;
  progress: HTMLSpanElement;
  fill: HTMLSpanElement;
}

export class CurrentBlock extends SbElement {
  static readonly observedAttributes = ["name", "sub", "duration", "zone", "progress-permille"];

  #name = t("components.currentBlock.name");
  #sub = t("components.currentBlock.sub");
  #duration = t("components.currentBlock.duration");
  #zone = "";
  #progressPermille: number | null = null;
  #parts: CurrentBlockParts | null = null;

  get name(): string {
    return this.#name;
  }

  set name(value: string) {
    const next = textProp(value);
    if (next === this.#name) return;
    this.#name = next;
    this.reflectString("name", next);
    this.requestRender();
  }

  get sub(): string {
    return this.#sub;
  }

  set sub(value: string) {
    const next = textProp(value);
    if (next === this.#sub) return;
    this.#sub = next;
    this.reflectString("sub", next);
    this.requestRender();
  }

  get duration(): string {
    return this.#duration;
  }

  set duration(value: string) {
    const next = textProp(value);
    if (next === this.#duration) return;
    this.#duration = next;
    this.reflectString("duration", next);
    this.requestRender();
  }

  get zone(): string {
    return this.#zone;
  }

  set zone(value: string) {
    const next = textProp(value);
    if (next === this.#zone) return;
    this.#zone = next;
    this.reflectString("zone", next);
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
    this.classList.add("sb-current-block");
    this.dataset.zone = this.#zone.trim().toLowerCase();
    const parts = this.ensureParts();

    parts.name.hidden = this.#name === "";
    parts.name.textContent = this.#name;

    parts.sub.hidden = this.#sub === "";
    parts.sub.textContent = this.#sub;

    parts.duration.hidden = this.#duration === "";
    parts.duration.textContent = this.#duration;

    const progressHidden = this.#progressPermille === null;
    parts.progress.hidden = progressHidden;
    parts.fill.hidden = progressHidden;
    if (!progressHidden) {
      const clamped = Math.min(1000, Math.max(0, this.#progressPermille ?? 0));
      parts.fill.style.setProperty("width", `${clamped / 10}%`);
    }
  }

  private ensureParts(): CurrentBlockParts {
    if (this.#parts !== null) return this.#parts;

    const zone = document.createElement("span");
    zone.className = "sb-current-block__zone";
    zone.setAttribute("aria-hidden", "true");

    const name = document.createElement("span");
    name.className = "sb-current-block__name";

    const sub = document.createElement("span");
    sub.className = "sb-current-block__sub";

    const duration = document.createElement("span");
    duration.className = "sb-current-block__duration";

    const progress = document.createElement("span");
    progress.className = "sb-current-block__progress";
    progress.setAttribute("aria-hidden", "true");

    const fill = document.createElement("span");
    fill.className = "sb-current-block__progress-fill";

    progress.append(fill);
    this.replaceChildren(zone, name, sub, duration, progress);

    this.#parts = { zone, name, sub, duration, progress, fill };
    return this.#parts;
  }
}

if (!customElements.get("sb-current-block")) {
  customElements.define("sb-current-block", CurrentBlock);
}

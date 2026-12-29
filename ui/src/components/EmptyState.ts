// cmp / empty-state -> EmptyState (contract: docs/design-system/
// component-contract.json; master 358 x 180: a 24 x 24 circle-and-slash icon,
// title 15/600 in color.text.primary, body 13/400 in color.text.secondary and
// one optional text action 13/600 in color.accent.brand; tokens
// color.accent.brand, color.text.primary, color.text.secondary).
//
// Light DOM, class `.sb-empty-state` on the host. Regions in fixed order:
// icon, title, body, action. render() owns the host's children and builds
// them once, then toggles `hidden` — the consumer never projects light-DOM
// children.
//
// Props:
//   title         default the catalogue sample `Nothing here yet`.
//   body          default the catalogue sample; "" hides the line (the
//                 pair-nothing-found frame hides it).
//   action-label  the one optional action. The master ships the action
//                 hidden, so it defaults to "" (hidden); a screen passes the
//                 label (DSN-06's `Clear filter`). The action is a native
//                 <button type="button">: tabbable and keyboard-activatable
//                 by the browser, and one click emits one bubbling
//                 `sb-action`.
//   action-name   the sb-action name, default `action`.

import "./EmptyState.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

const SVG_NS = "http://www.w3.org/2000/svg";
const DEFAULT_ACTION_NAME = "action";

interface EmptyStateParts {
  title: HTMLHeadingElement;
  body: HTMLParagraphElement;
  action: HTMLButtonElement;
}

export class EmptyState extends SbElement {
  static readonly observedAttributes = ["title", "body", "action-label", "action-name"];

  #title = t("components.emptyState.title");
  #body = t("components.emptyState.body");
  #actionLabel = "";
  #actionName = DEFAULT_ACTION_NAME;
  #parts: EmptyStateParts | null = null;

  get title(): string {
    return this.#title;
  }

  set title(value: string) {
    const next = textProp(value);
    if (next === this.#title) return;
    this.#title = next;
    this.reflectString("title", next);
    this.requestRender();
  }

  get body(): string {
    return this.#body;
  }

  set body(value: string) {
    const next = textProp(value);
    if (next === this.#body) return;
    this.#body = next;
    this.reflectString("body", next);
    this.requestRender();
  }

  get actionLabel(): string {
    return this.#actionLabel;
  }

  set actionLabel(value: string) {
    const next = textProp(value);
    if (next === this.#actionLabel) return;
    this.#actionLabel = next;
    this.reflectString("action-label", next);
    this.requestRender();
  }

  get actionName(): string {
    return this.#actionName;
  }

  set actionName(value: string) {
    const next = value && value.trim() !== "" ? value : DEFAULT_ACTION_NAME;
    if (next === this.#actionName) return;
    this.#actionName = next;
    this.reflectString("action-name", next);
    this.requestRender();
  }

  /** Title actually rendered: the prop or the master sample. */
  get displayTitle(): string {
    return this.#title || t("components.emptyState.title");
  }

  protected render(): void {
    this.classList.add("sb-empty-state");
    const parts = this.ensureParts();

    parts.title.textContent = this.displayTitle;

    const bodyHidden = this.#body === "";
    parts.body.hidden = bodyHidden;
    parts.body.textContent = bodyHidden ? "" : this.#body;

    parts.action.hidden = this.#actionLabel === "";
    parts.action.textContent = this.#actionLabel;
  }

  private ensureParts(): EmptyStateParts {
    if (this.#parts) return this.#parts;

    const icon = createIcon();
    const title = document.createElement("h2");
    title.className = "sb-empty-state__title";
    const body = document.createElement("p");
    body.className = "sb-empty-state__body";

    const action = document.createElement("button");
    action.type = "button";
    action.className = "sb-empty-state__action";
    action.addEventListener("click", this.onAction);

    this.replaceChildren(icon, title, body, action);
    this.#parts = { title, body, action };
    return this.#parts;
  }

  private readonly onAction = (): void => {
    this.emit("sb-action", { name: this.#actionName });
  };
}

/** The master's 24 x 24 circle-and-slash glyph; colour comes from CSS. */
function createIcon(): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", "sb-empty-state__icon");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("focusable", "false");

  const circle = document.createElementNS(SVG_NS, "circle");
  circle.setAttribute("cx", "12");
  circle.setAttribute("cy", "12");
  circle.setAttribute("r", "10");
  circle.setAttribute("fill", "none");
  circle.setAttribute("stroke", "currentColor");
  circle.setAttribute("stroke-width", "1.5");

  const slash = document.createElementNS(SVG_NS, "line");
  slash.setAttribute("x1", "6");
  slash.setAttribute("y1", "18");
  slash.setAttribute("x2", "18");
  slash.setAttribute("y2", "6");
  slash.setAttribute("stroke", "currentColor");
  slash.setAttribute("stroke-width", "1.5");
  slash.setAttribute("stroke-linecap", "round");

  svg.replaceChildren(circle, slash);
  return svg;
}

if (!customElements.get("sb-empty-state")) {
  customElements.define("sb-empty-state", EmptyState);
}

// cmp / screen-header-phone -> ScreenHeaderPhone (contract:
// docs/design-system/component-contract.json; phone screen header, master
// 358 x 48; back glyph 18/600, title 24/600, subtitle 13/400 and action icon
// 18/600 ship hidden; tokens color.text.primary, color.text.secondary).
//
// Light DOM, class `.sb-screen-header-phone` on the host. Three slots in fixed
// order (NFR-30): back chevron, title block (`title-block`: title over
// subtitle, the wide `ScreenHeader` anatomy), trailing action. The slots are
// the master's anatomy regions and are filled from props — the consumer never
// projects light-DOM children, because render() owns the host's children:
//   - back         — `back` boolean attribute; a native <button type="button">
//                    with the catalogue chevron, aria-label "Back"; emits one
//                    bubbling `sb-action` `{ name: "back" }`. Absent → hidden.
//   - title        — `title` prop, falls back to the master sample ("Devices").
//   - subtitle     — `subtitle` prop; empty → its line is hidden (the master
//                    ships it hidden). When shown it gets its own line inside
//                    `.sb-screen-header-phone__titles` under the title
//                    (style-guide §20, issue 495): wraps, never truncates, and
//                    the header row grows past its 48 px minimum instead of
//                    squeezing the title beside it.
//   - action slot  — `action-label` gives the trailing button its accessible
//                    name and turns it on; empty → hidden (the master ships
//                    it hidden). `action-glyph` is its icon (default the
//                    catalogue's "⚙"), `action-name` the sb-action name
//                    (default `action`). A text action (the summary's `Quit`)
//                    passes the word as the glyph.
// Screens: 01 Home (title + settings glyph, no back), 02 Choose workout and
// 03 Pre-ride check (back + title), 05 Summary (title + Quit), 12 Cluster
// (back + title + subtitle).

import "./ScreenHeaderPhone.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";
import { createIconButton, type IconButton } from "../lib/iconButton";

const BACK_ACTION = "back";
const DEFAULT_ACTION_NAME = "action";

interface ScreenHeaderPhoneParts {
  back: IconButton;
  titles: HTMLDivElement;
  title: HTMLHeadingElement;
  subtitle: HTMLParagraphElement;
  action: IconButton;
}

export class ScreenHeaderPhone extends SbElement {
  static readonly observedAttributes = [
    "title",
    "subtitle",
    "back",
    "action-label",
    "action-glyph",
    "action-name"
  ];
  static readonly booleanAttributes = ["back"];

  #title = "";
  #subtitle = "";
  #back = false;
  #actionLabel = "";
  #actionGlyph = "";
  #actionName = DEFAULT_ACTION_NAME;
  #parts: ScreenHeaderPhoneParts | null = null;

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

  get subtitle(): string {
    return this.#subtitle;
  }

  set subtitle(value: string) {
    const next = textProp(value);
    if (next === this.#subtitle) return;
    this.#subtitle = next;
    this.reflectString("subtitle", next);
    this.requestRender();
  }

  get back(): boolean {
    return this.#back;
  }

  set back(value: boolean) {
    const next = Boolean(value);
    if (next === this.#back) return;
    this.#back = next;
    this.reflectBoolean("back", next);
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

  get actionGlyph(): string {
    return this.#actionGlyph;
  }

  set actionGlyph(value: string) {
    const next = textProp(value);
    if (next === this.#actionGlyph) return;
    this.#actionGlyph = next;
    this.reflectString("action-glyph", next);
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

  /** The title actually rendered: the prop or the master sample. */
  get displayTitle(): string {
    return this.#title || t("components.screenHeaderPhone.title");
  }

  /** The action icon actually rendered: the prop or the catalogue glyph. */
  get displayActionGlyph(): string {
    return this.#actionGlyph || t("components.screenHeaderPhone.actionGlyph");
  }

  protected render(): void {
    this.classList.add("sb-screen-header-phone");
    const parts = this.ensureParts();

    parts.back.button.hidden = !this.#back;
    parts.title.textContent = this.displayTitle;
    parts.subtitle.textContent = this.#subtitle;
    parts.subtitle.hidden = this.#subtitle === "";

    parts.action.button.hidden = this.#actionLabel === "";
    parts.action.button.setAttribute("aria-label", this.#actionLabel);
    parts.action.glyph.textContent = this.displayActionGlyph;
  }

  private ensureParts(): ScreenHeaderPhoneParts {
    if (this.#parts) return this.#parts;

    const back = createIconButton(
      "sb-screen-header-phone__back",
      "sb-screen-header-phone__back-glyph",
      t("common.back"),
      t("components.screenHeaderPhone.backGlyph")
    );
    back.button.addEventListener("click", this.onBack);

    const titles = document.createElement("div");
    titles.className = "sb-screen-header-phone__titles";
    const title = document.createElement("h1");
    title.className = "sb-screen-header-phone__title";
    const subtitle = document.createElement("p");
    subtitle.className = "sb-screen-header-phone__subtitle";
    titles.append(title, subtitle);

    const action = createIconButton(
      "sb-screen-header-phone__action",
      "sb-screen-header-phone__action-glyph",
      "",
      this.displayActionGlyph
    );
    action.button.addEventListener("click", this.onAction);

    this.replaceChildren(back.button, titles, action.button);
    this.#parts = { back, titles, title, subtitle, action };
    return this.#parts;
  }

  private readonly onBack = (): void => {
    this.emit("sb-action", { name: BACK_ACTION });
  };

  private readonly onAction = (): void => {
    this.emit("sb-action", { name: this.#actionName });
  };
}

if (!customElements.get("sb-screen-header-phone")) {
  customElements.define("sb-screen-header-phone", ScreenHeaderPhone);
}

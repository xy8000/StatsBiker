// cmp / screen-header -> ScreenHeader (contract: docs/design-system/
// component-contract.json; laptop screen header, master 1152 x 64 that
// stretches to 100 % of its content area; title 24/600, subtitle 13/400;
// tokens color.bg.surface, color.border.subtle, color.text.primary,
// color.text.secondary; nests cmp / menu in the menu slot).
//
// Light DOM, class `.sb-screen-header` on the host. Three slots in fixed
// order (style-guide §20, NFR-30): back chevron, title block, menu slot. The
// slots are the master's anatomy regions and are filled from props — the
// consumer never projects light-DOM children, because render() owns the
// host's children:
//   - back   — `back` boolean attribute; a native <button type="button">
//              with the catalogue chevron, aria-label "Back"; emits one
//              bubbling `sb-action` `{ name: "back" }`. Absent → hidden.
//   - title  — `title` prop, falls back to the master sample; `subtitle`
//              prop; empty → its line is hidden (the contract notes the
//              subtitle is hidden on most frames, so it has no fallback).
//   - menu   — always the nested `cmp / menu` master (`<sb-menu-button>`); its
//              own `sb-action` `{ name: "menu" }` bubbles through the header.
// See docs/style-guide.md §20: the header is the one overflow surface of a
// laptop screen, and the ride screen uses its own 56-high ride topbar instead.

import "./ScreenHeader.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";
import { createIconButton, type IconButton } from "../lib/iconButton";
import { MenuButton } from "./MenuButton";

const BACK_ACTION = "back";

interface ScreenHeaderParts {
  back: IconButton;
  title: HTMLHeadingElement;
  subtitle: HTMLParagraphElement;
  menu: MenuButton;
}

export class ScreenHeader extends SbElement {
  static observedAttributes = ["title", "subtitle", "back"];
  static booleanAttributes = ["back"];

  #title = "";
  #subtitle = "";
  #back = false;
  #parts: ScreenHeaderParts | null = null;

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

  get subtitle(): string {
    return this.#subtitle;
  }

  set subtitle(value: string) {
    const next = value ?? "";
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

  /** The title actually rendered: the prop or the master sample. */
  get displayTitle(): string {
    return this.#title || t("components.screenHeader.title");
  }

  protected render(): void {
    this.classList.add("sb-screen-header");
    const parts = this.ensureParts();
    parts.back.button.hidden = !this.#back;
    parts.title.textContent = this.displayTitle;
    parts.subtitle.textContent = this.#subtitle;
    parts.subtitle.hidden = this.#subtitle === "";
  }

  private ensureParts(): ScreenHeaderParts {
    if (this.#parts) return this.#parts;

    const back = createIconButton(
      "sb-screen-header__back",
      "sb-screen-header__back-glyph",
      t("common.back"),
      t("components.screenHeader.backGlyph")
    );
    back.button.addEventListener("click", this.onBack);

    const titles = document.createElement("div");
    titles.className = "sb-screen-header__titles";
    const title = document.createElement("h1");
    title.className = "sb-screen-header__title";
    const subtitle = document.createElement("p");
    subtitle.className = "sb-screen-header__subtitle";
    titles.replaceChildren(title, subtitle);

    const menuSlot = document.createElement("div");
    menuSlot.className = "sb-screen-header__menu-slot";
    const menu = document.createElement("sb-menu-button") as MenuButton;
    menuSlot.replaceChildren(menu);

    this.replaceChildren(back.button, titles, menuSlot);
    this.#parts = { back, title, subtitle, menu };
    return this.#parts;
  }

  private readonly onBack = (): void => {
    this.emit("sb-action", { name: BACK_ACTION });
  };
}

if (!customElements.get("sb-screen-header")) {
  customElements.define("sb-screen-header", ScreenHeader);
}

// cmp / screen-header -> ScreenHeader (contract: docs/design-system/
// component-contract.json; laptop screen header, master 1152 x 64 that
// stretches to 100 % of its content area; title 24/600, subtitle 13/400;
// tokens color.bg.surface, color.border.subtle, color.text.primary,
// color.text.secondary; nests cmp / menu in the menu slot).
//
// Light DOM, class `.sb-screen-header` on the host. The slots sit in fixed
// order (style-guide §20, NFR-30): back chevron, title block, optional text
// action, menu slot. The slots are the master's anatomy regions and are filled
// from props — the consumer never projects light-DOM children, because
// render() owns the host's children:
//   - back   — `back` boolean attribute; a native <button type="button">
//              with the catalogue chevron, aria-label "Back"; emits one
//              bubbling `sb-action` `{ name: "back" }`. Absent → hidden.
//   - title  — `title` prop, falls back to the master sample; `subtitle`
//              prop; empty → its line is hidden (the contract notes the
//              subtitle is hidden on most frames, so it has no fallback).
//   - link   — `link-label` adds a second, quieter text action left of the
//              trailing action (L04 Summary's `Details ›`, UI-27): a native
//              <button type="button"> 13/600 in color.text.secondary that
//              emits `sb-action { name: linkName }` (default `link`). Empty →
//              the button is not attached at all (the slot column stays as
//              drawn when a screen has no link action).
//   - action — `action-label` gives the wide header's trailing text action
//              (L04 Summary's `Quit`) its word and turns it on; empty →
//              hidden (style-guide §19: "screen actions on the right").
//              `action-name` is the sb-action name it emits (default
//              `action`); the word is the glyph, as on ScreenHeaderPhone.
//   - menu   — the nested `cmp / menu` master (`<sb-menu-button>`); its own
//              `sb-action` `{ name: "menu" }` bubbles through the header.
//              `menu` is a boolean prop, default true (the master); `false`
//              does not attach the menu slot at all — no hidden focusable
//              button (ISSUE-249: the wide header carries no ⋯, the shell
//              passes `menu: false` by default; the phone overflow stays).
// See docs/style-guide.md §20: the header is the one overflow surface of a
// laptop screen, and the ride screen uses its own 56-high ride topbar instead.

import "./ScreenHeader.css";
import { t } from "../copy/strings";
import { SbElement, type BoolProps, type TextProps } from "../lib/element";
import { createIconButton, type IconButton } from "../lib/iconButton";
import { MenuButton } from "./MenuButton";

const BACK_ACTION = "back";
const DEFAULT_ACTION_NAME = "action";

interface ScreenHeaderParts {
  back: IconButton;
  title: HTMLHeadingElement;
  subtitle: HTMLParagraphElement;
  link: HTMLButtonElement;
  action: IconButton;
  menu: MenuButton;
  menuSlot: HTMLDivElement;
}

const DEFAULT_LINK_NAME = "link";

export class ScreenHeader extends SbElement {
  static readonly observedAttributes = [
    "title",
    "subtitle",
    "back",
    "link-label",
    "link-name",
    "action-label",
    "action-name",
    "menu"
  ];
  static readonly booleanAttributes = ["back"];

  static override readonly textProps: TextProps = {
    title: "",
    subtitle: "",
    /** The secondary text action's word (`Details ›`; "" leaves it unattached). */
    linkLabel: "",
    /** The sb-action name the link action emits. */
    linkName: { initial: DEFAULT_LINK_NAME, trimmed: true, blank: DEFAULT_LINK_NAME },
    /** The wide header text action's word ("" hides the action). */
    actionLabel: "",
    /** The sb-action name the header's text action emits. */
    actionName: { initial: DEFAULT_ACTION_NAME, trimmed: true, blank: DEFAULT_ACTION_NAME }
  };

  static override readonly boolProps: BoolProps = {
    back: false
  };

  declare actionLabel: string;
  declare actionName: string;
  declare back: boolean;
  declare linkLabel: string;
  declare linkName: string;
  declare subtitle: string;
  declare title: string;

  #menu = true;
  #parts: ScreenHeaderParts | null = null;

  /** The title actually rendered: the prop or the master sample. */
  get displayTitle(): string {
    return this.title || t("components.screenHeader.title");
  }

  /** Whether the nested `cmp / menu` (⋯) is drawn; default true (the master). */
  get menu(): boolean {
    return this.#menu;
  }

  set menu(value: boolean) {
    // The attribute form is `menu="false"` (or `menu="true"`); absence means
    // the master default, which is true.
    const next = !(value === false || (value as unknown) === "false");
    if (next === this.#menu) return;
    this.#menu = next;
    this.reflectString("menu", next ? "true" : "false");
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-screen-header");
    const parts = this.ensureParts();

    // ISSUE-249: a header without the overflow menu attaches neither the
    // slot nor a hidden button — the wide header draws no ⋯.
    if (this.#menu) {
      if (parts.menuSlot.parentElement !== this) this.appendChild(parts.menuSlot);
    } else {
      parts.menuSlot.remove();
    }

    parts.back.button.hidden = !this.back;
    parts.title.textContent = this.displayTitle;
    parts.subtitle.textContent = this.subtitle;
    parts.subtitle.hidden = this.subtitle === "";

    parts.action.button.hidden = this.actionLabel === "";
    parts.action.button.setAttribute("aria-label", this.actionLabel);
    parts.action.glyph.textContent = this.actionLabel;

    // The secondary text action is attached only while it has a word: a
    // header without one keeps the four-slot anatomy of the master.
    if (this.linkLabel === "") {
      parts.link.remove();
    } else {
      parts.link.textContent = this.linkLabel;
      parts.link.setAttribute("aria-label", this.linkLabel);
      if (parts.link.parentElement !== this) this.insertBefore(parts.link, parts.action.button);
    }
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

    const action = createIconButton(
      "sb-screen-header__action",
      "sb-screen-header__action-glyph",
      "",
      ""
    );
    action.button.addEventListener("click", this.onAction);

    const link = document.createElement("button");
    link.type = "button";
    link.className = "sb-screen-header__link";
    link.addEventListener("click", this.onLink);

    const menuSlot = document.createElement("div");
    menuSlot.className = "sb-screen-header__menu-slot";
    const menu = document.createElement("sb-menu-button") as MenuButton;
    menuSlot.replaceChildren(menu);

    this.replaceChildren(back.button, titles, action.button, menuSlot);
    this.#parts = { back, title, subtitle, link, action, menu, menuSlot };
    return this.#parts;
  }

  private readonly onBack = (): void => {
    this.emit("sb-action", { name: BACK_ACTION });
  };

  private readonly onLink = (): void => {
    this.emit("sb-action", { name: this.linkName });
  };

  private readonly onAction = (): void => {
    this.emit("sb-action", { name: this.actionName });
  };
}

if (!customElements.get("sb-screen-header")) {
  customElements.define("sb-screen-header", ScreenHeader);
}

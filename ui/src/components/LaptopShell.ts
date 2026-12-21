// cmp / laptop-shell -> LaptopShell (contract: docs/design-system/
// component-contract.json; laptop shell master 1440 x 900 that nests
// cmp / nav-rail and cmp / screen-header; tokens color.accent.brand,
// color.bg.subtle, color.bg.surface, color.border.subtle,
// color.status.success, color.text.primary, color.text.secondary).
//
// Light DOM, class `.sb-laptop-shell` on the host. Regions in fixed order
// (NFR-30): the nested contract NavRail on the left, then the main column
// with the nested contract ScreenHeader (title, subtitle, menu slot) above
// the content slot. render() owns the host's children and builds them once;
// the content slot (`contentSlot`) is the region the calling shell fills with
// the mounted screen — render() never clears it (the DialogForm bodySlot
// mechanism).
//
// Props (the master's overridable text in brackets):
//   title      [screen-header/title-block/title] default the master sample
//              `Cluster`.
//   subtitle   [screen-header/title-block/subtitle] optional, "" hides the
//              line (the master ships it hidden — no fallback copy).
//   activeNav  the active NavRail item id (default `history`, the master's
//              visible active-bar; the shell sets `workouts` on L01).
//   devices    rail-foot device rows (`{ label, tone }`), passed through to
//              the NavRail; null (the component default) leaves the rail's own
//              sample rows — the app always passes the real `devices_state()`
//              rows (`[]` when none is live) so no sample reaches a screen.
//   athlete    the athlete's own display name (operator request 2026-12-20),
//              passed through to the NavRail; "" (the default) shows no name
//              line and no divider.
//   linkLabel    optional secondary wide header text action (L04 Summary's
//                `Details ›`, UI-27), passed through to the ScreenHeader; ""
//                leaves the slot unattached.
//   linkName     the sb-action name the link action emits.
//   actionLabel  optional wide header text action (L04 Summary's `Quit`),
//                passed through to the ScreenHeader; "" hides it.
//   actionName   the sb-action name the header action emits.
//   menu         whether the ScreenHeader draws the nested `cmp / menu` (⋯);
//                default false — the wide chrome carries no ⋯ (ISSUE-249:
//                the phone overflow stays, the wide header's three-dot menu
//                had no target on any route). A future route with a real
//                overflow turns it on.
//   footerLabel  the wide footer's one primary action's label (ISSUE-249);
//                "" (the default) hides the footer, so only the screens that
//                have a primary (Devices `Add device`, Pair `Scan again` /
//                `Stop scan`) draw the action bar at the bottom edge of the
//                content column (laptop-screens.md "Bottom rule": content
//                footers 40 high, ending 48 px above the window bottom).
//   footerAction the sb-action name the footer primary emits (default
//                `footer`).
//   footerDisabled disables the footer primary (e.g. Pair while a scan is
//                cancelling or pairing is in flight).
//
// The rail's 240 → 64 px icon collapse between 1200 and 1440 (responsive.md
// §3 R4) is decided by the `(min-width: 1440px)` media query and lands on the
// NavRail as its `collapsed` class — never as a JS width read.
//
// The 1440 x 900 board is the reference canvas, not a fixed page size: the
// shell fills the window (fluid width, NFR-63). No width media query lives in
// this stylesheet; the breakpoints live only in theme/base.css.

import "./LaptopShell.css";
import "../lib/wideActionBar.css";
import "./ButtonPrimary";
import "./NavRail";
import "./ScreenHeader";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";
import { ButtonPrimary } from "./ButtonPrimary";
import { NavRail, type NavRailDeviceRow } from "./NavRail";
import { ScreenHeader } from "./ScreenHeader";

const EXPANDED_QUERY = "(min-width: 1440px)";
const DEFAULT_FOOTER_ACTION = "footer";

interface LaptopShellParts {
  readonly nav: NavRail;
  readonly main: HTMLElement;
  readonly header: ScreenHeader;
  readonly content: HTMLElement;
  readonly footer: HTMLDivElement;
  readonly footerPrimary: ButtonPrimary;
}

export class LaptopShell extends SbElement {
  static observedAttributes = [
    "title",
    "subtitle",
    "active-nav",
    "athlete",
    "back",
    "link-label",
    "link-name",
    "action-label",
    "action-name",
    "menu",
    "footer-label",
    "footer-action",
    "footer-disabled",
    "bleed"
  ];
  static override booleanAttributes = ["back", "menu", "footer-disabled", "bleed"];

  #title = t("components.laptopShell.title");
  #subtitle = "";
  #activeNav = "history";
  #athlete = "";
  #devices: NavRailDeviceRow[] | null = null;
  #back = false;
  #linkLabel = "";
  #linkName = "";
  #actionLabel = "";
  #actionName = "";
  #menu = false;
  #footerLabel = "";
  #footerAction = "";
  #footerDisabled = false;
  #bleed = false;
  #expanded = true;
  #parts: LaptopShellParts | null = null;

  override connectedCallback(): void {
    super.connectedCallback();
    this.#syncExpanded();
    window.addEventListener("resize", this.onResize);
  }

  disconnectedCallback(): void {
    window.removeEventListener("resize", this.onResize);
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

  get activeNav(): string {
    return this.#activeNav;
  }

  set activeNav(value: string) {
    const next = value ?? "";
    if (next === this.#activeNav) return;
    this.#activeNav = next;
    this.reflectString("active-nav", next);
    this.requestRender();
  }

  get athlete(): string {
    return this.#athlete;
  }

  set athlete(value: string) {
    const next = value ?? "";
    if (next === this.#athlete) return;
    this.#athlete = next;
    this.reflectString("athlete", next);
    this.requestRender();
  }

  /** True when the wide ScreenHeader shows the back chevron. */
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

  /** Optional secondary wide header text action (L04 `Details ›`); "" none. */
  get linkLabel(): string {
    return this.#linkLabel;
  }

  set linkLabel(value: string) {
    const next = value ?? "";
    if (next === this.#linkLabel) return;
    this.#linkLabel = next;
    this.reflectString("link-label", next);
    this.requestRender();
  }

  /** The sb-action name the wide header link action emits. */
  get linkName(): string {
    return this.#linkName;
  }

  set linkName(value: string) {
    const next = value ?? "";
    if (next === this.#linkName) return;
    this.#linkName = next;
    this.reflectString("link-name", next);
    this.requestRender();
  }

  /** Optional wide header text action (L04 Summary's `Quit`); "" hides it. */
  get actionLabel(): string {
    return this.#actionLabel;
  }

  set actionLabel(value: string) {
    const next = value ?? "";
    if (next === this.#actionLabel) return;
    this.#actionLabel = next;
    this.reflectString("action-label", next);
    this.requestRender();
  }

  /** The sb-action name the wide header action emits. */
  get actionName(): string {
    return this.#actionName;
  }

  set actionName(value: string) {
    const next = value ?? "";
    if (next === this.#actionName) return;
    this.#actionName = next;
    this.reflectString("action-name", next);
    this.requestRender();
  }

  /** Whether the wide header draws the `⋯` menu; default false (ISSUE-249). */
  get menu(): boolean {
    return this.#menu;
  }

  set menu(value: boolean) {
    const next = Boolean(value);
    if (next === this.#menu) return;
    this.#menu = next;
    this.reflectBoolean("menu", next);
    this.requestRender();
  }

  /** The wide footer primary's label; "" hides the footer (ISSUE-249). */
  get footerLabel(): string {
    return this.#footerLabel;
  }

  set footerLabel(value: string) {
    const next = value ?? "";
    if (next === this.#footerLabel) return;
    this.#footerLabel = next;
    this.reflectString("footer-label", next);
    this.requestRender();
  }

  /** The sb-action name the wide footer primary emits. */
  get footerAction(): string {
    return this.#footerAction;
  }

  set footerAction(value: string) {
    const next = value ?? "";
    if (next === this.#footerAction) return;
    this.#footerAction = next;
    this.reflectString("footer-action", next);
    this.requestRender();
  }

  /** True while the wide footer primary is disabled. */
  get footerDisabled(): boolean {
    return this.#footerDisabled;
  }

  set footerDisabled(value: boolean) {
    const next = Boolean(value);
    if (next === this.#footerDisabled) return;
    this.#footerDisabled = next;
    this.reflectBoolean("footer-disabled", next);
    this.requestRender();
  }

  /**
   * True while the content slot drops its 24 px inline inset so a full-width
   * route (Ride start / Free-ride start, ISSUE-257) runs edge to edge from the
   * rail to the window edge — one owner for the inset, never a negative
   * margin in a screen stylesheet.
   */
  get bleed(): boolean {
    return this.#bleed;
  }

  set bleed(value: boolean) {
    const next = Boolean(value);
    if (next === this.#bleed) return;
    this.#bleed = next;
    this.reflectBoolean("bleed", next);
    this.requestRender();
  }

  /** Pass-through for the rail-foot device rows (null leaves the rail's samples). */
  get devices(): readonly NavRailDeviceRow[] | null {
    return this.#devices;
  }
  set devices(value: readonly NavRailDeviceRow[] | null) {
    const next =
      value === null
        ? null
        : value.map((row) => ({ label: String(row.label), tone: row.tone }));
    const current = this.#devices;
    if (next === current) return;
    if (
      next !== null &&
      current !== null &&
      next.length === current.length &&
      next.every(
        (row, index) => row.label === current[index]?.label && row.tone === current[index]?.tone
      )
    ) {
      return;
    }
    this.#devices = next;
    this.requestRender();
  }

  /** True while the rail shows its 240 px labels (viewport ≥ 1440 px). */
  get expanded(): boolean {
    return this.#expanded;
  }

  /**
   * The content slot of the shell: the calling shell mounts the screen and
   * its footer here. Built once, never cleared by render().
   */
  get contentSlot(): HTMLElement {
    return this.ensureParts().content;
  }

  protected render(): void {
    this.classList.add("sb-laptop-shell");
    const parts = this.ensureParts();
    parts.header.applyProps({
      title: this.#title,
      subtitle: this.#subtitle,
      back: this.#back,
      linkLabel: this.#linkLabel,
      linkName: this.#linkName || undefined,
      actionLabel: this.#actionLabel,
      actionName: this.#actionName,
      menu: this.#menu
    });
    // The wide footer action bar (ISSUE-249): hidden while no label is set,
    // one contract primary at the right edge of the 1152 column.
    const showFooter = this.#footerLabel !== "";
    parts.footer.hidden = !showFooter;
    if (showFooter) {
      parts.footerPrimary.applyProps({
        label: this.#footerLabel,
        action: this.#footerAction || DEFAULT_FOOTER_ACTION,
        disabled: this.#footerDisabled
      });
    }
    parts.nav.applyProps({
      active: this.#activeNav,
      collapsed: !this.#expanded,
      athlete: this.#athlete
    });
    if (this.#devices !== null) parts.nav.devices = this.#devices;
    // ISSUE-257: the full-width routes drop the content inset through the
    // shell (data-bleed -> padding-inline: 0), never a negative margin.
    if (this.#bleed) parts.content.setAttribute("data-bleed", "true");
    else parts.content.removeAttribute("data-bleed");
  }

  private ensureParts(): LaptopShellParts {
    if (this.#parts !== null) return this.#parts;

    const nav = document.createElement("sb-nav-rail") as NavRail;
    nav.classList.add("sb-laptop-shell__nav");

    const main = document.createElement("div");
    main.className = "sb-laptop-shell__main";

    const header = document.createElement("sb-screen-header") as ScreenHeader;
    header.classList.add("sb-laptop-shell__header");

    const content = document.createElement("div");
    content.className = "sb-laptop-shell__content";

    const footer = document.createElement("div");
    footer.className = "sb-laptop-shell__footer sb-wide-action-bar";
    footer.hidden = true;
    const footerPrimary = document.createElement("sb-button-primary") as ButtonPrimary;
    footerPrimary.classList.add("sb-laptop-shell__footer-primary");
    footer.append(footerPrimary);

    main.append(header, content, footer);
    this.replaceChildren(nav, main);
    this.#parts = { nav, main, header, content, footer, footerPrimary };
    return this.#parts;
  }

  /** Read the media query (never a layout width) and re-render on a change. */
  #syncExpanded(): void {
    const next = window.matchMedia(EXPANDED_QUERY).matches;
    if (next === this.#expanded) return;
    this.#expanded = next;
    this.requestRender();
  }

  private readonly onResize = (): void => {
    this.#syncExpanded();
  };
}

if (!customElements.get("sb-laptop-shell")) {
  customElements.define("sb-laptop-shell", LaptopShell);
}

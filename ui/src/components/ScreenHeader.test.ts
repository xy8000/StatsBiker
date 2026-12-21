// cmp / screen-header DOM tests (UI-04): the three slots in fixed order
// (back, title block, menu slot), props and attribute reflection, `sb-action`
// from the back slot and from the nested cmp / menu, keyboard reachability of
// the native slot controls, and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { screenHeaderFixture } from "../../tests/fixtures/screen-header";
import { t } from "../copy/strings";
import { MenuButton } from "./MenuButton";
import { ScreenHeader } from "./ScreenHeader";

const css = stripComments(readCss("src/components/ScreenHeader.css"));
const iconCss = stripComments(readCss("src/lib/iconButton.css"));
const allCss = `${css}\n${iconCss}`;

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): ScreenHeader {
  const el = document.createElement("sb-screen-header") as ScreenHeader;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

function listen(el: Element): {
  events: Array<{ detail: ActionDetail; bubbles: boolean; target: EventTarget | null }>;
} {
  const events: Array<{
    detail: ActionDetail;
    bubbles: boolean;
    target: EventTarget | null;
  }> = [];
  el.addEventListener("sb-action", (event) => {
    const custom = event as CustomEvent<ActionDetail>;
    events.push({ detail: custom.detail, bubbles: custom.bubbles, target: custom.target });
  });
  return { events };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ScreenHeader slots", () => {
  it("renders the master's slots in the fixed order back, title block, action, menu", async () => {
    const el = create(screenHeaderFixture);
    await flush();

    expect(el.classList.contains("sb-screen-header")).toBe(true);
    const classes = [...el.children].map((child) => child.className);
    expect(classes).toEqual([
      "sb-icon-button sb-screen-header__back",
      "sb-screen-header__titles",
      "sb-icon-button sb-screen-header__action",
      "sb-screen-header__menu-slot"
    ]);
  });

  it("renders title and subtitle from props and hides an empty subtitle", async () => {
    const el = create(screenHeaderFixture);
    await flush();

    const title = el.querySelector(".sb-screen-header__title");
    const subtitle = el.querySelector<HTMLParagraphElement>(".sb-screen-header__subtitle");
    expect(title?.tagName).toBe("H1");
    expect(title?.textContent).toBe(screenHeaderFixture.title);
    expect(subtitle?.textContent).toBe(screenHeaderFixture.subtitle);
    expect(subtitle?.hidden).toBe(false);

    el.subtitle = "";
    await flush();
    expect(subtitle?.textContent).toBe("");
    expect(subtitle?.hidden).toBe(true);
  });

  it("falls back to the catalogue's master title sample", async () => {
    const el = create();
    await flush();
    expect(el.title).toBe("");
    expect(el.querySelector(".sb-screen-header__title")?.textContent).toBe(
      t("components.screenHeader.title")
    );
    expect(el.querySelector(".sb-screen-header__title")?.textContent).toBe("Title");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ title: "Workouts", subtitle: "Library", back: true });
    await flush();
    expect(el.getAttribute("title")).toBe("Workouts");
    expect(el.getAttribute("subtitle")).toBe("Library");
    expect(el.hasAttribute("back")).toBe(true);

    el.setAttribute("title", "From markup");
    el.setAttribute("subtitle", "Second line");
    await flush();
    expect(el.title).toBe("From markup");
    expect(el.subtitle).toBe("Second line");
    expect(el.querySelector(".sb-screen-header__title")?.textContent).toBe("From markup");
  });

  it("nests the contract's cmp / menu master in the menu slot", async () => {
    const el = create();
    await flush();

    const menu = el.querySelector(".sb-screen-header__menu-slot sb-menu-button") as MenuButton | null;
    expect(menu).not.toBeNull();
    expect(menu?.getAttribute("role")).toBe("button");
    expect(menu?.getAttribute("tabindex")).toBe("0");
    expect(menu?.getAttribute("aria-label")).toBe(t("components.menuButton.label"));
    expect(menu?.querySelectorAll(".sb-menu-button__dot")).toHaveLength(3);
  });
});

describe("ScreenHeader back slot", () => {
  it("keeps the back control hidden until the back prop is set", async () => {
    const el = create();
    await flush();
    const back = el.querySelector<HTMLButtonElement>(".sb-screen-header__back");
    expect(back?.hidden).toBe(true);
    expect(el.back).toBe(false);

    el.back = true;
    await flush();
    expect(back?.hidden).toBe(false);
    expect(el.hasAttribute("back")).toBe(true);

    el.back = false;
    await flush();
    expect(back?.hidden).toBe(true);
    expect(el.hasAttribute("back")).toBe(false);
  });

  it("is a keyboard-reachable native button with the catalogue back label", async () => {
    const el = create(screenHeaderFixture);
    await flush();
    const back = el.querySelector<HTMLButtonElement>(".sb-screen-header__back");
    expect(back?.tagName).toBe("BUTTON");
    expect(back?.getAttribute("type")).toBe("button");
    expect(back?.getAttribute("aria-label")).toBe(t("common.back"));
    expect(back?.getAttribute("aria-label")).toBe("Back");
    expect(back?.querySelector(".sb-screen-header__back-glyph")?.getAttribute("aria-hidden")).toBe(
      "true"
    );

    back?.focus();
    expect(document.activeElement).toBe(back);
  });

  it("emits one bubbling sb-action back from the header", async () => {
    const el = create(screenHeaderFixture);
    await flush();
    const { events } = listen(el.parentElement ?? el);

    el.querySelector<HTMLButtonElement>(".sb-screen-header__back")?.click();

    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: "back" });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });
});

describe("ScreenHeader menu slot", () => {
  it("bubbles the nested menu's sb-action up through the header", async () => {
    const el = create();
    await flush();
    const { events } = listen(el.parentElement ?? el);

    const menu = el.querySelector<MenuButton>(".sb-screen-header__menu-slot sb-menu-button");
    menu?.click();

    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: "menu" });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(menu);
  });

  it("defaults to the master menu and drops the whole slot when menu is false (ISSUE-249)", async () => {
    const el = create();
    await flush();
    expect(el.menu).toBe(true);
    expect(el.querySelector(".sb-screen-header__menu-slot")).not.toBeNull();

    el.menu = false;
    await flush();
    expect(el.menu).toBe(false);
    expect(el.getAttribute("menu")).toBe("false");
    // No hidden focusable button either: the slot is detached.
    expect(el.querySelector("sb-menu-button")).toBeNull();
    expect(el.querySelector(".sb-screen-header__menu-slot")).toBeNull();
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-icon-button sb-screen-header__back",
      "sb-screen-header__titles",
      "sb-icon-button sb-screen-header__action"
    ]);

    // Turning it back on re-attaches the slot at the end of the fixed order.
    el.menu = true;
    await flush();
    expect(el.getAttribute("menu")).toBe("true");
    expect(el.querySelector(".sb-screen-header__menu-slot sb-menu-button")).not.toBeNull();
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-icon-button sb-screen-header__back",
      "sb-screen-header__titles",
      "sb-icon-button sb-screen-header__action",
      "sb-screen-header__menu-slot"
    ]);
  });

  it("reads the menu attribute form (menu=\"false\") without losing the default", async () => {
    const el = document.createElement("sb-screen-header") as ScreenHeader;
    el.setAttribute("menu", "false");
    document.body.appendChild(el);
    await flush();
    expect(el.menu).toBe(false);
    expect(el.querySelector("sb-menu-button")).toBeNull();

    const plain = document.createElement("sb-screen-header") as ScreenHeader;
    plain.setAttribute("menu", "true");
    document.body.appendChild(plain);
    await flush();
    expect(plain.menu).toBe(true);
    expect(plain.querySelector("sb-menu-button")).not.toBeNull();
  });
});

describe("ScreenHeader link slot (UI-27)", () => {
  it("leaves no link button attached until link-label is set, then slots it before the action", async () => {
    const el = create({ actionLabel: "Quit", actionName: "quit" });
    await flush();
    expect(el.querySelector(".sb-screen-header__link")).toBeNull();

    el.linkLabel = "Details ›";
    el.linkName = "details";
    await flush();
    const link = el.querySelector<HTMLButtonElement>(".sb-screen-header__link");
    expect(link?.tagName).toBe("BUTTON");
    expect(link?.getAttribute("type")).toBe("button");
    expect(link?.textContent).toBe("Details ›");
    expect(link?.getAttribute("aria-label")).toBe("Details ›");
    const classes = [...el.children].map((child) => child.className);
    expect(classes).toEqual([
      "sb-icon-button sb-screen-header__back",
      "sb-screen-header__titles",
      "sb-screen-header__link",
      "sb-icon-button sb-screen-header__action",
      "sb-screen-header__menu-slot"
    ]);

    el.linkLabel = "";
    await flush();
    expect(el.querySelector(".sb-screen-header__link")).toBeNull();

    // An absent label attribute clears the slot like the empty word.
    el.setAttribute("link-label", "Details ›");
    await flush();
    expect(el.querySelector(".sb-screen-header__link")).not.toBeNull();
    el.linkLabel = null as unknown as string;
    await flush();
    expect(el.linkLabel).toBe("");
    expect(el.querySelector(".sb-screen-header__link")).toBeNull();
  });

  it("emits one bubbling sb-action named by link-name from the link slot", async () => {
    const el = create({ linkLabel: "Details ›", linkName: "details" });
    await flush();
    const { events } = listen(el.parentElement ?? el);

    el.querySelector<HTMLButtonElement>(".sb-screen-header__link")?.click();

    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: "details" });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });

  it("defaults the link action name to `link` and reflects the attributes", async () => {
    const el = create({ linkLabel: "Details ›" });
    await flush();
    expect(el.linkName).toBe("link");
    expect(el.getAttribute("link-label")).toBe("Details ›");
    el.setAttribute("link-name", "");
    await flush();
    expect(el.linkName).toBe("link");
  });
});

describe("ScreenHeader action slot (UI-21)", () => {
  it("keeps the wide header action hidden until action-label is set", async () => {
    const el = create(screenHeaderFixture);
    await flush();
    const action = el.querySelector<HTMLButtonElement>(".sb-screen-header__action");
    expect(action?.hidden).toBe(true);
    expect(action?.tagName).toBe("BUTTON");
    expect(action?.getAttribute("type")).toBe("button");
    expect(el.actionLabel).toBe("");

    el.actionLabel = "Quit";
    await flush();
    expect(action?.hidden).toBe(false);
    expect(action?.getAttribute("aria-label")).toBe("Quit");
    expect(action?.querySelector(".sb-screen-header__action-glyph")?.textContent).toBe("Quit");

    el.actionLabel = "";
    await flush();
    expect(action?.hidden).toBe(true);
    expect(action?.querySelector(".sb-screen-header__action-glyph")?.textContent).toBe("");
  });

  it("reflects the action props into attributes and back into props", async () => {
    const el = create({ actionLabel: "Quit", actionName: "quit" });
    await flush();
    expect(el.getAttribute("action-label")).toBe("Quit");
    expect(el.getAttribute("action-name")).toBe("quit");
    expect(el.actionName).toBe("quit");

    el.setAttribute("action-label", "Details");
    el.setAttribute("action-name", "details");
    await flush();
    expect(el.actionLabel).toBe("Details");
    expect(el.actionName).toBe("details");
    expect(el.querySelector(".sb-screen-header__action-glyph")?.textContent).toBe("Details");

    // An emptied action name falls back to the catalogue default.
    el.actionName = "";
    await flush();
    expect(el.actionName).toBe("action");
  });

  it("emits one bubbling sb-action named by the action prop from the action slot", async () => {
    const el = create({ actionLabel: "Quit", actionName: "quit" });
    await flush();
    const { events } = listen(el.parentElement ?? el);

    el.querySelector<HTMLButtonElement>(".sb-screen-header__action")?.click();

    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: "quit" });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });

  it("sizes the action from the NFR-63 density tokens without a size literal", () => {
    expect(css).toMatch(
      /\.sb-screen-header__action\s*\{[^}]*min-inline-size:\s*var\(--density-target-min\)/
    );
    expect(css).toMatch(
      /\.sb-screen-header__action-glyph\s*\{[^}]*font-size:\s*var\(--type-body-small\)/
    );
  });
});

describe("ScreenHeader stylesheet", () => {
  it("resolves only tokens (no colour literal, size or duration)", () => {
    expect(colourLiterals(allCss)).toEqual([]);
    const withoutBorders = allCss.replace(/border(?:-[a-z]+)*:\s*[^;]*;/g, "");
    expect(withoutBorders).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("uses the contract's surface, border and text tokens", () => {
    for (const token of [
      "--color-bg-surface",
      "--color-border-subtle",
      "--color-text-primary",
      "--color-text-secondary"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
    for (const token of [
      "--type-title-screen",
      "--type-body-small",
      "--type-body-small-line-height",
      "--space-8",
      "--space-4",
      "--space-5"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
  });

  it("sizes the slot controls from the NFR-63 density tokens", () => {
    for (const token of [
      "--density-target-min",
      "--radius-md",
      "--type-title-section",
      "--color-text-secondary"
    ]) {
      expect(iconCss).toContain(`var(${token})`);
    }
  });

  it("honours the hidden attribute for the collapsed slots", () => {
    expect(css).toContain(".sb-screen-header [hidden]");
    expect(css).toContain("display: none;");
  });

  it("references only names of the code token set", () => {
    expect(unresolvedVars(allCss)).toEqual([]);
  });
});

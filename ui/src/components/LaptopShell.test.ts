// cmp / laptop-shell DOM tests (UI-18): the shell nests the contract NavRail
// and the contract ScreenHeader in fixed order, the header title/subtitle
// props (sample title Cluster, subtitle hidden until set), the nav pass-through
// (active item, devices), the content slot that survives re-renders,
// the 1440 px media-query collapse of the rail to its icon class and the
// stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { laptopShellFixture } from "../../tests/fixtures/laptop-shell";
import { t } from "../copy/strings";
import { LaptopShell } from "./LaptopShell";
import { NavRail } from "./NavRail";
import { ScreenHeader } from "./ScreenHeader";

const css = stripComments(readCss("src/components/LaptopShell.css"));

const flush = async (turns = 6): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function setViewportWidth(width: number): void {
  (window as unknown as { innerWidth: number }).innerWidth = width;
}

function resize(width: number): void {
  setViewportWidth(width);
  window.dispatchEvent(new Event("resize"));
}

function create(props: Record<string, unknown> = {}): LaptopShell {
  const el = document.createElement("sb-laptop-shell") as LaptopShell;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
  setViewportWidth(1024);
});

describe("LaptopShell structure", () => {
  it("nests the contract NavRail and ScreenHeader around the content slot", async () => {
    resize(1440);
    const el = create(laptopShellFixture);
    await flush();

    expect(el.classList.contains("sb-laptop-shell")).toBe(true);
    expect(el.children.length).toBe(2);
    const nav = el.querySelector("sb-nav-rail") as NavRail | null;
    expect(nav).not.toBeNull();
    expect(nav?.classList.contains("sb-laptop-shell__nav")).toBe(true);
    expect(nav?.querySelectorAll(".sb-nav-rail__button")).toHaveLength(5);

    const main = el.querySelector(".sb-laptop-shell__main");
    expect(main?.children.length).toBe(2);
    expect(main?.children[0]?.tagName.toLowerCase()).toBe("sb-screen-header");
    expect(main?.children[1]?.classList.contains("sb-laptop-shell__content")).toBe(true);
    const header = el.querySelector("sb-screen-header") as ScreenHeader | null;
    expect(header).not.toBeNull();
    expect(header?.querySelector("h1")?.textContent).toBe("Workouts");
    expect(header?.querySelector(".sb-screen-header__subtitle")?.textContent).toBe(
      "5 sessions · 30 to 120 min"
    );
    expect(header?.querySelector("sb-menu-button")).not.toBeNull();
    expect(el.contentSlot.classList.contains("sb-laptop-shell__content")).toBe(true);
  });

  it("falls back to the master's title sample and hides the empty subtitle", async () => {
    resize(1440);
    const el = create();
    await flush();

    expect(el.querySelector("sb-screen-header h1")?.textContent).toBe("Cluster");
    expect(el.textContent).toContain(t("components.laptopShell.title"));
    expect(el.querySelector<HTMLElement>(".sb-screen-header__subtitle")?.hidden).toBe(true);
  });

  it("passes the active nav item and device rows to the rail", async () => {
    resize(1440);
    const el = create(laptopShellFixture);
    await flush();

    const nav = el.querySelector("sb-nav-rail") as NavRail;
    expect(nav.active).toBe("workouts");
    expect(
      nav.querySelector(".sb-nav-rail__button[data-item='workouts']")?.getAttribute("data-active")
    ).toBe("true");

    el.devices = [{ label: "Trainer · Tacx · Ready", tone: "success" }];
    await flush();
    expect([...nav.querySelectorAll(".sb-nav-rail__device-label")].map((row) => row.textContent)).toEqual([
      "Trainer · Tacx · Ready"
    ]);
    expect(
      [...nav.querySelectorAll(".sb-nav-rail__device")].map((row) =>
        row.getAttribute("data-tone")
      )
    ).toEqual(["success"]);
    // No athlete name set: the rail foot has no name line.
    expect(nav.querySelector(".sb-nav-rail__athlete")).toBeNull();

    // The athlete prop passes through to the rail and shows the name line.
    el.athlete = "Ada Lovelace";
    await flush();
    expect(el.athlete).toBe("Ada Lovelace");
    expect(el.getAttribute("athlete")).toBe("Ada Lovelace");
    expect(nav.querySelector(".sb-nav-rail__athlete")?.textContent).toBe("Ada Lovelace");
  });

  it("keeps the content slot across re-renders and reflects props into attributes", async () => {
    resize(1440);
    const el = create(laptopShellFixture);
    await flush();
    const body = document.createElement("div");
    body.textContent = "mounted screen";
    el.contentSlot.append(body);

    el.title = "Library";
    el.subtitle = "Second line";
    await flush();

    expect(el.contentSlot.contains(body)).toBe(true);
    expect(el.getAttribute("title")).toBe("Library");
    expect(el.getAttribute("subtitle")).toBe("Second line");
    expect(el.querySelector("sb-screen-header h1")?.textContent).toBe("Library");
    expect(el.querySelector(".sb-screen-header__subtitle")?.textContent).toBe("Second line");
  });

  it("shows and hides the wide header back control from the back prop", async () => {
    resize(1440);
    const el = create();
    await flush();
    const header = el.querySelector("sb-screen-header") as ScreenHeader;
    const back = () => el.querySelector<HTMLButtonElement>(".sb-screen-header__back");
    expect(back()?.hidden).toBe(true);

    el.back = true;
    await flush();
    expect(el.getAttribute("back")).toBe("");
    expect(back()?.hidden).toBe(false);
    expect(header.back).toBe(true);

    el.back = false;
    await flush();
    expect(el.hasAttribute("back")).toBe(false);
    expect(back()?.hidden).toBe(true);

    // The back chevron emits the route table's `back` action through the shell.
    const events: unknown[] = [];
    el.addEventListener("sb-action", (event) => events.push((event as CustomEvent).detail));
    el.back = true;
    await flush();
    back()?.click();
    expect(events).toEqual([{ name: "back" }]);
  });

  it("passes the wide header action through to the ScreenHeader and bubbles its action (UI-21)", async () => {
    resize(1440);
    const el = create();
    await flush();
    const header = el.querySelector("sb-screen-header") as ScreenHeader;
    const action = () => el.querySelector<HTMLButtonElement>(".sb-screen-header__action");
    expect(action()?.hidden).toBe(true);

    el.actionLabel = "Quit";
    el.actionName = "quit";
    await flush();
    expect(el.getAttribute("action-label")).toBe("Quit");
    expect(el.getAttribute("action-name")).toBe("quit");
    expect(header.actionLabel).toBe("Quit");
    expect(header.actionName).toBe("quit");
    expect(action()?.hidden).toBe(false);
    expect(action()?.getAttribute("aria-label")).toBe("Quit");

    const events: unknown[] = [];
    el.addEventListener("sb-action", (event) => events.push((event as CustomEvent).detail));
    action()?.click();
    expect(events).toEqual([{ name: "quit" }]);

    // Clearing the label hides the action again (a route change resets it).
    el.actionLabel = "";
    await flush();
    expect(action()?.hidden).toBe(true);
  });

  it("reads every prop back, treats equal device lists as no-ops and clears nullish words", async () => {
    resize(1440);
    const el = create(laptopShellFixture);
    await flush();

    el.activeNav = "history";
    expect(el.activeNav).toBe("history");
    el.linkLabel = "Details ›";
    el.linkName = "details";
    expect(el.linkLabel).toBe("Details ›");
    expect(el.linkName).toBe("details");
    el.actionLabel = "Quit";
    el.actionName = "quit";
    expect(el.actionLabel).toBe("Quit");
    expect(el.actionName).toBe("quit");
    await flush();

    el.devices = [{ label: "Trainer · Tacx · Ready", tone: "success" }];
    expect(el.devices).toEqual([{ label: "Trainer · Tacx · Ready", tone: "success" }]);
    await flush();
    // A fresh array with the same contents keeps the rail untouched.
    el.devices = [{ label: "Trainer · Tacx · Ready", tone: "success" }];
    await flush();
    expect([...el.querySelectorAll(".sb-nav-rail__device-label")].map((n) => n.textContent)).toEqual([
      "Trainer · Tacx · Ready"
    ]);
    // Same label with another tone replaces the row's tone.
    el.devices = [{ label: "Trainer · Tacx · Ready", tone: "warning" }];
    await flush();
    expect(
      [...el.querySelectorAll(".sb-nav-rail__device")].map((n) => n.getAttribute("data-tone"))
    ).toEqual(["warning"]);
    el.devices = null;
    expect(el.devices).toBeNull();
    // A second null is the identity no-op.
    el.devices = null;
    await flush();

    el.title = null as unknown as string;
    el.subtitle = null as unknown as string;
    el.activeNav = null as unknown as string;
    el.athlete = null as unknown as string;
    el.linkLabel = null as unknown as string;
    el.linkName = null as unknown as string;
    el.actionLabel = null as unknown as string;
    el.actionName = null as unknown as string;
    await flush();
    expect(el.title).toBe("");
    expect(el.subtitle).toBe("");
    expect(el.activeNav).toBe("");
    expect(el.athlete).toBe("");
    expect(el.querySelector(".sb-nav-rail__athlete")).toBeNull();
    expect(el.linkLabel).toBe("");
    expect(el.linkName).toBe("");
    expect(el.actionLabel).toBe("");
    expect(el.actionName).toBe("");
  });

  it("passes the wide header link action through to the ScreenHeader (UI-27)", async () => {
    resize(1440);
    const el = create();
    await flush();
    const header = el.querySelector("sb-screen-header") as ScreenHeader;
    expect(el.querySelector(".sb-screen-header__link")).toBeNull();

    el.linkLabel = "Details ›";
    el.linkName = "details";
    await flush();
    expect(el.getAttribute("link-label")).toBe("Details ›");
    expect(el.getAttribute("link-name")).toBe("details");
    expect(header.linkLabel).toBe("Details ›");
    expect(header.linkName).toBe("details");

    const events: unknown[] = [];
    el.addEventListener("sb-action", (event) => events.push((event as CustomEvent).detail));
    el.querySelector<HTMLButtonElement>(".sb-screen-header__link")?.click();
    expect(events).toEqual([{ name: "details" }]);

    el.linkLabel = "";
    await flush();
    expect(el.querySelector(".sb-screen-header__link")).toBeNull();
  });
});

describe("LaptopShell rail collapse", () => {
  it("collapses the rail to the icon class below 1440 px and expands it at 1440 px", async () => {
    resize(1440);
    const el = create();
    await flush();
    const nav = el.querySelector("sb-nav-rail") as NavRail;

    expect(el.expanded).toBe(true);
    expect(nav.collapsed).toBe(false);
    expect(nav.classList.contains("sb-nav-rail-collapsed")).toBe(false);

    resize(1200);
    await flush();
    expect(el.expanded).toBe(false);
    expect(nav.collapsed).toBe(true);
    expect(nav.classList.contains("sb-nav-rail-collapsed")).toBe(true);
    expect(nav.querySelector<HTMLElement>(".sb-nav-rail__label")?.hidden).toBe(true);

    resize(1440);
    await flush();
    expect(nav.collapsed).toBe(false);
    expect(nav.classList.contains("sb-nav-rail-collapsed")).toBe(false);
  });
});

describe("LaptopShell stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("lays out the rail and the main column and carries no width media query", () => {
    expect(css).toContain("display: flex");
    expect(css).toContain("var(--color-bg-canvas)");
    expect(css).toContain("var(--color-text-primary)");
    expect(css).toContain("padding-inline: var(--space-5)");
    expect(css).not.toContain("@media");
    expect(css).toContain(".sb-laptop-shell [hidden]");
  });

  it("is exactly the window height and scrolls inside the content column", () => {
    // Operator report 2026-12-20: a min-height alone let the shell grow with
    // its content and pushed the rail foot below the window edge.
    expect(css).toContain("block-size: 100dvh");
    expect(css).not.toContain("min-block-size: 100dvh");
    expect(css).toMatch(/\.sb-laptop-shell\s*\{[^}]*overflow:\s*hidden/);
    expect(css).toMatch(/\.sb-laptop-shell__main\s*\{[^}]*min-block-size:\s*0/);
    expect(css).toMatch(/\.sb-laptop-shell__header\s*\{[^}]*flex:\s*0 0 auto/);
    expect(css).toMatch(/\.sb-laptop-shell__content\s*\{[^}]*min-block-size:\s*0/);
    expect(css).toMatch(/\.sb-laptop-shell__content\s*\{[^}]*overflow-block:\s*auto/);
  });
});

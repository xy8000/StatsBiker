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
    expect(el.children).toHaveLength(2);
    const nav = el.querySelector("sb-nav-rail") as NavRail | null;
    expect(nav).not.toBeNull();
    expect(nav?.classList.contains("sb-laptop-shell__nav")).toBe(true);
    expect(nav?.querySelectorAll(".sb-nav-rail__button")).toHaveLength(5);

    const main = el.querySelector(".sb-laptop-shell__main");
    expect(main?.children.length).toBe(3);
    expect(main?.children[0]?.tagName.toLowerCase()).toBe("sb-screen-header");
    expect(main?.children[1]?.classList.contains("sb-laptop-shell__content")).toBe(true);
    expect(main?.children[2]?.classList.contains("sb-laptop-shell__footer")).toBe(true);
    const header = el.querySelector("sb-screen-header") as ScreenHeader | null;
    expect(header).not.toBeNull();
    expect(header?.querySelector("h1")?.textContent).toBe("Workouts");
    expect(header?.querySelector(".sb-screen-header__subtitle")?.textContent).toBe(
      "5 sessions · 30 to 120 min"
    );
    // ISSUE-249: the wide header carries no ⋯ by default.
    expect(header?.querySelector("sb-menu-button")).toBeNull();
    expect(header?.querySelector(".sb-screen-header__menu-slot")).toBeNull();
    expect(el.contentSlot.classList.contains("sb-laptop-shell__content")).toBe(true);
    // The footer is hidden while no footer label is set.
    expect(el.querySelector<HTMLElement>(".sb-laptop-shell__footer")?.hidden).toBe(true);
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
    // A busy device row carries its DEV-05 state key through to the rail and
    // draws the shared busy ring (device report F2); an equal write is a no-op.
    el.devices = [
      { label: "Trainer · Tacx · Connecting", tone: "warning", state: "connecting" }
    ];
    await flush();
    expect(el.devices).toEqual([
      { label: "Trainer · Tacx · Connecting", tone: "warning", state: "connecting" }
    ]);
    expect(el.querySelector(".sb-nav-rail__device .sb-spinner")).not.toBeNull();
    el.devices = [
      { label: "Trainer · Tacx · Connecting", tone: "warning", state: "connecting" }
    ];
    await flush();
    expect(el.querySelectorAll(".sb-nav-rail__device .sb-spinner")).toHaveLength(1);
    // Same label and tone, another state: the rows rebuild.
    el.devices = [{ label: "Trainer · Tacx · Connecting", tone: "warning", state: "ready" }];
    await flush();
    expect(el.querySelector(".sb-nav-rail__device .sb-spinner")).toBeNull();
    expect(el.querySelector(".sb-nav-rail__device-label")?.textContent).toBe(
      "Trainer · Tacx · Connecting"
    );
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

  it("shows the wide header menu only when the menu prop is set (ISSUE-249)", async () => {
    resize(1440);
    const el = create();
    await flush();
    const header = el.querySelector("sb-screen-header") as ScreenHeader;
    expect(el.menu).toBe(false);
    expect(header.menu).toBe(false);
    expect(el.querySelector("sb-menu-button")).toBeNull();

    el.menu = true;
    await flush();
    expect(el.menu).toBe(true);
    expect(el.hasAttribute("menu")).toBe(true);
    expect(header.menu).toBe(true);
    expect(el.querySelector("sb-screen-header .sb-screen-header__menu-slot sb-menu-button")).not.toBeNull();

    el.menu = false;
    await flush();
    expect(el.hasAttribute("menu")).toBe(false);
    expect(el.querySelector("sb-menu-button")).toBeNull();
  });

  it("draws the wide footer action bar from footer props and bubbles its action (ISSUE-249)", async () => {
    resize(1440);
    const el = create();
    await flush();
    const footer = el.querySelector<HTMLElement>(".sb-laptop-shell__footer");
    expect(footer?.hidden).toBe(true);
    expect(el.footerLabel).toBe("");
    expect(el.footerAction).toBe("");
    expect(el.footerDisabled).toBe(false);

    el.footerLabel = "Add device";
    el.footerAction = "addDevice";
    await flush();
    expect(el.getAttribute("footer-label")).toBe("Add device");
    expect(el.getAttribute("footer-action")).toBe("addDevice");
    expect(footer?.hidden).toBe(false);
    const primary = el.querySelector<HTMLElement>(".sb-laptop-shell__footer > sb-button-primary");
    expect(primary?.querySelector(".sb-button-primary__label")?.textContent).toBe("Add device");
    expect(primary?.hasAttribute("disabled")).toBe(false);

    const events: unknown[] = [];
    el.addEventListener("sb-action", (event) => events.push((event as CustomEvent).detail));
    primary?.click();
    expect(events).toEqual([{ name: "addDevice" }]);

    // Disabled state and the "" fallback action name.
    el.footerDisabled = true;
    await flush();
    expect(primary?.hasAttribute("disabled")).toBe(true);
    primary?.click();
    expect(events).toHaveLength(1);

    el.footerDisabled = false;
    el.footerAction = "";
    await flush();
    expect(primary?.hasAttribute("disabled")).toBe(false);
    primary?.click();
    expect(events).toHaveLength(2);
    expect(events[1]).toEqual({ name: "footer" });

    // Clearing the label hides the whole bar again.
    el.footerLabel = "";
    await flush();
    expect(footer?.hidden).toBe(true);

    // Nullish words clear the string props.
    el.footerLabel = "Scan again";
    el.footerAction = "scanAgain";
    await flush();
    el.footerLabel = null as unknown as string;
    el.footerAction = null as unknown as string;
    await flush();
    expect(el.footerLabel).toBe("");
    expect(el.footerAction).toBe("");
    expect(footer?.hidden).toBe(true);
  });

  it("draws leading footer actions before the one primary and keeps the hidden rule (issue 416)", async () => {
    resize(1440);
    const el = create();
    await flush();
    const footer = el.querySelector<HTMLElement>(".sb-laptop-shell__footer");
    const leading = el.querySelector<HTMLElement>(".sb-laptop-shell__footer-leading");
    expect(footer?.hidden).toBe(true);
    expect(leading?.hidden).toBe(true);
    expect(el.footerLeading).toEqual([]);

    // Leading actions alone show the footer without any primary.
    el.footerLeading = [
      { label: "Delete…", action: "summaryFooterDelete", variant: "danger", className: "sb-screen-summary__delete" },
      { label: "Export", action: "summaryFooterExport", variant: "secondary", className: "sb-screen-summary__export" }
    ];
    await flush();
    expect(footer?.hidden).toBe(false);
    expect(leading?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-laptop-shell__footer > sb-button-primary")?.hidden).toBe(true);
    const controls = [...(leading?.children ?? [])];
    expect(controls.map((node) => node.textContent?.trim())).toEqual(["Delete…", "Export"]);
    expect(controls[0]?.tagName).toBe("BUTTON");
    expect(controls[0]?.classList.contains("sb-wide-action-bar__footer-danger")).toBe(true);
    expect(controls[0]?.classList.contains("sb-screen-summary__delete")).toBe(true);
    expect(controls[1]?.tagName).toBe("SB-BUTTON-SECONDARY");
    expect(controls[1]?.classList.contains("sb-screen-summary__export")).toBe(true);

    // Each leading control emits its own sb-action from the footer.
    const events: unknown[] = [];
    el.addEventListener("sb-action", (event) => events.push((event as CustomEvent).detail));
    (controls[0] as HTMLElement).click();
    (controls[1] as HTMLElement).click();
    expect(events).toEqual([{ name: "summaryFooterDelete" }, { name: "summaryFooterExport" }]);

    // A primary label joins them at the right end, after the leading group.
    el.footerLabel = "Done";
    el.footerAction = "done";
    await flush();
    const primary = el.querySelector<HTMLElement>(".sb-laptop-shell__footer > sb-button-primary");
    expect(primary?.hidden).toBe(false);
    const order = [...(footer?.children ?? [])];
    expect(order.map((node) => node.className.split(" ")[0])).toEqual([
      "sb-laptop-shell__footer-leading",
      "sb-laptop-shell__footer-primary"
    ]);

    // Empty labels and malformed entries drop out; the same list is a no-op.
    el.footerLeading = [
      { label: "", action: "ignored" },
      null as unknown as { label: string; action: string }
    ];
    await flush();
    expect(el.footerLeading).toEqual([]);
    expect(leading?.hidden).toBe(true);
    expect(footer?.hidden).toBe(false);

    el.footerLabel = "";
    await flush();
    expect(footer?.hidden).toBe(true);

    // Without invalid entries the normaliser keeps plain secondary defaults.
    el.footerLeading = [{ label: "Batch", action: "batch", variant: "secondary" }];
    await flush();
    expect(el.footerLeading).toEqual([{ label: "Batch", action: "batch", variant: "secondary" }]);
    el.footerLeading = [{ label: "Batch", action: "batch", variant: "secondary" }];
    await flush();
    expect(footer?.hidden).toBe(false);
  });

  it("keeps the page gutter: the content slot carries the 24 px inset and there is no bleed switch (ISSUE-267)", async () => {
    resize(1440);
    const el = create(laptopShellFixture);
    await flush();
    const content = el.contentSlot;
    // ISSUE-267: the one gutter owner — no bleed prop, no data-bleed rule.
    expect(el.hasAttribute("bleed")).toBe(false);
    expect(content.getAttribute("data-bleed")).toBeNull();
    expect("bleed" in el).toBe(false);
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

  it("lays out the rail and the main column: the header is flush and the content carries the 24 px inset (ISSUE-262)", () => {
    expect(css).toContain("display: flex");
    expect(css).toContain("var(--color-bg-canvas)");
    expect(css).toContain("var(--color-text-primary)");
    // ISSUE-262: the inset lives on the content slot, never on the main
    // column (which also holds the flush header bar and the footer).
    expect(css).toMatch(/\.sb-laptop-shell__content\s*\{[^}]*padding-inline:\s*var\(--space-5\)/);
    expect(css).not.toMatch(/\.sb-laptop-shell__main\s*\{[^}]*padding/);
    expect(css).not.toContain("padding-block-start: var(--space-5)");
    expect(css).not.toContain("@media");
    expect(css).toContain(".sb-laptop-shell [hidden]");
    // ISSUE-267: no bleed variant — the content slot is the one gutter owner
    // for every wide route (data-bleed is gone with the prop).
    expect(css).not.toContain("data-bleed");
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

  it("draws the wide footer as the shared action bar (ISSUE-258): full column width at the window bottom edge", () => {
    expect(css).toContain(".sb-laptop-shell__footer {");
    expect(css).toMatch(/\.sb-laptop-shell__footer\s*\{[^}]*justify-content:\s*flex-end/);
    // ISSUE-258 / ISSUE-267: the 1152 cap, the auto centring and the 48 px
    // bottom gap are gone — the footer is the shared .sb-wide-action-bar box
    // (surface fill, 1 px border.subtle top rule, 12 / 24 padding on the page
    // gutter) pinned to the bottom edge.
    expect(css).not.toContain("max-inline-size: 1152px");
    expect(css).not.toMatch(/\.sb-laptop-shell__footer\s*\{[^}]*border-block-start/);
    expect(css).toMatch(/\.sb-laptop-shell__footer\s*\{[^}]*margin-block-start:\s*auto/);
    expect(css).toMatch(/\.sb-laptop-shell__footer\s*\{[^}]*margin-block-end:\s*0/);
    expect(css).not.toMatch(/\.sb-laptop-shell__footer\s*\{[^}]*padding/);
    expect(css).toMatch(
      /\.sb-laptop-shell__footer\s*>\s*sb-button-primary\s*\{[^}]*inline-size:\s*200px;[^}]*min-block-size:\s*var\(--density-target-min\)/
    );
    // The shared bar sheet carries the one box rule set and both bars mount it.
    const shared = stripComments(readCss("src/lib/wideActionBar.css"));
    expect(shared).toMatch(
      /\.sb-wide-action-bar\s*\{[^}]*padding:\s*var\(--space-3\) var\(--space-5\)/
    );
    expect(shared).toMatch(/\.sb-wide-action-bar\s*\{[^}]*background-color:\s*var\(--color-bg-surface\)/);
    expect(shared).toMatch(
      /\.sb-wide-action-bar\s*\{[^}]*border-block-start:\s*1px solid var\(--color-border-subtle\)/
    );
    expect(colourLiterals(shared)).toEqual([]);
    expect(unresolvedVars(shared)).toEqual([]);
    const shellTs = readCss("src/components/LaptopShell.ts");
    expect(shellTs).toContain('import "../lib/wideActionBar.css"');
    expect(shellTs).toContain("sb-laptop-shell__footer sb-wide-action-bar");
    const workoutTs = readCss("src/screens/Workout.ts");
    expect(workoutTs).toContain('import "../lib/wideActionBar.css"');
    expect(workoutTs).toContain("sb-screen-workout__wide-bar sb-wide-action-bar");
    // The ride's own wide-bar rule adds only layout — no second box rule set.
    const workoutCss = stripComments(readCss("src/screens/Workout.css"));
    const wideBar = /\.sb-screen-workout__wide-bar\s*\{([^}]*)\}/.exec(workoutCss);
    if (wideBar === null) throw new Error("no wide bar rule");
    expect(wideBar[1]).toContain("flex: 0 0 auto");
    expect(wideBar[1]).not.toMatch(/padding|background-color|border|gap/);
  });
});

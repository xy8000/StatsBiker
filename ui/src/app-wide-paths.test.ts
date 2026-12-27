// Wide (laptop) shell behaviour paths — the ROUTES, not the lines (operator
// card 2026-12-27: the Cluster / LaptopShell paths are only touched by smoke
// and e2e today while LaptopShell.ts, NavRail.ts, Settings.ts and Devices.ts
// sit at 100 % line coverage).
//
// The paths pinned here:
//   1. Ride (SIM → ERG) → Settings → Devices → Ride over the wide shell: the
//      ride starts full-bleed (L03 has no rail, navigation locked), the shell
//      routes appear with the matching header title, rail item and footer,
//      and the rail's Ride item returns to the SAME running ride — the ERG
//      switch survives the round trip and no second start command is sent.
//   2. The rail walk Settings ↔ Devices ↔ History: one LaptopShell element and
//      one content slot across the route changes, the footer primary only on
//      the screens that own a primary (Devices `Add device`, Pair `Scan
//      again`), never on Settings / History, and the rail foot keeps the live
//      `devices_state()` rows (never the master's samples).
//   3. The rail collapse contract: the 240 → 64 px icon rail is the
//      `.sb-nav-rail-collapsed` class decided by the `(min-width: 1440px)`
//      media query, with no layout-width read in the shell.
//
// Viewport width is set through window.innerWidth (happy-dom's matchMedia
// reads it) and a resize event, like app-wide.test.ts.

import { afterEach, describe, expect, it, vi } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../tests/css-contract";
import { RAIL_POLL_MS, SbAppShell } from "./app";
import { LaptopShell } from "./components/LaptopShell";
import { createFixtureTransport } from "./fixtures/transport";
import { setTransport } from "./ipc";

const flush = async (turns = 40): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function setViewportWidth(width: number): void {
  (window as unknown as { innerWidth: number }).innerWidth = width;
}

function createShell(attributes: Record<string, string> = {}): SbAppShell {
  const shell = document.createElement("sb-app-shell") as SbAppShell;
  for (const [name, value] of Object.entries(attributes)) shell.setAttribute(name, value);
  document.body.appendChild(shell);
  return shell;
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function nav(shell: SbAppShell, item: string): void {
  // The exact action every rail item emits (NavRail: `{ name: "nav", item }`).
  shell.dispatchEvent(
    new CustomEvent("sb-action", { detail: { name: "nav", item }, bubbles: true })
  );
}

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  setViewportWidth(1024);
  vi.useRealTimers();
});

describe("wide shell path: ride → settings → devices → ride", () => {
  it("keeps the running SIM→ERG ride across Settings and Devices and returns to it from the rail", async () => {
    vi.useFakeTimers();
    setViewportWidth(1440);
    const commands: string[] = [];
    const inner = createFixtureTransport("free");
    setTransport((command, args) => {
      commands.push(command);
      return inner(command, args);
    });
    // No `fixture` attribute: the shell keeps the transport installed above,
    // so the spy sees every command (boot would otherwise swap in its own).
    const shell = createShell({ route: "freeRideStart" });
    await flush();

    // The free-ride start step sits inside the LaptopShell with the Ride item
    // active; nothing is running yet.
    expect(shell.route).toBe("freeRideStart");
    expect(shell.querySelector("sb-laptop-shell sb-screen-free-ride-start")).not.toBeNull();
    expect(
      shell.querySelector(".sb-nav-rail__button[data-item='ride']")?.getAttribute("aria-current")
    ).toBe("page");

    // Start → the 5 s countdown → the ride route. L03 is full-bleed: the
    // LaptopShell and its rail step aside, the ride starts in SIM.
    click(shell.querySelector("sb-screen-free-ride-start sb-button-primary"));
    await flush();
    await vi.advanceTimersByTimeAsync(5000);
    await flush();
    await flush();
    await flush();
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-screen-workout")?.getAttribute("data-layout")).toBe("wide");
    expect(shell.querySelector("sb-laptop-shell")).toBeNull();
    const modeSwitch = shell.querySelector("sb-screen-workout sb-segmented-control");
    expect(modeSwitch?.getAttribute("data-mode")).toBe("sim");

    // The in-ride switch SIM → ERG: the free fixture answers the ERG snapshot
    // (the track's manual target opens at the effective FTP).
    click(modeSwitch?.querySelector("[data-option='erg']") ?? null);
    await flush();
    await flush();
    expect(shell.querySelector("sb-screen-workout sb-segmented-control")?.getAttribute("data-mode")).toBe(
      "erg"
    );
    expect(commands.filter((command) => command === "set_control_mode")).toHaveLength(1);
    expect(commands.filter((command) => command === "start_free_ride")).toHaveLength(1);

    // L03 is full-bleed: the rail foot poll stays off mid-ride (no 2 s
    // devices_state read while the athlete is on the bike)...
    const railReads = (): number =>
      commands.filter((command) => command === "devices_state").length;
    const readsMidRide = railReads();
    await vi.advanceTimersByTimeAsync(5000);
    await flush();
    expect(railReads()).toBe(readsMidRide);

    // Settings: leaving the ride route does not end the session (the shell only
    // stops polling the ride route). The LaptopShell returns with the wide
    // header, the Settings rail item and no footer primary (Settings owns
    // none). Its rail foot reads devices_state again and keeps polling.
    nav(shell, "settings");
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    const laptop = shell.querySelector("sb-laptop-shell") as LaptopShell | null;
    expect(laptop).not.toBeNull();
    expect(laptop?.querySelector("sb-screen-header h1")?.textContent).toBe("Settings");
    expect(laptop?.querySelector("sb-screen-header .sb-screen-header__back")?.hasAttribute("hidden")).toBe(
      true
    );
    expect(
      laptop?.querySelector(".sb-nav-rail__button[data-item='settings']")?.getAttribute("aria-current")
    ).toBe("page");
    expect(laptop?.querySelector<HTMLElement>(".sb-laptop-shell__footer")?.hidden).toBe(true);
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
    expect(shell.querySelector("sb-screen-settings")).not.toBeNull();
    const readsAtSettings = railReads();
    expect(readsAtSettings).toBeGreaterThan(readsMidRide);
    await vi.advanceTimersByTimeAsync(RAIL_POLL_MS);
    await flush();
    expect(railReads()).toBeGreaterThan(readsAtSettings);

    // The rail foot keeps the LIVE devices_state() rows (never the master's
    // samples) while the ride is running.
    expect(
      [...(laptop?.querySelectorAll(".sb-nav-rail__device-label") ?? [])].map((row) => row.textContent)
    ).toEqual([
      "Trainer · Wahoo Kickr · Ready",
      "Power · Assioma Duo · Ready",
      "Heart rate · HRM-Pro Plus:123456 · Ready"
    ]);
    expect(laptop?.querySelector("sb-nav-rail")?.textContent).not.toContain("Trainer · Kickr");

    // Devices via the rail: L08 wide inside the same shell, Devices active,
    // the one primary (`Add device`) moves into the shell footer.
    click(laptop?.querySelector(".sb-nav-rail__button[data-item='devices']") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("devices");
    expect(laptop?.querySelector("sb-screen-header h1")?.textContent).toBe("Devices");
    expect(
      laptop?.querySelector(".sb-nav-rail__button[data-item='devices']")?.getAttribute("aria-current")
    ).toBe("page");
    expect(laptop?.querySelector<HTMLElement>(".sb-laptop-shell__footer")?.hidden).toBe(false);
    expect(
      laptop?.querySelector(".sb-laptop-shell__footer .sb-button-primary__label")?.textContent
    ).toBe("Add device");
    expect(shell.querySelector("sb-screen-devices")).not.toBeNull();

    // Back to the ride via the rail: the same ride, still ERG, no second start
    // and no second mode command — the workspace snapshot of the session is
    // what the screen paints again.
    click(laptop?.querySelector(".sb-nav-rail__button[data-item='ride']") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-laptop-shell")).toBeNull();
    expect(shell.querySelector("sb-screen-devices")).toBeNull();
    expect(shell.querySelector("sb-screen-workout")?.getAttribute("data-layout")).toBe("wide");
    expect(shell.querySelector("sb-screen-workout sb-segmented-control")?.getAttribute("data-mode")).toBe(
      "erg"
    );
    expect(shell.querySelector("sb-screen-workout sb-ride-topbar")).not.toBeNull();
    expect(commands.filter((command) => command === "start_free_ride")).toHaveLength(1);
    expect(commands.filter((command) => command === "go")).toHaveLength(0);
    expect(commands.filter((command) => command === "set_control_mode")).toHaveLength(1);
    expect(shell.error).toBeNull();
  });
});

describe("wide shell path: rail foot device rows", () => {
  it("shows no rows and no caption for an empty devices_state() — never the master's samples", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "devices-empty" });
    await flush();

    expect(shell.error).toBeNull();
    const nav = shell.querySelector("sb-nav-rail");
    expect(nav).not.toBeNull();
    expect(nav?.querySelectorAll(".sb-nav-rail__device")).toHaveLength(0);
    expect(nav?.querySelector<HTMLElement>(".sb-nav-rail__caption")?.hidden).toBe(true);
    expect(nav?.querySelector<HTMLElement>(".sb-nav-rail__devices")?.hidden).toBe(true);
    const text = nav?.textContent ?? "";
    expect(text).not.toContain("Trainer · Kickr");
    expect(text).not.toContain("Assioma");
    expect(text).not.toContain("HRM");
  });
});

describe("wide shell path: header, footer and content slot per screen", () => {
  it("keeps one LaptopShell and one content slot across the rail walk and shows the footer only where a primary exists", async () => {
    setViewportWidth(1440);
    const shell = createShell({ fixture: "default", route: "devices" });
    await flush();
    await flush();

    const laptop = shell.querySelector("sb-laptop-shell") as LaptopShell;
    const slot = laptop.contentSlot;
    const footer = laptop.querySelector<HTMLElement>(".sb-laptop-shell__footer");
    const rail = laptop.querySelector("sb-nav-rail");
    expect(footer?.hidden).toBe(false);
    expect(footer?.querySelector(".sb-button-primary__label")?.textContent).toBe("Add device");

    // Settings: no footer primary, Settings active, one shared shell/slot.
    click(rail?.querySelector(".sb-nav-rail__button[data-item='settings']") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("settings");
    expect(shell.querySelector("sb-laptop-shell")).toBe(laptop);
    expect(laptop.contentSlot).toBe(slot);
    expect(laptop.querySelector("sb-screen-header h1")?.textContent).toBe("Settings");
    expect(
      rail?.querySelector(".sb-nav-rail__button[data-item='settings']")?.getAttribute("aria-current")
    ).toBe("page");
    expect(footer?.hidden).toBe(true);
    expect(laptop.querySelector("sb-screen-header .sb-screen-header__back")?.hasAttribute("hidden")).toBe(
      true
    );

    // History: no footer primary either, History active.
    click(rail?.querySelector(".sb-nav-rail__button[data-item='history']") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("history");
    expect(shell.querySelector("sb-laptop-shell")).toBe(laptop);
    expect(laptop.contentSlot).toBe(slot);
    expect(laptop.querySelector("sb-screen-header h1")?.textContent).toBe("History");
    expect(
      rail?.querySelector(".sb-nav-rail__button[data-item='history']")?.getAttribute("aria-current")
    ).toBe("page");
    expect(footer?.hidden).toBe(true);

    // Devices again: the primary comes back into the same footer bar; Pair
    // (the footer primary) writes its own `Scan again` and returns on back.
    click(rail?.querySelector(".sb-nav-rail__button[data-item='devices']") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("devices");
    expect(shell.querySelector("sb-laptop-shell")).toBe(laptop);
    expect(footer?.hidden).toBe(false);
    expect(footer?.querySelector(".sb-button-primary__label")?.textContent).toBe("Add device");
    click(footer?.querySelector("sb-button-primary") ?? null);
    await flush();
    await flush();
    expect(shell.route).toBe("pair");
    expect(footer?.querySelector(".sb-button-primary__label")?.textContent).toBe("Scan again");
    expect(laptop.querySelector("sb-screen-header h1")?.textContent).toBe("Add device");
    expect(laptop.querySelector("sb-screen-header .sb-screen-header__back")?.hasAttribute("hidden")).toBe(
      false
    );
    click(laptop.querySelector("sb-screen-header .sb-screen-header__back"));
    await flush();
    await flush();
    expect(shell.route).toBe("devices");
    expect(shell.querySelector("sb-laptop-shell")).toBe(laptop);
    expect(footer?.hidden).toBe(false);
    expect(footer?.querySelector(".sb-button-primary__label")?.textContent).toBe("Add device");
  });
});

describe("wide shell path: rail collapse contract", () => {
  it("decides the 240 → 64 px rail from the 1440 px media query class, with no layout-width read", () => {
    const railCss = stripComments(readCss("src/components/NavRail.css"));
    expect(colourLiterals(railCss)).toEqual([]);
    expect(unresolvedVars(railCss)).toEqual([]);
    expect(railCss).toMatch(/\.sb-nav-rail\s*\{[^}]*inline-size:\s*240px/);
    expect(railCss).toMatch(/\.sb-nav-rail\.sb-nav-rail-collapsed\s*\{[^}]*inline-size:\s*64px/);
    // No width media query inside the component sheets: the breakpoint is the
    // shell's query, the collapse itself is the class.
    expect(railCss).not.toContain("@media");
    const shellCss = stripComments(readCss("src/components/LaptopShell.css"));
    expect(shellCss).not.toContain("@media");

    // The shell reads `window.matchMedia("(min-width: 1440px)")` — never a
    // layout width (clientWidth / innerWidth / getBoundingClientRect).
    const shellTs = readCss("src/components/LaptopShell.ts");
    expect(shellTs).toContain('const EXPANDED_QUERY = "(min-width: 1440px)"');
    expect(shellTs).toContain("window.matchMedia(EXPANDED_QUERY).matches");
    expect(shellTs).toContain('"resize"');
    expect(shellTs).not.toMatch(/clientWidth|offsetWidth|innerWidth|getBoundingClientRect/);
  });
});

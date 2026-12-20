// <sb-screen-pair> DOM tests (UI-32, BLE plan order 10): the Pair device
// route placeholder boots in both compositions — compact with the contract
// ScreenHeaderPhone (`Add device`, back) over the screen body, wide with the
// body only (the LaptopShell owns the header and the rail) — reflects the
// `wide` attribute and drives the module lifecycle mount/update/unmount.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { ScreenPair } from "./Pair";
import * as Pair from "./Pair";
import type { ScreenContext } from "./screen";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function context(wide = false): ScreenContext {
  return { route: "pair", navigate: vi.fn(), wide };
}

afterEach(() => {
  Pair.unmount();
  document.body.replaceChildren();
});

describe("pair route placeholder (UI-32)", () => {
  it("mounts compact with the Add device phone header, back control and an empty body", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Pair.mount(root, context(false));
    await flush();

    const screen = root.querySelector("sb-screen-pair") as ScreenPair | null;
    expect(screen).not.toBeNull();
    expect(screen?.className).toContain("sb-screen");
    expect(screen?.getAttribute("data-route")).toBe("pair");
    expect(screen?.getAttribute("data-layout")).toBe("compact");
    const header = screen?.querySelector("sb-screen-header-phone");
    expect(header).not.toBeNull();
    expect(header?.querySelector("h1")?.textContent).toBe(t("screens.pair.title"));
    expect(
      header?.querySelector<HTMLElement>(".sb-screen-header-phone__back")?.hidden
    ).toBe(false);
    // No control and no copy of its own until UI-33 fills the surface; the
    // pair surface is a flow step, so it carries no phone tab bar.
    const body = screen?.querySelector(".sb-screen-pair__body");
    expect(body).not.toBeNull();
    expect(body?.childElementCount).toBe(0);
    expect(screen?.querySelector("sb-tab-bar")).toBeNull();
  });

  it("attaches only the body in the wide composition (the LaptopShell owns the chrome)", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Pair.mount(root, context(true));
    await flush();

    const screen = root.querySelector("sb-screen-pair") as ScreenPair;
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.firstElementChild?.classList.contains("sb-screen-pair__body")).toBe(true);
  });

  it("reflects the wide attribute and re-renders between the two compositions", async () => {
    const screen = document.createElement("sb-screen-pair") as ScreenPair;
    document.body.append(screen);
    await flush();
    expect(screen.wide).toBe(false);
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();

    screen.wide = true;
    await flush();
    expect(screen.wide).toBe(true);
    expect(screen.hasAttribute("wide")).toBe(true);
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();

    // Assigning the same value is a no-op; compact re-attaches the header.
    screen.wide = true;
    await flush();
    screen.wide = false;
    await flush();
    expect(screen.wide).toBe(false);
    expect(screen.hasAttribute("wide")).toBe(false);
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
  });

  it("accepts the shell's update() DTO and unmounts idempotently", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Pair.mount(root, context());
    await flush();
    expect(() => Pair.update({ state: "running" })).not.toThrow();

    Pair.unmount();
    expect(root.querySelector("sb-screen-pair")).toBeNull();
    // A second unmount without an active screen is a no-op.
    expect(() => Pair.unmount()).not.toThrow();
  });
});

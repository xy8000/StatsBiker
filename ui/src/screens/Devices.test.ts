// <sb-screen-devices> DOM tests (UI-32, BLE plan order 10): the Devices route
// placeholder boots in both compositions — compact with the contract
// ScreenHeaderPhone (`Devices`, back) over the screen body, wide with the
// body only (the LaptopShell owns the header and the rail, marked `devices`)
// — reflects the `wide` attribute and drives the module lifecycle
// mount/update/unmount.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { ScreenDevices } from "./Devices";
import * as Devices from "./Devices";
import type { ScreenContext } from "./screen";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function context(wide = false): ScreenContext {
  return { route: "devices", navigate: vi.fn(), wide };
}

afterEach(() => {
  Devices.unmount();
  document.body.replaceChildren();
});

describe("devices route placeholder (UI-32)", () => {
  it("mounts compact with the Devices phone header, back control and an empty body", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Devices.mount(root, context(false));
    await flush();

    const screen = root.querySelector("sb-screen-devices") as ScreenDevices | null;
    expect(screen).not.toBeNull();
    expect(screen?.className).toContain("sb-screen");
    expect(screen?.getAttribute("data-route")).toBe("devices");
    expect(screen?.getAttribute("data-layout")).toBe("compact");
    const header = screen?.querySelector("sb-screen-header-phone");
    expect(header).not.toBeNull();
    expect(header?.querySelector("h1")?.textContent).toBe(t("screens.devices.title"));
    expect(
      header?.querySelector<HTMLElement>(".sb-screen-header-phone__back")?.hidden
    ).toBe(false);
    // No control and no copy of its own until UI-34 fills the L08 surface.
    const body = screen?.querySelector(".sb-screen-devices__body");
    expect(body).not.toBeNull();
    expect(body?.childElementCount).toBe(0);
    expect(screen?.querySelector("sb-tab-bar")).toBeNull();
  });

  it("attaches only the body in the wide composition (the LaptopShell owns the chrome)", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Devices.mount(root, context(true));
    await flush();

    const screen = root.querySelector("sb-screen-devices") as ScreenDevices;
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.firstElementChild?.classList.contains("sb-screen-devices__body")).toBe(true);
  });

  it("reflects the wide attribute and re-renders between the two compositions", async () => {
    const screen = document.createElement("sb-screen-devices") as ScreenDevices;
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
    Devices.mount(root, context());
    await flush();
    expect(() => Devices.update({ devices: [] })).not.toThrow();

    Devices.unmount();
    expect(root.querySelector("sb-screen-devices")).toBeNull();
    // A second unmount without an active screen is a no-op.
    expect(() => Devices.unmount()).not.toThrow();
  });
});

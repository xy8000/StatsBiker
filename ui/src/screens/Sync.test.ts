// <sb-screen-sync> DOM tests (UI-36, v0.4 implementation plan order 19): the
// route placeholder renders the compact ScreenHeaderPhone (`Sync`, back) over
// an empty body, attaches only the body in the wide composition (the
// LaptopShell owns the header and the rail), calls no command of its own and
// unmounts idempotently.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type Transport } from "../ipc";
import { ScreenSync } from "./Sync";
import * as Sync from "./Sync";
import type { ScreenContext } from "./screen";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

interface Mounted {
  readonly root: HTMLElement;
  readonly screen: ScreenSync;
  readonly calls: Call[];
  readonly navigate: ReturnType<typeof vi.fn>;
}

async function mountScreen(options: { wide?: boolean } = {}): Promise<Mounted> {
  const inner = createFixtureTransport("default");
  const calls: Call[] = [];
  const transport: Transport = (command, args) => {
    calls.push({ command, args });
    return inner(command, args);
  };
  setTransport(transport);
  const root = document.createElement("div");
  document.body.append(root);
  const navigate = vi.fn();
  const ctx: ScreenContext = {
    route: "sync",
    navigate: navigate as ScreenContext["navigate"],
    wide: options.wide === true
  };
  Sync.mount(root, ctx);
  await flush();
  const screen = root.querySelector("sb-screen-sync") as ScreenSync;
  return { root, screen, calls, navigate };
}

afterEach(() => {
  Sync.unmount();
  setTransport(null);
  document.body.replaceChildren();
});

describe("sync route placeholder (UI-36)", () => {
  it("mounts the compact composition with the Sync header, the back control and an empty body", async () => {
    const { screen, calls } = await mountScreen();

    expect(screen).not.toBeNull();
    expect(screen.classList.contains("sb-screen-sync")).toBe(true);
    expect(screen.getAttribute("data-route")).toBe("sync");
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.wide).toBe(false);

    const header = screen.querySelector("sb-screen-header-phone");
    expect(header).not.toBeNull();
    expect(header?.querySelector("h1")?.textContent).toBe(t("screens.sync.title"));
    expect(t("screens.sync.title")).toBe("Sync");
    const back = screen.querySelector<HTMLElement>(".sb-screen-header-phone__back");
    expect(back).not.toBeNull();
    expect(back?.hidden).toBe(false);

    const body = screen.querySelector(".sb-screen-sync__body");
    expect(body).not.toBeNull();
    expect(body?.childElementCount).toBe(0);
    // The placeholder boots without a read and without a command: the shell
    // only runs its own boot reads (capabilities / athlete settings are not
    // called by the screen, and no sync command runs here).
    expect(calls).toEqual([]);
  });

  it("attaches only the body in the wide composition and switches back to compact", async () => {
    const { screen } = await mountScreen({ wide: true });

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.wide).toBe(true);
    expect(screen.firstElementChild).toBe(screen.querySelector(".sb-screen-sync__body"));
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();

    screen.wide = false;
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
    expect(screen.firstElementChild).toBe(screen.querySelector("sb-screen-header-phone"));

    // Setting the same value again is a no-op (no second render).
    const header = screen.querySelector("sb-screen-header-phone");
    screen.wide = false;
    await flush();
    expect(screen.querySelector("sb-screen-header-phone")).toBe(header);
  });

  it("re-renders on the wide prop change, reflects the attribute and keeps the skeleton", async () => {
    const { screen } = await mountScreen();
    const header = screen.querySelector("sb-screen-header-phone");

    screen.wide = true;
    await flush();
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.hasAttribute("wide")).toBe(true);

    screen.wide = false;
    await flush();
    // The skeleton persists: the same phone header node comes back.
    expect(screen.querySelector("sb-screen-header-phone")).toBe(header);
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.hasAttribute("wide")).toBe(false);

    // A non-boolean value reads as false (the prop compares against `true`),
    // so assigning one leaves the compact composition untouched.
    screen.wide = "yes" as unknown as boolean;
    await flush();
    expect(screen.wide).toBe(false);
    expect(screen.getAttribute("data-layout")).toBe("compact");
  });

  it("keeps the attached children when render runs again in the same layout", async () => {
    const { screen } = await mountScreen();
    const header = screen.querySelector("sb-screen-header-phone");
    const body = screen.querySelector(".sb-screen-sync__body");

    // A second render pass in the compact layout finds the phone header in
    // place and replaces nothing.
    screen.requestRender();
    await flush();
    expect(screen.firstElementChild).toBe(header);
    expect(screen.querySelector(".sb-screen-sync__body")).toBe(body);

    screen.wide = true;
    await flush();
    expect(screen.firstElementChild).toBe(body);
    // A second render pass in the wide layout finds the body in place.
    screen.requestRender();
    await flush();
    expect(screen.firstElementChild).toBe(body);
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
  });

  it("mounts, accepts update() and unmounts idempotently", async () => {
    const { root, screen, calls } = await mountScreen();
    expect(() => Sync.update({ state: "queued" })).not.toThrow();
    expect(screen.getAttribute("data-layout")).toBe("compact");

    Sync.unmount();
    expect(root.querySelector("sb-screen-sync")).toBeNull();
    expect(() => Sync.unmount()).not.toThrow();
    expect(calls).toEqual([]);
  });
});

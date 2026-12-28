// issue 508 (F1.1) — the start surface in the BUILT UI (real layout engine).
//
// No `?fixture=` set is selected: the shell takes the real bridge path, and the
// init script stands in a bridge whose `capabilities` probe never answers. Past
// the 300 ms gate the shell shows the start surface (brand plate, app name, the
// shared ring beside `Starting…`) and holds it until the #507 deadline.
//
// Measured at 390 / 320 px (compact) and 1440 / 1280 px (wide, where no
// LaptopShell is mounted before the boot answers): no overflow, no clipped
// text, the plate 96 x 96 px, the block 184 px tall, centred on the canvas, no
// interactive control, one 120 ms fade-in and the shared 960 ms ring turn. With
// `prefers-reduced-motion: reduce` the resting picture stays: same composition,
// nothing running.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations } from "./layout";

const START = ".sb-app-shell__start";
const PLATE_PX = 96;
const BLOCK_HEIGHT_PX = 184;
const NAME_LINE_PX = 30;
const STATUS_LINE_PX = 18;
const RING_TURN = "0.96s";
const FADE_MS = "0.12s";

interface Measured {
  start: { x: number; y: number; width: number; height: number };
  logo: { top: number; bottom: number; left: number; width: number; height: number };
  name: { top: number; bottom: number; height: number };
  status: { top: number; bottom: number; height: number; width: number };
  ring: { width: number; height: number };
  innerWidth: number;
  innerHeight: number;
  controls: number;
  laptopShell: boolean;
  rail: boolean;
  header: boolean;
  startFade: string;
  ringTurn: string;
}

/** A bridge whose first probe never answers: boot stays on the start surface. */
async function stallBoot(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const holder = window as unknown as { __TAURI__: unknown };
    holder.__TAURI__ = {
      core: { invoke: () => new Promise<never>(() => undefined) }
    };
  });
}

async function measure(page: Page): Promise<Measured> {
  return page.evaluate((selector) => {
    const start = document.querySelector(selector) as HTMLElement;
    const logo = document.querySelector(".sb-app-shell__start-logo") as HTMLElement;
    const name = document.querySelector(".sb-app-shell__start-name") as HTMLElement;
    const status = document.querySelector(".sb-app-shell__start-status") as HTMLElement;
    const ring = document.querySelector(".sb-app-shell__start-status .sb-spinner") as HTMLElement;
    const rect = (element: Element): DOMRect => element.getBoundingClientRect();
    const startBox = rect(start);
    const logoBox = rect(logo);
    const nameBox = rect(name);
    const statusBox = rect(status);
    return {
      start: {
        x: startBox.x,
        y: startBox.y,
        width: startBox.width,
        height: startBox.height
      },
      logo: {
        top: logoBox.top,
        bottom: logoBox.bottom,
        left: logoBox.left,
        width: logoBox.width,
        height: logoBox.height
      },
      name: { top: nameBox.top, bottom: nameBox.bottom, height: nameBox.height },
      status: {
        top: statusBox.top,
        bottom: statusBox.bottom,
        height: statusBox.height,
        width: statusBox.width
      },
      ring: { width: ring.offsetWidth, height: ring.offsetHeight },
      innerWidth: window.innerWidth,
      innerHeight: window.innerHeight,
      controls: start.querySelectorAll("button, a, input, select, [tabindex]").length,
      laptopShell: document.querySelector("sb-laptop-shell") !== null,
      rail: document.querySelector("sb-nav-rail") !== null,
      header: document.querySelector("sb-screen-header") !== null,
      startFade: getComputedStyle(start).animationDuration,
      ringTurn: getComputedStyle(ring).animationDuration
    };
  }, START);
}

function expectStartComposition(measured: Measured): void {
  // The plate is the 96 px brand square, the block 184 px tall (96 + 32 + 30 + 8 + 18).
  expect(measured.logo.width).toBeCloseTo(PLATE_PX, 0);
  expect(measured.logo.height).toBeCloseTo(PLATE_PX, 0);
  expect(measured.name.height).toBeCloseTo(NAME_LINE_PX, 0);
  expect(measured.status.height).toBeCloseTo(STATUS_LINE_PX, 0);
  expect(measured.name.top - measured.logo.bottom).toBeCloseTo(32, 0);
  expect(measured.status.top - measured.name.bottom).toBeCloseTo(8, 0);
  expect(measured.status.bottom - measured.logo.top).toBeCloseTo(BLOCK_HEIGHT_PX, 0);
  // The shared 16 px ring sits inside the 18 px status line.
  expect(measured.ring.width).toBeCloseTo(16, 0);
  expect(measured.ring.height).toBeCloseTo(16, 0);
  // Centred on the canvas: the surface fills the shell's viewport block.
  expect(measured.start.height).toBeCloseTo(measured.innerHeight, 0);
  expect(measured.start.width).toBeCloseTo(measured.innerWidth, 1);
  expect(measured.logo.left + measured.logo.width / 2).toBeCloseTo(measured.innerWidth / 2, 0);
  expect(measured.logo.top + BLOCK_HEIGHT_PX / 2).toBeCloseTo(measured.innerHeight / 2, 0);
  // Nothing to press on the start surface.
  expect(measured.controls).toBe(0);
  // The one fade-in and the shared ring turn.
  expect(measured.startFade).toBe(FADE_MS);
  expect(measured.ringTurn).toBe(RING_TURN);
}

async function openStalledBoot(page: Page, width: number, height: number): Promise<void> {
  await page.setViewportSize({ width, height });
  await page.goto("/");
  await page.locator(START).waitFor({ state: "visible" });
}

test("the start surface fills the compact composition at 390 and 320 px", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));
  await stallBoot(page);

  for (const width of [390, 320]) {
    await openStalledBoot(page, width, 844);

    await expect(page.locator(".sb-app-shell__start-logo")).toHaveAttribute("alt", "");
    await expect(page.locator(".sb-app-shell__start-name")).toHaveText("StatsBiker");
    const status = page.locator(".sb-app-shell__start-status");
    await expect(status).toHaveAttribute("role", "status");
    await expect(status.locator(".sb-spinner")).toBeVisible();
    await expect(status.locator(".sb-app-shell__start-word")).toHaveText("Starting…");

    expectStartComposition(await measure(page));
    expect(await collectLayoutViolations(page)).toEqual([]);
  }
  expect(errors).toEqual([]);
});

test("the start surface holds the wide composition at 1440 and 1280 px before the boot answers", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));
  await stallBoot(page);

  for (const width of [1440, 1280]) {
    await openStalledBoot(page, width, 900);
    const measured = await measure(page);
    expectStartComposition(measured);
    // No LaptopShell, no rail and no route title while the boot is pending.
    expect(measured.laptopShell).toBe(false);
    expect(measured.rail).toBe(false);
    expect(measured.header).toBe(false);
    await expect(page.locator(".sb-app-shell__start-name")).toHaveText("StatsBiker");
    expect(await collectLayoutViolations(page)).toEqual([]);
  }
  expect(errors).toEqual([]);
});

test("prefers-reduced-motion keeps the resting picture with no running animation", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));
  await page.emulateMedia({ reducedMotion: "reduce" });
  await stallBoot(page);
  await openStalledBoot(page, 390, 844);

  await expect(page.locator(".sb-app-shell__start-logo")).toBeVisible();
  await expect(page.locator(".sb-app-shell__start-name")).toHaveText("StatsBiker");
  await expect(page.locator(".sb-app-shell__start-word")).toHaveText("Starting…");
  await expect(page.locator(".sb-app-shell__start-status .sb-spinner")).toBeVisible();

  const rest = await page.evaluate((selector) => {
    const start = document.querySelector(selector) as HTMLElement;
    const ring = document.querySelector(".sb-app-shell__start-status .sb-spinner") as HTMLElement;
    const logo = document.querySelector(".sb-app-shell__start-logo") as HTMLElement;
    const status = document.querySelector(".sb-app-shell__start-status") as HTMLElement;
    const logoBox = logo.getBoundingClientRect();
    const statusBox = status.getBoundingClientRect();
    return {
      startDuration: getComputedStyle(start).animationDuration,
      ringDuration: getComputedStyle(ring).animationDuration,
      ringIterations: getComputedStyle(ring).animationIterationCount,
      running: document.getAnimations().filter((animation) => animation.playState === "running")
        .length,
      plate: { width: logoBox.width, height: logoBox.height },
      blockHeight: statusBox.bottom - logoBox.top
    };
  }, START);

  // The global base-theme rule snaps every duration to motion.instant and one
  // iteration: the surface appears at once, the ring rests with its brand head.
  expect(rest.startDuration).toBe("0s");
  expect(rest.ringDuration).toBe("0s");
  expect(rest.ringIterations).toBe("1");
  expect(rest.running).toBe(0);
  // Same geometry as the moving picture: nothing jumps.
  expect(rest.plate.width).toBeCloseTo(PLATE_PX, 0);
  expect(rest.plate.height).toBeCloseTo(PLATE_PX, 0);
  expect(rest.blockHeight).toBeCloseTo(BLOCK_HEIGHT_PX, 0);
  expect(await collectLayoutViolations(page)).toEqual([]);
  expect(errors).toEqual([]);
});

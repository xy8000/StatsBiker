// issue 563 — the cold start paints the route screen on the FIRST render
// (built UI, real layout engine).
//
// No `?fixture=` set is selected: the shell takes the real bridge path, and the
// init script stands in a bridge whose every read stays pending forever (the
// cold-start finding: a first invoke that never settles). The shell must not
// wait on the core: the Home route screen — its header and the phone tab bar —
// mounts at once, no start splash and no deadline dialog ever appears, and the
// screen is still standing 20 s later when the stuck start is recorded as one
// error report (the report budget is not a gate).
//
// Measured at 390 / 320 px (compact) and 1440 / 1280 px (wide, where the
// LaptopShell with its rail and header mounts on the same first render): no
// overflow, no clipped text, no control under 44 px.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations } from "./layout";

/**
 * A bridge whose reads never answer: `record_boot_failure` resolves (so the
 * stuck-start report lands), everything else stays pending.
 */
async function stallBridge(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const calls: string[] = [];
    const holder = window as unknown as {
      __TAURI__: { core: { invoke: (command: string) => Promise<unknown> } };
      __sbCalls: string[];
    };
    holder.__sbCalls = calls;
    holder.__TAURI__ = {
      core: {
        invoke: (command: string) => {
          calls.push(command);
          if (command === "record_boot_failure") return Promise.resolve(null);
          return new Promise<never>(() => undefined);
        }
      }
    };
  });
}

/** The commands invoked so far. */
async function calls(page: Page): Promise<string[]> {
  return page.evaluate(() => (window as unknown as { __sbCalls: string[] }).__sbCalls.slice());
}

const START_SELECTOR = ".sb-app-shell__start";

test("compact: the Home screen paints on the first render without any read answering", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));
  await stallBridge(page);

  for (const width of [390, 320]) {
    await page.setViewportSize({ width, height: 844 });
    await page.goto("/");
    await page.locator("sb-screen-home").waitFor({ state: "visible" });

    // The route screen itself is the first paint: header title and the phone
    // tab bar, never a splash and never the error state.
    await expect(page.locator("sb-screen-home sb-screen-header-phone")).toBeVisible();
    await expect(page.locator("sb-screen-home sb-screen-header-phone h1")).toHaveText("Home");
    await expect(page.locator("sb-screen-home sb-tab-bar")).toBeVisible();
    await expect(page.locator(START_SELECTOR)).toHaveCount(0);
    await expect(page.locator(".sb-app-shell__error")).toBeHidden();

    // The start reads did go out behind the painted screen.
    const asked = await calls(page);
    expect(asked).toContain("capabilities");
    expect(asked).toContain("home_state");

    expect(await collectLayoutViolations(page)).toEqual([]);
  }
  expect(errors).toEqual([]);
});

test("wide: the LaptopShell (rail and header) mounts on the first render too", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));
  await stallBridge(page);

  for (const width of [1440, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/");
    await page.locator("sb-laptop-shell").waitFor({ state: "visible" });
    await expect(page.locator("sb-nav-rail")).toBeVisible();
    await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Workouts");
    await expect(page.locator(START_SELECTOR)).toHaveCount(0);
    await expect(page.locator(".sb-app-shell__error")).toBeHidden();
    expect(await collectLayoutViolations(page)).toEqual([]);
  }
  expect(errors).toEqual([]);
});

test("a read that never answers records one failed start and never takes the screen away", async ({
  page
}) => {
  await page.clock.install();
  await stallBridge(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await page.locator("sb-screen-home").waitFor({ state: "visible" });

  // Past the report budget: the screen stays, no error state, no dialog.
  await page.clock.runFor(25_000);
  await expect(page.locator("sb-screen-home")).toBeVisible();
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();
  await expect(page.locator("sb-dialog-form")).toHaveCount(0);
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);

  const recorded = (await calls(page)).filter((command) => command === "record_boot_failure");
  expect(recorded).toHaveLength(1);

  // Long past it: still the same screen, and no second report.
  await page.clock.runFor(40_000);
  await expect(page.locator("sb-screen-home")).toBeVisible();
  const after = (await calls(page)).filter((command) => command === "record_boot_failure");
  expect(after).toHaveLength(1);
});

// ---- issue 660: the pre-JS start picture ----------------------------------
//
// The picture is the first webview frame of the delivered document: a static
// `.sb-start-picture` column in `index.html` that `mount()` removes in the one
// `replaceChildren(shell)` statement, before `boot()` paints. To hold that
// pre-JS state in the browser the built module script is intercepted and held
// back — the only way to keep the document on screen before the module graph
// evaluates. The harness sits outside ui/src, so the token lint does not scan
// it — it still carries no colour literal and no custom-property reference.

const PICTURE_SELECTOR = ".sb-start-picture";
const PLATE_PX = 96;
const BLOCK_HEIGHT_PX = 184;
const NAME_LINE_PX = 30;
const STATUS_LINE_PX = 18;
const RING_PX = 16;

interface PictureMeasurement {
  plate: { top: number; bottom: number; left: number; width: number; height: number };
  name: { top: number; bottom: number; height: number };
  status: { top: number; bottom: number; height: number };
  ring: { width: number; height: number };
  innerWidth: number;
  innerHeight: number;
  scrollWidth: number;
  controls: number;
}

/** Hold the built module script(s): the document's pre-JS frame stays up. */
async function holdModuleScripts(page: Page): Promise<() => void> {
  let release: () => void = () => undefined;
  const gate = new Promise<void>((resolve) => {
    release = () => resolve();
  });
  await page.route(/\.js$/, async (route) => {
    await gate;
    await route.continue();
  });
  return release;
}

async function measurePicture(page: Page): Promise<PictureMeasurement> {
  return page.evaluate((selector) => {
    const picture = document.querySelector(selector) as HTMLElement;
    const plate = picture.querySelector("svg") as SVGElement;
    const name = picture.querySelector(".sb-start-picture__name") as HTMLElement;
    const status = picture.querySelector(".sb-start-picture__status") as HTMLElement;
    const ring = picture.querySelector(".sb-spinner") as HTMLElement;
    const plateBox = plate.getBoundingClientRect();
    const nameBox = name.getBoundingClientRect();
    const statusBox = status.getBoundingClientRect();
    return {
      plate: {
        top: plateBox.top,
        bottom: plateBox.bottom,
        left: plateBox.left,
        width: plateBox.width,
        height: plateBox.height
      },
      name: { top: nameBox.top, bottom: nameBox.bottom, height: nameBox.height },
      status: { top: statusBox.top, bottom: statusBox.bottom, height: statusBox.height },
      ring: { width: ring.offsetWidth, height: ring.offsetHeight },
      innerWidth: window.innerWidth,
      innerHeight: window.innerHeight,
      scrollWidth: document.documentElement.scrollWidth,
      controls: picture.querySelectorAll("button, a, input, select, [tabindex]").length
    };
  }, PICTURE_SELECTOR);
}

/** The one centred 184 px column: 96 + 32 + 30 + 8 + 18. */
function expectPictureColumn(measured: PictureMeasurement): void {
  expect(measured.plate.width).toBeCloseTo(PLATE_PX, 0);
  expect(measured.plate.height).toBeCloseTo(PLATE_PX, 0);
  expect(measured.name.height).toBeCloseTo(NAME_LINE_PX, 0);
  expect(measured.status.height).toBeCloseTo(STATUS_LINE_PX, 0);
  expect(measured.name.top - measured.plate.bottom).toBeCloseTo(32, 0);
  expect(measured.status.top - measured.name.bottom).toBeCloseTo(8, 0);
  expect(measured.status.bottom - measured.plate.top).toBeCloseTo(BLOCK_HEIGHT_PX, 0);
  expect(measured.ring.width).toBeCloseTo(RING_PX, 0);
  expect(measured.ring.height).toBeCloseTo(RING_PX, 0);
  expect(measured.plate.left + measured.plate.width / 2).toBeCloseTo(measured.innerWidth / 2, 0);
  expect(measured.plate.top + BLOCK_HEIGHT_PX / 2).toBeCloseTo(measured.innerHeight / 2, 0);
  expect(measured.scrollWidth).toBeLessThanOrEqual(measured.innerWidth);
  expect(measured.controls).toBe(0);
}

test("the delivered document ships the start picture and yields it to the shell (issue 660)", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));

  // The served document carries the picture before any script runs.
  const html = await (await page.request.get("/")).text();
  expect(html).toContain('class="sb-start-picture"');
  expect(html).toContain("Starting…");

  const release = await holdModuleScripts(page);
  for (const [width, height] of [
    [320, 844],
    [1440, 900]
  ] as const) {
    await page.setViewportSize({ width, height });
    if (width === 320) await page.goto("/", { waitUntil: "commit" });
    await expect(page.locator(PICTURE_SELECTOR)).toBeVisible();
    await expect(page.locator(`${PICTURE_SELECTOR} .sb-start-picture__name`)).toHaveText(
      "StatsBiker"
    );
    const status = page.locator(`${PICTURE_SELECTOR} .sb-start-picture__status`);
    await expect(status).toHaveAttribute("role", "status");
    await expect(status).toHaveText("Starting…");
    await expect(page.locator(`${PICTURE_SELECTOR} .sb-spinner`)).toBeVisible();
    expectPictureColumn(await measurePicture(page));
    // No rail, no header, no footer, no scrollbar: the picture alone.
    await expect(page.locator("sb-laptop-shell")).toHaveCount(0);
    await expect(page.locator("sb-nav-rail")).toHaveCount(0);
    expect(await collectLayoutViolations(page)).toEqual([]);
  }

  // The shell mounts in one statement and the picture never comes back.
  release();
  await expect(page.locator("sb-app-shell")).toBeVisible();
  await expect(page.locator(PICTURE_SELECTOR)).toHaveCount(0);
  await expect(page.locator(".sb-app-shell__error")).toBeVisible();
  expect(errors).toEqual([]);
});

test("a rejecting first read paints the error state with Retry and no start picture (issue 660)", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));
  await page.addInitScript(() => {
    const holder = window as unknown as { __TAURI__: { core: { invoke: () => Promise<never> } } };
    holder.__TAURI__ = {
      core: {
        invoke: () => Promise.reject({ message: "the store could not open", retryable: false })
      }
    };
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");

  const failure = page.locator(".sb-app-shell__error");
  await expect(failure).toBeVisible();
  await expect(failure.locator(".sb-empty-state__action")).toHaveText("Retry");
  await expect(page.locator(PICTURE_SELECTOR)).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("prefers-reduced-motion keeps the resting start picture with no running animation (issue 660)", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));
  await page.emulateMedia({ reducedMotion: "reduce" });
  const release = await holdModuleScripts(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/", { waitUntil: "commit" });
  await expect(page.locator(PICTURE_SELECTOR)).toBeVisible();

  const rest = await page.evaluate((selector) => {
    const picture = document.querySelector(selector) as HTMLElement;
    const ring = picture.querySelector(".sb-spinner") as HTMLElement;
    return {
      pictureDuration: getComputedStyle(picture).animationDuration,
      ringDuration: getComputedStyle(ring).animationDuration,
      ringIterations: getComputedStyle(ring).animationIterationCount,
      running: document
        .getAnimations()
        .filter((animation) => animation.playState === "running").length
    };
  }, PICTURE_SELECTOR);

  // The global base-theme rule snaps every duration to motion.instant and one
  // iteration: the column appears whole, the ring rests with its brand head.
  expect(rest.pictureDuration).toBe("0s");
  expect(rest.ringDuration).toBe("0s");
  expect(rest.ringIterations).toBe("1");
  expect(rest.running).toBe(0);

  // Same geometry as the moving picture: nothing jumps.
  expectPictureColumn(await measurePicture(page));
  expect(await collectLayoutViolations(page)).toEqual([]);

  release();
  await expect(page.locator(PICTURE_SELECTOR)).toHaveCount(0);
  expect(errors).toEqual([]);
});

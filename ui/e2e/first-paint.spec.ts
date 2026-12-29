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
  await page.clock.runFor(20_000);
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

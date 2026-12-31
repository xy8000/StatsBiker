// Issue 695 (CLU-08/09/10/13) — the browser proof of the mirrored workout: a
// member that did not start the ride switches to the workout screen on its
// own, renders the running ride on phone portrait, phone landscape and the
// laptop (plan, block, target, scale, mode and live values), names the host
// in the wide role slot, forwards a pressed control and follows the ack of
// the next cluster read, and lands on Home when the ride finishes.
//
// Runs over the BUILT ui/dist through the `?route=…&fixture=…` harness of
// ui/src/fixtures/transport.ts: `cluster-mirror-ride` (the Mirrored Pixel 8
// beside the ride hosted by LP-XPS 15, local session idle),
// `cluster-mirror-ride-paused`, `cluster-mirror-ride-finished` and
// `cluster-main-ride` (the same ride hosted by this member).
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import {
  assertRouteAtSixWidths,
  captureBoxes,
  collectLayoutViolations,
  diffBoxes,
  formatMovements,
  type BoxSelectorMap
} from "./layout";

const PHONE_PORTRAIT = { width: 390, height: 844 } as const;
const PHONE_LANDSCAPE = { width: 844, height: 390 } as const;
const LAPTOP = { width: 1440, height: 900 } as const;

const SCREEN = "sb-app-shell .sb-app-shell__screen > sb-screen-workout";
const WIDE_BOXES: BoxSelectorMap = {
  topbar: ".sb-screen-workout__wide-top",
  stats: ".sb-screen-workout__wide-stats",
  power: ".sb-screen-workout__wide-power",
  target: ".sb-screen-workout__wide-target",
  chart: ".sb-screen-workout__wide-chart",
  bar: ".sb-screen-workout__wide-bar"
};
const COMPACT_BOXES: BoxSelectorMap = {
  gauge: ".sb-screen-workout__gauge-region",
  progress: "sb-zone-progress-bar",
  stats: ".sb-screen-workout__stats",
  band: ".sb-screen-workout__band",
  actions: "sb-screen-workout sb-bottom-bar-two-action"
};

/** Load a fixture from the given route and wait until the mirrored ride renders. */
async function openMirror(
  page: Page,
  viewport: { width: number; height: number },
  route = "home"
): Promise<void> {
  await page.setViewportSize({ width: viewport.width, height: viewport.height });
  await page.goto(`/?route=${route}&fixture=cluster-mirror-ride`);
  await page.locator(SCREEN).waitFor({ state: "visible" });
  await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-cluster-role", "mirrored");
  await expect(page.locator("sb-screen-workout")).toContainText("10 min at 90 %");
}

// ---- auto-switch and the rendered mirrored ride -----------------------------

test("a member switches to the workout screen on its own and renders the running ride at every width", async ({
  page
}) => {
  test.setTimeout(60_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));

  for (const viewport of [PHONE_PORTRAIT, PHONE_LANDSCAPE, LAPTOP]) {
    await openMirror(page, viewport);
    const screen = page.locator("sb-screen-workout");
    await expect(screen).toContainText("203");
    await expect(screen).toContainText("218");
    await expect(screen.locator(".sb-scale-stepper__value").first()).toHaveText("100");
    await expect(screen.locator("sb-segmented-control").first()).toHaveAttribute("data-mode", "erg");
    if (viewport.width >= 1200) {
      await expect(page.locator(".sb-screen-workout__role")).toHaveText(
        "Mirrored · LP-XPS 15 leads"
      );
      await expect(page.locator("sb-ride-topbar h1")).toHaveText("Sweet Spot 3 × 10");
    } else {
      await expect(page.locator("sb-ride-header h1")).toHaveText("10 min at 90 %");
    }
  }
  expect(errors).toEqual([]);
});

test("a member already on the idle workout screen swaps to the mirrored ride in place", async ({
  page
}) => {
  await openMirror(page, PHONE_PORTRAIT, "workout");
  await expect(page.locator("sb-ride-header h1")).toHaveText("10 min at 90 %");
  await expect(page.locator("sb-screen-workout")).not.toContainText("No ride");
});

test("a mirrored paused ride renders the paused card on the phone and the laptop", async ({
  page
}) => {
  for (const viewport of [PHONE_PORTRAIT, LAPTOP]) {
    await page.setViewportSize({ width: viewport.width, height: viewport.height });
    await page.goto("/?route=home&fixture=cluster-mirror-ride-paused");
    await page.locator(SCREEN).waitFor({ state: "visible" });
    await expect(page.locator("sb-screen-workout")).toContainText("10 min at 90 %");
    await expect(page.locator("sb-screen-workout")).toContainText("20 % HOLD");
  }
});

// ---- a control press forwards and follows the ack ---------------------------

test("a control press on the mirrored member forwards to the host and follows the ack", async ({
  page
}) => {
  test.setTimeout(60_000);
  for (const viewport of [PHONE_PORTRAIT, LAPTOP]) {
    await openMirror(page, viewport);
    const screen = page.locator("sb-screen-workout");
    // Next advances the running block on the host's answer.
    await screen.locator("sb-bottom-bar-two-action .sb-bottom-bar-two-action__slot-secondary").click();
    await expect(screen.locator(".sb-ride-header h1, sb-ride-topbar h1").first()).toHaveText(
      viewport.width >= 1200 ? "Sweet Spot 3 × 10" : "Cool-down"
    );
    if (viewport.width < 1200) {
      await expect(screen).toContainText("Cool-down");
    }
    // Scale steps through the stepper and follows the resolved value (the
    // visible stepper: the wide topbar nests a hidden one).
    await screen.locator(".sb-scale-stepper__button-plus:visible").first().click();
    await expect(screen.locator(".sb-scale-stepper__value:visible").first()).toHaveText("101");
    // The mode switch forwards too: the resolved mode follows.
    await screen.locator("sb-segmented-control [data-option='sim']").first().click();
    await expect(screen.locator("sb-segmented-control").first()).toHaveAttribute("data-mode", "sim");
  }
});

// ---- finish lands on Home ---------------------------------------------------

test("the host's finish returns the mirrored member to Home", async ({ page }) => {
  test.setTimeout(60_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));

  for (const viewport of [PHONE_PORTRAIT, LAPTOP]) {
    await openMirror(page, viewport);
    if (viewport.width >= 1200) {
      await page.locator(".sb-ride-topbar__exit").click();
    } else {
      await page.evaluate(() => {
        document.querySelector("sb-app-shell")?.dispatchEvent(
          new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true })
        );
      });
    }
    const card = page.locator("sb-dialog-danger");
    await expect(card).toBeVisible();
    await card.locator("sb-button-primary").click();
    // The route reads `home`; the wide shell maps Home to the Workouts chooser.
    await expect(page.locator("sb-app-shell")).toHaveAttribute("route", "home");
    await page.locator("sb-app-shell .sb-app-shell__screen > *").first().waitFor({
      state: "visible"
    });
    await expect(page.locator("sb-screen-workout")).toHaveCount(0);
    await expect(page.locator("sb-screen-summary")).toHaveCount(0);
  }
  expect(errors).toEqual([]);
});

// ---- NFR-50: 0 px shift across repeated reads -------------------------------

test("the mirrored ride boxes do not shift across repeated cluster reads at either width", async ({
  page
}) => {
  test.setTimeout(60_000);
  await page.clock.install();
  for (const viewport of [PHONE_PORTRAIT, LAPTOP]) {
    await openMirror(page, viewport);
    const boxes = viewport.width >= 1200 ? WIDE_BOXES : COMPACT_BOXES;
    const before = await captureBoxes(page, boxes);
    // A renamed selector stores null and the box diff would pass vacuously:
    // every measured box must exist (issue 715).
    for (const name of Object.keys(boxes)) {
      expect(before[name], `selector for ${name} matched no element`).not.toBeNull();
    }
    if (viewport.width >= 1200) {
      expect(before.topbar).toMatchObject({ x: 0, y: 0, width: 1440, height: 64 });
    }
    await page.clock.runFor(2000);
    const after = await captureBoxes(page, boxes);
    for (const name of Object.keys(boxes)) {
      expect(after[name], `selector for ${name} matched no element`).not.toBeNull();
    }
    const movements = diffBoxes(before, after);
    expect(movements, formatMovements(`mirrored ride at ${viewport.width} px`, movements)).toEqual(
      []
    );
  }
});

// ---- NFR-63: the mirror fixture at the six widths ---------------------------

test("the mirrored ride holds the NFR-63 layout at all six widths", async ({ page }) => {
  test.setTimeout(120_000);
  await assertRouteAtSixWidths(page, "home", {
    fixture: "cluster-mirror-ride",
    // The home route auto-switches to the workout screen once the cluster
    // read carries the mirrored ride; wait for that attribute so the gate
    // measures the mirrored workout, not the transient home screen.
    readySelector: 'sb-screen-workout[data-cluster-role="mirrored"]'
  });
  // The last width (1920 px) is the wide composition: no violation there
  // either (the 1200 px small-control of issue 715 fails this gate).
  expect(await collectLayoutViolations(page)).toEqual([]);
});

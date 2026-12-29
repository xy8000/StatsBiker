// UI-14 — the notice surfaces of 04 Workout in the browser harness (PW-01,
// Q24 = Playwright mandatory; NTC-01, NTC-02, NTC-04, NFR-27, NFR-63).
//
// Runs over the BUILT ui/dist through `?route=workout&fixture=notice`: the
// notice fixture set raises one actionable, standing warning notice at the
// fixture's `elapsedMs` and clears it 8 s later, so the announcement dialog is
// open on load with the full 8 s on its caption and the standing row sits in
// the gauge's free lower band behind it.
//
// Proven in a real layout engine:
//   - the dialog card carries the two FIXED slots Pause then Sim, equal size,
//     44 px high, 8 px apart, and the caption "Clears itself in 8 s · logs
//     cleared automatically" (NTC-02, NTC-04) — the ERG case; the `sim-notice`
//     set proves the SIM case: the dialog and the rail draw the Pause slot
//     alone and no Sim control at all (NTC-04, NFR-30);
//   - NFR-27 box stability through the shared helper of e2e/layout.ts: the
//     gauge, the progress bar, the value rows, the control band and the action
//     bar keep their boxes while the dialog opens and closes (0 px movement);
//   - the workout route with a notice holds the NFR-63 layout at the six
//     widths (the screen card's route assertion of the harness).
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import {
  assertBoxesStable,
  assertRouteAtSixWidths,
  collectLayoutViolations
} from "./layout";

const ROUTE = "workout";
const NOTICE_FIXTURE = "notice";
const SCREEN = "sb-app-shell .sb-app-shell__screen > sb-screen-workout";
const PHONE = { width: 390, height: 844 };

/** The boxes NFR-27 measures behind the dialog: gauge, bar, value rows, band, bar. */
const BOXES = {
  gauge: ".sb-screen-workout__gauge-region",
  progress: "sb-zone-progress-bar",
  stats: ".sb-screen-workout__stats",
  band: ".sb-screen-workout__band",
  actions: "sb-screen-workout sb-bottom-bar-two-action"
} as const;

/** Load the ride with the standing notice raised: the dialog opens by itself. */
async function openNoticeScreen(page: Page): Promise<void> {
  await page.setViewportSize(PHONE);
  await page.goto(`/?route=${ROUTE}&fixture=${NOTICE_FIXTURE}`);
  await page.locator(SCREEN).waitFor({ state: "visible" });
  await expect(page.locator("sb-notice-dialog")).toBeVisible();
}

/** The rider's "not now": a tap on the scrim itself, outside the centred card. */
async function dismissWithScrimTap(page: Page): Promise<void> {
  await page.locator("sb-dialog-shell").click({ position: { x: 8, y: 8 } });
  await expect(page.locator("sb-dialog-shell")).toBeHidden();
}

test("the notice dialog carries two equal slots Pause then Sim and the 8 s caption", async ({ page }) => {
  await openNoticeScreen(page);

  await expect(page.locator(".sb-notice-dialog__title")).toHaveText("ERG target not taken");
  await expect(page.locator(".sb-notice-dialog__caption")).toHaveText(
    "Clears itself in 8 s · logs cleared automatically"
  );
  await expect(page.locator("sb-notice-dialog button")).toHaveCount(2);

  const pause = page.locator('.sb-notice-dialog__slot[data-slot="pause"]');
  const sim = page.locator('.sb-notice-dialog__slot[data-slot="sim"]');
  await expect(pause).toHaveText("Pause");
  await expect(sim).toHaveText("Sim");

  const pauseBox = await pause.boundingBox();
  const simBox = await sim.boundingBox();
  if (pauseBox === null || simBox === null) throw new Error("a notice slot has no box");
  // NTC-04: fixed order left to right, equal width, 44 px high, 8 px apart.
  expect(Math.round(pauseBox.width)).toBe(Math.round(simBox.width));
  expect(Math.round(pauseBox.height)).toBe(44);
  expect(Math.round(simBox.height)).toBe(44);
  expect(Math.round(pauseBox.y)).toBe(Math.round(simBox.y));
  expect(Math.round(simBox.x - (pauseBox.x + pauseBox.width))).toBe(8);
});

test("the SIM notice offers Pause alone: no Sim slot in the dialog or the rail (NTC-04, NFR-30)", async ({ page }) => {
  await page.setViewportSize(PHONE);
  await page.goto(`/?route=${ROUTE}&fixture=sim-notice`);
  await page.locator(SCREEN).waitFor({ state: "visible" });
  await expect(page.locator("sb-notice-dialog")).toBeVisible();

  // The core sends `actions: ["pause"]` for a notice raised in SIM: the body
  // says `Choose Pause.` and only the Pause slot exists.
  await expect(page.locator(".sb-notice-dialog__title")).toHaveText("Trainer connection lost");
  await expect(page.locator(".sb-notice-dialog__body")).toContainText("Choose Pause.");
  await expect(page.locator("sb-notice-dialog button")).toHaveCount(1);
  const pause = page.locator('.sb-notice-dialog__slot[data-slot="pause"]');
  await expect(pause).toHaveText("Pause");
  await expect(page.locator('.sb-notice-dialog__slot[data-slot="sim"]')).toHaveCount(0);

  const box = await pause.boundingBox();
  if (box === null) throw new Error("the pause slot has no box");
  // One slot takes the full width of the master's 44 px action row.
  expect(Math.round(box.height)).toBe(44);

  // The laptop rail draws the same slots: Pause up, no Sim.
  await page.setViewportSize({ width: 1920, height: 1080 });
  await expect(page.locator(".sb-screen-workout__rail-pause")).toBeVisible();
  await expect(page.locator(".sb-screen-workout__rail-sim")).toBeHidden();
});

test("opening and closing the notice dialog moves nothing behind it (NFR-27)", async ({ page }) => {
  await openNoticeScreen(page);

  // The rider dismisses the open announcement: the standing row stays in the
  // gauge's free lower band, the dialog is gone.
  await dismissWithScrimTap(page);
  await expect(page.locator("sb-notice")).toBeVisible();
  await expect(page.locator(".sb-notice__label")).toHaveText("ERG target not taken");

  // Resting state -> badge opens the running announcement -> scrim closes it:
  // every measured box stays where it was (the helper fails past 0.01 px).
  const result = await assertBoxesStable(
    page,
    BOXES,
    {
      open: async () => {
        await page.locator("sb-notice-badge button").click();
        await expect(page.locator("sb-notice-dialog")).toBeVisible();
      },
      close: async () => {
        await dismissWithScrimTap(page);
      }
    },
    "notice dialog over 04 Workout"
  );
  expect(result.before.gauge).not.toBeNull();
  expect(result.before.progress).not.toBeNull();
  expect(result.before.stats).not.toBeNull();
});

test("the workout route with a notice holds the NFR-63 layout at the six widths", async ({ page }) => {
  await assertRouteAtSixWidths(page, ROUTE, {
    fixture: NOTICE_FIXTURE,
    readySelector: SCREEN
  });
  // The last width of the gate (1920 px) is the wide composition: the notice
  // sits in the reserved rail (not the compact dialog) and the layout reports
  // no violation.
  const railNotice = page.locator(".sb-screen-workout__rail-notice");
  await expect(railNotice).toBeVisible();
  await expect(railNotice).toContainText("ERG target not taken");
  expect(await collectLayoutViolations(page)).toEqual([]);
});

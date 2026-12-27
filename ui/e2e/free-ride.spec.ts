// v0.1.7 free ride (WKT-26, LIVE-02, operator decision 2026-12-20; v0.1.8
// fix): the wide free ride draws the watts actually ridden in the normal
// chart composition (ChartPanel + RideGraph, no plan fill, no overview strip,
// no window switch, the playhead running with the ride time from 0:00) and
// switches SIM ↔ ERG with the same shared controls as a planned ride: the
// shared `<sb-stepper>` is the SIM gear 0..=9, and in ERG the
// manual watt target (step/value from the DTO) with the target read-out in
// the target position. Neither free-ride stepper shows a bounds line
// (operator report 2026-12-20: "25 bis 1500 Watt unten unter der Wattzahl —
// weg damit"), and the third stat cell is ELAPSED in both modes (the ride
// time was nowhere on the wide screen in SIM). The compact/phone screen keeps
// the greyed gauge (LIVE-01) and the same stepper in its band.
//
// Runs over the BUILT ui/dist through `?route=workout&fixture=free` — the
// free fixture set mirrors the core's SIM ↔ ERG switch, target and resistance
// so the poll agrees with every answer. The harness sits outside ui/src, so
// the token lint does not scan it — it still carries no colour literal and no
// custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations, SIX_WIDTHS, VIEWPORT_HEIGHT } from "./layout";

const WIDE = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };

async function openFreeRide(
  page: Page,
  viewport: { width: number; height: number }
): Promise<string[]> {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.setViewportSize(viewport);
  await page.goto("/?route=workout&fixture=free");
  await expect(page.locator("sb-screen-workout")).toBeVisible();
  await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-ride", "free");
  return errors;
}

test("wide: the free ride draws the ridden watts with a playhead, no plan strip or window switch, ELAPSED in the trio and no stepper bounds", async ({
  page
}) => {
  const errors = await openFreeRide(page, WIDE);
  await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-layout", "wide");

  // The normal chart composition: ChartPanel(Wide) + RideGraph; no overview
  // strip, no window switch, no plan fill — and the playhead marks the ride
  // time (12:41 at the right edge of its rolling window).
  const graph = page.locator("sb-screen-workout sb-chart-panel sb-ride-graph");
  await expect(graph).toBeVisible();
  await expect(graph).toHaveAttribute("data-mode", "free");
  await expect(graph).toHaveAttribute("data-window", "off");
  await expect(page.locator("sb-screen-workout sb-overview-strip")).toHaveCount(0);
  await expect(graph.locator(".sb-ride-graph__window")).toBeHidden();
  await expect(graph).toHaveAttribute("data-playhead", "100");
  const playhead = graph.locator(".sb-ride-graph__playhead");
  await expect(playhead).toBeVisible();
  const playheadBox = await playhead.boundingBox();
  expect(playheadBox?.width ?? 0).toBeLessThanOrEqual(3);
  expect(playheadBox?.height ?? 0).toBeGreaterThan(50);
  // ISSUE-275: two round markers ride on the playhead line at the live values
  // on the free ride too — power on the left axis (218 W on [0, 400] → 45.5 %),
  // heart rate on the right axis (142 bpm on the fixed [60, 200] → 41.43 %,
  // ISSUE-466).
  const powerMarker = graph.locator('.sb-ride-graph__marker[data-marker="power"]');
  const heartMarker = graph.locator('.sb-ride-graph__marker[data-marker="hr"]');
  await expect(powerMarker).toBeVisible();
  await expect(heartMarker).toBeVisible();
  await expect(powerMarker).toHaveAttribute("data-stale", "false");
  await expect(heartMarker).toHaveAttribute("data-stale", "false");
  expect(await powerMarker.evaluate((node) => (node as HTMLElement).style.top)).toBe("45.5%");
  expect(await heartMarker.evaluate((node) => (node as HTMLElement).style.top)).toBe("41.43%");
  const markerBox = await powerMarker.boundingBox();
  expect(Math.round(markerBox?.width ?? 0)).toBe(8);
  expect(Math.round(markerBox?.height ?? 0)).toBe(8);
  // The reserved notice rail band stays in the chart (NTC-02, NFR-27).
  await expect(graph.locator(".sb-ride-graph__band")).toBeVisible();

  // The same composition as a workout (#348): the topbar names the ride and
  // its mode line, the stats column carries the four cards — no StatTarget
  // before a watt target exists, and the CurrentBlock card with the ride name
  // and mode line, no duration, no zone, no progress fill.
  await expect(page.locator("sb-screen-workout sb-ride-topbar h1")).toHaveText(
    "Free ride · Manual resistance"
  );
  const stats = page.locator("sb-screen-workout .sb-screen-workout__wide-stats");
  await expect(stats.locator("sb-stat-power")).toBeVisible();
  await expect(stats.locator("sb-stat-trio")).toBeVisible();
  await expect(stats.locator("sb-stat-target")).toHaveCount(0);
  const current = stats.locator("sb-current-block");
  await expect(current).toBeVisible();
  await expect(current.locator(".sb-current-block__name")).toHaveText("Free ride");
  await expect(current.locator(".sb-current-block__sub")).toHaveText("Manual resistance");
  await expect(current.locator(".sb-current-block__duration")).toBeHidden();
  await expect(current.locator(".sb-current-block__progress")).toBeHidden();
  // No target exists: the delta line stays empty (#348 Befund A).
  await expect(stats.locator(".sb-stat-power__delta")).toHaveText("");

  // The plot is really drawn: the canvas fills a real box.
  const canvas = graph.locator("canvas").first();
  await expect(canvas).toBeVisible();
  const box = await canvas.boundingBox();
  expect(box?.width ?? 0).toBeGreaterThan(400);
  expect(box?.height ?? 0).toBeGreaterThan(200);

  // SIM: the third stat cell is the elapsed ride time (the ride time had no
  // place on the wide screen before — operator report 2026-12-20); the footer
  // carries the shared Stepper as the resistance control, and no scale
  // stepper exists.
  const trio = page.locator("sb-screen-workout .sb-screen-workout__wide-trio");
  await expect(trio.locator('[data-cell="2"] .sb-stat-trio__label')).toHaveText("ELAPSED");
  await expect(trio.locator('[data-cell="2"] .sb-stat-trio__value')).toHaveText("12:41");
  await expect(trio.locator('[data-cell="2"] .sb-stat-trio__sub')).toHaveText("min");
  await expect(
    page.locator("sb-screen-workout .sb-screen-workout__wide-stats")
  ).toContainText("ELAPSED");
  // No scale control on a free ride: the topbar's contract slot stays hidden
  // and the footer's slot carries the free ride's stepper.
  await expect(page.locator("sb-screen-workout .sb-ride-topbar__scale")).toBeHidden();
  await expect(
    page.locator("sb-screen-workout .sb-screen-workout__wide-bar sb-scale-stepper")
  ).toHaveCount(0);
  const stepper = page.locator("sb-screen-workout .sb-screen-workout__wide-bar sb-stepper");
  await expect(stepper).toBeVisible();
  // Issue 349: no label line above the gear stepper — the same 44 px box as
  // the ERG watt stepper; the unit `/ 9` stays inline.
  await expect(stepper.locator(".sb-stepper__label")).toBeHidden();
  await expect(stepper.locator(".sb-stepper__value")).toHaveText("3");
  await expect(stepper.locator(".sb-stepper__unit")).toHaveText("/ 9");
  const gearBox = await stepper.boundingBox();
  expect(Math.round(gearBox?.width ?? 0)).toBe(190);
  expect(Math.round(gearBox?.height ?? 0)).toBe(44);
  // The subject stays in the controls' accessible names.
  await expect(stepper.locator(".sb-stepper__button-plus")).toHaveAttribute(
    "aria-label",
    "Increase RESISTANCE"
  );
  // No bounds line under the resistance stepper (operator report 2026-12-20).
  await expect(stepper.locator(".sb-stepper__bounds")).toBeHidden();
  await expect(stepper).not.toContainText("0 – 100 %");
  await expect(page.locator("sb-screen-workout .sb-screen-workout__wide-bar")).not.toContainText(
    "0 – 100 %"
  );

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("wide free ride at 1440", violations)).toEqual([]);

  // The stepper writes the gear through `set_gear`; the fixture
  // answers the new snapshot and the screen follows the DTO. The elapsed cell
  // keeps ticking with the ride clock, not with the resistance.
  await stepper.locator(".sb-stepper__button-plus").click();
  await expect(stepper.locator(".sb-stepper__value")).toHaveText("4");
  await expect(trio.locator('[data-cell="2"] .sb-stat-trio__label')).toHaveText("ELAPSED");
  await expect(trio.locator('[data-cell="2"] .sb-stat-trio__value')).toHaveText("12:41");
  await expect(stepper).not.toContainText("0 – 100 %");

  expect(errors).toEqual([]);
});

test("wide: switching the free ride to ERG shows the watt-target stepper and the target cell; the graph stays", async ({
  page
}) => {
  const errors = await openFreeRide(page, WIDE);

  const modeSwitch = page.locator("sb-screen-workout sb-segmented-control");
  await expect(modeSwitch).toHaveAttribute("data-mode", "sim");
  await modeSwitch.locator('[data-option="erg"]').click();
  await expect(modeSwitch).toHaveAttribute("data-mode", "erg");

  // The graph stays the plan-less live watt graph, with its playhead.
  const graph = page.locator("sb-screen-workout sb-chart-panel sb-ride-graph");
  await expect(graph).toHaveAttribute("data-mode", "free");
  await expect(graph).toHaveAttribute("data-playhead", "100");
  await expect(graph.locator(".sb-ride-graph__playhead")).toBeVisible();

  // The manual target takes the planned target position; the third cell is
  // the elapsed time in ERG too.
  const target = page.locator("sb-screen-workout .sb-screen-workout__wide-target");
  await expect(target.locator(".sb-stat-target__label")).toHaveText("TARGET · ENFORCED IN ERG");
  await expect(target.locator(".sb-stat-target__value")).toHaveText("225 W");
  await expect(target.locator(".sb-stat-target__zone")).toBeHidden();
  // The delta line reads against the manual target, plain watts (218 - 225).
  await expect(
    page.locator("sb-screen-workout .sb-screen-workout__wide-power .sb-stat-power__delta")
  ).toHaveText("−7 W");
  const current = page.locator("sb-screen-workout .sb-screen-workout__wide-current");
  await expect(current.locator(".sb-current-block__name")).toHaveText("Free ride");
  await expect(current.locator(".sb-current-block__sub")).toHaveText("Manual target");
  await expect(page.locator("sb-screen-workout sb-ride-topbar h1")).toHaveText(
    "Free ride · Manual target"
  );
  const trio = page.locator("sb-screen-workout .sb-screen-workout__wide-trio");
  await expect(trio.locator('[data-cell="2"] .sb-stat-trio__label')).toHaveText("ELAPSED");
  await expect(trio.locator('[data-cell="2"] .sb-stat-trio__value')).toHaveText("12:41");

  // The footer's shared Stepper is the watt target: step and value from the
  // DTO, value from the DTO — the first SIM → ERG switch opened at the ride's
  // effective FTP (225 W) — and no bounds line under it.
  const stepper = page.locator("sb-screen-workout .sb-screen-workout__wide-bar sb-stepper");
  await expect(stepper.locator(".sb-stepper__label")).toBeHidden();
  await expect(stepper.locator(".sb-stepper__value")).toHaveText("225");
  await expect(stepper.locator(".sb-stepper__unit")).toHaveText("W");
  await expect(stepper.locator(".sb-stepper__bounds")).toBeHidden();
  await expect(stepper).not.toContainText("25 – 1500 W");
  await expect(page.locator("sb-screen-workout .sb-screen-workout__wide-bar")).not.toContainText(
    "25 – 1500 W"
  );
  // Issue 349: the ERG watt stepper is the 190 × 44 box the SIM gear stepper
  // takes — the same slot, the same height, the same top edge.
  const ergBox = await stepper.boundingBox();
  expect(Math.round(ergBox?.width ?? 0)).toBe(190);
  expect(Math.round(ergBox?.height ?? 0)).toBe(44);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("wide free ride ERG at 1440", violations)).toEqual([]);

  await stepper.locator(".sb-stepper__button-plus").click();
  await expect(stepper.locator(".sb-stepper__value")).toHaveText("230");
  await expect(target.locator(".sb-stat-target__value")).toHaveText("230 W");

  // Back to SIM: the resistance stepper returns; the target is kept as a
  // reference and stays as the StatTarget cell (NOT ENFORCED, #348) with the
  // delta line; the trio stays ELAPSED.
  await modeSwitch.locator('[data-option="sim"]').click();
  await expect(modeSwitch).toHaveAttribute("data-mode", "sim");
  await expect(stepper.locator(".sb-stepper__label")).toBeHidden();
  await expect(stepper.locator(".sb-stepper__unit")).toHaveText("/ 9");
  await expect(stepper.locator(".sb-stepper__value")).toHaveText("3");
  await expect(stepper.locator(".sb-stepper__bounds")).toBeHidden();
  await expect(trio.locator('[data-cell="2"] .sb-stat-trio__label')).toHaveText("ELAPSED");
  await expect(trio.locator('[data-cell="2"] .sb-stat-trio__value')).toHaveText("12:41");
  await expect(target.locator(".sb-stat-target__label")).toHaveText("TARGET · NOT ENFORCED");
  await expect(target.locator(".sb-stat-target__value")).toHaveText("230 W");
  await expect(target.locator(".sb-stat-target__zone")).toBeHidden();
  await expect(
    page.locator("sb-screen-workout .sb-screen-workout__wide-power .sb-stat-power__delta")
  ).toHaveText("−12 W");
  await expect(current.locator(".sb-current-block__sub")).toHaveText("Manual resistance");
  await expect(page.locator("sb-screen-workout sb-ride-topbar h1")).toHaveText(
    "Free ride · Manual resistance"
  );

  expect(errors).toEqual([]);
});

test("phone: the free ride keeps the greyed gauge and the same shared stepper in its band", async ({
  page
}) => {
  const errors = await openFreeRide(page, PHONE);

  await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-layout", "compact");
  await expect(page.locator("sb-screen-workout sb-gauge")).toHaveAttribute("greyed", "");
  await expect(page.locator("sb-screen-workout sb-ride-graph")).toHaveCount(0);
  await expect(page.locator("sb-screen-workout sb-scale-stepper")).toHaveCount(0);

  const stepper = page.locator("sb-screen-workout sb-stepper");
  await expect(stepper).toBeVisible();
  await expect(stepper.locator(".sb-stepper__label")).toBeHidden();
  await expect(stepper.locator(".sb-stepper__value")).toHaveText("3");
  await expect(stepper.locator(".sb-stepper__unit")).toHaveText("/ 9");
  await expect(stepper.locator(".sb-stepper__bounds")).toBeHidden();
  await expect(stepper).not.toContainText("0 – 100 %");
  // Issue 349: the 44 px box and the 56 px band the ERG watt stepper takes.
  const band = page.locator("sb-screen-workout .sb-screen-workout__band");
  const simStepperBox = await stepper.boundingBox();
  expect(Math.round(simStepperBox?.width ?? 0)).toBe(190);
  expect(Math.round(simStepperBox?.height ?? 0)).toBe(44);
  const simBandBox = await band.boundingBox();
  expect(Math.round(simBandBox?.height ?? 0)).toBe(56);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("phone free ride at 390", violations)).toEqual([]);

  // ERG on the phone: the watt-target stepper with the target read-out beside
  // it in the band; the layout still holds at 390 × 844. With the manual
  // target the gauge is the live instrument (band from live.toleranceW,
  // max(10, 5 % of 225 W) = 11 W; #348).
  const gauge = page.locator("sb-screen-workout sb-gauge");
  await page.locator('sb-screen-workout sb-segmented-control [data-option="erg"]').click();
  await expect(
    page.locator("sb-screen-workout sb-segmented-control")
  ).toHaveAttribute("data-mode", "erg");
  await expect(stepper.locator(".sb-stepper__unit")).toHaveText("W");
  await expect(stepper.locator(".sb-stepper__value")).toHaveText("225");
  await expect(stepper.locator(".sb-stepper__button-plus")).toHaveAttribute(
    "aria-label",
    "Increase POWER"
  );
  await expect(page.locator("sb-screen-workout .sb-screen-workout__target-value")).toHaveText(
    "225 W"
  );
  await expect(page.locator("sb-screen-workout .sb-screen-workout__target-label")).toHaveText(
    "TARGET · ENFORCED IN ERG"
  );
  await expect(gauge).not.toHaveAttribute("greyed", "");
  await expect(gauge).toHaveAttribute("target-w", "225");
  await expect(gauge).toHaveAttribute("tolerance-w", "11");

  const ergViolations = await collectLayoutViolations(page);
  expect(ergViolations, formatViolations("phone free ride ERG at 390", ergViolations)).toEqual([]);
  // Issue 349: the watt stepper takes the same 44 px box and the band keeps
  // its 56 px — switching SIM ↔ ERG moves neither the stepper nor the band.
  const ergStepperBox = await stepper.boundingBox();
  expect(Math.round(ergStepperBox?.width ?? 0)).toBe(190);
  expect(Math.round(ergStepperBox?.height ?? 0)).toBe(44);
  expect(Math.round(ergStepperBox?.y ?? 0)).toBe(Math.round(simStepperBox?.y ?? 0));
  const ergBandBox = await band.boundingBox();
  expect(Math.round(ergBandBox?.height ?? 0)).toBe(56);
  expect(Math.round(ergBandBox?.y ?? 0)).toBe(Math.round(simBandBox?.y ?? 0));

  expect(errors).toEqual([]);
});

test("wide: the SIM gear stepper and the ERG watt stepper are one box (issue 349)", async ({
  page
}) => {
  const errors = await openFreeRide(page, WIDE);

  const stepper = page.locator("sb-screen-workout .sb-screen-workout__wide-bar sb-stepper");
  await expect(stepper).toBeVisible();
  await expect(stepper.locator(".sb-stepper__unit")).toHaveText("/ 9");
  await expect(stepper.locator(".sb-stepper__label")).toBeHidden();
  const simBox = await stepper.boundingBox();
  expect(Math.round(simBox?.width ?? 0)).toBe(190);
  expect(Math.round(simBox?.height ?? 0)).toBe(44);

  await page.locator('sb-screen-workout sb-segmented-control [data-option="erg"]').click();
  await expect(
    page.locator("sb-screen-workout sb-segmented-control")
  ).toHaveAttribute("data-mode", "erg");
  await expect(stepper.locator(".sb-stepper__unit")).toHaveText("W");
  await expect(stepper.locator(".sb-stepper__label")).toBeHidden();
  await expect(stepper.locator(".sb-stepper__button-plus")).toHaveAttribute(
    "aria-label",
    "Increase POWER"
  );
  const ergBox = await stepper.boundingBox();
  // Same slot, same box, same top edge — the mode switch moves nothing.
  expect(Math.round(ergBox?.width ?? 0)).toBe(Math.round(simBox?.width ?? 1));
  expect(Math.round(ergBox?.height ?? 0)).toBe(Math.round(simBox?.height ?? 1));
  expect(Math.round(ergBox?.y ?? 0)).toBe(Math.round(simBox?.y ?? 1));

  expect(errors).toEqual([]);
});

test("free ride holds the six NFR-63 widths in SIM and in ERG (issue 349)", async ({ page }) => {
  for (const width of SIX_WIDTHS) {
    await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
    await page.goto("/?route=workout&fixture=free");
    await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-ride", "free");
    const simViolations = await collectLayoutViolations(page);
    expect(
      simViolations,
      formatViolations(`free ride SIM at ${width}`, simViolations)
    ).toEqual([]);

    await page.locator('sb-screen-workout sb-segmented-control [data-option="erg"]').click();
    await expect(
      page.locator("sb-screen-workout sb-segmented-control")
    ).toHaveAttribute("data-mode", "erg");
    await expect(page.locator("sb-screen-workout .sb-stepper__unit")).toHaveText("W");
    const ergViolations = await collectLayoutViolations(page);
    expect(
      ergViolations,
      formatViolations(`free ride ERG at ${width}`, ergViolations)
    ).toEqual([]);
  }
});

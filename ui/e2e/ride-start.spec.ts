// v0.1.7 Ride-start design pass (operator report 2026-12-20): "wo befinde
// ich mich auf der Ride-Seite, und dann kann ich Workout oder Freeride
// waehlen — das sieht fuer mich ein bisschen unpassend aus".
//
// Runs over the BUILT ui/dist through the `?route=rideStart&fixture=default`
// harness:
//   - compact (390 px): the phone header carries `Ride` + the one-line
//     subtitle, the two choice cards stack in one column and the ride tab bar
//     is active;
//   - wide (1200 / 1440 px): the LaptopShell header carries `Ride` + the same
//     subtitle, the rail marks Ride active and the two choice cards sit side
//     by side as two equal columns of the 1152 content column (Settings card
//     geometry);
//   - the three NFR-63 layout conditions hold at every width.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const SUBTITLE = "Choose a workout or ride freely.";

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

async function cardBoxes(page: Page): Promise<Box[]> {
  return page.locator(".sb-screen-ride-start__option").evaluateAll((nodes) =>
    nodes.map((node) => {
      const rect = node.getBoundingClientRect();
      return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
    })
  );
}

test("compact 390: Ride header with subtitle, two stacked choice cards and the ride tab", async ({
  page
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=rideStart&fixture=default");

  const screen = page.locator("sb-screen-ride-start");
  await expect(screen).toBeVisible();
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Ride");
  await expect(screen.locator(".sb-screen-ride-start__intro")).toHaveText(SUBTITLE);
  await expect(screen.locator(".sb-screen-header-phone__subtitle")).toBeHidden();
  await expect(screen.locator(".sb-tab-bar__slot[data-item='ride']")).toHaveAttribute(
    "aria-current",
    "page"
  );

  await expect(screen.locator(".sb-screen-ride-start__option")).toHaveCount(2);
  await expect(
    screen.locator(".sb-screen-ride-start__option[data-option='chooseWorkout'] h2")
  ).toHaveText("Workout");
  await expect(
    screen.locator(".sb-screen-ride-start__option[data-option='freeRide'] h2")
  ).toHaveText("Free ride");
  await expect(screen.getByRole("button", { name: "Choose workout" })).toBeVisible();
  await expect(screen.getByRole("button", { name: "Free ride" })).toBeVisible();

  const cards = await cardBoxes(page);
  expect(cards).toHaveLength(2);
  // One column: the free-ride card sits below the workout card.
  expect(cards[1]!.y).toBeGreaterThan(cards[0]!.y);
  expect(Math.abs(cards[0]!.width - cards[1]!.width)).toBeLessThanOrEqual(1);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("rideStart at 390", violations)).toEqual([]);
});

for (const width of [1200, 1440] as const) {
  test(`wide ${width}: LaptopShell header subtitle and two equal choice cards`, async ({
    page
  }) => {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/?route=rideStart&fixture=default");

    const shell = page.locator("sb-laptop-shell");
    await expect(shell).toBeVisible();
    await expect(shell.locator("sb-screen-ride-start")).toBeVisible();
    await expect(shell.locator("sb-screen-header h1")).toHaveText("Ride");
    await expect(shell.locator(".sb-screen-header__subtitle")).toHaveText(SUBTITLE);
    await expect(shell.locator(".sb-screen-ride-start__intro")).toBeHidden();
    await expect(
      shell.locator(".sb-nav-rail__button[data-item='ride']")
    ).toHaveAttribute("aria-current", "page");

    // The phone chrome is not drawn in wide mode.
    await expect(shell.locator("sb-screen-header-phone")).toHaveCount(0);
    await expect(shell.locator("sb-tab-bar")).toHaveCount(0);

    const cards = await cardBoxes(page);
    expect(cards).toHaveLength(2);
    // Two equal columns side by side, one shared top edge and height.
    expect(cards[1]!.x).toBeGreaterThan(cards[0]!.x + cards[0]!.width);
    expect(Math.abs(cards[0]!.y - cards[1]!.y)).toBeLessThanOrEqual(1);
    expect(Math.abs(cards[0]!.width - cards[1]!.width)).toBeLessThanOrEqual(1);
    expect(Math.abs(cards[0]!.height - cards[1]!.height)).toBeLessThanOrEqual(1);
    // The grid fills the wide 1152 content column (2 x 568 + 16 gap at 1440).
    const options = await page.locator(".sb-screen-ride-start__options").boundingBox();
    if (options === null) throw new Error("options grid has no box");
    expect(Math.round(options.width)).toBeLessThanOrEqual(1152);
    expect(Math.round(options.width)).toBeGreaterThan(1000);

    // Both option buttons reach the 44 px analysis target floor.
    const buttons = page.locator(".sb-screen-ride-start__option-action > *");
    await expect(buttons).toHaveCount(2);
    const heights = await buttons.evaluateAll((nodes) =>
      nodes.map((node) => Math.round(node.getBoundingClientRect().height))
    );
    for (const height of heights) expect(height).toBeGreaterThanOrEqual(44);

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`rideStart at ${width}`, violations)).toEqual([]);
  });
}

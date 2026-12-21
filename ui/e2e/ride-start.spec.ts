// v0.1.7 Ride-start design pass (operator report 2026-12-20): "wo befinde
// ich mich auf der Ride-Seite, und dann kann ich Workout oder Freeride
// waehlen — das sieht fuer mich ein bisschen unpassend aus".
// v0.1.8 (operator report 2026-12-20): no gutter at the sides — the option
// cards run edge to edge from the rail to the window edge at every width; the
// free-ride start step draws the same full-width card instead of the old
// narrow centred column, and its countdown figure is centred in its card.
//
// Runs over the BUILT ui/dist through the `?route=rideStart&fixture=default`
// harness:
//   - compact (390 px): the phone header carries `Ride` + the one-line
//     subtitle, the two choice cards stack in one column and the ride tab bar
//     is active;
//   - wide (1200 / 1440 / 1920 px): the LaptopShell header carries `Ride` +
//     the same subtitle, the rail marks Ride active and the two choice cards
//     sit side by side as two equal columns edge to edge (rail edge to window
//     edge, 16 px gap, shared .sb-option-card geometry);
//   - the three NFR-63 layout conditions hold at every width.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const SUBTITLE = "Choose a workout or ride freely.";
const CARD_GAP_PX = 16;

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

/** The rail's right edge and the viewport width — the full-bleed bounds. */
async function edgeBounds(
  page: Page
): Promise<{ left: number; right: number }> {
  const rail = await page.locator("sb-nav-rail").boundingBox();
  if (rail === null) throw new Error("nav rail has no box");
  const viewport = page.viewportSize();
  if (viewport === null) throw new Error("no viewport size");
  return { left: rail.x + rail.width, right: viewport.width };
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

for (const width of [1200, 1440, 1920] as const) {
  test(`wide ${width}: LaptopShell header subtitle and two equal choice cards edge to edge`, async ({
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
    // v0.1.8: the grid runs edge to edge — rail edge to window edge, 0 px
    // gutter (also at 1920), the 16 px gap between the two cards stays.
    const bounds = await edgeBounds(page);
    const options = await page.locator(".sb-screen-ride-start__options").boundingBox();
    if (options === null) throw new Error("options grid has no box");
    expect(Math.abs(options.x - bounds.left)).toBeLessThanOrEqual(1);
    expect(Math.abs(options.x + options.width - bounds.right)).toBeLessThanOrEqual(1);
    expect(Math.abs(cards[0]!.x - bounds.left)).toBeLessThanOrEqual(1);
    expect(
      Math.abs(cards[1]!.x + cards[1]!.width - bounds.right)
    ).toBeLessThanOrEqual(1);
    expect(
      Math.round(cards[1]!.x - (cards[0]!.x + cards[0]!.width))
    ).toBe(CARD_GAP_PX);
    // Both cards carry the shared .sb-option-card look.
    await expect(shell.locator(".sb-screen-ride-start__option.sb-option-card")).toHaveCount(2);

    // ISSUE-257: the bleed comes from the shell (data-bleed on the content
    // slot) — the cards sit inside the content scrollport with zero inner
    // overflow (the old negative margin clipped the left 24 px outside it).
    const content = await page
      .locator("sb-laptop-shell .sb-laptop-shell__content")
      .evaluate((node) => {
        const element = node as HTMLElement;
        const rect = element.getBoundingClientRect();
        return {
          bleed: element.getAttribute("data-bleed"),
          x: rect.x,
          right: rect.right,
          scrollWidth: element.scrollWidth,
          clientWidth: element.clientWidth
        };
      });
    expect(content.bleed).toBe("true");
    expect(content.scrollWidth).toBe(content.clientWidth);
    expect(Math.abs(cards[0]!.x - content.x)).toBeLessThanOrEqual(1);
    expect(Math.abs(cards[1]!.x + cards[1]!.width - content.right)).toBeLessThanOrEqual(1);

    // Both option buttons reach the 44 px analysis target floor.
    const buttons = page.locator(".sb-option-card__action > *");
    await expect(buttons).toHaveCount(2);
    const heights = await buttons.evaluateAll((nodes) =>
      nodes.map((node) => Math.round(node.getBoundingClientRect().height))
    );
    for (const height of heights) expect(height).toBeGreaterThanOrEqual(44);

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`rideStart at ${width}`, violations)).toEqual([]);
  });
}

test("wide 1440: free-ride start draws the same full-width card and centres the countdown figure", async ({
  page
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=freeRideStart&fixture=default");

  const screen = page.locator("sb-screen-free-ride-start");
  await expect(screen).toBeVisible();
  const card = screen.locator(".sb-screen-free-ride-start__card");
  await expect(card).toBeVisible();
  await expect(card).toHaveClass(/\bsb-option-card\b/);
  await expect(card.locator("h2")).toHaveText("Free ride");
  await expect(card.locator(".sb-screen-free-ride-start__mode")).toHaveText(
    "Free ride · Manual resistance"
  );
  await expect(card.locator(".sb-screen-free-ride-start__hint")).toBeVisible();

  // One card from the rail edge to the window edge (the old 480 px column is
  // gone) with the Start primary across the card's content width.
  const bounds = await edgeBounds(page);
  const cardBox = await card.boundingBox();
  if (cardBox === null) throw new Error("free-ride card has no box");
  expect(Math.abs(cardBox.x - bounds.left)).toBeLessThanOrEqual(1);
  expect(Math.abs(cardBox.x + cardBox.width - bounds.right)).toBeLessThanOrEqual(1);
  // ISSUE-257: the card sits inside the bleed content scrollport with zero
  // inner overflow (no negative margin clipping the left edge).
  const content = await page
    .locator("sb-laptop-shell .sb-laptop-shell__content")
    .evaluate((node) => {
      const element = node as HTMLElement;
      const rect = element.getBoundingClientRect();
      return {
        bleed: element.getAttribute("data-bleed"),
        x: rect.x,
        right: rect.right,
        scrollWidth: element.scrollWidth,
        clientWidth: element.clientWidth
      };
    });
  expect(content.bleed).toBe("true");
  expect(content.scrollWidth).toBe(content.clientWidth);
  expect(Math.abs(cardBox.x - content.x)).toBeLessThanOrEqual(1);
  expect(Math.abs(cardBox.x + cardBox.width - content.right)).toBeLessThanOrEqual(1);
  const start = card.getByRole("button", { name: "Start" });
  const startBox = await start.boundingBox();
  if (startBox === null) throw new Error("Start button has no box");
  // 16 px card inset on both sides (space-4) plus the card's 1 px border.
  expect(Math.abs(startBox.width - (cardBox.width - 34))).toBeLessThanOrEqual(1);
  expect(startBox.height).toBeGreaterThanOrEqual(44);

  // Start shows the countdown; the figure's text is centred in its card.
  await start.click();
  const countdown = card.locator(".sb-lead-in-countdown");
  await expect(countdown).toBeVisible();
  await expect(countdown.locator(".sb-lead-in-countdown__figure")).toHaveText("5");
  const centres = await countdown.evaluate((node) => {
    const countdownEl = node as HTMLElement;
    const figure = countdownEl.querySelector<HTMLElement>(".sb-lead-in-countdown__figure");
    if (figure === null) return null;
    const cardRect = countdownEl.getBoundingClientRect();
    const range = document.createRange();
    range.selectNodeContents(figure);
    const textRect = range.getBoundingClientRect();
    return {
      cardCenter: cardRect.left + cardRect.width / 2,
      textCenter: textRect.left + textRect.width / 2,
      textAlign: getComputedStyle(figure).textAlign
    };
  });
  if (centres === null) throw new Error("countdown figure missing");
  expect(centres.textAlign).toBe("center");
  expect(Math.abs(centres.cardCenter - centres.textCenter)).toBeLessThanOrEqual(1);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("freeRideStart at 1440", violations)).toEqual([]);
});

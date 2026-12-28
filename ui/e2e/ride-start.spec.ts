// v0.1.7 Ride-start design pass (operator report 2026-12-20): "wo befinde
// ich mich auf der Ride-Seite, und dann kann ich Workout oder Freeride
// waehlen — das sieht fuer mich ein bisschen unpassend aus".
// v0.1.8 (operator report 2026-12-20): no gutter at the sides — the option
// cards run edge to edge from the rail to the window edge at every width; the
// free-ride start step draws the same full-width card instead of the old
// narrow centred column, and its countdown figure is centred in its card.
// ISSUE-267 (operator decision 2026-12-21): the page gutter is binding for
// every page — the bleed is gone, the cards start and end on the 24 px gutter
// inside the shell content slot (rail edge + 24, window edge − 24).
//
// Runs over the BUILT ui/dist through the `?route=rideStart&fixture=default`
// harness:
//   - compact (390 px): the phone header carries `Ride` + the one-line
//     subtitle, the two choice cards stack in one column and the ride tab bar
//     is active;
//   - wide (1200 / 1440 / 1920 px): the LaptopShell header carries `Ride` +
//     the same subtitle, the rail marks Ride active and the two choice cards
//     sit side by side as two equal columns filling the content column
//     (24 px page gutter at each side, 16 px gap, shared .sb-option-card);
//   - the three NFR-63 layout conditions hold at every width.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const SUBTITLE = "Choose a workout or ride freely.";
const CARD_GAP_PX = 16;
/** The wide page gutter: the LaptopShell content slot's 24 px inline inset. */
const PAGE_GUTTER_PX = 24;
/** The card content inset: both 1 px borders + both space-4 (16 px) paddings. */
const CARD_INSET_PX = 34;

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Each option card's outer box and its one contract action button. */
async function cardActionBoxes(
  page: Page
): Promise<{ card: Box; button: Box }[]> {
  return page.locator(".sb-screen-ride-start__option").evaluateAll((nodes) =>
    nodes.map((node) => {
      const card = node.getBoundingClientRect();
      const button = node.querySelector<HTMLElement>(
        ".sb-option-card__action > *"
      );
      if (button === null) throw new Error("option card has no action button");
      const rect = button.getBoundingClientRect();
      return {
        card: { x: card.x, y: card.y, width: card.width, height: card.height },
        button: { x: rect.x, y: rect.y, width: rect.width, height: rect.height }
      };
    })
  );
}

/** Issue 511 finding 4: the card's one button spans the card's content width
 * (the card box minus its two 1 px borders and its two space-4 paddings). */
function expectActionFillsCard(
  pairs: { card: Box; button: Box }[],
  label: string
): void {
  expect(pairs, label).toHaveLength(2);
  for (const { card, button } of pairs) {
    expect(
      Math.abs(button.width - (card.width - CARD_INSET_PX)),
      `${label}: button ${button.width} vs card ${card.width}`
    ).toBeLessThanOrEqual(1);
    expect(
      Math.abs(button.x - (card.x + CARD_INSET_PX / 2)),
      `${label}: button inset`
    ).toBeLessThanOrEqual(1);
  }
}

async function cardBoxes(page: Page): Promise<Box[]> {
  return page.locator(".sb-screen-ride-start__option").evaluateAll((nodes) =>
    nodes.map((node) => {
      const rect = node.getBoundingClientRect();
      return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
    })
  );
}

/** The main column's bounds: the rail's right edge (or 0 on compact) and
 * the viewport width. */
async function columnBounds(
  page: Page
): Promise<{ left: number; right: number }> {
  const viewport = page.viewportSize();
  if (viewport === null) throw new Error("no viewport size");
  const rail = await page.locator("sb-nav-rail").boundingBox();
  if (rail === null) return { left: 0, right: viewport.width };
  return { left: rail.x + rail.width, right: viewport.width };
}

/** The content slot of the LaptopShell: where the screen is measured. */
async function contentSlot(
  page: Page
): Promise<{ x: number; right: number; scrollWidth: number; clientWidth: number }> {
  return page.locator("sb-laptop-shell .sb-laptop-shell__content").evaluate((node) => {
    const element = node as HTMLElement;
    const rect = element.getBoundingClientRect();
    return {
      x: rect.x,
      right: rect.right,
      scrollWidth: element.scrollWidth,
      clientWidth: element.clientWidth
    };
  });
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
  // Issue 511 finding 4: both card buttons span the card's content width.
  expectActionFillsCard(await cardActionBoxes(page), "rideStart at 390");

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
    // ISSUE-267: the cards keep the page gutter — the shell content slot owns
    // the 24 px inset at the rail edge and the window edge, the 16 px gap
    // between the two cards stays, and the content slot has no inner overflow.
    const bounds = await columnBounds(page);
    const options = await page.locator(".sb-screen-ride-start__options").boundingBox();
    if (options === null) throw new Error("options grid has no box");
    expect(Math.abs(options.x - (bounds.left + PAGE_GUTTER_PX))).toBeLessThanOrEqual(1);
    expect(
      Math.abs(options.x + options.width - (bounds.right - PAGE_GUTTER_PX))
    ).toBeLessThanOrEqual(1);
    expect(Math.abs(cards[0]!.x - (bounds.left + PAGE_GUTTER_PX))).toBeLessThanOrEqual(1);
    expect(
      Math.abs(cards[1]!.x + cards[1]!.width - (bounds.right - PAGE_GUTTER_PX))
    ).toBeLessThanOrEqual(1);
    expect(
      Math.round(cards[1]!.x - (cards[0]!.x + cards[0]!.width))
    ).toBe(CARD_GAP_PX);
    // Both cards carry the shared .sb-option-card look.
    await expect(shell.locator(".sb-screen-ride-start__option.sb-option-card")).toHaveCount(2);
    // Issue 511 finding 4: both card buttons span their card's content width.
    expectActionFillsCard(await cardActionBoxes(page), `rideStart at ${width}`);

    // The shell keeps its one content slot as the gutter owner: no bleed flag
    // on the shell or the slot any more, and the cards sit inside the content
    // scrollport with zero inner overflow.
    const content = await contentSlot(page);
    expect(await shell.getAttribute("bleed")).toBeNull();
    const contentBleed = await page
      .locator("sb-laptop-shell .sb-laptop-shell__content")
      .evaluate((node) => (node as HTMLElement).getAttribute("data-bleed"));
    expect(contentBleed).toBeNull();
    expect(content.scrollWidth).toBe(content.clientWidth);
    expect(Math.abs(cards[0]!.x - (content.x + PAGE_GUTTER_PX))).toBeLessThanOrEqual(1);
    expect(
      Math.abs(cards[1]!.x + cards[1]!.width - (content.right - PAGE_GUTTER_PX))
    ).toBeLessThanOrEqual(1);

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

  // One card filling the content column on the 24 px page gutter (ISSUE-267;
  // the old 480 px column and the v0.1.8 bleed are gone) with the Start
  // primary across the card's content width.
  const bounds = await columnBounds(page);
  const cardBox = await card.boundingBox();
  if (cardBox === null) throw new Error("free-ride card has no box");
  expect(Math.abs(cardBox.x - (bounds.left + PAGE_GUTTER_PX))).toBeLessThanOrEqual(1);
  expect(
    Math.abs(cardBox.x + cardBox.width - (bounds.right - PAGE_GUTTER_PX))
  ).toBeLessThanOrEqual(1);
  // The card sits inside the shell content scrollport with zero inner
  // overflow and no bleed flag any more.
  const content = await contentSlot(page);
  expect(
    await page
      .locator("sb-laptop-shell .sb-laptop-shell__content")
      .evaluate((node) => (node as HTMLElement).getAttribute("data-bleed"))
  ).toBeNull();
  expect(content.scrollWidth).toBe(content.clientWidth);
  expect(Math.abs(cardBox.x - (content.x + PAGE_GUTTER_PX))).toBeLessThanOrEqual(1);
  expect(
    Math.abs(cardBox.x + cardBox.width - (content.right - PAGE_GUTTER_PX))
  ).toBeLessThanOrEqual(1);
  const start = card.getByRole("button", { name: "Start" });
  const startBox = await start.boundingBox();
  if (startBox === null) throw new Error("Start button has no box");
  // 16 px card inset on both sides (space-4) plus the card's 1 px border.
  expect(Math.abs(startBox.width - (cardBox.width - CARD_INSET_PX))).toBeLessThanOrEqual(1);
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

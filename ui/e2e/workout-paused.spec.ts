// UI-13 follow-up — the DSN-14 paused and resuming cards in the browser
// harness (PW-01, Q24 = Playwright mandatory; LIVE-12, DSN-14, NFR-63).
//
// UI-13 shipped the paused/resuming card without a fixture the six-width gate
// ever loaded, so no real layout engine had measured it: the frozen ELAPSED
// figure (44/600) sat in a `line-height: 1` box and reported scrollHeight 47
// over clientHeight 44 — 3 px past CLIPPED_TEXT_ROUNDING_PX in layout.ts. The
// `paused` and `resuming` fixture sets render the card on load, and this spec
// runs both states through the shared gate at the six NFR-63 widths so the
// card can never regress unmeasured again.
//
// Proven in Chromium over the BUILT ui/dist:
//   - the paused card's frozen figure, context line and both action slots
//     hold the NFR-63 layout at 390 / 600 / 768 / 1200 / 1440 / 1920 px;
//   - the resuming card's disabled `Resuming in 3` primary slot and the
//     five-segment lead-in track are visible, unclipped and hold the same
//     six-width gate;
//   - the figure keeps the 44 px type step while its line box follows the
//     font metrics (style-guide §3: type.metric.large 44/600/48).
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { assertRouteAtSixWidths, collectLayoutViolations } from "./layout";

const ROUTE = "workout";
const PAUSED_FIXTURE = "paused";
const RESUMING_FIXTURE = "resuming";
const SCREEN = "sb-app-shell .sb-app-shell__screen > sb-screen-workout";
const PHONE = { width: 390, height: 844 };

/** Load one DSN-14 fixture set and wait until the paused card is up. */
async function openPausedFixture(page: Page, fixture: string): Promise<void> {
  await page.setViewportSize(PHONE);
  await page.goto(`/?route=${ROUTE}&fixture=${fixture}`);
  await page.locator(SCREEN).waitFor({ state: "visible" });
  await expect(page.locator(".sb-screen-workout__scrim")).toBeVisible();
}

/** clientHeight / scrollHeight / border-box height of one text element. */
async function textBoxMetrics(
  page: Page,
  selector: string
): Promise<{ clientHeight: number; scrollHeight: number; boxHeight: number; boxWidth: number }> {
  const measured = await page.locator(selector).evaluate((element) => {
    const node = element as HTMLElement;
    const rect = node.getBoundingClientRect();
    return {
      clientHeight: node.clientHeight,
      scrollHeight: node.scrollHeight,
      boxHeight: rect.height,
      boxWidth: rect.width
    };
  });
  return measured;
}

test("the paused card shows the frozen ELAPSED figure and passes the layout gate", async ({ page }) => {
  await openPausedFixture(page, PAUSED_FIXTURE);

  await expect(page.locator(".sb-dialog-form__title")).toHaveText("Paused");
  await expect(page.locator(".sb-lead-in-countdown__caption")).toHaveText("ELAPSED");
  await expect(page.locator(".sb-lead-in-countdown__figure")).toHaveText("37:30");
  await expect(page.locator(".sb-lead-in-countdown__context")).toHaveText(
    "10 min at 90 % · interval 6 of 7"
  );
  await expect(page.locator(".sb-screen-workout__dialog sb-button-secondary")).toHaveText(
    "End workout"
  );
  await expect(page.locator(".sb-screen-workout__dialog sb-button-primary")).toHaveText("Continue");
  await expect(page.locator(".sb-lead-in-countdown__track")).toBeHidden();

  // The 44 px type step stays, but the glyph line metrics fit its box: the
  // line box follows the font (48 px, style-guide §3 type.metric.large).
  const figure = await textBoxMetrics(page, ".sb-lead-in-countdown__figure");
  expect(figure.boxHeight).toBeGreaterThanOrEqual(44);
  expect(figure.scrollHeight).toBeLessThanOrEqual(figure.clientHeight + 1);

  // The full NFR-63 gate (overflow, clipped text, 44 px controls) at 390 px.
  expect(await collectLayoutViolations(page)).toEqual([]);
});

test("the paused route holds the NFR-63 layout at the six widths", async ({ page }) => {
  await assertRouteAtSixWidths(page, ROUTE, {
    fixture: PAUSED_FIXTURE,
    readySelector: SCREEN
  });
  // The last width of the gate (1920 px) still renders the paused card and the
  // layout reports no violation.
  await expect(page.locator(".sb-dialog-form__title")).toHaveText("Paused");
  await expect(page.locator(".sb-lead-in-countdown__figure")).toHaveText("37:30");
  expect(await collectLayoutViolations(page)).toEqual([]);
});

test("the resuming card shows the disabled lead-in slot and the 3-of-5 track inside the gate", async ({
  page
}) => {
  await openPausedFixture(page, RESUMING_FIXTURE);

  await expect(page.locator(".sb-dialog-form__title")).toHaveText("Paused");
  // The resuming card's big figure is the remaining lead-in seconds (the
  // fixture sits at 3000 ms = 3); the frozen ELAPSED time moves to the caption.
  await expect(page.locator(".sb-lead-in-countdown__caption")).toHaveText("ELAPSED 37:30");
  await expect(page.locator(".sb-lead-in-countdown__figure")).toHaveText("3");
  await expect(page.locator(".sb-lead-in-countdown__context")).toHaveText(
    "10 min at 90 % · interval 6 of 7"
  );

  const primary = page.locator(".sb-screen-workout__dialog sb-button-primary");
  await expect(primary).toHaveText("Resuming in 3");
  await expect(primary).toBeDisabled();
  // The dialog's close control and the secondary End slot are gone: the one
  // visible control of the card is the disabled countdown slot.
  await expect(page.locator(".sb-dialog-form__close")).toBeHidden();
  await expect(page.locator(".sb-screen-workout__dialog sb-button-secondary")).toBeHidden();

  const slotBox = await primary.boundingBox();
  if (slotBox === null) throw new Error("the Resuming in n slot has no box");
  expect(Math.round(slotBox.height)).toBeGreaterThanOrEqual(44);
  expect(slotBox.width).toBeGreaterThan(0);

  // The five-segment lead-in track: 3 of 5 lit, every segment drawn, all on
  // one row inside the card.
  const track = page.locator(".sb-lead-in-countdown__track");
  await expect(track).toBeVisible();
  const segments = page.locator(".sb-lead-in-countdown__segment");
  await expect(segments).toHaveCount(5);
  await expect(page.locator('.sb-lead-in-countdown__segment[data-lit="true"]')).toHaveCount(3);
  const segmentBoxes = await segments.evaluateAll((nodes) =>
    nodes.map((node) => {
      const rect = node.getBoundingClientRect();
      return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
    })
  );
  for (const segment of segmentBoxes) {
    expect(segment.width).toBeGreaterThan(0);
    expect(Math.round(segment.height)).toBe(4);
  }
  expect(new Set(segmentBoxes.map((segment) => Math.round(segment.y))).size).toBe(1);

  // The full NFR-63 gate at 390 px: the disabled slot and the figure are
  // measured by the same helper as the paused card.
  expect(await collectLayoutViolations(page)).toEqual([]);
});

test("the resuming route holds the NFR-63 layout at the six widths", async ({ page }) => {
  await assertRouteAtSixWidths(page, ROUTE, {
    fixture: RESUMING_FIXTURE,
    readySelector: SCREEN
  });
  // The last width of the gate (1920 px) still renders the resuming card at
  // its 3 s fixture point and the layout reports no violation.
  await expect(page.locator(".sb-dialog-form__title")).toHaveText("Paused");
  await expect(page.locator(".sb-lead-in-countdown__figure")).toHaveText("3");
  expect(await collectLayoutViolations(page)).toEqual([]);
});

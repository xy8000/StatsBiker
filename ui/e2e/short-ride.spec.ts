// SYNC-18 (issue 588) — the short-ride Discard/Save dialog after `End workout`
// in the browser harness (PW-01, Q24 = Playwright mandatory; LIVE-12, DSN-14,
// NFR-63).
//
// Runs over the BUILT ui/dist through `?route=workout&fixture=short` (the
// DSN-14 paused card whose `end_workout` answers `decisionRequired`):
//   - `End workout` on the paused card opens ONE dialog with exactly two
//     actions (`Discard`, `Save`), no close control, over the hidden paused
//     card;
//   - the dialog holds the NFR-63 layout gate at all six widths;
//   - `Discard` drops the ride and lands on Home (no summary);
//   - `Save` opens the summary exactly as a long ride's end does.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { SIX_WIDTHS, collectLayoutViolations, formatViolations } from "./layout";

const ROUTE = "workout";
const SHORT_FIXTURE = "short";
const SCREEN = "sb-app-shell .sb-app-shell__screen > sb-screen-workout";
const END_SHELL = ".sb-screen-workout__end-shell";
const END_CARD = ".sb-screen-workout__end-shell sb-dialog-form";
const PAUSED_CARD = ".sb-screen-workout__scrim sb-dialog-form";
const PHONE = { width: 390, height: 844 };
const WIDE = { width: 1440, height: 900 };

/** Load the short-ride fixture set: the paused card over the frozen ride. */
async function openShortFixture(
  page: Page,
  viewport: { width: number; height: number }
): Promise<void> {
  await page.setViewportSize(viewport);
  await page.goto(`/?route=${ROUTE}&fixture=${SHORT_FIXTURE}`);
  await page.locator(SCREEN).waitFor({ state: "visible" });
  await expect(page.locator(".sb-screen-workout__scrim")).toBeVisible();
}

/** Tap `End workout` and wait until the core's decision dialog stands. */
async function openDialog(page: Page): Promise<void> {
  await page.locator(`${PAUSED_CARD} sb-button-secondary`).click();
  await expect(page.locator(END_SHELL)).toBeVisible();
  // The paused card behind it is hidden: one dialog on screen.
  await expect(page.locator(".sb-screen-workout__scrim")).toBeHidden();
}

test("the short-ride dialog offers Discard and Save only; Discard leaves for Home", async ({
  page
}) => {
  await openShortFixture(page, PHONE);
  await openDialog(page);

  const card = page.locator(END_CARD);
  await expect(card.locator(".sb-dialog-form__title")).toHaveText("Ride under five minutes");
  await expect(card.locator("sb-button-secondary")).toHaveText("Discard");
  await expect(card.locator("sb-button-primary")).toHaveText("Save");
  await expect(card.locator(".sb-dialog-form__close")).toBeHidden();
  await expect(card.locator("sb-button-secondary, sb-button-primary")).toHaveCount(2);
  // The same card geometry as the other two-action dialogs: cardW =
  // min(frameW − 32, 406) — 358 px on the 390 phone frame.
  const box = await card.boundingBox();
  if (box === null) throw new Error("the short-ride dialog has no box");
  expect(Math.round(box.width)).toBe(358);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("short-ride dialog at 390 px", violations)).toEqual([]);

  // Discard drops the ride: Home opens, no summary stands in its place.
  await card.locator("sb-button-secondary").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();
  await expect(page.locator("sb-screen-summary")).toHaveCount(0);
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);
});

test("Save on the wide layout opens the summary, the dialog holding the layout gate", async ({
  page
}) => {
  await openShortFixture(page, WIDE);
  await openDialog(page);

  const card = page.locator(END_CARD);
  await expect(card.locator("sb-button-primary")).toHaveText("Save");
  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("short-ride dialog at 1440 px", violations)).toEqual([]);

  await card.locator("sb-button-primary").click();
  await expect(page.locator("sb-screen-summary")).toBeVisible();
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);
});

test("the short-ride dialog holds the NFR-63 layout at the six widths", async ({ page }) => {
  for (const width of SIX_WIDTHS) {
    await openShortFixture(page, { width, height: 900 });
    await openDialog(page);
    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`short-ride dialog at ${width} px`, violations)).toEqual([]);
  }
});

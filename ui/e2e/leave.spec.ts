// UI-22 — the guarded mid-workout leave dialog in the browser harness
// (PW-01, Q24 = Playwright mandatory; PLT-16, LIVE-12, NFR-27, NFR-63).
//
// Runs over the BUILT ui/dist through `?route=workout&fixture=default`:
//   - the wide exit glyph opens the `DialogDanger` card: it warns, names what
//     happens to the ride (still recording until confirm, then saved and
//     opened as the summary), and carries `Keep riding` + `End ride`;
//   - the dialog holds the NFR-63 layout gate at 1440 (no overflow, no clipped
//     text, no control under 44 px) over the real ride behind it;
//   - cancel closes the card and leaves the ride screen up (still recording);
//   - confirm runs `finish_ride` (fixture) and opens the summary;
//   - on the compact layout the shell's back request opens the same guard and
//     cancel leaves the ride up.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const RIDE = "sb-app-shell .sb-app-shell__screen > sb-screen-workout";
const WIDE = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };

function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  return errors;
}

async function openRide(page: Page, viewport: { width: number; height: number }): Promise<void> {
  await page.setViewportSize(viewport);
  await page.goto("/?route=workout&fixture=default");
  await page.locator(RIDE).waitFor({ state: "visible" });
}

test("the wide exit opens the guarded leave: cancels without ending, confirms to the summary", async ({
  page
}) => {
  const errors = watchErrors(page);
  await openRide(page, WIDE);
  await expect(page.locator("sb-ride-topbar .sb-ride-topbar__exit")).toBeVisible();
  // No dialog element exists on a ride that is not being left (NTC-02).
  expect(await page.locator("sb-dialog-danger").count()).toBe(0);
  expect(await page.locator("sb-dialog-shell").count()).toBe(0);

  await page.locator(".sb-ride-topbar__exit").click();
  const card = page.locator("sb-dialog-danger");
  await expect(card).toBeVisible();
  await expect(card.locator(".sb-dialog-danger__title")).toHaveText("Leave workout?");
  await expect(card.locator(".sb-dialog-danger__body")).toContainText("keeps recording");
  await expect(card.locator("sb-button-secondary")).toHaveText("Keep riding");
  await expect(card.locator("sb-button-primary")).toHaveText("End ride");
  // The real ride stays visible behind the dialog.
  await expect(page.locator("sb-ride-topbar")).toBeVisible();

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("leave dialog at 1440", violations)).toEqual([]);

  // Cancel closes the card and keeps the ride screen (still recording).
  await card.locator("sb-button-secondary").click();
  await expect(page.locator("sb-dialog-danger")).toHaveCount(0);
  expect(await page.locator("sb-dialog-shell").count()).toBe(0);
  await expect(page.locator(RIDE)).toBeVisible();
  await expect(page.locator("sb-ride-topbar")).toBeVisible();

  // Confirm ends the ride through finish_ride (fixture) and opens the summary.
  await page.locator(".sb-ride-topbar__exit").click();
  await page.locator("sb-dialog-danger sb-button-primary").click();
  await expect(page.locator("sb-screen-summary")).toBeVisible();
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);

  expect(errors).toEqual([]);
});

test("the compact back request opens the guard and the dialog holds the layout gate at 390 px", async ({
  page
}) => {
  const errors = watchErrors(page);
  await openRide(page, PHONE);

  await page.evaluate(() => {
    document.querySelector("sb-app-shell")?.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true })
    );
  });
  const card = page.locator("sb-dialog-danger");
  await expect(card).toBeVisible();
  await expect(page.locator("sb-ride-header")).toBeVisible();

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("leave dialog at 390", violations)).toEqual([]);

  await card.locator("sb-button-secondary").click();
  await expect(page.locator("sb-dialog-danger")).toHaveCount(0);
  await expect(page.locator("sb-ride-header")).toBeVisible();

  expect(errors).toEqual([]);
});

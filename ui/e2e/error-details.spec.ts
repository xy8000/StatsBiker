// ISSUE-261 — the error screen's Details toggle in the browser harness.
//
// Runs over the BUILT ui/dist through `?fixture=error` (the fixture set whose
// `capabilities` probe rejects with `unsupported: characteristic not found`):
//   - the error screen mounts with a native `Details` button beside the
//     EmptyState (aria-expanded=false, aria-controls -> the hidden block);
//   - clicking it reveals the selectable error text block (full message,
//     Retryable, Action, Route, Version, Time);
//   - the three NFR-63 layout conditions hold at all six widths, collapsed
//     and expanded (no horizontal overflow at 390 px);
//   - the toggle is keyboard operable (Enter and Space) and `Retry` clears the
//     open details state.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { SIX_WIDTHS, collectLayoutViolations } from "./layout";

function watchPageErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("pageerror", (error) => {
    errors.push(`pageerror: ${error.message}`);
  });
  return errors;
}

test("the error screen's Details toggle reveals the full error text at every width", async ({
  page
}) => {
  const errors = watchPageErrors(page);
  for (const width of SIX_WIDTHS) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/?fixture=error");

    const toggle = page.locator(".sb-app-shell__details-toggle");
    const block = page.locator(".sb-app-shell__details-text");
    await expect(toggle).toBeVisible();
    await expect(toggle).toHaveText("Details");
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
    const controlsId = await toggle.getAttribute("aria-controls");
    expect(controlsId).toBeTruthy();
    await expect(block).toHaveAttribute("id", controlsId ?? "");
    await expect(block).toBeHidden();
    expect(await collectLayoutViolations(page)).toEqual([]);

    await toggle.click();
    await expect(toggle).toHaveText("Hide details");
    await expect(toggle).toHaveAttribute("aria-expanded", "true");
    await expect(block).toBeVisible();
    await expect(block).toContainText("Error: unsupported: characteristic not found");
    await expect(block).toContainText("Retryable: no");
    await expect(block).toContainText("Action: capabilities");
    await expect(block).toContainText("Route: home");
    await expect(block).toContainText("Version:");
    await expect(block).toContainText("Time:");
    const select = await block.evaluate((element) => getComputedStyle(element).userSelect);
    expect(select).toBe("text");
    expect(await collectLayoutViolations(page)).toEqual([]);
  }
  expect(errors).toEqual([]);
});

test("the Details toggle is keyboard operable and Retry clears the open details", async ({
  page
}) => {
  const errors = watchPageErrors(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?fixture=error");
  const toggle = page.locator(".sb-app-shell__details-toggle");
  const block = page.locator(".sb-app-shell__details-text");

  await toggle.focus();
  await expect(toggle).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(toggle).toHaveAttribute("aria-expanded", "true");
  await expect(block).toBeVisible();

  await page.keyboard.press("Space");
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await expect(block).toBeHidden();

  // Retry re-runs the boot probe: the error stays (the fixture rejects again)
  // but the details state starts closed.
  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-expanded", "true");
  await page.locator(".sb-empty-state__action").click();
  await expect(toggle).toBeVisible();
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await expect(block).toBeHidden();
  expect(errors).toEqual([]);
});

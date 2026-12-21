// UI-29 — the export flow in the browser harness (PW-01, Q24 = Playwright
// mandatory; DATA-05, Q32 = c, DSN-11, NFR-63, PLT-19).
//
// Runs over the BUILT ui/dist through the fixture harness:
//   - the wide ride screen's `Export` opens the shared flow as the 406 px
//     dialog: title `Export ride`, the contents line, the FORMAT FIT / TCX /
//     CSV segment, the FIT caption, the native save dialog line and Cancel /
//     Export FIT — and the NFR-63 gate holds with the dialog open;
//   - Cancel returns to the ride screen with nothing written;
//   - `Export FIT` shows the written state (success notice, file name, size,
//     sample count, the full path and Done) and Done closes the flow;
//   - the phone 05 Summary `⋯` row opens the same module as the bottom sheet
//     at 390 px, with the NFR-63 gate holding and no Share / Show in folder.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const WIDE = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 900 };
const CONTENTS = "50:00 · 2,997 samples · 6 laps · FTP 225 W · HR max 185";
const CAPTION = "FIT · primary — laps carry target power, gaps stay events";

async function openDetail(page: Page): Promise<void> {
  await page.setViewportSize(WIDE);
  await page.goto("/?route=summary&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-summary")).toBeVisible();
  await expect(page.locator(".sb-screen-summary__export")).toBeVisible();
}

test("the wide ride screen Export opens the shared flow dialog with the FIT choice state", async ({
  page
}) => {
  await openDetail(page);

  await page.locator(".sb-screen-summary__export").click();
  const flow = page.locator("sb-export-flow");
  await expect(flow).toBeVisible();
  await expect(flow).toHaveAttribute("data-layout", "dialog");
  await expect(flow).toHaveAttribute("data-state", "choice");
  await expect(flow.locator(".sb-export-flow__title")).toHaveText("Export ride");
  await expect(flow.locator(".sb-export-flow__contents")).toHaveText(CONTENTS);
  await expect(flow.locator("sb-section-label")).toContainText(/format/i);
  await expect(flow.locator("sb-segmented-control-three button")).toHaveText(["FIT", "TCX", "CSV"]);
  await expect(flow.locator("sb-segmented-control-three button").first()).toHaveAttribute(
    "aria-pressed",
    "true"
  );
  await expect(flow.locator(".sb-export-flow__caption")).toHaveText(CAPTION);
  await expect(flow.locator(".sb-export-flow__destination")).toHaveText(
    "Native save dialog · 2026-12-16_1800_sweet-spot-60.fit"
  );
  await expect(flow.locator(".sb-export-flow__submit")).toHaveText("Export FIT");
  await expect(flow.locator(".sb-export-flow__cancel")).toHaveText("Cancel");
  await expect(flow).not.toContainText("Share");
  await expect(flow).not.toContainText("Show in folder");
  await expect(flow).not.toContainText("%");

  // The dialog card keeps the contract's 406 px width at 1440.
  const cardBox = await flow.locator(".sb-export-flow__card").boundingBox();
  if (cardBox === null) throw new Error("export dialog card has no box");
  expect(Math.round(cardBox.width)).toBe(406);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("export dialog at 1440", violations)).toEqual([]);

  // Cancel closes the dialog and returns to the ride screen.
  await flow.locator(".sb-export-flow__cancel").click();
  await expect(flow).toHaveCount(0);
  await expect(page.locator(".sb-screen-summary__export")).toBeVisible();
});

test("the export dialog Close ✕ closes the flow and returns to the ride screen", async ({
  page
}) => {
  await openDetail(page);

  await page.locator(".sb-screen-summary__export").click();
  const flow = page.locator("sb-export-flow");
  await expect(flow).toBeVisible();
  await expect(flow).toHaveAttribute("data-state", "choice");
  const close = flow.locator(".sb-export-flow__close");
  await expect(close).toHaveAttribute("aria-label", "Close");

  // ISSUE-237 (L1): the header ✕ is a real closing control — the flow leaves
  // the DOM and the ride screen stays, exactly like Cancel.
  await close.click();
  await expect(flow).toHaveCount(0);
  await expect(page.locator("sb-laptop-shell sb-screen-summary")).toBeVisible();
  await expect(page.locator(".sb-screen-summary__export")).toBeVisible();
});

test("Export FIT writes the file and Done closes the written state", async ({ page }) => {
  await openDetail(page);

  await page.locator(".sb-screen-summary__export").click();
  const flow = page.locator("sb-export-flow");
  await expect(flow).toHaveAttribute("data-state", "choice");
  await flow.locator(".sb-export-flow__submit").click();

  await expect(flow).toHaveAttribute("data-state", "written");
  await expect(flow.locator("sb-notice")).toHaveAttribute("data-tone", "success");
  await expect(flow.locator(".sb-notice__label")).toHaveText("FIT file written");
  await expect(flow.locator(".sb-notice__cause")).toHaveText("47 KB · 2,997 samples");
  await expect(flow.locator(".sb-export-flow__file-name")).toHaveText(
    "2026-12-16_1800_sweet-spot-60.fit"
  );
  await expect(flow.locator(".sb-export-flow__place")).toHaveText(
    "/home/athlete/Downloads/2026-12-16_1800_sweet-spot-60.fit"
  );
  await expect(flow.locator(".sb-export-flow__done")).toHaveText("Done");

  await flow.locator(".sb-export-flow__done").click();
  await expect(flow).toHaveCount(0);
});

test("the phone 05 Summary ⋯ row opens the export flow as the bottom sheet", async ({ page }) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=summary&fixture=default");
  await expect(page.locator(".sb-screen-summary__stat-value").first()).toHaveText("50:00");

  await page.locator(".sb-screen-summary__header > sb-menu-button").click();
  await page.locator(".sb-menu__row").click();

  const flow = page.locator("sb-export-flow");
  await expect(flow).toBeVisible();
  await expect(flow).toHaveAttribute("data-layout", "sheet");
  await expect(flow.locator(".sb-export-flow__contents")).toHaveText(CONTENTS);
  await expect(flow.locator(".sb-export-flow__caption")).toHaveText(CAPTION);
  await expect(flow.locator(".sb-export-flow__header-cancel")).toHaveText("Cancel");
  await expect(flow.locator(".sb-export-flow__submit")).toHaveText("Export FIT");

  // The sheet is bottom-anchored, capped at the 390 px phone frame.
  const cardBox = await flow.locator(".sb-export-flow__card").boundingBox();
  if (cardBox === null) throw new Error("export sheet card has no box");
  expect(Math.round(cardBox.width)).toBeLessThanOrEqual(390);
  expect(Math.round(cardBox.y + cardBox.height)).toBe(PHONE.height);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("export sheet at 390", violations)).toEqual([]);

  await flow.locator(".sb-export-flow__header-cancel").click();
  await expect(flow).toHaveCount(0);
});

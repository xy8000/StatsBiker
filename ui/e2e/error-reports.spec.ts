// PLT-25 — the Error reports screen in the browser harness over the BUILT
// ui/dist (`?fixture=default`, DSN-09 Error reports section, approved
// 2026-12-26):
//   - compact 390: the `Error reports` header, the two fixture reports newest
//     first (`Rust panic`, `Launch`) with the one-line message, the detail
//     panel's full selectable text switching on a row tap, `Export` writing
//     through the save dialog and `export_error_reports` with the written
//     status, `Delete all` behind the confirmation leaving the honest empty
//     state;
//   - wide 1440: inside the LaptopShell (`Error reports`), the two columns
//     (list left, detail right) with no NFR-63 violation;
//   - the Diagnostics entry row `Error reports · 2` opens the screen (the
//     six-width NFR-63 gate runs in smoke.spec.ts).
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const PHONE = { width: 390, height: 844 } as const;
const WIDE = { width: 1440, height: 900 } as const;

function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(`console.error: ${message.text()}`);
  });
  page.on("pageerror", (error) => {
    errors.push(`pageerror: ${error.message}`);
  });
  return errors;
}

async function assertNoViolations(page: Page, label: string): Promise<void> {
  const violations = await collectLayoutViolations(page);
  if (violations.length > 0) throw new Error(formatViolations(label, violations));
}

test("compact 390: list, detail, export and the confirmed delete", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=errorReports&fixture=default");

  const screen = page.locator("sb-screen-error-reports");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "compact");
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Error reports");
  await expect(screen.locator(".sb-screen-error-reports__leaves")).toHaveCount(0);

  const rows = screen.locator(".sb-screen-error-reports__row");
  await expect(rows).toHaveCount(2);
  await expect(rows.locator(".sb-screen-error-reports__row-kind")).toHaveText([
    "Rust panic",
    "Launch"
  ]);
  await expect(rows.nth(0).locator(".sb-screen-error-reports__row-message")).toHaveText("boom");

  const text = screen.locator(".sb-screen-error-reports__text");
  await expect(text).toContainText("message: boom");
  await rows.nth(1).click();
  await expect(text).toContainText("launch pid=4242 version=0.1.19");
  await assertNoViolations(page, "error reports compact 390");

  // Export the selected report: the fixture save dialog answers a path, the
  // fixture `export_error_reports` answers the written state.
  await screen.getByRole("button", { name: "Export", exact: true }).click();
  await expect(screen.locator(".sb-screen-error-reports__status")).toContainText(
    "Written statsbiker-error-reports-20261226-123200.txt"
  );

  // Delete all asks first; Cancel keeps the reports, the confirmation clears.
  await screen.getByRole("button", { name: "Delete all", exact: true }).click();
  const dialog = page.locator("sb-dialog-danger");
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(rows).toHaveCount(2);

  await screen.getByRole("button", { name: "Delete all", exact: true }).click();
  await dialog.getByRole("button", { name: "Delete all", exact: true }).click();
  await expect(screen.locator(".sb-screen-error-reports__empty")).toBeVisible();
  await expect(screen.locator(".sb-screen-error-reports__empty")).toContainText(
    "No error reports"
  );

  expect(errors).toEqual([]);
});

test("wide 1440: the two columns inside the LaptopShell", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=errorReports&fixture=default");

  const screen = page.locator("sb-screen-error-reports");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("sb-laptop-shell h1")).toHaveText("Error reports");

  const columns = screen.locator(".sb-screen-error-reports__wide .sb-screen-error-reports__col");
  await expect(columns).toHaveCount(2);
  await expect(screen.locator(".sb-screen-error-reports__row")).toHaveCount(2);
  await expect(screen.locator(".sb-screen-error-reports__text")).toContainText("message: boom");
  await expect(
    screen.getByRole("button", { name: "Export all", exact: true })
  ).toBeVisible();
  await assertNoViolations(page, "error reports wide 1440");

  expect(errors).toEqual([]);
});

test("the Diagnostics row opens the Error reports screen", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=diagnostics&fixture=default");
  const row = page.locator("sb-screen-diagnostics .sb-screen-diagnostics__error-row");
  await expect(row).toBeVisible();
  await expect(row).toContainText("Error reports");
  await expect(row).toContainText("2");

  await row.click();
  await expect(page.locator("sb-screen-error-reports")).toBeVisible();
  await expect(page.locator("sb-screen-error-reports .sb-screen-error-reports__row")).toHaveCount(2);

  expect(errors).toEqual([]);
});

test("failed start: the screen draws its own header and back returns to the failed-start view", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=errorReports&fixture=error");

  const screen = page.locator("sb-screen-error-reports");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "wide");
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Error reports");
  const back = screen.locator(".sb-screen-header-phone__back");
  await expect(back).toBeVisible();
  await expect(page.locator("sb-laptop-shell")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-error-reports__leaves")).toHaveCount(0);
  await assertNoViolations(page, "failed-start error reports wide 1440");

  await back.click();
  await expect(page.locator(".sb-app-shell__error")).toBeVisible();
  await expect(page.locator("sb-screen-error-reports")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("failed start at 390: the phone header's back returns to the failed-start view", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=errorReports&fixture=error");

  const screen = page.locator("sb-screen-error-reports");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "compact");
  const back = screen.locator(".sb-screen-header-phone__back");
  await expect(back).toBeVisible();
  await assertNoViolations(page, "failed-start error reports compact 390");

  await back.click();
  await expect(page.locator(".sb-app-shell__error")).toBeVisible();
  await expect(page.locator("sb-screen-error-reports")).toHaveCount(0);
  expect(errors).toEqual([]);
});

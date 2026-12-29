// UI-25 — 13 History in the browser harness (NFR-63, DATA-03, DATA-09).
//
// Runs over the BUILT ui/dist through the `?route=history&fixture=default`
// harness:
//   - the route loads at the six NFR-63 widths (compact list at 390/600/768,
//     the wide placeholder body of L12 at 1200+) with no overflow, no clipped
//     text and no control under 44 px;
//   - the fixture rides render with their date line, duration · work, workout,
//     sync word, month header and the phone tab bar (History active);
//   - the template chip opens its listbox, narrows the chip and brings up
//     `Clear filters`, which clears both controls;
//   - the row's context action opens the action sheet, `Delete…` asks for the
//     explicit confirmation stating the consequence (`Deletes this ride and
//     its samples on this device.`, issue 418), offers `Also delete in
//     Intervals.icu` only on a ride synced at Intervals.icu (`fixture=synced`,
//     Q48 = c, issue 417), Cancel deletes nothing and the confirmation removes
//     the row;
//   - the wide L12 History table (UI-26) at 1440 px: the six columns, the
//     merged row marker naming both sources, the sort chip toggle, the
//     hidden-until-narrowed `Clear filters`, the selected row, `↑/↓` + Enter
//     keyboard navigation and the row click opening the `detail` route.

import { expect, test, type Locator, type Page } from "@playwright/test";
import { assertRouteAtSixWidths, collectLayoutViolations, measureTableEdges } from "./layout";

/** Collect every console error and uncaught page error from now on. */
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

const PHONE = { width: 390, height: 844 } as const;
const READY = "sb-app-shell .sb-app-shell__screen > sb-screen-history";

test("the History route loads at the six NFR-63 widths", async ({ page }) => {
  const errors = watchErrors(page);
  await assertRouteAtSixWidths(page, "history", { readySelector: READY });
  expect(errors).toEqual([]);
});

test("13 History renders the fixture rides, the month line and the tab bar", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=history&fixture=default");

  const screen = page.locator("sb-screen-history");
  await expect(screen).toBeVisible();
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("History");

  // Two fixture rides: one planned, one plan-less (`—` and N.A. work).
  const rows = screen.locator(".sb-screen-history__row");
  await expect(rows).toHaveCount(2);
  await expect(screen.locator(".sb-screen-history__month").first()).toHaveText(/^[A-Z]+ \d{4}$/);
  await expect(screen.locator(".sb-screen-history__workout").first()).toHaveText(
    "Sweet Spot 3 × 20"
  );
  await expect(screen.locator(".sb-screen-history__duration").first()).toContainText(" · 235 kJ");
  await expect(screen.locator(".sb-screen-history__sync-word").first()).toHaveText("local only");
  await expect(screen.locator(".sb-screen-history__workout").nth(1)).toHaveText("—");
  await expect(screen.locator(".sb-screen-history__duration").nth(1)).toContainText("N.A.");

  // No export control on any row (DATA-05 lives on the ride detail).
  await expect(screen.locator(".sb-screen-history__list")).not.toContainText("Export");

  // The filter row and the 72 px tile row are laid out as drawn.
  const rowBox = await rows.first().boundingBox();
  if (rowBox === null) throw new Error("history row has no box");
  expect(Math.round(rowBox.height)).toBe(72);

  // The list starts unhighlighted; only the hovered row takes the row fill.
  const rowFill = (row: Locator): Promise<string> =>
    row.evaluate((row) => getComputedStyle(row).backgroundColor);
  const restFill = await rowFill(rows.first());
  expect(await rowFill(rows.nth(1))).toBe(restFill);
  await rows.nth(1).hover();
  await expect.poll(async () => rowFill(rows.nth(1))).not.toBe(restFill);
  expect(await rowFill(rows.first())).toBe(restFill);
  await page.mouse.move(0, 0);
  await expect.poll(async () => rowFill(rows.nth(1))).toBe(restFill);

  const bar = screen.locator("sb-tab-bar");
  await expect(bar).toBeVisible();
  await expect(bar.locator(".sb-tab-bar__slot[data-item='history']")).toHaveAttribute(
    "aria-current",
    "page"
  );

  // Nothing is filtered yet: no Clear filters action on the month line.
  await expect(screen.locator(".sb-screen-history__clear")).toBeHidden();

  const violations = await collectLayoutViolations(page);
  expect(violations).toEqual([]);
  expect(errors).toEqual([]);
});

test("the template chip filters, brings up Clear filters and clears both controls", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=history&fixture=default");
  const screen = page.locator("sb-screen-history");
  await expect(screen.locator(".sb-screen-history__row")).toHaveCount(2);

  await screen.locator(".sb-screen-history__chip").click();
  const options = screen.locator(".sb-screen-history__template-option");
  await expect(options).toHaveCount(2);
  await expect(options.first()).toHaveText("ALL TEMPLATES");
  await expect(options.nth(1)).toHaveText("Sweet Spot 3 × 20");

  await options.nth(1).click();
  await expect(screen.locator(".sb-screen-history__chip-label")).toHaveText("Sweet Spot 3 × 20");
  await expect(screen.locator(".sb-screen-history__template-menu")).toBeHidden();
  await expect(screen.locator(".sb-screen-history__clear")).toBeVisible();

  // The range control still reads 30 days: the other filter is kept.
  await expect(screen.locator(".sb-segmented-control")).toHaveAttribute("data-mode", "erg");

  await screen.locator(".sb-screen-history__clear").click();
  await expect(screen.locator(".sb-screen-history__chip-label")).toHaveText("ALL TEMPLATES");
  await expect(screen.locator(".sb-screen-history__clear")).toBeHidden();
  await expect(screen.locator(".sb-segmented-control")).toHaveAttribute("data-mode", "sim");

  const violations = await collectLayoutViolations(page);
  expect(violations).toEqual([]);
  expect(errors).toEqual([]);
});

test("the row action sheet and the delete confirmation", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=history&fixture=default");
  const screen = page.locator("sb-screen-history");
  await expect(screen.locator(".sb-screen-history__row")).toHaveCount(2);

  // No sheet until the row's context action asks for it.
  await expect(screen.locator(".sb-screen-history__sheet-layer")).toHaveCount(0);

  const row = screen.locator(".sb-screen-history__row").first();
  await row.click({ button: "right" });

  const sheet = screen.locator(".sb-screen-history__sheet");
  await expect(sheet).toBeVisible();
  await expect(sheet.locator(".sb-screen-history__sheet-title")).toHaveText("This ride");
  await expect(sheet.locator(".sb-screen-history__sheet-line")).toContainText("Sweet Spot 3 × 20");
  await expect(sheet.locator(".sb-screen-history__sheet-row-label")).toHaveText("Delete…");
  await expect(sheet.locator(".sb-screen-history__sheet-row-label")).toHaveCount(1);

  // Delete… asks first — the consequence is on the dialog (issue 418). The
  // default rides are `localOnly`: no `Also delete in Intervals.icu` row.
  await sheet.locator(".sb-screen-history__sheet-row").click();
  const dialog = page.locator("sb-dialog-danger");
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".sb-dialog-danger__title")).toHaveText("Delete this ride?");
  await expect(dialog.locator(".sb-dialog-danger__body")).toHaveText(
    "Deletes this ride and its samples on this device."
  );
  await expect(dialog.locator(".sb-delete-remote-option")).toHaveCount(0);
  expect(await collectLayoutViolations(page)).toEqual([]);

  // Cancel deletes nothing.
  await dialog.locator("sb-button-secondary").click();
  await expect(page.locator("sb-dialog-danger")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-history__row")).toHaveCount(2);

  // Confirming deletes the ride and drops its row.
  await row.click({ button: "right" });
  await screen.locator(".sb-screen-history__sheet-row").click();
  await page.locator("sb-dialog-danger sb-button-primary").click();
  await expect(page.locator("sb-dialog-danger")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-history__row")).toHaveCount(1);

  const violations = await collectLayoutViolations(page);
  expect(violations).toEqual([]);
  expect(errors).toEqual([]);
});

// Q48 = c (issue 417): a ride synced at Intervals.icu asks the one question
// `Also delete in Intervals.icu`, off by default, inside the same destructive
// confirmation; the `synced` fixture carries one ride per sync word.
test("the delete confirmation offers `Also delete in Intervals.icu` on a synced ride", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=history&fixture=synced");
  const screen = page.locator("sb-screen-history");
  await expect(screen.locator(".sb-screen-history__row")).toHaveCount(5);

  const row = screen.locator(".sb-screen-history__row[data-ride-id='ride-synced']");
  await expect(row).toHaveCount(1);
  await row.click({ button: "right" });
  await screen.locator(".sb-screen-history__sheet-row").click();

  const dialog = page.locator("sb-dialog-danger");
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".sb-dialog-danger__body")).toHaveText(
    "Deletes this ride and its samples on this device."
  );
  const option = dialog.locator(".sb-dialog-danger__slot .sb-delete-remote-option");
  await expect(option).toBeVisible();
  await expect(option).toContainText("Also delete in Intervals.icu");
  const box = option.locator("input[type='checkbox']");
  await expect(box).not.toBeChecked();
  // Off by default and cancellable: ticking then Cancel deletes nothing.
  await box.check();
  await expect(box).toBeChecked();
  expect(await collectLayoutViolations(page)).toEqual([]);
  await dialog.locator("sb-button-secondary").click();
  await expect(page.locator("sb-dialog-danger")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-history__row")).toHaveCount(5);
  expect(errors).toEqual([]);
});

const WIDE = { width: 1440, height: 900 } as const;

test("L12 History renders the wide table, merged row and filter row at 1440 px", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=history&fixture=default");

  const screen = page.locator("sb-screen-history");
  await expect(screen.locator(".sb-screen-history__wide-table")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("History");
  await expect(page.locator("sb-laptop-shell .sb-screen-header__subtitle")).toHaveText(
    "2 rides · local only"
  );

  // The filter row: range control, template chip, sort chip, hidden Clear.
  await expect(screen.locator("sb-segmented-control")).toHaveAttribute("data-mode", "erg");
  await expect(screen.locator(".sb-screen-history__chip-label")).toHaveText("ALL TEMPLATES");
  await expect(screen.locator(".sb-screen-history__sort-chip")).toHaveText("SORT: NEWEST");
  await expect(screen.locator(".sb-screen-history__clear")).toBeHidden();

  // The six named columns and the 56 px rows.
  await expect(
    screen.locator(".sb-screen-history__wide-table thead th:not([aria-hidden])")
  ).toHaveText(["DATE", "WORKOUT", "DURATION", "AVG W", "WORK", "SYNC"]);
  const rows = screen.locator(".sb-screen-history__wide-row");
  await expect(rows).toHaveCount(2);
  const rowBox = await rows.first().boundingBox();
  if (rowBox === null) throw new Error("wide history row has no box");
  expect(Math.round(rowBox.height)).toBe(56);

  // No row is highlighted at rest (operator report 2026-12-20, v0.1.5: the
  // first row's selection read as a stuck hover/focus style); the first row
  // carries the merged marker naming both sources; no duplicate dialog.
  const first = rows.first();
  await expect(first).toHaveAttribute("data-selected", "false");
  await expect(screen.locator('.sb-screen-history__wide-row[data-selected="true"]')).toHaveCount(0);
  await expect(first.locator("td[data-column='date']")).toHaveText(/^\d{2} [A-Z][a-z]{2} \d{4}$/);
  await expect(first.locator(".sb-screen-history__merged")).toContainText("merged from ride-7f3a + ride-0b0e");
  await expect(screen.locator("sb-dialog-danger, sb-dialog-shell, dialog")).toHaveCount(0);

  // The plan-less ride prints `—` and N.A. in its columns.
  const second = rows.nth(1);
  await expect(second.locator("td[data-column='workout']")).toHaveText("—");
  await expect(second.locator("td[data-column='avgPower']")).toHaveText("N.A.");
  await expect(second.locator("td[data-column='work']")).toHaveText("N.A.");

  // Only the actually hovered row is filled: at rest both rows share the
  // surface fill, the hovered row takes the row-hover fill and drops it again
  // when the pointer leaves.
  const cellFill = (row: Locator): Promise<string> =>
    row.locator("td").first().evaluate((cell) => getComputedStyle(cell).backgroundColor);
  const restFill = await cellFill(first);
  expect(await cellFill(second)).toBe(restFill);
  await second.hover();
  await expect.poll(async () => cellFill(second)).not.toBe(restFill);
  expect(await cellFill(first)).toBe(restFill);
  await page.mouse.move(0, 0);
  await expect.poll(async () => cellFill(second)).toBe(restFill);

  // Sort chip toggles newest ↔ oldest.
  await screen.locator(".sb-screen-history__sort-chip").click();
  await expect(screen.locator(".sb-screen-history__sort-chip")).toHaveText("SORT: OLDEST");
  await expect(screen.locator(".sb-screen-history__sort-chip")).toHaveAttribute("data-sort", "oldest");

  // The template chip narrows and brings up Clear filters; clearing resets
  // both controls to All + every template.
  await screen.locator(".sb-screen-history__chip").click();
  await screen.locator(".sb-screen-history__template-option").nth(1).click();
  await expect(screen.locator(".sb-screen-history__chip-label")).toHaveText("Sweet Spot 3 × 20");
  await expect(screen.locator(".sb-screen-history__clear")).toBeVisible();
  await expect(screen.locator("sb-segmented-control")).toHaveAttribute("data-mode", "erg");
  await screen.locator(".sb-screen-history__clear").click();
  await expect(screen.locator(".sb-screen-history__chip-label")).toHaveText("ALL TEMPLATES");
  await expect(screen.locator(".sb-screen-history__clear")).toBeHidden();
  await expect(screen.locator("sb-segmented-control")).toHaveAttribute("data-mode", "sim");

  const violations = await collectLayoutViolations(page);
  expect(violations).toEqual([]);
  expect(errors).toEqual([]);

  // The merged row opens the primary ride on the summary route as Ride details.
  await screen.locator(".sb-screen-history__wide-row").first().click();
  await expect(page.locator("sb-app-shell")).toHaveAttribute("route", "summary");
  await expect(page.locator("sb-screen-summary")).toHaveAttribute("data-mode", "historical");
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Ride details");
  expect(errors).toEqual([]);
});

test("L12 History keyboard navigation moves the selected row and Enter opens it", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=history&fixture=default");
  const screen = page.locator("sb-screen-history");
  const rows = screen.locator(".sb-screen-history__wide-row");
  await expect(rows).toHaveCount(2);

  await rows.first().focus();
  await page.keyboard.press("ArrowDown");
  await expect(rows.nth(1)).toHaveAttribute("data-selected", "true");
  await expect(rows.first()).toHaveAttribute("data-selected", "false");
  await page.keyboard.press("ArrowUp");
  await expect(rows.first()).toHaveAttribute("data-selected", "true");
  await page.keyboard.press("Enter");
  await expect(page.locator("sb-app-shell")).toHaveAttribute("route", "summary");
  await expect(page.locator("sb-screen-summary")).toHaveAttribute("data-mode", "historical");
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Ride details");

  const violations = await collectLayoutViolations(page);
  expect(violations).toEqual([]);
  expect(errors).toEqual([]);
});

test("the wide table keeps a 16 px edge inset and its accent header differs from hover and selection (ISSUE-259, ISSUE-260)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=history&fixture=default");
  const screen = page.locator("sb-screen-history");
  const rows = screen.locator(".sb-screen-history__wide-row");
  await expect(rows).toHaveCount(2);

  const edges = await measureTableEdges(page, {
    table: ".sb-screen-history__wide-table",
    headerCell: "thead th",
    row: ".sb-screen-history__wide-row",
    cell: "td"
  });
  expect(edges.headerFirstTextLeft ?? 0).toBeGreaterThanOrEqual(edges.tableLeft + 12);
  expect(edges.rowFirstTextLeft ?? 0).toBeGreaterThanOrEqual(edges.tableLeft + 12);
  expect(edges.headerLastTextRight ?? 0).toBeLessThanOrEqual(edges.tableRight - 12);
  // The last row cell is the trailing chevron, right-aligned inside the inset.
  expect(edges.rowLastTextRight ?? 0).toBeLessThanOrEqual(edges.tableRight - 12);
  expect(edges.headerFirstCellLeft).toBe(edges.rowFirstCellLeft);
  expect(edges.headerLastCellRight).toBe(edges.rowLastCellRight);
  expect(edges.headerLastCellRight).toBeCloseTo(edges.tableRight, 1);

  const headerFill = await screen
    .locator(".sb-screen-history__wide-table thead th")
    .first()
    .evaluate((element) => getComputedStyle(element).backgroundColor);
  const cellFill = (row: Locator): Promise<string> =>
    row
      .locator("td")
      .first()
      .evaluate((element) => getComputedStyle(element).backgroundColor);
  const restFill = await cellFill(rows.first());
  expect(restFill).not.toBe(headerFill);
  await rows.nth(1).hover();
  await expect.poll(async () => cellFill(rows.nth(1))).not.toBe(restFill);
  const hoverFill = await cellFill(rows.nth(1));
  expect(hoverFill).not.toBe(headerFill);
  expect(hoverFill).not.toBe(restFill);
  await page.mouse.move(0, 0);
  await expect.poll(async () => cellFill(rows.nth(1))).toBe(restFill);

  // The keyboard-selected row keeps the 1 px accent outline (the header's
  // accent) as its selection mark.
  await rows.first().focus();
  await page.keyboard.press("ArrowDown");
  await expect(rows.nth(1)).toHaveAttribute("data-selected", "true");
  const outline = await rows
    .nth(1)
    .locator("td")
    .first()
    .evaluate((element) => getComputedStyle(element).boxShadow);
  expect(outline).toContain(headerFill);
  expect(await collectLayoutViolations(page)).toEqual([]);
  expect(errors).toEqual([]);
});

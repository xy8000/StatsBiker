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
  // The leading checkbox column (issue 419) carries the `Select all` control
  // instead of a caption, then the six named columns.
  await expect(
    screen.locator(".sb-screen-history__wide-table thead th:not([aria-hidden])")
  ).toHaveText(["", "DATE", "WORKOUT", "DURATION", "AVG W", "WORK", "SYNC"]);
  await expect(screen.locator(".sb-screen-history__head-check")).toHaveAttribute(
    "aria-label",
    "Select all"
  );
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

// ---------------------------------------------------------------------------
// Multi-select and batch actions (issue 419, review 2026-12-26): the leading
// checkbox column (44 x 44 hit), the filter-applies-first selection, the count
// line, the compact BottomBarTwoAction and the wide shell footer.

test("13 History multi-select at 390 px: 44 px checkboxes, the count line and the compact batch bar", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=history&fixture=default");
  const screen = page.locator("sb-screen-history");
  const boxes = screen.locator(".sb-screen-history__item .sb-screen-history__check-input");
  await expect(boxes).toHaveCount(2);

  // The checkbox is the 44 x 44 hit before each row; the row text column is
  // the 314 px the review measured inside the 358 px row, and the row stays 72.
  const box = await boxes.first().boundingBox();
  if (box === null) throw new Error("history checkbox has no box");
  expect(Math.round(box.width)).toBe(44);
  expect(Math.round(box.height)).toBe(44);
  const rowBox = await screen.locator(".sb-screen-history__row").first().boundingBox();
  if (rowBox === null) throw new Error("history row has no box");
  expect(Math.round(rowBox.height)).toBe(72);
  expect(Math.round(rowBox.width)).toBe(314);

  // No selection: Select all shows, the count / batch bar stay hidden and the
  // tab bar keeps its place.
  await expect(screen.locator(".sb-screen-history__select-all")).toBeVisible();
  await expect(screen.locator(".sb-screen-history__count")).toBeHidden();
  const batchBar = screen.locator("sb-bottom-bar-two-action");
  await expect(batchBar).toBeHidden();
  await expect(screen.locator("sb-tab-bar")).toBeVisible();

  // Checking the first row: the count, the batch bar labels, tab bar hidden.
  await boxes.first().click();
  await expect(screen.locator(".sb-screen-history__row").first()).toHaveAttribute(
    "data-checked",
    "true"
  );
  await expect(screen.locator(".sb-screen-history__count")).toHaveText("1 selected");
  await expect(batchBar).toBeVisible();
  await expect(batchBar.locator(".sb-bottom-bar__slot--secondary")).toHaveText("Delete 1");
  await expect(batchBar.locator(".sb-bottom-bar__slot--primary")).toHaveText("Sync 1");
  await expect(screen.locator("sb-tab-bar")).toBeHidden();
  expect(await collectLayoutViolations(page)).toEqual([]);

  // Ctrl+A selects only the visible rows; Clear selection empties it again.
  await screen.locator(".sb-screen-history__row").first().focus();
  await page.keyboard.press("Control+a");
  await expect(screen.locator(".sb-screen-history__count")).toHaveText("2 selected");
  await screen.locator(".sb-screen-history__clear-selection").click();
  await expect(screen.locator(".sb-screen-history__count")).toBeHidden();
  await expect(screen.locator("sb-tab-bar")).toBeVisible();

  // Select all takes both filtered rows; the batch delete confirmation counts
  // them and drops the rows the fixture answers as deleted.
  await screen.locator(".sb-screen-history__select-all").click();
  await expect(screen.locator(".sb-screen-history__count")).toHaveText("2 selected");
  await batchBar.locator(".sb-bottom-bar__slot--secondary").click();
  const dialog = page.locator("sb-dialog-danger");
  await expect(dialog.locator(".sb-dialog-danger__title")).toHaveText("Delete 2 rides?");
  await expect(dialog.locator(".sb-dialog-danger__body")).toHaveText(
    "Deletes 2 rides and their samples on this device."
  );
  await expect(dialog.locator("sb-button-primary")).toHaveText("Delete 2");
  expect(await collectLayoutViolations(page)).toEqual([]);
  await dialog.locator("sb-button-primary").click();
  await expect(page.locator("sb-dialog-danger")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-history__item")).toHaveCount(0);
  expect(await collectLayoutViolations(page)).toEqual([]);
  expect(errors).toEqual([]);
});

test("L12 History multi-select at 1440 px: checkbox column plan, Select all, filter invariant and the footer batch bar", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=history&fixture=default");
  const screen = page.locator("sb-screen-history");
  const rows = screen.locator(".sb-screen-history__wide-row");
  await expect(rows).toHaveCount(2);

  // The column plan over 1152: the 48 px checkbox cell leads, the header band
  // is 40 and the row stays 56; the table sits on the 1152 column.
  const tableBox = await screen.locator(".sb-screen-history__wide-table").boundingBox();
  if (tableBox === null) throw new Error("wide table has no box");
  expect(Math.round(tableBox.width)).toBe(1152);
  expect(Math.round(tableBox.x)).toBe(264);
  const headBox = await screen.locator(".sb-screen-history__wide-table thead").boundingBox();
  if (headBox === null) throw new Error("wide thead has no box");
  expect(Math.round(headBox.height)).toBe(40);
  const rowBox = await rows.first().boundingBox();
  if (rowBox === null) throw new Error("wide row has no box");
  expect(Math.round(rowBox.height)).toBe(56);
  const cellBox = await rows.first().locator("td[data-column='checkbox']").boundingBox();
  if (cellBox === null) throw new Error("checkbox cell has no box");
  expect(Math.round(cellBox.width)).toBe(48);
  const rowCheckBox = await rows
    .first()
    .locator(".sb-screen-history__check-input")
    .boundingBox();
  if (rowCheckBox === null) throw new Error("row checkbox has no box");
  expect(Math.round(rowCheckBox.width)).toBe(44);
  expect(Math.round(rowCheckBox.height)).toBe(44);

  // The header `Select all` checkbox is the same 44 px hit.
  const head = screen.locator(".sb-screen-history__head-check");
  await expect(head).toHaveAttribute("aria-label", "Select all");
  const headCheckBox = await head.boundingBox();
  if (headCheckBox === null) throw new Error("header checkbox has no box");
  expect(Math.round(headCheckBox.width)).toBe(44);
  expect(Math.round(headCheckBox.height)).toBe(44);

  // The header band cell is a static cell and covers the checkbox column like
  // every other caption cell (issue 728): a positioned th paints above the
  // `.sb-table-surface` inset rim and lifted the band's top edge 1 px there.
  const headerPositions = await screen
    .locator(".sb-screen-history__wide-table thead th")
    .evaluateAll((cells) => cells.map((cell) => getComputedStyle(cell).position));
  expect(headerPositions.length).toBeGreaterThan(0);
  expect(headerPositions.every((position) => position === "static")).toBe(true);
  const band = page.locator(".sb-screen-history__wide-table thead");
  const bandBox = await band.boundingBox();
  const headCellBox = await band
    .locator("th[data-column='checkbox']")
    .boundingBox();
  if (bandBox === null || headCellBox === null) throw new Error("header band has no box");
  expect(Math.round(bandBox.height)).toBe(40);
  expect(Math.round(headCellBox.height)).toBe(40);
  expect(headCellBox.y).toBeCloseTo(bandBox.y, 1);
  // The 44 px hit stays centred on the band (within half a pixel).
  const headCentre = headCheckBox.y + headCheckBox.height / 2;
  const bandCentre = bandBox.y + bandBox.height / 2;
  expect(Math.abs(headCentre - bandCentre)).toBeLessThanOrEqual(0.5);

  // Checking one row: partial selection -> indeterminate header, the shared
  // wide footer shows `Delete 1…` and `Sync 1`.
  const footer = page.locator("sb-laptop-shell .sb-wide-action-bar");
  await rows.first().locator(".sb-screen-history__check-input").click();
  await expect(rows.first()).toHaveAttribute("data-checked", "true");
  await expect(head).toHaveJSProperty("indeterminate", true);
  await expect(head).toHaveJSProperty("checked", false);
  await expect(footer).toBeVisible();
  await expect(footer.locator(".sb-wide-action-bar__footer-danger")).toHaveText("Delete 1…");
  await expect(footer.locator("sb-button-primary")).toHaveText("Sync 1");
  await expect(screen.locator(".sb-screen-history__wide-selection .sb-screen-history__count")).toHaveText(
    "1 selected"
  );

  // The checked row takes the subtle fill on its cells; focus (`data-selected`)
  // stays a separate state.
  const checkedFill = await rows
    .first()
    .locator("td[data-column='date']")
    .evaluate((cell) => getComputedStyle(cell).backgroundColor);
  const restFill = await rows
    .nth(1)
    .locator("td[data-column='date']")
    .evaluate((cell) => getComputedStyle(cell).backgroundColor);
  expect(checkedFill).not.toBe(restFill);

  // A second row: header checked, `Delete 2…` / `Sync 2`.
  await rows.nth(1).locator(".sb-screen-history__check-input").click();
  await expect(head).toHaveJSProperty("checked", true);
  await expect(head).toHaveJSProperty("indeterminate", false);
  await expect(footer.locator(".sb-wide-action-bar__footer-danger")).toHaveText("Delete 2…");
  await expect(footer.locator("sb-button-primary")).toHaveText("Sync 2");

  // The header checkbox clears every checked row and the footer hides.
  await head.click();
  await expect(rows.first()).toHaveAttribute("data-checked", "false");
  await expect(footer).toBeHidden();

  // Ctrl+A selects every filtered row while the focus is in the table.
  await rows.first().focus();
  await page.keyboard.press("Control+a");
  await expect(screen.locator(".sb-screen-history__wide-selection .sb-screen-history__count")).toHaveText(
    "2 selected"
  );

  // The filter applies first: narrowing to one template prunes the hidden id
  // and the selection keeps only the visible row.
  await screen.locator(".sb-screen-history__chip").click();
  await screen.locator(".sb-screen-history__template-option").nth(1).click();
  await expect(rows).toHaveCount(1);
  await expect(screen.locator(".sb-screen-history__wide-selection .sb-screen-history__count")).toHaveText(
    "1 selected"
  );
  await screen.locator(".sb-screen-history__clear").click();
  await expect(rows).toHaveCount(2);
  await expect(screen.locator(".sb-screen-history__wide-selection .sb-screen-history__count")).toHaveText(
    "1 selected"
  );

  // Ctrl-click toggles without opening; Shift-click selects the range.
  await screen.locator(".sb-screen-history__wide-selection .sb-screen-history__clear-selection").click();
  await rows.first().click({ modifiers: ["Control"] });
  await expect(rows.first()).toHaveAttribute("data-checked", "true");
  await expect(page.locator("sb-app-shell")).not.toHaveAttribute("route", "summary");
  await rows.nth(1).click({ modifiers: ["Shift"] });
  await expect(rows.nth(1)).toHaveAttribute("data-checked", "true");
  await expect(screen.locator(".sb-screen-history__wide-selection .sb-screen-history__count")).toHaveText(
    "2 selected"
  );

  // The batch sync queues the selection, prints the result line and drops the
  // selection; the footer hides again.
  await footer.locator("sb-button-primary").click();
  await expect(screen.locator(".sb-screen-history__result")).toHaveText("Queued 2 rides");
  await expect(footer).toBeHidden();
  await expect(screen.locator(".sb-screen-history__wide-selection .sb-screen-history__count")).toBeHidden();

  expect(await collectLayoutViolations(page)).toEqual([]);
  expect(errors).toEqual([]);
});

test("the History batch bar and selection keep the NFR-63 six-width gate (390/600/768/1200/1440/1920)", async ({
  page
}) => {
  const errors = watchErrors(page);
  for (const width of [390, 600, 768, 1200, 1440, 1920]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/?route=history&fixture=default");
    const screen = page.locator("sb-screen-history");
    await screen.waitFor({ state: "visible" });
    const rows = screen.locator(".sb-screen-history__row, .sb-screen-history__wide-row");
    await expect(rows).toHaveCount(2);
    const box = screen
      .locator(
        ".sb-screen-history__item .sb-screen-history__check-input, .sb-screen-history__wide-row .sb-screen-history__check-input"
      )
      .first();
    await box.waitFor({ state: "visible" });
    await box.click();
    const count = screen.locator(".sb-screen-history__count");
    await expect(count).toHaveText("1 selected");
    if (width >= 1200) {
      await expect(page.locator("sb-laptop-shell .sb-wide-action-bar")).toBeVisible();
    } else {
      await expect(screen.locator("sb-bottom-bar-two-action")).toBeVisible();
    }
    const violations = await collectLayoutViolations(page);
    expect(violations, `history selection at ${width} px`).toEqual([]);
  }
  expect(errors).toEqual([]);
});

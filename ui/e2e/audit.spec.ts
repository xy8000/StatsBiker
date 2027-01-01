// UI-39 — the sync audit log view and the per-ride sync state in the browser
// harness over the BUILT ui/dist (`?fixture=default` and `?fixture=synced`):
//   - compact 390: the `Audit log` header, the count line, the stacked rows
//     with time, destination, category, event, result and the distinct
//     `manual` actor;
//   - wide 1440: the LaptopShell header (`Sync`), the five-column table, the
//     `Export log` button above the 44 px floor and the written state after
//     the save dialog answers;
//   - the `L12 History` SYNC column renders each of the five ride sync words
//     (the `synced` fixture carries one ride per word);
//   - the ride details render the upload facts (destination, remote id,
//     upload time) and the per-ride `Audit log ›` link opens the audit view
//     filtered to that ride;
//   - the NFR-63 three conditions hold in both compositions (the six-width
//     gate for the route also runs in e2e/smoke.spec.ts).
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

test("compact 390: the audit log renders every field and the manual actor", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=audit&fixture=synced");

  const screen = page.locator("sb-screen-audit-log");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "compact");
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Audit log");
  await expect(screen.locator(".sb-screen-audit-log__overline")).toHaveText("Audit log");
  await expect(screen.locator(".sb-screen-audit-log__count")).toHaveText("6 entries");

  const rows = screen.locator(".sb-screen-audit-log__list .sb-screen-audit-log__row");
  await expect(rows).toHaveCount(6);
  const first = rows.first();
  await expect(first.locator('[data-column="time"]')).toHaveText(/^\d{2}:\d{2}$/);
  await expect(first.locator('[data-column="destination"]')).toHaveText("Intervals.icu");
  await expect(first.locator('[data-column="category"]')).toHaveText("Ride upload");
  await expect(first.locator('[data-column="event"]')).toHaveText("Upload · HTTP 201");
  await expect(first.locator('[data-column="result"]')).toHaveText("uploaded");
  await expect(first.locator(".sb-screen-audit-log__actor")).toHaveText("automatic");

  // The two manual rows carry the distinct actor word.
  await expect(screen.locator('.sb-screen-audit-log__row[data-actor="manual"]')).toHaveCount(2);
  await expect(screen.locator('.sb-screen-audit-log__actor[data-actor="manual"]')).toHaveCount(2);
  // The 429 failure shows its HTTP status and error text.
  await expect(rows.nth(2).locator('[data-column="event"]')).toHaveText(
    "Upload · HTTP 429 · 429 Too Many Requests"
  );
  await expect(rows.nth(2).locator('[data-column="result"]')).toHaveText("rate limited");

  await assertNoViolations(page, "audit compact 390");
  expect(errors).toEqual([]);
});

test("wide 1440: the audit log table, the 44 px Export log and the written state", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=audit&fixture=synced");

  const screen = page.locator("sb-screen-audit-log");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("sb-laptop-shell .sb-screen-header h1")).toHaveText("Sync");
  await expect(screen.locator("sb-screen-header-phone")).toHaveCount(0);

  const table = screen.locator("table.sb-screen-audit-log__table");
  await expect(table).toBeVisible();
  await expect(table.locator("thead th")).toHaveText([
    "TIME",
    "DESTINATION",
    "CATEGORY",
    "EVENT",
    "RESULT"
  ]);
  await expect(table.locator("tbody tr")).toHaveCount(6);
  await expect(screen.locator(".sb-screen-audit-log__count")).toHaveText("6 entries");

  // issue 414: the wide table is a table again — one 48 px row per entry, the
  // five cells on one row line, each starting at its `th` column with no
  // horizontal overflow (the compact flex-column rule stays on the list).
  const geometry = await table.evaluate((element) => {
    const rect = (node: Element) => {
      const box = node.getBoundingClientRect();
      return { x: box.x, y: box.y, w: box.width, h: box.height };
    };
    return {
      overflow: element.scrollWidth - element.clientWidth,
      heads: [...element.querySelectorAll("thead th")].map(rect),
      rows: [...element.querySelectorAll("tbody tr")].map((row) => ({
        box: rect(row),
        display: getComputedStyle(row).display,
        cells: [...row.querySelectorAll("td")].map(rect)
      }))
    };
  });
  expect(geometry.overflow).toBeLessThanOrEqual(0);
  for (const row of geometry.rows) {
    expect(row.display).toBe("table-row");
    expect(Math.round(row.box.h)).toBe(48);
    expect(row.cells).toHaveLength(5);
    for (const [index, cell] of row.cells.entries()) {
      const head = geometry.heads[index];
      if (head === undefined) throw new Error(`no head for column ${index}`);
      expect(Math.abs(cell.y - row.cells[0]!.y)).toBeLessThanOrEqual(1);
      expect(Math.abs(cell.x - head.x)).toBeLessThanOrEqual(1);
      expect(Math.abs(cell.w - head.w)).toBeLessThanOrEqual(1);
    }
  }

  const exportButton = screen.locator("sb-button-secondary.sb-screen-audit-log__export");
  await expect(exportButton).toBeVisible();
  const box = await exportButton.boundingBox();
  if (box === null) throw new Error("the export button has no box");
  expect(Math.round(box.height)).toBeGreaterThanOrEqual(44);

  await exportButton.click();
  const written = screen.locator(".sb-screen-audit-log__written");
  await expect(written).toBeVisible();
  await expect(written).toContainText("Written 2026-12-16_1800_sync-audit-log.txt");
  await expect(written).toContainText("6 entries");

  await assertNoViolations(page, "audit wide 1440");
  expect(errors).toEqual([]);
});

test("L12 History renders each of the five ride sync words", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=history&fixture=synced");

  const rows = page.locator("sb-screen-history .sb-screen-history__wide-row");
  await expect(rows).toHaveCount(5);
  await expect(rows.locator(".sb-screen-history__wide-sync-word")).toHaveText([
    "synced",
    "pending",
    "conflict",
    "failed",
    "local only"
  ]);
  expect(errors).toEqual([]);
});

test("the ride details render the upload facts and open the per-ride audit log", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=history&fixture=synced");
  const history = page.locator("sb-screen-history");
  await expect(history.locator(".sb-screen-history__row")).toHaveCount(5);
  await history.locator(".sb-screen-history__row").first().click();

  const summary = page.locator("sb-screen-summary");
  await expect(summary).toBeVisible();
  await expect(summary).toHaveAttribute("data-mode", "historical");
  const row = summary.locator(".sb-screen-summary__ride-log-row");
  await expect(row).toHaveCount(1);
  await expect(row.locator(".sb-screen-summary__ride-log-destination")).toHaveText("Intervals.icu");
  await expect(row.locator(".sb-screen-summary__ride-log-facts")).toHaveText(
    /^remote 8f3c2a1 · \d{1,2} [A-Z][a-z]{2} · \d{2}:\d{2}$/
  );
  await expect(row.locator("sb-sync-state-chip .sb-sync-state-chip__label")).toHaveText(
    "Synced"
  );
  // The audit link sits in the row's trailing cell: one ≥ 44 x 44 px target
  // (issue #550) never wrapped onto its own line, its accessible name
  // carries the destination.
  const auditLink = row.locator(".sb-screen-summary__ride-log-audit");
  await expect(auditLink).toHaveText("Audit log ›");
  await expect(auditLink).toHaveAttribute("aria-label", "Audit log for this ride · Intervals.icu");
  const linkBox = await auditLink.boundingBox();
  if (linkBox === null) throw new Error("the audit link has no box");
  expect(Math.round(linkBox.width)).toBeGreaterThanOrEqual(44);
  expect(Math.round(linkBox.height)).toBeGreaterThanOrEqual(44);

  await auditLink.click();
  const audit = page.locator("sb-screen-audit-log");
  await expect(audit).toBeVisible();
  await expect(audit).toHaveAttribute("data-mode", "ride");
  await expect(audit).toHaveAttribute("data-ride-id", "ride-synced");
  await expect(audit.locator(".sb-screen-audit-log__count")).toHaveText("6 entries");
  await assertNoViolations(page, "audit per-ride 390");
  expect(errors).toEqual([]);
});

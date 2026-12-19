// UI-27 — L11 Ride details in the browser harness (PW-01, Q24 = Playwright
// mandatory; DATA-04, DATA-05 entry, DATA-09 laptop delete, ANA-10, ANA-12,
// NFR-63, PLT-19).
//
// Runs over the BUILT ui/dist through the `?route=…&fixture=default` harness:
//   - the wide L11 block inside the LaptopShell at the three wide widths:
//     the whole-ride detail graph (520 px high, 1152 column at 1440), the
//     facts / devices / snapshot / rule lines from the fixture, the five
//     HR-zone rows and the bottom-right `Export` (>= 200 x 44);
//   - `Delete…` opens the contract destructive dialog with the requirement
//     wording `export in the ride detail first`; Cancel closes it;
//   - no power-zone table and no interval table exist on L11;
//   - the compact width keeps the phone header and stacks the same blocks;
//   - the wide L04 `Details ›` link and an L12 History row both open L11;
//   - the three NFR-63 conditions hold at every checked width.
//
// The six-width NFR-63 gate for this route also runs in e2e/smoke.spec.ts.
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const WIDE_WIDTHS = [1200, 1440, 1920] as const;
const VIEWPORT_HEIGHT = 900;
const FACTS =
  "50:00 · 171 W avg · 207 W max · 512 kJ · SS 20:30 · 87 rpm · 142 bpm";

async function openDetail(page: Page, width: number): Promise<void> {
  await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=detail&fixture=default");
  await expect(page.locator(".sb-screen-ride-detail__facts")).toHaveText(FACTS);
}

test("the wide L11 detail renders the graph, lines and HR-zone rows from the read", async ({
  page
}) => {
  await openDetail(page, 1440);

  await expect(page.locator("sb-laptop-shell sb-screen-ride-detail")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Ride details");
  await expect(page.locator("sb-laptop-shell .sb-screen-header__subtitle")).toHaveText(
    "15 Dec 2026 · Sweet Spot 3 × 10"
  );

  const graph = page.locator("sb-screen-ride-detail sb-ride-graph");
  await expect(graph).toHaveAttribute("data-variant", "detail");
  await expect(graph.locator(".sb-ride-graph__band")).toHaveCount(0);
  await expect(graph.locator(".sb-ride-graph__window-button")).toHaveCount(0);
  const graphBox = await graph.boundingBox();
  if (graphBox === null) throw new Error("detail graph has no box");
  expect(Math.round(graphBox.height)).toBe(520);

  expect(
    await page.locator(".sb-screen-ride-detail__body").evaluate((el) => Math.round(el.getBoundingClientRect().width))
  ).toBe(1152);

  await expect(page.locator(".sb-screen-ride-detail__devices")).toHaveText(
    "Trainer · Wahoo Kickr · Heart rate · Garmin HRM · Intervals.icu not configured"
  );
  await expect(page.locator(".sb-screen-ride-detail__snapshot")).toContainText(
    "Snapshot in this ride · FTP 225 W · scale 100 % (n = 0, d = 0) · effective 225 W"
  );
  await expect(page.locator(".sb-screen-ride-detail__snapshot")).toContainText("HR max 185 (measured)");
  await expect(page.locator(".sb-screen-ride-detail__rule")).toContainText(
    "cannot rewrite a finished ride."
  );

  await expect(page.locator(".sb-screen-ride-detail__hr-zone")).toHaveCount(5);
  await expect(page.locator(".sb-screen-ride-detail__hr-name")).toHaveText([
    "50–60 %",
    "60–70 %",
    "70–80 %",
    "80–90 %",
    "90–100 %"
  ]);
  await expect(page.locator(".sb-screen-ride-detail__hr-range").first()).toHaveText("93–111 bpm");
  await expect(page.locator(".sb-screen-ride-detail__hr-time").first()).toHaveText("02:00");

  // L11 carries no power-zone table and no interval table.
  await expect(page.locator("sb-screen-ride-detail sb-zone-row")).toHaveCount(0);
  await expect(page.locator("sb-screen-ride-detail sb-zone-progress-bar")).toHaveCount(0);
  await expect(page.locator("sb-screen-ride-detail .sb-screen-summary__interval-table")).toHaveCount(0);

  // The one export entry: 200 x 40 stretched to the 44 px floor, bottom right.
  const exportButton = page.locator("sb-screen-ride-detail .sb-screen-ride-detail__export");
  const exportBox = await exportButton.boundingBox();
  if (exportBox === null) throw new Error("export button has no box");
  expect(Math.round(exportBox.width)).toBeGreaterThanOrEqual(200);
  expect(exportBox.height).toBeGreaterThanOrEqual(44);
  const bodyBox = await page.locator(".sb-screen-ride-detail__body").boundingBox();
  if (bodyBox === null) throw new Error("body has no box");
  expect(exportBox.x + exportBox.width).toBeLessThanOrEqual(bodyBox.x + bodyBox.width + 0.5);
  // Bottom-right of the L11 column (the frame's 48 px bottom inset band).
  expect(exportBox.y).toBeGreaterThan(780);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("L11 wide at 1440", violations)).toEqual([]);
});

for (const width of WIDE_WIDTHS) {
  test(`the wide L11 detail holds the NFR-63 layout at ${width} px`, async ({ page }) => {
    await openDetail(page, width);
    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`L11 wide at ${width}`, violations)).toEqual([]);
  });
}

test("Delete… opens the destructive confirmation with the requirement wording and Cancel closes it", async ({
  page
}) => {
  await openDetail(page, 1440);

  const dialog = page.locator("sb-screen-ride-detail sb-dialog-danger");
  await expect(dialog).toHaveCount(0);

  await page.locator(".sb-screen-ride-detail__delete").click();
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("export in the ride detail first");
  await expect(page.locator("sb-screen-ride-detail")).toBeVisible();

  await dialog.locator(".sb-button-secondary").click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator("sb-screen-ride-detail")).toBeVisible();

  // Export stays on the detail (the export flow is UI-29).
  await page.locator(".sb-screen-ride-detail__export").click();
  await expect(page.locator("sb-screen-ride-detail")).toBeVisible();
});

test("the L04 Details link opens L11 and a History row opens L11 for that ride", async ({ page }) => {
  // L04 Summary at 1440 carries the Details link in the header.
  await page.setViewportSize({ width: 1440, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=summary&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-summary")).toBeVisible();
  const details = page.locator("sb-laptop-shell .sb-screen-header__link");
  await expect(details).toHaveText("Details ›");
  await details.click();
  await expect(page.locator("sb-laptop-shell sb-screen-ride-detail")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Ride details");

  // An L12 History row opens L11 for its ride (the merged row names both sources).
  await page.goto("/?route=history&fixture=default");
  await expect(page.locator(".sb-screen-history__wide-row").first()).toBeVisible();
  await page.locator(".sb-screen-history__wide-row[data-ride-id='ride-7f3a']").click();
  await expect(page.locator("sb-laptop-shell sb-screen-ride-detail")).toBeVisible();
  await expect(page.locator("sb-screen-ride-detail .sb-screen-ride-detail__sources")).toContainText(
    "ride-7f3a + ride-0b0e"
  );
});

test("the compact detail keeps the phone header and stacks the same blocks", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 900 });
  await page.goto("/?route=detail&fixture=default");
  await expect(page.locator("sb-screen-ride-detail .sb-screen-ride-detail__facts")).toHaveText(
    FACTS
  );
  await expect(page.locator("sb-screen-header-phone h1")).toHaveText("Ride details");
  await expect(page.locator(".sb-screen-header-phone__subtitle")).toHaveText(
    "15 Dec 2026 · Sweet Spot 3 × 10"
  );
  await expect(page.locator(".sb-screen-ride-detail__hr-zone")).toHaveCount(5);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("L11 compact at 390", violations)).toEqual([]);
});

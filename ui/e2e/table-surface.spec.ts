// Rounded table surfaces aligned to the card edges (operator request
// 2026-12-30): the one shared `.sb-table-surface` block
// (ui/src/lib/tableSurface.css) lines every table up with the cards above,
// below and beside it. One screen per table family is measured in Chromium at
// 390 / 1200 / 1440 px through the built ui/dist harness:
//   - Summary (real <table>, compact + wide): the phone interval table and the
//     wide zone / interval tables share the L04 ChartPanel column edge and its
//     lg radius (12);
//   - History (wide <table>): the table block spans the 1152 column with the
//     md radius (8) of the filter chips;
//   - Devices (wide role="table"): the table block shares the value-grid
//     edge and the md radius (8) of the value cards;
//   - Cluster (compact + wide role="table"): the device and lease tables
//     share the section column edge and the md radius (8) of the ClusterBlock;
//   - AuditLog (wide <table>): the table block shares the content column
//     edge with the overline band and the md radius (8).
// The table block's left/right edge and computed border-radius are recorded
// as the measured numbers in ui/README.md and the card's PR body.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";

const VIEWPORT_HEIGHT = 900;

interface BoxInfo {
  left: number;
  right: number;
  radius: string;
  overflow: string;
  surface: boolean;
}

async function boxesOf(page: Page, selector: string): Promise<BoxInfo[]> {
  return page.evaluate((sel: string): BoxInfo[] => {
    return [...document.querySelectorAll(sel)].map((element) => {
      const rect = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      return {
        left: rect.left,
        right: rect.right,
        radius: style.borderTopLeftRadius,
        overflow: style.overflow,
        surface: element.classList.contains("sb-table-surface")
      };
    });
  }, selector);
}

function expectEdge(actual: number, expected: number, label: string): void {
  expect(Math.abs(actual - expected), `${label} (${actual} vs ${expected})`).toBeLessThanOrEqual(0.5);
}

test("Summary: the table blocks match the L04 ChartPanel column edge and its lg radius", async ({
  page
}) => {
  // 390: the phone interval table is the shared rounded card, full column.
  await page.setViewportSize({ width: 390, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=summary&fixture=default");
  const compactTable = (await boxesOf(page, ".sb-screen-summary__interval-table"))[0];
  const compactColumn = (await boxesOf(page, ".sb-screen-summary__stats"))[0];
  if (compactTable === undefined || compactColumn === undefined) throw new Error("no compact table");
  expect(compactTable.surface).toBe(true);
  expect(compactTable.overflow).toBe("hidden");
  expect(compactTable.radius).toBe("12px");
  expectEdge(compactTable.left, compactColumn.left, "compact interval table left");
  expectEdge(compactTable.right, compactColumn.right, "compact interval table right");

  for (const width of [1200, 1440]) {
    await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
    await page.goto("/?route=summary&fixture=default");
    await expect(page.locator(".sb-screen-summary__wide-zone-table")).toBeVisible();

    const panels = await boxesOf(page, ".sb-chart-panel");
    const zoneTable = (await boxesOf(page, ".sb-screen-summary__wide-zone-table"))[0];
    const intervalTable = (await boxesOf(page, ".sb-screen-summary__interval-table"))[0];
    if (panels[0] === undefined || zoneTable === undefined || intervalTable === undefined) {
      throw new Error(`summary boxes missing at ${width}`);
    }
    expectEdge(zoneTable.left, panels[0].left, `summary zone table left @${width}`);
    expectEdge(zoneTable.right, panels[0].right, `summary zone table right @${width}`);
    expectEdge(intervalTable.left, panels[0].left, `summary interval table left @${width}`);
    expectEdge(intervalTable.right, panels[0].right, `summary interval table right @${width}`);
    // The table block reads the same lg radius as the ChartPanel above it.
    expect(panels[0].radius).toBe("12px");
    expect(zoneTable.radius).toBe(panels[0].radius);
    expect(intervalTable.radius).toBe(panels[0].radius);
    expect(zoneTable.surface && intervalTable.surface).toBe(true);
    expect(zoneTable.overflow).toBe("hidden");
    expect(intervalTable.overflow).toBe("hidden");
  }
});

test("History: the wide table block spans its column with the md radius of the filter chips", async ({
  page
}) => {
  for (const width of [1200, 1440]) {
    await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
    await page.goto("/?route=history&fixture=default");
    await expect(page.locator(".sb-screen-history__wide-table")).toBeVisible();

    const table = (await boxesOf(page, ".sb-screen-history__wide-table"))[0];
    const layout = (await boxesOf(page, ".sb-screen-history__wide-layout"))[0];
    const chip = (await boxesOf(page, ".sb-screen-history__chip"))[0];
    if (table === undefined || layout === undefined || chip === undefined) {
      throw new Error(`history boxes missing at ${width}`);
    }
    expect(table.surface).toBe(true);
    expect(table.overflow).toBe("hidden");
    expectEdge(table.left, layout.left, `history table left @${width}`);
    expectEdge(table.right, layout.right, `history table right @${width}`);
    expect(chip.radius).toBe("8px");
    expect(table.radius).toBe(chip.radius);
  }
});

test("Devices: the role=table block shares the value cards' edge and md radius", async ({ page }) => {
  for (const width of [1200, 1440]) {
    await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
    await page.goto("/?route=devices&fixture=default");
    await expect(page.locator(".sb-screen-devices__row")).toHaveCount(3);

    const table = (await boxesOf(page, ".sb-screen-devices__table"))[0];
    const grid = (await boxesOf(page, ".sb-screen-devices__value-grid"))[0];
    const card = (await boxesOf(page, ".sb-screen-devices__value-cell"))[0];
    if (table === undefined || grid === undefined || card === undefined) {
      throw new Error(`devices boxes missing at ${width}`);
    }
    expect(table.surface).toBe(true);
    expect(table.overflow).toBe("hidden");
    expectEdge(table.left, grid.left, `devices table left @${width}`);
    expectEdge(table.right, grid.right, `devices table right @${width}`);
    expect(card.radius).toBe("8px");
    expect(table.radius).toBe(card.radius);
    // The role="table" element is still the surface itself (no second box).
    await expect(page.locator(".sb-screen-devices__table")).toHaveAttribute("role", "table");
  }
});

test("Cluster: the phone and wide table blocks match their column and the ClusterBlock radius", async ({
  page
}) => {
  // 390: the compact device and lease tables are the shared rounded cards.
  await page.setViewportSize({ width: 390, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=cluster&fixture=cluster");
  await expect(page.locator(".sb-screen-cluster__devices-table").first()).toBeVisible();
  const compactTables = await boxesOf(page, ".sb-screen-cluster__devices-table");
  const compactSection = (await boxesOf(page, ".sb-screen-cluster__section"))[0];
  if (compactTables.length === 0 || compactSection === undefined) throw new Error("no cluster tables");
  for (const table of compactTables) {
    expect(table.surface).toBe(true);
    expect(table.overflow).toBe("hidden");
    expect(table.radius).toBe("8px");
    expectEdge(table.left, compactSection.left, "cluster compact table left");
    expectEdge(table.right, compactSection.right, "cluster compact table right");
  }

  for (const width of [1200, 1440]) {
    await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
    await page.goto("/?route=cluster&fixture=cluster");
    await expect(page.locator(".sb-cluster-block")).toBeVisible();
    const block = (await boxesOf(page, ".sb-cluster-block"))[0];
    const section = (await boxesOf(page, ".sb-screen-cluster__section"))[0];
    const tables = await boxesOf(
      page,
      ".sb-screen-cluster__devices-table, .sb-screen-cluster__leases-table"
    );
    if (block === undefined || section === undefined || tables.length === 0) {
      throw new Error(`cluster boxes missing at ${width}`);
    }
    expect(block.radius).toBe("8px");
    for (const table of tables) {
      expect(table.surface).toBe(true);
      expect(table.overflow).toBe("hidden");
      expectEdge(table.left, section.left, `cluster table left @${width}`);
      expectEdge(table.right, section.right, `cluster table right @${width}`);
      expect(table.radius).toBe(block.radius);
    }
  }
});

test("AuditLog: the wide table block shares the content column with the overline band", async ({
  page
}) => {
  for (const width of [1200, 1440]) {
    await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
    await page.goto("/?route=audit&fixture=synced");
    await expect(page.locator(".sb-screen-audit-log__table")).toBeVisible();

    const table = (await boxesOf(page, ".sb-screen-audit-log__table"))[0];
    const head = (await boxesOf(page, ".sb-screen-audit-log__head"))[0];
    if (table === undefined || head === undefined) throw new Error(`audit boxes missing at ${width}`);
    expect(table.surface).toBe(true);
    expect(table.overflow).toBe("hidden");
    expectEdge(table.left, head.left, `audit table left @${width}`);
    expectEdge(table.right, head.right, `audit table right @${width}`);
    expect(table.radius).toBe("8px");
  }
});

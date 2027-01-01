// Issue 737 — device rows are the 48 px compact geometry of
// `cmp / device-row-tile` on every surface that mounts `sb-device-row`:
// the pre-ride check (390 and 1440) and the Pair connected list (390).
//
// Geometry proof in the real layout engine: each row is 48 px, the pitch is
// 48 with no gap between rows, the devices section is 28 + 8 + 48 * n (the
// 18/600 section heading is a 28 px box, #758), and the 390 x 844 document
// holds without scroll.

import { expect, test, type Page } from "@playwright/test";

const ROW_PX = 48;
const PHONE = { width: 390, height: 844 } as const;
const WIDE = { width: 1440, height: 900 } as const;

async function rowTops(page: Page, selector: string): Promise<number[]> {
  return page.locator(selector).evaluateAll((nodes) =>
    nodes.map((node) => node.getBoundingClientRect().top)
  );
}

async function rowHeights(page: Page, selector: string): Promise<number[]> {
  return page.locator(selector).evaluateAll((nodes) =>
    nodes.map((node) => node.getBoundingClientRect().height)
  );
}

async function assertRows(page: Page, selector: string, count: number): Promise<void> {
  await expect(page.locator(selector)).toHaveCount(count);
  const heights = await rowHeights(page, selector);
  for (const height of heights) {
    expect(Math.abs(height - ROW_PX)).toBeLessThanOrEqual(0.5);
  }
  const tops = await rowTops(page, selector);
  for (let i = 0; i < tops.length; i += 1) {
    expect(Math.abs((tops[i] as number) - ((tops[0] as number) + ROW_PX * i))).toBeLessThanOrEqual(0.5);
  }
}

test("pre-ride device rows measure 48 px at 390 x 844 and the document holds (issue 737)", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=preRide&fixture=default");
  await expect(page.locator("sb-screen-pre-ride-check")).toBeVisible();
  const rows = page.locator(".sb-screen-pre-ride-check__device");
  const count = await rows.count();
  expect(count).toBeGreaterThanOrEqual(2);
  await assertRows(page, ".sb-screen-pre-ride-check__device", count);

  const section = await page
    .locator(".sb-screen-pre-ride-check__devices")
    .evaluate((node) => node.getBoundingClientRect().height);
  expect(Math.abs(section - (28 + 8 + ROW_PX * count))).toBeLessThanOrEqual(1);

  const fits = await page.evaluate(
    () => document.documentElement.scrollHeight === window.innerHeight
  );
  expect(fits).toBe(true);
});

test("pre-ride device rows measure 48 px at 1440 x 900 (issue 737)", async ({ page }) => {
  await page.setViewportSize(WIDE);
  await page.goto("/?route=preRide&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-pre-ride-check")).toBeVisible();
  const rows = page.locator(".sb-screen-pre-ride-check__device");
  const count = await rows.count();
  expect(count).toBeGreaterThanOrEqual(2);
  await assertRows(page, ".sb-screen-pre-ride-check__device", count);

  // Wide: the devices card adds 16 px padding top/bottom and a 1 px border
  // around the label (28), its 8 px gap and the rows.
  const section = await page
    .locator(".sb-screen-pre-ride-check__devices")
    .evaluate((node) => node.getBoundingClientRect().height);
  expect(Math.abs(section - (32 + 2 + 28 + 8 + ROW_PX * count))).toBeLessThanOrEqual(1);
});

test("Pair connected device rows measure 48 px at 390 (issue 737)", async ({ page }) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=default");
  await expect(page.locator("sb-screen-pair")).toBeVisible();
  const rows = page.locator(".sb-screen-pair__connected-row");
  const count = await rows.count();
  expect(count).toBeGreaterThan(0);
  await assertRows(page, ".sb-screen-pair__connected-row", count);
});

// v0.1.8 operator fix — the workout overview (02 Choose workout detail) sets
// the repeat stepper and the derived duration in ONE row (repeats left,
// duration right) and drops the `from the repeat count` caption (WKT-07
// amended 2026-12-20). Runs over the BUILT ui/dist through the fixture
// harness at the compact widths 390 / 600 and the wide widths 1200 / 1440:
//   - the top edges of the two blocks sit on the same line (± 4 px);
//   - the stepper is left of the duration and nothing overflows the column
//     (`scrollWidth <= clientWidth` on the document);
//   - the caption text is rendered nowhere in the detail;
//   - a repeat step keeps the row (1:02:00 beside the stepper at 390 too).
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const COMPACT_WIDTHS = [390, 600] as const;
const WIDE_WIDTHS = [1200, 1440] as const;
const HEIGHT = 900;
const SAME_ROW_TOLERANCE_PX = 4;

interface RowBoxes {
  controlTop: number;
  derivedTop: number;
  controlRight: number;
  derivedLeft: number;
  derivedRight: number;
  contentRight: number;
  scrollWidth: number;
  clientWidth: number;
}

async function openRow(page: Page, width: number): Promise<void> {
  await page.setViewportSize({ width, height: HEIGHT });
  await page.goto("/?route=choose&fixture=default");
  const row = page.locator(
    ".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10']"
  );
  if (width >= 1200) {
    await row.locator(".sb-screen-choose-workout__wide-row").click();
    await expect(page.locator(".sb-screen-choose-workout__wide-detail")).toBeVisible();
  } else {
    // ISSUE-439: the whole card is the tap target — the profile strip opens it.
    await row.locator(".sb-screen-choose-workout__thumb").click();
    await expect(row.locator(".sb-screen-choose-workout__detail")).toBeVisible();
  }
}

async function rowBoxes(page: Page, width: number): Promise<RowBoxes> {
  return page.evaluate((wide) => {
    const detail = wide
      ? document.querySelector(".sb-screen-choose-workout__wide-detail .sb-screen-choose-workout__detail")
      : document.querySelector(".sb-screen-choose-workout__detail");
    const controls = detail?.querySelector(".sb-screen-choose-workout__controls");
    const derived = detail?.querySelector(".sb-screen-choose-workout__derived");
    const content = detail?.querySelector(".sb-screen-choose-workout__setup");
    if (!detail || !controls || !derived || !content) throw new Error("detail row missing");
    const controlRect = controls.getBoundingClientRect();
    const derivedRect = derived.getBoundingClientRect();
    const contentRect = content.getBoundingClientRect();
    return {
      controlTop: Math.round(controlRect.top * 10) / 10,
      derivedTop: Math.round(derivedRect.top * 10) / 10,
      controlRight: Math.round(controlRect.right * 10) / 10,
      derivedLeft: Math.round(derivedRect.left * 10) / 10,
      derivedRight: Math.round(derivedRect.right * 10) / 10,
      contentRight: Math.round(contentRect.right * 10) / 10,
      scrollWidth: document.documentElement.scrollWidth,
      clientWidth: document.documentElement.clientWidth
    };
  }, width >= 1200);
}

for (const width of COMPACT_WIDTHS) {
  test(`compact ${width}: repeats and duration share one row, no caption`, async ({ page }) => {
    await openRow(page, width);
    const boxes = await rowBoxes(page, width);

    expect(Math.abs(boxes.controlTop - boxes.derivedTop)).toBeLessThanOrEqual(
      SAME_ROW_TOLERANCE_PX
    );
    expect(boxes.controlRight).toBeLessThanOrEqual(boxes.derivedLeft);
    expect(boxes.derivedRight).toBeLessThanOrEqual(boxes.contentRight + 1);
    expect(boxes.scrollWidth).toBeLessThanOrEqual(boxes.clientWidth);

    const detail = page.locator(".sb-screen-choose-workout__detail");
    await expect(detail).not.toContainText("from the repeat count");
    await expect(detail.locator(".sb-screen-choose-workout__derived-caption")).toHaveCount(0);

    // One repeat step (50:00 -> 1:02:00) keeps the two blocks on one row at 390.
    await detail.locator("sb-stepper .sb-stepper__button-plus").click();
    await expect(detail.locator(".sb-screen-choose-workout__derived-value")).toHaveText("1:02:00");
    const stepped = await rowBoxes(page, width);
    expect(Math.abs(stepped.controlTop - stepped.derivedTop)).toBeLessThanOrEqual(
      SAME_ROW_TOLERANCE_PX
    );
    expect(stepped.controlRight).toBeLessThanOrEqual(stepped.derivedLeft);
    expect(stepped.scrollWidth).toBeLessThanOrEqual(stepped.clientWidth);

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`choose detail at ${width}`, violations)).toEqual([]);
  });
}

for (const width of WIDE_WIDTHS) {
  test(`wide ${width}: repeats and duration share one row in the detail panel, no caption`, async ({
    page
  }) => {
    await openRow(page, width);
    const boxes = await rowBoxes(page, width);

    expect(Math.abs(boxes.controlTop - boxes.derivedTop)).toBeLessThanOrEqual(
      SAME_ROW_TOLERANCE_PX
    );
    expect(boxes.controlRight).toBeLessThanOrEqual(boxes.derivedLeft);
    expect(boxes.derivedRight).toBeLessThanOrEqual(boxes.contentRight + 1);
    expect(boxes.scrollWidth).toBeLessThanOrEqual(boxes.clientWidth);

    const detail = page.locator(".sb-screen-choose-workout__wide-detail");
    await expect(detail).not.toContainText("from the repeat count");
    await expect(detail.locator(".sb-screen-choose-workout__derived-caption")).toHaveCount(0);

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`wide choose detail at ${width}`, violations)).toEqual([]);
  });
}

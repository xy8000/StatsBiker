// PW-01 — the layout gate must bite.
//
// The acceptance criterion of the card: "a fixture page with a deliberate 1 px
// overflow and a sub-44 px control fails the layout helper locally (the gate
// bites)". This spec feeds the shared helper (ui/e2e/layout.ts) three
// deliberately broken fixture pages — 1 px horizontal overflow, clipped text
// and a sub-44 px control — plus one clean page, and asserts the helper
// refuses the broken ones with the right violation kind and accepts the clean
// one. No colour literal and no custom-property reference appears in the
// markup: the harness carries none in any file under ui/e2e/.

import { expect, test, type Page } from "@playwright/test";
import { assertLayout, collectLayoutViolations } from "./layout";

const CLEAN_PAGE = `<!doctype html>
<html>
  <body style="margin: 0">
    <p style="margin: 8px; font-size: 16px; line-height: 24px">A clean fixture page that fits its box.</p>
    <button style="inline-size: 120px; block-size: 56px; margin: 8px">Continue</button>
  </body>
</html>`;

const ONE_PIXEL_OVERFLOW_PAGE = `<!doctype html>
<html>
  <body style="margin: 0">
    <p style="margin: 8px; font-size: 16px; line-height: 24px">The block below is 1 px wider than the viewport.</p>
    <div style="inline-size: calc(100vw + 1px); block-size: 8px"></div>
    <button style="inline-size: 120px; block-size: 56px; margin: 8px">Continue</button>
  </body>
</html>`;

const CLIPPED_TEXT_PAGE = `<!doctype html>
<html>
  <body style="margin: 0">
    <p style="margin: 8px; block-size: 12px; overflow: hidden; font-size: 16px; line-height: 24px">
      This sentence is taller than the twelve pixels it is given.
    </p>
    <button style="inline-size: 120px; block-size: 56px; margin: 8px">Continue</button>
  </body>
</html>`;

const SMALL_CONTROL_PAGE = `<!doctype html>
<html>
  <body style="margin: 0">
    <p style="margin: 8px; font-size: 16px; line-height: 24px">The control below is 40 x 40 px.</p>
    <button style="inline-size: 40px; block-size: 40px; margin: 8px">Go</button>
  </body>
</html>`;

// ISSUE-257: a scrollport whose child overflows horizontally by 24 px (the
// negative-margin shape that clipped the Ride-start card at the left edge).
const INNER_OVERFLOW_PAGE = `<!doctype html>
<html>
  <body style="margin: 0">
    <p style="margin: 8px; font-size: 16px; line-height: 24px">The scrollport below clips its child.</p>
    <div style="inline-size: 320px; overflow-x: auto">
      <div style="margin-inline: -24px; block-size: 16px"></div>
    </div>
    <button style="inline-size: 120px; block-size: 56px; margin: 8px">Continue</button>
  </body>
</html>`;

async function openFixture(page: Page, html: string): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.setContent(html);
}

test("the layout helper accepts a clean fixture page", async ({ page }) => {
  await openFixture(page, CLEAN_PAGE);
  expect(await collectLayoutViolations(page)).toEqual([]);
  await expect(assertLayout(page, "clean fixture")).resolves.toBeUndefined();
});

test("a 1 px horizontal overflow fails the layout helper", async ({ page }) => {
  await openFixture(page, ONE_PIXEL_OVERFLOW_PAGE);
  const violations = await collectLayoutViolations(page);
  expect(violations.map((violation) => violation.kind)).toContain("horizontal-overflow");
  await expect(assertLayout(page, "overflow fixture")).rejects.toThrow(/horizontal-overflow/);
});

test("clipped text fails the layout helper", async ({ page }) => {
  await openFixture(page, CLIPPED_TEXT_PAGE);
  const violations = await collectLayoutViolations(page);
  expect(violations.map((violation) => violation.kind)).toContain("clipped-text");
  await expect(assertLayout(page, "clipped fixture")).rejects.toThrow(/clipped-text/);
});

test("a sub-44 px control fails the layout helper", async ({ page }) => {
  await openFixture(page, SMALL_CONTROL_PAGE);
  const violations = await collectLayoutViolations(page);
  expect(violations.map((violation) => violation.kind)).toContain("small-control");
  await expect(assertLayout(page, "small-control fixture")).rejects.toThrow(/small-control/);
});

test("inner overflow inside a scrollport fails the layout helper (ISSUE-257)", async ({ page }) => {
  await openFixture(page, INNER_OVERFLOW_PAGE);
  const violations = await collectLayoutViolations(page);
  expect(violations.map((violation) => violation.kind)).toContain("inner-overflow");
  await expect(assertLayout(page, "inner-overflow fixture")).rejects.toThrow(/inner-overflow/);
});

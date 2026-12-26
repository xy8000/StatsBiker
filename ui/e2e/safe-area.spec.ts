// Issue 430 — Android edge-to-edge safe-area contract (UI part, card
// t_8fa66706). Measured over the BUILT ui/dist in Chromium at the phone frame
// 390 x 844:
//   - with no safe area reported (desktop Chromium answers 0 px for the env()
//     fallback) the shell reserves nothing and the tab bar sits on the frame
//     bottom;
//   - with the two inset custom properties written on <html> — the exact call
//     the Kotlin WindowInsets bridge of card part 2 makes — the shell reserves
//     them above and below: the Setup heading moves down by the top inset,
//     the Setup bottom bar and the Home tab bar end above the gesture band,
//     and a full-height screen (Choose) still fits the viewport with no
//     document scroll;
//   - no layout violation (NFR-63) in either state.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// carries no colour literal and no custom-property reference expression.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const PHONE = { width: 390, height: 844 } as const;
const INSET_TOP = 32;
const INSET_BOTTOM = 24;

/** The Android bridge's write: two inline custom properties on <html>. */
async function setInsets(page: Page, top: number, bottom: number): Promise<void> {
  await page.evaluate(
    (insets: { top: number; bottom: number }): void => {
      const root = document.documentElement.style;
      root.setProperty("--sb-inset-top", `${insets.top}px`);
      root.setProperty("--sb-inset-bottom", `${insets.bottom}px`);
    },
    { top, bottom }
  );
}

async function shellPadding(page: Page): Promise<{ top: string; bottom: string }> {
  return page.evaluate((): { top: string; bottom: string } => {
    const shell = document.querySelector("sb-app-shell");
    if (shell === null) throw new Error("app shell missing");
    const style = getComputedStyle(shell);
    return { top: style.paddingBlockStart, bottom: style.paddingBlockEnd };
  });
}

async function boxTop(page: Page, selector: string): Promise<number> {
  const box = await page.locator(selector).boundingBox();
  if (box === null) throw new Error(`no box for ${selector}`);
  return box.y;
}

async function boxBottom(page: Page, selector: string): Promise<number> {
  const box = await page.locator(selector).boundingBox();
  if (box === null) throw new Error(`no box for ${selector}`);
  return box.y + box.height;
}

async function assertNoViolations(page: Page, label: string): Promise<void> {
  const violations = await collectLayoutViolations(page);
  if (violations.length > 0) throw new Error(formatViolations(label, violations));
}

test("no safe area reported: the shell reserves nothing and the tab bar sits on the frame bottom", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-screen-home sb-tab-bar")).toBeVisible();

  expect(await shellPadding(page)).toEqual({ top: "0px", bottom: "0px" });
  expect(await boxBottom(page, "sb-screen-home sb-tab-bar")).toBeCloseTo(PHONE.height, 0);
  await assertNoViolations(page, "safe-area: home without insets");
});

test("Setup: the heading clears the status bar and Continue clears the gesture bar", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=setup&fixture=first-run");
  const screen = page.locator("sb-screen-setup");
  await expect(screen).toBeVisible();
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Set up StatsBiker");

  const headerBefore = await boxTop(page, "sb-screen-setup sb-screen-header-phone");
  const barBefore = await boxBottom(page, "sb-screen-setup sb-bottom-bar-two-action");

  await setInsets(page, INSET_TOP, INSET_BOTTOM);

  expect(await shellPadding(page)).toEqual({ top: `${INSET_TOP}px`, bottom: `${INSET_BOTTOM}px` });
  expect(await boxTop(page, "sb-screen-setup sb-screen-header-phone")).toBeCloseTo(
    headerBefore + INSET_TOP,
    0
  );
  expect(await boxBottom(page, "sb-screen-setup sb-bottom-bar-two-action")).toBeCloseTo(
    PHONE.height - INSET_BOTTOM,
    0
  );
  // The one short screen: the padded shell still fits the window exactly.
  expect(barBefore).toBeLessThanOrEqual(PHONE.height);
  await assertNoViolations(page, "safe-area: setup with insets");
});

test("Home: the tab bar ends above the gesture band", async ({ page }) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-screen-home sb-tab-bar")).toBeVisible();

  await setInsets(page, INSET_TOP, INSET_BOTTOM);

  expect(await boxBottom(page, "sb-screen-home sb-tab-bar")).toBeCloseTo(
    PHONE.height - INSET_BOTTOM,
    0
  );
  await assertNoViolations(page, "safe-area: home with insets");
});

test("a full-height screen keeps its footer above the gesture band and no document scroll", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=preRide&fixture=default");
  const screen = page.locator("sb-screen-pre-ride-check");
  await expect(screen).toBeVisible();
  const go = screen.locator(".sb-screen-pre-ride-check__footer > sb-button-primary");
  await expect(go).toHaveText("GO");

  // The screen fills exactly the frame before the insets arrive.
  const before = await page.evaluate((): { innerHeight: number; scrollHeight: number } => ({
    innerHeight: window.innerHeight,
    scrollHeight: document.documentElement.scrollHeight
  }));
  expect(before.scrollHeight).toBeLessThanOrEqual(before.innerHeight);
  expect(await boxBottom(page, ".sb-screen-pre-ride-check__footer")).toBeCloseTo(PHONE.height, 0);

  await setInsets(page, INSET_TOP, INSET_BOTTOM);

  // A screen floored at 100dvh instead of the inset viewport would push the
  // document 56 px past the window here; the footer has to stay in the frame.
  const after = await page.evaluate((): { innerHeight: number; scrollHeight: number } => ({
    innerHeight: window.innerHeight,
    scrollHeight: document.documentElement.scrollHeight
  }));
  expect(after.scrollHeight).toBeLessThanOrEqual(after.innerHeight);
  expect(await boxTop(page, "sb-screen-pre-ride-check")).toBeCloseTo(INSET_TOP, 0);
  expect(await boxBottom(page, ".sb-screen-pre-ride-check__footer")).toBeCloseTo(
    PHONE.height - INSET_BOTTOM,
    0
  );
  await assertNoViolations(page, "safe-area: ready to ride with insets");
});

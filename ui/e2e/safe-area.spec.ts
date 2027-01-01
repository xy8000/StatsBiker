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

/**
 * ISSUE-546: the lowest bottom edge of the bar's interactive controls. At 390
 * px the bar's border box reaches the viewport bottom while the controls stay
 * above the gesture band.
 */
async function controlsBottom(page: Page, selector: string): Promise<number> {
  return page.evaluate((sel: string): number => {
    const bar = document.querySelector(sel);
    if (bar === null) throw new Error(`missing bar ${sel}`);
    const controls = [...bar.querySelectorAll("button, [role='button']")];
    if (controls.length === 0) throw new Error(`no control in ${sel}`);
    return Math.max(...controls.map((control) => control.getBoundingClientRect().bottom));
  }, selector);
}

/**
 * ISSUE-546: true when the bar's surface owns the bottom pixel row of the
 * viewport (the gesture band is painted by the bar, not the shell canvas).
 */
async function barOwnsBottomEdge(page: Page, selector: string): Promise<boolean> {
  return page.evaluate((sel: string): boolean => {
    const bar = document.querySelector(sel);
    if (bar === null) throw new Error(`missing bar ${sel}`);
    const hit = document.elementFromPoint(window.innerWidth / 2, window.innerHeight - 1);
    return hit !== null && hit.closest(sel) === bar;
  }, selector);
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
  // ISSUE-546: the bar's surface fills the gesture band down to the viewport
  // bottom; the Continue control stays clear of the inset.
  const setupBar = "sb-screen-setup sb-bottom-bar-two-action";
  expect(await boxBottom(page, setupBar)).toBeCloseTo(PHONE.height, 0);
  expect(await barOwnsBottomEdge(page, setupBar)).toBe(true);
  expect(await controlsBottom(page, setupBar)).toBeLessThanOrEqual(PHONE.height - INSET_BOTTOM);
  // The one short screen: the padded shell still fits the window exactly.
  expect(barBefore).toBeLessThanOrEqual(PHONE.height);
  await assertNoViolations(page, "safe-area: setup with insets");
});

test("Home: the tab bar fills the gesture band and its slots clear it (ISSUE-546)", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-screen-home sb-tab-bar")).toBeVisible();

  await setInsets(page, INSET_TOP, INSET_BOTTOM);

  const tabBar = "sb-screen-home sb-tab-bar";
  // ISSUE-546: the tab bar's border box is 56 px + the inset and reaches the
  // viewport bottom, painting the gesture band; the four slots end above it.
  expect(await boxBottom(page, tabBar)).toBeCloseTo(PHONE.height, 0);
  const tabBox = await page.locator(tabBar).boundingBox();
  if (tabBox === null) throw new Error("no home tab bar box");
  expect(Math.round(tabBox.height)).toBe(56 + INSET_BOTTOM);
  expect(await barOwnsBottomEdge(page, tabBar)).toBe(true);
  expect(await controlsBottom(page, tabBar)).toBeLessThanOrEqual(PHONE.height - INSET_BOTTOM);
  await assertNoViolations(page, "safe-area: home with insets");
});

test("Workouts: the tab bar fills the gesture band and its slots clear it (ISSUE-458, ISSUE-546)", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=choose&fixture=default");
  await expect(page.locator("sb-screen-choose-workout sb-tab-bar")).toBeVisible();

  await setInsets(page, INSET_TOP, INSET_BOTTOM);

  const tabBar = "sb-screen-choose-workout sb-tab-bar";
  expect(await boxBottom(page, tabBar)).toBeCloseTo(PHONE.height, 0);
  expect(await barOwnsBottomEdge(page, tabBar)).toBe(true);
  expect(await controlsBottom(page, tabBar)).toBeLessThanOrEqual(PHONE.height - INSET_BOTTOM);
  await assertNoViolations(page, "safe-area: workouts with insets");
});

// issue 736: `cluster-empty` (the `no session` state, two-line caption) is the
// tight case at the inset viewport — design §5/§7 named it; run both fixtures.
for (const fixture of ["default", "cluster-empty"] as const) {
test(`a full-height screen keeps its footer above the gesture band and no document scroll (${fixture})`, async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto(`/?route=preRide&fixture=${fixture}`);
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
  // ISSUE-546: the footer bar's surface reaches the viewport bottom; GO ends
  // clear of the gesture band.
  const footer = ".sb-screen-pre-ride-check__footer";
  expect(await boxBottom(page, footer)).toBeCloseTo(PHONE.height, 0);
  expect(await barOwnsBottomEdge(page, footer)).toBe(true);
  expect(await controlsBottom(page, footer)).toBeLessThanOrEqual(PHONE.height - INSET_BOTTOM);
  // issue 736 ack: the CLUSTER section's last line must end above the pinned
  // footer (previously the body bottom painted under it in the no-session state).
  if (fixture === "cluster-empty") {
    const cluster = ".sb-screen-pre-ride-check__cluster";
    await expect(
      page.locator(`${cluster} .sb-screen-pre-ride-check__cluster-caption`)
    ).toBeVisible();
    expect(await boxBottom(page, cluster)).toBeLessThanOrEqual(await boxTop(page, footer));
  }
  await assertNoViolations(page, `safe-area: ready to ride with insets (${fixture})`);
});
}

// ---- ISSUE-438: the compact footer bar is pinned to the screen bottom ------
//
// Before: `.sb-screen-summary__footer` was a flex item after the body, so on
// Ride complete (`Done`) it sat at the end of a document two viewports tall —
// the operator had to scroll to finish the ride. Now the bar sticks to the
// bottom edge of the visible screen (`.sb-compact-footer-bar`), ends above
// the gesture band like every other bottom bar and keeps its flow space, so
// the last body row scrolls clear of it.

for (const viewport of [
  { width: 390, height: 844 },
  { width: 600, height: 900 }
] as const) {
  test(`ISSUE-438: Done on Ride complete sits on the screen bottom at ${viewport.width} x ${viewport.height}`, async ({
    page
  }) => {
    await page.setViewportSize(viewport);
    await page.goto("/?route=summary&fixture=default");
    const screen = page.locator("sb-screen-summary");
    await expect(screen).toBeVisible();
    const done = screen.locator(".sb-screen-summary__footer > sb-button-primary");
    await expect(done).toHaveText("Done");

    // The body is taller than the frame: the proof is the bar, not a short page.
    const doc = await page.evaluate((): { innerHeight: number; scrollHeight: number; scrollY: number } => ({
      innerHeight: window.innerHeight,
      scrollHeight: document.documentElement.scrollHeight,
      scrollY: window.scrollY
    }));
    expect(doc.scrollHeight).toBeGreaterThan(doc.innerHeight * 1.5);
    expect(doc.scrollY).toBe(0);

    // Without scrolling: one bar on the frame bottom, the whole button inside it.
    await expect(page.locator(".sb-screen-summary__footer")).toHaveCount(1);
    expect(
      await page
        .locator(".sb-screen-summary__footer")
        .evaluate((element): string => getComputedStyle(element).position)
    ).toBe("sticky");
    expect(await boxBottom(page, ".sb-screen-summary__footer")).toBeCloseTo(viewport.height, 0);
    const doneBox = await done.boundingBox();
    if (doneBox === null) throw new Error("no Done box");
    expect(doneBox.y).toBeGreaterThan(0);
    expect(doneBox.y + doneBox.height).toBeLessThanOrEqual(viewport.height);

    // ISSUE-546: the gesture band is painted by the bar's own surface down to
    // the viewport bottom, the controls (Done) clear the band.
    await setInsets(page, INSET_TOP, INSET_BOTTOM);
    expect(await boxBottom(page, ".sb-screen-summary__footer")).toBeCloseTo(viewport.height, 0);
    expect(await barOwnsBottomEdge(page, ".sb-screen-summary__footer")).toBe(true);
    expect(await controlsBottom(page, ".sb-screen-summary__footer")).toBeLessThanOrEqual(
      viewport.height - INSET_BOTTOM
    );

    // At the end of the scroll the bar is still the one element on that edge
    // (surface through the gesture band) and the last body row ends above it
    // (nothing is covered).
    await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
    await expect(page.locator(".sb-screen-summary__footer")).toHaveCount(1);
    expect(await boxBottom(page, ".sb-screen-summary__footer")).toBeCloseTo(viewport.height, 0);
    expect(await barOwnsBottomEdge(page, ".sb-screen-summary__footer")).toBe(true);
    expect(await controlsBottom(page, ".sb-screen-summary__footer")).toBeLessThanOrEqual(
      viewport.height - INSET_BOTTOM
    );
    const lastBodyRowBottom = await page.evaluate((): number => {
      const body = document.querySelector(".sb-screen-summary__body");
      if (body === null) throw new Error("summary body missing");
      return Math.max(...[...body.children].map((child) => child.getBoundingClientRect().bottom));
    });
    expect(lastBodyRowBottom).toBeLessThanOrEqual(
      (await boxTop(page, ".sb-screen-summary__footer")) + 1
    );
    await assertNoViolations(page, `safe-area: summary footer pin at ${viewport.width}`);
  });
}

test("ISSUE-438: the Sync screen carries no pinned footer — every provider owns its Disconnect (#455)", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");
  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();

  // The one global Disconnect footer of UI-41 is gone: every provider's
  // section holds its own Disconnect button.
  await expect(page.locator(".sb-screen-sync__footer")).toHaveCount(0);
  const sections = screen.locator("section.sb-screen-sync__provider");
  await expect(sections).toHaveCount(3);
  for (const destination of ["intervals", "strava", "garmin"]) {
    const disconnect = screen.locator(
      `section.sb-screen-sync__provider[data-destination="${destination}"] .sb-screen-sync__disconnect`
    );
    await expect(disconnect).toBeVisible();
    const box = await disconnect.boundingBox();
    if (box === null) throw new Error(`no Disconnect box for ${destination}`);
    expect(Math.round(box.width)).toBeGreaterThanOrEqual(44);
    expect(Math.round(box.height)).toBeGreaterThanOrEqual(44);
  }
  await assertNoViolations(page, "safe-area: sync provider sections");
});

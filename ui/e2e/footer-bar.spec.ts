// Wide footer finding (v0.1.11, ISSUE-258): the wide footer bar (Devices /
// Add device) is the same bar as the L03 Ride bottom bar — one shared
// `.sb-wide-action-bar` box rule (background, border-top, padding, gap, 44 px
// child height) and the footer sits on the window bottom edge at the full
// main-column width with its primary at the right end (24 px page-gutter
// inset since ISSUE-267, 200 x 44).
//
// Runs over the BUILT ui/dist through the `?route=…&fixture=default` harness.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

async function boxOf(page: Page, selector: string): Promise<Box> {
  const box = await page.locator(selector).first().boundingBox();
  if (box === null) throw new Error(`no box for ${selector}`);
  return box;
}

async function barStyles(page: Page, selector: string): Promise<Record<string, string>> {
  return page.locator(selector).first().evaluate((element) => {
    const style = getComputedStyle(element);
    const primary = element.querySelector("sb-button-primary") as HTMLElement | null;
    const slot = element.querySelector(".sb-bottom-bar__slot") as HTMLElement | null;
    const child = primary ?? slot ?? element.firstElementChild;
    return {
      backgroundColor: style.backgroundColor,
      borderTopWidth: style.borderTopWidth,
      borderTopColor: style.borderTopColor,
      borderTopStyle: style.borderTopStyle,
      paddingTop: style.paddingTop,
      paddingBottom: style.paddingBottom,
      paddingLeft: style.paddingLeft,
      paddingRight: style.paddingRight,
      gap: style.gap,
      childHeight: child === null ? "none" : String(Math.round(child.getBoundingClientRect().height))
    };
  });
}

test("the wide footer bar is the same bar as the L03 Ride bottom bar (ISSUE-258)", async ({
  page
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=devices&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-devices")).toBeVisible();
  const footer = await barStyles(page, "sb-laptop-shell .sb-laptop-shell__footer");
  const rail = await boxOf(page, "sb-laptop-shell sb-nav-rail");
  const footerBox = await boxOf(page, "sb-laptop-shell .sb-laptop-shell__footer");
  const primary = await boxOf(page, "sb-laptop-shell .sb-laptop-shell__footer > sb-button-primary");

  // Geometry at 1440 x 900: full width of the main column (rail edge to the
  // window edge), sitting on the window bottom edge; the primary is 200 x 44
  // at the right end with the bar's 24 px page-gutter inset (ISSUE-267).
  expect(Math.round(footerBox.x)).toBe(Math.round(rail.x + rail.width));
  expect(Math.round(footerBox.width)).toBe(Math.round(1440 - rail.width));
  expect(Math.round(footerBox.y + footerBox.height)).toBe(900);
  expect(Math.round(footerBox.height)).toBe(69);
  expect(Math.round(primary.width)).toBe(200);
  expect(Math.round(primary.height)).toBe(44);
  expect(Math.round(primary.x + primary.width)).toBe(1440 - 24);
  expect(Math.round(primary.y + primary.height)).toBe(900 - 12);
  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("devices footer at 1440", violations)).toEqual([]);

  await page.goto("/?route=workout&fixture=default");
  await expect(page.locator("sb-screen-workout .sb-screen-workout__wide-bar")).toBeVisible();
  const rideBar = await barStyles(page, "sb-screen-workout .sb-screen-workout__wide-bar");

  // One shared box rule set: the same computed background, top rule, padding
  // and gap on both bars, and 44 px tall children in both.
  for (const key of [
    "backgroundColor",
    "borderTopWidth",
    "borderTopColor",
    "borderTopStyle",
    "paddingTop",
    "paddingBottom",
    "paddingLeft",
    "paddingRight",
    "gap"
  ]) {
    expect(footer[key], `${key} footer vs ride bar`).toBe(rideBar[key]);
  }
  expect(footer.childHeight).toBe("44");
  expect(rideBar.childHeight).toBe("44");
});

test("the wide footer bar keeps the main-column width at 1200 / 1280 / 1920 (ISSUE-258)", async ({
  page
}) => {
  for (const width of [1200, 1280, 1920] as const) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/?route=devices&fixture=default");
    await expect(page.locator("sb-laptop-shell sb-screen-devices")).toBeVisible();
    const rail = await boxOf(page, "sb-laptop-shell sb-nav-rail");
    const footerBox = await boxOf(page, "sb-laptop-shell .sb-laptop-shell__footer");
    const primary = await boxOf(
      page,
      "sb-laptop-shell .sb-laptop-shell__footer > sb-button-primary"
    );
    expect(Math.round(footerBox.x), `${width}: footer x`).toBe(Math.round(rail.x + rail.width));
    expect(Math.round(footerBox.width), `${width}: footer width`).toBe(
      Math.round(width - rail.width)
    );
    expect(Math.round(footerBox.y + footerBox.height), `${width}: footer bottom`).toBe(900);
    expect(Math.round(primary.x + primary.width), `${width}: primary right`).toBe(width - 24);
    expect(Math.round(primary.y + primary.height), `${width}: primary bottom`).toBe(900 - 12);
    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`devices footer at ${width}`, violations)).toEqual([]);
  }
});

// ---- ISSUE-270: Workouts (choose) footer ------------------------------------

test("the Workouts footer: one Choose primary, disabled without a selection, enabled once a workout is open (ISSUE-270)", async ({
  page
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=choose&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();

  const footer = page.locator("sb-laptop-shell .sb-laptop-shell__footer");
  const primary = footer.locator(":scope > sb-button-primary");
  await expect(footer).toBeVisible();
  await expect(primary).toHaveText("Choose");
  // Nothing is selected at rest: the one Choose is present but inert, at the
  // right end of the shared bar on the 24 px page gutter (200 x 44).
  await expect(primary).toHaveAttribute("aria-disabled", "true");
  const box = await primary.boundingBox();
  if (box === null) throw new Error("no footer Choose box");
  expect(Math.round(box.width)).toBe(200);
  expect(Math.round(box.height)).toBe(44);
  expect(Math.round(box.x + box.width)).toBe(1440 - 24);
  expect(Math.round(box.y + box.height)).toBe(900 - 12);
  // The detail panel is not open; no second Choose exists in the content
  // (the hidden library-error dialog's primary is the only other button).
  await expect(page.locator(".sb-screen-choose-workout__wide-layout sb-button-primary")).toHaveCount(0);

  // Opening a row (with its pre-ride plan) frees the footer primary.
  await page
    .locator(
      ".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10'] .sb-screen-choose-workout__wide-row"
    )
    .click();
  await expect(page.locator(".sb-screen-choose-workout__wide-detail")).toBeVisible();
  await expect(primary).not.toHaveAttribute("aria-disabled", "true");
  await expect(page.locator(".sb-screen-choose-workout__wide-detail sb-button-primary")).toHaveCount(0);

  // Closing the row locks it again.
  await page
    .locator(
      ".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10'] .sb-screen-choose-workout__wide-row"
    )
    .click();
  await expect(page.locator(".sb-screen-choose-workout__wide-detail")).toBeHidden();
  await expect(primary).toHaveAttribute("aria-disabled", "true");

  // Open it again and route from the footer.
  await page
    .locator(
      ".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10'] .sb-screen-choose-workout__wide-row"
    )
    .click();
  await expect(primary).not.toHaveAttribute("aria-disabled", "true");
  await primary.click();
  await expect(page.locator("sb-laptop-shell sb-screen-pre-ride-check")).toBeVisible();

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("workouts footer at 1440", violations)).toEqual([]);
});

test("compact 390: the Workouts Choose sits at the end of the open detail block, the phone tab bar is the footer (ISSUE-439, ISSUE-458)", async ({
  page
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=choose&fixture=default");
  const screen = page.locator("sb-screen-choose-workout");
  await expect(screen).toBeVisible();

  // ISSUE-439: the compact screen has no action footer bar, and no primary
  // exists before a workout is selected. ISSUE-458: its bottom footer is the
  // phone tab bar — DOM order is header → body → error view → tab bar
  // (the Home/History order), `Workouts` active, pinned to the frame bottom.
  await expect(screen.locator(".sb-screen-choose-workout__footer")).toHaveCount(0);
  const order = await screen.evaluate((node) =>
    [...node.children].map((child) => child.tagName.toLowerCase())
  );
  expect(order.slice(0, 4)).toEqual([
    "sb-screen-header-phone",
    "div",
    "sb-empty-state",
    "sb-tab-bar"
  ]);
  const tabBar = screen.locator("sb-tab-bar");
  await expect(tabBar).toBeVisible();
  await expect(tabBar).toHaveAttribute("active", "workouts");
  await expect(tabBar.locator(".sb-tab-bar__slot")).toHaveCount(4);
  await expect(tabBar.locator(".sb-tab-bar__slot[data-item='workouts']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  const tabBarBox = await tabBar.boundingBox();
  if (tabBarBox === null) throw new Error("no workouts tab bar box");
  expect(Math.round(tabBarBox.y + tabBarBox.height)).toBe(844);
  expect(Math.round(tabBarBox.height)).toBe(56);
  // The hidden dialogs carry their own dialog primaries; the screen body
  // holds no primary until a row's detail is open.
  await expect(screen.locator(".sb-screen-choose-workout__body sb-button-primary")).toHaveCount(0);

  // A tap on the profile strip (the lower half of the card) opens the detail.
  const row = screen.locator(
    ".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10']"
  );
  await row.locator(".sb-screen-choose-workout__thumb").click();
  const detail = screen.locator(".sb-screen-choose-workout__detail");
  await expect(detail).toBeVisible();
  // One graph in the open row: the thumbnail is detached and the detail's
  // full profile is the row's only <sb-workout-profile>.
  await expect(row.locator("sb-workout-profile")).toHaveCount(1);
  await expect(row.locator("sb-workout-profile")).toHaveAttribute("data-mode", "full");

  // Choose is the detail block's last child (after the estimate block), on
  // the 16 px content inset of the card and on the 44 px target floor.
  const primary = detail.locator("sb-button-primary");
  await expect(primary).toHaveText("Choose");
  await expect(primary).not.toHaveAttribute("aria-disabled", "true");
  const last = await detail.evaluate((node) => {
    const content = node.querySelector(".sb-screen-choose-workout__detail-content");
    return content?.lastElementChild?.tagName.toLowerCase() ?? "";
  });
  expect(last).toBe("sb-button-primary");
  const box = await primary.boundingBox();
  if (box === null) throw new Error("no detail Choose box");
  expect(Math.round(box.x)).toBe(32);
  expect(Math.round(box.width)).toBe(390 - 64);
  expect(Math.round(box.height)).toBeGreaterThanOrEqual(44);

  // Issue #656: the estimate card carries no `Estimate · no ride yet` caption
  // and is smaller — the two cells alone in an 8 px padded card on the same
  // 16 px content column as Choose (the 12 px padding + 14 px caption + 8 px
  // gap made it 96 px tall before).
  const estimate = detail.locator(".sb-screen-choose-workout__estimate");
  await expect(estimate).toBeVisible();
  await expect(estimate.locator("sb-section-label")).toHaveCount(0);
  await expect(estimate).not.toContainText("no ride yet");
  await expect(estimate.locator(".sb-screen-choose-workout__estimate-cell")).toHaveCount(2);
  const estimateBox = await estimate.boundingBox();
  if (estimateBox === null) throw new Error("no estimate box");
  expect(Math.round(estimateBox.x)).toBe(32);
  expect(Math.round(estimateBox.width)).toBe(390 - 64);
  expect(Math.round(estimateBox.height)).toBeLessThanOrEqual(72);

  // A second tap on the card closes it and the thumbnail comes back.
  await row.locator("sb-list-tile").click();
  await expect(detail).toBeHidden();
  await expect(row.locator("sb-workout-profile")).toHaveCount(1);
  await expect(row.locator("sb-workout-profile")).toHaveAttribute("data-mode", "thumbnail");

  // Open again and route from the card's primary.
  await row.locator("sb-list-tile").click();
  await expect(detail).toBeVisible();
  await detail.locator("sb-button-primary").click();
  await expect(page.locator("sb-screen-pre-ride-check")).toBeVisible();
});

// ---- ISSUE-271: Ready to ride footer ---------------------------------------

test("the Ready-to-ride footer: GO sits in the footer bar, not in the body (ISSUE-271)", async ({
  page
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=preRide&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-pre-ride-check")).toBeVisible();

  const footer = page.locator("sb-laptop-shell .sb-laptop-shell__footer");
  const primary = footer.locator(":scope > sb-button-primary");
  await expect(footer).toBeVisible();
  await expect(primary).toHaveText("GO");
  // The body carries no GO: no wide-actions row and no primary in the screen.
  await expect(page.locator(".sb-screen-pre-ride-check__wide-actions")).toHaveCount(0);
  await expect(page.locator("sb-screen-pre-ride-check sb-button-primary")).toHaveCount(0);
  const box = await primary.boundingBox();
  if (box === null) throw new Error("no footer GO box");
  expect(Math.round(box.width)).toBe(200);
  expect(Math.round(box.height)).toBe(44);
  expect(Math.round(box.x + box.width)).toBe(1440 - 24);
  expect(Math.round(box.y + box.height)).toBe(900 - 12);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("ready-to-ride footer at 1440", violations)).toEqual([]);

  // One tap on the footer primary still starts the ride.
  await primary.click();
  await expect(page.locator("sb-screen-workout")).toBeVisible();
});

test("compact 390: Ready to ride keeps its footer bar with GO and starts the ride (ISSUE-271)", async ({
  page
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=preRide&fixture=default");
  const screen = page.locator("sb-screen-pre-ride-check");
  await expect(screen).toBeVisible();

  const bar = screen.locator(".sb-screen-pre-ride-check__footer");
  await expect(bar).toBeVisible();
  // ISSUE-438: the compact footer bar is the shared pinned bar.
  expect(
    await bar.evaluate((element): string => getComputedStyle(element).position)
  ).toBe("sticky");
  const barBox = await bar.boundingBox();
  if (barBox === null) throw new Error("no compact footer bar box");
  expect(Math.round(barBox.y + barBox.height)).toBe(844);
  const primary = bar.locator(":scope > sb-button-primary");
  await expect(primary).toHaveText("GO");
  const box = await primary.boundingBox();
  if (box === null) throw new Error("no compact GO box");
  expect(Math.round(box.x)).toBe(16);
  expect(Math.round(box.width)).toBe(390 - 32);
  expect(Math.round(box.height)).toBeGreaterThanOrEqual(44);
  // Exactly one GO in the compact screen (the wide footer bar is not there).
  await expect(screen.locator("sb-button-primary")).toHaveCount(1);

  await primary.click();
  await expect(page.locator("sb-screen-workout")).toBeVisible();
});

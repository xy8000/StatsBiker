// Wide footer finding (v0.1.11, ISSUE-258): the wide footer bar (Devices /
// Add device) is the same bar as the L03 Ride bottom bar — one shared
// `.sb-wide-action-bar` box rule (background, border-top, padding, gap, 44 px
// child height) and the footer sits on the window bottom edge at the full
// main-column width with its primary at the right end (32 px inset, 200 x 44).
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
  // at the right end with the bar's 32 px inset.
  expect(Math.round(footerBox.x)).toBe(Math.round(rail.x + rail.width));
  expect(Math.round(footerBox.width)).toBe(Math.round(1440 - rail.width));
  expect(Math.round(footerBox.y + footerBox.height)).toBe(900);
  expect(Math.round(footerBox.height)).toBe(69);
  expect(Math.round(primary.width)).toBe(200);
  expect(Math.round(primary.height)).toBe(44);
  expect(Math.round(primary.x + primary.width)).toBe(1440 - 32);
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
    expect(Math.round(primary.x + primary.width), `${width}: primary right`).toBe(width - 32);
    expect(Math.round(primary.y + primary.height), `${width}: primary bottom`).toBe(900 - 12);
    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`devices footer at ${width}`, violations)).toEqual([]);
  }
});

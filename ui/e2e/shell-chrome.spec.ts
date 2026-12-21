// Wide shell chrome finding (v0.1.11, ISSUE-262): the wide header bar is flush
// with the top and the edges of the main column (rect.y 0, rect.x = rail right
// edge, rect.right = the viewport right edge) while the content below keeps
// its 24 px inset and the page title keeps its inner 24 px; measured at 1440
// and 1280 over the wide shell routes (library, history, settings, devices).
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

const CHROME_ROUTES: readonly { route: string; screen: string }[] = [
  { route: "home", screen: "sb-screen-choose-workout" },
  { route: "history", screen: "sb-screen-history" },
  { route: "settings", screen: "sb-screen-settings" },
  { route: "devices", screen: "sb-screen-devices" }
];

for (const width of [1280, 1440] as const) {
  test(`the wide header bar is flush with the top and the edges while the content keeps its inset (${width} px, ISSUE-262)`, async ({
    page
  }) => {
    await page.setViewportSize({ width, height: 900 });
    for (const { route, screen } of CHROME_ROUTES) {
      await page.goto(`/?route=${route}&fixture=default`);
      await expect(page.locator(`sb-laptop-shell ${screen}`)).toBeVisible();

      const rail = await boxOf(page, "sb-laptop-shell sb-nav-rail");
      const header = await boxOf(page, "sb-laptop-shell .sb-screen-header");
      const measured = await page.evaluate(() => {
        const main = document.querySelector(".sb-laptop-shell__main") as HTMLElement;
        const headerEl = document.querySelector(".sb-screen-header") as HTMLElement;
        const content = document.querySelector(".sb-laptop-shell__content") as HTMLElement;
        const title = document.querySelector(".sb-screen-header h1") as HTMLElement;
        const screenHost = document.querySelector(".sb-app-shell__screen") as HTMLElement;
        return {
          mainPadding: getComputedStyle(main).paddingLeft,
          mainPaddingTop: getComputedStyle(main).paddingTop,
          contentPadding: getComputedStyle(content).paddingLeft,
          titleLeft: title.getBoundingClientRect().left,
          headerLeft: headerEl.getBoundingClientRect().left,
          contentLeft: content.getBoundingClientRect().left,
          screenLeft: screenHost.getBoundingClientRect().left,
          contentScrollWidth: content.scrollWidth,
          contentClientWidth: content.clientWidth
        };
      });

      // The header spans from the rail edge to the window edge at y 0.
      expect(Math.round(header.y), `${route}: header y`).toBe(0);
      expect(Math.round(header.x), `${route}: header x`).toBe(Math.round(rail.x + rail.width));
      expect(Math.round(header.x + header.width), `${route}: header right`).toBe(width);
      expect(Math.round(header.height), `${route}: header height`).toBe(64);
      // The main column carries no padding; the content slot owns the 24 px.
      expect(measured.mainPadding, `${route}: main padding-inline`).toBe("0px");
      expect(measured.mainPaddingTop, `${route}: main padding-block-start`).toBe("0px");
      expect(measured.contentPadding, `${route}: content padding-inline`).toBe("24px");
      // The page title keeps its inner 24 px; the screen content starts 24 px
      // inside the content column (the 1152 column at 1440: 264 … 1416).
      expect(Math.round(measured.titleLeft - measured.headerLeft), `${route}: title inset`).toBe(24);
      expect(Math.round(measured.contentLeft), `${route}: content x`).toBe(
        Math.round(rail.x + rail.width)
      );
      expect(Math.round(measured.screenLeft), `${route}: screen x`).toBe(
        Math.round(rail.x + rail.width) + 24
      );
      // No new horizontal scrollbar inside the content scrollport.
      expect(measured.contentScrollWidth, `${route}: content overflow`).toBeLessThanOrEqual(
        measured.contentClientWidth + 1
      );
      const violations = await collectLayoutViolations(page);
      expect(violations, formatViolations(`${route} chrome at ${width}`, violations)).toEqual([]);
    }
  });
}

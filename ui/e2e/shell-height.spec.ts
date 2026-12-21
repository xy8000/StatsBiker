// LaptopShell height contract (operator report 2026-12-20): a 40-character
// athlete name in Settings pushed the left NavRail (and its foot) below the
// window edge because the shell only carried a min-height and grew with its
// content. The shell is now exactly the window height, the rail and header
// stay put, and the content column scrolls inside itself.
//
// Measured over the BUILT ui/dist through the `?route=…&fixture=default`
// harness at 1440 x 900 and 1280 x 720 with the 40-character name set through
// the Athlete-name dialog:
//   - the document is exactly one window high (`scrollHeight == innerHeight`);
//   - the rail is the window height, its foot stays inside the window and its
//     five items are reachable without scrolling;
//   - the athlete line keeps its full text (wrap in the rail, never clipped);
//   - every wide route scrolls inside the content column (`overflow-block:
//     auto`), and the last screen block is reachable by scrolling it;
//   - the compact 390 px phone view still scrolls the document as before.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";

/** 40 characters — the Athlete-name bound (`ATHLETE_NAME_MAX_CHARS`). */
const LONG_NAME = "Maximilian Alexander Freiherr von Muster";

const WIDE_VIEWPORTS = [
  { width: 1440, height: 900 },
  { width: 1280, height: 720 }
] as const;

const WIDE_ROUTES: readonly { route: string; screen: string }[] = [
  { route: "home", screen: "sb-screen-choose-workout" },
  { route: "choose", screen: "sb-screen-choose-workout" },
  { route: "history", screen: "sb-screen-history" },
  { route: "settings", screen: "sb-screen-settings" },
  { route: "rideStart", screen: "sb-screen-ride-start" },
  { route: "preRide", screen: "sb-screen-pre-ride-check" },
  { route: "summary", screen: "sb-screen-summary" }
];

interface ShellMeasure {
  innerHeight: number;
  docScrollHeight: number;
  docScrollWidth: number;
  railTop: number;
  railBottom: number;
  railHeight: number;
  railScrollTop: number;
  railScrollHeight: number;
  railClientHeight: number;
  itemTops: number[];
  itemBottoms: number[];
  footTop: number | null;
  footBottom: number | null;
  athleteTop: number | null;
  athleteBottom: number | null;
  athleteHeight: number | null;
  athleteScrollHeight: number | null;
  athleteClientHeight: number | null;
  athleteText: string | null;
  athleteRight: number | null;
  railRight: number;
  contentTop: number | null;
  contentBottom: number | null;
  contentScrollHeight: number | null;
  contentClientHeight: number | null;
  contentClientWidth: number | null;
  reachLastBottom: number | null;
  collapsed: boolean;
  footerTop: number | null;
}

async function measure(page: Page): Promise<ShellMeasure> {
  return page.evaluate((): ShellMeasure => {
    const rectOf = (selector: string): DOMRect | null => {
      const element = document.querySelector(selector);
      return element === null ? null : element.getBoundingClientRect();
    };
    const rail = document.querySelector("sb-nav-rail") as HTMLElement;
    const railBox = rail.getBoundingClientRect();
    const footBox = rectOf(".sb-nav-rail__foot");
    const athlete = document.querySelector(".sb-nav-rail__athlete") as HTMLElement | null;
    const athleteBox = athlete === null ? null : athlete.getBoundingClientRect();
    const content = document.querySelector(".sb-laptop-shell__content") as HTMLElement | null;
    const contentBox = content === null ? null : content.getBoundingClientRect();
    // ISSUE-270/271: a route with a shell footer bar (Workouts Choose, Ready
    // to ride GO, Devices) ends its content column at the bar's top edge.
    const footer = document.querySelector("sb-laptop-shell .sb-laptop-shell__footer") as
      | HTMLElement
      | null;
    const footerVisible = footer !== null && !footer.hidden && footer.getBoundingClientRect().height > 0;
    const footerTop = footerVisible ? footer.getBoundingClientRect().top : null;
    const buttons = [...document.querySelectorAll(".sb-nav-rail__button")].map((button) =>
      button.getBoundingClientRect()
    );

    let reachLastBottom: number | null = null;
    if (content !== null && contentBox !== null) {
      const before = content.scrollTop;
      content.scrollTop = content.scrollHeight;
      const host = document.querySelector(".sb-app-shell__screen");
      const last = host === null ? null : host.lastElementChild;
      if (last !== null) reachLastBottom = last.getBoundingClientRect().bottom;
      content.scrollTop = before;
    }

    return {
      innerHeight: window.innerHeight,
      docScrollHeight: document.scrollingElement?.scrollHeight ?? 0,
      docScrollWidth: document.scrollingElement?.scrollWidth ?? 0,
      railTop: railBox.top,
      railBottom: railBox.bottom,
      railHeight: railBox.height,
      railScrollTop: rail.scrollTop,
      railScrollHeight: rail.scrollHeight,
      railClientHeight: rail.clientHeight,
      itemTops: buttons.map((box) => box.top),
      itemBottoms: buttons.map((box) => box.bottom),
      footTop: footBox === null ? null : footBox.top,
      footBottom: footBox === null ? null : footBox.bottom,
      athleteTop: athleteBox === null ? null : athleteBox.top,
      athleteBottom: athleteBox === null ? null : athleteBox.bottom,
      athleteHeight: athleteBox === null ? null : athleteBox.height,
      athleteScrollHeight: athlete === null ? null : athlete.scrollHeight,
      athleteClientHeight: athlete === null ? null : athlete.clientHeight,
      athleteText: athlete === null ? null : athlete.textContent,
      athleteRight: athleteBox === null ? null : athleteBox.right,
      railRight: railBox.right,
      contentTop: contentBox === null ? null : contentBox.top,
      contentBottom: contentBox === null ? null : contentBox.bottom,
      contentScrollHeight: content === null ? null : content.scrollHeight,
      contentClientHeight: content === null ? null : content.clientHeight,
      contentClientWidth: content === null ? null : content.clientWidth,
      reachLastBottom,
      collapsed: rail.classList.contains("sb-nav-rail-collapsed"),
      footerTop
    };
  });
}

async function openSettings(page: Page, width: number, height: number): Promise<void> {
  await page.setViewportSize({ width, height });
  await page.goto("/?route=settings&fixture=default");
  await expect(page.locator(".sb-screen-settings__ftp")).toBeVisible();
}

async function setAthleteName(page: Page, name: string): Promise<void> {
  await page.locator(".sb-screen-settings__athlete-name sb-button-secondary").click();
  const form = page.locator(
    "sb-dialog-shell.sb-screen-settings__athlete-name-shell sb-dialog-form"
  );
  await expect(form).toBeVisible();
  await form.locator("input").fill(name);
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
}

for (const { width, height } of WIDE_VIEWPORTS) {
  test(`the wide shell is exactly the window high with a 40-character athlete name (${width} x ${height})`, async ({
    page
  }) => {
    await openSettings(page, width, height);
    await setAthleteName(page, LONG_NAME);

    const measured = await measure(page);

    // The document never grows past the window: the shell is 100dvh.
    expect(measured.docScrollHeight).toBe(height);
    expect(measured.docScrollWidth).toBe(width);
    expect(measured.railTop).toBe(0);
    expect(measured.railHeight).toBe(height);
    expect(measured.railBottom).toBe(height);
    // The rail itself does not scroll at this size and its five items are all
    // inside the window without scrolling.
    expect(measured.railScrollTop).toBe(0);
    expect(measured.railScrollHeight).toBe(measured.railClientHeight);
    expect(measured.itemTops).toHaveLength(5);
    for (const top of measured.itemTops) expect(top).toBeGreaterThanOrEqual(0);
    for (const bottom of measured.itemBottoms) expect(bottom).toBeLessThanOrEqual(height);

    // The content column is the scroll area: Settings is taller than the
    // window and scrolls inside the column, and its last block is reachable.
    expect(measured.contentTop).not.toBeNull();
    expect(measured.contentBottom).toBe(height);
    if (
      measured.contentScrollHeight === null ||
      measured.contentClientHeight === null ||
      measured.contentBottom === null
    ) {
      throw new Error("no LaptopShell content box");
    }
    expect(measured.contentScrollHeight).toBeGreaterThan(measured.contentClientHeight);
    expect(measured.reachLastBottom).not.toBeNull();
    expect(measured.reachLastBottom ?? Number.POSITIVE_INFINITY).toBeLessThanOrEqual(
      measured.contentBottom + 1
    );

    if (width >= 1440) {
      // Expanded rail: the foot sits at the window's bottom edge and the name
      // wraps over two lines inside the 240 px rail without being clipped.
      expect(measured.collapsed).toBe(false);
      expect(measured.footBottom).not.toBeNull();
      expect(measured.footBottom ?? Number.POSITIVE_INFINITY).toBeLessThanOrEqual(height);
      expect(measured.footTop ?? Number.NEGATIVE_INFINITY).toBeGreaterThan(0);
      expect(measured.athleteText).toBe(LONG_NAME);
      expect(measured.athleteTop).not.toBeNull();
      expect(measured.athleteBottom ?? Number.POSITIVE_INFINITY).toBeLessThanOrEqual(height);
      expect(measured.athleteHeight ?? 0).toBeGreaterThan(20);
      expect(measured.athleteScrollHeight ?? 0).toBeLessThanOrEqual(
        (measured.athleteClientHeight ?? 0) + 1
      );
      expect(measured.athleteRight ?? Number.POSITIVE_INFINITY).toBeLessThanOrEqual(
        measured.railRight
      );
    } else {
      // Collapsed icon rail between 1200 and 1439: the name line is not drawn
      // (NavRail contract) and the shell stays window high all the same.
      expect(measured.collapsed).toBe(true);
      expect(measured.athleteText).toBeNull();
    }
  });
}

test("every wide route scrolls inside the content column, not the document", async ({ page }) => {
  const height = 900;
  await page.setViewportSize({ width: 1440, height });
  for (const { route, screen } of WIDE_ROUTES) {
    await page.goto(`/?route=${route}&fixture=default`);
    await expect(page.locator("sb-laptop-shell sb-nav-rail")).toBeVisible();
    await expect(page.locator(`sb-laptop-shell ${screen}`)).toBeVisible();

    const measured = await measure(page);
    expect(measured.docScrollHeight, `${route}: document height`).toBe(height);
    expect(measured.railHeight, `${route}: rail height`).toBe(height);
    expect(measured.railBottom, `${route}: rail bottom`).toBe(height);
    expect(measured.railScrollHeight, `${route}: rail must not scroll`).toBe(
      measured.railClientHeight
    );
    expect(measured.footBottom ?? 0, `${route}: foot stays in the window`).toBeLessThanOrEqual(
      height
    );
    for (const bottom of measured.itemBottoms) {
      expect(bottom, `${route}: rail item reachable`).toBeLessThanOrEqual(height);
    }
    // The content column reaches the window bottom, or stops one main-column
    // gap (16 px, --space-4) above the footer bar when the route draws one
    // (ISSUE-270/271).
    expect(measured.contentBottom, `${route}: content column height`).toBe(
      measured.footerTop === null ? height : Math.round(measured.footerTop) - 16
    );
    if (measured.contentScrollHeight === null || measured.contentClientHeight === null) {
      throw new Error(`${route}: no content box`);
    }
    // Never shorter than the column (short screens fill it), scrollable when tall.
    expect(measured.contentScrollHeight, `${route}: content fits`).toBeGreaterThanOrEqual(
      measured.contentClientHeight
    );
    expect(measured.reachLastBottom ?? Number.POSITIVE_INFINITY, `${route}: last block reachable`)
      .toBeLessThanOrEqual(height + 1);
  }
});

test("the compact phone Settings keeps its document scroll", async ({ page }) => {
  await openSettings(page, 390, 844);
  await setAthleteName(page, LONG_NAME);

  expect(await page.locator("sb-laptop-shell").count()).toBe(0);
  expect(await page.locator("sb-nav-rail").count()).toBe(0);
  const measured = await page.evaluate(() => ({
    innerHeight: window.innerHeight,
    innerWidth: window.innerWidth,
    docScrollHeight: document.scrollingElement?.scrollHeight ?? 0,
    docScrollWidth: document.scrollingElement?.scrollWidth ?? 0
  }));
  // The phone composition is unchanged: the page itself is taller than the
  // window and scrolls the document (no laptop shell content column).
  expect(measured.docScrollHeight).toBeGreaterThan(measured.innerHeight);
  expect(measured.docScrollWidth).toBeLessThanOrEqual(measured.innerWidth);
});

// PW-01 — the smoke spec over the `?route=…&fixture=…` harness of UI-06.
//
// Four things are proven here, all against the BUILT ui/dist served by
// `vite preview` with no Tauri bridge in reach:
//   - the app boots on the fixture transport with no console error and no
//     uncaught page error;
//   - the `home` route renders its screen and header;
//   - one `sb-action` (the placeholder ButtonPrimary) moves home -> choose;
//   - the five routes load at the six NFR-63 widths through the shared layout
//     helper (ui/e2e/layout.ts): no horizontal overflow, no clipped text, no
//     interactive control under 44 px.
//
// Screen cards (UI-07 … UI-21) add their own route assertions next to these;
// this file is the harness's own smoke, not a substitute for them.

import { expect, test, type Page } from "@playwright/test";
import { assertRouteAtSixWidths } from "./layout";

interface RouteCase {
  route: string;
  screen: string;
  /** The screen at ≥ 1200 px when the wide block changes the module (UI-18:
   * home is L01 Workouts, the choose screen's wide block — the laptop has no
   * Home, Q15 = a). Undefined keeps `screen` at every width. */
  wideScreen?: string;
  /** The header selector that names the screen (UI-07/09/10/15 use the phone
   * header; UI-12's 04 Workout carries the current block's name as the h1 of
   * its ride header, LIVE-01/LIVE-04). */
  header: string;
  title: string;
}

const ROUTES: readonly RouteCase[] = [
  {
    route: "home",
    screen: "sb-screen-home",
    wideScreen: "sb-screen-choose-workout",
    header: "sb-screen-header-phone h1",
    title: "Home"
  },
  {
    route: "choose",
    screen: "sb-screen-choose-workout",
    header: "sb-screen-header-phone h1",
    title: "Choose workout"
  },
  {
    route: "preRide",
    screen: "sb-screen-pre-ride-check",
    header: "sb-screen-header-phone h1",
    title: "Ready to ride"
  },
  {
    route: "workout",
    screen: "sb-screen-workout",
    header: "sb-ride-header h1",
    title: "10 min at 90 %"
  },
  { route: "summary", screen: "sb-screen-summary", header: "sb-screen-header-phone h1", title: "Ride complete" },
  // The v0.2 routes exist from UI-24 as placeholders; UI-25/UI-27/UI-30 fill
  // their blocks (the six-width gate runs on both compositions for each). The
  // ride details opened from History live on the summary route (v0.1.3).
  {
    route: "history",
    screen: "sb-screen-history",
    header: "sb-screen-header-phone h1",
    title: "History"
  },
  {
    route: "settings",
    screen: "sb-screen-settings",
    header: "sb-screen-header-phone h1",
    title: "Settings"
  },
  {
    route: "rideStart",
    screen: "sb-screen-ride-start",
    header: "sb-screen-header-phone h1",
    title: "Ride"
  },
  {
    route: "freeRideStart",
    screen: "sb-screen-free-ride-start",
    header: "sb-screen-header-phone h1",
    title: "Free ride"
  },
  // The v0.3 pairing routes (UI-32 route scaffolding; UI-33/UI-34 fill the
  // surfaces): both load at the six widths — inside the LaptopShell at
  // ≥ 1200 px, as the compact phone screens below it — and the title is read
  // at 390 px from the compact ScreenHeaderPhone.
  {
    route: "pair",
    screen: "sb-screen-pair",
    header: "sb-screen-header-phone h1",
    title: "Add device"
  },
  // ISSUE-234: `devices` is the wide L08 screen; below 1200 px the shell
  // mounts the compact Pair surface for that route (the placeholder is gone).
  {
    route: "devices",
    screen: "sb-screen-pair",
    wideScreen: "sb-screen-devices",
    header: "sb-screen-header-phone h1",
    title: "Add device"
  },
  // The sync route placeholder (UI-36, v0.4 implementation plan order 19; the
  // DSN-07 surface itself lands with UI-37 … UI-41): loads at the six widths —
  // inside the LaptopShell at ≥ 1200 px, as the compact phone screen below it
  // — and the title is read at 390 px from the compact ScreenHeaderPhone.
  {
    route: "sync",
    screen: "sb-screen-sync",
    header: "sb-screen-header-phone h1",
    title: "Sync"
  },
  // The sync audit log view (UI-39, v0.4 implementation plan order 22): loads
  // at the six widths — inside the LaptopShell at ≥ 1200 px, as the compact
  // phone screen below it — and the title is read at 390 px from the compact
  // ScreenHeaderPhone.
  {
    route: "audit",
    screen: "sb-screen-audit-log",
    header: "sb-screen-header-phone h1",
    title: "Audit log"
  },
  // The diagnostics screen (UI-45, v0.4 implementation plan order 39; DSN-09):
  // loads at the six widths — inside the LaptopShell at ≥ 1200 px, as the
  // compact phone screen below it — and the title is read at 390 px from the
  // compact ScreenHeaderPhone.
  {
    route: "diagnostics",
    screen: "sb-screen-diagnostics",
    header: "sb-screen-header-phone h1",
    title: "Diagnostics"
  },
  // The Error reports screen (PLT-25, DSN-09 Error reports section, approved
  // 2026-12-26): loads at the six widths — inside the LaptopShell at ≥ 1200 px
  // — with the default fixture's two reports.
  {
    route: "errorReports",
    screen: "sb-screen-error-reports",
    header: "sb-screen-header-phone h1",
    title: "Error reports"
  },
  // The setup screen (UI-47, v0.4 implementation plan order 43; PLT-21, §8.11):
  // loads at the six widths — inside the LaptopShell at ≥ 1200 px, as the
  // compact phone screen below it — and the title is read at 390 px from the
  // compact ScreenHeaderPhone. The default fixture is the Linux laptop (Q47 =
  // a): no permission rows, the athlete block and Continue.
  {
    route: "setup",
    screen: "sb-screen-setup",
    header: "sb-screen-header-phone h1",
    title: "Set up StatsBiker"
  },
  // The cluster screen (Cluster-Sync-MVP UI card; DSN-10, DSN-13): loads at
  // the six widths — inside the LaptopShell at ≥ 1200 px, as the compact
  // phone screen below it — and the title is read at 390 px from the compact
  // ScreenHeaderPhone.
  {
    route: "cluster",
    screen: "sb-screen-cluster",
    header: "sb-screen-header-phone h1",
    title: "Cluster"
  }
];

/** Collect every console error and uncaught page error from now on. */
function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(`console.error: ${message.text()}`);
  });
  page.on("pageerror", (error) => {
    errors.push(`pageerror: ${error.message}`);
  });
  return errors;
}

test("the fixture harness boots on home with no console error", async ({ page }) => {
  const errors = watchErrors(page);

  // The compact/medium harness (NFR-63): at ≥ 1200 px home renders L01
  // Workouts in the LaptopShell (UI-18); the phone/tablet composition is
  // asserted here and the wide composition in e2e/wide.spec.ts.
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=home&fixture=default");

  await expect(page.locator("sb-app-shell")).toBeVisible();
  const screen = page.locator("sb-screen-home");
  await expect(screen).toBeVisible();
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Home");
  await expect(page.getByRole("button", { name: "Start workout" })).toBeVisible();
  // The shell's error state is the surface this asserts is down; the real
  // screens carry their own hidden EmptyState slots (UI-07 onward).
  await expect(page.locator("sb-app-shell .sb-app-shell__error")).toBeHidden();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect(page.locator("html")).toHaveAttribute("data-density", "workout");

  expect(errors).toEqual([]);
});

test("one sb-action moves from home to choose", async ({ page }) => {
  const errors = watchErrors(page);

  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-screen-home")).toBeVisible();

  await page.getByRole("button", { name: "Start workout" }).click();

  const choose = page.locator("sb-screen-choose-workout");
  await expect(choose).toBeVisible();
  await expect(choose.locator("sb-screen-header-phone h1")).toHaveText("Choose workout");
  await expect(page.locator("sb-screen-home")).toHaveCount(0);

  expect(errors).toEqual([]);
});

for (const routeCase of ROUTES) {
  test(`route ${routeCase.route} loads at the six NFR-63 widths`, async ({ page }) => {
    const errors = watchErrors(page);

    const selector = routeCase.wideScreen
      ? `sb-app-shell .sb-app-shell__screen > ${routeCase.screen}, ` +
        `sb-app-shell .sb-app-shell__screen > ${routeCase.wideScreen}`
      : `sb-app-shell .sb-app-shell__screen > ${routeCase.screen}`;
    await assertRouteAtSixWidths(page, routeCase.route, {
      readySelector: selector
    });

    // The ready selector proves the route; re-open it once to read the title.
    await page.setViewportSize({ width: 390, height: 900 });
    await page.goto(`/?route=${encodeURIComponent(routeCase.route)}&fixture=default`);
    const screen = page.locator(routeCase.screen);
    await expect(screen).toBeVisible();
    await expect(screen.locator(routeCase.header)).toHaveText(routeCase.title);

    expect(errors).toEqual([]);
  });
}

// Laptop-shell (Cluster) behaviour path in the browser harness — the full
// route, not the lines (operator card 2026-12-27; style-guide §19, WKT-26,
// ISSUE-234, ISSUE-267).
//
// Runs over the BUILT ui/dist at 1440 x 900 through `?route=freeRideStart&
// fixture=free`:
//   1. the free-ride start step sits inside the LaptopShell with the Ride
//      rail item active; `Start` + the 5 s countdown launches the SIM ride on
//      the full-bleed L03 screen (no rail on the ride by design — navigation
//      is locked mid-ride);
//   2. the in-ride switch SIM → ERG answers the ERG snapshot (the target
//      read-out appears);
//   3. Settings opens: the LaptopShell returns with the wide header `Settings`,
//      the Settings rail item active, no footer primary and the LIVE
//      `devices_state()` rows in the rail foot (never the master's samples);
//   4. over the rail to Devices (L08): header `Devices`, Devices active, the
//      one footer primary `Add device`, the devices table on screen;
//   5. over the rail back to Ride: the SAME running ride is on screen again —
//      still ERG, no second start, LaptopShell and rail step aside again.
//
// L03 has no rail (style-guide §19: the rail disappears on the ride), so the
// step from the ride to Settings sets the app shell's public `route` attribute
// — the same value the URL harness boots — instead of clicking a rail item
// that is deliberately not drawn there. Every step after it is a real rail
// click.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const WIDE = { width: 1440, height: 900 } as const;

const LIVE_RAIL_ROWS = [
  "Trainer · Wahoo Kickr · Ready",
  "Power · Assioma Duo · Ready",
  "Heart rate · HRM-Pro Plus:123456 · Ready"
];

function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  return errors;
}

test("laptop: free ride SIM → ERG → Settings → rail Devices → rail Ride keeps the running ride", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.clock.install();
  await page.setViewportSize(WIDE);
  await page.goto("/?route=freeRideStart&fixture=free");

  const shell = page.locator("sb-laptop-shell");
  await expect(shell.locator("sb-screen-free-ride-start")).toBeVisible();
  await expect(shell.locator("sb-screen-header h1")).toHaveText("Free ride");
  await expect(shell.locator(".sb-nav-rail__button[data-item='ride']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  await expect(shell.locator(".sb-laptop-shell__footer")).toBeHidden();
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);

  // Start → the 5 s countdown → the ride route, SIM, full-bleed.
  await shell.locator("sb-screen-free-ride-start sb-button-primary").click();
  await page.clock.runFor(5000);
  await expect(page.locator("sb-screen-workout")).toBeVisible();
  await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-ride", "free");
  await expect(page.locator("sb-laptop-shell")).toHaveCount(0);
  await expect(page.locator("sb-nav-rail")).toHaveCount(0);
  const modeSwitch = page.locator("sb-screen-workout sb-segmented-control");
  await expect(modeSwitch).toHaveAttribute("data-mode", "sim");

  // SIM → ERG on the ride: the ERG snapshot carries the target read-out.
  await modeSwitch.locator("[data-option='erg']").click();
  await expect(modeSwitch).toHaveAttribute("data-mode", "erg");
  await expect(page.locator("sb-screen-workout .sb-screen-workout__wide-stats sb-stat-target")).toBeVisible();
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();

  // Open Settings (the shell route the ride route is swapped for; the rail is
  // not drawn on L03 by design).
  await page.locator("sb-app-shell").evaluate((element) => element.setAttribute("route", "settings"));
  await expect(page.locator("sb-laptop-shell sb-screen-settings")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Settings");
  const rail = page.locator("sb-laptop-shell sb-nav-rail");
  await expect(rail.locator(".sb-nav-rail__button[data-item='settings']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  await expect(page.locator("sb-laptop-shell .sb-laptop-shell__footer")).toBeHidden();
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);
  // The rail foot shows the live devices_state() rows, never the samples.
  await expect(rail.locator(".sb-nav-rail__device-label")).toHaveText(LIVE_RAIL_ROWS);
  await expect(rail).not.toContainText("Trainer · Kickr");
  await expect(rail.locator(".sb-nav-rail__device")).toHaveCount(3);

  // Settings → Devices over the rail.
  await rail.locator(".sb-nav-rail__button[data-item='devices']").click();
  const devices = page.locator("sb-laptop-shell sb-screen-devices");
  await expect(devices).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Devices");
  await expect(rail.locator(".sb-nav-rail__button[data-item='devices']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  const footerPrimary = page.locator(
    "sb-laptop-shell .sb-laptop-shell__footer > sb-button-primary"
  );
  await expect(footerPrimary).toBeVisible();
  await expect(footerPrimary).toHaveText("Add device");
  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("devices via rail at 1440", violations)).toEqual([]);

  // Devices → Ride over the rail: the same running ride, still ERG.
  await rail.locator(".sb-nav-rail__button[data-item='ride']").click();
  await expect(page.locator("sb-screen-workout")).toBeVisible();
  await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-ride", "free");
  await expect(page.locator("sb-laptop-shell")).toHaveCount(0);
  await expect(page.locator("sb-screen-devices")).toHaveCount(0);
  const backSwitch = page.locator("sb-screen-workout sb-segmented-control");
  await expect(backSwitch).toHaveAttribute("data-mode", "erg");
  await expect(
    page.locator("sb-screen-workout .sb-screen-workout__wide-stats sb-stat-target")
  ).toBeVisible();
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();

  expect(errors).toEqual([]);
});

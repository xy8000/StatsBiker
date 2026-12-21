// UI-33 — the Pair device surface in the browser harness (BLE plan order 11):
//   - the six-width NFR-63 gate over the compact states and the wide
//     Add-device composition, each state reachable through its `pair-*`
//     fixture set (`pair-empty` nothing found, `pair-failed` rejected scan,
//     `pair-no-ble` capabilities-only, `pair-scanning` scanning with Stop scan,
//     `default` the mixed nearby list);
//   - the flows the fixture transport can drive: the capability rows, the
//     mixed list with its four kind words and the paired strap, the trainer
//     confirm sheet (Cancel closes without pairing, confirm shows the
//     connected device), the direct sensor pair, Scan again after nothing
//     found / a failed scan, Stop scan and the wide confirm sheet.
//
// Runs over the BUILT ui/dist through the `?route=pair&fixture=…` harness.

import { expect, test, type Page } from "@playwright/test";
import { assertLayout, assertRouteAtSixWidths } from "./layout";

const PHONE = { width: 390, height: 844 } as const;
const WIDE = { width: 1440, height: 900 } as const;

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

test("the pair default state passes the six-width gate in both compositions (UI-33)", async ({
  page
}) => {
  await assertRouteAtSixWidths(page, "pair", {
    fixture: "default",
    readySelector: "sb-screen-pair .sb-screen-pair__device"
  });
});

test("the pair nothing-found state passes the six-width gate (UI-33)", async ({ page }) => {
  await assertRouteAtSixWidths(page, "pair", {
    fixture: "pair-empty",
    readySelector: "sb-screen-pair .sb-screen-pair__empty:not([hidden])"
  });
});

test("the pair failed state passes the six-width gate (UI-33)", async ({ page }) => {
  await assertRouteAtSixWidths(page, "pair", {
    fixture: "pair-failed",
    readySelector: "sb-screen-pair .sb-screen-pair__failed:not([hidden])"
  });
});

test("the pair capabilities-only state passes the six-width gate (UI-33)", async ({ page }) => {
  await assertRouteAtSixWidths(page, "pair", {
    fixture: "pair-no-ble",
    readySelector: "sb-screen-pair .sb-screen-pair__empty:not([hidden])"
  });
});

test("the pair scanning state passes the six-width gate (UI-33)", async ({ page }) => {
  await assertRouteAtSixWidths(page, "pair", {
    fixture: "pair-scanning",
    readySelector: "sb-screen-pair .sb-screen-pair__progress:not([hidden])"
  });
});

test("the nearby list shows the capability rows, the four kinds and the trainer confirm sheet", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=default");
  const screen = page.locator("sb-screen-pair");
  await expect(screen.locator(".sb-screen-pair__device")).toHaveCount(4);

  // The capability state rows from capabilities() at mount (PLT-12).
  await expect(screen.locator('[data-capability="ble"]')).toContainText("BLE");
  await expect(screen.locator('[data-capability="ble"]')).toContainText("Available");
  await expect(screen.locator('[data-capability="ant"]')).toContainText("ANT+");
  await expect(screen.locator('[data-capability="ant"]')).toContainText(
    "Not available on this device"
  );

  // The mixed list: trainer, heart rate, power and speed-and-cadence kinds.
  const kinds = await screen.locator(".sb-list-tile__meta").allTextContents();
  expect(kinds).toEqual(["Trainer", "Heart rate", "Power", "Speed and cadence"]);
  await expect(screen.locator(".sb-screen-pair__note")).toHaveText(
    "Only one trainer can control at a time."
  );

  // The already-paired strap reads Paired and is not a button.
  const strap = screen.locator(
    '.sb-screen-pair__device[data-device-id="ble:11:22:33:44:55:66"]'
  );
  await expect(strap).toHaveAttribute("data-paired", "true");
  await expect(strap.locator(".sb-list-tile__status")).toHaveText("Paired");
  expect(await strap.locator("sb-list-tile").getAttribute("role")).toBeNull();

  // No discovered tile shows the tile's green status dot (ISSUE-235): the
  // state word (`Pair` / `Paired`) carries it.
  expect(
    await screen
      .locator(".sb-screen-pair__device .sb-list-tile__dot")
      .first()
      .evaluate((element) => getComputedStyle(element).display)
  ).toBe("none");

  // A trainer tile opens the `Pair as control` confirm sheet; Cancel closes
  // it without pairing.
  const trainer = screen.locator(
    '.sb-screen-pair__device[data-device-id="ble:aa:bb:cc:dd:ee:ff"] sb-list-tile'
  );
  await trainer.click();
  const sheet = screen.locator("sb-dialog-shell");
  await expect(sheet).toBeVisible();
  await expect(sheet.locator(".sb-dialog-form__title")).toHaveText("Pair as control");
  await expect(sheet.locator(".sb-dialog-form__body")).toHaveText("Wahoo Kickr · role Control");
  await sheet.locator("sb-dialog-form sb-button-secondary").click();
  await expect(sheet).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__connected")).toBeHidden();

  // Confirm pairs and shows the connected device from the pair answer.
  await trainer.click();
  await sheet.locator("sb-dialog-form sb-button-primary").click();
  await expect(sheet).toHaveCount(0);
  const connected = screen.locator(".sb-screen-pair__connected");
  await expect(connected).toBeVisible();
  await expect(connected.locator(".sb-device-row__name")).toHaveText("Wahoo Kickr");
  await expect(connected.locator(".sb-device-row__meta")).toHaveText("Trainer");
  await expect(connected.locator(".sb-device-row__state")).toHaveText("Ready");
  await assertLayout(page, "pair connected at 390 px");

  expect(errors).toEqual([]);
});

test("a sensor tile pairs directly without the confirm sheet", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=default");
  const screen = page.locator("sb-screen-pair");
  const power = screen.locator(
    '.sb-screen-pair__device[data-device-id="ble:22:33:44:55:66:77"]'
  );
  await expect(power).toHaveAttribute("data-paired", "false");
  await power.locator("sb-list-tile").click();
  // No sheet opens; the tile is marked Paired by the pair answer.
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(power).toHaveAttribute("data-paired", "true");
  await expect(power.locator(".sb-list-tile__status")).toHaveText("Paired");
  expect(errors).toEqual([]);
});

test("the nothing-found state carries the note and Scan again re-runs the scan", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=pair-empty");
  const screen = page.locator("sb-screen-pair");
  const empty = screen.locator(".sb-screen-pair__empty");
  await expect(empty).toBeVisible();
  await expect(empty.locator(".sb-empty-state__title")).toHaveText("No devices found");
  await expect(screen.locator(".sb-screen-pair__nearby")).toContainText(
    "Nearby · scan finished"
  );
  await expect(screen.locator(".sb-screen-pair__nearby")).not.toContainText("12 s");
  await expect(screen.locator(".sb-screen-pair__note")).toHaveText(
    "A found device disappears after 60 s unless its role is set."
  );
  const primary = screen.locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary");
  await expect(primary).toHaveText("Scan again");
  await expect(primary).toBeEnabled();
  // The static fixture answers empty again; the screen returns to the
  // nothing-found state after the re-scan.
  await primary.click();
  await expect(empty).toBeVisible();
  expect(errors).toEqual([]);
});

test("a rejected scan shows the reason and Scan again stays usable", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=pair-failed");
  const screen = page.locator("sb-screen-pair");
  const failed = screen.locator(".sb-screen-pair__failed");
  await expect(failed).toBeVisible();
  await expect(failed.locator(".sb-empty-state__title")).toHaveText("Scan failed");
  await expect(failed.locator(".sb-empty-state__body")).toHaveText("Bluetooth scan failed");
  await expect(screen.locator("sb-list-tile")).toHaveCount(0);
  const primary = screen.locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary");
  await expect(primary).toHaveText("Scan again");
  await expect(primary).toBeEnabled();
  await primary.click();
  await expect(failed).toBeVisible();
  await expect(failed.locator(".sb-empty-state__body")).toHaveText("Bluetooth scan failed");
  expect(errors).toEqual([]);
});

test("ble: false disables the scan and names the reason", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=pair-no-ble");
  const screen = page.locator("sb-screen-pair");
  await expect(screen.locator('[data-capability="ble"]')).toContainText(
    "Not available on this device"
  );
  const empty = screen.locator(".sb-screen-pair__empty");
  await expect(empty).toBeVisible();
  await expect(empty.locator(".sb-empty-state__title")).toHaveText("Bluetooth not available");
  await expect(empty.locator(".sb-empty-state__body")).toContainText(
    "Bluetooth LE is not available on this device"
  );
  const primary = screen.locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary");
  await expect(primary).toHaveText("Scan again");
  expect(await primary.isDisabled()).toBe(true);
  expect(errors).toEqual([]);
});

test("the scanning state shows the animated progress line and Stop scan ends the scan", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=pair-scanning");
  const screen = page.locator("sb-screen-pair");
  const progress = screen.locator(".sb-screen-pair__progress");
  await expect(progress).toBeVisible();
  await expect(screen.locator(".sb-screen-pair__progress-label")).toHaveText(
    "Searching for devices"
  );
  // The scanning fill is a running CSS animation, not a frozen 61 % picture
  // (ISSUE-235).
  const fill = screen.locator(".sb-screen-pair__progress-fill");
  const animation = await fill.evaluate((element) => {
    const style = getComputedStyle(element);
    return { name: style.animationName, iterations: style.animationIterationCount };
  });
  expect(animation.name).toBe("sb-pair-scan");
  expect(animation.iterations).toBe("infinite");
  // Reduced motion: the global base.css rule collapses the animation to its
  // resting picture — the 40 % fill is still visible at the left edge, so a
  // static frame still reads "searching" (the caption carries the meaning).
  await page.emulateMedia({ reducedMotion: "reduce" });
  const resting = await fill.evaluate((element) => {
    const style = getComputedStyle(element);
    const track = element.parentElement as HTMLElement | null;
    return {
      duration: style.animationDuration,
      transform: style.transform,
      width: element.getBoundingClientRect().width,
      trackWidth: track === null ? 0 : track.getBoundingClientRect().width
    };
  });
  expect(resting.duration).toBe("0s");
  expect(resting.transform).toBe("none");
  expect(resting.width).toBeGreaterThan(0);
  expect(resting.width / resting.trackWidth).toBeCloseTo(0.4, 1);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await expect(screen.locator(".sb-screen-pair__hint")).toBeVisible();
  await expect(screen.locator(".sb-screen-pair__hint")).toContainText(
    "Turn the sensor on, then scan again."
  );
  const primary = screen.locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary");
  await expect(primary).toHaveText("Stop scan");
  await primary.click();
  // `stop_scan` cancels the fixture's open scan, which answers empty: the
  // nothing-found state renders without waiting out the window.
  await expect(progress).toBeHidden();
  await expect(screen.locator(".sb-screen-pair__empty")).toBeVisible();
  await expect(screen.locator(".sb-screen-pair__empty .sb-empty-state__title")).toHaveText(
    "No devices found"
  );
  expect(errors).toEqual([]);
});

test("the wide Add-device composition draws the two-column list and the 406 px confirm sheet", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=pair&fixture=default");
  const screen = page.locator("sb-laptop-shell sb-screen-pair");
  await expect(screen.locator(".sb-screen-pair__device")).toHaveCount(4);
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Add device");
  await expect(
    page.locator("sb-laptop-shell .sb-nav-rail__button[data-item='devices']")
  ).toHaveAttribute("aria-current", "page");
  expect(await screen.locator("sb-screen-header-phone").count()).toBe(0);
  expect(await screen.locator("sb-bottom-bar-two-action").count()).toBe(0);
  await expect(screen.locator(".sb-screen-pair__wide-actions")).toBeVisible();

  // The trainer confirm sheet opens over the wide body and meets the floor.
  await screen
    .locator('.sb-screen-pair__device[data-device-id="ble:aa:bb:cc:dd:ee:ff"] sb-list-tile')
    .click();
  const sheet = screen.locator("sb-dialog-shell");
  await expect(sheet).toBeVisible();
  await expect(sheet.locator(".sb-dialog-form__title")).toHaveText("Pair as control");
  await assertLayout(page, "pair wide confirm sheet at 1440 px");
  await sheet.locator("sb-dialog-form sb-button-secondary").click();
  await expect(sheet).toHaveCount(0);
  expect(errors).toEqual([]);
});

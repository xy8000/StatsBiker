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

test("the pair scanning state passes the six-width gate (UI-33, ISSUE-249/255)", async ({ page }) => {
  await assertRouteAtSixWidths(page, "pair", {
    fixture: "pair-scanning",
    readySelector: 'sb-screen-pair .sb-screen-pair__source[data-state="scanning"]'
  });
});

test("the nearby list shows the capability rows, the four kinds and the trainer confirm sheet", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=default");
  const screen = page.locator("sb-screen-pair");
  await expect(screen.locator(".sb-screen-pair__device")).toHaveCount(5);

  // The capability state rows from capabilities() at mount (PLT-12).
  await expect(screen.locator('[data-capability="ble"]')).toContainText("BLE");
  await expect(screen.locator('[data-capability="ble"]')).toContainText("Available");
  await expect(screen.locator('[data-capability="ant"]')).toContainText("ANT+");
  await expect(screen.locator('[data-capability="ant"]')).toContainText(
    "Not available on this device"
  );

  // The mixed list: trainer, two heart-rate straps, power and speed-and-cadence.
  const kinds = await screen.locator(".sb-list-tile__meta").allTextContents();
  expect(kinds).toEqual([
    "Trainer",
    "Heart rate",
    "Heart rate",
    "Power",
    "Speed and cadence"
  ]);
  await expect(screen.locator(".sb-screen-pair__note")).toHaveText(
    "Only one trainer can control at a time."
  );

  // The already-paired, connected strap reads Paired and is not a button.
  const strap = screen.locator(
    '.sb-screen-pair__device[data-device-id="ble:66:77:88:99:aa:bb"]'
  );
  await expect(strap).toHaveAttribute("data-paired", "true");
  await expect(strap).toHaveAttribute("data-ready", "true");
  await expect(strap.locator(".sb-list-tile__status")).toHaveText("Paired");
  expect(await strap.locator("sb-list-tile").getAttribute("role")).toBeNull();

  // The remembered Garmin strap (ISSUE-236): paired, not connected — the tile
  // offers `Connect` as plain primary text, never a false `Paired`.
  const asleep = screen.locator(
    '.sb-screen-pair__device[data-device-id="ble:44:55:66:77:88:99"]'
  );
  await expect(asleep).toHaveAttribute("data-paired", "true");
  await expect(asleep).toHaveAttribute("data-ready", "false");
  await expect(asleep.locator(".sb-list-tile__status")).toHaveText("Connect");
  expect(await asleep.locator("sb-list-tile").getAttribute("role")).toBe("button");
  expect(
    await asleep
      .locator(".sb-list-tile__status")
      .evaluate((element) => getComputedStyle(element).color)
  ).toBe(
    await screen
      .locator('.sb-screen-pair__device[data-device-id="ble:aa:bb:cc:dd:ee:ff"] .sb-list-tile__status')
      .evaluate((element) => getComputedStyle(element).color)
  );

  // No discovered tile shows the tile's green status dot (ISSUE-235): the
  // state word (`Pair` / `Connect` / `Paired`) carries it.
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
    '.sb-screen-pair__device[data-device-id="ble:11:22:33:44:55:66"]'
  );
  await expect(power).toHaveAttribute("data-paired", "false");
  await power.locator("sb-list-tile").click();
  // No sheet opens; the tile is marked Paired by the pair answer.
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(power).toHaveAttribute("data-paired", "true");
  await expect(power.locator(".sb-list-tile__status")).toHaveText("Paired");
  expect(errors).toEqual([]);
});

test("the compact pair footer Back returns Home", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=default");
  const screen = page.locator("sb-screen-pair");
  await expect(screen.locator(".sb-screen-pair__device")).toHaveCount(5);

  // ISSUE-237 (L3): the footer's secondary slot is the compact Back control;
  // with no origin known the shell's backTarget() falls back to home.
  const back = screen.locator(
    ".sb-screen-pair__footer .sb-bottom-bar__slot--secondary"
  );
  await expect(back).toHaveText("Back");
  await expect(back).toBeEnabled();
  await back.click();
  await expect(screen).toHaveCount(0);
  await expect(page.locator("sb-screen-home")).toBeVisible();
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
  // The tip card is there in the empty result too (ISSUE-236): a sleeping
  // strap produces exactly this answer.
  const hint = screen.locator(".sb-screen-pair__hint");
  await expect(hint).toBeVisible();
  await expect(hint).toContainText("If a sensor is missing");
  await expect(hint).toContainText("wet the electrodes");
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
  // ISSUE-255: an unavailable source never animates and carries no track.
  await expect(screen.locator("[class*='sb-screen-pair__scan']")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__source-fill")).toHaveCount(0);
  await expect(screen.locator('.sb-screen-pair__source[data-capability="ble"]')).toHaveAttribute(
    "data-state",
    "unavailable"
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

test("the scanning state animates the available Scan-sources row and Stop scan ends the scan", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=pair-scanning");
  const screen = page.locator("sb-screen-pair");
  // ISSUE-255: the scanning animation lives on the Scan-sources (capability)
  // rows — BLE scans, ANT+ is not available and never animates. The
  // per-discovery-kind block of ISSUE-249 is gone.
  await expect(screen.locator("[class*='sb-screen-pair__scan']")).toHaveCount(0);
  const ble = screen.locator('.sb-screen-pair__source[data-capability="ble"]');
  const ant = screen.locator('.sb-screen-pair__source[data-capability="ant"]');
  await expect(ble).toHaveAttribute("data-state", "scanning");
  await expect(ble).toContainText("Scanning");
  await expect(ant).toHaveAttribute("data-state", "unavailable");
  await expect(ant).toContainText("Not available on this device");
  await expect(ant.locator(".sb-screen-pair__source-fill")).toHaveCount(0);
  // The one scanning fill in the DOM is the available BLE row (the single
  // pairing progress line stays hidden and carries no visible bar).
  const fills = screen.locator(".sb-screen-pair__source-fill");
  await expect(fills).toHaveCount(1);
  await expect(screen.locator(".sb-screen-pair__progress")).toBeHidden();
  const animations = await fills.evaluateAll((elements) =>
    elements.map((element) => {
      const style = getComputedStyle(element);
      return {
        name: style.animationName,
        iterations: style.animationIterationCount,
        running: element.getAnimations().some((entry) => entry.playState === "running")
      };
    })
  );
  expect(animations).toHaveLength(1);
  for (const animation of animations) {
    expect(animation.name).toBe("sb-pair-scan");
    expect(animation.iterations).toBe("infinite");
    expect(animation.running).toBe(true);
  }
  await expect(screen.locator(".sb-screen-pair__empty")).toBeHidden();
  await expect(screen.locator(".sb-screen-pair__device")).toHaveCount(0);
  // Reduced motion: the global base.css rule collapses the animation to its
  // resting picture — the 40 % fill is still visible at the left edge, so a
  // static frame still reads "searching" (the state word carries the meaning).
  await page.emulateMedia({ reducedMotion: "reduce" });
  const resting = await fills.first().evaluate((element) => {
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
    "A chest strap only wakes when it is worn: wet the electrodes or press its button, then scan again."
  );
  const primary = screen.locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary");
  await expect(primary).toHaveText("Stop scan");
  await primary.click();
  // `stop_scan` cancels the fixture's open scan, which answers empty: the
  // nothing-found state renders without waiting out the window and the BLE
  // row returns to `Available` with its track gone.
  await expect(screen.locator(".sb-screen-pair__empty")).toBeVisible();
  await expect(screen.locator(".sb-screen-pair__empty .sb-empty-state__title")).toHaveText(
    "No devices found"
  );
  await expect(ble).toHaveAttribute("data-state", "idle");
  await expect(ble).toContainText("Available");
  await expect(ble.locator(".sb-screen-pair__source-track")).toHaveCount(0);
  await expect(ant).toHaveAttribute("data-state", "unavailable");
  await expect(ant).toContainText("Not available on this device");
  await expect(screen.locator(".sb-screen-pair__source-fill")).toHaveCount(0);
  // `Scan again` opens a fresh window: the scanning state renders at once
  // again and the answer still appears only after the window ends.
  await expect(primary).toHaveText("Scan again");
  await primary.click();
  await expect(ble).toHaveAttribute("data-state", "scanning");
  await expect(ble).toContainText("Scanning");
  await expect(screen.locator(".sb-screen-pair__empty")).toBeHidden();
  const again = await screen.locator(".sb-screen-pair__source-fill").evaluateAll((elements) =>
    elements.map((element) => element.getAnimations().some((entry) => entry.playState === "running"))
  );
  expect(again).toEqual([true]);
  await expect(primary).toHaveText("Stop scan");
  await primary.click();
  await expect(screen.locator(".sb-screen-pair__empty .sb-empty-state__title")).toHaveText(
    "No devices found"
  );
  expect(errors).toEqual([]);
});

test("the remembered Garmin strap connects with Connect and a refused connect shows the strap hint", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=default");
  const screen = page.locator("sb-screen-pair");
  const asleep = screen.locator(
    '.sb-screen-pair__device[data-device-id="ble:44:55:66:77:88:99"]'
  );
  await expect(asleep.locator(".sb-list-tile__status")).toHaveText("Connect");
  await asleep.locator("sb-list-tile").click();
  // No confirm sheet for a sensor; the answer carries the strap's ready row.
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);
  const connected = screen.locator(".sb-screen-pair__connected");
  await expect(connected).toBeVisible();
  await expect(connected.locator(".sb-device-row__name")).toHaveText("HRM-Pro Plus:123456");
  await expect(connected.locator(".sb-device-row__meta")).toHaveText("Heart rate");
  await expect(connected.locator(".sb-device-row__state")).toHaveText("Ready");
  await assertLayout(page, "connect strap connected at 390 px");

  // The refused connect (pair-connect-failed): `Connection failed` with the
  // secure-connection hint under it.
  await page.goto("/?route=pair&fixture=pair-connect-failed");
  const failed = screen.locator(".sb-screen-pair__failed");
  await screen
    .locator('.sb-screen-pair__device[data-device-id="ble:44:55:66:77:88:99"] sb-list-tile')
    .click();
  await expect(failed).toBeVisible();
  await expect(failed.locator(".sb-empty-state__title")).toHaveText("Connection failed");
  await expect(failed.locator(".sb-empty-state__body")).toHaveText("Bluetooth connection refused");
  await expect(screen.locator(".sb-screen-pair__note")).toHaveText(
    "If the strap has a button, switch it to the open connection type (double-press it — three blinks), then try again."
  );
  await assertLayout(page, "connect strap failed at 390 px");
  expect(errors).toEqual([]);
});

test("the wide Add-device composition draws the two-column list, the shell footer and the 406 px confirm sheet", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=pair&fixture=default");
  const screen = page.locator("sb-laptop-shell sb-screen-pair");
  await expect(screen.locator(".sb-screen-pair__device")).toHaveCount(5);
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Add device");
  await expect(
    page.locator("sb-laptop-shell .sb-nav-rail__button[data-item='devices']")
  ).toHaveAttribute("aria-current", "page");
  expect(await screen.locator("sb-screen-header-phone").count()).toBe(0);
  expect(await screen.locator("sb-bottom-bar-two-action").count()).toBe(0);
  // ISSUE-249: the wide primary is the LaptopShell footer action bar, not a
  // body row; the wide header carries no ⋯.
  expect(await screen.locator(".sb-screen-pair__wide-actions").count()).toBe(0);
  const footer = page.locator("sb-laptop-shell .sb-laptop-shell__footer");
  await expect(footer).toBeVisible();
  const primary = footer.locator(":scope > sb-button-primary");
  await expect(primary).toHaveText("Scan again");
  expect(await primary.evaluate((element) => element.hasAttribute("disabled"))).toBe(false);
  expect(await page.locator("sb-laptop-shell sb-screen-header sb-menu-button").count()).toBe(0);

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

test("the wide scanning composition shows the Scan-sources animation and Stop scan in the shell footer (ISSUE-255)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=pair&fixture=pair-scanning");
  const screen = page.locator("sb-laptop-shell sb-screen-pair");
  const ble = screen.locator('.sb-screen-pair__source[data-capability="ble"]');
  const ant = screen.locator('.sb-screen-pair__source[data-capability="ant"]');
  await expect(ble).toHaveAttribute("data-state", "scanning");
  await expect(ble).toContainText("Scanning");
  await expect(ant).toHaveAttribute("data-state", "unavailable");
  await expect(ant).toContainText("Not available on this device");
  await expect(screen.locator(".sb-screen-pair__source-fill")).toHaveCount(1);
  const running = await ble.locator(".sb-screen-pair__source-fill").evaluateAll((elements) =>
    elements.map((element) => {
      const style = getComputedStyle(element);
      return {
        name: style.animationName,
        running: element.getAnimations().some((entry) => entry.playState === "running")
      };
    })
  );
  expect(running).toEqual([{ name: "sb-pair-scan", running: true }]);
  await expect(ant.locator(".sb-screen-pair__source-fill")).toHaveCount(0);
  const footer = page.locator("sb-laptop-shell .sb-laptop-shell__footer");
  const primary = footer.locator(":scope > sb-button-primary");
  await expect(primary).toHaveText("Stop scan");
  await assertLayout(page, "pair scanning at 1440 px");
  await primary.click();
  await expect(primary).toHaveText("Scan again");
  await expect(ble).toHaveAttribute("data-state", "idle");
  await expect(ble).toContainText("Available");
  await expect(ant).toHaveAttribute("data-state", "unavailable");
  await expect(screen.locator(".sb-screen-pair__source-fill")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__empty .sb-empty-state__title")).toHaveText(
    "No devices found"
  );
  expect(errors).toEqual([]);
});

// UI-33 — the Pair device surface in the browser harness (BLE plan order 11):
//   - the six-width NFR-63 gate over the compact states and the wide
//     Add-device composition, each state reachable through its `pair-*`
//     fixture set (`pair-empty` nothing found, `pair-failed` rejected scan,
//     `pair-no-ble` capabilities-only, `pair-scanning` scanning with Stop scan,
//     `pair-waiting` delayed pair_device, `default` the mixed nearby list);
//   - the flows the fixture transport can drive: the capability rows, the
//     mixed list with its four kind words and the paired strap, the trainer
//     confirm sheet (Cancel closes without pairing, confirm shows the
//     connected device), the direct sensor pair, Scan again after nothing
//     found / a failed scan, Stop scan and the wide confirm sheet.
//
// Runs over the BUILT ui/dist through the `?route=pair&fixture=…` harness.

import { expect, test, type Page } from "@playwright/test";
import { assertLayout, assertRouteAtSixWidths, collectLayoutViolations } from "./layout";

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
  // The last width of the gate (1920 px) still lists the five fixture devices
  // and the layout reports no violation.
  await expect(page.locator("sb-screen-pair .sb-screen-pair__device")).toHaveCount(5);
  expect(await collectLayoutViolations(page)).toEqual([]);
});

test("the pair nothing-found state passes the six-width gate (UI-33)", async ({ page }) => {
  await assertRouteAtSixWidths(page, "pair", {
    fixture: "pair-empty",
    readySelector: "sb-screen-pair .sb-screen-pair__empty:not([hidden])"
  });
  // The last width of the gate (1920 px) still shows the nothing-found state.
  await expect(page.locator("sb-screen-pair .sb-screen-pair__empty .sb-empty-state__title")).toHaveText(
    "No devices found"
  );
  expect(await collectLayoutViolations(page)).toEqual([]);
});

test("the pair failed state passes the six-width gate (UI-33)", async ({ page }) => {
  await assertRouteAtSixWidths(page, "pair", {
    fixture: "pair-failed",
    readySelector: "sb-screen-pair sb-error-dialog .sb-dialog-form"
  });
  // The last width of the gate (1920 px) still shows the Scan failed dialog.
  await expect(page.locator("sb-screen-pair sb-error-dialog .sb-dialog-form__title")).toHaveText(
    "Scan failed"
  );
  expect(await collectLayoutViolations(page)).toEqual([]);
});

test("the pair capabilities-only state passes the six-width gate (UI-33)", async ({ page }) => {
  await assertRouteAtSixWidths(page, "pair", {
    fixture: "pair-no-ble",
    readySelector: "sb-screen-pair .sb-screen-pair__empty:not([hidden])"
  });
  // The last width of the gate (1920 px) still names the missing capability.
  await expect(page.locator("sb-screen-pair .sb-screen-pair__empty .sb-empty-state__title")).toHaveText(
    "Bluetooth not available"
  );
  expect(await collectLayoutViolations(page)).toEqual([]);
});

test("the pair scanning state passes the six-width gate (UI-33, ISSUE-249/255)", async ({ page }) => {
  await assertRouteAtSixWidths(page, "pair", {
    fixture: "pair-scanning",
    readySelector: 'sb-screen-pair .sb-screen-pair__source[data-state="scanning"]'
  });
  // The last width of the gate (1920 px) still shows the scanning BLE row.
  await expect(
    page.locator('sb-screen-pair .sb-screen-pair__source[data-state="scanning"]')
  ).toContainText("Scanning");
  expect(await collectLayoutViolations(page)).toEqual([]);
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
  const connected = screen.locator(".sb-screen-pair__connected");
  // ISSUE-273: the Connected section lists every ready device from
  // `devices_state` while the scan list is shown, not only after a pair.
  await expect(connected).toBeVisible();
  await expect(connected.locator(".sb-screen-pair__connected-row")).toHaveCount(3);
  await expect(
    connected.locator(
      '.sb-screen-pair__connected-row[data-device-id="ble:aa:bb:cc:dd:ee:ff"] .sb-device-row__name'
    )
  ).toHaveText("Wahoo Kickr");
  await expect(
    connected.locator(
      '.sb-screen-pair__connected-row[data-device-id="ble:11:22:33:44:55:66"] .sb-device-row__name'
    )
  ).toHaveText("Assioma Duo");
  await expect(
    connected.locator(
      '.sb-screen-pair__connected-row[data-device-id="ble:44:55:66:77:88:99"] .sb-device-row__meta'
    )
  ).toHaveText("Heart rate");

  // Confirm pairs and shows the connected devices from the pair answer.
  await trainer.click();
  await sheet.locator("sb-dialog-form sb-button-primary").click();
  await expect(sheet).toHaveCount(0);
  await expect(connected).toBeVisible();
  const trainerRow = connected.locator(
    '.sb-screen-pair__connected-row[data-device-id="ble:aa:bb:cc:dd:ee:ff"]'
  );
  await expect(trainerRow.locator(".sb-device-row__name")).toHaveText("Wahoo Kickr");
  await expect(trainerRow.locator(".sb-device-row__meta")).toHaveText("Trainer");
  await expect(trainerRow.locator(".sb-device-row__state")).toHaveText("Ready");
  await expect(connected.locator(".sb-screen-pair__connected-row")).toHaveCount(3);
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

test("a rejected scan shows the titled error dialog with the reason and Scan again stays usable", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=pair-failed");
  const screen = page.locator("sb-screen-pair");
  const failed = screen.locator("sb-error-dialog .sb-dialog-form");
  await expect(failed).toBeVisible();
  await expect(failed.locator(".sb-dialog-form__title")).toHaveText("Scan failed");
  // F3: the vocabulary sentence, never the raw ErrorDto message the fixture carries.
  await expect(failed.locator(".sb-dialog-form__body")).toHaveText(
    "The device could not be reached. Switch it on, keep it close, then try again."
  );
  await expect(failed).not.toContainText("Bluetooth scan failed");
  await expect(screen.locator("sb-list-tile")).toHaveCount(0);
  const primary = failed.locator("sb-button-primary");
  await expect(primary).toHaveText("Scan again");
  await expect(primary).toBeEnabled();
  await primary.click();
  await expect(failed).toBeVisible();
  await expect(failed.locator(".sb-dialog-form__body")).toHaveText(
    "The device could not be reached. Switch it on, keep it close, then try again."
  );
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
  // ISSUE-255/268: an unavailable source never animates and carries no track
  // or spinner; the 4 px track is gone from the DOM altogether.
  await expect(screen.locator("[class*='sb-screen-pair__scan']")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__source-fill")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__source-track")).toHaveCount(0);
  await expect(
    screen.locator('.sb-screen-pair__source[data-capability="ble"] .sb-screen-pair__spinner')
  ).toBeHidden();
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
  // ISSUE-255/268: the scanning state lives on the Scan-sources (capability)
  // rows — BLE scans with a spinner in the row, ANT+ is not available and
  // never animates. The per-discovery-kind block and the 4 px track are gone.
  await expect(screen.locator("[class*='sb-screen-pair__scan']")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__source-track")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__source-fill")).toHaveCount(0);
  const ble = screen.locator('.sb-screen-pair__source[data-capability="ble"]');
  const ant = screen.locator('.sb-screen-pair__source[data-capability="ant"]');
  await expect(ble).toHaveAttribute("data-state", "scanning");
  await expect(ble).toContainText("Scanning");
  await expect(ant).toHaveAttribute("data-state", "unavailable");
  await expect(ant).toContainText("Not available on this device");
  const spinner = ble.locator(".sb-screen-pair__spinner");
  await expect(spinner).toBeVisible();
  await expect(ant.locator(".sb-screen-pair__spinner")).toBeHidden();
  const scanningBox = await ble.boundingBox();
  await expect(screen.locator(".sb-screen-pair__progress")).toBeHidden();
  const animations = await ble.locator(".sb-screen-pair__spinner").evaluateAll((elements) =>
    elements.map((element) => {
      const style = getComputedStyle(element);
      return {
        name: style.animationName,
        iterations: style.animationIterationCount,
        running: element.getAnimations().some((entry) => entry.playState === "running")
      };
    })
  );
  expect(animations).toEqual([
    { name: "sb-spin", iterations: "infinite", running: true }
  ]);
  await expect(screen.locator(".sb-screen-pair__empty")).toBeHidden();
  await expect(screen.locator(".sb-screen-pair__device")).toHaveCount(0);
  // Reduced motion: the global base.css rule freezes the spinner on its
  // resting ring (the state word carries the meaning).
  await page.emulateMedia({ reducedMotion: "reduce" });
  const resting = await spinner.evaluate((element) => {
    const style = getComputedStyle(element);
    const box = element.getBoundingClientRect();
    return {
      duration: style.animationDuration,
      transform: style.transform,
      width: box.width,
      height: box.height
    };
  });
  expect(resting.duration).toBe("0s");
  expect(resting.transform).toBe("none");
  expect(resting.width).toBeGreaterThan(0);
  expect(resting.width).toBe(resting.height);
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
  // row returns to `Available` with its spinner hidden and no height jump.
  await expect(screen.locator(".sb-screen-pair__empty")).toBeVisible();
  await expect(screen.locator(".sb-screen-pair__empty .sb-empty-state__title")).toHaveText(
    "No devices found"
  );
  await expect(ble).toHaveAttribute("data-state", "idle");
  await expect(ble).toContainText("Available");
  await expect(ble.locator(".sb-screen-pair__spinner")).toBeHidden();
  const idleBox = await ble.boundingBox();
  expect(idleBox?.height).toBe(scanningBox?.height);
  await expect(ant).toHaveAttribute("data-state", "unavailable");
  await expect(ant).toContainText("Not available on this device");
  await expect(screen.locator(".sb-screen-pair__source-track")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__source-fill")).toHaveCount(0);
  // `Scan again` opens a fresh window: the scanning state renders at once
  // again and the answer still appears only after the window ends.
  await expect(primary).toHaveText("Scan again");
  await primary.click();
  await expect(ble).toHaveAttribute("data-state", "scanning");
  await expect(ble).toContainText("Scanning");
  await expect(screen.locator(".sb-screen-pair__empty")).toBeHidden();
  const again = await ble.locator(".sb-screen-pair__spinner").evaluateAll((elements) =>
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

// ISSUE-284 (operator decision 2026-12-21, "linken kantenrand"): the row
// content (label/value) keeps its 24 px spinner-slot indent, but the 1 px
// divider of the contract PrefRow starts at the card content's left edge —
// the `Scan sources` heading — and spans the full card content width. The
// geometry is measured against the heading's own `getBoundingClientRect`.
test("the Scan-sources divider starts at the card content edge while the row keeps its spinner indent (ISSUE-284)", async ({
  page
}) => {
  const errors = watchErrors(page);
  const card = page.locator("sb-screen-pair .sb-screen-pair__capabilities");
  const measure = () =>
    card.evaluate((element) => {
      const rect = (node: Element | null) => {
        if (node === null) return null;
        const box = node.getBoundingClientRect();
        return { left: box.left, right: box.right, width: box.width, height: box.height };
      };
      // The spinner turns (transform), so its bounding rect grows and shrinks
      // with the rotation angle: use its layout offset inside the item.
      const spinnerLeft = (item: Element) => {
        const spinner = item.querySelector(".sb-screen-pair__spinner");
        return spinner instanceof HTMLElement ? spinner.offsetLeft : null;
      };
      const spinnerDisplay = (item: Element) => {
        const spinner = item.querySelector(".sb-screen-pair__spinner");
        return spinner === null ? null : getComputedStyle(spinner).display;
      };
      return {
        heading: rect(element.querySelector("sb-section-label .sb-section-label__label")),
        list: rect(element.querySelector(".sb-screen-pair__source-list")),
        sources: [...element.querySelectorAll(".sb-screen-pair__source")].map((item) => ({
          capability: item.getAttribute("data-capability"),
          state: item.getAttribute("data-state"),
          divider: rect(item.querySelector(".sb-pref-row__divider")),
          row: rect(item.querySelector(".sb-pref-row__row")),
          label: rect(item.querySelector(".sb-pref-row__label")),
          spinnerLeft: spinnerLeft(item),
          spinnerDisplay: spinnerDisplay(item)
        }))
      };
    });
  const checkGeometry = async (width: number) => {
    const geometry = await measure();
    const heading = geometry.heading;
    const list = geometry.list;
    expect(heading, "Scan sources heading").not.toBeNull();
    expect(list, "source list").not.toBeNull();
    expect(geometry.sources.map((source) => source.capability)).toEqual(["ble", "ant"]);
    for (const source of geometry.sources) {
      const divider = source.divider;
      const row = source.row;
      const label = source.label;
      expect(divider, "PrefRow divider").not.toBeNull();
      expect(row, "PrefRow row").not.toBeNull();
      expect(label, "PrefRow label").not.toBeNull();
      if (divider === null || row === null || label === null) continue;
      if (heading === null || list === null) continue;
      // The divider's left edge is the heading's left edge (the card content
      // edge) and its right edge is the card content's right edge.
      expect(
        Math.abs(divider.left - heading.left),
        `divider left ${divider.left} vs heading left ${heading.left} at ${width} px`
      ).toBeLessThanOrEqual(1);
      expect(Math.abs(divider.left - list.left)).toBeLessThanOrEqual(1);
      expect(Math.abs(divider.right - list.right)).toBeLessThanOrEqual(1);
      expect(divider.width).toBeCloseTo(list.width, 0);
      expect(divider.height).toBeCloseTo(1, 0);
      // The row content stays indented by the reserved 24 px spinner slot
      // (16 px box + 8 px gap = space.5); the spinner sits at the item's
      // left edge — on the divider's start — while its row scans.
      expect(row.left).toBeLessThanOrEqual(divider.left + 0.5);
      expect(label.left - divider.left).toBeCloseTo(24, 0);
      expect(row.right).toBeLessThanOrEqual(list.right + 0.5);
      if (source.state === "scanning") {
        expect(source.spinnerLeft).toBe(0);
        expect(source.spinnerDisplay).not.toBe("none");
      } else {
        expect(source.spinnerDisplay).toBe("none");
      }
    }
  };
  for (const viewport of [PHONE, WIDE]) {
    await page.setViewportSize(viewport);
    await page.goto("/?route=pair&fixture=pair-scanning");
    const ble = page.locator('sb-screen-pair .sb-screen-pair__source[data-capability="ble"]');
    await expect(ble).toHaveAttribute("data-state", "scanning");
    await checkGeometry(viewport.width);
    if (viewport === PHONE) {
      // No height jump and no divider shift between `scanning` and `idle`:
      // the reserved spinner slot stays, the divider stays on the card edge.
      const before = await ble.boundingBox();
      await page.locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary").click();
      await expect(ble).toHaveAttribute("data-state", "idle");
      await checkGeometry(viewport.width);
      const after = await ble.boundingBox();
      expect(after?.height).toBe(before?.height);
    }
  }
  expect(errors).toEqual([]);
});

test("the Connected section uses devices_state in every phase and disappears without a connected device (ISSUE-273)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=pair-scanning");
  const screen = page.locator("sb-screen-pair");
  // Scanning: the connected devices are listed while the scan runs.
  await expect(screen.locator('.sb-screen-pair__source[data-capability="ble"]')).toHaveAttribute(
    "data-state",
    "scanning"
  );
  const connected = screen.locator(".sb-screen-pair__connected");
  await expect(connected).toBeVisible();
  await expect(connected.locator(".sb-screen-pair__connected-row")).toHaveCount(3);
  await expect(
    connected.locator(
      '.sb-screen-pair__connected-row[data-device-id="ble:11:22:33:44:55:66"] .sb-device-row__name'
    )
  ).toHaveText("Assioma Duo");
  await assertLayout(page, "pair scanning with connected at 390 px");

  // Nearby without a connected device: no empty Connected box.
  await page.goto("/?route=pair&fixture=devices-empty");
  await expect(screen.locator(".sb-screen-pair__device")).toHaveCount(5);
  await expect(screen.locator(".sb-screen-pair__connected")).toBeHidden();
  await expect(screen.locator(".sb-screen-pair__connected-row")).toHaveCount(0);
  await assertLayout(page, "pair nearby without connected at 390 px");
  expect(errors).toEqual([]);
});

test("pairing shows a spinner, disables the trigger and keeps the window responsive (ISSUE-272)", async ({
  page
}) => {
  // Two injected 1.5 s fixture delays: PAIR_SLOW_MS × 2 — needs more than the 15 s global timeout.
  test.setTimeout(20_000);
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=pair&fixture=pair-waiting");
  const screen = page.locator("sb-laptop-shell sb-screen-pair");
  await expect(screen.locator(".sb-screen-pair__device")).toHaveCount(5);

  // A sensor pairs directly; the tile becomes busy with a spinner.
  const power = screen.locator(
    '.sb-screen-pair__device[data-device-id="ble:11:22:33:44:55:66"]'
  );
  await power.locator("sb-list-tile").click();
  await expect(power).toHaveAttribute("data-pairing", "true");
  await expect(power).toHaveAttribute("aria-busy", "true");
  await expect(power.locator("sb-list-tile")).not.toHaveAttribute("role", "button");
  await expect(power.locator(".sb-screen-pair__spinner")).toBeVisible();
  const running = await power.locator(".sb-screen-pair__spinner").evaluate((element) => ({
    name: getComputedStyle(element).animationName,
    moving: element.getAnimations().some((entry) => entry.playState === "running")
  }));
  expect(running).toEqual({ name: "sb-spin", moving: true });
  await expect(screen.locator(".sb-screen-pair__progress-label")).toHaveText(
    "Pairing Assioma Duo"
  );

  // The window keeps painting and answering while pair_device is in flight:
  // a frame callback and a DOM read land promptly, and the spinner still runs.
  const frame = await page.evaluate(
    () =>
      new Promise<number>((resolve) => {
        const start = performance.now();
        requestAnimationFrame(() => resolve(performance.now() - start));
      })
  );
  expect(frame).toBeLessThan(1000);
  expect(await page.evaluate(() => document.title)).toBeTruthy();
  await assertLayout(page, "pair pairing busy at 1440 px");

  // The answer releases the tile (the fixture delays PAIR_SLOW_MS).
  await expect(screen.locator(".sb-screen-pair__progress")).toBeHidden({ timeout: 8000 });
  await expect(power).not.toHaveAttribute("data-pairing", "true");
  await expect(power).toHaveAttribute("data-paired", "true");

  // The trainer confirm sheet stays open with its primary disabled + spinner
  // and Escape cannot dismiss it until the answer arrives.
  await page.goto("/?route=pair&fixture=pair-waiting");
  const trainer = screen.locator(
    '.sb-screen-pair__device[data-device-id="ble:aa:bb:cc:dd:ee:ff"] sb-list-tile'
  );
  await trainer.click();
  const sheet = screen.locator("sb-dialog-shell");
  await expect(sheet).toBeVisible();
  const primary = sheet.locator("sb-dialog-form sb-button-primary");
  await primary.click();
  await expect(sheet).toBeVisible();
  await expect(primary).toHaveAttribute("aria-disabled", "true");
  await expect(primary.locator(".sb-screen-pair__spinner")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(sheet).toBeVisible();
  await sheet.locator("sb-dialog-form sb-button-secondary").click();
  await expect(sheet).toBeVisible();
  await assertLayout(page, "pair confirm sheet busy at 1440 px");
  await expect(sheet).toHaveCount(0, { timeout: 8000 });
  await expect(
    screen.locator(
      '.sb-screen-pair__connected-row[data-device-id="ble:aa:bb:cc:dd:ee:ff"] .sb-device-row__state'
    )
  ).toHaveText("Ready");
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
  const strapRow = connected.locator(
    '.sb-screen-pair__connected-row[data-device-id="ble:44:55:66:77:88:99"]'
  );
  await expect(strapRow.locator(".sb-device-row__name")).toHaveText("HRM-Pro Plus:123456");
  await expect(strapRow.locator(".sb-device-row__meta")).toHaveText("Heart rate");
  await expect(strapRow.locator(".sb-device-row__state")).toHaveText("Ready");
  await assertLayout(page, "connect strap connected at 390 px");

  // The refused connect (pair-connect-failed): the titled `Connection failed`
  // error dialog with the vocabulary's reason sentence and the strap hint as
  // its note line (F3).
  await page.goto("/?route=pair&fixture=pair-connect-failed");
  const failed = screen.locator("sb-error-dialog .sb-dialog-form");
  await screen
    .locator('.sb-screen-pair__device[data-device-id="ble:44:55:66:77:88:99"] sb-list-tile')
    .click();
  await expect(failed).toBeVisible();
  await expect(failed.locator(".sb-dialog-form__title")).toHaveText("Connection failed");
  await expect(failed.locator(".sb-dialog-form__body")).toHaveText(
    "The device rejected the connection. Put it in pairing mode and try again."
  );
  await expect(failed).not.toContainText("Bluetooth connection refused");
  await expect(failed.locator(".sb-error-dialog__note")).toHaveText(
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
  await expect(screen.locator(".sb-screen-pair__source-track")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__source-fill")).toHaveCount(0);
  const running = await ble.locator(".sb-screen-pair__spinner").evaluateAll((elements) =>
    elements.map((element) => {
      const style = getComputedStyle(element);
      return {
        name: style.animationName,
        running: element.getAnimations().some((entry) => entry.playState === "running")
      };
    })
  );
  expect(running).toEqual([{ name: "sb-spin", running: true }]);
  await expect(ant.locator(".sb-screen-pair__spinner")).toBeHidden();
  const footer = page.locator("sb-laptop-shell .sb-laptop-shell__footer");
  const primary = footer.locator(":scope > sb-button-primary");
  await expect(primary).toHaveText("Stop scan");
  await assertLayout(page, "pair scanning at 1440 px");
  await primary.click();
  await expect(primary).toHaveText("Scan again");
  await expect(ble).toHaveAttribute("data-state", "idle");
  await expect(ble).toContainText("Available");
  await expect(ble.locator(".sb-screen-pair__spinner")).toBeHidden();
  await expect(ant).toHaveAttribute("data-state", "unavailable");
  await expect(screen.locator(".sb-screen-pair__source-track")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__source-fill")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pair__empty .sb-empty-state__title")).toHaveText(
    "No devices found"
  );
  expect(errors).toEqual([]);
});

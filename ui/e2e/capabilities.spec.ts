// UI-46 — the capability rows wherever they are stated (v0.4 implementation
// plan order 40; PLT-12, DSN-09):
//   - the pair surface (`Scan sources` rows) and the Settings `Devices` card
//     state their capability statement from the one capability read
//     (`diagnostics().capabilities`) — the `pair-no-ble` fixture set answers a
//     diagnostics capability matrix with `ble: notOnThisDevice` and
//     `ant: available` while the `devices_state` fixture still carries its own
//     `capabilities.ble: true`: both surfaces follow the diagnostics matrix,
//     never the second copy;
//   - the diagnostics screen prints the five capability rows including
//     `Background recording`, `Notifications` and `Local network`, compact and
//     wide (the fifth row `localNetwork` is issue #494).
//
// Runs over the BUILT ui/dist through the `?route=…&fixture=…` harness. The
// harness sits outside ui/src, so the token lint does not scan it — it still
// carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const PHONE = { width: 390, height: 844 } as const;
const WIDE = { width: 1440, height: 900 } as const;

async function assertNoViolations(page: Page, label: string): Promise<void> {
  const violations = await collectLayoutViolations(page);
  if (violations.length > 0) throw new Error(formatViolations(label, violations));
}

test("compact 390: the pair surface states both capability rows from the diagnostics matrix", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=pair-no-ble");
  const screen = page.locator("sb-screen-pair");
  const ble = screen.locator('[data-capability="ble"]');
  const ant = screen.locator('[data-capability="ant"]');
  await expect(ble).toContainText("BLE");
  await expect(ble).toContainText("Not available on this device");
  await expect(ble).toHaveAttribute("data-state", "unavailable");
  await expect(ant).toContainText("ANT+");
  await expect(ant).toContainText("Available");
  await expect(ant).toHaveAttribute("data-state", "idle");
  const primary = screen.locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary");
  expect(await primary.isDisabled()).toBe(true);
  await assertNoViolations(page, "capabilities pair compact 390");
});

test("compact 390: the Settings Devices card states BLE from the diagnostics matrix, not devices_state", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=settings&fixture=pair-no-ble");
  const card = page.locator(".sb-screen-settings__devices");
  await expect(card).toBeVisible();
  await expect(card.locator(".sb-settings-card__number")).toHaveText(
    "BLE not available on this device"
  );
  await expect(card).toHaveAttribute("muted", "");
  await assertNoViolations(page, "capabilities settings compact 390");
});

test("wide 1440: the wide pair composition and the Settings Devices card state the same matrix", async ({
  page
}) => {
  await page.setViewportSize(WIDE);
  await page.goto("/?route=pair&fixture=pair-no-ble");
  const pair = page.locator("sb-laptop-shell sb-screen-pair");
  await expect(pair.locator('[data-capability="ble"]')).toContainText(
    "Not available on this device"
  );
  await expect(pair.locator('[data-capability="ant"]')).toContainText("Available");
  await assertNoViolations(page, "capabilities pair wide 1440");

  await page.goto("/?route=settings&fixture=pair-no-ble");
  const card = page.locator("sb-laptop-shell .sb-screen-settings__devices");
  await expect(card).toBeVisible();
  await expect(card.locator(".sb-settings-card__number")).toHaveText(
    "BLE not available on this device"
  );
  await expect(card).toHaveAttribute("muted", "");
  await assertNoViolations(page, "capabilities settings wide 1440");
});

test("compact 390 and wide 1440: diagnostics prints the five capability rows including background recording, notifications and the local network", async ({
  page
}) => {
  for (const viewport of [PHONE, WIDE]) {
    await page.setViewportSize(viewport);
    await page.goto("/?route=diagnostics&fixture=default");
    const caps = page.locator("sb-screen-diagnostics .sb-screen-diagnostics__cap");
    await expect(caps).toHaveCount(5);
    await expect(caps.locator(".sb-screen-diagnostics__cap-label")).toHaveText([
      "BLE",
      "ANT+",
      "Background recording",
      "Notifications",
      "Local network"
    ]);
    await expect(caps.locator(".sb-screen-diagnostics__cap-state")).toHaveText([
      "Available",
      "Not on this device",
      "Not on this device",
      "Allowed",
      "Allowed"
    ]);
  }
});

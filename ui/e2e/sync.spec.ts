// UI-37 — the Sync screen (L10 Sync wide / 12 Sync compact) in the browser
// harness over the BUILT ui/dist (`?route=sync&fixture=default`):
//   - compact at 390 px: the ScreenHeaderPhone `Sync` with the `⟳` Sync now
//     action, the aggregate state line, the destination line (`Intervals.icu`,
//     state word, `synced HH:MM`), ONE `Ride upload` switch row (Q49 = a), the
//     QUEUE section with its row, chip and meta, and no Disconnect control
//     (UI-41 owns it);
//   - the switch press runs through the fixture transport with no console
//     error;
//   - wide at 1440 px: the LaptopShell header carries `Sync` + the aggregate
//     state line as subtitle + the `Sync now` text action, the phone header
//     is absent, the phone state line is hidden and the laptop queue row takes
//     the 56 px master height;
//   - the NFR-63 three conditions hold in both compositions (the six-width
//     gate for the route also runs in e2e/smoke.spec.ts).
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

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

async function assertNoViolations(page: Page, label: string): Promise<void> {
  const violations = await collectLayoutViolations(page);
  if (violations.length > 0) throw new Error(formatViolations(label, violations));
}

test("compact 390: the 12 Sync screen renders the destination, one switch row and the queue", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "compact");
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Sync");

  // The header action is the `⟳` slot with the accessible name `Sync now`.
  const action = screen.locator(".sb-screen-header-phone__action");
  await expect(action).toBeVisible();
  await expect(action).toHaveAttribute("aria-label", "Sync now");
  await expect(action).toHaveText("⟳");

  // The aggregate state line under the header.
  await expect(screen.locator(".sb-screen-sync__state-line")).toHaveText("1 waiting");

  // The destination line: Intervals.icu, the state word, `synced HH:MM`.
  await expect(screen.locator(".sb-screen-sync__destination-name")).toHaveText("Intervals.icu");
  await expect(screen.locator(".sb-screen-sync__destination-state")).toHaveText("Queued");
  await expect(screen.locator(".sb-screen-sync__destination-synced")).toHaveText(
    /^synced \d{2}:\d{2}$/
  );

  // Q49 = a: one switch row, Ride upload, on in the default fixture.
  const toggles = screen.locator("sb-toggle-row");
  await expect(toggles).toHaveCount(1);
  await expect(toggles.locator(".sb-toggle-row__label")).toHaveText("Ride upload");
  const control = toggles.locator("sb-switch .sb-switch__control");
  await expect(control).toHaveAttribute("role", "switch");
  await expect(control).toHaveAttribute("aria-checked", "true");
  const switchBox = await control.boundingBox();
  if (switchBox === null) throw new Error("switch has no box");
  expect(Math.round(switchBox.width)).toBeGreaterThanOrEqual(44);
  expect(Math.round(switchBox.height)).toBeGreaterThanOrEqual(44);

  // The QUEUE section: overline, one row with its label, meta and chip.
  await expect(screen.locator(".sb-screen-sync__queue-label")).toHaveText("Queue");
  const rows = screen.locator("sb-queue-row");
  await expect(rows).toHaveCount(1);
  await expect(rows.locator(".sb-queue-row__label")).toHaveText("Sweet Spot 60");
  const meta = rows.locator(".sb-queue-row__meta");
  await expect(meta).toContainText("HTTP 429");
  await expect(meta).toContainText(/next attempt \d{2}:\d{2}/);
  await expect(meta).toContainText("2 attempts");
  await expect(rows.locator(".sb-sync-state-chip__label")).toHaveText("Queued");

  // No Disconnect control in this card's DOM (UI-41 owns it).
  await expect(screen).not.toContainText("Disconnect");

  await assertNoViolations(page, "sync compact 390");
  expect(errors).toEqual([]);
});

test("compact 390: pressing the switch runs through the fixture transport with no console error", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");
  await expect(page.locator("sb-screen-sync sb-toggle-row")).toHaveCount(1);

  await page.locator("sb-screen-sync sb-switch .sb-switch__control").click();
  // The fixture answers statically (the harness does not advance state), so
  // the switch keeps the fixture's `rideUpload: true` — the press only has to
  // pass through the transport without an error.
  await expect(page.locator("sb-screen-sync sb-switch .sb-switch__control")).toHaveAttribute(
    "aria-checked",
    "true"
  );
  await expect(page.locator("sb-screen-sync .sb-screen-sync__action-error")).toBeHidden();
  await assertNoViolations(page, "sync compact 390 after toggle");
  expect(errors).toEqual([]);
});

test("wide 1440: the LaptopShell header carries Sync, the state subtitle and Sync now", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=sync&fixture=default");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "wide");
  await expect(screen.locator("sb-screen-header-phone")).toHaveCount(0);
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Sync");
  await expect(page.locator("sb-laptop-shell .sb-screen-header__subtitle")).toHaveText(
    "1 waiting"
  );
  await expect(page.locator("sb-laptop-shell .sb-screen-header__action")).toHaveText("Sync now");

  // The phone body state line is hidden in the wide composition.
  await expect(screen.locator(".sb-screen-sync__state-line")).toBeHidden();

  // The laptop queue row takes the master's 56 px height and the body caps at
  // the 1152 content column.
  const row = screen.locator("sb-queue-row").first();
  const rowBox = await row.boundingBox();
  if (rowBox === null) throw new Error("queue row has no box");
  expect(Math.round(rowBox.height)).toBe(56);
  const bodyBox = await screen.locator(".sb-screen-sync__body").boundingBox();
  if (bodyBox === null) throw new Error("body has no box");
  expect(Math.round(bodyBox.width)).toBeLessThanOrEqual(1152);

  // The shell header's Sync now action runs through the shell to the screen.
  await page.locator("sb-laptop-shell .sb-screen-header__action").click();
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();

  await assertNoViolations(page, "sync wide 1440");
  expect(errors).toEqual([]);
});

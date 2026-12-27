// #455 — one section per provider in the browser harness over the BUILT ui/dist
// (`?route=sync&fixture=default`, all three providers connected):
//   - compact 390: the three provider sections carry their own credential line,
//     their own options and their own Disconnect; the screen carries no global
//     footer bar any more;
//   - compact 390: Strava's `Replace token` opens the Strava dialog, saves the
//     typed token (`set_credential { destination: "strava", apiKey }`) and the
//     harness's accepted probe lands in Strava's own row — no key character in
//     the page;
//   - compact 390: Disconnect of Garmin Connect opens the sheet scoped to it
//     and clears only its key; Intervals.icu and Strava keep their masks and
//     their Disconnect buttons;
//   - the NFR-63 layout gate reports no violations on the way.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Locator, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const PHONE = { width: 390, height: 844 } as const;

function section(page: Page, destination: string): Locator {
  return page.locator(`section.sb-screen-sync__provider[data-destination="${destination}"]`);
}

async function assertNoViolations(page: Page, label: string): Promise<void> {
  const violations = await collectLayoutViolations(page);
  if (violations.length > 0) throw new Error(formatViolations(label, violations));
}

test("compact 390: every provider owns its credential line, options and Disconnect (#455)", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");
  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  await expect(screen.locator("section.sb-screen-sync__provider")).toHaveCount(3);
  expect(await page.locator(".sb-screen-sync__footer").count()).toBe(0);

  // Intervals.icu: API key line, ATHLETE VALUES, the Ride upload switch.
  const intervals = section(page, "intervals");
  await expect(intervals.locator(".sb-screen-sync__credential-label")).toHaveText("API key");
  await expect(intervals.locator(".sb-screen-sync__credential-value")).toHaveText("••••");
  await expect(intervals.locator(".sb-screen-sync__credential-action")).toHaveText("Replace key");
  await expect(intervals.locator(".sb-screen-sync__athlete")).toBeVisible();
  await expect(intervals.locator("sb-toggle-row")).toHaveCount(1);
  await expect(intervals.locator(".sb-screen-sync__disconnect")).toBeVisible();
  await expect(intervals.locator(".sb-screen-sync__field-mapping")).toHaveCount(0);

  // Strava: OAuth access token line and the Field mapping entry, nothing else.
  const strava = section(page, "strava");
  await expect(strava.locator(".sb-screen-sync__credential-label")).toHaveText(
    "OAuth access token"
  );
  await expect(strava.locator(".sb-screen-sync__credential-action")).toHaveText("Replace token");
  await expect(strava.locator(".sb-screen-sync__field-mapping")).toHaveText(
    "Field mapping · Strava · 3 of 4"
  );
  await expect(strava.locator("sb-toggle-row")).toHaveCount(0);

  // Garmin Connect: Personal API key line and the pull-only identity line.
  const garmin = section(page, "garmin");
  await expect(garmin.locator(".sb-screen-sync__credential-label")).toHaveText(
    "Personal API key"
  );
  await expect(garmin.locator(".sb-screen-sync__destination-synced")).toHaveText(
    "Pull-only · JSON, FIT"
  );
  await expect(garmin.locator("sb-toggle-row")).toHaveCount(0);
  await expect(garmin.locator(".sb-screen-sync__disconnect")).toBeVisible();
  await assertNoViolations(page, "sync per-provider sections 390");
});

test("compact 390: Strava's Replace token saves and probes its own token (#455)", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");
  const screen = page.locator("sb-screen-sync");
  const strava = section(page, "strava");

  await strava.locator(".sb-screen-sync__credential-action").click();
  const dialog = screen.locator("sb-credential-dialog");
  await expect(dialog.locator("sb-dialog-shell")).toBeVisible();
  await expect(dialog.locator(".sb-dialog-form__title")).toHaveText("Strava access token");
  // Strava's dialog carries no `Turn sync off` (there is no upload switch).
  await expect(dialog.locator("sb-button-secondary")).toBeHidden();

  await dialog.locator("sb-button-primary").click();
  const field = dialog.locator(".sb-credential-dialog__field");
  await expect(field).toBeVisible();
  await expect(field).toHaveAttribute("type", "password");
  await field.fill("strava-token-9f3c");
  await dialog.locator("sb-button-primary").click();

  await expect(screen.locator("sb-credential-dialog")).toHaveCount(0);
  await expect(strava.locator(".sb-screen-sync__credential-value")).toHaveText("••••");
  await expect(strava.locator(".sb-screen-sync__credential-action")).toHaveText("Replace token");
  const state = strava.locator(".sb-screen-sync__destination-state");
  await expect(state).toHaveText("Synced");
  await expect(state).toHaveAttribute("data-tone", "success");
  expect(await screen.innerHTML()).not.toContain("strava-token-9f3c");
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();
  await assertNoViolations(page, "sync strava connected 390");
});

test("compact 390: Disconnect of Garmin Connect clears only its key (#455)", async ({ page }) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");
  const screen = page.locator("sb-screen-sync");
  const garmin = section(page, "garmin");

  await garmin.locator(".sb-screen-sync__disconnect").click();
  const sheet = screen.locator("sb-disconnect-sheet");
  await expect(sheet.locator("sb-dialog-shell")).toBeVisible();
  await expect(sheet.locator(".sb-dialog-form__title")).toHaveText("Disconnect Garmin Connect?");
  await expect(sheet.locator(".sb-disconnect-sheet__footnote")).toContainText(
    "Garmin Connect personal API key"
  );
  await sheet.locator("sb-button-secondary").click();

  await expect(screen.locator("sb-disconnect-sheet")).toHaveCount(0);
  await expect(garmin.locator(".sb-screen-sync__credential-value")).toHaveText("No key saved");
  await expect(garmin.locator(".sb-screen-sync__credential-action")).toHaveText("Save key");
  await expect(garmin.locator(".sb-screen-sync__disconnect")).toBeHidden();
  // The two other providers keep their masks and their Disconnect buttons.
  await expect(section(page, "intervals").locator(".sb-screen-sync__credential-value")).toHaveText(
    "••••"
  );
  await expect(section(page, "strava").locator(".sb-screen-sync__credential-value")).toHaveText(
    "••••"
  );
  await expect(section(page, "intervals").locator(".sb-screen-sync__disconnect")).toBeVisible();
  await expect(section(page, "strava").locator(".sb-screen-sync__disconnect")).toBeVisible();
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();
  await assertNoViolations(page, "sync after garmin disconnect 390");
});

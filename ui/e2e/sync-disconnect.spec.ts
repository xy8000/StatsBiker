// UI-41 — the Disconnect sheet in the browser harness over the BUILT ui/dist
// (`?route=sync&fixture=sync-sheets`, whose status reads `queuedCount: 3`,
// `conflictCount: 1` and two queue rows — a conflict row `ride-7f3a` and a
// failed row `ride-9c2b`):
//   - compact 390: the `Disconnect · 3 rides unsynced` button opens the sheet
//     with the fate-of-the-data body, the three fact rows (`Rides still
//     pending` 3 / `In conflict` 1 / `Retry pending automatically` on), the
//     footnote and the two actions `Disconnect` (secondary, danger) /
//     `Keep connected` (primary, brand); `Keep connected` closes it and
//     changes nothing on the screen behind it;
//   - compact 390: `Disconnect` calls the core's `disconnect` command and
//     closes the sheet on the fixture's answer — the credential line reads
//     `No key saved`, the `Ride upload` switch is off and the two queue rows
//     stay (Q42 = a: queue and rides stay, the key is gone, the switches are
//     off);
//   - Escape closes the sheet without sending anything;
//   - wide 1440: the same sheet over the LaptopShell composition with the
//     200 px wide button and every control at the 44 px floor;
//   - the NFR-63 layout gate reports no violations with the sheet open.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Locator, type Page } from "@playwright/test";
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

/** Every control inside the locator meets the 44 px target floor in both axes. */
async function assertControlsAtFloor(controls: Locator, label: string): Promise<void> {
  const boxes = await controls.evaluateAll((nodes) =>
    nodes.map((node) => {
      const rect = node.getBoundingClientRect();
      return { width: Math.round(rect.width), height: Math.round(rect.height) };
    })
  );
  expect(boxes.length, `${label}: no control found`).toBeGreaterThan(0);
  for (const box of boxes) {
    expect(box.width, `${label}: control width`).toBeGreaterThanOrEqual(44);
    expect(box.height, `${label}: control height`).toBeGreaterThanOrEqual(44);
  }
}

async function openSheet(page: Page): Promise<Locator> {
  const screen = page.locator("sb-screen-sync");
  // #455: every provider owns its Disconnect — open the Intervals.icu one
  // (the sheet's counts below are the Intervals.icu counts of the set).
  await screen
    .locator('section.sb-screen-sync__provider[data-destination="intervals"] .sb-screen-sync__disconnect')
    .click();
  const sheet = screen.locator("sb-disconnect-sheet");
  await expect(sheet.locator(".sb-dialog-form")).toBeVisible();
  return sheet;
}

test("compact 390: the Disconnect button opens the sheet with both counts and Keep connected changes nothing", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=sync-sheets");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "compact");
  const intervals = screen.locator(
    'section.sb-screen-sync__provider[data-destination="intervals"]'
  );
  const button = intervals.locator(".sb-screen-sync__disconnect");
  await expect(button).toHaveText("Disconnect · 3 rides unsynced");
  await expect(screen.locator("sb-disconnect-sheet")).toHaveCount(0);
  await assertControlsAtFloor(button, "disconnect button compact");

  const sheet = await openSheet(page);
  await expect(sheet.locator(".sb-dialog-form__title")).toHaveText("Disconnect Intervals.icu?");
  await expect(sheet.locator(".sb-dialog-form__body")).toHaveText(
    "3 rides are not uploaded yet. They stay on this device as local only and upload when the queue runs again. Nothing is deleted."
  );
  const rows = sheet.locator(".sb-disconnect-sheet__row");
  await expect(rows).toHaveCount(3);
  await expect(rows.locator(".sb-disconnect-sheet__row-label")).toHaveText([
    "Rides still pending",
    "In conflict",
    "Retry pending automatically"
  ]);
  await expect(rows.locator(".sb-disconnect-sheet__row-value")).toHaveText(["3", "1", "on"]);
  await expect(sheet.locator(".sb-disconnect-sheet__footnote")).toHaveText(
    "Disconnecting removes only the Intervals.icu API key and its switches; the queue and every ride stay. Reconnecting needs the API key again."
  );

  const actions = sheet.locator(".sb-dialog-form__actions > *");
  await expect(actions).toHaveCount(2);
  await expect(actions.nth(0)).toHaveText("Disconnect");
  await expect(actions.nth(1)).toHaveText("Keep connected");
  await assertControlsAtFloor(
    sheet.locator("sb-button-primary, sb-button-secondary, .sb-dialog-form__close"),
    "disconnect sheet compact"
  );
  await assertNoViolations(page, "sync disconnect sheet compact 390");

  // Keep connected closes the sheet and changes nothing on the screen behind.
  await sheet.locator("sb-button-primary").click();
  await expect(screen.locator("sb-disconnect-sheet")).toHaveCount(0);
  await expect(intervals.locator(".sb-screen-sync__credential-value")).toHaveText("••••");
  await expect(screen.locator("sb-switch .sb-switch__control")).toHaveAttribute(
    "aria-checked",
    "true"
  );
  await expect(screen.locator("sb-queue-row[data-ride-id]")).toHaveCount(2);
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();

  // Escape closes the sheet without sending anything.
  const reopened = await openSheet(page);
  await expect(reopened.locator("sb-dialog-shell")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(screen.locator("sb-disconnect-sheet")).toHaveCount(0);
  await expect(intervals.locator(".sb-screen-sync__credential-value")).toHaveText("••••");

  expect(errors).toEqual([]);
});

test("compact 390: Disconnect calls the command, clears the key and turns the switch off while the queue stays", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=sync-sheets");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  const intervals = screen.locator(
    'section.sb-screen-sync__provider[data-destination="intervals"]'
  );
  const sheet = await openSheet(page);

  // Disconnect is the secondary action (toned danger by the stylesheet); the
  // fixture transport answers the cleared status: credential `none`, all four
  // switches off, the queue rows and counts kept (Q42 = a).
  await sheet.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-disconnect-sheet")).toHaveCount(0);
  await expect(intervals.locator(".sb-screen-sync__credential-value")).toHaveText("No key saved");
  await expect(intervals.locator(".sb-screen-sync__credential-action")).toHaveText("Save key");
  await expect(screen.locator("sb-switch .sb-switch__control")).toHaveAttribute(
    "aria-checked",
    "false"
  );
  // The two queue rows stay; the Intervals.icu Disconnect keeps its count and
  // hides because the provider holds no credential any more — the other
  // providers keep theirs (#455).
  await expect(screen.locator("sb-queue-row[data-ride-id]")).toHaveCount(2);
  const intervalsDisconnect = intervals.locator(".sb-screen-sync__disconnect");
  await expect(intervalsDisconnect).toHaveText("Disconnect · 3 rides unsynced");
  await expect(intervalsDisconnect).toBeHidden();
  await expect(
    screen.locator(
      'section.sb-screen-sync__provider[data-destination="strava"] .sb-screen-sync__credential-value'
    )
  ).toHaveText("No key saved");
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();
  await assertNoViolations(page, "sync after disconnect compact 390");

  expect(errors).toEqual([]);
});

test("wide 1440: the Disconnect sheet sits over the LaptopShell with the 200 px button at 44 px", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=sync&fixture=sync-sheets");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "wide");
  const intervals = screen.locator(
    'section.sb-screen-sync__provider[data-destination="intervals"]'
  );
  const button = intervals.locator(".sb-screen-sync__disconnect");
  await expect(button).toHaveText("Disconnect · 3 rides unsynced");
  const buttonBox = await button.boundingBox();
  if (buttonBox === null) throw new Error("disconnect button has no box");
  expect(Math.round(buttonBox.width)).toBeGreaterThanOrEqual(200);
  expect(Math.round(buttonBox.height)).toBeGreaterThanOrEqual(44);

  const sheet = await openSheet(page);
  await expect(sheet.locator(".sb-dialog-form__title")).toHaveText("Disconnect Intervals.icu?");
  await expect(sheet.locator(".sb-disconnect-sheet__row-value")).toHaveText(["3", "1", "on"]);
  await assertControlsAtFloor(
    sheet.locator("sb-button-primary, sb-button-secondary, .sb-dialog-form__close"),
    "disconnect sheet wide"
  );
  await assertNoViolations(page, "sync disconnect sheet wide 1440");

  await sheet.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-disconnect-sheet")).toHaveCount(0);
  await expect(intervals.locator(".sb-screen-sync__credential-value")).toHaveText("No key saved");
  await expect(screen.locator("sb-queue-row[data-ride-id]")).toHaveCount(2);

  expect(errors).toEqual([]);
});

test("compact 390: Disconnect reached from the Settings Sync card clears the card on the way back (issue 344)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=sync-sheets");
  await page.locator("sb-screen-home .sb-screen-header-phone__action").click();
  const settings = page.locator("sb-screen-settings");
  await expect(settings).toBeVisible();

  // Settings reads the set's saved record: the Sync card is the entry, one
  // line per destination (issue 456) — only Intervals.icu has a key in this
  // fixture, the other two read `No key saved`.
  const card = settings.locator(".sb-screen-settings__sync");
  await expect(card.locator(".sb-settings-card__line")).toHaveCount(3);
  await expect(
    card.locator('.sb-settings-card__line[data-destination="intervals"]')
  ).toHaveText("Intervals.icu · ••••");
  await expect(card.locator('.sb-settings-card__line[data-destination="strava"]')).toHaveText(
    "Strava · No key saved"
  );
  await expect(card.locator('.sb-settings-card__line[data-destination="garmin"]')).toHaveText(
    "Garmin Connect · No key saved"
  );
  await expect(card.locator(".sb-settings-card__value")).toHaveAttribute(
    "data-credential-state",
    "saved"
  );
  await expect(card).not.toHaveAttribute("muted", "");
  await expect(card.locator("sb-button-secondary")).toHaveAttribute("label", "Manage…");
  await card.locator("sb-button-secondary").click();

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  const intervals = screen.locator(
    'section.sb-screen-sync__provider[data-destination="intervals"]'
  );
  const sheet = await openSheet(page);
  await sheet.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-disconnect-sheet")).toHaveCount(0);
  await expect(intervals.locator(".sb-screen-sync__credential-value")).toHaveText("No key saved");

  // Back to Settings: the card re-read `sync_status()` and shows the cleared
  // credential records — one line per destination, all three `No key saved`,
  // muted, `Connect…` — and the entry still routes into Sync.
  await screen.locator("sb-screen-header-phone .sb-screen-header-phone__back").click();
  await expect(settings).toBeVisible();
  await expect(card.locator(".sb-settings-card__line")).toHaveCount(3);
  await expect(
    card.locator('.sb-settings-card__line[data-destination="intervals"]')
  ).toHaveText("Intervals.icu · No key saved");
  await expect(card.locator('.sb-settings-card__line[data-destination="strava"]')).toHaveText(
    "Strava · No key saved"
  );
  await expect(card.locator('.sb-settings-card__line[data-destination="garmin"]')).toHaveText(
    "Garmin Connect · No key saved"
  );
  await expect(card.locator(".sb-settings-card__value")).toHaveAttribute(
    "data-credential-state",
    "none"
  );
  await expect(card).toHaveAttribute("muted", "");
  await expect(card.locator("sb-button-secondary")).toHaveAttribute("label", "Connect…");
  await card.locator("sb-button-secondary").click();
  await expect(screen).toBeVisible();
  await expect(intervals.locator(".sb-screen-sync__credential-value")).toHaveText("No key saved");
  await assertNoViolations(page, "settings sync card after disconnect 390");

  expect(errors).toEqual([]);
});

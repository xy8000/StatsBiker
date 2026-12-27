// UI-49 — the ATHLETE VALUES control, the proposal dialog and the Garmin
// Connect destination tile in the browser harness over the BUILT ui/dist
// (`?route=sync&fixture=default`):
//   - compact 390: the ATHLETE VALUES block renders from `sync_status` — the
//     overline, the three-way control with `Download` active (the requirement
//     governs over the frame's `Two-way` active, plan §6 item 1), the athlete
//     record line `FTP 250 W · Local · HH:MM` — every segment on the 44 px
//     floor; the proposal entry row `Intervals.icu proposes FTP 270 W ·
//     Review ›` opens the proposal dialog with the proposed value, the meta
//     line and both sides of the conflict statement (NFR-45); `Accept` runs
//     `accept_athlete_value_proposal` (the fixture transport remembers it)
//     and the record line reads the accepted value;
//   - compact 390: after a reload `Decline` runs `decline_athlete_value_proposal`
//     and the stored 250 W stays; the dialog shows no console error;
//   - compact 390: the `Garmin Connect` tile renders its state word and the
//     `Pull-only · JSON, FIT` identity line, and its queue row carries the
//     last import run's counts;
//   - wide 1440: the same screen over the LaptopShell composition, the tile at
//     the laptop master's 56 px, the control on the floor and the dialog open
//     with no layout violation.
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

function directionButtons(screen: Locator): Locator {
  return screen.locator(".sb-screen-sync__athlete sb-segmented-control-three button");
}

test("compact 390: the ATHLETE VALUES control renders, the proposal dialog accepts, the Garmin tile reads Pull-only", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "compact");

  // The ATHLETE VALUES block: overline, three-way control, record line.
  const block = screen.locator(".sb-screen-sync__athlete");
  await expect(block).toBeVisible();
  await expect(block.locator("sb-section-label")).toHaveText("Athlete values");
  const segments = directionButtons(screen);
  await expect(segments).toHaveCount(3);
  await expect(segments).toHaveText(["Off", "Download", "Two-way"]);
  await expect(segments.nth(1)).toHaveAttribute("aria-pressed", "true");
  await expect(segments.nth(0)).toHaveAttribute("aria-pressed", "false");
  await expect(segments.nth(2)).toHaveAttribute("aria-pressed", "false");
  await expect(screen.locator(".sb-screen-sync__athlete-record")).toHaveText(
    /^FTP 250 W · Local · \d{2}:\d{2}$/
  );
  await assertControlsAtFloor(segments, "athlete values control compact");

  // The proposal entry row opens the dialog with the conflict statement.
  const entry = screen.locator(".sb-screen-sync__proposal");
  await expect(entry).toBeVisible();
  await expect(entry).toHaveText("Intervals.icu proposes FTP 270 W · Review ›");
  await assertControlsAtFloor(entry, "proposal entry row compact");
  await expect(screen.locator("sb-athlete-value-dialog")).toHaveCount(0);

  await entry.click();
  const dialog = screen.locator("sb-athlete-value-dialog");
  await expect(dialog.locator("sb-dialog-form")).toBeVisible();
  await expect(dialog.locator(".sb-dialog-form__title")).toHaveText("Athlete value proposal");
  await expect(dialog.locator("sb-section-label")).toHaveText("Intervals.icu · Proposed value");
  await expect(dialog.locator(".sb-athlete-value-dialog__value")).toHaveText("270 W");
  await expect(dialog.locator(".sb-athlete-value-dialog__meta")).toHaveText(
    /^Source Intervals\.icu · fetched \d{2}:\d{2} · updated \d{2}:\d{2}$/
  );
  const sides = dialog.locator(".sb-athlete-value-dialog__side-value");
  await expect(sides).toHaveCount(2);
  await expect(sides.nth(0)).toHaveText(/^250 W · Local · \d{2}:\d{2}$/);
  await expect(sides.nth(1)).toHaveText(/^270 W · updated \d{2}:\d{2}$/);
  await expect(dialog.locator(".sb-athlete-value-dialog__statement").nth(0)).toHaveText(
    "The remote value is newer."
  );
  await expect(dialog.locator(".sb-athlete-value-dialog__statement").nth(1)).toHaveText(
    "The local value stays until you accept."
  );
  await expect(dialog.locator(".sb-athlete-value-dialog__note")).toHaveText(
    "Accepting writes this value as your FTP. It applies from the next segment boundary."
  );
  await assertControlsAtFloor(
    dialog.locator("sb-button-primary, sb-button-secondary"),
    "proposal dialog compact"
  );
  await assertNoViolations(page, "sync athlete proposal dialog compact 390");

  // Accept: the fixture transport applies the proposal — the record line
  // names the accepted value and the destination, the entry row is gone.
  await dialog.locator("sb-button-primary").click();
  await expect(screen.locator("sb-athlete-value-dialog")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-sync__athlete-record")).toHaveText(
    /^FTP 270 W · Intervals\.icu · \d{2}:\d{2}$/
  );
  await expect(screen.locator(".sb-screen-sync__proposal")).toBeHidden();
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();

  // The Garmin Connect tile and its queue row.
  const garmin = screen.locator(
    'section.sb-screen-sync__provider[data-destination="garmin"]'
  );
  await expect(garmin).toBeVisible();
  await expect(garmin.locator(".sb-screen-sync__destination-name")).toHaveText("Garmin Connect");
  await expect(garmin.locator(".sb-screen-sync__destination-state")).toHaveText("Synced");
  await expect(garmin.locator(".sb-screen-sync__destination-synced")).toHaveText(
    "Pull-only · JSON, FIT"
  );
  const garminRow = screen.locator("sb-queue-row.sb-screen-sync__garmin-row");
  await expect(garminRow).toHaveCount(1);
  await expect(garminRow.locator(".sb-queue-row__label")).toHaveText("Garmin Connect");
  await expect(garminRow.locator(".sb-queue-row__meta")).toHaveText(
    /^2 imported · 1 duplicate · last import \d{2}:\d{2}$/
  );
  await expect(garminRow.locator(".sb-sync-state-chip__label")).toHaveText("Synced");
  await assertNoViolations(page, "sync athlete values compact 390");
  expect(errors).toEqual([]);
});

test("compact 390: Decline closes the proposal dialog and keeps the stored value", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");

  const screen = page.locator("sb-screen-sync");
  await screen.locator(".sb-screen-sync__proposal").click();
  const dialog = screen.locator("sb-athlete-value-dialog");
  await expect(dialog.locator("sb-dialog-form")).toBeVisible();

  await dialog.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-athlete-value-dialog")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-sync__athlete-record")).toHaveText(
    /^FTP 250 W · Local · \d{2}:\d{2}$/
  );
  await expect(screen.locator(".sb-screen-sync__proposal")).toBeHidden();
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();
  expect(errors).toEqual([]);
});

test("wide 1440: the athlete values block, the proposal dialog and the Garmin tile ride over the LaptopShell", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=sync&fixture=default");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "wide");

  const block = screen.locator(".sb-screen-sync__athlete");
  await expect(block).toBeVisible();
  const segments = directionButtons(screen);
  await expect(segments).toHaveCount(3);
  await expect(segments.nth(1)).toHaveAttribute("aria-pressed", "true");
  await assertControlsAtFloor(segments, "athlete values control wide");

  const garmin = screen.locator(
    'section.sb-screen-sync__provider[data-destination="garmin"]'
  );
  await expect(garmin).toBeVisible();
  await expect(garmin.locator(".sb-screen-sync__destination-synced")).toHaveText(
    "Pull-only · JSON, FIT"
  );
  const garminBox = await garmin.boundingBox();
  if (garminBox === null) throw new Error("garmin tile has no box");
  expect(Math.round(garminBox.height)).toBeGreaterThanOrEqual(56);

  const entry = screen.locator(".sb-screen-sync__proposal");
  await expect(entry).toHaveText("Intervals.icu proposes FTP 270 W · Review ›");
  await entry.click();
  const dialog = screen.locator("sb-athlete-value-dialog");
  await expect(dialog.locator("sb-dialog-form")).toBeVisible();
  await expect(dialog.locator(".sb-athlete-value-dialog__value")).toHaveText("270 W");
  await assertControlsAtFloor(
    dialog.locator("sb-button-primary, sb-button-secondary"),
    "proposal dialog wide"
  );
  await assertNoViolations(page, "sync athlete proposal dialog wide 1440");

  await dialog.locator(".sb-dialog-form__close").click();
  await expect(screen.locator("sb-athlete-value-dialog")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-sync__athlete-record")).toHaveText(
    /^FTP 250 W · Local · \d{2}:\d{2}$/
  );
  await assertNoViolations(page, "sync athlete values wide 1440");
  expect(errors).toEqual([]);
});

// UI-40 — the conflict sheet and the upload-failed retry-and-repair sheet in
// the browser harness over the BUILT ui/dist (`?route=sync&fixture=sync-sheets`,
// the fixture set whose status carries a `conflict` row `ride-7f3a` and a
// `failed` row `ride-9c2b` — HTTP 429, 4 attempts, 3 rides waiting):
//   - compact 390: the conflict row opens the sheet with the golden
//     `sync_conflict` record (reason, the differing `name` row, local and
//     remote value, consequence line) and `Keep local` / `Keep remote` /
//     `Detach`; `Keep local` sends `resolve_conflict` and closes the sheet;
//   - compact 390: the failed row opens the sheet with `HTTP 429 · next attempt
//     HH:MM (in …)`, `Attempts 4`, `3 rides waiting`, the repair footnote, no
//     progress bar, `Retry now` (`sync_now`) and `Repair` (`repair_ride`),
//     each closing the sheet;
//   - wide 1440: the same two sheets over the LaptopShell composition with
//     every control at the 44 px floor (the analysis density lifts them);
//   - the NFR-63 layout gate reports no violations with a sheet open.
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

async function openConflict(page: Page): Promise<void> {
  await page.locator("sb-screen-sync sb-queue-row[data-ride-id='ride-7f3a']").click();
  await expect(page.locator("sb-screen-sync sb-conflict-sheet .sb-dialog-form")).toBeVisible();
}

async function openFailed(page: Page): Promise<void> {
  await page.locator("sb-screen-sync sb-queue-row[data-ride-id='ride-9c2b']").click();
  await expect(page.locator("sb-screen-sync sb-upload-failed-sheet .sb-dialog-form")).toBeVisible();
}

test("compact 390: the conflict row opens the sheet and Keep local closes it", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=sync-sheets");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "compact");
  await expect(screen.locator("sb-queue-row")).toHaveCount(2);

  const conflictRow = screen.locator("sb-queue-row[data-ride-id='ride-7f3a']");
  await expect(conflictRow).toHaveAttribute("role", "button");
  await expect(conflictRow.locator(".sb-queue-row__meta")).toContainText("open ›");
  // No sheet exists before the row is pressed.
  await expect(screen.locator("sb-conflict-sheet")).toHaveCount(0);
  await expect(screen.locator("sb-upload-failed-sheet")).toHaveCount(0);

  await openConflict(page);
  const sheet = screen.locator("sb-conflict-sheet");
  await expect(sheet.locator(".sb-dialog-form__title")).toHaveText("Sync conflict");
  await expect(sheet.locator(".sb-conflict-sheet__reason")).toHaveText(
    "The copy at Intervals.icu was edited"
  );
  const fields = sheet.locator(".sb-conflict-sheet__field");
  await expect(fields).toHaveCount(1);
  await expect(fields.locator(".sb-conflict-sheet__field-name")).toHaveText("name");
  await expect(fields.locator(".sb-conflict-sheet__field-local")).toHaveText("Sweet Spot 60");
  await expect(fields.locator(".sb-conflict-sheet__field-remote")).toHaveText("Sweet Spot");
  await expect(sheet.locator(".sb-conflict-sheet__consequence")).toHaveText(
    "The choice is written to the audit log."
  );
  const actions = sheet.locator(".sb-dialog-form__actions > *");
  await expect(actions).toHaveCount(2);
  await expect(actions.nth(0)).toHaveText("Keep remote");
  await expect(actions.nth(1)).toHaveText("Keep local");
  await expect(sheet.locator(".sb-conflict-sheet__detach")).toHaveText(
    "Detach — keep the ride local, stop syncing it"
  );

  await assertControlsAtFloor(
    sheet.locator("sb-button-primary, sb-button-secondary, .sb-conflict-sheet__detach"),
    "conflict compact"
  );
  await assertNoViolations(page, "sync conflict sheet compact 390");

  await sheet.locator("sb-button-primary").click();
  // The fixture answers resolve_conflict with the static status: the sheet
  // closes on the core's answer and the screen renders it again.
  await expect(screen.locator("sb-conflict-sheet")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();

  // Reopen and close with the quiet Detach action.
  await openConflict(page);
  await screen.locator("sb-conflict-sheet .sb-conflict-sheet__detach").click();
  await expect(screen.locator("sb-conflict-sheet")).toHaveCount(0);

  expect(errors).toEqual([]);
});

test("compact 390: the failed row opens the retry-and-repair sheet without a progress bar", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=sync-sheets");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  const failedRow = screen.locator("sb-queue-row[data-ride-id='ride-9c2b']");
  await expect(failedRow).toHaveAttribute("role", "button");

  await openFailed(page);
  const sheet = screen.locator("sb-upload-failed-sheet");
  await expect(sheet.locator(".sb-dialog-form__title")).toHaveText("Upload failed");
  await expect(sheet.locator(".sb-dialog-form__body")).toHaveText(
    /^HTTP 429 · next attempt \d{2}:\d{2} \(in [^)]+\)$/
  );
  await expect(sheet.locator(".sb-upload-failed-sheet__attempts")).toHaveText("Attempts 4");
  await expect(sheet.locator(".sb-upload-failed-sheet__queued")).toHaveText("3 rides waiting");
  await expect(sheet.locator(".sb-upload-failed-sheet__footnote")).toHaveText(
    "Repair re-uploads the ride from the local copy and resets the backoff."
  );
  // No progress bar and no percentage anywhere in the sheet.
  await expect(sheet.locator("progress")).toHaveCount(0);
  await expect(sheet.locator("[role='progressbar']")).toHaveCount(0);
  expect(await sheet.textContent()).not.toContain("%");

  const actions = sheet.locator(".sb-dialog-form__actions > *");
  await expect(actions).toHaveCount(2);
  await expect(actions.nth(0)).toHaveText("Repair");
  await expect(actions.nth(1)).toHaveText("Retry now");
  await assertControlsAtFloor(
    sheet.locator("sb-button-primary, sb-button-secondary"),
    "upload failed compact"
  );
  await assertNoViolations(page, "sync upload failed sheet compact 390");

  // Retry now -> sync_now, sheet closes on the answered status.
  await sheet.locator("sb-button-primary").click();
  await expect(screen.locator("sb-upload-failed-sheet")).toHaveCount(0);

  // Reopen and Repair -> repair_ride { rideId }, sheet closes.
  await openFailed(page);
  await screen.locator("sb-upload-failed-sheet sb-button-secondary").click();
  await expect(screen.locator("sb-upload-failed-sheet")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();

  expect(errors).toEqual([]);
});

test("wide 1440: both sheets sit over the LaptopShell with controls at 44 px", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=sync&fixture=sync-sheets");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "wide");

  await openConflict(page);
  const conflictSheet = screen.locator("sb-conflict-sheet");
  await expect(conflictSheet.locator(".sb-conflict-sheet__field-name")).toHaveText("name");
  await assertControlsAtFloor(
    conflictSheet.locator("sb-button-primary, sb-button-secondary, .sb-conflict-sheet__detach"),
    "conflict wide"
  );
  await assertNoViolations(page, "sync conflict sheet wide 1440");
  // The close control leaves the screen with no sheet and no command error.
  await conflictSheet.locator(".sb-dialog-form__close").click();
  await expect(screen.locator("sb-conflict-sheet")).toHaveCount(0);

  await openFailed(page);
  const failedSheet = screen.locator("sb-upload-failed-sheet");
  await expect(failedSheet.locator(".sb-upload-failed-sheet__attempts")).toHaveText(
    "Attempts 4"
  );
  await expect(failedSheet.locator(".sb-upload-failed-sheet__queued")).toHaveText(
    "3 rides waiting"
  );
  await assertControlsAtFloor(
    failedSheet.locator("sb-button-primary, sb-button-secondary"),
    "upload failed wide"
  );
  await assertNoViolations(page, "sync upload failed sheet wide 1440");
  await failedSheet.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-upload-failed-sheet")).toHaveCount(0);

  expect(errors).toEqual([]);
});

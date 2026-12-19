// UI-30 — Settings (athlete block, max HR and heart-rate zones) in the
// browser harness (PW-01, Q28 = a, Q35 = b, ANA-12, DSN-08, NFR-63).
//
// Runs over the BUILT ui/dist through the `?route=settings&fixture=default`
// harness (the fixture store is a fresh one: `maxHrBpm: null`, no bands):
//   - compact at 390 px: the athlete block (the edit-in-place FTP value with
//     the `defaults to 200 W` label, the boundary caption, the scale and
//     control mode read-outs), `not set` max HR, no band row and the enabled
//     `Estimate from age` action; no v0.4 settings row exists; the version
//     line closes the screen;
//   - typing 185 and pressing Save calls `save_max_hr` (the fixture answer)
//     and re-renders `185 bpm · measured` with the five neutral band rows;
//   - estimating from age 34 calls `estimate_max_hr` and shows `estimated`
//     with the ±10–12 bpm note;
//   - wide at 1200 / 1440 / 1920 px: the L07 block inside the LaptopShell —
//     the same edit-in-place FTP value, the boundary caption and the five-row
//     ZONE / % MAX HR / BPM table — and the same stored value on both
//     compositions;
//   - the three NFR-63 conditions hold at every checked width.
//
// The six-width NFR-63 gate for this route also runs in e2e/smoke.spec.ts.
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { APP_VERSION } from "../src/version.generated";
import { collectLayoutViolations, formatViolations } from "./layout";

const WIDE_WIDTHS = [1200, 1440, 1920] as const;
const VIEWPORT_HEIGHT = 900;

async function openSettings(page: Page, width: number): Promise<void> {
  await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=settings&fixture=default");
  await expect(page.locator(".sb-screen-settings__athlete")).toBeVisible();
}

async function saveMeasured(page: Page, bpm: string): Promise<void> {
  const inputs = page.locator(".sb-screen-settings__input");
  await inputs.first().fill(bpm);
  await page.locator(".sb-screen-settings__entry-action").first().click();
}

test("the compact Settings shows the fresh store: no max HR, no band row, Estimate from age enabled", async ({
  page
}) => {
  await openSettings(page, 390);

  await expect(page.locator("sb-screen-header-phone h1")).toHaveText("Settings");
  const athlete = page.locator(".sb-screen-settings__athlete");
  await expect(athlete.locator("sb-section-label")).toHaveText("Athlete");
  await expect(athlete.locator(".sb-screen-settings__ftp-label")).toHaveText(
    "FTP · defaults to 200 W"
  );
  await expect(athlete.locator(".sb-screen-settings__ftp-value")).toHaveText("200 W");
  await expect(athlete.locator(".sb-screen-settings__ftp-bounds")).toHaveText("150 – 300 W");
  await expect(athlete.locator("sb-stepper")).toHaveCount(0);
  await expect(page.locator(".sb-screen-settings__boundary")).toHaveText(
    "Applies from the next segment boundary"
  );
  await expect(page.locator(".sb-screen-settings__scale .sb-pref-row__value")).toHaveText(
    "100 % · effective FTP 200 W"
  );
  await expect(page.locator(".sb-screen-settings__mode .sb-pref-row__value")).toHaveText("ERG");

  await expect(page.locator(".sb-screen-settings__maxhr-value")).toHaveText("not set");
  await expect(page.locator(".sb-screen-settings__maxhr-value")).toHaveAttribute(
    "data-state",
    "unset"
  );
  await expect(page.locator(".sb-screen-settings__zones-empty")).toBeVisible();
  await expect(page.locator("sb-hr-zone-row")).toHaveCount(0);

  const actions = page.locator(".sb-screen-settings__entry-action");
  await expect(actions).toHaveCount(2);
  await expect(actions.nth(1)).toBeEnabled();

  // No v0.4 settings row exists on the v0.2 route (Q28 = a): the retention
  // block of UI-31 is the only privacy & data content.
  const text = (await page.locator("sb-screen-settings").innerText()).toLowerCase();
  for (const word of ["devices", "signals", "sync", "backup", "restore", "permissions"]) {
    expect(text).not.toContain(word);
  }

  // The version line closes the Settings screen (not a shell footer).
  const footer = page.locator(".sb-screen-settings__footer");
  await expect(footer).toHaveText(`StatsBiker Version ${APP_VERSION}`);
  await expect(page.locator(".sb-app-shell__footer")).toHaveCount(0);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings compact at 390", violations)).toEqual([]);
});

test("the FTP value is clickable, accepts a typed wattage and saves through save_settings", async ({
  page
}) => {
  await openSettings(page, 390);
  const value = page.locator(".sb-screen-settings__ftp-value");
  const input = page.locator(".sb-screen-settings__ftp-input");

  await value.click();
  await expect(input).toBeVisible();
  await expect(input).toHaveValue("200");
  await expect(value).toBeHidden();

  // Out-of-bounds text shows the inline message and sends nothing.
  await input.fill("999");
  await input.press("Enter");
  await expect(page.locator(".sb-screen-settings__ftp-error")).toHaveText(
    "Enter a whole number from 150 to 300 W."
  );
  await expect(input).toBeVisible();

  // A valid whole watt goes through save_settings (fixture answer: 230 W).
  await input.fill("235");
  await input.press("Enter");
  await expect(value).toBeVisible();
  await expect(value).toHaveText("230 W");
  await expect(page.locator(".sb-screen-settings__scale .sb-pref-row__value")).toHaveText(
    "105 % · effective FTP 242 W"
  );
  await expect(page.locator(".sb-screen-settings__ftp-error")).toBeHidden();

  // Escape closes a fresh edit without changing the stored value.
  await value.click();
  await input.fill("280");
  await input.press("Escape");
  await expect(value).toHaveText("230 W");

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings FTP edit at 390", violations)).toEqual([]);
});

test("typing 185 and pressing Save renders 185 bpm measured with the five band rows", async ({
  page
}) => {
  await openSettings(page, 390);
  await saveMeasured(page, "185");

  await expect(page.locator(".sb-screen-settings__maxhr-value")).toHaveText("185 bpm");
  await expect(page.locator(".sb-screen-settings__maxhr-value")).toHaveAttribute(
    "data-state",
    "set"
  );
  await expect(page.locator(".sb-screen-settings__maxhr-source")).toHaveText("measured");
  await expect(page.locator(".sb-screen-settings__maxhr-note")).toBeHidden();

  await expect(page.locator("sb-hr-zone-row")).toHaveCount(5);
  await expect(page.locator(".sb-hr-zone-row__name")).toHaveText(["Z1", "Z2", "Z3", "Z4", "Z5"]);
  await expect(page.locator(".sb-hr-zone-row__pct")).toHaveText([
    "50–60 %",
    "60–70 %",
    "70–80 %",
    "80–90 %",
    "90–100 %"
  ]);
  await expect(page.locator(".sb-hr-zone-row__range").first()).toHaveText("93–111 bpm");
  await expect(page.locator(".sb-screen-settings__zones-empty")).toBeHidden();

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings compact filled at 390", violations)).toEqual([]);
});

test("Estimate from age 34 renders 186 bpm estimated with the deviation note", async ({ page }) => {
  await openSettings(page, 390);

  const inputs = page.locator(".sb-screen-settings__input");
  await inputs.nth(1).fill("34");
  await page.locator(".sb-screen-settings__entry-action").nth(1).click();

  await expect(page.locator(".sb-screen-settings__maxhr-value")).toHaveText("186 bpm");
  await expect(page.locator(".sb-screen-settings__maxhr-source")).toHaveText("estimated");
  await expect(page.locator(".sb-screen-settings__maxhr-note")).toHaveText(
    "±10–12 bpm typical — an estimate is stored as an estimate"
  );
  await expect(page.locator("sb-hr-zone-row")).toHaveCount(5);
  await expect(inputs.nth(1)).toHaveValue("");

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings estimated at 390", violations)).toEqual([]);
});

test("the wide L07 Settings carries the edit-in-place FTP and the five-row band table", async ({
  page
}) => {
  await openSettings(page, 1440);

  await expect(page.locator("sb-laptop-shell sb-screen-settings")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Settings");

  await expect(page.locator(".sb-screen-settings__ftp-label")).toHaveText(
    "FTP · defaults to 200 W"
  );
  await expect(page.locator(".sb-screen-settings__ftp-value")).toHaveText("200 W");
  await expect(page.locator(".sb-screen-settings__ftp sb-stepper")).toHaveCount(0);
  await expect(page.locator(".sb-screen-settings__boundary")).toHaveText(
    "Applies from the next segment boundary"
  );

  await saveMeasured(page, "185");

  await expect(page.locator(".sb-screen-settings__maxhr-value")).toHaveText("185 bpm");
  await expect(page.locator("sb-hr-zone-row")).toHaveCount(0);
  const table = page.locator(".sb-screen-settings__zone-table");
  await expect(table).toBeVisible();
  await expect(table.locator("thead th")).toHaveText(["Zone", "% max HR", "BPM"]);
  const rows = table.locator(".sb-screen-settings__zone-row");
  await expect(rows).toHaveCount(5);
  await expect(rows.locator('th[data-column="zone"]')).toHaveText(["Z1", "Z2", "Z3", "Z4", "Z5"]);
  await expect(rows.locator('td[data-column="percent"]')).toHaveText([
    "50–60 %",
    "60–70 %",
    "70–80 %",
    "80–90 %",
    "90–100 %"
  ]);
  await expect(rows.locator('td[data-column="bpm"]').first()).toHaveText("93–111 bpm");

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings wide at 1440", violations)).toEqual([]);
});

for (const width of WIDE_WIDTHS) {
  test(`the wide Settings holds the NFR-63 layout at ${width} px`, async ({ page }) => {
    await openSettings(page, width);
    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`Settings wide at ${width}`, violations)).toEqual([]);
  });
}

test("one stored value is shown on both compositions", async ({ page }) => {
  await openSettings(page, 390);
  await saveMeasured(page, "185");
  await expect(page.locator(".sb-screen-settings__maxhr-value")).toHaveText("185 bpm");
  await expect(page.locator(".sb-screen-settings__maxhr-source")).toHaveText("measured");
  await expect(page.locator("sb-hr-zone-row")).toHaveCount(5);

  await openSettings(page, 1440);
  await saveMeasured(page, "185");
  await expect(page.locator(".sb-screen-settings__maxhr-value")).toHaveText("185 bpm");
  await expect(page.locator(".sb-screen-settings__maxhr-source")).toHaveText("measured");
  await expect(page.locator(".sb-screen-settings__zone-row")).toHaveCount(5);
});

// ---- UI-31: retention policy and delete-old-rides confirmation --------------

async function pickPolicy(page: Page, policy: "keepForever" | "months12" | "months6"): Promise<void> {
  await page.locator(`.sb-screen-settings__policy-row[data-policy="${policy}"]`).click();
}

test("the compact retention block: fresh keepForever, 12 months preview and Apply persisting over a re-open", async ({
  page
}) => {
  await openSettings(page, 390);
  const privacy = page.locator(".sb-screen-settings__privacy");
  await expect(privacy).toBeVisible();
  await expect(privacy.locator("sb-section-label")).toHaveText("Privacy & data");
  await expect(privacy.locator(".sb-screen-settings__retention-title")).toHaveText("Retention");

  const rows = page.locator(".sb-screen-settings__policy-row");
  await expect(rows).toHaveCount(3);
  await expect(rows.locator(".sb-screen-settings__policy-label")).toHaveText([
    "Keep raw forever",
    "12 months",
    "6 months"
  ]);
  await expect(page.locator('.sb-screen-settings__policy-row[data-policy="keepForever"]')).toHaveAttribute(
    "aria-checked",
    "true"
  );
  await expect(
    page.locator('.sb-screen-settings__policy-row[data-policy="keepForever"] .sb-screen-settings__policy-caption')
  ).toHaveText("The default. Nothing is ever deleted.");
  await expect(page.locator(".sb-screen-settings__consequence")).toHaveText("0 rides · nothing to delete");
  await expect(page.locator(".sb-screen-settings__retention-rule")).toHaveText(
    "Nothing is deleted automatically."
  );
  await expect(page.locator(".sb-screen-settings__delete-old")).toHaveAttribute("aria-disabled", "true");

  await pickPolicy(page, "months12");
  await expect(page.locator(".sb-screen-settings__consequence")).toHaveText("2 rides older than 12 months");
  await expect(page.locator(".sb-screen-settings__delete-old")).not.toHaveAttribute("aria-disabled", "true");

  await page.locator(".sb-screen-settings__retention-actions > sb-button-primary").click();
  await expect(
    page.locator('.sb-screen-settings__policy-row[data-policy="months12"]')
  ).toHaveAttribute("aria-checked", "true");

  // Back to Home and into Settings again: the harness kept the stored policy.
  await page.locator(".sb-screen-settings .sb-screen-header-phone__back").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();
  await page.locator("sb-screen-home .sb-screen-header-phone__action").click();
  await expect(page.locator(".sb-screen-settings__privacy")).toBeVisible();
  await expect(
    page.locator('.sb-screen-settings__policy-row[data-policy="months12"]')
  ).toHaveAttribute("aria-checked", "true");
  await expect(page.locator(".sb-screen-settings__consequence")).toHaveText("2 rides older than 12 months");

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings retention compact at 390", violations)).toEqual([]);
});

test("the delete-old-rides confirmation names the count, carries the requirement line and deletes on confirm", async ({
  page
}) => {
  await openSettings(page, 390);
  await pickPolicy(page, "months12");
  await page.locator(".sb-screen-settings__delete-old").click();

  const dialog = page.locator("sb-dialog-danger");
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".sb-dialog-danger__title")).toHaveText("Delete 2 rides?");
  await expect(dialog.locator(".sb-dialog-danger__body")).toHaveText("export in the ride detail first");
  await expect(dialog.locator("sb-button-secondary")).toHaveAttribute("label", "Cancel");
  await expect(dialog.locator("sb-button-primary")).toHaveAttribute("label", "Delete 2 rides");
  // No export or zip control exists in the delete dialog (Q29 = a).
  await expect(dialog.locator("sb-button-primary, sb-button-secondary, button")).toHaveCount(2);

  // Cancel changes nothing.
  await dialog.locator("sb-button-secondary").click();
  await expect(page.locator("sb-dialog-danger")).toHaveCount(0);
  await expect(page.locator(".sb-screen-settings__delete-old")).toBeVisible();

  // Confirm deletes the counted rides through delete_expired_rides and closes
  // the dialog; the refreshed stored state shows nothing left to delete.
  await page.locator(".sb-screen-settings__delete-old").click();
  await expect(page.locator("sb-dialog-danger")).toBeVisible();
  await page.locator("sb-dialog-danger sb-button-primary").click();
  await expect(page.locator("sb-dialog-danger")).toHaveCount(0);
  await expect(page.locator(".sb-screen-settings__consequence")).toHaveText(
    "0 rides · nothing to delete"
  );
});

test("the wide Settings carries the retention block and its confirmation at 1440 px", async ({ page }) => {
  await openSettings(page, 1440);
  const privacy = page.locator(".sb-screen-settings__privacy");
  await expect(privacy).toBeVisible();
  await expect(privacy.locator("sb-section-label")).toHaveText("Privacy & data");
  await expect(page.locator(".sb-screen-settings__consequence")).toHaveText("0 rides · nothing to delete");

  await pickPolicy(page, "months12");
  await expect(page.locator(".sb-screen-settings__consequence")).toHaveText("2 rides older than 12 months");
  await page.locator(".sb-screen-settings__delete-old").click();
  const dialog = page.locator("sb-dialog-danger");
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".sb-dialog-danger__title")).toHaveText("Delete 2 rides?");
  await expect(dialog.locator(".sb-dialog-danger__body")).toHaveText("export in the ride detail first");
  await dialog.locator("sb-button-secondary").click();
  await expect(page.locator("sb-dialog-danger")).toHaveCount(0);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings retention wide at 1440", violations)).toEqual([]);
});

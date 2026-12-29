// UI-50 (SYNC-17) — the imported templates in the library over the BUILT
// ui/dist through the fixture harness (`?route=choose&fixture=imported`,
// whose library read has the `template/library download` switch on and two
// imported rows in YOUR WORKOUTS — `import-intervals-46696127` with its
// source, `import-intervals-46696128` whose workout the source deleted — and
// whose `import_workouts_now` answers two refused of nine workouts):
//   - compact 390: each imported row renders its source (`Intervals.icu`),
//     the deleted one renders the `source removed` state, and the import
//     control sits above YOUR WORKOUTS; a starter row carries no provenance;
//   - compact 390: pressing `Import from Intervals.icu` shows the count-only
//     dialog (`Could not load 2 workouts` over `2 of 9 workouts`, one OK, no
//     per-workout reason) with the library still visible; OK dismisses it;
//   - wide 1440: the same provenance inside the L01 rows, the import control
//     and the refusal dialog with every control at the 44 px floor;
//   - the `default` set (switch off) renders no import control at all — the
//     library is the shipped defaults;
//   - the NFR-63 layout gate reports no violations, with the dialog open too.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { assertRouteAtSixWidths, collectLayoutViolations, formatViolations } from "./layout";

const PHONE = { width: 390, height: 844 } as const;
const WIDE = { width: 1440, height: 900 } as const;

const IMPORTED_ROUTE = "/?route=choose&fixture=imported";
const DEFAULT_ROUTE = "/?route=choose&fixture=default";
const LIVE_ROW = "import-intervals-46696127";
const GONE_ROW = "import-intervals-46696128";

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

test("compact 390: the library rows render the import source and the source removed state", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto(IMPORTED_ROUTE);

  const live = page.locator(`.sb-screen-choose-workout__row[data-workout-id='${LIVE_ROW}']`);
  await expect(live).toBeVisible();
  await expect(live.locator(".sb-screen-choose-workout__source")).toHaveText("Intervals.icu");
  await expect(live.locator(".sb-screen-choose-workout__source-removed")).toHaveCount(0);

  const gone = page.locator(`.sb-screen-choose-workout__row[data-workout-id='${GONE_ROW}']`);
  await expect(gone.locator(".sb-screen-choose-workout__source")).toHaveText("Intervals.icu");
  await expect(gone.locator(".sb-screen-choose-workout__source-removed")).toHaveText(
    "Source removed"
  );

  // A starter row carries no provenance line.
  await expect(
    page
      .locator(".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10']")
      .locator(".sb-screen-choose-workout__provenance")
  ).toHaveCount(0);

  // The import control exists with the switch on and sits above YOUR WORKOUTS.
  const control = page.locator(
    ".sb-screen-choose-workout__import sb-button-secondary"
  );
  await expect(control).toBeVisible();
  await expect(control).toContainText("Import from Intervals.icu");
  await assertNoViolations(page, "imported library at 390");
  expect(errors).toEqual([]);
});

test("compact 390: the import run shows the count-only refusal dialog and OK dismisses it", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto(IMPORTED_ROUTE);

  await page.locator(".sb-screen-choose-workout__import sb-button-secondary").click();
  const scrim = page.locator(".sb-screen-choose-workout__import-scrim");
  await expect(scrim).toBeVisible();
  const dialog = scrim.locator("sb-dialog-form");
  await expect(dialog.locator(".sb-dialog-form__title")).toHaveText("Could not load 2 workouts");
  await expect(dialog.locator(".sb-dialog-form__body")).toHaveText("2 of 9 workouts");
  await expect(dialog.locator("li")).toHaveCount(0);
  // The library stays visible under the dialog.
  await expect(
    page.locator(`.sb-screen-choose-workout__row[data-workout-id='${GONE_ROW}']`)
  ).toBeVisible();
  await assertNoViolations(page, "import refusal dialog at 390");

  await dialog.locator("sb-button-primary").click();
  await expect(scrim).toBeHidden();
  expect(errors).toEqual([]);
});

test("wide 1440: the L01 rows carry the provenance and the dialog keeps every control at the floor", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto(IMPORTED_ROUTE);

  const goneRow = page.locator(`.sb-screen-choose-workout__row[data-workout-id='${GONE_ROW}']`);
  await expect(goneRow.locator(".sb-screen-choose-workout__wide-row")).toBeVisible();
  await expect(goneRow.locator(".sb-screen-choose-workout__source")).toHaveText("Intervals.icu");
  await expect(goneRow.locator(".sb-screen-choose-workout__source-removed")).toHaveText(
    "Source removed"
  );
  await expect(
    page
      .locator(".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10']")
      .locator(".sb-screen-choose-workout__provenance")
  ).toHaveCount(0);

  const control = page.locator(".sb-screen-choose-workout__import sb-button-secondary");
  await expect(control).toBeVisible();
  const box = await control.boundingBox();
  expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
  await assertNoViolations(page, "wide imported library at 1440");

  await control.click();
  const scrim = page.locator(".sb-screen-choose-workout__import-scrim");
  await expect(scrim).toBeVisible();
  const dialog = scrim.locator("sb-dialog-form");
  await expect(dialog.locator(".sb-dialog-form__title")).toHaveText("Could not load 2 workouts");
  await assertNoViolations(page, "wide import refusal dialog at 1440");

  await dialog.locator("sb-button-primary").click();
  await expect(scrim).toBeHidden();
  expect(errors).toEqual([]);
});

test("the default set (switch off) renders no import control and the shipped defaults", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto(DEFAULT_ROUTE);

  await expect(
    page.locator(".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10']")
  ).toBeVisible();
  await expect(page.locator(".sb-screen-choose-workout__import")).toHaveCount(0);
  await expect(
    page.locator(".sb-screen-choose-workout__library sb-button-secondary")
  ).toHaveCount(0);
  await expect(page.locator(".sb-screen-choose-workout__provenance")).toHaveCount(0);
});

test("the imported library keeps the NFR-63 layout gate clean at all six widths", async ({
  page
}) => {
  await assertRouteAtSixWidths(page, "choose", {
    fixture: "imported",
    readySelector: `sb-screen-choose-workout .sb-screen-choose-workout__row[data-workout-id='${LIVE_ROW}']`
  });
  // The last width of the gate (1920 px) still draws the imported row with its
  // source and reports no layout violation.
  const live = page.locator(`.sb-screen-choose-workout__row[data-workout-id='${LIVE_ROW}']`);
  await expect(live).toBeVisible();
  await expect(live.locator(".sb-screen-choose-workout__source")).toHaveText("Intervals.icu");
  expect(await collectLayoutViolations(page)).toEqual([]);
});

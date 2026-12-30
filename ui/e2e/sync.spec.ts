// UI-37 — the Sync screen (L10 Sync wide / 12 Sync compact) in the browser
// harness over the BUILT ui/dist (`?route=sync&fixture=default`):
//   - compact at 390 px: the ScreenHeaderPhone `Sync` with the `⟳` Sync now
//     action, the aggregate state line, the destination line (`Intervals.icu`,
//     state word, `synced HH:MM`), ONE `Ride upload` switch row (Q49 = a), the
//     QUEUE section with its row, chip and meta, and the `Disconnect · N rides
//     unsynced` button (UI-41, Q42 = a);
//   - the switch press runs through the fixture transport with no console
//     error;
//   - wide at 1440 px: the LaptopShell header carries `Sync` + the aggregate
//     state line as subtitle (no header action), the footer primary carries
//     `Sync now` (Operator finding V17-1), the phone header
//     is absent, the phone state line is hidden and the laptop queue row takes
//     the 56 px master height;
//   - the credential line and dialog print the bare mask `••••`, never a
//     character of the stored key (Operator finding V17-2);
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

  // The Intervals.icu provider section: its destination row (name, state word,
  // `synced HH:MM`) — one section per provider since #455.
  const intervalsRow = screen.locator(
    'section.sb-screen-sync__provider[data-destination="intervals"]'
  );
  await expect(intervalsRow.locator(".sb-screen-sync__destination-name")).toHaveText(
    "Intervals.icu"
  );
  await expect(intervalsRow.locator(".sb-screen-sync__destination-state")).toHaveText("Queued");
  await expect(intervalsRow.locator(".sb-screen-sync__destination-synced")).toHaveText(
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

  // The QUEUE section: overline, one ride row with its label, meta and chip
  // (UI-49's Garmin row follows the ride rows and is not a ride row).
  await expect(screen.locator(".sb-screen-sync__queue-label")).toHaveText("Queue");
  const rows = screen.locator("sb-queue-row[data-ride-id]");
  await expect(rows).toHaveCount(1);
  await expect(screen.locator("sb-queue-row.sb-screen-sync__garmin-row")).toHaveCount(1);
  await expect(rows.locator(".sb-queue-row__label")).toHaveText("Sweet Spot 60");
  const meta = rows.locator(".sb-queue-row__meta");
  await expect(meta).toContainText("HTTP 429");
  await expect(meta).toContainText(/next attempt \d{2}:\d{2}/);
  await expect(meta).toContainText("2 attempts");
  await expect(rows.locator(".sb-sync-state-chip__label")).toHaveText("Queued");

  // The Intervals.icu Disconnect button (UI-41, Q42 = a; per provider since
  // #455): it sits inside the Intervals.icu section and its label carries that
  // provider's queued count; no sheet exists until it is pressed.
  const disconnect = intervalsRow.locator(".sb-screen-sync__disconnect");
  await expect(disconnect).toHaveText("Disconnect · 1 ride unsynced");
  const disconnectBox = await disconnect.boundingBox();
  if (disconnectBox === null) throw new Error("disconnect button has no box");
  expect(Math.round(disconnectBox.height)).toBeGreaterThanOrEqual(44);
  expect(Math.round(disconnectBox.width)).toBeGreaterThanOrEqual(44);
  await expect(screen.locator("sb-disconnect-sheet")).toHaveCount(0);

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

test("wide 1440: the LaptopShell header carries Sync and the state subtitle; the footer carries Sync now", async ({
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
  // Operator finding V17-1: no header action; `Sync now` is the footer primary.
  await expect(page.locator("sb-laptop-shell .sb-screen-header__action")).toBeHidden();
  const footer = page.locator("sb-laptop-shell .sb-laptop-shell__footer");
  await expect(footer).toBeVisible();
  const primary = footer.locator("> sb-button-primary");
  await expect(primary).toHaveCount(1);
  await expect(primary.locator(".sb-button-primary__label")).toHaveText("Sync now");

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

  // The shell footer's Sync now primary runs through the shell to the screen.
  await primary.click();
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();

  await assertNoViolations(page, "sync wide 1440");
  expect(errors).toEqual([]);
});

// ---- UI-48: the Strava destination row and the Field mapping sheet ---------

test("compact 390: the destination list carries Strava and the Field mapping sheet follows the toggle", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();

  // The three provider sections render from `sync_status` under the
  // DESTINATIONS overline — Intervals.icu, Strava, Garmin Connect (#455).
  await expect(screen.locator(".sb-screen-sync__destinations-label")).toHaveText("Destinations");
  const destinations = screen.locator("section.sb-screen-sync__provider");
  await expect(destinations).toHaveCount(3);
  await expect(destinations.nth(0).locator(".sb-screen-sync__destination-name")).toHaveText(
    "Intervals.icu"
  );
  const strava = screen.locator(
    'section.sb-screen-sync__provider[data-destination="strava"]'
  );
  await expect(strava).toBeVisible();
  await expect(strava.locator(".sb-screen-sync__destination-name")).toHaveText("Strava");
  await expect(strava.locator(".sb-screen-sync__destination-state")).toHaveText("Synced");
  // The DSN-07 2026-12-12 identity line of the Strava tile.
  await expect(strava.locator(".sb-screen-sync__destination-synced")).toHaveText(
    "upload 2847193642 · ride 8f3c2a1b"
  );

  // The `Field mapping · Strava · 3 of 4` entry row on the 44 px floor.
  const entry = screen.locator(".sb-screen-sync__field-mapping");
  await expect(entry).toHaveText("Field mapping · Strava · 3 of 4");
  const entryBox = await entry.boundingBox();
  if (entryBox === null) throw new Error("field mapping entry has no box");
  expect(Math.round(entryBox.height)).toBeGreaterThanOrEqual(44);
  expect(Math.round(entryBox.width)).toBeGreaterThanOrEqual(44);
  await expect(screen.locator("sb-field-mapping-sheet")).toHaveCount(0);

  // Opening the entry row shows the sheet: overline, four rows, count.
  await entry.click();
  const sheet = screen.locator("sb-field-mapping-sheet");
  await expect(sheet.locator("sb-dialog-shell")).toBeVisible();
  await expect(sheet.locator(".sb-dialog-form__title")).toHaveText("Field mapping");
  await expect(sheet.locator("sb-section-label")).toHaveText("Strava · Fields sent");
  const rows = sheet.locator("sb-toggle-row");
  await expect(rows).toHaveCount(4);
  await expect(rows.locator(".sb-toggle-row__label")).toHaveText([
    "Name",
    "Description",
    "Privacy",
    "Sport type"
  ]);
  await expect(rows.locator(".sb-toggle-row__meta")).toHaveText([
    "Ride title",
    "Ride notes",
    "Private",
    "Ride"
  ]);
  await expect(sheet.locator(".sb-field-mapping-sheet__count")).toHaveText(
    "3 of 4 fields sent"
  );
  const descriptionSwitch = sheet.locator(
    'sb-toggle-row[data-field="description"] .sb-switch__control'
  );
  await expect(descriptionSwitch).toHaveAttribute("aria-checked", "false");
  const switchBox = await descriptionSwitch.boundingBox();
  if (switchBox === null) throw new Error("field switch has no box");
  expect(Math.round(switchBox.width)).toBeGreaterThanOrEqual(44);
  expect(Math.round(switchBox.height)).toBeGreaterThanOrEqual(44);
  await assertNoViolations(page, "sync field mapping sheet 390");

  // Toggling Description on runs through the fixture transport (`set_field_mapping`
  // remembers the opt-out) and the count follows: 4 of 4 in the sheet and on the
  // entry row behind it.
  await descriptionSwitch.click();
  await expect(
    sheet.locator('sb-toggle-row[data-field="description"] .sb-switch__control')
  ).toHaveAttribute("aria-checked", "true");
  await expect(sheet.locator(".sb-field-mapping-sheet__count")).toHaveText(
    "4 of 4 fields sent"
  );
  await expect(entry).toHaveText("Field mapping · Strava · 4 of 4");
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();
  await assertNoViolations(page, "sync field mapping sheet after toggle 390");

  // Closing the sheet leaves the changed count on the entry row.
  await sheet.locator(".sb-dialog-form__close").click();
  await expect(screen.locator("sb-field-mapping-sheet")).toHaveCount(0);
  await expect(entry).toHaveText("Field mapping · Strava · 4 of 4");
  expect(errors).toEqual([]);
});

test("wide 1440: the destination rows and the Field mapping sheet ride over the LaptopShell", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=sync&fixture=default");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toHaveAttribute("data-layout", "wide");

  // The three destination rows at the laptop master's 56 px.
  const rows = screen.locator(".sb-screen-sync__destination");
  await expect(rows).toHaveCount(3);
  for (const index of [0, 1, 2]) {
    const box = await rows.nth(index).boundingBox();
    if (box === null) throw new Error("destination row has no box");
    expect(Math.round(box.height)).toBeGreaterThanOrEqual(56);
  }
  await expect(rows.nth(1).locator(".sb-screen-sync__destination-synced")).toHaveText(
    "upload 2847193642 · ride 8f3c2a1b"
  );

  const entry = screen.locator(".sb-screen-sync__field-mapping");
  await expect(entry).toHaveText("Field mapping · Strava · 3 of 4");
  await entry.click();
  const sheet = screen.locator("sb-field-mapping-sheet");
  await expect(sheet.locator("sb-dialog-shell")).toBeVisible();
  await expect(sheet.locator("sb-toggle-row")).toHaveCount(4);
  await assertNoViolations(page, "sync field mapping sheet 1440");

  await sheet.locator(".sb-dialog-form__close").click();
  await expect(screen.locator("sb-field-mapping-sheet")).toHaveCount(0);
  expect(errors).toEqual([]);
});

// ---- UI-38: the credential surface (SYNC-09, Q41 = a, DSN-07) --------------

test("compact 390: the saved credential opens the key surface and replaces the key", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();

  // The Intervals.icu trigger line: `API key`, the bare mask (no key
  // characters), `Replace key` — inside the Intervals.icu section (#455).
  const intervalsSection = screen.locator(
    'section.sb-screen-sync__provider[data-destination="intervals"]'
  );
  await expect(intervalsSection.locator(".sb-screen-sync__credential-label")).toHaveText(
    "API key"
  );
  await expect(intervalsSection.locator(".sb-screen-sync__credential-value")).toHaveText("••••");
  expect(await screen.textContent()).not.toContain("7f2a");
  const action = intervalsSection.locator(".sb-screen-sync__credential-action");
  await expect(action).toHaveText("Replace key");
  const actionBox = await action.boundingBox();
  if (actionBox === null) throw new Error("credential action has no box");
  expect(Math.round(actionBox.width)).toBeGreaterThanOrEqual(44);
  expect(Math.round(actionBox.height)).toBeGreaterThanOrEqual(44);
  await expect(screen.locator("sb-credential-dialog")).toHaveCount(0);

  // Open the saved state: bare mask, Replace key / Turn sync off, no field.
  await action.click();
  const dialog = screen.locator("sb-credential-dialog");
  await expect(dialog.locator("sb-dialog-shell")).toBeVisible();
  await expect(dialog.locator(".sb-credential-dialog__masked")).toHaveText("••••");
  expect(await dialog.textContent()).not.toContain("7f2a");
  await expect(dialog.locator(".sb-credential-dialog__field")).toBeHidden();
  await expect(dialog.locator("sb-button-secondary")).toHaveText("Turn sync off");
  await expect(dialog.locator("sb-button-primary")).toHaveText("Replace key");
  await assertNoViolations(page, "sync credential saved 390");

  // Replace key shows the one masked password field; saving a dummy key runs
  // through the fixture transport (which answers the saved status), closes the
  // dialog and starts the connection probe on its own (Operator finding
  // V17-3, the default fixture accepts the key). The typed value is not in the
  // page afterwards.
  await dialog.locator("sb-button-primary").click();
  const field = dialog.locator(".sb-credential-dialog__field");
  await expect(field).toBeVisible();
  await expect(field).toHaveAttribute("type", "password");
  const fieldBox = await field.boundingBox();
  if (fieldBox === null) throw new Error("credential field has no box");
  expect(Math.round(fieldBox.height)).toBeGreaterThanOrEqual(44);
  await field.fill("dummy-key-9f3c");
  await dialog.locator("sb-button-primary").click();
  await expect(screen.locator("sb-credential-dialog")).toHaveCount(0);
  await expect(intervalsSection.locator(".sb-screen-sync__credential-value")).toHaveText("••••");
  await expect(intervalsSection.locator(".sb-screen-sync__credential-action")).toHaveText(
    "Replace key"
  );
  // The accepted probe keeps the answered status: the default fixture still
  // holds its one queued ride, so the row keeps `Queued` with the waiting tone
  // — the probe neither failed nor rejected the key.
  const state = intervalsSection.locator(".sb-screen-sync__destination-state");
  await expect(state).toHaveText("Queued");
  await expect(state).toHaveAttribute("data-state", "queued");
  await expect(state).toHaveAttribute("data-tone", "warning");
  expect(await page.locator("sb-screen-sync").innerHTML()).not.toContain("dummy-key-9f3c");
  // Operator finding V17-2: not even the last four characters of the saved key.
  expect(await page.locator("sb-screen-sync").textContent()).not.toContain("7f2a");
  await assertNoViolations(page, "sync credential entry 390");

  // The answered screen behind the closed surface is clean.
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();
  expect(errors).toEqual([]);
});

test("compact 390: the rejected credential shows HTTP 401, Paused and the two actions", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=sync-rejected");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  const intervalsSection = screen.locator(
    'section.sb-screen-sync__provider[data-destination="intervals"]'
  );
  await expect(intervalsSection.locator(".sb-screen-sync__credential-value")).toHaveText(
    "HTTP 401 · Paused · ••••"
  );
  expect(await screen.textContent()).not.toContain("7f2a");

  await intervalsSection.locator(".sb-screen-sync__credential-action").click();
  const dialog = screen.locator("sb-credential-dialog");
  await expect(dialog.locator("sb-dialog-shell")).toBeVisible();
  const rejected = dialog.locator(".sb-credential-dialog__rejected");
  await expect(rejected).toContainText("HTTP 401");
  await expect(rejected).toContainText("Paused");
  await expect(dialog.locator(".sb-credential-dialog__masked")).toHaveText("••••");
  await expect(dialog.locator(".sb-credential-dialog__rejected-body")).toBeVisible();
  await expect(dialog.locator("sb-button-secondary")).toHaveText("Turn sync off");
  await expect(dialog.locator("sb-button-primary")).toHaveText("Replace key");

  await assertNoViolations(page, "sync credential rejected 390");
  expect(errors).toEqual([]);
});

test("wide 1440: the rejected credential dialog rides over the wide sync screen", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=sync&fixture=sync-rejected");

  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "wide");
  const intervalsSection = screen.locator(
    'section.sb-screen-sync__provider[data-destination="intervals"]'
  );
  await expect(intervalsSection.locator(".sb-screen-sync__credential-value")).toHaveText(
    "HTTP 401 · Paused · ••••"
  );
  expect(await screen.textContent()).not.toContain("7f2a");

  await intervalsSection.locator(".sb-screen-sync__credential-action").click();
  const dialog = screen.locator("sb-credential-dialog");
  await expect(dialog.locator("sb-dialog-shell")).toBeVisible();
  await expect(dialog.locator(".sb-credential-dialog__rejected")).toContainText("HTTP 401");
  await expect(dialog.locator("sb-button-primary")).toHaveText("Replace key");
  await expect(dialog.locator("sb-button-secondary")).toHaveText("Turn sync off");

  await assertNoViolations(page, "sync credential rejected 1440");

  // `Turn sync off` calls set_sync_switch through the fixture transport and
  // closes the surface (the static fixture re-reads the same status behind it).
  await dialog.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-credential-dialog")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-sync__action-error")).toBeHidden();
  expect(errors).toEqual([]);
});

// ---- issue 657: one Sync page per connection -----------------------------

test("each Settings SYNC row opens only its own connection in both widths", async ({ page }) => {
  const errors = watchErrors(page);
  const connections = [
    { provider: "intervals", label: "Intervals.icu", rides: 1, garminRow: 0 },
    { provider: "strava", label: "Strava", rides: 0, garminRow: 0 },
    { provider: "garmin", label: "Garmin Connect", rides: 0, garminRow: 1 }
  ] as const;

  // Compact 390: Home → gear → Settings → the connection row → its own page.
  await page.setViewportSize(PHONE);
  for (const connection of connections) {
    await page.goto("/?route=home&fixture=default");
    await page.locator("sb-screen-home .sb-screen-header-phone__action").click();
    const settings = page.locator("sb-screen-settings");
    await expect(settings).toBeVisible();
    await settings
      .locator(`.sb-screen-settings__sync-row[data-destination="${connection.provider}"]`)
      .click();

    const screen = page.locator("sb-screen-sync");
    await expect(screen).toBeVisible();
    await expect(screen).toHaveAttribute("provider", connection.provider);
    await expect(screen.locator("sb-screen-header-phone h1")).toHaveText(connection.label);
    // Only that connection's section is drawn; the other two stay hidden and
    // the DESTINATIONS overline that names the list is gone.
    await expect(screen.locator("section.sb-screen-sync__provider")).toHaveCount(3);
    for (const other of connections) {
      const otherSection = screen.locator(
        `section.sb-screen-sync__provider[data-destination="${other.provider}"]`
      );
      if (other.provider === connection.provider) await expect(otherSection).toBeVisible();
      else await expect(otherSection).toBeHidden();
    }
    await expect(screen.locator(".sb-screen-sync__destinations-label")).toBeHidden();
    // The state line is the connection's own state word.
    const section = screen.locator(
      `section.sb-screen-sync__provider[data-destination="${connection.provider}"]`
    );
    await expect(screen.locator(".sb-screen-sync__state-line")).toHaveText(
      (await section.locator(".sb-screen-sync__destination-state").textContent()) ?? ""
    );
    // The queue is the connection's own.
    await expect(screen.locator("sb-queue-row[data-ride-id]")).toHaveCount(connection.rides);
    await expect(screen.locator("sb-queue-row.sb-screen-sync__garmin-row")).toHaveCount(
      connection.garminRow
    );
    await assertNoViolations(page, `sync ${connection.provider} compact 390`);

    // Back returns to Settings.
    await screen.locator("sb-screen-header-phone .sb-screen-header-phone__back").click();
    await expect(settings).toBeVisible();
    await expect(page.locator("sb-screen-sync")).toHaveCount(0);
  }

  // Wide 1440: the rail's Settings → the connection row → the wide page whose
  // LaptopShell header names the connection; Back returns to Settings.
  await page.setViewportSize(WIDE);
  for (const connection of connections) {
    await page.goto("/?route=home&fixture=default");
    await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();
    const rail = page.locator("sb-laptop-shell sb-nav-rail");
    await rail.locator(".sb-nav-rail__button[data-item='settings']").click();
    const settings = page.locator("sb-laptop-shell sb-screen-settings");
    await expect(settings).toBeVisible();
    await settings
      .locator(`.sb-screen-settings__sync-row[data-destination="${connection.provider}"]`)
      .click();

    const screen = page.locator("sb-laptop-shell sb-screen-sync");
    await expect(screen).toBeVisible();
    await expect(screen).toHaveAttribute("provider", connection.provider);
    await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText(connection.label);
    for (const other of connections) {
      const otherSection = screen.locator(
        `section.sb-screen-sync__provider[data-destination="${other.provider}"]`
      );
      if (other.provider === connection.provider) await expect(otherSection).toBeVisible();
      else await expect(otherSection).toBeHidden();
    }
    await expect(screen.locator(".sb-screen-sync__destinations-label")).toBeHidden();
    // The rail keeps the Settings item lit on the connection page.
    await expect(rail.locator(".sb-nav-rail__button[data-item='settings']")).toHaveAttribute(
      "aria-current",
      "page"
    );
    await assertNoViolations(page, `sync ${connection.provider} wide 1440`);

    await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
    await expect(settings).toBeVisible();
    await expect(page.locator("sb-laptop-shell sb-screen-sync")).toHaveCount(0);
  }

  expect(errors).toEqual([]);
});

// v0.1.6 Settings — read-only cards + dialogs (Athlete name, FTP, Max HR,
// Retention) in the browser harness (PW-01, Q28 = a, Q35 = b, ANA-11, ANA-12,
// DSN-08, DATA-09, NFR-63; athlete name, power zones and the shared FTP
// stepper: operator report 2026-12-20).
//
// Runs over the BUILT ui/dist through the `?route=settings&fixture=default`
// harness (the fixture store is a fresh one: `maxHrBpm: null`, no bands, no
// athlete name, FTP 200 W):
//   - compact at 390 px: the nine read-only cards of one template — Athlete
//     name (`Not set`, muted, `Edit`), FTP (`200 W`, `defaults to 200 W`,
//     `Edit`), Max heart rate (`Not set`, muted, `Edit`), Power zones (seven
//     ANA-11 rows + the Sweet Spot band line), Heart-rate zones (`Set max
//     heart rate first`, no band), Devices, Connection log, Sync
//     (`Intervals.icu · ••••` / `Strava · ••••` / `Garmin Connect · ••••` — one
//     line per destination, issue 456 —, `nothing is uploaded until you
//     connect`, `Manage…` — the entry into the Sync screen, issue 344),
//     Privacy & data
//     (`Retention · Keep raw forever`, `Change…`); no Scale row and no
//     control-mode row; the version line closes the screen;
//   - the Athlete-name dialog: text field (empty by default), Save through
//     save_athlete_name re-rendering the card and the wide rail foot (the
//     name line appears only while a name is set), Cancel / Escape close;
//     the over-long inline validation keeps the dialog open;
//   - wide at 1440 px: each grid row carries its own height (grid-auto-rows:
//     auto / align-items: stretch), FTP and Max HR sit side by side, the
//     zones row pairs `Power zones` (left) with `Heart-rate zones` (right) at
//     one shared height; every row of both lists stays 44 px (the spare card
//     height sits below the shorter five-band list, never between its rows —
//     operator report 2026-12-20);
//   - the FTP dialog: the shared four-button stepper (`<sb-ftp-stepper>`,
//     −5 / −1 / +1 / +5 around the number field, full card width), inline
//     validation, Save through save_settings re-rendering the card, Cancel /
//     Escape close;
//   - the Max-HR dialog: Measured (save_max_hr -> 185 bpm measured + five
//     bands) and Estimate from age (estimate_max_hr -> 186 bpm estimated with
//     the ±10–12 bpm note);
//   - the Retention dialog: radiogroup + retention_preview consequence, the
//     nested Delete old rides? DialogDanger confirmation, Apply persisting the
//     policy across a re-open;
//   - the three NFR-63 conditions hold at every checked width, with and
//     without a dialog open.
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
  await expect(page.locator(".sb-screen-settings__ftp")).toBeVisible();
}

function dialogForm(page: Page, shellClass: string) {
  return page.locator(`sb-dialog-shell.${shellClass} sb-dialog-form`);
}

test("the compact Settings shows the thirteen read-only cards: no inline edit, no Scale row", async ({
  page
}) => {
  await openSettings(page, 390);

  await expect(page.locator("sb-screen-header-phone h1")).toHaveText("Settings");
  const cards = page.locator("sb-settings-card");
  await expect(cards).toHaveCount(13);

  // No inline controls on the cards — the action button is the only control.
  await expect(page.locator("sb-settings-card input")).toHaveCount(0);
  await expect(page.locator("sb-settings-card sb-stepper")).toHaveCount(0);
  await expect(page.locator("sb-pref-row")).toHaveCount(0);
  const bodyText = (await page.locator("sb-screen-settings").innerText()).toLowerCase();
  expect(bodyText).not.toContain("scale");
  expect(bodyText).not.toContain("control mode");

  // 1. Athlete name: no default — `Not set`, muted, no caption.
  const athlete = page.locator(".sb-screen-settings__athlete-name");
  await expect(athlete.locator("sb-section-label")).toHaveText("Athlete name");
  await expect(athlete.locator(".sb-settings-card__number")).toHaveText("Not set");
  await expect(athlete.locator(".sb-settings-card__caption")).toBeHidden();
  await expect(athlete).toHaveAttribute("muted", "");
  await expect(athlete.locator("sb-button-secondary")).toHaveAttribute("label", "Edit");

  const ftp = page.locator(".sb-screen-settings__ftp");
  await expect(ftp.locator("sb-section-label")).toHaveText("FTP");
  await expect(ftp.locator(".sb-settings-card__number")).toHaveText("200");
  await expect(ftp.locator(".sb-settings-card__unit")).toHaveText("W");
  await expect(ftp.locator(".sb-settings-card__caption")).toHaveText("defaults to 200 W");
  await expect(ftp.locator("sb-button-secondary")).toHaveAttribute("label", "Edit");

  const maxHr = page.locator(".sb-screen-settings__max-hr");
  await expect(maxHr.locator("sb-section-label")).toHaveText("Max heart rate");
  await expect(maxHr.locator(".sb-settings-card__number")).toHaveText("Not set");
  await expect(maxHr).toHaveAttribute("muted", "");
  await expect(maxHr.locator(".sb-settings-card__caption")).toBeHidden();
  await expect(maxHr.locator("sb-button-secondary")).toHaveAttribute("label", "Edit");

  // 3. Power zones card: seven ANA-11 zones one under another plus the Sweet
  //    Spot band line; display only, no action button (operator report
  //    2026-12-20: power zones left of the heart-rate zones).
  const power = page.locator(".sb-screen-settings__power-zones");
  await expect(power.locator("sb-section-label")).toHaveText("Power zones");
  await expect(power.locator(".sb-screen-settings__power-row")).toHaveCount(7);
  await expect(power.locator(".sb-screen-settings__power-row").first()).toHaveAttribute(
    "data-zone",
    "z1"
  );
  await expect(power.locator(".sb-screen-settings__power-name")).toHaveText([
    "Z1 Active recovery",
    "Z2 Endurance",
    "Z3 Tempo",
    "Z4 Threshold",
    "Z5 VO₂max",
    "Z6 Anaerobic",
    "Z7 Neuromuscular"
  ]);
  await expect(power.locator(".sb-screen-settings__power-pct")).toHaveText([
    "< 56 %",
    "56–75 %",
    "76–90 %",
    "91–105 %",
    "106–120 %",
    "121–150 %",
    "> 150 %"
  ]);
  await expect(power.locator(".sb-screen-settings__power-watts")).toHaveText([
    "< 112 W",
    "112–150 W",
    "152–180 W",
    "182–210 W",
    "212–240 W",
    "242–300 W",
    "> 300 W"
  ]);
  await expect(power.locator(".sb-screen-settings__sweet-spot")).toHaveText(
    "Sweet Spot · 88–94 % · 176–188 W"
  );
  await expect(power.locator(".sb-settings-card__action")).toBeHidden();
  // The power zones card comes before the heart-rate zones card in the DOM
  // (left column on the wide screen, upper card on the phone).
  const order = await page.evaluate(() => {
    const regions = [...document.querySelectorAll("sb-settings-card")].map((card) =>
      [...card.classList].find((name) => name.startsWith("sb-screen-settings__"))
    );
    return regions;
  });
  expect(order.indexOf("sb-screen-settings__power-zones")).toBeLessThan(
    order.indexOf("sb-screen-settings__zones")
  );

  const zones = page.locator(".sb-screen-settings__zones");
  await expect(zones.locator("sb-section-label")).toHaveText("Heart-rate zones");
  await expect(zones.locator(".sb-screen-settings__zones-empty")).toHaveText(
    "Set max heart rate first"
  );
  await expect(page.locator("sb-hr-zone-row")).toHaveCount(0);
  await expect(zones.locator(".sb-settings-card__action")).toBeHidden();

  const privacy = page.locator(".sb-screen-settings__privacy");
  await expect(privacy.locator("sb-section-label")).toHaveText("Privacy & data");
  await expect(privacy.locator(".sb-settings-card__number")).toHaveText(
    "Retention · Keep raw forever"
  );
  await expect(privacy.locator(".sb-settings-card__caption")).toHaveText(
    "Nothing is deleted automatically."
  );
  await expect(privacy.locator("sb-button-secondary")).toHaveAttribute("label", "Change…");
  await expect(privacy.locator(".sb-screen-settings__delete-old")).toHaveCount(0);

  // UI-35: the Devices card (devices_state: 3 paired · BLE available — the
  // trainer, the power meter and the Garmin strap, ISSUE-236) and the
  // Connection log card (connection_log_preview("json"): 14 entries) sit
  // before Privacy & data, in the same read-only card template.
  const devices = page.locator(".sb-screen-settings__devices");
  await expect(devices.locator("sb-section-label")).toHaveText("Devices");
  await expect(devices.locator(".sb-settings-card__number")).toHaveText(
    "3 paired · BLE available"
  );
  await expect(devices.locator(".sb-settings-card__caption")).toHaveText(
    "remembered devices reconnect at app start"
  );
  await expect(devices.locator("sb-button-secondary")).toHaveAttribute("label", "Pair device");

  const connectionLog = page.locator(".sb-screen-settings__connection-log");
  await expect(connectionLog.locator("sb-section-label")).toHaveText("Connection log");
  await expect(connectionLog.locator(".sb-settings-card__number")).toHaveText(
    "14 entries · last ride 2026-12-16"
  );
  await expect(connectionLog.locator(".sb-settings-card__caption")).toHaveText(
    "written where you choose · nothing is uploaded"
  );
  await expect(connectionLog.locator("sb-button-secondary")).toHaveAttribute("label", "Export…");

  // issue 344 / 456: the Sync card is the entry into the Sync screen — one
  // line per destination (Intervals.icu, Strava, Garmin Connect) in the Sync
  // screen's own credential words, never a key character, the one rule caption
  // and `Manage…` while the default fixture's keys are saved.
  const sync = page.locator(".sb-screen-settings__sync");
  await expect(sync.locator("sb-section-label")).toHaveText("Sync");
  await expect(sync.locator(".sb-settings-card__line")).toHaveCount(3);
  await expect(
    sync.locator('.sb-settings-card__line[data-destination="intervals"]')
  ).toHaveText("Intervals.icu · ••••");
  await expect(sync.locator('.sb-settings-card__line[data-destination="strava"]')).toHaveText(
    "Strava · ••••"
  );
  await expect(sync.locator('.sb-settings-card__line[data-destination="garmin"]')).toHaveText(
    "Garmin Connect · ••••"
  );
  await expect(sync).not.toContainText("7f2a");
  await expect(sync).not.toContainText("3b1c");
  await expect(sync).not.toContainText("9a4d");
  await expect(sync.locator(".sb-settings-card__value")).toHaveAttribute(
    "data-credential-state",
    "saved"
  );
  await expect(sync.locator(".sb-settings-card__caption")).toHaveText(
    "nothing is uploaded until you connect"
  );
  await expect(sync.locator("sb-button-secondary")).toHaveAttribute("label", "Manage…");
  await expect(sync.locator("sb-button-secondary")).toHaveAttribute("action", "openSync");

  // UI-45: the Diagnostics card is the entry into the diagnostics screen.
  const diagnosticsCard = page.locator(".sb-screen-settings__diagnostics");
  await expect(diagnosticsCard.locator("sb-section-label")).toHaveText("Diagnostics");
  await expect(diagnosticsCard.locator(".sb-settings-card__caption")).toHaveText(
    "Build, app facts, capabilities and the report export"
  );
  await expect(diagnosticsCard.locator("sb-button-secondary")).toHaveAttribute("label", "Open…");
  await expect(diagnosticsCard.locator("sb-button-secondary")).toHaveAttribute(
    "action",
    "openDiagnostics"
  );

  // UI-47: the Setup card is the entry into the setup screen (§8.11
  // "reachable again from settings").
  const setupCard = page.locator(".sb-screen-settings__setup");
  await expect(setupCard.locator("sb-section-label")).toHaveText("Setup");
  await expect(setupCard.locator(".sb-settings-card__caption")).toHaveText(
    "The first-run step and the athlete values"
  );
  await expect(setupCard.locator("sb-button-secondary")).toHaveAttribute("label", "Open…");
  await expect(setupCard.locator("sb-button-secondary")).toHaveAttribute("action", "openSetup");

  // The DOM order keeps the existing cards in place: … Power zones,
  // Heart-rate zones, Devices, Connection log, Sync, Privacy & data, the
  // Cluster card (Cluster-Sync-MVP), the UI-42 Backup & restore card, the
  // UI-45 Diagnostics entry and the UI-47 Setup entry last.
  expect(order).toEqual([
    "sb-screen-settings__athlete-name",
    "sb-screen-settings__ftp",
    "sb-screen-settings__max-hr",
    "sb-screen-settings__power-zones",
    "sb-screen-settings__zones",
    "sb-screen-settings__devices",
    "sb-screen-settings__connection-log",
    "sb-screen-settings__sync",
    "sb-screen-settings__privacy",
    "sb-screen-settings__cluster",
    "sb-screen-settings__backup",
    "sb-screen-settings__diagnostics",
    "sb-screen-settings__setup"
  ]);

  // UI-42: the Backup & restore card (DATA-10, WKT-25) — the three actions in
  // the card's body slot, the DSN-06 caption, no counts line before a call.
  const backup = page.locator(".sb-screen-settings__backup");
  await expect(backup.locator("sb-section-label")).toHaveText("Backup & restore");
  await expect(backup.locator(".sb-settings-card__caption")).toHaveText(
    "A replica is not a backup: a deletion replicates."
  );
  await expect(backup.locator(".sb-settings-card__action")).toBeHidden();
  const backupActions = backup.locator(".sb-screen-settings__backup-action");
  await expect(backupActions).toHaveCount(3);
  expect(
    await backupActions.evaluateAll((elements) => elements.map((el) => el.getAttribute("label")))
  ).toEqual(["Back up now", "Restore…", "Restore starter workouts"]);
  expect(
    await backupActions.evaluateAll((elements) => elements.map((el) => el.getAttribute("action")))
  ).toEqual(["backupNow", "restoreBackup", "restoreStarters"]);
  await expect(backup.locator(".sb-screen-settings__starter-status")).toBeHidden();
  await expect(backup.locator(".sb-screen-settings__starter-error")).toBeHidden();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);

  // No dialog is attached while nothing is open.
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);

  // The operator's Feature-Creep cut (2026-12-24): Settings has no OUTBOUND
  // switch row, no duplicated Sync entry (the Sync card above is the one
  // entry, its Ride upload switch lives on the Sync screen), no storage facts
  // and no schema/version row.
  await expect(page.locator(".sb-screen-settings__sync")).toHaveCount(1);
  await expect(page.locator('[action="openSync"]')).toHaveCount(1);
  await expect(page.locator("sb-toggle-row")).toHaveCount(0);
  for (const word of [
    "signals",
    "permissions",
    "outbound",
    "schema",
    "migrated",
    "roll back",
    "ride upload",
    "planned workouts",
    "storage"
  ]) {
    expect(bodyText).not.toContain(word);
  }

  // The version line closes the Settings screen (not a shell footer).
  const footer = page.locator(".sb-screen-settings__footer");
  await expect(footer).toHaveText(`StatsBiker Version ${APP_VERSION}`);
  await expect(page.locator(".sb-app-shell__footer")).toHaveCount(0);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings compact at 390", violations)).toEqual([]);
});

test("the Athlete-name dialog: empty field, inline validation, Save re-renders the card, Cancel and Escape close", async ({
  page
}) => {
  await openSettings(page, 390);
  const athlete = page.locator(".sb-screen-settings__athlete-name");
  await athlete.locator("sb-button-secondary").click();

  const form = dialogForm(page, "sb-screen-settings__athlete-name-shell");
  await expect(form).toBeVisible();
  await expect(form.locator(".sb-dialog-form__title")).toHaveText("Athlete name");
  const input = form.locator("input");
  await expect(input).toHaveValue("");
  await expect(input).toHaveAttribute("maxlength", "40");
  await expect(input).toHaveAttribute("aria-label", "Athlete name");
  await expect(form.locator(".sb-screen-settings__hint")).toHaveText(
    "up to 40 characters · leave empty to show no name"
  );
  await expect(form.locator(".sb-screen-settings__error-text")).toBeHidden();
  await expect(form.locator(".sb-dialog-form__actions sb-button-secondary")).toHaveAttribute(
    "label",
    "Cancel"
  );
  await expect(form.locator(".sb-dialog-form__actions sb-button-primary")).toHaveAttribute(
    "label",
    "Save"
  );

  const openViolations = await collectLayoutViolations(page);
  expect(
    openViolations,
    formatViolations("Settings athlete-name dialog at 390", openViolations)
  ).toEqual([]);

  // A pasted or scripted over-long value shows the inline message and saves
  // nothing — the dialog stays open.
  await input.evaluate((element: HTMLInputElement) => {
    element.value = "a".repeat(41);
    element.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(form.locator(".sb-screen-settings__error-text")).toHaveText(
    "Use at most 40 characters with no line breaks."
  );
  await expect(form).toBeVisible();

  // A valid name goes through save_athlete_name; the card re-renders.
  await input.fill("Ada Lovelace");
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(athlete.locator(".sb-settings-card__number")).toHaveText("Ada Lovelace");
  await expect(athlete.locator(".sb-settings-card__caption")).toHaveText(
    "shown in the navigation rail"
  );
  await expect(athlete).not.toHaveAttribute("muted", "");

  // Re-open: the stored name is in the field; Cancel changes nothing.
  await athlete.locator("sb-button-secondary").click();
  await expect(form).toBeVisible();
  await expect(form.locator("input")).toHaveValue("Ada Lovelace");
  await form.locator("input").fill("Grace Hopper");
  await form.locator(".sb-dialog-form__actions sb-button-secondary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(athlete.locator(".sb-settings-card__number")).toHaveText("Ada Lovelace");

  // Escape closes a fresh dialog without saving either.
  await athlete.locator("sb-button-secondary").click();
  await expect(form).toBeVisible();
  await form.locator("input").fill("");
  await form.locator("input").press("Escape");
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(athlete.locator(".sb-settings-card__number")).toHaveText("Ada Lovelace");

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings athlete-name after save at 390", violations)).toEqual(
    []
  );
});

test("a saved athlete name shows in the wide rail foot — the line and its divider exist only while a name is set", async ({
  page
}) => {
  await openSettings(page, 1440);
  const rail = page.locator("sb-nav-rail");
  await expect(rail).toBeVisible();
  // Fresh store: no name, so neither the athlete line nor its divider is drawn.
  await expect(rail.locator(".sb-nav-rail__athlete")).toHaveCount(0);
  await expect(rail.locator(".sb-nav-rail__divider")).toHaveCount(0);

  const athlete = page.locator(".sb-screen-settings__athlete-name");
  const form = dialogForm(page, "sb-screen-settings__athlete-name-shell");
  await athlete.locator("sb-button-secondary").click();
  await form.locator("input").fill("Ada Lovelace");
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);

  // The rail foot shows the name under a 1 px divider right after the save.
  await expect(rail.locator(".sb-nav-rail__athlete")).toHaveText("Ada Lovelace");
  await expect(rail.locator(".sb-nav-rail__divider")).toHaveCount(1);
  await expect(rail.locator(".sb-nav-rail__foot .sb-nav-rail__athlete")).toBeVisible();

  const saveViolations = await collectLayoutViolations(page);
  expect(
    saveViolations,
    formatViolations("Settings wide with the rail athlete line at 1440", saveViolations)
  ).toEqual([]);

  // Clearing the name (empty = no name) drops the line and its divider again.
  await athlete.locator("sb-button-secondary").click();
  await expect(form.locator("input")).toHaveValue("Ada Lovelace");
  await form.locator("input").fill("");
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(athlete.locator(".sb-settings-card__number")).toHaveText("Not set");
  await expect(athlete).toHaveAttribute("muted", "");
  await expect(rail.locator(".sb-nav-rail__athlete")).toHaveCount(0);
  await expect(rail.locator(".sb-nav-rail__divider")).toHaveCount(0);
});

test("the FTP dialog: stepper, inline validation, Save re-renders the card, Escape closes", async ({
  page
}) => {
  await openSettings(page, 390);
  const ftp = page.locator(".sb-screen-settings__ftp");
  await ftp.locator("sb-button-secondary").click();

  const form = dialogForm(page, "sb-screen-settings__ftp-shell");
  await expect(form).toBeVisible();
  await expect(form.locator(".sb-dialog-form__title")).toHaveText("FTP");
  await expect(form.locator(".sb-dialog-form__body")).toBeHidden();
  await expect(form.locator(".sb-dialog-form__close")).toBeHidden();
  const input = form.locator("input");
  await expect(input).toHaveValue("200");
  await expect(input).toHaveAttribute("min", "150");
  await expect(input).toHaveAttribute("max", "400");
  await expect(form.locator(".sb-ftp-stepper__unit")).toHaveText("W");
  await expect(form.locator("sb-ftp-stepper .sb-ftp-stepper__step")).toHaveCount(4);
  await expect(form.locator("sb-ftp-stepper .sb-ftp-stepper__step")).toHaveText([
    "−5",
    "−1",
    "+1",
    "+5"
  ]);
  await expect(form.locator(".sb-screen-settings__hint")).toHaveText(
    "applies from the next segment boundary"
  );
  await expect(form.locator(".sb-dialog-form__actions sb-button-secondary")).toHaveAttribute(
    "label",
    "Cancel"
  );
  await expect(form.locator(".sb-dialog-form__actions sb-button-primary")).toHaveAttribute(
    "label",
    "Save"
  );

  // The four-button stepper moves in ±1 and ±5 W steps.
  await form.locator('button[aria-label="Increase FTP by 5 W"]').click();
  await expect(input).toHaveValue("205");
  await form.locator('button[aria-label="Increase FTP by 1 W"]').click();
  await expect(input).toHaveValue("206");
  await expect(
    form.locator('button[aria-label="Increase FTP by 5 W"]')
  ).toHaveAttribute("aria-label", "Increase FTP by 5 W");

  // Out-of-bounds text shows the inline message and sends nothing.
  await input.fill("999");
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(form.locator(".sb-screen-settings__error-text")).toHaveText(
    "Enter a whole number from 150 to 400 W."
  );
  await expect(form).toBeVisible();

  const openViolations = await collectLayoutViolations(page);
  expect(
    openViolations,
    formatViolations("Settings FTP dialog at 390", openViolations)
  ).toEqual([]);

  // A valid whole watt goes through save_settings (fixture answer: 230 W, not default).
  await input.fill("235");
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(ftp.locator(".sb-settings-card__number")).toHaveText("230");
  await expect(ftp.locator(".sb-settings-card__caption")).toHaveText(
    "applies from the next segment boundary"
  );

  // Escape closes a fresh dialog without changing the stored value.
  await ftp.locator("sb-button-secondary").click();
  await expect(form).toBeVisible();
  await form.locator("input").fill("280");
  await form.locator("input").press("Escape");
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(ftp.locator(".sb-settings-card__number")).toHaveText("230");

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings FTP after save at 390", violations)).toEqual([]);
});

test("the Max-HR dialog: Measured renders 185 bpm measured with the five band rows", async ({
  page
}) => {
  await openSettings(page, 390);
  const maxHr = page.locator(".sb-screen-settings__max-hr");
  await maxHr.locator("sb-button-secondary").click();

  const form = dialogForm(page, "sb-screen-settings__max-hr-shell");
  await expect(form).toBeVisible();
  await expect(form.locator(".sb-dialog-form__title")).toHaveText("Max heart rate");
  await expect(form.locator(".sb-segmented-control__label")).toHaveText([
    "Measured",
    "Estimate from age"
  ]);
  await expect(form.locator("sb-segmented-control")).toHaveAttribute("data-mode", "erg");

  const openViolations = await collectLayoutViolations(page);
  expect(
    openViolations,
    formatViolations("Settings Max-HR dialog at 390", openViolations)
  ).toEqual([]);

  await form.locator(".sb-screen-settings__measured input").fill("185");
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();

  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(maxHr.locator(".sb-settings-card__number")).toHaveText("185");
  await expect(maxHr.locator(".sb-settings-card__unit")).toHaveText("bpm");
  await expect(maxHr.locator(".sb-settings-card__caption")).toHaveText("measured");
  await expect(maxHr).not.toHaveAttribute("muted", "");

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
  // The stored FTP (225 W in the fixture) drives the power-zone watt ranges.
  await expect(page.locator(".sb-screen-settings__power-watts").first()).toHaveText("< 126 W");
  await expect(page.locator(".sb-screen-settings__sweet-spot")).toHaveText(
    "Sweet Spot · 88–94 % · 198–212 W"
  );

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings measured at 390", violations)).toEqual([]);
});

test("the Max-HR dialog: Estimate from age 34 renders 186 bpm estimated with the ±10–12 bpm note", async ({
  page
}) => {
  await openSettings(page, 390);
  const maxHr = page.locator(".sb-screen-settings__max-hr");
  await maxHr.locator("sb-button-secondary").click();
  const form = dialogForm(page, "sb-screen-settings__max-hr-shell");
  await expect(form).toBeVisible();

  await form.locator('.sb-segmented-control__option[data-option="sim"]').click();
  await expect(form.locator("sb-segmented-control")).toHaveAttribute("data-mode", "sim");
  const age = form.locator(".sb-screen-settings__estimate input");
  await expect(age).toBeVisible();

  // ISSUE-237 (L7): the Measured segment is a real button on the way back —
  // it swaps the age field for the bpm field, and Estimate from age swaps
  // them back.
  await form.locator('.sb-segmented-control__option[data-option="erg"]').click();
  await expect(form.locator("sb-segmented-control")).toHaveAttribute("data-mode", "erg");
  await expect(form.locator(".sb-screen-settings__measured input")).toBeVisible();
  await expect(form.locator(".sb-screen-settings__estimate input")).toBeHidden();
  await form.locator('.sb-segmented-control__option[data-option="sim"]').click();
  await expect(form.locator("sb-segmented-control")).toHaveAttribute("data-mode", "sim");
  await expect(age).toBeVisible();
  await expect(form.locator(".sb-screen-settings__measured input")).toBeHidden();

  await age.fill("34");
  await form.locator(".sb-screen-settings__estimate sb-button-secondary").click();
  await expect(form.locator(".sb-screen-settings__result")).toHaveText(
    "186 bpm · estimated ±10–12 bpm"
  );
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();

  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(maxHr.locator(".sb-settings-card__number")).toHaveText("186");
  await expect(maxHr.locator(".sb-settings-card__caption")).toHaveText("estimated ±10–12 bpm");
  await expect(page.locator("sb-hr-zone-row")).toHaveCount(5);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings estimated at 390", violations)).toEqual([]);
});

test("the wide Settings: the zones row pairs Power zones | Heart-rate zones of equal height, each row at its own height", async ({
  page
}) => {
  await openSettings(page, 1440);

  await expect(page.locator("sb-laptop-shell sb-screen-settings")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Settings");

  // issue 344 / 456: the Sync card is the entry into the Sync screen on the wide
  // composition too — same label, the three destination lines, caption and
  // `Manage…` action as on the phone.
  const syncCard = page.locator("sb-laptop-shell .sb-screen-settings__sync");
  await expect(syncCard.locator("sb-section-label")).toHaveText("Sync");
  await expect(syncCard.locator(".sb-settings-card__line")).toHaveCount(3);
  await expect(
    syncCard.locator('.sb-settings-card__line[data-destination="intervals"]')
  ).toHaveText("Intervals.icu · ••••");
  await expect(syncCard.locator('.sb-settings-card__line[data-destination="strava"]')).toHaveText(
    "Strava · ••••"
  );
  await expect(syncCard.locator('.sb-settings-card__line[data-destination="garmin"]')).toHaveText(
    "Garmin Connect · ••••"
  );
  await expect(syncCard.locator(".sb-settings-card__value")).toHaveAttribute(
    "data-credential-state",
    "saved"
  );
  await expect(syncCard.locator(".sb-settings-card__caption")).toHaveText(
    "nothing is uploaded until you connect"
  );
  await expect(syncCard.locator("sb-button-secondary")).toHaveAttribute("label", "Manage…");
  await expect(syncCard.locator("sb-button-secondary")).toHaveAttribute("action", "openSync");

  const boxes = await page.evaluate(() => {
    const pick = (selector: string): DOMRect => {
      const element = document.querySelector(selector);
      if (element === null) throw new Error(`missing ${selector}`);
      return element.getBoundingClientRect();
    };
    return {
      ftp: pick(".sb-screen-settings__ftp"),
      maxHr: pick(".sb-screen-settings__max-hr"),
      power: pick(".sb-screen-settings__power-zones"),
      zones: pick(".sb-screen-settings__zones"),
      devices: pick(".sb-screen-settings__devices"),
      connectionLog: pick(".sb-screen-settings__connection-log"),
      sync: pick(".sb-screen-settings__sync"),
      privacy: pick(".sb-screen-settings__privacy"),
      cluster: pick(".sb-screen-settings__cluster"),
      backup: pick(".sb-screen-settings__backup"),
      grid: pick(".sb-screen-settings__sections")
    };
  });

  // FTP and Max HR sit side by side in row 1 with the SAME height.
  expect(Math.abs(boxes.ftp.top - boxes.maxHr.top)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.ftp.height - boxes.maxHr.height)).toBeLessThanOrEqual(1);
  expect(boxes.maxHr.left).toBeGreaterThan(boxes.ftp.left);
  // The zones row: Power zones left, Heart-rate zones right, one shared
  // height (operator report 2026-12-20), both half the 1152 column.
  expect(Math.abs(boxes.power.top - boxes.zones.top)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.power.height - boxes.zones.height)).toBeLessThanOrEqual(1);
  expect(boxes.zones.left).toBeGreaterThan(boxes.power.left);
  expect(Math.abs(boxes.power.width - boxes.zones.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.power.width - boxes.ftp.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.power.left - boxes.ftp.left)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.zones.left - boxes.maxHr.left)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.power.width + boxes.zones.width + 16 - boxes.grid.width)).toBeLessThanOrEqual(
    2
  );
  // No free space: the taller zones row does not pad the other rows, so the
  // FTP | Max-HR row stays at its own (shorter) height.
  expect(boxes.power.height).toBeGreaterThan(boxes.ftp.height + 40);
  // UI-35: Devices | Connection log form the next half-width pair of equal
  // height; issue 344: Sync | Privacy & data close the grid as the last pair of
  // equal height.
  expect(Math.abs(boxes.devices.top - boxes.connectionLog.top)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.devices.height - boxes.connectionLog.height)).toBeLessThanOrEqual(1);
  expect(boxes.connectionLog.left).toBeGreaterThan(boxes.devices.left);
  expect(Math.abs(boxes.devices.width - boxes.ftp.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.devices.left - boxes.ftp.left)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.connectionLog.left - boxes.maxHr.left)).toBeLessThanOrEqual(1);
  // Each row keeps its own height: the longer sentence values of the
  // Devices | Connection log pair may wrap to a second line (never the FTP
  // row), while the pair stays equal to each other.
  expect(boxes.devices.height).toBeGreaterThanOrEqual(boxes.ftp.height);
  expect(boxes.devices.top).toBeGreaterThanOrEqual(boxes.zones.top + boxes.zones.height);
  expect(Math.abs(boxes.sync.top - boxes.privacy.top)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.sync.height - boxes.privacy.height)).toBeLessThanOrEqual(1);
  expect(boxes.privacy.left).toBeGreaterThan(boxes.sync.left);
  expect(Math.abs(boxes.sync.width - boxes.ftp.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.sync.left - boxes.ftp.left)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.privacy.left - boxes.maxHr.left)).toBeLessThanOrEqual(1);
  expect(boxes.sync.top).toBeGreaterThanOrEqual(
    boxes.connectionLog.top + boxes.connectionLog.height
  );
  // Cluster-Sync-MVP: the Cluster card closes the half-width grid as one
  // full-raster row under Sync | Privacy & data, before Backup & restore.
  expect(boxes.cluster.top).toBeGreaterThanOrEqual(boxes.privacy.top + boxes.privacy.height);
  expect(Math.abs(boxes.cluster.width - boxes.grid.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.cluster.left - boxes.ftp.left)).toBeLessThanOrEqual(1);
  // UI-42: the Backup & restore card closes the grid as one full-raster row.
  expect(boxes.backup.top).toBeGreaterThanOrEqual(boxes.cluster.top + boxes.cluster.height);
  expect(Math.abs(boxes.backup.width - boxes.grid.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.backup.left - boxes.ftp.left)).toBeLessThanOrEqual(1);

  // Saving 185 in the Max-HR dialog renders the five neutral HrZoneRow band
  // rows (one under another on the wide composition too).
  await page.locator(".sb-screen-settings__max-hr sb-button-secondary").click();
  const form = dialogForm(page, "sb-screen-settings__max-hr-shell");
  await form.locator(".sb-screen-settings__measured input").fill("185");
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();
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
  await expect(page.locator(".sb-screen-settings__band")).toHaveCount(0);
  // The power zones stay the seven rows with the stored FTP's watt ranges.
  await expect(page.locator(".sb-screen-settings__power-row")).toHaveCount(7);
  await expect(page.locator(".sb-screen-settings__power-watts").first()).toHaveText("< 126 W");
  // Both zone cards keep one height, but every row keeps the 44 px pitch of
  // the master: the spare height of the equal-height pair sits below the
  // shorter five-band HR list, never between its rows (operator report
  // 2026-12-20).
  const filled = await page.evaluate(() => {
    const pick = (selector: string): DOMRect => {
      const element = document.querySelector(selector);
      if (element === null) throw new Error(`missing ${selector}`);
      return element.getBoundingClientRect();
    };
    const rows = (selector: string): DOMRect[] =>
      [...document.querySelectorAll(selector)].map((element) => element.getBoundingClientRect());
    return {
      powerCard: pick(".sb-screen-settings__power-zones"),
      powerList: pick(".sb-screen-settings__power-list"),
      powerRows: rows(".sb-screen-settings__power-row"),
      sweetSpot: pick(".sb-screen-settings__sweet-spot"),
      zonesCard: pick(".sb-screen-settings__zones"),
      zoneList: pick(".sb-screen-settings__zone-list"),
      zoneRows: rows(".sb-screen-settings__zone-item")
    };
  });
  expect(Math.abs(filled.powerCard.height - filled.zonesCard.height)).toBeLessThanOrEqual(1);
  expect(filled.sweetSpot.bottom).toBeLessThanOrEqual(filled.powerCard.bottom);
  expect(filled.powerCard.bottom - filled.sweetSpot.bottom).toBeLessThanOrEqual(24);
  expect(filled.powerRows).toHaveLength(7);
  expect(filled.zoneRows).toHaveLength(5);
  for (const row of [...filled.powerRows, ...filled.zoneRows]) {
    expect(row.height).toBeGreaterThanOrEqual(44);
    expect(row.height).toBeLessThanOrEqual(45);
  }
  // 7 x 44 px and 5 x 44 px lists; the spare card height stays below the list.
  expect(Math.abs(filled.powerList.height - 7 * 44)).toBeLessThanOrEqual(1);
  expect(Math.abs(filled.zoneList.height - 5 * 44)).toBeLessThanOrEqual(1);
  expect(filled.zonesCard.bottom - filled.zoneList.bottom).toBeGreaterThan(24);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings wide at 1440", violations)).toEqual([]);
});

test("the zone rows keep one 44 px pitch with Max HR set — wide 1440 and compact 390", async ({
  page
}) => {
  for (const width of [390, 1440] as const) {
    await openSettings(page, width);
    await page.locator(".sb-screen-settings__max-hr sb-button-secondary").click();
    const form = dialogForm(page, "sb-screen-settings__max-hr-shell");
    await form.locator(".sb-screen-settings__measured input").fill("185");
    await form.locator(".sb-dialog-form__actions sb-button-primary").click();
    await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
    await expect(page.locator("sb-hr-zone-row")).toHaveCount(5);

    const boxes = await page.evaluate(() => {
      const pick = (selector: string): DOMRect => {
        const element = document.querySelector(selector);
        if (element === null) throw new Error(`missing ${selector}`);
        return element.getBoundingClientRect();
      };
      const rows = (selector: string): DOMRect[] =>
        [...document.querySelectorAll(selector)].map((element) =>
          element.getBoundingClientRect()
        );
      return {
        powerRows: rows(".sb-screen-settings__power-row"),
        hrRows: rows(".sb-screen-settings__zone-item"),
        powerList: pick(".sb-screen-settings__power-list"),
        zoneList: pick(".sb-screen-settings__zone-list"),
        powerCard: pick(".sb-screen-settings__power-zones"),
        zonesCard: pick(".sb-screen-settings__zones")
      };
    });
    expect(boxes.powerRows).toHaveLength(7);
    expect(boxes.hrRows).toHaveLength(5);
    const heights = [...boxes.powerRows, ...boxes.hrRows].map((row) => row.height);
    for (const height of heights) {
      expect(height, `row height at ${width} px`).toBeGreaterThanOrEqual(44);
      expect(height, `row height at ${width} px`).toBeLessThanOrEqual(45);
    }
    expect(Math.max(...heights) - Math.min(...heights)).toBeLessThanOrEqual(1);
    // The lists end after 7 x 44 px and 5 x 44 px — no row is stretched.
    expect(Math.abs(boxes.powerList.height - 7 * 44)).toBeLessThanOrEqual(1);
    expect(Math.abs(boxes.zoneList.height - 5 * 44)).toBeLessThanOrEqual(1);
    const lastHr = boxes.hrRows[boxes.hrRows.length - 1]!;
    expect(boxes.zoneList.bottom - lastHr.bottom).toBeLessThanOrEqual(1);
    expect(boxes.powerList.top).toBeLessThan(boxes.powerRows[0]!.bottom);
    if (width === 1440) {
      // The pair stays equal height; the spare height sits below the shorter
      // HR list, never between its rows.
      expect(Math.abs(boxes.powerCard.height - boxes.zonesCard.height)).toBeLessThanOrEqual(1);
      expect(boxes.zonesCard.bottom - boxes.zoneList.bottom).toBeGreaterThan(24);
    }

    const violations = await collectLayoutViolations(page);
    expect(
      violations,
      formatViolations(`Settings zones with Max HR at ${width}`, violations)
    ).toEqual([]);
  }
});

for (const width of WIDE_WIDTHS) {
  test(`the wide Settings holds the NFR-63 layout at ${width} px`, async ({ page }) => {
    await openSettings(page, width);
    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`Settings wide at ${width}`, violations)).toEqual([]);
  });
}

// ---- retention dialog and delete-old-rides confirmation ---------------------

async function openRetention(page: Page) {
  await page.locator(".sb-screen-settings__privacy sb-button-secondary").click();
  const form = dialogForm(page, "sb-screen-settings__retention-shell");
  await expect(form).toBeVisible();
  return form;
}

test("the Retention dialog: policy preview, nested delete confirmation and Apply over a re-open", async ({
  page
}) => {
  await openSettings(page, 390);
  const form = await openRetention(page);
  await expect(form.locator(".sb-dialog-form__title")).toHaveText("Retention");
  await expect(form.locator(".sb-dialog-form__actions sb-button-secondary")).toHaveAttribute(
    "label",
    "Cancel"
  );
  await expect(form.locator(".sb-dialog-form__actions sb-button-primary")).toHaveAttribute(
    "label",
    "Apply"
  );

  const rows = form.locator(".sb-screen-settings__policy-row");
  await expect(rows).toHaveCount(3);
  await expect(rows.locator(".sb-screen-settings__policy-label")).toHaveText([
    "Keep raw forever",
    "12 months",
    "6 months"
  ]);
  await expect(form.locator('.sb-screen-settings__policy-row[data-policy="keepForever"]')).toHaveAttribute(
    "aria-checked",
    "true"
  );
  await expect(form.locator(".sb-screen-settings__consequence")).toHaveText(
    "0 rides · nothing to delete"
  );
  await expect(form.locator(".sb-screen-settings__delete-old")).toHaveAttribute(
    "aria-disabled",
    "true"
  );

  // Picking 12 months re-reads retention_preview.
  await form.locator('.sb-screen-settings__policy-row[data-policy="months12"]').click();
  await expect(form.locator(".sb-screen-settings__consequence")).toHaveText(
    "2 rides older than 12 months"
  );
  await expect(form.locator(".sb-screen-settings__delete-old")).not.toHaveAttribute(
    "aria-disabled",
    "true"
  );

  const openViolations = await collectLayoutViolations(page);
  expect(
    openViolations,
    formatViolations("Settings retention dialog at 390", openViolations)
  ).toEqual([]);

  // Apply persists the policy and closes the dialog; the card re-renders.
  await form.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(
    page.locator(".sb-screen-settings__privacy .sb-settings-card__number")
  ).toHaveText("Retention · 12 months");

  // Back to Home and into Settings again: the harness kept the stored policy.
  await page.locator(".sb-screen-settings .sb-screen-header-phone__back").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();
  await page.locator("sb-screen-home .sb-screen-header-phone__action").click();
  await expect(page.locator(".sb-screen-settings__privacy")).toBeVisible();
  await expect(
    page.locator(".sb-screen-settings__privacy .sb-settings-card__number")
  ).toHaveText("Retention · 12 months");

  // Re-open: the stored policy is selected, the preview counts 2 old rides.
  const again = await openRetention(page);
  await expect(
    again.locator('.sb-screen-settings__policy-row[data-policy="months12"]')
  ).toHaveAttribute("aria-checked", "true");
  await expect(again.locator(".sb-screen-settings__consequence")).toHaveText(
    "2 rides older than 12 months"
  );

  // Delete old rides… opens the DialogDanger confirmation on top.
  await again.locator(".sb-screen-settings__delete-old").click();
  const danger = page.locator("sb-dialog-danger");
  await expect(danger).toBeVisible();
  await expect(danger.locator(".sb-dialog-danger__title")).toHaveText("Delete 2 rides?");
  await expect(danger.locator(".sb-dialog-danger__body")).toHaveText(
    "export in the ride detail first"
  );
  await expect(danger.locator("sb-button-secondary")).toHaveAttribute("label", "Cancel");
  await expect(danger.locator("sb-button-primary")).toHaveAttribute("label", "Delete 2 rides");
  // Cancel changes nothing; the retention dialog is still there.
  await danger.locator("sb-button-secondary").click();
  await expect(danger).toHaveCount(0);
  await expect(again).toBeVisible();

  // Confirm deletes the counted rides: the confirmation closes, the retention
  // dialog stays open (the fixture state cannot advance the count).
  await again.locator(".sb-screen-settings__delete-old").click();
  await expect(danger).toBeVisible();
  await danger.locator("sb-button-primary").click();
  await expect(danger).toHaveCount(0);
  await expect(again).toBeVisible();
  await expect(again.locator(".sb-dialog-form__actions sb-button-secondary")).toHaveAttribute(
    "label",
    "Cancel"
  );
  await again.locator(".sb-dialog-form__actions sb-button-secondary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings retention at 390", violations)).toEqual([]);
});

test("the Retention dialog closes on Cancel without saving and on the scrim", async ({ page }) => {
  await openSettings(page, 390);
  let form = await openRetention(page);
  await form.locator('.sb-screen-settings__policy-row[data-policy="months12"]').click();
  await expect(form.locator(".sb-screen-settings__consequence")).toHaveText(
    "2 rides older than 12 months"
  );
  await form.locator(".sb-dialog-form__actions sb-button-secondary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(
    page.locator(".sb-screen-settings__privacy .sb-settings-card__number")
  ).toHaveText("Retention · Keep raw forever");

  form = await openRetention(page);
  await expect(form.locator('.sb-screen-settings__policy-row[data-policy="keepForever"]')).toHaveAttribute(
    "aria-checked",
    "true"
  );
  // Escape closes without saving.
  await form.locator(".sb-screen-settings__policy-row").first().press("Escape");
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(
    page.locator(".sb-screen-settings__privacy .sb-settings-card__number")
  ).toHaveText("Retention · Keep raw forever");
});

test("the wide Settings carries the retention dialog and its confirmation at 1440 px", async ({
  page
}) => {
  await openSettings(page, 1440);
  const form = await openRetention(page);
  await expect(form.locator(".sb-screen-settings__consequence")).toHaveText(
    "0 rides · nothing to delete"
  );
  await form.locator('.sb-screen-settings__policy-row[data-policy="months12"]').click();
  await expect(form.locator(".sb-screen-settings__consequence")).toHaveText(
    "2 rides older than 12 months"
  );
  await form.locator(".sb-screen-settings__delete-old").click();
  const danger = page.locator("sb-dialog-danger");
  await expect(danger).toBeVisible();
  await expect(danger.locator(".sb-dialog-danger__title")).toHaveText("Delete 2 rides?");
  await danger.locator("sb-button-secondary").click();
  await expect(danger).toHaveCount(0);

  const violations = await collectLayoutViolations(page);
  expect(
    violations,
    formatViolations("Settings retention dialog wide at 1440", violations)
  ).toEqual([]);
});

// ---- UI-35: Devices card and Connection log export ---------------------------

test("the Connection log export dialog: Export JSON through the save dialog, written state, Done at 390 px", async ({
  page
}) => {
  await openSettings(page, 390);
  await page.locator(".sb-screen-settings__connection-log sb-button-secondary").click();

  const form = dialogForm(page, "sb-screen-settings__connection-log-shell");
  await expect(form).toBeVisible();
  await expect(form.locator(".sb-dialog-form__title")).toHaveText("Connection log");
  await expect(form.locator(".sb-dialog-form__body")).toHaveText("14 entries · last ride 2026-12-16");

  const options = form.locator(".sb-screen-settings__export-option");
  await expect(options).toHaveCount(2);
  await expect(form.locator('.sb-screen-settings__export-option[data-format="json"]')).toContainText(
    "Export JSON"
  );
  await expect(form.locator('.sb-screen-settings__export-option[data-format="text"]')).toContainText(
    "Export text"
  );
  // Choice state: the two option rows are the export actions, Cancel is the
  // lone dialog footer action (no primary).
  await expect(form.locator(".sb-dialog-form__actions sb-button-primary")).toBeHidden();
  await expect(form.locator(".sb-dialog-form__actions sb-button-secondary")).toHaveAttribute(
    "label",
    "Cancel"
  );
  const openViolations = await collectLayoutViolations(page);
  expect(
    openViolations,
    formatViolations("Settings connection log dialog at 390", openViolations)
  ).toEqual([]);

  await form.locator('.sb-screen-settings__export-option[data-format="json"]').click();
  await expect(form.locator(".sb-screen-settings__export-result")).toBeVisible();
  await expect(form.locator(".sb-screen-settings__export-file")).toHaveText(
    "2026-12-16_1800_connection-log.json"
  );
  await expect(form.locator(".sb-screen-settings__export-result .sb-screen-settings__hint")).toHaveText(
    "2 KB · 14 entries"
  );
  await expect(form.locator(".sb-screen-settings__export-place")).toHaveText(
    "/home/athlete/Downloads/2026-12-16_1800_connection-log.json"
  );
  await expect(form.locator(".sb-screen-settings__export-options")).toBeHidden();
  await expect(form.locator(".sb-dialog-form__actions sb-button-primary")).toHaveAttribute(
    "label",
    "Done"
  );
  await expect(form.locator(".sb-dialog-form__actions sb-button-secondary")).toBeHidden();
  // No Share, no Show in folder, no progress percentage in the dialog.
  const dialogText = (await form.innerText()).toLowerCase();
  expect(dialogText).not.toContain("share");
  expect(dialogText).not.toContain("show in folder");
  expect(dialogText).not.toContain("%");
  const writtenViolations = await collectLayoutViolations(page);
  expect(
    writtenViolations,
    formatViolations("Settings connection log written at 390", writtenViolations)
  ).toEqual([]);

  await form.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  // Focus returns to the card's action button.
  const focused = await page.evaluate(() => document.activeElement?.getAttribute("action"));
  expect(focused).toBe("openConnectionLog");
});

test("the wide Settings carries the Connection log dialog at 1440 px", async ({ page }) => {
  await openSettings(page, 1440);
  await page.locator(".sb-screen-settings__connection-log sb-button-secondary").click();
  const form = dialogForm(page, "sb-screen-settings__connection-log-shell");
  await expect(form).toBeVisible();
  await expect(form.locator(".sb-dialog-form__body")).toHaveText("14 entries · last ride 2026-12-16");
  const violations = await collectLayoutViolations(page);
  expect(
    violations,
    formatViolations("Settings connection log dialog wide at 1440", violations)
  ).toEqual([]);
});

test("the Devices card opens the Pair device screen compact and the Devices screen wide (UI-35)", async ({
  page
}) => {
  await openSettings(page, 390);
  await page.locator(".sb-screen-settings__devices sb-button-secondary").click();
  const pair = page.locator("sb-screen-pair");
  await expect(pair).toBeVisible();
  await expect(pair.locator("sb-screen-header-phone h1")).toHaveText("Add device");
  // Pair remembers its origin: back returns to Settings.
  await pair.locator("sb-screen-header-phone .sb-screen-header-phone__back").click();
  await expect(page.locator(".sb-screen-settings__devices")).toBeVisible();

  await openSettings(page, 1440);
  const devicesAction = page.locator(".sb-screen-settings__devices sb-button-secondary");
  await expect(devicesAction).toHaveAttribute("label", "Manage…");
  await devicesAction.click();
  await expect(page.locator("sb-laptop-shell sb-screen-devices")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Devices");
});

// ---- UI-42: Backup & restore entry and Restore starter workouts (DATA-10, WKT-25) ----

test("the Backup & restore card opens the flows and restores the starter workouts at 390 px", async ({
  page
}) => {
  await openSettings(page, 390);
  const backup = page.locator(".sb-screen-settings__backup");
  const actions = backup.locator(".sb-screen-settings__backup-action");

  // Back up now mounts the backup flow (UI-44): one element, mode backup.
  // The flow is a modal dialog over the page, so its own ✕ closes it before the
  // next entry is pressed.
  await actions.nth(0).click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(1);
  await expect(page.locator("sb-backup-flow")).toHaveAttribute("mode", "backup");
  await page.locator("sb-backup-flow .sb-backup-flow__close").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);

  // Restore… mounts the restore flow: the single element switches its mode.
  await actions.nth(1).click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(1);
  await expect(page.locator("sb-backup-flow")).toHaveAttribute("mode", "restore");
  await page.locator("sb-backup-flow .sb-backup-flow__close").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);

  // Restore starter workouts calls the command and renders the counts.
  await actions.nth(2).click();
  const status = backup.locator(".sb-screen-settings__starter-status");
  await expect(status).toBeVisible();
  await expect(status).toHaveText("2 added · 3 kept");
  await expect(status).toHaveAttribute("data-added", "2");
  await expect(status).toHaveAttribute("data-kept", "3");
  await expect(backup.locator(".sb-screen-settings__starter-error")).toBeHidden();

  // The retention entry on Privacy & data is unchanged and still opens.
  await page.locator(".sb-screen-settings__privacy sb-button-secondary").click();
  const retention = dialogForm(page, "sb-screen-settings__retention-shell");
  await expect(retention).toBeVisible();
  await retention.locator(".sb-dialog-form__actions sb-button-secondary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);

  const violations = await collectLayoutViolations(page);
  expect(
    violations,
    formatViolations("Settings Backup & restore at 390", violations)
  ).toEqual([]);
});

test("the wide Settings carries the Backup & restore card at 1440 px", async ({ page }) => {
  await openSettings(page, 1440);
  const backup = page.locator("sb-laptop-shell .sb-screen-settings__backup");
  await expect(backup.locator("sb-section-label")).toHaveText("Backup & restore");
  await expect(backup.locator(".sb-screen-settings__backup-action")).toHaveCount(3);

  await backup.locator(".sb-screen-settings__backup-action").nth(0).click();
  await expect(page.locator("sb-backup-flow")).toHaveAttribute("mode", "backup");
  await page.locator("sb-backup-flow .sb-backup-flow__close").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);
  await backup.locator(".sb-screen-settings__backup-action").nth(2).click();
  await expect(backup.locator(".sb-screen-settings__starter-status")).toHaveText(
    "2 added · 3 kept"
  );

  const violations = await collectLayoutViolations(page);
  expect(
    violations,
    formatViolations("Settings Backup & restore wide at 1440", violations)
  ).toEqual([]);
});

// ---- UI-44: the backup and restore flow (DATA-10, DSN-08, Q32 = c) ---------

test("the backup flow writes through the save dialog and the restore flow confirms and reports at 390 px", async ({
  page
}) => {
  await openSettings(page, 390);
  const backup = page.locator(".sb-screen-settings__backup");
  const actions = backup.locator(".sb-screen-settings__backup-action");

  // Backup: the choice state names the core's file in the native save dialog,
  // the store scope, the replica note and the no-key note.
  await actions.nth(0).click();
  const flow = page.locator("sb-backup-flow");
  await expect(flow).toHaveAttribute("data-mode", "backup");
  await expect(flow).toHaveAttribute("data-state", "choose");
  await expect(flow.locator(".sb-backup-flow__title")).toHaveText("Back up the store");
  await expect(flow.locator(".sb-backup-flow__destination")).toHaveText(
    "Native save dialog · statsbiker-backup-20261224-223000.json"
  );
  await expect(flow).toContainText("A replica is not a backup: a deletion replicates.");
  await expect(flow).toContainText("A backup carries no API key — sync asks for it again.");
  await expect(flow).not.toContainText("%");
  await expect(flow).not.toContainText("Show in folder");

  // Back up now: the fixture save dialog answers a path, backup_store answers
  // the written state (file name, size · ride count, full path) and Done
  // closes the flow.
  await flow.locator(".sb-backup-flow__backup").click();
  await expect(flow).toHaveAttribute("data-state", "written");
  await expect(flow.locator("sb-notice")).toHaveAttribute("label", "Backup written");
  await expect(flow.locator("sb-notice")).toHaveAttribute("cause", "3.9 MB · 47 rides");
  await expect(flow.locator(".sb-backup-flow__file-name")).toHaveText(
    "statsbiker-backup-20261224-223000.json"
  );
  await expect(flow.locator(".sb-backup-flow__place")).toHaveText(
    "/home/athlete/Downloads/statsbiker-backup-20261224-223000.json"
  );
  await flow.locator(".sb-backup-flow__done").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);

  // Restore: Choose file… opens the fixture open dialog, the facts and the
  // fresh-instance rule render, Restore confirms and the report follows.
  await actions.nth(1).click();
  const restore = page.locator("sb-backup-flow");
  await expect(restore).toHaveAttribute("data-mode", "restore");
  await expect(restore).toHaveAttribute("data-state", "choose");
  await expect(restore).toContainText("the store must hold no rides");
  await restore.locator(".sb-backup-flow__choose").click();
  await expect(restore).toHaveAttribute("data-state", "confirm");
  await expect(restore.locator(".sb-backup-flow__facts")).toHaveText("Format version 2 · 47 rides");
  await expect(restore.locator(".sb-backup-flow__rule-text")).toHaveText(
    "Into a fresh instance, not merged into this store."
  );
  await expect(restore).toContainText("Same ride IDs and summaries; samples spot-checked.");
  await expect(restore.locator(".sb-backup-flow__source")).toHaveText(
    "/home/athlete/Downloads/statsbiker-backup-20261224-223000.json"
  );
  await restore.locator(".sb-backup-flow__restore").click();
  await expect(restore).toHaveAttribute("data-state", "written");
  await expect(restore.locator("sb-notice")).toHaveAttribute("label", "Backup restored");
  await expect(restore.locator("sb-notice")).toHaveAttribute(
    "cause",
    "Format version 2 · 47 rides · 8 templates"
  );
  await expect(restore.locator(".sb-backup-flow__report-settings")).toHaveText(
    "Store settings restored"
  );
  await expect(restore.locator(".sb-backup-flow__report-skipped")).toBeHidden();
  await restore.locator(".sb-backup-flow__done").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Backup and restore flow at 390", violations)).toEqual([]);
});

test("a newer backup document is refused naming the version and the store stays untouched at 390 px", async ({
  page
}) => {
  await page.setViewportSize({ width: 390, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=settings&fixture=backup-newer");
  await expect(page.locator(".sb-screen-settings__ftp")).toBeVisible();

  await page.locator(".sb-screen-settings__backup-action").nth(1).click();
  const flow = page.locator("sb-backup-flow");
  await expect(flow).toHaveAttribute("data-mode", "restore");
  await flow.locator(".sb-backup-flow__choose").click();

  // The refusal names the found and the supported format version; no Restore
  // is offered, only another file or Cancel.
  await expect(flow).toHaveAttribute("data-state", "failed");
  await expect(flow.locator("sb-notice")).toHaveAttribute("label", "Could not read that backup");
  await expect(flow.locator("sb-notice")).toHaveAttribute(
    "cause",
    /backup format version 3 is not supported by this app \(it reads format version 2\)/
  );
  await expect(flow).toContainText("Nothing was written · the store is unchanged");
  await expect(flow.locator(".sb-backup-flow__retry")).toHaveCount(0);
  await expect(flow.locator(".sb-backup-flow__choose-again")).toHaveText("Choose another file…");

  await flow.locator(".sb-backup-flow__cancel").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Backup refusal at 390", violations)).toEqual([]);
});

test("the backup and restore flow renders in the wide Settings at 1440 px", async ({ page }) => {
  await openSettings(page, 1440);
  const backup = page.locator("sb-laptop-shell .sb-screen-settings__backup");
  const actions = backup.locator(".sb-screen-settings__backup-action");

  await actions.nth(0).click();
  const flow = page.locator("sb-backup-flow");
  await expect(flow).toHaveAttribute("data-mode", "backup");
  await expect(flow).toHaveAttribute("data-state", "choose");
  await flow.locator(".sb-backup-flow__backup").click();
  await expect(flow).toHaveAttribute("data-state", "written");
  await expect(flow.locator("sb-notice")).toHaveAttribute("label", "Backup written");

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Backup flow wide at 1440", violations)).toEqual([]);

  await flow.locator(".sb-backup-flow__done").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);
  await actions.nth(1).click();
  await expect(page.locator("sb-backup-flow")).toHaveAttribute("data-mode", "restore");
  await page.locator("sb-backup-flow .sb-backup-flow__choose").click();
  await expect(page.locator("sb-backup-flow")).toHaveAttribute("data-state", "confirm");
  await expect(page.locator("sb-backup-flow .sb-backup-flow__facts")).toHaveText(
    "Format version 2 · 47 rides"
  );
  const restoreViolations = await collectLayoutViolations(page);
  expect(
    restoreViolations,
    formatViolations("Restore confirm wide at 1440", restoreViolations)
  ).toEqual([]);
  await page.locator("sb-backup-flow .sb-backup-flow__cancel").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);
});

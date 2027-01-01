// v0.1.6 Settings — read-only cards + dialogs (Athlete name, FTP, Max HR,
// Retention) in the browser harness (PW-01, Q28 = a, Q35 = b, ANA-11, ANA-12,
// DSN-08, DATA-09, NFR-63; athlete name, power zones and the shared FTP
// stepper: operator report 2026-12-20).
//
// Runs over the BUILT ui/dist through the `?route=settings&fixture=default`
// harness (the fixture store is a fresh one: `maxHrBpm: null`, no bands, no
// athlete name, FTP 200 W):
//   - compact at 390 px: five labelled sections — ATHLETE with the five
//     read-only cards of one template: Athlete name (`Not set`, muted,
//     `Edit`), FTP (`200 W`, `defaults to 200 W`, `Edit`), Max heart rate
//     (`Not set`, muted, `Edit`), Power zones (seven ANA-11 rows + the Sweet
//     Spot band line), Heart-rate zones (`Set max heart rate first`, no band);
//     DEVICES (`Paired devices`, `Cluster` — #411: no Connection log row, the
//     log lives under Diagnostics), SYNC (`Intervals.icu · ••••` /
//     `Strava · ••••` / `Garmin Connect · ••••` — one line per destination,
//     issue 456 —, `nothing is uploaded until you connect`, the entry into the
//     Sync screen, issue 344), PRIVACY & DATA (`Retention · Keep raw forever`
//     over `Backup & restore`) and APP (`Diagnostics`, `Setup`); no Scale row
//     and no control-mode row; the version line closes the screen;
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

test("the compact Settings shows five sections with five cards and nine pref rows: no inline edit, no Scale row", async ({
  page
}) => {
  await openSettings(page, 390);

  await expect(page.locator("sb-screen-header-phone h1")).toHaveText("Settings");
  await expect(page.locator("sb-settings-card")).toHaveCount(5);
  await expect(page.locator("sb-pref-row-phone")).toHaveCount(9);
  await expect(page.locator("sb-pref-row-wide")).toHaveCount(0);

  // Issue 497: five labelled sections in the drawn order; each SectionLabel is
  // an h2 and the section's aria-labelledby points at it.
  const sections = page.locator("section.sb-screen-settings__section");
  await expect(sections).toHaveCount(5);
  expect(
    await sections.evaluateAll((elements) =>
      elements.map((element) => element.getAttribute("data-section"))
    )
  ).toEqual(["athlete", "devices", "sync", "privacy", "app"]);
  await expect(sections.locator("sb-section-label .sb-section-label__label")).toHaveText([
    "Athlete",
    "Devices",
    "Sync",
    "Privacy & data",
    "App"
  ]);
  expect(
    await sections.evaluateAll((elements) =>
      elements.map((element) => {
        const label = element.querySelector("sb-section-label");
        return label !== null && label.id === element.getAttribute("aria-labelledby");
      })
    )
  ).toEqual([true, true, true, true, true]);

  // No inline controls on the cards — the action button is the only control;
  // a pref row is the control itself.
  await expect(page.locator("sb-settings-card input")).toHaveCount(0);
  await expect(page.locator("sb-settings-card sb-stepper")).toHaveCount(0);
  await expect(page.locator("sb-pref-row")).toHaveCount(0);
  const bodyText = (await page.locator("sb-screen-settings").innerText()).toLowerCase();
  expect(bodyText).not.toContain("scale");
  expect(bodyText).not.toContain("control mode");

  // ATHLETE: the five cards of one template; every card title is an `h3`
  // 15/600, never a second overline.
  const athleteSection = page.locator(
    'section.sb-screen-settings__section[data-section="athlete"]'
  );
  await expect(athleteSection.locator("sb-settings-card")).toHaveCount(5);
  await expect(athleteSection.locator("sb-settings-card h3.sb-settings-card__label")).toHaveCount(5);
  await expect(athleteSection.locator("sb-settings-card sb-section-label")).toHaveCount(0);

  // 1. Athlete name: no default — `Not set`, muted, no caption.
  const athlete = page.locator(".sb-screen-settings__athlete-name");
  await expect(athlete.locator(".sb-settings-card__label")).toHaveText("Athlete name");
  await expect(athlete.locator(".sb-settings-card__number")).toHaveText("Not set");
  await expect(athlete.locator(".sb-settings-card__caption")).toBeHidden();
  await expect(athlete).toHaveAttribute("muted", "");
  await expect(athlete.locator("sb-button-secondary")).toHaveAttribute("label", "Edit");

  const ftp = page.locator(".sb-screen-settings__ftp");
  await expect(ftp.locator(".sb-settings-card__label")).toHaveText("FTP");
  await expect(ftp.locator(".sb-settings-card__number")).toHaveText("200");
  await expect(ftp.locator(".sb-settings-card__unit")).toHaveText("W");
  await expect(ftp.locator(".sb-settings-card__caption")).toHaveText("defaults to 200 W");
  await expect(ftp.locator("sb-button-secondary")).toHaveAttribute("label", "Edit");

  const maxHr = page.locator(".sb-screen-settings__max-hr");
  await expect(maxHr.locator(".sb-settings-card__label")).toHaveText("Max heart rate");
  await expect(maxHr.locator(".sb-settings-card__number")).toHaveText("Not set");
  await expect(maxHr).toHaveAttribute("muted", "");
  await expect(maxHr.locator(".sb-settings-card__caption")).toBeHidden();
  await expect(maxHr.locator("sb-button-secondary")).toHaveAttribute("label", "Edit");

  // 3. Power zones card: seven ANA-11 zones one under another plus the Sweet
  //    Spot band line; display only, no action button (operator report
  //    2026-12-20: power zones left of the heart-rate zones).
  const power = page.locator(".sb-screen-settings__power-zones");
  await expect(power.locator(".sb-settings-card__label")).toHaveText("Power zones");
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
  // The card order in ATHLETE: Power zones sits left of / above Heart-rate zones.
  const cardOrder = await athleteSection.locator("sb-settings-card").evaluateAll((elements) =>
    elements.map((card) =>
      [...card.classList].find((name) => name.startsWith("sb-screen-settings__"))
    )
  );
  expect(cardOrder).toEqual([
    "sb-screen-settings__athlete-name",
    "sb-screen-settings__ftp",
    "sb-screen-settings__max-hr",
    "sb-screen-settings__power-zones",
    "sb-screen-settings__zones"
  ]);

  const zones = page.locator(".sb-screen-settings__zones");
  await expect(zones.locator(".sb-settings-card__label")).toHaveText("Heart-rate zones");
  await expect(zones.locator(".sb-screen-settings__zones-empty")).toHaveText(
    "Set max heart rate first"
  );
  await expect(page.locator("sb-hr-zone-row")).toHaveCount(0);
  await expect(zones.locator(".sb-settings-card__action")).toBeHidden();

  // DEVICES: two pref rows — Paired devices and Cluster (#411: the Connection
  // log left Settings, it is one entry under Diagnostics). The row itself is
  // the control (`role="button"`, its own action name): no button inside, no
  // caption.
  const devicesSection = page.locator(
    'section.sb-screen-settings__section[data-section="devices"]'
  );
  await expect(devicesSection.locator("sb-pref-row-phone")).toHaveCount(2);
  await expect(devicesSection.locator(".sb-pref-row-phone__label")).toHaveText([
    "Paired devices",
    "Cluster"
  ]);
  await expect(devicesSection.locator(".sb-pref-row-phone__value")).toHaveText([
    "3 paired · BLE available",
    "1 paired · 1 connected · synced"
  ]);
  const devices = page.locator(".sb-screen-settings__paired-devices");
  await expect(devices).toHaveAttribute("action", "openDevices");
  await expect(devices).toHaveAttribute("role", "button");
  await expect(devices.locator(".sb-pref-row-phone__chevron")).toHaveText("›");
  await expect(devices.locator("sb-button-secondary")).toHaveCount(0);
  await expect(page.locator(".sb-screen-settings__cluster")).toHaveAttribute(
    "action",
    "openCluster"
  );
  // #411: no Connection log row and no connection-log wording in the hub.
  await expect(page.locator(".sb-screen-settings__connection-log")).toHaveCount(0);
  expect(bodyText).not.toContain("connection log");
  // Only the last visible row of a group carries no divider.
  expect(
    await devicesSection
      .locator("sb-pref-row-phone")
      .evaluateAll((elements) => elements.map((element) => element.hasAttribute("data-last")))
  ).toEqual([false, true]);

  // Row geometry at 390: every phone row is the content column (390 - 2 x 16 =
  // 358) and the 48 px master box; no row overflows or clips its text.
  const rowBoxes = await page.locator("sb-pref-row-phone").evaluateAll((elements) =>
    elements.map((element) => {
      const box = element.getBoundingClientRect();
      const clipped = [...element.querySelectorAll(".sb-pref-row-phone__label, .sb-pref-row-phone__value")].some(
        (node) => node.scrollHeight > node.clientHeight + 1
      );
      return { width: Math.round(box.width), height: Math.round(box.height), clipped };
    })
  );
  expect(rowBoxes).toHaveLength(9);
  for (const box of rowBoxes) {
    expect(box.width).toBe(358);
    expect(box.height).toBe(48);
    expect(box.clipped).toBe(false);
  }

  // SYNC: one row per destination (issue 344 / 456), the DSN-08 rule note under
  // the rows, never a key character.
  const syncSection = page.locator('section.sb-screen-settings__section[data-section="sync"]');
  await expect(syncSection.locator("sb-pref-row-phone")).toHaveCount(3);
  await expect(syncSection.locator(".sb-pref-row-phone__label")).toHaveText([
    "Intervals.icu",
    "Strava",
    "Garmin Connect"
  ]);
  await expect(syncSection.locator(".sb-pref-row-phone__value")).toHaveText([
    "••••",
    "••••",
    "••••"
  ]);
  expect(
    await syncSection.locator(".sb-screen-settings__sync-row").evaluateAll((elements) =>
      elements.map((element) => [
        element.getAttribute("data-destination"),
        element.getAttribute("data-credential-state"),
        element.getAttribute("action")
      ])
    )
  ).toEqual([
    ["intervals", "saved", "openSync"],
    ["strava", "saved", "openSync"],
    ["garmin", "saved", "openSync"]
  ]);
  await expect(syncSection).not.toContainText("7f2a");
  await expect(syncSection).not.toContainText("3b1c");
  await expect(syncSection).not.toContainText("9a4d");
  await expect(syncSection.locator(".sb-screen-settings__note")).toHaveText(
    "nothing is uploaded until you connect"
  );

  // PRIVACY & DATA: the Retention row over the value-less Backup & restore
  // row (issue 677 — the section has no card any more).
  const privacy = page.locator('section.sb-screen-settings__section[data-section="privacy"]');
  await expect(privacy.locator(".sb-pref-row-phone__label")).toHaveText([
    "Retention",
    "Backup & restore"
  ]);
  const retention = page.locator(".sb-screen-settings__retention");
  await expect(retention.locator(".sb-pref-row-phone__value")).toHaveText("Keep raw forever");
  await expect(retention).toHaveAttribute("action", "editRetention");
  await expect(privacy.locator(".sb-screen-settings__delete-old")).toHaveCount(0);
  await expect(privacy.locator("sb-settings-card")).toHaveCount(0);
  const backup = page.locator(".sb-screen-settings__backup");
  await expect(backup.locator(".sb-pref-row-phone__value")).toBeHidden();
  await expect(backup).toHaveAttribute("action", "openBackup");
  await expect(backup).toHaveAttribute("role", "button");
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);

  // APP: the Diagnostics and Setup rows (no value column).
  const appSection = page.locator('section.sb-screen-settings__section[data-section="app"]');
  await expect(appSection.locator(".sb-pref-row-phone__label")).toHaveText(["Diagnostics", "Setup"]);
  await expect(appSection.locator(".sb-pref-row-phone__value").first()).toBeHidden();
  const diagnosticsRow = page.locator(".sb-screen-settings__diagnostics");
  await expect(diagnosticsRow).toHaveAttribute("action", "openDiagnostics");
  await expect(diagnosticsRow).toHaveAttribute("role", "button");
  await expect(page.locator(".sb-screen-settings__setup")).toHaveAttribute("action", "openSetup");

  // No dialog is attached while nothing is open.
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);

  // The operator's Feature-Creep cut (2026-12-24): Settings has no OUTBOUND
  // switch row, no duplicated Sync entry, no storage facts and no schema row.
  await expect(page.locator('[action="openSync"]')).toHaveCount(3);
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

  // issue 344 / 456 / 497: the SYNC section on the wide master — three
  // `sb-pref-row-wide` rows (1152 x 56, no chevron), the DSN-08 rule note.
  const syncSection = page.locator(
    'sb-laptop-shell section.sb-screen-settings__section[data-section="sync"]'
  );
  await expect(syncSection.locator("sb-section-label .sb-section-label__label")).toHaveText("Sync");
  await expect(syncSection.locator("sb-pref-row-wide")).toHaveCount(3);
  await expect(syncSection.locator("sb-pref-row-phone")).toHaveCount(0);
  await expect(syncSection.locator(".sb-pref-row-wide__label")).toHaveText([
    "Intervals.icu",
    "Strava",
    "Garmin Connect"
  ]);
  await expect(syncSection.locator(".sb-pref-row-wide__value")).toHaveText([
    "••••",
    "••••",
    "••••"
  ]);
  expect(
    await syncSection.locator(".sb-screen-settings__sync-row").evaluateAll((elements) =>
      elements.map((element) => [
        element.getAttribute("data-destination"),
        element.getAttribute("data-credential-state"),
        element.getAttribute("action")
      ])
    )
  ).toEqual([
    ["intervals", "saved", "openSync"],
    ["strava", "saved", "openSync"],
    ["garmin", "saved", "openSync"]
  ]);
  await expect(syncSection.locator(".sb-screen-settings__note")).toHaveText(
    "nothing is uploaded until you connect"
  );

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
      paired: pick(".sb-screen-settings__paired-devices"),
      cluster: pick(".sb-screen-settings__cluster"),
      syncRow: pick('.sb-screen-settings__sync-row[data-destination="intervals"]'),
      retention: pick(".sb-screen-settings__retention"),
      backup: pick(".sb-screen-settings__backup"),
      diagnostics: pick(".sb-screen-settings__diagnostics"),
      setup: pick(".sb-screen-settings__setup"),
      grid: pick(".sb-screen-settings__cards"),
      sections: pick(".sb-screen-settings__sections")
    };
  });

  // ATHLETE: FTP and Max HR sit side by side with the SAME height; the zones
  // pair below them, one shared height (operator report 2026-12-20).
  expect(Math.abs(boxes.ftp.top - boxes.maxHr.top)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.ftp.height - boxes.maxHr.height)).toBeLessThanOrEqual(1);
  expect(boxes.maxHr.left).toBeGreaterThan(boxes.ftp.left);
  expect(Math.abs(boxes.power.top - boxes.zones.top)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.power.height - boxes.zones.height)).toBeLessThanOrEqual(1);
  expect(boxes.zones.left).toBeGreaterThan(boxes.power.left);
  expect(Math.abs(boxes.power.width - boxes.zones.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.power.width - boxes.ftp.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.power.left - boxes.ftp.left)).toBeLessThanOrEqual(1);
  expect(Math.abs(boxes.zones.left - boxes.maxHr.left)).toBeLessThanOrEqual(1);
  expect(
    Math.abs(boxes.power.width + boxes.zones.width + 16 - boxes.grid.width)
  ).toBeLessThanOrEqual(2);
  // No free space: the taller zones row does not pad the other rows, so the
  // FTP | Max-HR row stays at its own (shorter) height.
  expect(boxes.power.height).toBeGreaterThan(boxes.ftp.height + 40);

  // DEVICES / SYNC / PRIVACY & DATA / APP follow as full 1152 columns: every
  // wide row is the 1152 x 56 master and the rows stack in the drawn order
  // without gaps.
  const fullWidth = boxes.sections.width;
  expect(Math.abs(fullWidth - 1152)).toBeLessThanOrEqual(1);
  for (const box of [
    boxes.paired,
    boxes.cluster,
    boxes.syncRow,
    boxes.retention,
    boxes.backup,
    boxes.diagnostics,
    boxes.setup
  ]) {
    expect(Math.abs(box.width - fullWidth)).toBeLessThanOrEqual(1);
    expect(Math.round(box.height)).toBe(56);
  }
  expect(boxes.paired.top).toBeGreaterThanOrEqual(boxes.power.top + boxes.power.height);
  expect(boxes.cluster.top).toBeGreaterThanOrEqual(boxes.paired.top + boxes.paired.height);
  expect(boxes.syncRow.top).toBeGreaterThanOrEqual(boxes.cluster.top + boxes.cluster.height);
  expect(boxes.retention.top).toBeGreaterThanOrEqual(boxes.syncRow.top + boxes.syncRow.height);
  expect(boxes.backup.top).toBeGreaterThanOrEqual(boxes.retention.top + boxes.retention.height);
  expect(boxes.diagnostics.top).toBeGreaterThanOrEqual(boxes.backup.top + boxes.backup.height);
  expect(boxes.setup.top).toBeGreaterThanOrEqual(boxes.diagnostics.top + boxes.diagnostics.height);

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
  await page.locator(".sb-screen-settings__retention").click();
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
    page.locator(".sb-screen-settings__retention .sb-pref-row-phone__value")
  ).toHaveText("12 months");

  // Back to Home and into Settings again: the harness kept the stored policy.
  await page.locator(".sb-screen-settings .sb-screen-header-phone__back").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();
  await page.locator("sb-screen-home .sb-screen-header-phone__action").click();
  await expect(page.locator(".sb-screen-settings__retention")).toBeVisible();
  await expect(
    page.locator(".sb-screen-settings__retention .sb-pref-row-phone__value")
  ).toHaveText("12 months");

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
    "Deletes the 2 rides older than 12 months on this device."
  );
  await expect(danger.locator(".sb-delete-remote-option")).toHaveCount(0);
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
    page.locator(".sb-screen-settings__retention .sb-pref-row-phone__value")
  ).toHaveText("Keep raw forever");

  form = await openRetention(page);
  await expect(form.locator('.sb-screen-settings__policy-row[data-policy="keepForever"]')).toHaveAttribute(
    "aria-checked",
    "true"
  );
  // Escape closes without saving.
  await form.locator(".sb-screen-settings__policy-row").first().press("Escape");
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(
    page.locator(".sb-screen-settings__retention .sb-pref-row-phone__value")
  ).toHaveText("Keep raw forever");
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

/** Resolves a semantic colour token in the live document (no colour letters). */
async function tokenColour(page: Page, name: string): Promise<string> {
  return page.evaluate((tokenName) => {
    const probe = document.createElement("span");
    probe.style.color = `var(${tokenName})`;
    document.body.append(probe);
    const value = getComputedStyle(probe).color;
    probe.remove();
    return value;
  }, name);
}

// F4 (#545): the three policy rows share one height and one label line, the
// destructive row spans the field column (its right edge meets Apply's) and
// every state resolves from its token — unselected subtle, selected brand,
// disabled label from the action-disabled group, enabled label danger.
test("the Retention dialog option rows share one geometry and the destructive row spans the field column", async ({
  page
}) => {
  for (const width of [390, 1440] as const) {
    await openSettings(page, width);
    const form = await openRetention(page);
    const geo = await form.evaluate((el) => {
      const rows = [...el.querySelectorAll<HTMLElement>(".sb-screen-settings__policy-row")];
      const fields = el.querySelector<HTMLElement>(".sb-screen-settings__fields")!.getBoundingClientRect();
      const del = el.querySelector<HTMLElement>(".sb-screen-settings__delete-old")!;
      const delBox = del.getBoundingClientRect();
      const apply = el
        .querySelector<HTMLElement>(".sb-dialog-form__actions sb-button-primary")!
        .getBoundingClientRect();
      return {
        heights: rows.map((row) => Math.round(row.getBoundingClientRect().height)),
        labelX: rows.map((row) =>
          Math.round(
            row.querySelector<HTMLElement>(".sb-screen-settings__policy-label")!.getBoundingClientRect().x
          )
        ),
        radioX: rows.map((row) =>
          Math.round(
            row.querySelector<HTMLElement>(".sb-screen-settings__policy-radio")!.getBoundingClientRect().x
          )
        ),
        delX: Math.round(delBox.x),
        delW: Math.round(delBox.width),
        delRight: Math.round(delBox.right),
        fieldsW: Math.round(fields.width),
        applyRight: Math.round(apply.right),
        unselectedBorder: getComputedStyle(rows[1]!).borderTopColor,
        selectedBorder: getComputedStyle(rows[0]!).borderTopColor,
        disabledLabel: getComputedStyle(del).color
      };
    });
    expect(geo.heights).toEqual([62, 62, 62]);
    expect(geo.labelX).toEqual([width === 390 ? 70 : 571, width === 390 ? 70 : 571, width === 390 ? 70 : 571]);
    expect(geo.radioX).toEqual([width === 390 ? 46 : 547, width === 390 ? 46 : 547, width === 390 ? 46 : 547]);
    expect(geo.delX).toBe(width === 390 ? 33 : 534);
    expect(geo.delW).toBe(geo.fieldsW);
    expect(geo.delRight).toBe(geo.applyRight);
    expect(geo.unselectedBorder).toBe(await tokenColour(page, "--color-border-subtle"));
    expect(geo.selectedBorder).toBe(await tokenColour(page, "--color-accent-brand"));
    expect(geo.disabledLabel).toBe(await tokenColour(page, "--action-disabled-label"));

    await form.locator('.sb-screen-settings__policy-row[data-policy="months12"]').click();
    await expect(form.locator(".sb-screen-settings__consequence")).toHaveText(
      "2 rides older than 12 months"
    );
    const enabledLabel = await form
      .locator(".sb-screen-settings__delete-old")
      .evaluate((del) => getComputedStyle(del).color);
    expect(enabledLabel).toBe(await tokenColour(page, "--color-status-danger"));
  }
});

// ---- UI-35: the Devices row; #411 removed the Connection log entry ----------

test("Settings carries no Connection log entry in either width — the log lives under Diagnostics (#411)", async ({
  page
}) => {
  await openSettings(page, 390);
  await expect(page.locator(".sb-screen-settings__connection-log")).toHaveCount(0);
  expect((await page.locator("sb-screen-settings").innerText()).toLowerCase()).not.toContain(
    "connection log"
  );

  await openSettings(page, 1440);
  await expect(page.locator(".sb-screen-settings__connection-log")).toHaveCount(0);
  expect(
    (await page.locator("sb-laptop-shell sb-screen-settings").innerText()).toLowerCase()
  ).not.toContain("connection log");
});

test("the Devices card opens the Pair device screen compact and the Devices screen wide (UI-35)", async ({
  page
}) => {
  await openSettings(page, 390);
  await page.locator(".sb-screen-settings__paired-devices").click();
  const pair = page.locator("sb-screen-pair");
  await expect(pair).toBeVisible();
  await expect(pair.locator("sb-screen-header-phone h1")).toHaveText("Add device");
  // Pair remembers its origin: back returns to Settings.
  await pair.locator("sb-screen-header-phone .sb-screen-header-phone__back").click();
  await expect(page.locator(".sb-screen-settings__paired-devices")).toBeVisible();

  await openSettings(page, 1440);
  const devicesRow = page.locator("sb-laptop-shell .sb-screen-settings__paired-devices");
  await expect(devicesRow).toHaveAttribute("action", "openDevices");
  await expect(devicesRow.locator(".sb-pref-row-wide__value")).toHaveText(
    "3 paired · BLE available"
  );
  await devicesRow.click();
  await expect(page.locator("sb-laptop-shell sb-screen-devices")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Devices");
});

// ---- UI-42 / issue 677: Backup & restore row, dialog and Restore starter workouts ----

test("the Backup & restore row opens its dialog, the flows and restores the starter workouts at 390 px", async ({
  page
}) => {
  await openSettings(page, 390);
  const backup = page.locator(".sb-screen-settings__backup");
  const dialog = dialogForm(page, "sb-screen-settings__backup-shell");

  // The row is the control: tapping it opens the Backup & restore dialog.
  await backup.click();
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".sb-dialog-form__title")).toHaveText("Backup & restore");
  await expect(dialog.locator(".sb-screen-settings__hint")).toHaveText(
    "A replica is not a backup: a deletion replicates."
  );
  const actions = dialog.locator(".sb-screen-settings__backup-action");
  await expect(actions).toHaveCount(2);
  expect(
    await actions.evaluateAll((elements) => elements.map((el) => el.getAttribute("label")))
  ).toEqual(["Restore…", "Restore starter workouts"]);
  expect(
    await actions.evaluateAll((elements) => elements.map((el) => el.getAttribute("action")))
  ).toEqual(["restoreBackup", "restoreStarters"]);
  await expect(dialog.locator(".sb-dialog-form__actions sb-button-secondary")).toHaveAttribute(
    "label",
    "Close"
  );
  await expect(dialog.locator(".sb-dialog-form__actions sb-button-primary")).toHaveAttribute(
    "label",
    "Back up now"
  );
  await expect(dialog.locator(".sb-screen-settings__starter-status")).toBeHidden();
  await expect(dialog.locator(".sb-screen-settings__starter-error")).toBeHidden();

  const openViolations = await collectLayoutViolations(page);
  expect(
    openViolations,
    formatViolations("Settings Backup & restore dialog at 390", openViolations)
  ).toEqual([]);

  // Back up now closes the dialog and mounts the backup flow (UI-44).
  await dialog.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(page.locator("sb-backup-flow")).toHaveCount(1);
  await expect(page.locator("sb-backup-flow")).toHaveAttribute("mode", "backup");
  await page.locator("sb-backup-flow .sb-backup-flow__close").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);
  await expect(backup).toBeFocused();

  // Restore… re-enters through the row → dialog → body secondary.
  await backup.click();
  await dialog.locator(".sb-screen-settings__backup-action").nth(0).click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(1);
  await expect(page.locator("sb-backup-flow")).toHaveAttribute("mode", "restore");
  await page.locator("sb-backup-flow .sb-backup-flow__close").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);
  await expect(backup).toBeFocused();

  // Restore starter workouts calls the command and renders the counts inside
  // the dialog.
  await backup.click();
  await dialog.locator(".sb-screen-settings__backup-action").nth(1).click();
  const status = dialog.locator(".sb-screen-settings__starter-status");
  await expect(status).toBeVisible();
  await expect(status).toHaveText("2 added · 3 kept");
  await expect(status).toHaveAttribute("data-added", "2");
  await expect(status).toHaveAttribute("data-kept", "3");
  await expect(dialog.locator(".sb-screen-settings__starter-error")).toBeHidden();

  // Close returns to the hub with focus on the row.
  await dialog.locator(".sb-dialog-form__actions sb-button-secondary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(backup).toBeFocused();

  // The retention entry on Privacy & data is unchanged and still opens.
  await page.locator(".sb-screen-settings__retention").click();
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

test("the wide Settings opens the Backup & restore dialog from its row at 1440 px", async ({ page }) => {
  await openSettings(page, 1440);
  const backup = page.locator("sb-laptop-shell .sb-screen-settings__backup");
  await expect(backup.locator(".sb-pref-row-wide__label")).toHaveText("Backup & restore");
  await expect(backup.locator(".sb-pref-row-wide__value")).toBeHidden();

  await backup.click();
  const dialog = dialogForm(page, "sb-screen-settings__backup-shell");
  await expect(dialog).toBeVisible();
  const openViolations = await collectLayoutViolations(page);
  expect(
    openViolations,
    formatViolations("Settings Backup & restore dialog wide at 1440", openViolations)
  ).toEqual([]);

  await dialog.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(page.locator("sb-backup-flow")).toHaveAttribute("mode", "backup");
  await page.locator("sb-backup-flow .sb-backup-flow__close").click();
  await expect(page.locator("sb-backup-flow")).toHaveCount(0);

  await backup.click();
  await dialog.locator(".sb-screen-settings__backup-action").nth(1).click();
  await expect(dialog.locator(".sb-screen-settings__starter-status")).toHaveText(
    "2 added · 3 kept"
  );
  await dialog.locator(".sb-dialog-form__actions sb-button-secondary").click();
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);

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
  const openBackupDialog = async () => {
    await page.locator(".sb-screen-settings__backup").click();
    const dialog = dialogForm(page, "sb-screen-settings__backup-shell");
    await expect(dialog).toBeVisible();
    return dialog;
  };

  // Backup: the dialog carries the DATA-10 caption once; the flow names the
  // core's file in the native save dialog and the no-key note.
  const backupDialog = await openBackupDialog();
  await expect(backupDialog.locator(".sb-screen-settings__hint")).toHaveText(
    "A replica is not a backup: a deletion replicates."
  );
  await backupDialog.locator(".sb-dialog-form__actions sb-button-primary").click();
  const flow = page.locator("sb-backup-flow");
  await expect(flow).toHaveAttribute("data-mode", "backup");
  await expect(flow).toHaveAttribute("data-state", "choose");
  await expect(flow.locator(".sb-backup-flow__title")).toHaveText("Back up the store");
  await expect(flow.locator(".sb-backup-flow__destination")).toHaveText(
    "Native save dialog · statsbiker-backup-20261224-223000.json"
  );
  await expect(flow).not.toContainText("A replica is not a backup: a deletion replicates.");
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

  // Restore: the dialog's `Restore…` opens the restore flow; Choose file… opens
  // the fixture open dialog, the facts and the fresh-instance rule render,
  // Restore confirms and the report follows.
  const restoreDialog = await openBackupDialog();
  await restoreDialog.locator(".sb-screen-settings__backup-action").nth(0).click();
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

  await page.locator(".sb-screen-settings__backup").click();
  const dialog = dialogForm(page, "sb-screen-settings__backup-shell");
  await dialog.locator(".sb-screen-settings__backup-action").nth(0).click();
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
  const dialog = dialogForm(page, "sb-screen-settings__backup-shell");

  await backup.click();
  await dialog.locator(".sb-dialog-form__actions sb-button-primary").click();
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
  await backup.click();
  await dialog.locator(".sb-screen-settings__backup-action").nth(0).click();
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

test("a broken cluster read shows `Could not read` on the Settings Cluster row and opens the Cluster screen with its error state (issue 759)", async ({
  page
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=settings&fixture=cluster-permission");
  const row = page.locator(".sb-screen-settings__cluster");
  await expect(row).toBeVisible();
  await expect(row).toHaveAttribute("data-state", "failed");
  await expect(row.locator(".sb-pref-row-phone__value")).toHaveText("Could not read");
  await row.click();
  const cluster = page.locator("sb-screen-cluster");
  await expect(cluster).toHaveAttribute("data-phase", "error");
  const emptyState = cluster.locator("sb-empty-state");
  await expect(emptyState).toHaveAttribute("title", "Could not read the cluster state");
  await expect(emptyState).toHaveAttribute("action-label", "Retry");
});

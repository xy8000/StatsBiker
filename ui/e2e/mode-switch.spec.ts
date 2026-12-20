// The refused mode switch in the browser harness (operator report 2026-12-20,
// DEV-05, WKT-18, NTC-02, NFR-27, NFR-63).
//
// Runs over the BUILT ui/dist through `?route=workout&fixture=no-device`: a
// planned workout with no trainer connected. ERG → SIM writes nothing and is
// allowed (release_to_sim_without_control); SIM → ERG is refused with the
// core's DEV-05 "no device connected" — the direction that used to drop the
// shell into its error state and unmount the ride.
//
// Proven in a real layout engine:
//   - ERG → SIM answers the SIM snapshot and the switch reads SIM, no hint;
//   - SIM → ERG is refused without a crash: the shell's error view stays
//     hidden, the workout screen stays up, the switch falls back to SIM and
//     the reserved notice box (phone status row / laptop rail) names the cause
//     — "Mode not changed" / "Trainer not connected" — with no dialog on the
//     laptop and no action slots;
//   - a tap on the hint dismisses it locally;
//   - the layout gate holds at 390 px and 1440 px with the hint visible.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const SCREEN = "sb-app-shell .sb-app-shell__screen > sb-screen-workout";
const PHONE = { width: 390, height: 844 };
const WIDE = { width: 1440, height: 900 };
const FIXTURE = "no-device";

function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  return errors;
}

async function openNoDeviceRide(
  page: Page,
  viewport: { width: number; height: number }
): Promise<void> {
  await page.setViewportSize(viewport);
  await page.goto(`/?route=workout&fixture=${FIXTURE}`);
  await page.locator(SCREEN).waitFor({ state: "visible" });
}

test("phone: ERG → SIM works without a trainer, SIM → ERG is refused elegantly and the ride stays up", async ({
  page
}) => {
  const errors = watchErrors(page);
  await openNoDeviceRide(page, PHONE);

  const modeSwitch = page.locator("sb-screen-workout sb-segmented-control");
  await expect(modeSwitch).toHaveAttribute("data-mode", "erg");
  await expect(page.locator(SCREEN)).toBeVisible();

  // ERG → SIM is allowed with no control channel: no release write, no hint.
  await modeSwitch.locator('[data-option="sim"]').click();
  await expect(modeSwitch).toHaveAttribute("data-mode", "sim");
  await expect(page.locator("sb-screen-workout sb-notice")).toHaveCount(0);

  // SIM → ERG is refused with DEV-05 ("no device connected"). No crash: the
  // error view stays hidden, the workout screen stays mounted, the switch
  // falls back to SIM and the reserved status row names the cause.
  await modeSwitch.locator('[data-option="erg"]').click();
  await expect(modeSwitch).toHaveAttribute("data-mode", "sim");
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();
  await expect(page.locator(SCREEN)).toBeVisible();
  const hint = page.locator("sb-screen-workout sb-notice");
  await expect(hint).toBeVisible();
  await expect(hint).toHaveAttribute("data-tone", "warning");
  await expect(hint.locator(".sb-notice__label")).toHaveText("Mode not changed");
  await expect(hint.locator(".sb-notice__cause")).toHaveText("Trainer not connected");
  // The hint is the standing row in the gauge's reserved band (NTC-01); the
  // notice dialog stays closed (its shell is mounted but hidden on the phone).
  await expect(page.locator("sb-notice-dialog")).toBeHidden();
  await expect(page.locator(".sb-screen-workout__notice-shell")).toBeHidden();
  await expect(page.locator(".sb-screen-workout__scrim")).toBeHidden();

  // The switch is still usable: the ride polls, the screen has not fallen into
  // an error state, and the hint holds the layout gate at 390 px.
  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("refused mode switch at 390", violations)).toEqual([]);

  // A tap on the hint dismisses it locally; the ride screen stays up.
  await hint.locator("button").click();
  await expect(page.locator("sb-screen-workout sb-notice")).toHaveCount(0);
  await expect(page.locator(SCREEN)).toBeVisible();
  await expect(modeSwitch).toHaveAttribute("data-mode", "sim");
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();

  expect(errors).toEqual([]);
});

test("laptop: the refused switch shows in the reserved notice rail, with no dialog and no crash", async ({
  page
}) => {
  const errors = watchErrors(page);
  await openNoDeviceRide(page, WIDE);

  const modeSwitch = page.locator("sb-screen-workout sb-segmented-control");
  await expect(modeSwitch).toHaveAttribute("data-mode", "erg");

  await modeSwitch.locator('[data-option="sim"]').click();
  await expect(modeSwitch).toHaveAttribute("data-mode", "sim");

  await modeSwitch.locator('[data-option="erg"]').click();
  await expect(modeSwitch).toHaveAttribute("data-mode", "sim");
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();
  await expect(page.locator(SCREEN)).toBeVisible();
  await expect(page.locator("sb-notice-dialog")).toHaveCount(0);

  // The reserved rail band carries the row with the cause and no slots.
  const railRow = page.locator(".sb-screen-workout__rail-notice");
  await expect(railRow).toBeVisible();
  await expect(railRow).toHaveAttribute("data-tone", "warning");
  await expect(railRow.locator(".sb-notice__label")).toHaveText("Mode not changed");
  await expect(railRow.locator(".sb-notice__cause")).toHaveText("Trainer not connected");
  await expect(page.locator(".sb-screen-workout__rail-pause")).toBeHidden();
  await expect(page.locator(".sb-screen-workout__rail-sim")).toBeHidden();
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-rail", "recoverable");

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("refused mode switch at 1440", violations)).toEqual([]);

  // A tap on the rail row dismisses the local hint; the band empties again.
  await railRow.locator("button").click();
  await expect(railRow).toBeHidden();
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-rail", "empty");
  await expect(page.locator(SCREEN)).toBeVisible();

  expect(errors).toEqual([]);
});

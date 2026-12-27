// #462 finding 11 (DATA-01): a ride a crash or kill left unfinished is waiting.
//
// Runs over the BUILT ui/dist through the `?route=…&fixture=unfinished`
// harness (the set's `home_state` carries `unfinishedRideId` and
// `canFreeRide: false`; the harness clears the marker once `start_fresh` or
// `resume_unfinished_ride` ran, like the core does):
//   - 01 Home shows the offer at the TOP of the content, above Start workout,
//     the planned entry and the devices; Start workout is disabled and Free
//     ride is absent while the ride waits;
//   - the Workouts tab is gated: the offer replaces the library, the phone tab
//     bar stays, and Start fresh reloads the chooser into the library;
//   - a deep-linked pre-ride check shows the offer and no GO;
//   - Ride start and the free-ride step show the offer instead of the option
//     cards / the Start action;
//   - the wide laptop chooser shows the offer instead of the library;
//   - Resume on the offer continues the waiting ride into 04 Workout.
// The raw `unfinished ride … is waiting` refusal never reaches the shell's
// error state on any of these paths.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";

const RIDE_ID = "ride-2026-12-15-01";
const PHONE = { width: 390, height: 844 } as const;
const WIDE = { width: 1440, height: 900 } as const;
const OFFER = "sb-unfinished-ride-offer";
const OFFER_BUTTONS = ".sb-unfinished-offer__actions > sb-button-secondary";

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

test("Home shows the unfinished-ride offer at the top and disables Start workout", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=unfinished");
  await expect(page.locator("sb-screen-home")).toBeVisible();

  const offer = page.locator(`sb-screen-home ${OFFER}`);
  await expect(offer).toBeVisible();
  await expect(offer).toHaveAttribute("ride-id", RIDE_ID);
  await expect(offer.locator(OFFER_BUTTONS)).toHaveText(["Resume", "Start fresh"]);

  // Above the primary actions: the waiting ride is the first block.
  const start = page.locator("sb-screen-home .sb-screen-home__actions > sb-button-primary");
  const offerBox = await offer.boundingBox();
  const startBox = await start.boundingBox();
  expect(offerBox).not.toBeNull();
  expect(startBox).not.toBeNull();
  expect(offerBox?.y ?? 0).toBeLessThan(startBox?.y ?? 0);

  // The start entries are inoperable while the ride waits.
  await expect(start).toHaveAttribute("aria-disabled", "true");
  await expect(
    page.locator("sb-screen-home .sb-screen-home__actions > sb-button-secondary")
  ).toHaveCount(0);
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();
  expect(errors).toEqual([]);
});

test("the Workouts tab is gated and Start fresh reloads the chooser into the library", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=unfinished");
  await expect(page.locator("sb-screen-home")).toBeVisible();

  await page
    .locator("sb-screen-home sb-tab-bar .sb-tab-bar__slot[data-item='workouts']")
    .click();
  const screen = page.locator("sb-screen-choose-workout");
  await expect(screen).toBeVisible();
  await expect(screen.locator(OFFER)).toBeVisible();
  await expect(screen.locator(".sb-screen-choose-workout__row")).toHaveCount(0);
  await expect(screen.locator("sb-tab-bar")).toBeVisible();
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();

  // Start fresh finalises the recovered ride; the chooser re-reads home_state.
  await screen.locator(OFFER_BUTTONS).nth(1).click();
  await expect(screen.locator(OFFER)).toHaveCount(0);
  await expect(screen.locator(".sb-screen-choose-workout__row").first()).toBeVisible();
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();
  expect(errors).toEqual([]);
});

test("a deep-linked pre-ride check shows the offer and no GO", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=preRide&fixture=unfinished");

  const screen = page.locator("sb-screen-pre-ride-check");
  await expect(screen.locator(OFFER)).toBeVisible();
  await expect(screen.locator(".sb-screen-pre-ride-check__plan")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-pre-ride-check__footer")).toBeHidden();
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();
  expect(errors).toEqual([]);
});

test("Ride start and the free-ride step show the offer instead of the start paths", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);

  await page.goto("/?route=rideStart&fixture=unfinished");
  const rideStart = page.locator("sb-screen-ride-start");
  await expect(rideStart.locator(OFFER)).toBeVisible();
  await expect(rideStart.locator("[data-option]")).toHaveCount(0);
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();

  await page.goto("/?route=freeRideStart&fixture=unfinished");
  const freeStep = page.locator("sb-screen-free-ride-start");
  await expect(freeStep.locator(OFFER)).toBeVisible();
  await expect(freeStep.locator(".sb-screen-free-ride-start__actions")).toHaveCount(0);
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();
  expect(errors).toEqual([]);
});

test("the wide laptop chooser shows the offer instead of the library", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=choose&fixture=unfinished");

  const screen = page.locator("sb-screen-choose-workout");
  await expect(screen.locator(OFFER)).toBeVisible();
  await expect(screen.locator(".sb-screen-choose-workout__wide-layout")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-choose-workout__row")).toHaveCount(0);
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();
  expect(errors).toEqual([]);
});

test("Resume on the Home offer continues the waiting ride", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=unfinished");
  await expect(page.locator(`sb-screen-home ${OFFER}`)).toBeVisible();

  await page.locator(`sb-screen-home ${OFFER} ${OFFER_BUTTONS}`).first().click();
  await expect(page.locator("sb-screen-workout")).toBeVisible();
  await expect(page.locator(".sb-app-shell__error")).toBeHidden();
  expect(errors).toEqual([]);
});

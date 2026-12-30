// UI-24 — the v0.2 routes, the phone tab bar and the nav wiring in the
// browser harness (Q27 = a, PLT-19, NFR-63).
//
// Runs over the BUILT ui/dist through the `?route=…&fixture=default` harness:
//   - the phone tab bar (Home · Workouts · Ride · History) sits on Home and
//     History, marks the active slot and routes each slot;
//   - the Home header gear opens the settings route and the settings back
//     control returns to the route it was entered from (Home);
//   - the wide NavRail reaches History (L12 route), Settings (L07 route) and
//     the full-bleed Ride route, and a History row opens the ride details on
//     the summary route, keeping History active with a back chevron;
//   - the placeholder routes boot with no console error.
//
// The six-width layout gate for the three new routes lives in smoke.spec.ts
// (ROUTES); this file proves the wiring between them.

import { expect, test, type Page } from "@playwright/test";

/** Collect every console error and uncaught page error from now on. */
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

const PHONE = { width: 390, height: 844 } as const;
const WIDE = { width: 1440, height: 900 } as const;

test("the phone tab bar renders four slots and routes Home / Workouts / History", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-screen-home")).toBeVisible();

  const bar = page.locator("sb-screen-home sb-tab-bar");
  await expect(bar).toBeVisible();
  await expect(bar.locator(".sb-tab-bar__slot")).toHaveCount(4);
  await expect(bar.locator(".sb-tab-bar__label")).toHaveText(["Home", "Workouts", "Ride", "History"]);
  await expect(bar.locator(".sb-tab-bar__slot[data-item='home']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  // 56 px master height (NFR-63 floor 44).
  const barBox = await bar.boundingBox();
  if (barBox === null) throw new Error("tab bar has no box");
  expect(Math.round(barBox.height)).toBe(56);

  await bar.locator(".sb-tab-bar__slot[data-item='history']").click();
  const history = page.locator("sb-screen-history");
  await expect(history).toBeVisible();
  await expect(history.locator("sb-screen-header-phone h1")).toHaveText("History");
  await expect(
    history.locator("sb-tab-bar .sb-tab-bar__slot[data-item='history']")
  ).toHaveAttribute("aria-current", "page");

  await history.locator("sb-tab-bar .sb-tab-bar__slot[data-item='workouts']").click();
  await expect(page.locator("sb-screen-choose-workout")).toBeVisible();

  await page.goto("/?route=history&fixture=default");
  await expect(page.locator("sb-screen-history")).toBeVisible();
  await page.locator("sb-screen-history sb-tab-bar .sb-tab-bar__slot[data-item='home']").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();

  expect(errors).toEqual([]);
});

test("the Ride tab opens the ride-start screen — no ride starts until an option is chosen", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-screen-home")).toBeVisible();

  await page.locator("sb-screen-home sb-tab-bar .sb-tab-bar__slot[data-item='ride']").click();
  const start = page.locator("sb-screen-ride-start");
  await expect(start).toBeVisible();
  await expect(start.locator("sb-screen-header-phone h1")).toHaveText("Ride");
  await expect(start.locator("sb-tab-bar .sb-tab-bar__slot[data-item='ride']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  await expect(start.getByRole("button", { name: "Choose workout" })).toBeVisible();
  await expect(start.getByRole("button", { name: "Free ride" })).toBeVisible();
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);

  await start.getByRole("button", { name: "Choose workout" }).click();
  await expect(page.locator("sb-screen-choose-workout")).toBeVisible();
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);

  expect(errors).toEqual([]);
});

test("the ride-start screen's Free ride option opens the free-ride step and starts after the 5 s countdown", async ({ page }) => {
  const errors = watchErrors(page);
  await page.clock.install();
  await page.setViewportSize(PHONE);
  await page.goto("/?route=rideStart&fixture=default");
  const start = page.locator("sb-screen-ride-start");
  await expect(start).toBeVisible();

  // Free ride no longer starts the ride: it opens the start step (v0.1.6
  // operator report 2026-12-20) with the single primary `Start` action.
  await start.getByRole("button", { name: "Free ride" }).click();
  const step = page.locator("sb-screen-free-ride-start");
  await expect(step).toBeVisible();
  await expect(step.locator("sb-screen-header-phone h1")).toHaveText("Free ride");
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);
  const startButton = step.getByRole("button", { name: "Start" });
  await expect(startButton).toBeVisible();
  const figure = step.locator(".sb-lead-in-countdown__figure");
  await expect(figure).toBeHidden();

  // Start shows the visible 5, 4, 3, 2, 1 countdown.
  await startButton.click();
  await expect(figure).toBeVisible();
  await expect(figure).toHaveText("5");
  await expect(startButton).toHaveAttribute("aria-disabled", "true");
  await page.clock.runFor(1000);
  await expect(figure).toHaveText("4");
  await page.clock.runFor(1000);
  await expect(figure).toHaveText("3");
  await page.clock.runFor(1000);
  await expect(figure).toHaveText("2");
  await page.clock.runFor(1000);
  await expect(figure).toHaveText("1");
  // 4 000 ms in: still the step, no ride yet.
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);

  // The fifth second launches `start_free_ride` and the workout route. (The
  // fixture set answers every poll with its static `session_state`, so the
  // screen's `data-ride` word is not asserted here — the route is.)
  await page.clock.runFor(1000);
  await expect(page.locator("sb-screen-workout")).toBeVisible();
  await expect(page.locator("sb-screen-free-ride-start")).toHaveCount(0);

  expect(errors).toEqual([]);
});

test("the Home gear opens Settings and back returns to Home", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-screen-home")).toBeVisible();

  await page.locator("sb-screen-home .sb-screen-header-phone__action").click();
  const settings = page.locator("sb-screen-settings");
  await expect(settings).toBeVisible();
  await expect(settings.locator("sb-screen-header-phone h1")).toHaveText("Settings");

  await settings.locator(".sb-screen-header-phone__back").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();

  expect(errors).toEqual([]);
});

test("the wide rail reaches History and Settings and opens the library from Ride", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();

  const rail = page.locator("sb-laptop-shell sb-nav-rail");

  await rail.locator(".sb-nav-rail__button[data-item='history']").click();
  await expect(page.locator("sb-laptop-shell sb-screen-history")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("History");
  await expect(rail.locator(".sb-nav-rail__button[data-item='history']")).toHaveAttribute(
    "aria-current",
    "page"
  );

  await rail.locator(".sb-nav-rail__button[data-item='settings']").click();
  await expect(page.locator("sb-laptop-shell sb-screen-settings")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Settings");
  await expect(rail.locator(".sb-nav-rail__button[data-item='settings']")).toHaveAttribute(
    "aria-current",
    "page"
  );

  // A History row opens the summary route as `Ride details`: it keeps History
  // active in the rail and its header back chevron walks back to History
  // (v0.1.3: the ride details share the summary route — no separate detail
  // route).
  await page.goto("/?route=history&fixture=default");
  await expect(page.locator(".sb-screen-history__wide-row").first()).toBeVisible();
  await page.locator(".sb-screen-history__wide-row[data-ride-id='ride-7f3a']").click();
  await expect(page.locator("sb-laptop-shell sb-screen-summary")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-summary")).toHaveAttribute(
    "data-mode",
    "historical"
  );
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Ride details");
  await expect(rail.locator(".sb-nav-rail__button[data-item='history']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
  await expect(page.locator("sb-laptop-shell sb-screen-history")).toBeVisible();

  // The rail's Ride item never starts a ride (v0.1.6): with none active it
  // opens the ride-start screen in the LaptopShell with Ride active; its
  // Choose workout option opens the library (L01 Workouts).
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();
  await rail.locator(".sb-nav-rail__button[data-item='ride']").click();
  await expect(page.locator("sb-laptop-shell sb-screen-ride-start")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Ride");
  await expect(rail.locator(".sb-nav-rail__button[data-item='ride']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);
  await page.locator("sb-screen-ride-start").getByRole("button", { name: "Choose workout" }).click();
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();

  expect(errors).toEqual([]);
});

test("the wide rail's Devices item opens the devices route and pair renders inside the LaptopShell (UI-32)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();

  const rail = page.locator("sb-laptop-shell sb-nav-rail");
  await rail.locator(".sb-nav-rail__button[data-item='devices']").click();
  await expect(page.locator("sb-laptop-shell sb-screen-devices")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Devices");
  await expect(rail.locator(".sb-nav-rail__button[data-item='devices']")).toHaveAttribute(
    "aria-current",
    "page"
  );

  // The pair route at 1440 px: inside the LaptopShell with the wide ScreenHeader
  // (`Add device`) and the back chevron; with no origin known the back falls
  // back to home — the wide home is L01 Workouts.
  await page.goto("/?route=pair&fixture=default");
  const pair = page.locator("sb-laptop-shell sb-screen-pair");
  await expect(pair).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Add device");
  await expect(rail.locator(".sb-nav-rail__button[data-item='devices']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  await expect(pair.locator("sb-screen-header-phone")).toHaveCount(0);
  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();

  expect(errors).toEqual([]);
});

test("the compact pair route shows the Add device header and back returns home (UI-32)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=pair&fixture=default");
  const pair = page.locator("sb-screen-pair");
  await expect(pair).toBeVisible();
  await expect(pair.locator("sb-screen-header-phone h1")).toHaveText("Add device");
  await pair.locator("sb-screen-header-phone .sb-screen-header-phone__back").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();
  expect(errors).toEqual([]);
});

test("the sync route boots compact and wide inside the LaptopShell with Settings active (UI-36, UI-37)", async ({
  page
}) => {
  const errors = watchErrors(page);

  // Compact: the ScreenHeaderPhone (`Sync`, back) over the UI-37 body; with
  // no origin known the back control returns home (the settings rule: back to
  // the route it was entered from, home on a direct boot).
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=default");
  const compact = page.locator("sb-screen-sync");
  await expect(compact).toBeVisible();
  await expect(compact.locator("sb-screen-header-phone h1")).toHaveText("Sync");
  await expect(
    compact.locator(
      'section.sb-screen-sync__provider[data-destination="intervals"] .sb-screen-sync__destination-name'
    )
  ).toHaveText("Intervals.icu");
  await expect(compact.locator("sb-toggle-row .sb-toggle-row__label")).toHaveText("Ride upload");
  await expect(compact.locator("sb-queue-row[data-ride-id]")).toHaveCount(1);
  await compact.locator("sb-screen-header-phone .sb-screen-header-phone__back").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();

  // Wide: inside the LaptopShell with the wide ScreenHeader (`Sync`, back
  // chevron), the settings rail item lit and no phone header; the back
  // chevron falls back to home — the wide home is L01 Workouts.
  await page.setViewportSize(WIDE);
  await page.goto("/?route=sync&fixture=default");
  const wide = page.locator("sb-laptop-shell sb-screen-sync");
  await expect(wide).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Sync");
  const rail = page.locator("sb-laptop-shell sb-nav-rail");
  await expect(rail.locator(".sb-nav-rail__button[data-item='settings']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  await expect(wide.locator("sb-screen-header-phone")).toHaveCount(0);
  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();

  expect(errors).toEqual([]);
});

test("the Settings Sync card is the entry into the sync screen in both widths — key, Ride upload and Sync now reachable (issue 344)", async ({
  page
}) => {
  const errors = watchErrors(page);

  // Compact 390: Home → gear → Settings → Sync card → Sync. The Sync screen
  // carries the key line with its action, the one `Ride upload` switch row
  // (Q49 = a) and the header's `Sync now`.
  await page.setViewportSize(PHONE);
  await page.goto("/?route=home&fixture=default");
  await page.locator("sb-screen-home .sb-screen-header-phone__action").click();
  const settings = page.locator("sb-screen-settings");
  await expect(settings).toBeVisible();
  const syncSection = settings.locator(
    'section.sb-screen-settings__section[data-section="sync"]'
  );
  await expect(syncSection.locator("sb-section-label .sb-section-label__label")).toHaveText("Sync");
  await expect(syncSection.locator(".sb-screen-settings__sync-row")).toHaveCount(3);
  const intervalsRow = settings.locator(
    '.sb-screen-settings__sync-row[data-destination="intervals"]'
  );
  await expect(intervalsRow.locator(".sb-pref-row-phone__label")).toHaveText("Intervals.icu");
  await expect(intervalsRow.locator(".sb-pref-row-phone__value")).toHaveText("••••");
  await expect(
    settings.locator('.sb-screen-settings__sync-row[data-destination="strava"] .sb-pref-row-phone__value')
  ).toHaveText("••••");
  await expect(
    settings.locator('.sb-screen-settings__sync-row[data-destination="garmin"] .sb-pref-row-phone__value')
  ).toHaveText("••••");
  await expect(intervalsRow).toHaveAttribute("action", "openSync");
  await intervalsRow.click();

  const compact = page.locator("sb-screen-sync");
  await expect(compact).toBeVisible();
  // Issue 657: the Intervals.icu row opens the shared Sync page scoped to that
  // connection — the header names it and only its section is drawn.
  await expect(compact.locator("sb-screen-header-phone h1")).toHaveText("Intervals.icu");
  await expect(compact).toHaveAttribute("provider", "intervals");
  await expect(
    compact.locator('section.sb-screen-sync__provider[data-destination="strava"]')
  ).toBeHidden();
  await expect(
    compact.locator('section.sb-screen-sync__provider[data-destination="garmin"]')
  ).toBeHidden();
  const compactIntervals = compact.locator(
    'section.sb-screen-sync__provider[data-destination="intervals"]'
  );
  await expect(compactIntervals.locator(".sb-screen-sync__credential-value")).toHaveText("••••");
  await expect(compactIntervals.locator(".sb-screen-sync__credential-action")).toHaveText(
    "Replace key"
  );
  const toggles = compact.locator("sb-toggle-row");
  await expect(toggles).toHaveCount(1);
  await expect(toggles.locator(".sb-toggle-row__label")).toHaveText("Ride upload");
  await expect(toggles.locator("sb-switch .sb-switch__control")).toHaveAttribute(
    "aria-checked",
    "true"
  );
  const syncNow = compact.locator(".sb-screen-header-phone__action");
  await expect(syncNow).toHaveAttribute("aria-label", "Sync now");
  await syncNow.click();
  await expect(compact.locator(".sb-screen-sync__action-error")).toBeHidden();

  // Back returns to Settings (the origin sync was entered from); the Settings
  // back chevron returns Home (the route table's static edge, issue 510) and
  // never bounces into Sync.
  await compact.locator("sb-screen-header-phone .sb-screen-header-phone__back").click();
  await expect(settings).toBeVisible();
  await expect(page.locator("sb-screen-sync")).toHaveCount(0);
  await settings.locator(".sb-screen-header-phone__back").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();

  // Wide 1440: the rail has five items (no sixth `sync` entry) — `settings`
  // leads to L07 Settings, the Sync card to L10 Sync with the Settings rail
  // item lit, and the back chevron returns to Settings.
  await page.setViewportSize(WIDE);
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();
  const rail = page.locator("sb-laptop-shell sb-nav-rail");
  await expect(rail.locator(".sb-nav-rail__button")).toHaveCount(5);
  await expect(rail.locator(".sb-nav-rail__button[data-item='sync']")).toHaveCount(0);
  await rail.locator(".sb-nav-rail__button[data-item='settings']").click();
  const wideSettings = page.locator("sb-laptop-shell sb-screen-settings");
  await expect(wideSettings).toBeVisible();
  await wideSettings
    .locator('.sb-screen-settings__sync-row[data-destination="intervals"]')
    .click();
  const wideSync = page.locator("sb-laptop-shell sb-screen-sync");
  await expect(wideSync).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Intervals.icu");
  await expect(rail.locator(".sb-nav-rail__button[data-item='settings']")).toHaveAttribute(
    "aria-current",
    "page"
  );
  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
  await expect(wideSettings).toBeVisible();
  await expect(rail.locator(".sb-nav-rail__button[data-item='settings']")).toHaveAttribute(
    "aria-current",
    "page"
  );

  expect(errors).toEqual([]);
});

test("the audit log detour keeps the sync origin and the ride details' ride (issue 409)", async ({
  page
}) => {
  const errors = watchErrors(page);

  // Wide 1440: Settings → Sync → Audit log → Back → Sync → Back → Settings.
  // The audit view's back edge must not overwrite the sync surface's origin,
  // and every route change resets the wide content scroll to 0.
  await page.setViewportSize(WIDE);
  await page.goto("/?route=home&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();
  const rail = page.locator("sb-laptop-shell sb-nav-rail");
  await rail.locator(".sb-nav-rail__button[data-item='settings']").click();
  const settings = page.locator("sb-laptop-shell sb-screen-settings");
  await expect(settings).toBeVisible();
  const contentScroll = (): Promise<number> =>
    page.evaluate(() => {
      const content = document.querySelector(".sb-laptop-shell__content");
      return content === null ? -1 : content.scrollTop;
    });
  const scrolled = await page.evaluate(() => {
    const content = document.querySelector(".sb-laptop-shell__content");
    if (content === null) return -1;
    content.scrollTop = 9999;
    return content.scrollTop;
  });
  expect(scrolled).toBeGreaterThan(0);

  await settings.locator('.sb-screen-settings__sync-row[data-destination="intervals"]').click();
  const sync = page.locator("sb-laptop-shell sb-screen-sync");
  await expect(sync).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Intervals.icu");
  expect(await contentScroll()).toBe(0);

  await sync.locator(".sb-screen-sync__audit-link").click();
  const audit = page.locator("sb-laptop-shell sb-screen-audit-log");
  await expect(audit).toBeVisible();
  expect(await contentScroll()).toBe(0);
  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
  await expect(sync).toBeVisible();
  // The audit detour lands on the same connection-scoped page (issue 657).
  await expect(sync).toHaveAttribute("provider", "intervals");
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Intervals.icu");
  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
  await expect(settings).toBeVisible();
  expect(await contentScroll()).toBe(0);

  // History → Ride details → Audit log → Back → the same historical ride.
  await page.goto("/?route=history&fixture=synced");
  await expect(page.locator(".sb-screen-history__wide-row").first()).toBeVisible();
  await page.locator(".sb-screen-history__wide-row[data-ride-id='ride-synced']").click();
  const details = page.locator("sb-laptop-shell sb-screen-summary");
  await expect(details).toBeVisible();
  await expect(details).toHaveAttribute("data-mode", "historical");
  await expect(details).toHaveAttribute("data-ride-id", "ride-synced");
  await details.locator(".sb-screen-summary__ride-log-audit").click();
  await expect(page.locator("sb-laptop-shell sb-screen-audit-log")).toHaveAttribute(
    "data-ride-id",
    "ride-synced"
  );
  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
  await expect(page.locator("sb-laptop-shell sb-screen-summary")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-summary")).toHaveAttribute(
    "data-mode",
    "historical"
  );
  await expect(page.locator("sb-laptop-shell sb-screen-summary")).toHaveAttribute(
    "data-ride-id",
    "ride-synced"
  );
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Ride details");

  // Compact 390: the same ride round trip through the phone summary.
  await page.setViewportSize(PHONE);
  await page.goto("/?route=history&fixture=synced");
  await page.locator(".sb-screen-history__row").first().click();
  const compactDetails = page.locator("sb-screen-summary");
  await expect(compactDetails).toHaveAttribute("data-mode", "historical");
  const rideId = await compactDetails.getAttribute("data-ride-id");
  expect(rideId).not.toBeNull();
  await compactDetails.locator(".sb-screen-summary__ride-log-audit").click();
  const compactAudit = page.locator("sb-screen-audit-log");
  await expect(compactAudit).toBeVisible();
  await compactAudit.locator("sb-screen-header-phone .sb-screen-header-phone__back").click();
  await expect(page.locator("sb-screen-summary")).toHaveAttribute("data-mode", "historical");
  await expect(page.locator("sb-screen-summary")).toHaveAttribute("data-ride-id", rideId ?? "");

  expect(errors).toEqual([]);
});

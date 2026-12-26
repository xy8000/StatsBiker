// UI-47 / UI-51 — the setup screen in the browser harness over the BUILT
// ui/dist:
//   - compact 390 (`?route=setup&fixture=setup-rows`): the `Set up
//     StatsBiker` header, the purpose block, the three rows with purpose,
//     state word and the denied explanation, the denied row's `Open settings`
//     beside `Retry` (`Retry` → `ask_permission`, the row turns `Granted`;
//     `Open settings` → `open_permission_settings`, then the `setup_state`
//     re-read turns the row `Granted` and both actions go), the `YOUR NUMBERS`
//     block on the two contract steppers (FTP writes `save_settings`, max HR
//     writes `save_max_hr`), `Continue` (→ `complete_setup`) leaving for
//     Home;
//   - compact 390 first run (`?fixture=first-run`): the fresh store opens the
//     setup step by itself — no permission rows, no permission block (Q47 =
//     a), the athlete block and `Continue` only;
//   - wide 1440: the Settings `Setup` card opens the screen inside the
//     LaptopShell (1152 column, flat rows without the `PERMISSIONS` header,
//     the footer `Continue` primary) and `Continue` returns to Settings.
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

test("compact 390: rows with the denied explanation, the steppers and Continue", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=setup&fixture=setup-rows");

  const screen = page.locator("sb-screen-setup");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "compact");
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Set up StatsBiker");

  // The purpose block and the compact PERMISSIONS header.
  await expect(screen.locator(".sb-screen-setup__purpose")).toBeVisible();
  await expect(screen.locator(".sb-screen-setup__permission-label")).toHaveText("Permissions");
  await expect(screen.locator(".sb-screen-setup__numbers-label")).toHaveText("Your numbers");

  const rows = screen.locator(".sb-screen-setup__permission");
  await expect(rows).toHaveCount(3);
  await expect(rows.locator(".sb-list-tile__title")).toHaveText([
    "Bluetooth",
    "Location",
    "Notifications"
  ]);
  await expect(rows.locator(".sb-list-tile__status")).toHaveText(["Granted", "Denied", "Not asked"]);
  await expect(rows.nth(0).locator(".sb-list-tile__meta")).toHaveText(
    "find and control the trainer, the pedals and the straps"
  );
  // The denied row says what stops working and offers Open settings beside
  // Retry (UI-51).
  await expect(rows.nth(1).locator(".sb-list-tile__meta")).toHaveText(
    "Off — nearby devices cannot be found"
  );
  const retry = rows.nth(1).locator(".sb-screen-setup__permission-retry");
  await expect(retry).toBeVisible();
  const openSettings = rows.nth(1).locator(".sb-screen-setup__permission-settings");
  await expect(openSettings).toBeVisible();
  await expect(openSettings).toHaveText("Open settings");
  await expect(rows.nth(1).locator(".sb-screen-setup__permission-actions button")).toHaveText([
    "Open settings",
    "Retry"
  ]);
  // A granted or not-asked row keeps no action.
  await expect(rows.nth(0).locator(".sb-screen-setup__permission-actions")).toHaveCount(0);
  await expect(rows.nth(2).locator(".sb-screen-setup__permission-actions")).toHaveCount(0);
  await retry.click();
  await expect(rows.nth(1).locator(".sb-list-tile__status")).toHaveText("Granted");
  await expect(rows.nth(1).locator(".sb-screen-setup__permission-retry")).toHaveCount(0);
  await expect(rows.nth(1).locator(".sb-screen-setup__permission-settings")).toHaveCount(0);

  // The athlete block: both steppers with the stored values.
  const ftp = screen.locator(".sb-screen-setup__ftp sb-stepper");
  await expect(ftp.locator(".sb-stepper__value")).toHaveText("225");
  const maxHr = screen.locator(".sb-screen-setup__max-hr sb-stepper");
  await expect(maxHr.locator(".sb-stepper__value")).toHaveText("185");
  await expect(screen.locator(".sb-screen-setup__max-hr .sb-screen-setup__caption")).toHaveText(
    "estimated ±10–12 bpm"
  );

  await assertNoViolations(page, "setup compact 390");

  // One FTP step writes through save_settings (fixture answer: 230 W).
  await ftp.locator(".sb-stepper__button-plus").click();
  await expect(ftp.locator(".sb-stepper__value")).toHaveText("230");

  // Continue leaves the setup step for Home.
  await screen.locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();
  await expect(page.locator("sb-screen-setup")).toHaveCount(0);

  expect(errors).toEqual([]);
});

test("compact 390: the denied row's Open settings opens the OS route and the re-read shows the grant (UI-51)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=setup&fixture=setup-rows");

  const screen = page.locator("sb-screen-setup");
  await expect(screen).toBeVisible();
  const rows = screen.locator(".sb-screen-setup__permission");
  await expect(rows).toHaveCount(3);
  await expect(rows.nth(1).locator(".sb-list-tile__status")).toHaveText("Denied");

  // `Open settings` sends the row word through `open_permission_settings` and
  // the screen re-reads `setup_state`; the grant made in settings turns the
  // row `Granted` and removes both actions.
  await rows.nth(1).locator(".sb-screen-setup__permission-settings").click();
  await expect(rows.nth(1).locator(".sb-list-tile__status")).toHaveText("Granted");
  await expect(rows.nth(1).locator(".sb-screen-setup__permission-actions")).toHaveCount(0);
  await expect(rows.nth(1).locator(".sb-list-tile__meta")).toContainText("Android requires it");

  await assertNoViolations(page, "setup open settings compact 390");
  expect(errors).toEqual([]);
});

test("the denied permission row is ONE box at 390 / 600 / 768 / 1200 px (issue #431)", async ({
  page
}) => {
  const errors = watchErrors(page);
  for (const width of [390, 600, 768, 1200] as const) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/?route=setup&fixture=setup-rows");
    const screen = page.locator("sb-screen-setup");
    await expect(screen).toBeVisible();

    const row = screen.locator(".sb-screen-setup__permission[data-row='location']");
    await expect(row.locator(".sb-list-tile__status")).toHaveText("Denied");

    const geometry = await row.evaluate((element) => {
      const box = element.getBoundingClientRect();
      const tile = element.querySelector("sb-list-tile");
      const tileRect = tile === null ? null : tile.getBoundingClientRect();
      const actions = element.querySelector(".sb-screen-setup__permission-actions");
      const buttons = [...element.querySelectorAll(".sb-screen-setup__permission-actions button")].map(
        (button) => button.getBoundingClientRect()
      );
      const inside = (left: number, top: number, right: number, bottom: number): boolean =>
        left >= box.left - 0.5 &&
        right <= box.right + 0.5 &&
        top >= box.top - 0.5 &&
        bottom <= box.bottom + 0.5;
      return {
        buttonsInside:
          buttons.length === 2 &&
          buttons.every((rect) => inside(rect.left, rect.top, rect.right, rect.bottom)),
        buttonTops: buttons.map((rect) => rect.top),
        buttonCount: buttons.length,
        tileInside:
          tileRect !== null &&
          inside(tileRect.left, tileRect.top, tileRect.right, tileRect.bottom),
        tileBottom: tileRect === null ? 0 : tileRect.bottom,
        actionsInside:
          actions !== null &&
          inside(
            actions.getBoundingClientRect().left,
            actions.getBoundingClientRect().top,
            actions.getBoundingClientRect().right,
            actions.getBoundingClientRect().bottom
          ),
        boxFill: getComputedStyle(element).backgroundColor,
        tileFill: tile === null ? "" : getComputedStyle(tile).backgroundColor
      };
    });

    // Both buttons sit inside the row's own box (inside its action row, which
    // is inside the box) — never in a sibling row beneath it.
    expect(geometry.buttonCount, `width ${width}`).toBe(2);
    expect(geometry.tileInside, `width ${width}`).toBe(true);
    expect(geometry.actionsInside, `width ${width}`).toBe(true);
    expect(geometry.buttonsInside, `width ${width}`).toBe(true);
    // The box carries the same fill as the tile at every width, so the two
    // actions stand on the row's own surface.
    expect(geometry.boxFill, `width ${width}`).toBe(geometry.tileFill);
    if (width >= 1200) {
      // L06: the denied row stays one flat line — the actions share the
      // tile's own line at the row's end.
      expect(
        geometry.buttonTops.every((top) => top < geometry.tileBottom),
        `width ${width}`
      ).toBe(true);
    } else {
      // The phone composition wraps the actions below the text, but inside the
      // same box.
      expect(
        geometry.buttonTops.every((top) => top >= geometry.tileBottom - 0.5),
        `width ${width}`
      ).toBe(true);
    }

    await assertNoViolations(page, `setup denied row ${width}`);
  }
  expect(errors).toEqual([]);
});

test("compact 390 first run: the fresh store opens setup with no permission rows (Q47 = a)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?fixture=first-run");

  const screen = page.locator("sb-screen-setup");
  await expect(screen).toBeVisible();
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Set up StatsBiker");

  // No rows on the Linux laptop: no purpose block, no checkbox.
  await expect(screen.locator(".sb-screen-setup__purpose")).toBeHidden();
  await expect(screen.locator(".sb-screen-setup__permissions")).toBeHidden();
  await expect(screen.locator(".sb-screen-setup__permission")).toHaveCount(0);

  // The athlete block: FTP 200 W with the visible default, max HR not set
  // with the typed entry (nothing is invented).
  const ftp = screen.locator(".sb-screen-setup__ftp sb-stepper");
  await expect(ftp.locator(".sb-stepper__value")).toHaveText("200");
  await expect(screen.locator(".sb-screen-setup__ftp .sb-screen-setup__caption")).toHaveText(
    "defaults to 200 W"
  );
  await expect(screen.locator(".sb-screen-setup__max-hr sb-stepper")).toBeHidden();
  await expect(screen.locator(".sb-screen-setup__max-hr .sb-screen-setup__caption")).toHaveText(
    "not set"
  );
  const input = screen.locator(".sb-screen-setup__max-hr-input");
  await input.fill("181");
  await screen.locator(".sb-screen-setup__max-hr-set").click();
  // `save_max_hr` writes and the row flips to the stepper with the source word
  // (the static fixture answers 185 bpm measured — the harness does not
  // advance state; the DOM tests carry the exact stored value).
  await expect(screen.locator(".sb-screen-setup__max-hr sb-stepper .sb-stepper__value")).toHaveText(
    "185"
  );
  await expect(screen.locator(".sb-screen-setup__max-hr .sb-screen-setup__caption")).toHaveText(
    "measured"
  );

  await assertNoViolations(page, "setup first run compact 390");

  await screen.locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();

  expect(errors).toEqual([]);
});

test("wide 1440: the Settings card opens the laptop composition and Continue returns to Settings", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=settings&fixture=setup-rows");

  const card = page.locator("sb-screen-settings .sb-screen-settings__setup sb-button-secondary");
  await expect(card).toBeVisible();
  await card.click();

  const screen = page.locator("sb-laptop-shell sb-screen-setup");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Set up StatsBiker");
  await expect(
    page.locator("sb-laptop-shell .sb-nav-rail__button[data-item='settings']")
  ).toHaveAttribute("aria-current", "page");

  // L06: the rows without the compact PERMISSIONS header, the purpose block
  // above them, both steppers side by side.
  await expect(screen.locator(".sb-screen-setup__purpose")).toBeVisible();
  await expect(screen.locator(".sb-screen-setup__permission")).toHaveCount(3);
  await expect(screen.locator(".sb-screen-setup__permission-label")).toBeHidden();
  await expect(screen.locator(".sb-screen-setup__ftp sb-stepper")).toBeVisible();
  await expect(screen.locator(".sb-screen-setup__max-hr sb-stepper")).toBeVisible();

  await assertNoViolations(page, "setup wide 1440");

  // The one primary lives in the LaptopShell footer; Continue returns to the
  // origin (Settings).
  const footer = page.locator("sb-laptop-shell .sb-laptop-shell__footer > sb-button-primary");
  await expect(footer.locator(".sb-button-primary__label")).toHaveText("Continue");
  await footer.click();
  await expect(page.locator("sb-screen-settings")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-setup")).toHaveCount(0);

  expect(errors).toEqual([]);
});

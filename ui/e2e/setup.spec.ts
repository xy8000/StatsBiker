// UI-47 / UI-51 — the setup screen in the browser harness over the BUILT
// ui/dist:
//   - compact 390 (`?route=setup&fixture=setup-rows`): the `Set up
//     StatsBiker` header, the purpose block, the three rows with purpose,
//     state word and the denied explanation, the denied row's `Open settings`
//     beside `Retry` (`Retry` → `ask_permission`, the row turns `Granted`;
//     `Open settings` → `open_permission_settings`, then the `setup_state`
//     re-read turns the row `Granted` and both actions go), the `YOUR NUMBERS`
//     block on the two contract steppers' editable mode — FTP and max HR text
//     fields with their ± cells and no `Set` cell (issue 460 finding 9): a
//     typed value applies on its own after the ~500 ms pause, FTP writes
//     `save_settings`, max HR writes `save_max_hr`, an out-of-range FTP entry
//     shows the range message (issues 432 / 433), `Continue` (→
//     `complete_setup`) leaving for Home;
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

  // The athlete block (issues 432 / 433): both values are the contract `Stepper`
  // in its editable mode — the number field carries the stored value, the ±
  // cells step and the `Set` cell commits a typed value.
  const ftp = screen.locator(".sb-screen-setup__ftp sb-stepper");
  const ftpInput = ftp.locator(".sb-stepper__input");
  await expect(ftpInput).toHaveValue("225");
  const maxHr = screen.locator(".sb-screen-setup__max-hr sb-stepper");
  const maxHrInput = maxHr.locator(".sb-stepper__input");
  await expect(maxHrInput).toBeVisible();
  await expect(maxHrInput).toHaveValue("185");
  await expect(screen.locator(".sb-screen-setup__max-hr .sb-screen-setup__caption")).toHaveText(
    "estimated ±10–12 bpm"
  );

  await assertNoViolations(page, "setup compact 390");

  // One FTP step writes through save_settings (fixture answer: 230 W).
  await ftp.locator(".sb-stepper__button-plus").click();
  await expect(ftpInput).toHaveValue("230");

  // Issue 460 finding 9: there is no `Set` cell; the typed fields apply on
  // their own after the ~500 ms pause — FTP 300 → the fixture's save_settings
  // answer (230), max HR 191 → save_max_hr's 185.
  await expect(ftp.locator(".sb-stepper__button-set")).toHaveCount(0);
  await expect(maxHr.locator(".sb-stepper__button-set")).toHaveCount(0);
  await ftpInput.fill("300");
  await expect(ftpInput).toHaveValue("230");
  await maxHrInput.fill("191");
  await expect(maxHrInput).toHaveValue("185");
  await expect(screen.locator(".sb-screen-setup__max-hr .sb-screen-setup__caption")).toHaveText(
    "measured"
  );

  // An out-of-range FTP entry shows the inline range message after the pause
  // and writes nothing.
  await ftpInput.fill("500");
  await expect(screen.locator(".sb-screen-setup__action-error")).toHaveText(
    "Enter a whole number from 150 to 400 W."
  );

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
  // with the empty, always-available text field (nothing is invented).
  const ftp = screen.locator(".sb-screen-setup__ftp sb-stepper");
  await expect(ftp.locator(".sb-stepper__input")).toHaveValue("200");
  await expect(screen.locator(".sb-screen-setup__ftp .sb-screen-setup__caption")).toHaveText(
    "defaults to 200 W"
  );
  const maxHr = screen.locator(".sb-screen-setup__max-hr sb-stepper");
  await expect(maxHr).toBeVisible();
  await expect(screen.locator(".sb-screen-setup__max-hr .sb-screen-setup__caption")).toHaveText(
    "not set"
  );
  const input = maxHr.locator(".sb-stepper__input");
  await expect(input).toHaveValue("");
  await expect(maxHr.locator(".sb-stepper__button-plus")).toBeDisabled();
  await expect(maxHr.locator(".sb-stepper__button-set")).toHaveCount(0);
  await input.fill("181");
  // The typed value applies by itself after the ~500 ms pause (issue 460):
  // `save_max_hr` writes and the field shows the fixture answer (185 bpm,
  // measured — the static harness does not advance state; the DOM tests carry
  // the exact stored value).
  await expect(input).toHaveValue("185");
  await expect(screen.locator(".sb-screen-setup__max-hr .sb-screen-setup__caption")).toHaveText(
    "measured"
  );

  await assertNoViolations(page, "setup first run compact 390");

  await screen.locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary").click();
  await expect(page.locator("sb-screen-home")).toBeVisible();

  expect(errors).toEqual([]);
});

test("the YOUR NUMBERS blocks share one geometry at 390 / 600 / 768 / 1200 px (issues 432 + 433)", async ({
  page
}) => {
  const errors = watchErrors(page);
  const measured: string[] = [];
  for (const width of [390, 600, 768, 1200] as const) {
    for (const fixture of ["setup-rows", "first-run"] as const) {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(`/?route=setup&fixture=${fixture}`);
      const screen = page.locator("sb-screen-setup");
      await expect(screen).toBeVisible();

      const geometry = await screen.evaluate((element) => {
        const rect = (selector: string) => {
          const node = element.querySelector(selector);
          if (node === null) return { top: 0, bottom: 0, height: 0, width: 0 };
          const box = node.getBoundingClientRect();
          return { top: box.top, bottom: box.bottom, height: box.height, width: box.width };
        };
        const style = (selector: string) => {
          const node = element.querySelector(selector);
          if (node === null) {
            return {
              fontSize: "",
              lineHeight: "",
              fontWeight: "",
              borderWidth: "",
              borderRadius: "",
              background: ""
            };
          }
          const cs = getComputedStyle(node);
          return {
            fontSize: cs.fontSize,
            lineHeight: cs.lineHeight,
            fontWeight: cs.fontWeight,
            borderWidth: cs.borderTopWidth,
            borderRadius: cs.borderTopLeftRadius,
            background: cs.backgroundColor
          };
        };
        const side = (prefix: string) => ({
          block: rect(prefix),
          label: rect(`${prefix} .sb-stepper__label`),
          input: rect(`${prefix} .sb-stepper__input`),
          unit: rect(`${prefix} .sb-stepper__unit`),
          cell: rect(`${prefix} .sb-stepper__button-minus`),
          caption: rect(`${prefix} .sb-screen-setup__caption`),
          inputStyle: style(`${prefix} .sb-stepper__input`),
          cellStyle: style(`${prefix} .sb-stepper__button-minus`)
        });
        return {
          ftp: side(".sb-screen-setup__ftp"),
          maxHr: side(".sb-screen-setup__max-hr"),
          overflow: document.documentElement.scrollWidth - window.innerWidth
        };
      });

      const { ftp, maxHr } = geometry;
      const label = `${fixture} at ${width}px`;
      // Both blocks are the same contract Stepper: equal height and the same
      // label, value cell and caption offsets from the block's top edge.
      expect(Math.abs(ftp.block.height - maxHr.block.height), label).toBeLessThanOrEqual(1);
      expect(Math.abs(ftp.label.height - maxHr.label.height), label).toBeLessThanOrEqual(1);
      expect(Math.abs(ftp.label.bottom - ftp.block.top - (maxHr.label.bottom - maxHr.block.top)), label).toBeLessThanOrEqual(1);
      expect(Math.abs(ftp.input.top - ftp.block.top - (maxHr.input.top - maxHr.block.top)), label).toBeLessThanOrEqual(1);
      expect(Math.abs(ftp.input.height - maxHr.input.height), label).toBeLessThanOrEqual(1);
      expect(Math.abs(ftp.input.bottom - ftp.block.top - (maxHr.input.bottom - maxHr.block.top)), label).toBeLessThanOrEqual(1);
      expect(Math.abs(ftp.caption.top - ftp.block.top - (maxHr.caption.top - maxHr.block.top)), label).toBeLessThanOrEqual(1);
      expect(Math.abs(ftp.unit.bottom - ftp.block.top - (maxHr.unit.bottom - maxHr.block.top)), label).toBeLessThanOrEqual(1);
      // Same value typography and the same rimless filled cell look.
      expect(ftp.inputStyle.fontSize, label).toBe(maxHr.inputStyle.fontSize);
      expect(ftp.inputStyle.lineHeight, label).toBe(maxHr.inputStyle.lineHeight);
      expect(ftp.inputStyle.fontWeight, label).toBe(maxHr.inputStyle.fontWeight);
      expect(ftp.inputStyle.borderWidth, label).toBe("0px");
      expect(maxHr.inputStyle.borderWidth, label).toBe("0px");
      expect(ftp.inputStyle.borderRadius, label).toBe(ftp.cellStyle.borderRadius);
      expect(maxHr.inputStyle.borderRadius, label).toBe(maxHr.cellStyle.borderRadius);
      expect(ftp.inputStyle.background, label).toBe(ftp.cellStyle.background);
      expect(maxHr.inputStyle.background, label).toBe(maxHr.cellStyle.background);
      expect(ftp.cellStyle.background, label).toBe(maxHr.cellStyle.background);
      expect(ftp.cellStyle.borderRadius, label).toBe(maxHr.cellStyle.borderRadius);
      // Wide: the two blocks sit side by side on one top line (L06).
      if (width >= 1200) {
        expect(Math.abs(ftp.block.top - maxHr.block.top), label).toBeLessThanOrEqual(1);
      }
      expect(geometry.overflow, label).toBeLessThanOrEqual(0);

      measured.push(
        `${label}: blocks ${ftp.block.height.toFixed(1)}/${maxHr.block.height.toFixed(1)} px · ` +
          `value cell top ${(ftp.input.top - ftp.block.top).toFixed(1)}/${(maxHr.input.top - maxHr.block.top).toFixed(1)} · ` +
          `label bottom ${(ftp.label.bottom - ftp.block.top).toFixed(1)}/${(maxHr.label.bottom - maxHr.block.top).toFixed(1)} · ` +
          `caption top ${(ftp.caption.top - ftp.block.top).toFixed(1)}/${(maxHr.caption.top - maxHr.block.top).toFixed(1)}`
      );

      await assertNoViolations(page, `setup numbers ${fixture} ${width}`);
    }
  }
  console.log(measured.join("\n"));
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

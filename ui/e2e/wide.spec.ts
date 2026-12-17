// UI-18 / UI-19 — the wide (laptop) chrome, L01 Workouts and L02 Ready to
// ride in the browser harness (PW-01, Q24 = Playwright mandatory; PLT-02,
// PLT-14, PLT-15, NFR-63, WKT-16, WKT-19, WKT-27).
//
// Runs over the BUILT ui/dist through `?route=…&fixture=default` at the wide
// widths of NFR-63 (1200 / 1440 / 1920):
//   - the LaptopShell nests the contract NavRail (240 px, or the 64 px icon
//     rail between 1200 and 1440 by class) and the wide ScreenHeader
//     (`Workouts` + `5 sessions · 30 to 120 min`);
//   - the library renders as one 1152 px L01 column of rows from the library
//     DTO, and <html> carries data-density="analysis";
//   - a row opens the detail panel beside the list, the repeat stepper
//     re-renders from the `set_repeats` fixture and `Choose` routes to preRide;
//   - the preRide route renders L02 Ready to ride on the same chrome: the
//     header `Ready to ride` + `2 sensors ready · ERG`, the check column with
//     the FTP and SCALE steppers (no MAX HR row), the plan panel and devices
//     beside it, and a step through the `save_settings` fixture re-rendering
//     the effective FTP from the answer;
//   - the three NFR-63 conditions hold (no overflow, no clipped text, no
//     control under 44 px) at every wide width.
//
// The six-width route gate also runs in e2e/smoke.spec.ts. The harness sits
// outside ui/src, so the token lint does not scan it — it still carries no
// colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const WIDE_WIDTHS = [1200, 1440, 1920] as const;
const VIEWPORT_HEIGHT = 900;

async function openLibrary(page: Page, width: number, route = "home"): Promise<void> {
  await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
  await page.goto(`/?route=${route}&fixture=default`);
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();
  await expect(page.locator(".sb-screen-choose-workout__wide-row").first()).toBeVisible();
}

async function boxWidth(page: Page, selector: string): Promise<number> {
  const box = await page.locator(selector).first().boundingBox();
  if (box === null) throw new Error(`no box for ${selector}`);
  return Math.round(box.width);
}

test("home at 1440 px boots into the LaptopShell with the rail, header and L01 rows", async ({
  page
}) => {
  await openLibrary(page, 1440);

  await expect(page.locator("sb-app-shell")).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("html")).toHaveAttribute("data-density", "analysis");
  await expect(page.locator("sb-laptop-shell sb-nav-rail")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Workouts");
  await expect(page.locator("sb-laptop-shell .sb-screen-header__subtitle")).toHaveText(
    "5 sessions · 30 to 120 min"
  );

  expect(await boxWidth(page, "sb-laptop-shell sb-nav-rail")).toBe(240);
  expect(await boxWidth(page, ".sb-screen-choose-workout__wide-layout")).toBe(1152);
  expect(await page.locator(".sb-screen-choose-workout__wide-row").count()).toBe(5);
  await expect(
    page.locator(".sb-screen-choose-workout__wide-row-title")
  ).toHaveText([
    "My Over-Under",
    "VO₂max 30/15",
    "Sweet Spot 3 × 10",
    "Sweet Spot 3 × 20",
    "The Long Ride"
  ]);

  // The header is the wide ScreenHeader, not the phone header of 02 Choose.
  expect(await page.locator("sb-screen-header-phone").count()).toBe(0);
  // The rail's five items are the five sections, with Workouts active.
  await expect(page.locator("sb-nav-rail .sb-nav-rail__button")).toHaveCount(5);
  await expect(
    page.locator("sb-nav-rail .sb-nav-rail__button[data-item='workouts']")
  ).toHaveAttribute("aria-current", "page");

  // L01 rows are 56 px high (card text) as a minimum.
  const rowHeight = await page
    .locator(".sb-screen-choose-workout__wide-row")
    .first()
    .evaluate((element) => Math.round(element.getBoundingClientRect().height));
  expect(rowHeight).toBeGreaterThanOrEqual(56);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("wide library at 1440", violations)).toEqual([]);
});

for (const width of WIDE_WIDTHS) {
  test(`the wide library holds the NFR-63 layout at ${width} px`, async ({ page }) => {
    await openLibrary(page, width);

    const navWidth = await boxWidth(page, "sb-laptop-shell sb-nav-rail");
    if (width < 1440) {
      expect(navWidth).toBe(64);
      await expect(page.locator("sb-laptop-shell sb-nav-rail")).toHaveClass(
        /sb-nav-rail-collapsed/
      );
      await expect(page.locator(".sb-screen-choose-workout__wide-row").first()).toBeVisible();
    } else {
      expect(navWidth).toBe(240);
      await expect(page.locator("sb-laptop-shell sb-nav-rail")).not.toHaveClass(
        /sb-nav-rail-collapsed/
      );
    }
    // One 1152 column capped by the available content width (24 margins).
    expect(await boxWidth(page, ".sb-screen-choose-workout__wide-layout")).toBe(
      Math.min(1152, width - navWidth - 48)
    );

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`wide library at ${width}`, violations)).toEqual([]);
  });
}

test("a row opens the detail panel beside the list and Choose routes to preRide", async ({ page }) => {
  await openLibrary(page, 1440);

  await page
    .locator(
      ".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10'] .sb-screen-choose-workout__wide-row"
    )
    .click();

  const detail = page.locator(".sb-screen-choose-workout__wide-detail");
  await expect(detail).toBeVisible();
  await expect(detail.locator("sb-workout-profile")).toHaveAttribute("data-mode", "full");
  await expect(page.locator(".sb-screen-choose-workout__wide-layout")).toHaveAttribute(
    "data-detail",
    "true"
  );

  const listBox = await page.locator(".sb-screen-choose-workout__wide-list").boundingBox();
  const detailBox = await detail.boundingBox();
  if (listBox === null || detailBox === null) throw new Error("wide columns have no box");
  // Beside the list: the detail panel starts to the right of the list column.
  expect(Math.round(detailBox.x)).toBeGreaterThanOrEqual(Math.round(listBox.x + listBox.width));
  expect(Math.round(detailBox.y)).toBeLessThan(Math.round(listBox.y + listBox.height));

  const derived = page.locator(".sb-screen-choose-workout__derived-value");
  await expect(derived).toHaveText("50:00");
  await detail.locator("sb-stepper .sb-stepper__button-plus").click();
  await expect(derived).toHaveText("1:02:00");

  const violations = await collectLayoutViolations(page);
  expect(
    violations,
    formatViolations("wide library with the detail panel", violations)
  ).toEqual([]);

  await detail.locator(".sb-screen-choose-workout__detail-content > sb-button-primary").click();
  await expect(page.locator("sb-screen-pre-ride-check")).toBeVisible();
});

// ---- L02 Ready to ride (UI-19) ---------------------------------------------

async function openPreRide(page: Page, width: number): Promise<void> {
  await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=preRide&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-pre-ride-check")).toBeVisible();
  await expect(page.locator(".sb-screen-pre-ride-check__wide-ftp")).toBeVisible();
}

test("preRide at 1440 px renders L02 Ready to ride with the two editable steppers", async ({
  page
}) => {
  await openPreRide(page, 1440);

  await expect(page.locator("sb-app-shell")).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("html")).toHaveAttribute("data-density", "analysis");
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Ready to ride");
  await expect(page.locator("sb-laptop-shell .sb-screen-header__subtitle")).toHaveText(
    "2 sensors ready · ERG"
  );
  await expect(
    page.locator("sb-nav-rail .sb-nav-rail__button[data-item='ride']")
  ).toHaveAttribute("aria-current", "page");

  // The phone header and the read-only PrefRows are not on the wide composition.
  expect(await page.locator("sb-screen-header-phone").count()).toBe(0);
  await expect(page.locator("sb-screen-pre-ride-check sb-button-primary")).toBeVisible();
  await expect(page.locator("sb-screen-pre-ride-check sb-button-primary")).toHaveText("GO");

  // The two steppers (FTP, SCALE) — no MAX HR row in v0.1 (Q19 = a).
  const ftp = page.locator(".sb-screen-pre-ride-check__wide-ftp");
  const scale = page.locator(".sb-screen-pre-ride-check__wide-scale");
  await expect(page.locator(".sb-screen-pre-ride-check__wide-check sb-stepper")).toHaveCount(2);
  await expect(ftp.locator(".sb-stepper__label")).toHaveText("FTP");
  await expect(ftp.locator(".sb-stepper__value")).toHaveText("225");
  await expect(ftp.locator(".sb-stepper__bounds")).toHaveText("150 – 300 W");
  await expect(scale.locator(".sb-stepper__label")).toHaveText("Scale");
  await expect(scale.locator(".sb-stepper__value")).toHaveText("100");
  await expect(scale.locator(".sb-stepper__bounds")).toHaveText("50 – 200 %");
  await expect(page.locator("sb-screen-pre-ride-check")).not.toContainText("MAX HR");

  // The plan panel and the devices block sit beside the check column.
  const checkBox = await page.locator(".sb-screen-pre-ride-check__wide-check").boundingBox();
  const sideBox = await page.locator(".sb-screen-pre-ride-check__wide-side").boundingBox();
  if (checkBox === null || sideBox === null) throw new Error("L02 columns have no box");
  expect(Math.round(sideBox.x)).toBeGreaterThanOrEqual(Math.round(checkBox.x + checkBox.width));
  await expect(
    page.locator(".sb-screen-pre-ride-check__wide-side .sb-screen-pre-ride-check__plan-name")
  ).toHaveText("Sweet Spot 3 × 10");
  await expect(
    page.locator(".sb-screen-pre-ride-check__wide-side .sb-screen-pre-ride-check__device")
  ).toHaveCount(2);
  await expect(
    page.locator(".sb-screen-pre-ride-check__wide-layout")
  ).toHaveCSS("max-inline-size", "1152px");
  expect(await boxWidth(page, ".sb-screen-pre-ride-check__wide-layout")).toBe(1152);

  // A step writes through save_settings and the answer drives the readouts
  // (the fixture answers with FTP 230 W, scale 105 %, effective FTP 242 W).
  await ftp.locator(".sb-stepper__button-plus").click();
  await expect(ftp.locator(".sb-stepper__value")).toHaveText("230");
  await expect(scale.locator(".sb-stepper__value")).toHaveText("105");
  await expect(page.locator(".sb-screen-pre-ride-check__effective-ftp")).toHaveText(
    "effective FTP 242 W"
  );

  // The mode control is the same segmented switch as UI-10 and updates the
  // shell subtitle without navigating.
  await page.locator(".sb-segmented-control__option-sim").click();
  await expect(page.locator("sb-laptop-shell .sb-screen-header__subtitle")).toHaveText(
    "2 sensors ready · SIM"
  );
  await expect(page.locator("sb-screen-pre-ride-check")).toBeVisible();

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("wide pre-ride at 1440", violations)).toEqual([]);
});

for (const width of WIDE_WIDTHS) {
  test(`the wide pre-ride holds the NFR-63 layout at ${width} px`, async ({ page }) => {
    await openPreRide(page, width);

    const navWidth = await boxWidth(page, "sb-laptop-shell sb-nav-rail");
    expect(navWidth).toBe(width < 1440 ? 64 : 240);
    expect(await boxWidth(page, ".sb-screen-pre-ride-check__wide-layout")).toBe(
      Math.min(1152, width - navWidth - 48)
    );

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`wide pre-ride at ${width}`, violations)).toEqual([]);
  });
}

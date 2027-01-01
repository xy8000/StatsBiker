// UI-18 / UI-19 — the wide (laptop) chrome, L01 Workouts and L02 Ready to
// ride in the browser harness (PW-01, Q24 = Playwright mandatory; PLT-02,
// PLT-14, PLT-15, NFR-63, WKT-16, WKT-19, WKT-27).
//
// Runs over the BUILT ui/dist through `?route=…&fixture=default` at the wide
// widths of NFR-63 (1200 / 1440 / 1920):
//   - the LaptopShell nests the contract NavRail (240 px, or the 64 px icon
//     rail between 1200 and 1440 by class) and the wide ScreenHeader
//     (`Workouts` + `5 sessions · 30 to 120 min`);
//   - the library renders as one full-width L01 block of rows from the library
//     DTO, and <html> carries data-density="analysis";
//   - a row opens the detail panel beside the list, the repeat stepper
//     re-renders from the `set_repeats` fixture and `Choose` routes to preRide;
//   - the preRide route renders L02 Ready to ride on the same chrome: the
//     header `Ready to ride` + `2 sensors ready · ERG`, the check column with
//     the four-button FTP control (−5 / −1 / +1 / +5, no SCALE control, no
//     MAX HR row), the plan panel and devices beside it, and a step through
//     the `save_settings` fixture re-rendering the FTP value from the answer
//     (no bounds line and no effective-FTP line, operator decision
//     2026-12-20);
//   - the three NFR-63 conditions hold (no overflow, no clipped text, no
//     control under 44 px) at every wide width;
//   - the workout route renders L03 Ride full screen (UI-20): the RideTopbar,
//     the 360 | 984 stats + chart columns, the ChartPanel(Wide) with the live
//     RideGraph (no overline, no duration line), the 56 px reserved notice rail
//     (no dialog on the laptop, NTC-02), the window switch (`10 min` | `Full
//     workout`, the coming 10 minutes), the playhead, the scale stepper in the
//     footer beside the mode switch, the full-height chart, the DSN-14 laptop
//     paused card and the NFR-27 box stability across the rail states.
//
// The six-width route gate also runs in e2e/smoke.spec.ts. The harness sits
// outside ui/src, so the token lint does not scan it — it still carries no
// colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import {
  captureBoxes,
  collectLayoutViolations,
  diffBoxes,
  formatMovements,
  formatViolations
} from "./layout";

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

const TEXT_OVERLAP_PX = 0.5;
const TEXT_OUTSIDE_TOLERANCE_PX = 0.5;

/**
 * The rendered bounding boxes of every full-profile SVG text, measured in
 * Chromium: pairwise overlaps and boxes outside the SVG viewport (clipped or
 * spilled labels) are both failures.
 */
async function profileTextProblems(
  page: Page
): Promise<{ overlaps: string[]; outside: string[] }> {
  const measured = await page.evaluate(() => {
    const svg = document.querySelector("sb-workout-profile[data-mode='full'] svg");
    if (svg === null) return null;
    const frame = svg.getBoundingClientRect();
    const texts = [...svg.querySelectorAll("text")].map((node) => {
      const rect = node.getBoundingClientRect();
      return {
        text: (node.textContent ?? "").trim(),
        x: rect.x,
        y: rect.y,
        right: rect.right,
        bottom: rect.bottom
      };
    });
    return { frame: { x: frame.x, y: frame.y, right: frame.right, bottom: frame.bottom }, texts };
  });
  if (measured === null) throw new Error("no full profile SVG on the page");

  const overlaps: string[] = [];
  measured.texts.forEach((a, index) => {
    for (const b of measured.texts.slice(index + 1)) {
      const x = Math.min(a.right, b.right) - Math.max(a.x, b.x);
      const y = Math.min(a.bottom, b.bottom) - Math.max(a.y, b.y);
      if (x > TEXT_OVERLAP_PX && y > TEXT_OVERLAP_PX) overlaps.push(`${a.text} <-> ${b.text}`);
    }
  });
  const outside = measured.texts
    .filter(
      (box) =>
        box.x < measured.frame.x - TEXT_OUTSIDE_TOLERANCE_PX ||
        box.right > measured.frame.right + TEXT_OUTSIDE_TOLERANCE_PX ||
        box.y < measured.frame.y - TEXT_OUTSIDE_TOLERANCE_PX ||
        box.bottom > measured.frame.bottom + TEXT_OUTSIDE_TOLERANCE_PX
    )
    .map((box) => box.text);
  return { overlaps, outside };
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
  // Full width of the content slot (1440 − 240 rail − 48 shell inset); the
  // 1152 px cap is gone since the v0.1.6 report.
  expect(await boxWidth(page, ".sb-screen-choose-workout__wide-layout")).toBe(1152);
  await expect(page.locator(".sb-screen-choose-workout__wide-row")).toHaveCount(5);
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
  await expect(page.locator("sb-screen-header-phone")).toHaveCount(0);
  // The rail's five items are the five sections, with Workouts active.
  await expect(page.locator("sb-nav-rail .sb-nav-rail__button")).toHaveCount(5);
  await expect(
    page.locator("sb-nav-rail .sb-nav-rail__button[data-item='workouts']")
  ).toHaveAttribute("aria-current", "page");

  // L01 rows are 72 px high since v0.1.3 (56 px before) so the thumbnail
  // renders at the profile's own 326 x 72 aspect: 240 x 53, not a 40 px strip.
  const rowHeight = await page
    .locator(".sb-screen-choose-workout__wide-row")
    .first()
    .evaluate((element) => Math.round(element.getBoundingClientRect().height));
  expect(rowHeight).toBeGreaterThanOrEqual(72);
  const thumbBox = await page
    .locator(".sb-screen-choose-workout__wide-row")
    .first()
    .locator("sb-workout-profile")
    .boundingBox();
  if (thumbBox === null) throw new Error("no box for the wide thumbnail");
  expect(Math.round(thumbBox.width)).toBe(240);
  expect(Math.round(thumbBox.height)).toBe(53);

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
    // Full width of the content slot (viewport − rail − 48 shell inset): the
    // 1152 px cap is gone, the shell's 24 px grid margin per side remains.
    expect(await boxWidth(page, ".sb-screen-choose-workout__wide-layout")).toBe(
      width - navWidth - 48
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

  // ISSUE-270: the one Choose lives in the shell footer bar — disabled until
  // the row is open with its plan, enabled now.
  const footerPrimary = page.locator("sb-laptop-shell .sb-laptop-shell__footer > sb-button-primary");
  await expect(footerPrimary).toHaveText("Choose");
  await expect(footerPrimary).not.toHaveAttribute("aria-disabled", "true");
  await expect(detail.locator("sb-button-primary")).toHaveCount(0);
  await footerPrimary.click();
  await expect(page.locator("sb-screen-pre-ride-check")).toBeVisible();
});

test("the preview panel grows with the viewport (1200 / 1440 / 1920) while the list stays 640 px", async ({
  page
}) => {
  const panelWidths: number[] = [];
  for (const width of WIDE_WIDTHS) {
    await openLibrary(page, width);
    await page
      .locator(
        ".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10'] .sb-screen-choose-workout__wide-row"
      )
      .click();
    await expect(page.locator(".sb-screen-choose-workout__wide-detail")).toBeVisible();
    await expect(
      page.locator(".sb-screen-choose-workout__wide-detail sb-workout-profile")
    ).toHaveAttribute("data-mode", "full");

    expect(await boxWidth(page, ".sb-screen-choose-workout__wide-list")).toBe(640);
    panelWidths.push(await boxWidth(page, ".sb-screen-choose-workout__wide-detail"));

    // Full width of the content slot: viewport − rail − 48 shell inset, split
    // into the 640 px list + 24 px gutter + the preview panel.
    const navWidth = await boxWidth(page, "sb-laptop-shell sb-nav-rail");
    expect(panelWidths.at(-1)).toBe(width - navWidth - 48 - 640 - 24);

    const scroll = await page.evaluate(() => ({
      inner: window.innerWidth,
      scrollWidth: document.documentElement.scrollWidth
    }));
    expect(scroll.scrollWidth).toBeLessThanOrEqual(scroll.inner);
  }
  expect(panelWidths[0]).toBeLessThan(panelWidths[1] ?? 0);
  expect(panelWidths[1]).toBeLessThan(panelWidths[2] ?? 0);
});

for (const width of [1440, 2152] as const) {
  test(`the full profile graph keeps its labels apart and inside the frame at ${width} px`, async ({
    page
  }) => {
    await openLibrary(page, width);
    await page
      .locator(
        ".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10'] .sb-screen-choose-workout__wide-row"
      )
      .click();
    const detail = page.locator(".sb-screen-choose-workout__wide-detail");
    await expect(detail.locator("sb-workout-profile")).toHaveAttribute("data-mode", "full");
    // 1440 → the 488 px L01 panel; 2152 → a 1200 px wide panel.
    expect(await boxWidth(page, ".sb-screen-choose-workout__wide-detail")).toBe(
      width === 1440 ? 488 : 1200
    );

    // The interval boundary rules are back (one per internal boundary, behind
    // the bars) and the short x-axis tick marks at every block change are gone.
    const blockCount = await detail.locator(".sb-workout-profile__block").count();
    await expect(detail.locator(".sb-workout-profile__boundary")).toHaveCount(blockCount - 1);
    await expect(detail.locator(".sb-workout-profile__tick")).toHaveCount(0);

    // Watts only on the y axis (no % FTP column): ftpW 225, ceiling 100 %.
    const watts = await detail
      .locator(".sb-workout-profile__axis-label-watts")
      .evaluateAll((nodes) => nodes.map((node) => (node.textContent ?? "").trim()));
    expect(watts).toEqual(["0 W", "56 W", "113 W", "169 W", "225 W"]);
    const ftpTick = detail.locator('.sb-workout-profile__axis-label-watts[data-ftp="true"]');
    await expect(ftpTick).toHaveCount(1);
    await expect(ftpTick).toHaveText("225 W");
    // No percentage text drawn as an axis label.
    const axisTexts = await detail
      .locator(".sb-workout-profile__axis-label, .sb-workout-profile__axis-label-watts")
      .evaluateAll((nodes) => nodes.map((node) => (node.textContent ?? "").trim()));
    expect(axisTexts.filter((text) => text.includes("%"))).toEqual([]);
    // 0:00 and the total duration always print; the crowded interior
    // boundaries are stripped instead of touching each other.
    expect(axisTexts).toContain("00:00");
    expect(axisTexts).toContain("50:00");

    const problems = await profileTextProblems(page);
    expect(problems.overlaps, "overlapping profile text").toEqual([]);
    expect(problems.outside, "profile text outside the SVG frame").toEqual([]);

    // The repeat stepper shows no bounds line (v0.1.6: no `1 – 99`).
    const stepper = detail.locator("sb-stepper");
    await expect(stepper.locator(".sb-stepper__bounds")).toBeHidden();
    await expect(stepper).not.toContainText("1 – 99");
  });
}

for (const width of WIDE_WIDTHS) {
  test(`the full profile draws at the app font sizes (11 px / 12 px) and 1:1 scale at ${width} px`, async ({
    page
  }) => {
    await openLibrary(page, width);
    await page
      .locator(
        ".sb-screen-choose-workout__row[data-workout-id='starter-sweet-spot-3x10'] .sb-screen-choose-workout__wide-row"
      )
      .click();
    const detail = page.locator(".sb-screen-choose-workout__wide-detail");
    await expect(detail.locator("sb-workout-profile")).toHaveAttribute("data-mode", "full");

    const measured = await page.evaluate(() => {
      const host = document.querySelector<HTMLElement>(
        ".sb-screen-choose-workout__wide-detail sb-workout-profile"
      );
      const svg = host?.querySelector("svg");
      if (host === null || svg === null || svg === undefined) return null;
      const matrix = (svg as SVGGraphicsElement).getScreenCTM();
      const hostBox = host.getBoundingClientRect();
      const svgBox = svg.getBoundingClientRect();
      const viewBox = (svg.getAttribute("viewBox") ?? "").split(/\s+/).map(Number);
      const fonts: Record<string, string[]> = {};
      for (const cls of [
        "sb-workout-profile__axis-label-watts",
        "sb-workout-profile__axis-label",
        "sb-workout-profile__segment-label",
        "sb-workout-profile__repeat-count"
      ]) {
        fonts[cls] = [...svg.querySelectorAll(`.${cls}`)].map(
          (node) => getComputedStyle(node).fontSize
        );
      }
      return {
        scaleX: matrix?.a ?? 0,
        scaleY: matrix?.d ?? 0,
        hostWidth: hostBox.width,
        svgWidth: svgBox.width,
        svgHeight: svgBox.height,
        viewWidth: viewBox[2] ?? 0,
        viewHeight: viewBox[3] ?? 0,
        fonts
      };
    });
    if (measured === null) throw new Error("no full profile SVG on the page");

    // One SVG user unit is one CSS pixel: no zoomed graph, no scaled labels.
    expect(measured.scaleX).toBeCloseTo(1, 2);
    expect(measured.scaleY).toBeCloseTo(1, 2);
    expect(Math.abs(measured.viewWidth - measured.hostWidth)).toBeLessThanOrEqual(1);
    expect(Math.abs(measured.svgWidth - measured.hostWidth)).toBeLessThanOrEqual(1);
    expect(Math.abs(measured.svgHeight - 240)).toBeLessThanOrEqual(1);
    expect(measured.viewHeight).toBe(240);

    // The app type steps, at every panel width: captions 11 px, repeat 12 px.
    expect(measured.fonts["sb-workout-profile__axis-label-watts"]?.length).toBeGreaterThan(0);
    for (const size of measured.fonts["sb-workout-profile__axis-label-watts"] ?? []) {
      expect(size).toBe("11px");
    }
    expect(measured.fonts["sb-workout-profile__axis-label"]?.length).toBeGreaterThan(0);
    for (const size of measured.fonts["sb-workout-profile__axis-label"] ?? []) {
      expect(size).toBe("11px");
    }
    expect(measured.fonts["sb-workout-profile__segment-label"]?.length).toBeGreaterThan(0);
    for (const size of measured.fonts["sb-workout-profile__segment-label"] ?? []) {
      expect(size).toBe("11px");
    }
    expect(measured.fonts["sb-workout-profile__repeat-count"]).toEqual(["12px"]);

    const problems = await profileTextProblems(page);
    expect(problems.overlaps, "overlapping profile text").toEqual([]);
    expect(problems.outside, "profile text outside the SVG frame").toEqual([]);
  });
}

// ---- L02 Ready to ride (UI-19) ---------------------------------------------

async function openPreRide(page: Page, width: number): Promise<void> {
  await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=preRide&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-pre-ride-check")).toBeVisible();
  await expect(page.locator("sb-ftp-stepper")).toBeVisible();
}

test("preRide at 1440 px renders L02 Ready to ride with the four-button FTP control", async ({
  page
}) => {
  await openPreRide(page, 1440);

  await expect(page.locator("sb-app-shell")).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("html")).toHaveAttribute("data-density", "analysis");
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Ready to ride");
  await expect(page.locator("sb-laptop-shell .sb-screen-header__subtitle")).toHaveText(
    "2 sensors ready · ERG"
  );
  // issue 696 / 736: the CLUSTER section (the Cluster head's own words) is the
  // third card of the side column below the devices; the grid is the layout's
  // only child and the subtitle stays the sensors + mode line.
  await expect(page.locator(".sb-screen-pre-ride-check__wide-layout > :first-child")).toHaveClass(
    "sb-screen-pre-ride-check__wide-grid"
  );
  await expect(page.locator(".sb-screen-pre-ride-check__wide-side > :last-child")).toHaveClass(
    "sb-screen-pre-ride-check__cluster"
  );
  await expect(page.locator(".sb-screen-pre-ride-check__cluster")).toContainText(
    "Synced · Main · Quorum 1 of 2 · pair"
  );
  await expect(
    page.locator("sb-nav-rail .sb-nav-rail__button[data-item='ride']")
  ).toHaveAttribute("aria-current", "page");

  // The phone header and the read-only PrefRows are not on the wide composition.
  await expect(page.locator("sb-screen-header-phone")).toHaveCount(0);
  // ISSUE-271: GO sits in the LaptopShell footer bar (one 200 x 44 primary at
  // the right end on the 24 px gutter); the screen body carries no primary.
  await expect(page.locator("sb-laptop-shell .sb-laptop-shell__footer > sb-button-primary")).toBeVisible();
  await expect(page.locator("sb-laptop-shell .sb-laptop-shell__footer > sb-button-primary")).toHaveText("GO");
  await expect(page.locator("sb-screen-pre-ride-check sb-button-primary")).toHaveCount(0);
  await expect(page.locator(".sb-screen-pre-ride-check__wide-actions")).toHaveCount(0);
  const goBox = await page
    .locator("sb-laptop-shell .sb-laptop-shell__footer > sb-button-primary")
    .boundingBox();
  if (goBox === null) throw new Error("footer GO has no box");
  expect(Math.round(goBox.width)).toBe(200);
  expect(Math.round(goBox.height)).toBe(44);
  expect(Math.round(goBox.x + goBox.width)).toBe(1440 - 24);
  expect(Math.round(goBox.y + goBox.height)).toBe(900 - 12);

  // The FTP control: four labelled step buttons (−5 / −1 / +1 / +5) around the
  // value — no contract Stepper, no SCALE control (every new ride starts at
  // 100 %, operator rule 2026-12-20) and no MAX HR row in v0.1 (Q19 = a).
  const ftp = page.locator("sb-screen-pre-ride-check sb-ftp-stepper");
  const steps = page.locator("sb-ftp-stepper .sb-ftp-stepper__step");
  await expect(page.locator("sb-screen-pre-ride-check__wide-check sb-stepper")).toHaveCount(0);
  await expect(steps).toHaveCount(4);
  await expect(steps).toHaveText(["−5", "−1", "+1", "+5"]);
  await expect(steps.nth(0)).toHaveAttribute("aria-label", "Decrease FTP by 5 W");
  await expect(steps.nth(1)).toHaveAttribute("aria-label", "Decrease FTP by 1 W");
  await expect(steps.nth(2)).toHaveAttribute("aria-label", "Increase FTP by 1 W");
  await expect(steps.nth(3)).toHaveAttribute("aria-label", "Increase FTP by 5 W");
  await expect(ftp.locator(".sb-ftp-stepper__label")).toHaveText("FTP");
  await expect(ftp.locator(".sb-ftp-stepper__value")).toHaveText("225");
  await expect(ftp.locator(".sb-ftp-stepper__unit")).toHaveText("W");
  // Operator decision 2026-12-20: the internal 150–400 W bounds and the
  // effective-FTP line are not drawn on the wide check.
  await expect(page.locator(".sb-screen-pre-ride-check__ftp-bounds")).toHaveCount(0);
  await expect(page.locator(".sb-screen-pre-ride-check__effective-ftp")).toHaveCount(0);
  const screenText = (await page.locator("sb-screen-pre-ride-check").innerText()).toUpperCase();
  expect(screenText).not.toContain("SCALE");
  expect(screenText).not.toContain("105");
  expect(screenText).not.toContain("MAX HR");
  expect(screenText).not.toContain("150");
  expect(screenText).not.toContain("400");
  expect(screenText).not.toContain("EFFECTIVE FTP");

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

  // A step writes through save_settings and the answer drives the FTP value
  // (the fixture answers with FTP 230 W at the always-100 % start scale; the
  // effective-FTP line stays absent).
  await steps.nth(3).click();
  await expect(ftp.locator(".sb-ftp-stepper__value")).toHaveText("230");
  await expect(page.locator(".sb-screen-pre-ride-check__effective-ftp")).toHaveCount(0);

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

// ---- L04 Summary (UI-21) ----------------------------------------------------

async function openSummary(page: Page, width: number): Promise<void> {
  await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=summary&fixture=default");
  await expect(page.locator("sb-laptop-shell sb-screen-summary")).toBeVisible();
  await expect(page.locator(".sb-screen-summary__wide-grid")).toBeVisible();
}

test("summary at 1440 px renders L04 Summary: two columns, wide graph, Done and Quit", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });

  await openSummary(page, 1440);

  await expect(page.locator("sb-app-shell")).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("html")).toHaveAttribute("data-density", "analysis");
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Ride complete");
  // The rail returns on L04, History active (dsn-alignment.md).
  await expect(
    page.locator("sb-nav-rail .sb-nav-rail__button[data-item='history']")
  ).toHaveAttribute("aria-current", "page");
  // The phone header and the compact graph card are not on the wide screen.
  await expect(page.locator("sb-screen-header-phone")).toHaveCount(0);
  await expect(page.locator(".sb-screen-summary__plot")).toHaveCount(0);

  // The stats column: six 32/600 tiles (368 x 96), the devices and the sync row.
  const side = page.locator(".sb-screen-summary__wide-side");
  await expect(side.locator(".sb-screen-summary__stat")).toHaveCount(6);
  const statBox = await side.locator(".sb-screen-summary__stat").first().boundingBox();
  if (statBox === null) throw new Error("stat tile has no box");
  expect(Math.round(statBox.width)).toBe(368);
  expect(Math.round(statBox.height)).toBeGreaterThanOrEqual(96);
  const statFont = await side
    .locator(".sb-screen-summary__stat-value")
    .first()
    .evaluate((element) => getComputedStyle(element).fontSize);
  expect(statFont).toBe("32px");
  await expect(side.locator("sb-device-chip .sb-device-chip__label")).toHaveText([
    "Trainer · Wahoo Kickr",
    "Heart rate · Garmin HRM"
  ]);
  // The one devices & sync card (issue #550): a 368 px surface card under the
  // stat tiles holding the device line and the destination row.
  const rideLog = side.locator(".sb-screen-summary__ride-log");
  await expect(rideLog).toHaveCount(1);
  await expect(rideLog.locator("sb-section-label h2")).toHaveText("Devices & sync");
  const logBox = await rideLog.boundingBox();
  if (logBox === null) throw new Error("the wide ride-log card has no box");
  expect(Math.round(logBox.width)).toBe(368);
  const wideRow = side.locator(".sb-screen-summary__ride-log-row");
  await expect(wideRow).toHaveCount(1);
  await expect(wideRow.locator("sb-sync-state-chip .sb-sync-state-chip__label")).toHaveText(
    "Not configured"
  );
  const wideRowBox = await wideRow.boundingBox();
  if (wideRowBox === null) throw new Error("the wide ride-log row has no box");
  expect(Math.round(wideRowBox.height)).toBeGreaterThanOrEqual(44);
  // The card's inner content never outgrows the card (no horizontal overflow).
  const cardOverflow = await rideLog.evaluate((node) => node.scrollWidth - node.clientWidth);
  expect(cardOverflow).toBeLessThanOrEqual(0);

  // The content column: the full-width graph in ChartPanel (Wide) on the
  // detail face of the ride graph (the ride details merged into the summary,
  // v0.1.3: 520 px, hover cursor, no notice rail, no window switch, two y
  // axes), the power curve's own ChartPanel under it (issue 551), then the
  // ride-details block.
  const main = page.locator(".sb-screen-summary__wide-main");
  const graphChart = main.locator(".sb-screen-summary__wide-chart");
  await expect(graphChart.locator("sb-chart-panel")).toHaveAttribute("data-bp", "wide");
  await expect(graphChart.locator(".sb-chart-panel__label")).toHaveText("Ride graph");
  await expect(graphChart.locator(".sb-chart-panel__meta")).toHaveText("WHOLE RIDE · 00:00 – 50:00");
  await expect(graphChart.locator(".sb-chart-panel__axis-unit")).toHaveText("Power (W)");
  await expect(main.locator("sb-ride-graph")).toHaveAttribute("data-variant", "detail");
  await expect(page.locator("sb-ride-graph .sb-ride-graph__band")).toHaveCount(0);
  await expect(page.locator("sb-ride-graph .sb-ride-graph__window-button")).toHaveCount(0);
  await expect(main.locator("sb-ride-graph canvas").first()).toBeVisible();
  await expect(main.locator("sb-ride-graph .u-axis")).toHaveCount(3);
  const graphBox = await main.locator("sb-ride-graph").boundingBox();
  if (graphBox === null) throw new Error("wide graph has no box");
  expect(Math.round(graphBox.height)).toBe(520);
  // The canvas carries the shared 16 px top inset, so the observed-span heart
  // rate top sits clear of the `Power (W)` caption (ISSUE-327).
  const detailTopInset = await main.locator("sb-ride-graph").evaluate((host) => {
    const over = host.querySelector(".u-over");
    if (over === null) return null;
    return Math.round(over.getBoundingClientRect().top - host.getBoundingClientRect().top);
  });
  expect(detailTopInset).toBe(16);

  // The power curve (issue 551): its own ChartPanel (Wide) 16 px under the
  // graph panel — label, covered span as meta, power axis unit, plot 726 x 260
  // on two axes (Duration + Power (W)), no hover cursor.
  const powerChart = main.locator(".sb-screen-summary__wide-power-curve");
  await expect(powerChart).toHaveCount(1);
  const powerPanel = powerChart.locator("sb-chart-panel");
  await expect(powerPanel).toHaveAttribute("data-bp", "wide");
  await expect(powerPanel.locator(".sb-chart-panel__label")).toHaveText("Power curve");
  await expect(powerPanel.locator(".sb-chart-panel__meta")).toHaveText("1 s – 6 h");
  await expect(powerPanel.locator(".sb-chart-panel__axis-unit")).toHaveText("Power (W)");
  const powerLegend = powerChart.locator(".sb-screen-summary__power-legend");
  await expect(powerLegend.locator(".sb-screen-summary__power-legend-item")).toHaveText([
    "Ride",
    "Max"
  ]);
  await expect(powerLegend.locator(".sb-screen-summary__power-legend-swatch")).toHaveCount(2);
  await expect(powerChart.locator(".sb-screen-summary__power-caption")).toHaveCount(1);
  const powerPlot = powerChart.locator(".sb-screen-summary__power-plot");
  await expect(powerPlot).toHaveAttribute("data-series", "power");
  await expect(powerPlot.locator("canvas")).toHaveCount(1);
  await expect(powerPlot.locator(".u-axis")).toHaveCount(2);
  const powerPlotBox = await powerPlot.boundingBox();
  if (powerPlotBox === null) throw new Error("wide power curve plot has no box");
  expect(Math.round(powerPlotBox.width)).toBe(726);
  expect(Math.round(powerPlotBox.height)).toBe(260);
  const powerPanelBox = await powerPanel.boundingBox();
  const graphPanelBox = await graphChart.locator("sb-chart-panel").boundingBox();
  if (powerPanelBox === null || graphPanelBox === null) {
    throw new Error("a wide chart panel has no box");
  }
  // ≈322 px (the 460 px Wide floor is lifted for this panel only), 16 px gap.
  expect(Math.round(powerPanelBox.height)).toBeLessThanOrEqual(330);
  expect(Math.round(powerPanelBox.height)).toBeGreaterThanOrEqual(300);
  const powerChartBox = await powerChart.boundingBox();
  if (powerChartBox === null) throw new Error("wide power curve section has no box");
  expect(Math.round(powerChartBox.y - (graphPanelBox.y + graphPanelBox.height))).toBe(16);
  // The legend row (14 px) sits 8 px above the panel: panel top = section top + 22.
  const wideLegendBox = await powerLegend.boundingBox();
  const wideCaptionBox = await powerChart.locator(".sb-screen-summary__power-caption").boundingBox();
  if (wideLegendBox === null || wideCaptionBox === null) {
    throw new Error("a wide power-curve part has no box");
  }
  expect(Math.round(wideLegendBox.x - powerPanelBox.x)).toBe(0);
  const wideLegendInset = await powerLegend.evaluate((node) => getComputedStyle(node).paddingLeft);
  expect(wideLegendInset).toBe("16px");
  const wideCaptionInset = await powerChart
    .locator(".sb-screen-summary__power-caption")
    .evaluate((node) => getComputedStyle(node).paddingLeft);
  expect(wideCaptionInset).toBe("16px");
  expect(Math.round(powerPanelBox.y - powerChartBox.y)).toBe(22);
  expect(Math.round(wideCaptionBox.y - (powerPanelBox.y + powerPanelBox.height))).toBe(8);
  // The ride-details block travels with the summary blocks: the snapshot line
  // and the ANA-10 rule sentence are gone (2026-12-29) and the live read
  // carries no HR bands, so the HR block is not attached there.
  await expect(main.locator(".sb-screen-summary__snapshot")).toHaveCount(0);
  await expect(main.locator(".sb-screen-summary__rule")).toHaveCount(0);
  await expect(main.locator(".sb-screen-summary__hr-zones")).toHaveCount(0);
  // The five-column L04 zone table: header row ZONE / TIME / SHARE / AVG W /
  // AVG HR, seven rows, the averages as bare numbers right-aligned over their
  // columns — no compact ZoneRow in the wide composition.
  await expect(main.locator("sb-zone-row")).toHaveCount(0);
  const zoneTable = main.locator(".sb-screen-summary__wide-zone-table");
  await expect(zoneTable).toHaveCount(1);
  await expect(zoneTable.locator("thead th")).toHaveText([
    "Zone",
    "Time",
    "Share",
    "Avg W",
    "Avg HR"
  ]);
  await expect(zoneTable.locator(".sb-screen-summary__wide-zone-row")).toHaveCount(7);
  const z3Row = zoneTable.locator('.sb-screen-summary__wide-zone-row[data-zone="z3"]');
  await expect(z3Row.locator('th[scope="row"]')).toHaveText("Z3 Tempo");
  await expect(z3Row.locator('td[data-column="time"]')).toHaveText("27:00");
  await expect(z3Row.locator('td[data-column="share"]')).toHaveText("54 %");
  await expect(z3Row.locator('td[data-column="avgW"]')).toHaveText("198");
  await expect(z3Row.locator('td[data-column="avgHr"]')).toHaveText("147");
  // The two averages sit right-aligned in their cells.
  for (const column of ["avgW", "avgHr"]) {
    const align = await z3Row
      .locator(`td[data-column="${column}"]`)
      .evaluate((cell: HTMLElement) => getComputedStyle(cell).textAlign);
    expect(["end", "right"], `${column} alignment`).toContain(align);
  }
  // The header columns follow the L04 plan 380 / 200 / 180 / 200 / 160.
  const plan = [380, 200, 180, 200, 160].map((weight) => weight / 1120);
  const columnWidths = await zoneTable
    .locator("thead th")
    .evaluateAll((cells: HTMLElement[]) =>
      cells.map((cell: HTMLElement) => cell.getBoundingClientRect().width)
    );
  const tableWidth = columnWidths.reduce((sum: number, width: number) => sum + width, 0);
  columnWidths.forEach((width: number, index: number) => {
    expect(Math.abs(width / tableWidth - (plan[index] ?? 0))).toBeLessThan(0.005);
  });
  // The table is 40 + 7 × 36 high: header row and the seven zone rows.
  const headerBox = await zoneTable.locator("thead th").first().boundingBox();
  const rowBox = await z3Row.boundingBox();
  if (headerBox === null || rowBox === null) throw new Error("L04 zone table has no box");
  expect(Math.round(headerBox.height)).toBe(40);
  expect(Math.round(rowBox.height)).toBe(36);

  await expect(main.locator(".sb-screen-summary__sweet-spot")).toHaveText(
    "of which SS · 20:30 · 41 %"
  );
  await expect(main.locator(".sb-screen-summary__interval-row")).toHaveCount(7);

  // Two columns: stats column 368 left of the content column 760, same top.
  const sideBox = await side.boundingBox();
  const mainBox = await main.boundingBox();
  if (sideBox === null || mainBox === null) throw new Error("L04 columns have no box");
  expect(Math.round(sideBox.x + sideBox.width)).toBeLessThanOrEqual(Math.round(mainBox.x));
  expect(Math.round(mainBox.y)).toBe(Math.round(sideBox.y));
  expect(Math.round(sideBox.width)).toBe(368);
  expect(Math.round(mainBox.width)).toBe(760);

  // Done: the one primary in the shared shell footer (issue 416), 200 x 44 at
  // the right edge of the 1152 column; no screen-owned action row remains.
  await expect(page.locator(".sb-screen-summary__wide-actions")).toHaveCount(0);
  const done = page.locator(".sb-laptop-shell__footer > sb-button-primary");
  await expect(done).toBeVisible();
  await expect(done).toHaveText("Done");
  const doneBox = await done.boundingBox();
  if (doneBox === null) throw new Error("Done has no box");
  expect(Math.round(doneBox.width)).toBe(200);
  expect(Math.round(doneBox.height)).toBe(44);
  const layoutBox = await page.locator(".sb-screen-summary__wide-layout").boundingBox();
  if (layoutBox === null) throw new Error("L04 layout has no box");
  expect(Math.round(doneBox.x + doneBox.width)).toBe(Math.round(layoutBox.x + layoutBox.width));

  // Quit: the header text action, at the 44 px NFR-63 floor.
  const quit = page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__action");
  await expect(quit).toBeVisible();
  await expect(quit).toHaveText("Quit");
  const quitBox = await quit.boundingBox();
  if (quitBox === null) throw new Error("Quit has no box");
  expect(quitBox.height).toBeGreaterThanOrEqual(44);
  expect(quitBox.width).toBeGreaterThanOrEqual(44);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("L04 summary at 1440", violations)).toEqual([]);
  expect(errors).toEqual([]);
});

for (const width of WIDE_WIDTHS) {
  test(`the L04 summary holds the NFR-63 layout at ${width} px`, async ({ page }) => {
    await openSummary(page, width);

    const navWidth = await boxWidth(page, "sb-laptop-shell sb-nav-rail");
    expect(navWidth).toBe(width < 1440 ? 64 : 240);
    expect(await boxWidth(page, ".sb-screen-summary__wide-layout")).toBe(
      Math.min(1152, width - navWidth - 48)
    );

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`L04 summary at ${width}`, violations)).toEqual([]);
  });
}

test("Done and Quit on the wide summary both return to the library", async ({ page }) => {
  await openSummary(page, 1440);
  await page.locator(".sb-laptop-shell__footer > sb-button-primary").click();
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();
  await expect(page.locator("sb-screen-summary")).toHaveCount(0);

  await openSummary(page, 1440);
  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__action").click();
  await expect(page.locator("sb-laptop-shell sb-screen-choose-workout")).toBeVisible();
  await expect(page.locator("sb-screen-summary")).toHaveCount(0);
  // The next route carries no stale header action.
  await expect(page.locator("sb-laptop-shell .sb-screen-header__action")).toBeHidden();
});

// ---- L03 Ride (UI-20) -------------------------------------------------------

async function openRide(page: Page, width: number, fixture = "default"): Promise<void> {
  await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
  await page.goto(`/?route=workout&fixture=${fixture}`);
  await expect(page.locator("sb-screen-workout sb-ride-topbar")).toBeVisible();
  await expect(page.locator("sb-screen-workout sb-chart-panel sb-ride-graph")).toBeVisible();
}

/** The NFR-27 box set of the L03 ride: the metrics column and the chart card. */
const RIDE_BOXES = {
  stats: ".sb-screen-workout__wide-stats",
  power: ".sb-screen-workout__wide-power",
  target: ".sb-screen-workout__wide-target",
  chart: ".sb-screen-workout__wide-chart",
  panel: "sb-chart-panel",
  rail: ".sb-ride-graph__band",
  plot: ".sb-ride-graph__plot",
  fullscreen: ".sb-screen-workout__fullscreen"
} as const;

test("workout at 1440 px renders L03 Ride full screen: topbar, stats column, chart, reserved rail", async ({
  page
}) => {
  await openRide(page, 1440);

  // Full screen: no LaptopShell, no nav rail, the ride's own topbar.
  await expect(page.locator("sb-app-shell")).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("html")).toHaveAttribute("data-density", "analysis");
  await expect(page.locator("sb-laptop-shell")).toHaveCount(0);
  await expect(page.locator("sb-nav-rail")).toHaveCount(0);
  await expect(page.locator("sb-screen-workout sb-ride-topbar h1")).toHaveText(
    "Sweet Spot 3 × 10"
  );
  // The scale control moved from the topbar into the footer (operator report
  // 2026-12-20): the topbar's contract slot is hidden, the footer carries the
  // stepper beside the ERG|SIM switch.
  await expect(
    page.locator("sb-screen-workout sb-ride-topbar .sb-ride-topbar__scale")
  ).toBeHidden();
  await expect(
    page.locator("sb-screen-workout .sb-screen-workout__wide-bar .sb-scale-stepper__value")
  ).toHaveText("100");
  await expect(page.locator("sb-screen-workout sb-ride-topbar .sb-ride-topbar__exit")).toBeVisible();
  // The fullscreen toggle sits inside the ride header's trailing slot (issues
  // #658, #691); the fixture transport acks the command so the click flips
  // the pressed state, the accessible name and the icon path.
  const fullscreen = page.locator("sb-screen-workout .sb-screen-workout__fullscreen");
  await expect(fullscreen).toBeVisible();
  await expect(fullscreen).toHaveAttribute("aria-label", "Fullscreen");
  await expect(fullscreen).toHaveAttribute("aria-pressed", "false");
  await fullscreen.click();
  await expect(fullscreen).toHaveAttribute("aria-pressed", "true");
  await expect(fullscreen).toHaveAttribute("aria-label", "Exit fullscreen");
  await fullscreen.click();
  await expect(fullscreen).toHaveAttribute("aria-pressed", "false");
  await expect(fullscreen).toHaveAttribute("aria-label", "Fullscreen");
  // The phone 04 parts are gone, not duplicated.
  await expect(page.locator("sb-gauge")).toHaveCount(0);
  await expect(page.locator("sb-ride-header")).toHaveCount(0);

  // Stats column from the DTO.
  await expect(page.locator(".sb-screen-workout__wide-power .sb-stat-power__value")).toHaveText(
    "218"
  );
  await expect(page.locator(".sb-screen-workout__wide-power .sb-stat-power__delta")).toHaveText(
    "+15 W · effective FTP 225 W"
  );
  await expect(page.locator(".sb-screen-workout__wide-target .sb-stat-target__label")).toHaveText(
    "TARGET · Z3 · ENFORCED IN ERG"
  );
  await expect(page.locator(".sb-screen-workout__wide-target .sb-stat-target__value")).toHaveText(
    "203 W"
  );
  await expect(page.locator(".sb-screen-workout__wide-current .sb-current-block__name")).toHaveText(
    "10 min at 90 %"
  );

  // Chart panel (Wide) + the live graph with its two y-axes drawn on canvases.
  await expect(page.locator("sb-chart-panel")).toHaveAttribute("data-bp", "wide");
  // The `LIVE RIDE GRAPH` overline and the duration line in the top right are
  // gone (operator report 2026-12-20); so is the `Power (W)` caption above the
  // plot (2026-12-19). The vertical axis titles stay on the plot itself.
  await expect(page.locator(".sb-chart-panel__label")).toBeHidden();
  await expect(page.locator(".sb-chart-panel__meta")).toBeHidden();
  await expect(page.locator(".sb-chart-panel__axis-unit")).toBeHidden();
  expect(await page.locator("sb-ride-graph canvas").count()).toBeGreaterThan(0);
  // The live graph fills the window height (only the upper half was used before).
  const plotHeight = await page
    .locator(".sb-ride-graph__plot")
    .evaluate((element) => Math.round(element.getBoundingClientRect().height));
  expect(plotHeight).toBeGreaterThanOrEqual(480);
  // The playhead marks the current position (37:30 on the 50:00 plan = 75 %).
  await expect(page.locator("sb-ride-graph .sb-ride-graph__playhead")).toBeVisible();
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-playhead", "75");
  // The window switch reads `10 min` | `Full workout` — never a duration.
  await expect(page.locator(".sb-ride-graph__window-button")).toHaveText([
    "10 min",
    "Full workout"
  ]);
  // The reserved notice rail: 56 px high, present with no notice (NFR-27).
  await expect(page.locator(".sb-ride-graph__band")).toBeVisible();
  const railHeight = await page
    .locator(".sb-ride-graph__band")
    .evaluate((element) => Math.round(element.getBoundingClientRect().height));
  expect(railHeight).toBe(56);
  // The rail no longer sits flush on the canvas: one --space-2 gap plus the
  // 16 px canvas top inset keep the observed-span heart-rate trace off the
  // rail's border (ISSUE-327).
  const graphInset = await page.evaluate(() => {
    const band = document.querySelector(".sb-ride-graph__band");
    const plot = document.querySelector(".sb-ride-graph__plot");
    const over = plot?.querySelector(".u-over");
    if (band === null || plot === null || over == null) return null;
    const plotRect = plot.getBoundingClientRect();
    return {
      railToCanvas: Math.round(plotRect.top - band.getBoundingClientRect().bottom),
      canvasTopInset: Math.round(over.getBoundingClientRect().top - plotRect.top)
    };
  });
  expect(graphInset).toEqual({ railToCanvas: 8, canvasTopInset: 16 });
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-rail", "empty");
  // The mode switch appears once, in the bottom bar (style-guide §20 rule 2),
  // with the scale stepper right of the centred chips and the switch at the
  // footer's right end (issue 789).
  await expect(page.locator("sb-screen-workout sb-segmented-control")).toHaveCount(1);
  await expect(
    page.locator(".sb-screen-workout__wide-bar sb-segmented-control")
  ).toBeVisible();
  const footerOrder = await page
    .locator(".sb-screen-workout__wide-bar > *")
    .evaluateAll((children) =>
      children.map((child) => ({
        tag: child.tagName.toLowerCase(),
        className: child.className
      }))
    );
  expect(footerOrder.map((child) => child.tag)).toEqual([
    "sb-bottom-bar-two-action",
    // The cluster chips row of CS-13 (CLU-19): hidden while the session
    // holds no live peripheral, so it keeps its slot without moving the bar.
    "div",
    // The right cluster: stepper + the one ERG|SIM switch.
    "div"
  ]);
  expect(footerOrder[1]?.className).toContain("sb-screen-workout__chips");
  expect(footerOrder[2]?.className).toContain("sb-screen-workout__wide-bar-end");
  expect(
    await page.locator(".sb-screen-workout__wide-bar-end > sb-segmented-control").count()
  ).toBe(1);

  // The stats column (360fr) sits left of the chart column (984fr) on one row
  // (ISSUE-267: 24 px page gutter each side, 32 px column gutter).
  const statsBox = await page.locator(".sb-screen-workout__wide-stats").boundingBox();
  const chartBox = await page.locator(".sb-screen-workout__wide-chart").boundingBox();
  if (statsBox === null || chartBox === null) throw new Error("L03 columns have no box");
  expect(Math.round(statsBox.x + statsBox.width)).toBeLessThanOrEqual(Math.round(chartBox.x));
  expect(Math.round(chartBox.y)).toBe(Math.round(statsBox.y));
  expect(Math.round(statsBox.x)).toBe(24);
  expect(Math.round(chartBox.x + chartBox.width)).toBe(1440 - 24);
  expect(Math.round(statsBox.width)).toBe(364);
  expect(Math.round(chartBox.width)).toBe(996);

  // The 10-minute window with the 30 s look-back and the whole workout switch
  // the visible range (LIVE-02; operator reports 2026-12-20): the window
  // starts 30 s behind now (37:00 on the 37:30 ride), so the playhead sits at
  // 5 % and the next 9:30 run to the right.
  await page.locator('.sb-ride-graph__window-button[data-mode="10min"]').click();
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-mode", "10min");
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-playhead", "5");
  await expect(
    page.locator('.sb-ride-graph__window-button[data-mode="10min"]')
  ).toHaveAttribute("aria-pressed", "true");
  await page.locator('.sb-ride-graph__window-button[data-mode="whole"]').click();
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-mode", "whole");
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-playhead", "75");

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("L03 ride at 1440", violations)).toEqual([]);
});

for (const width of WIDE_WIDTHS) {
  test(`the L03 ride holds the NFR-63 layout at ${width} px`, async ({ page }) => {
    await openRide(page, width);

    const statsBox = await page.locator(".sb-screen-workout__wide-stats").boundingBox();
    const chartBox = await page.locator(".sb-screen-workout__wide-chart").boundingBox();
    if (statsBox === null || chartBox === null) throw new Error("L03 columns have no box");
    expect(Math.round(statsBox.x + statsBox.width)).toBeLessThanOrEqual(Math.round(chartBox.x));
    // Fluid columns: the pair fills the window minus the 24 px page gutter on
    // each side and the 32 px column gutter (ISSUE-267).
    expect(Math.round(statsBox.width + chartBox.width) + 32 + 24 * 2).toBe(width);

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`L03 ride at ${width}`, violations)).toEqual([]);
  });
}

test("the fullscreen toggle sits inside the ride header on the header surface at 1200/1440/1920 (#691)", async ({
  page
}) => {
  for (const width of WIDE_WIDTHS) {
    await openRide(page, width);
    const header = page.locator("sb-screen-workout sb-ride-topbar");
    const fullscreen = page.locator(
      "sb-screen-workout sb-ride-topbar .sb-screen-workout__fullscreen"
    );
    await expect(fullscreen).toBeVisible();
    // Descendant of the header, not a sibling beside it on the canvas.
    await expect(page.locator("sb-screen-workout .sb-screen-workout__wide-top > .sb-screen-workout__fullscreen")).toHaveCount(0);
    await expect(
      page.locator("sb-screen-workout .sb-ride-topbar__trailing > .sb-screen-workout__fullscreen")
    ).toHaveCount(1);

    const headerBox = await header.boundingBox();
    const buttonBox = await fullscreen.boundingBox();
    if (headerBox === null || buttonBox === null) throw new Error("fullscreen toggle has no box");
    expect(Math.round(buttonBox.width)).toBe(44);
    expect(Math.round(buttonBox.height)).toBe(44);
    // Box containment: 24 px from the window's inline end, inside the 64 px row.
    expect(
      Math.abs(buttonBox.x + buttonBox.width - (headerBox.x + headerBox.width - 24))
    ).toBeLessThanOrEqual(0.5);
    expect(buttonBox.y).toBeGreaterThanOrEqual(headerBox.y - 0.5);
    expect(buttonBox.y + buttonBox.height).toBeLessThanOrEqual(headerBox.y + headerBox.height + 0.5);
    expect(Math.round(buttonBox.x + buttonBox.width / 2 - (headerBox.x + headerBox.width - 46))).toBe(0);

    const iconBox = await page
      .locator("sb-screen-workout sb-ride-topbar .sb-screen-workout__fullscreen-icon")
      .boundingBox();
    if (iconBox === null) throw new Error("fullscreen icon has no box");
    expect(Math.round(iconBox.width)).toBe(24);
    expect(Math.round(iconBox.height)).toBe(24);
    expect(Math.abs(iconBox.x - (buttonBox.x + 10))).toBeLessThanOrEqual(0.5);

    const roleBox = await page.locator("sb-screen-workout .sb-screen-workout__role").boundingBox();
    if (roleBox !== null) {
      expect(Math.abs(roleBox.x + roleBox.width - (width - 80))).toBeLessThanOrEqual(0.5);
    }

    // On the header surface at rest (transparent or the header's own computed
    // fill), and visibly different while pressed — computed values, no literal.
    const restBg = await fullscreen.evaluate((element) => getComputedStyle(element).backgroundColor);
    const headerBg = await header.evaluate((element) => getComputedStyle(element).backgroundColor);
    expect(restBg === "rgba(0, 0, 0, 0)" || restBg === headerBg).toBe(true);

    const path = page.locator(
      "sb-screen-workout sb-ride-topbar .sb-screen-workout__fullscreen-icon path"
    );
    const enterPath = await path.getAttribute("d");
    const boxesAtRest = await captureBoxes(page, RIDE_BOXES);
    await fullscreen.click();
    await expect(fullscreen).toHaveAttribute("aria-pressed", "true");
    const pressedBg = await fullscreen.evaluate((element) => getComputedStyle(element).backgroundColor);
    expect(pressedBg).not.toBe(restBg);
    expect(await path.getAttribute("d")).not.toBe(enterPath);

    // No box shifts between the toggle states (NFR-27, NFR-50).
    const boxesPressed = await captureBoxes(page, RIDE_BOXES);
    const movements = diffBoxes(boxesAtRest, boxesPressed);
    expect(movements, formatMovements(`fullscreen toggle at ${width}`, movements)).toEqual([]);

    await fullscreen.click();
    await expect(fullscreen).toHaveAttribute("aria-pressed", "false");
    expect(await path.getAttribute("d")).toBe(enterPath);
  }
});

test("the notice stays in the reserved rail on the laptop — no dialog (NTC-02)", async ({ page }) => {
  await openRide(page, 1440, "notice");

  // The rail carries the notice row and the two fixed slots; no dialog exists.
  await expect(page.locator("sb-notice-dialog")).toHaveCount(0);
  await expect(page.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(page.locator(".sb-screen-workout__rail-notice")).toBeVisible();
  await expect(page.locator(".sb-screen-workout__rail-notice .sb-notice__label")).toHaveText(
    "ERG target not taken"
  );
  await expect(page.locator(".sb-screen-workout__rail-pause")).toBeVisible();
  await expect(page.locator(".sb-screen-workout__rail-pause")).toHaveText("Pause");
  await expect(page.locator(".sb-screen-workout__rail-sim")).toBeVisible();
  await expect(page.locator(".sb-screen-workout__rail-sim")).toHaveText("Sim");
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-rail", "actionable");
  const railHeight = await page
    .locator(".sb-ride-graph__band")
    .evaluate((element) => Math.round(element.getBoundingClientRect().height));
  expect(railHeight).toBe(56);

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("L03 ride with a notice at 1440", violations)).toEqual([]);
});

test("the metrics column and the chart keep their boxes across the rail states (NFR-27)", async ({
  page
}) => {
  await openRide(page, 1440, "default");
  const empty = await captureBoxes(page, RIDE_BOXES);

  await openRide(page, 1440, "notice");
  const notice = await captureBoxes(page, RIDE_BOXES);
  const noticeMovements = diffBoxes(empty, notice);
  expect(noticeMovements, formatMovements("empty -> notice rail", noticeMovements)).toEqual([]);

  // The paused state is a fixed overlay over the same frozen screen (DSN-14).
  await page.setViewportSize({ width: 1440, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=workout&fixture=paused");
  await expect(page.locator(".sb-screen-workout__scrim")).toBeVisible();
  const paused = await captureBoxes(page, RIDE_BOXES);
  const pausedMovements = diffBoxes(empty, paused);
  expect(pausedMovements, formatMovements("empty -> paused card", pausedMovements)).toEqual([]);

  // The DSN-14 laptop card: 406 wide, centred on the 1440 frame.
  const card = await page.locator(".sb-screen-workout__dialog").boundingBox();
  if (card === null) throw new Error("the paused card has no box");
  expect(Math.round(card.width)).toBe(406);
  expect(Math.round(card.x + card.width / 2)).toBe(720);
  await expect(page.locator(".sb-lead-in-countdown__figure")).toHaveText("37:30");
  await expect(page.locator(".sb-screen-workout__dialog sb-button-secondary")).toHaveText(
    "End workout"
  );
});

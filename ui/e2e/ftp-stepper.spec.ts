// FTP stepper typography and value centring (operator report 2026-12-20):
// the four −5 / −1 / +1 / +5 cells carry the ERG/SIM segmented-control label
// typography and cell look (13/600, text.secondary at rest, bg.subtle fill,
// radius.md, no rim, accent while pressed, dimmed at a bound), and the watt
// figure sits in the middle between the two button pairs — measured bounding
// boxes in a real layout engine at 1440 and 1920 px (display mode on the wide
// pre-ride check and the editable Settings FTP dialog) plus the 390 / 320
// phone dialog wrap (field between the pairs at 390, clean wrap at 320).
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference string.

import { expect, test, type Locator, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const WIDE_WIDTHS = [1440, 1920] as const;
const VIEWPORT_HEIGHT = 900;

/** `rgb(r, g, b)` for the hex value of a token read at runtime. */
function hexToRgb(hex: string): string {
  const value = hex.trim().replace("#", "");
  const full = value.length === 3 ? [...value].map((char) => char + char).join("") : value;
  const number = Number.parseInt(full, 16);
  return `rgb(${(number >> 16) & 255}, ${(number >> 8) & 255}, ${number & 255})`;
}

async function tokenRgb(page: Page, name: string): Promise<string> {
  const value = await page.evaluate(
    (token) => getComputedStyle(document.documentElement).getPropertyValue(token),
    name
  );
  return hexToRgb(value);
}

async function box(locator: Locator): Promise<{ x: number; y: number; width: number; height: number }> {
  const measured = await locator.boundingBox();
  if (measured === null) throw new Error("stepper element has no box");
  return measured;
}

interface CellStyle {
  fontFamily: string;
  fontSize: string;
  fontWeight: string;
  color: string;
  backgroundColor: string;
  borderRadius: string;
  borderWidth: string;
}

function cellStyle(locator: Locator): Promise<CellStyle> {
  return locator.evaluate((element) => {
    const style = getComputedStyle(element);
    return {
      fontFamily: style.fontFamily,
      fontSize: style.fontSize,
      fontWeight: style.fontWeight,
      color: style.color,
      backgroundColor: style.backgroundColor,
      borderRadius: style.borderRadius,
      borderWidth: style.borderTopWidth
    };
  });
}

interface StepperGeometry {
  minusOne: { x: number; y: number; width: number; height: number };
  plusOne: { x: number; y: number; width: number; height: number };
  slot: { x: number; y: number; width: number; height: number };
  gapLeft: number;
  gapRight: number;
  midBetweenButtons: number;
  slotCentre: number;
}

async function stepperGeometry(stepper: Locator): Promise<StepperGeometry> {
  const minusOne = await box(stepper.locator('[data-ftp-delta="-1"]'));
  const plusOne = await box(stepper.locator('[data-ftp-delta="1"]'));
  const slot = await box(stepper.locator(".sb-ftp-stepper__value-slot"));
  return {
    minusOne,
    plusOne,
    slot,
    gapLeft: slot.x - (minusOne.x + minusOne.width),
    gapRight: plusOne.x - (slot.x + slot.width),
    midBetweenButtons: (minusOne.x + minusOne.width + plusOne.x) / 2,
    slotCentre: slot.x + slot.width / 2
  };
}

/** The display value (number + unit) centred on the midpoint of the pairs. */
async function displayValueCentre(stepper: Locator): Promise<number> {
  const value = await box(stepper.locator(".sb-ftp-stepper__value"));
  const unit = await box(stepper.locator(".sb-ftp-stepper__unit"));
  return (value.x + unit.x + unit.width) / 2;
}

function expectCentred(geometry: StepperGeometry): void {
  expect(Math.abs(geometry.gapLeft - geometry.gapRight)).toBeLessThanOrEqual(1);
  expect(Math.abs(geometry.slotCentre - geometry.midBetweenButtons)).toBeLessThanOrEqual(1);
  expect(Math.abs(geometry.slot.y - geometry.minusOne.y)).toBeLessThanOrEqual(1);
  expect(Math.abs(geometry.plusOne.y - geometry.minusOne.y)).toBeLessThanOrEqual(1);
}

async function openPreRide(page: Page, width: number): Promise<Locator> {
  await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
  await page.goto("/?route=preRide&fixture=default");
  const stepper = page.locator("sb-screen-pre-ride-check sb-ftp-stepper");
  await expect(stepper).toBeVisible();
  return stepper;
}

async function openFtpDialog(page: Page, width: number, height = VIEWPORT_HEIGHT): Promise<Locator> {
  await page.setViewportSize({ width, height });
  await page.goto("/?route=settings&fixture=default");
  await page.locator(".sb-screen-settings__ftp sb-button-secondary").click();
  const form = page.locator("sb-dialog-shell.sb-screen-settings__ftp-shell sb-dialog-form");
  await expect(form).toBeVisible();
  const stepper = form.locator("sb-ftp-stepper");
  await expect(stepper).toBeVisible();
  return stepper;
}

for (const width of WIDE_WIDTHS) {
  test(`the wide pre-ride FTP stepper centres the value between the pairs in the ERG/SIM cell style at ${width} px`, async ({
    page
  }) => {
    const stepper = await openPreRide(page, width);

    const geometry = await stepperGeometry(stepper);
    expectCentred(geometry);
    const valueCentre = await displayValueCentre(stepper);
    expect(Math.abs(valueCentre - geometry.midBetweenButtons)).toBeLessThanOrEqual(1);

    // The four cells are 44 x 44 (NFR-63 floor) in the ERG/SIM label
    // typography: the idle SIM option of the mode switch beside them is the
    // reference — same family, size, weight and resting colour.
    const cells = stepper.locator(".sb-ftp-stepper__step");
    await expect(cells).toHaveCount(4);
    for (const index of [0, 1, 2, 3]) {
      const cell = await box(cells.nth(index));
      expect(Math.round(cell.width)).toBe(44);
      expect(Math.round(cell.height)).toBe(44);
    }
    // Segmented-control cell look: filled bg.subtle, radius.md, no rim. The
    // cells transition their colour in, so poll the resting values before
    // comparing with the idle option (which transitions too).
    await expect
      .poll(async () => (await cellStyle(cells.first())).backgroundColor)
      .toBe(await tokenRgb(page, "--color-bg-subtle"));
    await expect
      .poll(async () => (await cellStyle(cells.first())).color)
      .toBe(await tokenRgb(page, "--color-text-secondary"));
    const restingCell = await cellStyle(cells.first());
    const idleOption = await cellStyle(page.locator(".sb-segmented-control__option-sim"));
    expect(restingCell.fontFamily).toBe(idleOption.fontFamily);
    expect(restingCell.fontSize).toBe(idleOption.fontSize);
    expect(restingCell.fontWeight).toBe(idleOption.fontWeight);
    expect(restingCell.color).toBe(idleOption.color);
    expect(restingCell.fontSize).toBe("13px");
    expect(restingCell.fontWeight).toBe("600");
    expect(restingCell.borderRadius).toBe("8px");
    expect(restingCell.borderWidth).toBe("0px");

    // Pressed: the segmented control's active look while the cell is held.
    const target = await box(stepper.locator('[data-ftp-delta="1"]'));
    await page.mouse.move(target.x + target.width / 2, target.y + target.height / 2);
    await page.mouse.down();
    await expect
      .poll(async () => (await cellStyle(stepper.locator('[data-ftp-delta="1"]'))).backgroundColor)
      .toBe(await tokenRgb(page, "--color-accent-brand"));
    const pressed = await cellStyle(stepper.locator('[data-ftp-delta="1"]'));
    expect(pressed.color).toBe(await tokenRgb(page, "--color-accent-on-brand"));
    await page.mouse.up();
    // The press saves through save_settings (fixture answer: 230 W).
    await expect(stepper.locator(".sb-ftp-stepper__value")).toHaveText("230");

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`preRide FTP stepper at ${width}`, violations)).toEqual([]);
  });

  test(`the Settings FTP dialog renders the same stepper with the field between the pairs at ${width} px`, async ({
    page
  }) => {
    const stepper = await openFtpDialog(page, width);

    const geometry = await stepperGeometry(stepper);
    expectCentred(geometry);

    const cell = await cellStyle(stepper.locator(".sb-ftp-stepper__step").first());
    expect(cell.fontSize).toBe("13px");
    expect(cell.fontWeight).toBe("600");
    // The cells transition their colour in, so poll the resting values.
    await expect
      .poll(async () => (await cellStyle(stepper.locator(".sb-ftp-stepper__step").first())).color)
      .toBe(await tokenRgb(page, "--color-text-secondary"));
    await expect
      .poll(
        async () =>
          (await cellStyle(stepper.locator(".sb-ftp-stepper__step").first())).backgroundColor
      )
      .toBe(await tokenRgb(page, "--color-bg-subtle"));
    expect(cell.borderRadius).toBe("8px");
    expect(cell.borderWidth).toBe("0px");

    // At the lower bound the cells disable and dim to text.disabled while the
    // cell fill stays — the bound state stays visible.
    const input = stepper.locator(".sb-ftp-stepper__input");
    await input.fill("150");
    await expect(stepper.locator('[data-ftp-delta="-5"]')).toBeDisabled();
    // The cells transition colour (motion-fast), so poll until the bound dim
    // has landed.
    await expect
      .poll(async () => (await cellStyle(stepper.locator('[data-ftp-delta="-5"]'))).color)
      .toBe(await tokenRgb(page, "--color-text-disabled"));
    const disabled = await cellStyle(stepper.locator('[data-ftp-delta="-5"]'));
    expect(disabled.backgroundColor).toBe(await tokenRgb(page, "--color-bg-subtle"));
    // The + side stays enabled and keeps the resting colour.
    expect(await stepper.locator('[data-ftp-delta="5"]').isEnabled()).toBe(true);
    expect((await cellStyle(stepper.locator('[data-ftp-delta="5"]'))).color).toBe(
      await tokenRgb(page, "--color-text-secondary")
    );

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`Settings FTP dialog at ${width}`, violations)).toEqual([]);
  });
}

test("the Settings FTP dialog keeps the field on one row at 390 px and wraps cleanly at 320 px", async ({
  page
}) => {
  // 390: one row — the field sits between the two 44 px pairs, equal gaps.
  const stepper390 = await openFtpDialog(page, 390, 844);
  const geometry390 = await stepperGeometry(stepper390);
  expectCentred(geometry390);
  expect(Math.abs(geometry390.gapLeft - geometry390.gapRight)).toBeLessThanOrEqual(1);
  const input390 = await box(stepper390.locator(".sb-ftp-stepper__input"));
  expect(input390.width).toBeGreaterThan(40);
  expect(await collectLayoutViolations(page)).toEqual([]);

  // 320: the editable row wraps — the field stays visible on the first line,
  // the plus pair takes the second line, no horizontal overflow.
  const stepper320 = await openFtpDialog(page, 320, 844);
  const minusOne = await box(stepper320.locator('[data-ftp-delta="-1"]'));
  const plusOne = await box(stepper320.locator('[data-ftp-delta="1"]'));
  expect(plusOne.y).toBeGreaterThanOrEqual(minusOne.y + minusOne.height);
  const input320 = await box(stepper320.locator(".sb-ftp-stepper__input"));
  expect(input320.width).toBeGreaterThan(40);
  expect(input320.x).toBeLessThanOrEqual(minusOne.x + minusOne.width + 8 + 1);
  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("Settings FTP dialog at 320", violations)).toEqual([]);
});

// Review review 280 (D1/D2) — five fast scale taps in the built bundle: the burst
// is queued and sent in order, the fixture transport remembers the scale and
// the stepper ends at 95 % with no console errors. The deterministic step-by-
// step assertion lives in the DOM test `ui/src/app-scale-burst.test.ts`; this
// spec confirms the same path through the built `ui/dist` in a real browser.
//
// Runs over `?route=workout&fixture=default` at the laptop width (the wide
// footer carries the scale stepper). The harness sits outside ui/src, so the
// token lint does not scan it — it still carries no colour literal.

import { expect, test, type Page } from "@playwright/test";

async function openRide(page: Page, width = 1440): Promise<void> {
  await page.setViewportSize({ width, height: 900 });
  await page.goto("/?route=workout&fixture=default");
  await expect(page.locator("sb-screen-workout")).toBeVisible();
}

test("five fast − taps end the stepper at 95 % with no console errors", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  page.on("pageerror", (error) => errors.push(String(error)));

  await openRide(page);
  const minus = page
    .locator("sb-screen-workout sb-scale-stepper:visible .sb-scale-stepper__button-minus")
    .first();
  const value = page
    .locator("sb-screen-workout sb-scale-stepper:visible .sb-scale-stepper__value")
    .first();
  await expect(minus).toBeVisible();
  await expect(value).toHaveText("100");

  // Five clicks in one task — the burst the operator taps on the laptop.
  await minus.evaluate((button: HTMLButtonElement) => {
    for (let i = 0; i < 5; i += 1) button.click();
  });
  await expect(value).toHaveText("95");

  // A poll tick later the answer and the screen still agree.
  await page.waitForTimeout(300);
  await expect(value).toHaveText("95");
  expect(errors).toEqual([]);
});

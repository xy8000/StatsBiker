// Issue #547 (operator finding 2026-12-29, v0.1.25 item 2): the ride graph
// power trace and the wide table header band are one blue. The token change
// and its pin live in ui/tests/power-blue-contract.test.ts; this spec proves
// it in the real layout engine on the BUILT page over both themes:
//
//   - the wide Summary zone table header band (`.sb-table-band`, accent token)
//   - the live ride playhead's power marker (`.sb-ride-graph__marker`, series
//     power token) — the trace stroke on the canvas is the same resolved value
//     through `plotTheme().power` (uplot.ts, pinned by the contract test)
//
// Both read the same resolved blue in dark and light: the measured computed
// background of the marker equals the computed background of the band equals
// the resolved `--series-power` token. No colour literal is written here — the
// values come from the page's own tokens.
//
// Runs over `?route=summary&fixture=default` and `?route=workout&fixture=default`
// at 1440 x 900 (the wide composition).

import { expect, test, type Page } from "@playwright/test";

const WIDE = { width: 1440, height: 900 };
const ZONE_BAND = ".sb-screen-summary__wide-zone-table thead.sb-table-band";
const POWER_MARKER = '.sb-ride-graph__marker[data-marker="power"]';

interface ColourSample {
  background: string;
  power: string;
  brand: string;
}

/** The element's computed background and the two resolved blue tokens of the page. */
async function sampleColours(page: Page, selector: string): Promise<ColourSample> {
  return page.evaluate((sel: string) => {
    const element = document.querySelector(sel);
    if (element === null) throw new Error(`missing ${sel}`);
    const rootStyle = getComputedStyle(document.documentElement);
    return {
      background: getComputedStyle(element).backgroundColor,
      power: rootStyle.getPropertyValue("--series-power").trim(),
      brand: rootStyle.getPropertyValue("--color-accent-brand").trim()
    };
  }, selector);
}

/** `#5B8CFF` -> the `rgb(r, g, b)` string getComputedStyle reports for it. */
function rgbOf(hex: string): string {
  const body = hex.replace("#", "");
  const channels = [0, 2, 4].map((index) => Number.parseInt(body.slice(index, index + 2), 16));
  return `rgb(${channels.join(", ")})`;
}

async function setTheme(page: Page, theme: "dark" | "light"): Promise<void> {
  await page.evaluate((value: string) => document.documentElement.setAttribute("data-theme", value), theme);
  await expect(page.locator("html")).toHaveAttribute("data-theme", theme);
}

test("the wide table header band and the ride-graph power trace draw one blue in both themes (#547)", async ({
  page
}) => {
  await page.setViewportSize(WIDE);

  for (const theme of ["dark", "light"] as const) {
    await page.goto("/?route=summary&fixture=default");
    await expect(page.locator(ZONE_BAND)).toBeVisible();
    await setTheme(page, theme);
    const band = await sampleColours(page, ZONE_BAND);
    expect(band.power, `${theme} band vs --series-power`).toBe(band.brand);
    expect(band.background, `${theme} band background is the accent token`).toBe(rgbOf(band.brand));

    await page.goto("/?route=workout&fixture=default");
    await expect(page.locator(POWER_MARKER)).toBeVisible();
    await setTheme(page, theme);
    const marker = await sampleColours(page, POWER_MARKER);
    expect(marker.power, `${theme} marker page --series-power`).toBe(marker.brand);
    expect(marker.background, `${theme} marker fill vs --series-power`).toBe(rgbOf(marker.power));
    expect(marker.background, `${theme} trace blue vs table band blue`).toBe(band.background);
  }
});

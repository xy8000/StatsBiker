// Issue 794 — laptop fullscreen: ending a ride exits fullscreen and F11
// toggles it. Runs over the BUILT ui/dist through `?route=workout&fixture=default`
// (the fixture transport acks `set_fullscreen` statelessly):
//   - F11 enters and leaves fullscreen on the ride and the header toggle
//     mirrors the shell's state;
//   - the header toggle itself sends `set_fullscreen` through the shell;
//   - ending the ride through the guarded leave opens the summary with the
//     shell back in windowed state;
//   - F11 still flips `data-fullscreen` on the summary (no ride toggle there).
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test } from "@playwright/test";

const WIDE = { width: 1440, height: 900 };

test.use({ viewport: WIDE });

test("F11 toggles the window fullscreen app-wide and ending the ride exits it (issue 794)", async ({
  page
}) => {
  await page.goto("/?route=workout&fixture=default");
  await expect(page.locator("sb-screen-workout")).toBeVisible();
  const shell = page.locator("sb-app-shell");
  const toggle = page.locator("sb-screen-workout .sb-screen-workout__fullscreen");
  await expect(toggle).toBeVisible();
  await expect(toggle).toHaveAttribute("aria-pressed", "false");

  // F11 enters fullscreen: the shell owns the state, the header toggle mirrors it.
  await page.keyboard.press("F11");
  await expect(shell).toHaveAttribute("data-fullscreen", "true");
  await expect(toggle).toHaveAttribute("aria-pressed", "true");
  await expect(toggle).toHaveAttribute("aria-label", "Exit fullscreen");

  await page.keyboard.press("F11");
  await expect(shell).toHaveAttribute("data-fullscreen", "false");
  await expect(toggle).toHaveAttribute("aria-pressed", "false");

  // The header toggle drives the same shell state.
  await toggle.click();
  await expect(shell).toHaveAttribute("data-fullscreen", "true");

  // Ending the ride leaves the OS window windowed on the summary.
  await page.locator("sb-screen-workout .sb-ride-topbar__exit").click();
  await page.locator("sb-dialog-danger sb-button-primary").click();
  await expect(page.locator("sb-screen-summary")).toBeVisible();
  await expect(page.locator("sb-screen-workout")).toHaveCount(0);
  await expect(shell).toHaveAttribute("data-fullscreen", "false");
  await expect(page.locator("sb-screen-summary .sb-screen-workout__fullscreen")).toHaveCount(0);

  // F11 still works on the summary, which carries no ride toggle.
  await page.keyboard.press("F11");
  await expect(shell).toHaveAttribute("data-fullscreen", "true");
  await page.keyboard.press("F11");
  await expect(shell).toHaveAttribute("data-fullscreen", "false");
});

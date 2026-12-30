// SYNC-16 / CLU-23 — the cluster link state of the Intervals.icu row in the
// browser harness over the BUILT ui/dist (`?route=sync&fixture=sync-cluster`,
// a paired device owns the link: `Connected through cluster · Pixel 8`):
//   - compact 390: the read-only link line, the inline hint under the key
//     entry, the key entry disabled, `Connect on this device` underneath and
//     the sync configuration (Ride upload switch, ATHLETE VALUES, Field
//     mapping) still editable;
//   - compact 390: `Connect on this device` opens the takeover key entry, the
//     dialog states that it drops the connection on Pixel 8, and saving the
//     key takes the link over — the row shows connected on this device
//     (`••••`, `Replace key`, Disconnect live) and the cluster line is gone;
//   - the NFR-63 layout gate reports no violations on the way.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const PHONE = { width: 390, height: 844 } as const;

async function assertNoViolations(page: Page, label: string): Promise<void> {
  const violations = await collectLayoutViolations(page);
  if (violations.length > 0) throw new Error(formatViolations(label, violations));
}

test("compact 390: a peer-owned Intervals.icu link reads read-only, configuration stays editable", async ({
  page
}) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=sync-cluster");
  const screen = page.locator("sb-screen-sync");
  await expect(screen).toBeVisible();

  const intervals = page.locator('section.sb-screen-sync__provider[data-destination="intervals"]');
  const link = intervals.locator(".sb-screen-sync__link");
  await expect(link).toBeVisible();
  await expect(link).toHaveText("Connected through cluster · Pixel 8");

  const hint = intervals.locator(".sb-screen-sync__link-hint");
  await expect(hint).toBeVisible();
  await expect(hint).toContainText("Pixel 8");
  await expect(hint).toContainText("Key entry and disconnect are disabled here");

  // No key on this device: the key entry is disabled, no Disconnect is drawn.
  await expect(intervals.locator(".sb-screen-sync__credential-value")).toHaveText("No key saved");
  await expect(intervals.locator(".sb-screen-sync__credential-action")).toBeDisabled();
  await expect(intervals.locator(".sb-screen-sync__disconnect")).toBeHidden();

  // The takeover action sits under the hint, on the NFR-63 target floor.
  const takeOver = intervals.locator(".sb-screen-sync__connect-here");
  await expect(takeOver).toBeVisible();
  await expect(takeOver).toHaveText("Connect on this device");
  const box = await takeOver.boundingBox();
  if (box === null) throw new Error("takeover action has no box");
  expect(Math.round(box.width)).toBeGreaterThanOrEqual(44);
  expect(Math.round(box.height)).toBeGreaterThanOrEqual(44);

  // The replicated sync configuration stays editable on this device too.
  const toggle = intervals.locator("sb-toggle-row sb-switch .sb-switch__control");
  await expect(toggle).toHaveAttribute("role", "switch");
  await expect(toggle).toHaveAttribute("aria-checked", "true");
  await expect(intervals.locator("sb-segmented-control-three")).toBeVisible();
  await expect(screen.locator(".sb-screen-sync__field-mapping")).toBeVisible();

  await assertNoViolations(page, "sync cluster link 390");
});

test("compact 390: Connect on this device takes the Intervals.icu link over", async ({ page }) => {
  await page.setViewportSize(PHONE);
  await page.goto("/?route=sync&fixture=sync-cluster");
  const screen = page.locator("sb-screen-sync");
  const intervals = page.locator('section.sb-screen-sync__provider[data-destination="intervals"]');

  await intervals.locator(".sb-screen-sync__connect-here").click();
  const dialog = screen.locator("sb-credential-dialog");
  await expect(dialog.locator("sb-dialog-shell")).toBeVisible();
  await expect(dialog.locator(".sb-dialog-form__title")).toHaveText("Connect on this device");
  await expect(dialog.locator(".sb-credential-dialog__purpose")).toHaveText(
    "Enter the Intervals.icu API key to take the link over. This drops the connection on Pixel 8."
  );
  await expect(dialog.locator(".sb-credential-dialog__empty")).toBeHidden();

  const field = dialog.locator(".sb-credential-dialog__field");
  await expect(field).toBeVisible();
  await expect(field).toHaveAttribute("type", "password");
  await field.fill("intervals-key-5d8e");
  await dialog.locator("sb-button-primary").click();

  // Connected on this device: the dialog closes, the cluster line and the
  // takeover action are gone, the key entry and Disconnect are live, and no
  // character of the key is printed.
  await expect(screen.locator("sb-credential-dialog")).toHaveCount(0);
  await expect(intervals.locator(".sb-screen-sync__link")).toBeHidden();
  await expect(intervals.locator(".sb-screen-sync__connect-here")).toBeHidden();
  await expect(intervals.locator(".sb-screen-sync__credential-value")).toHaveText("••••");
  await expect(intervals.locator(".sb-screen-sync__credential-action")).toHaveText(
    "Replace key"
  );
  await expect(intervals.locator(".sb-screen-sync__credential-action")).toBeEnabled();
  await expect(intervals.locator(".sb-screen-sync__disconnect")).toBeVisible();
  await expect(intervals.locator(".sb-screen-sync__disconnect")).toBeEnabled();
  expect(await screen.innerHTML()).not.toContain("intervals-key-5d8e");

  await assertNoViolations(page, "sync cluster taken over 390");
});

// Cluster-Sync-MVP UI (CLU-01, CLU-02, CLU-22, PLT-07/08/13, NFR-57/63;
// DSN-10, DSN-13): the cluster screen in the browser harness over the BUILT
// ui/dist.
//
//   - the six-width NFR-63 gate on every cluster fixture set: `cluster`,
//     `cluster-empty`, `cluster-pairing`, `cluster-connected`,
//     `cluster-refused`, `cluster-permission` (no horizontal overflow, no
//     clipped text, every control >= 44 px);
//   - issue 493: the permission-caused error offers the jump to the Setup
//     permission rows beside Retry, lands on them and Back returns;
//   - wide: `Cluster` header, the `settings` rail item lit, the 1156 content
//     column with 56 px `ClusterRowWide` rows, `Pair a device` as the shell
//     footer primary, the code dialog with `418 907`, Cancel closes;
//   - compact: `Cluster` / `on WLAN via mDNS · no server, no internet` header,
//     64 px `ClusterRowPhone` rows, the `Pair a device` primary in the body,
//     the `Enter the code` dialog with six cells and the routed Pair;
//   - the route is reachable from the Settings `Cluster` card and walks back;
//   - the REFUSED section renders only for the refused set.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { assertLayout, assertRouteAtSixWidths } from "./layout";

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

const FIXTURES = [
  "cluster",
  "cluster-empty",
  "cluster-pairing",
  "cluster-connected",
  "cluster-refused",
  "cluster-permission"
] as const;

for (const fixture of FIXTURES) {
  test(`the cluster route passes the six-width layout gate on the ${fixture} set`, async ({
    page
  }) => {
    const errors = watchErrors(page);
    await assertRouteAtSixWidths(page, "cluster", { fixture });
    expect(errors).toEqual([]);
  });
}

test("the wide cluster screen shows the sections, the 56 px rows and the footer Pair a device", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=cluster&fixture=cluster");
  const screen = page.locator("sb-laptop-shell sb-screen-cluster");
  await expect(screen).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Cluster");
  await expect(
    page.locator("sb-laptop-shell .sb-nav-rail__button[data-item='settings']")
  ).toHaveAttribute("aria-current", "page");

  await expect(screen.locator(".sb-section-label__label")).toHaveText([
    "This device",
    "Nearby",
    "Paired devices",
    "Refused",
    "What trust means"
  ]);
  await expect(screen.locator("sb-cluster-block")).toBeVisible();
  await expect(screen.locator("sb-cluster-row-wide")).toHaveCount(4);
  await expect(screen.locator("sb-cluster-row-phone")).toHaveCount(0);
  const row = screen.locator(".sb-screen-cluster__row").first();
  expect(Math.round((await row.boundingBox())?.height ?? 0)).toBeGreaterThanOrEqual(56);
  await expect(screen.locator(".sb-screen-cluster__trust-line")).toHaveCount(6);
  await expect(screen).not.toContainText("QR");
  await assertLayout(page, "cluster wide at 1440 px");

  const footer = page.locator("sb-laptop-shell .sb-laptop-shell__footer");
  const pair = footer.locator(":scope > sb-button-primary");
  await expect(pair).toHaveText("Pair a device");
  await pair.click();
  const shell = screen.locator("sb-dialog-shell");
  await expect(shell).toBeVisible();
  await expect(shell.locator(".sb-dialog-form__title")).toHaveText("Pair a device");
  await expect(shell.locator(".sb-screen-cluster__pairing-code")).toHaveText("418 907");
  await expect(shell).toContainText("rolls every 30 s · valid 120 s");
  await assertLayout(page, "cluster pairing dialog at 1440 px");
  await shell.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("the compact cluster screen pairs with the six-cell code dialog", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=cluster&fixture=cluster");
  const screen = page.locator("sb-screen-cluster");
  await expect(screen).toBeVisible();
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Cluster");
  await expect(screen.locator("sb-screen-header-phone")).toContainText(
    "on WLAN via mDNS · no server, no internet"
  );
  await expect(screen.locator("sb-cluster-row-phone")).toHaveCount(4);
  await expect(screen.locator("sb-cluster-row-wide")).toHaveCount(0);

  const pairButton = screen.locator(".sb-screen-cluster__pair");
  await expect(pairButton).toBeVisible();
  await expect(pairButton).toHaveText("Pair a device");

  await screen.locator('.sb-screen-cluster__row[data-kind="nearby"] sb-button-secondary').click();
  const shell = screen.locator("sb-dialog-shell");
  await expect(shell.locator(".sb-dialog-form__title")).toHaveText("Enter the code");
  await expect(shell.locator(".sb-dialog-form__body")).toHaveText("shown on Tab S6 · phone");
  const cells = shell.locator(".sb-screen-cluster__code-cell");
  await expect(cells).toHaveCount(6);
  await expect(shell.locator("sb-button-primary")).toBeDisabled();
  await assertLayout(page, "cluster enter-code dialog at 390 px");

  await cells.nth(0).click();
  for (const [index, digit] of ["4", "1", "8", "9", "0", "7"].entries()) {
    await cells.nth(index).fill(digit);
  }
  await expect(shell.locator("sb-button-primary")).toBeEnabled();
  await assertLayout(page, "cluster enter-code dialog with code at 390 px");
  await shell.locator("sb-button-primary").click();
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);
  // The stateful fixture moved Tab S6 into PAIRED DEVICES.
  await expect(screen.locator('.sb-screen-cluster__row[data-kind="paired"]')).toHaveCount(2);
  expect(errors).toEqual([]);
});

test("the refused set shows the REFUSED block and the empty set does not", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=cluster&fixture=cluster-refused");
  const screen = page.locator("sb-laptop-shell sb-screen-cluster");
  await expect(screen.locator(".sb-section-label__label")).toHaveText([
    "This device",
    "Nearby",
    "Paired devices",
    "Refused",
    "What trust means"
  ]);
  await expect(screen.locator('.sb-screen-cluster__row[data-kind="refused"]')).toHaveCount(2);
  await expect(screen).toContainText("data version");

  await page.goto("/?route=cluster&fixture=cluster-empty");
  const empty = page.locator("sb-laptop-shell sb-screen-cluster");
  await expect(empty.locator(".sb-section-label__label")).toHaveText([
    "This device",
    "Nearby",
    "Paired devices",
    "What trust means"
  ]);
  await expect(empty.locator(".sb-screen-cluster__empty")).toHaveText(
    "No other StatsBiker device on this WLAN yet."
  );
  expect(errors).toEqual([]);
});

test("Settings reaches the cluster route and walks back", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=settings&fixture=cluster");
  const card = page.locator("sb-laptop-shell .sb-screen-settings__cluster");
  await expect(card).toBeVisible();
  await expect(card).toContainText("Cluster");
  await expect(card).toContainText("1 paired · 1 connected");
  const action = card.locator('[action="openCluster"]');
  await expect(action).toBeVisible();
  await action.click();
  await expect(page.locator("sb-laptop-shell sb-screen-cluster")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Cluster");

  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
  await expect(page.locator("sb-laptop-shell sb-screen-settings")).toBeVisible();
  await expect(card).toBeVisible();
  expect(errors).toEqual([]);
});

test("the permission error offers the jump to the Setup permission rows and lands on them (issue 493)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=cluster&fixture=cluster-permission");
  const screen = page.locator("sb-screen-cluster");
  await expect(screen).toHaveAttribute("data-phase", "error");
  const emptyState = screen.locator("sb-empty-state");
  await expect(emptyState).toHaveAttribute("title", "Could not read the cluster state");
  await expect(emptyState).toHaveAttribute("action-label", "Retry");
  const jump = screen.locator(".sb-screen-cluster__permissions");
  await expect(jump).toBeVisible();
  await expect(jump).toContainText("Permissions");
  await assertLayout(page, "cluster permission error at 390 px");

  await jump.click();
  await expect(page.locator("sb-app-shell")).toHaveAttribute("route", "setup");
  const setup = page.locator("sb-screen-setup");
  await expect(setup.locator(".sb-screen-setup__permission")).toHaveCount(3);
  await assertLayout(page, "setup permission rows at 390 px");

  // Back follows the setup screen's own origin (cluster) and the fresh mount
  // re-reads cluster_state.
  await setup
    .locator("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary")
    .click();
  await expect(page.locator("sb-app-shell")).toHaveAttribute("route", "cluster");
  await expect(page.locator("sb-screen-cluster")).toHaveAttribute("data-phase", "error");
  expect(errors).toEqual([]);
});

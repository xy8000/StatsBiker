// Cluster-Sync-MVP UI (CLU-01, CLU-02, CLU-22, PLT-07/08/13, NFR-57/63;
// DSN-10, DSN-13): the cluster screen in the browser harness over the BUILT
// ui/dist.
//
//   - the six-width NFR-63 gate on every cluster fixture set: `cluster`,
//     `cluster-empty`, `cluster-pairing`, `cluster-connected`,
//     `cluster-refused`, `cluster-scanning`, `cluster-permission` (no horizontal
//     overflow, no clipped text, every control >= 44 px);
//   - issue 499: the `NEARBY` scanning line carries the shared `.sb-spinner`
//     ring and the word `Scanning`, and swaps to the empty note in the same
//     slot (no layout shift at 390 and 1440);
//   - issue 493: the permission-caused error offers the jump to the Setup
//     permission rows beside Retry, lands on them and Back returns;
//   - wide: `Cluster` header, the `settings` rail item lit, the 1156 content
//     column with 56 px `ClusterRowWide` rows, `Pair a device` as the shell
//     footer primary, the code dialog with `418 907`, Cancel closes;
//   - compact: `Cluster` / `on local network · no server, no internet` header,
//     64 px `ClusterRowPhone` rows, the `Pair a device` primary in the body,
//     the `Enter the code` dialog with six cells and the routed Pair;
//   - the route is reachable from the Settings `Cluster` card and walks back;
//   - the REFUSED section renders only for the refused set.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// carries no colour literal and no custom-property reference.

import { expect, test, type Locator, type Page } from "@playwright/test";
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

// issue 512: the NEARBY status line (the scanning line and the empty note it
// replaces) is measured against its section rule and a rendered device row's
// own padding, so the gate carries no spacing number of its own.
async function nearbyLine(locator: Locator) {
  return locator.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const section = element.closest("section");
    const rule = section?.querySelector(".sb-screen-cluster__rule")?.getBoundingClientRect();
    const table = section?.querySelector(".sb-screen-cluster__devices-table")?.getBoundingClientRect();
    const style = getComputedStyle(element);
    const paddingTop = parseFloat(style.paddingTop);
    const row = document.querySelector("sb-cluster-row-phone, sb-cluster-row-wide");
    const rowStyle = row === null ? null : getComputedStyle(row);
    const dot = row?.querySelector(".sb-cluster-row-phone__dot, .sb-cluster-row-wide__dot") ?? null;
    return {
      top: box.top,
      height: box.height,
      left: box.left,
      // The line starts right under the Devices table (no margin between the
      // table and the status line); its first ink row is the rows' own
      // padding-block below that edge.
      contentInset: table === undefined ? 0 : box.top + paddingTop - table.bottom,
      ruleLeft: rule === undefined ? 0 : rule.left,
      paddingTop,
      paddingBottom: parseFloat(style.paddingBottom),
      rowPaddingTop: rowStyle === null ? 0 : parseFloat(rowStyle.paddingTop),
      rowPaddingBottom: rowStyle === null ? 0 : parseFloat(rowStyle.paddingBottom),
      rowDotLeft: dot === null ? 0 : dot.getBoundingClientRect().left
    };
  });
}

const FIXTURES = [
  "cluster",
  "cluster-empty",
  "cluster-pairing",
  "cluster-wrong-code",
  "cluster-connected",
  "cluster-replication",
  "cluster-refused",
  "cluster-scanning",
  "cluster-permission",
  // Cluster-Session CS-14: the session rows of the mirrored member, the drop
  // rule and the record-only inventory at the six widths.
  "cluster-mirror",
  "cluster-reconnecting",
  "cluster-record-only"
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

test("the wide cluster screen shows the Devices table with captions, the 56 px rows and the footer Pair a device", async ({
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

  // Issue 632: two sections only — Devices and Leases; one row per device.
  await expect(screen.locator(".sb-section-label__label")).toHaveText(["Devices", "Leases"]);
  await expect(screen.locator("sb-cluster-block")).toBeVisible();
  const rows = screen.locator(".sb-screen-cluster__devices-list .sb-screen-cluster__row");
  await expect(rows).toHaveCount(5);
  await expect(screen.locator("sb-cluster-row-wide")).toHaveCount(5);
  await expect(screen.locator("sb-cluster-row-phone")).toHaveCount(0);
  const row = rows.first();
  expect(Math.round((await row.boundingBox())?.height ?? 0)).toBeGreaterThanOrEqual(56);

  // Issue 634: table semantics and the caption row over the cells.
  const devices = screen.locator('[role="table"][aria-label="Devices"]');
  await expect(devices).toBeVisible();
  for (const name of ["Device", "Role", "Connection", "State", "Paired"]) {
    await expect(devices.getByRole("columnheader", { name })).toHaveCount(1);
  }
  await expect(screen.locator('.sb-screen-cluster__devices-list [role="row"]')).toHaveCount(5);

  // Issues 636–638: no trust block, no transport word, no wire word, no stray id.
  const text = await screen.innerText();
  for (const word of ["WHAT TRUST MEANS", "Wired", "Wi-Fi", "pending", "stale", "blocked", "current"]) {
    expect(text, word).not.toContain(word);
  }
  // Issue 633: no manual connection word and no Connect / Disconnect button; the
  // paired row's CONNECTION cell is the three-bar link indicator.
  expect(text).not.toContain("not reachable");
  expect(text).not.toMatch(/\b(Connect|Disconnect|connected)\b/);
  const pairedWide = screen.locator('.sb-screen-cluster__row[data-kind="paired"] sb-cluster-row-wide');
  await expect(
    pairedWide.locator(".sb-cluster-row-wide__connection .sb-link-bars")
  ).toHaveAttribute("aria-label", "link strength 3 of 3");
  await expect(pairedWide.locator("sb-button-secondary")).toHaveText(["Unpair"]);
  await expect(
    screen.locator('.sb-screen-cluster__row[data-kind="this"] .sb-cluster-row-wide__owns')
  ).toHaveText("—");
  await expect(
    screen.locator('.sb-screen-cluster__row[data-kind="nearby"] .sb-link-bars')
  ).toHaveCount(0);
  expect(text).not.toMatch(/\bid [0-9a-f]{4}\b/);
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
  // Issue 636: the one trust sentence stays in the pairing dialog.
  await expect(shell).toContainText("Pairing grants trust · unpair revokes it");
  await assertLayout(page, "cluster pairing dialog at 1440 px");
  await shell.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("the wide Devices caption row sits over its cells (issue 634)", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=cluster&fixture=cluster");
  const screen = page.locator("sb-laptop-shell sb-screen-cluster");
  await expect(screen.locator(".sb-screen-cluster__devices-list .sb-screen-cluster__row")).toHaveCount(5);

  const headers = await screen
    .locator('.sb-screen-cluster__devices-table [role="columnheader"]')
    .evaluateAll((cells) =>
      cells.map((cell) => {
        const rect = cell.getBoundingClientRect();
        return {
          text: (cell.textContent ?? "").trim().toLowerCase(),
          x: rect.x,
          width: rect.width
        };
      })
    );
  const cells = await screen
    .locator(".sb-screen-cluster__devices-list .sb-cluster-row-wide")
    .first()
    .evaluate((row) => {
      const box = (selector: string) => {
        const el = row.querySelector(selector);
        if (el === null) return { x: 0, width: 0 };
        const rect = el.getBoundingClientRect();
        return { x: rect.x, width: rect.width };
      };
      return {
        device: box(".sb-cluster-row-wide__name"),
        role: box(".sb-cluster-row-wide__role"),
        connection: box(".sb-cluster-row-wide__owns"),
        state: box(".sb-cluster-row-wide__controls"),
        paired: box(".sb-cluster-row-wide__fence")
      };
    });
  for (const column of ["device", "role", "connection", "state", "paired"] as const) {
    const header = headers.find((entry) => entry.text === column);
    expect(header, column).toBeDefined();
    expect(header?.x, `${column} x`).toBeCloseTo(cells[column].x, 0);
    expect(header?.width, `${column} width`).toBeCloseTo(cells[column].width, 0);
  }

  // The LEASES table is captioned in the same style and shares its tracks too.
  const leaseHeaders = await screen
    .locator('.sb-screen-cluster__leases-table [role="columnheader"]')
    .evaluateAll((cells) => cells.map((cell) => (cell.textContent ?? "").trim().toLowerCase()));
  expect(leaseHeaders).toEqual(["peripheral", "owner", "permit", "state"]);
  const leaseBoxes = await screen
    .locator(".sb-screen-cluster__lease-row")
    .first()
    .evaluate((row) => {
      const box = (selector: string) => {
        const el = row.querySelector(selector);
        if (el === null) return { x: 0, width: 0 };
        const rect = el.getBoundingClientRect();
        return { x: rect.x, width: rect.width };
      };
      return {
        peripheral: box(".sb-screen-cluster__lease-name"),
        owner: box(".sb-screen-cluster__lease-owner"),
        permit: box(".sb-screen-cluster__lease-permit")
      };
    });
  const leaseCaption = await screen
    .locator('.sb-screen-cluster__leases-table [role="columnheader"]')
    .evaluateAll((cells) =>
      cells.map((cell) => {
        const rect = cell.getBoundingClientRect();
        return { text: (cell.textContent ?? "").trim().toLowerCase(), x: rect.x, width: rect.width };
      })
    );
  for (const column of ["peripheral", "owner", "permit"] as const) {
    const header = leaseCaption.find((entry) => entry.text === column);
    expect(header?.x, `${column} x`).toBeCloseTo(leaseBoxes[column].x, 0);
    expect(header?.width, `${column} width`).toBeCloseTo(leaseBoxes[column].width, 0);
  }
  expect(errors).toEqual([]);
});

// Cluster-Session CS-14 (CLU-10/12/19, NFR-50, NFR-55): the session rows of
// the three session fixture sets — the mirrored member of a pair, the drop
// rule's `reconnecting cluster` with a `lost · re-claim` row, and the
// record-only inventory — on the phone and the laptop width (the one Devices
// table of issues 632–638 plus the LEASES table).
test("the session rows read the mirrored member, the drop rule and the record-only inventory (CS-14)", async ({
  page
}) => {
  // Six fixture loads on two widths.
  test.setTimeout(60_000);
  const errors = watchErrors(page);
  for (const width of [390, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    const screen = page.locator("sb-screen-cluster");
    const devices = screen.locator(".sb-screen-cluster__devices-list > li");

    // The Mirrored member (CLU-10, CLU-16): the pair chip, this device in the
    // Devices table with its `Mirrored` role, the Main's row and the
    // remembered device — then a permitted trainer row and a proxied read row.
    await page.goto("/?route=cluster&fixture=cluster-mirror");
    await expect(screen.locator(".sb-screen-cluster__quorum-chip")).toHaveText("Quorum 1 of 2 · pair");
    await expect(screen.locator(".sb-screen-cluster__quorum-state")).toHaveText("held");
    await expect(screen.locator(".sb-screen-cluster__quorum-reconnect")).toBeHidden();
    await expect(screen.locator(".sb-screen-cluster__band")).toBeVisible();
    await expect(devices).toHaveCount(3);
    await expect(devices.nth(0)).toContainText("Pixel 8 · phone");
    await expect(devices.nth(0)).toContainText("this device");
    await expect(devices.nth(1)).toContainText("LP-XPS 15 · laptop");
    await expect(devices.nth(2)).toContainText("Garmin HRM");
    await expect(devices.nth(2)).toContainText("remembered");
    if (width === 1440) {
      await expect(devices.nth(0).locator(".sb-cluster-row-wide__role")).toHaveText("Mirrored");
      await expect(devices.nth(1).locator(".sb-cluster-row-wide__role")).toHaveText("Main");
    }
    const mirror = screen.locator(".sb-screen-cluster__lease");
    await expect(mirror).toHaveCount(2);
    await expect(mirror.nth(0).locator(".sb-screen-cluster__lease-owner")).toHaveText("LP-XPS 15 · control");
    await expect(mirror.nth(0).locator(".sb-screen-cluster__lease-permit")).toContainText("permit · fence 7");
    await expect(mirror.nth(0).locator(".sb-screen-cluster__lease-permit")).toContainText("s left");
    await expect(mirror.nth(0).locator(".sb-screen-cluster__lease-state")).toHaveText("permit");
    await expect(mirror.nth(0).locator(".sb-link-bars")).toHaveAttribute("aria-label", "link score 3 of 3");
    await expect(mirror.nth(1).locator(".sb-screen-cluster__lease-owner")).toHaveText(
      "LP-XPS 15 · read · via LP-XPS 15"
    );
    await expect(mirror.nth(1).locator(".sb-screen-cluster__lease-permit")).toHaveText("no permit");
    await expect(mirror.nth(1).locator(".sb-link-bars")).toHaveAttribute("aria-label", "link score 2 of 3");
    await expect(screen).not.toContainText("Take over");
    await assertLayout(page, `cluster-mirror at ${width} px`);

    // The drop rule (CLU-08) with a lost trainer (CLU-18): the `reconnecting
    // cluster` word and `lost · re-claim` as words — no button, no Take over.
    await page.goto("/?route=cluster&fixture=cluster-reconnecting");
    await expect(screen.locator(".sb-screen-cluster__quorum-reconnect")).toHaveText(
      "reconnecting cluster"
    );
    await expect(devices).toHaveCount(2);
    const lost = screen.locator(".sb-screen-cluster__lease");
    await expect(lost).toHaveCount(1);
    await expect(lost.locator(".sb-screen-cluster__lease-owner")).toHaveText(
      "LP-XPS 15 · control · via LP-XPS 15"
    );
    await expect(lost.locator(".sb-screen-cluster__lease-permit")).toHaveText("no permit");
    await expect(lost.locator(".sb-screen-cluster__lease-state")).toHaveText("lost · re-claim");
    await expect(
      screen.locator("button, sb-button-primary, sb-button-secondary").filter({ hasText: "re-claim" })
    ).toHaveCount(0);
    await expect(screen).not.toContainText("Take over");
    await assertLayout(page, `cluster-reconnecting at ${width} px`);

    // Record only (CLU-15): the notice band, no lease row, the empty
    // inventory note — and no session empty state.
    await page.goto("/?route=cluster&fixture=cluster-record-only");
    await expect(screen.locator(".sb-screen-cluster__band")).toBeVisible();
    await expect(screen.locator(".sb-screen-cluster__notice-label")).toHaveText(
      "No trainer · record only"
    );
    if (width === 1440) {
      // The reserved notice band keeps its 56 px (CS-12, DSN-10).
      const band = await screen.locator(".sb-screen-cluster__band").boundingBox();
      if (band === null) throw new Error("the notice band has no box");
      expect(Math.round(band.height)).toBe(56);
    }
    await expect(screen.locator(".sb-screen-cluster__lease")).toHaveCount(0);
    await expect(screen.locator(".sb-screen-cluster__session-empty")).toContainText(
      "No peripheral in the inventory — a record-only ride until one connects."
    );
    await expect(devices).toHaveCount(2);
    await expect(devices.nth(0)).toContainText("this device");
    await expect(screen).not.toContainText("No session yet");
    await assertLayout(page, `cluster-record-only at ${width} px`);
  }
  expect(errors).toEqual([]);
});

test("the compact cluster header stacks the subtitle under the title inside the page gutter (issue 495)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=cluster&fixture=cluster");
  const header = page.locator("sb-screen-header-phone");
  await expect(header.locator("h1")).toHaveText("Cluster");
  await expect(header.locator(".sb-screen-header-phone__subtitle")).toHaveText(
    "on local network · no server, no internet"
  );

  const box = await header.evaluate((el) => {
    const title = el.querySelector(".sb-screen-header-phone__title");
    const sub = el.querySelector(".sb-screen-header-phone__subtitle");
    const titles = el.querySelector(".sb-screen-header-phone__titles");
    if (title === null || sub === null || titles === null) return null;
    const tr = title.getBoundingClientRect();
    const sr = sub.getBoundingClientRect();
    const range = document.createRange();
    range.selectNodeContents(sub);
    const ink = range.getBoundingClientRect();
    const hr = el.getBoundingClientRect();
    const cr = titles.getBoundingClientRect();
    return {
      title: { x: tr.x, y: tr.y, height: tr.height },
      subtitle: { x: sr.x, y: sr.y, right: sr.right, height: sr.height },
      ink: { left: ink.left, right: ink.right, width: ink.width },
      header: { left: hr.left, right: hr.right, height: hr.height },
      titles: { left: cr.left, right: cr.right },
      lines: Math.round(sr.height / parseFloat(getComputedStyle(sub).lineHeight))
    };
  });
  expect(box).not.toBeNull();
  if (box === null) return;

  // 390 wide, G = 16, back control 56 + gap 8: the title block starts at 80 and
  // ends on the right gutter line at 374.
  expect(box.header.left).toBeCloseTo(0, 0);
  expect(box.header.right).toBeCloseTo(390, 0);
  expect(box.titles.left).toBeCloseTo(80, 0);
  expect(box.titles.right).toBeCloseTo(374, 0);
  // Subtitle on its own line under the title (space.1 = 4), same left edge.
  expect(box.subtitle.x).toBeCloseTo(box.title.x, 0);
  expect(box.subtitle.y).toBeGreaterThanOrEqual(box.title.y + box.title.height + 4);
  // One line at 390 with back alone (281 px intrinsic inside a 294 px block),
  // text ink 13 px inside the gutter line, nothing clipped.
  expect(box.lines).toBe(1);
  expect(box.subtitle.right).toBeCloseTo(374, 0);
  expect(box.ink.left).toBeCloseTo(box.title.x, 0);
  expect(box.ink.right).toBeLessThanOrEqual(374 - 12);
  expect(box.header.height).toBeCloseTo(72, 0);
  await assertLayout(page, "cluster compact header at 390 px");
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
    "on local network · no server, no internet"
  );
  await expect(screen.locator("sb-cluster-row-phone")).toHaveCount(5);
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

test("the compact code dialog words a wrong code with the remaining attempts (issue 515)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=cluster&fixture=cluster");
  const screen = page.locator("sb-screen-cluster");
  await expect(screen).toBeVisible();

  await screen.locator('.sb-screen-cluster__row[data-kind="nearby"] sb-button-secondary').click();
  const shell = screen.locator("sb-dialog-shell");
  const cells = shell.locator(".sb-screen-cluster__code-cell");
  await expect(cells).toHaveCount(6);
  for (const [index, digit] of ["0", "0", "0", "0", "0", "0"].entries()) {
    await cells.nth(index).fill(digit);
  }
  await shell.locator("sb-button-primary").click();

  // The outcome comes from the contract: wrong code, nine attempts left; the
  // dialog stays open and the primary is a plain `Pair` again.
  const error = shell.locator(".sb-screen-cluster__dialog-error");
  await expect(error).toBeVisible();
  await expect(error).toHaveText("Wrong code — try again. 9 attempts left.");
  await expect(cells).toHaveCount(6);
  await expect(shell.locator("sb-button-primary")).toHaveText("Pair");
  await expect(shell.locator("sb-button-primary")).toBeEnabled();
  await assertLayout(page, "cluster enter-code dialog with a wrong code at 390 px");
  expect(errors).toEqual([]);
});

test("the admitting dialog shows a wrong code with the remaining attempts under its code (issue 515)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=cluster&fixture=cluster-wrong-code");
  const shell = page.locator("sb-screen-cluster sb-dialog-shell");
  await expect(shell.locator(".sb-screen-cluster__pairing-code")).toHaveText("418 907");
  await expect(shell.locator(".sb-screen-cluster__pairing-outcome")).toHaveText(
    "Wrong code — try again. 9 attempts left."
  );
  await assertLayout(page, "cluster admitting dialog with a wrong code at 390 px");
  expect(errors).toEqual([]);
});

test("the discovery scanning line shows the shared ring and the word and swaps to the note without a layout shift (issue 499)", async ({
  page
}) => {
  const errors = watchErrors(page);

  for (const width of [390, 1440] as const) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/?route=cluster&fixture=cluster-scanning");
    const screen = page.locator("sb-screen-cluster");
    const scan = screen.locator(".sb-screen-cluster__scan");
    await expect(scan).toBeVisible();
    await expect(scan).toHaveText("Scanning");
    await expect(scan.locator(".sb-spinner")).toHaveAttribute("aria-hidden", "true");
    await expect(screen.locator(".sb-screen-cluster__empty")).toBeHidden();

    // The ring turns from the shared sheet: one animation, named `sb-spin`.
    const running = await scan.locator(".sb-spinner").evaluate((element) => ({
      name: getComputedStyle(element).animationName,
      moving: element.getAnimations().some((entry) => entry.playState === "running")
    }));
    expect(running).toEqual({ name: "sb-spin", moving: true });

    const scanLine = await nearbyLine(scan);

    await page.goto("/?route=cluster&fixture=cluster-empty");
    const note = screen.locator(".sb-screen-cluster__empty");
    await expect(note).toBeVisible();
    await expect(note).toHaveText("No other StatsBiker device on this local network yet.");
    await expect(screen.locator(".sb-screen-cluster__scan")).toBeHidden();
    const noteLine = await nearbyLine(note);

    // issue 512: the line sits in the row rhythm under the Devices table — the
    // rows' padding-block, the section rule's left edge (the rows' dot column)
    // and no margin between the table and the line.
    expect(scanLine.rowPaddingTop).toBeGreaterThan(0);
    expect(scanLine.paddingTop).toBe(scanLine.rowPaddingTop);
    expect(scanLine.paddingBottom).toBe(scanLine.rowPaddingBottom);
    expect(scanLine.contentInset).toBeCloseTo(scanLine.rowPaddingTop, 0);
    expect(scanLine.left).toBeCloseTo(scanLine.ruleLeft, 0);
    expect(scanLine.left).toBeCloseTo(scanLine.rowDotLeft, 0);
    expect(noteLine.paddingTop).toBe(noteLine.rowPaddingTop);
    expect(noteLine.paddingBottom).toBe(noteLine.rowPaddingBottom);
    expect(noteLine.contentInset).toBeCloseTo(noteLine.rowPaddingTop, 0);
    expect(noteLine.left).toBeCloseTo(noteLine.ruleLeft, 0);

    // One 18 px line inside that padding, in the same slot in both states:
    // the switch moves nothing (style-guide §11 rule 2).
    expect(scanLine.height).toBeCloseTo(18 + scanLine.paddingTop + scanLine.paddingBottom, 0);
    expect(noteLine.height).toBeCloseTo(scanLine.height, 0);
    expect(scanLine.top).toBeCloseTo(noteLine.top, 0);
    await assertLayout(page, `cluster empty set at ${width} px`);
  }

  expect(errors).toEqual([]);
});

// issue 513: every row action sits ON the row — inside the row component's
// trailing action slot, beside the state word, flush with the row's right edge
// — and never on a line of its own under the row. Measured at the six NFR-63
// widths; a row without an action keeps the 64 / 56 px row rhythm.
const ROW_ACTION_WIDTHS = [390, 600, 768, 1200, 1440, 1920] as const;

test("the row action sits on the row at the six widths (issue 513)", async ({ page }) => {
  const errors = watchErrors(page);
  for (const width of ROW_ACTION_WIDTHS) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/?route=cluster&fixture=cluster");
    const screen = page.locator("sb-screen-cluster");
    await expect(screen.locator(".sb-screen-cluster__row").first()).toBeVisible();

    const rows = await screen.evaluate((element) => {
      const round = (value: number): number => Math.round(value * 10) / 10;
      const box = (el: Element) => {
        const rect = el.getBoundingClientRect();
        return {
          left: round(rect.left),
          right: round(rect.right),
          top: round(rect.top),
          bottom: round(rect.bottom),
          height: round(rect.height)
        };
      };
      const clipped = (el: Element | null): boolean =>
        el !== null &&
        (el.scrollHeight > el.clientHeight + 1 || el.scrollWidth > el.clientWidth + 1);
      return [...element.querySelectorAll(".sb-screen-cluster__row")].map((li) => {
        const row = li.querySelector("sb-cluster-row-phone, sb-cluster-row-wide");
        const slot = row?.querySelector(
          ".sb-cluster-row-phone__action, .sb-cluster-row-wide__action"
        );
        const state = row?.querySelector(".sb-cluster-row-phone__state, .sb-cluster-row-wide__state");
        const name = row?.querySelector(".sb-cluster-row-phone__name, .sb-cluster-row-wide__name");
        const meta = row?.querySelector(".sb-cluster-row-phone__meta, .sb-cluster-row-wide__owns");
        const subline = row?.querySelector(".sb-cluster-row-wide__subline") ?? null;
        return {
          kind: li.getAttribute("data-kind"),
          wide: row?.tagName.toLowerCase() === "sb-cluster-row-wide",
          hasSubline: subline !== null && !(subline as HTMLElement).hidden,
          children: li.children.length,
          rowBox: row === null ? null : box(row),
          stateBox: state == null ? null : box(state),
          slotButtons: slot?.querySelectorAll("sb-button-secondary").length ?? 0,
          buttons: [...li.querySelectorAll("sb-button-secondary")].map(box),
          nameClipped: clipped(name ?? null),
          metaClipped: clipped(meta ?? null)
        };
      });
    });
    expect(rows.length, `${width}: five rows`).toBe(5);
    for (const row of rows) {
      const label = `${width} ${row.kind}`;
      const rowBox = row.rowBox;
      expect(rowBox, `${label}: row component`).not.toBeNull();
      if (rowBox === null) continue;
      // One child — the row component — and every action inside its slot.
      expect(row.children, `${label}: one child`).toBe(1);
      expect(row.slotButtons, `${label}: actions in the slot`).toBe(row.buttons.length);
      // The li box is the row component's box: no second line under the row.
      expect(row.rowBox, `${label}: li height = row height`).not.toBeNull();
      expect(row.nameClipped, `${label}: name clipped`).toBe(false);
      expect(row.metaClipped, `${label}: meta clipped`).toBe(false);
      for (const [index, button] of row.buttons.entries()) {
        expect(button.top, `${label}: inside the row (top)`).toBeGreaterThanOrEqual(rowBox.top);
        expect(button.bottom, `${label}: inside the row (bottom)`).toBeLessThanOrEqual(
          rowBox.bottom + 0.5
        );
        if (index === row.buttons.length - 1) {
          expect(button.right, `${label}: trailing action flush right`).toBeCloseTo(
            rowBox.right,
            0
          );
        }
        expect(button.height, `${label}: 44 px target`).toBeGreaterThanOrEqual(44);
        if (row.stateBox !== null) {
          expect(button.left, `${label}: right of the state word`).toBeGreaterThanOrEqual(
            row.stateBox.right - 0.5
          );
        }
      }
      if (row.buttons.length === 0) {
        const base = row.wide ? 56 : 64;
        // Issue 632/638: the this-device row (and a name-collision row) carries
        // the DEVICE second line, which grows the wide row past 56 px; every
        // other action-less row keeps the 64 / 56 px rhythm.
        const ceiling = row.hasSubline ? base + 12 : base + 1;
        expect(rowBox.height, `${label}: row rhythm`).toBeGreaterThanOrEqual(base);
        expect(rowBox.height, `${label}: row rhythm`).toBeLessThanOrEqual(ceiling);
      }
    }
  }
  expect(errors).toEqual([]);
});

test("no cluster fixture renders Connect, Disconnect or not reachable at 390 and 1440 (issue 633)", async ({
  page
}) => {
  const errors = watchErrors(page);
  for (const fixture of FIXTURES) {
    for (const width of [390, 1440] as const) {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(`/?route=cluster&fixture=${fixture}`);
      const screen = page.locator("sb-screen-cluster");
      await expect(screen, `${fixture} @ ${width}`).toBeVisible();
      const text = await screen.innerText();
      expect(text, `${fixture} @ ${width}: not reachable`).not.toContain("not reachable");
      expect(text, `${fixture} @ ${width}: connection words`).not.toMatch(
        /\b(Connect|Disconnect|connected)\b/
      );
      const buttons = await screen
        .locator("sb-button-secondary")
        .evaluateAll((nodes) => nodes.map((node) => (node.textContent ?? "").trim()));
      expect(buttons, `${fixture} @ ${width}`).not.toContain("Connect");
      expect(buttons, `${fixture} @ ${width}`).not.toContain("Disconnect");
      // Every device row's bars sit on paired rows only; the accessible label
      // is the catalogue `link strength N of 3` / `no link`.
      const labels = await screen
        .locator(".sb-screen-cluster__row .sb-link-bars")
        .evaluateAll((nodes) => nodes.map((node) => node.getAttribute("aria-label") ?? ""));
      for (const label of labels) {
        expect(label, `${fixture} @ ${width}`).toMatch(
          /^(link strength [123] of 3|no link)$/
        );
      }
      if (width === 390) {
        await expect(
          screen.locator('.sb-screen-cluster__row:not([data-kind="paired"]) .sb-link-bars'),
          `${fixture} @ ${width}: bars only on paired rows`
        ).toHaveCount(0);
      }
    }
  }
  expect(errors).toEqual([]);
});

test("the refused set keeps one row per refused peer and the empty set shows the quiet note", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=cluster&fixture=cluster-refused");
  const screen = page.locator("sb-laptop-shell sb-screen-cluster");
  await expect(screen.locator(".sb-section-label__label")).toHaveText(["Devices"]);
  const refused = screen.locator(
    '.sb-screen-cluster__devices-list .sb-screen-cluster__row[data-kind="refused"]'
  );
  await expect(refused).toHaveCount(2);
  // CLU-02 (issue 544): every refused row offers its undo (`Forget`), and the
  // nearby peer offers `Pair…` again — no row is a dead end, and the peer is
  // one row, not a refused plus a nearby row.
  await expect(refused.locator("sb-button-secondary")).toHaveText(["Pair…", "Forget", "Forget"]);
  await expect(screen.locator('.sb-screen-cluster__row[data-kind="nearby"]')).toHaveCount(0);
  await expect(screen).toContainText("data version");
  await expect(screen).toContainText("not in the trust list");

  await page.goto("/?route=cluster&fixture=cluster-empty");
  const empty = page.locator("sb-laptop-shell sb-screen-cluster");
  await expect(empty.locator(".sb-section-label__label")).toHaveText(["Devices"]);
  await expect(empty.locator(".sb-screen-cluster__empty")).toHaveText(
    "No other StatsBiker device on this local network yet."
  );
  await expect(empty.locator(".sb-screen-cluster__devices-list .sb-screen-cluster__row")).toHaveCount(1);
  expect(errors).toEqual([]);
});

// CLU-23 (issue 635): one state word per paired row and one cluster word on
// the Devices line; no pending count, no wire word.
test("the cluster screen shows the CLU-23 state words and no wire words (issue 635)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=cluster&fixture=cluster");
  const screen = page.locator("sb-laptop-shell sb-screen-cluster");
  await expect(screen).toBeVisible();
  await expect(
    page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__subtitle")
  ).toHaveText("on local network · no server, no internet");
  await expect(screen.locator(".sb-screen-cluster__reconverged")).toHaveCount(0);
  const stateLine = screen.locator(".sb-screen-cluster__cluster-state");
  await expect(stateLine).toHaveAttribute("data-state", "synced");
  await expect(stateLine).toHaveText("synced");
  const paired = screen.locator('.sb-screen-cluster__row[data-kind="paired"] sb-cluster-row-wide');
  await expect(paired).toHaveCount(1);
  await expect(paired.locator(".sb-cluster-row-wide__controls")).toHaveText("synced");
  await expect(paired.locator(".sb-cluster-row-wide__state")).toBeHidden();
  await assertLayout(page, "cluster state words at 1440 px");

  // Compact carries the same word in the row trail and no caption row.
  await page.setViewportSize({ width: 390, height: 900 });
  await page.goto("/?route=cluster&fixture=cluster");
  const compact = page.locator("sb-screen-cluster");
  await expect(compact.locator('[role="columnheader"]')).toHaveCount(0);
  const compactPaired = compact.locator(
    '.sb-screen-cluster__row[data-kind="paired"] sb-cluster-row-phone'
  );
  await expect(compactPaired).toHaveAttribute("state", "synced");
  await expect(compact.locator(".sb-screen-cluster__cluster-state")).toHaveText("synced");
  await assertLayout(page, "cluster state words at 390 px");

  // Connected: synced + degraded, cluster word degraded.
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=cluster&fixture=cluster-connected");
  const connected = page.locator("sb-laptop-shell sb-screen-cluster");
  await expect(connected.locator(".sb-screen-cluster__cluster-state")).toHaveAttribute(
    "data-state",
    "degraded"
  );
  await expect(
    connected.locator('.sb-screen-cluster__row[data-kind="paired"] .sb-cluster-row-wide__controls')
  ).toHaveText(["synced", "degraded"]);

  // Replication fixture: syncing + error, cluster word error.
  await page.goto("/?route=cluster&fixture=cluster-replication");
  const replication = page.locator("sb-laptop-shell sb-screen-cluster");
  await expect(replication.locator(".sb-screen-cluster__cluster-state")).toHaveText("error");
  await expect(
    replication.locator('.sb-screen-cluster__row[data-kind="paired"] .sb-cluster-row-wide__controls')
  ).toHaveText(["syncing", "error"]);
  const replicationText = await replication.innerText();
  for (const word of ["pending", "stale", "blocked", "current"]) {
    expect(replicationText, word).not.toContain(word);
  }

  // Nothing paired: no cluster word at all.
  await page.goto("/?route=cluster&fixture=cluster-empty");
  const empty = page.locator("sb-laptop-shell sb-screen-cluster");
  await expect(empty.locator(".sb-screen-cluster__cluster-state")).toBeHidden();
  const emptyText = await empty.innerText();
  for (const word of ["pending", "Wired", "Wi-Fi", "WHAT TRUST MEANS"]) {
    expect(emptyText, word).not.toContain(word);
  }
  expect(errors).toEqual([]);
});

test("Settings reaches the cluster route and walks back", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=settings&fixture=cluster");
  const row = page.locator("sb-laptop-shell .sb-screen-settings__cluster");
  await expect(row).toBeVisible();
  await expect(row).toContainText("Cluster");
  await expect(row).toContainText("1 paired · 1 connected");
  await expect(row).toHaveAttribute("action", "openCluster");
  await expect(row).toHaveAttribute("role", "button");
  await row.click();
  await expect(page.locator("sb-laptop-shell sb-screen-cluster")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Cluster");

  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
  await expect(page.locator("sb-laptop-shell sb-screen-settings")).toBeVisible();
  await expect(row).toBeVisible();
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

// UI-34 — the wide L08 Devices surface in the browser harness (BLE plan order
// 12; DEV-01, DEV-02, DEV-04, DEV-05, DEV-11, NFR-63).
//
// Runs over the BUILT ui/dist through the `?route=devices&fixture=…` harness:
//   - the five-column table at 1200 / 1280 / 1440 / 1920 (measured column
//     plan 260 / 300 / 300 / 220 / 72 at the 1152 table, the capped-fill
//     narrowing at 1200), 56 px rows, no overflow, no clipped text and no
//     control under 44 px;
//   - the same wide screen at 1024 px with the wide query forced (the app's
//     own breakpoint is 1200 per NFR-63 — recorded in the PR body): the
//     capped-fill columns shrink together and the gate still holds;
//   - a row opens the `DSN-01 · Devices — roles and states` detail panel
//     beside the table (320 px panel, 808 px table at 1440): the six FTMS
//     characteristics, the ERG state, the RECORDING line, the per-metric
//     source priority rows and the two footer actions;
//   - `devices-fault`: the read-only row (`Read-only · FTMS without Control
//     Point`, `ERG disabled`, `READ-ONLY`), the missing Control Point verdict
//     and the disabled ERG state with its reason;
//   - `devices-empty`: the empty state, with `Add device` still routing to
//     the pair surface and back;
//   - the Change role sheet (role options, Save role disabled until changed,
//     Cancel closes), the Forget dialog (Cancel sends nothing, confirm
//     closes) and the priority selection stay on the screen with no console
//     error;
//   - the compact `devices` route mounts the compact Pair surface (ISSUE-234):
//     the UI-32 placeholder is gone.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Locator, type Page } from "@playwright/test";
import { assertLayout, collectLayoutViolations, measureTableEdges } from "./layout";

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

const WIDE = { width: 1440, height: 900 } as const;

async function openDevices(page: Page, fixture = "default", width = 1440): Promise<Locator> {
  await page.setViewportSize({ width, height: 900 });
  await page.goto(`/?route=devices&fixture=${fixture}`);
  await expect(page.locator("sb-laptop-shell sb-screen-devices")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Devices");
  return page.locator("sb-laptop-shell sb-screen-devices");
}

async function headerWidths(screen: Locator): Promise<number[]> {
  return screen.locator(".sb-screen-devices__header-cell").evaluateAll((cells) =>
    cells.map((cell) => Math.round(cell.getBoundingClientRect().width))
  );
}

async function boxWidth(locator: Locator): Promise<number> {
  const box = await locator.first().boundingBox();
  if (box === null) throw new Error("no box");
  return Math.round(box.width);
}

test("the devices route passes the wide layout gate at 1200 / 1280 / 1440 / 1920 px", async ({
  page
}) => {
  const errors = watchErrors(page);
  for (const width of [1200, 1280, 1440, 1920]) {
    const screen = await openDevices(page, "default", width);
    const rows = screen.locator(".sb-screen-devices__row");
    await expect(rows).toHaveCount(3);
    // ISSUE-234: the rail foot carries the real devices_state() rows, not the
    // master's three samples.
    if (width >= 1440) {
      await expect(page.locator("sb-laptop-shell .sb-nav-rail__device-label")).toHaveText([
        "Trainer · Wahoo Kickr · Ready",
        "Power · Assioma Duo · Ready",
        "Heart rate · HRM-Pro Plus:123456 · Ready"
      ]);
      await expect(page.locator("sb-laptop-shell sb-nav-rail")).not.toContainText("Trainer · Kickr");
    }
    await assertLayout(page, `devices at ${width} px`);

    const widths = await headerWidths(screen);
    expect(widths).toHaveLength(6);
    // LIVE 152, SIGNAL 220 and PRIORITY 84 stay fixed at every width (the
    // priority column is 84 px with its 16 px outer inset, ISSUE-259); the
    // three text columns share the rest under the capped-fill rule (CATEGORY
    // cap 216, DEVICE cap 252, CONNECTION takes the remainder) — measured
    // 2026-12-21 after ISSUE-259: 1280/1440/1920 = 216 / 240 / 152 / 240 /
    // 220 / 84 (at 1200: 216 / 208 / 152 / 208 / 220 / 84).
    expect(widths[2]).toBe(152);
    expect(widths[4]).toBe(220);
    expect(widths[5]).toBe(84);
    if (width >= 1280) {
      expect(widths).toEqual([216, 240, 152, 240, 220, 84]);
    } else {
      expect(widths).toEqual([216, 208, 152, 208, 220, 84]);
    }
    const rowBox = await rows.first().boundingBox();
    if (rowBox === null) throw new Error("no row box");
    expect(Math.round(rowBox.height)).toBe(56);
    await expect(rows.first()).toHaveAttribute("data-selected", "false");
  }
  expect(errors).toEqual([]);
});

test("shows the connecting state with the shared busy ring on the Devices table and the rail foot (device report F2)", async ({
  page
}) => {
  const errors = watchErrors(page);
  for (const width of [1200, 1440, 1920]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/?route=devices&fixture=devices-connecting");
    const screen = page.locator("sb-laptop-shell sb-screen-devices");
    await expect(screen).toBeVisible();
    const rows = screen.locator(".sb-screen-devices__row");
    await expect(rows).toHaveCount(3);
    await expect(screen.locator(".sb-screen-devices__connection-word")).toHaveText([
      "Connecting",
      "Reconnecting",
      "Ready"
    ]);
    await expect(
      rows.nth(0).locator(".sb-screen-devices__connection-line .sb-spinner")
    ).toHaveCount(1);
    await expect(
      rows.nth(1).locator(".sb-screen-devices__connection-line .sb-spinner")
    ).toHaveCount(1);
    await expect(
      rows.nth(2).locator(".sb-screen-devices__connection-line .sb-spinner")
    ).toHaveCount(0);
    if (width >= 1440) {
      const rail = page.locator("sb-laptop-shell sb-nav-rail");
      await expect(rail.locator(".sb-nav-rail__devices")).toBeVisible();
      await expect(rail.locator(".sb-nav-rail__device-label")).toHaveText([
        "Trainer · Wahoo Kickr · Connecting",
        "Power · Assioma Duo · Reconnecting",
        "Heart rate · HRM-Pro Plus:123456 · Ready"
      ]);
      await expect(rail.locator(".sb-nav-rail__device .sb-spinner")).toHaveCount(2);
    }
    await assertLayout(page, `devices connecting at ${width} px`);
  }
  expect(errors).toEqual([]);
});

test("the wide composition passes the gate at 1024 px when the wide query is forced", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.addInitScript(() => {
    const original = window.matchMedia.bind(window);
    window.matchMedia = ((query: string) => {
      if (query === "(min-width: 1200px)") {
        return {
          matches: true,
          media: query,
          onchange: null,
          addListener() {
            // no listener used by the shell
          },
          removeListener() {
            // no listener used by the shell
          },
          addEventListener() {
            // no listener used by the shell
          },
          removeEventListener() {
            // no listener used by the shell
          },
          dispatchEvent() {
            return false;
          }
        } as unknown as MediaQueryList;
      }
      return original(query);
    }) as typeof window.matchMedia;
  });
  const screen = await openDevices(page, "default", 1024);
  await expect(screen.locator(".sb-screen-devices__row")).toHaveCount(3);
  await assertLayout(page, "devices wide at 1024 px");
  const widths = await headerWidths(screen);
  expect(widths).toHaveLength(6);
  expect(widths[2]).toBe(152);
  expect(widths[4]).toBe(220);
  expect(widths[5]).toBe(84);
  // The capped-fill columns shrink together below the 1072 table width; the
  // first column is 12 px wider because its 16 px start inset exceeds the
  // inner cells' 4 px gutter (the flex base adds the padding, ISSUE-259).
  const connectionWidth = widths[3] ?? 0;
  expect(widths[0]).toBe(connectionWidth + 12);
  expect(widths[1]).toBe(connectionWidth);
  expect(errors).toEqual([]);
});

test("a row opens the DSN-01 detail panel beside the table at 1440 px", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=devices&fixture=default");
  const screen = page.locator("sb-laptop-shell sb-screen-devices");
  await expect(screen.locator(".sb-screen-devices__row")).toHaveCount(3);
  await expect(screen.locator(".sb-screen-devices__regulation")).toHaveText(
    "ERG regulates on Wahoo Kickr · Assioma Duo records only"
  );

  // The table at rest: 1152 wide, the measured 216 / 246 / 152 / 246 / 220 / 72.
  expect(await boxWidth(screen.locator(".sb-screen-devices__table"))).toBe(1152);
  await expect(screen.locator(".sb-screen-devices__panel")).toBeHidden();

  // The value-type strip (ISSUE-238): five tiles in fixed order, live values
  // with their resolving device, the secondary power line and the stale word.
  const strip = screen.locator(".sb-screen-devices__values");
  await expect(strip).toBeVisible();
  await expect(strip.locator(".sb-screen-devices__value-label")).toHaveText([
    "Power",
    "Cadence",
    "Heart rate",
    "Speed",
    "Target"
  ]);
  await expect(strip.locator(".sb-screen-devices__value-cell")).toHaveCount(5);
  const powerTile = strip.locator('.sb-screen-devices__value-cell[data-value-type="power"]');
  await expect(powerTile).toHaveAttribute("data-state", "live");
  await expect(powerTile.locator(".sb-screen-devices__value-number")).toHaveText("218");
  await expect(powerTile.locator(".sb-screen-devices__value-unit")).toHaveText("W");
  await expect(powerTile.locator(".sb-screen-devices__value-source")).toHaveText("Assioma Duo");
  await expect(powerTile.locator(".sb-screen-devices__value-secondary")).toHaveText(
    "Wahoo Kickr · 205 W"
  );
  const hrTile = strip.locator('.sb-screen-devices__value-cell[data-value-type="heartRate"]');
  await expect(hrTile).toHaveAttribute("data-state", "stale");
  await expect(hrTile.locator(".sb-screen-devices__value-number")).toHaveText("—");
  await expect(hrTile.locator(".sb-screen-devices__stale-word")).toHaveText("STALE 18 s");
  await expect(hrTile).not.toContainText("142");
  await expect(strip.locator('.sb-screen-devices__value-cell[data-value-type="speed"]')).toHaveAttribute(
    "data-state",
    "absent"
  );
  const targetTile = strip.locator('.sb-screen-devices__value-cell[data-value-type="target"]');
  await expect(targetTile.locator(".sb-screen-devices__value-number")).toHaveText("148");
  await expect(targetTile.locator(".sb-screen-devices__value-unit")).toHaveText("W");
  await expect(targetTile.locator(".sb-screen-devices__value-source")).toHaveText("Wahoo Kickr · ERG");

  const texts = await screen
    .locator(".sb-screen-devices__row")
    .first()
    .locator(".sb-screen-devices__cell")
    .allTextContents();
  expect(texts.map((text) => text.trim())).toEqual([
    "Trainer",
    "Wahoo KickrControl",
    "205 W · 88 rpm",
    "Ready",
    "Good",
    "CONTROL"
  ]);

  await screen.locator(".sb-screen-devices__row").first().click();
  const panel = screen.locator(".sb-screen-devices__panel");
  await expect(panel).toBeVisible();
  await expect(screen.locator(".sb-screen-devices__layout")).toHaveAttribute(
    "data-detail",
    "true"
  );
  expect(await boxWidth(panel)).toBe(320);
  expect(await boxWidth(screen.locator(".sb-screen-devices__table"))).toBe(808);
  await expect(panel.locator(".sb-screen-devices__panel-title")).toHaveText("Wahoo Kickr");
  await expect(panel.locator(".sb-screen-devices__panel-meta")).toHaveText("Trainer · Control");

  // The LIVE block sits right under the panel head (ISSUE-238): one row per
  // metric with its word, above the FTMS characteristics.
  const panelLive = panel.locator(".sb-screen-devices__live");
  await expect(panelLive.locator(".sb-screen-devices__live-label")).toHaveText([
    "Power",
    "Cadence"
  ]);
  await expect(panelLive.locator(".sb-screen-devices__live-reading")).toHaveText([
    "205 W",
    "88 rpm"
  ]);

  await expect(panel.locator(".sb-screen-devices__characteristic")).toHaveCount(6);
  await expect(panel.locator(".sb-screen-devices__characteristic-verdict")).toHaveText([
    "present",
    "present",
    "present",
    "present",
    "present",
    "present"
  ]);
  await expect(panel.locator(".sb-screen-devices__erg-state")).toHaveText("Enabled");
  await expect(panel.locator(".sb-screen-devices__recording")).toHaveText(
    "Power + Cadence · still recorded"
  );
  await expect(panel.locator(".sb-screen-devices__priority-item")).toHaveCount(2);
  await expect(
    panel.locator('.sb-screen-devices__priority-item[data-metric="power"] .sb-screen-devices__priority-order')
  ).toHaveText("Assioma Duo · Wahoo Kickr");
  await expect(panel.locator(".sb-screen-devices__change-role")).toHaveText("Change role");
  await expect(panel.locator(".sb-screen-devices__forget")).toHaveText("Forget");
  await assertLayout(page, "devices with the detail panel at 1440 px");

  // Selecting the power meter switches the panel to the SENSOR block (a
  // sensor carries no FTMS characteristics, no ERG state and no recording
  // line — HR-Tracker, ISSUE-236); its only metric is already the power
  // source, so its button stays disabled.
  await screen.locator(".sb-screen-devices__row").nth(1).click();
  await expect(panel.locator(".sb-screen-devices__panel-title")).toHaveText("Assioma Duo");
  await expect(panel.locator(".sb-screen-devices__characteristics")).toHaveCount(0);
  await expect(panel.locator(".sb-screen-devices__erg")).toHaveCount(0);
  await expect(panel.locator(".sb-screen-devices__recording")).toHaveCount(0);
  await expect(panel.locator(".sb-screen-devices__sensor-row")).toHaveCount(3);
  await expect(
    panel.locator('.sb-screen-devices__sensor-row[data-fact="measurement"] .sb-screen-devices__sensor-value')
  ).toHaveText("Cycling Power Measurement · 0x2A63");
  await expect(
    panel.locator('.sb-screen-devices__sensor-row[data-fact="bodyLocation"] .sb-screen-devices__sensor-value')
  ).toHaveText("Not reported");
  await expect(
    panel.locator('.sb-screen-devices__sensor-row[data-fact="battery"] .sb-screen-devices__sensor-value')
  ).toHaveText("Not reported");
  await expect(
    panel.locator('.sb-screen-devices__priority-item[data-metric="power"] sb-button-secondary')
  ).toBeDisabled();
  // The power meter's LIVE block: one row, 218 W (ISSUE-238).
  await expect(
    panel.locator('.sb-screen-devices__live .sb-screen-devices__live-reading')
  ).toHaveText(["218 W"]);

  // The Garmin strap: the SENSOR block with the DTO facts beside the source
  // priority, in the same card geometry, and nothing below 44 px.
  await screen.locator(".sb-screen-devices__row").nth(2).click();
  await expect(panel.locator(".sb-screen-devices__panel-title")).toHaveText("HRM-Pro Plus:123456");
  await expect(panel.locator(".sb-screen-devices__panel-meta")).toHaveText("Heart rate");
  await expect(panel.locator(".sb-screen-devices__sensor-row")).toHaveCount(3);
  await expect(panel.locator(".sb-screen-devices__sensor-label")).toHaveText([
    "Measurement",
    "Body sensor location",
    "Battery"
  ]);
  await expect(panel.locator(".sb-screen-devices__sensor-value")).toHaveText([
    "Heart Rate Measurement · 0x2A37",
    "Chest",
    "85 %"
  ]);
  await expect(panel.locator(".sb-screen-devices__characteristics")).toHaveCount(0);
  await expect(panel).not.toContainText("FTMS");
  await expect(panel).not.toContainText("ERG");
  await expect(panel.locator(".sb-screen-devices__priority-item")).toHaveCount(1);
  await expect(
    panel.locator('.sb-screen-devices__priority-item[data-metric="heartRate"] .sb-screen-devices__priority-order')
  ).toHaveText("HRM-Pro Plus:123456");
  await expect(panel.locator(".sb-screen-devices__panel-footer > sb-button-secondary")).toHaveCount(2);
  // The strap's LIVE block: the value is stale, so `—` + the STALE word and
  // no frozen number (ISSUE-238).
  const strapLive = panel.locator(".sb-screen-devices__live");
  await expect(strapLive.locator(".sb-screen-devices__live-label")).toHaveText(["Heart rate"]);
  await expect(strapLive.locator(".sb-screen-devices__live-reading")).toHaveText(["—"]);
  await expect(strapLive.locator(".sb-screen-devices__stale-word")).toHaveText("STALE 18 s");
  await expect(strapLive).not.toContainText("142");
  await assertLayout(page, "devices with the sensor detail panel at 1440 px");
  expect(errors).toEqual([]);
});

test("devices-fault shows the read-only row, the missing verdict and the disabled ERG state", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=devices&fixture=devices-fault");
  const screen = page.locator("sb-laptop-shell sb-screen-devices");
  await expect(screen.locator(".sb-screen-devices__row")).toHaveCount(4);
  // ISSUE-234: the rail foot lists only live links — the lost heart-rate
  // strap stays in the table, the degraded cadence pod stays in the rail.
  await expect(page.locator("sb-laptop-shell .sb-nav-rail__device-label")).toHaveText([
    "Trainer · Wahoo Kickr · Ready",
    "Power · Assioma Duo · Ready",
    "Speed and cadence · Wahoo cadence · Degraded"
  ]);
  await expect(page.locator("sb-laptop-shell sb-nav-rail")).not.toContainText("HRM-Pro Plus");
  const strapRow = screen.locator(".sb-screen-devices__row").nth(2);
  await expect(strapRow.locator(".sb-screen-devices__connection-word")).toHaveText("Not connected");
  await expect(strapRow.locator(".sb-screen-devices__connection-cell")).toHaveAttribute(
    "data-tone",
    "warning"
  );

  const readOnly = screen.locator(".sb-screen-devices__row").first();
  await expect(readOnly).toHaveAttribute("data-readonly", "true");
  await expect(readOnly.locator(".sb-screen-devices__device-meta")).toHaveText(
    "Read-only · FTMS without Control Point"
  );
  await expect(readOnly.locator(".sb-screen-devices__connection-meta")).toHaveText(
    "ERG disabled"
  );
  await expect(readOnly.locator('[data-column="priority"]')).toHaveText("READ-ONLY");
  await expect(readOnly.locator(".sb-screen-devices__connection-cell")).toHaveAttribute(
    "data-tone",
    "success"
  );
  const signalWords = await screen
    .locator(".sb-screen-devices__signal-word")
    .allTextContents();
  expect(signalWords).toEqual(["Good", "Fair", "Unknown", "Poor"]);

  await readOnly.click();
  const panel = screen.locator(".sb-screen-devices__panel");
  await expect(panel.locator(".sb-screen-devices__panel-title")).toHaveText("Wahoo Kickr");
  await expect(
    panel.locator('.sb-screen-devices__characteristic[data-characteristic="controlPoint"]')
  ).toHaveAttribute("data-verdict", "missing");
  await expect(
    panel.locator(
      '.sb-screen-devices__characteristic[data-characteristic="controlPoint"] .sb-screen-devices__characteristic-verdict'
    )
  ).toHaveText("missing");
  await expect(panel.locator(".sb-screen-devices__erg")).toHaveAttribute("data-state", "disabled");
  await expect(panel.locator(".sb-screen-devices__erg-state")).toHaveText("Disabled");
  await expect(panel.locator(".sb-screen-devices__erg-reason")).toHaveText(
    "FTMS Control Point missing"
  );
  await expect(panel.locator(".sb-screen-devices__erg-body")).toHaveText(
    "Target writes cannot be accepted on this trainer. Recording is unaffected."
  );
  await expect(panel.locator(".sb-screen-devices__recording")).toHaveText(
    "Power + Cadence · still recorded"
  );
  await assertLayout(page, "devices-fault at 1440 px");
  expect(errors).toEqual([]);
});

test("devices-stale shows — and the STALE word for every aged-out value, never a frozen number", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=devices&fixture=devices-stale");
  const screen = page.locator("sb-laptop-shell sb-screen-devices");
  await expect(screen.locator(".sb-screen-devices__row")).toHaveCount(3);

  // Every value-type tile is honest: the stale types read `—` + STALE 18 s,
  // the never-delivered ones `—` without a word, the target without a ride `—`.
  const states = await screen
    .locator(".sb-screen-devices__value-cell")
    .evaluateAll((cells) => cells.map((cell) => cell.getAttribute("data-state")));
  expect(states).toEqual(["stale", "stale", "absent", "absent", "absent"]);
  const powerTile = screen.locator('.sb-screen-devices__value-cell[data-value-type="power"]');
  await expect(powerTile.locator(".sb-screen-devices__value-number")).toHaveText("—");
  await expect(powerTile.locator(".sb-screen-devices__value-source")).toHaveText("Assioma Duo");
  await expect(powerTile.locator(".sb-screen-devices__stale-word")).toHaveText("STALE 18 s");
  await expect(powerTile.locator(".sb-screen-devices__value-secondary")).toHaveCount(0);
  const cadenceTile = screen.locator('.sb-screen-devices__value-cell[data-value-type="cadence"]');
  await expect(cadenceTile.locator(".sb-screen-devices__stale-word")).toHaveText("STALE 18 s");
  const strip = screen.locator(".sb-screen-devices__values");
  await expect(strip).not.toContainText("218");
  await expect(strip).not.toContainText("205");
  await expect(strip).not.toContainText("88");
  await expect(strip).not.toContainText("142");
  await expect(strip).not.toContainText("148");

  // The table's Live cells: `—` at the place of each stale metric, one `—`
  // for the strap whose metric never arrived.
  const liveCells = await screen
    .locator('.sb-screen-devices__row [data-column="live"]')
    .evaluateAll((cells) => cells.map((cell) => [cell.getAttribute("data-live"), cell.textContent]));
  expect(liveCells).toEqual([
    ["stale", "— · —"],
    ["stale", "—"],
    ["absent", "—"]
  ]);
  await expect(screen.locator('.sb-screen-devices__values [data-tone="success"]')).toHaveCount(0);
  await assertLayout(page, "devices-stale at 1440 px");
  expect(errors).toEqual([]);
});

test("devices-fault keeps a lost device offline: one — in Live and no LIVE block in the panel", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=devices&fixture=devices-fault");
  const screen = page.locator("sb-laptop-shell sb-screen-devices");
  await expect(screen.locator(".sb-screen-devices__row")).toHaveCount(4);

  await expect(
    screen.locator('.sb-screen-devices__value-cell[data-value-type="heartRate"]')
  ).toHaveAttribute("data-state", "absent");
  await expect(
    screen.locator('.sb-screen-devices__value-cell[data-value-type="speed"]')
  ).toHaveAttribute("data-state", "absent");
  await expect(
    screen.locator('.sb-screen-devices__value-cell[data-value-type="target"]')
  ).toHaveAttribute("data-state", "absent");

  const rows = screen.locator(".sb-screen-devices__row");
  const lostLive = rows.nth(2).locator('[data-column="live"]');
  await expect(lostLive).toHaveAttribute("data-live", "offline");
  await expect(lostLive.locator(".sb-screen-devices__live-value")).toHaveCount(1);
  await expect(lostLive).toHaveText("—");

  const cscLive = rows.nth(3).locator('[data-column="live"]');
  await expect(cscLive).toHaveAttribute("data-live", "ok");
  await expect(cscLive).toHaveText("84 rpm · —");
  await expect(cscLive.locator(".sb-screen-devices__live-value")).toHaveCount(2);

  // The lost strap: no LIVE block at all in its detail panel.
  await rows.nth(2).click();
  const panel = screen.locator(".sb-screen-devices__panel");
  await expect(panel.locator(".sb-screen-devices__panel-title")).toHaveText("HRM-Pro Plus:123456");
  await expect(panel.locator(".sb-screen-devices__live")).toHaveCount(0);
  await expect(panel).not.toContainText("142");

  // The degraded cadence pod: its LIVE block lists both metrics, the stale
  // speed as `—` + `● STALE 6 s`.
  await rows.nth(3).click();
  await expect(panel.locator(".sb-screen-devices__panel-title")).toHaveText("Wahoo cadence");
  const podLive = panel.locator(".sb-screen-devices__live");
  await expect(podLive.locator(".sb-screen-devices__live-label")).toHaveText(["Cadence", "Speed"]);
  await expect(podLive.locator(".sb-screen-devices__live-reading")).toHaveText(["84 rpm", "—"]);
  await expect(podLive.locator(".sb-screen-devices__stale-word")).toHaveText("STALE 6 s");
  await expect(podLive).not.toContainText("22");
  await assertLayout(page, "devices-fault live states at 1440 px");
  expect(errors).toEqual([]);
});

test("devices-empty renders the empty state and Add device in the shell footer opens the pair surface", async ({
  page
}) => {
  const errors = watchErrors(page);
  const screen = await openDevices(page, "devices-empty", 1440);
  const empty = screen.locator(".sb-screen-devices__empty");
  await expect(empty).toBeVisible();
  await expect(empty.locator(".sb-empty-state__title")).toHaveText("No devices yet");
  await expect(empty.locator(".sb-empty-state__body")).toHaveText("Paired devices appear here.");
  await expect(screen.locator(".sb-screen-devices__layout")).toBeHidden();
  await expect(screen.locator(".sb-screen-devices__values")).toBeHidden();
  // ISSUE-249: `Add device` is the shell footer primary, not a top-row button.
  expect(await screen.locator(".sb-screen-devices__add").count()).toBe(0);
  expect(await screen.locator(".sb-screen-devices__toolbar").count()).toBe(0);
  const footer = page.locator("sb-laptop-shell .sb-laptop-shell__footer");
  await expect(footer).toBeVisible();
  const add = footer.locator(":scope > sb-button-primary");
  await expect(add).toHaveText("Add device");
  await assertLayout(page, "devices-empty at 1440 px");

  await add.click();
  await expect(page.locator("sb-laptop-shell sb-screen-pair")).toBeVisible();
  await expect(page.locator("sb-laptop-shell sb-screen-header h1")).toHaveText("Add device");
  await expect(
    page.locator("sb-laptop-shell .sb-nav-rail__button[data-item='devices']")
  ).toHaveAttribute("aria-current", "page");
  // The same shell footer now carries the Add-device primary.
  const pairFooter = page.locator("sb-laptop-shell .sb-laptop-shell__footer");
  await expect(pairFooter.locator(":scope > sb-button-primary")).toHaveText("Scan again");
  await page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back").click();
  await expect(page.locator("sb-laptop-shell sb-screen-devices")).toBeVisible();
  await expect(pairFooter.locator(":scope > sb-button-primary")).toHaveText("Add device");
  expect(errors).toEqual([]);
});

test("the wide footer bar holds Add device at the right end of the main column, on the window bottom edge (ISSUE-249/258)", async ({
  page
}) => {
  const errors = watchErrors(page);
  for (const width of [1200, 1280, 1440, 1920]) {
    const screen = await openDevices(page, "default", width);
    // No ⋯ in any wide header (ISSUE-249).
    await expect(page.locator("sb-laptop-shell sb-screen-header sb-menu-button")).toHaveCount(0);
    expect(await screen.locator(".sb-screen-devices__toolbar").count()).toBe(0);
    const footer = page.locator("sb-laptop-shell .sb-laptop-shell__footer");
    await expect(footer).toBeVisible();
    const primary = footer.locator(":scope > sb-button-primary");
    await expect(primary).toHaveText("Add device");
    const box = await primary.boundingBox();
    if (box === null) throw new Error("no footer button box");
    expect(Math.round(box.width)).toBe(200);
    expect(Math.round(box.height)).toBeGreaterThanOrEqual(44);
    // ISSUE-258 / ISSUE-267: the footer is the Workout bottom bar — on the
    // window bottom edge (12 px padding below the 44 px primary) and 24 px
    // from the window's right edge (the page gutter of style-guide §4).
    expect(Math.round(box.y + box.height)).toBe(900 - 12);
    expect(Math.round(box.x + box.width)).toBe(width - 24);
    // The bar spans the full main column (rail edge to window edge).
    const rail = await page.locator("sb-laptop-shell sb-nav-rail").boundingBox();
    if (rail === null) throw new Error("no rail box");
    const footerBox = await footer.boundingBox();
    if (footerBox === null) throw new Error("no footer box");
    expect(Math.round(footerBox.x)).toBe(Math.round(rail.x + rail.width));
    expect(Math.round(footerBox.width)).toBe(Math.round(width - rail.width));
    expect(Math.round(footerBox.y + footerBox.height)).toBe(900);
    await assertLayout(page, `devices footer at ${width} px`);
  }
  expect(errors).toEqual([]);
});

test("the Change role sheet offers the device's roles and closes on Cancel", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=devices&fixture=devices-fault");
  const screen = page.locator("sb-laptop-shell sb-screen-devices");
  await screen.locator(".sb-screen-devices__row").nth(3).click();
  await screen.locator(".sb-screen-devices__change-role").click();

  const shell = screen.locator("sb-dialog-shell");
  await expect(shell).toBeVisible();
  const form = shell.locator("sb-dialog-form");
  await expect(form.locator(".sb-dialog-form__title")).toHaveText("Change role");
  await expect(form.locator(".sb-dialog-form__body")).toHaveText(
    "Wahoo cadence · currently Cadence"
  );
  await expect(form.locator(".sb-screen-devices__role-option")).toHaveCount(2);
  await expect(form.locator(".sb-screen-devices__role-label")).toHaveText(["Cadence", "Speed"]);
  const save = form.locator("sb-button-primary");
  await expect(save).toBeDisabled();
  await assertLayout(page, "change role sheet at 1440 px");

  await form.locator('.sb-screen-devices__role-option[data-role="speed"]').click();
  await expect(form.locator("sb-button-primary")).toBeEnabled();
  await form.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);

  // A second open shows the saved-draft state reset back to the current role.
  await screen.locator(".sb-screen-devices__change-role").click();
  await expect(screen.locator('sb-dialog-form .sb-screen-devices__role-option[data-role="cadence"]')).toHaveAttribute(
    "aria-checked",
    "true"
  );
  await page.keyboard.press("Escape");
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("the Change role sheet follows the role rule: holder captions, disabled Control, promotion after Forget (#554)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/?route=devices&fixture=devices-roles");
  const screen = page.locator("sb-laptop-shell sb-screen-devices");
  const rows = screen.locator(".sb-screen-devices__row");
  await expect(rows).toHaveCount(5);

  // The second trainer beside the control holder: Control visible, disabled,
  // and the caption names the holder.
  await rows.nth(1).click();
  await screen.locator(".sb-screen-devices__change-role").click();
  const form = screen.locator("sb-dialog-shell sb-dialog-form");
  await expect(form.locator(".sb-dialog-form__body")).toHaveText(
    "KICKR CORE 87A9 · currently Power"
  );
  await expect(form.locator(".sb-screen-devices__role-label")).toHaveText([
    "Control",
    "Power",
    "Cadence"
  ]);
  const control = form.locator('.sb-screen-devices__role-option[data-role="control"]');
  await expect(control).toBeDisabled();
  await expect(form.locator(".sb-screen-devices__role-caption")).toHaveText(
    "Control is held by Wahoo Kickr."
  );
  await expect(form.locator("sb-button-primary")).toBeDisabled();
  await assertLayout(page, "change role sheet with a holder at 1280 px");
  await form.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);

  // Forget the holder: the re-read frees the second trainer's Control.
  await rows.nth(0).click();
  await screen.locator(".sb-screen-devices__forget").click();
  await screen.locator("sb-dialog-danger sb-button-primary").click();
  await expect(rows).toHaveCount(4);
  await rows.nth(0).click();
  await screen.locator(".sb-screen-devices__change-role").click();
  await expect(form.locator(".sb-screen-devices__role-option")).toHaveCount(3);
  await expect(form.locator('.sb-screen-devices__role-option[data-role="control"]')).toBeEnabled();
  await expect(form.locator(".sb-screen-devices__role-caption")).toBeHidden();
  await form.locator('.sb-screen-devices__role-option[data-role="control"]').click();
  await expect(form.locator("sb-button-primary")).toBeEnabled();
  await form.locator("sb-button-primary").click();
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(rows.nth(0)).toHaveAttribute("data-role", "control");
  await expect(rows.nth(0).locator(".sb-screen-devices__cell").last()).toHaveText("CONTROL");
  await assertLayout(page, "promoted control trainer at 1280 px");
  expect(errors).toEqual([]);
});

test("the Forget dialog opens over the screen, cancels and confirms", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=devices&fixture=default");
  const screen = page.locator("sb-laptop-shell sb-screen-devices");
  await screen.locator(".sb-screen-devices__row").first().click();
  await screen.locator(".sb-screen-devices__forget").click();

  const shell = screen.locator("sb-dialog-shell");
  const dialog = shell.locator("sb-dialog-danger");
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".sb-dialog-danger__title")).toHaveText("Forget device?");
  await expect(dialog.locator(".sb-dialog-danger__body")).toHaveText(
    "Wahoo Kickr is removed from this device and reconnects only after pairing again."
  );
  await expect(dialog.locator("sb-button-primary")).toHaveText("Forget device");
  await assertLayout(page, "forget dialog at 1440 px");

  await dialog.locator("sb-button-secondary").click();
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);
  await expect(screen.locator(".sb-screen-devices__row")).toHaveCount(3);

  await screen.locator(".sb-screen-devices__forget").click();
  await screen.locator("sb-dialog-danger sb-button-primary").click();
  await expect(screen.locator("sb-dialog-shell")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("the priority selection stays on the screen without a console error", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=devices&fixture=default");
  const screen = page.locator("sb-laptop-shell sb-screen-devices");
  await screen.locator(".sb-screen-devices__row").first().click();
  const button = screen.locator(
    '.sb-screen-devices__priority-item[data-metric="power"] sb-button-secondary'
  );
  await expect(button).toBeEnabled();
  await expect(button).toHaveText("Set as measurement source");
  await button.click();
  // The static fixture answers the same devices_state again: the panel stays.
  await expect(
    screen.locator('.sb-screen-devices__priority-item[data-metric="power"] .sb-screen-devices__priority-order')
  ).toHaveText("Assioma Duo · Wahoo Kickr");
  await expect(screen.locator(".sb-screen-devices__action-error")).toBeHidden();
  expect(errors).toEqual([]);
});

test("the compact devices route mounts the compact Pair surface at 390 px (ISSUE-234)", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=devices&fixture=default");
  // ISSUE-234: below 1200 px the devices route is the compact Pair surface,
  // never the blank placeholder.
  const pair = page.locator("sb-screen-pair");
  await expect(pair).toBeVisible();
  await expect(pair.locator("sb-screen-header-phone h1")).toHaveText("Add device");
  await expect(pair.locator(".sb-screen-pair__device")).toHaveCount(5);
  await expect(page.locator("sb-screen-devices")).toHaveCount(0);
  expect(await collectLayoutViolations(page)).toEqual([]);
  expect(errors).toEqual([]);
});

test("the header band differs from hovered and selected rows and the cells keep a 16 px edge inset (ISSUE-259, ISSUE-260)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=devices&fixture=default");
  const screen = page.locator("sb-laptop-shell sb-screen-devices");
  const rows = screen.locator(".sb-screen-devices__row");
  await expect(rows).toHaveCount(3);

  const edges = await measureTableEdges(page, {
    table: ".sb-screen-devices__table",
    headerCell: ".sb-screen-devices__header-cell",
    row: ".sb-screen-devices__row",
    cell: ".sb-screen-devices__cell"
  });
  expect(edges.headerFirstTextLeft ?? 0).toBeGreaterThanOrEqual(edges.tableLeft + 12);
  expect(edges.rowFirstTextLeft ?? 0).toBeGreaterThanOrEqual(edges.tableLeft + 12);
  expect(edges.headerLastTextRight ?? 0).toBeLessThanOrEqual(edges.tableRight - 12);
  expect(edges.rowLastTextRight ?? 0).toBeLessThanOrEqual(edges.tableRight - 12);
  expect(edges.headerFirstCellLeft).toBe(edges.rowFirstCellLeft);
  expect(edges.headerLastCellRight).toBe(edges.rowLastCellRight);
  expect(edges.headerLastCellRight).toBeCloseTo(edges.tableRight, 0);

  const headerFill = await screen
    .locator(".sb-screen-devices__header-row")
    .evaluate((element) => getComputedStyle(element).backgroundColor);
  // The hover fill sits on the row itself (`__row:hover`); the cells stay
  // transparent so the text keeps its own colours.
  const rowFillOf = (row: Locator): Promise<string> =>
    row.evaluate((element) => getComputedStyle(element).backgroundColor);
  const restFill = await rowFillOf(rows.first());
  expect(restFill).not.toBe(headerFill);
  await rows.nth(1).hover();
  await expect.poll(async () => rowFillOf(rows.nth(1))).not.toBe(restFill);
  const hoverFill = await rowFillOf(rows.nth(1));
  expect(hoverFill).not.toBe(headerFill);
  expect(hoverFill).not.toBe(restFill);
  await page.mouse.move(0, 0);
  await expect.poll(async () => rowFillOf(rows.nth(1))).toBe(restFill);

  // The selected row keeps the 1 px accent outline (the same accent as the
  // header band) beside the open detail panel.
  await rows.first().click();
  await expect(rows.first()).toHaveAttribute("data-selected", "true");
  const outline = await rows
    .first()
    .locator(".sb-screen-devices__cell")
    .first()
    .evaluate((element) => getComputedStyle(element).boxShadow);
  expect(outline).toContain(headerFill);
  await assertLayout(page, "devices after ISSUE-259/260");
  expect(errors).toEqual([]);
});

test("the wide rail foot keeps its busy ring node and animation across the rail poll (issue 731)", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=devices&fixture=devices-connecting");
  const rail = page.locator("sb-laptop-shell sb-nav-rail");
  await expect(rail.locator(".sb-nav-rail__devices")).toBeVisible();
  const ring = rail.locator(".sb-nav-rail__device .sb-spinner").first();
  await expect(ring).toHaveCount(1);

  const continuity = await ring.evaluate(async (element) => {
    const host = element.closest(".sb-nav-rail__devices");
    const mutations: MutationRecord[] = [];
    const observer = new MutationObserver((records) => mutations.push(...records));
    if (host !== null) observer.observe(host, { childList: true });
    const animation = element.getAnimations()[0];
    const before = Number(animation?.currentTime ?? 0);
    await new Promise((resolve) => setTimeout(resolve, 2500));
    const after = element.getAnimations()[0];
    observer.disconnect();
    return {
      connected: element.isConnected,
      same: after === animation,
      before,
      after: Number(after?.currentTime ?? 0),
      name: (after as CSSAnimation | undefined)?.animationName ?? "",
      state: after?.playState ?? "",
      mutations: mutations.length
    };
  });
  expect(continuity.connected).toBe(true);
  expect(continuity.same).toBe(true);
  expect(continuity.name).toBe("sb-spin");
  expect(continuity.state).toBe("running");
  expect(continuity.after).toBeGreaterThan(continuity.before);
  expect(continuity.mutations).toBe(0);
  expect(errors).toEqual([]);
});

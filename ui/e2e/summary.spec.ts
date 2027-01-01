// UI-15 — 05 Summary (stats, zone distribution, interval table) in the real
// layout engine (PW-01, Q24 = Playwright mandatory; WKT-23, ANA-11, PLT-16,
// NFR-63).
//
// Runs over the BUILT ui/dist through `?route=summary&fixture=default`:
//   - the six statistics render one under another in WKT-23 order with the
//     fixture's figures;
//   - the zone distribution bar draws SEVEN segments in Z1 → Z7 order with
//     2 px gaps and no segment narrower than 2 px (style-guide §13 rule 4),
//     the widest segment the biggest zone, and the Sweet Spot "of which" line
//     sits below the zone table, never as an eighth segment;
//   - the interval table carries exactly the six named columns and a row per
//     interval, and closes the phone page under the sync block (operator
//     finding 6, v0.1.25, 2026-12-29);
//   - Quit is a reachable header text action and Done the one primary, and a
//     tap on Done closes the summary onto Home (PLT-16, WKT-23);
//   - UI-28 / UI-27 merged (v0.1.3): the phone header `⋯` menu carries the
//     one row `Export ride · FIT`; a 13 History row opens the same screen as
//     the past ride — titled `Ride details` — at compact and medium width:
//     Back as the one control, no Quit / Done, the same blocks plus the
//     heart-rate zone block (bar, key, 44 px rows; the snapshot line and the
//     ANA-10 rule were removed 2026-12-29);
//   - the heart-rate zone block mirrors the power-zone block (issue 548,
//     2026-12-29): overline + static h1..h5 bar + legend + 44 px ZoneRow
//     rows on the phone, the BAND / BPM / TIME / SHARE table on the laptop,
//     on the own five-colour HR ramp (never a power-zone token).
//
// The six-width NFR-63 layout gate for this route runs in e2e/smoke.spec.ts;
// this spec adds the measurements the DOM runner cannot make. The harness
// sits outside ui/src, so the token lint does not scan it — it still carries
// no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations, measureTableEdges } from "./layout";

const SCREEN = "sb-app-shell .sb-app-shell__screen > sb-screen-summary";
const PHONE = { width: 390, height: 900 };
const WIDE = { width: 1200, height: 900 };

interface SegmentBox {
  zone: string;
  x: number;
  width: number;
}

async function openSummary(page: Page, viewport = PHONE): Promise<void> {
  await page.setViewportSize(viewport);
  await page.goto("/?route=summary&fixture=default");
  await page.locator(SCREEN).waitFor({ state: "visible" });
  await expect(page.locator(".sb-screen-summary__stat-value").first()).toHaveText("50:00");
}

async function segmentBoxes(page: Page): Promise<SegmentBox[]> {
  return page.locator("sb-zone-progress-bar .sb-zone-progress-bar__segment").evaluateAll((nodes) =>
    nodes.map((node) => {
      const rect = node.getBoundingClientRect();
      return { zone: node.getAttribute("data-zone") ?? "", x: rect.x, width: rect.width };
    })
  );
}

test("the six statistics render one under another in WKT-23 order", async ({ page }) => {
  await openSummary(page);

  await expect(page.locator("sb-screen-header-phone h1")).toHaveText("Ride complete");
  const rows = page.locator("sb-screen-summary .sb-screen-summary__stat");
  await expect(rows).toHaveCount(6);
  await expect(
    page.locator("sb-screen-summary .sb-screen-summary__stat-label")
  ).toHaveText(["Duration", "Avg power", "Max power", "Work", "Cadence", "Avg heart rate"]);
  await expect(page.locator("sb-screen-summary .sb-screen-summary__stat-value")).toHaveText([
    "50:00",
    "171 W",
    "207 W",
    "512 kJ",
    "87 rpm",
    "142 bpm"
  ]);

  // One under another: each row's top sits below the previous row's bottom.
  const tops = await rows.evaluateAll((nodes) =>
    nodes.map((node) => {
      const rect = node.getBoundingClientRect();
      return { top: rect.top, bottom: rect.bottom };
    })
  );
  for (let i = 1; i < tops.length; i += 1) {
    expect(tops[i]?.top ?? 0).toBeGreaterThanOrEqual((tops[i - 1]?.bottom ?? 0) - 1);
  }
});

test("the zone bar draws seven segments with 2 px gaps and none under 2 px", async ({ page }) => {
  for (const viewport of [PHONE, WIDE]) {
    await openSummary(page, viewport);

    const boxes = await segmentBoxes(page);
    expect(boxes.map((box) => box.zone)).toEqual(["z1", "z2", "z3", "z4", "z5", "z6", "z7"]);

    for (const box of boxes) {
      expect(box.width, `${box.zone} width`).toBeGreaterThanOrEqual(2 - 0.05);
    }
    for (let i = 1; i < boxes.length; i += 1) {
      const previous = boxes[i - 1];
      const current = boxes[i];
      if (previous === undefined || current === undefined) continue;
      const gap = current.x - (previous.x + previous.width);
      expect(Math.abs(gap - 2), `gap before ${current.zone}`).toBeLessThanOrEqual(0.1);
    }

    // Time-proportional: the 27-minute Tempo zone is the widest segment.
    const widths = new Map(boxes.map((box) => [box.zone, box.width]));
    expect(widths.get("z3") ?? 0).toBe(Math.max(...boxes.map((box) => box.width)));
    expect(widths.get("z1") ?? 0).toBeGreaterThan(10);

    if (viewport === PHONE) {
      // At 390 px the 9 s and 3 s zones would be ~1.0 px and ~0.4 px wide; the
      // 2 px floor holds them visible (style-guide §13 rule 4).
      expect(widths.get("z6") ?? 9).toBeLessThanOrEqual(2.05);
      expect(widths.get("z7") ?? 9).toBeLessThanOrEqual(2.05);
    }
  }
});

test("the zone table lists all seven zones and the SS line sits under it, not in the bar", async ({
  page
}) => {
  await openSummary(page);

  const rows = page.locator("sb-screen-summary sb-zone-row");
  await expect(rows).toHaveCount(7);
  await expect(page.locator("sb-screen-summary sb-zone-row .sb-zone-row__name")).toHaveText([
    "Z1 Active recovery",
    "Z2 Endurance",
    "Z3 Tempo",
    "Z4 Threshold",
    "Z5 VO₂max",
    "Z6 Anaerobic",
    "Z7 Neuromuscular"
  ]);
  await expect(page.locator("sb-screen-summary sb-zone-row .sb-zone-row__time")).toHaveText([
    "06:00",
    "14:00",
    "27:00",
    "02:00",
    "00:48",
    "00:09",
    "00:03"
  ]);
  await expect(page.locator("sb-screen-summary sb-zone-legend-item")).toHaveCount(7);

  // Still seven bar segments — the Sweet Spot band is never an eighth one.
  await expect(page.locator("sb-zone-progress-bar .sb-zone-progress-bar__segment")).toHaveCount(7);

  const line = page.locator(".sb-screen-summary__sweet-spot");
  await expect(line).toHaveText("of which SS · 20:30 · 41 %");
  const tableBox = await page
    .locator(".sb-screen-summary__zone-table")
    .first()
    .boundingBox();
  const lineBox = await line.boundingBox();
  if (tableBox === null || lineBox === null) throw new Error("a summary box is missing");
  expect(lineBox.y).toBeGreaterThanOrEqual(tableBox.y + tableBox.height - 0.5);
});

test("the interval table has exactly the six named columns and no deviation column", async ({
  page
}) => {
  await openSummary(page);

  const headers = page.locator("sb-screen-summary .sb-screen-summary__interval-table thead th");
  await expect(headers).toHaveCount(6);
  await expect(headers).toHaveText(["Block", "Dur", "Target", "Avg W", "Cad", "HR"]);
  // The full WKT-23 column names are the headers' accessible names.
  const names = await headers.evaluateAll((nodes) =>
    nodes.map((node) => node.getAttribute("aria-label") ?? "")
  );
  expect(names).toEqual(["Block", "Duration", "Target W", "Avg W", "Avg cadence", "Avg HR"]);

  const rows = page.locator("sb-screen-summary .sb-screen-summary__interval-row");
  await expect(rows).toHaveCount(7);
  await expect(rows.first().locator("th, td")).toHaveCount(6);
  await expect(rows.first().locator("th, td")).toHaveText([
    "Warm-up",
    "10:00",
    "149",
    "150",
    "84",
    "128"
  ]);

  const tableText = (await page.locator(".sb-screen-summary__interval-table").textContent()) ?? "";
  expect(tableText.toLowerCase()).not.toContain("deviation");
  // No export action on the action band; the one export entry is the header
  // `⋯` menu (UI-28), which stays closed and renders nothing until it opens.
  const screenText = (await page.locator(SCREEN).textContent()) ?? "";
  expect(screenText.toLowerCase()).not.toContain("export");
  await expect(page.locator("sb-screen-summary .sb-menu__row")).toHaveCount(0);
});

test("the interval (laps) table closes the phone page under the devices & sync section (operator finding 6, #552)", async ({
  page
}) => {
  await openSummary(page);

  // The compact body's blocks in document order: the laps are the last block;
  // the power curve sits directly under the ride graph (issue 551).
  const order = await page
    .locator(".sb-screen-summary__body")
    .evaluate((node) => [...node.children].map((child) => child.className.split(/\s+/)[0] ?? ""));
  expect(order).toEqual([
    "sb-screen-summary__stats",
    "sb-screen-summary__zones",
    "sb-screen-summary__graph",
    "sb-screen-summary__power-curve",
    "sb-screen-summary__details",
    "sb-screen-summary__ride-log",
    "sb-screen-summary__intervals"
  ]);

  // Measured in the layout engine: the interval block's top sits at or below
  // the ride-log's bottom and no other block follows it.
  const rideLogBox = await page.locator(".sb-screen-summary__ride-log").boundingBox();
  const intervalBox = await page.locator(".sb-screen-summary__intervals").boundingBox();
  if (rideLogBox === null || intervalBox === null) throw new Error("a summary block box is missing");
  expect(intervalBox.y).toBeGreaterThanOrEqual(rideLogBox.y + rideLogBox.height - 0.5);
  const tableBox = await page.locator(".sb-screen-summary__interval-table").boundingBox();
  if (tableBox === null) throw new Error("the interval table has no box");
  expect(tableBox.y).toBeGreaterThanOrEqual(intervalBox.y);
  expect(tableBox.height).toBeGreaterThan(0);
});

test("Quit is a header text action, Done the one primary, and Done closes onto Home", async ({
  page
}) => {
  await openSummary(page);

  const quit = page.getByRole("button", { name: "Quit" });
  await expect(quit).toBeVisible();
  const quitBox = await quit.boundingBox();
  if (quitBox === null) throw new Error("Quit has no box");
  // NFR-63: the header text action is at least a 44 px touch target.
  expect(quitBox.height).toBeGreaterThanOrEqual(44);
  expect(quitBox.width).toBeGreaterThanOrEqual(44);

  // One primary on the screen: Done.
  await expect(page.locator("sb-screen-summary sb-button-primary")).toHaveCount(1);
  await expect(page.locator("sb-screen-summary sb-button-secondary")).toHaveCount(0);
  const done = page.getByRole("button", { name: "Done" });
  await expect(done).toBeVisible();

  await done.click();
  await expect(page.locator("sb-app-shell .sb-app-shell__screen > sb-screen-home")).toBeVisible();
  await expect(page.locator("sb-screen-summary")).toHaveCount(0);
});

test("the ride graph, devices line and sync row render (UI-16, WKT-23)", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });

  await openSummary(page);

  // The ride graph card carries the `Ride graph` overline (issue 551).
  const graphBlock = page.locator("sb-screen-summary .sb-screen-summary__graph");
  await expect(graphBlock.locator("sb-section-label h2")).toHaveText("Ride graph");

  const plot = page.locator("sb-screen-summary .sb-screen-summary__plot");
  await expect(plot).toBeVisible();
  await expect(plot).toHaveAttribute("data-series", "power hr");
  await expect(plot).toHaveAttribute("aria-label", "Ride graph");
  // uPlot drew into a real canvas: three axes (x + Power (W) + Heart rate
  // (bpm)), no third y axis.
  await expect(plot.locator("canvas")).toHaveCount(1);
  await expect(plot.locator(".u-axis")).toHaveCount(3);

  const box = await plot.boundingBox();
  if (box === null) throw new Error("graph plot has no box");
  expect(box.height).toBeGreaterThan(100);
  expect(box.width).toBeGreaterThan(200);
  // The uPlot root never outgrows its container (NFR-63).
  const sizes = await plot.evaluate((node) => {
    const root = node.querySelector(".uplot");
    const rootRect = root ? root.getBoundingClientRect() : null;
    return { container: node.clientWidth, root: rootRect ? rootRect.width : 0 };
  });
  expect(Math.abs(sizes.root - sizes.container)).toBeLessThanOrEqual(1);

  // The one devices & sync section (issue #550): the `Devices & sync`
  // overline, the device chips line and one destination row per destination.
  const rideLog = page.locator("sb-screen-summary .sb-screen-summary__ride-log");
  await expect(rideLog).toHaveCount(1);
  await expect(rideLog.locator("sb-section-label h2")).toHaveText("Devices & sync");
  await expect(
    page.locator("sb-screen-summary sb-device-chip .sb-device-chip__label")
  ).toHaveText(["Trainer · Wahoo Kickr", "Heart rate · Garmin HRM"]);

  // The destination row names the destination once and shows `not configured`,
  // never an error (WKT-23).
  const row = page.locator("sb-screen-summary .sb-screen-summary__ride-log-row");
  await expect(row).toHaveCount(1);
  await expect(row.locator(".sb-screen-summary__ride-log-destination")).toHaveText(
    "Intervals.icu"
  );
  await expect(row.locator("sb-sync-state-chip .sb-sync-state-chip__label")).toHaveText(
    "Not configured"
  );
  const rowText = ((await row.textContent()) ?? "").toLowerCase();
  expect(rowText.split("intervals.icu")).toHaveLength(2);
  expect(rowText).toContain("not configured");
  expect(rowText).not.toContain("error");
  // No upload entry in the default fixture: `not uploaded yet`, no audit link.
  await expect(row.locator(".sb-screen-summary__ride-log-facts")).toHaveText(
    "not uploaded yet"
  );
  await expect(row.locator(".sb-screen-summary__ride-log-audit")).toHaveCount(0);

  // Measured in the layout engine (issue #550 acceptance): the row meets the
  // 56 px workout touch floor, spans the column and the block stays compact.
  const rowBox = await row.boundingBox();
  const logBox = await rideLog.boundingBox();
  if (rowBox === null || logBox === null) throw new Error("the ride-log block has no box");
  expect(Math.round(rowBox.height)).toBeGreaterThanOrEqual(56);
  expect(Math.round(rowBox.width)).toBe(358);
  expect(logBox.height).toBeLessThanOrEqual(140);

  expect(errors).toEqual([]);
});

test("the power curve card renders directly under the ride graph with the raised-card anatomy (issue 551)", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });

  await openSummary(page);

  const graph = page.locator("sb-screen-summary .sb-screen-summary__graph");
  const block = page.locator("sb-screen-summary .sb-screen-summary__power-curve");
  await expect(block).toHaveCount(1);
  await expect(block.locator("sb-section-label h2")).toHaveText("Power curve");

  // Directly under the ride graph card: 24 px body gap, no block between them.
  const graphBox = await graph.boundingBox();
  const blockBox = await block.boundingBox();
  if (graphBox === null || blockBox === null) throw new Error("a chart block has no box");
  expect(Math.round(blockBox.y - (graphBox.y + graphBox.height))).toBe(24);
  expect(Math.round(blockBox.width)).toBe(358);

  // The overline sits 12 px above the raised card of the same anatomy.
  const labelBox = await block.locator("sb-section-label").boundingBox();
  const card = block.locator(".sb-screen-summary__power-curve-card");
  const cardBox = await card.boundingBox();
  const graphCardBox = await graph.locator(".sb-screen-summary__graph-card").boundingBox();
  if (labelBox === null || cardBox === null || graphCardBox === null) {
    throw new Error("a chart card has no box");
  }
  expect(Math.round(cardBox.y - (labelBox.y + labelBox.height))).toBe(12);
  // The graph card stays 180 px; the power card carries the legend row, the
  // plot and the mean-max caption: 8 + 14 + 8 + 164 + 8 + 14 + 8 = 224 px.
  expect(Math.round(graphCardBox.height)).toBe(180);
  expect(Math.round(cardBox.height)).toBe(224);

  // The Ride / Max legend above the plot and the caption under it.
  const legend = card.locator(".sb-screen-summary__power-legend");
  await expect(legend.locator(".sb-screen-summary__power-legend-item")).toHaveText(["Ride", "Max"]);
  const swatches = legend.locator(".sb-screen-summary__power-legend-swatch");
  await expect(swatches).toHaveCount(2);
  await expect(swatches.nth(0)).toHaveAttribute("data-series", "ride");
  await expect(swatches.nth(1)).toHaveAttribute("data-series", "max");
  const legendBox = await legend.boundingBox();
  const caption = card.locator(".sb-screen-summary__power-caption");
  await expect(caption).toHaveText("Best average power per duration (mean-max).");
  if (legendBox === null) throw new Error("power legend has no box");
  expect(Math.round(legendBox.height)).toBe(14);

  // Same raised card: colour and 8 px padding as the ride graph card.
  const cardStyle = await card.evaluate((node) => {
    const style = getComputedStyle(node);
    return {
      background: style.backgroundColor,
      paddingTop: style.paddingTop,
      radius: style.borderTopLeftRadius
    };
  });
  const graphStyle = await graph.locator(".sb-screen-summary__graph-card").evaluate((node) => {
    const style = getComputedStyle(node);
    return { background: style.backgroundColor };
  });
  expect(cardStyle.background).toBe(graphStyle.background);
  expect(cardStyle.paddingTop).toBe("8px");
  expect(cardStyle.radius).toBe("8px");

  // The plot: 342 x 164 (the ride graph's compact height), one canvas, two axes
  // (x Duration + Power (W)) — no third axis, no second trace.
  const plot = block.locator(".sb-screen-summary__power-plot");
  await expect(plot).toHaveAttribute("role", "img");
  await expect(plot).toHaveAttribute("aria-label", "Power curve");
  await expect(plot).toHaveAttribute("data-series", "power");
  await expect(plot.locator("canvas")).toHaveCount(1);
  await expect(plot.locator(".u-axis")).toHaveCount(2);
  const plotBox = await plot.boundingBox();
  if (plotBox === null) throw new Error("power curve plot has no box");
  expect(Math.round(plotBox.width)).toBe(342);
  expect(Math.round(plotBox.height)).toBe(164);

  expect(errors).toEqual([]);
});

test("the phone ⋯ menu carries the one row Export ride · FIT (UI-28)", async ({ page }) => {
  await openSummary(page);

  const trigger = page.locator("sb-screen-summary .sb-screen-summary__header > sb-menu-button");
  await expect(trigger).toBeVisible();
  await expect(trigger).toHaveAttribute("aria-label", "Ride menu");
  const triggerBox = await trigger.boundingBox();
  if (triggerBox === null) throw new Error("menu trigger has no box");
  expect(triggerBox.height).toBeGreaterThanOrEqual(44);
  expect(triggerBox.width).toBeGreaterThanOrEqual(44);
  await expect(page.locator("sb-screen-summary sb-menu .sb-menu__row")).toHaveCount(0);

  await trigger.click();
  const rows = page.locator("sb-screen-summary sb-menu .sb-menu__row");
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toHaveText("Export ride · FIT");
  const card = await page.locator("sb-screen-summary sb-menu .sb-menu__card").boundingBox();
  if (card === null) throw new Error("menu card has no box");
  expect(Math.round(card.width)).toBe(190);
  const rowBox = await rows.first().boundingBox();
  if (rowBox === null) throw new Error("menu row has no box");
  expect(rowBox.height).toBeGreaterThanOrEqual(44);

  // Nothing behind the scrim can be reached; Escape closes the surface.
  await page.keyboard.press("Escape");
  await expect(rows).toHaveCount(0);

  // The scrim closes it too, and the row closes it (the export flow is UI-29).
  await trigger.click();
  await expect(rows).toHaveCount(1);
  await page.locator("sb-screen-summary sb-menu .sb-menu__scrim").click({
    position: { x: 20, y: 700 }
  });
  await expect(rows).toHaveCount(0);
  await trigger.click();
  await rows.first().click();
  await expect(rows).toHaveCount(0);
  await expect(page.locator(SCREEN)).toBeVisible();
  // UI-29: the row opens the shared export flow as the phone bottom sheet;
  // Cancel returns to the summary with Done as the one primary again.
  const flow = page.locator("sb-export-flow");
  await expect(flow).toHaveAttribute("data-layout", "sheet");
  await expect(flow.locator(".sb-export-flow__title")).toHaveText("Export ride");
  await flow.locator(".sb-export-flow__header-cancel").click();
  await expect(flow).toHaveCount(0);

  // Done stays the one primary; the export lives only in the menu.
  await expect(page.locator("sb-screen-summary sb-button-primary")).toHaveCount(1);
});

test("a History row opens 05 Summary as a past ride at compact and medium width (UI-28)", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(`console.error: ${message.text()}`);
  });
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));

  for (const viewport of [
    { width: 390, height: 900 },
    { width: 768, height: 900 }
  ]) {
    await page.setViewportSize(viewport);
    await page.goto("/?route=history&fixture=default");
    const row = page.locator("sb-screen-history .sb-screen-history__row").first();
    await row.waitFor({ state: "visible" });
    await row.click();

    const screen = page.locator(SCREEN);
    await expect(screen).toBeVisible();
    await expect(screen).toHaveAttribute("data-mode", "historical");
    await expect(screen).toHaveAttribute("data-ride-id", "ride-7f3a");
    await expect(page.locator("sb-app-shell")).toHaveAttribute("route", "summary");
    // The one ride screen opened from History is titled `Ride details`.
    await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Ride details");

    // The same summary blocks, read-only, plus the ride-details block.
    await expect(screen.locator(".sb-screen-summary__stat")).toHaveCount(6);
    await expect(screen.locator(".sb-screen-summary__stat-value").first()).toHaveText("50:00");
    await expect(screen.locator(".sb-screen-summary__zones sb-zone-row")).toHaveCount(7);
    await expect(screen.locator(".sb-screen-summary__hr-zones sb-zone-row")).toHaveCount(5);
    await expect(screen.locator(".sb-screen-summary__interval-row")).toHaveCount(7);
    await expect(screen.locator(".sb-screen-summary__plot canvas")).toHaveCount(1);
    await expect(screen.locator(".sb-screen-summary__power-plot canvas")).toHaveCount(1);
    await expect(screen.locator("sb-device-chip")).toHaveCount(2);
    await expect(screen.locator(".sb-screen-summary__ride-log-row")).toHaveCount(1);
    // The snapshot line and the ANA-10 rule sentence are gone (2026-12-29).
    await expect(screen.locator(".sb-screen-summary__snapshot")).toHaveCount(0);
    await expect(screen.locator(".sb-screen-summary__rule")).toHaveCount(0);
    await expect(screen.locator(".sb-screen-summary__hr-zones .sb-zone-row__name")).toHaveText([
      "Z1 50–60 %",
      "Z2 60–70 %",
      "Z3 70–80 %",
      "Z4 80–90 %",
      "Z5 90–100 %"
    ]);
    await expect(screen.locator(".sb-screen-summary__hr-zones .sb-zone-row__range")).toHaveText([
      "93–111 bpm",
      "111–130 bpm",
      "130–148 bpm",
      "148–167 bpm",
      "167–185 bpm"
    ]);

    // No Quit / Done: Back is the one control and the header action is hidden.
    await expect(screen.locator("sb-screen-header-phone .sb-screen-header-phone__action")).toBeHidden();
    await expect(screen.locator("sb-button-primary")).toHaveCount(0);
    await expect(screen.getByText("Quit")).toHaveCount(0);
    await expect(screen.getByText("Done")).toHaveCount(0);
    const back = screen.locator("sb-button-secondary");
    await expect(back).toHaveText("Back");
    const backBox = await back.boundingBox();
    if (backBox === null) throw new Error("Back has no box");
    expect(backBox.height).toBeGreaterThanOrEqual(44);

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations("past ride", violations)).toEqual([]);

    await back.click();
    await expect(page.locator("sb-screen-history")).toBeVisible();
    await expect(page.locator("sb-app-shell")).toHaveAttribute("route", "history");
  }

  expect(errors).toEqual([]);
});

test("the wide ride actions sit in the shared shell footer — Delete… · Export · Done (issue 416)", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(`console.error: ${message.text()}`);
  });
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));

  for (const width of [1440, 1200]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/?route=summary&fixture=default");
    const screen = page.locator(SCREEN);
    await screen.waitFor({ state: "visible" });
    await expect(screen.locator(".sb-screen-summary__stat-value").first()).toHaveText("50:00");

    // One bar, one component: the LaptopShell footer, not a screen action row.
    await expect(page.locator(".sb-screen-summary__wide-actions")).toHaveCount(0);
    const footer = page.locator(".sb-laptop-shell__footer");
    await expect(footer).toBeVisible();
    const del = footer.locator(".sb-screen-summary__delete");
    const exp = footer.locator(".sb-screen-summary__export");
    const done = footer.locator("sb-button-primary");
    await expect(del).toHaveText("Delete…");
    await expect(exp).toHaveText("Export");
    await expect(done).toHaveText("Done");

    const delBox = await del.boundingBox();
    const expBox = await exp.boundingBox();
    const doneBox = await done.boundingBox();
    if (delBox === null || expBox === null || doneBox === null) {
      throw new Error(`summary footer box missing at ${width}`);
    }
    // Inside the 900 px viewport, all at the 44 px floor, in x order.
    for (const [name, box] of [
      ["Delete…", delBox],
      ["Export", expBox],
      ["Done", doneBox]
    ] as const) {
      expect(box.y, `${name} top`).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height, `${name} bottom`).toBeLessThanOrEqual(900);
      expect(box.x, `${name} left`).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width, `${name} right`).toBeLessThanOrEqual(width);
      expect(box.height, `${name} height`).toBeGreaterThanOrEqual(43.5);
    }
    expect(delBox.x + delBox.width).toBeLessThanOrEqual(expBox.x);
    expect(expBox.x + expBox.width).toBeLessThanOrEqual(doneBox.x);
    expect(Math.round(expBox.width)).toBe(200);
    expect(Math.round(doneBox.width)).toBe(200);
    // The primary sits on the 24 px page gutter at the window edge.
    expect(Math.round(width - (doneBox.x + doneBox.width))).toBe(24);

    // The footer controls reach the screen: dialog and export flow open.
    await del.click();
    await expect(page.locator("sb-dialog-danger")).toBeVisible();
    // Issue 418: the confirmation states the consequence; the default fixture
    // ride is not synced, so no `Also delete in Intervals.icu` row (Q48 = c).
    await expect(page.locator("sb-dialog-danger .sb-dialog-danger__body")).toHaveText(
      "Deletes this ride and its samples on this device."
    );
    await expect(page.locator("sb-dialog-danger .sb-delete-remote-option")).toHaveCount(0);
    await page.locator("sb-dialog-danger .sb-button-secondary").click();
    await expect(page.locator("sb-dialog-danger")).toHaveCount(0);

    await exp.click();
    const flow = page.locator("sb-export-flow");
    await expect(flow).toHaveAttribute("data-layout", "dialog");
    await flow.locator(".sb-export-flow__cancel").click();
    await expect(flow).toHaveCount(0);

    const violations = await collectLayoutViolations(page);
    expect(violations, formatViolations(`L04 summary footer at ${width}`, violations)).toEqual([]);
  }

  // The stored ride (Ride details, L11) at 1440: the same footer carries
  // Delete… · Export and no primary; the header chevron is the way back.
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=history&fixture=default");
  const row = page.locator("sb-screen-history .sb-screen-history__wide-row").first();
  await row.waitFor({ state: "visible" });
  await row.click();
  const screen = page.locator(SCREEN);
  await expect(screen).toHaveAttribute("data-mode", "historical");
  await expect(page.locator(".sb-screen-summary__wide-actions")).toHaveCount(0);
  const footer = page.locator(".sb-laptop-shell__footer");
  await expect(footer).toBeVisible();
  await expect(footer.locator(".sb-screen-summary__delete")).toHaveText("Delete…");
  await expect(footer.locator(".sb-screen-summary__export")).toHaveText("Export");
  await expect(footer.locator("sb-button-primary")).toBeHidden();
  const back = page.locator("sb-laptop-shell sb-screen-header .sb-screen-header__back");
  await expect(back).toBeVisible();
  const backBox = await back.boundingBox();
  if (backBox === null) throw new Error("back chevron has no box");
  expect(backBox.height).toBeGreaterThanOrEqual(44);

  const storedDel = await footer.locator(".sb-screen-summary__delete").boundingBox();
  const storedExp = await footer.locator(".sb-screen-summary__export").boundingBox();
  if (storedDel === null || storedExp === null) throw new Error("stored ride footer box missing");
  expect(storedDel.y + storedDel.height).toBeLessThanOrEqual(900);
  expect(storedExp.y + storedExp.height).toBeLessThanOrEqual(900);
  expect(storedDel.x).toBeLessThan(storedExp.x);

  await footer.locator(".sb-screen-summary__delete").click();
  await expect(page.locator("sb-dialog-danger")).toBeVisible();
  await page.locator("sb-dialog-danger .sb-button-secondary").click();
  const wideViolations = await collectLayoutViolations(page);
  expect(wideViolations, formatViolations("L11 ride details footer at 1440", wideViolations)).toEqual(
    []
  );
  expect(errors).toEqual([]);
});

// Q48 = c (issue 417): a ride synced at Intervals.icu with a remote id asks
// the one question `Also delete in Intervals.icu` inside the delete
// confirmation, off by default (`?fixture=synced` carries the synced read).
test("the delete confirmation asks `Also delete in Intervals.icu` on a synced ride", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(`console.error: ${message.text()}`);
  });
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));

  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=summary&fixture=synced");
  const screen = page.locator(SCREEN);
  await screen.waitFor({ state: "visible" });
  const del = page.locator(".sb-laptop-shell__footer .sb-screen-summary__delete");
  await expect(del).toHaveText("Delete…");
  await del.click();

  const dialog = page.locator("sb-dialog-danger");
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".sb-dialog-danger__title")).toHaveText("Delete this ride?");
  await expect(dialog.locator(".sb-dialog-danger__body")).toHaveText(
    "Deletes this ride and its samples on this device."
  );
  const option = dialog.locator(".sb-dialog-danger__slot .sb-delete-remote-option");
  await expect(option).toBeVisible();
  await expect(option).toContainText("Also delete in Intervals.icu");
  const box = option.locator("input[type='checkbox']");
  await expect(box).not.toBeChecked();
  // One question, one row: the option sits between the body line and the rule.
  await expect(dialog.locator(".sb-dialog-danger__slot")).toHaveCount(1);
  expect(await collectLayoutViolations(page)).toEqual([]);
  await box.check();
  await expect(box).toBeChecked();
  await dialog.locator("sb-button-secondary").click();
  await expect(page.locator("sb-dialog-danger")).toHaveCount(0);
  expect(errors).toEqual([]);
});

/** Resolve a token to its computed `rgb(...)` value in the live page. */
async function tokenColor(page: Page, token: string): Promise<string> {
  return page.evaluate((name: string) => {
    const probe = document.createElement("span");
    probe.style.color = `var(${name})`;
    document.body.append(probe);
    const resolved = getComputedStyle(probe).color;
    probe.remove();
    return resolved;
  }, token);
}

test("the tables keep an inline inset and the wide table headers use the accent band (ISSUE-259, ISSUE-260, #347)", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));

  // Compact interval table at 390 px: 8 px air on both sides, neutral caption
  // header (no fill — `Done` is the phone's one brand surface, #347).
  await page.setViewportSize({ width: 390, height: 900 });
  await page.goto("/?route=summary&fixture=default");
  const brand = await tokenColor(page, "--color-accent-brand");
  const onBrand = await tokenColor(page, "--color-accent-on-brand");
  const textSecondary = await tokenColor(page, "--color-text-secondary");
  const intervalTable = page.locator("sb-screen-summary .sb-screen-summary__interval-table");
  await expect(intervalTable).toBeVisible();
  const compact = await measureTableEdges(page, {
    table: ".sb-screen-summary__interval-table",
    headerCell: "thead th",
    row: ".sb-screen-summary__interval-row",
    cell: "th, td"
  });
  expect(compact.headerFirstTextLeft ?? 0).toBeGreaterThanOrEqual(compact.tableLeft + 6);
  expect(compact.rowFirstTextLeft ?? 0).toBeGreaterThanOrEqual(compact.tableLeft + 6);
  expect(compact.rowLastTextRight ?? 0).toBeLessThanOrEqual(compact.tableRight - 6);
  expect(compact.headerFirstCellLeft).toBe(compact.rowFirstCellLeft);
  expect(compact.headerLastCellRight).toBe(compact.rowLastCellRight);

  const compactHeader = await intervalTable
    .locator("thead th")
    .first()
    .evaluate((element) => {
      const style = getComputedStyle(element);
      return {
        fill: style.backgroundColor,
        color: style.color,
        height: element.getBoundingClientRect().height
      };
    });
  expect(compactHeader.fill).toBe("rgba(0, 0, 0, 0)");
  expect(compactHeader.color).toBe(textSecondary);
  expect(compactHeader.height).toBeLessThan(40);

  // Wide L04 zone table at 1440 px: 16 px edge inset, header band the accent.
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=summary&fixture=default");
  const zoneTable = page.locator("sb-screen-summary .sb-screen-summary__wide-zone-table");
  await expect(zoneTable).toBeVisible();
  const wide = await measureTableEdges(page, {
    table: ".sb-screen-summary__wide-zone-table",
    headerCell: "thead th",
    row: "tbody tr",
    cell: "th, td"
  });
  expect(wide.headerFirstTextLeft ?? 0).toBeGreaterThanOrEqual(wide.tableLeft + 12);
  expect(wide.rowFirstTextLeft ?? 0).toBeGreaterThanOrEqual(wide.tableLeft + 12);
  expect(wide.headerLastTextRight ?? 0).toBeLessThanOrEqual(wide.tableRight - 12);
  expect(wide.rowLastTextRight ?? 0).toBeLessThanOrEqual(wide.tableRight - 12);
  expect(wide.headerFirstCellLeft).toBe(wide.rowFirstCellLeft);
  expect(wide.headerLastCellRight).toBe(wide.rowLastCellRight);

  const zoneHeader = await zoneTable
    .locator("thead th")
    .first()
    .evaluate((element) => {
      const style = getComputedStyle(element);
      return {
        fill: style.backgroundColor,
        color: style.color,
        height: element.getBoundingClientRect().height
      };
    });
  expect(zoneHeader.fill).toBe(brand);
  expect(zoneHeader.color).toBe(onBrand);
  expect(zoneHeader.height).toBeGreaterThanOrEqual(39.5);
  expect(zoneHeader.height).toBeLessThanOrEqual(40.5);
  const rowFill = await zoneTable
    .locator("tbody tr")
    .first()
    .locator("td")
    .last()
    .evaluate((element) => getComputedStyle(element).backgroundColor);
  expect(rowFill).not.toBe(zoneHeader.fill);

  // Wide interval table (#347): the same 40 px band, the same 16 px edges as
  // the zone table above it, and the numeric headers right-aligned over their
  // values (style-guide §19).
  const wideInterval = await measureTableEdges(page, {
    table: ".sb-screen-summary__interval-table",
    headerCell: "thead th",
    row: ".sb-screen-summary__interval-row",
    cell: "th, td"
  });
  expect(wideInterval.headerFirstTextLeft ?? 0).toBeGreaterThanOrEqual(
    wideInterval.tableLeft + 12
  );
  expect(wideInterval.rowFirstTextLeft ?? 0).toBeGreaterThanOrEqual(wideInterval.tableLeft + 12);
  expect(wideInterval.headerLastTextRight ?? 0).toBeLessThanOrEqual(
    wideInterval.tableRight - 12
  );
  expect(wideInterval.rowLastTextRight ?? 0).toBeLessThanOrEqual(wideInterval.tableRight - 12);
  expect(wideInterval.headerFirstCellLeft).toBe(wideInterval.rowFirstCellLeft);
  expect(wideInterval.headerLastCellRight).toBe(wideInterval.rowLastCellRight);
  // Both tables of the page start on the same inset (ZONE and BLOCK line up).
  expect(wideInterval.tableLeft).toBeCloseTo(wide.tableLeft, 0);
  expect(wideInterval.headerFirstTextLeft ?? 0).toBeCloseTo(wide.headerFirstTextLeft ?? 0, 0);

  const intervalHeader = await intervalTable
    .locator("thead th")
    .first()
    .evaluate((element) => {
      const style = getComputedStyle(element);
      return {
        fill: style.backgroundColor,
        color: style.color,
        height: element.getBoundingClientRect().height
      };
    });
  expect(intervalHeader.fill).toBe(zoneHeader.fill);
  expect(intervalHeader.fill).toBe(brand);
  expect(intervalHeader.color).toBe(onBrand);
  expect(intervalHeader.height).toBeGreaterThanOrEqual(39.5);
  expect(intervalHeader.height).toBeLessThanOrEqual(40.5);
  const intervalRowFill = await intervalTable
    .locator(".sb-screen-summary__interval-row")
    .first()
    .locator("td")
    .last()
    .evaluate((element) => getComputedStyle(element).backgroundColor);
  expect(intervalRowFill).not.toBe(intervalHeader.fill);

  const alignment = await page.evaluate(() => {
    const table = document.querySelector("sb-screen-summary .sb-screen-summary__interval-table");
    const row = document.querySelector(
      "sb-screen-summary .sb-screen-summary__interval-row"
    );
    if (table === null || row === null) throw new Error("interval table missing");
    const textRight = (cell: Element): number => {
      const range = document.createRange();
      range.selectNodeContents(cell);
      return range.getBoundingClientRect().right;
    };
    const headers = Array.from(table.querySelectorAll("thead th"));
    return ["duration", "targetW", "avgW", "avgCadence", "avgHr"].map((key) => {
      const header = headers.find((node) => node.getAttribute("data-column") === key);
      const cell = row.querySelector(`[data-column="${key}"]`);
      if (header === undefined || cell === null) throw new Error(`interval column ${key} missing`);
      return {
        column: key,
        align: getComputedStyle(header).textAlign,
        headerRight: textRight(header),
        cellRight: textRight(cell)
      };
    });
  });
  for (const column of alignment) {
    expect(["right", "end"], column.column).toContain(column.align);
    expect(Math.abs(column.headerRight - column.cellRight), column.column).toBeLessThanOrEqual(1.5);
  }

  // Live switch to the phone: the band leaves the same thead (#347).
  await page.setViewportSize({ width: 390, height: 900 });
  await expect
    .poll(async () =>
      page
        .locator("sb-screen-summary .sb-screen-summary__interval-table thead")
        .evaluate((element) => getComputedStyle(element.querySelector("th") ?? element).backgroundColor)
    )
    .toBe("rgba(0, 0, 0, 0)");

  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("summary ISSUE-259/260/347", violations)).toEqual([]);
  expect(errors).toEqual([]);
});

test("the heart-rate zone block mirrors the power zones — bar, key, 44 px rows, wide table (issue 548)", async ({
  page
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));

  // Compact past ride at 390: the HR block sits directly after the power zones.
  await page.setViewportSize(PHONE);
  await page.goto("/?route=history&fixture=default");
  const historyRow = page.locator("sb-screen-history .sb-screen-history__row").first();
  await historyRow.waitFor({ state: "visible" });
  await historyRow.click();
  const screen = page.locator(SCREEN);
  await expect(screen).toHaveAttribute("data-mode", "historical");

  const order = await screen
    .locator(".sb-screen-summary__body")
    .evaluate((node) => [...node.children].map((child) => child.className.split(/\s+/)[0] ?? ""));
  expect(order.indexOf("sb-screen-summary__hr-zones")).toBe(
    order.indexOf("sb-screen-summary__zones") + 1
  );

  const block = screen.locator(".sb-screen-summary__hr-zones");
  await expect(block).toHaveClass(/sb-screen-summary__zone-block/);
  await expect(block.locator("sb-section-label")).toHaveText("Time in heart-rate zones");

  // Static stacked bar: five h1 … h5 segments, 2 px gaps, none under 2 px,
  // the widest segment the 07:00 band (h3).
  const bar = block.locator("sb-zone-progress-bar");
  await expect(bar).toHaveAttribute("data-state", "static");
  const boxes = await bar.locator(".sb-zone-progress-bar__segment").evaluateAll((nodes) =>
    nodes.map((node) => {
      const rect = node.getBoundingClientRect();
      return { zone: node.getAttribute("data-zone") ?? "", x: rect.x, width: rect.width };
    })
  );
  expect(boxes.map((box) => box.zone)).toEqual(["h1", "h2", "h3", "h4", "h5"]);
  for (const box of boxes) {
    expect(box.width, `${box.zone} width`).toBeGreaterThanOrEqual(2 - 0.05);
  }
  for (let i = 1; i < boxes.length; i += 1) {
    const previous = boxes[i - 1];
    const current = boxes[i];
    if (previous === undefined || current === undefined) continue;
    const gap = current.x - (previous.x + previous.width);
    expect(Math.abs(gap - 2), `gap before ${current.zone}`).toBeLessThanOrEqual(0.1);
  }
  expect(boxes[2]?.width ?? 0).toBe(Math.max(...boxes.map((box) => box.width)));

  // Legend key: band tag + percent range, swatches on the own HR ramp.
  await expect(block.locator("sb-zone-legend-item")).toHaveCount(5);
  await expect(block.locator("sb-zone-legend-item .sb-zone-legend-item__label")).toHaveText([
    "Z1 50–60 %",
    "Z2 60–70 %",
    "Z3 70–80 %",
    "Z4 80–90 %",
    "Z5 90–100 %"
  ]);
  const hrColors = await block
    .locator("sb-zone-legend-item .sb-zone-legend-item__swatch")
    .evaluateAll((nodes) => nodes.map((node) => getComputedStyle(node).backgroundColor));
  const expectedHr = await Promise.all(
    ["--zone-h1", "--zone-h2", "--zone-h3", "--zone-h4", "--zone-h5"].map((token) =>
      tokenColor(page, token)
    )
  );
  expect(hrColors).toEqual(expectedHr);
  // Never the power-zone palette.
  expect(hrColors).not.toContain(await tokenColor(page, "--zone-z3"));

  // Phone table: the same 44 px ZoneRow, two-line band label, time, share.
  const rows = block.locator("sb-zone-row");
  await expect(rows).toHaveCount(5);
  await expect(block.locator("sb-zone-row .sb-zone-row__name")).toHaveText([
    "Z1 50–60 %",
    "Z2 60–70 %",
    "Z3 70–80 %",
    "Z4 80–90 %",
    "Z5 90–100 %"
  ]);
  await expect(block.locator("sb-zone-row .sb-zone-row__range")).toHaveText([
    "93–111 bpm",
    "111–130 bpm",
    "130–148 bpm",
    "148–167 bpm",
    "167–185 bpm"
  ]);
  await expect(block.locator("sb-zone-row .sb-zone-row__time")).toHaveText([
    "02:00",
    "05:00",
    "07:00",
    "04:00",
    "01:00"
  ]);
  await expect(block.locator("sb-zone-row .sb-zone-row__pct")).toHaveText([
    "11 %",
    "26 %",
    "37 %",
    "21 %",
    "5 %"
  ]);
  const heights = await rows.evaluateAll((nodes) =>
    nodes.map((node) => node.getBoundingClientRect().height)
  );
  for (const height of heights) {
    expect(height).toBeGreaterThanOrEqual(43.5);
  }
  const violations = await collectLayoutViolations(page);
  expect(violations, formatViolations("hr-zones compact", violations)).toEqual([]);

  // Laptop at 1440: the four-column BAND / BPM / TIME / SHARE table, 40 px
  // header band, 36 px rows, 16 px edges on BAND and SHARE.
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=history&fixture=default");
  const wideRow = page.locator("sb-screen-history .sb-screen-history__wide-row").first();
  await wideRow.waitFor({ state: "visible" });
  await wideRow.click();
  await expect(screen).toHaveAttribute("data-mode", "historical");
  const table = screen.locator(".sb-screen-summary__wide-hr-zone-table");
  await expect(table).toBeVisible();
  await expect(table.locator("thead th")).toHaveText(["Band", "Bpm", "Time", "Share"]);
  expect(
    await table.locator("thead th").first().evaluate((node) => getComputedStyle(node).textTransform)
  ).toBe("uppercase");
  await expect(table.locator("tbody tr")).toHaveCount(5);
  await expect(table.locator("tbody tr").first().locator("th, td")).toHaveText([
    "Z1 50–60 %",
    "93–111 bpm",
    "02:00",
    "11 %"
  ]);
  const edges = await measureTableEdges(page, {
    table: ".sb-screen-summary__wide-hr-zone-table",
    headerCell: "thead th",
    row: "tbody tr",
    cell: "th, td"
  });
  expect(edges.headerFirstTextLeft ?? 0).toBeGreaterThanOrEqual(edges.tableLeft + 12);
  expect(edges.rowFirstTextLeft ?? 0).toBeGreaterThanOrEqual(edges.tableLeft + 12);
  expect(edges.rowLastTextRight ?? 0).toBeLessThanOrEqual(edges.tableRight - 12);
  const header = await table
    .locator("thead th")
    .first()
    .evaluate((element) => ({
      height: element.getBoundingClientRect().height,
      fill: getComputedStyle(element).backgroundColor
    }));
  expect(header.height).toBeGreaterThanOrEqual(39.5);
  expect(header.height).toBeLessThanOrEqual(40.5);
  expect(header.fill).toBe(await tokenColor(page, "--color-accent-brand"));
  const rowHeight = await table
    .locator("tbody tr")
    .first()
    .evaluate((element) => element.getBoundingClientRect().height);
  expect(rowHeight).toBeGreaterThanOrEqual(35.5);
  expect(rowHeight).toBeLessThanOrEqual(36.5);
  const wideViolations = await collectLayoutViolations(page);
  expect(wideViolations, formatViolations("hr-zones wide", wideViolations)).toEqual([]);
  expect(errors).toEqual([]);
});

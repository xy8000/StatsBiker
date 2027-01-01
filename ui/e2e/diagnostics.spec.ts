// UI-45 — the diagnostics screen in the browser harness over the BUILT
// ui/dist (`?fixture=default`):
//   - compact 390: the `Diagnostics` header, the build and storage rows, the
//     five capability rows each with a dot AND a state word, the connection-log
//     entry opening the existing export (written state, Done), the
//     `Export report` bottom bar opening the format choice and the written
//     state after the save dialog answers;
//   - wide 1440: inside the LaptopShell (`Diagnostics`), the two columns, the
//     `Export JSON` / `Export text` buttons above the 44 px floor, the written
//     state, `WHAT LEAVES` and the six preview lines;
//   - the Settings Diagnostics card is the entry in both widths and back
//     returns to Settings (the NFR-63 six-width gate runs in smoke.spec.ts).
//
// Issue 738 adds the cluster-log dialog check below. The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations } from "./layout";

const PHONE = { width: 390, height: 844 } as const;
const WIDE = { width: 1440, height: 900 } as const;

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

async function assertNoViolations(page: Page, label: string): Promise<void> {
  const violations = await collectLayoutViolations(page);
  if (violations.length > 0) throw new Error(formatViolations(label, violations));
}

test("compact 390: every section renders its facts and both exports write", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=diagnostics&fixture=default");

  const screen = page.locator("sb-screen-diagnostics");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "compact");
  await expect(screen.locator("sb-screen-header-phone h1")).toHaveText("Diagnostics");

  // Build and storage rows.
  const rows = screen.locator(".sb-screen-diagnostics__build .sb-screen-diagnostics__row");
  await expect(rows).toHaveCount(5);
  await expect(rows.locator(".sb-screen-diagnostics__row-label")).toHaveText([
    "Build version",
    "Schema version",
    "Database",
    "Free space",
    "Library"
  ]);
  await expect(rows.locator(".sb-screen-diagnostics__row-value")).toHaveText([
    "0.1.17",
    "28",
    "412 MB",
    "1.6 GB",
    "47 rides · 5 templates"
  ]);

  // Capability matrix: a dot AND a state word on every row.
  const caps = screen.locator(".sb-screen-diagnostics__cap");
  await expect(caps).toHaveCount(5);
  await expect(caps.locator(".sb-screen-diagnostics__cap-state")).toHaveText([
    "Available",
    "Not on this device",
    "Not on this device",
    "Allowed",
    "Allowed"
  ]);
  for (let index = 0; index < 5; index += 1) {
    const dot = caps.nth(index).locator(".sb-screen-diagnostics__dot");
    await expect(dot).toBeVisible();
    const box = await dot.boundingBox();
    if (box === null) throw new Error("a capability dot has no box");
    expect(Math.round(box.width)).toBeGreaterThanOrEqual(6);
    expect(Math.round(box.height)).toBeGreaterThanOrEqual(6);
  }

  // The log rows: sync summary and the connection-log entry.
  const entry = screen.locator("button.sb-screen-diagnostics__log-row");
  await expect(entry).toBeEnabled();
  await expect(entry.locator(".sb-screen-diagnostics__row-value")).toHaveText(
    "14 entries · last ride 2026-12-16"
  );

  // The connection-log entry opens the existing export dialog.
  await entry.click();
  const logShell = page.locator("sb-dialog-shell.sb-screen-diagnostics__log-shell");
  await expect(logShell).toBeVisible();
  await expect(logShell.locator("sb-dialog-form")).toHaveAttribute("title", "Connection log");
  await logShell.locator('.sb-screen-diagnostics__export-option[data-format="json"]').click();
  await expect(logShell.locator(".sb-screen-diagnostics__export-file")).toHaveText(
    "2026-12-16_1800_connection-log.json"
  );
  await expect(logShell.locator(".sb-screen-diagnostics__export-meta")).toHaveText(
    "2 KB · 14 entries"
  );
  await logShell.locator(".sb-dialog-form__actions sb-button-primary").click();
  await expect(page.locator("sb-dialog-shell.sb-screen-diagnostics__log-shell")).toHaveCount(0);

  // The compact bottom bar opens the format choice; JSON writes the report.
  const bar = screen.locator("sb-bottom-bar-two-action");
  await expect(bar.locator(".sb-bottom-bar__slot--primary")).toHaveText("Export report");
  await bar.locator(".sb-bottom-bar__slot--primary").click();
  const sheet = page.locator("sb-dialog-shell.sb-screen-diagnostics__sheet");
  await expect(sheet).toBeVisible();
  await expect(sheet.locator(".sb-screen-diagnostics__sheet-title")).toHaveText("Export report");
  await sheet.locator('.sb-screen-diagnostics__export-option[data-format="json"]').click();
  await expect(page.locator("sb-dialog-shell.sb-screen-diagnostics__sheet")).toHaveCount(0);
  const written = screen.locator(".sb-screen-diagnostics__written");
  await expect(written).toBeVisible();
  await expect(written).toContainText("Written 2026-12-16_1805_diagnostics.json");
  await expect(written).toContainText("2 KB");

  await assertNoViolations(page, "diagnostics compact 390");
  expect(errors).toEqual([]);
});

test("wide 1440: the two columns, the 44 px export buttons and the preview", async ({ page }) => {
  const errors = watchErrors(page);
  await page.setViewportSize(WIDE);
  await page.goto("/?route=diagnostics&fixture=default");

  const screen = page.locator("sb-laptop-shell sb-screen-diagnostics");
  await expect(screen).toBeVisible();
  await expect(screen).toHaveAttribute("data-layout", "wide");
  await expect(page.locator("sb-laptop-shell .sb-screen-header h1")).toHaveText("Diagnostics");
  await expect(screen.locator("sb-screen-header-phone")).toHaveCount(0);

  const left = screen.locator(".sb-screen-diagnostics__col-left");
  const right = screen.locator(".sb-screen-diagnostics__col-right");
  await expect(left.locator(".sb-screen-diagnostics__cap")).toHaveCount(5);
  await expect(right.locator(".sb-screen-diagnostics__preview-line")).toHaveCount(6);
  await expect(right.locator(".sb-screen-diagnostics__leaves-note")).toContainText(
    "Nothing is uploaded"
  );

  const exportJson = screen.locator("sb-button-primary.sb-screen-diagnostics__export-json");
  const exportText = screen.locator("sb-button-secondary.sb-screen-diagnostics__export-text");
  await expect(exportJson).toHaveAttribute("label", "Export JSON");
  await expect(exportText).toHaveAttribute("label", "Export text");
  for (const button of [exportJson, exportText]) {
    const box = await button.boundingBox();
    if (box === null) throw new Error("an export button has no box");
    expect(Math.round(box.height)).toBeGreaterThanOrEqual(44);
  }

  await exportText.click();
  const written = screen.locator(".sb-screen-diagnostics__written");
  await expect(written).toBeVisible();
  await expect(written).toContainText("Written 2026-12-16_1805_diagnostics.txt");

  await assertNoViolations(page, "diagnostics wide 1440");
  expect(errors).toEqual([]);
});

test("wide 1440 and 1200: the EXPORT block sits on the row content edge (#410)", async ({
  page
}) => {
  const errors = watchErrors(page);
  for (const expected of [
    { width: 1440, contentWidth: 528, buttonWidth: 260 },
    { width: 1200, contentWidth: 496, buttonWidth: 244 }
  ]) {
    await page.setViewportSize({ width: expected.width, height: 900 });
    await page.goto("/?route=diagnostics&fixture=default");
    const screen = page.locator("sb-laptop-shell sb-screen-diagnostics");
    await expect(screen).toHaveAttribute("data-layout", "wide");

    const metrics = await screen.evaluate((element) => {
      const box = (selector: string) => {
        const node = element.querySelector(selector);
        if (node === null) throw new Error(`missing ${selector}`);
        const rect = node.getBoundingClientRect();
        return { left: rect.left, right: rect.right, width: rect.width, height: rect.height };
      };
      const styled = (selector: string) => {
        const node = element.querySelector(selector);
        if (node === null) throw new Error(`missing ${selector}`);
        const style = getComputedStyle(node);
        return { fontSize: style.fontSize, fontWeight: style.fontWeight };
      };
      return {
        label: box(".sb-screen-diagnostics__col-right .sb-screen-diagnostics__row-label"),
        value: box(".sb-screen-diagnostics__col-right .sb-screen-diagnostics__row-value"),
        json: box("sb-button-primary.sb-screen-diagnostics__export-json"),
        text: box("sb-button-secondary.sb-screen-diagnostics__export-text"),
        jsonType: styled("sb-button-primary.sb-screen-diagnostics__export-json"),
        textType: styled("sb-button-secondary.sb-screen-diagnostics__export-text"),
        overflow: document.documentElement.scrollWidth - window.innerWidth
      };
    });

    // The EXPORT block sits in the row content box: `Export JSON` starts on the
    // label edge, `Export text` closes on the value edge.
    const content = metrics.value.right - metrics.label.left;
    expect(Math.abs(content - expected.contentWidth)).toBeLessThanOrEqual(1);
    expect(Math.abs(metrics.json.left - metrics.label.left)).toBeLessThanOrEqual(1);
    expect(Math.abs(metrics.text.right - metrics.value.right)).toBeLessThanOrEqual(1);
    // The two buttons share that box evenly (gap space.2 = 8).
    expect(Math.abs(metrics.json.width - expected.buttonWidth)).toBeLessThanOrEqual(1);
    expect(Math.abs(metrics.text.width - expected.buttonWidth)).toBeLessThanOrEqual(1);
    expect(Math.abs(metrics.json.width - metrics.text.width)).toBeLessThanOrEqual(1);
    // 44 px floor (density.target.min), label type.body.small 13/600.
    for (const button of [metrics.json, metrics.text]) {
      expect(Math.round(button.height)).toBe(44);
    }
    for (const type of [metrics.jsonType, metrics.textType]) {
      expect(type.fontSize).toBe("13px");
      expect(Number(type.fontWeight)).toBeGreaterThanOrEqual(600);
    }
    expect(metrics.overflow).toBeLessThanOrEqual(0);
  }
  expect(errors).toEqual([]);
});

test("the Settings Diagnostics card opens the screen in both widths and back returns to Settings", async ({
  page
}) => {
  const errors = watchErrors(page);

  await page.setViewportSize(PHONE);
  await page.goto("/?route=settings&fixture=default");
  const compactRow = page.locator(".sb-screen-settings__diagnostics");
  await expect(compactRow).toBeVisible();
  await expect(compactRow).toHaveAttribute("action", "openDiagnostics");
  await compactRow.click();
  const compact = page.locator("sb-screen-diagnostics");
  await expect(compact).toBeVisible();
  await expect(compact.locator("sb-screen-header-phone h1")).toHaveText("Diagnostics");
  await compact.locator("sb-screen-header-phone .sb-screen-header-phone__back").click();
  await expect(page.locator("sb-screen-settings")).toBeVisible();

  await page.setViewportSize(WIDE);
  await page.goto("/?route=settings&fixture=default");
  await page.locator(".sb-screen-settings__diagnostics").click();
  const wide = page.locator("sb-laptop-shell sb-screen-diagnostics");
  await expect(wide).toBeVisible();
  await expect(page.locator("sb-laptop-shell .sb-screen-header h1")).toHaveText("Diagnostics");
  await expect(
    page.locator("sb-laptop-shell .sb-nav-rail__button[data-item='settings']")
  ).toHaveAttribute("aria-current", "page");
  await page.locator("sb-laptop-shell .sb-screen-header__back").click();
  await expect(page.locator("sb-laptop-shell sb-screen-settings")).toBeVisible();

  expect(errors).toEqual([]);
});

// Issue 738: the cluster-log dialog at 390 px prints the fixture entries
// exactly (one line per entry, newest first), wraps without horizontal
// overflow and closes with the single Close button.
test("compact 390: the cluster log dialog lists the fixture entries without overflow", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=diagnostics&fixture=default");

  const screen = page.locator("sb-screen-diagnostics");
  await expect(screen).toBeVisible();
  await screen.locator('[data-kind="clusterLog"]').click();

  const shell = screen.locator(".sb-screen-diagnostics__cluster-log-shell");
  await expect(shell).toBeVisible();
  const lines = shell.locator(".sb-screen-diagnostics__cluster-log-line");
  await expect(lines).toHaveCount(3);
  await expect(lines.nth(0)).toHaveText(/^\d{2}:\d{2}:\d{2} · sync · Pixel 8 · synced$/);
  await expect(lines.nth(1)).toHaveText(
    /^\d{2}:\d{2}:\d{2} · pairing refused · ThinkPad · not in the trust list$/
  );
  await expect(lines.nth(2)).toHaveText(/^\d{2}:\d{2}:\d{2} · paired · Pixel 8$/);
  const overflow = await shell.evaluate((element) => {
    const list = element.querySelector(".sb-screen-diagnostics__cluster-log-list");
    if (list === null) throw new Error("missing cluster-log list");
    return list.scrollWidth - list.clientWidth;
  });
  expect(overflow).toBeLessThanOrEqual(0);
  await assertNoViolations(page, "diagnostics cluster log 390");

  await shell.locator("sb-dialog-form sb-button-primary").click();
  await expect(shell).toHaveCount(0);
  expect(errors).toEqual([]);
});

// Issue 765: at the production list size (50 entries) the dialog fits the
// padded phone band, the list scrolls inside the dialog and the notes plus
// Close stay visible and reachable.
test("compact 390: the cluster log dialog fits the screen, scrolls its list and keeps Close reachable", async ({
  page
}) => {
  const errors = watchErrors(page);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=diagnostics&fixture=default");
  const screen = page.locator("sb-screen-diagnostics");
  await screen.locator('[data-kind="clusterLog"]').click();
  const shell = screen.locator(".sb-screen-diagnostics__cluster-log-shell");
  await expect(shell).toBeVisible();
  const count = await shell.evaluate((element) => {
    const list = element.querySelector(".sb-screen-diagnostics__cluster-log-list");
    if (list === null) throw new Error("missing cluster-log list");
    for (let index = 0; index < 60; index += 1) {
      const line = document.createElement("p");
      line.className = "sb-screen-diagnostics__cluster-log-line";
      line.textContent = `16:03:${String(index % 60).padStart(2, "0")} · sync · Pixel 8 · synced`;
      list.append(line);
    }
    return list.children.length;
  });
  expect(count).toBeGreaterThan(50);

  // Card and form fit the padded viewport band; nothing escapes top or bottom.
  const bounds = await shell.evaluate((element) => {
    const form = element.querySelector("sb-dialog-form");
    const list = element.querySelector(".sb-screen-diagnostics__cluster-log-list");
    const close = element.querySelector("sb-dialog-form sb-button-primary");
    if (form === null || list === null || close === null) throw new Error("missing dialog parts");
    const formRect = form.getBoundingClientRect();
    const listRect = list.getBoundingClientRect();
    const closeRect = close.getBoundingClientRect();
    const style = getComputedStyle(list);
    return {
      formTop: formRect.top,
      formBottom: formRect.bottom,
      listTop: listRect.top,
      listBottom: listRect.bottom,
      listScrollHeight: list.scrollHeight,
      listClientHeight: list.clientHeight,
      listOverflowY: style.overflowY,
      closeTop: closeRect.top,
      closeBottom: closeRect.bottom,
      innerHeight: window.innerHeight
    };
  });
  expect(bounds.formTop).toBeGreaterThanOrEqual(16);
  expect(bounds.formBottom).toBeLessThanOrEqual(bounds.innerHeight - 16);
  expect(bounds.listOverflowY).toBe("auto");
  expect(bounds.listScrollHeight).toBeGreaterThan(bounds.listClientHeight);
  expect(bounds.closeTop).toBeGreaterThanOrEqual(bounds.listBottom);
  expect(bounds.closeBottom).toBeLessThanOrEqual(bounds.innerHeight - 16);

  // The last line is reachable inside the list scroll port and the notes stay visible.
  const scrolled = await shell.evaluate((element) => {
    const list = element.querySelector(".sb-screen-diagnostics__cluster-log-list");
    if (list === null) throw new Error("missing cluster-log list");
    list.scrollTop = list.scrollHeight;
    const last = list.lastElementChild;
    if (last === null) throw new Error("empty list");
    const listRect = list.getBoundingClientRect();
    const lastRect = last.getBoundingClientRect();
    const restart = element.querySelector(".sb-screen-diagnostics__cluster-log-restart");
    const close = element.querySelector("sb-dialog-form sb-button-primary");
    if (restart === null || close === null) throw new Error("missing dialog footer");
    return {
      lastBottom: lastRect.bottom,
      listBottom: listRect.bottom,
      listTop: listRect.top,
      restartTop: restart.getBoundingClientRect().top,
      closeBottom: close.getBoundingClientRect().bottom,
      innerHeight: window.innerHeight
    };
  });
  expect(scrolled.lastBottom).toBeLessThanOrEqual(scrolled.listBottom + 1);
  expect(scrolled.lastBottom).toBeGreaterThanOrEqual(scrolled.listTop);
  expect(scrolled.restartTop).toBeGreaterThanOrEqual(scrolled.listBottom);
  expect(scrolled.closeBottom).toBeLessThanOrEqual(scrolled.innerHeight - 16);

  await assertNoViolations(page, "diagnostics cluster log 60 entries 390");
  await shell.locator("sb-dialog-form sb-button-primary").click();
  await expect(shell).toHaveCount(0);
  expect(errors).toEqual([]);
});

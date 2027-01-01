// issue 732 — long device names truncate on one line inside rows, chips and
// titles (NFR-63). The 47-character host name is written into the already
// mounted name cell inside one synchronous probe (no fixture set: the stock
// fixture proves the cell carries `.sb-name-cell` and a complete `title`, the
// probe proves the row keeps its stock height and the ellipsis is active
// rather than a silent clip). The shell's poll stays paused by the installed
// clock, so the mutated text survives the layout-violation pass.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations } from "./layout";

const LONG_NAME = "xy8000-HP-EliteBook-845-14-inch-G10-Notebook-PC";

interface Case {
  label: string;
  url: string;
  ready: string;
  width: number;
  row: string;
  name: string;
  /** The name written into the cell (default the operator's 47-char host name). */
  text?: string;
}

const CASES: Case[] = [
  {
    label: "pre-ride device row at 390 px",
    url: "/?route=preRide&fixture=default",
    ready: "sb-screen-pre-ride-check",
    width: 390,
    row: "sb-device-row",
    name: ".sb-device-row__name"
  },
  {
    label: "pre-ride device row at 1440 px",
    url: "/?route=preRide&fixture=default",
    ready: "sb-laptop-shell sb-screen-pre-ride-check",
    width: 1440,
    row: "sb-device-row",
    name: ".sb-device-row__name"
  },
  {
    label: "cluster phone this-device row at 390 px",
    url: "/?route=cluster&fixture=cluster",
    ready: ".sb-screen-cluster",
    width: 390,
    row: "sb-cluster-row-phone",
    name: ".sb-cluster-row-phone__name"
  },
  {
    label: "cluster phone remembered row at 390 px",
    url: "/?route=cluster&fixture=cluster",
    ready: ".sb-screen-cluster",
    width: 390,
    row: ".sb-screen-cluster__remembered",
    name: ".sb-screen-cluster__remembered-name"
  },
  {
    label: "cluster phone lease row at 390 px",
    url: "/?route=cluster&fixture=cluster",
    ready: ".sb-screen-cluster",
    width: 390,
    row: ".sb-screen-cluster__lease-row",
    name: ".sb-screen-cluster__lease-name"
  },
  {
    label: "cluster wide row at 1200 px",
    url: "/?route=cluster&fixture=cluster",
    ready: "sb-laptop-shell .sb-screen-cluster",
    width: 1200,
    row: "sb-cluster-row-wide",
    name: ".sb-cluster-row-wide__name-text"
  },
  {
    label: "cluster wide row at 1440 px",
    url: "/?route=cluster&fixture=cluster",
    ready: "sb-laptop-shell .sb-screen-cluster",
    width: 1440,
    row: "sb-cluster-row-wide",
    name: ".sb-cluster-row-wide__name-text"
  },
  {
    label: "cluster wide lease row at 1440 px",
    url: "/?route=cluster&fixture=cluster",
    ready: "sb-laptop-shell .sb-screen-cluster",
    width: 1440,
    row: ".sb-screen-cluster__lease-row",
    name: ".sb-screen-cluster__lease-name"
  },
  {
    label: "devices row at 1200 px",
    url: "/?route=devices&fixture=default",
    ready: "sb-laptop-shell sb-screen-devices",
    width: 1200,
    row: ".sb-screen-devices__row",
    name: ".sb-screen-devices__device-name"
  },
  {
    label: "devices row at 1440 px",
    url: "/?route=devices&fixture=default",
    ready: "sb-laptop-shell sb-screen-devices",
    width: 1440,
    row: ".sb-screen-devices__row",
    name: ".sb-screen-devices__device-name"
  },
  {
    label: "pair scan tile at 390 px",
    url: "/?route=pair&fixture=default",
    ready: "sb-screen-pair",
    width: 390,
    row: ".sb-screen-pair__device",
    name: ".sb-list-tile__title"
  },
  {
    label: "pair connected row at 390 px",
    url: "/?route=pair&fixture=default",
    ready: "sb-screen-pair",
    width: 390,
    row: "sb-device-row",
    name: ".sb-device-row__name"
  },
  {
    label: "home device tile at 390 px",
    url: "/?route=home&fixture=default",
    ready: "sb-screen-home",
    width: 390,
    row: ".sb-screen-home__device",
    name: ".sb-list-tile__title"
  },
  {
    label: "summary device chip at 390 px",
    url: "/?route=summary&fixture=default",
    ready: "sb-screen-summary",
    width: 390,
    row: "sb-device-chip",
    name: ".sb-device-chip__label",
    // The chip label is `role · name`; a 12/400 `role · 47 chars` line still
    // fits the 358 px card, so the chip needs the role prefix twice to prove
    // the ellipsis.
    text: `Trainer · ${LONG_NAME} · ${LONG_NAME}`
  }
];

interface Probe {
  stockHeight: number;
  longHeight: number;
  nameStockHeight: number;
  nameLongHeight: number;
  ellipsis: string;
  overflow: boolean;
  titleMatchesText: boolean;
  titleAfter: string | null;
  noOverflowX: boolean;
}

async function probe(
  page: Page,
  rowSelector: string,
  nameSelector: string,
  long: string
): Promise<Probe> {
  return page.evaluate(
    ({ rowSelector, nameSelector, long }) => {
      const row = document.querySelector(rowSelector);
      const name = row?.querySelector(nameSelector);
      if (!(row instanceof HTMLElement) || !(name instanceof HTMLElement)) {
        throw new Error(`missing ${rowSelector} / ${nameSelector}`);
      }
      const stockHeight = row.getBoundingClientRect().height;
      const nameStockHeight = name.getBoundingClientRect().height;
      const titleMatchesText = name.getAttribute("title") === name.textContent;
      name.textContent = long;
      name.setAttribute("title", long);
      return {
        stockHeight: Math.round(stockHeight),
        longHeight: Math.round(row.getBoundingClientRect().height),
        nameStockHeight: Math.round(nameStockHeight),
        nameLongHeight: Math.round(name.getBoundingClientRect().height),
        ellipsis: getComputedStyle(name).textOverflow,
        overflow: name.scrollWidth > name.clientWidth,
        titleMatchesText,
        titleAfter: name.getAttribute("title"),
        noOverflowX: document.documentElement.scrollWidth === window.innerWidth
      };
    },
    { rowSelector, nameSelector, long }
  );
}

test("long device names truncate on one line and keep the row height (issue 732)", async ({
  page
}) => {
  for (const entry of CASES) {
    await page.setViewportSize({ width: entry.width, height: 900 });
    await page.clock.install();
    await page.goto(entry.url);
    await expect(page.locator(entry.ready).first()).toBeVisible();

    const text = entry.text ?? LONG_NAME;
    const result = await probe(page, entry.row, entry.name, text);
    expect(result.titleMatchesText, `${entry.label}: title carries the full name`).toBe(true);
    expect(result.ellipsis, `${entry.label}: ellipsis`).toBe("ellipsis");
    expect(result.overflow, `${entry.label}: name overflows its box`).toBe(true);
    expect(result.longHeight, `${entry.label}: row height`).toBe(result.stockHeight);
    expect(result.nameLongHeight, `${entry.label}: name stays one line`).toBe(
      result.nameStockHeight
    );
    expect(result.titleAfter, `${entry.label}: title after`).toBe(text);
    expect(result.noOverflowX, `${entry.label}: no horizontal page overflow`).toBe(true);
    expect(await collectLayoutViolations(page), `${entry.label}: layout`).toEqual([]);
  }
});

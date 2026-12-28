// cmp / stat-trio DOM tests (UI-12): three cells in fixed order, the nine
// overridable texts with their catalogue defaults, the cleared-line hiding,
// attribute / property reflection and the stylesheet contract (three equal
// cells, 32/600 values, tabular figures).

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { statTrioFixture } from "../../tests/fixtures/stat-trio";
import { t } from "../copy/strings";
import { StatTrio } from "./StatTrio";

const css = stripComments(readCss("src/components/StatTrio.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): StatTrio {
  const el = document.createElement("sb-stat-trio") as StatTrio;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("StatTrio rendering", () => {
  it("treats a null cell text as empty and hides that line", async () => {
    const el = create(statTrioFixture);
    await flush();

    el.cell1Value = null as unknown as string;
    await flush();
    expect(el.cell1Value).toBe("");
    expect(
      el.querySelector<HTMLElement>('.sb-stat-trio__cell[data-cell="1"] .sb-stat-trio__value')
        ?.hidden
    ).toBe(true);
  });

  it("renders three cells with label, value and sub each, in order", async () => {
    const el = create(statTrioFixture);
    await flush();

    expect(el.classList.contains("sb-stat-trio")).toBe(true);
    const cells = [...el.children];
    expect(cells.map((cell) => cell.getAttribute("data-cell"))).toEqual(["0", "1", "2"]);
    expect(cells.map((cell) => cell.querySelector(".sb-stat-trio__label")?.textContent)).toEqual([
      "HEART RATE",
      "CADENCE",
      "INTERVAL LEFT"
    ]);
    expect(cells.map((cell) => cell.querySelector(".sb-stat-trio__value")?.textContent)).toEqual([
      "142",
      "87",
      "06:30"
    ]);
    expect(cells.map((cell) => cell.querySelector(".sb-stat-trio__sub")?.textContent)).toEqual([
      "bpm",
      "rpm",
      "of 12:00"
    ]);
  });

  it("defaults the nine texts to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.querySelector('[data-cell="0"] .sb-stat-trio__label')?.textContent).toBe(
      t("components.statTrio.cell0.label")
    );
    expect(el.querySelector('[data-cell="0"] .sb-stat-trio__value')?.textContent).toBe(
      t("components.statTrio.cell0.value")
    );
    expect(el.querySelector('[data-cell="0"] .sb-stat-trio__sub')?.textContent).toBe(
      t("components.statTrio.cell0.sub")
    );
    expect(el.querySelector('[data-cell="1"] .sb-stat-trio__value')?.textContent).toBe(
      t("components.statTrio.cell1.value")
    );
    expect(el.querySelector('[data-cell="2"] .sb-stat-trio__sub')?.textContent).toBe(
      t("components.statTrio.cell2.sub")
    );
  });

  it("hides only the cleared line of a cell (N.A. value keeps its label)", async () => {
    const el = create({ ...statTrioFixture, cell0Value: "", cell0Sub: "" });
    await flush();

    const cell = el.querySelector('[data-cell="0"]');
    expect(cell?.querySelector<HTMLElement>(".sb-stat-trio__label")?.hidden).toBe(false);
    expect(cell?.querySelector<HTMLElement>(".sb-stat-trio__value")?.hidden).toBe(true);
    expect(cell?.querySelector<HTMLElement>(".sb-stat-trio__sub")?.hidden).toBe(true);
    expect(el.querySelectorAll(".sb-stat-trio__cell")).toHaveLength(3);
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(statTrioFixture);
    await flush();

    expect(el.getAttribute("cell-0-value")).toBe("142");
    expect(el.getAttribute("cell-2-sub")).toBe("of 12:00");

    el.setAttribute("cell-1-value", "N.A.");
    await flush();
    expect(el.cell1Value).toBe("N.A.");
    expect(el.querySelector('[data-cell="1"] .sb-stat-trio__value')?.textContent).toBe("N.A.");
  });

  it("reads all nine cell getters back from the fixture props", async () => {
    const el = create(statTrioFixture);
    await flush();

    expect([
      el.cell0Label,
      el.cell0Value,
      el.cell0Sub,
      el.cell1Label,
      el.cell1Value,
      el.cell1Sub,
      el.cell2Label,
      el.cell2Value,
      el.cell2Sub
    ]).toEqual([
      statTrioFixture.cell0Label,
      statTrioFixture.cell0Value,
      statTrioFixture.cell0Sub,
      statTrioFixture.cell1Label,
      statTrioFixture.cell1Value,
      statTrioFixture.cell1Sub,
      statTrioFixture.cell2Label,
      statTrioFixture.cell2Value,
      statTrioFixture.cell2Sub
    ]);
  });
});

describe("StatTrio stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and lays out three equal cells", () => {
    expect(css).toContain("--color-text-primary");
    expect(css).toContain("--color-text-secondary");
    expect(css).toContain("grid-template-columns: repeat(3, minmax(0, 1fr))");
    expect(css).toContain("column-gap: var(--space-3)");
    expect(css).not.toContain("@media");
  });

  it("draws the 32/600 values with tabular figures and the sub at 12 px", () => {
    expect(css).toContain("font-size: var(--type-metric-medium)");
    expect(css).toContain("font-variant-numeric: tabular-nums");
    expect(css).toContain("font-size: var(--type-label)");
    expect(css).toContain(".sb-stat-trio [hidden]");
  });
});

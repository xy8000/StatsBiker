// <sb-ride-header> tests (UI-12; LIVE-01 header rule, LIVE-04): the block
// name as the screen's h1, the drawn `INTERVAL n / m` sub line, the target
// label over the 32/600 target in watts, the hidden regions on empty / null
// props, attribute / property reflection and the stylesheet contract.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { t } from "../copy/strings";
import { RideHeader } from "./RideHeader";

const css = stripComments(readCss("src/ride/RideHeader.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): RideHeader {
  const el = document.createElement("sb-ride-header") as RideHeader;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("RideHeader rendering", () => {
  it("renders the block name, the interval line and the target block", async () => {
    const el = create({
      blockName: "Sweet Spot",
      blockIndex: 6,
      blockCount: 7,
      targetLabel: "TARGET · ENFORCED IN ERG",
      targetW: 203
    });
    await flush();

    expect(el.classList.contains("sb-ride-header")).toBe(true);
    const heading = el.querySelector("h1");
    expect(heading?.className).toBe("sb-ride-header__name");
    expect(heading?.textContent).toBe("Sweet Spot");
    expect(el.querySelector(".sb-ride-header__interval")?.textContent).toBe("INTERVAL 6 / 7");
    expect(el.querySelector(".sb-ride-header__target-label")?.textContent).toBe(
      "TARGET · ENFORCED IN ERG"
    );
    expect(el.querySelector(".sb-ride-header__target-value")?.textContent).toBe("203 W");
  });

  it("prints the interval word from the catalogue", async () => {
    const el = create({ blockName: "Warm-up", blockIndex: 1, blockCount: 7 });
    await flush();
    expect(el.querySelector(".sb-ride-header__interval")?.textContent).toBe(
      `${t("components.rideHeader.interval")} 1 / 7`
    );
  });

  it("hides the target block without a target (free ride) and the interval without an index", async () => {
    const el = create({ blockName: "Free ride" });
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-ride-header__target-label")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-ride-header__target-value")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-ride-header__interval")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-ride-header__name")?.hidden).toBe(false);

    el.blockIndex = 2;
    el.blockCount = 7;
    el.targetW = 180;
    el.targetLabel = "TARGET · NOT ENFORCED";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-ride-header__interval")?.hidden).toBe(false);
    expect(el.querySelector(".sb-ride-header__target-value")?.textContent).toBe("180 W");
  });

  it("renders nothing of its own before any prop is set", async () => {
    const el = create();
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-ride-header__name")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-ride-header__interval")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-ride-header__target-label")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-ride-header__target-value")?.hidden).toBe(true);
    expect(el.intervalText).toBe("");
    expect(el.targetText).toBe("");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ blockName: "Sweet Spot", blockIndex: 6, blockCount: 7, targetW: 203 });
    await flush();

    expect(el.getAttribute("block-name")).toBe("Sweet Spot");
    expect(el.getAttribute("block-index")).toBe("6");
    expect(el.getAttribute("block-count")).toBe("7");
    expect(el.getAttribute("target-w")).toBe("203");

    el.setAttribute("block-name", "Cool-down");
    el.setAttribute("block-index", "7");
    el.setAttribute("target-w", "90");
    await flush();
    expect(el.blockName).toBe("Cool-down");
    expect(el.blockIndex).toBe(7);
    expect(el.targetW).toBe(90);
    expect(el.querySelector("h1")?.textContent).toBe("Cool-down");
    expect(el.querySelector(".sb-ride-header__target-value")?.textContent).toBe("90 W");
  });

  it("clears a numeric prop to null and drops its attribute", async () => {
    const el = create({ targetW: 203, blockIndex: 6 });
    await flush();

    el.targetW = null;
    el.blockIndex = null;
    await flush();
    expect(el.targetW).toBeNull();
    expect(el.blockIndex).toBeNull();
    expect(el.hasAttribute("target-w")).toBe(false);
    expect(el.hasAttribute("block-index")).toBe(false);
  });
});

describe("RideHeader stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("has no media query and draws the master's 48-high header box", () => {
    expect(css).not.toContain("@media");
    expect(css).toContain("min-block-size: 48px");
    expect(css).toContain(".sb-ride-header [hidden]");
  });

  it("uses the master's type steps", () => {
    expect(css).toContain("font-size: var(--type-body)");
    expect(css).toContain("font-size: var(--type-label)");
    expect(css).toContain("font-size: var(--type-caption)");
    expect(css).toContain("font-size: var(--type-metric-medium)");
    expect(css).toContain("font-variant-numeric: tabular-nums");
  });
});

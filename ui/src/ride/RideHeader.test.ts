// <sb-ride-header> tests (UI-12 + UI-13; LIVE-01 header rule, LIVE-04, WKT-29):
// the block name as the screen's h1, the drawn `INTERVAL n / m` sub line, the
// subtitle override (the free ride's `Manual resistance`), the hidden regions
// on empty / null props, attribute / property reflection and the stylesheet
// contract. The target block left this header in UI-13: the 2026-12-14 master
// and WKT-29 put the target in the band beside the ScaleStepper and the mode
// switch in the header's right-hand space (the screen composes it).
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
  it("renders the block name and the interval line in the master's title block", async () => {
    const el = create({ blockName: "Sweet Spot", blockIndex: 6, blockCount: 7 });
    await flush();

    expect(el.classList.contains("sb-ride-header")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual(["sb-ride-header__title"]);
    const heading = el.querySelector("h1");
    expect(heading?.className).toBe("sb-ride-header__name");
    expect(heading?.textContent).toBe("Sweet Spot");
    expect(el.querySelector(".sb-ride-header__interval")?.textContent).toBe("INTERVAL 6 / 7");
    // No target block in the header any more (WKT-29, 2026-12-14 master).
    expect(el.querySelector(".sb-ride-header__target")).toBeNull();
  });

  it("prints the interval word from the catalogue", async () => {
    const el = create({ blockName: "Warm-up", blockIndex: 1, blockCount: 7 });
    await flush();
    expect(el.querySelector(".sb-ride-header__interval")?.textContent).toBe(
      `${t("components.rideHeader.interval")} 1 / 7`
    );
  });

  it("hides the interval line without an index and shows a subtitle instead when given", async () => {
    const el = create({ blockName: "Free ride" });
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-ride-header__interval")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-ride-header__name")?.hidden).toBe(false);
    expect(el.subText).toBe("");

    el.subtitle = "Manual resistance";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-ride-header__interval")?.hidden).toBe(false);
    expect(el.querySelector(".sb-ride-header__interval")?.textContent).toBe("Manual resistance");

    // The subtitle wins over a computed interval and clears back to it.
    el.blockIndex = 2;
    el.blockCount = 7;
    await flush();
    expect(el.querySelector(".sb-ride-header__interval")?.textContent).toBe("Manual resistance");
    el.subtitle = "";
    await flush();
    expect(el.querySelector(".sb-ride-header__interval")?.textContent).toBe("INTERVAL 2 / 7");
  });

  it("renders nothing of its own before any prop is set", async () => {
    const el = create();
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-ride-header__name")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-ride-header__interval")?.hidden).toBe(true);
    expect(el.intervalText).toBe("");
    expect(el.subText).toBe("");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ blockName: "Sweet Spot", blockIndex: 6, blockCount: 7 });
    await flush();

    expect(el.getAttribute("block-name")).toBe("Sweet Spot");
    expect(el.getAttribute("block-index")).toBe("6");
    expect(el.getAttribute("block-count")).toBe("7");

    el.setAttribute("block-name", "Cool-down");
    el.setAttribute("block-index", "7");
    el.setAttribute("subtitle", "Manual resistance");
    await flush();
    expect(el.blockName).toBe("Cool-down");
    expect(el.blockIndex).toBe(7);
    expect(el.subtitle).toBe("Manual resistance");
    expect(el.querySelector("h1")?.textContent).toBe("Cool-down");
    expect(el.querySelector(".sb-ride-header__interval")?.textContent).toBe("Manual resistance");
  });

  it("clears a numeric prop to null and drops its attribute", async () => {
    const el = create({ blockIndex: 6, blockCount: 7 });
    await flush();

    el.blockIndex = null;
    el.blockCount = null;
    await flush();
    expect(el.blockIndex).toBeNull();
    expect(el.blockCount).toBeNull();
    expect(el.hasAttribute("block-index")).toBe(false);
    expect(el.hasAttribute("block-count")).toBe(false);
  });

  it("clears a numeric prop when it is not a finite number", async () => {
    const el = create({ blockIndex: 6, blockCount: 7 });
    await flush();

    el.blockIndex = Number.NaN;
    el.blockCount = "seven";
    await flush();
    expect(el.blockIndex).toBeNull();
    expect(el.blockCount).toBeNull();
    expect(el.hasAttribute("block-index")).toBe(false);
    expect(el.hasAttribute("block-count")).toBe(false);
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

  it("uses the master's type steps and leaves the 176 px mode switch its space", () => {
    expect(css).toContain("font-size: var(--type-body)");
    expect(css).toContain("font-size: var(--type-label)");
    expect(css).toContain("max-inline-size: 174px");
    expect(css).not.toContain("--type-metric-medium");
    expect(css).not.toContain("--type-caption");
  });
});

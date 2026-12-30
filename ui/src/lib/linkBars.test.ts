// The shared three-bar link indicator (issue 633): level clamp, the catalogue
// accessible labels, the aria-hidden bars and the stylesheet contract
// (no colour literal, every var() resolves, the DSN-10 2026-12-30 geometry).

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { t } from "../copy/strings";
import {
  LINK_BARS_MAX,
  createLinkBars,
  deviceLinkLabel,
  linkBarsLevel,
  scoreLinkLabel
} from "./linkBars";

const css = stripComments(readCss("src/lib/linkBars.css"));

afterEach(() => {
  document.body.replaceChildren();
});

describe("linkBars helpers", () => {
  it("clamps a level to the integer range 0…3 and reads an unknown figure as 0", () => {
    expect(LINK_BARS_MAX).toBe(3);
    expect(linkBarsLevel(0)).toBe(0);
    expect(linkBarsLevel(1)).toBe(1);
    expect(linkBarsLevel(2)).toBe(2);
    expect(linkBarsLevel(3)).toBe(3);
    expect(linkBarsLevel(4)).toBe(3);
    expect(linkBarsLevel(2.6)).toBe(3);
    expect(linkBarsLevel(-2)).toBe(0);
    expect(linkBarsLevel(Number.NaN)).toBe(0);
    expect(linkBarsLevel(Number.POSITIVE_INFINITY)).toBe(0);
    expect(linkBarsLevel("2")).toBe(0);
    expect(linkBarsLevel(null)).toBe(0);
    expect(linkBarsLevel(undefined)).toBe(0);
  });

  it("labels a device row from the catalogue: link strength N of 3 / no link", () => {
    expect(deviceLinkLabel(0)).toBe("no link");
    expect(deviceLinkLabel(1)).toBe("link strength 1 of 3");
    expect(deviceLinkLabel(2)).toBe("link strength 2 of 3");
    expect(deviceLinkLabel(3)).toBe("link strength 3 of 3");
    expect(deviceLinkLabel(0)).toBe(t("screens.cluster.link.none"));
    expect(deviceLinkLabel(1)).toBe(t("screens.cluster.link.level1"));
    expect(deviceLinkLabel(2)).toBe(t("screens.cluster.link.level2"));
    expect(deviceLinkLabel(3)).toBe(t("screens.cluster.link.level3"));
    expect(deviceLinkLabel(99)).toBe(t("screens.cluster.link.level3"));
    expect(deviceLinkLabel(-1)).toBe(t("screens.cluster.link.none"));
  });

  it("labels a peripheral score from the catalogue: link score N of 3", () => {
    expect(scoreLinkLabel(1)).toBe("link score 1 of 3");
    expect(scoreLinkLabel(2)).toBe("link score 2 of 3");
    expect(scoreLinkLabel(3)).toBe("link score 3 of 3");
    expect(scoreLinkLabel(9)).toBe("link score 3 of 3");
  });
});

describe("createLinkBars", () => {
  it("builds the wrapper with role img, its label and three aria-hidden bars", () => {
    const bars = createLinkBars(2, "link strength 2 of 3");
    document.body.append(bars);

    expect(bars.className).toBe("sb-link-bars");
    expect(bars.dataset.level).toBe("2");
    expect(bars.getAttribute("role")).toBe("img");
    expect(bars.getAttribute("aria-label")).toBe("link strength 2 of 3");
    const children = [...bars.querySelectorAll<HTMLElement>(".sb-link-bar")];
    expect(children).toHaveLength(3);
    expect(children.map((bar) => bar.dataset.lit)).toEqual(["true", "true", "false"]);
    for (const bar of children) expect(bar.getAttribute("aria-hidden")).toBe("true");
  });

  it("draws level 0 as three empty bars and level 3 as three full bars", () => {
    const empty = createLinkBars(0, "no link");
    expect(
      [...empty.querySelectorAll<HTMLElement>(".sb-link-bar")].map((bar) => bar.dataset.lit)
    ).toEqual(["false", "false", "false"]);

    const full = createLinkBars(3, "link strength 3 of 3");
    expect(
      [...full.querySelectorAll<HTMLElement>(".sb-link-bar")].map((bar) => bar.dataset.lit)
    ).toEqual(["true", "true", "true"]);
  });
});

describe("linkBars stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("pins the DSN-10 2026-12-30 geometry and tokens", () => {
    expect(css).toContain("gap: 2px");
    expect(css).toContain("inline-size: 16px");
    expect(css).toContain("block-size: 14px");
    expect(css).toContain("inline-size: 4px");
    expect(css).toContain("block-size: 6px");
    expect(css).toContain("block-size: 10px");
    expect(css).toContain("block-size: 14px");
    expect(css).toContain("background-color: var(--color-accent-brand)");
    expect(css).toContain("background-color: var(--color-text-disabled)");
  });
});

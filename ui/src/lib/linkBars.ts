// The one three-bar link indicator of the app (CLU-04, CLU-19, issue 633):
// device rows of the Cluster screen and peripheral scores (LEASES rows and the
// ride strip) draw this component — never a second copy.
//
// Geometry (DSN-10 2026-12-30): three bars 4 px wide, 2 px gap, heights
// 6 / 10 / 14 px, bottom-aligned, 16 x 14 px box; filled = color.accent.brand,
// empty = color.text.disabled. Level 0 shows three empty bars (`no link`).
// The bars themselves are aria-hidden; the wrapper is an `img` with the
// catalogue label (`link strength N of 3` / `no link` on a device row,
// `link score N of 3` on a peripheral) — never a rating word, never a number.
//
// A shared non-contract module lives in ui/src/lib/ (Penpot is off: a file in
// ui/src/components/ would need a contract codeName).

import "./linkBars.css";
import { t } from "../copy/strings";

/** How many bars the indicator draws (levels 0…3, CLU-04). */
export const LINK_BARS_MAX = 3;

/** A level clamped to the integer range 0…3; an unknown figure reads 0. */
export function linkBarsLevel(value: unknown): number {
  const level = typeof value === "number" && Number.isFinite(value) ? Math.round(value) : 0;
  return Math.max(0, Math.min(LINK_BARS_MAX, level));
}

/** The accessible label of a device row's bars (`link strength N of 3` / `no link`). */
export function deviceLinkLabel(level: number): string {
  switch (linkBarsLevel(level)) {
    case 3:
      return t("screens.cluster.link.level3");
    case 2:
      return t("screens.cluster.link.level2");
    case 1:
      return t("screens.cluster.link.level1");
    default:
      return t("screens.cluster.link.none");
  }
}

/** The accessible label of a peripheral score (`link score N of 3`, CLU-19). */
export function scoreLinkLabel(score: number): string {
  return [
    t("screens.cluster.session.scoreLabel"),
    String(linkBarsLevel(score)),
    t("screens.cluster.session.scoreOutOf")
  ].join(" ");
}

/**
 * Build the indicator: a `role="img"` wrapper carrying `label`, three
 * aria-hidden bars in a fixed order with `data-lit` true for the first `level`
 * of them. Level 0 renders three empty bars (the lost rule of issue 633).
 */
export function createLinkBars(level: number, label: string): HTMLSpanElement {
  const lit = linkBarsLevel(level);
  const bars = document.createElement("span");
  bars.className = "sb-link-bars";
  bars.dataset.level = String(lit);
  bars.setAttribute("role", "img");
  bars.setAttribute("aria-label", label);
  for (let index = 0; index < LINK_BARS_MAX; index += 1) {
    const bar = document.createElement("span");
    bar.className = "sb-link-bar";
    bar.dataset.lit = index < lit ? "true" : "false";
    bar.setAttribute("aria-hidden", "true");
    bars.append(bar);
  }
  return bars;
}

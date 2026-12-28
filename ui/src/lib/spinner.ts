// The one busy ring of the app (style-guide §11/§20; issue 499): Pair
// (`Scan sources` row, device tile, sheet primary — ISSUE-268/272), Sync (the
// destination line while a probe, upload or `Sync now` runs — V17-4) and
// Cluster (the `NEARBY` scanning line — CLU-01) share one definition instead
// of each screen keeping its own copy.
//
// The ring carries geometry and the turn only: no `display`, no position and
// no gate — the slot belongs to the screen (Pair positions it absolutely in
// the row/tile/sheet primary, Sync and Cluster let it sit in their flex line).
// `aria-hidden`: the word beside the ring carries the state (style-guide §11
// rule 4 — no information is carried by movement alone), and the reduced-motion
// resting picture is the global `base.css` rule, never a local override.
//
// It lives under `ui/src/lib/` (like `button.ts`, `switch.ts`, `prefRow.ts`),
// not under `ui/src/components/`: a component module needs a `cmp / …` master
// in the component-to-code contract, and Penpot is off since 2026-12-20
// (`docs/penpot/master-gaps.md`, open item `cmp / spinner`).

import "./spinner.css";

/**
 * The shared busy ring: `<span class="sb-spinner [extraClass]" aria-hidden>`.
 * `extraClass` is the screen's slot class (`.sb-screen-pair__spinner`,
 * `.sb-screen-sync__spinner`, …) that positions or gates the ring.
 */
export function createSpinner(extraClass?: string): HTMLSpanElement {
  const spinner = document.createElement("span");
  spinner.className = extraClass === undefined ? "sb-spinner" : `sb-spinner ${extraClass}`;
  spinner.setAttribute("aria-hidden", "true");
  return spinner;
}

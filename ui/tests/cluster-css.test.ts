// CSS contract of the Cluster screen and its three contract components
// (Cluster-Sync-MVP; NFR-63): no colour literal, every var() resolves in the
// code token set, no @media query, no physical width prop, the explicit
// [hidden] rule and the pairing code / code cell geometry from DSN-13.

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const FILES = [
  "src/screens/Cluster.css",
  "src/components/ClusterBlock.css",
  "src/components/ClusterRowWide.css",
  "src/components/ClusterRowPhone.css"
] as const;

describe("Cluster CSS contract", () => {
  it("carries no colour literal and every var() resolves in every file", () => {
    for (const file of FILES) {
      const css = stripComments(readCss(file));
      expect(colourLiterals(css), file).toEqual([]);
      expect(unresolvedVars(css), file).toEqual([]);
    }
  });

  it("carries no @media query and no physical width declaration", () => {
    for (const file of FILES) {
      const css = stripComments(readCss(file));
      expect(css, file).not.toContain("@media");
      expect(css, file).not.toMatch(/(^|[^-\w])width\s*:/);
      expect(css, file).not.toContain("min-width");
      expect(css, file).not.toContain("max-width");
    }
  });

  it("names an explicit [hidden] rule in the screen and every component", () => {
    expect(stripComments(readCss("src/screens/Cluster.css"))).toContain(
      ".sb-screen-cluster [hidden]"
    );
    expect(stripComments(readCss("src/components/ClusterBlock.css"))).not.toContain("[hidden]");
    expect(stripComments(readCss("src/components/ClusterRowWide.css"))).toContain(
      ".sb-cluster-row-wide [hidden]"
    );
    expect(stripComments(readCss("src/components/ClusterRowPhone.css"))).toContain(
      ".sb-cluster-row-phone [hidden]"
    );
  });

  it("keeps the DSN-13 pairing code look and the 44 px control floor", () => {
    const css = stripComments(readCss("src/screens/Cluster.css"));
    expect(css).toContain("--type-metric-medium");
    expect(css).toContain("letter-spacing: 6px");
    expect(css).toContain("text-align: center");
    expect(css).toContain("repeat(6, minmax(0, 1fr))");
    expect(css).toContain("--density-target-min");
    expect(css).toContain("inline-size");
    expect(css).toContain("--color-status-danger");
  });

  it("keeps the 56 px wide row and the 64 px phone row geometry", () => {
    const wide = stripComments(readCss("src/components/ClusterRowWide.css"));
    expect(wide).toContain("min-block-size: 56px");
    expect(wide).toContain("--color-border-subtle");
    const phone = stripComments(readCss("src/components/ClusterRowPhone.css"));
    expect(phone).toContain("--space-8");
    expect(phone).toContain("--color-border-subtle");
  });

  it("keeps the raised 1152 block cap", () => {
    const block = stripComments(readCss("src/components/ClusterBlock.css"));
    expect(block).toContain("--color-bg-raised");
    expect(block).toContain("--color-border-subtle");
    expect(block).toContain("max-inline-size: 1152px");
  });

  it("keeps the row action inside the row components, never in a bar under the row (issue 513)", () => {
    const css = stripComments(readCss("src/screens/Cluster.css"));
    expect(css).not.toContain("sb-screen-cluster__row-actions");
    expect(css).not.toContain("flex: 1 1 100%");
    expect(css).toMatch(/\.sb-screen-cluster__row\s*\{[^}]*display:\s*block;/);
  });

  it("sets the NEARBY scanning line as a flex row and turns no keyframe here (issue 499)", () => {
    const css = stripComments(readCss("src/screens/Cluster.css"));
    expect(css).toMatch(/\.sb-screen-cluster__scan\s*\{[^}]*display:\s*flex;/);
    expect(css).toMatch(/\.sb-screen-cluster__scan\s*\{[^}]*align-items:\s*center;/);
    expect(css).toMatch(/\.sb-screen-cluster__scan\s*\{[^}]*gap:\s*var\(--space-2\);/);
    // The scanning line shares the empty note's type block: same line height,
    // so the settle switch moves nothing (style-guide §11 rule 2).
    expect(css).toMatch(/\.sb-screen-cluster__empty,\s*\.sb-screen-cluster__scan,/);
    // The busy ring is the shared `.sb-spinner` (ui/src/lib/spinner.css).
    expect(css).not.toContain("@keyframes");
    expect(css).not.toMatch(/animation\s*:/);
  });

  it("sets the empty note and the scanning line in the row rhythm (issue 512)", () => {
    const css = stripComments(readCss("src/screens/Cluster.css"));
    // The note and the scanning line take the rows' own vertical inset — read
    // from the row stylesheets instead of a number of its own.
    expect(css).toMatch(
      /\.sb-screen-cluster__empty,\s*\.sb-screen-cluster__scan\s*\{[^}]*padding-block:\s*var\(--space-2\);/
    );
    // No margin on the slot: the inset is padding, so the line box starts at
    // the section rule and the two states keep one box.
    expect(css).toMatch(/\.sb-screen-cluster__empty,\s*\.sb-screen-cluster__scan,\s*[\s\S]*?\n\}/);
    expect(css).not.toMatch(
      /\.sb-screen-cluster__(empty|scan)\s*\{[^}]*(margin-block|margin)/
    );
    for (const row of ["src/components/ClusterRowPhone.css", "src/components/ClusterRowWide.css"]) {
      expect(stripComments(readCss(row)), row).toContain("padding-block: var(--space-2)");
    }
    // The loading line keeps its own centred spacing.
    expect(css).toMatch(/\.sb-screen-cluster__loading\s*\{[^}]*padding-block:\s*var\(--space-4\);/);
  });

  it("uses the shared busy ring in the code dialog and words the state (issue 515)", () => {
    const css = stripComments(readCss("src/screens/Cluster.css"));
    // The ring is the shared `.sb-spinner` (ui/src/lib/spinner.css): only the
    // slot class that sits it beside the primary's word lives here.
    expect(css).toContain(".sb-screen-cluster__spinner");
    expect(css).toMatch(/\.sb-screen-cluster__spinner\s*\{[^}]*flex:\s*0 0 auto;/);
    // No keyframe and no animation of its own: the reduced-motion resting
    // picture is the global base.css rule (style-guide §11 rule 4 — the word
    // `Pairing…` carries the state).
    expect(css).not.toContain("@keyframes");
    expect(css).not.toMatch(/animation\s*:/);
    const shared = stripComments(readCss("src/lib/spinner.css"));
    expect(shared).toContain(".sb-spinner");
    expect(shared).toContain("@keyframes sb-spin");
    const base = stripComments(readCss("src/theme/base.css"));
    expect(base).toContain("@media (prefers-reduced-motion: reduce)");
    expect(base).toContain("animation-iteration-count: 1 !important");
    // The row failure line sits in the rows' padding rhythm, in the danger tone.
    expect(css).toMatch(
      /\.sb-screen-cluster__action-error\s*\{[^}]*padding-block:\s*var\(--space-2\);[^}]*color:\s*var\(--color-status-danger\);/
    );
  });

  it("styles the big status head, drops the per-row dots and splits the two list grids (issue 668)", () => {
    const css = stripComments(readCss("src/screens/Cluster.css"));
    const base = stripComments(readCss("src/theme/base.css"));
    // §3.2: 32/600 word, line-height 1.125 (the 36 px line box), never toned.
    expect(css).toMatch(
      /\.sb-screen-cluster__status-word\s*\{[^}]*font-size:\s*var\(--type-metric-medium\);/
    );
    expect(css).toMatch(/\.sb-screen-cluster__status-word\s*\{[^}]*font-weight:\s*600;/);
    expect(css).toMatch(/\.sb-screen-cluster__status-word\s*\{[^}]*line-height:\s*1\.125;/);
    expect(css).toMatch(
      /\.sb-screen-cluster__status-word\s*\{[^}]*color:\s*var\(--color-text-primary\);/
    );
    // The mark box is always 16 x 16 and the shared ring sits in it (§11 rule 2/6).
    expect(css).toMatch(
      /\.sb-screen-cluster__status-mark\s*\{[^}]*inline-size:\s*var\(--space-4\);/
    );
    expect(css).toMatch(
      /\.sb-screen-cluster__status-mark\s*\{[^}]*block-size:\s*var\(--space-4\);/
    );
    expect(css).toContain(".sb-screen-cluster__status-spinner");
    // §4.4: the per-row dots are hidden on both lists; no rules for the removed word.
    expect(css).toMatch(
      /\.sb-screen-cluster__list\s+\.sb-cluster-row-wide__dot,[\s\S]*?\.sb-screen-cluster__list\s+\.sb-cluster-row-phone__dot\s*\{\s*display:\s*none;\s*\}/
    );
    expect(css).not.toContain(".sb-screen-cluster__cluster-state");
    // The two wide list grids live once in base.css and both lists read them.
    expect(base).toContain("--cluster-member-columns");
    expect(base).toContain("--cluster-nonmember-columns");
    expect(css).toContain("var(--cluster-member-columns)");
    expect(css).toContain("var(--cluster-nonmember-columns)");
    // No @keyframes and no animation of its own: the ring is the shared .sb-spinner.
    expect(css).not.toContain("@keyframes");
    expect(css).not.toMatch(/animation\s*:/);
  });

  it("gives every Cluster list row one box: 16 px inline inset, divider on the row bottom edge (issue 727)", () => {
    const css = stripComments(readCss("src/screens/Cluster.css"));
    // Row hosts of both contract rows: 16 px inline inset and the 1 px
    // divider on the bottom edge (DeviceRow precedent); 8 px block padding
    // stays the contract components' own.
    expect(css).toMatch(
      /\.sb-screen-cluster__list\s+sb-cluster-row-wide,\s*\.sb-screen-cluster__list\s+sb-cluster-row-phone\s*\{[^}]*padding-inline:\s*var\(--space-4\);[^}]*border-block-end:\s*1px solid var\(--color-border-subtle\);[^}]*\}/
    );
    // The components' own in-row rule is hidden inside the lists.
    expect(css).toMatch(
      /\.sb-screen-cluster__list\s+\.sb-cluster-row-wide__rule,\s*\.sb-screen-cluster__list\s+\.sb-cluster-row-phone__rule\s*\{\s*display:\s*none;\s*\}/
    );
    // The phone list grid drops the rule area row.
    expect(css).toMatch(
      /\.sb-screen-cluster__list\s+sb-cluster-row-phone\s*\{[^}]*grid-template-areas:\s*"name trail"\s*"meta trail";/
    );
    expect(css).not.toContain('"rule rule"');
    // Every screen-level row box and status line carries the same inset.
    expect(css).toMatch(
      /\.sb-screen-cluster__columns\s*\{[^}]*padding-inline:\s*var\(--space-4\);/
    );
    expect(css).toMatch(
      /\.sb-screen-cluster__lease-row\s*\{[^}]*padding-inline:\s*var\(--space-4\);/
    );
    expect(css).toMatch(
      /\.sb-screen-cluster__remembered\s*\{[^}]*padding-inline:\s*var\(--space-4\);/
    );
    expect(css).toMatch(
      /\.sb-screen-cluster__empty,\s*\.sb-screen-cluster__scan\s*\{[^}]*padding-inline:\s*var\(--space-4\);/
    );
    expect(css).toMatch(
      /\.sb-screen-cluster__action-error\s*\{[^}]*padding-inline:\s*var\(--space-4\);/
    );
    expect(css).toMatch(
      /\.sb-screen-cluster__session-empty\s*\{[^}]*padding-inline:\s*var\(--space-4\);/
    );
    // The lease caption and the wide lease row share the device tables' 16 px
    // column gap; the wide remembered row stacks name/meta with no gap (56 px).
    expect(css).toMatch(
      /\.sb-screen-cluster__lease-columns\s*\{[^}]*column-gap:\s*var\(--space-4\);/
    );
    expect(css).toMatch(
      /\[data-layout="wide"\]\s+\.sb-screen-cluster__lease-row\s*\{[^}]*column-gap:\s*var\(--space-4\);/
    );
    expect(css).toMatch(
      /\[data-layout="wide"\]\s+\.sb-screen-cluster__remembered\s*\{[^}]*gap:\s*0;/
    );
    // The compact row-action padding override is gone: the contract button
    // keeps its master 16 px padding at both densities.
    expect(css).not.toMatch(
      /\[data-layout="compact"\]\s+\.sb-screen-cluster__row-action/
    );
    expect(css).not.toMatch(/__row-action\s*\{[^}]*padding-inline/);
  });

  it("styles the resting status line in the notice row's anatomy (issue 697)", () => {
    const css = stripComments(readCss("src/screens/Cluster.css"));
    // The five dot tones of the head map plus the neutral default, tokens only.
    expect(css).toContain("--color-status-success");
    expect(css).toContain("--color-status-info");
    expect(css).toContain("--color-status-warning");
    expect(css).toContain("--color-status-danger");
    expect(css).toContain("--color-text-disabled");
    expect(css).toMatch(
      /\.sb-screen-cluster__resting-dot\s*\{[^}]*background-color:\s*var\(--color-text-disabled\);/
    );
    expect(css).toMatch(
      /\.sb-screen-cluster__resting\s*\{[^}]*gap:\s*var\(--space-2\);/
    );
    expect(css).toMatch(
      /\.sb-screen-cluster__resting-label\s*\{[^}]*font-size:\s*var\(--type-label\);/
    );
    expect(css).toMatch(
      /\.sb-screen-cluster__resting-label\s*\{[^}]*color:\s*var\(--color-text-primary\);/
    );
    // The band keeps its 56 px reservation and stays animation-free.
    expect(css).toMatch(
      /\.sb-screen-cluster__band\s*\{[^}]*min-block-size:\s*56px;/
    );
    expect(css).not.toContain("@keyframes");
    expect(css).not.toMatch(/animation\s*:/);
  });
});

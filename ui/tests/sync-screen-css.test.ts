// Stylesheet contract for the sync screen (UI-37): no colour literal, every
// var(--…) resolves in the code token set, no width media query in a screen
// stylesheet (NFR-63: the breakpoints live only in theme/base.css), no fixed
// page width, no font-size literal, and the [hidden] rule each screen's own
// `display` rules would otherwise override.
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const PATH = "src/screens/Sync.css";
const SCREEN = "sb-screen-sync";

describe("sync screen stylesheet", () => {
  it(`${PATH} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(PATH));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${PATH} has no width media query and no fixed page width`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${PATH} has no font-size literal`, () => {
    const css = stripComments(readCss(PATH));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
  });

  it(`${PATH} honours [hidden] explicitly for its own display rules`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain(`.${SCREEN} [hidden]`);
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${PATH} draws the phone header, the body inset and the wide 1152 content column`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__header\\s*\\{[^}]*padding-inline:\\s*var\\(--grid-margin\\)`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__body\\s*\\{[^}]*padding-inline:\\s*var\\(--grid-margin\\)`)
    );
    // Wide: the LaptopShell content slot is the scroll area, so the screen
    // requests no second viewport height and caps the body at 1152 px.
    expect(css).toContain(`.${SCREEN}[data-layout="wide"] {`);
    expect(css).toContain("min-block-size: 0");
    expect(css).toContain("max-inline-size: 1152px");
    // The laptop queue rows take the master's 56 px.
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}\\[data-layout="wide"\\] \\.${SCREEN}__row\\s*\\{[^}]*min-block-size:\\s*56px`
      )
    );
  });

  it(`${PATH} draws the ATHLETE VALUES block on the 44 px floor (UI-49, SYNC-15)`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).toContain(`.${SCREEN}__athlete`);
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__athlete-values\\s*\\{[^}]*min-block-size:\\s*calc\\(var\\(--density-target-min\\)`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__athlete-record\\s*\\{[^}]*font-size:\\s*var\\(--type-caption\\)`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__proposal\\s*\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`)
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__proposal:focus-visible\\s*\\{[^}]*outline:\\s*2px solid var\\(--color-focus-ring\\)`
      )
    );
    // Colour only from the token layer (no literal, the file's own check covers it).
    expect(css).toContain(`.${SCREEN}__proposal`);
  });

  it(`${PATH} draws the state tone rules and structural dividers`, () => {
    const css = stripComments(readCss(PATH));
    for (const token of [
      "--color-text-primary",
      "--color-text-secondary",
      "--color-status-success",
      "--color-status-warning",
      "--color-status-danger",
      "--color-accent-brand",
      "--color-border-subtle",
      "--radius-pill"
    ]) {
      expect(css).toContain(token);
    }
    for (const state of ["synced", "uploading", "queued", "conflict", "failed"]) {
      expect(css).toContain(`.${SCREEN}__destination-state[data-state="${state}"]::before`);
    }
    expect(css).toMatch(new RegExp(`\\.${SCREEN}__toggle\\s*\\{[^}]*border-block-end:`));
  });

  it(`${PATH} carries the Devices bubble tones and the Pair-pattern spinner (V17-4)`, () => {
    const css = stripComments(readCss(PATH));
    // The tone attributes map onto the status tokens the L08 connection dot uses.
    for (const [tone, token] of [
      ["success", "--color-status-success"],
      ["warning", "--color-status-warning"],
      ["danger", "--color-status-danger"]
    ]) {
      expect(css).toMatch(
        new RegExp(
          `\\.${SCREEN}__destination-state\\[data-tone="${tone}"\\]::before\\s*\\{[^}]*background-color:\\s*var\\(${token}\\)`
        )
      );
    }
    // The queued state carries the waiting tone.
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__destination-state\\[data-state="queued"\\]::before\\s*\\{[^}]*background-color:\\s*var\\(--color-status-warning\\)`
      )
    );
    // The spinner is a screen-local box like the Pair spinner: 2 px ring, 16 px
    // box, transform-only turn, shown only while the destination line is busy;
    // the static state dot steps aside while it runs.
    expect(css).toMatch(new RegExp(`\\.${SCREEN}__spinner\\s*\\{[^}]*display:\\s*none`));
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__destination\\[data-busy="true"\\] \\.${SCREEN}__spinner\\s*\\{[^}]*display:\\s*block`
      )
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__destination\\[data-busy="true"\\] \\.${SCREEN}__destination-state::before\\s*\\{[^}]*content:\\s*none`
      )
    );
    // The ring itself is the shared `.sb-spinner` (ui/src/lib/spinner.css,
    // issue 499): Sync keeps the slot class that slots and gates it.
    expect(css).not.toContain("sb-sync-spin");
    const shared = readCss("src/lib/spinner.css");
    expect(shared).toMatch(
      /\.sb-spinner\s*\{[^}]*animation:\s*sb-spin calc\(var\(--motion-slow\) \* 4\) linear infinite;/
    );
    expect(shared).toMatch(/@keyframes\s+sb-spin\s*\{[^}]*transform:\s*rotate\(360deg\)/);
  });

  it(`${PATH} draws the destination list and the Field mapping entry row (UI-48)`, () => {
    const css = stripComments(readCss(PATH));
    // The `DESTINATIONS` overline and the row stack.
    expect(css).toMatch(new RegExp(`\\.${SCREEN}__destinations-label\\s*\\{[^}]*margin-block-end:`));
    expect(css).toMatch(new RegExp(`\\.${SCREEN}__destinations\\s*\\{[^}]*display:\\s*flex`));
    // The `Field mapping · Strava · 3 of 4` entry row on the 44 px floor with
    // the brand-toned text-action treatment and the focus ring.
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__field-mapping\\s*\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__field-mapping\\s*\\{[^}]*color:\\s*var\\(--color-accent-brand\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__field-mapping:focus-visible\\s*\\{[^}]*outline:\\s*2px solid var\\(--color-focus-ring\\)`
      )
    );
    // The wide laptop destination rows take the master's 56 px.
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}\\[data-layout="wide"\\] \\.${SCREEN}__destination\\s*\\{[^}]*min-block-size:\\s*56px`
      )
    );
  });

  it(`${PATH} writes no radius, shadow or transition literal`, () => {
    const css = stripComments(readCss(PATH));
    expect(css).not.toMatch(/border-radius\s*:\s*\d/);
    expect(css).not.toMatch(/box-shadow\s*:/);
    expect(css).not.toMatch(/transition\s*:/);
  });

  it(`${PATH} draws the provider sections and each section's own Disconnect on the destructive tokens`, () => {
    const css = stripComments(readCss(PATH));
    // One section per provider (#455): a flex column closed by a 1 px rule.
    expect(css).toMatch(new RegExp(`\\.${SCREEN}__provider\\s*\\{[^}]*display:\\s*flex`));
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}__provider\\s*\\{[^}]*border-block-end:\\s*1px solid var\\(--color-border-subtle\\)`
      )
    );
    // DSN-07 12 Sync: `action-disconnect` 358 x 56 on the destructive emphasis
    // tokens inside that provider's section; the wide laptop button is 200 px
    // wide on the 44 px floor.
    expect(css).toMatch(
      new RegExp(`\\.${SCREEN}__disconnect\\s*\\{[^}]*min-block-size:\\s*56px`)
    );
    for (const token of [
      "--action-destructive-border",
      "--action-destructive-fill",
      "--action-destructive-label",
      "--action-destructive-weight",
      "--action-disabled-fill",
      "--action-disabled-label",
      "--density-target-min"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toMatch(
      new RegExp(
        `\\.${SCREEN}\\[data-layout="wide"\\] \\.${SCREEN}__disconnect\\s*\\{[^}]*min-inline-size:\\s*200px`
      )
    );
    expect(css).toContain(`.${SCREEN}__disconnect:focus-visible`);
    expect(css).toContain(`.${SCREEN}__disconnect:disabled`);
    // No global Disconnect footer any more: every provider owns its own.
    expect(css).not.toContain(`.${SCREEN}__footer`);
  });
});

// Stylesheet contract for the conflict sheet and the upload-failed
// retry-and-repair sheet (UI-40, SYNC-05, SYNC-06, SYNC-08):
// `src/lib/conflictSheet.css` and `src/lib/uploadFailedSheet.css` carry no
// colour literal, every var(--…) resolves in the code token set, no font-size
// literal, no width media query, no fixed page width, and both honour [hidden]
// explicitly (their own display rules would otherwise override the
// user-agent default). The 44 px floor on the action row is the density
// target-min token (NFR-63).
//
// Tests under ui/tests/ live outside src/, so the token lint does not scan
// this file (fixtures rule of the plan §2.4).

import { describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "./css-contract";

const CONFLICT_PATH = "src/lib/conflictSheet.css";
const FAILED_PATH = "src/lib/uploadFailedSheet.css";
const CONFLICT = "sb-conflict-sheet";
const FAILED = "sb-upload-failed-sheet";

function commonChecks(path: string, host: string): void {
  describe(`${path} (${host})`, () => {
    it(`${path} carries no colour literal and every var() resolves`, () => {
      const css = stripComments(readCss(path));
      expect(colourLiterals(css)).toEqual([]);
      expect(unresolvedVars(css)).toEqual([]);
    });

    it(`${path} has no font-size literal and no width media query`, () => {
      const css = stripComments(readCss(path));
      for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
        expect(match[1], "font-size").toContain("var(--type-");
      }
      expect(css).not.toMatch(/@media/);
      expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
      // The only px literals allowed are the 2 px focus ring and its 2 px
      // offset (FocusRing precedent).
      const withoutRing = css
        .replace(/outline:\s*2px solid var\(--color-focus-ring\)/g, "outline: RING")
        .replace(/outline-offset:\s*2px/g, "outline-offset: OFFSET");
      expect(withoutRing).not.toMatch(/\b\d+px\b/);
    });

    it(`${path} honours [hidden] explicitly`, () => {
      const css = stripComments(readCss(path));
      expect(css).toContain(`.${host} [hidden]`);
      expect(css).toMatch(/display\s*:\s*none/);
    });

    it(`${path} lifts the action row to the 44 px floor at analysis density`, () => {
      const css = stripComments(readCss(path));
      expect(css).toMatch(
        new RegExp(
          `\\.${host} \\.sb-dialog-form__actions > \\*\\s*\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`
        )
      );
    });
  });
}

commonChecks(CONFLICT_PATH, CONFLICT);
commonChecks(FAILED_PATH, FAILED);

describe("conflict sheet stylesheet specifics", () => {
  it("draws the field grid, the consequence line and the detach action on the 44 px floor", () => {
    const css = stripComments(readCss(CONFLICT_PATH));
    expect(css).toContain(`.${CONFLICT}__columns`);
    expect(css).toContain(`.${CONFLICT}__field`);
    expect(css).toContain(`.${CONFLICT}__field-local`);
    expect(css).toContain(`.${CONFLICT}__field-remote`);
    expect(css).toContain(`.${CONFLICT}__consequence`);
    expect(css).toMatch(
      new RegExp(`\\.${CONFLICT}__detach\\s*\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`)
    );
    expect(css).toMatch(
      new RegExp(
        `\\.${CONFLICT}__detach:focus-visible\\s*\\{[^}]*outline:\\s*2px solid var\\(--color-focus-ring\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(`\\.${CONFLICT}__failure\\s*\\{[^}]*color:\\s*var\\(--color-status-danger\\)`)
    );
    for (const token of [
      "--color-text-primary",
      "--color-text-secondary",
      "--color-accent-brand",
      "--color-text-disabled",
      "--color-status-danger",
      "--type-caption",
      "--type-small",
      "--type-body-small"
    ]) {
      expect(css).toContain(token);
    }
  });
});

describe("upload-failed sheet stylesheet specifics", () => {
  it("draws the facts, the footnote and the refusal line with no progress element style", () => {
    const css = stripComments(readCss(FAILED_PATH));
    expect(css).toContain(`.${FAILED}__facts`);
    expect(css).toContain(`.${FAILED}__attempts`);
    expect(css).toContain(`.${FAILED}__queued`);
    expect(css).toContain(`.${FAILED}__footnote`);
    expect(css).toMatch(
      new RegExp(`\\.${FAILED}__failure\\s*\\{[^}]*color:\\s*var\\(--color-status-danger\\)`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${FAILED}__attempts\\s*\\{[^}]*font-size:\\s*var\\(--type-small\\)`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${FAILED}__queued\\s*\\{[^}]*color:\\s*var\\(--color-text-secondary\\)`)
    );
    // The card forbids a progress bar: no progress/track style exists here.
    expect(css).not.toMatch(/progress/);
    for (const token of [
      "--color-text-primary",
      "--color-text-secondary",
      "--color-status-danger",
      "--type-caption",
      "--type-small"
    ]) {
      expect(css).toContain(token);
    }
  });
});

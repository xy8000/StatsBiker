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
const DISCONNECT_PATH = "src/lib/disconnectSheet.css";
const FIELD_MAPPING_PATH = "src/lib/fieldMappingSheet.css";
const CONFLICT = "sb-conflict-sheet";
const FAILED = "sb-upload-failed-sheet";
const DISCONNECT = "sb-disconnect-sheet";
const FIELD_MAPPING = "sb-field-mapping-sheet";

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
      // offset (FocusRing precedent) and a 1 px hairline border/dividing rule
      // written as `1px solid var(--color-…)` (the contract dialogs' own
      // `1px solid` outline rule).
      const withoutRing = css
        .replace(/outline:\s*2px solid var\(--color-focus-ring\)/g, "outline: RING")
        .replace(/outline-offset:\s*2px/g, "outline-offset: OFFSET")
        .replace(/\b1px solid var\(--[a-z0-9-]+\)/g, "HAIRLINE");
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

const ATHLETE_VALUE_PATH = "src/lib/athleteValueDialog.css";
const ATHLETE_VALUE = "sb-athlete-value-dialog";

commonChecks(CONFLICT_PATH, CONFLICT);
commonChecks(FAILED_PATH, FAILED);
commonChecks(DISCONNECT_PATH, DISCONNECT);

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

describe("disconnect sheet stylesheet specifics", () => {
  it("draws the three fact rows, the footnote, the danger actions and the refusal line", () => {
    const css = stripComments(readCss(DISCONNECT_PATH));
    expect(css).toContain(`.${DISCONNECT}__rows`);
    expect(css).toContain(`.${DISCONNECT}__row`);
    expect(css).toContain(`.${DISCONNECT}__row-label`);
    expect(css).toContain(`.${DISCONNECT}__row-value`);
    expect(css).toContain(`.${DISCONNECT}__footnote`);
    expect(css).toMatch(
      new RegExp(`\\.${DISCONNECT}__failure\\s*\\{[^}]*color:\\s*var\\(--color-status-danger\\)`)
    );
    // The rows are separated by 1 px hairline rules above and below (the
    // master's rule-top / rule-bottom dividers).
    expect(css).toMatch(
      new RegExp(`\\.${DISCONNECT}__rows\\s*\\{[^}]*border-block:\\s*1px solid var\\(--color-border-subtle\\)`)
    );
    // `Disconnect` is the secondary slot recoloured to the danger emphasis;
    // `Keep connected` stays the contract primary (brand).
    expect(css).toMatch(
      new RegExp(
        `\\.${DISCONNECT} \\.sb-dialog-form__actions sb-button-secondary\\s*\\{[^}]*border-color:\\s*var\\(--color-status-danger\\)[^}]*color:\\s*var\\(--color-status-danger\\)`
      )
    );
    expect(css).toMatch(
      new RegExp(`\\.${DISCONNECT}__row-value\\s*\\{[^}]*font-weight:\\s*600`)
    );
    for (const token of [
      "--color-text-primary",
      "--color-text-secondary",
      "--color-border-subtle",
      "--color-status-danger",
      "--type-small",
      "--type-caption",
      "--type-body-small-line-height",
      "--density-target-min"
    ]) {
      expect(css).toContain(token);
    }
  });
});

describe("field mapping sheet stylesheet specifics (UI-48)", () => {
  it(`${FIELD_MAPPING_PATH} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(FIELD_MAPPING_PATH));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${FIELD_MAPPING_PATH} has no font-size literal, no width media query and no fixed page width`, () => {
    const css = stripComments(readCss(FIELD_MAPPING_PATH));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
    // The only px literal is the DSN-07 56 px toggle row (min-block-size).
    const withoutRowHeight = css.replace(/min-block-size:\s*56px/g, "ROW-HEIGHT");
    expect(withoutRowHeight).not.toMatch(/\b\d+px\b/);
  });

  it(`${FIELD_MAPPING_PATH} honours [hidden] explicitly`, () => {
    const css = stripComments(readCss(FIELD_MAPPING_PATH));
    expect(css).toContain(`.${FIELD_MAPPING} [hidden]`);
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${FIELD_MAPPING_PATH} draws the overline, the four 56 px rows, the count and the refusal line`, () => {
    const css = stripComments(readCss(FIELD_MAPPING_PATH));
    expect(css).toContain(`.${FIELD_MAPPING}__overline`);
    expect(css).toMatch(
      new RegExp(`\\.${FIELD_MAPPING}__row\\s*\\{[^}]*min-block-size:\\s*56px`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${FIELD_MAPPING}__count\\s*\\{[^}]*color:\\s*var\\(--color-text-secondary\\)`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${FIELD_MAPPING}__failure\\s*\\{[^}]*color:\\s*var\\(--color-status-danger\\)`)
    );
    for (const token of [
      "--color-text-secondary",
      "--color-status-danger",
      "--type-caption",
      "--type-small",
      "--type-body-small-line-height"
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

describe("athlete-value dialog stylesheet specifics (UI-49, SYNC-15)", () => {
  it(`${ATHLETE_VALUE_PATH} carries no colour literal and every var() resolves`, () => {
    const css = stripComments(readCss(ATHLETE_VALUE_PATH));
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it(`${ATHLETE_VALUE_PATH} has no font-size literal, no width media query and no fixed width`, () => {
    const css = stripComments(readCss(ATHLETE_VALUE_PATH));
    for (const match of css.matchAll(/font-size\s*:\s*([^;]+)/g)) {
      expect(match[1], "font-size").toContain("var(--type-");
    }
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it(`${ATHLETE_VALUE_PATH} honours [hidden] explicitly`, () => {
    const css = stripComments(readCss(ATHLETE_VALUE_PATH));
    expect(css).toContain(`.${ATHLETE_VALUE} [hidden]`);
    expect(css).toMatch(/display\s*:\s*none/);
  });

  it(`${ATHLETE_VALUE_PATH} lifts the action row to the 44 px floor`, () => {
    const css = stripComments(readCss(ATHLETE_VALUE_PATH));
    expect(css).toMatch(
      new RegExp(
        `\\.${ATHLETE_VALUE} \\.sb-dialog-form__actions > \\*\\s*\\{[^}]*min-block-size:\\s*var\\(--density-target-min\\)`
      )
    );
  });

  it(`${ATHLETE_VALUE_PATH} draws the overline, the value, the conflict statement and the refusal line`, () => {
    const css = stripComments(readCss(ATHLETE_VALUE_PATH));
    expect(css).toContain(`.${ATHLETE_VALUE}__overline`);
    expect(css).toMatch(
      new RegExp(`\\.${ATHLETE_VALUE}__value\\s*\\{[^}]*font-size:\\s*var\\(--type-metric-medium\\)`)
    );
    expect(css).toMatch(
      new RegExp(`\\.${ATHLETE_VALUE}__meta\\s*\\{[^}]*color:\\s*var\\(--color-text-secondary\\)`)
    );
    expect(css).toContain(`.${ATHLETE_VALUE}__conflict`);
    expect(css).toContain(`.${ATHLETE_VALUE}__side-value`);
    expect(css).toContain(`.${ATHLETE_VALUE}__statement`);
    expect(css).toContain(`.${ATHLETE_VALUE}__note`);
    expect(css).toMatch(
      new RegExp(`\\.${ATHLETE_VALUE}__failure\\s*\\{[^}]*color:\\s*var\\(--color-status-danger\\)`)
    );
    for (const token of [
      "--color-text-primary",
      "--color-text-secondary",
      "--color-status-danger",
      "--type-metric-medium",
      "--type-caption",
      "--type-small"
    ]) {
      expect(css).toContain(token);
    }
  });
});

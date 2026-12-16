// cmp / current DOM tests (UI-12): the zone bar, the name / sub / duration
// texts, the catalogue defaults, the zone word mapping and the seven zone
// rules, the progress fill (width from progress-permille, hidden on null) and
// the stylesheet contract (tokens color.accent.brand, color.bg.raised,
// color.border.subtle, color.text.primary, color.text.secondary, zone.z3).

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { currentBlockFixture } from "../../tests/fixtures/current-block";
import { t } from "../copy/strings";
import { CurrentBlock } from "./CurrentBlock";

const css = stripComments(readCss("src/components/CurrentBlock.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): CurrentBlock {
  const el = document.createElement("sb-current-block") as CurrentBlock;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("CurrentBlock rendering", () => {
  it("renders the zone bar, name, sub, duration and progress fill", async () => {
    const el = create(currentBlockFixture);
    await flush();

    expect(el.classList.contains("sb-current-block")).toBe(true);
    expect(el.querySelector(".sb-current-block__zone")?.getAttribute("aria-hidden")).toBe("true");
    expect(el.querySelector(".sb-current-block__name")?.textContent).toBe("THRESHOLD");
    expect(el.querySelector(".sb-current-block__sub")?.textContent).toBe("246 W · 95 % FTP");
    expect(el.querySelector(".sb-current-block__duration")?.textContent).toBe("08:00");
    expect(el.getAttribute("data-zone")).toBe("z4");
    const fill = el.querySelector(".sb-current-block__progress-fill") as HTMLElement;
    expect(fill.hidden).toBe(false);
    expect(fill.style.getPropertyValue("width")).toBe("37.5%");
  });

  it("defaults the texts to the master samples and hides the progress on null", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-current-block__name")?.textContent).toBe(
      t("components.currentBlock.name")
    );
    expect(el.querySelector(".sb-current-block__sub")?.textContent).toBe(
      t("components.currentBlock.sub")
    );
    expect(el.querySelector(".sb-current-block__duration")?.textContent).toBe(
      t("components.currentBlock.duration")
    );
    expect(el.querySelector<HTMLElement>(".sb-current-block__progress")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-current-block__progress-fill")?.hidden).toBe(true);
  });

  it("clamps the progress fill to the 0 … 1000 per-mille range", async () => {
    const el = create({ ...currentBlockFixture, progressPermille: 1600 });
    await flush();
    const fill = el.querySelector(".sb-current-block__progress-fill") as HTMLElement;
    expect(fill.style.getPropertyValue("width")).toBe("100%");

    el.progressPermille = -50;
    await flush();
    expect(fill.style.getPropertyValue("width")).toBe("0%");

    el.progressPermille = null;
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-current-block__progress")?.hidden).toBe(true);
    expect(el.getAttribute("progress-permille")).toBeNull();
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(currentBlockFixture);
    await flush();

    expect(el.getAttribute("name")).toBe("THRESHOLD");
    expect(el.getAttribute("duration")).toBe("08:00");
    expect(el.getAttribute("zone")).toBe("z4");
    expect(el.getAttribute("progress-permille")).toBe("375");

    el.setAttribute("name", "COOL-DOWN");
    el.setAttribute("zone", "z1");
    el.setAttribute("progress-permille", "500");
    await flush();
    expect(el.name).toBe("COOL-DOWN");
    expect(el.getAttribute("data-zone")).toBe("z1");
    expect(el.progressPermille).toBe(500);
    expect(
      (el.querySelector(".sb-current-block__progress-fill") as HTMLElement).style.getPropertyValue(
        "width"
      )
    ).toBe("50%");
  });

  it("hides a cleared text line", async () => {
    const el = create({ ...currentBlockFixture, sub: "" });
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-current-block__sub")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-current-block__name")?.hidden).toBe(false);
  });
});

describe("CurrentBlock stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and all seven zone bar rules", () => {
    for (const token of [
      "--color-accent-brand",
      "--color-bg-raised",
      "--color-border-subtle",
      "--color-text-primary",
      "--color-text-secondary",
      "--color-border-strong"
    ]) {
      expect(css).toContain(token);
    }
    for (let zone = 1; zone <= 7; zone += 1) {
      expect(css).toContain(`data-zone="z${zone}"`);
      expect(css).toContain(`--zone-z${zone}`);
    }
    expect(css).not.toContain("@media");
  });

  it("draws the 72-high card, the 3 x 72 zone bar and the 2 px progress track", () => {
    expect(css).toContain("min-block-size: 72px");
    expect(css).toContain("inline-size: 3px");
    expect(css).toContain("block-size: 2px");
    expect(css).toContain("font-size: var(--type-title-section)");
    expect(css).toContain(".sb-current-block [hidden]");
  });
});

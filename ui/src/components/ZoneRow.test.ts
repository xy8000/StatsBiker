// cmp / zone-row DOM tests (UI-15): the master's regions in fixed order
// (chip, name, share track + fill, time, pct), the catalogue defaults, the
// zone attribute driving the colour rules, attribute / property reflection,
// the collapsed time / pct cells, the share fill and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { zoneRowFixture } from "../../tests/fixtures/zone-row";
import { t } from "../copy/strings";
import { ZoneRow } from "./ZoneRow";

const css = stripComments(readCss("src/components/ZoneRow.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): ZoneRow {
  const el = document.createElement("sb-zone-row") as ZoneRow;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ZoneRow rendering", () => {
  it("renders the chip, name, share track and fill, time and pct in the master's fixed order", async () => {
    const el = create(zoneRowFixture);
    await flush();

    expect(el.classList.contains("sb-zone-row")).toBe(true);
    expect(el.getAttribute("data-zone")).toBe("z4");
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-zone-row__chip",
      "sb-zone-row__label",
      "sb-zone-row__share",
      "sb-zone-row__time",
      "sb-zone-row__pct"
    ]);
    expect([...(el.querySelector(".sb-zone-row__label")?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-zone-row__name",
      "sb-zone-row__range"
    ]);
    expect(el.querySelector(".sb-zone-row__chip")?.getAttribute("aria-hidden")).toBe("true");
    expect(el.querySelector(".sb-zone-row__share")?.getAttribute("aria-hidden")).toBe("true");
    expect(el.querySelector(".sb-zone-row__name")?.textContent).toBe(zoneRowFixture.name);
    expect(el.querySelector(".sb-zone-row__time")?.textContent).toBe(zoneRowFixture.time);
    expect(el.querySelector(".sb-zone-row__pct")?.textContent).toBe(zoneRowFixture.pct);
  });

  it("defaults every text to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-zone-row__name")?.textContent).toBe(
      t("components.zoneRow.name")
    );
    expect(el.querySelector(".sb-zone-row__time")?.textContent).toBe(
      t("components.zoneRow.time")
    );
    expect(el.querySelector(".sb-zone-row__pct")?.textContent).toBe(t("components.zoneRow.pct"));
    expect(el.zone).toBe("z1");
    expect(el.getAttribute("data-zone")).toBe("z1");
    expect(el.sharePermille).toBe(100);
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(zoneRowFixture);
    await flush();

    expect(el.getAttribute("zone")).toBe("z4");
    expect(el.getAttribute("name")).toBe("Z4 Threshold");
    expect(el.getAttribute("time")).toBe("12:30");
    expect(el.getAttribute("pct")).toBe("42 %");
    expect(el.getAttribute("share-permille")).toBe("420");

    el.setAttribute("zone", "z7");
    el.setAttribute("name", "Z7 Neuromuscular");
    el.setAttribute("time", "00:03");
    el.setAttribute("share-permille", "1");
    await flush();
    expect(el.zone).toBe("z7");
    expect(el.name).toBe("Z7 Neuromuscular");
    expect(el.time).toBe("00:03");
    expect(el.sharePermille).toBe(1);
    expect(el.getAttribute("data-zone")).toBe("z7");
    expect(el.querySelector(".sb-zone-row__name")?.textContent).toBe("Z7 Neuromuscular");
  });

  it("normalises the zone word and keeps an unknown word for the fallback colour", async () => {
    const el = create({ ...zoneRowFixture, zone: " Z3 " });
    await flush();
    expect(el.zone).toBe("z3");
    expect(el.getAttribute("data-zone")).toBe("z3");

    el.zone = "z9";
    await flush();
    expect(el.getAttribute("data-zone")).toBe("z9");
    expect(el.querySelector(".sb-zone-row__name")?.textContent).toBe(zoneRowFixture.name);
  });

  it("draws the share fill from the per-mille share, clamped to the track", async () => {
    const el = create({ ...zoneRowFixture, sharePermille: 420 });
    await flush();
    const fill = el.querySelector(".sb-zone-row__share-fill") as HTMLElement;
    expect(fill.style.getPropertyValue("width")).toBe("42%");

    el.sharePermille = 1000;
    await flush();
    expect(fill.style.getPropertyValue("width")).toBe("100%");

    el.sharePermille = 1400;
    await flush();
    expect(el.sharePermille).toBe(1000);
    expect(fill.style.getPropertyValue("width")).toBe("100%");

    el.sharePermille = -50;
    await flush();
    expect(el.sharePermille).toBe(0);
    expect(fill.style.getPropertyValue("width")).toBe("0%");
  });

  it("collapses the time and pct cells when cleared", async () => {
    const el = create(zoneRowFixture);
    await flush();

    el.time = "";
    el.pct = "";
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-zone-row__time")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-zone-row__pct")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-zone-row__name")?.hidden).toBe(false);
  });

  it("shows the optional range line of the heart-rate band variant and hides it when empty", async () => {
    const el = create({
      ...zoneRowFixture,
      zone: "h3",
      name: "Z3 70–80 %",
      range: "130–148 bpm",
      time: "07:00",
      pct: "37 %",
      sharePermille: 368
    });
    await flush();

    expect(el.getAttribute("data-zone")).toBe("h3");
    expect(el.getAttribute("range")).toBe("130–148 bpm");
    const range = el.querySelector<HTMLElement>(".sb-zone-row__range");
    expect(range?.hidden).toBe(false);
    expect(range?.textContent).toBe("130–148 bpm");
    expect(el.querySelector(".sb-zone-row__name")?.textContent).toBe("Z3 70–80 %");

    // A bare row (the power-zone sample) carries no second line.
    const plain = create(zoneRowFixture);
    await flush();
    expect(plain.querySelector<HTMLElement>(".sb-zone-row__range")?.hidden).toBe(true);
    expect(plain.querySelector(".sb-zone-row__range")?.textContent).toBe("");

    el.range = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-zone-row__range")?.hidden).toBe(true);
  });
});

describe("ZoneRow stylesheet", () => {
  it("carries no colour literal and every var() resolves", async () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and all seven zone colours", async () => {
    for (const token of [
      "--color-bg-subtle",
      "--color-border-subtle",
      "--color-text-primary",
      "--color-text-secondary",
      "--zone-z1",
      "--zone-z2",
      "--zone-z3",
      "--zone-z4",
      "--zone-z5",
      "--zone-z6",
      "--zone-z7"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).not.toContain("@media");
  });

  it("draws the five heart-rate band chips and share fills on zone.h1 … zone.h5 (issue 548)", async () => {
    for (const band of ["1", "2", "3", "4", "5"]) {
      expect(css).toContain(`.sb-zone-row[data-zone="h${band}"] .sb-zone-row__chip`);
      expect(css).toContain(`.sb-zone-row[data-zone="h${band}"] .sb-zone-row__share-fill`);
      const hrToken = `--zone-h${band}`;
      expect(css).toContain(`var(${hrToken})`);
    }
    expect(css).toMatch(/\.sb-zone-row__range\s*\{[^}]*font-size:\s*var\(--type-caption\)/);
  });

  it("draws the master's 4 x 14 chip, 44 px row, right-aligned pct and bottom rule", async () => {
    expect(css).toContain("inline-size: 4px");
    expect(css).toContain("block-size: 14px");
    expect(css).toContain("min-block-size: 44px");
    expect(css).toContain("background-color: var(--color-bg-subtle)");
    expect(css).toContain("border-block-end: 1px solid var(--color-border-subtle)");
    expect(css).toContain('.sb-zone-row[data-zone="z4"] .sb-zone-row__chip');
    expect(css).toContain(".sb-zone-row [hidden]");
  });

  it("sets the name on the table step and time / pct in 600", async () => {
    expect(css).toContain("font-size: var(--type-table)");
    expect(css).toContain("font-size: var(--type-small)");
    expect(css).toMatch(/\.sb-zone-row__pct\s*\{[^}]*font-weight:\s*600/);
  });
});

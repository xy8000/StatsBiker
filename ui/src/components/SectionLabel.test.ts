// cmp / section-label DOM tests (UI-05): the section heading renders the label
// prop (catalogue default), is a heading naming the block below it, draws
// type.title.section 18/600 in color.text.primary (sentence case, #758) and
// styles only from tokens.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { sectionLabelFixture } from "../../tests/fixtures/section-label";
import { t } from "../copy/strings";
import { SectionLabel } from "./SectionLabel";

const css = stripComments(readCss("src/components/SectionLabel.css"));

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): SectionLabel {
  const el = document.createElement("sb-section-label") as SectionLabel;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("SectionLabel rendering", () => {
  it("renders one heading child with the label prop", async () => {
    const el = create(sectionLabelFixture);
    await flush();

    expect(el.classList.contains("sb-section-label")).toBe(true);
    expect(el.children).toHaveLength(1);
    const label = el.querySelector(".sb-section-label__label");
    expect(label?.tagName).toBe("H2");
    expect(label?.textContent).toBe(sectionLabelFixture.label);
    expect(label?.textContent).toBe(t("screens.chooseWorkout.title"));
  });

  it("defaults the label to the catalogue's master sample", async () => {
    const el = create();
    await flush();

    expect(el.label).toBe("");
    expect(el.querySelector(".sb-section-label__label")?.textContent).toBe(
      t("components.sectionLabel.label")
    );
    expect(el.querySelector(".sb-section-label__label")?.textContent).toBe("Preferences");
  });

  it("reflects the prop into the attribute and the attribute back into the prop", async () => {
    const el = create({ label: "Workouts" });
    await flush();
    expect(el.getAttribute("label")).toBe("Workouts");

    el.setAttribute("label", "From markup");
    await flush();
    expect(el.label).toBe("From markup");
    expect(el.querySelector(".sb-section-label__label")?.textContent).toBe("From markup");

    el.label = "Again";
    await flush();
    expect(el.getAttribute("label")).toBe("Again");
    expect(el.querySelector(".sb-section-label__label")?.textContent).toBe("Again");

    // A nullish assignment through the property normalises to "" (master sample).
    el.label = null as unknown as string;
    await flush();
    expect(el.label).toBe("");
    expect(el.querySelector(".sb-section-label__label")?.textContent).toBe(
      t("components.sectionLabel.label")
    );
  });

  it("keeps its one child across renders", async () => {
    const el = create(sectionLabelFixture);
    await flush();
    const before = el.querySelector(".sb-section-label__label");

    el.label = "Other";
    await flush();

    expect(el.children).toHaveLength(1);
    expect(el.querySelector(".sb-section-label__label")).toBe(before);
  });

  it("is not an interactive control and emits nothing", async () => {
    const el = create(sectionLabelFixture);
    await flush();
    const events: Event[] = [];
    el.addEventListener("sb-action", (event) => events.push(event));

    el.click();
    expect(events).toHaveLength(0);
    expect(el.getAttribute("role")).toBeNull();
    expect(el.hasAttribute("tabindex")).toBe(false);
  });
});

describe("SectionLabel stylesheet", () => {
  it("carries no colour or size literal", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(css).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("is the type.title.section heading in color.text.primary, sentence case", () => {
    expect(css).toContain("font-size: var(--type-title-section);");
    expect(css).toContain("font-weight: 600;");
    expect(css).toContain("line-height: 1.3334;");
    expect(css).toContain("color: var(--color-text-primary);");
    expect(css).not.toContain("text-transform");
    expect(css).not.toContain("letter-spacing");
    expect(css).not.toContain("--type-label");
  });

  it("is fluid and never a fixed page width", () => {
    expect(css).toContain("inline-size: 100%;");
    expect(css).toContain("min-inline-size: 0;");
    expect(css).toContain("min-block-size: calc(var(--space-5) + var(--space-1));");
    expect(unresolvedVars(css)).toEqual([]);
  });
});

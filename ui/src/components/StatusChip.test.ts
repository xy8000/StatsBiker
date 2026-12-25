// cmp / chip-status DOM tests (UI-05): the dot and the state word render from
// the label prop (catalogue default), the chip is not interactive, and the
// stylesheet uses the contract's two colours on the pill of the master.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { statusChipFixture } from "../../tests/fixtures/status-chip";
import { t } from "../copy/strings";
import { StatusChip } from "./StatusChip";

const css = stripComments(readCss("src/components/StatusChip.css"));

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): StatusChip {
  const el = document.createElement("sb-status-chip") as StatusChip;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("StatusChip rendering", () => {
  it("renders the dot then the state word in fixed order", async () => {
    const el = create(statusChipFixture);
    await flush();

    expect(el.classList.contains("sb-status-chip")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-status-chip__dot",
      "sb-status-chip__label"
    ]);
    expect(el.querySelector(".sb-status-chip__label")?.textContent).toBe(
      statusChipFixture.label
    );
    expect(el.querySelector(".sb-status-chip__label")?.textContent).toBe("Synced");
    expect(el.querySelector(".sb-status-chip__dot")?.getAttribute("aria-hidden")).toBe(
      "true"
    );
  });

  it("defaults the label to the catalogue's master sample", async () => {
    const el = create();
    await flush();

    expect(el.label).toBe("");
    expect(el.querySelector(".sb-status-chip__label")?.textContent).toBe(
      t("components.statusChip.label")
    );
  });

  it("reflects the prop into the attribute and the attribute back into the prop", async () => {
    const el = create({ label: "Pending" });
    await flush();
    expect(el.getAttribute("label")).toBe("Pending");
    expect(el.querySelector(".sb-status-chip__label")?.textContent).toBe("Pending");

    el.setAttribute("label", "Quorum 2 of 3");
    await flush();
    expect(el.label).toBe("Quorum 2 of 3");
    expect(el.querySelector(".sb-status-chip__label")?.textContent).toBe(
      "Quorum 2 of 3"
    );

    // A nullish assignment through the property normalises to "".
    el.label = null as unknown as string;
    await flush();
    expect(el.label).toBe("");
    expect(el.getAttribute("label")).toBe("");
  });

  it("keeps its two children across renders", async () => {
    const el = create(statusChipFixture);
    await flush();
    const before = [...el.children];

    el.label = "Ready";
    await flush();

    expect([...el.children]).toEqual(before);
    expect(el.querySelector(".sb-status-chip__label")?.textContent).toBe("Ready");
  });

  it("is not a button: no role, no tabindex, no action event", async () => {
    const el = create(statusChipFixture);
    await flush();
    const events: Event[] = [];
    el.addEventListener("sb-action", (event) => events.push(event));

    el.click();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));

    expect(events).toHaveLength(0);
    expect(el.getAttribute("role")).toBeNull();
    expect(el.hasAttribute("tabindex")).toBe(false);
  });
});

describe("StatusChip stylesheet", () => {
  it("carries no colour or size literal beyond the 6 px dot and the 120 px pill floor", () => {
    expect(colourLiterals(css)).toEqual([]);
    const withoutDrawnGeometry = css
      .replace(/(?:inline|block)-size:\s*6px;/g, "")
      .replace(/min-inline-size:\s*120px;/g, "");
    expect(withoutDrawnGeometry).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("uses the contract's raised fill and secondary text on the pill", () => {
    expect(css).toContain("background-color: var(--color-bg-raised);");
    expect(css).toContain("color: var(--color-text-secondary);");
    expect(css).toContain("border-radius: var(--radius-pill);");
    expect(css).toContain("min-block-size: var(--space-5);");
    expect(css).toContain("padding-inline: var(--space-3);");
    // The dot inherits the label colour: the master binds no severity token.
    expect(css).toContain("background-color: currentColor;");
  });

  it("sets the state word in type.label 600 and nothing else", () => {
    expect(css).toContain("font-size: var(--type-label);");
    expect(css).toContain("font-weight: 600;");
    expect(css).toContain("text-overflow: ellipsis;");
    expect(css).not.toContain("cursor: pointer");
    expect(css).not.toContain("--color-status-");
    expect(unresolvedVars(css)).toEqual([]);
  });
});

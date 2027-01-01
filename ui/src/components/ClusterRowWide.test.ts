// cmp / cluster-row-wide DOM tests: the six facts and the rule in fixed
// order, the catalogue defaults, attribute / property reflection, the
// collapsed slots, the display-only contract and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { t } from "../copy/strings";
import { ClusterRowWide } from "./ClusterRowWide";

const css = stripComments(readCss("src/components/ClusterRowWide.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

const SAMPLE = {
  name: "Pixel 8",
  role: "phone",
  owns: "Wi-Fi",
  controls: "id a41f",
  fence: "paired",
  state: "nearby"
};

function create(props: Record<string, unknown> = {}): ClusterRowWide {
  const el = document.createElement("sb-cluster-row-wide") as ClusterRowWide;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ClusterRowWide rendering", () => {
  it("renders dot, the six facts and the rule in fixed order", async () => {
    const el = create(SAMPLE);
    await flush();

    expect(el.classList.contains("sb-cluster-row-wide")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-cluster-row-wide__dot",
      "sb-cluster-row-wide__name",
      "sb-cluster-row-wide__role",
      "sb-cluster-row-wide__owns",
      "sb-cluster-row-wide__controls",
      "sb-cluster-row-wide__fence",
      "sb-cluster-row-wide__trail",
      "sb-cluster-row-wide__rule"
    ]);
    // issue 513: the trailing column holds the state word then the action slot.
    expect(
      [...(el.querySelector(".sb-cluster-row-wide__trail")?.children ?? [])].map(
        (child) => child.className
      )
    ).toEqual(["sb-cluster-row-wide__state", "sb-cluster-row-wide__action"]);
    expect(el.querySelector(".sb-cluster-row-wide__name")?.textContent).toBe("Pixel 8");
    expect(el.querySelector(".sb-cluster-row-wide__role")?.textContent).toBe("phone");
    expect(el.querySelector(".sb-cluster-row-wide__owns")?.textContent).toBe("Wi-Fi");
    expect(el.querySelector(".sb-cluster-row-wide__controls")?.textContent).toBe("id a41f");
    expect(el.querySelector(".sb-cluster-row-wide__fence")?.textContent).toBe("paired");
    expect(el.querySelector(".sb-cluster-row-wide__state")?.textContent).toBe("nearby");
    expect(el.querySelector(".sb-cluster-row-wide__dot")?.getAttribute("aria-hidden")).toBe("true");
    expect(el.querySelector(".sb-cluster-row-wide__rule")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("defaults to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-cluster-row-wide__name")?.textContent).toBe(
      t("components.clusterRowWide.name")
    );
    expect(el.querySelector(".sb-cluster-row-wide__role")?.textContent).toBe(
      t("components.clusterRowWide.role")
    );
    expect(el.querySelector(".sb-cluster-row-wide__owns")?.textContent).toBe(
      t("components.clusterRowWide.owns")
    );
    expect(el.querySelector(".sb-cluster-row-wide__controls")?.textContent).toBe(
      t("components.clusterRowWide.controls")
    );
    expect(el.querySelector(".sb-cluster-row-wide__fence")?.textContent).toBe(
      t("components.clusterRowWide.fence")
    );
    expect(el.querySelector(".sb-cluster-row-wide__state")?.textContent).toBe(
      t("components.clusterRowWide.state")
    );
  });

  it("exposes the rendered strings through its display getters", async () => {
    const el = create(SAMPLE);
    await flush();

    expect(el.displayName).toBe("Pixel 8");
    expect(el.displayState).toBe("nearby");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(SAMPLE);
    await flush();

    expect(el.getAttribute("name")).toBe("Pixel 8");
    expect(el.getAttribute("state")).toBe("nearby");

    el.setAttribute("name", "ThinkPad");
    el.role = "laptop";
    el.setAttribute("owns", "Wired");
    el.setAttribute("controls", "id 8f3c");
    el.setAttribute("fence", "connected");
    el.setAttribute("state", "connected");
    await flush();
    expect(el.name).toBe("ThinkPad");
    expect(el.role).toBe("laptop");
    expect(el.owns).toBe("Wired");
    expect(el.controls).toBe("id 8f3c");
    expect(el.fence).toBe("connected");
    expect(el.state).toBe("connected");
    expect(el.querySelector(".sb-cluster-row-wide__name")?.textContent).toBe("ThinkPad");

    // A nullish assignment through the property normalises to "".
    el.name = null as unknown as string;
    el.role = null as unknown as string;
    el.owns = null as unknown as string;
    el.controls = null as unknown as string;
    el.fence = null as unknown as string;
    el.state = null as unknown as string;
    await flush();
    expect(el.name).toBe("");
    expect(el.role).toBe("");
    expect(el.owns).toBe("");
    expect(el.controls).toBe("");
    expect(el.fence).toBe("");
    expect(el.state).toBe("");
    expect(el.getAttribute("name")).toBe("");
    expect(el.getAttribute("data-role")).toBe("");
  });

  it("collapses a slot whose prop is empty", async () => {
    const el = create({ ...SAMPLE, fence: "", controls: "" });
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-cluster-row-wide__fence")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-cluster-row-wide__controls")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-cluster-row-wide__name")?.hidden).toBe(false);
  });

  it("renders the optional DEVICE subline and collapses it when empty (issue 638)", async () => {
    const el = create({ ...SAMPLE, subline: "this device · id d47e" });
    await flush();

    const subline = el.querySelector<HTMLElement>(".sb-cluster-row-wide__subline");
    expect(el.getAttribute("subline")).toBe("this device · id d47e");
    expect(subline?.hidden).toBe(false);
    expect(subline?.textContent).toBe("this device · id d47e");
    // The cell text carries both lines; without a subline it reads the name alone.
    expect(el.querySelector(".sb-cluster-row-wide__name")?.textContent).toBe(
      "Pixel 8this device · id d47e"
    );

    el.subline = "";
    await flush();
    expect(subline?.hidden).toBe(true);
    expect(el.querySelector(".sb-cluster-row-wide__name")?.textContent).toBe("Pixel 8");

    // A NAME-only change keeps the rendered name-text in step, and an empty
    // name with a subline keeps the cell.
    el.name = "";
    el.subline = "this device";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-cluster-row-wide__name-text")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-cluster-row-wide__name")?.hidden).toBe(false);
    el.subline = null as unknown as string;
    await flush();
    expect(el.subline).toBe("");
  });

  it("marks the text slots as table cells (issue 634)", async () => {
    const el = create(SAMPLE);
    await flush();

    for (const slot of ["name", "role", "owns", "controls", "fence", "trail"]) {
      expect(
        el.querySelector(`.sb-cluster-row-wide__${slot}`)?.getAttribute("role"),
        slot
      ).toBe("cell");
    }
    // The dot and the rule stay out of the accessibility tree.
    expect(el.querySelector(".sb-cluster-row-wide__dot")?.getAttribute("role")).toBeNull();
    expect(el.querySelector(".sb-cluster-row-wide__rule")?.getAttribute("role")).toBeNull();
  });

  it("is display-only: no role, no tabindex, no control and no action", async () => {
    const el = create(SAMPLE);
    await flush();

    expect(el.hasAttribute("role")).toBe(false);
    expect(el.hasAttribute("tabindex")).toBe(false);
    expect(el.querySelectorAll("button")).toHaveLength(0);
    const events: unknown[] = [];
    el.addEventListener("sb-action", (event) => events.push(event));
    el.click();
    expect(events).toEqual([]);
  });

  it("ignores an unchanged assignment for every prop", async () => {
    const el = create(SAMPLE);
    await flush();
    const attrsBefore = [...el.attributes].map((attr) => `${attr.name}=${attr.value}`).join("|");
    el.name = SAMPLE.name;
    el.role = SAMPLE.role;
    el.owns = SAMPLE.owns;
    el.controls = SAMPLE.controls;
    el.fence = SAMPLE.fence;
    el.state = SAMPLE.state;
    await flush();
    const attrsAfter = [...el.attributes].map((attr) => `${attr.name}=${attr.value}`).join("|");
    expect(attrsAfter).toBe(attrsBefore);
    // The role prop mirrors into data-role, never into the ARIA role attribute.
    expect(el.getAttribute("data-role")).toBe(SAMPLE.role);
    expect(el.hasAttribute("role")).toBe(false);
  });

  it("exposes one persistent action slot that a re-render never clears (issue 513)", async () => {
    const el = create(SAMPLE);
    await flush();
    const slot = el.actionSlot;
    expect(slot.className).toBe("sb-cluster-row-wide__action");
    expect(el.actionSlot).toBe(slot);
    const button = document.createElement("button");
    button.textContent = "Unpair";
    slot.append(button);

    el.state = "not reachable";
    await flush();
    expect(el.actionSlot).toBe(slot);
    expect(el.querySelector(".sb-cluster-row-wide__action > button")).toBe(button);
    expect(slot.textContent).toBe("Unpair");
  });
  it("marks the name text as a one-line name cell with the full name in title (issue 732)", async () => {
    const long = "Garmin HRM-Pro Plus Heart Rate Monitor:1234567890";
    const el = create({ ...SAMPLE, name: long });
    await flush();
    const nameText = el.querySelector<HTMLElement>(".sb-cluster-row-wide__name-text");
    expect(nameText?.classList.contains("sb-name-cell")).toBe(true);
    expect(nameText?.textContent).toBe(long);
    expect(nameText?.getAttribute("title")).toBe(long);
  });
});

describe("ClusterRowWide stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the grid geometry", () => {
    for (const token of [
      "--color-border-subtle",
      "--color-status-success",
      "--color-text-primary",
      "--color-text-secondary",
      "--type-body",
      "--type-label",
      "--space-4"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toContain("display: grid");
    expect(css).toContain("grid-template-columns: var(--cluster-row-columns)");
    expect(css).toContain(".sb-cluster-row-wide [hidden]");
    expect(css).not.toContain("@media");
    expect(css).not.toMatch(/(^|[^-])width:/);
    // The track list lives once in base.css and the caption row reads it too.
    const base = stripComments(readCss("src/theme/base.css"));
    expect(base).toContain("--cluster-row-columns:");
    expect(base).toContain("minmax(min-content, 1.2fr)");
    expect(base).toContain("--cluster-lease-columns:");
  });

  it("keeps the action slot in the trailing column and collapses it when empty (issue 513)", () => {
    expect(css).toContain(".sb-cluster-row-wide__trail");
    expect(css).toContain(".sb-cluster-row-wide__action:empty");
    expect(css).toContain("min-inline-size: max-content");
    // The trailing column grows to the action and yields the fr columns (the
    // track list itself lives in base.css since issue 634).
    expect(css).not.toContain("row-actions");
  });

  it("styles the captioned STATE cell and the subline (issues 632, 634, 638)", () => {
    expect(css).toContain(".sb-cluster-row-wide__subline");
    expect(css).toMatch(
      /\.sb-cluster-row-wide__controls\s*\{[^}]*font-weight:\s*600;[^}]*color:\s*var\(--color-text-primary\);/
    );
    expect(css).toMatch(/\.sb-cluster-row-wide__subline\s*\{[^}]*color:\s*var\(--color-text-secondary\);/);
  });
});

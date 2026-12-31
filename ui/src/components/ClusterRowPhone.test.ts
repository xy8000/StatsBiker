// cmp / cluster-row-phone DOM tests: dot, name, meta, state and the rule in
// fixed order, the catalogue defaults, attribute / property reflection, the
// collapsed slots, the display-only contract and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { t } from "../copy/strings";
import { ClusterRowPhone } from "./ClusterRowPhone";

const css = stripComments(readCss("src/components/ClusterRowPhone.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

const SAMPLE = {
  name: "Pixel 8",
  meta: "phone · Wi-Fi · id a41f",
  state: "nearby"
};

function create(props: Record<string, unknown> = {}): ClusterRowPhone {
  const el = document.createElement("sb-cluster-row-phone") as ClusterRowPhone;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ClusterRowPhone rendering", () => {
  it("renders dot, name, meta, state and the rule in fixed order", async () => {
    const el = create(SAMPLE);
    await flush();

    expect(el.classList.contains("sb-cluster-row-phone")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-cluster-row-phone__dot",
      "sb-cluster-row-phone__name sb-name-cell",
      "sb-cluster-row-phone__meta",
      "sb-cluster-row-phone__trail",
      "sb-cluster-row-phone__rule"
    ]);
    // issue 513: the trailing area holds the connection slot, the state word
    // then the action slot (issue 633: device rows carry the link indicator).
    expect(
      [...(el.querySelector(".sb-cluster-row-phone__trail")?.children ?? [])].map(
        (child) => child.className
      )
    ).toEqual([
      "sb-cluster-row-phone__connection",
      "sb-cluster-row-phone__state",
      "sb-cluster-row-phone__action"
    ]);
    expect(el.querySelector(".sb-cluster-row-phone__name")?.textContent).toBe("Pixel 8");
    expect(el.querySelector(".sb-cluster-row-phone__meta")?.textContent).toBe(
      "phone · Wi-Fi · id a41f"
    );
    expect(el.querySelector(".sb-cluster-row-phone__state")?.textContent).toBe("nearby");
    expect(el.querySelector(".sb-cluster-row-phone__dot")?.getAttribute("aria-hidden")).toBe("true");
    expect(el.querySelector(".sb-cluster-row-phone__rule")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("defaults to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-cluster-row-phone__name")?.textContent).toBe(
      t("components.clusterRowPhone.name")
    );
    expect(el.querySelector(".sb-cluster-row-phone__meta")?.textContent).toBe(
      t("components.clusterRowPhone.meta")
    );
    expect(el.querySelector(".sb-cluster-row-phone__state")?.textContent).toBe(
      t("components.clusterRowPhone.state")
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
    expect(el.getAttribute("meta")).toBe("phone · Wi-Fi · id a41f");
    expect(el.getAttribute("state")).toBe("nearby");

    el.setAttribute("name", "LP-XPS 15");
    el.setAttribute("meta", "laptop · Wired · id 8f3c");
    el.setAttribute("state", "this device");
    await flush();
    expect(el.name).toBe("LP-XPS 15");
    expect(el.meta).toBe("laptop · Wired · id 8f3c");
    expect(el.state).toBe("this device");

    el.name = null as unknown as string;
    el.meta = null as unknown as string;
    el.state = null as unknown as string;
    await flush();
    expect(el.name).toBe("");
    expect(el.meta).toBe("");
    expect(el.state).toBe("");
  });

  it("collapses a slot whose prop is empty", async () => {
    const el = create({ ...SAMPLE, meta: "", state: "" });
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-cluster-row-phone__meta")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-cluster-row-phone__state")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-cluster-row-phone__name")?.hidden).toBe(false);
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
    el.name = SAMPLE.name;
    el.meta = SAMPLE.meta;
    el.state = SAMPLE.state;
    await flush();
    expect(el.getAttribute("name")).toBe(SAMPLE.name);
    expect(el.getAttribute("meta")).toBe(SAMPLE.meta);
    expect(el.getAttribute("state")).toBe(SAMPLE.state);
  });

  it("exposes one persistent action slot that a re-render never clears (issue 513)", async () => {
    const el = create(SAMPLE);
    await flush();
    const slot = el.actionSlot;
    expect(slot.className).toBe("sb-cluster-row-phone__action");
    expect(el.actionSlot).toBe(slot);
    const button = document.createElement("button");
    button.textContent = "Pair…";
    slot.append(button);

    el.state = "connected";
    await flush();
    expect(el.actionSlot).toBe(slot);
    expect(el.querySelector(".sb-cluster-row-phone__action > button")).toBe(button);
    expect(slot.textContent).toBe("Pair…");
  });
  it("marks the name as a one-line name cell with the full name in title (issue 732)", async () => {
    const long = "Garmin HRM-Pro Plus Heart Rate Monitor:1234567890";
    const el = create({ ...SAMPLE, name: long });
    await flush();
    const name = el.querySelector<HTMLElement>(".sb-cluster-row-phone__name");
    expect(name?.classList.contains("sb-name-cell")).toBe(true);
    expect(name?.textContent).toBe(long);
    expect(name?.getAttribute("title")).toBe(long);
  });
});

describe("ClusterRowPhone stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the grid geometry", () => {
    for (const token of [
      "--color-border-subtle",
      "--color-text-primary",
      "--color-text-secondary",
      "--type-body",
      "--type-label",
      "--space-8"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toContain("display: grid");
    expect(css).toContain(".sb-cluster-row-phone [hidden]");
    expect(css).not.toContain("@media");
    expect(css).not.toMatch(/(^|[^-])width:/);
  });

  it("keeps the action slot in the trailing area and collapses it when empty (issue 513)", () => {
    expect(css).toContain(".sb-cluster-row-phone__trail");
    expect(css).toContain(".sb-cluster-row-phone__action:empty");
    expect(css).toContain("min-inline-size: max-content");
    // The action is a grid area of the row, never a sibling bar under it.
    expect(css).toContain('"dot name trail"');
    expect(css).not.toContain("row-actions");
  });
});

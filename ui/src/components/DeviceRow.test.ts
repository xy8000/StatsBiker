// cmp / device-row DOM tests (UI-10): the master's regions in fixed order
// (dot, name, meta, state word), the catalogue defaults, the tone attribute,
// the collapsed meta / state (a status is a dot plus a word), attribute /
// property reflection and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { deviceRowFixture } from "../../tests/fixtures/device-row";
import { t } from "../copy/strings";
import { DeviceRow } from "./DeviceRow";

const css = stripComments(readCss("src/components/DeviceRow.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): DeviceRow {
  const el = document.createElement("sb-device-row") as DeviceRow;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("DeviceRow rendering", () => {
  it("renders the dot, name, meta and state word in the master's fixed order", async () => {
    const el = create(deviceRowFixture);
    await flush();

    expect(el.classList.contains("sb-device-row")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-device-row__dot",
      "sb-device-row__name sb-name-cell",
      "sb-device-row__meta",
      "sb-device-row__state"
    ]);
    expect(el.querySelector(".sb-device-row__dot")?.getAttribute("aria-hidden")).toBe("true");
    expect(el.querySelector(".sb-device-row__name")?.textContent).toBe(deviceRowFixture.name);
    expect(el.querySelector(".sb-device-row__meta")?.textContent).toBe(deviceRowFixture.meta);
    expect(el.querySelector(".sb-device-row__state")?.textContent).toBe(deviceRowFixture.state);
    expect(el.getAttribute("data-tone")).toBe("success");
  });

  it("defaults every text to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-device-row__name")?.textContent).toBe(
      t("components.deviceRow.name")
    );
    expect(el.querySelector(".sb-device-row__meta")?.textContent).toBe(
      t("components.deviceRow.meta")
    );
    expect(el.querySelector(".sb-device-row__state")?.textContent).toBe(
      t("components.deviceRow.state")
    );
    expect(el.tone).toBe("brand");
    expect(el.getAttribute("data-tone")).toBe("brand");
  });

  it("exposes the rendered strings through its display getters", async () => {
    const el = create(deviceRowFixture);
    await flush();

    expect(el.displayName).toBe(deviceRowFixture.name);
    expect(el.displayMeta).toBe(deviceRowFixture.meta);
    expect(el.displayState).toBe(deviceRowFixture.state);
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(deviceRowFixture);
    await flush();

    expect(el.getAttribute("name")).toBe("Garmin HRM");
    expect(el.getAttribute("meta")).toBe(t("screens.preRideCheck.deviceRole.heartRate"));
    expect(el.getAttribute("state")).toBe(t("screens.preRideCheck.deviceState.ready"));
    expect(el.getAttribute("tone")).toBe("success");

    el.setAttribute("name", "Tacx Flux S");
    el.setAttribute("state", "Lost");
    el.setAttribute("tone", "danger");
    await flush();
    expect(el.name).toBe("Tacx Flux S");
    expect(el.state).toBe("Lost");
    expect(el.tone).toBe("danger");
    expect(el.getAttribute("data-tone")).toBe("danger");
    expect(el.querySelector(".sb-device-row__name")?.textContent).toBe("Tacx Flux S");
  });

  it("collapses the meta line and the state word (with its dot) when cleared", async () => {
    const el = create(deviceRowFixture);
    await flush();

    el.meta = "";
    el.state = "";
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-device-row__meta")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-device-row__state")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-device-row__dot")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-device-row__name")?.hidden).toBe(false);
  });

  it("normalises an unknown tone to the master's brand tone", async () => {
    const el = create({ ...deviceRowFixture, tone: "chartreuse" });
    await flush();
    expect(el.tone).toBe("brand");
    expect(el.getAttribute("data-tone")).toBe("brand");
  });

  it("draws the shared busy ring beside the state word while busy (device report F2)", async () => {
    const el = create({ ...deviceRowFixture, state: "Connecting", busy: true });
    await flush();

    expect(el.busy).toBe(true);
    expect(el.hasAttribute("busy")).toBe(true);
    const ring = el.querySelector(".sb-device-row__state .sb-spinner");
    expect(ring?.className).toBe("sb-spinner sb-device-status__ring");
    expect(ring?.getAttribute("aria-hidden")).toBe("true");
    expect(el.querySelector(".sb-device-row__state")?.textContent).toBe("Connecting");

    // A resting row keeps the word and draws no ring.
    el.busy = false;
    await flush();
    expect(el.hasAttribute("busy")).toBe(false);
    expect(el.querySelector(".sb-device-row__state .sb-spinner")).toBeNull();
    expect(el.querySelector(".sb-device-row__state")?.textContent).toBe("Connecting");

    // The boolean attribute route sets the same state.
    el.setAttribute("busy", "");
    await flush();
    expect(el.busy).toBe(true);
    expect(el.querySelector(".sb-device-row__state .sb-spinner")).not.toBeNull();
  });
  it("marks the name as a one-line name cell with the full name in title (issue 732)", async () => {
    const long = "Garmin HRM-Pro Plus Heart Rate Monitor:1234567890";
    const el = create({ ...deviceRowFixture, name: long });
    await flush();
    const name = el.querySelector<HTMLElement>(".sb-device-row__name");
    expect(name?.classList.contains("sb-name-cell")).toBe(true);
    expect(name?.textContent).toBe(long);
    expect(name?.getAttribute("title")).toBe(long);

    const sample = create();
    await flush();
    const sampleName = sample.querySelector<HTMLElement>(".sb-device-row__name");
    expect(sampleName?.classList.contains("sb-name-cell")).toBe(true);
    expect(sampleName?.getAttribute("title")).toBe(t("components.deviceRow.name"));
  });
});

describe("DeviceRow stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens", () => {
    for (const token of [
      "--color-accent-brand",
      "--color-border-subtle",
      "--color-status-success",
      "--color-status-warning",
      "--color-status-danger",
      "--color-text-primary",
      "--color-text-secondary"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).not.toContain("@media");
  });

  it("draws the master's 6 px dot, 16/600 name and bottom rule", () => {
    expect(css).toContain("inline-size: 6px");
    expect(css).toContain("block-size: 6px");
    expect(css).toContain("font-size: var(--type-body)");
    expect(css).toContain("border-block-end: 1px solid var(--color-border-subtle)");
    expect(css).toContain(".sb-device-row [hidden]");
  });

  it("draws the 48 px compact row geometry (issue 737)", () => {
    expect(css).toContain("min-block-size: var(--space-7)");
    expect(css).toContain("padding-block: var(--space-1)");
    expect(css).toContain("row-gap: 0");
    expect(css).toContain("align-content: center");
    expect(css).not.toContain("calc(var(--space-7) + var(--space-3))");
  });
});

describe("DeviceRow busy ring identity (issue 731)", () => {
  it("keeps the same ring node across a re-render while busy stays true", async () => {
    const el = create({ name: "Row", meta: "Meta", state: "Connecting", busy: true });
    await flush();
    const ring = el.querySelector(".sb-spinner");
    expect(ring).not.toBeNull();

    el.meta = "Other meta";
    await flush();
    expect(el.querySelector(".sb-spinner")).toBe(ring);
    expect(el.querySelector(".sb-device-row__meta")?.textContent).toBe("Other meta");

    el.busy = false;
    await flush();
    expect(el.querySelector(".sb-spinner")).toBeNull();
    el.busy = true;
    await flush();
    expect(el.querySelector(".sb-spinner")).not.toBeNull();

    el.state = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-device-row__state")?.hidden).toBe(true);
    expect(el.querySelector(".sb-spinner")).toBeNull();
  });
});

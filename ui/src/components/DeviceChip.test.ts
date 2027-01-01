// cmp / device-chip DOM tests (UI-05): the dot and the label render from the
// label prop (catalogue default), the chip is not interactive (a chip is not a
// button, style-guide §20 rule 6) and the stylesheet resolves from tokens.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { deviceChipFixture } from "../../tests/fixtures/device-chip";
import { t } from "../copy/strings";
import { DeviceChip } from "./DeviceChip";

const css = stripComments(readCss("src/components/DeviceChip.css"));

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): DeviceChip {
  const el = document.createElement("sb-device-chip") as DeviceChip;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("DeviceChip rendering", () => {
  it("renders the status dot then the label in fixed order", async () => {
    const el = create(deviceChipFixture);
    await flush();

    expect(el.classList.contains("sb-device-chip")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-device-chip__dot",
      "sb-device-chip__label sb-name-cell"
    ]);
    expect(el.querySelector(".sb-device-chip__label")?.textContent).toBe(
      deviceChipFixture.label
    );
    expect(el.querySelector(".sb-device-chip__dot")?.getAttribute("aria-hidden")).toBe(
      "true"
    );
  });

  it("defaults the label to the catalogue's master sample", async () => {
    const el = create();
    await flush();

    expect(el.label).toBe("");
    expect(el.querySelector(".sb-device-chip__label")?.textContent).toBe(
      t("components.deviceChip.label")
    );
    expect(el.querySelector(".sb-device-chip__label")?.textContent).toBe("Kickr");
  });

  it("reflects the prop into the attribute and the attribute back into the prop", async () => {
    const el = create({ label: "Trainer · Kickr" });
    await flush();
    expect(el.getAttribute("label")).toBe("Trainer · Kickr");
    expect(el.querySelector(".sb-device-chip__label")?.textContent).toBe(
      "Trainer · Kickr"
    );

    el.setAttribute("label", "Power · Assioma");
    await flush();
    expect(el.label).toBe("Power · Assioma");
    expect(el.querySelector(".sb-device-chip__label")?.textContent).toBe(
      "Power · Assioma"
    );
  });

  it("keeps its two children across renders", async () => {
    const el = create(deviceChipFixture);
    await flush();
    const before = [...el.children];

    el.label = "Heart rate · HRM";
    await flush();

    expect([...el.children]).toEqual(before);
    expect(el.querySelector(".sb-device-chip__label")?.textContent).toBe(
      "Heart rate · HRM"
    );
  });

  it("is not a button: no role, no tabindex, no action event", async () => {
    const el = create(deviceChipFixture);
    await flush();
    const events: Event[] = [];
    el.addEventListener("sb-action", (event) => events.push(event));

    el.click();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));

    expect(events).toHaveLength(0);
    expect(el.getAttribute("role")).toBeNull();
    expect(el.hasAttribute("tabindex")).toBe(false);
  });
  it("marks the label as a one-line name cell with the full label in title (issue 732)", async () => {
    const long = "Trainer · Garmin HRM-Pro Plus Heart Rate Monitor:1234567890";
    const el = create({ label: long });
    await flush();
    const label = el.querySelector<HTMLElement>(".sb-device-chip__label");
    expect(label?.classList.contains("sb-name-cell")).toBe(true);
    expect(label?.textContent).toBe(long);
    expect(label?.getAttribute("title")).toBe(long);
  });
});

describe("DeviceChip stylesheet", () => {
  it("carries no colour or size literal beyond the 6 px status dot", () => {
    expect(colourLiterals(css)).toEqual([]);
    const withoutDot = css.replace(/(?:inline|block)-size:\s*6px;/g, "");
    expect(withoutDot).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("uses the contract's dot and label tokens at the master's 12/400", () => {
    for (const token of [
      "--color-status-success",
      "--color-text-secondary",
      "--type-label",
      "--radius-pill",
      "--space-1",
      "--space-2",
      "--space-4",
      "--space-6",
      "--space-8"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
    expect(css).toContain("font-size: var(--type-label);");
    expect(css).toContain("font-weight: 400;");
  });

  it("has no fill or stroke of its own (a chip is not a button)", () => {
    expect(css).not.toContain("--color-accent");
    expect(css).not.toContain("cursor: pointer");
    expect(css).not.toContain("border:");
    expect(unresolvedVars(css)).toEqual([]);
  });
});

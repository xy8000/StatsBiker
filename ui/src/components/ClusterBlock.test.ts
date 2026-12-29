// cmp / cluster-block DOM tests: the raised block, its persistent content
// slot (children projected there survive a re-render) and the stylesheet
// contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { ClusterBlock } from "./ClusterBlock";

const css = stripComments(readCss("src/components/ClusterBlock.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

afterEach(() => {
  document.body.replaceChildren();
});

describe("ClusterBlock rendering", () => {
  it("renders the content column and keeps projected nodes across a re-render", async () => {
    const el = document.createElement("sb-cluster-block") as ClusterBlock;
    document.body.appendChild(el);
    await flush();

    expect(el.classList.contains("sb-cluster-block")).toBe(true);
    expect(el.children).toHaveLength(1);
    expect(el.firstElementChild?.className).toBe("sb-cluster-block__content");

    const slot = el.contentSlot;
    expect(slot).toBe(el.contentSlot);
    const section = document.createElement("section");
    section.textContent = "THIS DEVICE";
    slot.append(section);

    el.requestRender();
    await flush();
    expect(el.contentSlot.firstElementChild).toBe(section);
    expect(el.children).toHaveLength(1);
  });

  it("is a plain container: no role, no tabindex, no control", async () => {
    const el = document.createElement("sb-cluster-block") as ClusterBlock;
    document.body.appendChild(el);
    await flush();

    expect(el.hasAttribute("role")).toBe(false);
    expect(el.hasAttribute("tabindex")).toBe(false);
    expect(el.querySelectorAll("button")).toHaveLength(0);
  });
});

describe("ClusterBlock stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the panel geometry", () => {
    for (const token of [
      "--color-bg-raised",
      "--color-border-subtle",
      "--radius-md",
      "--space-5"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toContain("display: flex");
    expect(css).not.toContain("@media");
    expect(css).not.toMatch(/(^|[^-])width:/);
  });
});

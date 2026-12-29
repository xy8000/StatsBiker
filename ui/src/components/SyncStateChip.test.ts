// cmp / sync-state-chip DOM tests (UI-37; issue 550 ride-log words): the dot
// and the label in fixed order, the five D-V4-9 state words plus the three
// ride-log words (label + dot colour hook), the master's default variant, an
// unknown word printed as itself, attribute / property reflection and the
// stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { syncStateChipFixture } from "../../tests/fixtures/sync-state-chip";
import { t } from "../copy/strings";
import { SyncStateChip, syncStateLabel } from "./SyncStateChip";

const css = stripComments(readCss("src/components/SyncStateChip.css"));
const flush = async (turns = 3): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): SyncStateChip {
  const el = document.createElement("sb-sync-state-chip") as SyncStateChip;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("SyncStateChip rendering", () => {
  it("renders the dot and the label in fixed order", async () => {
    const el = create(syncStateChipFixture);
    await flush();

    expect(el.classList.contains("sb-sync-state-chip")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-sync-state-chip__dot",
      "sb-sync-state-chip__label"
    ]);
    expect(el.querySelector(".sb-sync-state-chip__dot")?.getAttribute("aria-hidden")).toBe("true");
    expect(el.querySelector(".sb-sync-state-chip__label")?.textContent).toBe(
      t("components.syncStateChip.conflict")
    );
    expect(el.getAttribute("data-state")).toBe("conflict");
  });

  it("defaults to the master's default variant Synced from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.state).toBe("");
    expect(el.displayState).toBe("synced");
    expect(el.getAttribute("data-state")).toBe("synced");
    expect(el.querySelector(".sb-sync-state-chip__label")?.textContent).toBe(
      t("components.syncStateChip.synced")
    );
  });

  it("renders each of the eight state words with its label", async () => {
    const words: Array<[string, string]> = [
      ["synced", "Synced"],
      ["queued", "Queued"],
      ["uploading", "Uploading"],
      ["conflict", "Conflict"],
      ["failed", "Failed"],
      ["notConfigured", "Not configured"],
      ["localOnly", "Local only"],
      ["pending", "Pending"]
    ];
    for (const [word, expected] of words) {
      const el = create({ state: word });
      await flush();
      expect(el.getAttribute("data-state")).toBe(word);
      expect(el.querySelector(".sb-sync-state-chip__label")?.textContent).toBe(expected);
      expect(syncStateLabel(word)).toBe(expected);
      el.remove();
    }
  });

  it("prints an unknown state word as itself on the neutral dot", async () => {
    const el = create({ state: "importing" });
    await flush();

    expect(el.getAttribute("data-state")).toBe("importing");
    expect(el.querySelector(".sb-sync-state-chip__label")?.textContent).toBe("importing");
    expect(syncStateLabel("importing")).toBe("importing");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(syncStateChipFixture);
    await flush();
    expect(el.getAttribute("state")).toBe(syncStateChipFixture.state);

    el.setAttribute("state", "uploading");
    await flush();
    expect(el.state).toBe("uploading");
    expect(el.querySelector(".sb-sync-state-chip__label")?.textContent).toBe(
      t("components.syncStateChip.uploading")
    );

    // Setting the same value again is a no-op (no second render).
    const label = el.querySelector(".sb-sync-state-chip__label");
    el.state = "uploading";
    await flush();
    expect(el.querySelector(".sb-sync-state-chip__label")).toBe(label);

    // Clearing falls back to the default variant.
    el.state = "";
    await flush();
    expect(el.displayState).toBe("synced");
    expect(el.getAttribute("state")).toBe("");

    // A nullish assignment through the property normalises to "".
    el.state = "failed";
    await flush();
    el.state = null as unknown as string;
    await flush();
    expect(el.state).toBe("");
    expect(el.displayState).toBe("synced");
  });

  it("keeps the same dot and label nodes across renders", async () => {
    const el = create(syncStateChipFixture);
    await flush();
    const dot = el.querySelector(".sb-sync-state-chip__dot");
    el.state = "failed";
    await flush();
    expect(el.querySelector(".sb-sync-state-chip__dot")).toBe(dot);
  });
});

describe("SyncStateChip stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the chip geometry", () => {
    for (const token of [
      "--color-bg-raised",
      "--color-text-secondary",
      "--color-status-success",
      "--color-accent-brand",
      "--color-status-warning",
      "--color-status-danger",
      "--radius-pill",
      "--type-label"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toContain("min-inline-size: 120px");
    expect(css).toContain("min-block-size: var(--space-5)");
    expect(css).not.toContain("@media");
    expect(css).not.toContain("hover");
  });
});

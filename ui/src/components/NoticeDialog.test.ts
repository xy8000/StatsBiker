// cmp / notice-dialog DOM tests (UI-14): the card anatomy (severity mark,
// title, body, the two fixed slots Pause then Sim, the cooldown caption and
// its 2 px track), the actionable / recoverable actionability contract
// (NTC-04: two slots in fixed order and equal width, or no action group at
// all), the countdown caption and track share, the Tone=warning default,
// attribute / property reflection and the stylesheet contract.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { noticeDialogFixture } from "../../tests/fixtures/notice-dialog";
import { t } from "../copy/strings";
import { NoticeDialog } from "./NoticeDialog";

const css = stripComments(readCss("src/components/NoticeDialog.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): NoticeDialog {
  const el = document.createElement("sb-notice-dialog") as NoticeDialog;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

function slots(el: NoticeDialog): HTMLButtonElement[] {
  return [...el.querySelectorAll<HTMLButtonElement>(".sb-notice-dialog__slot")];
}

describe("NoticeDialog rendering", () => {
  it("renders the master card: severity mark, title, body, slots, caption, track", async () => {
    const el = create();
    await flush();

    expect(el.classList.contains("sb-notice-dialog")).toBe(true);
    expect(el.getAttribute("role")).toBe("dialog");
    expect(el.getAttribute("aria-modal")).toBe("true");

    const title = el.querySelector(".sb-notice-dialog__title") as HTMLElement;
    expect(title.tagName).toBe("H2");
    expect(title.textContent).toBe(t("components.noticeDialog.title"));
    expect(el.getAttribute("aria-labelledby")).toBe(title.id);
    expect(el.querySelector(".sb-notice-dialog__mark")?.textContent).toBe(
      t("components.noticeDialog.mark")
    );
    expect(el.querySelector(".sb-notice-dialog__triangle-path")?.getAttribute("d")).toBe(
      "M 8 2 L 15 14 L 1 14 Z"
    );
    expect(el.querySelector(".sb-notice-dialog__body")?.textContent).toBe(
      t("components.noticeDialog.body")
    );

    // The card's children in the master's fixed order (NFR-30).
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-notice-dialog__head",
      "sb-notice-dialog__body",
      "sb-notice-dialog__actions",
      "sb-notice-dialog__caption",
      "sb-notice-dialog__track"
    ]);
  });

  it("defaults to Tone=warning with the two fixed slots Pause then Sim", async () => {
    const el = create();
    await flush();

    expect(el.tone).toBe("warning");
    expect(el.getAttribute("data-tone")).toBe("warning");
    expect(el.actionability).toBe("actionable");
    expect(el.getAttribute("data-actionability")).toBe("actionable");

    const buttons = slots(el);
    expect(buttons).toHaveLength(2);
    expect(buttons.map((button) => button.getAttribute("data-slot"))).toEqual(["pause", "sim"]);
    expect(buttons.map((button) => button.textContent)).toEqual(["Pause", "Sim"]);
    // Equal size: the two slots share one class pair and one grid cell each
    // (one column each, CSS), so nothing can size one over the other.
    expect(buttons[0]?.classList.contains("sb-notice-dialog__slot")).toBe(true);
    expect(buttons[1]?.classList.contains("sb-notice-dialog__slot")).toBe(true);
    expect(buttons[0]?.classList.contains("sb-notice-dialog__slot-primary")).toBe(true);
    expect(buttons[1]?.classList.contains("sb-notice-dialog__slot-secondary")).toBe(true);
    expect(buttons[0]?.classList.contains("sb-notice-dialog__slot-secondary")).toBe(false);
    expect(buttons[1]?.classList.contains("sb-notice-dialog__slot-primary")).toBe(false);
    expect(buttons.every((button) => button.type === "button")).toBe(true);
  });

  it("draws only the slots the notice carries: Pause alone in SIM, no Sim control (NTC-04, NFR-30)", async () => {
    // SIM: the core sends `actions: ["pause"]` — the dialog renders exactly
    // that slot: no Sim button exists in the DOM (not hidden, absent).
    const el = create({ actions: ["pause"] });
    await flush();

    expect(el.actions).toEqual(["pause"]);
    expect(el.getAttribute("actions")).toBe("pause");
    const buttons = slots(el);
    expect(buttons).toHaveLength(1);
    expect(buttons.map((button) => button.getAttribute("data-slot"))).toEqual(["pause"]);
    expect(buttons[0]?.textContent).toBe("Pause");
    expect(buttons[0]?.classList.contains("sb-notice-dialog__slot-primary")).toBe(true);
    expect(el.querySelector('[data-slot="sim"]')).toBeNull();
    expect(el.querySelectorAll("button")).toHaveLength(1);
    // The group says how many slots it draws, so the CSS gives the one slot
    // the full width of the 44 px row.
    expect(el.querySelector(".sb-notice-dialog__actions")?.getAttribute("data-count")).toBe("1");

    // The slot list is the only rule: the same notice with both slots draws
    // both, in the fixed order (ERG), and the group counts two.
    el.actions = ["pause", "sim"];
    await flush();
    expect(slots(el).map((button) => button.getAttribute("data-slot"))).toEqual(["pause", "sim"]);
    expect(el.querySelector(".sb-notice-dialog__actions")?.getAttribute("data-count")).toBe("2");

    // The attribute form is the same state as the property.
    el.setAttribute("actions", "pause");
    await flush();
    expect(el.actions).toEqual(["pause"]);
    expect(slots(el).map((button) => button.getAttribute("data-slot"))).toEqual(["pause"]);

    // No slot at all: no group, even though the notice is actionable.
    el.actions = [];
    await flush();
    expect(el.querySelector(".sb-notice-dialog__actions")).toBeNull();
    expect(el.querySelectorAll("button")).toHaveLength(0);
  });

  it("renders no action group at all while the notice is recoverable (NTC-04)", async () => {
    const el = create({ ...noticeDialogFixture, actionability: "recoverable" });
    await flush();

    expect(el.getAttribute("data-actionability")).toBe("recoverable");
    expect(el.querySelector(".sb-notice-dialog__actions")).toBeNull();
    expect(el.querySelectorAll("button")).toHaveLength(0);
    expect(el.querySelector("[data-slot]")).toBeNull();
    // The description and the cooldown caption stay.
    expect(el.querySelector(".sb-notice-dialog__title")?.textContent).toBe("Trainer came back");
    expect(el.querySelector(".sb-notice-dialog__caption")?.textContent).toBe(
      "Clears itself in 3 s · logs cleared automatically"
    );
  });

  it("reveals the same two slots in fixed order when a recoverable notice escalates", async () => {
    const el = create({ actionability: "recoverable" });
    await flush();
    expect(slots(el)).toHaveLength(0);

    el.actionability = "actionable";
    await flush();
    const buttons = slots(el);
    expect(buttons.map((button) => button.getAttribute("data-slot"))).toEqual(["pause", "sim"]);
    // The action group returns between the body and the caption.
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-notice-dialog__head",
      "sb-notice-dialog__body",
      "sb-notice-dialog__actions",
      "sb-notice-dialog__caption",
      "sb-notice-dialog__track"
    ]);

    // The recovery case only adds a slot to the existing buttons: both rects
    // stay what they were (same elements, same class pair).
    const again = slots(el);
    expect(again[0]).toBe(buttons[0]);
    expect(again[1]).toBe(buttons[1]);
  });

  it("prints the countdown caption and fills the track from countdown-ms / cooldown-ms", async () => {
    const el = create();
    await flush();

    expect(el.countdownMs).toBe(8000);
    expect(el.countdownSeconds).toBe(8);
    expect(el.countdownShare).toBe(1);
    expect(el.querySelector(".sb-notice-dialog__caption")?.textContent).toBe(
      "Clears itself in 8 s · logs cleared automatically"
    );
    expect(el.querySelector<HTMLElement>(".sb-notice-dialog__fill")?.style.getPropertyValue("width")).toBe(
      "100.00%"
    );

    el.countdownMs = 3000;
    await flush();
    expect(el.countdownSeconds).toBe(3);
    expect(el.countdownShare).toBeCloseTo(0.375, 6);
    expect(el.querySelector(".sb-notice-dialog__caption")?.textContent).toBe(
      "Clears itself in 3 s · logs cleared automatically"
    );
    expect(el.querySelector<HTMLElement>(".sb-notice-dialog__fill")?.style.getPropertyValue("width")).toBe(
      "37.50%"
    );

    // Rounding up: 200 ms left still reads 1 s, 0 reads 0 (the screen closes
    // the dialog at the deadline).
    el.countdownMs = 200;
    await flush();
    expect(el.countdownSeconds).toBe(1);
    expect(el.querySelector(".sb-notice-dialog__caption")?.textContent).toBe(
      "Clears itself in 1 s · logs cleared automatically"
    );

    el.countdownMs = 0;
    await flush();
    expect(el.countdownSeconds).toBe(0);
    expect(el.countdownShare).toBe(0);
    expect(el.querySelector(".sb-notice-dialog__caption")?.textContent).toBe(
      "Clears itself in 0 s · logs cleared automatically"
    );
    expect(el.querySelector<HTMLElement>(".sb-notice-dialog__fill")?.style.getPropertyValue("width")).toBe(
      "0.00%"
    );
  });

  it("hides the caption and the track while no countdown is set (the confirm shape)", async () => {
    const el = create({ countdownMs: null });
    await flush();

    expect(el.countdownMs).toBeNull();
    expect(el.querySelector<HTMLElement>(".sb-notice-dialog__caption")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-notice-dialog__track")?.hidden).toBe(true);

    el.countdownMs = 5000;
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-notice-dialog__caption")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-notice-dialog__track")?.hidden).toBe(false);
  });

  it("emits one bubbling sb-action { name } per slot with the configured names", async () => {
    const el = create(noticeDialogFixture);
    await flush();
    el.actionability = "actionable";
    await flush();

    const seen: Array<{ name: string; target: EventTarget | null }> = [];
    el.addEventListener("sb-action", (event) => {
      seen.push({
        name: (event as CustomEvent<{ name: string }>).detail.name,
        target: event.target
      });
    });

    slots(el)[0]?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    slots(el)[1]?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await flush();
    expect(seen).toEqual([
      { name: "holdTarget", target: el },
      { name: "switchSim", target: el }
    ]);
  });

  it("normalises unknown tone / actionability words and hides an empty title or body", async () => {
    const el = create({ tone: "chartreuse", actionability: "whatever" });
    await flush();
    expect(el.tone).toBe("warning");
    expect(el.actionability).toBe("actionable");

    el.title = "";
    el.body = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-notice-dialog__title")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-notice-dialog__body")?.hidden).toBe(true);
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(noticeDialogFixture);
    await flush();

    expect(el.getAttribute("tone")).toBe("success");
    expect(el.getAttribute("title")).toBe("Trainer came back");
    expect(el.getAttribute("actionability")).toBe("recoverable");
    expect(el.getAttribute("pause-name")).toBe("holdTarget");
    expect(el.getAttribute("sim-name")).toBe("switchSim");
    expect(el.getAttribute("countdown-ms")).toBe("3000");
    expect(el.getAttribute("cooldown-ms")).toBe("9000");
    expect(el.getAttribute("data-tone")).toBe("success");

    el.setAttribute("tone", "danger");
    el.setAttribute("actionability", "actionable");
    el.setAttribute("countdown-ms", "4500");
    el.setAttribute("cooldown-ms", "9000");
    await flush();
    expect(el.tone).toBe("danger");
    expect(el.actionability).toBe("actionable");
    expect(el.countdownMs).toBe(4500);
    expect(el.cooldownMs).toBe(9000);
    expect(el.countdownShare).toBeCloseTo(0.5, 6);
    expect(el.querySelector(".sb-notice-dialog__caption")?.textContent).toBe(
      "Clears itself in 5 s · logs cleared automatically"
    );
  });

  it("ignores a non-numeric countdown / cooldown and keeps the last good value", async () => {
    const el = create();
    await flush();
    el.countdownMs = "soon";
    el.cooldownMs = "soon";
    await flush();
    expect(el.countdownMs).toBe(8000);
    expect(el.cooldownMs).toBe(8000);
  });
});

describe("NoticeDialog stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens, the type steps and elevation.3", () => {
    for (const token of [
      "--color-bg-raised",
      "--color-border-raised",
      "--color-text-primary",
      "--color-text-secondary",
      "--color-bg-canvas",
      "--color-status-warning",
      "--type-title-section",
      "--type-body",
      "--type-caption",
      "--radius-lg",
      "--radius-md",
      "--elevation-3"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).not.toContain("@media");
  });

  it("resolves slot emphasis from the theme's action tokens alone (NTC-04)", () => {
    for (const token of [
      "--action-primary-fill",
      "--action-primary-border",
      "--action-primary-label",
      "--action-primary-weight",
      "--action-secondary-fill",
      "--action-secondary-border",
      "--action-secondary-label",
      "--action-secondary-weight"
    ]) {
      expect(css).toContain(token);
    }
    // No screen or component hard-codes primary styling.
    expect(css).not.toContain("--color-accent-brand");
  });

  it("draws the two equal slots (grid, 8 px gap, 44 px high) and the 2 px track", () => {
    expect(css).toContain("grid-template-columns: repeat(2, minmax(0, 1fr))");
    expect(css).toContain("gap: var(--space-2)");
    expect(css).toContain("min-block-size: 44px");
    expect(css).toContain("block-size: 2px");
    expect(css).toContain(".sb-notice-dialog [hidden]");
  });
});

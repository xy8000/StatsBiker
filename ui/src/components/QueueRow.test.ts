// cmp / queue-row DOM tests (UI-37): the text block and the nested chip in
// fixed order, the catalogue defaults, the prop reflection, the hidden meta
// line, the inert row versus the activatable one (role="button", tabindex 0,
// one bubbling sb-action on click / Enter / Space) and the stylesheet
// contract.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { queueRowFixture } from "../../tests/fixtures/queue-row";
import { t } from "../copy/strings";
import { QueueRow } from "./QueueRow";

const css = stripComments(readCss("src/components/QueueRow.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): QueueRow {
  const el = document.createElement("sb-queue-row") as QueueRow;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

function listen(el: Element): Array<{ detail: ActionDetail; target: EventTarget | null }> {
  const events: Array<{ detail: ActionDetail; target: EventTarget | null }> = [];
  el.addEventListener("sb-action", (event) => {
    const custom = event as CustomEvent<ActionDetail>;
    events.push({ detail: custom.detail, target: custom.target });
  });
  return events;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("QueueRow rendering", () => {
  it("renders the text block and the nested chip in fixed order", async () => {
    const el = create(queueRowFixture);
    await flush();

    expect(el.classList.contains("sb-queue-row")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-queue-row__row",
      "sb-queue-row__divider"
    ]);
    expect(el.querySelector(".sb-queue-row__divider")?.getAttribute("aria-hidden")).toBe("true");
    const row = el.querySelector(".sb-queue-row__row");
    expect([...((row as HTMLElement | null)?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "div",
      "sb-sync-state-chip"
    ]);
    const text = el.querySelector(".sb-queue-row__text");
    expect([...(text?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-queue-row__label",
      "sb-queue-row__meta"
    ]);
    expect(el.querySelector(".sb-queue-row__label")?.textContent).toBe(queueRowFixture.label);
    expect(el.querySelector(".sb-queue-row__meta")?.textContent).toBe(queueRowFixture.meta);
    expect(el.querySelector("sb-sync-state-chip")?.getAttribute("data-state")).toBe(
      queueRowFixture.state
    );
    expect(
      el.querySelector("sb-sync-state-chip .sb-sync-state-chip__label")?.textContent
    ).toBe(t("components.syncStateChip.failed"));
  });

  it("defaults to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-queue-row__label")?.textContent).toBe(
      t("components.queueRow.label")
    );
    expect(el.querySelector(".sb-queue-row__meta")?.textContent).toBe(
      t("components.queueRow.meta")
    );
    expect(el.querySelector("sb-sync-state-chip")?.getAttribute("data-state")).toBe(
      t("components.queueRow.state")
    );
  });

  it("hides the meta line when it is cleared and shows it again", async () => {
    const el = create(queueRowFixture);
    await flush();
    const meta = el.querySelector<HTMLElement>(".sb-queue-row__meta");
    expect(meta?.hidden).toBe(false);

    el.meta = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-queue-row__meta")?.hidden).toBe(true);
    expect(el.querySelector(".sb-queue-row__meta")?.textContent).toBe("");

    el.meta = "next attempt 15:10";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-queue-row__meta")?.hidden).toBe(false);
    expect(el.querySelector(".sb-queue-row__meta")?.textContent).toBe("next attempt 15:10");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(queueRowFixture);
    await flush();

    expect(el.getAttribute("label")).toBe(queueRowFixture.label);
    expect(el.getAttribute("meta")).toBe(queueRowFixture.meta);
    expect(el.getAttribute("state")).toBe(queueRowFixture.state);
    expect(el.getAttribute("action")).toBe(queueRowFixture.action);

    el.setAttribute("label", "Free ride");
    el.setAttribute("state", "conflict");
    await flush();
    expect(el.label).toBe("Free ride");
    expect(el.state).toBe("conflict");
    expect(el.querySelector(".sb-queue-row__label")?.textContent).toBe("Free ride");
    expect(el.querySelector("sb-sync-state-chip")?.getAttribute("data-state")).toBe("conflict");

    // Setting the same value again is a no-op.
    el.label = "Free ride";
    await flush();
    expect(el.querySelector(".sb-queue-row__label")?.textContent).toBe("Free ride");

    // A nullish assignment through the property normalises to "".
    el.label = null as unknown as string;
    await flush();
    expect(el.label).toBe("");
    expect(el.getAttribute("label")).toBe("");
  });

  it("is an inert row without an action: no role, no tabindex, no event", async () => {
    const el = create({ label: "Free ride", meta: "next attempt 15:10", state: "queued" });
    await flush();

    expect(el.activatable).toBe(false);
    expect(el.hasAttribute("role")).toBe(false);
    expect(el.hasAttribute("tabindex")).toBe(false);
    expect(el.querySelectorAll("button")).toHaveLength(0);

    const events = listen(el);
    el.click();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    el.dispatchEvent(new KeyboardEvent("keydown", { key: " ", bubbles: true }));
    expect(events).toEqual([]);
  });

  it("emits one bubbling sb-action on click, Enter and Space when it carries an action", async () => {
    const el = create(queueRowFixture);
    await flush();

    expect(el.activatable).toBe(true);
    expect(el.getAttribute("role")).toBe("button");
    expect(el.getAttribute("tabindex")).toBe("0");

    const events = listen(el);
    el.click();
    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: queueRowFixture.action });
    expect(events[0]?.target).toBe(el);

    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    el.dispatchEvent(new KeyboardEvent("keydown", { key: " ", bubbles: true }));
    expect(events.map((event) => event.detail.name)).toEqual([
      queueRowFixture.action,
      queueRowFixture.action,
      queueRowFixture.action
    ]);

    // Any other key is ignored.
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", bubbles: true }));
    expect(events).toHaveLength(3);

    // A click on an inner node still resolves to the row.
    (el.querySelector(".sb-queue-row__label") as HTMLElement).click();
    expect(events).toHaveLength(4);
  });

  it("drops the button role again when the action is cleared", async () => {
    const el = create(queueRowFixture);
    await flush();

    el.action = "";
    await flush();
    expect(el.activatable).toBe(false);
    expect(el.hasAttribute("role")).toBe(false);
    expect(el.hasAttribute("tabindex")).toBe(false);
    expect(el.hasAttribute("action")).toBe(false);

    const events = listen(el);
    el.click();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(events).toEqual([]);
  });
});

describe("QueueRow stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the row geometry", () => {
    for (const token of [
      "--color-text-primary",
      "--color-text-secondary",
      "--color-border-subtle",
      "--color-bg-subtle",
      "--color-focus-ring",
      "--type-small",
      "--type-caption"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toContain("display: flex");
    expect(css).toContain("min-block-size: 44px");
    expect(css).toContain("text-overflow: ellipsis");
    expect(css).not.toContain("@media");
  });
});
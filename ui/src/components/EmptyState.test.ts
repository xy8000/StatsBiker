// cmp / empty-state DOM tests (UI-05): the block renders icon, title, body and
// the optional action in fixed order from props (catalogue defaults), the
// body hides when cleared, the action is a native button that emits one
// `sb-action`, and the stylesheet resolves from tokens.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { emptyStateFixture } from "../../tests/fixtures/empty-state";
import { t } from "../copy/strings";
import { EmptyState } from "./EmptyState";

const css = stripComments(readCss("src/components/EmptyState.css"));

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): EmptyState {
  const el = document.createElement("sb-empty-state") as EmptyState;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

function listen(el: Element): {
  events: Array<{ detail: ActionDetail; bubbles: boolean; target: EventTarget | null }>;
} {
  const events: Array<{
    detail: ActionDetail;
    bubbles: boolean;
    target: EventTarget | null;
  }> = [];
  el.addEventListener("sb-action", (event) => {
    const custom = event as CustomEvent<ActionDetail>;
    events.push({ detail: custom.detail, bubbles: custom.bubbles, target: custom.target });
  });
  return { events };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("EmptyState rendering", () => {
  it("renders icon, title, body and action in fixed order", async () => {
    const el = create(emptyStateFixture);
    await flush();

    expect(el.classList.contains("sb-empty-state")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-empty-state__icon",
      "sb-empty-state__title",
      "sb-empty-state__body",
      "sb-empty-state__action"
    ]);
    expect(el.querySelector(".sb-empty-state__title")?.textContent).toBe(
      emptyStateFixture.title
    );
    expect(el.querySelector(".sb-empty-state__body")?.textContent).toBe(
      emptyStateFixture.body
    );
    expect(el.querySelector<HTMLButtonElement>(".sb-empty-state__action")?.textContent).toBe(
      emptyStateFixture.actionLabel
    );
  });

  it("renders the master's icon: a 24 box svg with a circle and a slash, hidden from AT", async () => {
    const el = create();
    await flush();
    const icon = el.querySelector(".sb-empty-state__icon");

    expect(icon?.tagName.toLowerCase()).toBe("svg");
    expect(icon?.getAttribute("viewBox")).toBe("0 0 24 24");
    expect(icon?.getAttribute("aria-hidden")).toBe("true");
    expect(icon?.children).toHaveLength(2);
    expect(icon?.children[0]?.tagName.toLowerCase()).toBe("circle");
    expect(icon?.children[1]?.tagName.toLowerCase()).toBe("line");
    expect(icon?.children[0]?.getAttribute("stroke")).toBe("currentColor");
    expect(icon?.children[1]?.getAttribute("stroke")).toBe("currentColor");
    expect(icon?.children[0]?.getAttribute("stroke-width")).toBe("1.5");
  });

  it("defaults title and body to the catalogue samples and hides the action", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-empty-state__title")?.textContent).toBe(
      t("components.emptyState.title")
    );
    expect(el.querySelector(".sb-empty-state__body")?.textContent).toBe(
      t("components.emptyState.body")
    );
    expect(el.querySelector<HTMLButtonElement>(".sb-empty-state__action")?.hidden).toBe(true);
    expect(el.actionLabel).toBe("");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({
      title: "No rides match",
      body: "No ride in this range used that template.",
      actionLabel: "Clear filters",
      actionName: "clear-filters"
    });
    await flush();

    expect(el.getAttribute("title")).toBe("No rides match");
    expect(el.getAttribute("body")).toBe("No ride in this range used that template.");
    expect(el.getAttribute("action-label")).toBe("Clear filters");
    expect(el.getAttribute("action-name")).toBe("clear-filters");

    el.setAttribute("title", "From markup");
    el.setAttribute("action-label", "Retry");
    await flush();
    expect(el.title).toBe("From markup");
    expect(el.querySelector(".sb-empty-state__title")?.textContent).toBe("From markup");
    expect(el.querySelector(".sb-empty-state__action")?.textContent).toBe("Retry");
  });

  it("hides the body line when it is cleared, leaving no hole", async () => {
    const el = create(emptyStateFixture);
    await flush();
    const body = el.querySelector<HTMLParagraphElement>(".sb-empty-state__body");
    expect(body?.hidden).toBe(false);

    el.body = "";
    await flush();
    expect(body?.hidden).toBe(true);
    expect(body?.textContent).toBe("");

    el.body = t("components.emptyState.body");
    await flush();
    expect(body?.hidden).toBe(false);
    expect(body?.textContent).toBe(t("components.emptyState.body"));
  });

  it("keeps its four children across renders", async () => {
    const el = create(emptyStateFixture);
    await flush();
    const before = [...el.children];

    el.title = "No devices found";
    el.body = "";
    await flush();

    expect([...el.children]).toEqual(before);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-empty-state__icon",
      "sb-empty-state__title",
      "sb-empty-state__body",
      "sb-empty-state__action"
    ]);
  });
});

describe("EmptyState action", () => {
  it("is a native button and emits one bubbling sb-action with its action name", async () => {
    const el = create(emptyStateFixture);
    await flush();
    const { events } = listen(el.parentElement ?? el);
    const action = el.querySelector<HTMLButtonElement>(".sb-empty-state__action");

    expect(action?.tagName).toBe("BUTTON");
    expect(action?.getAttribute("type")).toBe("button");
    expect(action?.hidden).toBe(false);
    action?.focus();
    expect(document.activeElement).toBe(action);

    action?.click();
    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: "clear" });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });

  it("defaults the action name to `action` and hides the button until labelled", async () => {
    const el = create();
    await flush();
    const { events } = listen(el);
    const action = el.querySelector<HTMLButtonElement>(".sb-empty-state__action");
    expect(action?.hidden).toBe(true);

    el.actionLabel = t("components.emptyState.actionLabel");
    await flush();
    expect(action?.hidden).toBe(false);
    expect(el.actionName).toBe("action");
    action?.click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "action" }]);

    el.actionLabel = "";
    await flush();
    expect(action?.hidden).toBe(true);
  });
});

describe("EmptyState stylesheet", () => {
  it("carries no colour or size literal beyond the 180 px master block", () => {
    expect(colourLiterals(css)).toEqual([]);
    const withoutBlock = css.replace(/min-block-size:\s*180px;/g, "");
    expect(withoutBlock).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("uses the contract's accent, text and spacing tokens", () => {
    for (const token of [
      "--color-accent-brand",
      "--color-text-primary",
      "--color-text-secondary",
      "--type-body",
      "--type-small",
      "--space-5",
      "--space-7",
      "--density-target-min",
      "--radius-sm"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
  });

  it("honours [hidden] for the body and the action", () => {
    expect(css).toContain(".sb-empty-state [hidden]");
    expect(css).toContain("display: none;");
    expect(unresolvedVars(css)).toEqual([]);
  });
});

// cmp / menu DOM tests (UI-04): the three-dot affordance renders its dots
// with the accessible name from the catalogue, is keyboard reachable, fires
// `sb-action`, and styles only from tokens.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { menuButtonFixture } from "../../tests/fixtures/menu-button";
import { t } from "../copy/strings";
import { MenuButton } from "./MenuButton";

const css = stripComments(readCss("src/components/MenuButton.css"));

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): MenuButton {
  const el = document.createElement("sb-menu-button") as MenuButton;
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

describe("MenuButton rendering", () => {
  it("renders three dots, no text layer, and the button semantics", async () => {
    const el = create();
    await flush();

    expect(el.classList.contains("sb-menu-button")).toBe(true);
    expect(el.getAttribute("role")).toBe("button");
    expect(el.getAttribute("tabindex")).toBe("0");
    expect(el.querySelectorAll(".sb-menu-button__dot")).toHaveLength(3);
    // The master has no text layer: the dots are the whole content.
    expect(el.textContent).toBe("");
    // The accessible name comes from the catalogue.
    expect(el.getAttribute("aria-label")).toBe(t("components.menuButton.label"));
    expect(el.getAttribute("aria-label")).toBe("More actions");
  });

  it("takes an accessible name and an action name from props", async () => {
    const el = create({ label: menuButtonFixture.label, action: "workout-menu" });
    await flush();
    expect(el.label).toBe(menuButtonFixture.label);
    expect(el.getAttribute("label")).toBe(menuButtonFixture.label);
    expect(el.getAttribute("aria-label")).toBe(menuButtonFixture.label);
    expect(el.action).toBe("workout-menu");
    expect(el.getAttribute("action")).toBe("workout-menu");
  });

  it("accepts props from markup and keeps three dots across re-renders", async () => {
    const el = document.createElement("sb-menu-button") as MenuButton;
    el.setAttribute("label", "Workout actions");
    el.setAttribute("action", "more");
    document.body.appendChild(el);
    await flush();

    expect(el.label).toBe("Workout actions");
    expect(el.getAttribute("aria-label")).toBe("Workout actions");
    expect(el.action).toBe("more");
    expect(el.querySelectorAll(".sb-menu-button__dot")).toHaveLength(3);

    el.label = "Other";
    el.action = "other";
    await flush();
    expect(el.getAttribute("aria-label")).toBe("Other");
    expect(el.querySelectorAll(".sb-menu-button__dot")).toHaveLength(3);
  });

  it("is keyboard reachable (focusable host)", async () => {
    const el = create();
    await flush();
    el.focus();
    expect(document.activeElement).toBe(el);
  });
});

describe("MenuButton action", () => {
  it("fires one bubbling sb-action with the action name on click", async () => {
    const el = create({ action: menuButtonFixture.action });
    await flush();
    const { events } = listen(el.parentElement ?? el);

    el.click();

    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: menuButtonFixture.action });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });

  it("emits the default action name when none is set", async () => {
    const el = create();
    await flush();
    const { events } = listen(el);

    el.click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "menu" }]);
  });

  it("fires sb-action on Enter and Space and ignores other keys and repeat", async () => {
    const el = create({ action: "menu" });
    await flush();
    const { events } = listen(el);

    const enter = new KeyboardEvent("keydown", {
      key: "Enter",
      bubbles: true,
      cancelable: true
    });
    el.dispatchEvent(enter);
    expect(enter.defaultPrevented).toBe(true);

    const space = new KeyboardEvent("keydown", {
      key: " ",
      bubbles: true,
      cancelable: true
    });
    el.dispatchEvent(space);
    expect(space.defaultPrevented).toBe(true);

    el.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true }));
    el.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", repeat: true, bubbles: true })
    );

    expect(events.map((event) => event.detail)).toEqual([
      { name: "menu" },
      { name: "menu" }
    ]);
  });
});

describe("MenuButton stylesheet", () => {
  it("resolves only tokens (no colour literal, size or duration)", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(css).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("uses the contract's color.text.secondary and the NFR-63 density tokens", () => {
    for (const token of [
      "--color-text-secondary",
      "--density-control-height",
      "--density-target-min",
      "--radius-md",
      "--radius-pill",
      "--space-1"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
    // The master's default state only: no disabled styling, no accent fill.
    expect(css).not.toContain("disabled");
    expect(css).not.toContain("--color-accent-brand");
  });

  it("references only names of the code token set", () => {
    expect(unresolvedVars(css)).toEqual([]);
  });
});

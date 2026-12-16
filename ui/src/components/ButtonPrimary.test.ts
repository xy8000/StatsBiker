// ButtonPrimary DOM tests (UI-03): render, click, disabled state, keyboard
// activation, attribute reflection, and the CSS token contract (every value a
// token; emphasis only through --action-primary-*).

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { buttonPrimaryFixture } from "../../tests/fixtures/button-primary";
import { t } from "../copy/strings";
import { ButtonPrimary } from "./ButtonPrimary";

// Vitest rewrites import.meta.url inside src; the test runs from ui/.
const cssSource = readFileSync(resolve(process.cwd(), "src/components/ButtonPrimary.css"), "utf8");

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): ButtonPrimary {
  const el = document.createElement("sb-button-primary") as ButtonPrimary;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

function listen(el: Element): { events: Array<{ detail: ActionDetail; bubbles: boolean; target: EventTarget | null }> } {
  const events: Array<{ detail: ActionDetail; bubbles: boolean; target: EventTarget | null }> = [];
  el.addEventListener("sb-action", (event) => {
    const custom = event as CustomEvent<ActionDetail>;
    events.push({ detail: custom.detail, bubbles: custom.bubbles, target: custom.target });
  });
  return { events };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ButtonPrimary rendering", () => {
  it("renders the fixture label and the button semantics", async () => {
    const el = create(buttonPrimaryFixture);
    await flush();

    expect(el.classList.contains("sb-button-primary")).toBe(true);
    expect(el.getAttribute("role")).toBe("button");
    expect(el.getAttribute("tabindex")).toBe("0");
    expect(el.getAttribute("aria-disabled")).toBeNull();
    expect(el.textContent).toBe(buttonPrimaryFixture.label);
    expect(el.querySelector(".sb-button-primary__label")?.textContent).toBe(
      buttonPrimaryFixture.label
    );
    // The fixture label came through the string catalogue.
    expect(buttonPrimaryFixture.label).toBe(t("screens.home.startWorkout"));
  });

  it("defaults the label to the catalogue's master sample", async () => {
    const el = create();
    await flush();
    expect(el.textContent).toBe(t("components.buttonPrimary.label"));
    expect(el.textContent).toBe("Save");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ label: "Choose", action: "choose" });
    await flush();
    expect(el.getAttribute("label")).toBe("Choose");
    expect(el.getAttribute("action")).toBe("choose");

    el.setAttribute("label", "From markup");
    await flush();
    expect(el.label).toBe("From markup");
    expect(el.textContent).toBe("From markup");

    el.applyProps({ label: "Again", action: "again" });
    await flush();
    expect(el.getAttribute("label")).toBe("Again");
    expect(el.textContent).toBe("Again");
    expect(el.getAttribute("action")).toBe("again");
  });
});

describe("ButtonPrimary action", () => {
  it("fires one bubbling sb-action with the action name on click", async () => {
    const el = create(buttonPrimaryFixture);
    await flush();
    const { events } = listen(el.parentElement ?? el);

    el.click();

    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: buttonPrimaryFixture.action });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });

  it("emits the default action name when none is set", async () => {
    const el = create({ label: "Go" });
    await flush();
    const { events } = listen(el);

    el.click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "primary" }]);
  });

  it("follows an action attribute change", async () => {
    const el = create({ label: "Go", action: "first" });
    await flush();
    const { events } = listen(el);

    el.setAttribute("action", "second");
    await flush();
    el.click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "second" }]);
  });
});

describe("ButtonPrimary disabled state", () => {
  it("exposes the disabled state and fires nothing", async () => {
    const el = create({ label: "Go", action: "go", disabled: true });
    await flush();

    expect(el.disabled).toBe(true);
    expect(el.hasAttribute("disabled")).toBe(true);
    expect(el.getAttribute("aria-disabled")).toBe("true");
    expect(el.getAttribute("tabindex")).toBe("-1");

    const { events } = listen(el);
    el.click();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    el.dispatchEvent(new KeyboardEvent("keydown", { key: " ", bubbles: true }));
    expect(events).toHaveLength(0);

    el.disabled = false;
    await flush();
    expect(el.hasAttribute("disabled")).toBe(false);
    expect(el.getAttribute("aria-disabled")).toBeNull();
    expect(el.getAttribute("tabindex")).toBe("0");
    el.click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "go" }]);
  });

  it("accepts the disabled attribute from markup", async () => {
    const el = document.createElement("sb-button-primary") as ButtonPrimary;
    el.setAttribute("label", "Go");
    el.setAttribute("disabled", "");
    document.body.appendChild(el);
    await flush();
    expect(el.disabled).toBe(true);
    expect(el.getAttribute("aria-disabled")).toBe("true");

    el.removeAttribute("disabled");
    await flush();
    expect(el.disabled).toBe(false);
    expect(el.getAttribute("tabindex")).toBe("0");
  });
});

describe("ButtonPrimary keyboard activation", () => {
  it("fires sb-action on Enter and Space", async () => {
    const el = create(buttonPrimaryFixture);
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

    expect(events.map((event) => event.detail)).toEqual([
      { name: buttonPrimaryFixture.action },
      { name: buttonPrimaryFixture.action }
    ]);
  });

  it("ignores other keys and key repeat", async () => {
    const el = create(buttonPrimaryFixture);
    await flush();
    const { events } = listen(el);

    el.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true }));
    el.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", repeat: true, bubbles: true })
    );
    expect(events).toHaveLength(0);
  });
});

describe("ButtonPrimary stylesheet", () => {
  const clean = cssSource.replace(/\/\*[\s\S]*?\*\//g, "");

  it("resolves only tokens (no literal colour, size or duration)", () => {
    expect(clean).not.toMatch(/#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(/);
    expect(clean).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("takes action emphasis only from --action-primary-* and --action-disabled-*", () => {
    for (const token of [
      "--action-primary-fill",
      "--action-primary-border",
      "--action-primary-label",
      "--action-primary-weight",
      "--action-disabled-fill",
      "--action-disabled-border",
      "--action-disabled-label",
      "--density-control-height",
      "--density-target-min"
    ]) {
      expect(clean).toContain(`var(${token})`);
    }
    expect(clean).not.toContain("--color-accent");
    expect(clean).not.toContain("--action-secondary");
  });
});

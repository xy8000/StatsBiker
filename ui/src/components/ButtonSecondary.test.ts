// ButtonSecondary DOM tests (UI-04): render, click, disabled state, keyboard
// activation, attribute reflection, and the stylesheet contract (every colour
// a token; emphasis only through --action-secondary-* / --action-disabled-*;
// the shared button box from lib/button.css).

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { buttonSecondaryFixture } from "../../tests/fixtures/button-secondary";
import { t } from "../copy/strings";
import { ButtonSecondary } from "./ButtonSecondary";

const variantCss = stripComments(readCss("src/components/ButtonSecondary.css"));
const baseCss = stripComments(readCss("src/lib/button.css"));
const allCss = `${variantCss}\n${baseCss}`;

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): ButtonSecondary {
  const el = document.createElement("sb-button-secondary") as ButtonSecondary;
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

describe("ButtonSecondary rendering", () => {
  it("renders the fixture label and the button semantics", async () => {
    const el = create(buttonSecondaryFixture);
    await flush();

    expect(el.classList.contains("sb-button-secondary")).toBe(true);
    expect(el.classList.contains("sb-button")).toBe(true);
    expect(el.getAttribute("role")).toBe("button");
    expect(el.getAttribute("tabindex")).toBe("0");
    expect(el.getAttribute("aria-disabled")).toBeNull();
    expect(el.textContent).toBe(buttonSecondaryFixture.label);
    expect(el.querySelector(".sb-button-secondary__label")?.textContent).toBe(
      buttonSecondaryFixture.label
    );
    // The fixture label came through the string catalogue.
    expect(buttonSecondaryFixture.label).toBe(t("common.cancel"));
  });

  it("defaults the label to the master's sample copy from the catalogue", async () => {
    const el = create();
    await flush();
    expect(el.textContent).toBe(t("components.buttonSecondary.label"));
    expect(el.textContent).toBe("Cancel");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ label: "Back", action: "back" });
    await flush();
    expect(el.getAttribute("label")).toBe("Back");
    expect(el.getAttribute("action")).toBe("back");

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

describe("ButtonSecondary action", () => {
  it("fires one bubbling sb-action with the action name on click", async () => {
    const el = create(buttonSecondaryFixture);
    await flush();
    const { events } = listen(el.parentElement ?? el);

    el.click();

    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: buttonSecondaryFixture.action });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });

  it("emits the default action name when none is set", async () => {
    const el = create({ label: "Cancel" });
    await flush();
    const { events } = listen(el);

    el.click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "secondary" }]);
  });

  it("follows an action attribute change and clears it back to the default", async () => {
    const el = create({ label: "Go", action: "first" });
    await flush();
    const { events } = listen(el);

    el.setAttribute("action", "second");
    await flush();
    el.click();

    el.action = "";
    await flush();
    expect(el.hasAttribute("action")).toBe(false);
    el.click();

    expect(events.map((event) => event.detail)).toEqual([
      { name: "second" },
      { name: "secondary" }
    ]);
  });
});

describe("ButtonSecondary disabled state", () => {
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
    const el = document.createElement("sb-button-secondary") as ButtonSecondary;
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

describe("ButtonSecondary keyboard activation", () => {
  it("fires sb-action on Enter and Space", async () => {
    const el = create(buttonSecondaryFixture);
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
      { name: buttonSecondaryFixture.action },
      { name: buttonSecondaryFixture.action }
    ]);
  });

  it("ignores other keys and key repeat", async () => {
    const el = create(buttonSecondaryFixture);
    await flush();
    const { events } = listen(el);

    el.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true }));
    el.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", repeat: true, bubbles: true })
    );
    expect(events).toHaveLength(0);
  });
});

describe("ButtonSecondary stylesheet", () => {
  it("resolves only tokens (no colour literal, size or duration)", () => {
    expect(colourLiterals(allCss)).toEqual([]);
    expect(allCss).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("takes emphasis only from --action-secondary-* and --action-disabled-*", () => {
    for (const token of [
      "--action-secondary-fill",
      "--action-secondary-border",
      "--action-secondary-label",
      "--action-secondary-weight",
      "--action-disabled-fill",
      "--action-disabled-border",
      "--action-disabled-label",
      "--action-disabled-weight"
    ]) {
      expect(variantCss).toContain(`var(${token})`);
    }
    expect(variantCss).not.toContain("--action-primary");
    expect(variantCss).not.toContain("--color-accent");
  });

  it("takes the shared box from the density tokens of lib/button.css", () => {
    expect(baseCss).toContain("var(--density-control-height)");
    expect(baseCss).toContain("var(--density-target-min)");
    expect(baseCss).toContain("var(--motion-fast)");
    expect(baseCss).toContain("var(--easing-standard)");
  });

  it("references only names of the code token set", () => {
    expect(unresolvedVars(allCss)).toEqual([]);
  });
});

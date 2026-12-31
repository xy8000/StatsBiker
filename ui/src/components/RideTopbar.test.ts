// cmp / ride-topbar DOM tests (UI-20): the full-screen ride topbar — the exit
// glyph button (accessible name, one sb-action), the workout name (the ride's
// h1), the nested contract ScaleStepper with its props passed through and
// hidden on a free ride (WKT-29), prop reflection and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { t } from "../copy/strings";
import { RideTopbar } from "./RideTopbar";

const css = stripComments(readCss("src/components/RideTopbar.css"));
const flush = async (turns = 6): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): RideTopbar {
  const el = document.createElement("sb-ride-topbar") as RideTopbar;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("RideTopbar rendering", () => {
  it("renders the exit glyph, the name h1 and the nested ScaleStepper", async () => {
    const el = create();
    await flush();

    expect(el.classList.contains("sb-ride-topbar")).toBe(true);
    const exit = el.querySelector<HTMLButtonElement>(".sb-ride-topbar__exit");
    expect(exit?.type).toBe("button");
    expect(exit?.getAttribute("aria-label")).toBe(t("components.rideTopbar.exit"));
    expect(el.querySelector(".sb-ride-topbar__exit-glyph")?.textContent).toBe(
      t("components.rideTopbar.exitGlyph")
    );
    expect(el.querySelector("h1")?.textContent).toBe(t("components.rideTopbar.name"));
    expect(el.querySelector("sb-scale-stepper")).not.toBeNull();
    expect(el.querySelector<HTMLElement>(".sb-ride-topbar__scale")?.hidden).toBe(false);
  });

  it("emits one sb-action from the exit glyph and never navigates itself", async () => {
    const el = create({ exitName: "leaveRide" });
    await flush();
    const actions: Array<Record<string, unknown>> = [];
    el.addEventListener("sb-action", (event) => {
      actions.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
    });

    click(el.querySelector(".sb-ride-topbar__exit"));
    expect(actions).toEqual([{ name: "leaveRide" }]);
  });

  it("passes the scale props to the nested ScaleStepper and hides it on a free ride", async () => {
    const el = create({
      scale: 105,
      scaleCanDecrease: true,
      scaleCanIncrease: false,
      scaleDecreaseName: "scaleDown",
      scaleIncreaseName: "scaleUp"
    });
    await flush();

    expect(el.querySelector(".sb-scale-stepper__value")?.textContent).toBe("105");
    const plus = el.querySelector<HTMLButtonElement>(".sb-scale-stepper__button-plus");
    const minus = el.querySelector<HTMLButtonElement>(".sb-scale-stepper__button-minus");
    expect(plus?.disabled).toBe(true);
    expect(minus?.disabled).toBe(false);

    const actions: Array<Record<string, unknown>> = [];
    el.addEventListener("sb-action", (event) => {
      actions.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
    });
    click(minus);
    expect(actions).toEqual([{ name: "scaleDown", delta: -1 }]);

    el.scaleHidden = true;
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-ride-topbar__scale")?.hidden).toBe(true);
    expect(el.hasAttribute("scale-hidden")).toBe(true);

    // Clearing a bound flag drops its reflected attribute — no stale bound.
    expect(el.hasAttribute("scale-can-decrease")).toBe(true);
    el.scaleCanDecrease = null;
    el.scaleCanIncrease = null;
    await flush();
    expect(el.hasAttribute("scale-can-decrease")).toBe(false);
    expect(el.hasAttribute("scale-can-increase")).toBe(false);
  });

  it("reflects the name and exit label and hides an empty name", async () => {
    const el = create({ name: "Sweet Spot 3 × 10", exitLabel: "Leave the ride" });
    await flush();
    expect(el.getAttribute("name")).toBe("Sweet Spot 3 × 10");
    expect(el.exitLabel).toBe("Leave the ride");
    expect(el.querySelector(".sb-ride-topbar__exit")?.getAttribute("aria-label")).toBe("Leave the ride");

    el.name = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-ride-topbar__name")?.hidden).toBe(true);
    // A null label and a null name read as the empty string, never "null".
    el.name = null as unknown as string;
    el.exitLabel = null as unknown as string;
    await flush();
    expect(el.querySelector(".sb-ride-topbar__exit")?.getAttribute("aria-label")).toBe("");
  });

  it("guards the scale props: unknown numbers, empty action names and the default exit action", async () => {
    const el = create({ scale: "abc", scaleCanDecrease: false, scaleCanIncrease: true });
    await flush();
    // A non-numeric scale keeps the default; the bound flags reflect as words.
    expect(el.scale).toBe(100);
    expect(el.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");
    expect(el.getAttribute("scale-can-decrease")).toBe("false");
    expect(el.getAttribute("scale-can-increase")).toBe("true");
    expect(el.querySelector<HTMLButtonElement>(".sb-scale-stepper__button-minus")?.disabled).toBe(
      true
    );
    expect(el.querySelector<HTMLButtonElement>(".sb-scale-stepper__button-plus")?.disabled).toBe(
      false
    );

    // null keeps the current value; a string number is accepted once.
    el.scale = null as unknown as number;
    el.scale = "90";
    el.scale = 90;
    await flush();
    expect(el.scale).toBe(90);
    expect(el.getAttribute("scale")).toBe("90");

    // The two action names are optional: "" removes the reflected attribute.
    el.scaleDecreaseName = "scaleDown";
    el.scaleIncreaseName = "scaleUp";
    expect(el.getAttribute("scale-decrease-name")).toBe("scaleDown");
    expect(el.getAttribute("scale-increase-name")).toBe("scaleUp");
    el.scaleDecreaseName = "";
    el.scaleIncreaseName = "   ";
    expect(el.hasAttribute("scale-decrease-name")).toBe(false);
    expect(el.hasAttribute("scale-increase-name")).toBe(false);

    // An empty exit name falls back to the default `exit` action.
    el.exitName = "leaveRide";
    expect(el.getAttribute("exit-name")).toBe("leaveRide");
    expect(el.exitName).toBe("leaveRide");
    el.exitName = "";
    await flush();
    expect(el.hasAttribute("exit-name")).toBe(false);
    const actions: Array<Record<string, unknown>> = [];
    el.addEventListener("sb-action", (event) => {
      actions.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
    });
    click(el.querySelector(".sb-ride-topbar__exit"));
    expect(actions).toEqual([{ name: "exit" }]);
  });

  it("renders the consumer-owned trailing slot last and keeps its children across renders", async () => {
    const el = create();
    await flush();

    const slot = el.trailingSlot;
    expect(slot.className).toBe("sb-ride-topbar__trailing");
    expect(slot.children.length).toBe(0);
    // Fixed region order: exit, name, scale host, trailing slot.
    expect([...el.children].map((child) => child.className.split(" ")[0])).toEqual([
      "sb-ride-topbar__exit",
      "sb-ride-topbar__name",
      "sb-ride-topbar__scale",
      "sb-ride-topbar__trailing"
    ]);
    expect(el.trailingSlot).toBe(slot);

    const marker = document.createElement("button");
    marker.className = "test-trailing-control";
    slot.append(marker);

    el.scaleHidden = true;
    el.name = "Sweet Spot";
    await flush();
    expect(el.trailingSlot).toBe(slot);
    expect(slot.children.length).toBe(1);
    expect(slot.children[0]).toBe(marker);
  });

  it("exposes the trailing slot before the element is connected", () => {
    const el = document.createElement("sb-ride-topbar") as RideTopbar;
    const slot = el.trailingSlot;
    expect(slot.className).toBe("sb-ride-topbar__trailing");
    expect(slot.children.length).toBe(0);
    // Repeated reads return the same node; connecting keeps it.
    expect(el.trailingSlot).toBe(slot);
    document.body.appendChild(el);
    expect(el.trailingSlot).toBe(slot);
  });
});

describe("RideTopbar prop getters", () => {
  it("reads back the nested stepper's action names and the hidden flag", async () => {
    const el = create({
      scaleDecreaseName: "slower",
      scaleIncreaseName: "faster",
      scaleHidden: true
    });
    await flush();
    expect(el.scaleDecreaseName).toBe("slower");
    expect(el.scaleIncreaseName).toBe("faster");
    expect(el.scaleHidden).toBe(true);
  });
});

describe("RideTopbar stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens, the 64 px bar, the 44 px exit target and no media query", () => {
    for (const token of ["--color-bg-surface", "--color-border-subtle", "--color-text-primary"]) {
      expect(css).toContain(token);
    }
    expect(css).toContain("min-block-size: 64px");
    expect(css).toContain("inline-size: 44px");
    expect(css).toContain("block-size: 44px");
    expect(css).toContain("font-size: var(--type-title-screen)");
    expect(css).toContain(".sb-ride-topbar [hidden]");
    expect(css).not.toContain("@media");
  });

  it("centres the nested scale control on the bar's grid (operator report 2026-12-19)", () => {
    const host = /\.sb-ride-topbar__scale\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(host).toContain("display: flex");
    expect(host).toContain("align-items: center");
    expect(host).toContain("margin-inline-start: auto");
  });

  it("pins the trailing slot to the row end and resets the margin when the scale is visible (issue 691)", () => {
    const slot = /\.sb-ride-topbar__trailing\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(slot).toContain("display: flex");
    expect(slot).toContain("flex: 0 0 auto");
    expect(slot).toContain("align-items: center");
    expect(slot).toContain("gap: var(--space-3)");
    expect(slot).toContain("margin-inline-start: auto");
    expect(css).toContain(
      ".sb-ride-topbar__scale:not([hidden]) + .sb-ride-topbar__trailing"
    );
    expect(css).toMatch(
      /\.sb-ride-topbar__scale:not\(\[hidden\]\) \+ \.sb-ride-topbar__trailing\s*\{[^}]*margin-inline-start:\s*0/
    );
  });
});

// cmp / focus-ring DOM tests (UI-04): the overlay draws the ring from
// --color-focus-ring, never takes focus or clicks, shows only when `visible`
// is set, and maps its `radius` prop to the control's radius token.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { focusRingFixture } from "../../tests/fixtures/focus-ring";
import { FOCUS_RING_RADII, FocusRing, type FocusRingRadius } from "./FocusRing";

const css = stripComments(readCss("src/components/FocusRing.css"));

// Explicit map: a template like `--radius-${radius}` is not a literal token
// name to the token lint's var() scan.
const RADIUS_TOKENS: Record<FocusRingRadius, string> = {
  none: "--radius-none",
  sm: "--radius-sm",
  md: "--radius-md",
  lg: "--radius-lg",
  pill: "--radius-pill"
};

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): FocusRing {
  const el = document.createElement("sb-focus-ring") as FocusRing;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("FocusRing rendering", () => {
  it("is a hidden, non-interactive overlay until `visible` is set", async () => {
    const el = create();
    await flush();

    expect(el.classList.contains("sb-focus-ring")).toBe(true);
    expect(el.getAttribute("aria-hidden")).toBe("true");
    expect(el.getAttribute("role")).toBeNull();
    expect(el.getAttribute("tabindex")).toBeNull();
    expect(el.visible).toBe(false);
    expect(el.hasAttribute("visible")).toBe(false);
    // The CSS keeps the overlay out of the layout and out of pointer events.
    expect(css).toContain("position: absolute");
    expect(css).toContain("pointer-events: none");
    expect(css).toContain(".sb-focus-ring:not([visible])");
  });

  it("refers to the control's radius token and defaults to md", async () => {
    const el = create(focusRingFixture);
    await flush();

    expect(el.visible).toBe(true);
    expect(el.hasAttribute("visible")).toBe(true);
    expect(el.radius).toBe(focusRingFixture.radius);
    expect(el.getAttribute("radius")).toBe(focusRingFixture.radius);
  });

  it("maps every radius variant to a radius token", async () => {
    const el = create({ radius: "none" });
    await flush();
    for (const radius of FOCUS_RING_RADII) {
      el.radius = radius;
      await flush();
      expect(el.getAttribute("radius")).toBe(radius);
      expect(css).toContain(`.sb-focus-ring[radius="${radius}"]`);
      expect(css).toContain(`var(${RADIUS_TOKENS[radius]})`);
    }
  });

  it("falls back to the default radius on an unknown value", async () => {
    const el = create({ radius: "pill" });
    await flush();
    el.setAttribute("radius", "huge");
    await flush();
    expect(el.radius).toBe("md");
    expect(el.getAttribute("radius")).toBe("md");
  });

  it("accepts visible and radius from markup", async () => {
    const el = document.createElement("sb-focus-ring") as FocusRing;
    el.setAttribute("visible", "");
    el.setAttribute("radius", "sm");
    document.body.appendChild(el);
    await flush();

    expect(el.visible).toBe(true);
    expect(el.radius).toBe("sm");

    el.removeAttribute("visible");
    await flush();
    expect(el.visible).toBe(false);
    expect(el.hasAttribute("visible")).toBe(false);
  });

  it("never emits an action and carries no focusable affordance", async () => {
    const el = create(focusRingFixture);
    await flush();
    const events: Event[] = [];
    el.addEventListener("sb-action", (event) => events.push(event));

    el.click();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(events).toHaveLength(0);
    expect(el.hasAttribute("tabindex")).toBe(false);
    expect(el.getAttribute("role")).toBeNull();
  });
});

describe("FocusRing stylesheet", () => {
  it("draws the 2 px ring in --color-focus-ring, 2 px outside the box", () => {
    expect(css).toContain("outline: 2px solid var(--color-focus-ring);");
    expect(css).toContain("outline-offset: 2px;");
    // The same pair as :focus-visible in theme/base.css.
    expect(css).not.toContain("border:");
    expect(css).not.toContain("background");
  });

  it("carries no colour literal and no size literal beyond the ring geometry", () => {
    expect(colourLiterals(css)).toEqual([]);
    const withoutRing = css.replace(/outline(?:-offset)?:\s*[^;]*;/g, "");
    expect(withoutRing).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("references only names of the code token set", () => {
    expect(unresolvedVars(css)).toEqual([]);
  });
});

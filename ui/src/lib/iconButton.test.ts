// The shared chrome icon-button builder: a catalogue string glyph (the header
// chevrons and actions) or a Node glyph (the ride's inline SVG, issue 691)
// both land inside the one aria-hidden glyph span.

import { afterEach, describe, expect, it } from "vitest";
import { createIconButton } from "./iconButton";

afterEach(() => {
  document.body.replaceChildren();
});

describe("createIconButton", () => {
  it("builds a native button with the accessible name and a string glyph", () => {
    const { button, glyph } = createIconButton(
      "test-button",
      "test-glyph",
      "Back",
      "\u2039"
    );
    expect(button.type).toBe("button");
    expect(button.className).toBe("sb-icon-button test-button");
    expect(button.getAttribute("aria-label")).toBe("Back");
    expect(glyph.className).toBe("sb-icon-button__glyph test-glyph");
    expect(glyph.getAttribute("aria-hidden")).toBe("true");
    expect(glyph.textContent).toBe("\u2039");
    expect(button.children.length).toBe(1);
    expect(button.children[0]).toBe(glyph);
  });

  it("places a Node glyph inside the same aria-hidden span", () => {
    const icon = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    icon.setAttribute("viewBox", "0 0 24 24");
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("d", "M0 0");
    icon.append(path);

    const { button, glyph } = createIconButton(
      "test-button",
      "test-glyph",
      "Fullscreen",
      icon
    );
    expect(glyph.className).toBe("sb-icon-button__glyph test-glyph");
    expect(glyph.getAttribute("aria-hidden")).toBe("true");
    expect(glyph.children.length).toBe(1);
    expect(glyph.children[0]).toBe(icon);
    expect(glyph.textContent).toBe("");
    expect(button.children.length).toBe(1);
    expect(button.children[0]).toBe(glyph);
  });
});

// uPlot wrapper tests (UI-16): the driver seam the DOM tests use, the inert
// handle for a DOM without a 2D canvas, target clearing and the token-in-name
// colour fallback. The real uPlot rendering is exercised in the Playwright
// summary spec over the built app; happy-dom has no canvas.

import { afterEach, describe, expect, it, vi } from "vitest";
import {
  createPlot,
  cssToken,
  plotTheme,
  setPlotDriver,
  type PlotOptions
} from "./uplot";

const OPTIONS: PlotOptions = {
  width: 300,
  height: 164,
  series: [{}, { scale: "power" }]
};

afterEach(() => {
  setPlotDriver(null);
});

describe("uplot wrapper", () => {
  it("clears the target and forwards options and data to the active driver", () => {
    const seen: unknown[] = [];
    setPlotDriver({
      create(target, options, data) {
        seen.push(target, options, data);
        return { setData: vi.fn(), setSize: vi.fn(), destroy: vi.fn() };
      }
    });
    const target = document.createElement("div");
    target.append(document.createElement("span"));
    const data: [number[], number[]] = [[0, 1], [100, 200]];

    createPlot(target, OPTIONS, data);

    expect(target.childNodes).toHaveLength(0);
    expect(seen[0]).toBe(target);
    expect(seen[1]).toBe(OPTIONS);
    expect(seen[2]).toBe(data);
  });

  it("returns an inert handle when the DOM has no 2D canvas (happy-dom)", () => {
    const target = document.createElement("div");
    const handle = createPlot(target, OPTIONS, [[0], [1]]);
    expect(() => {
      handle.setData([[0], [2]]);
      handle.setSize(100, 50);
      handle.destroy();
    }).not.toThrow();
  });

  it("resolves tokens with a fallback when no theme stylesheet is loaded", () => {
    expect(cssToken("--not-a-token", "CanvasText")).toBe("CanvasText");
    const theme = plotTheme();
    for (const value of Object.values(theme)) expect(value.length).toBeGreaterThan(0);
  });

  it("falls back to the keyword when the token lookup itself throws", () => {
    const spy = vi.spyOn(window, "getComputedStyle").mockImplementation(() => {
      throw new Error("no view");
    });
    try {
      expect(cssToken("--series-hr", "CanvasText")).toBe("CanvasText");
    } finally {
      spy.mockRestore();
    }
  });

  it("treats a canvas whose 2D context throws as having no canvas", () => {
    const original = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = () => {
      throw new Error("no context");
    };
    try {
      const target = document.createElement("div");
      expect(() => createPlot(target, OPTIONS, [[0], [1]])).not.toThrow();
    } finally {
      HTMLCanvasElement.prototype.getContext = original;
    }
  });
});

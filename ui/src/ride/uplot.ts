// The uPlot wrapper (UI-16, Q23 = a, Q25 = a) — the one place the web UI
// touches the bundled chart library (`uplot`, the single runtime dependency).
// The compact summary plot (`Summary.ts`) creates its plot through this seam
// and the wide L03 live graph (UI-20) reuses it; no other module imports
// `uplot` directly.
//
// The wrapper keeps the chart library behind a small handle (`setData`,
// `setSize`, `destroy`) and behind a driver that a DOM test can replace
// (`setPlotDriver`). happy-dom has no 2D canvas context, so the default
// driver returns an inert handle there instead of letting uPlot schedule a
// draw on a null context; tests that assert the chart configuration install
// a recording driver. In a real browser (and under a stub canvas) the default
// driver builds the uPlot instance and forwards the handle calls.
//
// Colours reach uPlot as resolved CSS values, never as canvas-unknown
// custom-property references: `plotTheme()` reads the theme tokens off the
// document root at chart creation time, and falls back to a system colour
// keyword when no theme stylesheet is loaded (a DOM test without the app).

import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";

export type PlotOptions = uPlot.Options;
export type PlotData = uPlot.AlignedData;
export type PlotSeries = uPlot.Series;
export type PlotAxis = uPlot.Axis;
export type PlotScale = uPlot.Scale;
export type PlotScales = uPlot.Scales;
export type PlotRange = uPlot.Range.MinMax;

export interface PlotHandle {
  /** Replace the aligned data and redraw (the live graph of UI-20). */
  setData(data: PlotData): void;
  /** Resize the plot to the container width at the chart's fixed height. */
  setSize(width: number, height: number): void;
  /** Remove the plot's DOM and listeners; safe to call more than once. */
  destroy(): void;
}

export interface PlotDriver {
  create(target: HTMLElement, options: PlotOptions, data: PlotData): PlotHandle;
}

/** The series and axis colours a chart consumes, resolved from the token layer. */
export interface PlotTheme {
  readonly text: string;
  readonly grid: string;
  readonly axis: string;
  readonly power: string;
  readonly aux: string;
  readonly heartRate: string;
  readonly target: string;
}

/**
 * One theme token as a value uPlot can paint with. A custom property
 * definition resolves to its concrete colour here (the canvas API does not
 * understand custom-property references); an absent theme falls back to a
 * system colour keyword so a headless DOM test never gets an empty string.
 */
export function cssToken(name: string, fallback: string): string {
  if (typeof document === "undefined" || document.documentElement === null) return fallback;
  try {
    const value = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
    return value === "" ? fallback : value;
  } catch {
    return fallback;
  }
}

/**
 * The chart palette of style-guide §10/§13: trace colours are the series
 * tokens, gridlines `color.data.grid`, axis labels `color.text.secondary`
 * and the axis line `color.border.strong`.
 */
export function plotTheme(): PlotTheme {
  return {
    text: cssToken("--color-text-secondary", "CanvasText"),
    grid: cssToken("--color-data-grid", "GrayText"),
    axis: cssToken("--color-border-strong", "GrayText"),
    power: cssToken("--series-power", "CanvasText"),
    aux: cssToken("--series-aux", "CanvasText"),
    heartRate: cssToken("--series-hr", "CanvasText"),
    target: cssToken("--series-target", "CanvasText")
  };
}

/** Whether this DOM has a real 2D canvas (false in happy-dom / jsdom). */
function hasCanvas2d(): boolean {
  if (typeof document === "undefined") return false;
  try {
    const canvas = document.createElement("canvas");
    if (typeof canvas.getContext !== "function") return false;
    return canvas.getContext("2d") !== null;
  } catch {
    return false;
  }
}

function inertHandle(): PlotHandle {
  return {
    setData() {
      /* no canvas to redraw on */
    },
    setSize() {
      /* no canvas to resize */
    },
    destroy() {
      /* nothing was mounted */
    }
  };
}

const defaultDriver: PlotDriver = {
  create(target, options, data) {
    if (!hasCanvas2d()) return inertHandle();
    const plot = new uPlot(options, data, target);
    return {
      setData(next) {
        plot.setData(next);
      },
      setSize(width, height) {
        plot.setSize({ width, height });
      },
      destroy() {
        plot.destroy();
      }
    };
  }
};

let driver: PlotDriver = defaultDriver;

/**
 * Install a recording/stub plot driver for DOM tests, or `null` to restore
 * the default uPlot driver.
 */
export function setPlotDriver(next: PlotDriver | null): void {
  driver = next ?? defaultDriver;
}

/** Create a plot inside `target` (clearing whatever the target held) through the active driver. */
export function createPlot(target: HTMLElement, options: PlotOptions, data: PlotData): PlotHandle {
  target.replaceChildren();
  return driver.create(target, options, data);
}

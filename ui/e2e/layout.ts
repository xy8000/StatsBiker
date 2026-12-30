// PW-01 — the one shared layout helper of the browser harness (NFR-63,
// NFR-27). Every later screen card (UI-07 … UI-21) adds its route by calling
// `assertRouteAtSixWidths`, so the three conditions of NFR-63 are measured in
// a real layout engine instead of hand-checked:
//
//   1. no horizontal overflow  — document.documentElement.scrollWidth <= window.innerWidth
//   2. no clipped text          — scrollHeight <= clientHeight on every text box
//   3. no control under 44 px   — every interactive control is at least 44 x 44 px
//
// The six widths are the ones the plan (§2.4, PW-01) and the card name for
// NFR-63: 390 / 600 / 768 / 1200 / 1440 / 1920 px. (docs/requirements.md §6
// still lists 1024 in place of 600; the card and plan are the authority here
// and that mismatch is recorded in the PW-01 PR body.)
//
// On top of the six-width gate the file carries the NFR-27 box-stability
// capture: `captureBoxes`, `diffBoxes` and `assertBoxesStable`, which UI-14
// calls around opening and closing a notice so the screen behind it keeps
// 0 px movement.

import type { Page } from "@playwright/test";

/** The six NFR-63 verification widths, in ascending order. */
export const SIX_WIDTHS = [390, 600, 768, 1200, 1440, 1920] as const;

/** One of the six viewport widths. */
export type SixWidth = (typeof SIX_WIDTHS)[number];

/** NFR-63: no interactive control is smaller than this in either direction. */
export const MIN_CONTROL_PX = 44;

/** The viewport height every width is measured at (portrait phone to TV). */
export const VIEWPORT_HEIGHT = 900;

/** The selector that proves a route mounted: the shell's screen host child. */
export const DEFAULT_READY_SELECTOR = "sb-app-shell .sb-app-shell__screen > *";

export type LayoutViolationKind =
  | "horizontal-overflow"
  | "inner-overflow"
  | "clipped-text"
  | "small-control";

/**
 * Chromium reports one pixel more scrollHeight than clientHeight for a
 * `line-height: 1` glyph box (the back chevron span of the shared icon button
 * is 18 px tall with 19 px of line metrics, overflow visible). The box clips
 * nothing, so the clipped-text check tolerates that rounding pixel and fails
 * from a real overflow upward.
 */
export const CLIPPED_TEXT_ROUNDING_PX = 1;

export interface LayoutViolation {
  kind: LayoutViolationKind;
  /** Short description of the offending element (`tag.class`, or `html`). */
  element: string;
  /** The measured numbers behind the violation. */
  detail: string;
}

/**
 * Measure the three NFR-63 conditions on the current page. Returns one entry
 * per violation, in the order: horizontal overflow, clipped text, small
 * control. An empty list is a pass.
 */
export async function collectLayoutViolations(page: Page): Promise<LayoutViolation[]> {
  return page.evaluate(
    (options: { minControlPx: number; clippedTextRoundingPx: number }): LayoutViolation[] => {
      const { minControlPx, clippedTextRoundingPx } = options;
      const violations: LayoutViolation[] = [];

      const describe = (element: Element): string => {
        const tag = element.tagName.toLowerCase();
        const className = element.getAttribute("class") ?? "";
        const classes = className.trim() === "" ? "" : `.${className.trim().split(/\s+/).join(".")}`;
        return `${tag}${classes}`;
      };

      const isVisible = (element: Element): boolean => {
        const style = getComputedStyle(element);
        if (style.display === "none" || style.visibility === "hidden" || style.visibility === "collapse") {
          return false;
        }
        const rect = element.getBoundingClientRect();
        return rect.width > 0 && rect.height > 0;
      };

      // 1. No horizontal overflow.
      const root = document.documentElement;
      if (root.scrollWidth > window.innerWidth) {
        violations.push({
          kind: "horizontal-overflow",
          element: "html",
          detail: `scrollWidth ${root.scrollWidth} > innerWidth ${window.innerWidth}`
        });
      }

      const elements = Array.from(document.querySelectorAll("body *"));

      // 1b. No overflow inside an inner scrollport (ISSUE-257): a negative
      //     margin inside the LaptopShell content column pushed the body
      //     outside the scrollable box (clipped 24 px at the left, 24 px of
      //     dead scroll space at the right) while the document itself stayed
      //     at innerWidth. Any element whose computed overflow-x is auto or
      //     scroll must keep scrollWidth <= clientWidth. The chart (uPlot
      //     canvases clipped inside the ride graph) is excluded.
      for (const element of elements) {
        if (!isVisible(element)) continue;
        if (element.closest(".sb-ride-graph")) continue;
        const style = getComputedStyle(element);
        if (style.overflowX !== "auto" && style.overflowX !== "scroll") continue;
        const scrollWidth = (element as HTMLElement).scrollWidth;
        const clientWidth = (element as HTMLElement).clientWidth;
        if (
          Number.isFinite(scrollWidth) &&
          Number.isFinite(clientWidth) &&
          scrollWidth > clientWidth + clippedTextRoundingPx
        ) {
          violations.push({
            kind: "inner-overflow",
            element: describe(element),
            detail: `scrollWidth ${scrollWidth} > clientWidth ${clientWidth}`
          });
        }
      }

      // 2. No clipped text: every element holding a non-blank text node must
      //    fit its own box vertically (scrollHeight <= clientHeight, with the
      //    one-pixel glyph line-box rounding tolerance passed in).
      for (const element of elements) {
        if (!isVisible(element)) continue;
        const holdsText = Array.from(element.childNodes).some(
          (node) => node.nodeType === Node.TEXT_NODE && /\S/.test(node.textContent ?? "")
        );
        if (!holdsText) continue;
        const scrollHeight = (element as HTMLElement).scrollHeight;
        const clientHeight = (element as HTMLElement).clientHeight;
        if (
          Number.isFinite(scrollHeight) &&
          Number.isFinite(clientHeight) &&
          scrollHeight > clientHeight + clippedTextRoundingPx
        ) {
          const text = (element.textContent ?? "").trim().slice(0, 60);
          violations.push({
            kind: "clipped-text",
            element: describe(element),
            detail: `scrollHeight ${scrollHeight} > clientHeight ${clientHeight} ("${text}")`
          });
        }
      }

      // 3. No interactive control under the 44 px floor.
      const controlSelector =
        "a[href], button, input, select, textarea, [role='button'], [role='link'], [role='tab'], [tabindex]";
      for (const element of Array.from(document.querySelectorAll(controlSelector))) {
        if (!isVisible(element)) continue;
        const rect = element.getBoundingClientRect();
        const width = Math.round(rect.width * 100) / 100;
        const height = Math.round(rect.height * 100) / 100;
        if (width < minControlPx || height < minControlPx) {
          violations.push({
            kind: "small-control",
            element: describe(element),
            detail: `${width} x ${height} px is below the ${minControlPx} px floor`
          });
        }
      }

      return violations;
    },
    { minControlPx: MIN_CONTROL_PX, clippedTextRoundingPx: CLIPPED_TEXT_ROUNDING_PX }
  );
}

/** Render a violation list as one readable failure message. */
export function formatViolations(label: string, violations: readonly LayoutViolation[]): string {
  const rows = violations.map((violation) => `  - [${violation.kind}] ${violation.element}: ${violation.detail}`);
  return `${label}: ${violations.length} layout violation(s)\n${rows.join("\n")}`;
}

/**
 * Assert the three NFR-63 conditions on the current page. Throws one Error
 * naming every violation — the message is what the "gate bites" spec of
 * ui/e2e/layout.spec.ts matches on.
 */
export async function assertLayout(page: Page, label = "layout"): Promise<void> {
  const violations = await collectLayoutViolations(page);
  if (violations.length > 0) {
    throw new Error(formatViolations(label, violations));
  }
}

export interface SixWidthOptions {
  /** Fixture set of the `?fixture=` harness; `default` unless overridden. */
  fixture?: string;
  /** Locator that proves the route rendered before measuring. */
  readySelector?: string;
  /** Viewport height; VIEWPORT_HEIGHT unless overridden. */
  viewportHeight?: number;
}

/**
 * Load one route of the dev harness (`/?route=…&fixture=…`) at each of the
 * six NFR-63 widths and assert the layout gate at every one. This is the call
 * every screen card adds in its own spec.
 */
export async function assertRouteAtSixWidths(
  page: Page,
  route: string,
  options: SixWidthOptions = {}
): Promise<void> {
  const fixture = options.fixture ?? "default";
  const readySelector = options.readySelector ?? DEFAULT_READY_SELECTOR;
  const viewportHeight = options.viewportHeight ?? VIEWPORT_HEIGHT;
  const query = `?route=${encodeURIComponent(route)}&fixture=${encodeURIComponent(fixture)}`;

  for (const width of SIX_WIDTHS) {
    await page.setViewportSize({ width, height: viewportHeight });
    await page.goto(`/${query}`);
    await page.locator(readySelector).first().waitFor({ state: "visible" });
    await assertLayout(page, `${route} at ${width} px`);
  }
}


// ---- table edge measurement (ISSUE-259 / ISSUE-260) -----------------------

export interface TableEdgeOptions {
  /** The table (or flex table container) selector. */
  table: string;
  /** Header-cell selector, in order. */
  headerCell: string;
  /** One body row selector. */
  row: string;
  /** Cell selector inside that row, in order. */
  cell: string;
}

export interface TableEdgeMeasurement {
  tableLeft: number;
  tableRight: number;
  /** Left edge of the first header / row cell that holds text. */
  headerFirstTextLeft: number | null;
  rowFirstTextLeft: number | null;
  /** Right edge of the last header / row cell that holds text. */
  headerLastTextRight: number | null;
  rowLastTextRight: number | null;
  headerFirstCellLeft: number;
  rowFirstCellLeft: number;
  headerLastCellRight: number;
  rowLastCellRight: number;
}

/**
 * Measure the table's outer edges, the first/last header and row text edges
 * and the first/last cell boxes — the numbers behind the ISSUE-259 "no text
 * touches the table edge; header and rows align to the same edges" gate.
 */
export async function measureTableEdges(
  page: Page,
  options: TableEdgeOptions
): Promise<TableEdgeMeasurement> {
  return page.evaluate((selectors: TableEdgeOptions): TableEdgeMeasurement => {
    const table = document.querySelector(selectors.table);
    const row = document.querySelector(selectors.row);
    if (table === null || row === null) throw new Error("table edges: table or row missing");
    const headerCells = Array.from(table.querySelectorAll(selectors.headerCell));
    const rowCells = Array.from(row.querySelectorAll(selectors.cell));
    const firstOf = (cells: Element[]): Element => {
      const cell = cells[0];
      if (cell === undefined) throw new Error("table edges: no cells");
      return cell;
    };
    const lastOf = (cells: Element[]): Element => {
      const cell = cells[cells.length - 1];
      if (cell === undefined) throw new Error("table edges: no cells");
      return cell;
    };
    const textRect = (cell: Element): DOMRect | null => {
      if ((cell.textContent ?? "").trim() === "") return null;
      const range = document.createRange();
      range.selectNodeContents(cell);
      const rect = range.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0 ? rect : null;
    };
    const firstTextLeft = (cells: Element[]): number | null => {
      for (const cell of cells) {
        const rect = textRect(cell);
        if (rect !== null) return rect.left;
      }
      return null;
    };
    const lastTextRight = (cells: Element[]): number | null => {
      for (let index = cells.length - 1; index >= 0; index -= 1) {
        const cell = cells[index];
        if (cell === undefined) continue;
        const rect = textRect(cell);
        if (rect !== null) return rect.right;
      }
      return null;
    };
    const tableBox = table.getBoundingClientRect();
    return {
      tableLeft: tableBox.left,
      tableRight: tableBox.right,
      headerFirstTextLeft: firstTextLeft(headerCells),
      rowFirstTextLeft: firstTextLeft(rowCells),
      headerLastTextRight: lastTextRight(headerCells),
      rowLastTextRight: lastTextRight(rowCells),
      headerFirstCellLeft: firstOf(headerCells).getBoundingClientRect().left,
      rowFirstCellLeft: firstOf(rowCells).getBoundingClientRect().left,
      headerLastCellRight: lastOf(headerCells).getBoundingClientRect().right,
      rowLastCellRight: lastOf(rowCells).getBoundingClientRect().right
    };
  }, options);
}

// ---- NFR-27 box stability -------------------------------------------------

export interface BoxRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Named CSS selectors to measure, e.g. `{ gauge: "sb-gauge", values: ".sb-value-row" }`. */
export type BoxSelectorMap = Record<string, string>;

/** A measured box per selector name, or null when the selector matched nothing. */
export type BoxSnapshot = Record<string, BoxRect | null>;

/** Capture the bounding box of one element per selector. */
export async function captureBoxes(page: Page, selectors: BoxSelectorMap): Promise<BoxSnapshot> {
  return page.evaluate((map: BoxSelectorMap): BoxSnapshot => {
    const snapshot: BoxSnapshot = {};
    for (const [name, selector] of Object.entries(map)) {
      const element = document.querySelector(selector);
      if (element === null) {
        snapshot[name] = null;
        continue;
      }
      const rect = element.getBoundingClientRect();
      snapshot[name] = { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
    }
    return snapshot;
  }, selectors);
}

export interface BoxMovement {
  name: string;
  before: BoxRect | null;
  after: BoxRect | null;
  /** Largest absolute change across x, y, width and height, in px. */
  maxDeltaPx: number;
}

/** Sub-pixel noise from layout rounding is not movement. */
const MOVEMENT_EPSILON_PX = 0.01;

/**
 * Compare two box snapshots: returns every box that moved by more than
 * 0.01 px, or that appeared, disappeared or matched nothing in one of the
 * two captures.
 */
export function diffBoxes(before: BoxSnapshot, after: BoxSnapshot): BoxMovement[] {
  const movements: BoxMovement[] = [];
  const names = new Set([...Object.keys(before), ...Object.keys(after)]);
  for (const name of names) {
    const first = before[name] ?? null;
    const second = after[name] ?? null;
    if (first === null || second === null) {
      if (first === second) continue;
      movements.push({ name, before: first, after: second, maxDeltaPx: Number.POSITIVE_INFINITY });
      continue;
    }
    const delta = Math.max(
      Math.abs(first.x - second.x),
      Math.abs(first.y - second.y),
      Math.abs(first.width - second.width),
      Math.abs(first.height - second.height)
    );
    if (delta > MOVEMENT_EPSILON_PX) {
      movements.push({ name, before: first, after: second, maxDeltaPx: delta });
    }
  }
  return movements;
}

/** Render a movement list as one readable failure message. */
export function formatMovements(label: string, movements: readonly BoxMovement[]): string {
  const rows = movements.map(
    (movement) =>
      `  - ${movement.name}: moved ${movement.maxDeltaPx.toFixed(2)} px ` +
      `(${JSON.stringify(movement.before)} -> ${JSON.stringify(movement.after)})`
  );
  return `${label}: ${movements.length} box(es) moved\n${rows.join("\n")}`;
}

export interface BoxStabilitySteps {
  /** Runs while the notice/dialog is present (open it here). */
  open?: () => Promise<void>;
  /** Runs to return to the resting state (close it here). */
  close?: () => Promise<void>;
}

export interface BoxStabilityResult {
  before: BoxSnapshot;
  during: BoxSnapshot;
  after: BoxSnapshot;
}

/**
 * NFR-27: capture the named boxes before, during (after `open`) and after
 * (after `close`) a transition and fail on any movement beyond 0.01 px.
 * `open`/`close` may be omitted when the caller only needs the snapshots for
 * the current state; `assertBoxesStable(page, selectors)` then simply
 * captures before === during === after and returns them.
 */
export async function assertBoxesStable(
  page: Page,
  selectors: BoxSelectorMap,
  steps: BoxStabilitySteps = {},
  label = "box stability"
): Promise<BoxStabilityResult> {
  const before = await captureBoxes(page, selectors);

  let during = before;
  if (steps.open !== undefined) {
    await steps.open();
    during = await captureBoxes(page, selectors);
    const opened = diffBoxes(before, during);
    if (opened.length > 0) {
      throw new Error(formatMovements(`${label} (while open)`, opened));
    }
  }

  let after = during;
  if (steps.close !== undefined) {
    await steps.close();
    after = await captureBoxes(page, selectors);
    const closed = diffBoxes(before, after);
    if (closed.length > 0) {
      throw new Error(formatMovements(`${label} (after close)`, closed));
    }
  }

  return { before, during, after };
}

// ---- NFR-50 text scaling (CS-14) -----------------------------------------

/**
 * The theme's font-size tokens (style-guide §3 rule 3: "at 200% text scaling
 * every token doubles; the layout reflows"). The weight and line-height tokens
 * (`--type-*-weight`, `--type-*-line-height`) stay — only sizes double.
 */
export const TYPE_SIZE_TOKENS = [
  "--type-body",
  "--type-body-small",
  "--type-caption",
  "--type-display-metric",
  "--type-label",
  "--type-metric-large",
  "--type-metric-medium",
  "--type-notice",
  "--type-small",
  "--type-table",
  "--type-title-screen",
  "--type-title-section",
  "--type-unit"
] as const;

/**
 * NFR-50 / NFR-23: scale the text by `factor` the way the style guide defines
 * the 200 % state — every `--type-*` size token doubles on the root. Run it
 * after the screen mounted: the tokens are read from the computed root style
 * and written back inline, so `[data-theme]` blocks cannot win over them.
 */
export async function applyTextScale(page: Page, factor: number): Promise<void> {
  await page.evaluate(
    (options: { tokens: readonly string[]; factor: number }) => {
      const root = document.documentElement;
      for (const token of options.tokens) {
        const inline = root.style.getPropertyValue(token);
        const current =
          inline !== "" ? parseFloat(inline) : parseFloat(getComputedStyle(root).getPropertyValue(token));
        if (Number.isFinite(current)) root.style.setProperty(token, `${current * options.factor}px`);
      }
    },
    { tokens: TYPE_SIZE_TOKENS, factor }
  );
}

// ---- NFR-55 accessibility tree --------------------------------------------

/** One accessible node's role and the text it exposes to assistive tech. */
export interface AccessibilityText {
  role: string;
  text: string;
}

/** The Chromium accessibility tree of the current page: node count and every exposed name/description. */
export interface AccessibilityTree {
  /** The number of accessibility nodes (an unrendered page reports only the root). */
  nodes: number;
  /** Every non-empty name and description in tree order. */
  texts: AccessibilityText[];
}

/**
 * NFR-55: read the full Chromium accessibility tree over CDP — what a screen
 * reader gets from the page, custom elements and the ride's strip included —
 * with every node's accessible name and description.
 */
export async function collectAccessibilityTree(page: Page): Promise<AccessibilityTree> {
  const client = await page.context().newCDPSession(page);
  try {
    const result = (await client.send("Accessibility.getFullAXTree")) as {
      nodes?: Array<{
        role?: { value?: unknown };
        name?: { value?: unknown };
        description?: { value?: unknown };
      }>;
    };
    const nodes = Array.isArray(result.nodes) ? result.nodes : [];
    const texts: AccessibilityText[] = [];
    for (const node of nodes) {
      const role = typeof node.role?.value === "string" ? node.role.value : "";
      for (const field of [node.name?.value, node.description?.value]) {
        if (typeof field !== "string") continue;
        const text = field.trim();
        if (text !== "") texts.push({ role, text });
      }
    }
    return { nodes: nodes.length, texts };
  } finally {
    await client.detach();
  }
}

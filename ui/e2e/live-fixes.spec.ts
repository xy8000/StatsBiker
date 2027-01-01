// v0.1.6 operator bug report (voice message 2026-12-20) — live ride fixes in a
// real browser: the 10 min / Full workout switch answers every single click,
// the 10-minute window keeps 30 s of the past, the playhead is a bare line (no
// knob), the footer drops the SCALE word and centres its controls on one 44 px
// line, Next is disabled at the last block, and the overview strip only draws
// labels that fit (numbered `Block N` where space is short, nothing where even
// that is too wide).
//
// Runs over the BUILT ui/dist through `?route=workout&fixture=default|dense`
// at the wide widths (1280 / 1440) of NFR-63. The harness sits outside ui/src,
// so the token lint does not scan it — it still carries no colour literal and
// no custom-property reference.

import { expect, test, type Page } from "@playwright/test";

const VIEWPORT_HEIGHT = 900;
const SWITCH_10 = '.sb-ride-graph__window-button[data-mode="10min"]';
const SWITCH_WHOLE = '.sb-ride-graph__window-button[data-mode="whole"]';

async function openRide(page: Page, width: number, fixture = "default"): Promise<void> {
  await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
  await page.goto(`/?route=workout&fixture=${fixture}`);
  await expect(page.locator("sb-screen-workout sb-ride-graph")).toBeVisible();
}

for (const width of [1280, 1440] as const) {
  test(`the 10 min / Full workout switch answers every click at ${width} px`, async ({ page }) => {
    // Stopped clock: the shell's 100 ms poll is stepped by hand (runFor), so a
    // lost click cannot hide behind timing luck.
    await page.clock.install();
    await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
    await page.goto("/?route=workout&fixture=default");
    const graph = page.locator("sb-ride-graph");
    await expect(graph).toBeVisible();
    await page.clock.runFor(200);

    // The cause of the swallowing (10 Hz DOM churn on the switch buttons): one
    // second of unchanged poll ticks must write nothing at all into the graph.
    await page.evaluate(() => {
      const scope = window as unknown as { __graphMutations?: number };
      scope.__graphMutations = 0;
      const observer = new MutationObserver((records) => {
        scope.__graphMutations = (scope.__graphMutations ?? 0) + records.length;
      });
      observer.observe(document.querySelector("sb-ride-graph") as Node, {
        subtree: true,
        childList: true,
        attributes: true,
        characterData: true
      });
      (window as unknown as { __graphObserver?: MutationObserver }).__graphObserver = observer;
    });
    await page.clock.runFor(1000);
    const idleMutations = await page.evaluate(() => {
      (window as unknown as { __graphObserver?: MutationObserver }).__graphObserver?.disconnect();
      return (window as unknown as { __graphMutations?: number }).__graphMutations ?? -1;
    });
    expect(idleMutations, "graph DOM mutations across ten unchanged polls").toBe(0);

    // Ten round trips, each click followed by a poll tick: every click switches
    // immediately and the poll never overwrites or eats the selection.
    for (let round = 0; round < 10; round += 1) {
      await page.locator(SWITCH_10).click();
      await expect(graph, `round ${round}: 10 min`).toHaveAttribute("data-mode", "10min");
      await expect(graph).toHaveAttribute("data-playhead", "5");
      await expect(page.locator(SWITCH_10)).toHaveAttribute("aria-pressed", "true");
      await expect(page.locator(SWITCH_WHOLE)).toHaveAttribute("aria-pressed", "false");
      await page.clock.runFor(100);
      await expect(graph).toHaveAttribute("data-mode", "10min");

      await page.locator(SWITCH_WHOLE).click();
      await expect(graph, `round ${round}: Full workout`).toHaveAttribute("data-mode", "whole");
      await expect(graph).toHaveAttribute("data-playhead", "75");
      await expect(page.locator(SWITCH_WHOLE)).toHaveAttribute("aria-pressed", "true");
      await expect(page.locator(SWITCH_10)).toHaveAttribute("aria-pressed", "false");
      await page.clock.runFor(100);
      await expect(graph).toHaveAttribute("data-mode", "whole");
    }
  });
}

test("the playhead is a bare 2 px line without a knob", async ({ page }) => {
  await openRide(page, 1440);
  const graph = page.locator("sb-ride-graph");
  const playhead = graph.locator(".sb-ride-graph__playhead");
  await expect(playhead).toBeVisible();
  const shape = await playhead.evaluate((element) => {
    const before = getComputedStyle(element, "::before");
    const after = getComputedStyle(element, "::after");
    const rect = element.getBoundingClientRect();
    const plot = (element.closest("sb-ride-graph") as HTMLElement)
      .querySelector(".u-over")
      ?.getBoundingClientRect();
    return {
      beforeContent: before.content,
      afterContent: after.content,
      width: rect.width,
      height: rect.height,
      plotHeight: plot?.height ?? 0
    };
  });
  expect(shape.beforeContent).toBe("none");
  expect(shape.afterContent).toBe("none");
  expect(Math.round(shape.width)).toBe(2);
  expect(shape.height).toBeGreaterThan(100);
  expect(Math.round(shape.height)).toBe(Math.round(shape.plotHeight));
});

test("the footer drops the SCALE label and centres its controls on one 44 px line", async ({
  page
}) => {
  await openRide(page, 1440);
  const bar = page.locator(".sb-screen-workout__wide-bar");
  // No visible SCALE word anywhere on the ride screen (the footer stepper's
  // label is hidden and empty; the topbar's contract slot is hidden too).
  await expect(page.locator("sb-screen-workout .sb-scale-stepper__label:visible")).toHaveCount(0);
  await expect(bar.locator(".sb-scale-stepper__label")).toHaveText("");
  await expect(bar.locator(".sb-scale-stepper__value")).toHaveText("100");

  const boxes = await bar.evaluate((element) => {
    const pick = (selector: string): { top: number; height: number; center: number } => {
      const node = element.querySelector(selector) as HTMLElement | null;
      if (node === null) throw new Error(`missing ${selector}`);
      const rect = node.getBoundingClientRect();
      return { top: rect.top, height: rect.height, center: rect.top + rect.height / 2 };
    };
    return {
      next: pick(".sb-bottom-bar-two-action__slot-secondary"),
      pause: pick(".sb-bottom-bar-two-action__slot-primary"),
      scaleMinus: pick(".sb-scale-stepper__button-minus"),
      scalePlus: pick(".sb-scale-stepper__button-plus"),
      scaleValue: pick(".sb-scale-stepper__value-slot"),
      erg: pick(".sb-segmented-control__option-erg"),
      sim: pick(".sb-segmented-control__option-sim")
    };
  });
  const reference = boxes.next.center;
  for (const [name, box] of Object.entries(boxes)) {
    expect(Math.abs(box.center - reference), `${name} vertical centre`).toBeLessThanOrEqual(0.5);
    expect(Math.round(box.height), `${name} box height`).toBe(44);
  }

  // Compact (390 px): the same one stepper travels into the control band and
  // still shows no SCALE word.
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?route=workout&fixture=default");
  await expect(page.locator("sb-screen-workout .sb-scale-stepper__value")).toHaveText("100");
  await expect(page.locator("sb-screen-workout .sb-scale-stepper__label:visible")).toHaveCount(0);
});

// Issue 733: the wide control bar keeps its three blocks (actions, scale
// stepper, ERG|SIM switch) side by side with the switch anchored at the bar's
// right end, the next/pause slots at the contract's 132/200 px, even 16 px
// gaps across the right-hand group, no box intersection, and a track outline
// that reads against the bar's fill.
type BarBox = { name: string; left: number; right: number; top: number; bottom: number; width: number };

for (const width of [1200, 1440] as const) {
  for (const fixture of ["default", "cluster-mirror-ride", "free"] as const) {
    test(`the wide control bar right-anchors its controls without overlap (${fixture} @ ${width} px)`, async ({
      page
    }) => {
      await openRide(page, width, fixture);
      const measured = await page.evaluate(() => {
        const bar = document.querySelector(".sb-screen-workout__wide-bar") as HTMLElement | null;
        if (bar === null) throw new Error("missing wide bar");
        const barRect = bar.getBoundingClientRect();
        const specs: [string, string][] = [
          ["pause", ".sb-bottom-bar-two-action__slot-primary"],
          ["next", ".sb-bottom-bar-two-action__slot-secondary"],
          ["stepper", "sb-scale-stepper, sb-stepper"],
          ["chips", ".sb-screen-workout__chips"],
          ["mode", "sb-segmented-control"]
        ];
        const boxes: BarBox[] = [];
        for (const [name, selector] of specs) {
          const node = bar.querySelector(selector) as HTMLElement | null;
          if (node === null) continue;
          if (node.closest("[hidden]") !== null) continue;
          if (getComputedStyle(node).display === "none") continue;
          const rect = node.getBoundingClientRect();
          if (rect.width === 0 || rect.height === 0) continue;
          boxes.push({
            name,
            left: rect.left,
            right: rect.right,
            top: rect.top,
            bottom: rect.bottom,
            width: rect.width
          });
        }
        const mode = bar.querySelector("sb-segmented-control");
        const actions = bar.querySelector(".sb-screen-workout__actions");
        return {
          boxes,
          barLeft: barRect.left,
          barHeight: barRect.height,
          actionsRight: actions === null ? 0 : actions.getBoundingClientRect().right,
          barRight: barRect.right,
          barPaddingRight: parseFloat(getComputedStyle(bar).paddingRight),
          barFill: getComputedStyle(bar).backgroundColor,
          modeBorder: mode === null ? "" : getComputedStyle(mode).borderTopColor,
          modeBorderWidth: mode === null ? "" : getComputedStyle(mode).borderTopWidth
        };
      });

      const byName = new Map(measured.boxes.map((box) => [box.name, box]));
      const mode = byName.get("mode");
      expect(mode, "mode switch box").toBeDefined();
      // The switch holds the bar's right end.
      const contentRight = measured.barRight - measured.barPaddingRight;
      expect(Math.abs((mode as BarBox).right - contentRight), "mode right edge").toBeLessThanOrEqual(1);
      // The track outline reads on the bar (border-as-fill would match the fill).
      expect(measured.modeBorderWidth).toBe("1px");
      expect(measured.modeBorder).not.toBe(measured.barFill);

      const pause = byName.get("pause");
      expect(pause, "primary slot box").toBeDefined();
      expect(Math.abs((pause as BarBox).width - 200), "primary slot width").toBeLessThanOrEqual(1);
      const next = byName.get("next");
      if (next !== undefined) {
        expect(Math.abs(next.width - 132), "secondary slot width").toBeLessThanOrEqual(1);
      }

      // No pairwise intersection (the adjacent Pause/Next pair is one bar).
      const boxes = measured.boxes;
      for (let i = 0; i < boxes.length; i += 1) {
        for (let j = i + 1; j < boxes.length; j += 1) {
          const a = boxes[i] as BarBox;
          const b = boxes[j] as BarBox;
          if (a.name === "pause" && b.name === "next") continue;
          if (b.name === "pause" && a.name === "next") continue;
          const overlapX = Math.min(a.right, b.right) - Math.max(a.left, b.left);
          const overlapY = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
          expect(
            overlapX <= 0.5 || overlapY <= 0.5,
            `${a.name} / ${b.name} overlap ${overlapX} x ${overlapY}`
          ).toBe(true);
        }
      }

      // Issue 789: the chips are centred on the bar's true midpoint, SCALE
      // sits 16 px right of the chips, and ERG|SIM keeps the bar's end.
      const barCentre = (measured.barLeft + measured.barRight) / 2;
      const chips = byName.get("chips");
      const stepper = byName.get("stepper");
      const slack = !(fixture === "cluster-mirror-ride" && width === 1200);
      if (chips !== undefined) {
        if (slack) {
          const centre = (chips.left + chips.right) / 2;
          expect(
            Math.abs(centre - barCentre),
            `chips centre ${fixture} @ ${width}`
          ).toBeLessThanOrEqual(1);
        } else {
          // The constrained 1200 px case with two chips: the middle track
          // fills the space between the side clusters and the chips wrap to
          // two rows; the bar keeps its height.
          expect(
            Math.abs(chips.left - measured.actionsRight - 16),
            "chips left beside the actions cluster"
          ).toBeLessThanOrEqual(1);
          expect(
            Math.abs(stepper!.left - chips.right - 16),
            "chips right beside the stepper"
          ).toBeLessThanOrEqual(1);
          expect(chips.bottom - chips.top, "chips wrap to two rows").toBeGreaterThan(40);
          expect(measured.barHeight, "bar height unchanged").toBeLessThanOrEqual(81.5);
        }
      }
      if (chips !== undefined && stepper !== undefined) {
        expect(
          Math.abs(stepper.left - chips.right - 16),
          `chips -> stepper gap ${fixture} @ ${width}`
        ).toBeLessThanOrEqual(0.5);
      }
      if (stepper !== undefined) {
        expect(
          (mode as BarBox).left - stepper.right,
          `stepper -> mode gap ${fixture} @ ${width}`
        ).toBeGreaterThanOrEqual(15.5);
      }
    });
  }
}

for (const width of [1200, 1440] as const) {
  test(`a dense 14-block plan keeps every overview label inside its segment at ${width} px`, async ({
    page
  }) => {
    await openRide(page, width, "dense");
    const strip = page.locator("sb-overview-strip");
    await expect(strip).toBeVisible();
    await expect(strip.locator(".sb-overview-strip__item")).toHaveCount(14);
    await expect(strip.locator(".sb-overview-strip__cursor")).toBeVisible();

    const report = await strip.evaluate((element) => {
      const items = Array.from(element.querySelectorAll<HTMLElement>(".sb-overview-strip__item"));
      const labels = Array.from(element.querySelectorAll<HTMLElement>(".sb-overview-strip__label"));
      const texts = labels.map((label) => (label.textContent ?? "").trim());
      const spans = labels.map((label, index) => {
        if (texts[index] === "") return null;
        const range = document.createRange();
        range.selectNodeContents(label);
        const rect = range.getBoundingClientRect();
        const itemRect = (items[index] as HTMLElement).getBoundingClientRect();
        return { left: rect.left, right: rect.right, itemLeft: itemRect.left, itemRight: itemRect.right };
      });
      const outside: string[] = [];
      spans.forEach((span, index) => {
        if (span === null) return;
        if (span.left < span.itemLeft - 0.5 || span.right > span.itemRight + 0.5) {
          outside.push(`${index}:${texts[index] ?? ""}`);
        }
      });
      const overlaps: string[] = [];
      for (let a = 0; a < spans.length; a += 1) {
        for (let b = a + 1; b < spans.length; b += 1) {
          const left = spans[a];
          const right = spans[b];
          if (!left || !right) continue;
          if (left.right > right.left + 0.5) overlaps.push(`${texts[a] ?? ""}~${texts[b] ?? ""}`);
        }
      }
      const clipped = labels.filter((label) => label.scrollWidth > label.clientWidth + 1).length;
      const zones = items.map((item) => item.getAttribute("data-zone") ?? "");
      return { texts, outside, overlaps, clipped, zones };
    });

    expect(report.outside).toEqual([]);
    expect(report.overlaps).toEqual([]);
    expect(report.clipped).toBe(0);
    // Where the block label does not fit, the block is numbered; the 15 s
    // cool-down fits neither and stays blank.
    expect(report.texts.some((text) => /^Block \d+$/.test(text))).toBe(true);
    expect(report.texts[report.texts.length - 1]).toBe("");
    // Order and zone colours are untouched by the label fitting.
    expect(report.zones).toEqual([
      "z2",
      "z3",
      "z2",
      "z3",
      "z2",
      "z3",
      "z2",
      "z4",
      "z2",
      "z4",
      "z2",
      "z3",
      "z3",
      "z1"
    ]);
  });
}

test("the last block disables Next (still visible) and leaves the ride alive", async ({ page }) => {
  await openRide(page, 1440, "dense");
  // The dense fixture stands on block 13 of 14: the last block.
  await expect(page.locator(".sb-screen-workout__wide-current .sb-current-block__name")).toHaveText(
    "Cool-down"
  );
  const next = page.locator(".sb-screen-workout .sb-bottom-bar-two-action__slot-secondary");
  await expect(next).toBeVisible();
  await expect(next).toHaveText("Next");
  await expect(next).toBeDisabled();
  // Pause stays enabled; the ride screen is not in an error state.
  await expect(
    page.locator(".sb-screen-workout .sb-bottom-bar-two-action__slot-primary")
  ).toBeEnabled();
  await expect(page.locator("sb-screen-workout")).toBeVisible();
  await expect(page.locator("sb-app-shell .sb-app-shell__error")).toBeHidden();
});

test("the playhead carries the power and heart-rate markers and Next moves the line and both markers together (ISSUE-275, ISSUE-274)", async ({
  page
}) => {
  // Stopped clock: the shell's 100 ms poll is stepped by hand, so the Next
  // answer is not overwritten by the static fixture snapshot.
  await page.clock.install();
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=workout&fixture=default");
  const graph = page.locator("sb-ride-graph");
  await expect(graph).toBeVisible();
  await page.clock.runFor(200);
  // Freeze time: the static fixture snapshot answers every poll, so a poll
  // tick after the Next click would restore the old block position. A paused
  // clock fires no timers, while the promise/microtask render path still runs.
  await page.clock.pauseAt(new Date(Date.now() + 2_000));
  await expect(graph).toHaveAttribute("data-playhead", "75");

  const markers = graph.locator(".u-over .sb-ride-graph__marker");
  await expect(markers).toHaveCount(2);
  const power = graph.locator('.sb-ride-graph__marker[data-marker="power"]');
  const heart = graph.locator('.sb-ride-graph__marker[data-marker="hr"]');
  await expect(power).toBeVisible();
  await expect(heart).toBeVisible();
  await expect(power).toHaveAttribute("data-stale", "false");
  await expect(heart).toHaveAttribute("data-stale", "false");

  interface MarkerGeometry {
    plot: { x: number; y: number; w: number; h: number };
    lineCx: number;
    powerCx: number;
    powerCy: number;
    heartCx: number;
    heartCy: number;
    powerSize: { width: string; height: string; radius: string; pointer: string };
    heartSize: { width: string; height: string; radius: string; pointer: string };
    powerTop: string;
    heartTop: string;
  }
  const measure = async (): Promise<MarkerGeometry> =>
    graph.evaluate((element) => {
      const rect = (node: Element | null): { x: number; y: number; w: number; h: number } => {
        if (node === null) throw new Error("missing graph node");
        const r = node.getBoundingClientRect();
        return { x: r.x, y: r.y, w: r.width, h: r.height };
      };
      const centre = (node: Element | null): { cx: number; cy: number } => {
        const r = rect(node);
        return { cx: r.x + r.w / 2, cy: r.y + r.h / 2 };
      };
      const style = (node: Element | null): { width: string; height: string; radius: string; pointer: string } => {
        if (node === null) throw new Error("missing marker");
        const s = getComputedStyle(node);
        return { width: s.width, height: s.height, radius: s.borderRadius, pointer: s.pointerEvents };
      };
      const powerNode = element.querySelector('.sb-ride-graph__marker[data-marker="power"]');
      const heartNode = element.querySelector('.sb-ride-graph__marker[data-marker="hr"]');
      const powerCentre = centre(powerNode);
      const heartCentre = centre(heartNode);
      return {
        plot: rect(element.querySelector(".u-over")),
        lineCx: centre(element.querySelector(".sb-ride-graph__playhead")).cx,
        powerCx: powerCentre.cx,
        powerCy: powerCentre.cy,
        heartCx: heartCentre.cx,
        heartCy: heartCentre.cy,
        powerSize: style(powerNode),
        heartSize: style(heartNode),
        powerTop: (powerNode as HTMLElement).style.top,
        heartTop: (heartNode as HTMLElement).style.top
      };
    });

  const before = await measure();
  // 8 px circles off the pointer path, centred on the playhead line.
  expect(before.powerSize).toMatchObject({ width: "8px", height: "8px", pointer: "none" });
  expect(before.heartSize).toMatchObject({ width: "8px", height: "8px", pointer: "none" });
  expect(parseFloat(before.powerSize.radius)).toBe(999);
  expect(parseFloat(before.heartSize.radius)).toBe(999);
  expect(Math.abs(before.powerCx - before.lineCx)).toBeLessThanOrEqual(1.5);
  expect(Math.abs(before.heartCx - before.lineCx)).toBeLessThanOrEqual(1.5);
  // Both marker centres sit inside the plot rectangle.
  for (const [cx, cy] of [
    [before.powerCx, before.powerCy],
    [before.heartCx, before.heartCy]
  ] as const) {
    expect(cx).toBeGreaterThanOrEqual(before.plot.x - 0.5);
    expect(cx).toBeLessThanOrEqual(before.plot.x + before.plot.w + 0.5);
    expect(cy).toBeGreaterThanOrEqual(before.plot.y - 0.5);
    expect(cy).toBeLessThanOrEqual(before.plot.y + before.plot.h + 0.5);
  }
  // Fixture values on the resolved axes: 218 W on [0, 400] → 45.5 % from the
  // top; 142 bpm on the fixed 60–200 axis → 41.43 % (ISSUE-466; it used to be
  // the observed maximum, which pinned the dot to the top edge).
  expect(before.powerTop).toBe("45.5%");
  expect(before.heartTop).toBe("41.43%");

  // Next at block 5 of 7: the playhead jumps to the start of block 6 (44:00
  // of 50:00 = 88 %) and both markers ride along on the same line.
  await page.locator(".sb-screen-workout .sb-bottom-bar-two-action__slot-secondary").click();
  await expect(graph).toHaveAttribute("data-playhead", "88");
  const after = await measure();
  expect(after.lineCx).toBeGreaterThan(before.lineCx + 5);
  expect(Math.abs(after.powerCx - after.lineCx)).toBeLessThanOrEqual(1.5);
  expect(Math.abs(after.heartCx - after.lineCx)).toBeLessThanOrEqual(1.5);
  expect(after.powerCy).toBeCloseTo(before.powerCy, 0);
  expect(after.heartCy).toBeCloseTo(before.heartCy, 0);
  expect(after.powerTop).toBe("45.5%");
  expect(after.heartTop).toBe("41.43%");
});

test("the live HR axis, trace and dot follow a climbing series instead of freezing at the first poll (ISSUE-466)", async ({
  page
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?route=workout&fixture=default");
  await expect(page.locator("sb-screen-workout sb-ride-graph")).toBeVisible();

  // A standalone live graph driven by hand — the issue's scenario: the rolling
  // 10-minute window keeps 30 s of the past, and a 1 Hz series whose heart
  // rate climbs away from the value of the first poll.
  await page.evaluate(() => {
    interface DrivenSample {
      tMs: number;
      planTMs: number;
      powerW: number;
      heartRateBpm: number;
    }
    const drive = (uptoSecond: number): DrivenSample[] => {
      const samples: DrivenSample[] = [];
      for (let second = 570; second <= uptoSecond; second += 1) {
        samples.push({
          tMs: second * 1000,
          planTMs: second * 1000,
          powerW: 200,
          heartRateBpm: 118 + (second - 570)
        });
      }
      return samples;
    };
    const graph = document.createElement("sb-ride-graph") as HTMLElement & Record<string, unknown>;
    graph.id = "sb-ride-graph-466";
    graph.style.cssText = "position:fixed;left:0;top:0;width:900px;height:420px;z-index:9999";
    document.body.append(graph);
    const samples = drive(600);
    graph.mode = "10min";
    graph.totalMs = 3_000_000;
    graph.elapsedMs = 600_000;
    graph.plan = [];
    graph.samples = samples;
    graph.powerW = 200;
    graph.heartRateBpm = samples[samples.length - 1]?.heartRateBpm ?? null;
    (window as unknown as { __drive466?: (uptoSecond: number) => void }).__drive466 = (uptoSecond) => {
      const next = drive(uptoSecond);
      graph.samples = next;
      graph.elapsedMs = uptoSecond * 1000;
      graph.heartRateBpm = next[next.length - 1]?.heartRateBpm ?? null;
    };
  });

  interface PixelProbe {
    top: string;
    hrPixelsAtMarker: boolean;
    hrPixelsInTraceColumn: boolean;
    plotHeightPx: number;
  }
  const probe = async (): Promise<PixelProbe> =>
    page.evaluate(
      () =>
        new Promise<PixelProbe>((resolve) => {
          // uPlot commits its canvas draw on the next frame.
          requestAnimationFrame(() =>
            requestAnimationFrame(() => {
              const graph = document.getElementById("sb-ride-graph-466");
              if (graph === null) throw new Error("missing graph element");
              const canvas = graph.querySelector<HTMLCanvasElement>(".uplot canvas");
              const over = graph.querySelector<HTMLElement>(".u-over");
              const marker = graph.querySelector<HTMLElement>(
                '.sb-ride-graph__marker[data-marker="hr"]'
              );
              if (canvas === null || over === null || marker === null) {
                throw new Error("missing plot parts");
              }
              const ctx = canvas.getContext("2d");
              if (ctx === null) throw new Error("no 2d context");
              const canvasBox = canvas.getBoundingClientRect();
              const overBox = over.getBoundingClientRect();
              const markerBox = marker.getBoundingClientRect();
              const scaleX = canvas.width / canvasBox.width;
              const scaleY = canvas.height / canvasBox.height;
              // The HR trace is the one warm colour on the canvas: power is the
              // cool series token, the stale traces are absent, there is no plan.
              const isHrPixel = (pixels: Uint8ClampedArray, index: number): boolean =>
                (pixels[index + 3] ?? 0) > 0 &&
                (pixels[index] ?? 0) - (pixels[index + 2] ?? 0) >= 40 &&
                (pixels[index] ?? 0) - (pixels[index + 1] ?? 0) >= 25;
              const columnHasHr = (clientX: number, top: number, bottom: number): boolean => {
                const x = Math.round((clientX - canvasBox.left) * scaleX);
                const y0 = Math.max(0, Math.round((top - canvasBox.top) * scaleY));
                const y1 = Math.min(canvas.height, Math.round((bottom - canvasBox.top) * scaleY));
                if (x < 0 || x >= canvas.width || y1 <= y0) return false;
                const image = ctx.getImageData(x - 2, y0, 5, y1 - y0);
                for (let index = 0; index + 3 < image.data.length; index += 4) {
                  if (isHrPixel(image.data, index)) return true;
                }
                return false;
              };
              const centreX = markerBox.left + markerBox.width / 2;
              const centreY = markerBox.top + markerBox.height / 2;
              resolve({
                top: marker.style.top,
                // At the playhead column, at the dot's own height: the trace
                // must be painted on the scale the dot is placed on.
                hrPixelsAtMarker: columnHasHr(centreX, centreY - 4, centreY + 4),
                // Two percent into the window the trace is drawn as well.
                hrPixelsInTraceColumn: columnHasHr(
                  overBox.left + overBox.width * 0.02,
                  overBox.top,
                  overBox.top + overBox.height
                ),
                plotHeightPx: overBox.height
              });
            })
          );
        })
    );

  // The fixed axis of style-guide §21: 60–200 bpm.
  const fixedAxisTop = (bpm: number): string =>
    `${Math.round(((1 - (bpm - 60) / 140) * 100) * 100) / 100}%`;

  const first = await probe();
  expect(first.top).toBe(fixedAxisTop(148));
  expect(first.hrPixelsAtMarker, "HR trace at the dot's height (148 bpm)").toBe(true);
  expect(first.hrPixelsInTraceColumn, "HR trace inside the window").toBe(true);

  // The series climbs to 163 bpm — above the whole span of the first poll. On
  // a frozen axis the trace left the canvas and the dot clamped to the edge.
  await page.evaluate(() => {
    (window as unknown as { __drive466: (uptoSecond: number) => void }).__drive466(615);
  });
  const second = await probe();
  expect(second.top).toBe(fixedAxisTop(163));
  expect(second.top).not.toBe("0%");
  expect(second.top).not.toBe("100%");
  expect(second.hrPixelsAtMarker, "HR trace at the dot's height (163 bpm)").toBe(true);
  expect(second.hrPixelsInTraceColumn, "HR trace inside the window after the climb").toBe(true);
});

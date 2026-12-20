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

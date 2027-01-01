// Cluster-Session CS-14 — the browser proof of the session surfaces (CLU-10,
// CLU-12, CLU-19, PLT-03, NFR-27, NFR-50, NFR-55): the ride's role/state slot
// and bottom-bar chips on both members, the acknowledgement rule of a control
// pressed on a non-Main (spinner, then one quiet `Not applied` notice with the
// screen unchanged), the cluster notice in the reserved rail / phone row and
// its queue behind an open core notice, `reconnecting cluster`, the same
// controls on both members (no read-only mirror, no `Take over`), the
// accessibility-tree assertion (no device rating, rank or weight) and the
// NFR-50 box measurement across the five states at 100 % and 200 % text on
// portrait, landscape and the laptop.
//
// Runs over the BUILT ui/dist through the `?route=workout&fixture=…` harness
// of ui/src/fixtures/transport.ts: `default` (Main, one lease), `cluster-empty`
// (no session), `cluster-mirror` (a Mirrored member of a pair), `cluster-
// reconnecting` (the drop rule with a lost trainer), `cluster-record-only`
// (the record-only inventory), `cluster-connected` (a `role_change` cluster
// notice) and `cluster-queued` / `cluster-resolved` (the standing core notice
// of the `standing` fixture with the cluster notice queued behind it, and the
// same ride with the notice resolved).
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import {
  applyTextScale,
  captureBoxes,
  collectAccessibilityTree,
  diffBoxes,
  formatMovements,
  type BoxSelectorMap,
  type BoxSnapshot
} from "./layout";

const PHONE_PORTRAIT = { width: 390, height: 844 } as const;
const PHONE_LANDSCAPE = { width: 844, height: 390 } as const;
const LAPTOP = { width: 1440, height: 900 } as const;

const SCREEN = "sb-app-shell .sb-app-shell__screen > sb-screen-workout";
const PAUSE_SLOT = ".sb-screen-workout .sb-bottom-bar-two-action__slot-primary";
const RAIL_NOTICE = ".sb-screen-workout__rail-notice";
const PHONE_NOTICE_ROW = ".sb-screen-workout__notice-row";

/** Load the ride on a fixture set and wait until its cluster session landed (the 1 Hz read). */
async function openRide(
  page: Page,
  viewport: { width: number; height: number },
  fixture: string,
  role: string
): Promise<void> {
  await page.setViewportSize({ width: viewport.width, height: viewport.height });
  await page.goto(`/?route=workout&fixture=${fixture}`);
  await page.locator(SCREEN).waitFor({ state: "visible" });
  await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-cluster-role", role);
}

/** The controls of the ride screen: every button, stepper and switch with its state. */
async function controlInventory(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const selector =
      "sb-screen-workout button, sb-screen-workout sb-button-primary, sb-screen-workout sb-button-secondary, sb-screen-workout sb-button-danger, sb-screen-workout sb-segmented-control, sb-screen-workout sb-scale-stepper, sb-screen-workout [role='button']";
    return [...document.querySelectorAll(selector)].map((element) => {
      const button = element as HTMLButtonElement;
      const tag = element.tagName.toLowerCase();
      const text = (element.textContent ?? "").trim().replace(/\s+/g, " ");
      return `${tag}|${text}|disabled=${button.disabled === true}|hidden=${(element as HTMLElement).hidden}`;
    });
  });
}

const WIDE_BOXES: BoxSelectorMap = {
  stats: ".sb-screen-workout__wide-stats",
  power: ".sb-screen-workout__wide-power",
  target: ".sb-screen-workout__wide-target",
  chart: ".sb-screen-workout__wide-chart",
  panel: "sb-chart-panel",
  plot: ".sb-ride-graph__plot",
  rail: ".sb-ride-graph__band",
  overview: "sb-overview-strip"
};

const COMPACT_BOXES: BoxSelectorMap = {
  gauge: ".sb-screen-workout__gauge-region",
  progress: "sb-zone-progress-bar",
  stats: ".sb-screen-workout__stats",
  powerRow: '.sb-screen-workout__row[data-metric="power"]',
  band: ".sb-screen-workout__band",
  actions: "sb-screen-workout sb-bottom-bar-two-action"
};

// ---- the role/state slot and the chip strip --------------------------------

test("the wide ride shows the role slot and the chip strip on every member state", async ({ page }) => {
  // Six fixture loads, each waiting for the shell's 1 Hz `cluster_state` read.
  test.setTimeout(60_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));

  await openRide(page, LAPTOP, "default", "main");
  const role = page.locator(".sb-screen-workout__role");
  const chips = page.locator(".sb-screen-workout__chips");
  await expect(role).toHaveText("Main");
  await expect(role).toBeVisible();
  await expect(chips).toBeVisible();
  const trainer = chips.locator('.sb-screen-workout__chip[data-chip="tacx-neo-2t"]');
  await expect(trainer).toContainText("Trainer · Tacx NEO 2T · control");
  // Issue 633: the one three-bar link indicator of the app carries the score.
  const score = trainer.locator(".sb-link-bars");
  await expect(score).toHaveAttribute("data-level", "3");
  await expect(score).toHaveAttribute("aria-label", "link score 3 of 3");
  await expect(score.locator(".sb-link-bar")).toHaveCount(3);
  await expect(score.locator('.sb-link-bar[data-lit="true"]')).toHaveCount(3);
  await expect(trainer.locator(".sb-screen-workout__chip-via")).toHaveCount(0);

  // A Mirrored member of the pair: the lead is named, the trainer is proxied
  // and the second chip carries its score bars and `via <device>` (CLU-16).
  await openRide(page, LAPTOP, "cluster-mirror", "mirrored");
  await expect(role).toHaveText("Mirrored · LP-XPS 15 leads");
  await expect(chips.locator(".sb-screen-workout__chip")).toHaveCount(2);
  const heart = chips.locator('.sb-screen-workout__chip[data-chip="garmin-hrm-dual"]');
  await expect(heart).toContainText("Heart rate · Garmin HRM · read");
  await expect(heart.locator(".sb-screen-workout__chip-via")).toHaveText("· via LP-XPS 15");
  await expect(heart.locator(".sb-link-bars")).toHaveAttribute("data-level", "2");
  await expect(heart.locator(".sb-link-bars")).toHaveAttribute("aria-label", "link score 2 of 3");
  await expect(heart.locator('.sb-link-bar[data-lit="true"]')).toHaveCount(2);

  // Record only (CLU-15): the slot says so and the rail carries the notice.
  await openRide(page, LAPTOP, "cluster-record-only", "main");
  await expect(role).toHaveText("Record only");
  await expect(chips).toBeHidden();
  await expect(page.locator(RAIL_NOTICE)).toBeVisible();
  await expect(page.locator(`${RAIL_NOTICE} .sb-notice__label`)).toHaveText("No trainer · record only");

  // The drop rule (CLU-08): `reconnecting cluster`; a lost peripheral keeps no chip (CLU-18).
  await openRide(page, LAPTOP, "cluster-reconnecting", "mirrored");
  await expect(role).toHaveText("reconnecting cluster");
  await expect(chips).toBeHidden();
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-rail", "empty");

  // No session: no slot, no strip — the standalone ride keeps its bar.
  await openRide(page, LAPTOP, "cluster-empty", "");
  await expect(role).toBeHidden();
  await expect(chips).toBeHidden();

  // No `Take over` anywhere on any state (Q65 = a, Q18 = c).
  expect(await page.getByText(/take over/i).count()).toBe(0);
  expect(errors).toEqual([]);
});

// ---- the acknowledgement rule (PLT-03, CLU-10) -----------------------------

test("a control pressed on the Mirrored member spins, then one quiet `Not applied` notice leaves the screen unchanged", async ({
  page
}) => {
  // The acknowledgement budget is 5 s of wall clock (PLT-03): 3x the ride load.
  test.setTimeout(40_000);

  for (const viewport of [LAPTOP, PHONE_PORTRAIT]) {
    const wide = viewport.width >= 1200;
    const boxes = wide ? WIDE_BOXES : COMPACT_BOXES;
    await openRide(page, viewport, "cluster-mirror", "mirrored");

    const before = await captureBoxes(page, boxes);
    const pause = page.locator(PAUSE_SLOT).first();
    await expect(pause).toBeEnabled();
    await expect(pause).toHaveText("Pause");
    await pause.click();

    // The press is pending at once: the spinner sits on the pressed slot, the
    // ride is not paused and nothing was applied optimistically.
    const pending = page.locator(".sb-screen-workout__pending");
    await expect(pending).toBeVisible();
    await expect(pending).toContainText("Applying…");
    await expect(
      page.locator(`${PAUSE_SLOT} .sb-screen-workout__pending`)
    ).toBeVisible();
    await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-pending", "pause");
    await expect(page.locator(".sb-screen-workout__scrim")).toBeHidden();
    await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-ride", "plan");
    expect(diffBoxes(before, await captureBoxes(page, boxes))).toEqual([]);

    // ~5 s unacknowledged: the ring stops, one quiet notice says the action
    // was not applied and the screen is exactly as it was.
    const notice = wide ? page.locator(RAIL_NOTICE) : page.locator(PHONE_NOTICE_ROW);
    await expect(notice.locator(".sb-notice__label")).toHaveText("Not applied", { timeout: 8_000 });
    await expect(notice.locator(".sb-notice__cause")).toHaveText(
      "no acknowledgement from the Main · the screen stays as it was"
    );
    await expect(pending).toHaveCount(0);
    await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-pending", "");
    await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-cluster-role", "mirrored");
    await expect(page.locator(".sb-screen-workout__scrim")).toBeHidden();
    expect(diffBoxes(before, await captureBoxes(page, boxes))).toEqual([]);
  }
});

// ---- the reserved rail and the notice queue (CLU-12) ----------------------

test("a cluster notice stands in the reserved rail on the phone and the laptop and queues behind an open core notice", async ({
  page
}) => {
  // Six fixture loads, each waiting for the shell's 1 Hz `cluster_state` read.
  test.setTimeout(60_000);
  // The laptop: the cluster notice takes the rail alone, with no action slots.
  await openRide(page, LAPTOP, "cluster-connected", "main");
  const rail = page.locator(RAIL_NOTICE);
  await expect(rail).toBeVisible();
  await expect(rail.locator(".sb-notice__label")).toHaveText(
    "Role changed · a new Main holds the session"
  );
  await expect(page.locator(".sb-screen-workout__rail-pause")).toBeHidden();
  await expect(page.locator(".sb-screen-workout__rail-sim")).toBeHidden();
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-rail", "recoverable");
  await expect(page.locator(".sb-screen-workout__chips")).toBeVisible();

  // The phone: the same notice in the reserved status row.
  await openRide(page, PHONE_PORTRAIT, "cluster-connected", "main");
  await expect(page.locator(`${PHONE_NOTICE_ROW} .sb-notice__label`)).toHaveText(
    "Role changed · a new Main holds the session"
  );

  // The cluster notice queues behind the standing core notice: the ERG notice
  // keeps the rail on the laptop and the status row on the phone.
  await openRide(page, LAPTOP, "cluster-queued", "main");
  await expect(rail.locator(".sb-notice__label")).toHaveText("ERG target not taken");
  await expect(page.locator("sb-screen-workout")).not.toContainText("Role changed");
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-rail", "actionable");
  await expect(page.locator(".sb-screen-workout__rail-pause")).toBeVisible();
  await expect(page.locator(".sb-screen-workout__rail-sim")).toBeVisible();
  await expect(page.locator(".sb-screen-workout__chips")).toBeVisible();

  await openRide(page, PHONE_PORTRAIT, "cluster-queued", "main");
  await expect(page.locator(`${PHONE_NOTICE_ROW} .sb-notice__label`)).toHaveText(
    "ERG target not taken"
  );
  await expect(page.locator("sb-screen-workout")).not.toContainText("Role changed");

  // Resolved: the notice is gone, the rail reads `resolved`, nothing else moves.
  await openRide(page, LAPTOP, "cluster-resolved", "main");
  await expect(rail).toBeHidden();
  await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-rail", "resolved");
  await expect(page.locator(".sb-screen-workout__chips")).toBeVisible();

  await openRide(page, PHONE_PORTRAIT, "cluster-resolved", "main");
  await expect(page.locator(PHONE_NOTICE_ROW)).toHaveCount(0);
});

// ---- the same controls on both members (Q18 = c) ---------------------------

test("both members carry the same controls: no read-only mirror, no Take over", async ({ page }) => {
  // Four fixture loads, each waiting for the shell's 1 Hz `cluster_state` read.
  test.setTimeout(40_000);
  for (const viewport of [PHONE_PORTRAIT, LAPTOP]) {
    await openRide(page, viewport, "default", "main");
    const main = await controlInventory(page);
    await openRide(page, viewport, "cluster-mirror", "mirrored");
    const mirrored = await controlInventory(page);
    expect(mirrored, `${viewport.width} px control inventory`).toEqual(main);

    // The ride's own controls are in the inventory — the same list on the Main.
    for (const text of ["Next", "Pause", "ERG", "SIM", "−", "+"]) {
      expect(main.some((entry) => entry.includes(`|${text}|`)), `${text} on both members`).toBe(true);
    }
    const screen = page.locator("sb-screen-workout");
    await expect(screen).not.toContainText("Take over");
    await expect(screen).not.toContainText("read-only");
    for (const marker of ["data-read-only", "data-mirror", "readonly"]) {
      expect(await screen.getAttribute(marker), `${marker} is not a ride attribute`).toBeNull();
    }
  }
});

// ---- NFR-55: no rating, rank or weight in the accessibility tree -----------

/** Device-level quality words the athlete must never reach (NFR-55, CLU-19). */
const FORBIDDEN_IN_TREE =
  /\b(ratings?|rank|ranked|ranking|rankings|weights?|scoreboards?|leaderboards?|winners?)\b/i;

/** Every screen, the cluster states and the ride's strip (CS-14). */
const TREE_ROUTES: readonly string[] = [
  "/?route=home&fixture=default",
  "/?route=choose&fixture=default",
  "/?route=preRide&fixture=default",
  "/?route=rideStart&fixture=default",
  "/?route=freeRideStart&fixture=default",
  "/?route=summary&fixture=default",
  "/?route=history&fixture=default",
  "/?route=settings&fixture=default",
  "/?route=pair&fixture=default",
  "/?route=devices&fixture=default",
  "/?route=sync&fixture=default",
  "/?route=audit&fixture=synced",
  "/?route=diagnostics&fixture=default",
  "/?route=errorReports&fixture=default",
  "/?route=setup&fixture=default",
  "/?route=cluster&fixture=cluster",
  "/?route=cluster&fixture=cluster-connected",
  "/?route=cluster&fixture=cluster-mirror",
  "/?route=cluster&fixture=cluster-reconnecting",
  "/?route=cluster&fixture=cluster-record-only",
  "/?route=workout&fixture=default",
  "/?route=workout&fixture=cluster-empty",
  "/?route=workout&fixture=cluster-mirror",
  "/?route=workout&fixture=cluster-reconnecting",
  "/?route=workout&fixture=cluster-record-only",
  "/?route=workout&fixture=cluster-connected",
  "/?route=workout&fixture=cluster-queued",
  "/?route=workout&fixture=cluster-resolved",
  // Issue 695: the mirrored workout read (the ride hosted by LP-XPS 15).
  "/?route=workout&fixture=cluster-mirror-ride",
  "/?route=workout&fixture=cluster-mirror-ride-paused"
];

test("the accessibility tree of every screen and the strip carries no rating, rank or weight (NFR-55)", async ({
  page
}) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: LAPTOP.width, height: LAPTOP.height });
  const offenders: string[] = [];

  for (const url of TREE_ROUTES) {
    await page.goto(url);
    await page.locator("sb-app-shell .sb-app-shell__screen > *").first().waitFor({ state: "visible" });
    await expect(page.locator("sb-app-shell .sb-app-shell__error")).toBeHidden();
    const tree = await collectAccessibilityTree(page);
    // The tree really holds the rendered screen (custom elements included).
    expect(tree.nodes, `${url} accessibility nodes`).toBeGreaterThan(40);
    for (const entry of tree.texts) {
      if (FORBIDDEN_IN_TREE.test(entry.text)) offenders.push(`${url} · ${entry.role}: ${entry.text}`);
    }
  }
  expect(offenders, `device rating / rank / weight in the accessibility tree:\n${offenders.join("\n")}`).toEqual(
    []
  );

  // The strip's own label says `link score` — the peripheral link score of
  // CLU-19, never a device rating: it sits in the tree as such.
  await page.goto("/?route=workout&fixture=cluster-mirror");
  await page.locator(SCREEN).waitFor({ state: "visible" });
  await expect(page.locator(".sb-screen-workout__chips")).toBeVisible();
  const strip = await collectAccessibilityTree(page);
  const labels = strip.texts.map((entry) => entry.text);
  expect(labels.some((text) => /^link score [1-3] of 3$/.test(text)), "the chip carries its link score").toBe(
    true
  );
});

// ---- NFR-50: 0 px shift across the five states at 100 % and 200 % text -----

const NFR50_STATES = [
  "cluster-empty", // empty: no session, no strip, no notice
  "default", // strip: session live, chips shown, no notice
  "cluster-queued", // strip with a queued notice: core notice open, cluster notice queued
  "cluster-connected", // notice only: the cluster notice stands
  "cluster-resolved" // resolved: the notice cleared, the strip back
] as const;

const NFR50_VIEWPORTS = [
  { name: "portrait", width: PHONE_PORTRAIT.width, height: PHONE_PORTRAIT.height },
  { name: "landscape", width: PHONE_LANDSCAPE.width, height: PHONE_LANDSCAPE.height },
  { name: "laptop", width: LAPTOP.width, height: LAPTOP.height }
] as const;

/** Assert the cluster surface of one state really is on screen, so the diff cannot pass vacuously. */
async function expectStatePresent(
  page: Page,
  viewport: (typeof NFR50_VIEWPORTS)[number],
  fixture: (typeof NFR50_STATES)[number]
): Promise<void> {
  const wide = viewport.width >= 1200;
  if (fixture === "cluster-empty") {
    await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-cluster-role", "");
    if (wide) await expect(page.locator(".sb-screen-workout__role")).toBeHidden();
    return;
  }
  if (fixture === "cluster-queued") {
    if (wide) {
      await expect(page.locator(RAIL_NOTICE)).toBeVisible();
      await expect(page.locator(`${RAIL_NOTICE} .sb-notice__label`)).toHaveText("ERG target not taken");
    } else {
      await expect(page.locator(`${PHONE_NOTICE_ROW} .sb-notice__label`)).toHaveText(
        "ERG target not taken"
      );
    }
    return;
  }
  if (fixture === "cluster-connected") {
    if (wide) {
      await expect(page.locator(`${RAIL_NOTICE} .sb-notice__label`)).toHaveText(
        "Role changed · a new Main holds the session"
      );
    } else {
      await expect(page.locator(`${PHONE_NOTICE_ROW} .sb-notice__label`)).toHaveText(
        "Role changed · a new Main holds the session"
      );
    }
    return;
  }
  if (fixture === "cluster-resolved") {
    if (wide) await expect(page.locator("sb-ride-graph")).toHaveAttribute("data-rail", "resolved");
    else await expect(page.locator(PHONE_NOTICE_ROW)).toHaveCount(0);
    return;
  }
  if (wide) {
    await expect(page.locator(".sb-screen-workout__chips")).toBeVisible();
  }
}

test("the cluster strip and notice surfaces move no value row or chart plot area across the five states at 100 % and 200 % text (NFR-50)", async ({
  page
}) => {
  test.setTimeout(240_000);
  const measured: string[] = [];

  for (const viewport of NFR50_VIEWPORTS) {
    for (const scale of [1, 2]) {
      const wide = viewport.width >= 1200;
      const boxes = wide ? WIDE_BOXES : COMPACT_BOXES;
      let base: BoxSnapshot | null = null;

      for (const fixture of NFR50_STATES) {
        await page.setViewportSize({ width: viewport.width, height: viewport.height });
        await page.goto(`/?route=workout&fixture=${fixture}`);
        await page.locator(SCREEN).waitFor({ state: "visible" });
        // Wait for the shell's 1 Hz `cluster_state` read to paint the session.
        const role = fixture === "cluster-empty" ? "" : "main";
        await expect(page.locator("sb-screen-workout")).toHaveAttribute("data-cluster-role", role);
        if (scale !== 1) await applyTextScale(page, scale);
        await expectStatePresent(page, viewport, fixture);
        const snapshot = await captureBoxes(page, boxes);
        if (base === null) {
          base = snapshot;
          measured.push(`${viewport.name} ×${scale} base: ${JSON.stringify(snapshot)}`);
        } else {
          const movements = diffBoxes(base, snapshot);
          expect(
            movements,
            formatMovements(`${viewport.name} x${scale} text: base -> ${fixture}`, movements)
          ).toEqual([]);
        }
      }
    }
  }
  // The measured boxes travel into the run log (recorded in ui/README.md).
  console.log(`NFR-50 boxes:\n${measured.join("\n")}`);
});

// ---- issue 696: the pre-ride check's one-line cluster state ----------------

test("the pre-ride check carries the one-line cluster state on phone and laptop (issue 696)", async ({
  page
}) => {
  test.setTimeout(40_000);
  for (const viewport of [PHONE_PORTRAIT, LAPTOP]) {
    await page.setViewportSize(viewport);
    await page.goto("/?route=preRide&fixture=default");
    const line = page.locator(".sb-screen-pre-ride-check__cluster");
    await expect(line).toBeVisible();
    // issue 736: the section label is the new CLUSTER overline; the line text
    // starts with it.
    await expect(line).toContainText("Cluster");
    await expect(line).toContainText("Synced · Main · Quorum 1 of 2 · pair");
    // issue 716: the accessible text carries the same joins (the separator
    // spans must stay in the accessibility tree).
    const snapshot = await line.ariaSnapshot();
    expect(snapshot).toContain("heading \"Cluster\"");
    expect(snapshot).toContain("Synced · Main · Quorum 1 of 2 · pair");

    await page.goto("/?route=preRide&fixture=cluster-empty");
    await expect(line).toBeVisible();
    await expect(line.locator(".sb-screen-pre-ride-check__cluster-dot")).toBeVisible();
    await expect(line.locator(".sb-screen-pre-ride-check__cluster-word")).toHaveText(
      "No session yet"
    );
    await expect(line.locator(".sb-screen-pre-ride-check__cluster-caption")).toHaveText(
      "It forms by itself when a paired device is on the local network."
    );
    await expect(line.locator(".sb-screen-pre-ride-check__cluster-role")).toBeHidden();
    await expect(line.locator(".sb-screen-pre-ride-check__cluster-chip")).toBeHidden();
  }
});

// <sb-screen-workout> wide L03 Ride tests (UI-20; LIVE-02, LIVE-03, issue 348).

import { afterEach, describe, expect, it, vi } from "vitest";
import clusterMirrorRideFixture from "../../../tests/fixtures/cluster-state-mirror-ride.json";
import type { ClusterRideDto, ClusterSessionDto } from "../../ipc";
import { mirrorSessionDto } from "./mirror";
import { BottomBarTwoAction } from "../../components/BottomBarTwoAction";
import { OverviewStrip } from "../../components/OverviewStrip";
import { ScaleStepper } from "../../components/ScaleStepper";
import { SegmentedControl } from "../../components/SegmentedControl";
import { Stepper } from "../../components/Stepper";
import { t } from "../../copy/strings";
import { createFixtureTransport } from "../../fixtures/transport";
import { setTransport, type NoticeDto } from "../../ipc";
import { setPlotDriver } from "../../ride/uplot";
import {
  ScreenWorkout,
  WORKOUT_ACTIONS
} from "../Workout";
import { wideBlockSub } from "./readouts";
import * as Workout from "../Workout";
import {
  flush,
  fixtureDto,
  withLive,
  freeRideDto,
  freeRideErgDto,
  freeRideSimReferenceDto,
  pausedDto,
  notice,
  click,
  listen,
  listenOwn,
  leaveShellOf,
  renderDto,
  renderWideScreen,
  wideGraph
} from "../../../tests/workout-test-support";

describe("04 Workout screen — wide L03 Ride (UI-20)", () => {
  it("renders the full-screen topbar, the stats column and the chart panel from the same DTO", async () => {
    const screen = await renderWideScreen(fixtureDto());

    expect(screen.getAttribute("data-layout")).toBe("wide");
    // The phone composition is replaced, not duplicated.
    expect(screen.querySelector("sb-ride-header")).toBeNull();
    expect(screen.querySelector("sb-gauge")).toBeNull();
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-zone-progress-bar")).toBeNull();

    // Topbar: name and exit glyph. The contract's nested scale stepper is
    // hidden — the scale control moved into the footer (operator report
    // 2026-12-20).
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe("Sweet Spot 3 × 10");
    expect(screen.querySelector<HTMLElement>(".sb-ride-topbar__scale")?.hidden).toBe(true);
    expect(screen.querySelector("sb-ride-topbar .sb-ride-topbar__exit")).not.toBeNull();

    // The footer (issue 789): Next | Pause, the centred chips, then the right
    // cluster with the ScaleStepper and the ERG|SIM switch at the bar's end.
    const footer = screen.querySelector(".sb-screen-workout__wide-bar");
    expect([...(footer?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-bottom-bar-two-action",
      "div",
      "div"
    ]);
    expect(footer?.children[1]?.classList.contains("sb-screen-workout__chips")).toBe(true);
    const barEnd = footer?.querySelector(".sb-screen-workout__wide-bar-end");
    expect(barEnd?.classList.contains("sb-screen-workout__wide-bar-end")).toBe(true);
    expect([...(barEnd?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-scale-stepper",
      "sb-segmented-control"
    ]);
    expect(footer?.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");
    expect(footer?.querySelector(".sb-scale-stepper__unit")?.textContent).toBe("%");

    // Stats column: the four contract cells from the fixture (218 W / 203 W).
    const power = screen.querySelector(".sb-screen-workout__wide-power");
    expect(power?.querySelector(".sb-stat-power__label")?.textContent).toBe("POWER · NOW");
    expect(power?.querySelector(".sb-stat-power__value")?.textContent).toBe("218");
    expect(power?.querySelector(".sb-stat-power__unit")?.textContent).toBe("W");
    expect(power?.querySelector(".sb-stat-power__delta")?.textContent).toBe(
      "+15 W · effective FTP 225 W"
    );

    const target = screen.querySelector(".sb-screen-workout__wide-target");
    expect(target?.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · Z3 · ENFORCED IN ERG"
    );
    expect(target?.querySelector(".sb-stat-target__value")?.textContent).toBe("203 W");
    expect(target?.querySelector(".sb-stat-target__zone-label")?.textContent).toBe("Z3");

    const trio = screen.querySelector(".sb-screen-workout__wide-trio");
    expect(trio?.querySelector('[data-cell="0"] .sb-stat-trio__label')?.textContent).toBe(
      "HEART RATE"
    );
    expect(trio?.querySelector('[data-cell="0"] .sb-stat-trio__value')?.textContent).toBe("142");
    expect(trio?.querySelector('[data-cell="0"] .sb-stat-trio__sub')?.textContent).toBe("bpm");
    expect(trio?.querySelector('[data-cell="1"] .sb-stat-trio__value')?.textContent).toBe("87");
    expect(trio?.querySelector('[data-cell="1"] .sb-stat-trio__sub')?.textContent).toBe("rpm");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__label')?.textContent).toBe(
      "INTERVAL LEFT"
    );
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe("06:30");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__sub')?.textContent).toBe("of 10:00");

    const current = screen.querySelector(".sb-screen-workout__wide-current");
    expect(current?.querySelector(".sb-current-block__name")?.textContent).toBe("10 min at 90 %");
    expect(current?.querySelector(".sb-current-block__sub")?.textContent).toBe("203 W · 90 % FTP");
    expect(current?.querySelector(".sb-current-block__duration")?.textContent).toBe("10:00");
    expect(current?.getAttribute("data-zone")).toBe("z3");

    // Chart panel (Wide) wraps the live graph; the overview strip sits under it.
    const panel = screen.querySelector("sb-chart-panel");
    expect(panel?.getAttribute("data-bp")).toBe("wide");
    // The `LIVE RIDE GRAPH` overline and the duration line in the top right
    // are gone (operator report 2026-12-20): both slots are hidden and empty.
    const panelLabel = panel?.querySelector<HTMLElement>(".sb-chart-panel__label");
    expect(panelLabel?.hidden).toBe(true);
    expect(panelLabel?.textContent).toBe("");
    const panelMeta = panel?.querySelector<HTMLElement>(".sb-chart-panel__meta");
    expect(panelMeta?.hidden).toBe(true);
    expect(panelMeta?.textContent).toBe("");
    // The `Power (W)` caption above the plot is gone (operator report 2026-12-19);
    // the vertical axis titles stay on the plot itself.
    const axisUnit = panel?.querySelector<HTMLElement>(".sb-chart-panel__axis-unit");
    expect(axisUnit?.hidden).toBe(true);
    expect(axisUnit?.textContent).toBe("");
    expect(panel?.querySelector("sb-ride-graph")).not.toBeNull();
    const overview = screen.querySelector(".sb-screen-workout__wide-overview");
    expect(overview?.querySelectorAll(".sb-overview-strip__item")).toHaveLength(7);
    expect(overview?.querySelector(".sb-overview-strip__cursor")).not.toBeNull();
    // The overview strip carries no minute scale — only the block labels.
    expect(overview?.textContent ?? "").not.toMatch(/\d+:\d{2}/);

    // The bottom bar carries the one mode switch and the Next | Pause bar.
    expect(screen.querySelectorAll("sb-segmented-control")).toHaveLength(1);
    expect(screen.querySelector(".sb-screen-workout__wide-bar sb-segmented-control")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-workout__wide-bar sb-bottom-bar-two-action")).not.toBeNull();
  });

  it("keeps the reserved notice rail at 0, 1 and 2 notices without touching the stats column", async () => {
    const states: Array<{
      notices: NoticeDto[];
      rail: string;
      count: string;
      pause: boolean;
    }> = [
      { notices: [], rail: "empty", count: "", pause: false },
      {
        notices: [notice({ standing: true })],
        rail: "actionable",
        count: "",
        pause: true
      },
      {
        notices: [notice({ id: "n-1", standing: true }), notice({ id: "n-2", title: "HR strap lost" })],
        rail: "queued",
        count: "2 open",
        pause: true
      },
      {
        notices: [
          notice({ standing: true, actionability: "recoverable", actions: null, title: "Retrying" })
        ],
        rail: "recoverable",
        count: "",
        pause: false
      },
      {
        notices: [notice({ state: "resolved", standing: false })],
        rail: "resolved",
        count: "",
        pause: false
      }
    ];

    for (const entry of states) {
      const dto = withLive({ notices: entry.notices });
      const screen = await renderWideScreen(dto);

      const stats = screen.querySelector(".sb-screen-workout__wide-stats");
      const graph = wideGraph(screen);
      // Class-level stability: the stats column keeps its four cells and the
      // reserved rail band exists in every state (NFR-27, §9.6 rule 1).
      expect(stats?.children).toHaveLength(4);
      expect(graph.getAttribute("data-rail")).toBe(entry.rail);
      expect(screen.querySelectorAll(".sb-ride-graph__band")).toHaveLength(1);

      const row = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-notice");
      expect(row?.hidden).toBe(entry.rail === "empty" || entry.rail === "resolved");
      const count = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-count");
      expect(count?.hidden).toBe(entry.count === "");
      expect(count?.textContent).toBe(entry.count);

      const pause = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-pause");
      const sim = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-sim");
      expect(pause?.hidden).toBe(!entry.pause);
      expect(sim?.hidden).toBe(!entry.pause);
      if (entry.pause) {
        // NTC-04: the two fixed slots Pause then Sim, in that order, inside the band.
        const slots = [...(screen.querySelector(".sb-screen-workout__rail")?.children ?? [])].filter(
          (child) => !(child as HTMLElement).hidden
        );
        expect(slots.map((slot) => slot.tagName.toLowerCase())).toEqual([
          "sb-notice",
          ...(entry.count === "" ? [] : ["span"]),
          "sb-button-primary",
          "sb-button-secondary"
        ]);
      }

      // No dialog on the laptop (NTC-02): the notice dialog is never attached.
      expect(screen.querySelector("sb-notice-dialog")).toBeNull();
      document.body.replaceChildren();
    }
  });

  it("shows the first standing notice row's title and body in the rail", async () => {
    const dto = withLive({
      notices: [notice({ standing: true, title: "ERG target not taken", body: "Power did not follow." })]
    });
    const screen = await renderWideScreen(dto);
    const row = screen.querySelector(".sb-screen-workout__rail-notice");
    expect(row?.querySelector(".sb-notice__label")?.textContent).toBe("ERG target not taken");
    expect(row?.querySelector(".sb-notice__cause")?.textContent).toBe("Power did not follow.");
  });

  it("draws only the slots the notice carries: Pause alone in SIM, Pause then Sim in ERG (NTC-04, NFR-30)", async () => {
    // The SIM notice: the DTO carries `actions: ["pause"]` (the core's rule,
    // no Sim while already in SIM) — the rail offers Pause alone.
    const simNotice = notice({
      id: "erg-link_lost-1",
      title: "Trainer connection lost",
      body: "The trainer connection dropped. Target 203 W · measured no reading · attempt 1. Choose Pause.",
      actions: ["pause"],
      standing: true
    });
    const simDto = withLive({ notices: [simNotice] });
    simDto.controlMode = "sim";
    simDto.enforcing = false;
    const sim = await renderWideScreen(simDto);
    expect(wideGraph(sim).getAttribute("data-rail")).toBe("actionable");
    expect(sim.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(false);
    expect(sim.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(true);

    // A Pause tap still acts on the notice by id.
    const own = listenOwn(sim);
    click(sim.querySelector(".sb-screen-workout__rail-pause"));
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.pause, noticeId: "erg-link_lost-1" }]);
    document.body.replaceChildren();

    // The same notice with both slots (ERG) draws Pause then Sim.
    const erg = await renderWideScreen(withLive({ notices: [notice({ standing: true })] }));
    expect(erg.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(false);
    expect(erg.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(false);
    document.body.replaceChildren();
  });

  it("shows a standing-only sensor notice in the rail without slots and keeps an actionable one in front", async () => {
    // #325: the standing-only HR notice alone takes the rail as recoverable,
    // with no Pause/Sim slots; beside an actionable ERG fault the fault keeps
    // the rail's row and its slots, the count says 2 open.
    const hrStale = notice({
      id: "source-ble:11:22:33:44:55:66-1",
      title: "Heart rate sensor not sending",
      body: "No heart-rate data from Garmin HRM-Dual. The system is still retrying.",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_250_000,
      standing: true,
      state: "raised"
    });

    const alone = await renderWideScreen(withLive({ notices: [hrStale] }));
    const aloneRow = alone.querySelector(".sb-screen-workout__rail-notice");
    expect(aloneRow?.querySelector(".sb-notice__label")?.textContent).toBe(
      "Heart rate sensor not sending"
    );
    expect(aloneRow?.querySelector(".sb-notice__cause")?.textContent).toBe(
      "No heart-rate data from Garmin HRM-Dual. The system is still retrying."
    );
    expect(wideGraph(alone).getAttribute("data-rail")).toBe("recoverable");
    expect(alone.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(true);
    expect(alone.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(true);
    expect(alone.querySelector(".sb-screen-workout__rail-count")?.textContent).toBe("");
    expect(alone.querySelector("sb-notice-dialog")).toBeNull();
    document.body.replaceChildren();

    const erg = notice({
      id: "erg-deviation-2",
      title: "Trainer is not following the target",
      body: "The trainer accepted the target but measured power is outside the band.",
      standing: true,
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const both = await renderWideScreen(withLive({ notices: [hrStale, erg] }));
    const row = both.querySelector(".sb-screen-workout__rail-notice");
    expect(row?.querySelector(".sb-notice__label")?.textContent).toBe(
      "Trainer is not following the target"
    );
    expect(wideGraph(both).getAttribute("data-rail")).toBe("queued");
    expect(both.querySelector(".sb-screen-workout__rail-count")?.textContent).toBe("2 open");
    expect(both.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(false);
    expect(both.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(false);

    // A slot tap acts on the actionable notice (its id), not on the standing
    // source notice beside it.
    const own = listenOwn(both);
    click(both.querySelector(".sb-screen-workout__rail-sim"));
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.sim, noticeId: "erg-deviation-2" }]);
  });

  it("shows a refused mode switch in the reserved rail like a standing notice, with no dialog", async () => {
    const screen = await renderWideScreen({ ...fixtureDto(), controlMode: "sim", enforcing: false });
    const mode = screen.querySelector("sb-segmented-control") as SegmentedControl;

    click(mode.querySelector('[data-option="erg"]'));
    await flush();
    expect(mode.mode).toBe("erg");
    screen.rejectMode({ message: "unsupported: no device connected", retryable: false });
    await flush();

    // The optimistic switch fell back to SIM; the rail names the cause with no
    // action slots and no dialog (NTC-02: no dialog on the laptop).
    expect(mode.mode).toBe("sim");
    const row = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-notice");
    expect(row?.hidden).toBe(false);
    expect(row?.getAttribute("data-tone")).toBe("warning");
    expect(row?.querySelector(".sb-notice__label")?.textContent).toBe(
      t("screens.workout.modeError.label")
    );
    expect(row?.querySelector(".sb-notice__cause")?.textContent).toBe("Trainer not connected");
    expect(wideGraph(screen).getAttribute("data-rail")).toBe("recoverable");
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(true);
    expect(screen.querySelector("sb-notice-dialog")).toBeNull();

    // A tap on the rail row dismisses the local hint; the band stays empty.
    click(row?.querySelector("button") ?? null);
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__rail-notice")?.hidden).toBe(true);
    expect(wideGraph(screen).getAttribute("data-rail")).toBe("empty");
  });

  it("switches the chart between the 10-minute window and the whole workout", async () => {
    const screen = await renderWideScreen(fixtureDto());
    const own = listenOwn(screen);
    const graph = wideGraph(screen);
    expect(graph.mode).toBe("whole");
    const playhead = () => wideGraph(screen).getAttribute("data-playhead");
    expect(playhead()).toBe("75");

    // The switch reads `10 min` | `Full workout` — the whole-workout option
    // names the view, never the duration (operator report 2026-12-20).
    const labels = () =>
      [...wideGraph(screen).querySelectorAll(".sb-ride-graph__window-button")].map(
        (button) => button.textContent
      );
    expect(labels()).toEqual(["10 min", "Full workout"]);
    expect(wideGraph(screen).querySelector('[data-mode="whole"]')?.getAttribute("aria-pressed")).toBe(
      "true"
    );

    click(graph.querySelector('[data-mode="10min"]'));
    await flush();

    expect(screen.graphWindow).toBe("10min");
    expect(wideGraph(screen).mode).toBe("10min");
    // The window starts 30 s behind now (37:00 on the 37:30 / 50:00 ride): the
    // playhead sits 5 % from the left edge and the next 9:30 run to the right.
    expect(playhead()).toBe("5");
    expect(wideGraph(screen).querySelector('[data-mode="10min"]')?.getAttribute("aria-pressed")).toBe(
      "true"
    );
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.window, mode: "10min" }]);

    click(wideGraph(screen).querySelector('[data-mode="whole"]'));
    await flush();
    expect(screen.graphWindow).toBe("whole");
    expect(wideGraph(screen).mode).toBe("whole");
    expect(playhead()).toBe("75");
    expect(labels()).toEqual(["10 min", "Full workout"]);
  });

  it("answers every window press (even the active window) and ignores a bogus mode", async () => {
    const screen = await renderWideScreen(fixtureDto());
    const own = listenOwn(screen);
    const graph = wideGraph(screen);

    // The screen keeps no guard that drops a press matching its current mode:
    // the click is answered every time (operator report 2026-12-20).
    click(graph.querySelector('[data-mode="whole"]'));
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.window, mode: "whole" }]);

    graph.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: WORKOUT_ACTIONS.window, mode: "bogus" },
        bubbles: true
      })
    );
    await flush();
    expect(own).toHaveLength(1);
    expect(screen.graphWindow).toBe("whole");
  });

  it("puts the graph playhead and the overview cursor on the one workout clock, so a skip moves both together", async () => {
    const screen = await renderWideScreen(fixtureDto());
    const graph = wideGraph(screen);
    const overview = screen.querySelector("sb-overview-strip") as OverviewStrip;
    expect(graph.elapsedMs).toBe(2_250_000);
    expect(graph.getAttribute("data-playhead")).toBe("75");
    expect(overview.progressPermille).toBe(750);

    // Next block: the ride clock and the core's progress figure are left at the
    // old values on purpose — the screen's one clock must still move the
    // playhead and the overview cursor to the new plan position (88 %).
    const skipped = structuredClone(fixtureDto());
    skipped.blockIndex = 6;
    skipped.elapsedMs = 2_250_000;
    if (skipped.live !== null) {
      skipped.live.blockRemainingMs = 360_000;
      skipped.live.progressPermille = 750;
    }
    screen.dto = skipped;
    await flush();

    const after = wideGraph(screen);
    expect(after.elapsedMs).toBe(2_640_000);
    expect(after.getAttribute("data-playhead")).toBe("88");
    expect((screen.querySelector("sb-overview-strip") as OverviewStrip).progressPermille).toBe(880);
    // Both markers read the same percentage of the plan: playhead = permille / 10.
    expect(Number(after.getAttribute("data-playhead"))).toBeCloseTo(880 / 10, 5);
  });

  it("extends the Full workout graph past the plan end with the core's uncapped plan clock (ISSUE-332)", async () => {
    const overtime = structuredClone(fixtureDto());
    overtime.elapsedMs = 3_100_000;
    overtime.blockIndex = 6;
    if (overtime.live !== null) {
      overtime.live.planElapsedMs = 3_100_000;
      overtime.live.blockRemainingMs = 0;
      overtime.live.workoutRemainingMs = 0;
      overtime.live.progressPermille = 1_000;
      overtime.live.graph = {
        samples: [
          { tMs: 2_985_000, planTMs: 2_985_000, powerW: 115, heartRateBpm: 148 },
          { tMs: 3_000_000, planTMs: 3_000_000, powerW: 120, heartRateBpm: 149 },
          { tMs: 3_040_000, planTMs: 3_040_000, powerW: 150, heartRateBpm: 152 },
          { tMs: 3_100_000, planTMs: 3_100_000, powerW: 155, heartRateBpm: 154 }
        ]
      };
    }
    // Record what the graph hands uPlot, so the grown x range is measured, not
    // assumed.
    const plots: Array<{ range: () => [number, number] }> = [];
    setPlotDriver({
      create(_target, options) {
        plots.push({ range: options.scales?.x?.range as () => [number, number] });
        return { setData: vi.fn(), setSize: vi.fn(), destroy: vi.fn() };
      }
    });
    try {
      const screen = await renderWideScreen(overtime);
      const graph = wideGraph(screen);
      expect(graph.elapsedMs).toBe(3_100_000);
      expect(graph.totalMs).toBe(3_000_000);
      expect(graph.mode).toBe("whole");
      // The samples beyond the plan end reach the graph, the drawn x range
      // grows with the ridden time and the overview holds at 100 %.
      expect(graph.samples.at(-1)?.planTMs).toBe(3_100_000);
      expect(plots.at(-1)?.range()).toEqual([0, 3100]);
      expect((screen.querySelector("sb-overview-strip") as OverviewStrip).progressPermille).toBe(
        1_000
      );
      expect(graph.getAttribute("data-playhead")).toBe("100");

      // The 10-minute window slides with the same clock instead of freezing at
      // the plan end: now sits 30 s inside the left edge (51:10 … 61:40).
      click(graph.querySelector('[data-mode="10min"]'));
      await flush();
      expect(plots.at(-1)?.range()).toEqual([3070, 3670]);
    } finally {
      setPlotDriver(null);
    }
  });

  it("hands the DTO's bounded graph series to the wide graph — no 1 Hz buffer (LIVE-02, LIVE-10)", async () => {
    const dto = withLive({ cadenceRpm: 987 });
    const screen = await renderWideScreen(dto);
    const series = dto.live?.graph.samples ?? [];
    expect(series.length).toBeGreaterThan(1);
    expect(wideGraph(screen).samples).toEqual(series);

    // The trace is the DTO's, not an accumulation of polls: the next poll's
    // series replaces the trace (a missed poll leaves the hole the core sent
    // and a reload renders the same trace because the screen keeps no buffer).
    const next = structuredClone(dto);
    if (next.live !== null) {
      next.live.graph = {
        samples: [
          { tMs: 2_240_000, planTMs: 2_240_000, powerW: 210, heartRateBpm: 140 },
          { tMs: 2_250_000, planTMs: 2_250_000, powerW: 220, heartRateBpm: 142 },
          { tMs: 2_251_000, planTMs: 2_251_000, powerW: 225, heartRateBpm: 143 }
        ]
      };
    }
    screen.dto = next;
    await flush();
    expect(wideGraph(screen).samples).toEqual(next.live?.graph.samples);
    expect(wideGraph(screen).samples).toHaveLength(3);

    const reloaded = await renderWideScreen(next);
    expect(wideGraph(reloaded).samples).toEqual(next.live?.graph.samples);

    // No cadence value ever enters the trace (LIVE-10).
    expect(JSON.stringify(wideGraph(screen).samples)).not.toContain("987");
    expect(JSON.stringify(wideGraph(screen).samples)).not.toContain("cadence");
    for (const sample of wideGraph(screen).samples) {
      expect(Object.keys(sample).sort()).toEqual(["heartRateBpm", "planTMs", "powerW", "tMs"]);
    }
  });

  it("reads the current block's watts and the plan's targets from the DTO's overview (no FTP projection)", async () => {
    const dto = fixtureDto();
    // overview[5].targetW differs from heightPermille x FTP (203) on purpose.
    if (dto.live !== null) {
      dto.live.overview[5] = { ...dto.live.overview[5]!, targetW: 215 };
    }
    const screen = await renderWideScreen(dto);
    expect(screen.querySelector(".sb-current-block__sub")?.textContent).toBe("215 W · 90 % FTP");
    const plan = wideGraph(screen).plan;
    expect(plan.map((segment) => segment.targetW)).toEqual([149, 203, 135, 203, 135, 215, 113]);
    // The plan's target line plots the DTO's figure, not a rounded projection.
    expect(plan[5]).toMatchObject({
      tStartMs: 2_040_000,
      tEndMs: 2_640_000,
      targetW: 215,
      zone: "z3"
    });

    // Without an overview block the session's own targetW stands in for watts.
    expect(wideBlockSub({ ...dto, blockIndex: 99 }, dto.live)).toBe("203 W");
    expect(wideBlockSub({ ...dto, targetW: null }, null)).toBe("");
  });

  it("renders the DSN-14 paused card over the frozen wide screen", async () => {
    const screen = await renderWideScreen(pausedDto());
    expect(screen.querySelector(".sb-screen-workout__scrim")?.hasAttribute("hidden")).toBe(false);
    expect(screen.querySelector(".sb-dialog-form__title")?.textContent).toBe("Paused");
    expect(screen.querySelector(".sb-lead-in-countdown__figure")?.textContent).toBe("37:30");
    expect(screen.querySelector(".sb-screen-workout__dialog sb-button-secondary")?.textContent).toBe(
      "End workout"
    );
    expect(screen.querySelector(".sb-screen-workout__dialog sb-button-primary")?.textContent).toBe(
      "Continue"
    );
    // The frozen wide screen stays behind the scrim, and its target reads the 20 % hold.
    expect(screen.querySelector("sb-ride-graph")).not.toBeNull();
    expect(screen.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · Z3 · 20 % HOLD"
    );
    expect(screen.querySelector(".sb-stat-target__value")?.textContent).toBe("41 W");
    // The frozen L03 keeps its delta line (measured against the plan target,
    // not the 20 % hold): dropping it would shrink the power cell by 24 px
    // behind the scrim (DSN-14 backdrop, NFR-27 box stability).
    const delta = screen.querySelector<HTMLElement>(
      ".sb-screen-workout__wide-power .sb-stat-power__delta"
    );
    expect(delta?.hidden).toBe(false);
    expect(delta?.textContent).toBe("+15 W · effective FTP 225 W");
  });

  it("renders a free ride as the live graph of the ridden watts, without plan strip or target cell (WKT-26)", async () => {
    const dto = freeRideDto();
    const screen = await renderWideScreen(dto);

    // The normal chart composition: ChartPanel(Wide) + RideGraph, no plan
    // strip, no zones; the playhead runs with the ride time from 0:00 (WKT-26,
    // LIVE-02; operator reports 2026-12-20).
    expect(screen.querySelector("sb-chart-panel sb-ride-graph")).not.toBeNull();
    expect(screen.querySelector("sb-overview-strip")).toBeNull();
    expect(screen.querySelector(".sb-screen-workout__wide-target")).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-ride-topbar__scale")?.hidden).toBe(true);
    // The same topbar and stats column as a workout: `Free ride · Manual
    // resistance`, no target cell (no target yet), power, trio and the
    // CurrentBlock card (Q5/Q6, issue 348).
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe(
      "Free ride · Manual resistance"
    );
    const stats = screen.querySelector(".sb-screen-workout__wide-stats");
    expect([...(stats?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-stat-power",
      "sb-stat-trio",
      "sb-current-block"
    ]);
    const current = screen.querySelector(".sb-screen-workout__wide-current");
    expect(current?.querySelector(".sb-current-block__name")?.textContent).toBe("Free ride");
    expect(current?.querySelector(".sb-current-block__sub")?.textContent).toBe("Manual resistance");
    expect(current?.querySelector<HTMLElement>(".sb-current-block__duration")?.hidden).toBe(true);
    expect(
      current?.querySelector<HTMLElement>(".sb-current-block__progress")?.hidden
    ).toBe(true);
    expect(current?.getAttribute("data-zone")).toBe("");
    // No target exists: the delta line stays empty instead of measuring
    // against a hidden target (issue 348, Befund A).
    expect(
      screen.querySelector(".sb-screen-workout__wide-power .sb-stat-power__delta")?.textContent
    ).toBe("");
    // No scale control in the footer on a free ride (the topbar's contract
    // slot is hidden above): the bar carries the shared Stepper (the SIM
    // resistance) beside the two slots and the mode switch.
    expect(screen.querySelector(".sb-screen-workout__wide-bar sb-scale-stepper")).toBeNull();
    expect(
      [...(screen.querySelector(".sb-screen-workout__wide-bar")?.children ?? [])].map((child) =>
        child.tagName.toLowerCase()
      )
    ).toEqual(["sb-bottom-bar-two-action", "div", "div"]);
    expect(
      [...(screen.querySelector(".sb-screen-workout__wide-bar-end")?.children ?? [])].map((child) =>
        child.tagName.toLowerCase()
      )
    ).toEqual(["sb-stepper", "sb-segmented-control"]);

    const graph = wideGraph(screen);
    expect(graph.free).toBe(true);
    expect(graph.hasAttribute("free")).toBe(true);
    expect(graph.plan).toEqual([]);
    expect(graph.samples).toHaveLength(3);
    expect(graph.elapsedMs).toBe(761_000);
    expect(graph.getAttribute("data-mode")).toBe("free");
    expect(graph.getAttribute("data-window")).toBe("off");
    expect(graph.querySelector<HTMLElement>(".sb-ride-graph__window")?.hidden).toBe(true);
    // The playhead stands at the ride time (12:41 in the 2:41 … 12:41 window).
    expect(graph.getAttribute("data-playhead")).toBe("100");
    // The reserved notice rail stays inside the free graph (NTC-02, NFR-27).
    const rail = graph.querySelector(".sb-screen-workout__rail");
    expect(rail).not.toBeNull();
    expect(graph.querySelector("sb-chart-panel")).toBeNull();

    const stepper = screen.querySelector<Stepper>(".sb-screen-workout__wide-bar sb-stepper");
    expect(stepper).not.toBeNull();
    expect(stepper?.label).toBe("");
    expect(stepper?.name).toBe("RESISTANCE");
    expect(stepper?.value).toBe(3);
    expect(stepper?.unit).toBe("/ 9");
    expect(stepper?.querySelector<HTMLElement>(".sb-stepper__label")?.hidden).toBe(true);
    // No bounds line under the resistance stepper (operator report 2026-12-20).
    expect(stepper?.bounds).toBe("");
    expect(stepper?.querySelector<HTMLElement>(".sb-stepper__bounds")?.hidden).toBe(true);
    expect(screen.textContent).not.toContain("0 – 100 %");
    expect(stepper?.decreaseName).toBe(WORKOUT_ACTIONS.resistanceDown);

    // Third cell in SIM: the elapsed ride time, from dto.elapsedMs — it ticks
    // with every poll like the planned ride's cells (operator report
    // 2026-12-20: the ride time was nowhere on the wide screen in SIM).
    const trio = screen.querySelector(".sb-screen-workout__wide-trio");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__label')?.textContent).toBe("ELAPSED");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe("12:41");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__sub')?.textContent).toBe("min");
    expect(
      screen.querySelector(".sb-screen-workout__wide-stats")?.textContent
    ).toContain("ELAPSED");

    screen.dto = { ...dto, elapsedMs: 762_000 };
    await flush();
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe("12:42");
  });

  it("renders the wide free ride in ERG with the target cell and the watt-target stepper (WKT-26)", async () => {
    const screen = await renderWideScreen(freeRideErgDto(230));

    // Stats column: power, target (the free ride's manual watt target in the
    // planned target position), trio and the CurrentBlock card (Q5, issue 348).
    const stats = screen.querySelector(".sb-screen-workout__wide-stats");
    expect([...(stats?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-stat-power",
      "sb-stat-target",
      "sb-stat-trio",
      "sb-current-block"
    ]);
    const target = screen.querySelector(".sb-screen-workout__wide-target");
    expect(target?.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · ENFORCED IN ERG"
    );
    expect(target?.querySelector(".sb-stat-target__value")?.textContent).toBe("230 W");
    expect(target?.querySelector<HTMLElement>(".sb-stat-target__zone")?.hidden).toBe(true);
    // The delta line reads against the manual target and drops the
    // effective-FTP suffix (a manual target, not the planned FTP) (issue 348).
    expect(
      screen.querySelector(".sb-screen-workout__wide-power .sb-stat-power__delta")?.textContent
    ).toBe("−12 W");
    const current = screen.querySelector(".sb-screen-workout__wide-current");
    expect(current?.querySelector(".sb-current-block__name")?.textContent).toBe("Free ride");
    expect(current?.querySelector(".sb-current-block__sub")?.textContent).toBe("Manual target");
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe("Free ride · Manual target");

    // Third cell in ERG: the elapsed ride time (same cell as SIM now).
    const trio = screen.querySelector(".sb-screen-workout__wide-trio");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__label')?.textContent).toBe("ELAPSED");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe("12:41");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__sub')?.textContent).toBe("min");

    // Footer: the same shared Stepper is the watt target now, step and value
    // from the DTO.
    const bar = screen.querySelector(".sb-screen-workout__wide-bar");
    expect([...(bar?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-bottom-bar-two-action",
      "div",
      "div"
    ]);
    expect(
      [...(bar?.querySelector(".sb-screen-workout__wide-bar-end")?.children ?? [])].map((child) =>
        child.tagName.toLowerCase()
      )
    ).toEqual(["sb-stepper", "sb-segmented-control"]);
    const stepper = bar?.querySelector<Stepper>("sb-stepper");
    expect(stepper?.label).toBe("");
    expect(stepper?.value).toBe(230);
    expect(stepper?.unit).toBe("W");
    // No bounds line under the watt stepper (operator report 2026-12-20).
    expect(stepper?.bounds).toBe("");
    expect(stepper?.querySelector<HTMLElement>(".sb-stepper__bounds")?.hidden).toBe(true);
    expect(screen.textContent).not.toContain("25 – 1500 W");
    expect(stepper?.min).toBe(25);
    expect(stepper?.max).toBe(1500);
    expect(stepper?.step).toBe(5);
    expect(stepper?.decreaseName).toBe(WORKOUT_ACTIONS.freeTargetDown);

    // The graph stays the plan-less live watt graph; the panel is the same.
    const graph = wideGraph(screen);
    expect(graph.free).toBe(true);
    expect(graph.getAttribute("data-playhead")).toBe("100");
    expect(screen.querySelector("sb-chart-panel sb-ride-graph")).toBe(graph);
    expect(screen.querySelector(".sb-screen-workout__wide-target")?.textContent).toContain("230 W");
  });

  it("renders the wide free ride in SIM with the kept reference target (gauge rule, StatTarget, delta) (issue 348)", async () => {
    const screen = await renderWideScreen(freeRideSimReferenceDto(230));

    // The same four cards as a workout: the reference target takes the
    // StatTarget cell with the NOT ENFORCED label, no zone word (a manual
    // target has no zone).
    const stats = screen.querySelector(".sb-screen-workout__wide-stats");
    expect([...(stats?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-stat-power",
      "sb-stat-target",
      "sb-stat-trio",
      "sb-current-block"
    ]);
    const target = screen.querySelector(".sb-screen-workout__wide-target");
    expect(target?.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · NOT ENFORCED"
    );
    expect(target?.querySelector(".sb-stat-target__value")?.textContent).toBe("230 W");
    expect(target?.querySelector<HTMLElement>(".sb-stat-target__zone")?.hidden).toBe(true);

    // The delta line reads against the reference target, plain watts.
    expect(
      screen.querySelector(".sb-screen-workout__wide-power .sb-stat-power__delta")?.textContent
    ).toBe("−12 W");

    const current = screen.querySelector(".sb-screen-workout__wide-current");
    expect(current?.querySelector(".sb-current-block__name")?.textContent).toBe("Free ride");
    expect(current?.querySelector(".sb-current-block__sub")?.textContent).toBe("Manual resistance");
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe(
      "Free ride · Manual resistance"
    );

    // The footer stepper stays the SIM gear control (no dead watt stepper).
    const stepper = screen.querySelector<Stepper>(".sb-screen-workout__wide-bar sb-stepper");
    expect(stepper?.unit).toBe("/ 9");
    expect(stepper?.value).toBe(3);
    expect(stepper?.decreaseName).toBe(WORKOUT_ACTIONS.resistanceDown);
  });

  it("keeps ELAPSED in the trio and drops the footer stepper when the SIM resistance is missing", async () => {
    const dto = freeRideDto();
    if (dto.live !== null) dto.live = { ...dto.live, gearLevel: null };
    const screen = await renderWideScreen(dto);

    // The ride time does not depend on the resistance readout.
    const trio = screen.querySelector(".sb-screen-workout__wide-trio");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__label')?.textContent).toBe("ELAPSED");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe("12:41");
    // No DTO value: no stepper in the footer, the bar keeps its two slots and
    // the mode switch.
    expect(screen.querySelector(".sb-screen-workout__wide-bar sb-stepper")).toBeNull();
    expect(
      [...(screen.querySelector(".sb-screen-workout__wide-bar")?.children ?? [])].map((child) =>
        child.tagName.toLowerCase()
      )
    ).toEqual(["sb-bottom-bar-two-action", "div", "div"]);
    expect(
      [...(screen.querySelector(".sb-screen-workout__wide-bar-end")?.children ?? [])].map((child) =>
        child.tagName.toLowerCase()
      )
    ).toEqual(["sb-segmented-control"]);
    // The live graph still carries the ridden watts.
    expect(screen.querySelector("sb-chart-panel sb-ride-graph")).not.toBeNull();
    expect(wideGraph(screen).free).toBe(true);
  });

  it("shows N.A. for an unusable elapsed time in the wide ERG free ride", async () => {
    const dto = freeRideErgDto(230);
    dto.elapsedMs = Number.NaN;
    const screen = await renderWideScreen(dto);

    const trio = screen.querySelector(".sb-screen-workout__wide-trio");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__label')?.textContent).toBe("ELAPSED");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe(
      t("common.notAvailable")
    );
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__sub')?.textContent).toBe("");
    // The graph falls back to 0 ms rather than handing uPlot a NaN range.
    expect(wideGraph(screen).elapsedMs).toBe(0);
  });

  it("opens the guarded leave from the topbar exit and forwards the scale actions", async () => {
    const screen = await renderWideScreen(fixtureDto());
    const own = listenOwn(screen);
    const all = listen(screen);

    click(screen.querySelector(".sb-ride-topbar__exit"));
    await flush();
    // The exit control never leaves or ends the ride itself (PLT-16): it opens
    // the DialogDanger and emits nothing from the screen to the shell.
    expect(screen.leaveOpen).toBe(true);
    expect(leaveShellOf(screen).hidden).toBe(false);
    expect(own).toEqual([]);
    // The raw exit action bubbles no further than the screen (the shell must
    // not receive it; stopPropagation keeps it there).
    expect(all.some((detail) => detail.name === WORKOUT_ACTIONS.exit)).toBe(true);
    // The scale stepper still bubbles its own action with its delta — from
    // its footer slot since v0.1.6.
    click(screen.querySelector(".sb-screen-workout__wide-bar .sb-scale-stepper__button-plus"));
    await flush();
    expect(all.filter((detail) => detail.name !== WORKOUT_ACTIONS.exit)).toEqual([
      { name: WORKOUT_ACTIONS.scaleUp, delta: 1 }
    ]);
  });

  it("returns to the compact 04 composition when the layout flag is cleared", async () => {
    const screen = await renderWideScreen(fixtureDto());
    screen.wide = false;
    await flush();

    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-ride-topbar")).toBeNull();
    expect(screen.querySelector("sb-chart-panel")).toBeNull();
    expect(screen.querySelector("sb-gauge")).not.toBeNull();
    expect(screen.querySelector("sb-ride-header h1")?.textContent).toBe("10 min at 90 %");
    // The one ScaleStepper travels back from the wide footer into the band
    // (no second stepper, and the band holds it again).
    expect(screen.querySelectorAll("sb-scale-stepper")).toHaveLength(1);
    const band = screen.querySelector(".sb-screen-workout__band");
    expect(band?.children[0]?.tagName.toLowerCase()).toBe("sb-scale-stepper");
    expect(band?.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");
    // No SCALE word in either layout (operator report 2026-12-20).
    expect(band?.querySelector<HTMLElement>(".sb-scale-stepper__label")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-workout__wide-bar")).toBeNull();
  });

  it("drops the SCALE label in the wide footer and disables Next there on the last block", async () => {
    const last = fixtureDto();
    last.blockIndex = (last.blockCount ?? 0) - 1;
    const screen = await renderWideScreen(last);

    const scale = screen.querySelector<ScaleStepper>(
      ".sb-screen-workout__wide-bar sb-scale-stepper"
    );
    expect(scale).not.toBeNull();
    const label = scale?.querySelector<HTMLElement>(".sb-scale-stepper__label");
    expect(label?.hidden).toBe(true);
    expect(label?.textContent).toBe("");
    expect(scale?.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");

    // The footer's Next is the disabled secondary slot, still visible.
    const bar = screen.querySelector<BottomBarTwoAction>(
      ".sb-screen-workout__wide-bar sb-bottom-bar-two-action"
    );
    const next = bar?.querySelector<HTMLButtonElement>(".sb-bottom-bar-two-action__slot-secondary");
    expect(next?.disabled).toBe(true);
    expect(next?.hidden).toBe(false);
    expect(next?.textContent).toBe("Next");
  });

  it("mounts the wide flag from the screen context", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn(), wide: true });
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;
    expect(screen.wide).toBe(true);
    Workout.update(fixtureDto());
    await flush();
    expect(screen.querySelector("sb-ride-topbar")).not.toBeNull();
    expect(screen.querySelector("sb-chart-panel")).not.toBeNull();
    Workout.unmount();
  });

  it("keeps the wide L03 elements across a repeated update — the poll does not rebuild the layout", async () => {
    const screen = await renderWideScreen(fixtureDto());
    const topbar = screen.querySelector("sb-ride-topbar");
    const stats = screen.querySelector(".sb-screen-workout__wide-stats");
    const statsChildren = [...(stats?.children ?? [])];
    const chart = screen.querySelector(".sb-screen-workout__wide-chart");
    const chartChildren = [...(chart?.children ?? [])];
    const rail = screen.querySelector(".sb-screen-workout__rail");
    expect(statsChildren).toHaveLength(4);
    expect(chartChildren).toHaveLength(2);
    expect(rail).not.toBeNull();

    // The next poll delivers the same layout again: the children keep their
    // identities instead of being replaced, and the graph stays where the
    // first render put it (inside the chart panel's plot slot).
    screen.dto = fixtureDto();
    await flush();

    expect(screen.querySelector("sb-ride-topbar")).toBe(topbar);
    expect(screen.querySelector(".sb-screen-workout__wide-stats")).toBe(stats);
    expect([...(stats?.children ?? [])]).toEqual(statsChildren);
    expect([...(chart?.children ?? [])]).toEqual(chartChildren);
    expect(screen.querySelector(".sb-screen-workout__rail")).toBe(rail);
    expect(screen.querySelector("sb-chart-panel sb-ride-graph")).not.toBeNull();
    expect(screen.querySelectorAll("sb-ride-graph")).toHaveLength(1);
  });

  it("keeps the wide free-ride layout across a repeated update (WKT-26)", async () => {
    const screen = await renderWideScreen(freeRideDto());
    const stats = screen.querySelector(".sb-screen-workout__wide-stats");
    const statsChildren = [...(stats?.children ?? [])];
    const chartChildren = [
      ...(screen.querySelector(".sb-screen-workout__wide-chart")?.children ?? [])
    ];
    expect(statsChildren).toHaveLength(3);
    expect(chartChildren).toHaveLength(1);

    screen.dto = freeRideDto();
    await flush();

    expect([...(stats?.children ?? [])]).toEqual(statsChildren);
    expect([
      ...(screen.querySelector(".sb-screen-workout__wide-chart")?.children ?? [])
    ]).toEqual(chartChildren);
    expect(screen.querySelector("sb-chart-panel")).not.toBeNull();
    expect(screen.querySelector("sb-chart-panel sb-ride-graph")).not.toBeNull();
    expect(screen.querySelector("sb-overview-strip")).toBeNull();
    expect(wideGraph(screen).free).toBe(true);
  });

  it("keeps the wide bar and the chart rail in place when the first poll turns the empty screen into a free ride", async () => {
    // The shell mounts the screen before the first poll answers (`dto` null):
    // that render already lays out the wide planned composition, so the poll's
    // first free-ride DTO changes the stats, the chart and the footer's
    // stepper but must reuse the bar and leave the graph and its rail slot
    // where they are (no rebuild, no second graph).
    const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
    screen.wide = true;
    document.body.appendChild(screen);
    await flush();
    const bar = screen.querySelector(".sb-screen-workout__wide-bar");
    const graph = screen.querySelector("sb-ride-graph");
    const rail = screen.querySelector(".sb-screen-workout__rail");
    expect([...(bar?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-bottom-bar-two-action",
      "div",
      "div"
    ]);
    expect(
      [...(bar?.querySelector(".sb-screen-workout__wide-bar-end")?.children ?? [])].map((child) =>
        child.tagName.toLowerCase()
      )
    ).toEqual(["sb-scale-stepper", "sb-segmented-control"]);
    expect(graph).not.toBeNull();
    expect(rail).not.toBeNull();
    expect(graph?.contains(rail)).toBe(true);

    screen.dto = freeRideDto();
    await flush();

    expect(screen.querySelector(".sb-screen-workout__wide-bar")).toBe(bar);
    // The ScaleStepper left the footer for the unattached compact band; the
    // free ride's shared Stepper took its slot; the mode switch and the
    // action bar keep their identities.
    expect([...(bar?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-bottom-bar-two-action",
      "div",
      "div"
    ]);
    expect(
      [...(bar?.querySelector(".sb-screen-workout__wide-bar-end")?.children ?? [])].map((child) =>
        child.tagName.toLowerCase()
      )
    ).toEqual(["sb-stepper", "sb-segmented-control"]);
    // The one graph stays in the chart panel and its rail content stays
    // attached to it; the free ride draws the panel without an overview.
    expect(graph?.contains(rail)).toBe(true);
    expect(screen.querySelector("sb-chart-panel")?.contains(graph ?? null)).toBe(true);
    expect(screen.querySelector("sb-overview-strip")).toBeNull();
    expect(wideGraph(screen).free).toBe(true);
  });
});

describe("04 Workout screen — wide fullscreen toggle (issues 658, 691)", () => {
  const ENTER = "M9 4 H4 V9 M15 4 H20 V9 M20 15 V20 H15 M9 20 H4 V15";
  const EXIT = "M4 8 H8 V4 M20 8 H16 V4 M20 16 H16 V20 M4 16 H8 V20";

  afterEach(() => {
    setTransport(null);
    document.body.replaceChildren();
  });

  it("renders the toggle inside the ride header's trailing slot with the SVG icon pair", async () => {
    const fixture = createFixtureTransport("default");
    const calls: Array<{ command: string; args?: Record<string, unknown> | undefined }> = [];
    setTransport((command, args) => {
      calls.push({ command, args });
      return fixture(command, args);
    });
    // Mounted through the module so the screen is the active one: the shell's
    // reflectFullscreen(on) push reaches it (issue 794).
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn(), wide: true });
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;
    Workout.update(fixtureDto());
    await flush();
    const top = screen.querySelector(".sb-screen-workout__wide-top");
    const topbar = screen.querySelector("sb-ride-topbar");
    expect(top).not.toBeNull();
    expect(topbar).not.toBeNull();
    // The top row holds the header and the absolute role slot only; the toggle
    // is a descendant of the header, not a sibling on the canvas.
    expect([...(top?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-ride-topbar",
      "span"
    ]);
    expect(screen.querySelector(".sb-screen-workout__wide-top > .sb-screen-workout__fullscreen")).toBeNull();
    const slot = topbar?.querySelector(".sb-ride-topbar__trailing");
    expect(slot?.children.length).toBe(1);

    const button =
      topbar?.querySelector<HTMLButtonElement>(".sb-screen-workout__fullscreen") ?? null;
    expect(button).not.toBeNull();
    expect(button).toBe(slot?.children[0]);
    expect(button?.classList.contains("sb-icon-button")).toBe(true);
    expect(button?.type).toBe("button");
    expect(button?.getAttribute("aria-pressed")).toBe("false");
    expect(button?.getAttribute("aria-label")).toBe(t("screens.workout.fullscreen.label"));
    expect(
      button?.querySelector(".sb-icon-button__glyph")?.getAttribute("aria-hidden")
    ).toBe("true");
    const svg = button?.querySelector("svg");
    expect(svg).not.toBeNull();
    expect(svg?.getAttribute("class")).toBe("sb-screen-workout__fullscreen-icon");
    expect(svg?.getAttribute("viewBox")).toBe("0 0 24 24");
    expect(svg?.getAttribute("aria-hidden")).toBe("true");
    expect(svg?.querySelectorAll("path").length).toBe(1);
    expect(svg?.querySelector("path")?.getAttribute("d")).toBe(ENTER);

    // Issue 794: the screen is a stateless presenter — the click emits the
    // action and never calls `set_fullscreen` itself; the shell owns the state
    // and pushes it back through `reflectFullscreen`.
    const seen = listen(screen);
    click(button);
    await flush();
    expect(calls.filter((call) => call.command === "set_fullscreen")).toEqual([]);
    expect(seen).toEqual([{ name: WORKOUT_ACTIONS.fullscreen }]);
    expect(button?.getAttribute("aria-pressed")).toBe("false");

    Workout.reflectFullscreen(true);
    expect(button?.getAttribute("aria-pressed")).toBe("true");
    expect(button?.getAttribute("aria-label")).toBe(t("screens.workout.fullscreen.exitLabel"));
    expect(svg?.querySelector("path")?.getAttribute("d")).toBe(EXIT);

    Workout.reflectFullscreen(false);
    expect(button?.getAttribute("aria-pressed")).toBe("false");
    expect(button?.getAttribute("aria-label")).toBe(t("screens.workout.fullscreen.label"));
    expect(svg?.querySelector("path")?.getAttribute("d")).toBe(ENTER);
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe("Sweet Spot 3 × 10");
    Workout.reflectFullscreen(false);
  });

  it("does not render the fullscreen toggle in the compact phone composition", async () => {
    const screen = await renderDto(fixtureDto());
    expect(screen.querySelector(".sb-screen-workout__fullscreen")).toBeNull();
  });

  it("pushes the fullscreen state onto a compact screen without building wide parts", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn(), wide: false });
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;
    Workout.update(fixtureDto());
    await flush();
    expect(screen.querySelector(".sb-screen-workout__fullscreen")).toBeNull();

    Workout.reflectFullscreen(true);
    expect(screen.querySelector("sb-ride-topbar")).toBeNull();
    expect(screen.querySelector(".sb-screen-workout__fullscreen")).toBeNull();
    Workout.reflectFullscreen(false);
  });

  it("renders the mirrored wide ride with the host in the role slot and the sparse 1 Hz graph (issue 695)", async () => {
    const state = structuredClone(clusterMirrorRideFixture) as unknown as {
      session: ClusterSessionDto | null;
    };
    const session = state.session;
    const ride = session?.ride ?? null;
    if (session === null || ride === null) throw new Error("mirror-ride fixture has no ride");
    const screen = await renderWideScreen(
      mirrorSessionDto(ride as ClusterRideDto, session, ride.nowMs ?? 0)
    );
    screen.clusterSession = session;
    await flush();

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe("Sweet Spot 3 × 10");
    const roleSlot = screen.querySelector<HTMLElement>(".sb-screen-workout__role");
    expect(roleSlot?.hidden).toBe(false);
    expect(roleSlot?.textContent).toBe("Mirrored · LP-XPS 15 leads");
    // The document's 1 Hz series reaches the wide chart model.
    expect(wideGraph(screen).samples.length).toBe(5);
    // The scale stepper and the mode switch sit in the wide footer as on the host.
    expect(screen.querySelector(".sb-screen-workout__wide-bar sb-scale-stepper")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-workout__wide-bar sb-segmented-control")).not.toBeNull();
  });

  it("renders a mirrored wide ride whose graph is still empty (first seconds of a mirror)", async () => {
    const state = structuredClone(clusterMirrorRideFixture) as unknown as {
      session: ClusterSessionDto | null;
    };
    const session = state.session;
    const ride = session?.ride ?? null;
    if (session === null || ride === null) throw new Error("mirror-ride fixture has no ride");
    const empty = { ...ride, graph: [] };
    const screen = await renderWideScreen(
      mirrorSessionDto(empty, session, ride.nowMs ?? 0)
    );
    screen.clusterSession = session;
    await flush();
    expect(wideGraph(screen).samples).toEqual([]);
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe("Sweet Spot 3 × 10");
  });
});

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
  vi.useRealTimers();
});

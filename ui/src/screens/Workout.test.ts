// <sb-screen-workout> DOM tests (UI-12): the 04 Workout gauge screen rendered
// from the SessionStateDto fixture — the ride header, the gauge inputs, the
// zone progress bar, the four-row / ten-number body of LIVE-01, the N.A.
// heart rate (the row does not collapse), the LIVE-06 stale marker and age,
// the notice badge's visibility (standing / active vs none), no graph element
// at this width (Q16 = a), the free-ride and no-live-readout cases, the
// helpers and the module lifecycle.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import sessionFixture from "../../tests/fixtures/session-state.json";
import { NoticeBadge } from "../components/NoticeBadge";
import { t } from "../copy/strings";
import type { NoticeDto, SessionStateDto } from "../ipc";
import { Gauge } from "../ride/Gauge";
import { RideHeader } from "../ride/RideHeader";
import { ZoneProgressBar } from "../ride/ZoneProgressBar";
import * as Workout from "./Workout";
import {
  ScreenWorkout,
  WORKOUT_ACTIONS,
  gaugeToleranceW,
  headerBlockName,
  headerTargetLabel,
  isActiveNotice,
  liveToleranceW,
  metricLabel,
  noticeSummary,
  noticeTone
} from "./Workout";
import type { ScreenContext } from "./screen";

const flush = async (turns = 8): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function fixtureDto(): SessionStateDto {
  return structuredClone(sessionFixture) as unknown as SessionStateDto;
}

function withLive(overrides: Record<string, unknown>): SessionStateDto {
  const dto = fixtureDto();
  if (dto.live !== null) dto.live = { ...dto.live, ...overrides } as SessionStateDto["live"];
  return dto;
}

function notice(overrides: Partial<NoticeDto> = {}): NoticeDto {
  return {
    id: "n-1",
    severity: "warning",
    tone: false,
    phase: "work",
    title: "ERG target not taken",
    body: "The trainer took 203 W but power did not follow.",
    actionability: "actionable",
    actions: ["pause", "sim"],
    raisedAtMs: 2_250_000,
    clearsAtMs: 2_258_000,
    standing: false,
    state: "raised",
    ...overrides
  };
}

async function renderDto(dto: SessionStateDto): Promise<ScreenWorkout> {
  const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
  document.body.appendChild(screen);
  screen.dto = dto;
  await flush();
  return screen;
}

function row(screen: ScreenWorkout, metric: string): HTMLElement {
  const element = screen.querySelector<HTMLElement>(`[data-metric="${metric}"]`);
  if (element === null) throw new Error(`missing row ${metric}`);
  return element;
}

function currentValue(screen: ScreenWorkout, metric: string): string {
  return (
    row(screen, metric).querySelector(".sb-screen-workout__current .sb-screen-workout__value")
      ?.textContent ?? ""
  );
}

function averageValue(screen: ScreenWorkout, metric: string): string {
  return (
    row(screen, metric).querySelector(".sb-screen-workout__average .sb-screen-workout__value")
      ?.textContent ?? ""
  );
}

function timeValue(screen: ScreenWorkout, metric: string): string {
  return (
    row(screen, metric).querySelector(".sb-screen-workout__average .sb-screen-workout__value")
      ?.textContent ?? ""
  );
}

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
});

describe("04 Workout screen — the LIVE-01 body", () => {
  it("renders the ride header, the gauge, the bar and every number in its row", async () => {
    const screen = await renderDto(fixtureDto());

    // The ride header (LIVE-01 header rule, LIVE-04).
    const header = screen.querySelector("sb-ride-header") as RideHeader;
    expect(header).not.toBeNull();
    expect(header.querySelector("h1")?.textContent).toBe("10 min at 90 %");
    expect(header.querySelector(".sb-ride-header__interval")?.textContent).toBe("INTERVAL 6 / 7");
    expect(header.querySelector(".sb-ride-header__target-label")?.textContent).toBe(
      "TARGET · ENFORCED IN ERG"
    );
    expect(header.querySelector(".sb-ride-header__target-value")?.textContent).toBe("203 W");

    // The four-row / ten-number body (LIVE-01).
    expect(screen.querySelector(".sb-screen-workout__caption-now")?.textContent).toBe(
      t("screens.workout.captions.now")
    );
    expect(screen.querySelector(".sb-screen-workout__caption-avg")?.textContent).toBe(
      t("screens.workout.captions.avg")
    );
    expect(currentValue(screen, "power")).toBe("218");
    expect(averageValue(screen, "power")).toBe("214");
    expect(currentValue(screen, "heartRate")).toBe("142");
    expect(averageValue(screen, "heartRate")).toBe("138");
    expect(currentValue(screen, "cadence")).toBe("87");
    expect(averageValue(screen, "cadence")).toBe("88");
    expect(timeValue(screen, "intervalLeft")).toBe("06:30");
    expect(timeValue(screen, "workoutLeft")).toBe("12:30");

    // Every value carries its unit in the same row (style-guide §10).
    expect(
      row(screen, "power").querySelector(".sb-screen-workout__current .sb-screen-workout__unit")
        ?.textContent
    ).toBe("W");
    expect(
      row(screen, "heartRate").querySelector(".sb-screen-workout__current .sb-screen-workout__unit")
        ?.textContent
    ).toBe("bpm");
    expect(
      row(screen, "cadence").querySelector(".sb-screen-workout__average .sb-screen-workout__unit")
        ?.textContent
    ).toBe("rpm");
    expect(
      row(screen, "intervalLeft").querySelector(".sb-screen-workout__unit")?.textContent
    ).toBe("min");
    expect(
      row(screen, "workoutLeft").querySelector(".sb-screen-workout__unit")?.textContent
    ).toBe("min");

    // The rows are in the master's order, all five present.
    expect([...screen.querySelectorAll("[data-metric]")].map((el) => el.getAttribute("data-metric"))).toEqual([
      "power",
      "heartRate",
      "cadence",
      "intervalLeft",
      "workoutLeft"
    ]);

    // The gauge takes its inputs from the DTO.
    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.powerW).toBe(218);
    expect(gauge.targetW).toBe(203);
    expect(gauge.effectiveFtpW).toBe(225);
    expect(gauge.toleranceW).toBeCloseTo(10.15, 6);
    expect(gauge.greyed).toBe(false);

    // The zone progress bar is fed from live.overview and live.progressPermille.
    const bar = screen.querySelector("sb-zone-progress-bar") as ZoneProgressBar;
    expect(bar.progressPermille).toBe(750);
    expect(bar.freeRide).toBe(false);
    expect(bar.geometry.segments).toHaveLength(7);
    expect(bar.geometry.segments.map((segment) => segment.zone)).toEqual([
      "z2",
      "z3",
      "z2",
      "z3",
      "z2",
      "z3",
      "z1"
    ]);
    expect(bar.geometry.segments.map((segment) => segment.durationS)).toEqual([
      600, 600, 120, 600, 120, 600, 360
    ]);

    // No notices in the fixture: the badge is hidden.
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;
    expect(badge.hidden).toBe(true);
  });

  it("renders a null heart rate as N.A. with no unit and keeps the row in place", async () => {
    const dto = withLive({ heartRateBpm: null, heartRateAgeMs: null });
    if (dto.live !== null) {
      dto.live.intervalAvg = { ...dto.live.intervalAvg, heartRateBpm: null };
    }
    const screen = await renderDto(dto);

    expect(currentValue(screen, "heartRate")).toBe(t("common.notAvailable"));
    expect(averageValue(screen, "heartRate")).toBe(t("common.notAvailable"));
    const units = row(screen, "heartRate").querySelectorAll<HTMLElement>(".sb-screen-workout__unit");
    expect(units).toHaveLength(2);
    expect([...units].every((unit) => unit.hidden && unit.textContent === "")).toBe(true);
    // The four-row pattern is identical on every ride: the row is still there.
    expect(screen.querySelectorAll("[data-metric]")).toHaveLength(5);
    expect(row(screen, "heartRate").querySelector(".sb-screen-workout__label")?.textContent).toBe(
      t("screens.workout.metric.heartRate")
    );
    // The other rows are untouched.
    expect(currentValue(screen, "power")).toBe("218");
    expect(currentValue(screen, "cadence")).toBe("87");
  });

  it("marks a stale source with its age and lets the other metrics keep updating", async () => {
    const screen = await renderDto(withLive({ powerStale: true, powerAgeMs: 18_000 }));

    expect(row(screen, "power").getAttribute("data-stale")).toBe("true");
    expect(row(screen, "power").querySelector(".sb-screen-workout__label")?.textContent).toBe(
      "POWER · STALE 18 s"
    );
    expect(row(screen, "heartRate").getAttribute("data-stale")).toBe("false");
    expect(row(screen, "cadence").getAttribute("data-stale")).toBe("false");
    expect(row(screen, "heartRate").querySelector(".sb-screen-workout__label")?.textContent).toBe(
      "HEART RATE"
    );

    // A later poll: power is back, heart rate moved on — the marker clears and
    // the other streams kept their rows.
    const next = withLive({ powerStale: false, powerAgeMs: 90, heartRateBpm: 150 });
    screen.dto = next;
    await flush();
    expect(row(screen, "power").getAttribute("data-stale")).toBe("false");
    expect(row(screen, "power").querySelector(".sb-screen-workout__label")?.textContent).toBe(
      "POWER"
    );
    expect(currentValue(screen, "heartRate")).toBe("150");
    expect(currentValue(screen, "power")).toBe("218");
  });

  it("shows the stale age in minutes past one minute", async () => {
    const screen = await renderDto(withLive({ cadenceStale: true, cadenceAgeMs: 65_000 }));
    expect(row(screen, "cadence").querySelector(".sb-screen-workout__label")?.textContent).toBe(
      "CADENCE · STALE 1:05 min"
    );
  });

  it("renders nothing of its own before the first poll and N.A. without a live readout", async () => {
    const empty = document.createElement("sb-screen-workout") as ScreenWorkout;
    document.body.appendChild(empty);
    await flush();
    expect(empty.querySelector<HTMLElement>("sb-notice-badge")?.hidden).toBe(true);
    expect(currentValue(empty, "power")).toBe(t("common.notAvailable"));

    const dto = fixtureDto();
    dto.live = null;
    const screen = await renderDto(dto);
    expect(currentValue(screen, "power")).toBe(t("common.notAvailable"));
    expect(currentValue(screen, "heartRate")).toBe(t("common.notAvailable"));
    expect(timeValue(screen, "intervalLeft")).toBe(t("common.notAvailable"));
    expect(row(screen, "intervalLeft").querySelector<HTMLElement>(".sb-screen-workout__unit")?.hidden).toBe(
      true
    );
    expect(screen.querySelector<HTMLElement>("sb-notice-badge")?.hidden).toBe(true);
  });
});

describe("04 Workout screen — the notice badge (NTC-02)", () => {
  it("stays hidden while notices is empty or holds only resolved entries", async () => {
    const screen = await renderDto(fixtureDto());
    expect(screen.querySelector<HTMLElement>("sb-notice-badge")?.hidden).toBe(true);

    screen.dto = withLive({ notices: [notice({ state: "resolved", standing: false })] });
    await flush();
    expect(screen.querySelector<HTMLElement>("sb-notice-badge")?.hidden).toBe(true);
  });

  it("shows the badge with the severity tone for a raised notice", async () => {
    const screen = await renderDto(
      withLive({ notices: [notice({ severity: "danger", state: "raised" })] })
    );
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;

    expect(badge.hidden).toBe(false);
    expect(badge.getAttribute("data-tone")).toBe("danger");
    expect(badge.count).toBeNull();
  });

  it("keeps the badge up for a standing entry and counts the open notices", async () => {
    const screen = await renderDto(
      withLive({
        notices: [
          notice({ id: "n-1", severity: "warning", state: "acknowledged", standing: true }),
          notice({ id: "n-2", severity: "danger", state: "raised" })
        ]
      })
    );
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;

    expect(badge.hidden).toBe(false);
    // A standing notice is the primary one (NTC-01: the standing row stays).
    expect(badge.getAttribute("data-tone")).toBe("warning");
    expect(badge.count).toBe(2);
    expect(badge.querySelector(".sb-notice-badge__count")?.textContent).toBe("2");
    expect(badge.querySelector<HTMLElement>(".sb-notice-badge__count")?.hidden).toBe(false);
  });

  it("emits one notice action when the badge is tapped", async () => {
    const screen = await renderDto(withLive({ notices: [notice()] }));
    const seen: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      seen.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
    });

    screen.querySelector("sb-notice-badge button")?.dispatchEvent(
      new MouseEvent("click", { bubbles: true })
    );
    await flush();

    expect(seen).toEqual([{ name: WORKOUT_ACTIONS.notice }]);
  });
});

describe("04 Workout screen — gauge inputs and variants", () => {
  it("prefers a tolerance figure on the live DTO when the read contract carries one", async () => {
    const screen = await renderDto(withLive({ toleranceW: 12 }));
    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.toleranceW).toBe(12);
  });

  it("greys the gauge and asks the bar for its neutral form on a free ride (WKT-26)", async () => {
    const dto = withLive({ freeRide: true, targetZone: null, overview: [], progressPermille: 400 });
    dto.targetW = null;
    dto.writtenTargetW = null;
    const screen = await renderDto(dto);

    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.greyed).toBe(true);
    expect(gauge.hasAttribute("greyed")).toBe(true);

    const bar = screen.querySelector("sb-zone-progress-bar") as ZoneProgressBar;
    expect(bar.freeRide).toBe(true);
    expect(bar.geometry.segments).toHaveLength(0);

    const header = screen.querySelector("sb-ride-header") as RideHeader;
    expect(header.querySelector<HTMLElement>(".sb-ride-header__target-value")?.hidden).toBe(true);
    expect(header.querySelector<HTMLElement>(".sb-ride-header__target-label")?.hidden).toBe(true);
  });

  it("hides the target words when the core does not enforce the target", async () => {
    const dto = fixtureDto();
    dto.enforcing = false;
    const screen = await renderDto(dto);
    const header = screen.querySelector("sb-ride-header") as RideHeader;
    expect(header.querySelector(".sb-ride-header__target-label")?.textContent).toBe(
      "TARGET · NOT ENFORCED"
    );
  });
});

describe("04 Workout screen — no graph at this width (Q16 = a, LIVE-10)", () => {
  it("carries no canvas, no graph or chart element and cadence only as a number", async () => {
    const screen = await renderDto(fixtureDto());

    expect(screen.querySelector("canvas")).toBeNull();
    expect(screen.querySelector('[class*="graph"]')).toBeNull();
    expect(screen.querySelector('[class*="chart"]')).toBeNull();
    expect(screen.querySelector("sb-ride-graph")).toBeNull();

    // Cadence is a number in its row (LIVE-10), never a plot.
    expect(currentValue(screen, "cadence")).toBe("87");
    expect(averageValue(screen, "cadence")).toBe("88");

    // The only SVGs on the screen are the gauge instrument and its notice badge.
    const svgs = [...screen.querySelectorAll("svg")];
    expect(svgs.length).toBeGreaterThan(0);
    expect(svgs.every((svg) => svg.closest("sb-gauge") !== null || svg.closest("sb-notice-badge") !== null)).toBe(true);
  });
});

describe("04 Workout screen — helpers", () => {
  it("computes the ERG-02 tolerance stand-in only for a positive target", () => {
    expect(gaugeToleranceW(203)).toBeCloseTo(10.15, 6);
    expect(gaugeToleranceW(100)).toBe(10);
    expect(gaugeToleranceW(400)).toBe(20);
    expect(gaugeToleranceW(0)).toBeNull();
    expect(gaugeToleranceW(null)).toBeNull();
    expect(gaugeToleranceW(Number.NaN)).toBeNull();
  });

  it("reads a tolerance figure on the live DTO at runtime and rejects any other value", () => {
    const dto = fixtureDto();
    expect(liveToleranceW(dto.live)).toBeNull();
    expect(liveToleranceW(null)).toBeNull();
    expect(liveToleranceW({ toleranceW: 12 } as unknown as SessionStateDto["live"])).toBe(12);
    expect(liveToleranceW({ toleranceW: 0 } as unknown as SessionStateDto["live"])).toBeNull();
    expect(liveToleranceW({ toleranceW: "12" } as unknown as SessionStateDto["live"])).toBeNull();
  });

  it("names the header block from the running block, else the workout", () => {
    const dto = fixtureDto();
    expect(headerBlockName(dto)).toBe("10 min at 90 %");

    const outOfRange = { ...fixtureDto(), blockIndex: 99 };
    expect(headerBlockName(outOfRange)).toBe("Sweet Spot 3 × 10");

    const noIndex = { ...fixtureDto(), blockIndex: null };
    expect(headerBlockName(noIndex)).toBe("Sweet Spot 3 × 10");

    expect(headerBlockName(null)).toBe("");
  });

  it("composes the header target label from targetW and enforcing", () => {
    const dto = fixtureDto();
    expect(headerTargetLabel(dto)).toBe("TARGET · ENFORCED IN ERG");
    expect(headerTargetLabel({ ...dto, enforcing: false })).toBe("TARGET · NOT ENFORCED");
    expect(headerTargetLabel({ ...dto, targetW: null })).toBe("");
    expect(headerTargetLabel(null)).toBe("");
  });

  it("builds the LIVE-06 stale label", () => {
    expect(metricLabel("POWER", false, 18_000)).toBe("POWER");
    expect(metricLabel("POWER", true, 18_000)).toBe("POWER · STALE 18 s");
    expect(metricLabel("POWER", true, null)).toBe("POWER · STALE 0 s");
  });

  it("summarises the active notices: severity tone, standing first, count", () => {
    expect(noticeTone("danger")).toBe("danger");
    expect(noticeTone("INFO")).toBe("info");
    expect(noticeTone("bogus")).toBe("warning");
    expect(noticeTone(null)).toBe("warning");

    expect(isActiveNotice(notice({ state: "resolved" }))).toBe(false);
    expect(isActiveNotice(notice({ state: "resolved", standing: true }))).toBe(true);
    expect(isActiveNotice(notice({ state: "raised" }))).toBe(true);

    expect(noticeSummary([])).toBeNull();
    expect(noticeSummary(null)).toBeNull();
    expect(noticeSummary([notice({ state: "resolved" })])).toBeNull();
    expect(noticeSummary([notice({ severity: "success", state: "acknowledged" })])).toEqual({
      tone: "success",
      count: 1
    });
    expect(
      noticeSummary([
        notice({ id: "a", severity: "danger", state: "raised" }),
        notice({ id: "b", severity: "info", state: "raised", standing: true })
      ])
    ).toEqual({ tone: "info", count: 2 });
  });
});

describe("04 Workout screen — module lifecycle", () => {
  it("mounts the screen element for the route and renders the delivered DTO", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    const ctx: ScreenContext = { route: "workout", navigate: vi.fn() };
    Workout.mount(root, ctx);

    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;
    expect(screen).not.toBeNull();
    expect(screen.classList.contains("sb-screen")).toBe(true);
    expect(screen.getAttribute("data-route")).toBe("workout");

    Workout.update(fixtureDto());
    await flush();
    expect(screen.querySelector("h1")?.textContent).toBe("10 min at 90 %");
    expect(currentValue(screen, "power")).toBe("218");
  });

  it("ignores a non-object DTO and a late answer after unmount", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });

    Workout.update("not a dto");
    Workout.update(null);
    await flush();
    expect(root.querySelector("sb-screen-workout")).not.toBeNull();

    Workout.unmount();
    expect(root.querySelector("sb-screen-workout")).toBeNull();
    expect(() => Workout.update(fixtureDto())).not.toThrow();
    await flush();
    expect(root.querySelector("sb-screen-workout")).toBeNull();
  });
});

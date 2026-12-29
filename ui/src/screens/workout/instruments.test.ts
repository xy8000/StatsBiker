// <sb-screen-workout> gauge/instruments tests (UI-11, UI-12): the LIVE-01 body,
// the gauge inputs and variants and the no-graph rule of the compact screen.

import { afterEach, describe, expect, it, vi } from "vitest";
import { NoticeBadge } from "../../components/NoticeBadge";
import { t } from "../../copy/strings";
import { Gauge } from "../../ride/Gauge";
import { RideHeader } from "../../ride/RideHeader";
import { ZoneProgressBar } from "../../ride/ZoneProgressBar";
import { ScreenWorkout } from "../Workout";
import * as Workout from "../Workout";
import {
  flush,
  fixtureDto,
  withLive,
  renderDto,
  row,
  currentValue,
  averageValue,
  timeValue,
  rowLabel
} from "../../../tests/workout-test-support";

describe("04 Workout screen — the LIVE-01 body", () => {
  it("renders the ride header, the gauge, the bar and every number in its row", async () => {
    const screen = await renderDto(fixtureDto());

    // The ride header (LIVE-01 header rule, LIVE-04): block name and interval
    // only — the target lives in the band beside the ScaleStepper (WKT-29).
    const header = screen.querySelector("sb-ride-header") as RideHeader;
    expect(header).not.toBeNull();
    expect(header.querySelector("h1")?.textContent).toBe("10 min at 90 %");
    expect(header.querySelector(".sb-ride-header__interval")?.textContent).toBe("INTERVAL 6 / 7");
    expect(header.querySelector(".sb-ride-header__target-label")).toBeNull();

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
    expect(gauge.toleranceW).toBe(10);
    expect(gauge.greyed).toBe(false);

    // The zone progress bar is fed from live.overview and live.progressPermille.
    const bar = screen.querySelector("sb-zone-progress-bar") as ZoneProgressBar;
    expect(bar.progressPermille).toBe(750);
    expect(bar.hasAttribute("free-ride")).toBe(false);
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
    expect(rowLabel(screen, "heartRate")).toBe(t("screens.workout.metric.heartRate"));
    // The other rows are untouched.
    expect(currentValue(screen, "power")).toBe("218");
    expect(currentValue(screen, "cadence")).toBe("87");
  });

  it("marks a stale source with its age and lets the other metrics keep updating", async () => {
    const screen = await renderDto(withLive({ powerStale: true, powerAgeMs: 18_000 }));

    expect(row(screen, "power").getAttribute("data-stale")).toBe("true");
    expect(rowLabel(screen, "power")).toBe("POWER · STALE 18 s");
    expect(row(screen, "heartRate").getAttribute("data-stale")).toBe("false");
    expect(row(screen, "cadence").getAttribute("data-stale")).toBe("false");
    expect(rowLabel(screen, "heartRate")).toBe("HEART RATE");

    // A later poll: power is back, heart rate moved on — the marker clears and
    // the other streams kept their rows.
    const next = withLive({ powerStale: false, powerAgeMs: 90, heartRateBpm: 150 });
    screen.dto = next;
    await flush();
    expect(row(screen, "power").getAttribute("data-stale")).toBe("false");
    expect(rowLabel(screen, "power")).toBe("POWER");
    expect(currentValue(screen, "heartRate")).toBe("150");
    expect(currentValue(screen, "power")).toBe("218");
  });

  it("shows the stale age in minutes past one minute", async () => {
    const screen = await renderDto(withLive({ cadenceStale: true, cadenceAgeMs: 65_000 }));
    expect(rowLabel(screen, "cadence")).toBe("CADENCE · STALE 1:05 min");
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

describe("04 Workout screen — gauge inputs and variants", () => {
  it("passes the tolerance band from the live DTO to the gauge and never computes it", async () => {
    // The contract's figure (12 W here) is drawn as handed in, not re-derived
    // from the 203 W target (whose ERG-02 band would be 10 W).
    const screen = await renderDto(withLive({ toleranceW: 12 }));
    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.toleranceW).toBe(12);

    // Without a tolerance figure on the readout the gauge gets none — the
    // screen never falls back to its own max(10 W, 5 %) projection.
    const bare = await renderDto(withLive({ toleranceW: null }));
    expect((bare.querySelector("sb-gauge") as Gauge).toleranceW).toBeNull();
  });

  it("hides the target words when the core does not enforce the target (SIM)", async () => {
    const dto = fixtureDto();
    dto.enforcing = false;
    const screen = await renderDto(dto);
    expect(screen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · NOT ENFORCED"
    );
    expect(screen.querySelector(".sb-screen-workout__target-value")?.textContent).toBe("203 W");
  });

  it("hides the target block without a target", async () => {
    const dto = fixtureDto();
    dto.targetW = null;
    dto.writtenTargetW = null;
    const screen = await renderDto(dto);
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__target")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe("");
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

    // The only SVGs on the screen are the gauge instrument, its notice badge
    // and the notice dialog's 16 px severity triangle (UI-14) — no chart.
    const svgs = [...screen.querySelectorAll("svg")];
    expect(svgs.length).toBeGreaterThan(0);
    expect(
      svgs.every(
        (svg) =>
          svg.closest("sb-gauge") !== null ||
          svg.closest("sb-notice-badge") !== null ||
          svg.closest("sb-notice-dialog") !== null
      )
    ).toBe(true);
  });
});

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
  vi.useRealTimers();
});

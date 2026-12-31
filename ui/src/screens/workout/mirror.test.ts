// The mirrored workout adapter (issue 695, CLU-08/09/10/13): the
// `session.ride` block of the cluster read rendered as the SessionStateDto the
// workout screen already understands.
import { describe, expect, it } from "vitest";
import clusterMirrorRideFixture from "../../../tests/fixtures/cluster-state-mirror-ride.json";
import clusterMirrorRidePausedFixture from "../../../tests/fixtures/cluster-state-mirror-ride-paused.json";
import clusterMirrorRideFinishedFixture from "../../../tests/fixtures/cluster-state-mirror-ride-finished.json";
import type { ClusterRideDto, ClusterSessionDto } from "../../ipc";
import { MIRROR_STALE_MS, mirrorSessionDto, mirrorZoneOf } from "./mirror";

function sessionOf(fixture: unknown): ClusterSessionDto {
  const state = fixture as { session: ClusterSessionDto | null };
  if (state.session === null) throw new Error("mirror-ride fixture has no session");
  return structuredClone(state.session);
}

function mirrorSession(): ClusterSessionDto {
  return sessionOf(clusterMirrorRideFixture);
}

function ride(): ClusterRideDto {
  const rideBlock = mirrorSession().ride;
  if (rideBlock === null) throw new Error("mirror-ride fixture has no ride");
  return structuredClone(rideBlock);
}

function sessionWithRide(over: Partial<ClusterRideDto> = {}): {
  ride: ClusterRideDto;
  session: ClusterSessionDto;
} {
  const session = mirrorSession();
  const block = ride();
  const next = { ...block, ...over };
  session.ride = next;
  return { ride: next, session };
}

describe("mirrored workout adapter", () => {
  it("maps the mirrored ride onto the SessionStateDto field for field", () => {
    const session = mirrorSession();
    const block = ride();
    const dto = mirrorSessionDto(block, session, block.nowMs ?? 0);

    expect(dto.state).toBe("running");
    expect(dto.paused).toBe(false);
    expect(dto.inLeadIn).toBe(false);
    expect(dto.rideId).toBe("ride-6a1f0c2e");
    expect(dto.workoutId).toBe("starter-sweet-spot-3x10");
    expect(dto.name).toBe("Sweet Spot 3 × 10");
    expect(dto.description).toBe("Three ten-minute blocks at 90 % FTP.");
    expect(dto.plan?.blocks.length).toBe(7);
    expect(dto.repeat?.count).toBe(3);
    expect(dto.blockIndex).toBe(5);
    expect(dto.blockCount).toBe(7);
    expect(dto.elapsedMs).toBe(2_250_000);
    expect(dto.targetW).toBe(203);
    expect(dto.writtenTargetW).toBeNull();
    expect(dto.setpoint).toBe("");
    expect(dto.enforcing).toBe(true);
    expect(dto.controlMode).toBe("erg");
    expect(dto.samples).toBe(0);
    expect(dto.ftpW).toBe(225);
    expect(dto.startScalePercent).toBe(100);
    expect(dto.scalePercent).toBe(100);
    expect(dto.effectiveFtpW).toBe(225);
    expect(dto.canScaleUp).toBe(true);
    expect(dto.canScaleDown).toBe(true);
    expect(dto.freeTargetMinW).toBe(25);
    expect(dto.freeTargetMaxW).toBe(1500);
    expect(dto.freeTargetStepW).toBe(5);
    expect(dto.devices).toEqual([]);
    expect(dto.live).not.toBeNull();
    if (dto.live === null) return;
    expect(dto.live.powerW).toBe(218);
    expect(dto.live.powerAgeMs).toBe(180);
    expect(dto.live.powerStale).toBe(false);
    expect(dto.live.powerSource).toBe("Tacx NEO 2T");
    expect(dto.live.heartRateBpm).toBe(142);
    expect(dto.live.heartRateSource).toBe("Garmin HRM");
    expect(dto.live.cadenceRpm).toBe(87);
    expect(dto.live.cadenceSource).toBeNull();
    expect(dto.live.intervalAvg).toEqual({ powerW: null, heartRateBpm: null, cadenceRpm: null });
    expect(dto.live.notices).toEqual([]);
    expect(dto.live.signals).toEqual([]);
    expect(dto.live.ergRegulatesOn).toBeNull();
    expect(dto.live.leadInRemainingMs).toBe(0);
    expect(dto.live.toleranceW).toBeNull();
    expect(dto.live.gearLevel).toBeNull();
    expect(dto.live.freeRide).toBe(false);
    expect(dto.live.planElapsedMs).toBe(2_250_000);
    expect(dto.live.progressPermille).toBe(750);
    expect(dto.live.targetZone).toBe("z3");
    expect(dto.live.workoutRemainingMs).toBe(750_000);
    expect(dto.live.blockRemainingMs).toBe(390_000);
    expect(dto.live.overview.length).toBe(7);
    const firstOverview = dto.live.overview[0];
    expect(firstOverview?.label).toBe("Warm-up");
    expect(firstOverview?.zone).toBe("z2");
    expect(firstOverview?.heightPermille).toBe(660);
    expect(firstOverview?.targetW).toBe(149);
    const workOverview = dto.live.overview[1];
    expect(workOverview?.zone).toBe("z3");
    expect(workOverview?.targetW).toBe(203);
    // The document's 1 Hz series: tMs is relative to the read's nowMs, the
    // adapter anchors it on the ride clock.
    expect(dto.live.graph.samples.length).toBe(5);
    expect(dto.live.graph.samples[0]).toEqual({
      tMs: 2_246_000,
      planTMs: null,
      powerW: 214,
      heartRateBpm: 140
    });
    expect(dto.live.graph.samples.at(-1)?.tMs).toBe(2_250_000);
  });

  it("interpolates elapsed between the 1 Hz reads while the host runs and never while paused or finished", () => {
    const paused = sessionOf(clusterMirrorRidePausedFixture);
    const pausedDto = mirrorSessionDto(
      paused.ride as ClusterRideDto,
      paused,
      (paused.ride?.nowMs ?? 0) + 5000
    );
    expect(pausedDto.state).toBe("running");
    expect(pausedDto.paused).toBe(true);
    expect(pausedDto.elapsedMs).toBe(2_250_000);
    expect(pausedDto.live?.workoutRemainingMs).toBe(750_000);
    expect(pausedDto.live?.blockRemainingMs).toBe(390_000);

    const finished = sessionOf(clusterMirrorRideFinishedFixture);
    const finishedDto = mirrorSessionDto(
      finished.ride as ClusterRideDto,
      finished,
      (finished.ride?.nowMs ?? 0) + 5000
    );
    expect(finishedDto.state).toBe("finished");
    expect(finishedDto.paused).toBe(false);
    expect(finishedDto.elapsedMs).toBe(3_000_000);
    expect(finishedDto.live?.workoutRemainingMs).toBe(0);
    expect(finishedDto.live?.progressPermille).toBe(1000);

    const { ride: running, session } = sessionWithRide();
    const later = mirrorSessionDto(running, session, (running.nowMs ?? 0) + 4000);
    // The interpolation is capped at two read periods: a skewed host clock
    // cannot run the ride clock away between two 1 Hz reads.
    expect(later.elapsedMs).toBe(2_252_000);
    expect(later.live?.workoutRemainingMs).toBe(748_000);
    expect(later.live?.blockRemainingMs).toBe(388_000);
    expect(later.live?.graph.samples.at(-1)?.tMs).toBe(2_252_000);

    // A running read without the document clock stands still.
    const { ride: noClock, session: clockless } = sessionWithRide({ nowMs: null });
    expect(mirrorSessionDto(noClock, clockless, 999_999_999).elapsedMs).toBe(2_250_000);
  });

  it("maps a free ride without a plan (no overview, no plan clock, gear level, SIM)", () => {
    const { ride: free, session } = sessionWithRide({
      freeRide: true,
      plan: null,
      workoutId: null,
      name: "Free ride",
      description: null,
      blockIndex: null,
      blockCount: 0,
      targetW: null,
      controlMode: "sim",
      gearLevel: 4
    });
    const dto = mirrorSessionDto(free, session, free.nowMs ?? 0);
    expect(dto.controlMode).toBe("sim");
    expect(dto.enforcing).toBe(false);
    expect(dto.targetW).toBeNull();
    expect(dto.live?.gearLevel).toBe(4);
    expect(dto.live?.freeRide).toBe(true);
    expect(dto.live?.planElapsedMs).toBeNull();
    expect(dto.live?.overview).toEqual([]);
    expect(dto.live?.targetZone).toBeNull();
    expect(dto.live?.blockRemainingMs).toBe(0);
    expect(dto.live?.progressPermille).toBe(0);
  });

  it("accepts a sparse 1 Hz graph and drops samples before the ride start at 0", () => {
    const { ride: sparse, session } = sessionWithRide({
      elapsedMs: 2000,
      remainingMs: 1000,
      graph: [
        { tMs: -5000, powerW: 180, heartRateBpm: null },
        { tMs: 0, powerW: 190, heartRateBpm: 130 }
      ],
      nowMs: 1_000_000,
      phase: "paused"
    });
    const dto = mirrorSessionDto(sparse, session, 1_000_000);
    expect(dto.live?.graph.samples).toEqual([
      { tMs: 0, planTMs: null, powerW: 180, heartRateBpm: null },
      { tMs: 2000, planTMs: null, powerW: 190, heartRateBpm: 130 }
    ]);

    const { ride: empty, session: noGraph } = sessionWithRide({ graph: [] });
    expect(mirrorSessionDto(empty, noGraph, empty.nowMs ?? 0).live?.graph.samples).toEqual([]);
  });

  it("maps watts and ramp targets and keeps a zero effective FTP safe", () => {
    const block = ride();
    const plan = block.plan;
    if (plan === null) throw new Error("mirror-ride fixture has no plan");
    const { ride: watts, session } = sessionWithRide({
      plan: {
        ...plan,
        blocks: [
          {
            index: 0,
            label: "Threshold",
            kind: "work",
            durationS: 600,
            target: { kind: "power", value: { kind: "watts", watts: 250 } },
            cadenceRpm: null
          },
          {
            index: 1,
            label: "Ramp",
            kind: "work",
            durationS: 300,
            target: {
              kind: "ramp",
              from: { kind: "percentFtp", percent: 60 },
              to: { kind: "percentFtp", percent: 90 }
            },
            cadenceRpm: null
          }
        ]
      },
      blockIndex: 1,
      blockCount: 2
    });
    const dto = mirrorSessionDto(watts, session, watts.nowMs ?? 0);
    const first = dto.live?.overview[0];
    expect(first?.fromPermille).toBe(1111);
    expect(first?.toPermille).toBe(1111);
    expect(first?.heightPermille).toBe(1111);
    expect(first?.zone).toBe("z5");
    expect(first?.targetW).toBe(250);
    const ramp = dto.live?.overview[1];
    expect(ramp?.fromPermille).toBe(600);
    expect(ramp?.toPermille).toBe(900);
    expect(ramp?.heightPermille).toBe(750);
    expect(ramp?.zone).toBe("z2");
    expect(ramp?.fromW).toBe(135);
    expect(ramp?.toW).toBe(203);
    expect(dto.live?.targetZone).toBe("z2");

    // A zero effective FTP falls back to the ride's FTP; both zero yield 0 W
    // on an absolute target and an empty plan stays empty.
    const { ride: zero, session: zeroSession } = sessionWithRide({
      effectiveFtpW: 0,
      ftpW: 0,
      plan: {
        ...plan,
        blocks: [
          {
            index: 0,
            label: "Absolute",
            kind: "work",
            durationS: 600,
            target: { kind: "power", value: { kind: "watts", watts: 250 } },
            cadenceRpm: null
          }
        ]
      }
    });
    const zeroDto = mirrorSessionDto(zero, zeroSession, zero.nowMs ?? 0);
    expect(zeroDto.live?.overview[0]?.fromPermille).toBe(0);
    expect(zeroDto.live?.overview[0]?.heightPermille).toBe(0);
    expect(zeroDto.live?.overview[0]?.targetW).toBe(0);
  });

  it("drops the block figures for an out-of-range or missing block index", () => {
    const { ride: header, session } = sessionWithRide({ blockIndex: 99 });
    const dto = mirrorSessionDto(header, session, header.nowMs ?? 0);
    expect(dto.live?.targetZone).toBeNull();
    expect(dto.live?.blockRemainingMs).toBe(0);

    const { ride: none, session: noIndex } = sessionWithRide({ blockIndex: null });
    const noneDto = mirrorSessionDto(none, noIndex, none.nowMs ?? 0);
    expect(noneDto.blockIndex).toBeNull();
    expect(noneDto.live?.blockRemainingMs).toBe(0);
  });

  it("marks a metric stale past the mirror threshold and leaves an absent age fresh", () => {
    const { ride: stale, session } = sessionWithRide({
      metrics: {
        powerW: 190,
        powerAgeMs: MIRROR_STALE_MS + 1,
        heartRateBpm: 140,
        heartRateAgeMs: MIRROR_STALE_MS,
        cadenceRpm: null,
        cadenceAgeMs: null,
        powerVia: null,
        heartRateVia: null
      }
    });
    const dto = mirrorSessionDto(stale, session, stale.nowMs ?? 0);
    expect(dto.live?.powerStale).toBe(true);
    expect(dto.live?.heartRateStale).toBe(false);
    expect(dto.live?.cadenceStale).toBe(false);
    expect(dto.live?.powerSource).toBeNull();
    expect(dto.live?.heartRateSource).toBeNull();
  });

  it("maps a target height to the ANA-11 zone boundaries", () => {
    expect(mirrorZoneOf(0)).toBe("z1");
    expect(mirrorZoneOf(559)).toBe("z1");
    expect(mirrorZoneOf(560)).toBe("z2");
    expect(mirrorZoneOf(760)).toBe("z3");
    expect(mirrorZoneOf(910)).toBe("z4");
    expect(mirrorZoneOf(1060)).toBe("z5");
    expect(mirrorZoneOf(1210)).toBe("z6");
    expect(mirrorZoneOf(1510)).toBe("z7");
  });
});

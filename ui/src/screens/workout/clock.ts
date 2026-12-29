// The plan clock and the plan-derived figures of the workout screen: one
// position for the progress bar, the graph playhead and the overview cursor
// (ISSUE-332, LIVE-10, WKT-12).
import type { LiveReadoutDto, SessionStateDto } from "../../ipc";
import type { PlanSegment } from "../../ride/RideGraph";

/** The running block's duration in ms from the DTO's overview (index = blockIndex). */
export function blockDurationMs(
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null | undefined
): number | null {
  const index = dto?.blockIndex;
  const overview = live?.overview ?? [];
  if (typeof index !== "number" || index < 0 || index >= overview.length) return null;
  const durationS = overview[index]?.durationS;
  if (typeof durationS !== "number" || !Number.isFinite(durationS) || durationS <= 0) return null;
  return Math.max(0, durationS * 1000);
}

/**
 * The current block's progress in per-mille for the CurrentBlock card: the
 * DTO's `blockRemainingMs` against the block's duration from the overview —
 * the same display ratio the gauge's dot derives from the DTO's numbers. null
 * while the block duration or remaining time is unknown (the fill is hidden).
 */
export function blockProgressPermille(
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null | undefined
): number | null {
  const durationMs = blockDurationMs(dto, live);
  const remaining = live?.blockRemainingMs;
  if (durationMs === null || durationMs <= 0) return null;
  if (typeof remaining !== "number" || !Number.isFinite(remaining)) return null;
  const elapsed = Math.min(durationMs, Math.max(0, durationMs - remaining));
  return Math.round((elapsed / durationMs) * 1000);
}

/** The plan's whole duration in ms: the plan DTO's total, else the last segment's end. */
export function planTotalMs(
  dto: SessionStateDto | null,
  plan: readonly PlanSegment[]
): number {
  const totalS = dto?.plan?.totalDurationS;
  if (typeof totalS === "number" && Number.isFinite(totalS) && totalS > 0) return totalS * 1000;
  const last = plan[plan.length - 1];
  return last === undefined ? 0 : last.tEndMs;
}

/**
 * The one workout clock of the live ride (operator report 2026-12-19): where
 * the athlete stands inside the workout plan. The position is the core's own
 * unclamped plan clock (`live.planElapsedMs`, ISSUE-332) — the same clock the
 * graph samples are stamped with — so a ride that continues past the plan end
 * keeps moving the graph playhead and its x axis while the overview progress
 * stays clamped at 1000. Only when the DTO carries no plan clock (older
 * snapshots, fixtures) the position falls back to the clipped derivation from
 * `blockIndex`, `live.blockRemainingMs` and the overview durations. After a
 * skip the plan position jumps to the next block while the ride clock keeps
 * counting from the start.
 */
export interface WorkoutClock {
  /**
   * Time inside the workout plan, not the ride clock. It passes `totalMs`
   * while the ride continues past the plan end (ISSUE-332).
   */
  readonly elapsedMs: number;
  /** The plan's full length in ms. */
  readonly totalMs: number;
  /** The plan position in per-mille (0 ... 1000) of `totalMs`, clamped. */
  readonly progressPermille: number;
}

export function workoutClock(dto: SessionStateDto | null): WorkoutClock {
  const live = dto?.live ?? null;
  const blocks = live?.overview ?? [];
  const durationsMs = blocks.map((block) => {
    const duration = Number(block?.durationS);
    return Number.isFinite(duration) && duration > 0 ? duration * 1000 : 0;
  });
  const totalMs = durationsMs.reduce((sum, value) => sum + value, 0);
  if (totalMs <= 0) return { elapsedMs: 0, totalMs: 0, progressPermille: 0 };
  const rawIndex = dto?.blockIndex;
  const requested =
    typeof rawIndex === "number" && Number.isFinite(rawIndex) ? Math.floor(rawIndex) : 0;
  const index = Math.min(Math.max(requested, 0), durationsMs.length - 1);
  let completedBefore = 0;
  for (const duration of durationsMs.slice(0, index)) {
    completedBefore += duration;
  }
  const blockMs = durationsMs.slice(index, index + 1).reduce((sum, value) => sum + value, 0);
  const remaining = live?.blockRemainingMs;
  const remainingMs =
    typeof remaining === "number" && Number.isFinite(remaining)
      ? Math.min(Math.max(remaining, 0), blockMs)
      : blockMs;
  // The core's plan clock is uncapped (ISSUE-332): a ride past the plan end
  // keeps counting, so the graph's x axis grows with the ridden time.
  const planElapsed = live?.planElapsedMs;
  const positionMs =
    typeof planElapsed === "number" && Number.isFinite(planElapsed)
      ? Math.max(planElapsed, 0)
      : Math.min(Math.max(completedBefore + (blockMs - remainingMs), 0), totalMs);
  return {
    elapsedMs: positionMs,
    totalMs,
    progressPermille: Math.min((positionMs / totalMs) * 1000, 1000)
  };
}

/**
 * True when the ride stands on its last block (`blockIndex + 1 >= blockCount`):
 * there is no next block to skip to, so `Next` is disabled and the screen /
 * shell never send `next_block` (operator report 2026-12-20: the core's
 * `NoNextBlock` refusal crashed the app with "there is no next block"). A
 * missing index or a zero count (a free ride) is not a last block.
 */
export function isLastBlock(dto: SessionStateDto | null | undefined): boolean {
  const index = dto?.blockIndex;
  const count = dto?.blockCount;
  if (typeof index !== "number" || typeof count !== "number") return false;
  return count > 0 && index + 1 >= count;
}

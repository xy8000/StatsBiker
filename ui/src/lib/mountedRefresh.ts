// Mounted screen refresh (issue 714).
//
// Settings.ts carries the reference poll pattern (issue 692): while a screen is
// mounted it re-reads its own DTO at >= 100 ms, one request in flight, a hidden
// document skips the tick, `unmount()` clears the timer and bumps the token so
// a late answer is dropped, an unchanged DTO causes no render and a failed
// poll is best effort (the last rendered values stand, no error state).
//
// Home, ChooseWorkout and PreRideCheck share this one implementation instead of
// repeating the pattern a third time.

/** Poll cadence for a mounted screen read (issue 714; >= 100 ms). */
export const MOUNTED_REFRESH_MS = 100;

/** Structural equality for DTOs read from the same command serialiser. */
export function sameJson(left: unknown, right: unknown): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

export interface MountedRefresh {
  /** Start the interval; the screen's own `load()` does the first read. */
  start(): void;
  /** Stop the interval and drop any answer still on its way. */
  stop(): void;
}

/**
 * One mounted poll over `read`: an unchanged answer (same JSON as `current()`)
 * never calls `apply`; a changed answer does. A failed read is ignored so the
 * last values stay on screen.
 */
export function createMountedRefresh<T>(
  read: () => Promise<T>,
  current: () => T | null,
  apply: (next: T) => void
): MountedRefresh {
  let timer: ReturnType<typeof setInterval> | null = null;
  let token = 0;
  let inFlight = false;

  const tick = (): void => {
    if (inFlight || document.hidden) return;
    const readToken = token;
    inFlight = true;
    read().then(
      (next) => {
        if (readToken !== token) return;
        inFlight = false;
        if (sameJson(current(), next)) return;
        apply(next);
      },
      () => {
        // Best effort: a failed poll leaves the last rendered values standing.
        if (readToken !== token) return;
        inFlight = false;
      }
    );
  };

  return {
    start(): void {
      if (timer !== null) return;
      timer = setInterval(tick, MOUNTED_REFRESH_MS);
    },
    stop(): void {
      if (timer !== null) {
        clearInterval(timer);
        timer = null;
      }
      token += 1;
      inFlight = false;
    }
  };
}

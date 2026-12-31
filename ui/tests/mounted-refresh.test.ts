// Unit tests for the shared mounted refresh helper (issue 714).

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createMountedRefresh, MOUNTED_REFRESH_MS } from "../src/lib/mountedRefresh";

const flush = async (turns = 10): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

describe("mounted refresh helper", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    delete (document as unknown as { hidden?: unknown }).hidden;
  });

  it("applies a changed answer and skips an unchanged one", async () => {
    let current: { ftpW: number } | null = { ftpW: 200 };
    let reads = 0;
    const applied: Array<{ ftpW: number }> = [];
    const refresh = createMountedRefresh(
      () => {
        reads += 1;
        return Promise.resolve({ ftpW: reads === 1 ? 200 : 245 });
      },
      () => current,
      (next) => {
        applied.push(next);
        current = next;
      }
    );
    refresh.start();
    refresh.start(); // idempotent while already started

    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(1);
    expect(applied).toEqual([]);

    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(2);
    expect(applied).toEqual([{ ftpW: 245 }]);

    refresh.stop();
    refresh.stop(); // idempotent after stop
  });

  it("skips a hidden window, keeps one read in flight and ignores a failed read", async () => {
    let current: { ftpW: number } | null = null;
    let reads = 0;
    let rejectNext = false;
    const deferred: { release: ((value: { ftpW: number }) => void) | null } = { release: null };
    const applied: Array<{ ftpW: number }> = [];
    const refresh = createMountedRefresh(
      () => {
        reads += 1;
        if (rejectNext) return Promise.reject(new Error("failed"));
        if (reads === 1) return Promise.resolve({ ftpW: 200 });
        return new Promise<{ ftpW: number }>((resolve) => {
          deferred.release = resolve;
        });
      },
      () => current,
      (next) => {
        applied.push(next);
        current = next;
      }
    );
    refresh.start();

    Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 2);
    await flush();
    expect(reads).toBe(0);

    delete (document as unknown as { hidden?: unknown }).hidden;
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(1);
    expect(applied).toEqual([{ ftpW: 200 }]);

    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(2);
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 2);
    await flush();
    expect(reads).toBe(2);
    deferred.release?.({ ftpW: 230 });
    await flush();
    expect(applied).toEqual([{ ftpW: 200 }, { ftpW: 230 }]);

    rejectNext = true;
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(3);
    expect(applied).toEqual([{ ftpW: 200 }, { ftpW: 230 }]);
    expect(current).toEqual({ ftpW: 230 });
    refresh.stop();
  });

  it("drops a late answer (resolve and failure) after stop and stops the timer", async () => {
    const firstDeferred: { release: ((value: { ftpW: number }) => void) | null } = {
      release: null
    };
    const lateDeferred: { reject: ((error: Error) => void) | null } = { reject: null };
    let reads = 0;
    const applied: Array<{ ftpW: number }> = [];
    const refresh = createMountedRefresh(
      () => {
        reads += 1;
        return new Promise<{ ftpW: number }>((resolve) => {
          firstDeferred.release = resolve;
        });
      },
      () => ({ ftpW: 200 }),
      (next) => applied.push(next)
    );
    refresh.start();
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(1);
    refresh.stop();
    firstDeferred.release?.({ ftpW: 245 });
    await flush();
    expect(applied).toEqual([]);

    const second = createMountedRefresh(
      () => {
        reads += 1;
        return new Promise<{ ftpW: number }>((_resolve, reject) => {
          lateDeferred.reject = reject;
        });
      },
      () => ({ ftpW: 200 }),
      (next) => applied.push(next)
    );
    second.start();
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(2);
    second.stop();
    lateDeferred.reject?.(new Error("late failure"));
    await flush();
    expect(applied).toEqual([]);

    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 3);
    await flush();
    expect(reads).toBe(2);
  });
});

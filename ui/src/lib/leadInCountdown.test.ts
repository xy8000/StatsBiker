// <sb-lead-in-countdown> — the one shared DSN-14 lead-in countdown (v0.1.7
// operator report 2026-12-20): the 04 Workout paused/resuming card mounts it
// DTO-driven, the free-ride start step mounts it self-running. DOM tests of
// the controlled props, the second-based countdown (5 … 1), the lit segments,
// the single completion event at t = 5 000 ms, the abort on disconnect and
// the prop guards.

import { afterEach, describe, expect, it, vi } from "vitest";
import {
  LeadInCountdown,
  LEAD_IN_COMPLETE,
  LEAD_IN_SEGMENTS,
  LEAD_IN_TICK_MS,
  leadInLit
} from "./leadInCountdown";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Mounted {
  host: HTMLDivElement;
  countdown: LeadInCountdown;
  completed: number;
}

function mountCountdown(): Mounted {
  document.body.replaceChildren();
  const host = document.createElement("div");
  document.body.append(host);
  const countdown = document.createElement("sb-lead-in-countdown") as LeadInCountdown;
  const state = { completed: 0 };
  host.addEventListener(LEAD_IN_COMPLETE, () => {
    state.completed += 1;
  });
  host.append(countdown);
  return {
    host,
    countdown,
    get completed(): number {
      return state.completed;
    }
  } as Mounted;
}

const caption = (countdown: LeadInCountdown): HTMLElement => {
  const element = countdown.querySelector<HTMLElement>(".sb-lead-in-countdown__caption");
  if (element === null) throw new Error("caption missing");
  return element;
};

const figure = (countdown: LeadInCountdown): HTMLElement => {
  const element = countdown.querySelector<HTMLElement>(".sb-lead-in-countdown__figure");
  if (element === null) throw new Error("figure missing");
  return element;
};

const context = (countdown: LeadInCountdown): HTMLElement => {
  const element = countdown.querySelector<HTMLElement>(".sb-lead-in-countdown__context");
  if (element === null) throw new Error("context missing");
  return element;
};

const track = (countdown: LeadInCountdown): HTMLElement => {
  const element = countdown.querySelector<HTMLElement>(".sb-lead-in-countdown__track");
  if (element === null) throw new Error("track missing");
  return element;
};

const litSegments = (countdown: LeadInCountdown): string[] =>
  [...countdown.querySelectorAll(".sb-lead-in-countdown__segment")].map(
    (segment) => segment.getAttribute("data-lit") ?? ""
  );

afterEach(() => {
  document.body.replaceChildren();
  vi.useRealTimers();
});

describe("leadInLit helper", () => {
  it("lights the first `seconds` of the segments and clamps both ends", () => {
    expect(LEAD_IN_SEGMENTS).toBe(5);
    expect(leadInLit(5)).toEqual([true, true, true, true, true]);
    expect(leadInLit(3)).toEqual([true, true, true, false, false]);
    expect(leadInLit(0)).toEqual([false, false, false, false, false]);
    expect(leadInLit(99)).toEqual([true, true, true, true, true]);
    expect(leadInLit(-4)).toEqual([false, false, false, false, false]);
    expect(leadInLit(2, 3)).toEqual([true, true, false]);
    expect(leadInLit(1, 0)).toEqual([true]);
  });
});

describe("<sb-lead-in-countdown> — controlled (DTO-driven) mode", () => {
  it("renders the caption, figure, context and the lit track from its props", async () => {
    const { countdown } = mountCountdown();
    countdown.applyProps({
      caption: "Resuming in",
      figure: "37:30",
      context: "Sweet Spot · interval 6 of 7",
      seconds: 3
    });
    await flush();

    expect(countdown.classList.contains("sb-lead-in-countdown")).toBe(true);
    expect(caption(countdown).hidden).toBe(false);
    expect(caption(countdown).textContent).toBe("Resuming in");
    expect(figure(countdown).hidden).toBe(false);
    expect(figure(countdown).textContent).toBe("37:30");
    expect(figure(countdown).getAttribute("aria-live")).toBe("polite");
    expect(context(countdown).hidden).toBe(false);
    expect(context(countdown).textContent).toBe("Sweet Spot · interval 6 of 7");
    expect(track(countdown).hidden).toBe(false);
    expect(litSegments(countdown)).toEqual(["true", "true", "true", "false", "false"]);
    expect(countdown.running).toBe(false);
    expect(countdown.getAttribute("data-running")).toBe("false");

    // The DTO wins: a poll changing the seconds relights the segments and the
    // figure stays frozen.
    countdown.seconds = 1;
    await flush();
    expect(litSegments(countdown)).toEqual(["true", "false", "false", "false", "false"]);
    expect(figure(countdown).textContent).toBe("37:30");

    // 0 seconds hides the track (the paused card's state).
    countdown.seconds = 0;
    await flush();
    expect(track(countdown).hidden).toBe(true);
    expect(litSegments(countdown)).toEqual(["false", "false", "false", "false", "false"]);
  });

  it("hides empty caption, figure and context and reflects its attributes", async () => {
    const { countdown } = mountCountdown();
    await flush();

    expect(caption(countdown).hidden).toBe(true);
    expect(figure(countdown).hidden).toBe(true);
    expect(context(countdown).hidden).toBe(true);
    expect(track(countdown).hidden).toBe(true);
    expect(litSegments(countdown)).toEqual(["false", "false", "false", "false", "false"]);

    countdown.setAttribute("caption", "ELAPSED");
    countdown.setAttribute("figure", "37:30");
    countdown.setAttribute("context", "10 min at 90 %");
    countdown.setAttribute("seconds", "4");
    await flush();
    expect(countdown.caption).toBe("ELAPSED");
    expect(countdown.figure).toBe("37:30");
    expect(countdown.context).toBe("10 min at 90 %");
    expect(countdown.seconds).toBe(4);
    expect(litSegments(countdown)).toEqual(["true", "true", "true", "true", "false"]);

    countdown.caption = null;
    countdown.figure = null;
    countdown.context = null;
    await flush();
    expect(caption(countdown).hidden).toBe(true);
    expect(figure(countdown).hidden).toBe(true);
    expect(context(countdown).hidden).toBe(true);
  });

  it("re-renders the track for a custom segment count and ignores invalid values", async () => {
    const { countdown } = mountCountdown();
    countdown.applyProps({ seconds: 2, segments: 3 });
    await flush();

    expect(countdown.segments).toBe(3);
    expect(countdown.querySelectorAll(".sb-lead-in-countdown__segment")).toHaveLength(3);
    expect(litSegments(countdown)).toEqual(["true", "true", "false"]);
    expect(track(countdown).style.getPropertyValue("grid-template-columns")).toBe(
      "repeat(3, minmax(0, 1fr))"
    );

    countdown.segments = 0;
    countdown.segments = -2;
    countdown.segments = "abc";
    countdown.segments = "   ";
    countdown.segments = null;
    expect(countdown.segments).toBe(3);
    countdown.segments = 3;
    expect(countdown.segments).toBe(3);
    countdown.segments = "4";
    await flush();
    expect(countdown.segments).toBe(4);
    expect(litSegments(countdown)).toEqual(["true", "true", "false", "false"]);

    // Seconds: non-numeric input falls back to 0 (not NaN), same value is a no-op.
    countdown.seconds = "nope";
    await flush();
    expect(countdown.seconds).toBe(0);
    countdown.seconds = 2;
    countdown.seconds = 2;
    await flush();
    expect(countdown.seconds).toBe(2);
  });

  it("toggles the surface variant without disturbing the controlled view", async () => {
    const { countdown } = mountCountdown();
    expect(countdown.surface).toBe(false);
    countdown.surface = true;
    expect(countdown.surface).toBe(true);
    expect(countdown.hasAttribute("surface")).toBe(true);
    countdown.surface = "true";
    expect(countdown.surface).toBe(true);
    countdown.setAttribute("surface", "");
    countdown.surface = false;
    expect(countdown.surface).toBe(false);
    expect(countdown.hasAttribute("surface")).toBe(false);
    // Prop guards: null text renders nothing, repeated values early-return.
    countdown.caption = null;
    countdown.figure = null;
    countdown.context = null;
    await flush();
    expect(countdown.caption).toBe("");
    expect(countdown.figure).toBe("");
    expect(countdown.context).toBe("");
  });

  it("toggles the opt-in centered flag and reflects the boolean attribute", async () => {
    const { countdown } = mountCountdown();
    countdown.applyProps({ caption: "Starting in", seconds: 5 });
    await flush();
    expect(countdown.centered).toBe(false);
    expect(countdown.hasAttribute("centered")).toBe(false);

    countdown.centered = true;
    await flush();
    expect(countdown.centered).toBe(true);
    expect(countdown.hasAttribute("centered")).toBe(true);
    // Setting an equal value again is a no-op; string spellings are accepted.
    countdown.centered = true;
    countdown.centered = "";
    countdown.centered = "true";
    await flush();
    expect(countdown.centered).toBe(true);
    expect(caption(countdown).textContent).toBe("Starting in");

    // An attribute write bridges back to the property (boolean presence).
    countdown.removeAttribute("centered");
    await flush();
    expect(countdown.centered).toBe(false);
    countdown.setAttribute("centered", "");
    await flush();
    expect(countdown.centered).toBe(true);
    countdown.centered = false;
    await flush();
    expect(countdown.centered).toBe(false);
    expect(countdown.hasAttribute("centered")).toBe(false);
  });
});

describe("<sb-lead-in-countdown> — self-running mode", () => {
  it("refuses to start unless self-running, and starts once while running", async () => {
    vi.useFakeTimers();
    const { countdown } = mountCountdown();
    countdown.seconds = 5;
    countdown.start();
    expect(countdown.running).toBe(false);

    countdown.selfRunning = true;
    expect(countdown.selfRunning).toBe(true);
    expect(countdown.hasAttribute("self-running")).toBe(true);
    countdown.start();
    await flush();
    expect(countdown.running).toBe(true);
    expect(countdown.getAttribute("data-running")).toBe("true");
    expect(countdown.seconds).toBe(5);
    expect(figure(countdown).textContent).toBe("5");
    expect(litSegments(countdown)).toEqual(["true", "true", "true", "true", "true"]);

    // A second start while running does not restart the timer.
    await vi.advanceTimersByTimeAsync(2000);
    await flush();
    countdown.start();
    await flush();
    expect(countdown.seconds).toBe(3);
  });

  it("counts 5 … 1 and emits the completion exactly once at t = 5 000 ms", async () => {
    vi.useFakeTimers();
    const mounted = mountCountdown();
    const { countdown } = mounted;
    countdown.applyProps({ caption: "Starting in", seconds: 5, selfRunning: true, surface: true });
    await flush();
    expect(countdown.seconds).toBe(5);
    expect(caption(countdown).textContent).toBe("Starting in");

    countdown.start();
    await flush();
    expect(figure(countdown).textContent).toBe("5");
    expect(litSegments(countdown)).toEqual(["true", "true", "true", "true", "true"]);

    // 999 ms stays on 5; the next millisecond drops to 4.
    await vi.advanceTimersByTimeAsync(999);
    await flush();
    expect(figure(countdown).textContent).toBe("5");
    expect(mounted.completed).toBe(0);

    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(figure(countdown).textContent).toBe("4");
    expect(litSegments(countdown)).toEqual(["true", "true", "true", "true", "false"]);

    for (const seconds of [3, 2, 1] as const) {
      await vi.advanceTimersByTimeAsync(1000);
      await flush();
      expect(figure(countdown).textContent).toBe(String(seconds));
      expect(countdown.seconds).toBe(seconds);
    }
    expect(litSegments(countdown)).toEqual(["true", "false", "false", "false", "false"]);

    // 4 999 ms is still one millisecond short: no completion yet.
    await vi.advanceTimersByTimeAsync(999);
    await flush();
    expect(mounted.completed).toBe(0);
    expect(countdown.running).toBe(true);

    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(mounted.completed).toBe(1);
    expect(countdown.running).toBe(false);
    expect(countdown.getAttribute("data-running")).toBe("false");

    // The timer is gone: later seconds emit nothing more.
    await vi.advanceTimersByTimeAsync(10_000);
    await flush();
    expect(mounted.completed).toBe(1);
  });

  it("uses the configured seconds as the starting figure and falls back to the segments", async () => {
    vi.useFakeTimers();
    const three = mountCountdown();
    three.countdown.applyProps({ seconds: 3, selfRunning: true });
    await flush();
    three.countdown.start();
    await flush();
    expect(three.countdown.seconds).toBe(3);
    await vi.advanceTimersByTimeAsync(2000);
    await flush();
    expect(three.countdown.seconds).toBe(1);
    await vi.advanceTimersByTimeAsync(1000);
    await flush();
    expect(three.completed).toBe(1);

    const fallback = mountCountdown();
    fallback.countdown.applyProps({ segments: 2, selfRunning: true });
    await flush();
    fallback.countdown.start();
    await flush();
    expect(fallback.countdown.seconds).toBe(2);
  });

  it("stops on disconnect, resets the figure and never completes late", async () => {
    vi.useFakeTimers();
    const mounted = mountCountdown();
    const { countdown } = mounted;
    countdown.applyProps({ seconds: 5, selfRunning: true });
    await flush();
    countdown.start();
    await vi.advanceTimersByTimeAsync(2000);
    await flush();
    expect(countdown.seconds).toBe(3);

    countdown.remove();
    await flush();
    expect(countdown.running).toBe(false);
    expect(countdown.seconds).toBe(5);
    expect(figure(countdown).textContent).toBe("5");
    expect(litSegments(countdown)).toEqual(["true", "true", "true", "true", "true"]);

    await vi.advanceTimersByTimeAsync(10_000);
    await flush();
    expect(mounted.completed).toBe(0);
  });

  it("stop() resets a running countdown and is a no-op when idle", async () => {
    vi.useFakeTimers();
    const mounted = mountCountdown();
    const { countdown } = mounted;
    countdown.applyProps({ seconds: 5, selfRunning: true });
    await flush();
    // Idle stop: nothing to reset.
    countdown.stop();
    expect(countdown.running).toBe(false);

    countdown.start();
    await vi.advanceTimersByTimeAsync(1500);
    await flush();
    expect(countdown.seconds).toBe(4);
    countdown.stop();
    await flush();
    expect(countdown.running).toBe(false);
    expect(countdown.seconds).toBe(5);
    await vi.advanceTimersByTimeAsync(10_000);
    await flush();
    expect(mounted.completed).toBe(0);
  });

  it("turning self-running off aborts the running countdown and reflects the boolean", async () => {
    vi.useFakeTimers();
    const mounted = mountCountdown();
    const { countdown } = mounted;
    countdown.selfRunning = "true";
    expect(countdown.selfRunning).toBe(true);
    countdown.selfRunning = "";
    expect(countdown.selfRunning).toBe(true);
    countdown.seconds = 5;
    await flush();
    // Start from the attribute spelling too.
    countdown.selfRunning = true;
    countdown.start();
    await vi.advanceTimersByTimeAsync(1000);
    await flush();
    countdown.selfRunning = false;
    expect(countdown.selfRunning).toBe(false);
    expect(countdown.running).toBe(false);
    await vi.advanceTimersByTimeAsync(10_000);
    await flush();
    expect(mounted.completed).toBe(0);
  });

  it("carries the tick constant the app's 100 ms cadence expects", () => {
    expect(LEAD_IN_TICK_MS).toBe(100);
  });

  it("leaves an already registered custom element definition alone on a re-evaluation", async () => {
    vi.resetModules();
    const again = await import("./leadInCountdown");
    expect(again.LEAD_IN_SEGMENTS).toBe(LEAD_IN_SEGMENTS);
    expect(customElements.get("sb-lead-in-countdown")).toBe(LeadInCountdown);
  });
});

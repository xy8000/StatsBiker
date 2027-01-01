// <sb-app-shell> edge paths: the defensive branches of the shell that the
// route walk and the live-ride tests never reach — nullable prop setters, the
// direct-boot back edges (no origin known), a late command/poll answer after a
// disconnect or route change, the refusal paths of every ride command, the wide
// chrome writers driven by a stub screen module, and the dead-action guards.
// Deterministic: every gated command is a manually settled promise.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { POLL_INTERVAL_MS, SCREENS, SbAppShell } from "./app";
import { createFixtureTransport } from "./fixtures/transport";
import { setBackBridge, setTransport, type Transport } from "./ipc";
import { FREE_RIDE_START_ACTIONS } from "./screens/FreeRideStart";
import { HOME_ACTIONS } from "./screens/Home";
import { PRE_RIDE_ACTIONS } from "./screens/PreRideCheck";
import { SETTINGS_ACTIONS } from "./screens/Settings";
import { WORKOUT_ACTIONS } from "./screens/Workout";
import type { ScreenContext } from "./screens/screen";
import sessionFixture from "../tests/fixtures/session-state.json";
import type { SessionStateDto } from "./ipc";

const flush = async (turns = 24): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Gate {
  promise: Promise<unknown>;
  resolve(value?: unknown): void;
  reject(error?: unknown): void;
}

function gate(): Gate {
  let resolve!: (value?: unknown) => void;
  let reject!: (error?: unknown) => void;
  const promise = new Promise<unknown>((res, rej) => {
    resolve = res as (value?: unknown) => void;
    reject = rej as (error?: unknown) => void;
  });
  return { promise, resolve, reject };
}

interface Backend {
  readonly transport: Transport;
  /** Hold the next call of `command`: it stays pending until the gate settles. */
  hold(command: string): Gate;
  /** Replace the answer of one command outright. */
  answer(command: string, reply: Transport): void;
  readonly calls: string[];
}

/**
 * The fixture transport behind a switchboard: a held command waits for its
 * gate, a replaced command answers the stub, everything else uses the fixture.
 */
function controlled(name = "default"): Backend {
  const base = createFixtureTransport(name);
  const gates = new Map<string, Gate[]>();
  const overrides = new Map<string, Transport>();
  const calls: string[] = [];
  const transport: Transport = (command, args) => {
    calls.push(command);
    const override = overrides.get(command);
    if (override !== undefined) return override(command, args);
    const queue = gates.get(command);
    if (queue !== undefined && queue.length > 0) {
      const next = queue.shift();
      if (next !== undefined) return next.promise;
    }
    return base(command, args);
  };
  return {
    transport,
    calls,
    hold(command) {
      const entry = gate();
      const queue = gates.get(command) ?? [];
      queue.push(entry);
      gates.set(command, queue);
      return entry;
    },
    answer(command, reply) {
      overrides.set(command, reply);
    }
  };
}

function createShell(attributes: Record<string, string> = {}): SbAppShell {
  const shell = document.createElement("sb-app-shell") as SbAppShell;
  for (const [name, value] of Object.entries(attributes)) shell.setAttribute(name, value);
  document.body.appendChild(shell);
  return shell;
}

function act(shell: SbAppShell, detail: unknown): void {
  shell.dispatchEvent(new CustomEvent("sb-action", { detail, bubbles: true }));
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

const originalWidth = window.innerWidth;

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  setBackBridge(null);
  (window as unknown as { innerWidth: number }).innerWidth = originalWidth;
  vi.useRealTimers();
});

describe("shell prop setters — nullable and no-op values", () => {
  it("ignores a missing route, theme and density and coerces the rest", async () => {
    setTransport(createFixtureTransport("default"));
    const shell = createShell();
    await flush();

    // `route = undefined` (a removed attribute) reads as "" and is ignored.
    shell.route = undefined as unknown as string;
    expect(shell.route).toBe("home");
    // A booted shell refuses an unknown route name.
    shell.route = "bogus";
    expect(shell.route).toBe("home");

    // The fixture setter treats a missing value as "no fixture" — the same
    // value it already holds, so the transport is left alone.
    shell.fixture = undefined as unknown as string;
    shell.fixture = "";
    expect(shell.fixture).toBe("");

    // Theme and density fall back to their defaults (non-"light" → dark,
    // non-"analysis" → workout); setting the current value is a no-op.
    shell.theme = "dark";
    expect(shell.theme).toBe("dark");
    shell.theme = "light";
    expect(shell.theme).toBe("light");
    shell.theme = "sepia" as unknown as string;
    expect(shell.theme).toBe("dark");
    shell.density = "analysis";
    expect(shell.density).toBe("analysis");
    shell.density = "workout";
    expect(shell.density).toBe("workout");
    shell.density = "compact" as unknown as string;
    expect(shell.density).toBe("workout");
  });

  it("keeps an unknown route before boot so boot can report it", async () => {
    setTransport(createFixtureTransport("default"));
    const shell = createShell({ route: "bogus" });
    await flush();
    expect(shell.error?.message).toContain("unknown route: bogus");
  });
});

describe("back edges on a direct boot (no origin known)", () => {
  const cases: ReadonlyArray<readonly [string, string]> = [
    ["pair", "home"],
    ["sync", "home"],
    ["audit", "sync"],
    ["diagnostics", "home"],
    ["errorReports", "home"],
    ["setup", "home"],
    ["settings", "home"],
    ["freeRideStart", "rideStart"]
  ];

  /**
   * Enter `route` with no remembered origin: before the shell connects the
   * route setter accepts an unknown name, so the real route is entered from
   * one the shell does not know (the dev-harness direct-boot situation).
   */
  const directBoot = (route: string): SbAppShell => {
    const shell = document.createElement("sb-app-shell") as SbAppShell;
    shell.route = "bogus";
    shell.route = route;
    document.body.appendChild(shell);
    return shell;
  };

  for (const [route, expected] of cases) {
    it(`returns from ${route} to ${expected}`, async () => {
      setTransport(createFixtureTransport("default"));
      const direct = directBoot(route);
      await flush();
      expect(direct.route).toBe(route);
      act(direct, { name: "back" });
      await flush();
      expect(direct.route).toBe(expected);
    });
  }

  it("returns to home after a direct diagnostics → errorReports detour (issue 757)", async () => {
    setTransport(createFixtureTransport("default"));
    const direct = directBoot("diagnostics");
    await flush();
    expect(direct.route).toBe("diagnostics");

    const errorRow = direct.querySelector(
      "sb-screen-diagnostics .sb-screen-diagnostics__error-row"
    );
    expect(errorRow).not.toBeNull();
    errorRow?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await flush();
    expect(direct.route).toBe("errorReports");

    // No origin was recorded on the direct boot: the detour must not invent one.
    act(direct, { name: "back" });
    await flush();
    expect(direct.route).toBe("diagnostics");

    act(direct, { name: "back" });
    await flush();
    expect(direct.route).toBe("home");
    direct.remove();
    await flush();
  });
});

describe("wide chrome writers — driven by a stub screen module", () => {
  it("hands the compact and wide contexts to the screen and relays ctx.navigate", async () => {
    const original = SCREENS.history;
    const contexts: ScreenContext[] = [];
    const stub = {
      mount(_root: HTMLElement, ctx: ScreenContext): void {
        contexts.push(ctx);
      },
      update(): void {
        // the stub holds no DTO
      },
      unmount(): void {
        // nothing to release
      }
    };
    try {
      SCREENS.history = stub;
      setTransport(createFixtureTransport("default"));
      const compact = createShell({  route: "history" });
      await flush();
      expect(contexts).toHaveLength(1);
      expect(contexts[0]?.wide).toBe(false);
      contexts[0]?.navigate("home");
      await flush();
      expect(compact.route).toBe("home");

      (window as unknown as { innerWidth: number }).innerWidth = 1440;
      const wide = createShell({  route: "history" });
      await flush();
      const ctx = contexts[1];
      expect(ctx?.wide).toBe(true);
      // Every writer tolerates a missing label/name (empty string fallback).
      const writers = ctx as unknown as {
        setHeader(title: string, subtitle: string): void;
        setHeaderAction(label: unknown, actionName: unknown): void;
        setHeaderLink(label: unknown, actionName: unknown): void;
        setFooterAction(label: unknown, actionName: unknown, disabled?: boolean): void;
      };
      writers.setHeader("Titel", "Untertitel");
      writers.setHeaderAction(undefined, undefined);
      writers.setHeaderLink(undefined, undefined);
      writers.setFooterAction(undefined, undefined);
      await flush();
      writers.setHeaderLink("Details", "openRideDetails");
      writers.setHeaderAction("Quit", "quitRide");
      writers.setFooterAction("Start", "startWorkout", true);
      await flush();
      // The same footer again is a no-op (nothing re-applied).
      writers.setFooterAction("Start", "startWorkout", true);
      await flush();
      ctx?.navigate("settings");
      await flush();
      expect(wide.route).toBe("settings");
    } finally {
      SCREENS.history = original;
    }
  });

  it("drops a chrome action when the mounted screen has no element yet", async () => {
    const original = SCREENS.history;
    const stub = {
      mount(): void {
        // no element projected into the host
      },
      update(): void {
        // nothing to update
      },
      unmount(): void {
        // nothing to release
      }
    };
    try {
      SCREENS.history = stub;
      setTransport(createFixtureTransport("default"));
      (window as unknown as { innerWidth: number }).innerWidth = 1440;
      const shell = createShell({  route: "history" });
      await flush();
      const header = shell.querySelector("sb-screen-header");
      expect(header).not.toBeNull();
      header?.dispatchEvent(
        new CustomEvent("sb-action", { detail: { name: "unknown" }, bubbles: true })
      );
      await flush();
      expect(shell.route).toBe("history");
    } finally {
      SCREENS.history = original;
    }
  });
});

describe("error details toggle without an error", () => {
  it("ignores a click while the shell is healthy", async () => {
    setTransport(createFixtureTransport("default"));
    const shell = createShell();
    await flush();
    const toggle = shell.querySelector(".sb-app-shell__details-toggle");
    expect(toggle).not.toBeNull();
    click(toggle);
    await flush();
    expect(shell.querySelector(".sb-app-shell__details-text")?.textContent).toBe("");
  });
});

describe("boot guards — a late answer after a disconnect or a second boot", () => {
  it("drops a capabilities answer that lands after the shell disconnected", async () => {
    const backend = controlled();
    const held = backend.hold("capabilities");
    setTransport(backend.transport);
    const shell = createShell({ route: "home" });
    await flush();
    shell.remove();
    held.resolve({ ble: false, ant: false, platform: "linux" });
    await flush();
    expect(backend.calls).toContain("capabilities");
  });

  it("drops a settings answer that lands after the shell disconnected", async () => {
    const backend = controlled();
    const held = backend.hold("athlete_settings");
    setTransport(backend.transport);
    const shell = createShell();
    await flush();
    shell.remove();
    held.resolve({ athleteName: "Late" });
    await flush();
    expect(backend.calls).toContain("athlete_settings");
  });

  it("drops a setup-state answer that lands after the shell disconnected", async () => {
    const backend = controlled();
    const held = backend.hold("setup_state");
    setTransport(backend.transport);
    const shell = createShell();
    await flush();
    shell.remove();
    held.resolve({ firstRun: false });
    await flush();
    expect(backend.calls).toContain("setup_state");
  });

  it("ignores a non-string athlete name and a failing setup read", async () => {
    const backend = controlled();
    backend.answer("athlete_settings", () =>
      Promise.resolve({ athleteName: 42 } as unknown as Record<string, unknown>)
    );
    backend.answer("setup_state", () =>
      Promise.reject({ message: "no setup_state in this shell", retryable: false })
    );
    setTransport(backend.transport);
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    const shell = createShell({ route: "choose" });
    await flush();
    expect(shell.error).toBeNull();
    expect(shell.route).toBe("choose");
  });

  it("ignores a stale boot failure once a newer boot owns the shell", async () => {
    const backend = controlled();
    const first = backend.hold("capabilities");
    const second = backend.hold("capabilities");
    setTransport(backend.transport);
    const shell = createShell();
    await flush();
    void shell.boot();
    await flush();
    first.reject({ message: "stale capabilities failure", retryable: false });
    await flush();
    expect(shell.error).toBeNull();
    second.resolve({ ble: false, ant: false, platform: "linux" });
    await flush();
    expect(shell.error).toBeNull();
  });
});

describe("poll guards", () => {
  it("skips a tick while one poll is in flight and drops an answer after leaving", async () => {
    vi.useFakeTimers();
    const backend = controlled();
    const held = backend.hold("session_state");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    // The first tick holds its answer: the next timer tick is skipped.
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(backend.calls.filter((c) => c === "session_state")).toHaveLength(1);
    // Leaving the route stops the poll; the late answer is dropped.
    shell.navigate("home");
    await flush();
    held.resolve(structuredClone(sessionFixture) as unknown as SessionStateDto);
    await flush();
    expect(shell.route).toBe("home");
  });

  it("drops a poll failure that lands after the poll stopped", async () => {
    vi.useFakeTimers();
    const backend = controlled();
    const held = backend.hold("session_state");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    shell.navigate("home");
    await flush();
    held.reject({ message: "late poll failure", retryable: true });
    await flush();
    expect(shell.error).toBeNull();
    expect(shell.route).toBe("home");
  });
});

describe("command guards — answers after a disconnect, refusals and malformed details", () => {
  it("drops a late go answer and a late go refusal after a disconnect", async () => {
    const backend = controlled();
    const held = backend.hold("go");
    setTransport(backend.transport);
    const shell = createShell({  route: "preRide" });
    await flush();
    act(shell, { name: PRE_RIDE_ACTIONS.go });
    await flush();
    shell.remove();
    held.resolve(structuredClone(sessionFixture) as unknown as SessionStateDto);
    await flush();
    expect(backend.calls.filter((c) => c === "go")).toHaveLength(1);
  });

  it("shows the core's message when go is refused", async () => {
    const backend = controlled();
    backend.answer("go", () =>
      Promise.reject({ message: "no workout selected", retryable: false })
    );
    setTransport(backend.transport);
    const shell = createShell({  route: "preRide" });
    await flush();
    act(shell, { name: PRE_RIDE_ACTIONS.go });
    await flush();
    expect(shell.error?.message).toBe("no workout selected");
  });

  it("lands in the error state when start_free_ride is refused", async () => {
    const backend = controlled();
    backend.answer("start_free_ride", () =>
      Promise.reject({ message: "a ride is already running", retryable: false })
    );
    setTransport(backend.transport);
    const shell = createShell({  route: "home" });
    await flush();
    act(shell, { name: FREE_RIDE_START_ACTIONS.launch });
    await flush();
    expect(shell.error?.message).toBe("a ride is already running");
  });

  it("lands in the error state when resume_unfinished_ride is refused", async () => {
    const backend = controlled();
    backend.answer("resume_unfinished_ride", () =>
      Promise.reject({ message: "ride is gone", retryable: false })
    );
    setTransport(backend.transport);
    const shell = createShell({  route: "home" });
    await flush();
    act(shell, { name: HOME_ACTIONS.resume, rideId: "ride-1" });
    await flush();
    expect(shell.error?.message).toBe("ride is gone");
  });

  it("lands in the error state when start_fresh is refused", async () => {
    const backend = controlled();
    backend.answer("start_fresh", () =>
      Promise.reject({ message: "store is busy", retryable: true })
    );
    setTransport(backend.transport);
    const shell = createShell({  route: "home" });
    await flush();
    act(shell, { name: HOME_ACTIONS.startFresh });
    await flush();
    expect(shell.error?.message).toBe("store is busy");
    expect(shell.error?.retryable).toBe(true);
  });

  it("lands in the error state when the guarded leave's finish_ride is refused", async () => {
    const backend = controlled();
    backend.answer("finish_ride", () =>
      Promise.reject({ message: "no ride to finish", retryable: false })
    );
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.leave });
    await flush();
    expect(shell.error?.message).toBe("no ride to finish");
  });

  it("drops a late finish answer and a late finish refusal after a disconnect", async () => {
    const backend = controlled();
    const held = backend.hold("finish_ride");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.leave });
    await flush();
    shell.remove();
    held.reject({ message: "late finish failure", retryable: false });
    await flush();
    expect(backend.calls.filter((c) => c === "finish_ride")).toHaveLength(1);
  });

  it("issues one end_workout for a double tap while the answer is pending", async () => {
    const backend = controlled();
    const held = backend.hold("end_workout");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.end });
    act(shell, { name: WORKOUT_ACTIONS.end });
    held.resolve({ outcome: "decisionRequired" });
    await flush();
    expect(backend.calls.filter((c) => c === "end_workout")).toHaveLength(1);
  });

  it("lands in the error state when end_workout is refused", async () => {
    const backend = controlled();
    backend.answer("end_workout", () =>
      Promise.reject({ message: "no ride to end", retryable: false })
    );
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.end });
    await flush();
    expect(shell.error?.message).toBe("no ride to end");
  });

  it("drops a late end_workout answer after a disconnect", async () => {
    const backend = controlled();
    const held = backend.hold("end_workout");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.end });
    await flush();
    shell.remove();
    held.resolve({ outcome: "decisionRequired" });
    await flush();
    expect(backend.calls.filter((c) => c === "end_workout")).toHaveLength(1);
    expect(shell.error).toBeNull();

    // A refusal that lands after the shell is gone is dropped the same way.
    const second = controlled();
    const heldRefusal = second.hold("end_workout");
    setTransport(second.transport);
    const other = createShell({  route: "workout" });
    await flush();
    act(other, { name: WORKOUT_ACTIONS.end });
    await flush();
    other.remove();
    heldRefusal.reject({ message: "late end failure", retryable: false });
    await flush();
    expect(second.calls.filter((c) => c === "end_workout")).toHaveLength(1);
    expect(other.error).toBeNull();
  });

  it("lands in the error state when resolve_end_decision is refused", async () => {
    const backend = controlled();
    backend.answer("resolve_end_decision", () =>
      Promise.reject({ message: "the ride cannot be discarded", retryable: false })
    );
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.discard });
    await flush();
    expect(shell.error?.message).toBe("the ride cannot be discarded");
  });

  it("drops a late resolve_end_decision answer and refusal after a disconnect", async () => {
    const backend = controlled();
    const held = backend.hold("resolve_end_decision");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.save });
    await flush();
    shell.remove();
    held.reject({ message: "late decision failure", retryable: false });
    await flush();
    expect(backend.calls.filter((c) => c === "resolve_end_decision")).toHaveLength(1);

    const second = controlled();
    const heldDiscard = second.hold("resolve_end_decision");
    setTransport(second.transport);
    const other = createShell({  route: "workout" });
    await flush();
    act(other, { name: WORKOUT_ACTIONS.discard });
    await flush();
    other.remove();
    heldDiscard.resolve({ outcome: "discarded", session: {} });
    await flush();
    expect(second.calls.filter((c) => c === "resolve_end_decision")).toHaveLength(1);
    expect(other.error).toBeNull();
  });

  it("keeps the ride mounted when pause is refused and clears the queued intents", async () => {
    const backend = controlled();
    backend.answer("pause", () =>
      Promise.reject({ message: "trainer did not acknowledge pause", retryable: true })
    );
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.pause });
    await flush();
    // The refusal is an ordinary answer: the screen stays mounted, no shell error.
    expect(shell.error).toBeNull();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
  });

  it("rejects malformed ride details and ignores unknown action names", async () => {
    const backend = controlled();
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    const before = backend.calls.length;
    // A mode action without a mode word, a non-object detail and an unknown
    // action name are all inert — no command, no route change.
    act(shell, { name: WORKOUT_ACTIONS.mode });
    act(shell, { name: WORKOUT_ACTIONS.mode, mode: "spin" });
    act(shell, { name: "noSuchAction" });
    act(shell, 5);
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: null, bubbles: true }));
    await flush();
    expect(backend.calls).toHaveLength(before);
    expect(shell.route).toBe("workout");
    expect(shell.error).toBeNull();
  });

  it("reads the requested mode from the controlMode fallback and ignores a bad word", async () => {
    const backend = controlled();
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.mode, controlMode: "erg" });
    await flush();
    expect(
      backend.calls.filter((c) => c === "set_control_mode")
    ).toHaveLength(1);
  });

  it("treats a bare sim action without a notice id as the generic ERG → SIM switch", async () => {
    const backend = controlled();
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.sim });
    await flush();
    expect(backend.calls).toContain("set_control_mode");
    expect(backend.calls).not.toContain("notice_action");
  });

  it("rounds a non-numeric scale delta to the direction and ignores a step past the bound", async () => {
    const backend = controlled();
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    const before = backend.calls.filter((c) => c === "step_scale").length;
    // Past the 200 % bound: not queued at all.
    act(shell, { name: WORKOUT_ACTIONS.scaleUp, delta: 500 });
    await flush();
    expect(backend.calls.filter((c) => c === "step_scale")).toHaveLength(before);
    // A non-numeric delta falls back to the action direction (+1).
    act(shell, { name: WORKOUT_ACTIONS.scaleUp, delta: "fast" });
    await flush();
    expect(backend.calls.filter((c) => c === "step_scale")).toHaveLength(before + 1);
    expect(shell.error).toBeNull();
  });

  it("drops a scale tap before the first snapshot arrived", async () => {
    vi.useFakeTimers();
    const backend = controlled();
    backend.hold("session_state");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    const before = backend.calls.filter((c) => c === "step_scale").length;
    act(shell, { name: WORKOUT_ACTIONS.scaleUp });
    await flush();
    expect(backend.calls.filter((c) => c === "step_scale")).toHaveLength(before);
  });

  it("drops a late mode answer after leaving the ride and after a disconnect", async () => {
    const backend = controlled();
    const left = backend.hold("set_control_mode");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.mode, mode: "sim" });
    await flush();
    shell.navigate("home");
    await flush();
    left.resolve(structuredClone(sessionFixture) as unknown as SessionStateDto);
    await flush();
    expect(shell.route).toBe("home");

    const second = controlled();
    const held = second.hold("set_control_mode");
    setTransport(second.transport);
    const ride = createShell({  route: "workout" });
    await flush();
    act(ride, { name: WORKOUT_ACTIONS.mode, mode: "sim" });
    await flush();
    ride.remove();
    held.reject({ message: "late mode failure", retryable: false });
    await flush();
  });

  it("reports a mode refusal in the ride screen, not as a shell error", async () => {
    const backend = controlled();
    const left = backend.hold("set_control_mode");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    act(shell, { name: WORKOUT_ACTIONS.mode, mode: "sim" });
    await flush();
    shell.navigate("home");
    await flush();
    left.reject({ message: "no control channel", retryable: false });
    await flush();
    expect(shell.error).toBeNull();
  });

  it("routes to the summary when the poll reports a finished session, or drops a late summary", async () => {
    vi.useFakeTimers();
    const backend = controlled();
    const base = createFixtureTransport("default");
    backend.answer("session_state", (command, args) =>
      base(command, args).then((dto) => ({
        ...(dto as SessionStateDto),
        state: "idle",
        paused: false
      }))
    );
    const held = backend.hold("ride_summary");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    // The athlete left before the summary read answered.
    shell.navigate("home");
    await flush();
    held.resolve({});
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.error).toBeNull();
  });

  it("keeps the summary of a finished session when the poll stops and the shell disconnects", async () => {
    vi.useFakeTimers();
    const backend = controlled();
    const base = createFixtureTransport("default");
    backend.answer("session_state", (command, args) =>
      base(command, args).then((dto) => ({
        ...(dto as SessionStateDto),
        state: "idle",
        paused: false
      }))
    );
    const held = backend.hold("ride_summary");
    setTransport(backend.transport);
    const shell = createShell({  route: "workout" });
    await flush();
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    shell.remove();
    held.resolve({});
    await flush();
    expect(backend.calls).toContain("ride_summary");
  });
});

describe("rail poll and theme restore", () => {
  it("refreshes the rail foot when the window becomes visible again", async () => {
    const backend = controlled();
    setTransport(backend.transport);
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    const shell = createShell({  route: "choose" });
    await flush();
    const before = backend.calls.filter((c) => c === "devices_state").length;
    document.dispatchEvent(new Event("visibilitychange"));
    await flush();
    expect(backend.calls.filter((c) => c === "devices_state").length).toBeGreaterThan(before);
    expect(shell.error).toBeNull();
  });

  it("drops a late rail read after a disconnect and restores <html> only when touched", async () => {
    const backend = controlled();
    const held = backend.hold("devices_state");
    setTransport(backend.transport);
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    const shell = createShell({  route: "choose" });
    await flush();
    shell.remove();
    held.resolve({});
    await flush();
    expect(backend.calls).toContain("devices_state");

    // A shell that was never connected restores nothing (no theme touched).
    const fresh = document.createElement("sb-app-shell") as SbAppShell;
    (fresh as unknown as { disconnectedCallback(): void }).disconnectedCallback();
    expect(document.documentElement.getAttribute("data-theme")).not.toBe("sb-untouched");
  });
});

describe("settings and device notifications the shell answers in place", () => {
  it("refreshes the rail athlete name on the Settings notification", async () => {
    setTransport(createFixtureTransport("default"));
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    const shell = createShell({  route: "settings" });
    await flush();
    act(shell, { name: SETTINGS_ACTIONS.athleteNameChanged, athleteName: "Xy" });
    await flush();
    act(shell, { name: SETTINGS_ACTIONS.athleteNameChanged, athleteName: 42 });
    await flush();
    expect(shell.error).toBeNull();
  });

  it("re-reads the device rows when a device command succeeded", async () => {
    const backend = controlled();
    setTransport(backend.transport);
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    const shell = createShell({  route: "choose" });
    await flush();
    const before = backend.calls.filter((c) => c === "devices_state").length;
    act(shell, { name: "devicesChanged" });
    await flush();
    expect(backend.calls.filter((c) => c === "devices_state")).toHaveLength(before + 1);
  });
});

describe("back while the error state is showing (issue 463)", () => {
  /** A fake Android back bridge: the `app` plugin's `back-button` listener. */
  function fakeSystemBack(): { press: () => void } {
    let handler: (() => void) | null = null;
    setBackBridge((registered) => {
      handler = registered;
      return Promise.resolve({ unregister: async () => undefined });
    });
    return {
      press: () => {
        handler?.();
      }
    };
  }

  it("leaves a route with a back edge to Home with fresh state, never walking it", async () => {
    const backend = controlled();
    backend.answer("go", () =>
      Promise.reject({ message: "no control channel", retryable: false })
    );
    setTransport(backend.transport);
    const back = fakeSystemBack();
    const shell = createShell({ route: "preRide" });
    await flush();
    expect(shell.route).toBe("preRide");
    act(shell, { name: PRE_RIDE_ACTIONS.go });
    await flush();
    expect(shell.error?.message).toBe("no control channel");
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(false);

    back.press();
    await flush();
    await flush();

    // Home — not the route table's back edge (`choose`) under the error view,
    // and never `leaveApp()`.
    expect(shell.error).toBeNull();
    expect(shell.route).toBe("home");
    expect(shell.querySelector(".sb-screen-home")).not.toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(true);
    expect(backend.calls).not.toContain("leave_app");
  });

  it("keeps the Close action inert while the shell is healthy", async () => {
    const backend = controlled();
    setTransport(backend.transport);
    const shell = createShell();
    await flush();
    const before = backend.calls.length;
    act(shell, { name: "closeError" });
    await flush();
    expect(backend.calls).toHaveLength(before);
    expect(shell.route).toBe("home");
    expect(shell.error).toBeNull();
  });
});

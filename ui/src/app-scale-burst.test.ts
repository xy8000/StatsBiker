// <sb-app-shell> scale-burst tests (review 280, D1–D3): a tap that lands while
// a ride command is in flight is never dropped. Five fast `−` taps send five
// `step_scale(-1)` calls in order, one at a time, paint 95 % at once, and end
// at 95 % with the ride mounted; the bound and the paused state emit nothing;
// a refusal falls back to the DTO, keeps the ride mounted and names the cause;
// pause/next wait in the same FIFO behind the scale taps.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import chooseFixture from "../tests/fixtures/choose-workout.json";
import homeFixture from "../tests/fixtures/home-state.json";
import libraryFixture from "../tests/fixtures/workout-library.json";
import preRideFixture from "../tests/fixtures/pre-ride-check.json";
import sessionFixture from "../tests/fixtures/session-state.json";
import { SbAppShell } from "./app";
import { setTransport, type CapabilitiesDto, type ErrorDto, type HomeDto, type PreRideDto, type SessionStateDto, type Transport, type WorkoutLibraryDto } from "./ipc";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Call {
  command: string;
  args: Record<string, unknown> | undefined;
}

interface HeldScale {
  delta: number;
  resolve: (value: SessionStateDto) => void;
  reject: (error: Partial<ErrorDto>) => void;
}

interface ScaleBackend {
  calls: Call[];
  session: SessionStateDto;
  /** When false, `step_scale` answers at once; when true it waits in `held`. */
  holdScales: boolean;
  /** Every `step_scale` answer still waiting for `release` (must stay ≤ 1). */
  held: HeldScale[];
  transport: Transport;
}

function applyScale(session: SessionStateDto, delta: number): SessionStateDto {
  const scalePercent = session.scalePercent + delta;
  return {
    ...session,
    scalePercent,
    canScaleDown: scalePercent > 50,
    canScaleUp: scalePercent < 200
  };
}

function scaleBackend(patch: Partial<SessionStateDto> = {}): ScaleBackend {
  const backend: ScaleBackend = {
    calls: [],
    session: { ...(structuredClone(sessionFixture) as unknown as SessionStateDto), ...patch },
    holdScales: false,
    held: [],
    transport: undefined as unknown as Transport
  };
  const answer = (command: string, args: Record<string, unknown> | undefined): Promise<unknown> => {
    switch (command) {
      case "capabilities":
        return Promise.resolve({ ble: false, ant: false, platform: "linux" } as CapabilitiesDto);
      case "athlete_settings":
        return Promise.reject({ message: "no athlete settings", retryable: false });
      case "home_state":
        return Promise.resolve(structuredClone(homeFixture) as unknown as HomeDto);
      case "workout_library":
        return Promise.resolve(structuredClone(libraryFixture) as unknown as WorkoutLibraryDto);
      case "choose_workout":
        return Promise.resolve(structuredClone(chooseFixture) as unknown as PreRideDto);
      case "pre_ride_check":
        return Promise.resolve(structuredClone(preRideFixture) as unknown as PreRideDto);
      case "go": {
        backend.session = {
          ...backend.session,
          state: "running",
          paused: false,
          inLeadIn: false,
          controlMode: "erg",
          enforcing: true
        };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "set_screen_awake":
        // The workout screen's display-awake flag (BE-102, PLT-22): a no-op ack.
        return Promise.resolve(null);
      case "session_state":
        return Promise.resolve(structuredClone(backend.session));
      case "step_scale": {
        const delta = typeof args?.delta === "number" ? args.delta : 0;
        if (!backend.holdScales) {
          backend.session = applyScale(backend.session, delta);
          return Promise.resolve(structuredClone(backend.session));
        }
        return new Promise<SessionStateDto>((resolve, reject) => {
          backend.held.push({
            delta,
            resolve: (value) => resolve(value),
            reject: (error) => reject(error)
          });
        });
      }
      case "pause": {
        backend.session = { ...backend.session, paused: true, inLeadIn: false };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "resume": {
        backend.session = { ...backend.session, paused: false, inLeadIn: true };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "next_block": {
        const index = backend.session.blockIndex ?? 0;
        backend.session = {
          ...backend.session,
          blockIndex: Math.min(index + 1, Math.max(0, backend.session.blockCount - 1))
        };
        return Promise.resolve(structuredClone(backend.session));
      }
      default:
        return Promise.reject({
          message: `unexpected command: ${command}`,
          retryable: false
        });
    }
  };
  backend.transport = (command, args) => {
    backend.calls.push({ command, args });
    return answer(command, args);
  };
  return backend;
}

function createShell(): SbAppShell {
  const shell = document.createElement("sb-app-shell") as SbAppShell;
  document.body.appendChild(shell);
  return shell;
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function commands(calls: Call[]): string[] {
  return calls.map((call) => call.command);
}

async function bootWorkout(shell: SbAppShell): Promise<void> {
  await flush();
  click(shell.querySelector("sb-screen-home sb-button-primary"));
  await flush();
  click(shell.querySelector("sb-screen-choose-workout .sb-screen-choose-workout__row sb-list-tile"));
  await flush();
  click(
    shell.querySelector(
      "sb-screen-choose-workout .sb-screen-choose-workout__footer > sb-button-primary"
    )
  );
  await flush();
  click(shell.querySelector("sb-screen-pre-ride-check sb-button-primary"));
  await flush();
  expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
}

function minus(shell: SbAppShell): Element | null {
  return shell.querySelector("sb-screen-workout sb-scale-stepper .sb-scale-stepper__button-minus");
}

function scaleText(shell: SbAppShell): string | null {
  return (
    shell.querySelector("sb-screen-workout sb-scale-stepper .sb-scale-stepper__value")
      ?.textContent ?? null
  );
}

function errorHidden(shell: SbAppShell): boolean {
  const error = shell.querySelector(".sb-app-shell__error") as HTMLElement | null;
  return error === null || error.hidden;
}

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  vi.useRealTimers();
});

describe("scale burst — no dropped tap (review 280, D1–D3)", () => {
  it("sends five − taps as five ordered step_scale(-1) calls, one at a time, and paints 95 at once", async () => {
    const backend = scaleBackend();
    backend.holdScales = true;
    setTransport(backend.transport);
    const shell = createShell();
    await bootWorkout(shell);
    expect(scaleText(shell)).toBe("100");

    // Five clicks in one task, no await between them: the stepper paints 95
    // immediately (optimistic overlay) and only the first call is in flight.
    const button = minus(shell);
    for (let i = 0; i < 5; i += 1) click(button);
    await flush(5);
    expect(scaleText(shell)).toBe("95");
    expect(backend.held).toHaveLength(1);
    expect(commands(backend.calls).filter((name) => name === "step_scale")).toHaveLength(1);

    // Release the five answers one by one: each release lets exactly the next
    // call go out — never two step_scale calls at once, all with delta -1.
    for (let i = 0; i < 5; i += 1) {
      expect(backend.held).toHaveLength(1);
      const held = backend.held.shift();
      if (held === undefined) throw new Error("no held step_scale answer");
      expect(held.delta).toBe(-1);
      backend.session = applyScale(backend.session, held.delta);
      held.resolve(structuredClone(backend.session));
      await flush();
    }
    const scaleCalls = backend.calls.filter((call) => call.command === "step_scale");
    expect(scaleCalls).toHaveLength(5);
    expect(scaleCalls.map((call) => call.args)).toEqual([
      { delta: -1 },
      { delta: -1 },
      { delta: -1 },
      { delta: -1 },
      { delta: -1 }
    ]);
    expect(backend.session.scalePercent).toBe(95);
    expect(scaleText(shell)).toBe("95");
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(errorHidden(shell)).toBe(true);
  });

  it("queues pause and next behind the scale taps when the slot is busy, in tap order", async () => {
    const backend = scaleBackend();
    backend.holdScales = true;
    setTransport(backend.transport);
    const shell = createShell();
    await bootWorkout(shell);

    click(minus(shell));
    click(shell.querySelector(".sb-bottom-bar-two-action__slot-secondary"));
    click(shell.querySelector(".sb-bottom-bar-two-action__slot-primary"));
    expect(backend.held).toHaveLength(1);
    expect(
      commands(backend.calls).filter(
        (name) => name === "step_scale" || name === "next_block" || name === "pause"
      )
    ).toEqual(["step_scale"]);

    const held = backend.held.shift();
    if (held === undefined) throw new Error("no held step_scale answer");
    backend.session = applyScale(backend.session, held.delta);
    held.resolve(structuredClone(backend.session));
    await flush();

    const rideCalls = commands(backend.calls).filter(
      (name) => name === "step_scale" || name === "next_block" || name === "pause"
    );
    expect(rideCalls).toEqual(["step_scale", "next_block", "pause"]);
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(errorHidden(shell)).toBe(true);
  });

  it("never queues a tap past the 50 % bound", async () => {
    const backend = scaleBackend({ scalePercent: 50, canScaleDown: false, canScaleUp: true });
    setTransport(backend.transport);
    const shell = createShell();
    await bootWorkout(shell);
    expect(scaleText(shell)).toBe("50");

    const button = minus(shell) as HTMLButtonElement | null;
    expect(button?.disabled).toBe(true);
    click(button);
    await flush();
    expect(commands(backend.calls)).not.toContain("step_scale");
    expect(scaleText(shell)).toBe("50");
  });

  it("never queues a scale tap while paused", async () => {
    const backend = scaleBackend({ paused: true, canScaleDown: false, canScaleUp: false });
    setTransport(backend.transport);
    const shell = createShell();
    await bootWorkout(shell);
    expect(scaleText(shell)).toBe("100");

    const button = minus(shell) as HTMLButtonElement | null;
    expect(button?.disabled).toBe(true);
    click(button);
    await flush();
    expect(commands(backend.calls)).not.toContain("step_scale");
    expect(scaleText(shell)).toBe("100");
  });

  it("treats a scale refusal as an ordinary answer: clears the burst, falls back to the DTO, keeps the ride mounted", async () => {
    const backend = scaleBackend();
    backend.holdScales = true;
    setTransport(backend.transport);
    const shell = createShell();
    await bootWorkout(shell);

    const button = minus(shell);
    for (let i = 0; i < 3; i += 1) click(button);
    await flush(5);
    expect(scaleText(shell)).toBe("97");
    expect(backend.held).toHaveLength(1);

    const held = backend.held.shift();
    if (held === undefined) throw new Error("no held step_scale answer");
    held.reject({ message: "the ride is paused", retryable: false });
    await flush();

    // The burst is cleared: no further step_scale call, the stepper falls
    // back to the DTO's 100, the cause is shown and the ride stays mounted.
    expect(commands(backend.calls).filter((name) => name === "step_scale")).toHaveLength(1);
    expect(scaleText(shell)).toBe("100");
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(errorHidden(shell)).toBe(true);
    const notice = shell.querySelector("sb-screen-workout sb-notice");
    expect(notice?.textContent ?? "").toContain("the ride is paused");
  });
});

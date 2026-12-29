// <sb-screen-workout> interval-tone tests (UI-17; WKT-21, NTC-03, NFR-29).

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FakeAudioContext } from "../../../tests/fake-audio";
import type {
  NoticeDto,
  SessionStateDto,
  SignalDto
} from "../../ipc";
import {
  AUDIO_FLAGS_KEY,
  BOUNDARY_BEEP_HZ,
  NOTICE_BEEP_HZ,
  SHORT_BEEP_HZ,
  tones
} from "../../lib/tone";
import { ScreenWorkout } from "../Workout";
import type { ScreenContext } from "../screen";
import * as Workout from "../Workout";
import {
  flush,
  fixtureDto,
  notice,
  timeValue,
  noticeShellOf,
  noticeDialogOf
} from "../../../tests/workout-test-support";

describe("04 Workout screen — interval tones (UI-17, WKT-21, NTC-03)", () => {
  // The poll is the only path the tones take: Workout.update(dto) → the screen
  // element's dto setter → `tones.consume(live.signals, live.notices)`. A fake
  // AudioContext stands in for WebAudio (happy-dom has none) and records the
  // beeps; the visual side of every signal is the screen's own rendering.

  let originalAudioContext: unknown;

  function installAudioContext(): FakeAudioContext[] {
    const contexts: FakeAudioContext[] = [];
    class InstalledAudioContext extends FakeAudioContext {
      constructor() {
        super();
        contexts.push(this);
      }
    }
    (globalThis as { AudioContext?: unknown }).AudioContext = InstalledAudioContext;
    return contexts;
  }

  function audioOf(contexts: FakeAudioContext[], index = 0): FakeAudioContext {
    const context = contexts[index];
    if (context === undefined) throw new Error(`no audio context at ${index}`);
    return context;
  }

  function withSignals(signals: SignalDto[], notices: NoticeDto[] = []): SessionStateDto {
    const dto = fixtureDto();
    if (dto.live !== null) dto.live = { ...dto.live, signals, notices };
    return dto;
  }

  function mountScreen(): { root: HTMLElement; screen: ScreenWorkout } {
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;
    return { root, screen };
  }

  beforeEach(() => {
    originalAudioContext = (globalThis as { AudioContext?: unknown }).AudioContext;
    tones.reset();
    localStorage.removeItem(AUDIO_FLAGS_KEY);
  });

  afterEach(() => {
    tones.reset();
    if (originalAudioContext === undefined) {
      delete (globalThis as { AudioContext?: unknown }).AudioContext;
    } else {
      (globalThis as { AudioContext?: unknown }).AudioContext = originalAudioContext;
    }
    localStorage.removeItem(AUDIO_FLAGS_KEY);
  });

  it("plays the polled countdown and boundary signals once each: 4 short + 1 long", async () => {
    const contexts = installAudioContext();
    const { screen } = mountScreen();
    const countdown: SignalDto[] = [
      {
        id: "countdownStart-1",
        kind: "countdownStart",
        blockIndex: 1,
        noticeId: null,
        countdownMs: 4000,
        beepIntervalMs: 1000
      }
    ];

    Workout.update(withSignals(countdown));
    await flush();
    const audio = audioOf(contexts);
    expect(audio.beeps).toHaveLength(4);
    expect(audio.beeps.map((beep) => beep.frequencyHz)).toEqual([
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ
    ]);
    // The poll's DTO still renders: the remaining time and progress bar are
    // the visual side of the countdown (NTC-03, NFR-29).
    expect(screen.querySelector("h1")?.textContent).toBe("10 min at 90 %");
    expect(timeValue(screen, "intervalLeft")).not.toBe("");

    // The same poll repeated does not replay the signal.
    Workout.update(withSignals(countdown));
    await flush();
    expect(audio.beeps).toHaveLength(4);

    // The boundary poll adds exactly one long beep on the boundary tone.
    Workout.update(
      withSignals([
        {
          id: "intervalBoundary-2",
          kind: "intervalBoundary",
          blockIndex: 1,
          noticeId: null,
          countdownMs: null,
          beepIntervalMs: null
        }
      ])
    );
    await flush();
    expect(audio.beeps).toHaveLength(5);
    const long = audio.beeps[4];
    expect(long?.frequencyHz).toBe(BOUNDARY_BEEP_HZ);
    expect(long?.durationS).toBeCloseTo(0.45, 6);
  });

  it("plays the warm-up notice tone beside the notice dialog and none for a work notice", async () => {
    const contexts = installAudioContext();
    const { screen } = mountScreen();
    const warm = notice({ id: "n-warm", phase: "warmup", tone: true, standing: false });

    Workout.update(
      withSignals(
        [
          {
            id: "noticeTone-n-warm",
            kind: "noticeTone",
            blockIndex: 1,
            noticeId: "n-warm",
            countdownMs: null,
            beepIntervalMs: null
          }
        ],
        [warm]
      )
    );
    await flush();
    const audio = audioOf(contexts);
    expect(audio.beeps).toHaveLength(1);
    expect(audio.beeps[0]?.frequencyHz).toBe(NOTICE_BEEP_HZ);
    // NFR-29: the tone is never alone — the announcement dialog is on screen.
    const shell = noticeShellOf(screen);
    expect(shell.hidden).toBe(false);
    expect(noticeDialogOf(screen).title).toBe("ERG target not taken");

    // A work-phase notice signal stays silent (NTC-03).
    const work = notice({ id: "n-work", phase: "work", tone: true, standing: true });
    Workout.update(
      withSignals(
        [
          {
            id: "noticeTone-n-work",
            kind: "noticeTone",
            blockIndex: 1,
            noticeId: "n-work",
            countdownMs: null,
            beepIntervalMs: null
          }
        ],
        [work]
      )
    );
    await flush();
    expect(audio.beeps).toHaveLength(1);
  });

  it("emits nothing from the poll while its category is switched off in localStorage", async () => {
    localStorage.setItem(AUDIO_FLAGS_KEY, JSON.stringify({ countdown: false }));
    const contexts = installAudioContext();
    mountScreen();

    Workout.update(
      withSignals([
        {
          id: "countdownStart-1",
          kind: "countdownStart",
          blockIndex: 1,
          noticeId: null,
          countdownMs: 4000,
          beepIntervalMs: 1000
        }
      ])
    );
    await flush();
    expect(contexts).toHaveLength(0);

    // The other categories are independent: the workout end still sounds.
    Workout.update(
      withSignals([
        {
          id: "workoutEnd-1",
          kind: "workoutEnd",
          blockIndex: null,
          noticeId: null,
          countdownMs: null,
          beepIntervalMs: null
        }
      ])
    );
    await flush();
    expect(contexts).toHaveLength(1);
    expect(audioOf(contexts).beeps).toHaveLength(1);
  });

  it("starts a fresh ride on mount: the same block's signal plays again", async () => {
    const contexts = installAudioContext();
    const ctx: ScreenContext = { route: "workout", navigate: vi.fn() };
    const root = document.createElement("div");
    document.body.append(root);
    const signal: SignalDto[] = [
      {
        id: "shortCountdownStart-1",
        kind: "shortCountdownStart",
        blockIndex: 1,
        noticeId: null,
        countdownMs: 15000,
        beepIntervalMs: null
      }
    ];

    Workout.mount(root, ctx);
    Workout.update(withSignals(signal));
    await flush();
    expect(audioOf(contexts).beeps).toHaveLength(1);

    Workout.unmount();
    Workout.mount(root, ctx);
    Workout.update(withSignals(signal));
    await flush();
    expect(contexts).toHaveLength(2);
    expect(audioOf(contexts, 1).beeps).toHaveLength(1);
  });
});

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
  vi.useRealTimers();
});

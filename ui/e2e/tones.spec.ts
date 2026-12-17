// UI-17 — interval signals and the warm-up notice tone in the browser harness
// (PW-01, Q24 = Playwright mandatory; WKT-21, NTC-03, NFR-29).
//
// Runs over the BUILT ui/dist through `?route=workout&fixture=tones`: the tones
// fixture set is the same ride whose snapshot carries one interval's
// `countdownStart` and its `intervalBoundary`. The spec replaces the browser's
// AudioContext with a recorder before the app boots (addInitScript) so the
// beeps the tone module schedules are written down instead of played, and the
// shell's own 100 ms poll drives the module.
//
// Proven in a real browser:
//   - the poll's two signals sound WKT-21's five beeps: four short beeps on the
//     short tone (880 Hz, 100 ms, one second apart) then one long boundary beep
//     on its own tone (1320 Hz, 450 ms);
//   - the repeated 100 ms polls of the same snapshot never replay a signal
//     (each signal is consumed once) and never build a second AudioContext;
//   - the tone is paired with the visual signal that is already on screen (the
//     workout screen's remaining-time rows and progress bar, NTC-03/NFR-29);
//   - the module creates no `<audio>` element (pure WebAudio synthesis).
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test } from "@playwright/test";

const PHONE = { width: 390, height: 844 };
const SCREEN = "sb-app-shell .sb-app-shell__screen > sb-screen-workout";
const SHORT_BEEP_HZ = 880;
const BOUNDARY_BEEP_HZ = 1320;
/** Enough polls of the 100 ms cadence to expose a replayed signal. */
const POLL_SPAN_MS = 700;

interface RecordedBeep {
  readonly hz: number;
  readonly startS: number;
  readonly stopS: number;
  readonly durationS: number;
  readonly type: string;
}

interface ToneRecorderWindow {
  __toneBeeps?: RecordedBeep[];
  __toneContexts?: number;
}

/**
 * Install a recording AudioContext before any app script runs. Written as a
 * plain page function: Playwright serialises it, so it closes over nothing.
 */
function installAudioRecorder(): void {
  const scope = window as unknown as ToneRecorderWindow;
  scope.__toneBeeps = [];
  scope.__toneContexts = 0;

  class RecordingParam {
    value = 0;
    setValueAtTime(value: number): RecordingParam {
      this.value = value;
      return this;
    }
    linearRampToValueAtTime(): RecordingParam {
      return this;
    }
  }

  class RecordingOscillator {
    type = "circle";
    frequency = new RecordingParam();
    startS = 0;
    stopS = 0;
    connect(): RecordingOscillator {
      return this;
    }
    start(when = 0): void {
      this.startS = when;
    }
    stop(when = 0): void {
      this.stopS = when;
      scope.__toneBeeps?.push({
        hz: this.frequency.value,
        startS: this.startS,
        stopS: this.stopS,
        durationS: this.stopS - this.startS,
        type: this.type
      });
    }
  }

  class RecordingGain {
    gain = new RecordingParam();
    connect(): RecordingGain {
      return this;
    }
  }

  class RecordingAudioContext {
    currentTime = 0;
    destination = {};
    constructor() {
      scope.__toneContexts = (scope.__toneContexts ?? 0) + 1;
    }
    createOscillator(): RecordingOscillator {
      return new RecordingOscillator();
    }
    createGain(): RecordingGain {
      return new RecordingGain();
    }
    resume(): Promise<void> {
      return Promise.resolve();
    }
    close(): Promise<void> {
      return Promise.resolve();
    }
  }

  Object.defineProperty(window, "AudioContext", {
    value: RecordingAudioContext,
    configurable: true,
    writable: true
  });
}

test("the polled signals sound WKT-21's five beeps once, beside the screen's visuals", async ({
  page
}) => {
  // Playwright's clock steps the shell's 100 ms poll deterministically — the
  // spec never sleeps (e2e/README rule) and still sees many polls.
  await page.clock.install();
  await page.addInitScript(installAudioRecorder);
  await page.setViewportSize(PHONE);
  await page.goto("/?route=workout&fixture=tones");
  await page.locator(SCREEN).waitFor({ state: "visible" });

  // The first poll runs at mount; advance the clock through seven more.
  await page.clock.runFor(POLL_SPAN_MS);
  await expect(page.locator(".sb-screen-workout__row-time")).toHaveCount(2);

  const recorded = await page.evaluate(() => {
    const scope = window as unknown as ToneRecorderWindow;
    return { beeps: scope.__toneBeeps ?? [], contexts: scope.__toneContexts ?? 0 };
  });

  expect(recorded.beeps).toHaveLength(5);
  expect(recorded.contexts).toBe(1);
  expect(recorded.beeps.map((beep) => beep.hz)).toEqual([
    SHORT_BEEP_HZ,
    SHORT_BEEP_HZ,
    SHORT_BEEP_HZ,
    SHORT_BEEP_HZ,
    BOUNDARY_BEEP_HZ
  ]);
  // Four short beeps one second apart, then the long boundary beep.
  for (let index = 0; index < 4; index += 1) {
    expect(recorded.beeps[index]?.startS).toBe(index);
    expect(recorded.beeps[index]?.durationS).toBeCloseTo(0.1, 6);
  }
  expect(recorded.beeps[4]?.durationS).toBeCloseTo(0.45, 6);
  expect(recorded.beeps.every((beep) => beep.type === "sine")).toBe(true);

  // NTC-03 / NFR-29: the tone is never alone — the ride's own remaining times
  // and progress bar are on screen beside it, and the module builds no audio
  // element at all.
  await expect(page.locator("sb-zone-progress-bar")).toBeVisible();
  expect(await page.evaluate(() => document.querySelectorAll("audio").length)).toBe(0);
});

// tone.ts unit tests (UI-17; WKT-21, NTC-03, NFR-29): the beep patterns, the
// three category flags in localStorage, the warm-up-only notice gate, the
// consumed-once signals and the silent paths — all against a fake AudioContext
// that records what would have been played.

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { BlockedStorage, FakeAudioContext, FakeStorage } from "../../tests/fake-audio";
import {
  AUDIO_CATEGORIES,
  AUDIO_FLAGS_KEY,
  BOUNDARY_BEEP_HZ,
  BOUNDARY_BEEP_MS,
  NOTICE_BEEP_HZ,
  NOTICE_BEEP_MS,
  SHORT_BEEP_HZ,
  SHORT_BEEP_MS,
  TonePlayer,
  beepsFor,
  categoryOf,
  defaultAudioFlags,
  noticeAllowsTone,
  readAudioFlags,
  signalKey,
  tones,
  writeAudioFlags,
  type NoticeLike,
  type SignalLike
} from "./tone";

function countdown(blockIndex: number, id = `countdownStart-${blockIndex}`): SignalLike {
  return {
    id,
    kind: "countdownStart",
    blockIndex,
    noticeId: null,
    countdownMs: 4_000,
    beepIntervalMs: 1_000
  };
}

function shortCountdown(blockIndex: number, id = `shortCountdownStart-${blockIndex}`): SignalLike {
  return {
    id,
    kind: "shortCountdownStart",
    blockIndex,
    noticeId: null,
    countdownMs: 15_000,
    beepIntervalMs: null
  };
}

function boundary(blockIndex: number, id = `intervalBoundary-${blockIndex}`): SignalLike {
  return {
    id,
    kind: "intervalBoundary",
    blockIndex,
    noticeId: null,
    countdownMs: null,
    beepIntervalMs: null
  };
}

function workoutEnd(id = "workoutEnd-1"): SignalLike {
  return { id, kind: "workoutEnd", blockIndex: null, noticeId: null, countdownMs: null, beepIntervalMs: null };
}

function noticeSignal(noticeId: string, blockIndex = 0, id = `noticeTone-${noticeId}`): SignalLike {
  return { id, kind: "noticeTone", blockIndex, noticeId, countdownMs: null, beepIntervalMs: null };
}

function warmupNotice(id = "n-warm"): NoticeLike {
  return { id, phase: "warmup", tone: true };
}

function workNotice(id = "n-work"): NoticeLike {
  return { id, phase: "work", tone: true };
}

/** A player over a fake context and a fake storage, all flags on. */
function player(): { fake: FakeAudioContext; storage: FakeStorage; tones: TonePlayer } {
  const fake = new FakeAudioContext();
  const storage = new FakeStorage();
  const playerUnderTest = new TonePlayer({ createContext: () => fake, storage: () => storage });
  return { fake, storage, tones: playerUnderTest };
}

describe("tone patterns (WKT-21)", () => {
  it("gives a countdown start four short beeps at the signal's spacing", () => {
    const beeps = beepsFor(countdown(1));
    expect(beeps).toHaveLength(4);
    expect(beeps.map((beep) => beep.offsetMs)).toEqual([0, 1000, 2000, 3000]);
    expect(beeps.map((beep) => beep.frequencyHz)).toEqual([
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ
    ]);
    for (const beep of beeps) {
      expect(beep.tone).toBe("short");
      expect(beep.category).toBe("countdown");
      expect(beep.durationMs).toBe(SHORT_BEEP_MS);
    }
  });

  it("takes the countdown beep spacing from the signal, not a UI constant", () => {
    const wider = beepsFor({ ...countdown(1), beepIntervalMs: 1_250 });
    expect(wider.map((beep) => beep.offsetMs)).toEqual([0, 1250, 2500, 3750]);
    // A signal without valid timing is silent rather than guessing a gap.
    expect(beepsFor({ ...countdown(1), beepIntervalMs: null })).toEqual([]);
    expect(beepsFor({ ...countdown(1), beepIntervalMs: 0 })).toEqual([]);
  });

  it("gives a short countdown one short bip and the boundary the long beep", () => {
    const bip = beepsFor(shortCountdown(2));
    expect(bip).toHaveLength(1);
    expect(bip[0]?.tone).toBe("short");
    expect(bip[0]?.frequencyHz).toBe(SHORT_BEEP_HZ);
    expect(bip[0]?.offsetMs).toBe(0);

    const long = beepsFor(boundary(2));
    expect(long).toHaveLength(1);
    expect(long[0]?.tone).toBe("boundary");
    expect(long[0]?.frequencyHz).toBe(BOUNDARY_BEEP_HZ);
    expect(long[0]?.offsetMs).toBe(0);
    expect(long[0]?.durationMs).toBe(BOUNDARY_BEEP_MS);
    // The boundary tone is its own pitch and clearly longer than a short beep.
    expect(BOUNDARY_BEEP_HZ).not.toBe(SHORT_BEEP_HZ);
    expect(BOUNDARY_BEEP_MS).toBeGreaterThan(SHORT_BEEP_MS * 2);
    expect(BOUNDARY_BEEP_MS).toBeLessThanOrEqual(2000);
  });

  it("maps every kind to its category and ignores an unknown kind", () => {
    expect(categoryOf("countdownStart")).toBe("countdown");
    expect(categoryOf("shortCountdownStart")).toBe("countdown");
    expect(categoryOf("intervalBoundary")).toBe("countdown");
    expect(categoryOf("workoutEnd")).toBe("workoutEnd");
    expect(categoryOf("noticeTone")).toBe("notice");
    expect(categoryOf("somethingNew")).toBeNull();
    expect(
      beepsFor({ id: "unknown-1", kind: "somethingNew", blockIndex: 0, noticeId: null })
    ).toEqual([]);
  });

  it("sounds the workout end on the boundary tone and the notice on its own tone", () => {
    const end = beepsFor(workoutEnd());
    expect(end).toHaveLength(1);
    expect(end[0]?.category).toBe("workoutEnd");
    expect(end[0]?.frequencyHz).toBe(BOUNDARY_BEEP_HZ);
    expect(end[0]?.durationMs).toBe(BOUNDARY_BEEP_MS);

    const notice = beepsFor(noticeSignal("n-warm"));
    expect(notice).toHaveLength(1);
    expect(notice[0]?.category).toBe("notice");
    expect(notice[0]?.frequencyHz).toBe(NOTICE_BEEP_HZ);
    expect(notice[0]?.durationMs).toBe(NOTICE_BEEP_MS);
    expect(NOTICE_BEEP_HZ).not.toBe(SHORT_BEEP_HZ);
    expect(NOTICE_BEEP_HZ).not.toBe(BOUNDARY_BEEP_HZ);
    for (const beep of [...notice, ...end]) expect(beep.durationMs).toBeLessThanOrEqual(2000);
  });

  it("takes a signal's consumed-once key from its id, not from derived fields", () => {
    expect(signalKey(countdown(1))).toBe("countdownStart-1");
    expect(signalKey(countdown(1, "signal-a"))).not.toBe(signalKey(countdown(1, "signal-b")));
    // Same id, different descriptive fields: still one identity.
    expect(signalKey({ ...boundary(2), id: "one" })).toBe(signalKey({ ...countdown(2), id: "one" }));
  });
});

describe("TonePlayer — signal sequences through a fake AudioContext", () => {
  it("plays five beeps for an interval of 16 s or more, the long one on the boundary poll", () => {
    const { fake, tones: playerUnderTest } = player();
    expect(playerUnderTest.consume([countdown(1)])).toHaveLength(4);
    expect(fake.beeps).toHaveLength(4);
    // Four short beeps on one tone, scheduled at 0, 1, 2 and 3 s of the context.
    expect(fake.beeps.map((beep) => beep.frequencyHz)).toEqual([
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ
    ]);
    expect(fake.beeps.map((beep) => beep.startS)).toEqual([0, 1, 2, 3]);
    for (const beep of fake.beeps) expect(beep.durationS).toBeCloseTo(0.1, 6);

    // The boundary arrives on a later poll: the long beep starts at that poll.
    fake.currentTime = 5;
    expect(playerUnderTest.consume([boundary(1)])).toHaveLength(1);
    expect(fake.beeps).toHaveLength(5);
    const last = fake.beeps[4];
    expect(last?.frequencyHz).toBe(BOUNDARY_BEEP_HZ);
    expect(last?.startS).toBe(5);
    expect(last?.durationS).toBeCloseTo(0.45, 6);
    expect(last?.type).toBe("sine");
    expect(last?.peakGain).toBeGreaterThan(0);
    expect(last?.connectedToDestination).toBe(true);
  });

  it("plays two beeps for an interval of 15 s or less: bip, then the long boundary beep", () => {
    const { fake, tones: playerUnderTest } = player();
    playerUnderTest.consume([shortCountdown(3)]);
    fake.currentTime = 15;
    playerUnderTest.consume([boundary(3)]);

    expect(fake.beeps).toHaveLength(2);
    expect(fake.beeps.map((beep) => beep.frequencyHz)).toEqual([SHORT_BEEP_HZ, BOUNDARY_BEEP_HZ]);
    expect(fake.beeps.map((beep) => beep.startS)).toEqual([0, 15]);
    expect(fake.beeps[1]?.durationS).toBeGreaterThan(fake.beeps[0]?.durationS ?? 0);
  });

  it("ramps the envelope from and to silence so no beep clicks", () => {
    const { fake, tones: playerUnderTest } = player();
    playerUnderTest.consume([boundary(0)]);
    const envelope = fake.beeps[0]?.envelopeEvents ?? [];
    expect(envelope[0]).toMatchObject({ kind: "set", value: 0 });
    expect(envelope[envelope.length - 1]).toMatchObject({ kind: "ramp", value: 0 });
    expect(envelope.some((event) => event.kind === "ramp" && event.value > 0)).toBe(true);
    // Gain and oscillator are wired together; only the gain reaches the output.
    expect(fake.gains[0]?.connectedTo).toBe(fake.destination);
  });

  it("plays a warm-up notice tone once and returns the scheduled beeps", () => {
    const { fake, tones: playerUnderTest } = player();
    const played = playerUnderTest.consume([noticeSignal("n-warm", 1)], [warmupNotice("n-warm")]);
    expect(played).toHaveLength(1);
    expect(played[0]?.frequencyHz).toBe(NOTICE_BEEP_HZ);
    expect(fake.beeps).toHaveLength(1);
    expect(fake.beeps[0]?.startS).toBe(0);
  });

  it("plays the workout end as one long boundary beep", () => {
    const { fake, tones: playerUnderTest } = player();
    const played = playerUnderTest.consume([workoutEnd()]);
    expect(played).toHaveLength(1);
    expect(fake.beeps[0]?.frequencyHz).toBe(BOUNDARY_BEEP_HZ);
    expect(fake.beeps[0]?.durationS).toBeCloseTo(0.45, 6);
  });
});

describe("TonePlayer — category flags (WKT-21)", () => {
  it("emits nothing for a switched-off category and still sounds the others", () => {
    const fake = new FakeAudioContext();
    const storage = new FakeStorage({ [AUDIO_FLAGS_KEY]: JSON.stringify({ countdown: false }) });
    const playerUnderTest = new TonePlayer({ createContext: () => fake, storage: () => storage });

    expect(playerUnderTest.consume([countdown(1), boundary(1)])).toEqual([]);
    // Not even an AudioContext node was created while the category is off.
    expect(fake.created).toBe(0);

    expect(playerUnderTest.consume([workoutEnd()])).toHaveLength(1);
    expect(fake.beeps).toHaveLength(1);
  });

  it("reads all three categories on by default and persists a switch-off", () => {
    const storage = new FakeStorage();
    expect(defaultAudioFlags()).toEqual({ countdown: true, workoutEnd: true, notice: true });
    expect(readAudioFlags(storage)).toEqual({ countdown: true, workoutEnd: true, notice: true });

    const next = writeAudioFlags({ workoutEnd: false }, storage);
    expect(next).toEqual({ countdown: true, workoutEnd: false, notice: true });
    expect(readAudioFlags(storage)).toEqual(next);
    expect(JSON.parse(storage.getItem(AUDIO_FLAGS_KEY) ?? "{}")).toEqual(next);
    expect(AUDIO_CATEGORIES).toEqual(["countdown", "workoutEnd", "notice"]);
  });

  it("keeps a later player on the persisted flags (the athlete's setting)", () => {
    const fake = new FakeAudioContext();
    const storage = new FakeStorage();
    const first = new TonePlayer({ createContext: () => fake, storage: () => storage });
    expect(first.setFlag("notice", false)).toEqual({ countdown: true, workoutEnd: true, notice: false });

    const second = new TonePlayer({ createContext: () => fake, storage: () => storage });
    expect(second.flags.notice).toBe(false);
    expect(second.consume([noticeSignal("n-warm")], [warmupNotice("n-warm")])).toEqual([]);
    expect(fake.beeps).toHaveLength(0);
    // The other categories are independent.
    expect(second.consume([shortCountdown(0)])).toHaveLength(1);
  });

  it("falls back to the defaults on a malformed, partial or blocked storage", () => {
    expect(readAudioFlags(new FakeStorage({ [AUDIO_FLAGS_KEY]: "not json" }))).toEqual(defaultAudioFlags());
    expect(readAudioFlags(new FakeStorage({ [AUDIO_FLAGS_KEY]: "[]" }))).toEqual(defaultAudioFlags());
    expect(readAudioFlags(new FakeStorage({ [AUDIO_FLAGS_KEY]: "null" }))).toEqual(defaultAudioFlags());
    expect(readAudioFlags(new FakeStorage({ [AUDIO_FLAGS_KEY]: '{"countdown":"off"}' }))).toEqual({
      countdown: true,
      workoutEnd: true,
      notice: true
    });
    expect(
      readAudioFlags(new FakeStorage({ [AUDIO_FLAGS_KEY]: '{"countdown":false,"notice":false}' }))
    ).toEqual({ countdown: false, workoutEnd: true, notice: false });
    expect(readAudioFlags(new BlockedStorage())).toEqual(defaultAudioFlags());
    expect(readAudioFlags(null)).toEqual(defaultAudioFlags());
    // A blocked storage never throws on write either.
    expect(writeAudioFlags({ countdown: false }, new BlockedStorage())).toEqual({
      countdown: false,
      workoutEnd: true,
      notice: true
    });
  });
});

describe("TonePlayer — notice tone gate (NTC-03, NFR-29)", () => {
  it("emits no tone for a work-phase notice signal", () => {
    const { fake, tones: playerUnderTest } = player();
    expect(playerUnderTest.consume([noticeSignal("n-work", 2)], [workNotice("n-work")])).toEqual([]);
    expect(fake.created).toBe(0);
    expect(fake.beeps).toHaveLength(0);
    expect(noticeAllowsTone(workNotice())).toBe(false);
  });

  it("stays silent when the notice is missing, warming up but not toned, or the phase is unknown", () => {
    const { fake, tones: playerUnderTest } = player();
    expect(playerUnderTest.consume([noticeSignal("n-gone", 1)], [warmupNotice("other")])).toEqual([]);
    expect(playerUnderTest.consume([noticeSignal("n-quiet", 1)], [{ id: "n-quiet", phase: "warmup", tone: false }])).toEqual([]);
    expect(playerUnderTest.consume([noticeSignal("n-odd", 1)], [{ id: "n-odd", phase: "later", tone: true }])).toEqual([]);
    expect(playerUnderTest.consume([noticeSignal("n-none", 1)], [])).toEqual([]);
    expect(playerUnderTest.consume([noticeSignal("n-null", 1)], null)).toEqual([]);
    expect(playerUnderTest.consume([noticeSignal("n-null", 1)], undefined)).toEqual([]);
    expect(fake.beeps).toHaveLength(0);
    expect(noticeAllowsTone(null)).toBe(false);
    expect(noticeAllowsTone(undefined)).toBe(false);
    expect(noticeAllowsTone({ id: "x", phase: "warmup" })).toBe(false);
    expect(noticeAllowsTone(warmupNotice())).toBe(true);
  });

  it("leaves the countdown and workout-end signals alone while a notice is silent", () => {
    const { fake, tones: playerUnderTest } = player();
    expect(
      playerUnderTest.consume([shortCountdown(0), noticeSignal("n-work", 0)], [workNotice("n-work")])
    ).toHaveLength(1);
    expect(fake.beeps.map((beep) => beep.frequencyHz)).toEqual([SHORT_BEEP_HZ]);
  });
});

describe("TonePlayer — consumed once", () => {
  it("plays a signal duplicated inside one poll only once", () => {
    const { fake, tones: playerUnderTest } = player();
    const played = playerUnderTest.consume([countdown(1), countdown(1)]);
    expect(played).toHaveLength(4);
    expect(fake.beeps).toHaveLength(4);
  });

  it("does not replay a signal repeated by the next poll", () => {
    const { fake, tones: playerUnderTest } = player();
    playerUnderTest.consume([shortCountdown(1)]);
    fake.currentTime = 0.1;
    expect(playerUnderTest.consume([shortCountdown(1)])).toEqual([]);
    fake.currentTime = 14.9;
    expect(playerUnderTest.consume([boundary(1)])).toHaveLength(1);
    fake.currentTime = 15;
    expect(playerUnderTest.consume([boundary(1)])).toEqual([]);
    expect(fake.beeps).toHaveLength(2);
  });

  it("still plays the next block's signals and a second notice's tone", () => {
    const { fake, tones: playerUnderTest } = player();
    playerUnderTest.consume([shortCountdown(1)]);
    playerUnderTest.consume([shortCountdown(2)]);
    expect(fake.beeps).toHaveLength(2);

    playerUnderTest.consume(
      [noticeSignal("n-a", 0), noticeSignal("n-b", 0)],
      [warmupNotice("n-a"), warmupNotice("n-b")]
    );
    expect(fake.beeps).toHaveLength(4);
    // The same two notice ids in the next poll stay silent.
    expect(
      playerUnderTest.consume(
        [noticeSignal("n-a", 0), noticeSignal("n-b", 0)],
        [warmupNotice("n-a"), warmupNotice("n-b")]
      )
    ).toEqual([]);
  });

  it("does not replay a signal that arrived while its category was off", () => {
    const fake = new FakeAudioContext();
    const storage = new FakeStorage({ [AUDIO_FLAGS_KEY]: JSON.stringify({ countdown: false }) });
    const playerUnderTest = new TonePlayer({ createContext: () => fake, storage: () => storage });

    expect(playerUnderTest.consume([shortCountdown(1)])).toEqual([]);
    playerUnderTest.setFlag("countdown", true);
    expect(playerUnderTest.consume([shortCountdown(1)])).toEqual([]);
    expect(fake.beeps).toHaveLength(0);
    // A signal from the next poll is heard again.
    expect(playerUnderTest.consume([shortCountdown(2)])).toHaveLength(1);
  });
});

describe("TonePlayer — reset and silent paths", () => {
  it("forgets consumed signals, silences what is scheduled and drops the context on reset", () => {
    const { fake, tones: playerUnderTest } = player();
    playerUnderTest.consume([countdown(1)]);
    expect(fake.beeps).toHaveLength(4);
    expect(fake.beeps.every((beep) => !beep.silencedEarly)).toBe(true);

    playerUnderTest.reset();
    expect(fake.beeps.every((beep) => beep.silencedEarly)).toBe(true);
    expect(fake.closed).toBe(1);

    // A fresh ride hears the same block again, on a fresh context.
    const played = playerUnderTest.consume([countdown(1)]);
    expect(played).toHaveLength(4);
    expect(fake.closed).toBe(1);
  });

  it("keeps the athlete's category flags across a reset", () => {
    const fake = new FakeAudioContext();
    const storage = new FakeStorage({ [AUDIO_FLAGS_KEY]: JSON.stringify({ countdown: false }) });
    const playerUnderTest = new TonePlayer({ createContext: () => fake, storage: () => storage });
    playerUnderTest.reset();
    expect(playerUnderTest.flags).toEqual({ countdown: false, workoutEnd: true, notice: true });
  });

  it("is silent but still consumes when no AudioContext exists (happy-dom, no WebAudio)", () => {
    const storage = new FakeStorage();
    const playerUnderTest = new TonePlayer({ createContext: () => null, storage: () => storage });
    expect(() => playerUnderTest.consume([countdown(1)])).not.toThrow();
    expect(playerUnderTest.consume([countdown(1)])).toEqual([]);
    expect(playerUnderTest.consume([shortCountdown(2)])).toEqual([]);
  });

  it("does not replay a signal consumed while the context was unavailable", () => {
    let available = false;
    const fake = new FakeAudioContext();
    const storage = new FakeStorage();
    const playerUnderTest = new TonePlayer({
      createContext: () => (available ? fake : null),
      storage: () => storage
    });
    playerUnderTest.consume([shortCountdown(1)]);
    available = true;
    expect(playerUnderTest.consume([shortCountdown(1)])).toEqual([]);
    expect(fake.beeps).toHaveLength(0);
  });

  it("survives a context that refuses to build nodes or resume", () => {
    const storage = new FakeStorage();
    const broken = new TonePlayer({
      createContext: () => ({
        currentTime: 0,
        destination: null,
        createOscillator() {
          throw new Error("not allowed");
        },
        createGain() {
          throw new Error("not allowed");
        },
        resume() {
          throw new Error("blocked by the browser");
        }
      }),
      storage: () => storage
    });
    expect(() => broken.consume([boundary(1)])).not.toThrow();
    expect(broken.consume([boundary(1)])).toEqual([]);

    const rejecting = new TonePlayer({
      createContext: () => {
        throw new Error("constructor refused");
      },
      storage: () => storage
    });
    expect(() => rejecting.consume([shortCountdown(1)])).not.toThrow();
  });

  it("creates no audio element and asks the DOM for nothing", () => {
    const { tones: playerUnderTest } = player();
    playerUnderTest.consume([countdown(0), boundary(0)]);
    expect(document.querySelectorAll("audio")).toHaveLength(0);
  });
});

describe("tones singleton — the browser path", () => {
  let original: unknown;

  beforeEach(() => {
    original = (globalThis as { AudioContext?: unknown }).AudioContext;
    tones.reset();
  });

  afterEach(() => {
    tones.reset();
    if (original === undefined) {
      delete (globalThis as { AudioContext?: unknown }).AudioContext;
    } else {
      (globalThis as { AudioContext?: unknown }).AudioContext = original;
    }
    localStorage.removeItem(AUDIO_FLAGS_KEY);
  });

  it("plays through the global AudioContext when the runtime has one", () => {
    const contexts: FakeAudioContext[] = [];
    class InstalledAudioContext extends FakeAudioContext {
      constructor() {
        super();
        contexts.push(this);
      }
    }
    (globalThis as { AudioContext?: unknown }).AudioContext = InstalledAudioContext;

    // The default factory is the browser's AudioContext, created lazily on the
    // first beep — never at construction.
    const fresh = new TonePlayer({ storage: () => new FakeStorage() });
    expect(contexts).toHaveLength(0);
    expect(fresh.consume([shortCountdown(1)])).toHaveLength(1);
    expect(contexts).toHaveLength(1);
    expect(contexts[0]?.beeps).toHaveLength(1);
    expect(contexts[0]?.beeps[0]?.frequencyHz).toBe(SHORT_BEEP_HZ);
    fresh.reset();
  });

  it("stays silent on a runtime without WebAudio (this happy-dom has none)", () => {
    expect(() => tones.consume([countdown(1)])).not.toThrow();
    expect(tones.consume([shortCountdown(1)])).toEqual([]);
  });

  it("defaults to all categories on with no stored entry and reads localStorage", () => {
    expect(tones.flags).toEqual({ countdown: true, workoutEnd: true, notice: true });
    tones.setFlag("countdown", false);
    expect(JSON.parse(localStorage.getItem(AUDIO_FLAGS_KEY) ?? "{}")).toEqual({
      countdown: false,
      workoutEnd: true,
      notice: true
    });
    expect(tones.flags.countdown).toBe(false);
    tones.setFlag("countdown", true);
    expect(tones.flags.countdown).toBe(true);
  });
});

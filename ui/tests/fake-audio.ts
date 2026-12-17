// A fake WebAudio surface for the tone tests (WKT-21, ui/src/lib/tone.ts): it
// records every oscillator, envelope event and connection the tone module
// schedules instead of making sound, so a test can assert the beep pattern.
//
// It lives under ui/tests/ (outside ui/src, so the token lint does not scan
// it) and is shared by the lib unit tests and the 04 Workout wiring test.

/** One AudioParam event: a step (`setValueAtTime`) or a linear ramp. */
export interface ParamEvent {
  readonly kind: "set" | "ramp";
  readonly value: number;
  readonly time: number;
}

/** The two AudioParam calls the tone envelope uses. */
export class FakeAudioParam {
  readonly events: ParamEvent[] = [];

  setValueAtTime(value: number, endTime: number): FakeAudioParam {
    this.events.push({ kind: "set", value, time: endTime });
    return this;
  }

  linearRampToValueAtTime(value: number, endTime: number): FakeAudioParam {
    this.events.push({ kind: "ramp", value, time: endTime });
    return this;
  }
}

/** One scheduled beep as the fake recorded it. */
export interface RecordedBeep {
  readonly type: string;
  readonly frequencyHz: number;
  readonly startS: number;
  readonly stopS: number;
  readonly durationS: number;
  readonly peakGain: number;
  readonly connectedToDestination: boolean;
  /** True once the module silenced it early (a reset with no stop time). */
  readonly silencedEarly: boolean;
  readonly frequencyEvents: readonly ParamEvent[];
  readonly envelopeEvents: readonly ParamEvent[];
}

export class FakeOscillatorNode {
  type = "sine";
  readonly frequency = new FakeAudioParam();
  readonly startCalls: number[] = [];
  /** `null` records a `stop()` with no time — the early-silence call. */
  readonly stopCalls: Array<number | null> = [];
  connectedTo: unknown = null;
  readonly isOscillator = true;

  connect(destination: unknown): unknown {
    this.connectedTo = destination;
    return destination;
  }

  start(when?: number): void {
    this.startCalls.push(when ?? 0);
  }

  stop(when?: number): void {
    this.stopCalls.push(when === undefined ? null : when);
  }
}

export class FakeGainNode {
  readonly gain = new FakeAudioParam();
  connectedTo: unknown = null;
  readonly isGain = true;

  connect(destination: unknown): unknown {
    this.connectedTo = destination;
    return destination;
  }
}

/**
 * The fake AudioContext. `currentTime` is a plain field the test advances to
 * model the next 100 ms poll; `oscillators` and `gains` keep creation order.
 */
export class FakeAudioContext {
  currentTime = 0;
  readonly destination: { readonly kind: "destination" } = { kind: "destination" };
  readonly oscillators: FakeOscillatorNode[] = [];
  readonly gains: FakeGainNode[] = [];
  readonly state = "running";
  created = 0;
  resumed = 0;
  closed = 0;

  createOscillator(): FakeOscillatorNode {
    this.created += 1;
    const oscillator = new FakeOscillatorNode();
    this.oscillators.push(oscillator);
    return oscillator;
  }

  createGain(): FakeGainNode {
    this.created += 1;
    const gain = new FakeGainNode();
    this.gains.push(gain);
    return gain;
  }

  resume(): Promise<void> {
    this.resumed += 1;
    return Promise.resolve();
  }

  close(): Promise<void> {
    this.closed += 1;
    return Promise.resolve();
  }

  /** One entry per oscillator, with the beep figures a test asserts on. */
  get beeps(): RecordedBeep[] {
    return this.oscillators.map((oscillator, index) => {
      const gain = this.gains[index];
      const frequency = oscillator.frequency.events.find((event) => event.kind === "set");
      const startS = oscillator.startCalls[0] ?? 0;
      const stopS = oscillator.stopCalls.find((call): call is number => typeof call === "number") ?? 0;
      const peaks = (gain?.gain.events ?? []).filter(
        (event) => event.kind === "ramp" && event.value > 0
      );
      return {
        type: oscillator.type,
        frequencyHz: frequency?.value ?? 0,
        startS,
        stopS,
        durationS: stopS - startS,
        peakGain: peaks[0]?.value ?? 0,
        connectedToDestination: gain?.connectedTo === this.destination,
        silencedEarly: oscillator.stopCalls.includes(null),
        frequencyEvents: oscillator.frequency.events,
        envelopeEvents: gain?.gain.events ?? []
      };
    });
  }
}

/** A minimal Storage: the two calls the flag persistence uses. */
export class FakeStorage {
  readonly entries: Map<string, string>;

  constructor(initial: Record<string, string> = {}) {
    this.entries = new Map(Object.entries(initial));
  }

  getItem(key: string): string | null {
    return this.entries.get(key) ?? null;
  }

  setItem(key: string, value: string): void {
    this.entries.set(key, value);
  }
}

/** A storage that throws on every call — a blocked origin. */
export class BlockedStorage {
  getItem(): string | null {
    throw new Error("storage blocked");
  }

  setItem(): void {
    throw new Error("storage blocked");
  }
}

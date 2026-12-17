// Interval signals and the warm-up notice tone (WKT-21, NTC-03, NFR-29).
//
// WebAudio synthesis only: no audio files, no build assets, no dependency
// beyond the DOM (this module imports nothing, not even the string catalogue)
// and no `<audio>` element — every tone is an OscillatorNode through a GainNode
// envelope that avoids the click at onset and release.
//
// The patterns of WKT-21, driven by the `SignalDto.kind` values of the 100 ms
// `session_state` poll (RC-02, `ui/src/ipc.generated.ts`):
//
//   countdownStart       four short beeps on the short tone — `beep beep
//                        beep beep` — one second apart (an interval of 16 s or
//                        more about to end)
//   shortCountdownStart  one short beep — the `bip` of `bip, beeeep` (an
//                        interval of 15 s or less)
//   intervalBoundary     one LONG beep on the boundary tone, exactly on the
//                        boundary — the `beeeep` of both patterns; the
//                        boundary tone is always the same pitch
//   workoutEnd           one long beep on the boundary tone (the workout ends
//                        on the last beep, WKT-22)
//   noticeTone           one notice beep for the warm-up notice `noticeId`
//                        names (NTC-03) — only while that notice's `phase` is
//                        `warmup` and its `tone` flag is true
//
// A >= 15 s interval therefore sounds five beeps (four short from the
// countdown-start poll + the long one when the boundary poll arrives) and a
// short interval two (`bip` + the long boundary beep). The long beep is never
// scheduled by a timer: it is played when the core's `intervalBoundary` signal
// arrives, so it lands on the core's boundary and not on a UI estimate.
//
// The signal list of a poll is a delta ("one signal of a poll, consumed once
// per poll" — `SignalDto`). SignalDto carries no id field, so a signal's
// identity is derived from its three fields (`signalKey`: kind, block index,
// notice id): a duplicate in one poll or a signal repeated by the next poll is
// consumed once and never played twice. `reset()` starts a fresh ride (the
// 04 Workout screen calls it when it mounts).
//
// Three independent categories (WKT-21: a quiet ride is possible) live in
// `localStorage` under `AUDIO_FLAGS_KEY`, all on by default — there is no
// settings screen in v0.1, the flags exist for the surface that lands later.
//
// No tone ever carries information alone (NTC-03, NFR-29): every beep is
// paired with the visual element that is already on the 04 Workout screen —
// the interval remaining time and progress bar for the countdown and boundary,
// the summary opening for the workout end, and the notice dialog/badge/row for
// the warm-up notice. A switched-off category, a `work`-phase notice or a
// missing AudioContext is silent; silence is always safe because the visual
// signal stands on its own.

/** The three independent categories the athlete can switch off (WKT-21). */
export type AudioCategory = "countdown" | "workoutEnd" | "notice";

/** The three category flags; every one is independent and defaults to on. */
export type AudioFlags = Record<AudioCategory, boolean>;

/** Every category, in the order they are read and written. */
export const AUDIO_CATEGORIES: readonly AudioCategory[] = ["countdown", "workoutEnd", "notice"];

/** The localStorage key of the category flags. */
export const AUDIO_FLAGS_KEY = "statsbiker.audio.categories";

/** The signal kinds the core raises per poll (SignalDto.kind). */
export type SignalKind =
  | "countdownStart"
  | "shortCountdownStart"
  | "intervalBoundary"
  | "workoutEnd"
  | "noticeTone";

/** The structural part of SignalDto the tone module reads. */
export interface SignalLike {
  readonly kind: string;
  readonly blockIndex?: number | null;
  readonly noticeId?: string | null;
}

/** The structural part of NoticeDto the tone module reads. */
export interface NoticeLike {
  readonly id: string;
  readonly phase?: string | null;
  readonly tone?: boolean;
}

/** Which fixed tone a beep uses. */
export type BeepTone = "short" | "boundary" | "notice";

/** One synthesised beep of a pattern, scheduled relative to the poll. */
export interface ToneBeep {
  readonly tone: BeepTone;
  readonly category: AudioCategory;
  readonly frequencyHz: number;
  /** Milliseconds after the poll that consumed the signal; 0 = at once. */
  readonly offsetMs: number;
  readonly durationMs: number;
}

// ---- fixed tone values (no token layer: audio has no design tokens) -------

/** The short countdown tone (`beep` / `bip`), A5. */
export const SHORT_BEEP_HZ = 880;
/** The long boundary tone (`beeeep`) — its own pitch, always the same. */
export const BOUNDARY_BEEP_HZ = 1320;
/** The warm-up notice tone, E5 — distinct from both countdown tones. */
export const NOTICE_BEEP_HZ = 660;

export const SHORT_BEEP_MS = 100;
export const BOUNDARY_BEEP_MS = 450;
export const NOTICE_BEEP_MS = 300;

/**
 * The gap between the four short beeps of a `countdownStart` (WKT-21's
 * `beep, beep, beep, beep`): the core raises the signal when the countdown
 * starts and SignalDto carries no countdown length, so the four beeps are
 * placed one per second from that signal and the long beep follows the
 * core's own `intervalBoundary` signal.
 */
export const COUNTDOWN_BEEP_GAP_MS = 1000;

/** Peak gain of the envelope — audible without being loud. */
export const TONE_PEAK_GAIN = 0.2;
/** Attack / release of the envelope (ms); never more than a beep's quarter. */
export const TONE_RAMP_MS = 10;

// ---- storage (localStorage flags) -----------------------------------------

/** The structural part of Storage the flags need. */
export interface ToneStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

function defaultStorage(): ToneStorage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    // A browser that blocks storage on this origin throws on access.
    return null;
  }
}

/** All three categories on: the default on a fresh profile (WKT-21). */
export function defaultAudioFlags(): AudioFlags {
  return { countdown: true, workoutEnd: true, notice: true };
}

/**
 * The persisted category flags; a missing, malformed or partial entry keeps
 * the default (on) for every category it does not state as a boolean.
 */
export function readAudioFlags(storage: ToneStorage | null = defaultStorage()): AudioFlags {
  const flags = defaultAudioFlags();
  if (storage === null) return flags;
  let raw: string | null = null;
  try {
    raw = storage.getItem(AUDIO_FLAGS_KEY);
  } catch {
    return flags;
  }
  if (raw === null) return flags;
  let parsed: unknown = null;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return defaultAudioFlags();
  }
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
    return defaultAudioFlags();
  }
  const record = parsed as Record<string, unknown>;
  for (const category of AUDIO_CATEGORIES) {
    const value = record[category];
    if (typeof value === "boolean") flags[category] = value;
  }
  return flags;
}

/**
 * Persist a partial flag change and return the resulting flags. A storage
 * that refuses the write (quota, blocked origin) still returns the merged
 * value so the caller sees what was asked for.
 */
export function writeAudioFlags(
  patch: Partial<AudioFlags>,
  storage: ToneStorage | null = defaultStorage()
): AudioFlags {
  const next = readAudioFlags(storage);
  for (const category of AUDIO_CATEGORIES) {
    const value = patch[category];
    if (typeof value === "boolean") next[category] = value;
  }
  if (storage !== null) {
    try {
      storage.setItem(AUDIO_FLAGS_KEY, JSON.stringify(next));
    } catch {
      // A blocked or full storage leaves the in-memory answer; the next read
      // falls back to the defaults.
    }
  }
  return next;
}

// ---- signal → pattern ------------------------------------------------------

/** The category a signal kind belongs to, or null for an unknown kind. */
export function categoryOf(kind: string): AudioCategory | null {
  switch (kind) {
    case "countdownStart":
    case "shortCountdownStart":
    case "intervalBoundary":
      return "countdown";
    case "workoutEnd":
      return "workoutEnd";
    case "noticeTone":
      return "notice";
    default:
      return null;
  }
}

/**
 * A signal's identity for the consumed-once set: SignalDto has no id field, so
 * kind, block index and notice id together name it (every field the DTO has).
 */
export function signalKey(signal: SignalLike): string {
  const block = signal.blockIndex === null || signal.blockIndex === undefined ? "" : String(signal.blockIndex);
  const notice = signal.noticeId === null || signal.noticeId === undefined ? "" : signal.noticeId;
  return `${signal.kind}|${block}|${notice}`;
}

/** The beeps of one signal kind, with their offsets from the poll (WKT-21). */
export function beepsFor(signal: SignalLike): ToneBeep[] {
  const category = categoryOf(signal.kind);
  if (category === null) return [];
  switch (signal.kind) {
    case "countdownStart":
      return [0, 1, 2, 3].map((index) => ({
        tone: "short" as const,
        category,
        frequencyHz: SHORT_BEEP_HZ,
        offsetMs: index * COUNTDOWN_BEEP_GAP_MS,
        durationMs: SHORT_BEEP_MS
      }));
    case "shortCountdownStart":
      return [
        {
          tone: "short",
          category,
          frequencyHz: SHORT_BEEP_HZ,
          offsetMs: 0,
          durationMs: SHORT_BEEP_MS
        }
      ];
    case "intervalBoundary":
    case "workoutEnd":
      return [
        {
          tone: "boundary",
          category,
          frequencyHz: BOUNDARY_BEEP_HZ,
          offsetMs: 0,
          durationMs: BOUNDARY_BEEP_MS
        }
      ];
    case "noticeTone":
      return [
        {
          tone: "notice",
          category,
          frequencyHz: NOTICE_BEEP_HZ,
          offsetMs: 0,
          durationMs: NOTICE_BEEP_MS
        }
      ];
    default:
      return [];
  }
}

/**
 * NTC-03 / §9.5: a notice sounds a tone only while it is a warm-up notice with
 * audio enabled. A `work`-phase notice stays silent (the core raises no tone
 * signal for one; this gate holds if one arrives anyway), and a signal whose
 * notice is not in the poll cannot be proven warm-up, so it stays silent too.
 */
export function noticeAllowsTone(notice: NoticeLike | null | undefined): boolean {
  if (notice === null || notice === undefined) return false;
  return notice.phase === "warmup" && notice.tone === true;
}

function findNotice(
  notices: ReadonlyArray<NoticeLike> | null | undefined,
  noticeId: string | null | undefined
): NoticeLike | null {
  if (noticeId === null || noticeId === undefined) return null;
  const list = Array.isArray(notices) ? notices : [];
  return list.find((notice) => notice.id === noticeId) ?? null;
}

// ---- WebAudio surface (structural, so a fake context fits a test) ---------

/** The two AudioParam calls the envelope uses. */
export interface ToneAudioParam {
  setValueAtTime(value: number, endTime: number): unknown;
  linearRampToValueAtTime(value: number, endTime: number): unknown;
}

export interface ToneOscillatorNode {
  type: string;
  readonly frequency: ToneAudioParam;
  connect(destination: unknown): unknown;
  start(when?: number): void;
  stop(when?: number): void;
}

export interface ToneGainNode {
  readonly gain: ToneAudioParam;
  connect(destination: unknown): unknown;
}

/** The part of AudioContext the tone module uses. */
export interface ToneAudioContext {
  readonly currentTime: number;
  readonly destination: unknown;
  createOscillator(): ToneOscillatorNode;
  createGain(): ToneGainNode;
  resume?(): unknown;
  close?(): unknown;
}

/** Makes (or returns) the context a player schedules into; null = silent. */
export type ToneAudioContextFactory = () => ToneAudioContext | null;

interface AudioContextScope {
  AudioContext?: new () => unknown;
  webkitAudioContext?: new () => unknown;
}

/**
 * The browser's AudioContext, created lazily on the first beep (browsers only
 * allow one after a gesture and an idle page needs none). A runtime without
 * WebAudio — happy-dom, a locked-down webview — is silent, never an error.
 */
function browserAudioContext(): ToneAudioContext | null {
  const scope = globalThis as unknown as AudioContextScope;
  const Ctor = scope.AudioContext ?? scope.webkitAudioContext;
  if (Ctor === undefined) return null;
  try {
    return new Ctor() as unknown as ToneAudioContext;
  } catch {
    return null;
  }
}

// ---- the player ------------------------------------------------------------

export interface TonePlayerOptions {
  /** Context factory; defaults to the browser's AudioContext. */
  readonly createContext?: ToneAudioContextFactory;
  /** Flag storage; defaults to `localStorage`. */
  readonly storage?: () => ToneStorage | null;
}

function settle(result: unknown): void {
  if (
    result !== null &&
    typeof result === "object" &&
    "catch" in result &&
    typeof (result as { catch?: unknown }).catch === "function"
  ) {
    (result as Promise<unknown>).catch(() => {
      // resume()/close() reject when the page is not allowed audio: silence.
    });
  }
}

/**
 * The poll-driven tone player: feed it every `session_state` poll's `signals`
 * and `notices`; it plays each signal once, in its category, if the category
 * is on and the signal is audible.
 */
export class TonePlayer {
  readonly #createContext: ToneAudioContextFactory;
  readonly #storage: () => ToneStorage | null;
  #context: ToneAudioContext | null = null;
  readonly #consumed = new Set<string>();
  #scheduled: ToneOscillatorNode[] = [];

  constructor(options: TonePlayerOptions = {}) {
    this.#createContext = options.createContext ?? browserAudioContext;
    this.#storage = options.storage ?? defaultStorage;
  }

  /** The category flags in force for the next poll. */
  get flags(): AudioFlags {
    return readAudioFlags(this.#storage());
  }

  /** Switch one category on or off; persisted in localStorage (WKT-21). */
  setFlag(category: AudioCategory, enabled: boolean): AudioFlags {
    return writeAudioFlags({ [category]: enabled }, this.#storage());
  }

  /**
   * Consume one poll's signals and play the audible ones; returns the beeps
   * that were scheduled (empty when muted, gated or deduplicated).
   */
  consume(
    signals: ReadonlyArray<SignalLike> | null | undefined,
    notices?: ReadonlyArray<NoticeLike> | null
  ): ToneBeep[] {
    const list = Array.isArray(signals) ? signals : [];
    const flags = this.flags;
    const played: ToneBeep[] = [];
    for (const signal of list) {
      const category = categoryOf(signal.kind);
      if (category === null) continue;
      const key = signalKey(signal);
      // Consumed once, whether or not it sounded: a signal that arrives while
      // its category is off never replays when the category comes back on.
      if (this.#consumed.has(key)) continue;
      this.#consumed.add(key);
      if (!flags[category]) continue;
      if (category === "notice" && !noticeAllowsTone(findNotice(notices, signal.noticeId))) {
        continue;
      }
      const beeps = beepsFor(signal);
      if (beeps.length === 0) continue;
      if (!this.#play(beeps)) continue;
      played.push(...beeps);
    }
    return played;
  }

  /**
   * Start over for a new ride: forget the consumed signals, silence what is
   * still scheduled and drop the audio context (the next beep opens a fresh
   * one). The category flags are untouched — they are the athlete's settings.
   */
  reset(): void {
    this.#consumed.clear();
    for (const oscillator of this.#scheduled) {
      try {
        oscillator.stop();
      } catch {
        // Already stopped or never started: nothing left to silence.
      }
    }
    this.#scheduled = [];
    const context = this.#context;
    this.#context = null;
    if (context !== null && typeof context.close === "function") {
      try {
        settle(context.close());
      } catch {
        // Closing an already closed context: nothing to undo.
      }
    }
  }

  #openContext(): ToneAudioContext | null {
    let context: ToneAudioContext | null = null;
    try {
      context = this.#createContext();
    } catch {
      context = null;
    }
    this.#context = context;
    return context;
  }

  #play(beeps: ReadonlyArray<ToneBeep>): boolean {
    const context = this.#context ?? this.#openContext();
    if (context === null) return false;
    if (typeof context.resume === "function") {
      try {
        settle(context.resume());
      } catch {
        // A context that refuses to resume stays suspended: silent, no error.
      }
    }
    try {
      for (const beep of beeps) {
        const start = context.currentTime + beep.offsetMs / 1000;
        const end = start + beep.durationMs / 1000;
        const ramp = Math.min(TONE_RAMP_MS, beep.durationMs / 4) / 1000;
        const oscillator = context.createOscillator();
        const gain = context.createGain();
        oscillator.type = "sine";
        oscillator.frequency.setValueAtTime(beep.frequencyHz, start);
        gain.gain.setValueAtTime(0, start);
        gain.gain.linearRampToValueAtTime(TONE_PEAK_GAIN, start + ramp);
        gain.gain.setValueAtTime(TONE_PEAK_GAIN, end - ramp);
        gain.gain.linearRampToValueAtTime(0, end);
        oscillator.connect(gain);
        gain.connect(context.destination);
        oscillator.start(start);
        oscillator.stop(end);
        this.#scheduled.push(oscillator);
      }
      return true;
    } catch {
      // A context that cannot build nodes is silent rather than fatal.
      return false;
    }
  }
}

/** The one player the 04 Workout screen feeds with every poll. */
export const tones = new TonePlayer();

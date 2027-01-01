// <sb-app-shell> live-transport tests (UI-22, plan §3 order 32): the five
// routes driven against a transport stubbed at the BE-06 command boundary —
// not the fixture table — proving that every screen renders from the command
// answers in sequence and that the ride controls call the live wrappers
// (`go`, `pause`, `resume`, `next_block`, `step_scale`, `finish_ride`,
// `ride_summary`), the guarded mid-workout leave opens the DialogDanger and
// sends nothing until confirm (cancel keeps the ride recording), confirm
// finalises the ride (finish_ride, never discards it) and opens the summary,
// and a session-finished transition routes to the summary as soon as its DTO
// is available. No fixture transport is installed anywhere in this file.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import chooseFixture from "../tests/fixtures/choose-workout.json";
import clusterStateFixture from "../tests/fixtures/cluster-state.json";
import clusterStateEmptyFixture from "../tests/fixtures/cluster-state-empty.json";
import clusterMirrorRideFixture from "../tests/fixtures/cluster-state-mirror-ride.json";
import clusterMirrorRideFinishedFixture from "../tests/fixtures/cluster-state-mirror-ride-finished.json";
import homeFixture from "../tests/fixtures/home-state.json";
import libraryFixture from "../tests/fixtures/workout-library.json";
import preRideFixture from "../tests/fixtures/pre-ride-check.json";
import sessionFixture from "../tests/fixtures/session-state.json";
import sessionFreeFixture from "../tests/fixtures/session-state-free.json";
import noticeFixture from "../tests/fixtures/session-state-notice.json";
import summaryFixture from "../tests/fixtures/summary.json";
import { CLUSTER_POLL_MS, POLL_INTERVAL_MS, SbAppShell } from "./app";
import { t } from "./copy/strings";
import { WORKOUT_ACTIONS } from "./screens/Workout";
import {
  setTransport,
  type CapabilitiesDto,
  type ClusterRideDto,
  type ClusterStateDto,
  type HomeDto,
  type PreRideDto,
  type SessionStateDto,
  type SummaryDto,
  type Transport,
  type WorkoutLibraryDto
} from "./ipc";

// issue 507: the boot chain races each of its three start reads against the boot
// deadline, which costs one more microtask turn per read; 30 turns keep the
// helper above the whole chain (capabilities → athlete_settings → setup_state
// → home mount).
const flush = async (turns = 30): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Call {
  command: string;
  args: Record<string, unknown> | undefined;
}

interface LiveBackend {
  calls: Call[];
  transport: Transport;
  /** The home DTO `home_state` answers with; the unfinished-ride offer is mutable. */
  home: HomeDto;
  /** The snapshot `session_state` (and the ride commands) answer with. */
  session: SessionStateDto;
  /** Set when `finish_ride` ran (or a ride was saved); `ride_summary` rejects before that. */
  finished: SummaryDto | null;
  /** When true `end_workout` answers `decisionRequired` (SYNC-18, short ride). */
  endDecision: boolean;
  /** A mode switch `set_control_mode` refuses, by requested mode (the core's ErrorDto message). */
  refuseMode: Partial<Record<"erg" | "sim", string>>;
  /** A ride command refused by name (issue 287), e.g. `step_scale`: the core's ErrorDto message. */
  refuseCommand: Partial<Record<string, string>>;
  /** While set, the next command of this name waits until `ready()` is called. */
  hold: { command: string; ready?: () => void } | null;
  /** When true `set_control_mode` answers the snapshot unchanged (a silent no-op). */
  ignoreMode: boolean;
  /** The `cluster_state` answer (CS-13): the ride's 100 ms session read. */
  cluster: ClusterStateDto;
}

/**
 * An in-memory stand-in for the BE-06 command surface: each command mutates
 * its state and answers the DTO the real shell would answer, and every call
 * is recorded in order.
 */
function liveBackend(): LiveBackend {
  const backend: LiveBackend = {
    calls: [],
    home: structuredClone(homeFixture) as unknown as HomeDto,
    session: structuredClone(sessionFixture) as unknown as SessionStateDto,
    finished: null,
    endDecision: false,
    refuseMode: {},
    refuseCommand: {},
    hold: null,
    ignoreMode: false,
    cluster: structuredClone(clusterStateFixture) as unknown as ClusterStateDto,
    transport: undefined as unknown as Transport
  };
  const answer = (
    command: string,
    args: Record<string, unknown> | undefined
  ): Promise<unknown> => {
    const refused = backend.refuseCommand[command];
    if (refused !== undefined) {
      return Promise.reject({ message: refused, retryable: false });
    }
    switch (command) {
      case "capabilities":
        return Promise.resolve({ ble: false, ant: false, platform: "linux" } as CapabilitiesDto);
      case "home_state":
        return Promise.resolve(structuredClone(backend.home));
      case "workout_library":
        return Promise.resolve(structuredClone(libraryFixture) as unknown as WorkoutLibraryDto);
      case "choose_workout":
      case "set_repeats":
        return Promise.resolve(structuredClone(chooseFixture) as unknown as PreRideDto);
      case "pre_ride_check":
        return Promise.resolve(structuredClone(preRideFixture) as unknown as PreRideDto);
      case "save_settings":
        // Issue 461: the answer carries the rebuilt athlete settings read and
        // the rebuilt pre-ride check while a workout is selected.
        return Promise.resolve({
          settings: structuredClone(preRideFixture),
          preRide: structuredClone(preRideFixture)
        });
      case "go": {
        const mode = args?.controlMode === "sim" ? "sim" : "erg";
        backend.session = {
          ...backend.session,
          state: "running",
          paused: false,
          inLeadIn: false,
          controlMode: mode,
          enforcing: mode === "erg",
          writtenTargetW: mode === "erg" ? backend.session.targetW : null
        };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "set_screen_awake":
        // The workout screen's display-awake flag (BE-102, PLT-22): a no-op ack.
        return Promise.resolve(null);
      case "set_fullscreen":
        // Issue 794: the shell owns the window fullscreen state; the ack is
        // stateless like the real command.
        return Promise.resolve(null);
      case "session_state":
        return Promise.resolve(structuredClone(backend.session));
      case "cluster_state":
        return Promise.resolve(structuredClone(backend.cluster));
      case "start_free_ride": {
        backend.session = structuredClone(sessionFreeFixture) as unknown as SessionStateDto;
        return Promise.resolve(structuredClone(backend.session));
      }
      case "set_gear": {
        const gear = typeof args?.gear === "number" ? args.gear : 0;
        backend.session = {
          ...backend.session,
          live:
            backend.session.live === null
              ? null
              : { ...backend.session.live, gearLevel: gear }
        };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "set_free_target": {
        const targetW =
          typeof args?.targetW === "number" ? args.targetW : backend.session.targetW;
        backend.session = {
          ...backend.session,
          targetW,
          writtenTargetW:
            backend.session.controlMode === "erg" ? targetW : backend.session.writtenTargetW
        };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "set_control_mode": {
        const mode = args?.mode === "sim" ? "sim" : "erg";
        const refusal = backend.refuseMode[mode];
        if (refusal !== undefined) {
          return Promise.reject({ message: refusal, retryable: false });
        }
        if (backend.ignoreMode) return Promise.resolve(structuredClone(backend.session));
        const freeRide = backend.session.live?.freeRide === true;
        const targetW =
          freeRide && mode === "erg" && backend.session.targetW === null
            ? backend.session.effectiveFtpW
            : backend.session.targetW;
        // The SIM gear of either ride kind (WKT-26, issue 346): the switch to SIM
        // selects gear 2 (unknown watt/gear relation), ERG reports none.
        const live =
          backend.session.live === null
            ? null
            : {
                ...backend.session.live,
                gearLevel: mode === "sim" ? (backend.session.live.gearLevel ?? 2) : null
              };
        backend.session = {
          ...backend.session,
          controlMode: mode,
          enforcing: mode === "erg",
          setpoint: mode === "erg" ? "requested" : "idle",
          targetW,
          writtenTargetW: mode === "erg" ? targetW : null,
          live
        };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "notice_action": {
        const noticeId = typeof args?.noticeId === "string" ? args.noticeId : "";
        const action = args?.action === "sim" ? "sim" : "pause";
        const notices = backend.session.live?.notices ?? [];
        const open = notices.find(
          (notice) => notice.id === noticeId && notice.state !== "resolved"
        );
        if (open === undefined) {
          return Promise.reject({
            message: `no open notice with id ${noticeId}`,
            retryable: false
          });
        }
        if (open.actionability !== "actionable") {
          return Promise.reject({
            message: `notice ${noticeId} offers no action`,
            retryable: false
          });
        }
        open.state = "acknowledged";
        backend.session =
          action === "sim"
            ? {
                ...backend.session,
                controlMode: "sim",
                enforcing: false,
                setpoint: "idle",
                writtenTargetW: null
              }
            : {
                ...backend.session,
                paused: true,
                inLeadIn: false,
                writtenTargetW: 41
              };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "pause": {
        backend.session = {
          ...backend.session,
          paused: true,
          inLeadIn: false,
          writtenTargetW: 41
        };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "resume": {
        backend.session = {
          ...backend.session,
          paused: false,
          inLeadIn: true,
          writtenTargetW: 203
        };
        if (backend.session.live !== null) {
          backend.session.live = { ...backend.session.live, leadInRemainingMs: 5000 };
        }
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
      case "step_scale": {
        const delta = typeof args?.delta === "number" ? args.delta : 0;
        backend.session = {
          ...backend.session,
          scalePercent: backend.session.scalePercent + delta
        };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "reopen_notice": {
        const noticeId = typeof args?.noticeId === "string" ? args.noticeId : "";
        const notices = backend.session.live?.notices ?? [];
        const open = notices.find(
          (notice) => notice.id === noticeId && notice.state !== "resolved"
        );
        if (open === undefined) {
          return Promise.reject({
            message: `no open notice with id ${noticeId}`,
            retryable: false
          });
        }
        open.raisedAtMs = backend.session.elapsedMs;
        open.clearsAtMs = open.raisedAtMs + 8000;
        return Promise.resolve(structuredClone(backend.session));
      }
      case "finish_ride": {
        backend.finished = structuredClone(summaryFixture) as unknown as SummaryDto;
        backend.session = { ...backend.session, state: "idle", paused: false, inLeadIn: false };
        return Promise.resolve(structuredClone(backend.finished));
      }
      case "end_workout": {
        // SYNC-18: the core decides whether the short-ride dialog is due.
        if (backend.endDecision) return Promise.resolve({ outcome: "decisionRequired" });
        backend.finished = structuredClone(summaryFixture) as unknown as SummaryDto;
        backend.session = { ...backend.session, state: "idle", paused: false, inLeadIn: false };
        return Promise.resolve({
          outcome: "finished",
          summary: structuredClone(backend.finished)
        });
      }
      case "resolve_end_decision": {
        if (args?.decision === "discard") {
          backend.finished = null;
          backend.session = { ...backend.session, state: "idle", paused: false, inLeadIn: false };
          return Promise.resolve({
            outcome: "discarded",
            session: structuredClone(backend.session)
          });
        }
        backend.finished = structuredClone(summaryFixture) as unknown as SummaryDto;
        backend.session = { ...backend.session, state: "idle", paused: false, inLeadIn: false };
        return Promise.resolve({
          outcome: "saved",
          summary: structuredClone(backend.finished)
        });
      }
      case "resume_unfinished_ride": {
        // Resume continues the same ride id (DATA-01, BE-27): the session is
        // running again on the id the home banner offered.
        const rideId = typeof args?.rideId === "string" ? args.rideId : "";
        backend.home.unfinishedRideId = null;
        backend.session = { ...backend.session, state: "running", rideId };
        return Promise.resolve(structuredClone(backend.session));
      }
      case "start_fresh": {
        // Start fresh finalises the recovered ride and answers its summary.
        backend.home.unfinishedRideId = null;
        backend.finished = structuredClone(summaryFixture) as unknown as SummaryDto;
        return Promise.resolve(structuredClone(backend.finished));
      }
      case "ride_summary": {
        if (backend.finished === null) {
          return Promise.reject({ message: "no ride has finished yet", retryable: false });
        }
        return Promise.resolve(structuredClone(backend.finished));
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
    const hold = backend.hold;
    if (hold !== null && hold.command === command) {
      backend.hold = null;
      return new Promise<unknown>((resolve, reject) => {
        hold.ready = () => {
          Promise.resolve(answer(command, args)).then(resolve, reject);
        };
      });
    }
    return answer(command, args);
  };
  return backend;
}

function createShell(attributes: Record<string, string> = {}): SbAppShell {
  const shell = document.createElement("sb-app-shell") as SbAppShell;
  for (const [name, value] of Object.entries(attributes)) shell.setAttribute(name, value);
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

const originalWidth = window.innerWidth;

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  (window as unknown as { innerWidth: number }).innerWidth = originalWidth;
  vi.useRealTimers();
});

describe("live shell — the five routes on the BE-06 command surface (UI-22)", () => {
  it("opens the free-ride step from Home and starts the SIM ride only after the 5 s countdown (WKT-26, BE-22)", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    setTransport(backend.transport);
    const shell = createShell();
    await flush();

    // Home offers the free ride (canFreeRide in the fixture) beside Start.
    const freeRide = shell.querySelector(
      "sb-screen-home .sb-screen-home__actions > sb-button-secondary"
    );
    expect(freeRide).not.toBeNull();
    click(freeRide);
    await flush();

    // The tap opens the free-ride start step: no command yet, no workout.
    expect(shell.route).toBe("freeRideStart");
    expect(commands(backend.calls)).not.toContain("start_free_ride");
    expect(shell.querySelector("sb-screen-free-ride-start")).not.toBeNull();
    expect(shell.querySelector("sb-screen-workout")).toBeNull();

    click(shell.querySelector("sb-screen-free-ride-start sb-button-primary"));
    await flush();
    await vi.advanceTimersByTimeAsync(4999);
    await flush();
    expect(commands(backend.calls)).not.toContain("start_free_ride");
    expect(shell.route).toBe("freeRideStart");

    await vi.advanceTimersByTimeAsync(1);
    await flush();
    await flush();
    await flush();

    // The launch calls `start_free_ride` first — never a bare route change —
    // and the workout route mounts with the returned snapshot.
    const calls = commands(backend.calls);
    expect(calls.filter((command) => command === "start_free_ride")).toHaveLength(1);
    expect(calls.indexOf("start_free_ride")).toBeLessThan(calls.indexOf("session_state"));
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    const screen = shell.querySelector("sb-screen-workout");
    expect(screen?.getAttribute("data-ride")).toBe("free");
    // No plan: no zone bar, no scale stepper, the greyed gauge and the
    // resistance stat instead of the remaining interval time.
    expect(shell.querySelector("sb-screen-workout sb-zone-progress-bar")).toBeNull();
    expect(shell.querySelector("sb-screen-workout sb-scale-stepper")).toBeNull();
    expect(shell.querySelector("sb-screen-workout sb-gauge")?.hasAttribute("greyed")).toBe(true);
    expect(shell.querySelector("sb-screen-workout .sb-ride-header h1")?.textContent).toBe(
      t("screens.workout.freeRide")
    );
    expect(shell.querySelector("sb-screen-workout")?.textContent).toContain("3");
    expect(shell.querySelector("sb-screen-workout .sb-bottom-bar-two-action__slot-secondary")?.hasAttribute("hidden")).toBe(true);

    // The free ride's shared stepper is the SIM gear control and calls
    // `set_gear` with the DTO's gearLevel plus the stepper's step
    // (WKT-26, operator decision 2026-12-23); the screen re-renders from the
    // answer's DTO.
    const stepper = shell.querySelector("sb-screen-workout sb-stepper");
    expect(stepper).not.toBeNull();
    click(stepper?.querySelector(".sb-stepper__button-plus") ?? null);
    await flush();
    await flush();
    expect(
      backend.calls.filter((call) => call.command === "set_gear").at(-1)?.args
    ).toEqual({ gear: 4 });
    expect(shell.querySelector("sb-screen-workout .sb-stepper__value")?.textContent).toBe("4");

    // SIM → ERG runs `set_control_mode`; the answer opens the free ride's
    // manual target at the effective FTP (225 W): the band stepper becomes the
    // watt target and its step calls `set_free_target` with the new watts.
    const modeSwitch = shell.querySelector("sb-screen-workout sb-segmented-control");
    click(modeSwitch?.querySelector('[data-option="erg"]') ?? null);
    await flush();
    await flush();
    expect(
      backend.calls.filter((call) => call.command === "set_control_mode").at(-1)?.args
    ).toEqual({ mode: "erg" });
    const targetStepper = shell.querySelector("sb-screen-workout sb-stepper");
    expect(targetStepper?.getAttribute("unit")).toBe("W");
    expect(shell.querySelector("sb-screen-workout .sb-stepper__value")?.textContent).toBe("225");
    click(targetStepper?.querySelector(".sb-stepper__button-plus") ?? null);
    await flush();
    await flush();
    expect(
      backend.calls.filter((call) => call.command === "set_free_target").at(-1)?.args
    ).toEqual({ targetW: 230 });
    expect(shell.querySelector("sb-screen-workout .sb-stepper__value")?.textContent).toBe("230");
    // The target readout in the band reads from the DTO's answer too.
    expect(shell.querySelector("sb-screen-workout .sb-screen-workout__target-value")?.textContent).toBe(
      "230 W"
    );

    // A malformed free-ride action (missing or non-numeric value) is dropped,
    // never sent to the core.
    const beforeMalformed = backend.calls.length;
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: WORKOUT_ACTIONS.freeTargetUp } })
    );
    shell.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: WORKOUT_ACTIONS.freeTargetUp, targetW: Number.NaN }
      })
    );
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: WORKOUT_ACTIONS.resistanceUp } })
    );
    shell.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: WORKOUT_ACTIONS.resistanceUp, gear: "hot" }
      })
    );
    await flush();
    expect(backend.calls).toHaveLength(beforeMalformed);
  });

  it("resumes the ride a crash left unfinished from the home banner (DATA-01, BE-27)", async () => {
    const backend = liveBackend();
    backend.home.unfinishedRideId = "ride-2026-12-15-01";
    setTransport(backend.transport);
    const shell = createShell();
    await flush();

    // The banner renders and its Resume button calls `resume_unfinished_ride`
    // with the ride id the home DTO offered — never a bare route change.
    const banner = shell.querySelector("sb-screen-home sb-unfinished-ride-offer");
    expect(banner).not.toBeNull();
    const buttons = shell.querySelectorAll(
      "sb-screen-home sb-unfinished-ride-offer .sb-unfinished-offer__actions > sb-button-secondary"
    );
    expect(buttons).toHaveLength(2);
    click(buttons[0] ?? null);
    await flush();

    const call = backend.calls.find((entry) => entry.command === "resume_unfinished_ride");
    expect(call).toBeDefined();
    expect(call?.args).toEqual({ rideId: "ride-2026-12-15-01" });
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    const calls = commands(backend.calls);
    expect(calls.indexOf("resume_unfinished_ride")).toBeLessThan(calls.indexOf("session_state"));
  });

  it("starts fresh from the home banner by finalising the recovered ride first (DATA-01, BE-27)", async () => {
    const backend = liveBackend();
    backend.home.unfinishedRideId = "ride-2026-12-15-01";
    setTransport(backend.transport);
    const shell = createShell();
    await flush();

    const buttons = shell.querySelectorAll(
      "sb-screen-home sb-unfinished-ride-offer .sb-unfinished-offer__actions > sb-button-secondary"
    );
    expect(buttons).toHaveLength(2);
    click(buttons[1] ?? null);
    await flush();

    // `start_fresh` runs before the chooser opens: a new ride can only be
    // minted after the recovered one is finalised.
    const calls = commands(backend.calls);
    expect(calls).toContain("start_fresh");
    expect(calls.indexOf("start_fresh")).toBeLessThan(calls.indexOf("workout_library"));
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
  });

  it("renders the routes from the live command answers in sequence and wires every ride control", async () => {
    const backend = liveBackend();
    setTransport(backend.transport);
    const shell = createShell();
    await flush();

    // Route 1: Home from `home_state`: the screen paints on the first render
    // and issues its own read at once (issue 563), alongside the background
    // start reads `capabilities`, `athlete_settings`, `setup_state` — none of
    // them gates the painted screen.
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
    expect(commands(backend.calls)).toEqual([
      "capabilities",
      "home_state",
      // Issue 695: the app-level cluster watch starts with the first screen
      // mount (one read in flight on every route, 1 s while no session
      // exists).
      "cluster_state",
      "athlete_settings",
      "setup_state"
    ]);

    // Route 2: Choose workout from `workout_library`, `choose_workout`.
    click(shell.querySelector("sb-screen-home sb-button-primary"));
    await flush();
    expect(shell.querySelector("sb-screen-choose-workout")).not.toBeNull();
    expect(commands(backend.calls)).toEqual([
      "capabilities",
      "home_state",
      "cluster_state",
      "athlete_settings",
      "setup_state",
      "workout_library",
      // issue 462 finding 11: the chooser also reads the unfinished-ride gate.
      "home_state"
    ]);

    click(shell.querySelector("sb-screen-choose-workout .sb-screen-choose-workout__row sb-list-tile"));
    await flush();
    expect(commands(backend.calls)).toContain("choose_workout");
    click(
      shell.querySelector(
        "sb-screen-choose-workout .sb-screen-choose-workout__detail sb-button-primary"
      )
    );
    await flush();

    // Route 3: Pre-ride check from `pre_ride_check`; GO calls `go` first.
    expect(shell.querySelector("sb-screen-pre-ride-check")).not.toBeNull();
    expect(commands(backend.calls)).toContain("pre_ride_check");
    // The pre-ride control-mode override (WKT-17) travels on the GO detail
    // into `invoke("go", { controlMode })` instead of being dropped.
    click(shell.querySelector("sb-screen-pre-ride-check .sb-segmented-control__option-sim"));
    await flush();
    click(shell.querySelector("sb-screen-pre-ride-check sb-button-primary"));
    await flush();

    // Route 4: 04 Workout from the `go` snapshot and the 100 ms poll.
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    const goCall = backend.calls.find((call) => call.command === "go");
    expect(goCall?.args).toEqual({ controlMode: "sim" });
    const afterGo = commands(backend.calls);
    // The workout route mounts right after `go` and immediately holds the
    // display awake (BE-102, PLT-22); the 100 ms poll follows.
    expect(afterGo.slice(afterGo.indexOf("go"), afterGo.indexOf("go") + 3)).toEqual([
      "go",
      "set_screen_awake",
      "session_state"
    ]);
    const session = sessionFixture as unknown as SessionStateDto;
    expect(shell.querySelector("sb-screen-workout .sb-ride-header h1")?.textContent).toBe(
      session.plan?.blocks[session.blockIndex ?? 0]?.label
    );

    // The in-ride ERG↔SIM switch (WKT-18, §8.8): the SegmentedControl's
    // `mode` action calls `set_control_mode` and the screen follows the
    // returned snapshot. GO carried the pre-ride SIM override, so the ride
    // starts in SIM; switch to ERG and back to SIM.
    const modeSwitch = (): Element | null =>
      shell.querySelector("sb-screen-workout sb-segmented-control");
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("sim");
    click(modeSwitch()?.querySelector('[data-option="erg"]') ?? null);
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "set_control_mode",
      args: { mode: "erg" }
    });
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("erg");
    click(modeSwitch()?.querySelector('[data-option="sim"]') ?? null);
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "set_control_mode",
      args: { mode: "sim" }
    });
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("sim");

    // In SIM the planned ride's band carries the gear stepper and its step
    // calls `set_gear` with the DTO's gearLevel plus the step (WKT-26, issue 346).
    expect(shell.querySelector("sb-screen-workout sb-scale-stepper")).toBeNull();
    const simGear = shell.querySelector("sb-screen-workout sb-stepper");
    // Issue 349: the gear stepper has no label line; the subject is its name.
    expect(simGear?.querySelector<HTMLElement>(".sb-stepper__label")?.hidden).toBe(true);
    expect(simGear?.querySelector(".sb-stepper__button-plus")?.getAttribute("aria-label")).toBe(
      "Increase RESISTANCE"
    );
    expect(simGear?.querySelector(".sb-stepper__unit")?.textContent).toBe("/ 9");
    click(simGear?.querySelector(".sb-stepper__button-plus") ?? null);
    await flush();
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "set_gear",
      args: { gear: 3 }
    });
    expect(shell.querySelector("sb-screen-workout .sb-stepper__value")?.textContent).toBe("3");
    // Back to ERG for the scale presses below: the ScaleStepper returns.
    click(modeSwitch()?.querySelector('[data-option="erg"]') ?? null);
    await flush();
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("erg");
    expect(shell.querySelector("sb-screen-workout sb-stepper")).toBeNull();

    // Pause → `pause`, then the paused card's Continue → `resume`.
    click(shell.querySelector(".sb-bottom-bar-two-action__slot-primary"));
    await flush();
    expect(commands(backend.calls).slice(-1)).toEqual(["pause"]);
    expect(shell.querySelector<HTMLElement>(".sb-screen-workout__scrim")?.hidden).toBe(false);
    click(shell.querySelector("sb-dialog-form sb-button-primary"));
    await flush();
    expect(commands(backend.calls).slice(-1)).toEqual(["resume"]);

    // Next → `next_block`; the two scale presses → `step_scale` with ±1.
    const beforeSkip = backend.session.blockIndex ?? 0;
    click(shell.querySelector(".sb-bottom-bar-two-action__slot-secondary"));
    await flush();
    expect(commands(backend.calls).slice(-1)).toEqual(["next_block"]);
    // The skip replaces the current block: the snapshot advances the block
    // cursor and the screen renders the next block's name (operator report
    // 2026-12-19 — Skip must jump to the next block).
    const screenAfterSkip = shell.querySelector("sb-screen-workout") as
      | (HTMLElement & { dto: SessionStateDto | null })
      | null;
    expect(screenAfterSkip?.dto?.blockIndex).toBe(beforeSkip + 1);
    const blocks = backend.session.plan?.blocks ?? [];
    expect(shell.querySelector("sb-screen-workout .sb-ride-header h1")?.textContent).toBe(
      blocks[beforeSkip + 1]?.label
    );
    click(shell.querySelector("sb-screen-workout sb-scale-stepper .sb-scale-stepper__button-plus"));
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "step_scale",
      args: { delta: 1 }
    });
    click(shell.querySelector("sb-screen-workout sb-scale-stepper .sb-scale-stepper__button-minus"));
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "step_scale",
      args: { delta: -1 }
    });

    // End workout (paused card, one tap) → `end_workout` → summary route.
    // The ride is long enough (the core answers `finished`): no dialog.
    click(shell.querySelector(".sb-bottom-bar-two-action__slot-primary"));
    await flush();
    click(shell.querySelector("sb-dialog-form sb-button-secondary"));
    await flush();

    // Route 5: 05 Summary from the finalised ride (`ride_summary`).
    expect(shell.querySelector("sb-screen-summary")).not.toBeNull();
    const afterFinish = commands(backend.calls);
    expect(afterFinish).toContain("end_workout");
    expect(afterFinish).not.toContain("resolve_end_decision");
    expect(afterFinish.indexOf("ride_summary")).toBeGreaterThan(afterFinish.indexOf("end_workout"));
    expect(shell.querySelector("sb-screen-summary")?.textContent).toContain(
      t("screens.summary.title")
    );
    // The live post-ride summary keeps Quit (header text action) and Done (the
    // one primary) — only the finalised ride has them (PLT-16, UI-28).
    const quit = shell.querySelector<HTMLButtonElement>(
      "sb-screen-summary sb-screen-header-phone .sb-screen-header-phone__action"
    );
    expect(quit?.hidden).toBe(false);
    expect(quit?.getAttribute("aria-label")).toBe("Quit");
    expect(shell.querySelector("sb-screen-summary sb-button-primary")?.textContent?.trim()).toBe(
      "Done"
    );
    click(shell.querySelector("sb-screen-summary sb-button-primary"));
    await flush();
    expect(shell.querySelector("sb-screen-summary")).toBeNull();
  });

  it("applies a successful set_control_mode answer to the workout screen without the error state", async () => {
    // Operator report 2026-12-20: switching ERG → SIM mid-workout must follow
    // the shell's answer and never drop into the #fail error state.
    const backend = liveBackend();
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    const modeSwitch = (): Element | null =>
      shell.querySelector("sb-screen-workout sb-segmented-control");
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("erg");
    expect(shell.error).toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(true);

    // One click on SIM sends `set_control_mode` and applies the returned
    // snapshot (SIM, nothing enforced) to the mounted screen.
    click(modeSwitch()?.querySelector('[data-option="sim"]') ?? null);
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "set_control_mode",
      args: { mode: "sim" }
    });
    const screen = shell.querySelector("sb-screen-workout") as
      | (HTMLElement & { dto: SessionStateDto | null })
      | null;
    expect(screen?.dto?.controlMode).toBe("sim");
    expect(screen?.dto?.enforcing).toBe(false);
    expect(screen?.dto?.setpoint).toBe("idle");
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("sim");
    // No #fail: the shell stays in the ride, the error view stays hidden.
    expect(shell.error).toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(true);
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
  });

  it("keeps the ride mounted when SIM → ERG is refused without a trainer (operator report 2026-12-20)", async () => {
    // The operator's crash: ride in SIM, tap ERG with no trainer connected →
    // the core refuses `set_control_mode` with DEV-05 "no device connected".
    // The shell must stay on the ride, keep polling, flip the switch back to
    // SIM and name the cause in the reserved notice row — never #fail.
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.session = {
      ...backend.session,
      controlMode: "sim",
      enforcing: false,
      setpoint: "idle",
      writtenTargetW: null
    };
    backend.refuseMode = { erg: "unsupported: no device connected" };
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    const modeSwitch = (): Element | null =>
      shell.querySelector("sb-screen-workout sb-segmented-control");
    expect(shell.route).toBe("workout");
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("sim");

    click(modeSwitch()?.querySelector('[data-option="erg"]') ?? null);
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "set_control_mode",
      args: { mode: "erg" }
    });

    // No crash: the error state stays null and hidden, the route stays
    // `workout` and the screen stays mounted.
    expect(shell.error).toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(true);
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();

    // The optimistic switch fell back to the DTO's mode, and the reserved
    // notice row names the cause.
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("sim");
    const hint = shell.querySelector("sb-screen-workout sb-notice");
    expect(hint).not.toBeNull();
    expect(hint?.getAttribute("data-tone")).toBe("warning");
    expect(hint?.querySelector(".sb-notice__label")?.textContent).toBe(
      t("screens.workout.modeError.label")
    );
    expect(hint?.querySelector(".sb-notice__cause")?.textContent).toBe(
      t("screens.workout.modeError.noDevice")
    );

    // The poll keeps running after the refusal.
    const pollsBefore = commands(backend.calls).filter((c) => c === "session_state").length;
    await vi.advanceTimersByTimeAsync(200);
    await flush();
    expect(commands(backend.calls).filter((c) => c === "session_state").length).toBeGreaterThan(
      pollsBefore
    );
    expect(shell.error).toBeNull();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
  });

  it("keeps the ride mounted when ERG → SIM is refused by a trainer without simulation control", async () => {
    const backend = liveBackend();
    backend.refuseMode = {
      sim: "unsupported: the trainer does not expose simulation control (SIM); staying in ERG"
    };
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    const modeSwitch = (): Element | null =>
      shell.querySelector("sb-screen-workout sb-segmented-control");
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("erg");

    click(modeSwitch()?.querySelector('[data-option="sim"]') ?? null);
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "set_control_mode",
      args: { mode: "sim" }
    });
    expect(shell.error).toBeNull();
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    // Stays in ERG; the rail/status row names the §8.8 rule 5 cause.
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("erg");
    const hint = shell.querySelector("sb-screen-workout sb-notice");
    expect(hint?.querySelector(".sb-notice__cause")?.textContent).toBe(
      t("screens.workout.modeError.simUnsupported")
    );

    // The next switch that the trainer accepts clears the hint and follows
    // the core's snapshot.
    backend.refuseMode = {};
    click(modeSwitch()?.querySelector('[data-option="sim"]') ?? null);
    await flush();
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("sim");
    expect(shell.querySelector("sb-screen-workout sb-notice")).toBeNull();
    expect(shell.error).toBeNull();
  });

  it("keeps a real write fault on a connected trainer an error hint, still without a crash", async () => {
    const backend = liveBackend();
    backend.refuseMode = { sim: "timed out after 2000 ms" };
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    const modeSwitch = (): Element | null =>
      shell.querySelector("sb-screen-workout sb-segmented-control");
    click(modeSwitch()?.querySelector('[data-option="sim"]') ?? null);
    await flush();

    // A genuine fault is still an error to the rider (danger tone, the core's
    // reason), but the ride is not unmounted.
    expect(shell.error).toBeNull();
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("erg");
    const hint = shell.querySelector("sb-screen-workout sb-notice");
    expect(hint?.getAttribute("data-tone")).toBe("danger");
    expect(hint?.querySelector(".sb-notice__label")?.textContent).toBe(
      t("screens.workout.modeError.label")
    );
    expect(hint?.querySelector(".sb-notice__cause")?.textContent).toBe("timed out after 2000 ms");
  });

  it("keeps the ride mounted when step_scale is refused while paused or at a bound (issue 287)", async () => {
    // A refusal is an ordinary answer from the core (the tap raced a pause or
    // the 200 % bound): the ride stays mounted, the optimistic step falls back
    // to the last DTO, the poll keeps running and the reserved notice box
    // names the cause — never the shell error screen.
    vi.useFakeTimers();
    const backend = liveBackend();
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    const screen = (): (HTMLElement & { dto: SessionStateDto | null }) | null =>
      shell.querySelector("sb-screen-workout");
    const plus = (): Element | null =>
      shell.querySelector("sb-screen-workout sb-scale-stepper .sb-scale-stepper__button-plus");
    expect(screen()?.dto?.scalePercent).toBe(100);

    for (const cause of ["ride is paused", "scale is already at the 200 % bound"]) {
      backend.refuseCommand = { step_scale: cause };
      click(plus());
      await flush();

      expect(backend.calls[backend.calls.length - 1]).toEqual({
        command: "step_scale",
        args: { delta: 1 }
      });
      expect(shell.error).toBeNull();
      expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(true);
      expect(shell.route).toBe("workout");
      expect(screen()).not.toBeNull();
      // The core's DTO stays authoritative: the optimistic +1 is rolled back.
      expect(screen()?.dto?.scalePercent).toBe(100);
      const hint = shell.querySelector("sb-screen-workout sb-notice");
      expect(hint).not.toBeNull();
      expect(hint?.getAttribute("data-tone")).toBe("warning");
      expect(hint?.querySelector(".sb-notice__label")?.textContent).toBe(
        t("screens.workout.commandError.label")
      );
      expect(hint?.querySelector(".sb-notice__cause")?.textContent).toBe(cause);
      // A refusal never stops the poll.
      const pollsBefore = commands(backend.calls).filter((c) => c === "session_state").length;
      await vi.advanceTimersByTimeAsync(200);
      await flush();
      expect(
        commands(backend.calls).filter((c) => c === "session_state").length
      ).toBeGreaterThan(pollsBefore);
      expect(shell.error).toBeNull();
      expect(screen()).not.toBeNull();
    }

    // The next accepted step clears the hint through the core's answer.
    backend.refuseCommand = {};
    click(plus());
    await flush();
    expect(screen()?.dto?.scalePercent).toBe(101);
    expect(shell.querySelector("sb-screen-workout sb-notice")).toBeNull();
    expect(shell.error).toBeNull();
  });

  it("routes the notice Sim slot to notice_action with the notice id (ACT-02, NTC-04)", async () => {
    const backend = liveBackend();
    backend.session = structuredClone(noticeFixture) as unknown as SessionStateDto;
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    // The actionable notice's 8 s announcement is open with the two fixed
    // slots; nothing has been sent for it yet.
    const dialog = shell.querySelector("sb-notice-dialog");
    expect(dialog).not.toBeNull();
    expect(commands(backend.calls)).not.toContain("notice_action");
    expect(commands(backend.calls)).not.toContain("set_control_mode");
    expect(commands(backend.calls)).not.toContain("pause");

    // The fixed `Sim` slot acts on the notice: one notice_action with the
    // notice id and `sim` — not the generic ERG → SIM switch, which would
    // neither acknowledge the notice as the athlete's nor persist the notice
    // intervention.
    click(dialog?.querySelector('[data-slot="sim"]') ?? null);
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "notice_action",
      args: { noticeId: "erg-target-not-taken", action: "sim" }
    });
    expect(backend.session.controlMode).toBe("sim");
    expect(backend.session.enforcing).toBe(false);
    expect(
      shell.querySelector<HTMLElement>("sb-screen-workout sb-segmented-control")?.getAttribute(
        "data-mode"
      )
    ).toBe("sim");
    // One notice action, no generic switch, no pause and no leave.
    const after = commands(backend.calls);
    expect(after.filter((command) => command === "notice_action")).toHaveLength(1);
    expect(after).not.toContain("set_control_mode");
    expect(after).not.toContain("pause");
    expect(after).not.toContain("finish_ride");
  });

  it("routes the notice Pause slot to notice_action with the notice id and keeps the plain bar Pause on pause", async () => {
    const backend = liveBackend();
    backend.session = structuredClone(noticeFixture) as unknown as SessionStateDto;
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    const dialog = shell.querySelector("sb-notice-dialog");
    expect(dialog).not.toBeNull();

    // The dialog's Pause slot calls notice_action with the notice id — the
    // action acknowledges the notice as the athlete's and records the notice
    // `Pause` intervention; the generic `pause` command is not called.
    click(dialog?.querySelector('[data-slot="pause"]') ?? null);
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "notice_action",
      args: { noticeId: "erg-target-not-taken", action: "pause" }
    });
    expect(backend.session.paused).toBe(true);
    expect(shell.querySelector<HTMLElement>(".sb-screen-workout__scrim")?.hidden).toBe(false);
    const afterNotice = commands(backend.calls);
    expect(afterNotice.filter((command) => command === "notice_action")).toHaveLength(1);
    expect(afterNotice).not.toContain("pause");
  });

  it("routes the wide rail's Pause/Sim slots to notice_action with the notice id", async () => {
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    const backend = liveBackend();
    backend.session = structuredClone(noticeFixture) as unknown as SessionStateDto;
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    // The laptop reserved rail shows the notice row and its two fixed slots
    // (no dialog on the laptop).
    expect(shell.querySelector("sb-notice-dialog")).toBeNull();
    const railSim = shell.querySelector(".sb-screen-workout__rail-sim");
    const railPause = shell.querySelector(".sb-screen-workout__rail-pause");
    expect(railSim).not.toBeNull();
    expect(railPause).not.toBeNull();

    click(railSim);
    await flush();
    expect(backend.calls[backend.calls.length - 1]).toEqual({
      command: "notice_action",
      args: { noticeId: "erg-target-not-taken", action: "sim" }
    });
    expect(backend.session.controlMode).toBe("sim");
    expect(commands(backend.calls)).not.toContain("set_control_mode");

    // ISSUE-237 (L4): the rail's Pause slot on a fresh shell and notice — it
    // routes through notice_action with the notice id and pauses the session;
    // the plain `pause` command is not called.
    const pauseBackend = liveBackend();
    pauseBackend.session = structuredClone(noticeFixture) as unknown as SessionStateDto;
    setTransport(pauseBackend.transport);
    const pauseShell = createShell({ route: "workout" });
    await flush();

    const railPauseAgain = pauseShell.querySelector(".sb-screen-workout__rail-pause");
    expect(railPauseAgain).not.toBeNull();
    click(railPauseAgain);
    await flush();
    expect(pauseBackend.calls[pauseBackend.calls.length - 1]).toEqual({
      command: "notice_action",
      args: { noticeId: "erg-target-not-taken", action: "pause" }
    });
    expect(pauseBackend.session.paused).toBe(true);
    const pauseCommands = commands(pauseBackend.calls);
    expect(pauseCommands.filter((command) => command === "notice_action")).toHaveLength(1);
    expect(pauseCommands).not.toContain("pause");
    expect(pauseCommands).not.toContain("set_control_mode");
  });

  it("guards the mid-workout leave at the wide exit: warns, keeps recording until confirm, never discards", async () => {
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    const backend = liveBackend();
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(shell.querySelector("sb-ride-topbar")).not.toBeNull();

    // The exit control opens the DialogDanger and sends nothing yet.
    click(shell.querySelector(".sb-ride-topbar__exit"));
    await flush();
    const dialog = shell.querySelector("sb-dialog-danger");
    expect(dialog).not.toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-screen-workout__leave-shell")?.hidden).toBe(false);
    expect(dialog?.querySelector(".sb-dialog-danger__title")?.textContent).toBe(
      t("screens.workout.leave.title")
    );
    expect(dialog?.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      t("screens.workout.leave.body")
    );
    expect(shell.querySelector("sb-screen-summary")).toBeNull();
    expect(commands(backend.calls)).not.toContain("finish_ride");
    expect(commands(backend.calls)).not.toContain("pause");

    // Cancel returns to the recording ride: the card closes, the route stays
    // on workout, the clock is untouched and nothing is sent to the core.
    const beforeCancel = backend.calls.length;
    click(shell.querySelector("sb-dialog-danger sb-button-secondary"));
    await flush();
    expect(shell.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(backend.calls.slice(beforeCancel)).toEqual([]);
    expect(backend.session.state).toBe("running");

    // Confirm finalises the ride (`finish_ride`, never a discard) and opens the
    // summary as soon as its DTO is there. A double tap issues one command.
    click(shell.querySelector(".sb-ride-topbar__exit"));
    await flush();
    click(shell.querySelector("sb-dialog-danger sb-button-primary"));
    click(shell.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();

    const after = commands(backend.calls);
    expect(after.filter((command) => command === "finish_ride")).toHaveLength(1);
    expect(after).toContain("ride_summary");
    expect(shell.querySelector("sb-screen-summary")).not.toBeNull();
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
  });

  it("shows the Discard/Save dialog when the core requires the decision (SYNC-18); Discard drops the ride to Home with no summary", async () => {
    const backend = liveBackend();
    backend.endDecision = true;
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    // Pause, then `End workout` on the paused card: the core answers
    // `decisionRequired` — nothing is finalised, the dialog takes the screen.
    click(shell.querySelector(".sb-bottom-bar-two-action__slot-primary"));
    await flush();
    click(shell.querySelector(".sb-screen-workout__scrim sb-dialog-form sb-button-secondary"));
    await flush();

    expect(commands(backend.calls).slice(-1)).toEqual(["end_workout"]);
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(shell.querySelector("sb-screen-summary")).toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-screen-workout__end-shell")?.hidden).toBe(false);
    // The paused card behind it is hidden: ONE dialog on screen.
    expect(shell.querySelector<HTMLElement>(".sb-screen-workout__scrim")?.hidden).toBe(true);
    const card = shell.querySelector(".sb-screen-workout__end-shell sb-dialog-form");
    expect(card?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.workout.endDecision.title")
    );
    expect(
      [...(card?.querySelectorAll("sb-button-secondary, sb-button-primary") ?? [])].map(
        (el) => el.textContent
      )
    ).toEqual(["Discard", "Save"]);
    // Nothing is sent while the dialog stands.
    expect(commands(backend.calls)).not.toContain("finish_ride");
    expect(commands(backend.calls)).not.toContain("resolve_end_decision");

    // A double tap sends one `discard`; the ride is dropped and the normal
    // post-ride destination opens — no summary, no finish.
    const discard = shell.querySelector(".sb-screen-workout__end-shell sb-button-secondary");
    click(discard);
    click(discard);
    await flush();

    expect(
      backend.calls.filter((call) => call.command === "resolve_end_decision")
    ).toEqual([{ command: "resolve_end_decision", args: { decision: "discard" } }]);
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
    expect(shell.querySelector("sb-screen-summary")).toBeNull();
    expect(commands(backend.calls)).not.toContain("finish_ride");
    expect(commands(backend.calls)).not.toContain("ride_summary");
  });

  it("saves the short ride on Save: one resolve_end_decision save, then the summary exactly as today (SYNC-18)", async () => {
    const backend = liveBackend();
    backend.endDecision = true;
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    click(shell.querySelector(".sb-bottom-bar-two-action__slot-primary"));
    await flush();
    click(shell.querySelector(".sb-screen-workout__scrim sb-dialog-form sb-button-secondary"));
    await flush();
    expect(commands(backend.calls)).toContain("end_workout");

    const save = shell.querySelector(".sb-screen-workout__end-shell sb-button-primary");
    click(save);
    click(save);
    await flush();

    expect(
      backend.calls.filter((call) => call.command === "resolve_end_decision")
    ).toEqual([{ command: "resolve_end_decision", args: { decision: "save" } }]);
    const after = commands(backend.calls);
    expect(after).not.toContain("finish_ride");
    expect(after).toContain("ride_summary");
    expect(shell.querySelector("sb-screen-summary")).not.toBeNull();
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
  });

  it("guards the compact back gesture on the workout route instead of navigating away", async () => {
    const backend = liveBackend();
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();

    // The platform back gesture arrives as the shell's `back` action: it opens
    // the guard on the recording ride and does not leave the route.
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    expect(shell.getAttribute("route")).toBe("workout");
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(shell.querySelector("sb-dialog-danger")).not.toBeNull();

    click(shell.querySelector("sb-dialog-danger sb-button-secondary"));
    await flush();
    expect(shell.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
    expect(shell.getAttribute("route")).toBe("workout");
    expect(commands(backend.calls)).not.toContain("finish_ride");

    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    click(shell.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    expect(commands(backend.calls)).toContain("finish_ride");
    expect(shell.querySelector("sb-screen-summary")).not.toBeNull();
  });

  it("reopens the standing notice from the standing row: one reopen_notice and the dialog returns (NTC-01)", async () => {
    const backend = liveBackend();
    const session = structuredClone(sessionFixture) as unknown as SessionStateDto;
    if (session.live === null || session.live === undefined) {
      throw new Error("the session fixture carries the live readout");
    }
    // The condition outlasts its 8 s announcement: raised 10 s ago, cleared
    // 2 s ago, standing.
    session.live.notices = [
      {
        id: "erg-target-not-taken",
        severity: "warning",
        tone: false,
        phase: "work",
        title: "ERG target not taken",
        body: "The trainer accepted the target but power did not follow for 28 s.",
        actionability: "actionable",
        actions: ["pause", "sim"],
        raisedAtMs: session.elapsedMs - 10_000,
        clearsAtMs: session.elapsedMs - 2_000,
        standing: true,
        state: "raised"
      }
    ];
    backend.session = session;
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    // The announcement has cleared: no dialog, the standing row is in the
    // gauge's band.
    expect(
      shell.querySelector<HTMLElement>(".sb-screen-workout__notice-shell")?.hidden
    ).toBe(true);
    const row = shell.querySelector("sb-screen-workout .sb-screen-workout__notice-row");
    expect(row).not.toBeNull();

    // The row tap: the screen re-emits `reopen { noticeId }`, the shell calls
    // `reopen_notice { noticeId }` once and hands the fresh snapshot to the
    // screen, which opens the announcement again.
    click(row?.querySelector("button") ?? null);
    await flush();

    const reopenCalls = backend.calls.filter((call) => call.command === "reopen_notice");
    expect(reopenCalls).toHaveLength(1);
    expect(reopenCalls[0]?.args).toEqual({ noticeId: "erg-target-not-taken" });
    expect(
      shell.querySelector<HTMLElement>(".sb-screen-workout__notice-shell")?.hidden
    ).toBe(false);
    const dialog = shell.querySelector("sb-notice-dialog");
    expect(dialog).not.toBeNull();
    expect(dialog?.querySelector(".sb-notice-dialog__title")?.textContent).toBe(
      "ERG target not taken"
    );
  });

  it("routes to the summary when the session stops running and the summary DTO is available", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();

    // The core's ride ends on its own (no finish_ride tap from this screen):
    // the next poll answers a non-running state, `ride_summary` resolves and
    // the shell opens the summary.
    backend.session = { ...backend.session, state: "idle" };
    backend.finished = structuredClone(summaryFixture) as unknown as SummaryDto;
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();

    expect(shell.querySelector("sb-screen-summary")).not.toBeNull();
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
    const order = commands(backend.calls);
    expect(order).toContain("ride_summary");
    expect(order.indexOf("ride_summary")).toBeGreaterThan(order.indexOf("session_state"));
  });

  it("leaves the screen alone when the session is not running and no ride has finished yet", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    setTransport(backend.transport);
    backend.session = { ...backend.session, state: "idle" };
    backend.finished = null;
    const shell = createShell({ route: "workout" });
    await flush();

    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(shell.querySelector("sb-screen-summary")).toBeNull();
    // The poll stopped and the failed summary read is not the shell's error.
    expect(shell.error).toBeNull();
    const sessions = commands(backend.calls).filter((c) => c === "session_state").length;
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS * 3);
    expect(commands(backend.calls).filter((c) => c === "session_state")).toHaveLength(sessions);
  });

  it("disables Next on the last block and never sends next_block (no NoNextBlock crash)", async () => {
    const backend = liveBackend();
    backend.session = {
      ...backend.session,
      blockIndex: (backend.session.blockCount ?? 1) - 1
    };
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();
    expect(backend.session.blockIndex).toBe((backend.session.blockCount ?? 1) - 1);
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();

    const next = shell.querySelector<HTMLButtonElement>(
      "sb-screen-workout .sb-bottom-bar-two-action__slot-secondary"
    );
    expect(next?.disabled).toBe(true);
    expect(next?.hidden).toBe(false);
    expect(next?.textContent).toBe("Next");

    // A click on the disabled button sends nothing …
    click(next);
    await flush();
    // … and even a stray `next` action that reaches the shell is refused
    // before `next_block` (the core's NoNextBlock would have failed the shell).
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "next" }, bubbles: true })
    );
    await flush();

    expect(commands(backend.calls)).not.toContain("next_block");
    expect(shell.error).toBeNull();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
  });

  it("replays a SIM → ERG tap that lands while another command is in flight (v0.1.8 never-eaten)", async () => {
    // Operator report 2026-12-20, v0.1.8: in the running free ride SIM → ERG
    // did nothing and gave no feedback. A mode request that arrived while
    // another command was in flight was dropped by `#commandBusy`, the
    // optimistic override kept ERG painted while the core stayed in SIM, and
    // the active segment then swallowed every further tap. The shell now keeps
    // the requested mode and replays it as soon as the command has ended.
    const backend = liveBackend();
    backend.session = structuredClone(sessionFreeFixture) as unknown as SessionStateDto;
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    const modeSwitch = (): Element | null =>
      shell.querySelector("sb-screen-workout sb-segmented-control");
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("sim");

    // A resistance write the trainer has not answered yet holds the slot.
    const hold: { command: string; ready?: () => void } = { command: "set_gear" };
    backend.hold = hold;
    click(shell.querySelector("sb-screen-workout .sb-stepper__button-plus"));
    await flush();
    expect(commands(backend.calls)).toContain("set_gear");

    // The athlete taps ERG while that write is still in flight.
    click(modeSwitch()?.querySelector('[data-option="erg"]') ?? null);
    await flush();
    expect(commands(backend.calls)).not.toContain("set_control_mode");

    // The write answers: the kept request runs and the core really switches.
    hold.ready?.();
    await flush();
    await flush();
    const modes = backend.calls.filter((call) => call.command === "set_control_mode");
    expect(modes).toHaveLength(1);
    expect(modes[0]?.args).toEqual({ mode: "erg" });
    expect(backend.session.controlMode).toBe("erg");
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("erg");
    const screen = shell.querySelector("sb-screen-workout") as
      | (HTMLElement & { controlMode: string; modeHint: unknown })
      | null;
    expect(screen?.controlMode).toBe("erg");
    expect(screen?.modeHint).toBeNull();
    // The optimistic override ended with the answer: the ERG watt stepper is
    // the free ride's manual target now.
    expect(shell.querySelector("sb-screen-workout sb-stepper")?.getAttribute("unit")).toBe("W");

    // A tap on the already active segment stays without a request.
    click(modeSwitch()?.querySelector('[data-option="erg"]') ?? null);
    await flush();
    expect(backend.calls.filter((call) => call.command === "set_control_mode")).toHaveLength(1);
  });

  it("drops a kept mode request when the ride screen is gone before the command ends", async () => {
    const backend = liveBackend();
    backend.session = structuredClone(sessionFreeFixture) as unknown as SessionStateDto;
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    const hold: { command: string; ready?: () => void } = { command: "set_gear" };
    backend.hold = hold;
    click(shell.querySelector("sb-screen-workout .sb-stepper__button-plus"));
    await flush();
    click(shell.querySelector('sb-screen-workout sb-segmented-control [data-option="erg"]'));
    await flush();
    // Leaving the ride before the write answers leaves nothing to replay.
    shell.navigate("home");
    await flush();
    hold.ready?.();
    await flush();
    await flush();

    expect(commands(backend.calls)).not.toContain("set_control_mode");
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
  });

  it("names a mode answer that keeps the old mode as a refusal instead of hiding it", async () => {
    // Defensive: a `set_control_mode` answer whose control mode is not the one
    // asked for must never leave the switch painting the request — the
    // override ends and the reserved status row names the refusal.
    const backend = liveBackend();
    backend.ignoreMode = true;
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    const modeSwitch = (): Element | null =>
      shell.querySelector("sb-screen-workout sb-segmented-control");
    expect(modeSwitch()?.getAttribute("data-mode")).toBe("erg");
    click(modeSwitch()?.querySelector('[data-option="sim"]') ?? null);
    await flush();
    await flush();

    expect(modeSwitch()?.getAttribute("data-mode")).toBe("erg");
    const row = shell.querySelector("sb-screen-workout .sb-screen-workout__notice-row");
    expect(row?.textContent).toContain(t("screens.workout.modeError.label"));
    expect(row?.textContent).toContain(t("screens.workout.modeError.unknown"));
    expect(shell.error).toBeNull();
  });
});

describe("live shell — unfinished-ride gate (issue 462 finding 11)", () => {
  const waiting = "ride-2026-12-15-01";

  it("blocks GO on a deep-linked pre-ride check, routes Home and never reaches the error state", async () => {
    const backend = liveBackend();
    backend.home.unfinishedRideId = waiting;
    backend.home.canFreeRide = false;
    setTransport(backend.transport);
    const shell = createShell({ route: "preRide" });
    await flush();
    await flush();

    // The deep link lands on the gated check: the offer, no visible GO.
    expect(shell.querySelector("sb-screen-pre-ride-check sb-unfinished-ride-offer")).not.toBeNull();
    expect(
      shell.querySelector<HTMLElement>(".sb-screen-pre-ride-check__footer")?.hidden
    ).toBe(true);
    expect(shell.querySelector(".sb-app-shell__error")?.hasAttribute("hidden")).toBe(true);

    // Even a direct GO action on the shell sends nothing; Home shows the offer.
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "go", controlMode: "erg" } })
    );
    await flush();
    await flush();
    expect(commands(backend.calls)).not.toContain("go");
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-home sb-unfinished-ride-offer")).not.toBeNull();
    expect(shell.querySelector(".sb-app-shell__error")?.hasAttribute("hidden")).toBe(true);
    // The Home start entries are inoperable while the ride waits.
    expect(
      shell
        .querySelector("sb-screen-home .sb-screen-home__actions > sb-button-primary")
        ?.hasAttribute("disabled")
    ).toBe(true);
  });

  it("blocks start_free_ride while an unfinished ride waits", async () => {
    const backend = liveBackend();
    backend.home.unfinishedRideId = waiting;
    backend.home.canFreeRide = false;
    setTransport(backend.transport);
    const shell = createShell();
    await flush();

    // Home offers no Free ride while the ride waits, and a stray launch
    // action sends nothing (the shell reads home_state first).
    expect(
      shell.querySelector("sb-screen-home .sb-screen-home__actions > sb-button-secondary")
    ).toBeNull();
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "startFreeRide" } }));
    await flush();
    await flush();
    expect(commands(backend.calls)).not.toContain("start_free_ride");
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
    expect(shell.querySelector("sb-screen-home sb-unfinished-ride-offer")).not.toBeNull();
    expect(shell.querySelector(".sb-app-shell__error")?.hasAttribute("hidden")).toBe(true);
  });

  it("turns a racing unfinished-ride refusal into the offer instead of the error state", async () => {
    const backend = liveBackend();
    backend.refuseCommand["go"] =
      "an unfinished ride (ride-race-42) is waiting: resume it or start fresh";
    const base = backend.transport;
    const transport: Transport = (command, args) => {
      const answer = base(command, args);
      if (command === "go") {
        // The store gained the recovered ride between the gate's read and go.
        backend.home.unfinishedRideId = "ride-race-42";
        backend.home.canFreeRide = false;
      }
      return answer;
    };
    setTransport(transport);
    const shell = createShell({ route: "preRide" });
    await flush();
    await flush();

    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "go" } }));
    await flush();
    await flush();
    await flush();

    // The command ran and was refused: the shell shows Home's offer, never
    // the raw refusal in its error state.
    expect(commands(backend.calls)).toContain("go");
    expect(shell.querySelector("sb-screen-home sb-unfinished-ride-offer")).not.toBeNull();
    expect(
      shell.querySelector("sb-screen-home sb-unfinished-ride-offer")?.getAttribute("ride-id")
    ).toBe("ride-race-42");
    expect(shell.querySelector(".sb-app-shell__error")?.hasAttribute("hidden")).toBe(true);
    expect(shell.textContent).not.toContain("an unfinished ride (ride-race-42) is waiting");
  });

  it("re-reads home_state after Start fresh on a gated chooser and lets the athlete choose again", async () => {
    const backend = liveBackend();
    backend.home.unfinishedRideId = waiting;
    backend.home.canFreeRide = false;
    setTransport(backend.transport);
    const shell = createShell({ route: "choose" });
    await flush();
    await flush();

    // Deep link to the chooser: gated — no rows and no Choose to press.
    expect(
      shell.querySelector("sb-screen-choose-workout sb-unfinished-ride-offer")
    ).not.toBeNull();
    expect(
      shell.querySelectorAll("sb-screen-choose-workout .sb-screen-choose-workout__row")
    ).toHaveLength(0);
    expect(shell.querySelector(".sb-screen-choose-workout__detail-choose")).toBeNull();

    const buttons = shell.querySelectorAll(
      "sb-screen-choose-workout sb-unfinished-ride-offer .sb-unfinished-offer__actions > sb-button-secondary"
    );
    expect(buttons).toHaveLength(2);
    click(buttons[1] ?? null);
    await flush();
    await flush();
    await flush();

    // `start_fresh` ran, the chooser re-mounted and its home_state read saw
    // the resolved state: the library rows are back and the offer is gone.
    const calls = commands(backend.calls);
    expect(calls).toContain("start_fresh");
    expect(calls.lastIndexOf("workout_library")).toBeGreaterThan(calls.indexOf("start_fresh"));
    expect(shell.querySelector("sb-screen-choose-workout sb-unfinished-ride-offer")).toBeNull();
    expect(
      shell.querySelectorAll("sb-screen-choose-workout .sb-screen-choose-workout__row").length
    ).toBeGreaterThan(0);
    expect(shell.querySelector(".sb-app-shell__error")?.hasAttribute("hidden")).toBe(true);

    // The gate is gone for good: a start command runs again.
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "startFreeRide" } }));
    await flush();
    await flush();
    expect(
      commands(backend.calls).filter((command) => command === "start_free_ride")
    ).toHaveLength(1);
  });

  it("routes Resume from a gated chooser to the running ride (same ride id)", async () => {
    const backend = liveBackend();
    backend.home.unfinishedRideId = waiting;
    backend.home.canFreeRide = false;
    setTransport(backend.transport);
    const shell = createShell({ route: "choose" });
    await flush();
    await flush();

    const buttons = shell.querySelectorAll(
      "sb-screen-choose-workout sb-unfinished-ride-offer .sb-unfinished-offer__actions > sb-button-secondary"
    );
    expect(buttons).toHaveLength(2);
    click(buttons[0] ?? null);
    await flush();
    await flush();

    const call = backend.calls.find((entry) => entry.command === "resume_unfinished_ride");
    expect(call?.args).toEqual({ rideId: waiting });
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(shell.querySelector(".sb-app-shell__error")?.hasAttribute("hidden")).toBe(true);
  });
});

describe("live shell — start commands that answer after the state moved on (issue 462)", () => {
  it("turns a racing start_free_ride refusal into the offer, not the error state", async () => {
    const backend = liveBackend();
    backend.refuseCommand["start_free_ride"] =
      "an unfinished ride (ride-race-77) is waiting: resume it or start fresh";
    const base = backend.transport;
    const transport: Transport = (command, args) => {
      const answer = base(command, args);
      if (command === "start_free_ride") {
        backend.home.unfinishedRideId = "ride-race-77";
        backend.home.canFreeRide = false;
      }
      return answer;
    };
    setTransport(transport);
    const shell = createShell();
    await flush();

    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "startFreeRide" } }));
    await flush();
    await flush();
    await flush();

    expect(commands(backend.calls)).toContain("start_free_ride");
    expect(shell.querySelector("sb-screen-home sb-unfinished-ride-offer")).not.toBeNull();
    expect(shell.querySelector(".sb-app-shell__error")?.hasAttribute("hidden")).toBe(true);
  });

  it("drops a start answer that lands after the boot moved on", async () => {
    const backend = liveBackend();
    backend.refuseCommand["go"] = "no workout selected";
    setTransport(backend.transport);
    const shell = createShell({ route: "preRide" });
    await flush();
    await flush();

    const hold: { command: string; ready?: () => void } = { command: "go" };
    backend.hold = hold;
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "go" } }));
    await flush();
    // A new boot supersedes the pending command's token.
    void shell.boot();
    await flush();
    hold.ready?.();
    await flush();
    await flush();

    expect(commands(backend.calls)).toContain("go");
    expect(shell.querySelector(".sb-app-shell__error")?.hasAttribute("hidden")).toBe(true);
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
  });

  it("drops a start command whose gate read lands after the boot moved on", async () => {
    const backend = liveBackend();
    setTransport(backend.transport);
    const shell = createShell({ route: "preRide" });
    await flush();
    await flush();

    const hold: { command: string; ready?: () => void } = { command: "home_state" };
    backend.hold = hold;
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "go" } }));
    await flush();
    void shell.boot();
    await flush();
    hold.ready?.();
    await flush();
    await flush();

    // The gate read answered for the old boot: `go` never ran and nothing failed.
    expect(commands(backend.calls)).not.toContain("go");
    expect(shell.querySelector(".sb-app-shell__error")?.hasAttribute("hidden")).toBe(true);
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
  });
});

describe("live shell — the ride's cluster surfaces (CS-13, CLU-10, PLT-03)", () => {
  /** The operator's scenario on the phone: HR strap owned by the laptop Main, read via proxy. */
  function mirroredCluster(cluster: ClusterStateDto): ClusterStateDto {
    const session = cluster.session;
    if (session === null) throw new Error("cluster-state fixture has no session");
    return {
      ...cluster,
      session: {
        ...session,
        role: "mirrored",
        leases: [
          {
            ...session.leases[0]!,
            peripheralId: "hrm-1",
            name: "HRM",
            kind: "heart_rate",
            capability: "read",
            score: 2,
            viaDeviceId: "dev-l",
            viaDeviceName: "LP-XPS 15"
          }
        ]
      }
    };
  }

  it("reads the session at 100 ms with a session on the ride and holds a non-Main control until the Main acknowledges it", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.cluster = mirroredCluster(backend.cluster);
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    const screen = (): HTMLElement | null =>
      shell.querySelector<HTMLElement>("sb-screen-workout");
    expect(screen()).not.toBeNull();
    // The first session read answered: the screen knows it rides on a non-Main.
    // A session block exists, so the app-level watch runs at the ride's 100 ms
    // cadence (issue 695, D6; the issue 692 control-path target).
    const reads = (): number => commands(backend.calls).filter((c) => c === "cluster_state").length;
    expect(reads()).toBe(1);
    expect(screen()?.getAttribute("data-cluster-role")).toBe("mirrored");
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(reads()).toBe(2);

    // One read in flight: a tick landing meanwhile is skipped.
    const readHeld: { command: string; ready?: () => void } = { command: "cluster_state" };
    backend.hold = readHeld;
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(reads()).toBe(3);
    readHeld.ready?.();
    await flush();

    // A scale press on the non-Main: the ring shows on the stepper, nothing is
    // applied optimistically while the command is still on its way.
    const held: { command: string; ready?: () => void } = { command: "step_scale" };
    backend.hold = held;
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: WORKOUT_ACTIONS.scaleUp, delta: 1 } })
    );
    await flush();
    expect(screen()?.getAttribute("data-pending")).toBe("scale");
    expect(screen()?.querySelector(".sb-screen-workout__scale .sb-screen-workout__pending")).not.toBeNull();
    expect(screen()?.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");
    expect(
      backend.calls.filter((call) => call.command === "step_scale").at(-1)?.args
    ).toEqual({ delta: 1 });

    // Unacknowledged for ~5 s: the ring stops, the quiet `not applied` notice
    // stands in the reserved row and the screen stays as it was.
    await vi.advanceTimersByTimeAsync(5000);
    await flush();
    expect(screen()?.getAttribute("data-pending")).toBe("");
    expect(screen()?.querySelector(".sb-screen-workout__pending")).toBeNull();
    expect(screen()?.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");
    const row = screen()?.querySelector("sb-notice .sb-notice__label");
    expect(row?.textContent).toBe("Not applied");

    // The answer lands late: the screen follows the core, the notice stays
    // until the athlete taps it.
    held.ready?.();
    await flush();
    expect(screen()?.querySelector(".sb-scale-stepper__value")?.textContent).toBe("101");
    const rowButton = screen()?.querySelector<HTMLButtonElement>("sb-notice .sb-notice__button");
    click(rowButton ?? null);
    await flush();
    expect(screen()?.querySelector("sb-notice .sb-notice__label")?.textContent).not.toBe(
      "Not applied"
    );

    // The ERG ↔ SIM switch on a non-Main: no optimistic apply, the ring on the
    // switch, the mode follows the core's answer.
    const modeHeld: { command: string; ready?: () => void } = { command: "set_control_mode" };
    backend.hold = modeHeld;
    const modeSwitch = (): Element | null =>
      shell.querySelector("sb-screen-workout sb-segmented-control");
    const before = modeSwitch()?.getAttribute("data-mode");
    click(modeSwitch()?.querySelector(`[data-option="${before === "erg" ? "sim" : "erg"}"]`) ?? null);
    await flush();
    expect(modeSwitch()?.getAttribute("data-mode")).toBe(before);
    expect(screen()?.getAttribute("data-pending")).toBe("mode");
    modeHeld.ready?.();
    await flush();
    expect(modeSwitch()?.getAttribute("data-mode")).toBe(before === "erg" ? "sim" : "erg");
    expect(screen()?.getAttribute("data-pending")).toBe("");
  });

  it("keeps the ride mounted when the cluster read fails (the read is best effort)", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.refuseCommand["cluster_state"] = "cluster state unavailable";
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();

    // The ride's own poll and screen never depend on the cluster read.
    expect(shell.error).toBeNull();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(
      shell.querySelector("sb-screen-workout")?.getAttribute("data-cluster-role")
    ).toBe("");
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
  });
});

describe("live shell — the mirrored workout (issue 695, CLU-09/10/13)", () => {
  function clusterFrom(fixture: unknown): ClusterStateDto {
    return structuredClone(fixture) as unknown as ClusterStateDto;
  }

  function mirrorRideCluster(overrides: Partial<ClusterRideDto> = {}): ClusterStateDto {
    const state = clusterFrom(clusterMirrorRideFixture);
    const session = state.session;
    if (session === null || session.ride === null) throw new Error("mirror fixture has no ride");
    session.ride = { ...session.ride, ...overrides };
    return state;
  }

  it("switches every member onto the workout screen from any route when a ride starts on another member", async () => {
    for (const route of ["home", "settings", "cluster"]) {
      vi.useFakeTimers();
      const backend = liveBackend();
      backend.cluster = mirrorRideCluster();
      setTransport(backend.transport);
      const shell = createShell({ route });
      await flush();
      expect(shell.route, route).toBe("workout");
      const screen = shell.querySelector("sb-screen-workout");
      expect(screen, route).not.toBeNull();
      expect(screen?.getAttribute("data-cluster-role"), route).toBe("mirrored");
      expect(screen?.querySelector(".sb-ride-header h1")?.textContent, route).toBe(
        "10 min at 90 %"
      );
      document.body.replaceChildren();
      vi.useRealTimers();
    }
  });

  it("swaps an idle workout screen to the mirrored ride in place and stops the local session poll", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.session = {
      ...backend.session,
      state: "idle",
      paused: false,
      inLeadIn: false,
      rideId: null
    };
    backend.cluster = mirrorRideCluster();
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();
    const screen = shell.querySelector("sb-screen-workout");
    expect(screen?.getAttribute("data-cluster-role")).toBe("mirrored");
    expect(screen?.querySelector(".sb-ride-header h1")?.textContent).toBe("10 min at 90 %");
    const count = (name: string): number =>
      commands(backend.calls).filter((command) => command === name).length;
    const localReads = count("session_state");
    const clusterReads = count("cluster_state");
    await vi.advanceTimersByTimeAsync(3 * POLL_INTERVAL_MS);
    await flush();
    // The mirror route never polls the local idle session_state; the mirrored
    // DTO comes from the same 100 ms cluster read.
    expect(count("session_state")).toBe(localReads);
    expect(count("cluster_state")).toBeGreaterThanOrEqual(clusterReads + 3);
  });

  it("returns a mirrored member to Home when the ride finishes", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.cluster = mirrorRideCluster();
    setTransport(backend.transport);
    const shell = createShell({ route: "home" });
    await flush();
    expect(shell.route).toBe("workout");
    backend.cluster = clusterFrom(clusterMirrorRideFinishedFixture);
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();
  });

  it("reads cluster_state every second without a session and every 100 ms with one", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.cluster = clusterFrom(clusterStateEmptyFixture);
    setTransport(backend.transport);
    const shell = createShell({ route: "home" });
    await flush();
    const count = (): number =>
      commands(backend.calls).filter((command) => command === "cluster_state").length;
    expect(count()).toBe(1);
    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS - POLL_INTERVAL_MS);
    await flush();
    expect(count()).toBe(1);
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(count()).toBe(2);
    // A session appears: the next tick tightens to the ride's 100 ms cadence.
    backend.cluster = mirrorRideCluster();
    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(shell.route).toBe("workout");
    const afterSwitch = count();
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(count()).toBe(afterSwitch + 1);
  });

  it("does not yank a member who navigated away back to the same ride, but switches again on a new ride id", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.cluster = mirrorRideCluster();
    setTransport(backend.transport);
    const shell = createShell({ route: "home" });
    await flush();
    expect(shell.route).toBe("workout");
    shell.navigate("home");
    await flush();
    await vi.advanceTimersByTimeAsync(3 * POLL_INTERVAL_MS);
    await flush();
    expect(shell.route).toBe("home");
    const next = mirrorRideCluster({ rideId: "ride-second-0001" });
    if (next.session !== null) next.session.rideId = "ride-second-0001";
    backend.cluster = next;
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(shell.route).toBe("workout");
  });

  it("skips the cluster read while the window is hidden and resumes when visible again", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.cluster = clusterFrom(clusterStateEmptyFixture);
    setTransport(backend.transport);
    const shell = createShell({ route: "home" });
    await flush();
    const count = (): number =>
      commands(backend.calls).filter((command) => command === "cluster_state").length;
    expect(count()).toBe(1);
    const hiddenDescriptor = Object.getOwnPropertyDescriptor(document, "hidden");
    Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(count()).toBe(1);
    if (hiddenDescriptor !== undefined) {
      Object.defineProperty(document, "hidden", hiddenDescriptor);
    } else {
      Object.defineProperty(document, "hidden", { configurable: true, value: false });
    }
    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(count()).toBe(2);
    expect(shell.route).toBe("home");
  });

  it("does not open the local summary when a mirrored member confirms End ride; the host's finish lands on Home", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.cluster = mirrorRideCluster();
    setTransport(backend.transport);
    const shell = createShell({ route: "home" });
    await flush();
    expect(shell.route).toBe("workout");
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" } }));
    await flush();
    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "leave" } }));
    await flush();
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-screen-summary")).toBeNull();
    backend.cluster = clusterFrom(clusterMirrorRideFinishedFixture);
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    expect(shell.route).toBe("home");
  });

  it("drops a cluster read that answers after the shell disconnected", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.cluster = clusterFrom(clusterStateEmptyFixture);
    const held: { command: string; ready?: () => void } = { command: "cluster_state" };
    backend.hold = held;
    setTransport(backend.transport);
    const shell = createShell({ route: "home" });
    await flush();
    const readCount = (): number =>
      commands(backend.calls).filter((command) => command === "cluster_state").length;
    expect(readCount()).toBe(1);
    shell.remove();
    held.ready?.();
    await flush();
    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(readCount()).toBe(1);
  });

  it("does not route an idle local workout to the summary once the mirrored ride has taken over", async () => {
    vi.useFakeTimers();
    const backend = liveBackend();
    backend.session = {
      ...backend.session,
      state: "idle",
      paused: false,
      inLeadIn: false,
      rideId: null
    };
    const held: { command: string; ready?: () => void } = { command: "ride_summary" };
    backend.hold = held;
    backend.finished = structuredClone(summaryFixture) as unknown as SummaryDto;
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();
    // The idle local session asked for the summary; the cluster read is still
    // one second away (no session yet).
    expect(commands(backend.calls)).toContain("ride_summary");
    expect(shell.route).toBe("workout");
    backend.cluster = mirrorRideCluster();
    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(shell.route).toBe("workout");
    held.ready?.();
    await flush();
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-screen-summary")).toBeNull();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
  });
});

describe("live shell — window fullscreen ownership (issue 794)", () => {
  function pressF11(init: KeyboardEventInit = {}): void {
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "F11", ...init }));
  }

  async function wideRide(): Promise<{ backend: LiveBackend; shell: SbAppShell }> {
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    const backend = liveBackend();
    setTransport(backend.transport);
    const shell = createShell({ route: "workout" });
    await flush();
    return { backend, shell };
  }

  function toggleOf(shell: SbAppShell): HTMLButtonElement {
    const button = shell.querySelector<HTMLButtonElement>(".sb-screen-workout__fullscreen");
    if (button === null) throw new Error("missing fullscreen toggle");
    return button;
  }

  function setFullscreenCalls(backend: LiveBackend): Array<Record<string, unknown> | undefined> {
    return backend.calls
      .filter((call) => call.command === "set_fullscreen")
      .map((call) => call.args);
  }

  it("lets the wide header toggle drive set_fullscreen through the shell and reflects data-fullscreen", async () => {
    const { backend, shell } = await wideRide();
    expect(toggleOf(shell).getAttribute("aria-pressed")).toBe("false");

    click(toggleOf(shell));
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([{ fullscreen: true }]);
    expect(shell.getAttribute("data-fullscreen")).toBe("true");
    expect(toggleOf(shell).getAttribute("aria-pressed")).toBe("true");
    expect(toggleOf(shell).getAttribute("aria-label")).toBe(t("screens.workout.fullscreen.exitLabel"));

    click(toggleOf(shell));
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
    expect(toggleOf(shell).getAttribute("aria-pressed")).toBe("false");
  });

  it("toggles fullscreen with F11 and keeps the mounted header toggle in sync", async () => {
    const { backend, shell } = await wideRide();

    pressF11();
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([{ fullscreen: true }]);
    expect(shell.getAttribute("data-fullscreen")).toBe("true");
    expect(toggleOf(shell).getAttribute("aria-pressed")).toBe("true");

    pressF11();
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
    expect(toggleOf(shell).getAttribute("aria-pressed")).toBe("false");
  });

  it("toggles fullscreen with F11 on every route; entering the ride later shows the pressed toggle", async () => {
    const backend = liveBackend();
    setTransport(backend.transport);
    const shell = createShell();
    await flush();
    expect(shell.querySelector("sb-screen-home")).not.toBeNull();

    pressF11();
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([{ fullscreen: true }]);
    expect(shell.getAttribute("data-fullscreen")).toBe("true");

    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    shell.navigate("workout");
    await flush();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(toggleOf(shell).getAttribute("aria-pressed")).toBe("true");

    click(toggleOf(shell));
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
  });

  it("ignores modified, repeated, already-handled and other-key F11 keydowns", async () => {
    const { backend, shell } = await wideRide();
    for (const init of [
      { ctrlKey: true },
      { altKey: true },
      { metaKey: true },
      { shiftKey: true },
      { repeat: true }
    ]) {
      pressF11(init);
    }
    const handled = new KeyboardEvent("keydown", { key: "F11", cancelable: true });
    handled.preventDefault();
    window.dispatchEvent(handled);
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "F12" }));
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([]);
    expect(shell.getAttribute("data-fullscreen")).toBeNull();
  });

  it("swallows a refused set_fullscreen: button, route and screen stay, never the error state", async () => {
    const { backend, shell } = await wideRide();
    backend.refuseCommand.set_fullscreen = "this platform has no desktop window to go fullscreen";

    click(toggleOf(shell));
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([{ fullscreen: true }]);
    expect(toggleOf(shell).getAttribute("aria-pressed")).toBe("false");
    expect(toggleOf(shell).getAttribute("aria-label")).toBe(t("screens.workout.fullscreen.label"));
    expect(shell.error).toBeNull();
    expect(shell.route).toBe("workout");
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    expect(backend.session.state).toBe("running");
  });

  it("exits fullscreen when the guarded leave finalises the ride to the summary", async () => {
    const { backend, shell } = await wideRide();
    click(toggleOf(shell));
    await flush();
    expect(shell.getAttribute("data-fullscreen")).toBe("true");

    click(shell.querySelector(".sb-ride-topbar__exit"));
    await flush();
    click(shell.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    await flush();
    expect(shell.querySelector("sb-screen-summary")).not.toBeNull();
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
  });

  it("exits fullscreen when a short ride is discarded through the end dialog", async () => {
    const { backend, shell } = await wideRide();
    backend.endDecision = true;
    click(toggleOf(shell));
    await flush();
    expect(shell.getAttribute("data-fullscreen")).toBe("true");

    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: WORKOUT_ACTIONS.end } }));
    await flush();
    expect(shell.querySelector("sb-screen-workout")).not.toBeNull();
    click(shell.querySelector(".sb-screen-workout__end-shell sb-button-secondary"));
    await flush();
    await flush();
    expect(shell.route).toBe("home");
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
  });

  it("exits fullscreen when the poll observes the session stop and opens the summary", async () => {
    vi.useFakeTimers();
    const { backend, shell } = await wideRide();
    click(toggleOf(shell));
    await flush();
    expect(shell.getAttribute("data-fullscreen")).toBe("true");

    backend.session = { ...backend.session, state: "idle" };
    backend.finished = structuredClone(summaryFixture) as unknown as SummaryDto;
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS);
    await flush();
    await flush();
    expect(shell.querySelector("sb-screen-summary")).not.toBeNull();
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
  });

  it("exits fullscreen when the ride screen fails into the shell error state", async () => {
    const { backend, shell } = await wideRide();
    backend.refuseCommand.finish_ride = "store write failed";
    click(toggleOf(shell));
    await flush();
    expect(shell.getAttribute("data-fullscreen")).toBe("true");

    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: WORKOUT_ACTIONS.leave } }));
    await flush();
    await flush();
    expect(shell.error).not.toBeNull();
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
  });

  it("exits fullscreen when the route leaves the ride screen", async () => {
    const { backend, shell } = await wideRide();
    click(toggleOf(shell));
    await flush();
    shell.navigate("home");
    await flush();
    expect(shell.route).toBe("home");
    expect(shell.querySelector("sb-screen-workout")).toBeNull();
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
  });

  it("sends no set_fullscreen when leaving a windowed ride", async () => {
    const { backend, shell } = await wideRide();
    shell.navigate("home");
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([]);
  });

  it("shows the unpressed toggle when a fresh ride screen mounts after an exit", async () => {
    const { backend, shell } = await wideRide();
    click(toggleOf(shell));
    await flush();
    shell.navigate("home");
    await flush();
    shell.navigate("workout");
    await flush();
    expect(toggleOf(shell).getAttribute("aria-pressed")).toBe("false");
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
  });

  it("serialises an exit behind an in-flight fullscreen request so the window ends windowed", async () => {
    const { backend, shell } = await wideRide();
    const held: { command: string; ready?: () => void } = { command: "set_fullscreen" };
    backend.hold = held;
    click(toggleOf(shell));
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([{ fullscreen: true }]);

    shell.dispatchEvent(new CustomEvent("sb-action", { detail: { name: WORKOUT_ACTIONS.leave } }));
    await flush();
    await flush();
    expect(shell.querySelector("sb-screen-summary")).not.toBeNull();
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
    expect(setFullscreenCalls(backend)).toEqual([{ fullscreen: true }]);

    held.ready?.();
    await flush();
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
  });

  it("drops a stale refused fullscreen answer after the ride left", async () => {
    const { backend, shell } = await wideRide();
    backend.refuseCommand.set_fullscreen = "this platform has no desktop window to go fullscreen";
    const held: { command: string; ready?: () => void } = { command: "set_fullscreen" };
    backend.hold = held;
    click(toggleOf(shell));
    await flush();

    shell.navigate("home");
    await flush();
    held.ready?.();
    await flush();
    await flush();
    expect(setFullscreenCalls(backend)).toEqual([
      { fullscreen: true },
      { fullscreen: false }
    ]);
    expect(shell.getAttribute("data-fullscreen")).toBe("false");
    expect(shell.error).toBeNull();
  });
});

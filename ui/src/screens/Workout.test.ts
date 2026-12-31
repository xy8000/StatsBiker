// <sb-screen-workout> module-level tests (UI-06, UI-22; PLT-22/BE-102): the
// screen registry entry, the shell request forwards, the defensive arms and
// the display awake flag. The concern tests live in ui/src/screens/workout/.

import { afterEach, describe, expect, it, vi } from "vitest";
import { SegmentedControl } from "../components/SegmentedControl";
import { t } from "../copy/strings";
import type {
  ClusterRideDto,
  ClusterSessionDto,
  NoticeDto,
  SessionStateDto
} from "../ipc";
import clusterMirrorRideFixture from "../../tests/fixtures/cluster-state-mirror-ride.json";
import { mirrorSessionDto } from "./workout/mirror";
import { setTransport } from "../ipc";
import {
  ScreenWorkout,
  WORKOUT_ACTIONS
} from "./Workout";
import type { ScreenContext } from "./screen";
import {
  headerBlockName,
  pauseContext
} from "./workout/readouts";
import * as Workout from "./Workout";
import {
  flush,
  fixtureDto,
  withLive,
  freeRideDto,
  pausedDto,
  renderDto,
  notice,
  currentValue,
  rowLabel,
  click,
  listenOwn,
  pauseValue,
  withNotices,
  noticeDialogOf,
  standingRowOf,
  renderWideScreen
} from "../../tests/workout-test-support";

describe("04 Workout screen — module lifecycle", () => {
  it("mounts the screen element for the route and renders the delivered DTO", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    const ctx: ScreenContext = { route: "workout", navigate: vi.fn() };
    Workout.mount(root, ctx);

    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;
    expect(screen).not.toBeNull();
    expect(screen.classList.contains("sb-screen")).toBe(true);
    expect(screen.getAttribute("data-route")).toBe("workout");

    Workout.update(fixtureDto());
    await flush();
    expect(screen.querySelector("h1")?.textContent).toBe("10 min at 90 %");
    expect(currentValue(screen, "power")).toBe("218");
  });

  it("ignores a non-object DTO and a late answer after unmount", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });

    Workout.update("not a dto");
    Workout.update(null);
    await flush();
    expect(root.querySelector("sb-screen-workout")).not.toBeNull();

    Workout.unmount();
    expect(root.querySelector("sb-screen-workout")).toBeNull();
    expect(() => Workout.update(fixtureDto())).not.toThrow();
    await flush();
    expect(root.querySelector("sb-screen-workout")).toBeNull();
  });
});

describe("04 Workout screen — fallback arms", () => {
  it("falls back to the workout name and the bare interval when a block label is blank or missing", () => {
    const dto = fixtureDto();
    const plan = dto.plan as unknown as { blocks: Array<Record<string, unknown>> } | null;
    expect(plan).not.toBeNull();
    const blocks = (plan?.blocks ?? []).map((block, index) =>
      index === 0 ? { ...block, label: "   " } : index === 1 ? { ...block, label: undefined } : block
    );
    const blank = {
      ...dto,
      plan: { ...(plan as Record<string, unknown>), blocks },
      blockIndex: 0,
      blockCount: 7,
      name: "Plan B"
    } as unknown as SessionStateDto;
    expect(headerBlockName(blank)).toBe("Plan B");
    // No workout name either: the block name is empty and the pause line is
    // the bare interval.
    const unnamed = { ...blank, name: null } as unknown as SessionStateDto;
    expect(headerBlockName(unnamed)).toBe("");
    expect(pauseContext(unnamed)).toBe("interval 1 of 7");
    // A block whose label is missing reads the same way at interval 2.
    const missingLabel = { ...unnamed, blockIndex: 1 } as unknown as SessionStateDto;
    expect(headerBlockName(missingLabel)).toBe("");
    expect(pauseContext(missingLabel)).toBe("interval 2 of 7");
  });

  it("draws empty notice title and cause when a notice record carries none", async () => {
    const bare = (overrides: Partial<NoticeDto> = {}): NoticeDto =>
      ({ ...notice(overrides), title: undefined, body: undefined } as unknown as NoticeDto);

    // Compact: the standing row and the announcement dialog.
    const compact = await renderDto(withNotices([bare({ standing: true })], 2_250_000));
    const row = standingRowOf(compact);
    expect(row?.querySelector(".sb-notice__label")?.textContent).toBe("");
    expect(row?.querySelector(".sb-notice__cause")?.textContent).toBe("");
    const dialog = noticeDialogOf(compact);
    expect(dialog.querySelector(".sb-notice-dialog__title")?.textContent).toBe("");
    expect(dialog.querySelector(".sb-notice-dialog__body")?.textContent).toBe("");

    // Wide: the reserved rail draws a non-standing active notice when no
    // standing one exists, with the same empty guard.
    document.body.replaceChildren();
    const wide = await renderWideScreen(withLive({ notices: [bare()] }));
    const railRow = wide.querySelector(".sb-screen-workout__rail-notice");
    expect(railRow?.querySelector(".sb-notice__label")?.textContent).toBe("");
    expect(railRow?.querySelector(".sb-notice__cause")?.textContent).toBe("");
  });

  it("renders N.A. for an unusable elapsed time on the paused card", async () => {
    const dto = pausedDto();
    dto.elapsedMs = Number.NaN;
    const screen = await renderDto(dto);
    expect(pauseValue(screen)).toBe(t("common.notAvailable"));
  });

  it("answers module-level exit, mode-reject and mode-confirm requests with false when no screen is mounted", async () => {
    Workout.unmount();
    expect(Workout.requestExit()).toBe(false);
    expect(Workout.rejectMode(null)).toBe(false);
    expect(Workout.confirmMode()).toBe(false);
    expect(Workout.pollLost()).toBe(false);
    expect(Workout.pollRestored()).toBe(false);
    expect(Workout.confirmCommand()).toBe(false);
  });

  it("ends the optimistic mode override with confirmMode and ignores the active segment (v0.1.8)", async () => {
    // Operator report 2026-12-20, v0.1.8: a mode request the shell could not
    // run kept the override painted and the active segment swallowed every
    // further tap. confirmMode ends the override once the shell's answer is
    // in; a click on the already active segment sends nothing at all.
    const screen = await renderDto(fixtureDto());
    const mode = screen.querySelector("sb-segmented-control") as SegmentedControl;
    const own = listenOwn(screen);

    // The active segment is inert: no request, no override, no hint.
    click(mode.querySelector('[data-option="erg"]'));
    await flush();
    expect(own).toEqual([]);
    expect(screen.controlMode).toBe("erg");
    expect(screen.modeHint).toBeNull();

    // An idle segment is optimistic until the shell's answer arrives …
    click(mode.querySelector('[data-option="sim"]'));
    await flush();
    expect(screen.controlMode).toBe("sim");
    expect(mode.mode).toBe("sim");
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.mode, mode: "sim", controlMode: "sim" }]);

    // … and confirmMode ends the override: the switch follows the DTO again.
    screen.confirmMode();
    await flush();
    expect(screen.controlMode).toBe("erg");
    expect(mode.mode).toBe("erg");
    expect(screen.modeHint).toBeNull();

    // Without an override it is a no-op (no wrong mode, no hint).
    screen.confirmMode();
    await flush();
    expect(screen.controlMode).toBe("erg");
    expect(screen.modeHint).toBeNull();

    // The module-level helper reaches the mounted screen and reports it.
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    Workout.update(fixtureDto());
    await flush();
    const mounted = root.querySelector("sb-screen-workout") as ScreenWorkout;
    click(
      mounted.querySelector('sb-segmented-control [data-option="sim"]') ?? null
    );
    await flush();
    expect(mounted.controlMode).toBe("sim");
    expect(Workout.confirmMode()).toBe(true);
    await flush();
    expect(mounted.controlMode).toBe("erg");
    Workout.unmount();
    root.remove();
  });

  it("ignores malformed and guard-only actions, and opens the guarded leave only once", async () => {
    const screen = await renderDto(withLive({ notices: [] }));
    const own = listenOwn(screen);
    const host = screen.querySelector(".sb-screen-workout__stats") as HTMLElement;
    const action = (detail: unknown): void => {
      host.dispatchEvent(new CustomEvent("sb-action", { detail, bubbles: true }));
    };

    // A CustomEvent without a detail reads null; a string detail is not an object.
    action(null);
    action("mode");
    // Guard-only actions without their precondition: no open leave dialog, no
    // mode hint, no standing notice to reopen.
    action({ name: WORKOUT_ACTIONS.stay });
    action({ name: WORKOUT_ACTIONS.dismissModeHint });
    action({ name: WORKOUT_ACTIONS.reopen });
    // A mode word outside erg / sim never switches the screen.
    action({ name: WORKOUT_ACTIONS.mode, mode: "bogus" });
    await flush();
    expect(own).toEqual([]);
    expect(screen.leaveOpen).toBe(false);
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
    expect(screen.controlMode).toBe("erg");

    // A second guarded-leave request while the dialog stands is a no-op.
    screen.requestExit();
    await flush();
    expect(screen.leaveOpen).toBe(true);
    screen.requestExit();
    await flush();
    expect(screen.leaveOpen).toBe(true);
    expect(screen.querySelectorAll(".sb-screen-workout__leave-shell")).toHaveLength(1);
  });

  it("returns to the empty planned composition when the DTO is cleared back to null", async () => {
    const screen = await renderDto(freeRideDto());
    expect(screen.getAttribute("data-ride")).toBe("free");
    screen.dto = null;
    await flush();
    expect(screen.getAttribute("data-ride")).toBe("plan");
    expect(screen.querySelector("sb-stepper")).toBeNull();
    expect(rowLabel(screen, "intervalLeft")).toBe(t("screens.workout.metric.intervalLeft"));
  });
});

describe("04 Workout screen — the display awake flag (BE-102, PLT-22)", () => {
  afterEach(() => {
    setTransport(null);
    document.body.replaceChildren();
  });

  it("calls set_screen_awake(true) once on mount and set_screen_awake(false) once on unmount", async () => {
    const calls: Array<{ command: string; args?: Record<string, unknown> | undefined }> = [];
    setTransport(async (command, args) => {
      calls.push({ command, args });
      return null;
    });
    const awakeCalls = () => calls.filter((call) => call.command === "set_screen_awake");

    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    await flush();
    expect(awakeCalls()).toEqual([{ command: "set_screen_awake", args: { awake: true } }]);

    // Polls while the screen stays visible never repeat the call.
    Workout.update(fixtureDto());
    await flush();
    Workout.update(fixtureDto());
    await flush();
    expect(awakeCalls()).toHaveLength(1);

    // Leaving the route (Summary, History or ride end — the shell unmounts the
    // screen) clears the flag exactly once; a second unmount sends nothing.
    Workout.unmount();
    await flush();
    expect(awakeCalls()).toEqual([
      { command: "set_screen_awake", args: { awake: true } },
      { command: "set_screen_awake", args: { awake: false } }
    ]);
    Workout.unmount();
    await flush();
    expect(awakeCalls()).toHaveLength(2);
  });

  it("swallows a refused set_screen_awake and leaves the workout screen rendered", async () => {
    const calls: string[] = [];
    setTransport(async (command) => {
      calls.push(command);
      if (command === "set_screen_awake") {
        return Promise.reject({ message: "no activity window", retryable: false });
      }
      return null;
    });

    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    Workout.update(fixtureDto());
    await flush();

    // The refusal breaks nothing: the screen renders the ride and the flag
    // both ways stays swallowed.
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout | null;
    expect(screen).not.toBeNull();
    expect(screen?.querySelector("sb-ride-header h1")?.textContent).toBe("10 min at 90 %");
    expect(calls.filter((command) => command === "set_screen_awake")).toHaveLength(1);

    expect(() => Workout.unmount()).not.toThrow();
    await flush();
    expect(calls.filter((command) => command === "set_screen_awake")).toHaveLength(2);
  });
});

describe("04 Workout screen — the mirrored workout (issue 695)", () => {
  function mirrored(): { session: ClusterSessionDto; ride: ClusterRideDto } {
    const state = structuredClone(clusterMirrorRideFixture) as unknown as {
      session: ClusterSessionDto | null;
    };
    const session = state.session;
    const ride = session?.ride ?? null;
    if (session === null || ride === null) throw new Error("mirror-ride fixture has no ride");
    return { session, ride };
  }

  it("renders the mirrored ride through the same screen: block, elapsed/remaining, target, scale, mode and live values", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    const ctx: ScreenContext = { route: "workout", navigate: vi.fn() };
    Workout.mount(root, ctx);
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;

    const { session, ride } = mirrored();
    Workout.updateCluster(session);
    Workout.update(mirrorSessionDto(ride, session, ride.nowMs ?? 0));
    await flush();

    expect(screen.getAttribute("data-cluster-role")).toBe("mirrored");
    expect(screen.querySelector("h1")?.textContent).toBe("10 min at 90 %");
    expect(currentValue(screen, "power")).toBe("218");
    expect(currentValue(screen, "heartRate")).toBe("142");
    expect(currentValue(screen, "cadence")).toBe("87");
    expect(screen.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");
    expect(screen.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe("erg");
    const text = screen.textContent ?? "";
    expect(text).toContain("INTERVAL 6 / 7");
    expect(text).toContain("INTERVAL LEFT06:30");
    expect(text).toContain("WORKOUT LEFT12:30");
    expect(text).toContain("203");
    expect(text).toContain("TARGET");
  });

  it("keeps the pending ring of a control pressed on the mirror until the ack changes the resolved field", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;

    const { session, ride } = mirrored();
    Workout.updateCluster(session);
    Workout.update(mirrorSessionDto(ride, session, ride.nowMs ?? 0));
    await flush();

    expect(Workout.beginPending(WORKOUT_ACTIONS.next, {})).toBe(true);
    await flush();
    expect(screen.getAttribute("data-pending")).toBe("next");
    expect(screen.querySelector(".sb-screen-workout__pending")).not.toBeNull();

    // The next cluster read carries the advanced block: the ack clears the ring.
    const acked = { ...ride, blockIndex: (ride.blockIndex ?? 0) + 1 };
    Workout.update(mirrorSessionDto(acked, session, ride.nowMs ?? 0));
    await flush();
    expect(screen.getAttribute("data-pending")).toBe("");
    expect(screen.querySelector(".sb-screen-workout__pending")).toBeNull();
  });
});

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
  vi.useRealTimers();
});

describe("pending ring node identity (issue 731)", () => {
  it("keeps the pending ring node across a re-render while the action is pending", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;

    const state = structuredClone(clusterMirrorRideFixture) as unknown as {
      session: ClusterSessionDto | null;
    };
    const session = state.session;
    const ride = session?.ride ?? null;
    if (session === null || ride === null) throw new Error("mirror-ride fixture has no ride");
    Workout.updateCluster(session);
    const dto = mirrorSessionDto(ride, session, ride.nowMs ?? 0);
    Workout.update(dto);
    await flush();

    expect(Workout.beginPending(WORKOUT_ACTIONS.next, {})).toBe(true);
    await flush();
    const ring = screen.querySelector(".sb-screen-workout__pending");
    expect(ring).not.toBeNull();

    // A polled update while pending re-renders the screen but keeps the ring node.
    Workout.update(structuredClone(dto));
    await flush();
    expect(screen.querySelector(".sb-screen-workout__pending")).toBe(ring);

    const acked = { ...ride, blockIndex: (ride.blockIndex ?? 0) + 1 };
    Workout.update(mirrorSessionDto(acked, session, ride.nowMs ?? 0));
    await flush();
    expect(screen.querySelector(".sb-screen-workout__pending")).toBeNull();
  });
});

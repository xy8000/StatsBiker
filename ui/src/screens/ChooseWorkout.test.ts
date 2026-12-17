// <sb-screen-choose-workout> DOM tests (UI-09): the library read, the four
// slots in order with YOUR WORKOUTS above them, the empty-slot line, the
// thumbnail rows and the pre-selection highlight, the in-place detail opened
// by a row tap, the repeat Stepper (bounded at 1 and 99, WKT-08) calling
// set_repeats with the duration taken from the returned PreRideDto (WKT-10),
// the estimates without a load figure (Q18 = a), the Choose route (PLT-15),
// the library-error dialog carrying the count only (WKT-13), the read error
// and retry path, and the profile projection helper.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import chooseWorkoutFixture from "../../tests/fixtures/choose-workout.json";
import setRepeatsFixture from "../../tests/fixtures/set-repeats.json";
import workoutLibraryFixture from "../../tests/fixtures/workout-library.json";
import { t } from "../copy/strings";
import {
  setTransport,
  type ErrorDto,
  type PreRideDto,
  type TargetDto,
  type WorkoutLibraryDto
} from "../ipc";
import { formatDuration, formatKj } from "../lib/format";
import {
  CHOOSE_WORKOUT_ACTIONS,
  ScreenChooseWorkout,
  SLOT_MINUTES,
  profileFromPreRide,
  rowMeta,
  slotHeading
} from "./ChooseWorkout";
import * as ChooseWorkout from "./ChooseWorkout";
import type { ScreenContext } from "./screen";

const flush = async (turns = 25): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function libraryFixture(): WorkoutLibraryDto {
  return structuredClone(workoutLibraryFixture) as unknown as WorkoutLibraryDto;
}

function basePreRide(): PreRideDto {
  return structuredClone(chooseWorkoutFixture) as unknown as PreRideDto;
}

function preRideFor(
  count: number,
  totalDurationS = 600 + count * 600 + (count - 1) * 120 + 360
): PreRideDto {
  const base = basePreRide();
  const warm = base.plan.blocks[0];
  const work = base.plan.blocks[1];
  const recovery = base.plan.blocks[2];
  const cool = base.plan.blocks[base.plan.blocks.length - 1];
  if (warm === undefined || work === undefined || recovery === undefined || cool === undefined) {
    throw new Error("choose-workout fixture shape changed");
  }
  const blocks = [{ ...warm, index: 0 }];
  for (let repetition = 0; repetition < count; repetition += 1) {
    blocks.push({ ...work, index: blocks.length });
    if (repetition < count - 1) blocks.push({ ...recovery, index: blocks.length });
  }
  blocks.push({ ...cool, index: blocks.length });
  return {
    ...base,
    plan: {
      ...base.plan,
      repeatCount: count,
      blocks,
      totalDurationS,
      totalWorkKj: 400 + count * 40
    },
    repeat: { count, min: 1, max: 99 }
  };
}

interface Call {
  command: string;
  args: Record<string, unknown> | undefined;
}

interface TransportOptions {
  library?: () => Promise<WorkoutLibraryDto>;
  choose?: (workoutId: string) => Promise<PreRideDto>;
  repeats?: (count: number) => Promise<PreRideDto>;
}

function installTransport(options: TransportOptions = {}): Call[] {
  const calls: Call[] = [];
  setTransport((command, args) => {
    calls.push({ command, args: args === undefined ? undefined : { ...args } });
    switch (command) {
      case "workout_library":
        return options.library ? options.library() : Promise.resolve(libraryFixture());
      case "choose_workout":
        return options.choose
          ? options.choose(String(args?.workoutId))
          : Promise.resolve(preRideFor(3));
      case "set_repeats":
        return options.repeats
          ? options.repeats(Number(args?.count))
          : Promise.resolve(preRideFor(Number(args?.count)));
      default:
        return Promise.reject({ message: `no fixture for command: ${command}`, retryable: false });
    }
  });
  return calls;
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function mountScreen(): { root: HTMLElement; screen: ScreenChooseWorkout } {
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = { route: "choose", navigate: vi.fn() };
  ChooseWorkout.mount(root, ctx);
  const screen = root.querySelector("sb-screen-choose-workout") as ScreenChooseWorkout;
  return { root, screen };
}

async function renderDto(dto: WorkoutLibraryDto): Promise<ScreenChooseWorkout> {
  const screen = document.createElement("sb-screen-choose-workout") as ScreenChooseWorkout;
  document.body.append(screen);
  screen.dto = dto;
  await flush();
  return screen;
}

function rows(screen: ScreenChooseWorkout): HTMLElement[] {
  return [...screen.querySelectorAll<HTMLElement>(".sb-screen-choose-workout__row")];
}

function rowOf(screen: ScreenChooseWorkout, id: string): HTMLElement {
  const row = rows(screen).find((candidate) => candidate.getAttribute("data-workout-id") === id);
  if (row === undefined) throw new Error(`row missing: ${id}`);
  return row;
}

function detail(screen: ScreenChooseWorkout): HTMLElement | null {
  return screen.querySelector<HTMLElement>(".sb-screen-choose-workout__detail");
}

function control(screen: ScreenChooseWorkout, kind: "minus" | "plus"): HTMLButtonElement {
  const button = screen.querySelector<HTMLButtonElement>(
    `.sb-screen-choose-workout__detail sb-stepper .sb-stepper__button-${kind}`
  );
  if (button === null) throw new Error(`${kind} control missing`);
  return button;
}

function derivedDuration(screen: ScreenChooseWorkout): string {
  return (
    screen.querySelector(".sb-screen-choose-workout__derived-value")?.textContent ?? ""
  );
}

function estimateValue(screen: ScreenChooseWorkout, which: "duration" | "work"): string {
  return (
    screen.querySelector(
      `.sb-screen-choose-workout__estimate-cell[data-estimate="${which}"] .sb-screen-choose-workout__estimate-value`
    )?.textContent ?? ""
  );
}

afterEach(() => {
  ChooseWorkout.unmount();
  document.body.replaceChildren();
  setTransport(null);
  vi.restoreAllMocks();
});

describe("choose screen read", () => {
  it("fetches workout_library once on mount and renders header, own workouts and the four slots in order", async () => {
    const calls = installTransport();
    const { root, screen } = mountScreen();
    await flush();

    expect(calls.filter((call) => call.command === "workout_library")).toHaveLength(1);
    expect(screen.getAttribute("data-route")).toBe("choose");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.chooseWorkout.title")
    );
    expect(
      screen.querySelector<HTMLButtonElement>(".sb-screen-header-phone__back")?.hidden
    ).toBe(false);

    // YOUR WORKOUTS first, then the four slots 30 / 60 / 90 / 120 in order.
    const groups = [...screen.querySelectorAll<HTMLElement>(".sb-screen-choose-workout__group")];
    expect(groups.map((group) => group.getAttribute("data-group") ?? group.getAttribute("data-slot"))).toEqual([
      "your-workouts",
      "30",
      "60",
      "90",
      "120"
    ]);
    expect(SLOT_MINUTES).toEqual([30, 60, 90, 120]);
    expect(groups.map((group) => group.querySelector("h2")?.textContent)).toEqual([
      "Your workouts",
      "30 minutes",
      "60 minutes",
      "90 minutes",
      "120 minutes"
    ]);

    expect(root.querySelector("sb-screen-choose-workout")).toBe(screen);
    expect(rows(screen)).toHaveLength(5);
  });

  it("renders one ListTile row per workout with the real duration, block count, repeat count and a thumbnail profile", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());

    const sweetSpot = rowOf(screen, "starter-sweet-spot-3x10");
    const tile = sweetSpot.querySelector("sb-list-tile");
    expect(tile?.querySelector(".sb-list-tile__title")?.textContent).toBe("Sweet Spot 3 × 10");
    expect(tile?.querySelector(".sb-list-tile__meta")?.textContent).toBe(
      `${formatDuration(3000 * 1000)} · 7 blocks · 3 repeats`
    );
    expect(tile?.getAttribute("role")).toBe("button");

    const thumb = sweetSpot.querySelector("sb-workout-profile");
    expect(thumb?.getAttribute("data-mode")).toBe("thumbnail");
    expect(thumb?.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 326 72");

    // The 120-minute session has no repeat group — its meta names no repeat.
    const longRide = rowOf(screen, "starter-the-long-ride");
    expect(longRide.querySelector(".sb-list-tile__meta")?.textContent).toBe(
      `${formatDuration(7200 * 1000)} · 4 blocks`
    );

    // Own workouts sit in their own group, above the slots.
    const own = rowOf(screen, "own-over-under");
    expect(own.closest("[data-group]")?.getAttribute("data-group")).toBe("your-workouts");
  });

  it("highlights the pre-selected row with the marker and the attribute", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());

    const preselected = rowOf(screen, "starter-sweet-spot-3x10");
    expect(preselected.getAttribute("data-preselected")).toBe("true");
    expect(preselected.querySelector(".sb-list-tile__status")?.textContent).toBe("Preselected");
    expect(preselected.querySelector<HTMLElement>(".sb-list-tile__status")?.hidden).toBe(false);

    for (const row of rows(screen)) {
      if (row === preselected) continue;
      expect(row.getAttribute("data-preselected")).toBe("false");
      expect(row.querySelector<HTMLElement>(".sb-list-tile__status")?.hidden).toBe(true);
    }
  });

  it("keeps every empty group with its heading and the one-line empty state", async () => {
    installTransport();
    const dto = libraryFixture();
    dto.yourWorkouts = [];
    dto.slots = dto.slots.map((slot) => ({ ...slot, workouts: [] }));
    const screen = await renderDto(dto);

    const groups = [...screen.querySelectorAll<HTMLElement>(".sb-screen-choose-workout__group")];
    expect(groups).toHaveLength(5);
    for (const group of groups) {
      expect(group.querySelector("h2")?.textContent).not.toBe("");
      const empty = group.querySelector<HTMLElement>(".sb-screen-choose-workout__empty");
      expect(empty?.hidden).toBe(false);
    }
    const ownEmpty = groups[0]?.querySelector(".sb-screen-choose-workout__empty");
    expect(ownEmpty?.textContent).toBe(t("screens.chooseWorkout.noOwnWorkouts"));
    const slotEmpty = groups[1]?.querySelector(".sb-screen-choose-workout__empty");
    expect(slotEmpty?.textContent).toBe(t("screens.chooseWorkout.emptySlot"));
    expect(rows(screen)).toHaveLength(0);
  });
});

describe("choose screen detail", () => {
  it("opens the detail block in place under the tapped row with the full profile and the pre-ride plan", async () => {
    const calls = installTransport();
    const screen = await renderDto(libraryFixture());

    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();

    expect(calls.filter((call) => call.command === "choose_workout")).toEqual([
      { command: "choose_workout", args: { workoutId: "starter-sweet-spot-3x10" } }
    ]);
    expect(screen.activeWorkoutId).toBe("starter-sweet-spot-3x10");

    const open = detail(screen);
    expect(open).not.toBeNull();
    expect(open?.parentElement).toBe(rowOf(screen, "starter-sweet-spot-3x10"));
    expect(rowOf(screen, "starter-sweet-spot-3x10").getAttribute("data-open")).toBe("true");

    const profile = open?.querySelector("sb-workout-profile");
    expect(profile?.getAttribute("data-mode")).toBe("full");
    expect(profile?.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 358 240");
    expect(profile?.querySelectorAll(".sb-workout-profile__block")).toHaveLength(7);

    expect(control(screen, "minus").disabled).toBe(false);
    expect(control(screen, "plus").disabled).toBe(false);
    expect(derivedDuration(screen)).toBe(formatDuration(3000 * 1000));
    expect(estimateValue(screen, "duration")).toBe(formatDuration(3000 * 1000));
    expect(estimateValue(screen, "work")).toBe(formatKj(520));
    expect(
      screen.querySelector(".sb-screen-choose-workout__derived-caption")?.textContent
    ).toBe("from the repeat count");
    expect(
      open?.querySelector(".sb-screen-choose-workout__detail-content > sb-button-primary")
        ?.textContent
    ).toBe(t("screens.chooseWorkout.choose"));
  });

  it("shows the estimates with duration and work only — no load figure (Q18 = a)", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();

    const open = detail(screen);
    const text = open?.textContent ?? "";
    expect(text).not.toMatch(/\bload\b/i);
    const labels = [...(open?.querySelectorAll(".sb-screen-choose-workout__estimate-cell") ?? [])];
    expect(labels.map((cell) => cell.getAttribute("data-estimate"))).toEqual(["duration", "work"]);
  });

  it("tapping the open row again closes the detail", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());

    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();
    expect(detail(screen)).not.toBeNull();

    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();
    expect(detail(screen)).toBeNull();
    expect(screen.activeWorkoutId).toBeNull();
  });

  it("re-renders the detail in one pass per repeat step from the returned PreRideDto", async () => {
    const sentinelDuration = 4440;
    const calls = installTransport({
      repeats: (count) => Promise.resolve(preRideFor(count, sentinelDuration))
    });
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();
    expect(derivedDuration(screen)).toBe(formatDuration(3000 * 1000));

    const renderSpy = vi.spyOn(
      ScreenChooseWorkout.prototype as unknown as { render: () => void },
      "render"
    );
    click(control(screen, "plus"));
    await flush();

    // set_repeats carried the whole-block step and the DTO's duration is what
    // the screen shows (not a value computed here — WKT-10).
    expect(calls.filter((call) => call.command === "set_repeats")).toEqual([
      { command: "set_repeats", args: { count: 4 } }
    ]);
    expect(derivedDuration(screen)).toBe(formatDuration(sentinelDuration * 1000));
    expect(estimateValue(screen, "duration")).toBe(formatDuration(sentinelDuration * 1000));
    expect(estimateValue(screen, "work")).toBe(formatKj(400 + 4 * 40));
    expect(renderSpy).toHaveBeenCalledTimes(1);

    // The full profile followed the returned plan: 9 blocks, four repetitions.
    expect(
      screen.querySelectorAll(".sb-screen-choose-workout__detail .sb-workout-profile__block")
    ).toHaveLength(9);
    expect(
      screen.querySelector(".sb-screen-choose-workout__detail .sb-workout-profile__repeat-count")
        ?.textContent
    ).toBe(`×4`);
  });

  it("disables − at the minimum and + at the maximum with no error text (WKT-08)", async () => {
    installTransport({ choose: () => Promise.resolve(preRideFor(1)) });
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();

    expect(control(screen, "minus").disabled).toBe(true);
    expect(control(screen, "plus").disabled).toBe(false);
    const lowText = (detail(screen)?.textContent ?? "").toLowerCase();
    expect(lowText).not.toContain("error");
    expect(lowText).not.toContain("must");
    expect(lowText).not.toContain("invalid");

    // Close the row, then open it again against a plan already at the maximum.
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();
    const calls = installTransport({ choose: () => Promise.resolve(preRideFor(99)) });
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();
    expect(control(screen, "plus").disabled).toBe(true);
    expect(control(screen, "minus").disabled).toBe(false);
    // Pressing a disabled control asks the core for nothing.
    click(control(screen, "plus"));
    await flush();
    expect(calls.filter((call) => call.command === "set_repeats")).toHaveLength(0);
  });

  it("shows no repeat stepper for a template without a repeat group", async () => {
    const base = preRideFor(3);
    const noRepeat: PreRideDto = { ...base, repeat: null, plan: { ...base.plan, repeatCount: null } };
    installTransport({ choose: () => Promise.resolve(noRepeat) });
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-the-long-ride").querySelector("sb-list-tile"));
    await flush();

    const controls = screen.querySelector<HTMLElement>(".sb-screen-choose-workout__controls");
    expect(controls?.hidden).toBe(true);
    expect(derivedDuration(screen)).toBe(formatDuration(3000 * 1000));
  });

  it("shows the detail error state with a retry that re-opens the row", async () => {
    let attempts = 0;
    installTransport({
      choose: () => {
        attempts += 1;
        if (attempts === 1) {
          return Promise.reject({ message: "choose failed", retryable: true });
        }
        return Promise.resolve(preRideFor(3));
      }
    });
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();

    const errorView = screen.querySelector<HTMLElement>(
      ".sb-screen-choose-workout__detail-error"
    );
    expect(errorView?.hidden).toBe(false);
    expect(errorView?.textContent).toContain("choose failed");

    click(errorView?.querySelector(".sb-empty-state__action"));
    await flush();
    expect(attempts).toBe(2);
    expect(detail(screen)?.querySelector("sb-stepper")).not.toBeNull();
  });
});

describe("choose screen actions", () => {
  it("Choose emits one routed sb-action to preRide carrying the workout id", async () => {
    installTransport();
    const { root, screen } = mountScreen();
    await flush();

    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();

    const routed: Array<Record<string, unknown>> = [];
    root.addEventListener("sb-action", (event) => {
      const detailValue = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detailValue !== null && typeof detailValue === "object" && "route" in detailValue) {
        routed.push({ ...detailValue, target: event.target });
      }
    });

    click(screen.querySelector(".sb-screen-choose-workout__detail-content > sb-button-primary"));
    await flush();

    expect(routed).toHaveLength(1);
    expect(routed[0]).toEqual({
      name: CHOOSE_WORKOUT_ACTIONS.choose,
      route: "preRide",
      workoutId: "starter-sweet-spot-3x10",
      target: screen
    });
  });

  it("the library-error dialog shows the count only and leaves the library visible (WKT-13)", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());

    screen.libraryError = { failedCount: 4, loadedCount: 4 };
    await flush();

    const scrim = screen.querySelector<HTMLElement>(".sb-screen-choose-workout__scrim");
    expect(scrim?.hidden).toBe(false);
    const dialog = scrim?.querySelector("sb-dialog-form");
    expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Could not load 4 files"
    );
    expect(dialog?.querySelector(".sb-dialog-form__body")?.textContent).toBe("4 of 8 templates");
    expect(dialog?.querySelector("sb-button-primary")?.textContent).toBe("OK");
    expect(dialog?.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);
    expect(dialog?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);

    // The library under the scrim is untouched: no file names, no reasons.
    const body = screen.querySelector<HTMLElement>(".sb-screen-choose-workout__body");
    expect(body?.hidden).toBe(false);
    expect(rows(screen)).toHaveLength(5);

    click(dialog?.querySelector("sb-button-primary"));
    await flush();
    expect(scrim?.hidden).toBe(true);
    expect(rows(screen)).toHaveLength(5);
  });

  it("renders the read error state and retries the library read", async () => {
    let attempts = 0;
    installTransport({
      library: () => {
        attempts += 1;
        if (attempts === 1) {
          return Promise.reject({ message: "library unavailable", retryable: true } as ErrorDto);
        }
        return Promise.resolve(libraryFixture());
      }
    });
    const { screen } = mountScreen();
    await flush();

    const errorView = screen.querySelector<HTMLElement>(".sb-screen-choose-workout__error");
    expect(screen.error).toEqual({ message: "library unavailable", retryable: true });
    expect(errorView?.hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-choose-workout__body")?.hidden).toBe(true);

    click(errorView?.querySelector(".sb-empty-state__action"));
    await flush();

    expect(attempts).toBe(2);
    expect(screen.error).toBeNull();
    expect(errorView?.hidden).toBe(true);
    expect(rows(screen)).toHaveLength(5);
  });

  it("accepts a dto through the module update() and cleans up on unmount()", async () => {
    installTransport();
    const { root, screen } = mountScreen();
    await flush();

    const changed = libraryFixture();
    changed.preselectedId = "own-over-under";
    ChooseWorkout.update(changed);
    await flush();
    expect(rowOf(screen, "own-over-under").getAttribute("data-preselected")).toBe("true");

    ChooseWorkout.unmount();
    expect(root.querySelector("sb-screen-choose-workout")).toBeNull();
  });
});

describe("choose screen helpers", () => {
  it("rowMeta names the real duration, block count and repeat count with singular/plural wording", () => {
    const dto = libraryFixture();
    const sweetSpot = dto.slots[1]?.workouts[0];
    expect(sweetSpot).toBeDefined();
    if (sweetSpot === undefined) return;
    expect(rowMeta(sweetSpot)).toBe("50:00 · 7 blocks · 3 repeats");

    const single = {
      ...sweetSpot,
      durationS: 60,
      blockCount: 1,
      repeat: { count: 1, min: 1, max: 99 }
    };
    expect(rowMeta(single)).toBe("01:00 · 1 block · 1 repeat");
  });

  it("slotHeading labels the four fixed slots from the catalogue", () => {
    expect(SLOT_MINUTES.map(slotHeading)).toEqual([
      "30 minutes",
      "60 minutes",
      "90 minutes",
      "120 minutes"
    ]);
  });

  it("profileFromPreRide maps percent, absolute watts and ramps to heightPermille", () => {
    const dto = libraryFixture();
    const template = dto.slots[1]?.workouts[0];
    if (template === undefined) throw new Error("template missing");
    const preRide = preRideFor(3);
    preRide.plan.blocks[0] = {
      ...preRide.plan.blocks[0]!,
      target: { kind: "ramp", from: { kind: "percentFtp", percent: 55 }, to: { kind: "percentFtp", percent: 65 } }
    };
    preRide.plan.blocks[1] = {
      ...preRide.plan.blocks[1]!,
      target: { kind: "power", value: { kind: "watts", watts: 198 } }
    };
    preRide.plan.blocks[2] = {
      ...preRide.plan.blocks[2]!,
      target: { kind: "power", value: { kind: "percentFtp", percent: 60 } }
    };

    const profile = profileFromPreRide(preRide, template);
    expect(profile.blocks.map((block) => block.heightPermille)).toEqual([
      600,
      880,
      600,
      900,
      600,
      900,
      500
    ]);
    expect(profile.repeat).toEqual({ firstIndex: 1, blockCount: 5, times: 3 });

    // A larger plan grows the repeat bracket to the blocks between warm-up
    // and cool-down — read off the DTO's plan, not scaled from the count.
    const expanded = profileFromPreRide(preRideFor(4), template);
    expect(expanded.blocks).toHaveLength(9);
    expect(expanded.repeat).toEqual({ firstIndex: 1, blockCount: 7, times: 4 });
  });

  it("profileFromPreRide keeps the repeat null when the template has no repeat group", () => {
    const dto = libraryFixture();
    const template = dto.slots[3]?.workouts[0];
    if (template === undefined) throw new Error("template missing");
    const base = preRideFor(1);
    const noRepeat: PreRideDto = {
      ...base,
      plan: { ...base.plan, repeatCount: null }
    };
    expect(profileFromPreRide(noRepeat, template).repeat).toBeNull();
  });

  it("reads the same plan the set-repeats fixture describes", () => {
    const repeated = structuredClone(setRepeatsFixture) as unknown as PreRideDto;
    const dto = libraryFixture();
    const template = dto.slots[1]?.workouts[0];
    if (template === undefined) throw new Error("template missing");
    const profile = profileFromPreRide(repeated, template);
    expect(profile.blocks).toHaveLength(repeated.plan.blocks.length);
    expect(profile.repeat).toEqual({ firstIndex: 1, blockCount: 7, times: 4 });
  });

  it("keeps the target mapping a pure function of the DTO", () => {
    const ftpTarget = (target: TargetDto, ftpW: number): number => {
      const template = {
        id: "x",
        name: "x",
        description: "",
        starter: false,
        slotMinutes: null,
        durationS: 60,
        blockCount: 1,
        repeat: null,
        profile: { blocks: [], repeat: null }
      };
      const preRide: PreRideDto = {
        ...basePreRide(),
        ftpW,
        plan: {
          ...basePreRide().plan,
          repeatCount: null,
          blocks: [
            { index: 0, label: "x", kind: "work", durationS: 60, target, cadenceRpm: null }
          ]
        },
        repeat: null
      };
      return profileFromPreRide(preRide, template).blocks[0]?.heightPermille ?? -1;
    };
    expect(ftpTarget({ kind: "power", value: { kind: "percentFtp", percent: 88 } }, 225)).toBe(880);
    expect(ftpTarget({ kind: "power", value: { kind: "watts", watts: 225 } }, 225)).toBe(1000);
    expect(ftpTarget({ kind: "power", value: { kind: "watts", watts: 100 } }, 0)).toBe(0);
  });
});

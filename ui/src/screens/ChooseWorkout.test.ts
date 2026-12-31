// <sb-screen-choose-workout> DOM tests (UI-09): the library read, the four
// slots in order with YOUR WORKOUTS above them, the empty-slot line, the
// thumbnail rows and the `Preselected` word (the pre-selected row carries no
// highlight — operator decision 2026-12-20; only the row the athlete opens
// does), the in-place detail opened
// by a row tap, the repeat Stepper (bounded at 1 and 99, WKT-08) calling
// set_repeats with the duration taken from the returned PreRideDto (WKT-10),
// the estimates without a load figure (Q18 = a), the Choose route (PLT-15),
// the library-error dialog carrying the count only (WKT-13), the read error
// and retry path, and the profile taken from the PreRideDto as returned.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import chooseWorkoutFixture from "../../tests/fixtures/choose-workout.json";
import workoutLibraryFixture from "../../tests/fixtures/workout-library.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type ErrorDto,
  type HomeDto,
  type PreRideDto,
  type WorkoutImportRunDto,
  type WorkoutLibraryDto
} from "../ipc";
import { formatDuration, formatKj } from "../lib/format";
import { MOUNTED_REFRESH_MS } from "../lib/mountedRefresh";
import {
  CHOOSE_WORKOUT_ACTIONS,
  ScreenChooseWorkout,
  SLOT_MINUTES,
  importRefusalOf,
  importSourceLabel,
  librarySubtitle,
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
  const profileBlocks = base.profile.blocks;
  const pWarm = profileBlocks[0];
  const pWork = profileBlocks[1];
  const pRecovery = profileBlocks[2];
  const pCool = profileBlocks[profileBlocks.length - 1];
  if (
    warm === undefined ||
    work === undefined ||
    recovery === undefined ||
    cool === undefined ||
    pWarm === undefined ||
    pWork === undefined ||
    pRecovery === undefined ||
    pCool === undefined
  ) {
    throw new Error("choose-workout fixture shape changed");
  }
  const blocks = [{ ...warm, index: 0 }];
  const shapedProfile = [{ ...pWarm, index: 0 }];
  for (let repetition = 0; repetition < count; repetition += 1) {
    blocks.push({ ...work, index: blocks.length });
    shapedProfile.push({ ...pWork, index: shapedProfile.length });
    if (repetition < count - 1) {
      blocks.push({ ...recovery, index: blocks.length });
      shapedProfile.push({ ...pRecovery, index: shapedProfile.length });
    }
  }
  blocks.push({ ...cool, index: blocks.length });
  shapedProfile.push({ ...pCool, index: shapedProfile.length });
  const span = base.profile.repeat;
  const after = span === null ? 0 : profileBlocks.length - (span.firstIndex + span.blockCount);
  return {
    ...base,
    plan: {
      ...base.plan,
      repeatCount: count,
      blocks,
      totalDurationS,
      totalWorkKj: 400 + count * 40
    },
    profile: {
      blocks: shapedProfile,
      repeat:
        span === null
          ? null
          : {
              firstIndex: span.firstIndex,
              blockCount: shapedProfile.length - span.firstIndex - after,
              times: count
            },
      ftpW: base.profile.ftpW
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
  importRun?: () => Promise<WorkoutImportRunDto>;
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
      case "import_workouts_now":
        return options.importRun ? options.importRun() : Promise.resolve(cleanImportRun());
      default:
        return Promise.reject({ message: `no fixture for command: ${command}`, retryable: false });
    }
  });
  return calls;
}

/** A clean `import_workouts_now` answer (nothing refused). */
function cleanImportRun(): WorkoutImportRunDto {
  return {
    total: 2,
    added: 2,
    updated: 0,
    keptEdited: 0,
    unchanged: 0,
    removed: 0,
    restored: 0,
    refused: 0,
    stop: null
  };
}

/** A library DTO whose `template/library download` switch is on. */
function importEnabledLibrary(): WorkoutLibraryDto {
  const dto = libraryFixture();
  dto.importEnabled = true;
  return dto;
}

/** One imported row appended to YOUR WORKOUTS, with its provenance. */
function withImportedRow(
  dto: WorkoutLibraryDto,
  id: string,
  name: string,
  sourceRemoved: boolean
): WorkoutLibraryDto {
  const base = dto.yourWorkouts[0];
  if (base === undefined) throw new Error("the library fixture needs one own row");
  dto.yourWorkouts.push({
    ...structuredClone(base),
    id,
    name,
    importSource: "intervals",
    sourceRemoved
  });
  return dto;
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

  it("marks the pre-selected row with the status word only and leaves every row unopened", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());

    const preselected = rowOf(screen, "starter-sweet-spot-3x10");
    expect(preselected.getAttribute("data-preselected")).toBe("true");
    expect(preselected.querySelector(".sb-list-tile__status")?.textContent).toBe("Preselected");
    expect(preselected.querySelector<HTMLElement>(".sb-list-tile__status")?.hidden).toBe(false);
    // Operator decision 2026-12-20: the pre-selected row is not highlighted
    // before the athlete opens it, and `data-open` is the only mark there is.
    expect(preselected.getAttribute("data-open")).toBe("false");

    for (const row of rows(screen)) {
      expect(row.getAttribute("data-open")).toBe("false");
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
    // Operator decision 2026-12-20 (WKT-07 amended): the `from the repeat
    // count` caption is gone — no text, no empty placeholder node.
    expect(screen.querySelector(".sb-screen-choose-workout__derived-caption")).toBeNull();
    expect(open?.textContent ?? "").not.toContain("from the repeat count");
    // ISSUE-439: the compact `Choose` sits at the end of the detail block
    // (after the estimate) and the screen has no action footer bar any more
    // (ISSUE-458: its bottom footer is the phone tab bar). The open row draws
    // its graph once — the detail's full profile — while a closed row keeps
    // its thumbnail.
    expect(screen.querySelector(".sb-screen-choose-workout__footer")).toBeNull();
    const content = open?.querySelector(".sb-screen-choose-workout__detail-content");
    const choose = open?.querySelector("sb-button-primary");
    expect(choose?.textContent).toBe(t("screens.chooseWorkout.choose"));
    expect(choose?.hasAttribute("disabled")).toBe(false);
    expect(choose?.getAttribute("aria-disabled")).toBeNull();
    expect(content?.lastElementChild).toBe(choose);
    const openRow = rowOf(screen, "starter-sweet-spot-3x10");
    expect(openRow.querySelectorAll("sb-workout-profile")).toHaveLength(1);
    expect(openRow.querySelector("sb-workout-profile")?.getAttribute("data-mode")).toBe("full");
    const closedRow = rowOf(screen, "starter-the-long-ride");
    expect(closedRow.querySelectorAll("sb-workout-profile")).toHaveLength(1);
    expect(closedRow.querySelector("sb-workout-profile")?.getAttribute("data-mode")).toBe(
      "thumbnail"
    );
  });

  it("sets the repeat stepper and the derived duration in one row — repeats left, duration right", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();

    const open = detail(screen);
    const setup = open?.querySelector<HTMLElement>(".sb-screen-choose-workout__setup");
    expect(setup).not.toBeNull();
    expect([...(setup?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-screen-choose-workout__controls",
      "sb-screen-choose-workout__derived"
    ]);
    // The two blocks live in the same row wrapper under the profile, before
    // the estimate block; no caption node sits inside the derived block (label
    // + value only) and the `Choose` primary is the detail's last block
    // (ISSUE-439).
    expect(
      [...(open?.querySelector(".sb-screen-choose-workout__detail-content")?.children ?? [])].map(
        (child) =>
          child.classList.contains("sb-screen-choose-workout__setup") ||
          child.classList.contains("sb-screen-choose-workout__estimate")
            ? child.className
            : child.tagName.toLowerCase()
      )
    ).toEqual([
      "sb-workout-profile",
      "sb-screen-choose-workout__setup",
      "sb-screen-choose-workout__estimate",
      "sb-button-primary"
    ]);
    expect(
      [...(open?.querySelectorAll(".sb-screen-choose-workout__derived > *") ?? [])].map(
        (child) => child.className
      )
    ).toEqual([
      "sb-screen-choose-workout__derived-label",
      "sb-screen-choose-workout__derived-value"
    ]);
  });

  it("shows the estimates with duration and work only — no load figure (Q18 = a)", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();

    const open = detail(screen);
    const text = open?.textContent ?? "";
    expect(text).not.toMatch(/\bload\b/i);
    // Issue #656: the `Estimate · no ride yet` caption node is gone — the card
    // holds the row of two cells only (no section label above it).
    expect(text).not.toContain("no ride yet");
    const box = open?.querySelector<HTMLElement>(".sb-screen-choose-workout__estimate");
    expect(box?.querySelector("sb-section-label")).toBeNull();
    expect([...(box?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-screen-choose-workout__estimate-row"
    ]);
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

  it("opens and closes the row from anywhere on the card — tile and thumbnail — with one profile in the open row (ISSUE-439)", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());

    const sweetSpot = rowOf(screen, "starter-sweet-spot-3x10");
    // Tap the profile strip (the lower half of the card): the row opens.
    click(sweetSpot.querySelector("sb-workout-profile"));
    await flush();
    expect(screen.activeWorkoutId).toBe("starter-sweet-spot-3x10");
    expect(sweetSpot.getAttribute("data-open")).toBe("true");
    expect(sweetSpot.querySelectorAll("sb-workout-profile")).toHaveLength(1);
    expect(sweetSpot.querySelector("sb-workout-profile")?.getAttribute("data-mode")).toBe("full");
    // Every other row keeps its thumbnail.
    for (const row of rows(screen)) {
      if (row === sweetSpot) continue;
      expect(row.querySelectorAll("sb-workout-profile")).toHaveLength(1);
      expect(row.querySelector("sb-workout-profile")?.getAttribute("data-mode")).toBe("thumbnail");
    }

    // The tile closes it again — and the thumbnail comes back.
    click(sweetSpot.querySelector("sb-list-tile"));
    await flush();
    expect(screen.activeWorkoutId).toBeNull();
    expect(sweetSpot.querySelectorAll("sb-workout-profile")).toHaveLength(1);
    expect(sweetSpot.querySelector("sb-workout-profile")?.getAttribute("data-mode")).toBe(
      "thumbnail"
    );

    // The tile opens it again; a tap on the card body closes it.
    click(sweetSpot.querySelector("sb-list-tile"));
    await flush();
    expect(screen.activeWorkoutId).toBe("starter-sweet-spot-3x10");
    click(sweetSpot);
    await flush();
    expect(screen.activeWorkoutId).toBeNull();
    expect(sweetSpot.querySelectorAll("sb-workout-profile")).toHaveLength(1);
    expect(sweetSpot.querySelector("sb-workout-profile")?.getAttribute("data-mode")).toBe(
      "thumbnail"
    );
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

  it("decrements through set_repeats and re-renders the returned plan from the minus control", async () => {
    const sentinelDuration = 2220;
    const calls = installTransport({
      choose: () => Promise.resolve(preRideFor(3)),
      repeats: (count) => Promise.resolve(preRideFor(count, sentinelDuration))
    });
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();
    expect(derivedDuration(screen)).toBe(formatDuration(3000 * 1000));
    expect(control(screen, "minus").disabled).toBe(false);

    // ISSUE-237 (L5): the minus control sends the decremented count and the
    // screen renders the returned PreRideDto — duration, work and profile.
    click(control(screen, "minus"));
    await flush();

    expect(calls.filter((call) => call.command === "set_repeats")).toEqual([
      { command: "set_repeats", args: { count: 2 } }
    ]);
    expect(derivedDuration(screen)).toBe(formatDuration(sentinelDuration * 1000));
    expect(estimateValue(screen, "duration")).toBe(formatDuration(sentinelDuration * 1000));
    expect(estimateValue(screen, "work")).toBe(formatKj(400 + 2 * 40));
    expect(
      screen.querySelectorAll(".sb-screen-choose-workout__detail .sb-workout-profile__block")
    ).toHaveLength(5);
    expect(
      screen.querySelector(".sb-screen-choose-workout__detail .sb-workout-profile__repeat-count")
        ?.textContent
    ).toBe(`×2`);
    expect(control(screen, "minus").disabled).toBe(false);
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
    const noRepeat: PreRideDto = {
      ...base,
      repeat: null,
      plan: { ...base.plan, repeatCount: null },
      profile: { blocks: base.profile.blocks, repeat: null, ftpW: base.profile.ftpW }
    };
    installTransport({ choose: () => Promise.resolve(noRepeat) });
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-the-long-ride").querySelector("sb-list-tile"));
    await flush();

    const controls = screen.querySelector<HTMLElement>(".sb-screen-choose-workout__controls");
    expect(controls?.hidden).toBe(true);
    expect(derivedDuration(screen)).toBe(formatDuration(3000 * 1000));
  });

  it("hides the repeat stepper's bounds line (v0.1.6: no `1 – 99` under the repeats)", async () => {
    installTransport({ choose: () => Promise.resolve(preRideFor(3)) });
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();

    const stepper = detail(screen)?.querySelector("sb-stepper");
    const bounds = stepper?.querySelector<HTMLElement>(".sb-stepper__bounds");
    expect(bounds?.hidden).toBe(true);
    expect(bounds?.textContent ?? "").toBe("");
    expect(stepper?.getAttribute("bounds") ?? "").toBe("");
    expect(detail(screen)?.textContent ?? "").not.toContain("1 – 99");
    // The value and its unit are unchanged.
    expect(stepper?.querySelector(".sb-stepper__value")?.textContent).toBe("3");
    expect(stepper?.querySelector(".sb-stepper__unit")?.textContent).toBe("×");
  });

  it("draws the profile on the PreRideDto instead of projecting the plan", async () => {
    const base = preRideFor(3);
    const fourBlocks = base.profile.blocks.slice(0, 4).map((block, index) => ({
      ...block,
      index
    }));
    const fromCore: PreRideDto = {
      ...base,
      profile: {
        blocks: fourBlocks,
        repeat: { firstIndex: 1, blockCount: 2, times: 7 },
        ftpW: base.profile.ftpW
      }
    };
    installTransport({ choose: () => Promise.resolve(fromCore) });
    const screen = await renderDto(libraryFixture());
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();

    const open = detail(screen);
    expect(open?.querySelectorAll(".sb-workout-profile__block")).toHaveLength(4);
    expect(
      open?.querySelector(".sb-workout-profile__repeat-count")?.textContent
    ).toBe("×7");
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

    click(detail(screen)?.querySelector("sb-button-primary"));
    await flush();

    expect(routed).toHaveLength(1);
    expect(routed[0]).toEqual({
      name: CHOOSE_WORKOUT_ACTIONS.choose,
      route: "preRide",
      workoutId: "starter-sweet-spot-3x10",
      target: screen
    });
    // The detail's own primary does not bubble into the row's open/close tap.
    expect(screen.activeWorkoutId).toBe("starter-sweet-spot-3x10");
  });

  it("draws the compact Choose only inside the open detail — no footer bar, no orphan primary (ISSUE-439)", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());

    // No selection: no footer bar and no primary anywhere in the body.
    expect(screen.querySelector(".sb-screen-choose-workout__footer")).toBeNull();
    expect(screen.querySelector(".sb-screen-choose-workout__body sb-button-primary")).toBeNull();

    // Opening a row brings the detail's Choose, enabled with the plan on screen.
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();
    const open = detail(screen);
    const choose = open?.querySelector<HTMLElement>("sb-button-primary");
    if (choose === null || choose === undefined) throw new Error("detail Choose missing");
    expect(choose.textContent).toBe(t("screens.chooseWorkout.choose"));
    expect(choose.hasAttribute("disabled")).toBe(false);
    expect(choose.getAttribute("aria-disabled")).toBeNull();
    expect(choose.getAttribute("tabindex")).toBe("0");
    expect(choose.parentElement?.lastElementChild).toBe(choose);

    // Closing the row takes the Choose with the detail.
    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector("sb-list-tile"));
    await flush();
    expect(detail(screen)).toBeNull();
    expect(screen.querySelector(".sb-screen-choose-workout__body sb-button-primary")).toBeNull();
  });

  it("mounts the phone tab bar as the last flow child of the compact composition, Workouts active (ISSUE-458)", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());

    const bar = screen.querySelector<HTMLElement>(":scope > sb-tab-bar");
    expect(bar).not.toBeNull();
    expect(bar?.getAttribute("active")).toBe("workouts");
    expect(bar?.classList.contains("sb-compact-footer-bar")).toBe(true);
    expect(screen.querySelectorAll("sb-tab-bar .sb-tab-bar__slot")).toHaveLength(4);
    expect(
      bar?.querySelector(".sb-tab-bar__slot[data-item='workouts']")?.getAttribute("aria-current")
    ).toBe("page");
    expect(
      bar?.querySelector(".sb-tab-bar__slot[data-item='home']")?.getAttribute("aria-current")
    ).toBeNull();
    // The compact DOM order matches Home/History: header → body → error view
    // → tab bar, then the fixed overlay layers (the hidden dialogs) — no
    // action footer bar, no second Choose.
    expect([...screen.children].map((child) => child.tagName.toLowerCase()).slice(0, 4)).toEqual([
      "sb-screen-header-phone",
      "div",
      "sb-empty-state",
      "sb-tab-bar"
    ]);
    expect(screen.querySelector(".sb-screen-choose-workout__footer")).toBeNull();
    // A slot tap reaches the host as the same bubbling nav action as Home's bar.
    const actions: unknown[] = [];
    screen.addEventListener("sb-action", (event) => actions.push((event as CustomEvent).detail));
    click(bar?.querySelector<HTMLElement>(".sb-tab-bar__slot[data-item='history']") ?? null);
    await flush();
    expect(actions).toContainEqual({ name: "nav", item: "history" });
  });

  it("shows no compact Choose while the library read failed and none again after Retry until a row opens (ISSUE-439)", async () => {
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

    expect(screen.querySelector(".sb-screen-choose-workout__footer")).toBeNull();
    expect(screen.querySelector(".sb-screen-choose-workout__detail")).toBeNull();
    expect(screen.querySelector(".sb-screen-choose-workout__body sb-button-primary")).toBeNull();

    click(
      screen.querySelector(
        ".sb-screen-choose-workout__error .sb-empty-state__action"
      )
    );
    await flush();
    expect(rows(screen)).toHaveLength(5);
    // Still no primary until a row is opened.
    expect(screen.querySelector(".sb-screen-choose-workout__body sb-button-primary")).toBeNull();
  });

  it("the library-error dialog shows the count only and leaves the library visible (WKT-13)", async () => {
    installTransport();
    const dto = libraryFixture();
    dto.failedCount = 4;
    dto.loadedCount = 4;
    const screen = await renderDto(dto);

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

  it("derives the library-error dialog from the workout_library DTO counts (WKT-13)", async () => {
    const dto = libraryFixture();
    dto.loadedCount = 5;
    dto.failedCount = 2;
    installTransport({ library: () => Promise.resolve(dto) });
    const { screen } = mountScreen();
    await flush();

    expect(screen.libraryError).toEqual({ failedCount: 2, loadedCount: 5 });
    const scrim = screen.querySelector<HTMLElement>(".sb-screen-choose-workout__scrim");
    expect(scrim?.hidden).toBe(false);
    const dialog = scrim?.querySelector("sb-dialog-form");
    expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Could not load 2 files"
    );
    expect(dialog?.querySelector(".sb-dialog-form__body")?.textContent).toBe("2 of 7 templates");
    expect(dialog?.querySelector("sb-button-primary")?.textContent).toBe("OK");
    expect(dialog?.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);
    expect(dialog?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);

    // The library grid stays visible behind the scrim; no file is described.
    const body = screen.querySelector<HTMLElement>(".sb-screen-choose-workout__body");
    expect(body?.hidden).toBe(false);
    expect(rows(screen)).toHaveLength(5);

    click(dialog?.querySelector("sb-button-primary"));
    await flush();
    expect(screen.libraryError).toBeNull();
    expect(scrim?.hidden).toBe(true);
  });

  it("renders no library-error dialog when the workout_library DTO has failedCount === 0", async () => {
    const dto = libraryFixture();
    dto.loadedCount = 5;
    dto.failedCount = 0;
    installTransport({ library: () => Promise.resolve(dto) });
    const { screen } = mountScreen();
    await flush();

    expect(screen.libraryError).toBeNull();
    const scrim = screen.querySelector<HTMLElement>(".sb-screen-choose-workout__scrim");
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

describe("choose screen wide L01 composition (UI-18)", () => {
  async function renderWide(dto: WorkoutLibraryDto): Promise<{
    screen: ScreenChooseWorkout;
    headers: Array<{ title: string; subtitle: string }>;
    footer: Array<{ label: string; action: string; disabled: boolean | undefined }>;
  }> {
    const screen = document.createElement("sb-screen-choose-workout") as ScreenChooseWorkout;
    const headers: Array<{ title: string; subtitle: string }> = [];
    const footer: Array<{ label: string; action: string; disabled: boolean | undefined }> = [];
    screen.setHeader = (title, subtitle) => headers.push({ title, subtitle });
    screen.setFooterAction = (label, action, disabled) => footer.push({ label, action, disabled });
    screen.wide = true;
    document.body.append(screen);
    screen.dto = dto;
    await flush();
    return { screen, headers, footer };
  }

  it("renders the library as the wide L01 list with one 56 px button row per DTO entry", async () => {
    installTransport();
    const { screen, headers } = await renderWide(libraryFixture());

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector(".sb-screen-choose-workout__header")).toBeNull();
    // Wide L01 keeps its LaptopShell footer primary — no phone tab bar.
    expect(screen.querySelector("sb-tab-bar")).toBeNull();

    const wideRows = [...screen.querySelectorAll<HTMLButtonElement>(".sb-screen-choose-workout__wide-row")];
    expect(wideRows).toHaveLength(5);
    for (const row of wideRows) expect(row.tagName).toBe("BUTTON");
    expect(
      wideRows.map((row) => row.querySelector(".sb-screen-choose-workout__wide-row-title")?.textContent)
    ).toEqual([
      "My Over-Under",
      "VO₂max 30/15",
      "Sweet Spot 3 × 10",
      "Sweet Spot 3 × 20",
      "The Long Ride"
    ]);
    const sweetSpot = rowOf(screen, "starter-sweet-spot-3x10");
    expect(
      sweetSpot.querySelector(".sb-screen-choose-workout__wide-row-description")?.textContent
    ).toBe("Three ten-minute blocks at 90 % FTP.");
    expect(
      sweetSpot.querySelector(".sb-screen-choose-workout__wide-row-meta")?.textContent
    ).toBe(rowMeta(libraryFixture().slots[1]?.workouts[0] as never));
    expect(sweetSpot.querySelector("sb-workout-profile")?.getAttribute("data-mode")).toBe("thumbnail");
    // The 120-minute slot reads `2 hours` as the L01 frame draws it.
    const fourth = [...screen.querySelectorAll(".sb-screen-choose-workout__group")][4];
    expect(fourth?.querySelector("h2")?.textContent).toBe("2 hours");

    expect(headers.at(-1)).toEqual({
      title: "Workouts",
      subtitle: "5 sessions · 30 to 120 min"
    });
  });

  it("opens the detail panel beside the list with the same stepper and Choose actions as UI-09", async () => {
    const calls = installTransport();
    const { screen, footer } = await renderWide(libraryFixture());

    // ISSUE-270: the wide footer primary exists from the start, disabled while
    // no workout is selected, with the library on screen.
    expect(footer.at(-1)).toEqual({
      label: t("screens.chooseWorkout.choose"),
      action: CHOOSE_WORKOUT_ACTIONS.choose,
      disabled: true
    });

    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector(".sb-screen-choose-workout__wide-row"));
    await flush();

    expect(calls.filter((call) => call.command === "choose_workout")).toEqual([
      { command: "choose_workout", args: { workoutId: "starter-sweet-spot-3x10" } }
    ]);
    const layout = screen.querySelector(".sb-screen-choose-workout__wide-layout");
    expect(layout?.getAttribute("data-detail")).toBe("true");
    const open = detail(screen);
    expect(open).not.toBeNull();
    // Beside the list, never inside a row.
    expect(open?.parentElement?.classList.contains("sb-screen-choose-workout__wide-detail")).toBe(
      true
    );
    expect(open?.closest(".sb-screen-choose-workout__row")).toBeNull();
    // Only the tapped row carries the open mark; the pre-selected one does
    // not get one by preference.
    expect(rowOf(screen, "starter-sweet-spot-3x10").getAttribute("data-open")).toBe("true");
    expect(rowOf(screen, "starter-sweet-spot-3x20").getAttribute("data-open")).toBe("false");
    expect(open?.querySelector("sb-workout-profile")?.getAttribute("data-mode")).toBe("full");
    // The detail has no primary of its own; the wide footer primary is enabled now.
    expect(open?.querySelector("sb-button-primary")).toBeNull();
    expect(screen.querySelector(".sb-screen-choose-workout__wide-layout sb-button-primary")).toBeNull();
    expect(footer.at(-1)?.disabled).toBe(false);
    expect(derivedDuration(screen)).toBe(formatDuration(3000 * 1000));
    expect(estimateValue(screen, "work")).toBe(formatKj(520));

    click(control(screen, "plus"));
    await flush();
    expect(calls.filter((call) => call.command === "set_repeats")).toEqual([
      { command: "set_repeats", args: { count: 4 } }
    ]);
    expect(derivedDuration(screen)).toBe(formatDuration((600 + 4 * 600 + 3 * 120 + 360) * 1000));

    const routed: Array<Record<string, unknown>> = [];
    const root = document.createElement("div");
    document.body.append(root);
    root.addEventListener("sb-action", (event) => {
      const detailValue = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detailValue !== null && typeof detailValue === "object" && "route" in detailValue) {
        routed.push({ ...detailValue, target: event.target });
      }
    });
    root.append(screen);
    // The shell forwards its footer primary as an sb-action on the screen
    // element (target = the screen, no `route`): the guard must answer it.
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: CHOOSE_WORKOUT_ACTIONS.choose },
        bubbles: true
      })
    );
    await flush();
    expect(routed).toHaveLength(1);
    expect(routed[0]).toEqual({
      name: CHOOSE_WORKOUT_ACTIONS.choose,
      route: "preRide",
      workoutId: "starter-sweet-spot-3x10",
      target: screen
    });
  });

  it("drives the wide footer Choose from the selection: disabled before, enabled after the plan, disabled again on close (ISSUE-270)", async () => {
    installTransport();
    const { screen, footer } = await renderWide(libraryFixture());

    const row = rowOf(screen, "starter-sweet-spot-3x10").querySelector(
      ".sb-screen-choose-workout__wide-row"
    );
    expect(footer.at(-1)?.disabled).toBe(true);

    click(row);
    await flush();
    expect(footer.at(-1)?.disabled).toBe(false);

    click(row);
    await flush();
    expect(footer.at(-1)?.disabled).toBe(true);
    expect(screen.activeWorkoutId).toBeNull();
  });

  it("keeps the wide footer Choose disabled when the detail read failed and hides the bar without a library (ISSUE-270)", async () => {
    installTransport({
      choose: () => Promise.reject({ message: "choose failed", retryable: true })
    });
    const { screen, footer } = await renderWide(libraryFixture());
    expect(footer.at(-1)?.disabled).toBe(true);

    click(rowOf(screen, "starter-sweet-spot-3x10").querySelector(".sb-screen-choose-workout__wide-row"));
    await flush();
    // The detail error state is on screen; still no selection to choose.
    expect(screen.querySelector<HTMLElement>(".sb-screen-choose-workout__detail-error")?.hidden).toBe(
      false
    );
    expect(footer.at(-1)?.disabled).toBe(true);

    // A failed library read hides the bar entirely (empty label).
    const failed = await renderWide(libraryFixture());
    failed.screen.error = { message: "library unavailable", retryable: true };
    await flush();
    expect(failed.footer.at(-1)).toEqual({ label: "", action: "", disabled: false });
  });

  it("closes the detail panel when the row is pressed again", async () => {
    installTransport();
    const { screen } = await renderWide(libraryFixture());

    const rowButton = rowOf(screen, "starter-sweet-spot-3x10").querySelector(
      ".sb-screen-choose-workout__wide-row"
    );
    click(rowButton);
    await flush();
    expect(detail(screen)).not.toBeNull();
    expect(rowOf(screen, "starter-sweet-spot-3x10").getAttribute("data-open")).toBe("true");

    click(rowButton);
    await flush();
    expect(detail(screen)).toBeNull();
    // A closed row keeps no mark — `data-open` is cleared, not left behind
    // (operator decision 2026-12-20: highlight only while it is open).
    for (const openRow of rows(screen)) {
      expect(openRow.getAttribute("data-open")).toBe("false");
    }
    expect(screen.querySelector(".sb-screen-choose-workout__wide-layout")?.getAttribute("data-detail")).toBe(
      "false"
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-choose-workout__wide-detail")?.hidden).toBe(
      true
    );
  });

  it("builds the L01 header subtitle from the library DTO", () => {
    expect(librarySubtitle(libraryFixture())).toBe("5 sessions · 30 to 120 min");
    const single = libraryFixture();
    single.yourWorkouts = [];
    single.slots = [];
    expect(librarySubtitle(single)).toBe("0 sessions");
    const own = libraryFixture();
    own.yourWorkouts = own.yourWorkouts.slice(0, 1);
    own.slots = [];
    expect(librarySubtitle(own)).toBe("1 session");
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

  it("reads the plan and profile the set-repeats fixture describes", () => {
    const repeated = preRideFor(4);
    expect(repeated.plan.blocks).toHaveLength(9);
    expect(repeated.profile.blocks).toHaveLength(9);
    expect(repeated.profile.repeat).toEqual({ firstIndex: 1, blockCount: 7, times: 4 });
  });
});

describe("choose-workout screen — edge paths", () => {
  it("names an unknown slot by its minutes and prints one minute for a single slot", () => {
    expect(slotHeading(17)).toBe("17");
    const firstSlotMinute = SLOT_MINUTES[0];
    if (firstSlotMinute === undefined) throw new Error("no slot minutes");
    expect(slotHeading(firstSlotMinute)).not.toBe(String(firstSlotMinute));
    const single = libraryFixture();
    const firstSlot = single.slots[0];
    if (firstSlot === undefined) throw new Error("library fixture has no slot");
    single.slots = [firstSlot];
    expect(librarySubtitle(single)).toContain("30");
    expect(librarySubtitle(single)).not.toContain(t("screens.workouts.rangeTo"));
  });

  it("reads the dto and preRide getters and clears them with a null DTO", async () => {
    installTransport();
    const screen = document.createElement("sb-screen-choose-workout") as ScreenChooseWorkout;
    document.body.append(screen);
    expect(screen.dto).toBeNull();
    expect(screen.preRide).toBeNull();
    const library = libraryFixture();
    library.failedCount = 1;
    screen.dto = library;
    await flush();
    expect(screen.dto).toBe(library);
    expect(screen.libraryError?.failedCount).toBe(1);
    screen.dto = null;
    await flush();
    expect(screen.dto).toBeNull();
    expect(screen.libraryError).toBeNull();
  });

  it("renders a slot the DTO does not carry as empty and a row without a description", async () => {
    const library = libraryFixture();
    library.slots = [];
    for (const row of library.yourWorkouts) {
      delete (row as unknown as { description?: string }).description;
    }
    installTransport({ library: () => Promise.resolve(library) });
    const { screen } = mountScreen();
    screen.wide = true;
    screen.dto = library;
    await flush();
    expect(screen.querySelectorAll(".sb-screen-choose-workout__wide-row").length).toBeGreaterThan(0);
    const descriptions = [
      ...screen.querySelectorAll<HTMLElement>(".sb-screen-choose-workout__wide-row-description")
    ];
    expect(descriptions.length).toBeGreaterThan(0);
    for (const description of descriptions) expect(description.hidden).toBe(true);
  });

  it("opens no detail for an unknown workout id and ignores an action before the first render", async () => {
    installTransport();
    const screen = document.createElement("sb-screen-choose-workout") as ScreenChooseWorkout;
    // Before the first render there are no parts: the action is inert.
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: CHOOSE_WORKOUT_ACTIONS.open },
        bubbles: true
      })
    );
    document.body.append(screen);
    screen.dto = libraryFixture();
    await flush();
    const before = screen.activeWorkoutId;
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: CHOOSE_WORKOUT_ACTIONS.open },
        bubbles: true
      })
    );
    await flush();
    expect(screen.activeWorkoutId).toBe(before);
    expect(screen.preRide).toBeNull();
  });

  it("drops a late open answer, a late open failure and a late repeat answer", async () => {
    let resolveOpen!: (value: PreRideDto) => void;
    const open = new Promise<PreRideDto>((resolve) => {
      resolveOpen = resolve;
    });
    installTransport({ choose: () => open });
    const first = mountScreen();
    first.screen.dto = libraryFixture();
    await flush();
    click(rows(first.screen)[0]?.querySelector("sb-list-tile"));
    await flush();
    first.screen.remove();
    resolveOpen(preRideFor(3));
    await flush();
    expect(first.screen.preRide).toBeNull();

    let rejectOpen!: (reason: unknown) => void;
    const failing = new Promise<PreRideDto>((_resolve, reject) => {
      rejectOpen = reject;
    });
    installTransport({ choose: () => failing });
    const second = mountScreen();
    second.screen.dto = libraryFixture();
    await flush();
    click(rows(second.screen)[0]?.querySelector("sb-list-tile"));
    await flush();
    second.screen.remove();
    rejectOpen({ message: "late choose failure", retryable: false });
    await flush();
    expect(second.screen.preRide).toBeNull();

    const answer = deferredAnswer();
    installTransport({ choose: () => Promise.resolve(preRideFor(3)), repeats: () => answer.promise });
    const third = mountScreen();
    third.screen.dto = libraryFixture();
    await flush();
    click(rows(third.screen)[0]?.querySelector("sb-list-tile"));
    await flush();
    const thirdPlus = third.screen.querySelector<HTMLButtonElement>(
      ".sb-screen-choose-workout__detail sb-stepper .sb-stepper__button-plus"
    );
    click(thirdPlus);
    await flush();
    third.screen.remove();
    answer.resolve(preRideFor(4));
    await flush();
    expect(third.screen.preRide?.repeat?.count ?? 3).not.toBe(4);
  });

  it("shows the detail error when the repeat step is refused", async () => {
    installTransport({
      choose: () => Promise.resolve(preRideFor(3)),
      repeats: () => Promise.reject({ message: "repeat refused", retryable: true })
    });
    const { screen } = mountScreen();
    screen.dto = libraryFixture();
    await flush();
    click(rows(screen)[0]?.querySelector("sb-list-tile"));
    await flush();
    click(
      screen.querySelector<HTMLButtonElement>(
        ".sb-screen-choose-workout__detail sb-stepper .sb-stepper__button-plus"
      )
    );
    await flush();
    expect(screen.querySelector(".sb-screen-choose-workout__detail")?.textContent).toContain(
      "repeat refused"
    );
    // A retry with no open row is inert.
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: CHOOSE_WORKOUT_ACTIONS.retryDetail },
        bubbles: true
      })
    );
    await flush();
  });

  it("ignores a non-object action detail, a row tap without an id and an unknown action", async () => {
    installTransport();
    const { screen } = mountScreen();
    screen.dto = libraryFixture();
    await flush();
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: 5, bubbles: true }));
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: null, bubbles: true }));
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "noSuchAction" }, bubbles: true })
    );
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: CHOOSE_WORKOUT_ACTIONS.open },
        bubbles: true
      })
    );
    await flush();
    expect(screen.activeWorkoutId).toBeNull();
  });

  it("keeps a retry before any row, an unknown row id and a stale repeat refusal inert", async () => {
    const calls = installTransport();
    const { screen } = mountScreen();
    screen.dto = libraryFixture();
    await flush();
    // A retry with no row ever opened is inert (`#activeId` is null).
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: CHOOSE_WORKOUT_ACTIONS.retryDetail },
        bubbles: true
      })
    );
    await flush();
    expect(screen.activeWorkoutId).toBeNull();

    // An open action on a row whose id the library does not hold resolves to
    // no template and never issues `choose_workout`.
    const ghost = document.createElement("div");
    ghost.dataset.workoutId = "ghost-workout";
    screen.append(ghost);
    ghost.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: CHOOSE_WORKOUT_ACTIONS.open },
        bubbles: true
      })
    );
    await flush();
    expect(screen.activeWorkoutId).toBeNull();
    expect(calls.some((call) => call.command === "choose_workout")).toBe(false);

    // A repeat refusal that lands after the row was closed is dropped.
    const answer = deferredAnswer();
    installTransport({
      choose: () => Promise.resolve(preRideFor(3)),
      repeats: () => answer.promise
    });
    const second = mountScreen();
    second.screen.dto = libraryFixture();
    await flush();
    click(rows(second.screen)[0]?.querySelector("sb-list-tile"));
    await flush();
    click(
      second.screen.querySelector<HTMLButtonElement>(
        ".sb-screen-choose-workout__detail sb-stepper .sb-stepper__button-plus"
      )
    );
    await flush();
    click(rows(second.screen)[0]?.querySelector("sb-list-tile"));
    await flush();
    answer.reject({ message: "stale repeat refusal", retryable: false });
    await flush();
    expect(second.screen.preRide).toBeNull();
    expect(
      second.screen.querySelector(".sb-screen-choose-workout__detail-error")?.textContent ?? ""
    ).not.toContain("stale repeat refusal");
  });

  it("keeps the module update() inert without a mount and drops it for non-DTO values", async () => {
    ChooseWorkout.update({ ignored: true });
    installTransport();
    const { screen } = mountScreen();
    screen.dto = libraryFixture();
    await flush();
    const before = screen.dto;
    ChooseWorkout.update("not a dto");
    ChooseWorkout.update(null);
    await flush();
    expect(screen.dto).toBe(before);
    ChooseWorkout.unmount();
    ChooseWorkout.unmount();
  });

  it("drops a late library answer and a late library failure after unmount", async () => {
    let resolveLibrary!: (value: WorkoutLibraryDto) => void;
    const pending = new Promise<WorkoutLibraryDto>((resolve) => {
      resolveLibrary = resolve;
    });
    installTransport({ library: () => pending });
    const first = mountScreen();
    ChooseWorkout.unmount();
    resolveLibrary(libraryFixture());
    await flush();
    expect(first.screen.isConnected).toBe(false);

    let rejectLibrary!: (reason: unknown) => void;
    const failing = new Promise<WorkoutLibraryDto>((_resolve, reject) => {
      rejectLibrary = reject;
    });
    installTransport({ library: () => failing });
    const second = mountScreen();
    ChooseWorkout.unmount();
    rejectLibrary({ message: "late library failure", retryable: false });
    await flush();
    expect(second.screen.isConnected).toBe(false);
  });

  it("chooses with no open pre-ride answer by falling back to the active id", async () => {
    installTransport();
    const { screen } = mountScreen();
    screen.dto = libraryFixture();
    await flush();
    const emitted: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (event.target === screen) emitted.push(detail);
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: CHOOSE_WORKOUT_ACTIONS.choose },
        bubbles: true
      })
    );
    await flush();
    const choose = emitted.find((detail) => detail.route === "preRide");
    expect(choose).toBeDefined();
    expect(choose?.workoutId).toBeNull();
  });
});

/** A deferred promise with a narrow resolve/reject signature. */
function deferredAnswer(): {
  promise: Promise<PreRideDto>;
  resolve: (value: PreRideDto) => void;
  reject: (reason: unknown) => void;
} {
  let resolve!: (value: PreRideDto) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<PreRideDto>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

/** A deferred `import_workouts_now` answer. */
function deferredImportRun(): {
  promise: Promise<WorkoutImportRunDto>;
  resolve: (value: WorkoutImportRunDto) => void;
  reject: (reason: unknown) => void;
} {
  let resolve!: (value: WorkoutImportRunDto) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<WorkoutImportRunDto>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("imported templates in the library (UI-50, SYNC-17)", () => {
  it("marks an imported row with its source and a source-removed row with the state", async () => {
    installTransport();
    const dto = withImportedRow(
      importEnabledLibrary(),
      "import-intervals-1",
      "Big Gear Grinds",
      false
    );
    withImportedRow(dto, "import-intervals-2", "Sweet Spot", true);
    const screen = await renderDto(dto);

    const live = rowOf(screen, "import-intervals-1");
    const liveSource = live.querySelector<HTMLElement>(".sb-screen-choose-workout__provenance");
    expect(liveSource?.getAttribute("data-import-source")).toBe("intervals");
    expect(liveSource?.getAttribute("data-source-removed")).toBe("false");
    expect(
      liveSource?.querySelector(".sb-screen-choose-workout__source")?.textContent
    ).toBe("Intervals.icu");
    expect(liveSource?.querySelector(".sb-screen-choose-workout__source-removed")).toBeNull();

    const gone = rowOf(screen, "import-intervals-2");
    const goneSource = gone.querySelector<HTMLElement>(".sb-screen-choose-workout__provenance");
    expect(goneSource?.getAttribute("data-source-removed")).toBe("true");
    expect(
      goneSource?.querySelector(".sb-screen-choose-workout__source-removed")?.textContent
    ).toBe("Source removed");

    // A starter or the athlete's own template carries no provenance line.
    expect(
      rowOf(screen, "starter-sweet-spot-3x10").querySelector(
        ".sb-screen-choose-workout__provenance"
      )
    ).toBeNull();
    expect(
      rowOf(screen, "own-over-under").querySelector(".sb-screen-choose-workout__provenance")
    ).toBeNull();
  });

  it("marks the wide L01 rows with the same provenance line", async () => {
    installTransport();
    const dto = withImportedRow(
      importEnabledLibrary(),
      "import-intervals-2",
      "Sweet Spot",
      true
    );
    const screen = await renderDto(dto);
    screen.wide = true;
    await flush();

    const row = rowOf(screen, "import-intervals-2");
    const wide = row.querySelector(".sb-screen-choose-workout__wide-row");
    expect(wide).not.toBeNull();
    expect(
      wide?.querySelector(".sb-screen-choose-workout__source")?.textContent
    ).toBe("Intervals.icu");
    expect(
      wide?.querySelector(".sb-screen-choose-workout__source-removed")?.textContent
    ).toBe("Source removed");
    expect(
      rowOf(screen, "own-over-under").querySelector(".sb-screen-choose-workout__provenance")
    ).toBeNull();
  });

  it("renders no import control while `template/library download` is off (the shipped defaults)", async () => {
    installTransport();
    const screen = await renderDto(libraryFixture());

    expect(screen.querySelector(".sb-screen-choose-workout__import")).toBeNull();
    expect(
      screen.querySelector(".sb-screen-choose-workout__library sb-button-secondary")
    ).toBeNull();
    // The shipped starter library is the whole list.
    expect(rows(screen)).toHaveLength(5);
  });

  it("draws the import control with the switch on, runs import_workouts_now and re-reads the library", async () => {
    const imported = withImportedRow(
      importEnabledLibrary(),
      "import-intervals-1",
      "Big Gear Grinds",
      false
    );
    let reads = 0;
    const calls = installTransport({
      library: () => {
        reads += 1;
        return Promise.resolve(reads === 1 ? importEnabledLibrary() : imported);
      }
    });
    const { screen } = mountScreen();
    await flush();

    const button = screen.querySelector<HTMLElement>(
      ".sb-screen-choose-workout__import sb-button-secondary"
    );
    expect(button?.getAttribute("label")).toBe(t("screens.chooseWorkout.importLabel"));
    click(button);
    await flush();

    expect(calls.filter((call) => call.command === "import_workouts_now")).toHaveLength(1);
    expect(calls.filter((call) => call.command === "workout_library")).toHaveLength(2);
    // The fresh library DTO lists the imported row with its source.
    expect(
      rowOf(screen, "import-intervals-1").querySelector(
        ".sb-screen-choose-workout__provenance"
      )
    ).not.toBeNull();
    // A clean run opens no refusal dialog.
    expect(screen.importRefusal).toBeNull();
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-choose-workout__import-scrim")?.hidden
    ).toBe(true);
  });

  it("shows the count-only refusal dialog after a run that refused workouts — no per-workout reason", async () => {
    const refusalRun: WorkoutImportRunDto = {
      ...cleanImportRun(),
      total: 9,
      added: 5,
      refused: 2
    };
    installTransport({
      library: () => Promise.resolve(importEnabledLibrary()),
      importRun: () => Promise.resolve(refusalRun)
    });
    const { screen } = mountScreen();
    await flush();

    click(screen.querySelector(".sb-screen-choose-workout__import sb-button-secondary"));
    await flush();

    expect(screen.importRefusal).toEqual({ refusedCount: 2, totalCount: 9 });
    const scrim = screen.querySelector<HTMLElement>(".sb-screen-choose-workout__import-scrim");
    expect(scrim?.hidden).toBe(false);
    const dialog = scrim?.querySelector("sb-dialog-form");
    expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Could not load 2 workouts"
    );
    expect(dialog?.querySelector(".sb-dialog-form__body")?.textContent).toBe("2 of 9 workouts");
    expect(dialog?.querySelector("sb-button-primary")?.textContent).toBe("OK");
    expect(dialog?.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);
    expect(dialog?.querySelectorAll("li")).toHaveLength(0);
    expect(dialog?.textContent ?? "").not.toContain("distance");
    // The library stays visible under the dialog.
    expect(rows(screen)).toHaveLength(5);

    click(dialog?.querySelector("sb-button-primary"));
    await flush();
    expect(screen.importRefusal).toBeNull();
    expect(scrim?.hidden).toBe(true);
  });

  it("words one refused workout in the singular and derives the refusal from the run", () => {
    expect(importRefusalOf(cleanImportRun())).toBeNull();
    expect(importRefusalOf({ ...cleanImportRun(), refused: 1, total: 4 })).toEqual({
      refusedCount: 1,
      totalCount: 4
    });
    expect(importSourceLabel("intervals")).toBe("Intervals.icu");
    expect(importSourceLabel("garmin")).toBe("garmin");
  });

  it("words one refused workout in the singular in the dialog", async () => {
    installTransport({
      library: () => Promise.resolve(importEnabledLibrary()),
      importRun: () => Promise.resolve({ ...cleanImportRun(), total: 4, refused: 1 })
    });
    const screen = await renderDto(importEnabledLibrary());
    click(screen.querySelector(".sb-screen-choose-workout__import sb-button-secondary"));
    await flush();

    const dialog = screen.querySelector(
      ".sb-screen-choose-workout__import-scrim sb-dialog-form"
    );
    expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Could not load 1 workout"
    );
    expect(dialog?.querySelector(".sb-dialog-form__body")?.textContent).toBe("1 of 4 workouts");
  });

  it("drops a late import answer after the screen was unmounted", async () => {
    const pending = deferredImportRun();
    installTransport({
      library: () => Promise.resolve(importEnabledLibrary()),
      importRun: () => pending.promise
    });
    const screen = await renderDto(importEnabledLibrary());
    click(screen.querySelector(".sb-screen-choose-workout__import sb-button-secondary"));
    await flush();
    screen.remove();
    pending.resolve({ ...cleanImportRun(), refused: 1, total: 3 });
    await flush();
    expect(screen.importRefusal).toBeNull();
  });

  it("drops a late import failure after the screen was unmounted", async () => {
    const pending = deferredImportRun();
    installTransport({
      library: () => Promise.resolve(importEnabledLibrary()),
      importRun: () => pending.promise
    });
    const screen = await renderDto(importEnabledLibrary());
    click(screen.querySelector(".sb-screen-choose-workout__import sb-button-secondary"));
    await flush();
    screen.remove();
    pending.reject({ message: "gone", retryable: true } as ErrorDto);
    await flush();
    expect(screen.error).toBeNull();
  });

  it("ignores a second import press while the first run is in flight", async () => {
    const pending = deferredImportRun();
    const calls = installTransport({
      library: () => Promise.resolve(importEnabledLibrary()),
      importRun: () => pending.promise
    });
    const { screen } = mountScreen();
    await flush();

    const button = screen.querySelector<HTMLElement>(
      ".sb-screen-choose-workout__import sb-button-secondary"
    );
    click(button);
    click(button);
    await flush();
    expect(calls.filter((call) => call.command === "import_workouts_now")).toHaveLength(1);

    pending.resolve(cleanImportRun());
    await flush();
    expect(screen.importRefusal).toBeNull();
  });

  it("surfaces a failed import call as the screen's read error with Retry", async () => {
    const failure: ErrorDto = { message: "import unavailable", retryable: true };
    installTransport({
      library: () => Promise.resolve(importEnabledLibrary()),
      importRun: () => Promise.reject(failure)
    });
    const { screen } = mountScreen();
    await flush();

    click(screen.querySelector(".sb-screen-choose-workout__import sb-button-secondary"));
    await flush();

    expect(screen.error).toEqual(failure);
    expect(screen.importRefusal).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-choose-workout__error")?.hidden).toBe(
      false
    );
  });
});


describe("choose screen unfinished-ride gate (issue 462 finding 11)", () => {
  function installGateTransport(unfinishedRideId: string | null): Call[] {
    const calls: Call[] = [];
    setTransport((command, args) => {
      calls.push({ command, args: args === undefined ? undefined : { ...args } });
      switch (command) {
        case "home_state":
          return Promise.resolve({
            unfinishedRideId,
            canFreeRide: unfinishedRideId === null
          } as unknown as HomeDto);
        case "workout_library":
          return Promise.resolve(libraryFixture());
        case "choose_workout":
          return Promise.resolve(preRideFor(3));
        case "set_repeats":
          return Promise.resolve(preRideFor(Number(args?.count)));
        default:
          return Promise.reject({
            message: `no fixture for command: ${command}`,
            retryable: false
          });
      }
    });
    return calls;
  }

  it("shows the offer instead of the library while an unfinished ride waits and emits no choose", async () => {
    const calls = installGateTransport("ride-2026-12-15-01");
    const { root, screen } = mountScreen();
    const emitted: Array<Record<string, unknown>> = [];
    root.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      // Only the route-carrying re-emits the screen dispatches on its own host.
      if (detail !== null && typeof detail === "object" && "route" in detail) {
        emitted.push({ ...detail });
      }
    });
    await flush();

    expect(screen.unfinishedRideId).toBe("ride-2026-12-15-01");
    const offer = screen.querySelector("sb-unfinished-ride-offer");
    expect(offer).not.toBeNull();
    expect(offer?.getAttribute("ride-id")).toBe("ride-2026-12-15-01");

    // No library, no selectable row, no detail, no import control, no Choose.
    expect(rows(screen)).toEqual([]);
    expect(detail(screen)).toBeNull();
    expect(screen.querySelector(".sb-screen-choose-workout__import")).toBeNull();
    expect(screen.querySelector(".sb-screen-choose-workout__library")).toBeNull();
    expect(screen.querySelector(".sb-screen-choose-workout__detail-choose")).toBeNull();
    // ISSUE-458's phone tab bar stays the screen's footer.
    expect(screen.querySelector("sb-tab-bar")?.getAttribute("active")).toBe("workouts");
    expect(screen.canChoose).toBe(false);

    // A stray choose / repeat / open / import action is ignored: no command,
    // nothing emitted.
    const before = calls.length;
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: CHOOSE_WORKOUT_ACTIONS.choose } })
    );
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: CHOOSE_WORKOUT_ACTIONS.repeatUp } })
    );
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: CHOOSE_WORKOUT_ACTIONS.repeatDown } })
    );
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: CHOOSE_WORKOUT_ACTIONS.open } })
    );
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: CHOOSE_WORKOUT_ACTIONS.import } })
    );
    await flush();
    expect(calls).toHaveLength(before);
    expect(emitted).toEqual([]);

    // The offer's two buttons route to the shell's Resume / Start fresh handler.
    const buttons = [...(offer?.querySelectorAll("sb-button-secondary") ?? [])];
    expect(buttons.map((button) => button.textContent?.trim())).toEqual([
      t("components.unfinishedRideOffer.resume"),
      t("components.unfinishedRideOffer.startFresh")
    ]);
    click(buttons[0]);
    await flush();
    click(buttons[1]);
    await flush();
    expect(emitted).toEqual([
      { name: "resume", route: "workout", rideId: "ride-2026-12-15-01" },
      { name: "startFresh", route: "choose" }
    ]);
  });

  it("renders the library normally without a waiting ride, when the read fails, and after it is resolved", async () => {
    installGateTransport(null);
    const { screen } = mountScreen();
    await flush();
    expect(screen.querySelector("sb-unfinished-ride-offer")).toBeNull();
    expect(rows(screen).length).toBeGreaterThan(0);

    // A failing home read is tolerated: the library still renders.
    installTransport();
    const failing = mountScreen();
    await flush();
    expect(failing.screen.querySelector("sb-unfinished-ride-offer")).toBeNull();
    expect(rows(failing.screen).length).toBeGreaterThan(0);

    // A gate that appears after the library (and clears again) swaps the content.
    const late = await renderDto(libraryFixture());
    expect(rows(late).length).toBeGreaterThan(0);
    late.unfinishedRideId = "ride-2026-12-15-01";
    await flush();
    expect(late.querySelector("sb-unfinished-ride-offer")).not.toBeNull();
    expect(late.querySelector(".sb-screen-choose-workout__library")).toBeNull();
    late.unfinishedRideId = null;
    await flush();
    expect(late.querySelector("sb-unfinished-ride-offer")).toBeNull();
    expect(rows(late).length).toBeGreaterThan(0);
  });

  it("gates the wide L01 composition too: the offer replaces the layout and the footer primary hides", async () => {
    installGateTransport("ride-2026-12-15-01");
    const root = document.createElement("div");
    document.body.append(root);
    const footer: Array<{ label: string; action: string; disabled: boolean | undefined }> = [];
    ChooseWorkout.mount(root, {
      route: "choose",
      navigate: vi.fn(),
      wide: true,
      setFooterAction: (label, actionName, disabled) =>
        footer.push({ label, action: actionName, disabled })
    });
    const screen = root.querySelector("sb-screen-choose-workout") as ScreenChooseWorkout;
    await flush();

    expect(screen.querySelector("sb-unfinished-ride-offer")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-choose-workout__wide-layout")).toBeNull();
    expect(footer[footer.length - 1]?.label).toBe("");
    expect(screen.querySelector("sb-tab-bar")).toBeNull();
  });
});

describe("choose screen mounted refresh (issue 714)", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    delete (document as unknown as { hidden?: unknown }).hidden;
  });

  function liveMounted(initial: WorkoutLibraryDto = libraryFixture()): {
    root: HTMLElement;
    screen: ScreenChooseWorkout;
    calls: string[];
    setLibrary: (next: WorkoutLibraryDto) => void;
    setFail: (next: boolean) => void;
    setImportRun: (next: WorkoutImportRunDto) => void;
  } {
    let current = initial;
    let fail = false;
    let importRun: WorkoutImportRunDto | null = null;
    const calls: string[] = [];
    setTransport((command, args) => {
      calls.push(command);
      if (command === "workout_library") {
        if (fail) return Promise.reject(new Error("workout_library failed"));
        return Promise.resolve(structuredClone(current));
      }
      if (command === "import_workouts_now" && importRun !== null) {
        return Promise.resolve(importRun);
      }
      return createFixtureTransport("default")(command, args);
    });
    const { root, screen } = mountScreen();
    return {
      root,
      screen,
      calls,
      setLibrary: (next) => {
        current = next;
      },
      setFail: (next) => {
        fail = next;
      },
      setImportRun: (next) => {
        importRun = next;
      }
    };
  }

  it("shows a replicated library change on the open screen within one poll without a remount", async () => {
    const live = liveMounted();
    await flush();
    expect(
      rowOf(live.screen, "own-over-under").querySelector(".sb-list-tile__title")?.textContent
    ).toBe("My Over-Under");

    const changed = libraryFixture();
    changed.yourWorkouts[0]!.name = "Replicated Over-Under";
    changed.preselectedId = "own-over-under";
    live.setLibrary(changed);

    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();

    expect(live.root.querySelector("sb-screen-choose-workout")).toBe(live.screen);
    const row = rowOf(live.screen, "own-over-under");
    expect(row.querySelector(".sb-list-tile__title")?.textContent).toBe("Replicated Over-Under");
    expect(row.getAttribute("data-preselected")).toBe("true");
    expect(row.querySelector(".sb-list-tile__status")?.textContent).toBe(
      t("screens.chooseWorkout.preselected")
    );
  });

  it("keeps the open detail and its focused control across a library refresh", async () => {
    const live = liveMounted();
    await flush();
    click(rowOf(live.screen, "own-over-under").querySelector("sb-list-tile"));
    await flush();
    expect(live.screen.activeWorkoutId).toBe("own-over-under");
    const choose = live.screen.querySelector<HTMLElement>(
      ".sb-screen-choose-workout__detail sb-button-primary"
    );
    choose?.focus();
    expect(document.activeElement).toBe(choose);

    const changed = libraryFixture();
    changed.yourWorkouts[0]!.name = "Replicated Over-Under";
    live.setLibrary(changed);
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();

    expect(live.screen.activeWorkoutId).toBe("own-over-under");
    expect(
      rowOf(live.screen, "own-over-under").querySelector(".sb-screen-choose-workout__detail")
    ).not.toBeNull();
    expect(live.screen.preRide).not.toBeNull();
    expect(document.activeElement).toBe(choose);
  });

  it("keeps the import refusal dialog open across a library refresh", async () => {
    const importable = libraryFixture();
    importable.importEnabled = true;
    const live = liveMounted(importable);
    await flush();
    live.setImportRun({ ...cleanImportRun(), total: 9, added: 5, refused: 2 });
    click(live.screen.querySelector(".sb-screen-choose-workout__import sb-button-secondary"));
    await flush();
    expect(live.screen.importRefusal).toEqual({ refusedCount: 2, totalCount: 9 });
    const scrim = live.screen.querySelector<HTMLElement>(
      ".sb-screen-choose-workout__import-scrim"
    );
    expect(scrim?.hidden).toBe(false);

    const changed = libraryFixture();
    changed.importEnabled = true;
    changed.yourWorkouts[0]!.name = "Replicated Over-Under";
    live.setLibrary(changed);
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(live.screen.importRefusal).toEqual({ refusedCount: 2, totalCount: 9 });
    expect(scrim?.hidden).toBe(false);
    expect(rows(live.screen)).toHaveLength(5);
    expect(
      rowOf(live.screen, "own-over-under").querySelector(".sb-list-tile__title")?.textContent
    ).toBe("Replicated Over-Under");
  });

  it("a poll with an unchanged answer renders nothing", async () => {
    const live = liveMounted();
    await flush();
    const render = vi.spyOn(
      ScreenChooseWorkout.prototype as unknown as { render: () => void },
      "render"
    );
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 10);
    await flush();
    expect(render).not.toHaveBeenCalled();
    render.mockRestore();
    expect(live.screen.error).toBeNull();
  });

  it("a hidden document skips the poll tick and resumes when visible", async () => {
    const live = liveMounted();
    await flush();
    const reads = (): number =>
      live.calls.filter((command) => command === "workout_library").length;
    expect(reads()).toBe(1);

    Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 3);
    await flush();
    expect(reads()).toBe(1);

    delete (document as unknown as { hidden?: unknown }).hidden;
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads()).toBe(2);
  });

  it("unmount stops the poll and drops a late poll answer", async () => {
    let reads = 0;
    const deferred: { answer: ((dto: WorkoutLibraryDto) => void) | null } = { answer: null };
    const calls: string[] = [];
    const fixture = createFixtureTransport("default");
    setTransport((command, args) => {
      calls.push(command);
      if (command !== "workout_library") return fixture(command, args);
      reads += 1;
      if (reads === 1) return Promise.resolve(libraryFixture());
      return new Promise<WorkoutLibraryDto>((resolve) => {
        deferred.answer = resolve;
      });
    });
    const { screen } = mountScreen();
    await flush();
    expect(reads).toBe(1);

    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(2);
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(reads).toBe(2);

    ChooseWorkout.unmount();
    await flush();
    const changed = libraryFixture();
    changed.yourWorkouts[0]!.name = "Late replicated";
    deferred.answer?.(changed);
    await flush();
    expect(screen.dto?.yourWorkouts[0]?.name).toBe("My Over-Under");

    const after = calls.length;
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 3);
    await flush();
    expect(calls).toHaveLength(after);
  });

  it("keeps the last values and no error state when a poll read fails", async () => {
    const live = liveMounted();
    await flush();
    live.setFail(true);
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS * 2);
    await flush();
    expect(live.screen.error).toBeNull();
    expect(live.screen.dto?.yourWorkouts[0]?.name).toBe("My Over-Under");
    expect(
      rowOf(live.screen, "own-over-under").querySelector(".sb-list-tile__title")?.textContent
    ).toBe("My Over-Under");
  });

  it("keeps focus on a rebuilt row and survives its removal", async () => {
    const live = liveMounted();
    await flush();
    const tile = rowOf(live.screen, "own-over-under").querySelector<HTMLElement>("sb-list-tile");
    tile?.focus();
    expect(document.activeElement).toBe(tile);

    // happy-dom's focus() ignores focusability, so record what the tile looked
    // like at the moment the restore focused it: Chromium only focuses a tile
    // that already carries its class and tabindex (its own render, queued
    // behind the screen render).
    const focusedStates: { tabindex: string | null; cls: boolean }[] = [];
    const realFocus = HTMLElement.prototype.focus;
    const focusSpy = vi
      .spyOn(HTMLElement.prototype, "focus")
      .mockImplementation(function (this: HTMLElement) {
        if (this.matches("sb-list-tile")) {
          focusedStates.push({
            tabindex: this.getAttribute("tabindex"),
            cls: this.classList.contains("sb-list-tile")
          });
        }
        realFocus.call(this);
      });

    const changed = libraryFixture();
    changed.yourWorkouts[0]!.name = "Replicated Over-Under";
    live.setLibrary(changed);
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    focusSpy.mockRestore();
    const rebuilt = rowOf(live.screen, "own-over-under").querySelector<HTMLElement>(
      "sb-list-tile"
    );
    expect(rebuilt).not.toBe(tile);
    expect(document.activeElement).toBe(rebuilt);
    expect(focusedStates).toEqual([{ tabindex: "0", cls: true }]);

    const removed = libraryFixture();
    removed.yourWorkouts = [];
    live.setLibrary(removed);
    await vi.advanceTimersByTimeAsync(MOUNTED_REFRESH_MS);
    await flush();
    expect(document.activeElement).not.toBe(rebuilt);
    expect(rows(live.screen)).toHaveLength(4);
  });
});

// <sb-screen-workout> dialog tests (DSN-14, LIVE-12; UI-22, SYNC-18): the
// paused and resuming cards, the guarded leave and the short-ride end dialog.

import { afterEach, describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { DialogShell } from "../../components/DialogShell";
import { t } from "../../copy/strings";
import {
  ScreenWorkout,
  WORKOUT_ACTIONS
} from "../Workout";
import * as Workout from "../Workout";
import {
  flush,
  fixtureDto,
  freeRideDto,
  pausedDto,
  resumingDto,
  renderDto,
  currentValue,
  click,
  listen,
  listenOwn,
  dialog,
  scrim,
  leaveShellOf,
  leaveDialogOf,
  pauseValue,
  pauseCaption,
  pauseLine,
  leadInSegments,
  renderWideScreen
} from "../../../tests/workout-test-support";

describe("04 Workout screen — the DSN-14 paused state (LIVE-12)", () => {
  it("shows the paused card over the frozen screen with the two actions and no close", async () => {
    const screen = await renderDto(pausedDto());

    expect(scrim(screen).hidden).toBe(false);
    const card = dialog(screen);
    expect(card.querySelector(".sb-dialog-form__title")?.textContent).toBe("Paused");
    expect(card.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
    expect(card.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);

    expect(card.querySelector(".sb-lead-in-countdown__caption")?.textContent).toBe("ELAPSED");
    expect(pauseValue(screen)).toBe("37:30");
    expect(pauseLine(screen)).toBe("10 min at 90 % · interval 6 of 7");

    const secondary = card.querySelector("sb-button-secondary");
    const primary = card.querySelector<HTMLElement>("sb-button-primary");
    expect(secondary?.textContent).toBe("End workout");
    expect(primary?.textContent).toBe("Continue");
    expect(primary?.hidden).toBe(false);
    expect(card.hasSecondary).toBe(true);
    // The paused card carries no countdown track: the lead-in is not running.
    expect(screen.querySelector<HTMLElement>(".sb-lead-in-countdown__track")?.hidden).toBe(true);
    expect(leadInSegments(screen)).toEqual(["false", "false", "false", "false", "false"]);
  });

  it("shows the frozen elapsedMs and does not tick on its own", async () => {
    vi.useFakeTimers();
    const screen = await renderDto(pausedDto());
    expect(pauseValue(screen)).toBe("37:30");

    await vi.advanceTimersByTimeAsync(10_000);
    expect(pauseValue(screen)).toBe("37:30");

    // The core freezes the clock, so the poll brings the same figure back.
    screen.dto = pausedDto();
    await flush();
    expect(pauseValue(screen)).toBe("37:30");

    // And the moment the core's clock moves again the card follows the DTO.
    const later = pausedDto();
    later.elapsedMs = 2_251_000;
    screen.dto = later;
    await flush();
    expect(pauseValue(screen)).toBe("37:31");
  });

  it("reads TARGET · 20 % HOLD over the written 20 % target while paused (DSN-14)", async () => {
    const screen = await renderDto(pausedDto());
    expect(screen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · 20 % HOLD"
    );
    expect(screen.querySelector(".sb-screen-workout__target-value")?.textContent).toBe("41 W");
  });

  it("emits end in one action and lets the shell ask the core whether the short-ride dialog is due", async () => {
    const screen = await renderDto(pausedDto());
    const own = listenOwn(screen);

    click(screen.querySelector("sb-dialog-form sb-button-secondary"));
    await flush();

    // SYNC-18: the screen decides nothing — the action carries no route and
    // opens no dialog of its own; the shell's `end_workout` answer does that.
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.end }]);
    expect(screen.endDecisionOpen).toBe(false);
    expect(screen.querySelector(".sb-screen-workout__end-shell")).toBeNull();
    // The card has no close control and no second confirm step.
    expect(screen.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
    expect(screen.querySelectorAll("sb-dialog-form")).toHaveLength(1);
  });

  it("emits resume from Continue", async () => {
    const screen = await renderDto(pausedDto());
    const events = listen(screen);

    click(screen.querySelector("sb-dialog-form sb-button-primary"));
    await flush();

    expect(events).toEqual([{ name: WORKOUT_ACTIONS.resume }]);
  });

  it("drops the interval context on a free ride's pause sheet (WKT-26)", async () => {
    const dto = pausedDto();
    const free = freeRideDto();
    free.paused = true;
    free.writtenTargetW = null;
    free.elapsedMs = dto.elapsedMs;
    if (free.live !== null) free.live = { ...free.live, leadInRemainingMs: 0 };
    const screen = await renderDto(free);

    expect(scrim(screen).hidden).toBe(false);
    expect(pauseValue(screen)).toBe("37:30");
    expect(pauseLine(screen)).toBe("Free ride · Manual resistance");
    expect((screen.textContent ?? "").toLowerCase()).not.toContain("interval");
  });
});

describe("04 Workout screen — the short-ride end dialog (SYNC-18, issue 588)", () => {
  function endShellOf(screen: ScreenWorkout): DialogShell | null {
    return screen.querySelector<DialogShell>(".sb-screen-workout__end-shell");
  }

  function endCardOf(screen: ScreenWorkout): Element | null {
    return screen.querySelector(".sb-screen-workout__end-shell sb-dialog-form");
  }

  /** The dialogs actually on screen (not hidden by the scrim or a shell). */
  function visibleDialogs(screen: ScreenWorkout): Element[] {
    return [...screen.querySelectorAll("sb-dialog-form")].filter(
      (el) => el.closest("[hidden]") === null
    );
  }

  it("stays absent until the core asks for the decision, in compact and wide", async () => {
    const compact = await renderDto(pausedDto());
    expect(compact.endDecisionOpen).toBe(false);
    expect(endShellOf(compact)).toBeNull();

    const wide = await renderWideScreen(pausedDto());
    expect(wide.endDecisionOpen).toBe(false);
    expect(endShellOf(wide)).toBeNull();
  });

  it("shows ONE dialog: Discard and Save, no close control, the paused card behind it hidden", async () => {
    const screen = await renderDto(pausedDto());
    screen.requestEndDecision();
    await flush();

    expect(screen.endDecisionOpen).toBe(true);
    expect(endShellOf(screen)?.hidden).toBe(false);
    // The DSN-14 card behind it is hidden: one dialog stands on screen.
    expect(scrim(screen).hidden).toBe(true);
    expect(visibleDialogs(screen)).toHaveLength(1);
    const card = endCardOf(screen);
    expect(card?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.workout.endDecision.title")
    );
    expect(card?.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      t("screens.workout.endDecision.body")
    );
    expect(card?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
    // Two actions only: Discard in the secondary slot (the warning tone lives
    // in the screen CSS, like `End workout`), Save in the primary slot.
    const actions = [...(card?.querySelectorAll("sb-button-secondary, sb-button-primary") ?? [])];
    expect(actions.map((el) => el.textContent)).toEqual(["Discard", "Save"]);
    expect(card?.querySelector("sb-button-secondary")?.textContent).toBe(
      t("screens.workout.endDecision.discard")
    );
    expect(card?.querySelector("sb-button-primary")?.textContent).toBe(
      t("screens.workout.endDecision.save")
    );
  });

  it("shows the same dialog over the wide L03 layout", async () => {
    const screen = await renderWideScreen(pausedDto());
    screen.requestEndDecision();
    await flush();

    expect(endShellOf(screen)?.hidden).toBe(false);
    expect(scrim(screen).hidden).toBe(true);
    expect(visibleDialogs(screen)).toHaveLength(1);
    const actions = [
      ...(endCardOf(screen)?.querySelectorAll("sb-button-secondary, sb-button-primary") ?? [])
    ];
    expect(actions.map((el) => el.textContent)).toEqual(["Discard", "Save"]);
    // The ride behind the dialog is the real wide screen, still there.
    expect(screen.querySelector("sb-ride-graph")).not.toBeNull();
  });

  it("re-emits Discard and Save once each for the shell to send resolve_end_decision", async () => {
    const screen = await renderDto(pausedDto());
    screen.requestEndDecision();
    await flush();
    const own = listenOwn(screen);

    click(endCardOf(screen)?.querySelector("sb-button-secondary") ?? null);
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.discard }]);
    // The screen decides nothing itself: the dialog stands until the shell
    // routes away on the core's answer.
    expect(screen.endDecisionOpen).toBe(true);

    click(endCardOf(screen)?.querySelector("sb-button-primary") ?? null);
    await flush();
    expect(own).toEqual([
      { name: WORKOUT_ACTIONS.discard },
      { name: WORKOUT_ACTIONS.save }
    ]);
  });

  it("ignores a backdrop tap: the dialog stays up and no action reaches the shell", async () => {
    const screen = await renderDto(pausedDto());
    screen.requestEndDecision();
    await flush();
    const own = listenOwn(screen);

    endShellOf(screen)?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();

    expect(screen.endDecisionOpen).toBe(true);
    expect(endShellOf(screen)?.hidden).toBe(false);
    expect(own).toEqual([]);
  });

  it("opens once and keeps the dialog across poll updates while the ride stays paused", async () => {
    const screen = await renderDto(pausedDto());
    screen.requestEndDecision();
    screen.requestEndDecision();
    await flush();
    screen.dto = pausedDto();
    await flush();

    expect(screen.endDecisionOpen).toBe(true);
    expect(endShellOf(screen)?.hidden).toBe(false);
    expect(visibleDialogs(screen)).toHaveLength(1);
  });

  it("asks the mounted screen from the module and answers false with no screen", async () => {
    Workout.unmount();
    expect(Workout.requestEndDecision()).toBe(false);

    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    Workout.update(pausedDto());
    await flush();
    expect(Workout.requestEndDecision()).toBe(true);
    await flush();
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout | null;
    expect(screen?.endDecisionOpen).toBe(true);
    expect(screen?.querySelector<HTMLElement>(".sb-screen-workout__end-shell")?.hidden).toBe(false);
    Workout.unmount();
    expect(Workout.requestEndDecision()).toBe(false);
  });

  it("holds no five-minute threshold and no duration check: the core decides (ADR-0006)", () => {
    for (const rel of ["src/screens/Workout.ts", "src/app.ts"]) {
      const source = readFileSync(resolve(process.cwd(), rel), "utf8");
      expect(source, rel).not.toMatch(/\b300[_,]?000\b/);
      expect(source, rel).not.toMatch(/\b5\s*\*\s*60/);
    }
  });
});

describe("04 Workout screen — the guarded mid-workout leave (UI-22, PLT-16)", () => {
  it("opens the DialogDanger from the exit request: warns, names the ride and emits nothing yet", async () => {
    const screen = await renderDto(fixtureDto());
    const own = listenOwn(screen);
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();

    screen.requestExit();
    await flush();

    expect(screen.leaveOpen).toBe(true);
    expect(leaveShellOf(screen).hidden).toBe(false);
    const card = leaveDialogOf(screen);
    expect(card.getAttribute("role")).toBe("dialog");
    expect(card.querySelector(".sb-dialog-danger__title")?.textContent).toBe(
      t("screens.workout.leave.title")
    );
    expect(card.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      t("screens.workout.leave.body")
    );
    // Both labels in the master's order: secondary (stay) then primary (leave).
    expect([...card.querySelectorAll("sb-button-secondary, sb-button-primary")].map((el) => el.textContent)).toEqual([
      t("screens.workout.leave.stay"),
      t("screens.workout.leave.end")
    ]);
    // Opening the guard ends nothing: no action reaches the shell, the ride is
    // not paused and the paused card is not up.
    expect(own).toEqual([]);
    expect(scrim(screen).hidden).toBe(true);
    expect(screen.dto?.paused).toBe(false);
  });

  it("cancels on Keep riding: closes the guard, sends no command and the ride keeps recording", async () => {
    const screen = await renderDto(fixtureDto());
    const own = listenOwn(screen);
    screen.requestExit();
    await flush();
    const all = listen(screen);

    click(leaveDialogOf(screen).querySelector("sb-button-secondary"));
    await flush();

    expect(screen.leaveOpen).toBe(false);
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
    expect(own).toEqual([]);
    expect(all.some((detail) => detail.name === WORKOUT_ACTIONS.stay)).toBe(true);
    expect(screen.dto?.paused).toBe(false);

    // The clock still advances with the next poll: the ride never stopped.
    const later = fixtureDto();
    later.elapsedMs = 2_251_000;
    screen.dto = later;
    await flush();
    expect(screen.dto?.elapsedMs).toBe(2_251_000);
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
  });

  it("treats a scrim tap on the leave shell as cancel (stay)", async () => {
    const screen = await renderDto(fixtureDto());
    const all = listen(screen);
    screen.requestExit();
    await flush();

    leaveShellOf(screen).dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();

    expect(screen.leaveOpen).toBe(false);
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
    expect(all.some((detail) => detail.name === WORKOUT_ACTIONS.stay)).toBe(true);
  });

  it("confirms the leave with one own action: the shell answers it with finish_ride → summary", async () => {
    const screen = await renderDto(fixtureDto());
    const own = listenOwn(screen);
    screen.requestExit();
    await flush();

    click(leaveDialogOf(screen).querySelector("sb-button-primary"));
    await flush();

    expect(own).toEqual([{ name: WORKOUT_ACTIONS.leave }]);
    // The dialog stays up until the shell routes away after finish_ride.
    expect(screen.leaveOpen).toBe(true);
  });

  it("stays open across poll updates while the ride keeps recording", async () => {
    const screen = await renderDto(fixtureDto());
    screen.requestExit();
    await flush();

    const later = fixtureDto();
    later.elapsedMs = 2_252_000;
    later.live = later.live === null ? null : { ...later.live, powerW: 233 };
    screen.dto = later;
    await flush();

    expect(leaveShellOf(screen).hidden).toBe(false);
    expect(currentValue(screen, "power")).toBe("233");
  });
});

describe("04 Workout screen — the DSN-14 resuming state (LIVE-12)", () => {
  it("shows the remaining seconds large, the frozen elapsed time in the caption and one disabled slot", async () => {
    const screen = await renderDto(resumingDto(3000));

    expect(scrim(screen).hidden).toBe(false);
    const card = dialog(screen);
    expect(card.querySelector(".sb-dialog-form__title")?.textContent).toBe("Paused");
    // The big 44/600 figure is the lead-in countdown (3 of 5 left); the
    // frozen ELAPSED time stays visible in the caption line.
    expect(pauseValue(screen)).toBe("3");
    expect(pauseCaption(screen)).toBe("ELAPSED 37:30");
    expect(pauseLine(screen)).toBe("10 min at 90 % · interval 6 of 7");

    const primary = card.querySelector<HTMLButtonElement & { disabled: boolean }>(
      "sb-button-primary"
    );
    expect(primary?.textContent).toBe("Resuming in 3");
    expect(primary?.disabled).toBe(true);
    expect(primary?.getAttribute("aria-disabled")).toBe("true");
    expect(card.hasSecondary).toBe(false);
    expect(card.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);
    expect(card.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);

    // Three of five segments lit, the track visible.
    expect(screen.querySelector<HTMLElement>(".sb-lead-in-countdown__track")?.hidden).toBe(false);
    expect(leadInSegments(screen)).toEqual(["true", "true", "true", "false", "false"]);

    // No cancel control exists and the disabled slot emits nothing: the one
    // visible control of the card is the disabled countdown slot.
    const visibleControls = [...card.querySelectorAll<HTMLElement>("button, sb-button-primary, sb-button-secondary")]
      .filter((el) => !el.hidden && el.getAttribute("aria-hidden") !== "true");
    expect(visibleControls.map((el) => el.textContent?.trim())).toEqual(["Resuming in 3"]);
    const events = listen(screen);
    click(primary);
    await flush();
    expect(events).toEqual([]);
  });

  it("counts the big figure down 5 … 1 from the core's leadInRemainingMs and keeps the frozen elapsed time in the caption", async () => {
    const screen = await renderDto(resumingDto(5000));
    expect(pauseValue(screen)).toBe("5");
    expect(pauseCaption(screen)).toBe("ELAPSED 37:30");
    expect(pauseLine(screen)).toBe("10 min at 90 % · interval 6 of 7");
    expect(dialog(screen).querySelector("sb-button-primary")?.textContent).toBe("Resuming in 5");
    expect(leadInSegments(screen)).toEqual(["true", "true", "true", "true", "true"]);

    // The lead-in clock is the core's (leadInRemainingMs), one number per
    // second: 4, 3, 2, 1 — the screen runs no timer of its own.
    for (const [remaining, seconds] of [
      [4000, 4],
      [3000, 3],
      [2000, 2],
      [100, 1]
    ] as const) {
      screen.dto = resumingDto(remaining);
      await flush();
      expect(pauseValue(screen)).toBe(String(seconds));
      expect(pauseCaption(screen)).toBe("ELAPSED 37:30");
      expect(pauseLine(screen)).toBe("10 min at 90 % · interval 6 of 7");
      expect(dialog(screen).querySelector("sb-button-primary")?.textContent).toBe(
        `Resuming in ${seconds}`
      );
      expect(leadInSegments(screen).filter((lit) => lit === "true")).toHaveLength(seconds);
    }

    // The lead-in clears (the core's clock restarts): the overlay is gone.
    const cleared = fixtureDto();
    screen.dto = cleared;
    await flush();
    expect(scrim(screen).hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-lead-in-countdown__track")?.hidden).toBe(true);
  });

  it("falls back to the full five seconds when the live readout is missing and prints N.A. without an elapsed clock", async () => {
    const missingLive = resumingDto(3000);
    missingLive.live = null;
    const screen = await renderDto(missingLive);
    expect(pauseValue(screen)).toBe("5");
    expect(pauseCaption(screen)).toBe("ELAPSED 37:30");

    const missingClock = resumingDto(2000);
    missingClock.elapsedMs = Number.NaN;
    screen.dto = missingClock;
    await flush();
    expect(pauseValue(screen)).toBe("2");
    expect(pauseCaption(screen)).toBe("ELAPSED N.A.");
  });
});

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
  vi.useRealTimers();
});

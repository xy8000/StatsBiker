// issue 563: the start never waits on the core.
//
// The cold-start finding (v0.1.26, Pixel 9, issue 563): the page ran ~100 ms
// after the process started, sent its first `capabilities` invoke while the
// shell state did not exist yet, and that promise never settled; the UI gated
// the whole start on that one read behind a 20 000 ms deadline, so the only
// thing that ever appeared was the deadline dialog.
//
// The shell now paints the requested route on the FIRST render and runs
// `capabilities`, `athlete_settings` and `setup_state` in the background
// after that paint. Their answers are applied when they land. A read the core
// refuses still lands in the error state with `Retry` (issue 282, unchanged);
// a read that never answers never takes the painted screen away — at
// `BOOT_READ_DEADLINE_MS` the failed start is recorded as one error report
// (PLT-25) and the screen stays. The blocking per-read deadline dialog of
// issue 507/543 is gone.

import { afterEach, describe, expect, it, vi } from "vitest";

import { SbAppShell } from "./app";
import { t } from "./copy/strings";
import { createFixtureTransport } from "./fixtures/transport";
import { setTransport, type BootFailureDto } from "./ipc";
import { APP_VERSION } from "./version.generated";

interface RecordedCall {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

const flush = async (turns = 25): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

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

/** an IPC answer that never arrives (the promise stays pending). */
function never<T>(): Promise<T> {
  return new Promise<T>(() => undefined);
}

/** The Home screen the start route mounts, or null. */
function homeScreen(shell: SbAppShell): Element | null {
  return shell.querySelector(".sb-screen-home");
}

/** The error view of the shell (issue 282), hidden while the shell is healthy. */
function errorView(shell: SbAppShell): HTMLElement {
  return shell.querySelector<HTMLElement>(".sb-app-shell__error") as HTMLElement;
}

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  vi.useRealTimers();
});

describe("issue 563 the start screen paints on the first render", () => {
  it("mounts the route screen before any start read answers", async () => {
    vi.useFakeTimers();
    // No read answers at all: not the three start reads, not `home_state`.
    setTransport((command) =>
      command === "record_boot_failure" ? Promise.resolve(null) : never()
    );

    const shell = createShell();
    await flush();

    // The first paint is the Home screen itself — not a splash, not a
    // spinner, not an error.
    expect(homeScreen(shell)).not.toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(true);
    expect(shell.error).toBeNull();
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(shell.querySelector(".sb-app-shell__start")).toBeNull();
  });

  it("shows no deadline dialog and keeps the screen when a read never answers", async () => {
    vi.useFakeTimers();
    const calls: string[] = [];
    setTransport((command, args) => {
      calls.push(command);
      if (command === "record_boot_failure") return Promise.resolve(null);
      if (command === "home_state") return createFixtureTransport("default")(command, args);
      return never();
    });

    const shell = createShell();
    await flush();
    expect(homeScreen(shell)).not.toBeNull();

    // Past the report budget (and far past the old 20 s dialog): the screen
    // the shell already painted stays, with no error state and no dialog.
    await vi.advanceTimersByTimeAsync(25_000);
    await flush();
    expect(homeScreen(shell)).not.toBeNull();
    expect(shell.error).toBeNull();
    expect(errorView(shell).hidden).toBe(true);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__screen")?.hidden).toBe(false);
    // The stuck start is recorded once (PLT-25), naming the read.
    const recorded = calls.filter((command) => command === "record_boot_failure");
    expect(recorded).toHaveLength(1);

    await vi.advanceTimersByTimeAsync(40_000);
    await flush();
    expect(homeScreen(shell)).not.toBeNull();
    expect(calls.filter((command) => command === "record_boot_failure")).toHaveLength(1);
  });

  it("runs the three start reads behind the painted screen and applies their answers", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    let releaseCapabilities!: () => void;
    const capabilitiesGate = new Promise<void>((resolve) => {
      releaseCapabilities = resolve;
    });
    let releaseSetup!: () => void;
    const setupGate = new Promise<void>((resolve) => {
      releaseSetup = resolve;
    });
    const calls: string[] = [];
    setTransport(async (command, args) => {
      calls.push(command);
      if (command === "capabilities") {
        await capabilitiesGate;
        return fixture(command, args);
      }
      if (command === "setup_state") {
        await setupGate;
        const base = (await fixture(command, args)) as Record<string, unknown>;
        return { ...base, firstRun: true };
      }
      return fixture(command, args);
    });

    const shell = createShell();
    await flush();

    // The screen (with the Home data of its own read) is up while
    // `capabilities` is still unanswered.
    expect(homeScreen(shell)).not.toBeNull();
    expect(calls).toContain("home_state");
    expect(calls).toContain("capabilities");

    // `capabilities` answers: the next reads run, in order, unseen.
    releaseCapabilities();
    await flush();
    expect(calls).toContain("athlete_settings");

    // `setup_state` answers `firstRun: true`: the first-run step opens late.
    expect(shell.route).toBe("home");
    releaseSetup();
    await flush();
    expect(shell.route).toBe("setup");
    expect(shell.error).toBeNull();
  });

  it("ignores a start read that answers after the report budget", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    let releaseCapabilities!: () => void;
    const capabilitiesGate = new Promise<void>((resolve) => {
      releaseCapabilities = resolve;
    });
    setTransport(async (command, args) => {
      if (command === "capabilities") {
        await capabilitiesGate;
        return fixture(command, args);
      }
      return fixture(command, args);
    });

    const shell = createShell();
    await flush();
    await vi.advanceTimersByTimeAsync(25_000);
    await flush();
    expect(shell.error).toBeNull();
    expect(homeScreen(shell)).not.toBeNull();

    // The late answer changes nothing on screen and fails nothing.
    releaseCapabilities();
    await flush();
    expect(shell.error).toBeNull();
    expect(homeScreen(shell)).not.toBeNull();
  });

  it("mounts the LaptopShell on the first render of a wide route without waiting", async () => {
    vi.useFakeTimers();
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    try {
      setTransport((command, args) =>
        command === "record_boot_failure"
          ? Promise.resolve(null)
          : command === "workout_library"
            ? createFixtureTransport("default")(command, args)
            : never()
      );

      const shell = createShell({ route: "choose" });
      await flush();

      expect(shell.querySelector("sb-laptop-shell")).not.toBeNull();
      expect(shell.querySelector("sb-nav-rail")).not.toBeNull();
      expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe(
        "Workouts"
      );
      expect(shell.error).toBeNull();
    } finally {
      (window as unknown as { innerWidth: number }).innerWidth = 1024;
    }
  });
});

describe("issue 282 a failed start is shown, not silent", () => {
  it("shows the readable error and mounts no ride for a non-retryable failure", async () => {
    const message = "store error: database schema version 99 is newer than supported 19";
    setTransport((command) =>
      command === "capabilities"
        ? Promise.reject({ message, retryable: false })
        : Promise.reject(new Error("unexpected"))
    );
    const shell = createShell();
    await flush();

    expect(shell.error).toEqual({ message, retryable: false });
    expect(errorView(shell).hidden).toBe(false);
    expect(homeScreen(shell)).toBeNull();
    expect(shell.textContent).toContain(t("app.error.title"));
  });

  // #755: a retryable still-opening answer is retried inside the boot budget
  // while the painted first screen stays; only when the budget is spent does
  // the start fail, with the retryable/reason context in the report, and Retry
  // runs boot again.
  it("retries a still-opening answer until the budget, then fails with Retry", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    const calls: RecordedCall[] = [];
    let stillOpening = true;
    let capabilitiesCalls = 0;
    setTransport(async (command, args) => {
      calls.push({ command, args });
      if (command === "capabilities") {
        capabilitiesCalls += 1;
        if (stillOpening) {
          throw {
            message: "the store is still opening — another StatsBiker window may be using it",
            retryable: true,
            reason: "storeStillOpening",
            copyKey: "app.error.stillOpening"
          };
        }
      }
      return fixture(command, args);
    });
    const shell = createShell();
    await flush();
    // The first screen is painted while the retries run.
    expect(homeScreen(shell)).not.toBeNull();
    expect(shell.error).toBeNull();

    await vi.advanceTimersByTimeAsync(25_000);
    await flush();

    expect(shell.error?.retryable).toBe(true);
    expect(shell.error?.reason).toBe("storeStillOpening");
    expect(shell.error?.copyKey).toBe("app.error.stillOpening");
    expect(errorView(shell).hidden).toBe(false);
    expect(shell.textContent).toContain(t("app.error.stillOpening"));

    const recorded = calls.filter((call) => call.command === "record_boot_failure");
    expect(recorded).toHaveLength(1);
    const failure = recorded[0]?.args?.failure as BootFailureDto;
    expect(failure.retryable).toBe(true);
    expect(failure.reason).toBe("storeStillOpening");
    expect(failure.copyKey).toBe("app.error.stillOpening");
    expect(failure.bootAttempts).toBe(capabilitiesCalls);
    expect(failure.bootAttempts).toBeGreaterThan(1);
    expect(failure.bootElapsedMs).toBeGreaterThan(0);
    expect(failure.phases.map((phase) => phase.name)).toEqual([
      "js-boot-entry",
      "first-paint",
      "capabilities asked",
      "capabilities failed"
    ]);

    // Retry runs boot again; the store opens now and the start lands ready.
    stillOpening = false;
    const attemptsBeforeRetry = capabilitiesCalls;
    click(shell.querySelector(".sb-empty-state__action"));
    await flush();
    expect(capabilitiesCalls).toBe(attemptsBeforeRetry + 1);
    expect(shell.error).toBeNull();
    expect(homeScreen(shell)).not.toBeNull();
  });

  it("retries a still-opening answer and lands ready without an error report", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    const calls: string[] = [];
    let capabilitiesCalls = 0;
    setTransport(async (command, args) => {
      calls.push(command);
      if (command === "capabilities") {
        capabilitiesCalls += 1;
        if (capabilitiesCalls <= 2) {
          throw {
            message: "the store is still opening — another StatsBiker window may be using it",
            retryable: true,
            reason: "storeStillOpening",
            copyKey: "app.error.stillOpening"
          };
        }
      }
      return fixture(command, args);
    });
    const shell = createShell();
    await flush();
    expect(capabilitiesCalls).toBe(1);
    await vi.advanceTimersByTimeAsync(250);
    await flush();
    expect(capabilitiesCalls).toBe(2);
    await vi.advanceTimersByTimeAsync(250);
    await flush();

    expect(capabilitiesCalls).toBe(3);
    expect(shell.error).toBeNull();
    expect(homeScreen(shell)).not.toBeNull();
    expect(calls.filter((command) => command === "record_boot_failure")).toEqual([]);
  });

  it("does not retry a retryable error with another reason", async () => {
    const fixture = createFixtureTransport("default");
    let capabilitiesCalls = 0;
    setTransport((command, args) => {
      if (command === "capabilities") {
        capabilitiesCalls += 1;
        return Promise.reject({
          message: "the store is still opening — another StatsBiker window may be using it",
          retryable: true,
          reason: "someOtherReason"
        });
      }
      if (command === "record_boot_failure") return Promise.resolve(null);
      return fixture(command, args);
    });
    const shell = createShell();
    await flush();

    expect(capabilitiesCalls).toBe(1);
    expect(shell.error?.retryable).toBe(true);
    expect(errorView(shell).hidden).toBe(false);
  });

  // PLT-25: the startup-failure state offers `Error reports`; the screen reads
  // the error-report directory without the store (`capabilities` still fails)
  // and opens even while the shell is in its error state. Issue 800: back
  // returns to the failed-start view without re-running the start, and a
  // re-entry reads the report directory afresh.
  it("opens the Error reports screen from the failed-start state without the store", async () => {
    let capabilitiesCalls = 0;
    let errorReportsCalls = 0;
    setTransport((command) => {
      if (command === "capabilities") {
        capabilitiesCalls += 1;
        return Promise.reject({ message: "the store could not open", retryable: false });
      }
      if (command === "error_reports") {
        errorReportsCalls += 1;
        return Promise.resolve({ reports: [] });
      }
      return Promise.reject(new Error("unexpected"));
    });
    const shell = createShell();
    await flush();
    expect(capabilitiesCalls).toBe(1);

    const button = shell.querySelector<HTMLElement>(".sb-app-shell__error-reports");
    expect(button).not.toBeNull();
    expect(button?.hidden).toBe(false);
    expect(button?.textContent).toBe(t("app.error.errorReports"));

    click(button);
    await flush();
    expect(shell.querySelector("sb-screen-error-reports")).not.toBeNull();
    expect(errorView(shell).hidden).toBe(true);
    expect(errorReportsCalls).toBe(1);

    // Back from the Error reports screen returns to the failed-start state
    // without re-running the start.
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true })
    );
    await flush();
    expect(errorView(shell).hidden).toBe(false);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__screen")?.hidden).toBe(true);
    expect(shell.error).not.toBeNull();
    expect(capabilitiesCalls).toBe(1);
    expect(shell.querySelector("sb-screen-error-reports")).toBeNull();

    // Re-opening mounts a fresh screen and reads the report directory again.
    click(shell.querySelector<HTMLElement>(".sb-app-shell__error-reports"));
    await flush();
    expect(shell.querySelector("sb-screen-error-reports")).not.toBeNull();
    expect(errorReportsCalls).toBe(2);
  });

  it("opens error reports from the failed-start view on a wide route with its own header and back", async () => {
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    try {
      let capabilitiesCalls = 0;
      setTransport((command) => {
        if (command === "capabilities") {
          capabilitiesCalls += 1;
          return Promise.reject({ message: "the store could not open", retryable: false });
        }
        if (command === "error_reports") return Promise.resolve({ reports: [] });
        return Promise.reject(new Error("unexpected"));
      });
      const shell = createShell();
      await flush();

      click(shell.querySelector<HTMLElement>(".sb-app-shell__error-reports"));
      await flush();
      const screen = shell.querySelector("sb-screen-error-reports");
      expect(screen).not.toBeNull();
      expect(screen?.getAttribute("data-layout")).toBe("wide");
      expect(screen?.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
        t("screens.errorReports.title")
      );
      const back = screen?.querySelector<HTMLElement>(".sb-screen-header-phone__back");
      expect(back).not.toBeNull();
      expect(back?.hidden).toBe(false);
      expect(shell.querySelector("sb-laptop-shell")).toBeNull();
      expect(shell.querySelector("sb-nav-rail")).toBeNull();

      click(back ?? null);
      await flush();
      expect(errorView(shell).hidden).toBe(false);
      expect(shell.querySelector<HTMLElement>(".sb-app-shell__screen")?.hidden).toBe(true);
      expect(shell.route).toBe("home");
      expect(capabilitiesCalls).toBe(1);
    } finally {
      (window as unknown as { innerWidth: number }).innerWidth = 1024;
    }
  });

  it("returns from error reports to the route the failed start was on", async () => {
    setTransport((command) => {
      if (command === "capabilities") {
        return Promise.reject({ message: "the store could not open", retryable: false });
      }
      if (command === "error_reports") return Promise.resolve({ reports: [] });
      return Promise.reject(new Error("unexpected"));
    });
    const shell = createShell({ route: "settings" });
    await flush();

    click(shell.querySelector<HTMLElement>(".sb-app-shell__error-reports"));
    await flush();
    expect(shell.querySelector("sb-screen-error-reports")).not.toBeNull();

    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true })
    );
    await flush();
    expect(shell.route).toBe("settings");
    expect(errorView(shell).hidden).toBe(false);
  });
});

// issue 563: the wide failed-start view stays the plain standalone composition
// (no LaptopShell, no rail, no route title) — the error state is the same on
// both widths.
describe("issue 563 the failed-start view on a wide route", () => {
  it("keeps the wide failed-start state out of the LaptopShell (no rail, no route title)", async () => {
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    try {
      setTransport((command) =>
        command === "capabilities"
          ? Promise.reject({ message: "the store could not open", retryable: false })
          : Promise.reject(new Error("unexpected"))
      );
      const shell = createShell({ route: "choose" });
      await flush(30);

      expect(errorView(shell).hidden).toBe(false);
      expect(shell.querySelector("sb-laptop-shell")).toBeNull();
      expect(shell.querySelector("sb-nav-rail")).toBeNull();
      expect(shell.querySelector("sb-screen-header")).toBeNull();
    } finally {
      (window as unknown as { innerWidth: number }).innerWidth = 1024;
    }
  });
});

// PLT-25, DSN-09: a boot that lands in the error state (a refused start read)
// or whose start read never answers leaves one error report — the read, the
// action, the route, the version, the time and the boot phase trail — so the
// Error reports screen and the diagnostics export carry it. A normal cold
// start writes nothing, and a broken report directory never changes the error
// state on screen.
describe("PLT-25 a failed start is recorded as one error report", () => {
  it("records a start read that never answers with the read named and the phase marks", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    const calls: RecordedCall[] = [];
    let athleteCalls = 0;
    setTransport(async (command, args) => {
      calls.push({ command, args });
      if (command === "athlete_settings") {
        athleteCalls += 1;
        if (athleteCalls === 1) return never();
      }
      return fixture(command, args);
    });

    const shell = createShell();
    await flush();
    // The screen is up while `athlete_settings` is still unanswered.
    expect(homeScreen(shell)).not.toBeNull();
    await vi.advanceTimersByTimeAsync(25_000);
    await flush();
    // Still up: the report is written, nothing is taken off the screen.
    expect(homeScreen(shell)).not.toBeNull();
    expect(shell.error).toBeNull();

    const recorded = calls.filter((call) => call.command === "record_boot_failure");
    expect(recorded).toHaveLength(1);
    const failure = recorded[0]?.args?.failure as BootFailureDto;
    expect(failure.action).toBe("athlete_settings");
    expect(failure.route).toBe("home");
    expect(failure.message).toContain("athlete_settings did not answer");
    expect(failure.version).toBe(APP_VERSION);
    expect(failure.time).toMatch(/^\d{4}-\d{2}-\d{2}T/);
    // #756: a deadline carries no error answer, so the context is null plus
    // the attempts and elapsed ms.
    expect(failure.retryable).toBeNull();
    expect(failure.reason).toBeNull();
    expect(failure.copyKey).toBeNull();
    expect(failure.bootAttempts).toBe(1);
    expect(typeof failure.bootElapsedMs).toBe("number");
    expect(failure.phases.map((phase) => phase.name)).toEqual([
      "js-boot-entry",
      "first-paint",
      "capabilities asked",
      "capabilities answered",
      "core-ready",
      "athlete_settings asked",
      "deadline-fired"
    ]);
    for (let index = 0; index < failure.phases.length; index += 1) {
      const at = failure.phases[index]?.atMs ?? -1;
      expect(Number.isInteger(at)).toBe(true);
      expect(at).toBeGreaterThanOrEqual(0);
      if (index > 0) {
        expect(at).toBeGreaterThanOrEqual(failure.phases[index - 1]?.atMs ?? 0);
      }
    }

    // No dialog and no error screen: the failed start lives in the report, the
    // Details block of the error state stays off screen.
    expect(errorView(shell).hidden).toBe(true);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error-details")?.hidden).toBe(true);
    expect(shell.textContent).not.toContain(t("app.error.title"));
  });

  it("records a failed start read with the read named and a failed mark", async () => {
    const calls: RecordedCall[] = [];
    setTransport((command, args) => {
      calls.push({ command, args });
      if (command === "capabilities") {
        return Promise.reject({ message: "the store could not open", retryable: false });
      }
      if (command === "record_boot_failure") return Promise.resolve(null);
      return Promise.reject(new Error("unexpected"));
    });
    const shell = createShell();
    await flush();
    expect(shell.error).toEqual({ message: "the store could not open", retryable: false });

    const recorded = calls.filter((call) => call.command === "record_boot_failure");
    expect(recorded).toHaveLength(1);
    const failure = recorded[0]?.args?.failure as BootFailureDto;
    expect(failure.action).toBe("capabilities");
    expect(failure.route).toBe("home");
    expect(failure.message).toBe("the store could not open");
    expect(failure.version).toBe(APP_VERSION);
    expect(failure.retryable).toBe(false);
    expect(failure.reason).toBeNull();
    expect(failure.copyKey).toBeNull();
    expect(failure.bootAttempts).toBe(1);
    expect(typeof failure.bootElapsedMs).toBe("number");
    expect(failure.phases.map((phase) => phase.name)).toEqual([
      "js-boot-entry",
      "first-paint",
      "capabilities asked",
      "capabilities failed"
    ]);
  });

  it("writes nothing on a normal cold start", async () => {
    const fixture = createFixtureTransport("default");
    const recorded: string[] = [];
    setTransport((command, args) => {
      if (command === "record_boot_failure") recorded.push(command);
      return fixture(command, args);
    });
    const shell = createShell();
    await flush();

    expect(shell.error).toBeNull();
    expect(homeScreen(shell)).not.toBeNull();
    expect(recorded).toEqual([]);
  });

  it("writes nothing when a non-fatal start read fails", async () => {
    const fixture = createFixtureTransport("default");
    const recorded: string[] = [];
    setTransport((command, args) => {
      if (command === "record_boot_failure") recorded.push(command);
      if (command === "athlete_settings" || command === "setup_state") {
        return Promise.reject({ message: "no such read on this shell", retryable: false });
      }
      return fixture(command, args);
    });
    const shell = createShell();
    await flush();

    // These two reads never fail the boot: the shell still reaches Home and
    // records no failed start.
    expect(shell.error).toBeNull();
    expect(homeScreen(shell)).not.toBeNull();
    expect(recorded).toEqual([]);
  });

  it("keeps the error state when the report write itself fails", async () => {
    setTransport((command) => {
      if (command === "capabilities") {
        return Promise.reject({ message: "the store could not open", retryable: false });
      }
      return Promise.reject(new Error("the error-report directory is unreadable"));
    });
    const shell = createShell();
    await flush();

    expect(shell.error).toEqual({ message: "the store could not open", retryable: false });
    expect(errorView(shell).hidden).toBe(false);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error-reports")?.hidden).toBe(false);
  });
});

// issue 507/543: the diagnostics of a hung start are the report, not a dialog —
// the two start reads after `capabilities` are the ones that most often ran
// into the old deadline; each still has its own report budget and the screen
// stays.
describe("issue 563 each start read has its own report budget", () => {
  it("records the read that hangs and does not spend the budget of the reads before it", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    const calls: RecordedCall[] = [];
    setTransport(async (command, args) => {
      calls.push({ command, args });
      if (command === "setup_state") return never();
      return fixture(command, args);
    });

    const shell = createShell();
    await flush();
    await vi.advanceTimersByTimeAsync(24_999);
    await flush();
    // Inside the budget nothing is recorded yet and the screen stays.
    expect(calls.filter((call) => call.command === "record_boot_failure")).toHaveLength(0);
    expect(homeScreen(shell)).not.toBeNull();
    expect(shell.error).toBeNull();

    await vi.advanceTimersByTimeAsync(1);
    await flush();
    const recorded = calls.filter((call) => call.command === "record_boot_failure");
    expect(recorded).toHaveLength(1);
    const failure = recorded[0]?.args?.failure as BootFailureDto;
    expect(failure.action).toBe("setup_state");
    expect(failure.message).toContain("25000 ms");
    expect(homeScreen(shell)).not.toBeNull();
    expect(shell.error).toBeNull();
  });

  it("a boot superseded by a newer boot leaves the newer one in charge", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    let capabilitiesCalls = 0;
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    setTransport(async (command, args) => {
      if (command === "capabilities") {
        capabilitiesCalls += 1;
        if (capabilitiesCalls === 1) await gate;
      }
      return fixture(command, args);
    });

    const shell = createShell();
    await flush();
    expect(capabilitiesCalls).toBe(1);

    // A newer boot takes over and finishes on its own reads.
    void shell.boot();
    await flush();
    expect(capabilitiesCalls).toBe(2);
    expect(shell.error).toBeNull();
    expect(homeScreen(shell)).not.toBeNull();

    // The superseded boot answering late changes nothing, and its report
    // budget never fires into the newer boot.
    release();
    await flush();
    await vi.advanceTimersByTimeAsync(21_000);
    expect(shell.error).toBeNull();
    expect(homeScreen(shell)).not.toBeNull();
  });
});

// issue 660: the start picture lives in the delivered document, not in the
// shell, and `mount()` removes it with `replaceChildren(shell)` before `boot()`
// starts. So the shell's first paint — the route screen, the wide LaptopShell
// or the failed-start error state — can never be covered by it (#563).
describe("issue 660 the start picture is out of the shell before boot() runs", () => {
  it("paints the error state with Retry and no start picture when a read is refused", async () => {
    setTransport((command) => {
      if (command === "record_boot_failure") return Promise.resolve(null);
      return Promise.reject({ message: "the store could not open", retryable: false });
    });

    const shell = createShell();
    await flush();

    expect(shell.error?.message).toBe("the store could not open");
    expect(errorView(shell).hidden).toBe(false);
    expect(shell.querySelector(".sb-empty-state__action")?.textContent).toContain(
      t("app.error.retry")
    );
    // No picture inside the shell and none anywhere in the document: the
    // failed-start state is never hidden or covered.
    expect(shell.querySelector(".sb-start-picture")).toBeNull();
    expect(document.querySelectorAll(".sb-start-picture")).toHaveLength(0);
  });

  it("paints the route screen with no start picture while every read is pending", async () => {
    vi.useFakeTimers();
    setTransport((command) =>
      command === "record_boot_failure" ? Promise.resolve(null) : never()
    );

    const shell = createShell();
    await flush();

    expect(homeScreen(shell)).not.toBeNull();
    expect(document.querySelectorAll(".sb-start-picture")).toHaveLength(0);
  });
});

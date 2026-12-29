// issue 281 boot state + issue 282 A7 start-failure surface (UI, DOM).
//
// Boot takes longer than 300 ms (a second instance holding the store): the
// shell root says `data-boot="pending"` and shows the start surface; under
// 300 ms nothing changes and the surface comes off again when boot answers.
// A failed start arrives as a rejected `capabilities` probe: the existing
// error screen shows the readable message (never a blank window), a
// retryable failure offers Retry and Retry runs boot again.

import { afterEach, describe, expect, it, vi } from "vitest";

import { SbAppShell } from "./app";
import { t } from "./copy/strings";
import { createFixtureTransport } from "./fixtures/transport";
import { setTransport, type BootFailureDto } from "./ipc";
import { APP_VERSION } from "./version.generated";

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

/** issue 507: an IPC answer that never arrives (the promise stays pending). */
function never<T>(): Promise<T> {
  return new Promise<T>(() => undefined);
}

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  vi.useRealTimers();
});

describe("issue 281 the quiet start hint (data-boot=pending)", () => {
  it("appears only after 300 ms of boot and leaves when boot answers", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    setTransport(async (command, args) => {
      if (command === "capabilities") await gate;
      return fixture(command, args);
    });

    const shell = createShell();
    const hint = (): HTMLElement =>
      shell.querySelector<HTMLElement>(".sb-app-shell__start") as HTMLElement;

    // Before 300 ms: no attribute and no visible hint.
    await vi.advanceTimersByTimeAsync(299);
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(hint().hidden).toBe(true);
    expect(hint().querySelector(".sb-app-shell__start-word")?.textContent).toBe(
      t("app.boot.starting")
    );

    // At 300 ms: the root says pending and the line is visible.
    await vi.advanceTimersByTimeAsync(1);
    expect(shell.getAttribute("data-boot")).toBe("pending");
    expect(hint().hidden).toBe(false);

    // The shell answers: the hint leaves and home is mounted.
    release();
    await flush();
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(hint().hidden).toBe(true);
    expect(shell.querySelector(".sb-screen-home")).not.toBeNull();
    // issue 507/543: the finished boot took its read budget with it — nothing
    // fails later, not even past the whole per-read budget.
    await vi.advanceTimersByTimeAsync(21_000);
    expect(shell.error).toBeNull();
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(shell.getAttribute("data-boot-step")).toBeNull();
  });

  it("shows nothing when boot answers within 300 ms", async () => {
    vi.useFakeTimers();
    setTransport(createFixtureTransport("default"));
    const shell = createShell();
    await flush();
    await vi.advanceTimersByTimeAsync(500);
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(
      shell.querySelector<HTMLElement>(".sb-app-shell__start")?.hidden
    ).toBe(true);
    expect(shell.error).toBeNull();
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
    const errorView = shell.querySelector<HTMLElement>(".sb-app-shell__error");
    expect(errorView?.hidden).toBe(false);
    expect(shell.querySelector(".sb-screen-home")).toBeNull();
    expect(shell.textContent).toContain(t("app.error.title"));
  });

  it("offers Retry for a still-opening store and Retry runs boot again", async () => {
    const fixture = createFixtureTransport("default");
    let capabilitiesCalls = 0;
    setTransport(async (command, args) => {
      if (command === "capabilities") {
        capabilitiesCalls += 1;
        if (capabilitiesCalls === 1) {
          throw {
            message: "the store is still opening — another StatsBiker window may be using it",
            retryable: true
          };
        }
      }
      return fixture(command, args);
    });
    const shell = createShell();
    await flush();

    expect(shell.error?.retryable).toBe(true);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(false);

    click(shell.querySelector(".sb-empty-state__action"));
    await flush();
    expect(capabilitiesCalls).toBe(2);
    expect(shell.error).toBeNull();
    expect(shell.querySelector(".sb-screen-home")).not.toBeNull();
  });

  // PLT-25: the startup-failure state offers `Error reports`; the screen reads
  // the error-report directory without the store (`capabilities` still fails)
  // and opens even while the shell is in its error state.
  it("opens the Error reports screen from the failed-start state without the store", async () => {
    setTransport((command) => {
      if (command === "capabilities") {
        return Promise.reject({ message: "the store could not open", retryable: false });
      }
      if (command === "error_reports") {
        return Promise.resolve({ reports: [] });
      }
      return Promise.reject(new Error("unexpected"));
    });
    const shell = createShell();
    await flush();

    const button = shell.querySelector<HTMLElement>(".sb-app-shell__error-reports");
    expect(button).not.toBeNull();
    expect(button?.hidden).toBe(false);
    expect(button?.textContent).toBe(t("app.error.errorReports"));

    click(button);
    await flush();
    expect(shell.querySelector("sb-screen-error-reports")).not.toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(true);

    // Back from the Error reports screen returns to the failed-start state.
    shell.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true })
    );
    await flush();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(false);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__screen")?.hidden).toBe(true);
  });
});

// issue 507 (F1) / issue 543 (F2): the start can hang on `Starting…`. Each of
// the three start reads (`capabilities` → `athlete_settings` → `setup_state`)
// runs under its own budget: past it the existing error state shows (with
// Retry, and the read that never answered named), and the quiet line comes off
// the root. One read's budget is its own — a slow read does not spend the one
// after it. A boot a newer boot took over leaves the newer one in charge.
describe("issue 507/543 the boot budget ends a start that cannot finish", () => {
  it("fails the boot at the deadline, names the pending read and offers Retry", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    let athleteCalls = 0;
    setTransport(async (command, args) => {
      if (command === "athlete_settings") {
        athleteCalls += 1;
        if (athleteCalls === 1) return never();
      }
      return fixture(command, args);
    });

    const shell = createShell();
    const hint = (): HTMLElement =>
      shell.querySelector<HTMLElement>(".sb-app-shell__start") as HTMLElement;
    await flush();

    // The quiet hint is up and names the read it is waiting on.
    await vi.advanceTimersByTimeAsync(300);
    expect(shell.getAttribute("data-boot")).toBe("pending");
    expect(shell.getAttribute("data-boot-step")).toBe("athlete_settings");
    expect(hint().hidden).toBe(false);

    // Just inside the budget the boot is still waiting silently.
    await vi.advanceTimersByTimeAsync(19_699);
    expect(shell.error).toBeNull();
    expect(hint().hidden).toBe(false);

    // At the budget: the existing error state, the read named, Retry offered.
    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(shell.error?.retryable).toBe(true);
    expect(shell.error?.message).toContain("athlete_settings");
    expect(shell.error?.message).toContain("20000 ms");
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(shell.getAttribute("data-boot-step")).toBeNull();
    expect(hint().hidden).toBe(true);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(false);
    expect(shell.textContent).toContain(t("app.error.title"));
    expect(shell.querySelector(".sb-screen-home")).toBeNull();

    // Retry runs boot() again; this time the read answers and home mounts.
    click(shell.querySelector(".sb-empty-state__action"));
    await flush();
    expect(athleteCalls).toBe(2);
    expect(shell.error).toBeNull();
    expect(shell.querySelector(".sb-screen-home")).not.toBeNull();
  });

  it("fails the boot at the deadline when the last read never answers", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    setTransport(async (command, args) =>
      command === "setup_state" ? never() : fixture(command, args)
    );

    const shell = createShell();
    await flush();
    await vi.advanceTimersByTimeAsync(300);
    expect(shell.getAttribute("data-boot-step")).toBe("setup_state");

    await vi.advanceTimersByTimeAsync(19_700);
    await flush();
    expect(shell.error?.retryable).toBe(true);
    expect(shell.error?.message).toContain("setup_state");
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__start")?.hidden).toBe(true);
    expect(shell.querySelector(".sb-screen-home")).toBeNull();
  });

  // issue 543 (F2): the measured cold start hangs on the FIRST read
  // (`capabilities`), which the old shared 8 000 ms window killed although the
  // read answered. The budget is per read and sits above the 8 000 ms the
  // measurement and below the core's own bound for one read.
  it("counts the budget per read: a slow first read leaves the next read its own", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    setTransport(async (command, args) => {
      if (command === "capabilities") {
        // Slower than the old 8 000 ms window, inside this read's own budget.
        await new Promise<void>((resolve) => setTimeout(resolve, 15_000));
        return fixture(command, args);
      }
      if (command === "athlete_settings") return never();
      return fixture(command, args);
    });

    const shell = createShell();
    await flush();
    await vi.advanceTimersByTimeAsync(300);
    expect(shell.getAttribute("data-boot-step")).toBe("capabilities");

    // Past the old window the boot is still waiting, not failed: the read is
    // inside its own 20 s budget.
    await vi.advanceTimersByTimeAsync(8_000);
    expect(shell.error).toBeNull();
    expect(shell.getAttribute("data-boot")).toBe("pending");
    expect(shell.getAttribute("data-boot-step")).toBe("capabilities");

    // The slow first read answers at 15 s; the next read takes over the hint.
    await vi.advanceTimersByTimeAsync(6_700);
    await flush();
    expect(shell.error).toBeNull();
    expect(shell.getAttribute("data-boot-step")).toBe("athlete_settings");

    // The next read gets its own 20 s, counted from its own start (15 s).
    await vi.advanceTimersByTimeAsync(19_999);
    await flush();
    expect(shell.error).toBeNull();
    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(shell.error?.retryable).toBe(true);
    expect(shell.error?.message).toContain("athlete_settings");
    expect(shell.error?.message).toContain("20000 ms");
    expect(shell.querySelector(".sb-screen-home")).toBeNull();
  });

  // issue 543 (F2): a first read that truly never answers still ends in the
  // error state naming it, with Retry, exactly as issue 507 asked.
  it("still fails a first read that never answers, named, with Retry", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    let capabilitiesCalls = 0;
    setTransport(async (command, args) => {
      if (command === "capabilities") {
        capabilitiesCalls += 1;
        if (capabilitiesCalls === 1) return never();
      }
      return fixture(command, args);
    });

    const shell = createShell();
    await flush();
    await vi.advanceTimersByTimeAsync(300);
    expect(shell.getAttribute("data-boot-step")).toBe("capabilities");

    await vi.advanceTimersByTimeAsync(19_700);
    await flush();
    expect(shell.error?.retryable).toBe(true);
    expect(shell.error?.message).toContain("capabilities");
    expect(shell.error?.message).toContain("20000 ms");
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__start")?.hidden).toBe(true);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(false);
    expect(shell.querySelector(".sb-screen-home")).toBeNull();

    click(shell.querySelector(".sb-empty-state__action"));
    await flush();
    expect(capabilitiesCalls).toBe(2);
    expect(shell.error).toBeNull();
    expect(shell.querySelector(".sb-screen-home")).not.toBeNull();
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
      if (command === "capabilities" && capabilitiesCalls === 0) {
        capabilitiesCalls += 1;
        await gate;
      }
      return fixture(command, args);
    });

    const shell = createShell();
    await vi.advanceTimersByTimeAsync(300);
    expect(shell.getAttribute("data-boot")).toBe("pending");
    expect(shell.getAttribute("data-boot-step")).toBe("capabilities");

    // A newer boot takes over: it clears the hint, finishes and mounts home.
    void shell.boot();
    await flush();
    expect(capabilitiesCalls).toBe(1);
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(shell.error).toBeNull();
    expect(shell.querySelector(".sb-screen-home")).not.toBeNull();

    // The superseded boot answering late changes nothing, and its deadline
    // never fires: the newer boot stays in charge, not an error.
    release();
    await flush();
    await vi.advanceTimersByTimeAsync(21_000);
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(shell.error).toBeNull();
    expect(shell.querySelector(".sb-screen-home")).not.toBeNull();
  });
});

// issue 508 (F1.1): the start surface replaces the silent hint line — the brand
// plate (the app icon master, byte-identical copy under src/assets), the app
// name and the `Starting…` line with the shared ring. It stays behind the same
// 300 ms gate, sits in the shell's flow beside the error view (never an
// overlay), and before the boot answers the wide composition mounts no
// LaptopShell (no rail, no route title) — the shell mounts it past `#booted`.
describe("issue 508 the start surface (brand plate, name, Starting…)", () => {
  it("composes the plate, the app name and the shared ring line, nothing interactive", async () => {
    vi.useFakeTimers();
    setTransport((command) =>
      command === "capabilities" ? never() : Promise.reject(new Error("unexpected"))
    );
    const shell = createShell();
    await flush();

    const start = shell.querySelector<HTMLElement>(".sb-app-shell__start") as HTMLElement;
    expect(start.hidden).toBe(true);
    await vi.advanceTimersByTimeAsync(300);
    expect(start.hidden).toBe(false);

    const children = [...start.children];
    expect(children.map((child) => child.className)).toEqual([
      "sb-app-shell__start-logo",
      "sb-app-shell__start-name",
      "sb-app-shell__start-status"
    ]);

    const logo = children[0] as HTMLImageElement;
    expect(logo.tagName).toBe("IMG");
    expect(logo.getAttribute("alt")).toBe("");
    expect(logo.getAttribute("src")).toContain("start-logo");

    expect(children[1]?.textContent).toBe(t("app.name"));

    const status = children[2] as HTMLElement;
    expect(status.getAttribute("role")).toBe("status");
    const ring = status.querySelector<HTMLElement>(".sb-spinner");
    expect(ring?.getAttribute("aria-hidden")).toBe("true");
    expect(ring?.classList.contains("sb-app-shell__start-ring")).toBe(true);
    expect(status.querySelector(".sb-app-shell__start-word")?.textContent).toBe(
      t("app.boot.starting")
    );

    // No role and no focus stop on the surface itself; nothing to press.
    expect(start.getAttribute("role")).toBeNull();
    expect(start.getAttribute("tabindex")).toBeNull();
    expect(start.querySelector("button, a, input, select, [tabindex]")).toBeNull();
  });

  it("leaves the surface when boot starts over and never holds the error state", async () => {
    vi.useFakeTimers();
    const fixture = createFixtureTransport("default");
    setTransport(async (command, args) =>
      command === "athlete_settings" ? never() : fixture(command, args)
    );
    const shell = createShell();
    await flush();
    await vi.advanceTimersByTimeAsync(300);
    const start = shell.querySelector<HTMLElement>(".sb-app-shell__start") as HTMLElement;
    expect(start.hidden).toBe(false);

    // issue 507/543 budget: the error view takes the stage, the surface is hidden.
    await vi.advanceTimersByTimeAsync(19_700);
    await flush();
    expect(shell.error).not.toBeNull();
    expect(start.hidden).toBe(true);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(false);
    // A flow sibling of the error view — the error is never inside the surface.
    expect(shell.querySelector(".sb-app-shell__start .sb-app-shell__error")).toBeNull();
  });

  it("mounts no LaptopShell on wide while the boot is pending, then mounts it as before", async () => {
    vi.useFakeTimers();
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    try {
      const fixture = createFixtureTransport("default");
      let release!: () => void;
      const gate = new Promise<void>((resolve) => {
        release = resolve;
      });
      setTransport(async (command, args) => {
        if (command === "capabilities") await gate;
        return fixture(command, args);
      });

      const shell = createShell();
      await vi.advanceTimersByTimeAsync(300);
      const start = shell.querySelector<HTMLElement>(".sb-app-shell__start") as HTMLElement;
      expect(start.hidden).toBe(false);
      expect(shell.querySelector("sb-laptop-shell")).toBeNull();
      expect(shell.querySelector("sb-nav-rail")).toBeNull();
      expect(shell.querySelector("sb-screen-header")).toBeNull();

      release();
      await flush(30);
      expect(start.hidden).toBe(true);
      expect(shell.querySelector("sb-laptop-shell")).not.toBeNull();
      expect(shell.querySelector("sb-laptop-shell sb-screen-header h1")?.textContent).toBe(
        "Workouts"
      );
    } finally {
      (window as unknown as { innerWidth: number }).innerWidth = 1024;
    }
  });

  it("keeps the wide failed-start state out of the LaptopShell (no rail, no route title)", async () => {
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    try {
      setTransport((command) =>
        command === "capabilities"
          ? Promise.reject({ message: "the store could not open", retryable: false })
          : Promise.reject(new Error("unexpected"))
      );
      const shell = createShell();
      await flush(30);

      expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(false);
      expect(shell.querySelector<HTMLElement>(".sb-app-shell__start")?.hidden).toBe(true);
      expect(shell.querySelector("sb-laptop-shell")).toBeNull();
      expect(shell.querySelector("sb-nav-rail")).toBeNull();
      expect(shell.querySelector("sb-screen-header")).toBeNull();
    } finally {
      (window as unknown as { innerWidth: number }).innerWidth = 1024;
    }
  });
});

// PLT-25, DSN-09: a boot that lands in the error state (the per-read deadline
// or a failed start read) leaves one error report — the pending read, action,
// route, version, time and the boot phase trail — so the Error reports screen
// and the diagnostics export carry the failed launch the empty state promised.
// A normal cold start writes nothing, and a broken report directory never
// changes the error state on screen.
describe("PLT-25 a failed start is recorded as one error report", () => {
  interface RecordedCall {
    readonly command: string;
    readonly args: Record<string, unknown> | undefined;
  }

  it("records the deadline failure with the pending read and the phase marks", async () => {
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
    await vi.advanceTimersByTimeAsync(300);
    await vi.advanceTimersByTimeAsync(19_700);
    await flush();

    const recorded = calls.filter((call) => call.command === "record_boot_failure");
    expect(recorded).toHaveLength(1);
    const failure = recorded[0]?.args?.failure as BootFailureDto;
    expect(failure.action).toBe("athlete_settings");
    expect(failure.route).toBe("home");
    expect(failure.message).toContain("athlete_settings did not answer");
    expect(failure.version).toBe(APP_VERSION);
    expect(failure.time).toMatch(/^\d{4}-\d{2}-\d{2}T/);
    expect(failure.phases.map((phase) => phase.name)).toEqual([
      "js-boot-entry",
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

    // The Details block carries the same phase lines as the report.
    click(shell.querySelector(".sb-app-shell__details-toggle"));
    const text = shell.querySelector(".sb-app-shell__details-text")?.textContent ?? "";
    expect(text).toContain(`${t("app.error.detailPhases")}:`);
    expect(text).toContain("  js-boot-entry: ");
    expect(text).toContain("  athlete_settings asked: ");
    expect(text).toContain("  deadline-fired: ");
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
    expect(failure.phases.map((phase) => phase.name)).toEqual([
      "js-boot-entry",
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
    expect(shell.querySelector(".sb-screen-home")).not.toBeNull();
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
    expect(shell.querySelector(".sb-screen-home")).not.toBeNull();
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
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error")?.hidden).toBe(false);
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__error-reports")?.hidden).toBe(false);
  });
});

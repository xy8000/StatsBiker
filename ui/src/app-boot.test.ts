// issue 281 boot state + issue 282 A7 start-failure surface (UI, DOM).
//
// Boot takes longer than 300 ms (a second instance holding the store): the
// shell root says `data-boot="pending"` and shows one quiet line; under
// 300 ms nothing changes and the hint comes off again when boot answers.
// A failed start arrives as a rejected `capabilities` probe: the existing
// error screen shows the readable message (never a blank window), a
// retryable failure offers Retry and Retry runs boot again.

import { afterEach, describe, expect, it, vi } from "vitest";

import { SbAppShell } from "./app";
import { t } from "./copy/strings";
import { createFixtureTransport } from "./fixtures/transport";
import { setTransport } from "./ipc";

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
      shell.querySelector<HTMLElement>(".sb-app-shell__boot-hint") as HTMLElement;

    // Before 300 ms: no attribute and no visible hint.
    await vi.advanceTimersByTimeAsync(299);
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(hint().hidden).toBe(true);
    expect(hint().textContent).toBe(t("app.boot.starting"));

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
    // issue 507: the finished boot took its deadline with it — nothing fails later.
    await vi.advanceTimersByTimeAsync(9_000);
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
      shell.querySelector<HTMLElement>(".sb-app-shell__boot-hint")?.hidden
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

// issue 507 (F1): the start can hang on `Starting…`. The three start reads
// (`capabilities` → `athlete_settings` → `setup_state`) run under one boot
// deadline: past it the existing error state shows (with Retry, and the read
// that never answered named), and the quiet line comes off the root. A boot a
// newer boot took over leaves the newer one in charge.
describe("issue 507 the boot deadline ends a start that cannot finish", () => {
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
      shell.querySelector<HTMLElement>(".sb-app-shell__boot-hint") as HTMLElement;
    await flush();

    // The quiet hint is up and names the read it is waiting on.
    await vi.advanceTimersByTimeAsync(300);
    expect(shell.getAttribute("data-boot")).toBe("pending");
    expect(shell.getAttribute("data-boot-step")).toBe("athlete_settings");
    expect(hint().hidden).toBe(false);

    // Just inside the deadline the boot is still waiting silently.
    await vi.advanceTimersByTimeAsync(7_699);
    expect(shell.error).toBeNull();
    expect(hint().hidden).toBe(false);

    // At the deadline: the existing error state, the read named, Retry offered.
    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(shell.error?.retryable).toBe(true);
    expect(shell.error?.message).toContain("athlete_settings");
    expect(shell.error?.message).toContain("8000 ms");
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

    await vi.advanceTimersByTimeAsync(7_700);
    await flush();
    expect(shell.error?.retryable).toBe(true);
    expect(shell.error?.message).toContain("setup_state");
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(shell.querySelector<HTMLElement>(".sb-app-shell__boot-hint")?.hidden).toBe(true);
    expect(shell.querySelector(".sb-screen-home")).toBeNull();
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
    await vi.advanceTimersByTimeAsync(9_000);
    expect(shell.getAttribute("data-boot")).toBeNull();
    expect(shell.error).toBeNull();
    expect(shell.querySelector(".sb-screen-home")).not.toBeNull();
  });
});

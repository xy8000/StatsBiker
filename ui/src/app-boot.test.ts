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

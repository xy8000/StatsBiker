// The live notification's tap route (issue 699): a cold start from the
// notification opens the Ride screen once the boot reads settled, a warm tap
// dispatches `sb-open-ride` and navigates there, and a shell with no pending
// tap keeps its painted route.

import { afterEach, describe, expect, it } from "vitest";
import { SbAppShell } from "./app";
import { createFixtureTransport } from "./fixtures/transport";
import { setBackBridge, setRideOpenBridge, setTransport } from "./ipc";

const flush = async (turns = 24): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function createShell(): SbAppShell {
  const shell = document.createElement("sb-app-shell") as SbAppShell;
  document.body.appendChild(shell);
  return shell;
}

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  setBackBridge(null);
  setRideOpenBridge(null);
});

describe("live notification tap (issue 699)", () => {
  it("opens the Ride screen on a cold start from the notification", async () => {
    setTransport(createFixtureTransport("default"));
    setRideOpenBridge(() => true);
    const shell = createShell();
    await flush();
    expect(shell.route).toBe("workout");
  });

  it("keeps the painted route when no tap is pending", async () => {
    setTransport(createFixtureTransport("default"));
    setRideOpenBridge(() => false);
    const shell = createShell();
    await flush();
    expect(shell.route).toBe("home");
  });

  it("navigates to the Ride screen on a warm sb-open-ride event", async () => {
    setTransport(createFixtureTransport("default"));
    setRideOpenBridge(() => false);
    const shell = createShell();
    await flush();
    expect(shell.route).toBe("home");
    window.dispatchEvent(new Event("sb-open-ride"));
    expect(shell.route).toBe("workout");
  });
});

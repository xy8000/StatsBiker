// Fixture transport tests (UI-06): it answers every wrapper of ipc.ts from the
// JSON fixtures, rejects a command it has no fixture for with an ErrorDto,
// hands out fresh copies, refuses an unknown fixture set — and is never the
// default transport.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import {
  FIXTURE_SETS,
  createFixtureTransport,
  isFixtureSetName
} from "./transport";
import { capabilities, setTransport, type CapabilitiesDto, type HomeDto, type PairedDto, type SessionStateDto } from "../ipc";

/** The Tauri command names ipc.ts wraps: every `invoke<Dto>("command"` call. */
function wrappedCommands(): string[] {
  const source = readFileSync(resolve(process.cwd(), "src/ipc.ts"), "utf8");
  const commands: string[] = [];
  for (const match of source.matchAll(/invoke<[^>()]+>\(\s*"([a-z_]+)"/g)) {
    if (match[1]) commands.push(match[1]);
  }
  return commands;
}

afterEach(() => {
  setTransport(null);
});

describe("fixture transport", () => {
  it("names the available fixture sets", () => {
    expect(FIXTURE_SETS).toEqual(["default"]);
    expect(isFixtureSetName("default")).toBe(true);
    expect(isFixtureSetName("nope")).toBe(false);
  });

  it("answers every wrapper in ipc.ts from the JSON fixtures", async () => {
    const commands = wrappedCommands();
    expect(commands).toEqual(["capabilities", "home_state", "pair_trainer", "session_state"]);

    const transport = createFixtureTransport("default");
    for (const command of commands) {
      const value = await transport(command);
      expect(value, command).toBeDefined();
    }
  });

  it("returns the DTO shapes the screens read", async () => {
    const transport = createFixtureTransport("default");

    const caps = (await transport("capabilities")) as CapabilitiesDto;
    expect(caps.platform).toBe("linux");
    expect(typeof caps.ble).toBe("boolean");

    const home = (await transport("home_state")) as HomeDto;
    expect(home.preselectedId).toBe(home.plannedToday[0]?.workoutId);
    expect(home.devices.length).toBeGreaterThan(0);
    expect(home.devices.every((device) => device.ready)).toBe(true);

    const paired = (await transport("pair_trainer", { timeoutMs: 1500 })) as PairedDto;
    expect(paired.deviceId).not.toBe("");
    expect(paired.control).toBe(true);

    const session = (await transport("session_state")) as SessionStateDto;
    expect(session.state).toBe("running");
    expect(session.plan?.workoutId).toBe(session.workoutId);
    expect(session.blockCount).toBeGreaterThan(0);
  });

  it("rejects a command without a fixture as a non-retryable ErrorDto", async () => {
    const transport = createFixtureTransport("default");
    await expect(transport("ride_summary")).rejects.toEqual({
      message: "no fixture for command: ride_summary",
      retryable: false
    });
  });

  it("hands out a fresh copy so a screen cannot poison the next poll", async () => {
    const transport = createFixtureTransport("default");
    const first = (await transport("session_state")) as SessionStateDto;
    first.state = "idle";
    const second = (await transport("session_state")) as SessionStateDto;
    expect(second.state).toBe("running");
  });

  it("refuses an unknown fixture set", () => {
    expect(() => createFixtureTransport("nope")).toThrow(/unknown fixture: nope/);
  });

  it("is never the default transport", async () => {
    createFixtureTransport("default");
    await expect(capabilities()).rejects.toEqual({
      message: "not running inside the shell",
      retryable: false
    });
  });
});

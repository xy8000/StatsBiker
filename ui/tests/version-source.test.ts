// Single version source (release card): the app version lives in ONE place —
// `[workspace.package] version` in the root Cargo.toml — and every consumer is
// derived from it. This test pins the wiring so a second literal cannot creep
// back in:
//
//   - ui/src/version.generated.ts, which the shell footer renders, equals it;
//   - apps/laptop/src-tauri/tauri.conf.json carries no `version` of its own,
//     so Tauri's package_info.version falls back to the Cargo.toml version
//     ("If removed the version number from Cargo.toml is used" — tauri-utils
//     Config::version);
//   - ui/package.json carries no `version` either (the UI is not a package).
//
// Outside ui/src/, so the token lint does not scan it (fixtures rule).

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { APP_VERSION } from "../src/version.generated";

const repoRoot = resolve(process.cwd(), "..");
const read = (relativePath: string): string => readFileSync(resolve(repoRoot, relativePath), "utf8");

/** [workspace.package] version from the root Cargo.toml. */
function cargoWorkspaceVersion(): string {
  const section = read("Cargo.toml").split("[workspace.package]")[1] ?? "";
  const match = /^version\s*=\s*"([^"]+)"/m.exec(section);
  if (match?.[1] === undefined) throw new Error("Cargo.toml has no [workspace.package] version");
  return match[1];
}

describe("one version source (root Cargo.toml)", () => {
  it("is a strict MAJOR.MINOR.PATCH version", () => {
    expect(cargoWorkspaceVersion()).toMatch(/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/);
  });

  it("is what the UI exports and the shell footer renders", () => {
    const version = cargoWorkspaceVersion();
    expect(APP_VERSION).toBe(version);
    expect(read("ui/src/version.generated.ts")).toContain(
      `export const APP_VERSION = "${version}";`
    );
  });

  it("is what the laptop shell inherits from its Cargo manifest", () => {
    expect(read("apps/laptop/src-tauri/Cargo.toml")).toContain("version.workspace = true");
  });

  it("is the only version the Tauri config names (no version key of its own)", () => {
    const tauriConf = JSON.parse(read("apps/laptop/src-tauri/tauri.conf.json")) as Record<
      string,
      unknown
    >;
    expect(tauriConf).not.toHaveProperty("version");
    expect(tauriConf.productName).toBe("StatsBiker");
  });

  it("is not repeated in the UI package manifest", () => {
    const packageJson = JSON.parse(read("ui/package.json")) as Record<string, unknown>;
    expect(packageJson).not.toHaveProperty("version");
  });
});

// String catalogue tests (UI-03): one English catalogue grouped by screen and
// component, a t() lookup, no duplicate keys (PLT-19, NFR-57).

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { catalogueKeys, strings, t, type StringKey } from "./strings";

const sourcePath = resolve(process.cwd(), "src/copy/strings.ts");
const source = readFileSync(sourcePath, "utf8");

/**
 * Scan the catalogue source for a key repeated inside one object group. A
 * duplicate in a JS object literal silently keeps the last value, so the
 * runtime object cannot show it — the source check makes the rule explicit.
 */
function duplicateSiblingKeys(text: string): string[] {
  const errors: string[] = [];
  const lines = text.split("\n");
  let inCatalogue = false;
  const scopes: Array<{ childIndent: number; keys: Set<string> }> = [];

  for (const raw of lines) {
    const line = raw.replace(/\/\/.*$/, "");
    if (!inCatalogue) {
      if (line.includes("export const strings = {")) {
        inCatalogue = true;
        scopes.push({ childIndent: 2, keys: new Set<string>() });
      }
      continue;
    }
    const trimmed = line.trim();
    if (!trimmed) continue;
    const indent = raw.length - raw.trimStart().length;
    if (trimmed.startsWith("}")) {
      scopes.pop();
      continue;
    }
    const match = /^([A-Za-z0-9_]+):(.*)$/.exec(trimmed);
    if (!match) continue;
    const key = match[1] ?? "";
    const rest = (match[2] ?? "").trim();
    // A key belongs to the innermost open group whose children sit at its indent.
    const scope = scopes[scopes.length - 1];
    if (!scope || scope.childIndent !== indent) continue;
    if (scope.keys.has(key)) errors.push(`duplicate key: ${key}`);
    scope.keys.add(key);
    if (rest.startsWith("{")) {
      scopes.push({ childIndent: indent + 2, keys: new Set<string>() });
    }
  }
  return errors;
}

describe("string catalogue", () => {
  it("has no duplicate keys in any group", () => {
    expect(duplicateSiblingKeys(source)).toEqual([]);
  });

  it("detects a planted duplicate key", () => {
    const planted = [
      "export const strings = {",
      "  common: {",
      '    done: "Done",',
      '    done: "Fertig",',
      "  }",
      "};"
    ].join("\n");
    expect(duplicateSiblingKeys(planted)).toEqual(["duplicate key: done"]);
  });

  it("has unique dotted paths and no empty values", () => {
    const keys = catalogueKeys();
    expect(keys.length).toBeGreaterThan(0);
    expect(new Set(keys).size).toBe(keys.length);
    for (const key of keys) {
      expect(t(key).trim().length, key).toBeGreaterThan(0);
    }
  });

  it("is grouped by component and screen", () => {
    expect(strings.components.buttonPrimary.label).toBe("Save");
    expect(strings.screens.home.startWorkout).toBe("Start workout");
    expect(catalogueKeys()).toContain("components.buttonPrimary.label");
    expect(catalogueKeys()).toContain("screens.home.startWorkout");
  });

  it("looks a key up through t() and fails loudly on unknown or group keys", () => {
    expect(t("common.notAvailable")).toBe("N.A.");
    expect(t("screens.preRideCheck.go")).toBe("GO");
    expect(() => t("screens.home.nope" as StringKey)).toThrow(/unknown string key/);
    expect(() => t("screens.home" as StringKey)).toThrow(/group, not a string/);
  });

  it("keeps the start-error body platform-neutral (no desktop wording)", () => {
    expect(t("app.error.body")).not.toMatch(/desktop/i);
    expect(t("app.error.body")).toContain("app bridge");
  });

  it("states the error reports empty state in the terms the capturers write", () => {
    const body = t("screens.errorReports.empty.body");
    expect(body).toContain("launch");
    expect(body).toContain("crash");
    expect(body).toContain("failed start");
    expect(body).not.toContain("died");
  });

  // Issue 418: the delete confirmations state the consequence, they never send
  // the athlete off to export first — no key of the catalogue carries that
  // instruction any more, and the three delete bodies say what is deleted.
  it("carries no delete confirmation that tells the athlete to export first", () => {
    for (const key of catalogueKeys()) {
      expect(t(key).toLowerCase(), key).not.toContain("export in the ride detail first");
      expect(t(key).toLowerCase(), key).not.toContain("export first");
    }
    expect(t("screens.history.delete.body")).toBe("Deletes this ride and its samples on this device.");
    expect(t("screens.rideDetail.delete.body")).toBe(
      "Deletes this ride and its samples on this device."
    );
    // Q48 = c: the one opt-in wording both single-ride dialogs ask with.
    expect(t("screens.history.delete.remoteOption")).toBe("Also delete in Intervals.icu");
    expect(t("screens.rideDetail.delete.remoteOption")).toBe("Also delete in Intervals.icu");
  });
});

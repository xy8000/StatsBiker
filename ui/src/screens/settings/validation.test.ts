// Settings input validation and bounds (pure move from
// `screens/Settings.test.ts`: the assertions are unchanged).

import { describe, expect, it } from "vitest";
import {
  ATHLETE_NAME_MAX_CHARS,
  FTP_MAX_W,
  FTP_MIN_W,
  FTP_STEP_W,
  athleteNameValid,
  parseFtpW,
  wholeNumber
} from "./validation";

describe("settings validation — FTP bounds, whole watts and the athlete name", () => {
  it("pins the FTP bounds and parses a whole watt inside them", () => {
    expect(FTP_MIN_W).toBe(150);
    expect(FTP_MAX_W).toBe(400);
    expect(FTP_STEP_W).toBe(5);
    expect(parseFtpW("200")).toBe(200);
    expect(parseFtpW(" 150 ")).toBe(150);
    expect(parseFtpW("300")).toBe(300);
    expect(parseFtpW("400")).toBe(400);
    expect(parseFtpW("149")).toBeNull();
    expect(parseFtpW("401")).toBeNull();
    expect(parseFtpW("200.5")).toBeNull();
    expect(parseFtpW("")).toBeNull();
    expect(parseFtpW("abc")).toBeNull();
  });
  it("rejects a non-numeric FTP parse", () => {
    expect(parseFtpW("abc")).toBeNull();
    expect(parseFtpW("200.5")).toBeNull();
    expect(parseFtpW("200")).toBe(200);
  });

  it("limits the athlete name to 40 characters and refuses control characters", () => {
    expect(ATHLETE_NAME_MAX_CHARS).toBe(40);
    expect(athleteNameValid("")).toBe(true);
    expect(athleteNameValid("  Ada Lovelace  ")).toBe(true);
    expect(athleteNameValid("a".repeat(ATHLETE_NAME_MAX_CHARS))).toBe(true);
    expect(athleteNameValid("a".repeat(ATHLETE_NAME_MAX_CHARS + 1))).toBe(false);
    expect(athleteNameValid("Ada\nLovelace")).toBe(false);
    expect(athleteNameValid("Ada\tLovelace")).toBe(false);
  });

  it("reads a digits-only entry as a whole number", () => {
    expect(wholeNumber(" 12 ")).toBe(12);
    expect(wholeNumber("0")).toBe(0);
    expect(wholeNumber("")).toBeNull();
    expect(wholeNumber("1.5")).toBeNull();
    expect(wholeNumber("abc")).toBeNull();
  });
});

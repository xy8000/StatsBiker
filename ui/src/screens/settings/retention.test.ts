// The Settings retention-dialog copy helpers (pure move from
// `screens/Settings.test.ts`: the assertions are unchanged).

import { describe, expect, it } from "vitest";
import {
  RETENTION_POLICIES,
  retentionConsequence,
  retentionDialogBody,
  retentionDialogPrimary,
  retentionDialogTitle,
  retentionPolicyCaption,
  retentionPolicyLabel
} from "./retention";

describe("settings retention copy", () => {
  it("labels the three retention policies, the consequence and the confirmation", () => {
    expect(RETENTION_POLICIES).toEqual(["keepForever", "months12", "months6"]);
    expect(retentionPolicyLabel("keepForever")).toBe("Keep raw forever");
    expect(retentionPolicyLabel("months12")).toBe("12 months");
    expect(retentionPolicyLabel("months6")).toBe("6 months");
    expect(retentionPolicyCaption("keepForever")).toBe("The default. Nothing is ever deleted.");
    expect(retentionPolicyCaption("months12")).toBe("Keeps the last 12 months of raw rides.");
    expect(retentionPolicyCaption("months6")).toBe("Keeps the last 6 months of raw rides.");
    expect(retentionConsequence("keepForever", 0)).toBe("0 rides · nothing to delete");
    expect(retentionConsequence("months12", 2)).toBe("2 rides older than 12 months");
    expect(retentionConsequence("months12", 1)).toBe("1 ride older than 12 months");
    expect(retentionConsequence("months6", 1)).toBe("1 ride older than 6 months");
    expect(retentionConsequence("months6", -3)).toBe("0 rides older than 6 months");
    expect(retentionConsequence("months12", Number.NaN)).toBe("0 rides older than 12 months");
    expect(retentionDialogTitle(0)).toBe("Delete 0 rides?");
    expect(retentionDialogTitle(1)).toBe("Delete 1 ride?");
    expect(retentionDialogTitle(30)).toBe("Delete 30 rides?");
    expect(retentionDialogPrimary(1)).toBe("Delete 1 ride");
    expect(retentionDialogPrimary(30)).toBe("Delete 30 rides");
    // Issue 418: the confirmation's consequence line, composed from count,
    // ride pair and policy window.
    expect(retentionDialogBody("months12", 2)).toBe(
      "Deletes the 2 rides older than 12 months on this device."
    );
    expect(retentionDialogBody("months12", 1)).toBe(
      "Deletes the 1 ride older than 12 months on this device."
    );
    expect(retentionDialogBody("months6", 7)).toBe(
      "Deletes the 7 rides older than 6 months on this device."
    );
    expect(retentionDialogBody("months6", -3)).toBe(
      "Deletes the 0 rides older than 6 months on this device."
    );
    expect(retentionDialogBody("keepForever", Number.NaN)).toBe(
      "Deletes the 0 rides older than 12 months on this device."
    );
  });
});

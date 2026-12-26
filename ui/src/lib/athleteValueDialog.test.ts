// <sb-athlete-value-dialog> DOM tests (UI-49, v0.4 implementation plan order
// 50; SYNC-15, NFR-45): the proposal dialog composes the contract DialogShell
// / DialogForm around the overline (`INTERVALS.ICU · PROPOSED VALUE`), the
// proposed value as the big figure, the meta line (source, fetched, updated),
// the conflict statement with both values when the status carries a conflict
// (NFR-45 — the local value stays until the athlete accepts) and the accept
// note. `Accept` / `Decline` bubble `ATHLETE_VALUE_ACTIONS.accept` /
// `.decline`, the close control and Escape `.close`; the failure line stays
// under the note while the dialog is open; `busy` disables the primary.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import type { AthleteValuesDto } from "../ipc";
import {
  ATHLETE_VALUE_ACTIONS,
  AthleteValueDialog,
  conflictLocalText,
  conflictNewerText,
  conflictRemoteText,
  conflictWinnerText,
  proposalMetaText,
  proposalOverline
} from "./athleteValueDialog";

const flush = async (turns = 8): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

const pad2 = (value: number): string => String(value).padStart(2, "0");

function clockOf(epochMs: number): string {
  const date = new Date(epochMs);
  return `${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): AthleteValueDialog {
  const el = document.createElement("sb-athlete-value-dialog") as AthleteValueDialog;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

function listen(el: Element): ActionDetail[] {
  const events: ActionDetail[] = [];
  el.addEventListener("sb-action", (event) => {
    events.push((event as CustomEvent<ActionDetail>).detail);
  });
  return events;
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function values(overrides: Partial<AthleteValuesDto> = {}): AthleteValuesDto {
  return {
    destination: "intervals",
    direction: "download",
    switchOn: true,
    localFtpW: 250,
    record: { destination: "intervals", ftpW: 250, source: "local", atEpochMs: 1797444000000 },
    proposal: {
      destination: "intervals",
      valueW: 270,
      source: "intervals",
      fetchedAtEpochMs: 1797445300000,
      currentLocalW: 250,
      remoteUpdatedAtEpochMs: 1797444900000
    },
    conflict: {
      localFtpW: 250,
      localSource: "local",
      localAtEpochMs: 1797444000000,
      remoteFtpW: 270,
      remoteAtEpochMs: 1797444900000,
      newer: "remote",
      winner: "local"
    },
    ...overrides
  };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("athlete-value dialog helpers", () => {
  it("builds the overline from the destination's display name", () => {
    expect(proposalOverline("intervals")).toBe("Intervals.icu · Proposed value");
    expect(proposalOverline("strava")).toBe("Strava · Proposed value");
  });

  it("builds the meta line from the source and the instants", () => {
    const proposal = values().proposal;
    expect(proposalMetaText(proposal)).toBe(
      `Source Intervals.icu · fetched ${clockOf(1797445300000)} · updated ${clockOf(1797444900000)}`
    );
    // No remote instant: the `updated` part drops out.
    expect(proposalMetaText({ ...proposal!, remoteUpdatedAtEpochMs: null })).toBe(
      `Source Intervals.icu · fetched ${clockOf(1797445300000)}`
    );
    expect(proposalMetaText(null)).toBe("");
  });

  it("prints both conflict sides with their instants", () => {
    const conflict = values().conflict!;
    expect(conflictLocalText(conflict)).toBe(`250 W · Local · ${clockOf(1797444000000)}`);
    expect(conflictRemoteText(conflict)).toBe(`270 W · updated ${clockOf(1797444900000)}`);
    // An undated remote: no clock word.
    expect(conflictRemoteText({ ...conflict, remoteAtEpochMs: null })).toBe("270 W");
    // The default 200 W stands on the local side: the source word `Default`.
    expect(
      conflictLocalText({ ...conflict, localFtpW: 200, localSource: "default", localAtEpochMs: null })
    ).toBe("200 W · Default");
  });

  it("words the newer instant and the winner", () => {
    expect(conflictNewerText("local")).toBe(t("screens.sync.athleteValues.dialog.newerLocal"));
    expect(conflictNewerText("remote")).toBe(t("screens.sync.athleteValues.dialog.newerRemote"));
    expect(conflictNewerText("same")).toBe(t("screens.sync.athleteValues.dialog.newerSame"));
    expect(conflictNewerText("mystery")).toBe(t("screens.sync.athleteValues.dialog.newerUnknown"));
    expect(conflictWinnerText("local")).toBe(t("screens.sync.athleteValues.dialog.winnerLocal"));
    expect(conflictWinnerText("remote")).toBe(t("screens.sync.athleteValues.dialog.winnerRemote"));
    expect(conflictWinnerText("mystery")).toBe(t("screens.sync.athleteValues.dialog.winnerLocal"));
  });
});

describe("athlete-value dialog composition", () => {
  it("renders the proposal, its meta line, the conflict statement and the note", async () => {
    const el = create({ busy: false, failure: "" });
    el.setValues(values());
    await flush();

    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.sync.athleteValues.dialog.title")
    );
    expect(el.querySelector("sb-section-label")?.textContent?.toUpperCase()).toBe(
      "INTERVALS.ICU · PROPOSED VALUE"
    );
    expect(el.querySelector(".sb-athlete-value-dialog__value")?.textContent).toBe("270 W");
    expect(el.querySelector(".sb-athlete-value-dialog__meta")?.textContent).toContain(
      `fetched ${clockOf(1797445300000)}`
    );

    const conflict = el.querySelector<HTMLElement>(".sb-athlete-value-dialog__conflict");
    expect(conflict?.hidden).toBe(false);
    const sides = [...(conflict?.querySelectorAll(".sb-athlete-value-dialog__side-label") ?? [])].map(
      (node) => node.textContent
    );
    expect(sides).toEqual([
      t("screens.sync.athleteValues.dialog.localSide"),
      t("screens.sync.athleteValues.dialog.remoteSide")
    ]);
    const statements = [
      ...(conflict?.querySelectorAll(".sb-athlete-value-dialog__statement") ?? [])
    ].map((node) => node.textContent);
    expect(statements).toEqual([
      t("screens.sync.athleteValues.dialog.newerRemote"),
      t("screens.sync.athleteValues.dialog.winnerLocal")
    ]);

    const note = el.querySelector<HTMLElement>(".sb-athlete-value-dialog__note");
    expect(note?.hidden).toBe(false);
    expect(note?.textContent).toBe(t("screens.sync.athleteValues.dialog.acceptNote"));
    expect(el.querySelector<HTMLElement>(".sb-athlete-value-dialog__failure")?.hidden).toBe(true);
    expect(el.querySelector("sb-button-primary")?.textContent).toBe(
      t("screens.sync.athleteValues.dialog.accept")
    );
    expect(el.querySelector("sb-button-secondary")?.textContent).toBe(
      t("screens.sync.athleteValues.dialog.decline")
    );
  });

  it("hides the conflict block when the status carries no conflict", async () => {
    const el = create();
    el.setValues(values({ conflict: null }));
    await flush();

    const conflict = el.querySelector<HTMLElement>(".sb-athlete-value-dialog__conflict");
    expect(conflict?.hidden).toBe(true);
    expect(el.querySelector(".sb-athlete-value-dialog__value")?.textContent).toBe("270 W");
  });

  it("hides everything value-shaped when no record is fed", async () => {
    const el = create();
    el.setValues(null);
    await flush();

    expect(el.querySelector(".sb-athlete-value-dialog__value")?.textContent).toBe("");
    expect(el.querySelector(".sb-athlete-value-dialog__meta")?.textContent).toBe("");
    expect(el.querySelector<HTMLElement>(".sb-athlete-value-dialog__conflict")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-athlete-value-dialog__note")?.hidden).toBe(true);
  });

  it("bubbles accept, decline and close and nothing else", async () => {
    const el = create();
    el.setValues(values());
    await flush();
    const events = listen(el);

    click(el.querySelector("sb-button-primary"));
    click(el.querySelector("sb-button-secondary"));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();

    expect(events.map((event) => event.name)).toEqual([
      ATHLETE_VALUE_ACTIONS.accept,
      ATHLETE_VALUE_ACTIONS.decline,
      ATHLETE_VALUE_ACTIONS.close
    ]);
  });

  it("shows the refusal line and disables the primary while busy", async () => {
    const el = create();
    el.setValues(values());
    await flush();

    el.applyProps({ busy: true, failure: "the value is outside 150-400 W" });
    await flush();

    const failure = el.querySelector<HTMLElement>(".sb-athlete-value-dialog__failure");
    expect(failure?.hidden).toBe(false);
    expect(failure?.textContent).toBe("the value is outside 150-400 W");
    expect(el.busy).toBe(true);
    expect(el.querySelector("sb-button-primary")?.hasAttribute("disabled")).toBe(true);
  });

  it("clear() drops the shown record and the refusal", async () => {
    const el = create();
    el.setValues(values());
    el.applyProps({ failure: "refused" });
    await flush();

    el.clear();
    await flush();

    expect(el.values).toBeNull();
    expect(el.failure).toBe("");
    expect(el.querySelector(".sb-athlete-value-dialog__value")?.textContent).toBe("");
    expect(el.querySelector<HTMLElement>(".sb-athlete-value-dialog__failure")?.hidden).toBe(true);
  });
});

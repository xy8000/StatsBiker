// <sb-disconnect-sheet> DOM tests (UI-41, v0.4 implementation plan order 24;
// SYNC-16, Q42 = a, `DSN-07 · Disconnect — queue — phone`): the sheet
// composes the contract DialogShell / DialogForm around the count-driven
// fate-of-the-data body line, the three fact rows (`Rides still pending`,
// `In conflict`, `Retry pending automatically` / `on`), the footnote and the
// two actions — `Keep connected` (primary, brand) and `Disconnect` (secondary,
// toned danger by the stylesheet) — and bubbles its own sb-actions for them,
// the close control, the scrim tap and Escape.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import {
  DISCONNECT_ACTIONS,
  DisconnectSheet,
  countOrZero,
  disconnectBodyText,
  disconnectFootnote,
  disconnectTitle
} from "./disconnectSheet";

const flush = async (turns = 8): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): DisconnectSheet {
  const el = document.createElement("sb-disconnect-sheet") as DisconnectSheet;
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

afterEach(() => {
  document.body.replaceChildren();
});

describe("disconnect sheet helpers", () => {
  it("reads a DTO count as a non-negative whole number or zero", () => {
    expect(countOrZero(2)).toBe(2);
    expect(countOrZero(2.6)).toBe(3);
    expect(countOrZero(0)).toBe(0);
    expect(countOrZero(-3)).toBe(0);
    expect(countOrZero(Number.NaN)).toBe(0);
    expect(countOrZero(Number.POSITIVE_INFINITY)).toBe(0);
    expect(countOrZero("2")).toBe(0);
    expect(countOrZero(undefined)).toBe(0);
    expect(countOrZero(null)).toBe(0);
  });

  it("builds the fate-of-the-data body line in the three count shapes", () => {
    expect(disconnectBodyText(2)).toBe(
      "2 rides are not uploaded yet. They stay on this device as local only and upload when the queue runs again. Nothing is deleted."
    );
    expect(disconnectBodyText(1)).toBe(
      "1 ride is not uploaded yet. It stays on this device as local only and uploads when the queue runs again. Nothing is deleted."
    );
    expect(disconnectBodyText(0)).toBe(
      "Nothing is waiting to upload. Every ride stays on this device as local only. Nothing is deleted."
    );
    // A non-numeric count reads as nothing waiting, never as NaN.
    expect(disconnectBodyText(undefined)).toBe(
      "Nothing is waiting to upload. Every ride stays on this device as local only. Nothing is deleted."
    );
  });
});

describe("DisconnectSheet composition", () => {
  it("wraps the DialogForm in the DialogShell with the counts, the rows and the two actions", async () => {
    const el = create();
    el.setCounts(2, 1);
    await flush();

    expect(el.classList.contains("sb-disconnect-sheet")).toBe(true);
    expect(el.queuedCount).toBe(2);
    expect(el.conflictCount).toBe(1);
    const shell = el.querySelector("sb-dialog-shell");
    expect(shell).not.toBeNull();
    const form = shell?.querySelector("sb-dialog-form");
    expect(form?.getAttribute("role")).toBe("dialog");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.sync.disconnect.title")
    );
    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Disconnect Intervals.icu?"
    );
    const body = form?.querySelector<HTMLElement>(".sb-dialog-form__body");
    expect(body?.hidden).toBe(false);
    expect(body?.textContent).toBe(disconnectBodyText(2));
    expect(form?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(false);

    const rows = el.querySelectorAll(".sb-disconnect-sheet__row");
    expect(rows).toHaveLength(3);
    expect([...rows].map((row) => row.querySelector(".sb-disconnect-sheet__row-label")?.textContent)).toEqual([
      "Rides still pending",
      "In conflict",
      "Retry pending automatically"
    ]);
    expect([...rows].map((row) => row.querySelector(".sb-disconnect-sheet__row-value")?.textContent)).toEqual([
      "2",
      "1",
      "on"
    ]);
    expect(el.querySelector(".sb-disconnect-sheet__footnote")?.textContent).toBe(
      t("screens.sync.disconnect.footnote.intervals")
    );

    const actions = [...(form?.querySelector(".sb-dialog-form__actions")?.children ?? [])];
    expect(actions.map((button) => button.tagName)).toEqual([
      "SB-BUTTON-SECONDARY",
      "SB-BUTTON-PRIMARY"
    ]);
    expect(actions.map((button) => button.textContent)).toEqual(["Disconnect", "Keep connected"]);
  });

  it("starts at zero counts and rerenders when the screen feeds new counts", async () => {
    const el = create();
    await flush();

    expect(el.queuedCount).toBe(0);
    expect(el.conflictCount).toBe(0);
    expect(el.querySelector(".sb-dialog-form__body")?.textContent).toBe(disconnectBodyText(0));
    expect(
      [
        ...el.querySelectorAll(".sb-disconnect-sheet__row-value"),
      ].map((value) => value.textContent)
    ).toEqual(["0", "0", "on"]);

    el.setCounts(3, 2);
    await flush();
    expect(el.queuedCount).toBe(3);
    expect(el.conflictCount).toBe(2);
    expect(el.querySelector(".sb-dialog-form__body")?.textContent).toBe(disconnectBodyText(3));
  });

  it("reflects busy and failure, showing the refusal line only when set", async () => {
    const el = create({ busy: true, failure: "could not reach the keystore" });
    el.setCounts(2, 0);
    await flush();

    expect(el.hasAttribute("busy")).toBe(true);
    expect(el.hasAttribute("failure")).toBe(true);
    expect(el.busy).toBe(true);
    expect(el.failure).toBe("could not reach the keystore");
    expect(el.querySelector<HTMLElement>("sb-button-primary")?.hasAttribute("disabled")).toBe(true);
    const failure = el.querySelector<HTMLElement>(".sb-disconnect-sheet__failure");
    expect(failure?.hidden).toBe(false);
    expect(failure?.textContent).toBe("could not reach the keystore");

    el.applyProps({ busy: false, failure: "" });
    await flush();
    expect(el.hasAttribute("busy")).toBe(false);
    expect(el.failure).toBe("");
    expect(el.querySelector<HTMLElement>("sb-button-primary")?.hasAttribute("disabled")).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-disconnect-sheet__failure")?.hidden).toBe(true);

    // An undefined assignment falls back to the empty refusal.
    (el as unknown as { failure: unknown }).failure = undefined;
    await flush();
    expect(el.failure).toBe("");
  });

  it("drops the counts, the refusal and the busy flag on clear", async () => {
    const el = create({ busy: true, failure: "nope" });
    el.setCounts(2, 1);
    await flush();

    el.clear();
    await flush();
    expect(el.queuedCount).toBe(0);
    expect(el.conflictCount).toBe(0);
    expect(el.busy).toBe(false);
    expect(el.failure).toBe("");
    expect(el.querySelector(".sb-dialog-form__body")?.textContent).toBe(disconnectBodyText(0));
  });
});

describe("DisconnectSheet answers", () => {
  it("emits keepConnected and confirm from the two actions", async () => {
    const el = create();
    el.setCounts(2, 1);
    await flush();
    const events = listen(el);

    click(el.querySelector("sb-button-primary"));
    click(el.querySelector("sb-button-secondary"));
    await flush();

    expect(events).toEqual([
      { name: DISCONNECT_ACTIONS.keepConnected },
      { name: DISCONNECT_ACTIONS.confirm }
    ]);
  });

  it("emits close on the close control, a scrim tap and Escape", async () => {
    const el = create();
    el.setCounts(2, 1);
    await flush();
    const events = listen(el);

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "a", cancelable: true }));
    const shell = el.querySelector("sb-dialog-shell");
    shell?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    click(el.querySelector(".sb-dialog-form__close"));
    await flush();

    expect(events).toEqual([
      { name: DISCONNECT_ACTIONS.close },
      { name: DISCONNECT_ACTIONS.close },
      { name: DISCONNECT_ACTIONS.close }
    ]);
  });
});

describe("DisconnectSheet scoped to one provider (issue 455)", () => {
  it("names the provider in the title and footnote and ignores a repeat of the same scope", async () => {
    const el = document.createElement("sb-disconnect-sheet") as DisconnectSheet;
    document.body.append(el);
    await flush();
    expect(el.destination).toBe("intervals");
    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      disconnectTitle("intervals")
    );

    el.setDestination("strava");
    // The same scope again early-returns without a re-render.
    el.setDestination("strava");
    await flush();
    expect(el.destination).toBe("strava");
    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe("Disconnect Strava?");
    expect(el.querySelector(".sb-disconnect-sheet__footnote")?.textContent).toBe(
      disconnectFootnote("strava")
    );

    el.setDestination("garmin");
    await flush();
    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Disconnect Garmin Connect?"
    );
    expect(el.querySelector(".sb-disconnect-sheet__footnote")?.textContent).toBe(
      disconnectFootnote("garmin")
    );

    // An unknown word reads Intervals.icu again; `clear()` resets the scope.
    el.setDestination("whoop");
    await flush();
    expect(el.destination).toBe("intervals");
    el.setDestination("garmin");
    el.clear();
    await flush();
    expect(el.destination).toBe("intervals");
    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Disconnect Intervals.icu?"
    );
  });
});

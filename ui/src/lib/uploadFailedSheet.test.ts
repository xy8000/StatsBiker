// <sb-upload-failed-sheet> DOM tests (UI-40, v0.4 implementation plan order
// 23; SYNC-06, SYNC-08, `DSN-07 · Upload failed — retry and repair — phone`):
// the sheet composes the contract DialogShell / DialogForm around the row's
// `HTTP <status> · next attempt <HH:MM> (in <wait>)` line, `Attempts <n>`,
// `<n> rides waiting`, the repair footnote and the two actions — `Retry now`
// (primary, `sync_now`) and `Repair` (secondary, `repair_ride`) — with no
// progress bar and no percentage, and bubbles its own sb-actions for them,
// the close control, the scrim tap and Escape.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import type { SyncQueueRowDto } from "../ipc";
import {
  UPLOAD_FAILED_ACTIONS,
  UploadFailedSheet,
  failedAttemptsText,
  failedQueuedText,
  failedStatusLine,
  remainingWaitText
} from "./uploadFailedSheet";

const flush = async (turns = 8): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): UploadFailedSheet {
  const el = document.createElement("sb-upload-failed-sheet") as UploadFailedSheet;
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

const pad2 = (value: number): string => String(value).padStart(2, "0");

function clockOf(epochMs: number): string {
  const date = new Date(epochMs);
  return `${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

function failedRow(overrides: Partial<SyncQueueRowDto> = {}): SyncQueueRowDto {
  return {
    rideId: "ride-9c2b",
    startedAtEpochMs: 1797444600000,
    workoutName: "Over-Under 3 × 12",
    destination: "intervals",
    state: "failed",
    attempts: 4,
    nextAttemptAtEpochMs: 1797445320000,
    httpStatus: 429,
    errorText: "429 Too Many Requests",
    ...overrides
  };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("upload-failed sheet helpers", () => {
  it("formats the remaining wait in hours, minutes or seconds", () => {
    const now = 1_000_000_000;
    expect(remainingWaitText(now + 7_200_000, now)).toBe("2 h");
    expect(remainingWaitText(now + 15 * 60_000, now)).toBe("15 min");
    expect(remainingWaitText(now + 30_000, now)).toBe("30 s");
    expect(remainingWaitText(now, now)).toBe("1 s");
    expect(remainingWaitText(now - 60_000, now)).toBe("1 s");
    expect(remainingWaitText(null, now)).toBe("");
    expect(remainingWaitText(undefined, now)).toBe("");
    expect(remainingWaitText(Number.NaN, now)).toBe("");
  });

  it("builds the status line from the row's HTTP status and next-attempt instant", () => {
    const now = 1_000_000_000;
    const attemptAt = now + 7_200_000;
    expect(failedStatusLine(failedRow({ nextAttemptAtEpochMs: attemptAt }), now)).toBe(
      `HTTP 429 · next attempt ${clockOf(attemptAt)} (in 2 h)`
    );
    expect(failedStatusLine(failedRow({ httpStatus: null, nextAttemptAtEpochMs: attemptAt }), now)).toBe(
      `next attempt ${clockOf(attemptAt)} (in 2 h)`
    );
    expect(failedStatusLine(failedRow({ nextAttemptAtEpochMs: null }), now)).toBe(
      "HTTP 429 · no automatic attempt"
    );
    expect(
      failedStatusLine(failedRow({ httpStatus: null, nextAttemptAtEpochMs: null }), now)
    ).toBe("no automatic attempt");
    // A non-numeric status is dropped, never printed as NaN.
    expect(
      failedStatusLine(
        failedRow({
          httpStatus: Number.NaN as unknown as number,
          nextAttemptAtEpochMs: attemptAt
        }),
        now
      )
    ).toBe(`next attempt ${clockOf(attemptAt)} (in 2 h)`);
  });

  it("prints the attempt count and the queued count from the DTO values", () => {
    expect(failedAttemptsText(4)).toBe("Attempts 4");
    expect(failedAttemptsText(0)).toBe("Attempts 0");
    expect(failedAttemptsText(-2)).toBe("Attempts 0");
    expect(failedAttemptsText(Number.NaN)).toBe("Attempts 0");
    expect(failedAttemptsText("4")).toBe("Attempts 0");
    expect(failedQueuedText(3)).toBe("3 rides waiting");
    expect(failedQueuedText(1)).toBe("1 ride waiting");
    expect(failedQueuedText(0)).toBe("0 rides waiting");
    expect(failedQueuedText(Number.NaN)).toBe("0 rides waiting");
    expect(failedQueuedText(undefined)).toBe("0 rides waiting");
  });
});

describe("UploadFailedSheet composition", () => {
  it("wraps the DialogForm in the DialogShell with Retry now and Repair", async () => {
    const el = create();
    const attemptAt = Date.now() + 7_200_000;
    el.setFailed(failedRow({ nextAttemptAtEpochMs: attemptAt }), 3);
    await flush();

    expect(el.classList.contains("sb-upload-failed-sheet")).toBe(true);
    const shell = el.querySelector("sb-dialog-shell");
    expect(shell).not.toBeNull();
    const form = shell?.querySelector("sb-dialog-form");
    expect(form?.getAttribute("role")).toBe("dialog");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.sync.failed.title")
    );
    const body = form?.querySelector<HTMLElement>(".sb-dialog-form__body");
    expect(body?.hidden).toBe(false);
    expect(body?.textContent).toBe(`HTTP 429 · next attempt ${clockOf(attemptAt)} (in 2 h)`);
    expect(form?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(false);

    expect(el.querySelector(".sb-upload-failed-sheet__attempts")?.textContent).toBe("Attempts 4");
    expect(el.querySelector(".sb-upload-failed-sheet__queued")?.textContent).toBe(
      "3 rides waiting"
    );
    expect(el.querySelector(".sb-upload-failed-sheet__footnote")?.textContent).toBe(
      t("screens.sync.failed.footnote")
    );

    const row = [...(form?.querySelector(".sb-dialog-form__actions")?.children ?? [])];
    expect(row.map((button) => button.tagName)).toEqual([
      "SB-BUTTON-SECONDARY",
      "SB-BUTTON-PRIMARY"
    ]);
    expect(row.map((button) => button.textContent)).toEqual(["Repair", "Retry now"]);
  });

  it("renders no progress bar and no percentage", async () => {
    const el = create();
    el.setFailed(failedRow(), 3);
    await flush();

    expect(el.querySelector("progress")).toBeNull();
    expect(el.querySelector("[role='progressbar']")).toBeNull();
    expect(el.querySelector("[aria-valuenow]")).toBeNull();
    expect(el.textContent).not.toContain("%");
    expect(el.querySelectorAll(".sb-upload-failed-sheet__facts > *")).toHaveLength(2);
  });

  it("stays blank before setFailed", async () => {
    const el = create();
    await flush();

    expect(el.row).toBeNull();
    expect(el.queuedCount).toBe(0);
    expect(el.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);
    expect(el.querySelector(".sb-upload-failed-sheet__attempts")?.textContent).toBe("");
    expect(el.querySelector(".sb-upload-failed-sheet__queued")?.textContent).toBe("");
  });

  it("reflects busy and failure, showing the refusal line only when set", async () => {
    const el = create({ busy: true, failure: "upload refused" });
    el.setFailed(failedRow(), 3);
    await flush();

    expect(el.hasAttribute("busy")).toBe(true);
    expect(el.hasAttribute("failure")).toBe(true);
    expect(el.busy).toBe(true);
    expect(el.failure).toBe("upload refused");
    expect(el.querySelector<HTMLElement>("sb-button-primary")?.hasAttribute("disabled")).toBe(true);
    const failure = el.querySelector<HTMLElement>(".sb-upload-failed-sheet__failure");
    expect(failure?.hidden).toBe(false);
    expect(failure?.textContent).toBe("upload refused");

    el.applyProps({ busy: false, failure: "" });
    await flush();
    expect(el.hasAttribute("busy")).toBe(false);
    expect(el.failure).toBe("");
    expect(el.querySelector<HTMLElement>(".sb-upload-failed-sheet__failure")?.hidden).toBe(true);

    // An undefined assignment falls back to the empty refusal.
    (el as unknown as { failure: unknown }).failure = undefined;
    await flush();
    expect(el.failure).toBe("");
  });

  it("drops the row, the refusal and the busy flag on clear", async () => {
    const el = create({ busy: true, failure: "nope" });
    el.setFailed(failedRow(), 3);
    await flush();

    el.clear();
    await flush();
    expect(el.row).toBeNull();
    expect(el.queuedCount).toBe(0);
    expect(el.busy).toBe(false);
    expect(el.failure).toBe("");
    expect(el.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);
  });
});

describe("UploadFailedSheet answers", () => {
  it("emits retryNow and repair from the two actions", async () => {
    const el = create();
    el.setFailed(failedRow(), 3);
    await flush();
    const events = listen(el);

    click(el.querySelector("sb-button-primary"));
    click(el.querySelector("sb-button-secondary"));
    await flush();

    expect(events).toEqual([
      { name: UPLOAD_FAILED_ACTIONS.retryNow },
      { name: UPLOAD_FAILED_ACTIONS.repair }
    ]);
  });

  it("emits close on the close control, a scrim tap and Escape", async () => {
    const el = create();
    el.setFailed(failedRow(), 3);
    await flush();
    const events = listen(el);

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "a", cancelable: true }));
    const shell = el.querySelector("sb-dialog-shell");
    shell?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    click(el.querySelector(".sb-dialog-form__close"));
    await flush();

    expect(events).toEqual([
      { name: UPLOAD_FAILED_ACTIONS.close },
      { name: UPLOAD_FAILED_ACTIONS.close },
      { name: UPLOAD_FAILED_ACTIONS.close }
    ]);
  });
});

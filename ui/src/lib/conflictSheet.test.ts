// <sb-conflict-sheet> DOM tests (UI-40, v0.4 implementation plan order 23;
// SYNC-05, `DSN-07 · Conflict — phone`): the sheet composes the contract
// DialogShell / DialogForm around the reason line, every differing field row,
// the audit-log consequence line and the three choices — `Keep local`
// (primary) / `Keep remote` (secondary) / `Detach` — and bubbles its own
// sb-actions for them, the close control, the scrim tap and Escape.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import type { SyncConflictDto } from "../ipc";
import {
  CONFLICT_ACTIONS,
  ConflictSheet,
  conflictFieldName,
  conflictFieldValue,
  conflictReasonText
} from "./conflictSheet";

const flush = async (turns = 8): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): ConflictSheet {
  const el = document.createElement("sb-conflict-sheet") as ConflictSheet;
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

function conflict(overrides: Partial<SyncConflictDto> = {}): SyncConflictDto {
  return {
    rideId: "ride-7f3a",
    destination: "intervals",
    reason: "remoteEdited",
    fields: [
      { field: "name", localValue: "Sweet Spot 60", remoteValue: "Sweet Spot" },
      { field: "startTime", localValue: "08:12", remoteValue: "08:15" }
    ],
    detectedAtEpochMs: 1797445300000,
    ...overrides
  };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("conflict sheet helpers", () => {
  it("maps the two reason words and prints an unknown word generically", () => {
    expect(conflictReasonText("remoteEdited")).toBe(t("screens.sync.conflict.reasonEdited"));
    expect(conflictReasonText("remoteMissing")).toBe(t("screens.sync.conflict.reasonMissing"));
    expect(conflictReasonText("mystery")).toBe(t("screens.sync.conflict.reasonOther"));
    expect(conflictReasonText("")).toBe(t("screens.sync.conflict.reasonOther"));
  });

  it("prints a blank field name or value as the em dash", () => {
    expect(conflictFieldName({ field: "name", localValue: "a", remoteValue: "b" })).toBe("name");
    expect(conflictFieldName({ field: "  ", localValue: "a", remoteValue: "b" })).toBe(
      t("screens.sync.conflict.noValue")
    );
    expect(
      conflictFieldName({
        field: 7 as unknown as string,
        localValue: "a",
        remoteValue: "b"
      })
    ).toBe(t("screens.sync.conflict.noValue"));
    expect(conflictFieldValue("285 W")).toBe("285 W");
    expect(conflictFieldValue("")).toBe(t("screens.sync.conflict.noValue"));
    expect(conflictFieldValue("  ")).toBe(t("screens.sync.conflict.noValue"));
    expect(conflictFieldValue(null)).toBe(t("screens.sync.conflict.noValue"));
    expect(conflictFieldValue(7)).toBe(t("screens.sync.conflict.noValue"));
  });
});

describe("ConflictSheet composition", () => {
  it("wraps the DialogForm in the DialogShell with the three choices", async () => {
    const el = create();
    el.setConflict(conflict());
    await flush();

    expect(el.classList.contains("sb-conflict-sheet")).toBe(true);
    const shell = el.querySelector("sb-dialog-shell");
    expect(shell).not.toBeNull();
    const form = shell?.querySelector("sb-dialog-form");
    expect(form?.getAttribute("role")).toBe("dialog");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.sync.conflict.title")
    );
    // The content lives in the body slot; the text body line is hidden.
    expect(form?.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);
    expect(form?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(false);

    const row = [...(form?.querySelector(".sb-dialog-form__actions")?.children ?? [])];
    expect(row.map((button) => button.tagName)).toEqual(["SB-BUTTON-SECONDARY", "SB-BUTTON-PRIMARY"]);
    expect(row.map((button) => button.textContent)).toEqual(["Keep remote", "Keep local"]);

    const detach = el.querySelector<HTMLButtonElement>(".sb-conflict-sheet__detach");
    expect(detach?.textContent).toBe(t("screens.sync.conflict.detach"));
    expect(detach?.disabled).toBe(false);
    expect(el.querySelector(".sb-conflict-sheet__consequence")?.textContent).toBe(
      t("screens.sync.conflict.consequence")
    );
  });

  it("defaults to a generic reason and the empty-fields line before setConflict", async () => {
    const el = create();
    await flush();

    expect(el.conflict).toBeNull();
    expect(el.querySelector(".sb-conflict-sheet__reason")?.textContent).toBe(
      t("screens.sync.conflict.reasonOther")
    );
    expect(el.querySelector(".sb-conflict-sheet__empty")?.textContent).toBe(
      t("screens.sync.conflict.emptyFields")
    );
    expect(el.querySelectorAll(".sb-conflict-sheet__field")).toHaveLength(0);
    expect(el.querySelector<HTMLElement>(".sb-conflict-sheet__missing")?.hidden).toBe(true);
  });

  it("renders every differing field row with its local and remote values", async () => {
    const el = create();
    el.setConflict(conflict());
    await flush();

    const captions = [
      ...el.querySelectorAll(
        ".sb-conflict-sheet__column-field, .sb-conflict-sheet__column-local, .sb-conflict-sheet__column-remote"
      )
    ].map((node) => node.textContent);
    expect(captions).toEqual([
      t("screens.sync.conflict.columnField"),
      t("screens.sync.conflict.columnLocal"),
      t("screens.sync.conflict.columnRemote")
    ]);

    const rows = [...el.querySelectorAll(".sb-conflict-sheet__field")];
    expect(rows).toHaveLength(2);
    expect(rows[0]?.getAttribute("data-field")).toBe("name");
    expect(rows[0]?.querySelector(".sb-conflict-sheet__field-name")?.textContent).toBe("name");
    expect(rows[0]?.querySelector(".sb-conflict-sheet__field-local")?.textContent).toBe(
      "Sweet Spot 60"
    );
    expect(rows[0]?.querySelector(".sb-conflict-sheet__field-remote")?.textContent).toBe(
      "Sweet Spot"
    );
    expect(rows[1]?.getAttribute("data-field")).toBe("startTime");
    expect(rows[1]?.querySelector(".sb-conflict-sheet__field-local")?.textContent).toBe("08:12");
    expect(rows[1]?.querySelector(".sb-conflict-sheet__field-remote")?.textContent).toBe("08:15");
    expect(el.querySelector(".sb-conflict-sheet__reason")?.textContent).toBe(
      t("screens.sync.conflict.reasonEdited")
    );
    expect(el.querySelector<HTMLElement>(".sb-conflict-sheet__missing")?.hidden).toBe(true);
    expect(el.querySelector(".sb-conflict-sheet__empty")).toBeNull();
  });

  it("states the remote-missing reason and note with no field rows", async () => {
    const el = create();
    el.setConflict(conflict({ reason: "remoteMissing", fields: [] }));
    await flush();

    expect(el.querySelector(".sb-conflict-sheet__reason")?.textContent).toBe(
      t("screens.sync.conflict.reasonMissing")
    );
    const note = el.querySelector<HTMLElement>(".sb-conflict-sheet__missing");
    expect(note?.hidden).toBe(false);
    expect(note?.textContent).toBe(t("screens.sync.conflict.missingNote"));
    expect(el.querySelector(".sb-conflict-sheet__empty")?.textContent).toBe(
      t("screens.sync.conflict.emptyFields")
    );
    expect(el.querySelectorAll(".sb-conflict-sheet__field")).toHaveLength(0);
    // The three choices stay available (the card lists all three on the sheet).
    expect([...el.querySelectorAll(".sb-dialog-form__actions > *")].map((b) => b.textContent)).toEqual(
      ["Keep remote", "Keep local"]
    );
  });

  it("tolerates a conflict whose fields are not an array", async () => {
    const el = create();
    el.setConflict(conflict({ fields: null as unknown as SyncConflictDto["fields"] }));
    await flush();
    expect(el.querySelector(".sb-conflict-sheet__empty")?.textContent).toBe(
      t("screens.sync.conflict.emptyFields")
    );
    expect(el.querySelectorAll(".sb-conflict-sheet__field")).toHaveLength(0);
  });

  it("reflects busy and failure, showing the refusal line only when set", async () => {
    const el = create({ busy: true, failure: "conflict closed" });
    el.setConflict(conflict());
    await flush();

    expect(el.hasAttribute("busy")).toBe(true);
    expect(el.hasAttribute("failure")).toBe(true);
    expect(el.busy).toBe(true);
    expect(el.failure).toBe("conflict closed");
    const primary = el.querySelector<HTMLElement>("sb-button-primary");
    expect(primary?.hasAttribute("disabled")).toBe(true);
    expect(el.querySelector<HTMLButtonElement>(".sb-conflict-sheet__detach")?.disabled).toBe(true);
    const failure = el.querySelector<HTMLElement>(".sb-conflict-sheet__failure");
    expect(failure?.hidden).toBe(false);
    expect(failure?.textContent).toBe("conflict closed");

    el.applyProps({ busy: false, failure: "" });
    await flush();
    expect(el.hasAttribute("busy")).toBe(false);
    expect(el.failure).toBe("");
    expect(el.hasAttribute("failure")).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-conflict-sheet__failure")?.hidden).toBe(true);
    expect(el.querySelector<HTMLButtonElement>(".sb-conflict-sheet__detach")?.disabled).toBe(false);

    // An undefined assignment falls back to the empty refusal.
    (el as unknown as { failure: unknown }).failure = undefined;
    await flush();
    expect(el.failure).toBe("");
  });

  it("drops the record, the refusal and the busy flag on clear", async () => {
    const el = create({ busy: true, failure: "nope" });
    el.setConflict(conflict());
    await flush();

    el.clear();
    await flush();
    expect(el.conflict).toBeNull();
    expect(el.busy).toBe(false);
    expect(el.failure).toBe("");
    expect(el.querySelector(".sb-conflict-sheet__reason")?.textContent).toBe(
      t("screens.sync.conflict.reasonOther")
    );
  });
});

describe("ConflictSheet answers", () => {
  it("emits the three choice actions from Keep local, Keep remote and Detach", async () => {
    const el = create();
    el.setConflict(conflict());
    await flush();
    const events = listen(el);

    click(el.querySelector("sb-button-primary"));
    click(el.querySelector("sb-button-secondary"));
    click(el.querySelector(".sb-conflict-sheet__detach"));
    await flush();

    expect(events).toEqual([
      { name: CONFLICT_ACTIONS.keepLocal },
      { name: CONFLICT_ACTIONS.keepRemote },
      { name: CONFLICT_ACTIONS.detach }
    ]);
  });

  it("keeps detach silent while busy", async () => {
    const el = create();
    el.setConflict(conflict());
    await flush();
    const events = listen(el);

    // The busy flag flips synchronously; the disabled attribute lands on the
    // next render pass, so the press is answered by the handler's own guard.
    el.busy = true;
    click(el.querySelector(".sb-conflict-sheet__detach"));
    await flush();
    expect(el.querySelector<HTMLButtonElement>(".sb-conflict-sheet__detach")?.disabled).toBe(true);
    expect(events).toEqual([]);
  });

  it("emits close on the close control, a scrim tap and Escape", async () => {
    const el = create();
    el.setConflict(conflict());
    await flush();
    const events = listen(el);

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    const shell = el.querySelector("sb-dialog-shell");
    shell?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    click(el.querySelector(".sb-dialog-form__close"));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "a", cancelable: true }));
    await flush();

    expect(events).toEqual([
      { name: CONFLICT_ACTIONS.close },
      { name: CONFLICT_ACTIONS.close },
      { name: CONFLICT_ACTIONS.close }
    ]);
  });
});

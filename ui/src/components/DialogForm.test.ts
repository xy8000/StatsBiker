// cmp / dialog — form DOM tests (UI-09): the card renders head (title, close
// control), body and the action row in fixed order, the WKT-13 single-action
// shape hides the secondary and the close control, the actions are the
// contract buttons and emit their own sb-action names, the close control is a
// native button emitting the close name, and the stylesheet resolves from
// tokens only.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { dialogFormFixture } from "../../tests/fixtures/dialog-form";
import { t } from "../copy/strings";
import { DialogForm } from "./DialogForm";
import type { ButtonPrimary } from "./ButtonPrimary";

const css = stripComments(readCss("src/components/DialogForm.css"));
const flush = async (turns = 5): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): DialogForm {
  const el = document.createElement("sb-dialog-form") as DialogForm;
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

describe("DialogForm rendering", () => {
  it("renders head, body and actions in fixed order with dialog semantics", async () => {
    const el = create(dialogFormFixture);
    await flush();

    expect(el.classList.contains("sb-dialog-form")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-dialog-form__head",
      "sb-dialog-form__body",
      "sb-dialog-form__slot",
      "sb-dialog-form__actions"
    ]);
    expect(el.getAttribute("role")).toBe("dialog");
    expect(el.getAttribute("aria-modal")).toBe("true");
    const title = el.querySelector<HTMLElement>(".sb-dialog-form__title");
    expect(title?.textContent).toBe(dialogFormFixture.title);
    expect(title?.id).not.toBe("");
    expect(el.getAttribute("aria-labelledby")).toBe(title?.id);
    expect(el.querySelector(".sb-dialog-form__body")?.textContent).toBe(dialogFormFixture.body);
  });

  it("renders the WKT-13 shape: title, count line, one OK action, no close", async () => {
    const el = create(dialogFormFixture);
    await flush();

    expect(dialogFormFixture.title).toBe("Could not load 4 files");
    expect(dialogFormFixture.body).toBe("4 of 8 templates");

    const close = el.querySelector<HTMLElement>(".sb-dialog-form__close");
    expect(close?.hidden).toBe(true);

    const secondary = el.querySelector<HTMLElement>("sb-button-secondary");
    const primary = el.querySelector<HTMLElement>("sb-button-primary");
    expect(secondary?.hidden).toBe(true);
    expect(primary?.hidden).toBe(false);
    expect(primary?.textContent).toBe("OK");
    expect(el.hasSecondary).toBe(false);
  });

  it("defaults to the master's sample texts from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.title).toBe(t("components.dialogForm.title"));
    expect(el.body).toBe(t("components.dialogForm.body"));
    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe("Dialog title");
    expect(el.querySelector(".sb-dialog-form__body")?.textContent).toBe("Dialog body");
    expect(el.querySelector(".sb-dialog-form__close-glyph")?.textContent).toBe(
      t("components.dialogForm.closeGlyph")
    );
    expect(el.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-dialog-form__close")?.getAttribute("aria-label")).toBe(
      t("components.dialogForm.closeLabel")
    );

    // The master's default is the split row: Cancel (secondary) then Primary.
    const buttons = [...(el.querySelector(".sb-dialog-form__actions")?.children ?? [])];
    expect(buttons.map((button) => button.tagName)).toEqual([
      "SB-BUTTON-SECONDARY",
      "SB-BUTTON-PRIMARY"
    ]);
    expect(el.hasSecondary).toBe(true);
    expect(buttons.map((button) => button.textContent)).toEqual(["Cancel", "Primary"]);

    // The property getters report the defaults the element was created with.
    expect(el.closable).toBe(true);
    expect(el.closeLabel).toBe(t("components.dialogForm.closeLabel"));
    expect(el.primaryLabel).toBe(t("components.dialogForm.primary"));
    expect(el.secondaryLabel).toBe(t("components.dialogForm.secondary"));
    expect(el.primaryDisabled).toBe(false);
  });

  it("hides the body line when it is cleared", async () => {
    const el = create({ ...dialogFormFixture, body: "" });
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);
  });
});

describe("DialogForm actions", () => {
  it("emits the close action name from the native close control", async () => {
    const el = create({ ...dialogFormFixture, closable: true, closeName: "dismiss" });
    await flush();
    const events = listen(el);

    click(el.querySelector(".sb-dialog-form__close"));

    expect(events).toEqual([{ name: "dismiss" }]);
  });

  it("emits nothing from a hidden close control", async () => {
    const el = create({ ...dialogFormFixture, closable: false });
    await flush();
    const events = listen(el);

    click(el.querySelector(".sb-dialog-form__close"));

    expect(events).toEqual([]);
  });

  it("lets the contract action buttons emit their own sb-action names", async () => {
    const el = create({
      title: "Dialog title",
      body: "Dialog body",
      primaryLabel: "Save",
      primaryName: "save",
      secondaryLabel: "Cancel",
      secondaryName: "cancel",
      closable: true
    });
    await flush();
    const events = listen(el);

    click(el.querySelector("sb-button-primary"));
    click(el.querySelector("sb-button-secondary"));

    expect(events).toEqual([{ name: "save" }, { name: "cancel" }]);
  });

  it("renders the primary action disabled and silent when primary-disabled is set (DSN-14)", async () => {
    const el = create({
      title: "Paused",
      body: "",
      closable: false,
      secondaryLabel: "",
      primaryLabel: "Resuming in 3",
      primaryName: "resume",
      primaryDisabled: true
    });
    await flush();
    const events = listen(el);

    const primary = el.querySelector<ButtonPrimary>("sb-button-primary");
    expect(primary?.disabled).toBe(true);
    expect(primary?.getAttribute("aria-disabled")).toBe("true");
    expect(el.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);
    expect(el.hasAttribute("primary-disabled")).toBe(true);

    click(primary);
    expect(events).toEqual([]);

    el.primaryDisabled = false;
    await flush();
    expect(el.querySelector<ButtonPrimary>("sb-button-primary")?.disabled).toBe(false);
    expect(el.hasAttribute("primary-disabled")).toBe(false);
    click(el.querySelector("sb-button-primary"));
    expect(events).toEqual([{ name: "resume" }]);
  });
});

describe("DialogForm body slot", () => {
  it("keeps the calling screen's board across renders", async () => {
    const el = create({
      title: "Paused",
      body: "",
      closable: false,
      primaryLabel: "Continue",
      primaryName: "resume"
    });
    await flush();

    const slot = el.bodySlot;
    expect(slot.className).toBe("sb-dialog-form__slot");
    const board = document.createElement("p");
    board.className = "test-board";
    board.textContent = "37:30";
    slot.append(board);

    // A later prop change re-renders the card but never clears the slot.
    el.title = "Paused";
    el.primaryLabel = "End workout";
    await flush();
    expect(el.querySelector(".sb-dialog-form__slot .test-board")?.textContent).toBe("37:30");
    expect(el.bodySlot).toBe(slot);
  });
});

describe("DialogForm prop getters", () => {
  it("reads back a non-default close label on the getter and the close control", async () => {
    const el = create();
    await flush();
    el.closeLabel = "Close the dialog";
    await flush();
    expect(el.closeLabel).toBe("Close the dialog");
    expect(el.getAttribute("close-label")).toBe("Close the dialog");
    expect(el.querySelector(".sb-dialog-form__close")?.getAttribute("aria-label")).toBe(
      "Close the dialog"
    );
  });
});

describe("DialogForm stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("draws the raised card from the master tokens", () => {
    for (const token of [
      "--color-bg-raised",
      "--color-border-raised",
      "--radius-lg",
      "--space-4",
      "--type-title-section",
      "--type-body",
      "--type-label"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).toContain("max-inline-size: 406px");
    expect(css).not.toContain("@media");
    expect(css).toContain(".sb-dialog-form [hidden]");
  });
});

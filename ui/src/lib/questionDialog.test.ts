// <sb-question-dialog> DOM tests (UI-37; Q48 = c, Q50 = c): the one reusable
// question dialog composes the contract DialogShell around the contract
// DialogForm — title = the question, body = the consequence, primary =
// confirm, secondary = dismiss, no close control — reflects its props and
// lets the answers, the scrim tap and Escape bubble out as `sb-action`.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import { QuestionDialog } from "./questionDialog";

const flush = async (turns = 6): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): QuestionDialog {
  const el = document.createElement("sb-question-dialog") as QuestionDialog;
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

afterEach(() => {
  document.body.replaceChildren();
});

const QUESTION = {
  title: "Upload the 3 earlier rides?",
  body: "Their original start times are kept.",
  confirmLabel: "Upload",
  confirmName: "promptUpload",
  dismissLabel: "Keep local",
  dismissName: "promptKeepLocal"
};

describe("QuestionDialog prop getters", () => {
  it("reads back the confirm and dismiss labels", async () => {
    const el = create({
      ...QUESTION,
      confirmLabel: "Upload now",
      dismissLabel: "Keep on device"
    });
    await flush();
    expect(el.confirmLabel).toBe("Upload now");
    expect(el.dismissLabel).toBe("Keep on device");
  });
});

describe("QuestionDialog composition", () => {
  it("wraps the DialogForm in the DialogShell with the two answers", async () => {
    const el = create(QUESTION);
    await flush();

    expect(el.classList.contains("sb-question-dialog")).toBe(true);
    const shell = el.querySelector("sb-dialog-shell");
    expect(shell).not.toBeNull();
    const form = shell?.querySelector("sb-dialog-form");
    expect(form).not.toBeNull();
    expect(form?.getAttribute("role")).toBe("dialog");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe(QUESTION.title);
    expect(form?.querySelector(".sb-dialog-form__body")?.textContent).toBe(QUESTION.body);

    // No close control: the two answers are the exits.
    expect(form?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);

    const buttons = [...(form?.querySelector(".sb-dialog-form__actions")?.children ?? [])];
    expect(buttons.map((button) => button.tagName)).toEqual([
      "SB-BUTTON-SECONDARY",
      "SB-BUTTON-PRIMARY"
    ]);
    expect(buttons.map((button) => button.textContent)).toEqual(["Keep local", "Upload"]);
  });

  it("defaults to the catalogue samples", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("components.questionDialog.title")
    );
    expect(el.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      t("components.questionDialog.body")
    );
    expect(el.querySelector("sb-button-primary")?.textContent).toBe(
      t("components.questionDialog.confirm")
    );
    expect(el.querySelector("sb-button-secondary")?.textContent).toBe(
      t("components.questionDialog.dismiss")
    );
    expect(el.confirmName).toBe("confirm");
    expect(el.dismissName).toBe("dismiss");
  });

  it("hides the body line when it is cleared", async () => {
    const el = create({ ...QUESTION, body: "" });
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);
  });

  it("reflects its props into attributes and back", async () => {
    const el = create(QUESTION);
    await flush();

    expect(el.getAttribute("title")).toBe(QUESTION.title);
    expect(el.getAttribute("body")).toBe(QUESTION.body);
    expect(el.getAttribute("confirm-label")).toBe(QUESTION.confirmLabel);
    expect(el.getAttribute("confirm-name")).toBe(QUESTION.confirmName);
    expect(el.getAttribute("dismiss-label")).toBe(QUESTION.dismissLabel);
    expect(el.getAttribute("dismiss-name")).toBe(QUESTION.dismissName);

    el.setAttribute("title", "Upload the 1 earlier ride?");
    el.setAttribute("confirm-name", "");
    await flush();
    expect(el.title).toBe("Upload the 1 earlier ride?");
    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Upload the 1 earlier ride?"
    );
    // An empty action name clears the attribute and falls back to `confirm`.
    expect(el.hasAttribute("confirm-name")).toBe(false);
    expect(el.confirmName).toBe("confirm");

    el.dismissName = "";
    await flush();
    expect(el.hasAttribute("dismiss-name")).toBe(false);
    expect(el.dismissName).toBe("dismiss");
    expect(el.cancelName).toBe("dismiss");
  });

  it("takes its own cancel name for the scrim and Escape, defaulting to the dismiss name", async () => {
    const el = create({ ...QUESTION, cancelName: "promptDismiss" });
    await flush();

    expect(el.getAttribute("cancel-name")).toBe("promptDismiss");
    expect(el.cancelName).toBe("promptDismiss");
    const events = listen(el);

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    const shell = el.querySelector("sb-dialog-shell");
    shell?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    expect(events).toEqual([{ name: "promptDismiss" }, { name: "promptDismiss" }]);

    // Clearing the cancel name falls back to the dismiss name (the shell's scrim too).
    el.cancelName = "";
    await flush();
    expect(el.hasAttribute("cancel-name")).toBe(false);
    expect(el.cancelName).toBe("promptKeepLocal");
    shell?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    expect(events[2]?.name).toBe("promptKeepLocal");

    // The attribute round-trips into the prop.
    el.setAttribute("cancel-name", "promptDismiss");
    await flush();
    expect(el.cancelName).toBe("promptDismiss");
  });
});

describe("QuestionDialog answers", () => {
  it("bubbles the confirm and the dismiss action of the two buttons", async () => {
    const el = create(QUESTION);
    await flush();
    const events = listen(el);

    el.querySelector("sb-button-primary")?.dispatchEvent(
      new MouseEvent("click", { bubbles: true, cancelable: true })
    );
    el.querySelector("sb-button-secondary")?.dispatchEvent(
      new MouseEvent("click", { bubbles: true, cancelable: true })
    );

    expect(events).toEqual([{ name: "promptUpload" }, { name: "promptKeepLocal" }]);
  });

  it("bubbles the dismiss action on a scrim tap, never on a tap inside the card", async () => {
    const el = create(QUESTION);
    await flush();
    const events = listen(el);
    const shell = el.querySelector("sb-dialog-shell");
    if (shell === null) throw new Error("dialog shell missing");

    // A tap inside the card does not dismiss.
    el.querySelector(".sb-dialog-form__body")?.dispatchEvent(
      new MouseEvent("click", { bubbles: true, cancelable: true })
    );
    expect(events).toEqual([]);

    shell.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    expect(events).toEqual([{ name: "promptKeepLocal" }]);
  });

  it("emits the dismiss action on Escape and stops listening once detached", async () => {
    const el = create(QUESTION);
    await flush();
    const events = listen(el);

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    expect(events).toEqual([]);

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    expect(events).toEqual([{ name: "promptKeepLocal" }]);

    el.remove();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    expect(events).toEqual([{ name: "promptKeepLocal" }]);
  });
});

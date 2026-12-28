// <sb-error-dialog> DOM tests (F3): the one shared error dialog composes the
// contract DialogShell around the contract DialogForm — title, reason body,
// optional note line in the body slot, at most two actions, no close control —
// reflects its props and lets the actions, the scrim tap and Escape bubble
// out as `sb-action` with the screen-supplied names.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import { ErrorDialog } from "./errorDialog";

const flush = async (turns = 6): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): ErrorDialog {
  const el = document.createElement("sb-error-dialog") as ErrorDialog;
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

const FAILED = {
  title: "Pairing failed",
  body: "The device did not answer in time. Keep it close and try again.",
  note: "If the strap has a button, switch it to the open connection type.",
  primaryLabel: "Retry",
  primaryName: "retryPair",
  secondaryLabel: "Scan again",
  secondaryName: "scanAgain",
  cancelName: "cancelPair"
};

describe("ErrorDialog defaults", () => {
  it("falls back to the catalogue samples and empty optional strings", async () => {
    const el = create();
    await flush();

    expect(el.classList.contains("sb-error-dialog")).toBe(true);
    expect(el.title).toBe(t("components.errorDialog.title"));
    expect(el.body).toBe("");
    expect(el.note).toBe("");
    expect(el.primaryLabel).toBe(t("components.errorDialog.primary"));
    expect(el.secondaryLabel).toBe("");
    expect(el.primaryName).toBe("primary");
    expect(el.secondaryName).toBe("secondary");
    expect(el.cancelName).toBe("dismiss");
    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("components.errorDialog.title")
    );
    expect(el.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-error-dialog__note")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
  });
});

describe("ErrorDialog composition", () => {
  it("wraps the DialogForm in the DialogShell with title, reason, note and actions", async () => {
    const el = create(FAILED);
    await flush();

    const shell = el.querySelector("sb-dialog-shell");
    expect(shell).not.toBeNull();
    const form = shell?.querySelector("sb-dialog-form");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe(FAILED.title);
    expect(form?.querySelector(".sb-dialog-form__body")?.textContent).toBe(FAILED.body);
    const note = form?.querySelector<HTMLElement>(".sb-error-dialog__note");
    expect(note?.hidden).toBe(false);
    expect(note?.textContent).toBe(FAILED.note);
    expect(form?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
    expect(form?.querySelector("sb-button-primary")?.textContent).toBe(FAILED.primaryLabel);
    expect(form?.querySelector("sb-button-secondary")?.textContent).toBe(FAILED.secondaryLabel);
    expect(form?.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(false);
  });

  it("hides the note again when it is cleared", async () => {
    const el = create(FAILED);
    await flush();
    const note = el.querySelector<HTMLElement>(".sb-error-dialog__note");
    expect(note?.hidden).toBe(false);

    el.note = "";
    await flush();
    expect(note?.hidden).toBe(true);
    expect(note?.textContent).toBe("");
  });

  it("reflects its props into attributes and back", async () => {
    const el = create(FAILED);
    await flush();

    expect(el.getAttribute("title")).toBe(FAILED.title);
    expect(el.getAttribute("body")).toBe(FAILED.body);
    expect(el.getAttribute("note")).toBe(FAILED.note);
    expect(el.getAttribute("primary-label")).toBe(FAILED.primaryLabel);
    expect(el.getAttribute("primary-name")).toBe(FAILED.primaryName);
    expect(el.getAttribute("secondary-label")).toBe(FAILED.secondaryLabel);
    expect(el.getAttribute("secondary-name")).toBe(FAILED.secondaryName);
    expect(el.getAttribute("cancel-name")).toBe(FAILED.cancelName);

    el.setAttribute("title", "Connection failed");
    el.setAttribute("primary-name", "");
    el.setAttribute("secondary-name", "");
    el.setAttribute("cancel-name", "");
    await flush();
    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe("Connection failed");
    // Empty names clear the attribute and fall back to the defaults.
    expect(el.hasAttribute("primary-name")).toBe(false);
    expect(el.primaryName).toBe("primary");
    expect(el.hasAttribute("secondary-name")).toBe(false);
    expect(el.secondaryName).toBe("secondary");
    expect(el.hasAttribute("cancel-name")).toBe(false);
    expect(el.cancelName).toBe("dismiss");
  });

  it("treats null string props as empty strings", async () => {
    const el = create(FAILED);
    await flush();
    const nullText = null as unknown as string;
    el.title = nullText;
    el.body = nullText;
    el.note = nullText;
    el.primaryLabel = nullText;
    el.secondaryLabel = nullText;
    await flush();

    expect(el.title).toBe("");
    expect(el.body).toBe("");
    expect(el.note).toBe("");
    expect(el.primaryLabel).toBe("");
    expect(el.secondaryLabel).toBe("");
    expect(el.querySelector<HTMLElement>(".sb-dialog-form__title")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-error-dialog__note")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>("sb-button-primary")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);
  });
});

describe("ErrorDialog answers", () => {
  it("bubbles the primary and the secondary action of the two buttons", async () => {
    const el = create(FAILED);
    await flush();
    const events = listen(el);

    el.querySelector("sb-button-primary")?.dispatchEvent(
      new MouseEvent("click", { bubbles: true, cancelable: true })
    );
    el.querySelector("sb-button-secondary")?.dispatchEvent(
      new MouseEvent("click", { bubbles: true, cancelable: true })
    );

    expect(events).toEqual([{ name: "retryPair" }, { name: "scanAgain" }]);
  });

  it("bubbles the cancel action on a scrim tap, never on a tap inside the card", async () => {
    const el = create(FAILED);
    await flush();
    const events = listen(el);
    const shell = el.querySelector("sb-dialog-shell");
    if (shell === null) throw new Error("dialog shell missing");

    el.querySelector(".sb-dialog-form__body")?.dispatchEvent(
      new MouseEvent("click", { bubbles: true, cancelable: true })
    );
    expect(events).toEqual([]);

    shell.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    expect(events).toEqual([{ name: "cancelPair" }]);
  });

  it("emits the cancel action on Escape and stops listening once detached", async () => {
    const el = create(FAILED);
    await flush();
    const events = listen(el);

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    expect(events).toEqual([]);

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    expect(events).toEqual([{ name: "cancelPair" }]);

    el.remove();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
    expect(events).toEqual([{ name: "cancelPair" }]);
  });
});

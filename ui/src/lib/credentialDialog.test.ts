// <sb-credential-dialog> DOM tests (UI-38, v0.4 implementation plan order 21;
// SYNC-09, Q41 = a): the credential surface composes the contract
// DialogShell / DialogForm with the three states — empty (`No key saved`,
// purpose line, ONE masked password field, `Save key`), saved (`••••`,
// `Replace key`, `Turn sync off`) and rejected (`HTTP 401 · Paused`,
// `••••`, `Replace key`, `Turn sync off`) — reflects its props, reads the
// typed key only through `keyValue`, and lets its actions, the close control,
// the scrim tap and Escape bubble out as `sb-action`.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import {
  CREDENTIAL_ACTIONS,
  CredentialDialog,
  credentialCopyOf,
  normaliseCredentialDestination,
  normaliseCredentialWord
} from "./credentialDialog";

const flush = async (turns = 8): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): CredentialDialog {
  const el = document.createElement("sb-credential-dialog") as CredentialDialog;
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

function type(element: HTMLInputElement, value: string): void {
  element.value = value;
  element.dispatchEvent(new Event("input", { bubbles: true }));
}

/** The four dialog buttons in DialogForm's action row (secondary, primary). */
function buttons(el: Element): Element[] {
  return [...(el.querySelector(".sb-dialog-form__actions")?.children ?? [])];
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("credential word normalisation", () => {
  it("maps the three words and falls back to none", () => {
    expect(normaliseCredentialWord("none")).toBe("none");
    expect(normaliseCredentialWord("saved")).toBe("saved");
    expect(normaliseCredentialWord("rejected")).toBe("rejected");
    expect(normaliseCredentialWord(" SAVED ")).toBe("saved");
    expect(normaliseCredentialWord("Rejected")).toBe("rejected");
    expect(normaliseCredentialWord("mystery")).toBe("none");
    expect(normaliseCredentialWord("")).toBe("none");
    expect(normaliseCredentialWord(null)).toBe("none");
    expect(normaliseCredentialWord(undefined)).toBe("none");
    expect(normaliseCredentialWord(42)).toBe("none");
  });
});

describe("CredentialDialog — the empty state", () => {
  it("renders No key saved, the purpose line, one masked password field and Save key", async () => {
    const el = create({ state: "none", entry: true });
    await flush();

    expect(el.classList.contains("sb-credential-dialog")).toBe(true);
    const shell = el.querySelector("sb-dialog-shell");
    expect(shell).not.toBeNull();
    const form = shell?.querySelector("sb-dialog-form");
    expect(form).not.toBeNull();
    expect(form?.getAttribute("role")).toBe("dialog");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.sync.credential.title")
    );
    // The body text line is the body slot's content, not a text body line.
    expect(form?.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);
    // The close control is the shipped dialog's exit.
    expect(form?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(false);

    const empty = el.querySelector<HTMLElement>(".sb-credential-dialog__empty");
    expect(empty?.hidden).toBe(false);
    expect(empty?.textContent).toBe("No key saved");
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__masked")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__rejected")?.hidden).toBe(true);
    const purpose = el.querySelector<HTMLElement>(".sb-credential-dialog__purpose");
    expect(purpose?.hidden).toBe(false);
    expect(purpose?.textContent).toBe(t("screens.sync.credential.purpose"));

    const fields = el.querySelectorAll<HTMLInputElement>("input");
    expect(fields).toHaveLength(1);
    const input = fields[0];
    expect(input?.type).toBe("password");
    expect(input?.hidden).toBe(false);
    expect(input?.disabled).toBe(false);
    expect(input?.getAttribute("aria-label")).toBe(t("screens.sync.credential.fieldLabel"));
    expect(input?.placeholder).toBe(t("screens.sync.credential.placeholder"));
    expect(input?.getAttribute("autocomplete")).toBe("off");

    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__refusal")?.hidden).toBe(true);

    const row = buttons(el);
    expect(row.map((button) => button.tagName)).toEqual([
      "SB-BUTTON-SECONDARY",
      "SB-BUTTON-PRIMARY"
    ]);
    // `Save key` only: the secondary (Turn sync off) is hidden in entry mode
    // (the empty label renders the master sample behind `hidden`).
    expect(row[1]?.textContent).toBe("Save key");
    expect(row[0]?.hasAttribute("hidden")).toBe(true);
    expect(row[1]?.hasAttribute("hidden")).toBe(false);
    expect(el.entryMode).toBe(true);
  });

  it("reads the typed key only through keyValue and clears it on clearKey", async () => {
    const el = create({ state: "none" });
    await flush();
    const input = el.querySelector<HTMLInputElement>("input");
    if (input === null) throw new Error("input missing");

    expect(el.keyValue).toBe("");
    type(input, "dummy-key-9f3c");
    expect(el.keyValue).toBe("dummy-key-9f3c");

    el.clearKey();
    expect(el.keyValue).toBe("");
    expect(input.value).toBe("");
  });

  it("treats state none as the entry form even without the entry prop", async () => {
    const el = create({ state: "none" });
    await flush();
    expect(el.entryMode).toBe(true);
    expect(el.querySelector<HTMLInputElement>("input")?.hidden).toBe(false);
    expect(el.querySelector("sb-button-primary")?.textContent).toBe("Save key");
  });

  it("emits saveKey on Save key and on Enter in the field", async () => {
    const el = create({ state: "none" });
    await flush();
    const events = listen(el);

    click(el.querySelector("sb-button-primary"));
    await flush();
    expect(events.map((event) => event.name)).toEqual([CREDENTIAL_ACTIONS.saveKey]);

    const input = el.querySelector<HTMLInputElement>("input");
    input?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await flush();
    expect(events.map((event) => event.name)).toEqual([
      CREDENTIAL_ACTIONS.saveKey,
      CREDENTIAL_ACTIONS.saveKey
    ]);

    // Another key in the field does not emit anything.
    input?.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true }));
    await flush();
    expect(events).toHaveLength(2);
  });
});

describe("CredentialDialog — the saved state", () => {
  it("renders the bare mask (no key characters), Replace key and Turn sync off", async () => {
    const el = create({ state: "saved" });
    await flush();

    expect(el.entryMode).toBe(false);
    const masked = el.querySelector<HTMLElement>(".sb-credential-dialog__masked");
    expect(masked?.hidden).toBe(false);
    expect(masked?.textContent).toBe("••••");
    // Operator finding V17-2: no character of the stored key is rendered,
    // even when an old caller still passes a last-four prop.
    el.applyProps({ lastFour: "9c1b" });
    await flush();
    expect(masked?.textContent).toBe("••••");
    expect(el.textContent ?? "").not.toContain("9c1b");
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__empty")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__rejected")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__rejected-body")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__purpose")?.hidden).toBe(false);
    expect(el.querySelector<HTMLInputElement>("input")?.hidden).toBe(true);

    const row = buttons(el);
    expect(row.map((button) => button.textContent)).toEqual(["Turn sync off", "Replace key"]);
    expect(row[0]?.hasAttribute("hidden")).toBe(false);
    expect(row[1]?.hasAttribute("hidden")).toBe(false);
    expect(el.querySelector<HTMLInputElement>("input")?.value).toBe("");
  });

  it("shows the entry form while entry is set on a saved credential", async () => {
    const el = create({ state: "saved", entry: true });
    await flush();
    expect(el.entryMode).toBe(true);
    // The stored key's mask stays visible over the field, the empty line does not.
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__masked")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__empty")?.hidden).toBe(true);
    expect(el.querySelector<HTMLInputElement>("input")?.hidden).toBe(false);
    expect(el.querySelector("sb-button-primary")?.textContent).toBe("Save key");
  });

  it("emits replaceKey and turnSyncOff from the two actions", async () => {
    const el = create({ state: "saved" });
    await flush();
    const events = listen(el);

    click(el.querySelector("sb-button-primary"));
    click(el.querySelector("sb-button-secondary"));
    await flush();
    expect(events.map((event) => event.name)).toEqual([
      CREDENTIAL_ACTIONS.replaceKey,
      CREDENTIAL_ACTIONS.turnSyncOff
    ]);
  });
});

describe("CredentialDialog — the rejected state", () => {
  it("renders HTTP 401 · Paused, the bare mask and the two actions", async () => {
    const el = create({ state: "rejected" });
    await flush();

    const rejected = el.querySelector<HTMLElement>(".sb-credential-dialog__rejected");
    expect(rejected?.hidden).toBe(false);
    expect(rejected?.querySelector(".sb-credential-dialog__rejected-http")?.textContent).toBe(
      "HTTP 401"
    );
    expect(rejected?.querySelector(".sb-credential-dialog__rejected-paused")?.textContent).toBe(
      "Paused"
    );
    expect(rejected?.textContent).toContain("HTTP 401");
    expect(rejected?.textContent).toContain("Paused");
    expect(el.querySelector(".sb-credential-dialog__masked")?.textContent).toBe("••••");
    const body = el.querySelector<HTMLElement>(".sb-credential-dialog__rejected-body");
    expect(body?.hidden).toBe(false);
    expect(body?.textContent).toBe(t("screens.sync.credential.rejectedBody"));
    // The rejected state replaces the purpose line with the consequence line.
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__purpose")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__empty")?.hidden).toBe(true);
    expect(el.querySelector<HTMLInputElement>("input")?.hidden).toBe(true);

    const row = buttons(el);
    expect(row.map((button) => button.textContent)).toEqual(["Turn sync off", "Replace key"]);
  });
});

describe("CredentialDialog — props, refusal and saving", () => {
  it("shows the refusal line only in the entry form", async () => {
    const el = create({ state: "none", refusal: t("screens.sync.credential.noKeystore") });
    await flush();
    const refusal = el.querySelector<HTMLElement>(".sb-credential-dialog__refusal");
    expect(refusal?.hidden).toBe(false);
    expect(refusal?.textContent).toBe(t("screens.sync.credential.noKeystore"));
    expect(refusal?.getAttribute("role")).toBe("alert");

    // A saved credential hides the refusal line (it only belongs to the form).
    el.refusal = "a refusal";
    el.state = "saved";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__refusal")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__refusal")?.textContent).toBe("");

    el.refusal = "";
    el.entry = true;
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__refusal")?.hidden).toBe(true);
  });

  it("disables the primary and the field while saving", async () => {
    const el = create({ state: "none", saving: true });
    await flush();

    const primary = el.querySelector<HTMLElement>("sb-button-primary");
    expect(primary?.hasAttribute("disabled")).toBe(true);
    expect(primary?.getAttribute("aria-disabled")).toBe("true");
    expect(el.querySelector<HTMLInputElement>("input")?.disabled).toBe(true);

    el.saving = false;
    await flush();
    expect(el.querySelector<HTMLElement>("sb-button-primary")?.hasAttribute("disabled")).toBe(false);
    expect(el.querySelector<HTMLInputElement>("input")?.disabled).toBe(false);
  });

  it("reflects its props into attributes and back", async () => {
    const el = create({ state: "rejected", entry: true, refusal: "nope" });
    await flush();

    expect(el.getAttribute("state")).toBe("rejected");
    expect(el.hasAttribute("entry")).toBe(true);
    expect(el.getAttribute("refusal")).toBe("nope");

    el.setAttribute("state", "saved");
    el.setAttribute("refusal", "");
    await flush();
    expect(el.state).toBe("saved");
    expect(el.refusal).toBe("");
    expect(el.querySelector(".sb-credential-dialog__masked")?.textContent).toBe("••••");
    expect(el.querySelector<HTMLElement>(".sb-credential-dialog__rejected")?.hidden).toBe(true);

    // An unknown state word falls back to none.
    el.setAttribute("state", "weird");
    await flush();
    expect(el.state).toBe("none");
    expect(el.entryMode).toBe(true);

    el.entry = false;
    el.saving = true;
    await flush();
    expect(el.hasAttribute("entry")).toBe(false);
    expect(el.hasAttribute("saving")).toBe(true);

    // Setting primitives to the same value is a no-op (no attribute churn).
    el.state = "none";
    el.entry = false;
    el.saving = true;
    el.refusal = "";
    await flush();
    expect(el.getAttribute("state")).toBe("none");

    // A nullish assignment through the property normalises to "".
    el.refusal = null as unknown as string;
    await flush();
    expect(el.refusal).toBe("");
  });
});

describe("CredentialDialog — closing", () => {
  it("emits close from the dialog's close control", async () => {
    const el = create({ state: "saved" });
    await flush();
    const events = listen(el);

    click(el.querySelector(".sb-dialog-form__close"));
    await flush();
    expect(events.map((event) => event.name)).toEqual([CREDENTIAL_ACTIONS.close]);
  });

  it("emits close from a scrim tap but not from a tap inside the card", async () => {
    const el = create({ state: "saved" });
    await flush();
    const events = listen(el);
    const shell = el.querySelector("sb-dialog-shell");
    const form = el.querySelector("sb-dialog-form");
    if (shell === null || form === null) throw new Error("shell missing");

    click(form.querySelector(".sb-credential-dialog__masked"));
    click(form);
    await flush();
    expect(events).toHaveLength(0);

    click(shell);
    await flush();
    expect(events.map((event) => event.name)).toEqual([CREDENTIAL_ACTIONS.close]);
  });

  it("emits close on Escape and stops listening once detached", async () => {
    const el = create({ state: "none" });
    await flush();
    const events = listen(el);

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(events.map((event) => event.name)).toEqual([CREDENTIAL_ACTIONS.close]);

    // Another key does nothing.
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true }));
    await flush();
    expect(events).toHaveLength(1);

    el.remove();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(events).toHaveLength(1);
  });

  it("reads an empty key before the first render", () => {
    const el = document.createElement("sb-credential-dialog") as CredentialDialog;
    expect(el.keyValue).toBe("");
    el.clearKey();
    expect(el.entryMode).toBe(true);
  });
});

describe("CredentialDialog destination copy (issue 455)", () => {
  it("normalises a destination word to the three credential surfaces", () => {
    expect(normaliseCredentialDestination("strava")).toBe("strava");
    expect(normaliseCredentialDestination(" Garmin ")).toBe("garmin");
    expect(normaliseCredentialDestination("intervals")).toBe("intervals");
    expect(normaliseCredentialDestination(undefined)).toBe("intervals");
    expect(normaliseCredentialDestination("whoop")).toBe("intervals");
  });

  it("speaks Strava's and Garmin's words and switches the dialog with its destination prop", async () => {
    expect(credentialCopyOf("strava").showTurnSyncOff).toBe(false);
    expect(credentialCopyOf("garmin").showTurnSyncOff).toBe(false);
    expect(credentialCopyOf("intervals").showTurnSyncOff).toBe(true);

    const el = document.createElement("sb-credential-dialog") as CredentialDialog;
    document.body.append(el);
    el.applyProps({ state: "saved", destination: "strava" });
    await flush();
    expect(el.destination).toBe("strava");
    expect(el.getAttribute("destination")).toBe("strava");
    expect(el.querySelector(".sb-dialog-form__title")?.textContent).toBe("Strava access token");
    expect(el.querySelector("sb-button-primary")?.textContent).toBe("Replace token");
    // No `Turn sync off` for a provider without the upload switch.
    expect(el.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);

    // The same destination again early-returns; an unknown word falls back to
    // the Intervals.icu copy.
    el.destination = "strava";
    el.destination = "whoop";
    await flush();
    expect(el.destination).toBe("intervals");
    expect(el.querySelector("sb-button-secondary")?.textContent).toBe("Turn sync off");
  });
});

// <sb-credential-dialog> — the credential surface of the Sync screen (UI-38,
// v0.4 implementation plan order 21; SYNC-09, Q41 = a, `DSN-07 · Credential
// rejected`).
//
// Non-contract composition under `ui/src/lib/` (the question dialog's
// pattern): the contract DialogShell (scrim + centred card) around the
// contract DialogForm (title, body slot, action row). Three states, all
// driven by the screen from the `SyncStatusDto.credential` record and its own
// transient mode:
//
//   - empty (`state: none`, or `entry` after `Replace key`): the value line
//     (`No key saved` when none), the purpose line, ONE masked password field
//     and the primary `Save key`;
//   - saved (`state: saved`): the bare mask `••••`, the purpose line,
//     `Replace key` / `Turn sync off`;
//   - rejected (`state: rejected`): `HTTP 401 · Paused`, `••••`, the
//     consequence line and `Replace key` / `Turn sync off`.
//
// No character of the stored key is ever rendered (Operator finding V17-2,
// 2026-12-25): the mask word stands alone in every stored state.
//
// Props:
//   state      `none` | `saved` | `rejected` (the credential state word).
//   entry      boolean: show the key entry form (empty credential, or after
//              `Replace key` in the saved / rejected state).
//   saving     boolean: a `set_credential` call is in flight — the primary is
//              disabled (`DialogForm` primary-disabled) so a double press
//              cannot send the key twice.
//   refusal    the refusal / error line under the field; `""` hides it (the
//              screen prints the catalogue `no keystore` line for Q41 = a's
//              `secret store unavailable`, and the core's own message for a
//              key it refused).
//
// The key never leaves this element as data: the screen reads `keyValue` on
// the `credentialSaveKey` action, calls `set_credential { destination, apiKey
// }`, and calls `clearKey()` so the typed value is gone from the DOM at once —
// no event detail carries it, no log prints it, no fixture holds it.
//
// Issue 455: every provider owns its line and its own copy — `destination`
// (`intervals` default, `strava`, `garmin`) selects the title, the purpose
// line, the field label and placeholder, the rejected consequence line and
// the action words (`Save key` / `Save token`). Only Intervals.icu's dialog
// offers `Turn sync off` (the `rideUpload` switch is the upload switch;
// Garmin Connect is pull-only).
//
// The actions are DialogForm's own contract buttons and the shell's scrim, so
// their `sb-action` events bubble out of this host (and Escape emits the close
// action from here, the question dialog's pattern); the element owns no
// command and the screen owns the state.

import "./credentialDialog.css";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { t } from "../copy/strings";
import { SbElement } from "./element";

/** The sb-action names the credential surface emits. */
export const CREDENTIAL_ACTIONS = {
  /** The entry form's `Save key` — the screen reads `keyValue`, then saves. */
  saveKey: "credentialSaveKey",
  /** `Replace key` in the saved / rejected state — the screen opens the entry form. */
  replaceKey: "credentialReplaceKey",
  /** `Turn sync off` in the saved / rejected state — `set_sync_switch("rideUpload", false)`. */
  turnSyncOff: "credentialTurnSyncOff",
  /** The close control, a scrim tap or Escape — the screen detaches the surface. */
  close: "credentialClose"
} as const;

/** The three credential state words (SYNC-09, `SyncCredentialDto.state`). */
export type CredentialWord = "none" | "saved" | "rejected";

/** Normalise any DTO / attribute spelling to the three credential words. */
export function normaliseCredentialWord(value: unknown): CredentialWord {
  const word = String(value ?? "")
    .trim()
    .toLowerCase();
  return word === "saved" || word === "rejected" ? word : "none";
}

/** Normalise a destination word to one of the three credential surfaces. */
export function normaliseCredentialDestination(value: unknown): string {
  const word = String(value ?? "")
    .trim()
    .toLowerCase();
  return word === "strava" || word === "garmin" ? word : "intervals";
}

/** One provider's dialog copy (issue 455). */
export type CredentialCopy = {
  title: string;
  purpose: string;
  fieldLabel: string;
  placeholder: string;
  rejectedBody: string;
  saveKey: string;
  replaceKey: string;
  /** Only Intervals.icu's dialog offers `Turn sync off` (the upload switch). */
  showTurnSyncOff: boolean;
};

/**
 * The dialog copy of one destination (issue 455): Intervals.icu keeps the UI-38
 * words, Strava speaks of its access token and Garmin Connect of its personal
 * API key.
 */
export function credentialCopyOf(destination: string): CredentialCopy {
  const word = normaliseCredentialDestination(destination);
  if (word === "strava") {
    return {
      title: t("screens.sync.credential.strava.title"),
      purpose: t("screens.sync.credential.strava.purpose"),
      fieldLabel: t("screens.sync.credential.strava.fieldLabel"),
      placeholder: t("screens.sync.credential.strava.placeholder"),
      rejectedBody: t("screens.sync.credential.strava.rejectedBody"),
      saveKey: t("screens.sync.credential.strava.saveKey"),
      replaceKey: t("screens.sync.credential.strava.replaceKey"),
      showTurnSyncOff: false
    };
  }
  if (word === "garmin") {
    return {
      title: t("screens.sync.credential.garmin.title"),
      purpose: t("screens.sync.credential.garmin.purpose"),
      fieldLabel: t("screens.sync.credential.garmin.fieldLabel"),
      placeholder: t("screens.sync.credential.garmin.placeholder"),
      rejectedBody: t("screens.sync.credential.garmin.rejectedBody"),
      saveKey: t("screens.sync.credential.garmin.saveKey"),
      replaceKey: t("screens.sync.credential.garmin.replaceKey"),
      showTurnSyncOff: false
    };
  }
  return {
    title: t("screens.sync.credential.title"),
    purpose: t("screens.sync.credential.purpose"),
    fieldLabel: t("screens.sync.credential.fieldLabel"),
    placeholder: t("screens.sync.credential.placeholder"),
    rejectedBody: t("screens.sync.credential.rejectedBody"),
    saveKey: t("screens.sync.credential.saveKey"),
    replaceKey: t("screens.sync.credential.replaceKey"),
    showTurnSyncOff: true
  };
}

interface CredentialDialogParts {
  readonly shell: DialogShell;
  readonly form: DialogForm;
  readonly empty: HTMLParagraphElement;
  readonly masked: HTMLParagraphElement;
  readonly rejected: HTMLParagraphElement;
  readonly rejectedHttp: HTMLSpanElement;
  readonly rejectedSep: HTMLSpanElement;
  readonly rejectedPaused: HTMLSpanElement;
  readonly rejectedBody: HTMLParagraphElement;
  readonly purpose: HTMLParagraphElement;
  readonly input: HTMLInputElement;
  readonly refusal: HTMLParagraphElement;
}

/**
 * The takeover dialog's purpose line (SYNC-16, CLU-23): the key entry on a
 * device that does not own the link states that it drops the connection on the
 * named owner device.
 */
export function clusterTakeoverPurpose(ownerName: string): string {
  const device = ownerName.trim();
  const lead = t("screens.sync.link.takeoverLead");
  return device === "" ? `${lead} the other device.` : `${lead} ${device}.`;
}

export class CredentialDialog extends SbElement {
  static readonly observedAttributes = [
    "state",
    "entry",
    "saving",
    "refusal",
    "destination",
    "takeover",
    "owner-name"
  ];
  static override readonly booleanAttributes = ["entry", "saving", "takeover"];

  #state: CredentialWord = "none";
  #entry = false;
  #saving = false;
  #refusal = "";
  #destination = "intervals";
  #takeover = false;
  #ownerName = "";
  #parts: CredentialDialogParts | null = null;

  /** Escape closes the surface wherever the focus sits (the screen pattern). */
  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
  }

  get state(): CredentialWord {
    return this.#state;
  }

  set state(value: string) {
    const next = normaliseCredentialWord(value);
    if (next === this.#state) return;
    this.#state = next;
    this.reflectString("state", next);
    this.requestRender();
  }

  /** The destination whose copy the dialog speaks (`intervals` by default). */
  get destination(): string {
    return this.#destination;
  }

  set destination(value: string) {
    const next = normaliseCredentialDestination(value);
    if (next === this.#destination) return;
    this.#destination = next;
    this.reflectString("destination", next);
    this.requestRender();
  }

  get entry(): boolean {
    return this.#entry;
  }

  set entry(value: boolean) {
    const next = Boolean(value);
    if (next === this.#entry) return;
    this.#entry = next;
    this.reflectBoolean("entry", next);
    this.requestRender();
  }

  get saving(): boolean {
    return this.#saving;
  }

  set saving(value: boolean) {
    const next = Boolean(value);
    if (next === this.#saving) return;
    this.#saving = next;
    this.reflectBoolean("saving", next);
    this.requestRender();
  }

  get refusal(): string {
    return this.#refusal;
  }

  set refusal(value: string) {
    const next = String(value ?? "");
    if (next === this.#refusal) return;
    this.#refusal = next;
    this.reflectString("refusal", next);
    this.requestRender();
  }

  /** True while the surface asks for the key of a cluster link takeover (SYNC-16). */
  get takeover(): boolean {
    return this.#takeover;
  }

  set takeover(value: boolean) {
    const next = Boolean(value);
    if (next === this.#takeover) return;
    this.#takeover = next;
    this.reflectBoolean("takeover", next);
    this.requestRender();
  }

  /** The owner device a takeover drops the connection on (`Connected through cluster`). */
  get ownerName(): string {
    return this.#ownerName;
  }

  set ownerName(value: string) {
    const next = String(value ?? "");
    if (next === this.#ownerName) return;
    this.#ownerName = next;
    this.reflectString("owner-name", next);
    this.requestRender();
  }

  /** The typed key, read by the screen on `Save key`; `""` before the field exists. */
  get keyValue(): string {
    return this.#parts === null ? "" : this.#parts.input.value;
  }

  /** Drop the typed key from the field (the key never lingers in the DOM). */
  clearKey(): void {
    if (this.#parts !== null) this.#parts.input.value = "";
  }

  /** True while the entry form is the rendered state (`state: none` or `entry`). */
  get entryMode(): boolean {
    return this.#entry || this.#state === "none";
  }

  protected render(): void {
    this.classList.add("sb-credential-dialog");
    const parts = this.ensureParts();
    const entry = this.entryMode;
    const copy = credentialCopyOf(this.#destination);

    parts.shell.applyProps({ dismissName: CREDENTIAL_ACTIONS.close });
    // The takeover entry (SYNC-16, CLU-23) asks for the key on this device and
    // states that it drops the connection on the owner device; the `No key
    // saved` line would be wrong there (an unowned link has no `empty` story).
    const takeover = this.#takeover && entry;
    parts.form.applyProps({
      title: takeover ? t("screens.sync.link.takeoverTitle") : copy.title,
      body: "",
      closable: true,
      closeName: CREDENTIAL_ACTIONS.close,
      primaryLabel: entry ? copy.saveKey : copy.replaceKey,
      primaryName: entry ? CREDENTIAL_ACTIONS.saveKey : CREDENTIAL_ACTIONS.replaceKey,
      primaryDisabled: entry && this.#saving,
      secondaryLabel:
        entry || !copy.showTurnSyncOff ? "" : t("screens.sync.credential.turnSyncOff"),
      secondaryName: CREDENTIAL_ACTIONS.turnSyncOff
    });

    // `No key saved` belongs to the empty state; the bare mask `••••` (no
    // character of the key) to a stored (saved or rejected) credential.
    const emptyShown = this.#state === "none" && !takeover;
    parts.empty.hidden = !emptyShown;
    parts.empty.textContent = emptyShown ? t("screens.sync.credential.empty") : "";

    const maskedText = this.maskedText();
    parts.masked.hidden = !maskedText.show;
    parts.masked.textContent = maskedText.text;

    const rejectedShown = this.#state === "rejected";
    parts.rejected.hidden = !rejectedShown;
    parts.rejectedHttp.textContent = t("screens.sync.credential.rejectedHttp");
    parts.rejectedSep.textContent = t("screens.sync.line.separator");
    parts.rejectedPaused.textContent = t("screens.sync.credential.rejectedPaused");
    parts.rejectedBody.hidden = !rejectedShown;
    parts.rejectedBody.textContent = rejectedShown ? copy.rejectedBody : "";

    parts.purpose.hidden = rejectedShown;
    const purpose = takeover ? clusterTakeoverPurpose(this.#ownerName) : copy.purpose;
    parts.purpose.textContent = rejectedShown ? "" : purpose;

    parts.input.hidden = !entry;
    parts.input.disabled = this.#saving;
    parts.input.setAttribute("aria-label", copy.fieldLabel);
    parts.input.placeholder = copy.placeholder;

    const refusalShown = entry && this.#refusal !== "";
    parts.refusal.hidden = !refusalShown;
    parts.refusal.textContent = refusalShown ? this.#refusal : "";
  }

  /** The masked key line: the bare mask `••••` for a stored credential. */
  private maskedText(): { show: boolean; text: string } {
    if (this.#state === "none") return { show: false, text: "" };
    return { show: true, text: t("screens.sync.credential.mask") };
  }

  private ensureParts(): CredentialDialogParts {
    if (this.#parts !== null) return this.#parts;
    const shell = document.createElement("sb-dialog-shell") as DialogShell;
    const form = document.createElement("sb-dialog-form") as DialogForm;
    shell.cardSlot.append(form);

    const empty = document.createElement("p");
    empty.className = "sb-credential-dialog__empty";
    empty.hidden = true;

    const masked = document.createElement("p");
    masked.className = "sb-credential-dialog__masked";
    masked.hidden = true;

    const rejected = document.createElement("p");
    rejected.className = "sb-credential-dialog__rejected";
    rejected.hidden = true;
    const rejectedHttp = document.createElement("span");
    rejectedHttp.className = "sb-credential-dialog__rejected-http";
    const rejectedSep = document.createElement("span");
    rejectedSep.className = "sb-credential-dialog__rejected-sep";
    rejectedSep.setAttribute("aria-hidden", "true");
    const rejectedPaused = document.createElement("span");
    rejectedPaused.className = "sb-credential-dialog__rejected-paused";
    rejected.append(rejectedHttp, rejectedSep, rejectedPaused);

    const purpose = document.createElement("p");
    purpose.className = "sb-credential-dialog__purpose";

    const input = document.createElement("input");
    input.type = "password";
    input.className = "sb-credential-dialog__field";
    input.autocomplete = "off";
    input.spellcheck = false;
    input.addEventListener("keydown", this.onInputKeydown);

    const refusal = document.createElement("p");
    refusal.className = "sb-credential-dialog__refusal";
    refusal.setAttribute("role", "alert");
    refusal.hidden = true;

    const rejectedBody = document.createElement("p");
    rejectedBody.className = "sb-credential-dialog__rejected-body";
    rejectedBody.hidden = true;

    form.bodySlot.append(empty, masked, rejected, rejectedBody, purpose, input, refusal);

    this.replaceChildren(shell);
    this.#parts = {
      shell,
      form,
      empty,
      masked,
      rejected,
      rejectedHttp,
      rejectedSep,
      rejectedPaused,
      rejectedBody,
      purpose,
      input,
      refusal
    };
    return this.#parts;
  }

  /** Enter in the field presses `Save key` (the screen guards a double press). */
  private readonly onInputKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    this.emit("sb-action", { name: CREDENTIAL_ACTIONS.saveKey });
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    this.emit("sb-action", { name: CREDENTIAL_ACTIONS.close });
  };
}

if (!customElements.get("sb-credential-dialog")) {
  customElements.define("sb-credential-dialog", CredentialDialog);
}

// cmp / sync-state-chip -> SyncStateChip (contract: docs/design-system/
// component-contract.json; master 120 x 24, variant family State = Synced |
// Queued | Uploading | Conflict | Failed; label 12/600 in
// color.text.secondary, a 6 px dot at the 12 px inset whose colour follows the
// state — synced color.status.success, queued color.text.secondary, uploading
// color.accent.brand, conflict color.status.warning, failed
// color.status.danger; tokens color.accent.brand, color.bg.raised,
// color.status.danger, color.status.success, color.status.warning,
// color.text.secondary).
//
// Light DOM, class `.sb-sync-state-chip` on the host: the 6 px dot and the
// label, built once. The chip is not a button and takes no hover (style-guide
// §20 rule 6) — a status is a dot plus a word (rule 3).
//
// Props:
//   state  one of the five D-V4-9 words (`synced`, `queued`, `uploading`,
//          `conflict`, `failed`) or one of the three ride-log words of the
//          finished-ride page (issue 550: `notConfigured`, `localOnly`,
//          `pending` — all on the neutral dot, no new variant); "" renders the
//          master's default variant `synced`. An unknown word prints as itself
//          on the neutral dot, never dropped (style-guide §20 rule 3).

import "./SyncStateChip.css";
import { t, type StringKey } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

const DEFAULT_STATE = "synced";

const STATE_LABELS: Readonly<Record<string, StringKey>> = {
  synced: "components.syncStateChip.synced",
  queued: "components.syncStateChip.queued",
  uploading: "components.syncStateChip.uploading",
  conflict: "components.syncStateChip.conflict",
  failed: "components.syncStateChip.failed",
  notConfigured: "components.syncStateChip.notConfigured",
  localOnly: "components.syncStateChip.localOnly",
  pending: "components.syncStateChip.pending"
};

/** The catalogue word of a state word; an unknown word prints as itself. */
export function syncStateLabel(state: string): string {
  const key = STATE_LABELS[state];
  return key === undefined ? state : t(key);
}

export class SyncStateChip extends SbElement {
  static readonly observedAttributes = ["state"];

  #state = "";
  #text: HTMLSpanElement | null = null;

  get state(): string {
    return this.#state;
  }

  set state(value: string) {
    const next = textProp(value);
    if (next === this.#state) return;
    this.#state = next;
    this.reflectString("state", next);
    this.requestRender();
  }

  /** The state word actually rendered: the prop or the default variant. */
  get displayState(): string {
    return this.#state || DEFAULT_STATE;
  }

  /** The label actually rendered: the catalogue word of the state. */
  get displayLabel(): string {
    return syncStateLabel(this.displayState);
  }

  protected render(): void {
    this.classList.add("sb-sync-state-chip");
    if (!this.#text) {
      const dot = document.createElement("span");
      dot.className = "sb-sync-state-chip__dot";
      dot.setAttribute("aria-hidden", "true");
      const text = document.createElement("span");
      text.className = "sb-sync-state-chip__label";
      this.replaceChildren(dot, text);
      this.#text = text;
    }
    const state = this.displayState;
    this.dataset.state = state;
    this.#text.textContent = this.displayLabel;
  }
}

if (!customElements.get("sb-sync-state-chip")) {
  customElements.define("sb-sync-state-chip", SyncStateChip);
}

// <sb-field-mapping-sheet> — the Field mapping sheet of the Sync screen
// (UI-48, v0.4 implementation plan order 46; SYNC-12;
// `DSN-07 · Field mapping — Strava — phone`, 390 x 340).
//
// Non-contract composition under `ui/src/lib/` (the conflict / disconnect sheet
// pattern): the contract DialogShell (scrim + centred card) around the
// contract DialogForm (title, body slot, no action row — the frame draws none)
// and four contract ToggleRow rows. The sheet is the card only — the calling
// screen attaches it while open and detaches it on any answer. It holds no
// state of its own beyond the mapping it is fed (`setMapping(dto)`):
//
//   - the title `Field mapping` and the overline `STRAVA · FIELDS SENT` (the
//     frame's `overline` text over the four rows: the destination's display
//     name + `Fields sent`, uppercased by the stylesheet);
//   - the four ToggleRow rows in the DTO's order (Name `Ride title`,
//     Description `Ride notes`, Privacy `Private`, Sport type `Ride`): label =
//     the field's catalogue word, meta = the source value the core writes
//     (`Ride title`, …), switch = the field's stored opt-out. A press emits
//     `FIELD_MAPPING_ACTIONS.toggle` carrying `{ field, checked }` — the
//     screen maps it to `set_field_mapping { destination, field, enabled }`;
//   - the count line the core computed: `3 of 4 fields sent`
//     (`enabledCount` of `fieldCount`);
//   - the refusal line under the rows (`""` hides it) — a refused write stays
//     in the open sheet;
//   - the close control, the scrim tap and Escape emit
//     `FIELD_MAPPING_ACTIONS.close` — nothing is written.
//
// Props:
//   busy     the screen's write guard — while `set_field_mapping` runs the
//            rows carry `data-busy` and the screen ignores a second press;
//   failure  the refusal line under the count (`""` hides it).

import "./fieldMappingSheet.css";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { SectionLabel } from "../components/SectionLabel";
import { ToggleRow } from "../components/ToggleRow";
import { t } from "../copy/strings";
import type { FieldMappingDto, FieldMappingFieldDto } from "../ipc";
import { SbElement } from "./element";
import {
  destinationLabel,
  fieldMappingCountText,
  fieldMappingFieldLabel
} from "./syncWords";

/** The sb-action names the Field mapping sheet emits (the screen answers them). */
export const FIELD_MAPPING_ACTIONS = {
  /** A field's switch — the detail carries `{ field, checked }`. */
  toggle: "fieldMappingToggle",
  /** Close control, scrim tap, Escape — nothing written. */
  close: "fieldMappingClose"
} as const;

/** A count as a non-negative whole number; anything else reads zero. */
export function mappingCount(value: unknown): number {
  if (typeof value !== "number" || !Number.isFinite(value)) return 0;
  return Math.max(0, Math.round(value));
}

/**
 * The sheet's overline (`STRAVA · FIELDS SENT`): the destination's display
 * name and the `Fields sent` word of the catalogue — the stylesheet uppercases
 * it like every section label.
 */
export function fieldMappingOverline(destination: string): string {
  return `${destinationLabel(destination)}${t("screens.sync.line.separator")}${t(
    "screens.sync.fieldMapping.overline"
  )}`;
}

interface FieldMappingSheetParts {
  readonly shell: DialogShell;
  readonly form: DialogForm;
  readonly overline: SectionLabel;
  readonly rows: HTMLDivElement;
  readonly count: HTMLParagraphElement;
  readonly failure: HTMLParagraphElement;
}

export class FieldMappingSheet extends SbElement {
  static readonly observedAttributes = ["busy", "failure"];
  static override readonly booleanAttributes = ["busy"];

  #busy = false;
  #failure = "";
  #mapping: FieldMappingDto | null = null;
  #parts: FieldMappingSheetParts | null = null;
  #rowFields: FieldMappingFieldDto[] = [];

  /** Escape closes the sheet wherever the focus sits (the dialog pattern). */
  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
  }

  get busy(): boolean {
    return this.#busy;
  }

  set busy(value: boolean) {
    const next = Boolean(value);
    if (next === this.#busy) return;
    this.#busy = next;
    this.reflectBoolean("busy", next);
    this.requestRender();
  }

  get failure(): string {
    return this.#failure;
  }

  set failure(value: string) {
    const next = String(value ?? "");
    if (next === this.#failure) return;
    this.#failure = next;
    this.reflectString("failure", next);
    this.requestRender();
  }

  /** The mapping the sheet prints, or null before one arrived. */
  get mapping(): FieldMappingDto | null {
    return this.#mapping;
  }

  /** Feed the sheet the mapping record the screen holds. */
  setMapping(dto: FieldMappingDto | null): void {
    this.#mapping = dto === null ? null : structuredClone(dto);
    this.requestRender();
  }

  /** Drop the shown mapping (the screen calls it when the sheet closes). */
  clear(): void {
    this.#mapping = null;
    this.#failure = "";
    this.#busy = false;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-field-mapping-sheet");
    const parts = this.ensureParts();
    const mapping = this.#mapping;

    parts.shell.applyProps({ dismissName: FIELD_MAPPING_ACTIONS.close });
    parts.form.applyProps({
      title: t("screens.sync.fieldMapping.title"),
      body: "",
      closable: true,
      closeLabel: t("screens.sync.fieldMapping.closeLabel"),
      closeName: FIELD_MAPPING_ACTIONS.close,
      primaryLabel: "",
      secondaryLabel: ""
    });

    parts.overline.applyProps({ label: fieldMappingOverline(mapping?.destination ?? "") });

    const fields = mapping === null ? [] : mapping.fields;
    const same =
      fields.length === this.#rowFields.length &&
      fields.every((field, index) => this.#rowFields[index]?.field === field.field);
    if (!same) {
      this.#rowFields = fields.map((field) => ({ ...field }));
      parts.rows.replaceChildren(
        ...fields.map((field) => {
          const row = document.createElement("sb-toggle-row") as ToggleRow;
          row.classList.add("sb-field-mapping-sheet__row");
          row.setAttribute("data-field", field.field);
          return row;
        })
      );
    }
    const rows = parts.rows.querySelectorAll<ToggleRow>("sb-toggle-row");
    rows.forEach((row, index) => {
      const field = fields[index];
      if (field === undefined) return;
      row.applyProps({
        label: fieldMappingFieldLabel(field.field),
        meta: field.source,
        checked: field.enabled === true,
        action: FIELD_MAPPING_ACTIONS.toggle
      });
    });

    parts.count.textContent =
      mapping === null
        ? ""
        : fieldMappingCountText(mappingCount(mapping.enabledCount), mappingCount(mapping.fieldCount));

    const showFailure = this.#failure !== "";
    parts.failure.hidden = !showFailure;
    parts.failure.textContent = showFailure ? this.#failure : "";
  }

  private ensureParts(): FieldMappingSheetParts {
    if (this.#parts !== null) return this.#parts;

    const shell = document.createElement("sb-dialog-shell") as DialogShell;
    shell.classList.add("sb-field-mapping-sheet__shell");
    const form = document.createElement("sb-dialog-form") as DialogForm;
    form.classList.add("sb-field-mapping-sheet__form");
    shell.cardSlot.append(form);

    const overline = document.createElement("sb-section-label") as SectionLabel;
    overline.classList.add("sb-field-mapping-sheet__overline");

    const rows = document.createElement("div");
    rows.className = "sb-field-mapping-sheet__rows";

    const count = document.createElement("p");
    count.className = "sb-field-mapping-sheet__count";

    const failure = document.createElement("p");
    failure.className = "sb-field-mapping-sheet__failure";
    failure.setAttribute("role", "alert");
    failure.hidden = true;

    form.bodySlot.append(overline, rows, count, failure);

    this.replaceChildren(shell);
    this.#parts = { shell, form, overline, rows, count, failure };
    return this.#parts;
  }

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    this.emit("sb-action", { name: FIELD_MAPPING_ACTIONS.close });
  };
}

if (!customElements.get("sb-field-mapping-sheet")) {
  customElements.define("sb-field-mapping-sheet", FieldMappingSheet);
}

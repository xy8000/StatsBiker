// <sb-field-mapping-sheet> DOM tests (UI-48, v0.4 implementation plan order
// 46; SYNC-12, `DSN-07 · Field mapping — Strava — phone`): the sheet composes
// the contract DialogShell / DialogForm around the `STRAVA · FIELDS SENT`
// overline, the four ToggleRow rows of the mapping record in the DSN-07 order
// (Name `Ride title`, Description `Ride notes`, Privacy `Private`, Sport type
// `Ride`) and the core's count line; a switch press bubbles the sheet's own
// `toggle` action carrying the field word and the asked-for value, and the
// close control, the scrim tap and Escape emit its `close` action.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import type { FieldMappingDto } from "../ipc";
import type { ToggleRow } from "../components/ToggleRow";
import {
  FIELD_MAPPING_ACTIONS,
  FieldMappingSheet,
  fieldMappingOverline,
  mappingCount
} from "./fieldMappingSheet";

const flush = async (turns = 12): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
  field?: string;
  checked?: boolean;
}

function mapping(overrides: Partial<FieldMappingDto> = {}): FieldMappingDto {
  return {
    destination: "strava",
    fields: [
      { field: "name", source: "Ride title", enabled: true },
      { field: "description", source: "Ride notes", enabled: false },
      { field: "privacy", source: "Private", enabled: true },
      { field: "sportType", source: "Ride", enabled: true }
    ],
    enabledCount: 3,
    fieldCount: 4,
    ...overrides
  };
}

function create(props: Record<string, unknown> = {}): FieldMappingSheet {
  const el = document.createElement("sb-field-mapping-sheet") as FieldMappingSheet;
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

describe("field mapping sheet helpers", () => {
  it("reads a mapping count as a non-negative whole number or zero", () => {
    expect(mappingCount(3)).toBe(3);
    expect(mappingCount(3.4)).toBe(3);
    expect(mappingCount(-1)).toBe(0);
    expect(mappingCount(Number.NaN)).toBe(0);
    expect(mappingCount("4")).toBe(0);
    expect(mappingCount(undefined)).toBe(0);
    expect(mappingCount(null)).toBe(0);
  });

  it("builds the overline from the destination's display name", () => {
    expect(fieldMappingOverline("strava")).toBe("Strava · Fields sent");
    expect(fieldMappingOverline("garmin")).toBe("Garmin Connect · Fields sent");
    expect(fieldMappingOverline("whoop")).toBe("whoop · Fields sent");
  });
});

describe("FieldMappingSheet composition", () => {
  it("draws the title, the overline, the four rows and the count with no action row", async () => {
    const el = create();
    el.setMapping(mapping());
    await flush();

    expect(el.classList.contains("sb-field-mapping-sheet")).toBe(true);
    expect(el.querySelectorAll("sb-dialog-shell")).toHaveLength(1);
    expect(el.querySelectorAll("sb-dialog-form")).toHaveLength(1);

    // Title `Field mapping`, no body sentence (the overline and the rows are
    // the body slot), no primary / secondary action — the frame draws none
    // (the contract's action buttons are hidden).
    const title = el.querySelector(".sb-dialog-form__title");
    expect(title?.textContent).toBe(t("screens.sync.fieldMapping.title"));
    const body = el.querySelector<HTMLElement>(".sb-dialog-form__body");
    expect(body?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>("sb-button-primary")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);

    // The overline under the head.
    const overline = el.querySelector("sb-section-label");
    expect(overline?.textContent).toBe("Strava · Fields sent");

    // The four ToggleRows in the DSN-07 order: label = the field's word,
    // meta = the source value the core writes, switch = the stored opt-out.
    const rows = Array.from(el.querySelectorAll<ToggleRow>("sb-toggle-row"));
    expect(rows.map((row) => row.getAttribute("data-field"))).toEqual([
      "name",
      "description",
      "privacy",
      "sportType"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-toggle-row__label")?.textContent)).toEqual([
      "Name",
      "Description",
      "Privacy",
      "Sport type"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-toggle-row__meta")?.textContent)).toEqual([
      "Ride title",
      "Ride notes",
      "Private",
      "Ride"
    ]);
    const switches = rows.map((row) =>
      row.querySelector<HTMLElement>(".sb-switch__control")
    );
    expect(switches.map((control) => control?.getAttribute("aria-checked"))).toEqual([
      "true",
      "false",
      "true",
      "true"
    ]);
    expect(switches.map((control) => control?.getAttribute("role"))).toEqual([
      "switch",
      "switch",
      "switch",
      "switch"
    ]);

    // The count line the core computed: `3 of 4 fields sent`.
    expect(el.querySelector(".sb-field-mapping-sheet__count")?.textContent).toBe(
      "3 of 4 fields sent"
    );
    const failure = el.querySelector<HTMLElement>(".sb-field-mapping-sheet__failure");
    expect(failure?.hidden).toBe(true);
  });

  it("a switch press asks for the opposite value of its own field", async () => {
    const el = create();
    el.setMapping(mapping());
    await flush();
    const events = listen(el);

    // Description is off (`aria-checked="false"`): its press asks for true.
    const description = el.querySelector<HTMLElement>('[data-field="description"]');
    click(description?.querySelector<HTMLElement>(".sb-switch__control") ?? null);
    expect(events).toEqual([{ name: FIELD_MAPPING_ACTIONS.toggle, checked: true }]);
    // The field word travels on the toggle row, not the event.
    expect(description?.getAttribute("data-field")).toBe("description");

    // Name is on: its press asks for false.
    events.length = 0;
    const nameRow = el.querySelector<HTMLElement>('[data-field="name"]');
    click(nameRow?.querySelector<HTMLElement>(".sb-switch__control") ?? null);
    expect(events[events.length - 1]).toEqual({
      name: FIELD_MAPPING_ACTIONS.toggle,
      checked: false
    });
  });

  it("the close control, the scrim tap and Escape emit the close action", async () => {
    const el = create();
    el.setMapping(mapping());
    await flush();
    const events = listen(el);

    click(el.querySelector<HTMLElement>(".sb-dialog-form__close"));
    expect(events.map((event) => event.name)).toContain(FIELD_MAPPING_ACTIONS.close);

    events.length = 0;
    click(el.querySelector<HTMLElement>("sb-dialog-shell"));
    expect(events.map((event) => event.name)).toEqual([FIELD_MAPPING_ACTIONS.close]);

    events.length = 0;
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(events.map((event) => event.name)).toEqual([FIELD_MAPPING_ACTIONS.close]);

    // A keydown that is not Escape emits nothing.
    events.length = 0;
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    expect(events).toEqual([]);
  });

  it("follows a changed mapping and the busy / failure props", async () => {
    const el = create();
    el.setMapping(mapping());
    await flush();

    // The core's answer after Description was turned on: four of four.
    const changed = mapping();
    changed.fields = changed.fields.map((field) =>
      field.field === "description" ? { ...field, enabled: true } : field
    );
    changed.enabledCount = 4;
    el.setMapping(changed);
    await flush();
    expect(el.querySelector(".sb-field-mapping-sheet__count")?.textContent).toBe(
      "4 of 4 fields sent"
    );
    const description = el.querySelector<HTMLElement>('[data-field="description"]');
    expect(
      description
        ?.querySelector<HTMLElement>(".sb-switch__control")
        ?.getAttribute("aria-checked")
    ).toBe("true");

    // A refusal shows under the count and clears on the next answer.
    el.applyProps({ failure: "the store refused the write" });
    await flush();
    const failure = el.querySelector<HTMLElement>(".sb-field-mapping-sheet__failure");
    expect(failure?.hidden).toBe(false);
    expect(failure?.textContent).toBe("the store refused the write");
    el.applyProps({ failure: "" });
    await flush();
    expect(failure?.hidden).toBe(true);

    el.applyProps({ busy: true });
    await flush();
    expect(el.busy).toBe(true);

    // Closing clears the shown record: no rows and no count remain.
    el.clear();
    await flush();
    expect(el.mapping).toBeNull();
    expect(el.querySelectorAll("sb-toggle-row")).toHaveLength(0);
    expect(el.querySelector(".sb-field-mapping-sheet__count")?.textContent).toBe("");
  });
});

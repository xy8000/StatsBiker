// <sb-menu> DOM tests (UI-28, menu-overlay.md): the non-contract phone
// overflow surface — closed renders nothing and is hidden, open renders the
// scrim and a role="menu" card with one native menuitem per row, a row emits
// its own sb-action, the scrim and Escape emit MENU_CLOSE_ACTION.

import { afterEach, describe, expect, it } from "vitest";
import { MENU_CLOSE_ACTION, SbMenu, type MenuRow } from "./menu";

const flush = async (turns = 6): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

const ROWS: MenuRow[] = [{ action: "export", label: "Export ride · FIT" }];

function create(props: Record<string, unknown> = {}): SbMenu {
  const el = document.createElement("sb-menu") as SbMenu;
  el.applyProps(props);
  document.body.append(el);
  return el;
}

function collect(el: Element): Array<Record<string, unknown>> {
  const events: Array<Record<string, unknown>> = [];
  el.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail !== null && typeof detail === "object") events.push({ ...detail });
  });
  return events;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("SbMenu", () => {
  it("renders nothing while closed and is hidden", async () => {
    const el = create({ rows: ROWS });
    await flush();

    expect(el.classList.contains("sb-menu")).toBe(true);
    expect(el.open).toBe(false);
    expect(el.hidden).toBe(true);
    expect(el.children).toHaveLength(0);
    expect(el.querySelectorAll(".sb-menu__row")).toHaveLength(0);
  });

  it("opens the scrim and the role=menu card with one native menuitem per row", async () => {
    const el = create({ rows: ROWS, label: "Ride menu", open: true });
    await flush();

    expect(el.hidden).toBe(false);
    expect(el.getAttribute("open")).toBe("");
    const scrim = el.querySelector(".sb-menu__scrim");
    expect(scrim?.getAttribute("data-role")).toBe("scrim");
    expect(scrim?.getAttribute("aria-hidden")).toBe("true");
    const card = el.querySelector(".sb-menu__card");
    expect(card?.getAttribute("role")).toBe("menu");
    expect(card?.getAttribute("aria-label")).toBe("Ride menu");

    const rows = [...el.querySelectorAll<HTMLButtonElement>(".sb-menu__row")];
    expect(rows).toHaveLength(1);
    expect(rows[0]?.tagName).toBe("BUTTON");
    expect(rows[0]?.type).toBe("button");
    expect(rows[0]?.getAttribute("role")).toBe("menuitem");
    expect(rows[0]?.getAttribute("data-action")).toBe("export");
    expect(rows[0]?.textContent).toBe("Export ride · FIT");
  });

  it("emits the row's sb-action and the close action on the scrim and Escape", async () => {
    const el = create({ rows: ROWS, open: true });
    await flush();
    const events = collect(el);

    el.querySelector<HTMLButtonElement>(".sb-menu__row")?.click();
    expect(events).toEqual([{ name: "export" }]);

    el.querySelector<HTMLElement>(".sb-menu__scrim")?.click();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true }));
    expect(events).toEqual([
      { name: "export" },
      { name: MENU_CLOSE_ACTION },
      { name: MENU_CLOSE_ACTION }
    ]);
  });

  it("re-renders when rows or the label change and clears on close", async () => {
    const el = create({ rows: ROWS, open: true });
    await flush();

    el.rows = [
      { action: "export", label: "Export ride · FIT" },
      { action: "sync", label: "Sync" }
    ];
    el.label = "Ride actions";
    await flush();
    expect(el.label).toBe("Ride actions");
    expect(el.querySelectorAll(".sb-menu__row")).toHaveLength(2);
    expect(el.querySelector(".sb-menu__card")?.getAttribute("aria-label")).toBe("Ride actions");

    // Same-array / same-label assignments are no-ops; an empty label drops the name.
    el.rows = el.rows as MenuRow[];
    el.label = "Ride actions";
    await flush();
    el.label = "";
    await flush();
    expect(el.querySelector(".sb-menu__card")?.hasAttribute("aria-label")).toBe(false);

    el.open = false;
    await flush();
    expect(el.hidden).toBe(true);
    expect(el.children).toHaveLength(0);
  });
});

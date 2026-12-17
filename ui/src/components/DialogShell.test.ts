// cmp / dialog-shell DOM tests (UI-14): the overlay frame — one centred card
// region the calling screen fills (the master's nested `card` instance), the
// scrim tap emitting the dismiss action (style-guide §18 "not now"), a tap
// inside the card never dismissing, the [hidden] contract and the stylesheet
// contract (fixed, full-frame scrim, 16 px padding, 406 px card cap).
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { dialogShellFixture } from "../../tests/fixtures/dialog-shell";
import { DialogShell } from "./DialogShell";

const css = stripComments(readCss("src/components/DialogShell.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): DialogShell {
  const el = document.createElement("sb-dialog-shell") as DialogShell;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("DialogShell rendering", () => {
  it("renders one centred card region and keeps what the screen puts in it", async () => {
    const el = create();
    await flush();

    expect(el.classList.contains("sb-dialog-shell")).toBe(true);
    const card = el.querySelector(".sb-dialog-shell__card");
    expect(card).not.toBeNull();
    expect(el.cardSlot).toBe(card);

    const dialog = document.createElement("div");
    dialog.className = "card-content";
    el.cardSlot.append(dialog);
    await flush();

    // A re-render never clears the slot.
    el.dismissName = "closeNotice";
    await flush();
    expect(el.querySelectorAll(".sb-dialog-shell__card")).toHaveLength(1);
    expect(el.querySelector(".card-content")).toBe(dialog);
    expect(el.cardSlot).toBe(card);
  });

  it("emits one bubbling sb-action when the scrim itself is tapped", async () => {
    const el = create(dialogShellFixture);
    await flush();

    const seen: Array<{ name: string; target: EventTarget | null }> = [];
    el.addEventListener("sb-action", (event) => {
      seen.push({
        name: (event as CustomEvent<{ name: string }>).detail.name,
        target: event.target
      });
    });

    // The scrim IS the host: a click on it (not on the card) dismisses.
    el.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await flush();
    expect(seen).toEqual([{ name: "closeNotice", target: el }]);
  });

  it("never dismisses on a tap inside the card", async () => {
    const el = create();
    await flush();
    const inner = document.createElement("button");
    inner.type = "button";
    el.cardSlot.append(inner);

    const seen: string[] = [];
    el.addEventListener("sb-action", (event) => {
      seen.push((event as CustomEvent<{ name: string }>).detail.name);
    });

    inner.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    el.cardSlot.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await flush();
    expect(seen).toEqual([]);
  });

  it("defaults to the dismiss action name and reflects the attribute", async () => {
    const el = create();
    await flush();
    expect(el.dismissName).toBe("dismiss");
    expect(el.getAttribute("dismiss-name")).toBeNull();

    el.setAttribute("dismiss-name", "closeNotice");
    await flush();
    expect(el.dismissName).toBe("closeNotice");

    el.dismissName = "";
    await flush();
    expect(el.dismissName).toBe("dismiss");
    expect(el.getAttribute("dismiss-name")).toBeNull();
  });

  it("honours the hidden attribute on the host and in the card", async () => {
    const el = create({ hidden: true });
    await flush();
    expect(el.hidden).toBe(true);
    expect(css).toContain(".sb-dialog-shell[hidden]");
    expect(css).toContain(".sb-dialog-shell [hidden]");
  });
});

describe("DialogShell stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("is a fixed full-frame scrim out of the document flow (NFR-27)", () => {
    expect(css).toContain(".sb-dialog-shell {");
    expect(css).toContain("position: fixed");
    expect(css).toContain("inset: 0");
    expect(css).toContain("display: flex");
    expect(css).toContain("align-items: center");
    expect(css).toContain("justify-content: center");
    expect(css).toContain("background-color: var(--color-overlay-scrim)");
    expect(css).not.toContain("@media");
  });

  it("draws the master's 16 px padding and the 406 px card cap", () => {
    expect(css).toContain("padding: var(--space-4)");
    expect(css).toContain("max-inline-size: 406px");
    expect(css).toContain("inline-size: 100%");
  });
});

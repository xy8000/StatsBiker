// cmp / dialog — danger DOM tests (UI-22): the card renders head, body line,
// tone rule and the split action row in fixed order with dialog semantics,
// the two actions are the contract buttons emitting their own sb-action names,
// a cleared label hides its slot, the defaults are the catalogue samples and
// the stylesheet resolves from tokens only with the danger tone on the rule
// and the primary fill.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { dialogDangerFixture } from "../../tests/fixtures/dialog-danger";
import { t } from "../copy/strings";
import { DialogDanger } from "./DialogDanger";

const css = stripComments(readCss("src/components/DialogDanger.css"));
const flush = async (turns = 5): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): DialogDanger {
  const el = document.createElement("sb-dialog-danger") as DialogDanger;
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

describe("DialogDanger rendering", () => {
  it("renders head, body, rule and actions in fixed order with dialog semantics", async () => {
    const el = create(dialogDangerFixture);
    await flush();

    expect(el.classList.contains("sb-dialog-danger")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-dialog-danger__head",
      "sb-dialog-danger__body",
      "sb-dialog-danger__slot",
      "sb-dialog-danger__rule",
      "sb-dialog-danger__actions"
    ]);
    expect(el.getAttribute("role")).toBe("dialog");
    expect(el.getAttribute("aria-modal")).toBe("true");
    const title = el.querySelector<HTMLElement>(".sb-dialog-danger__title");
    expect(title?.textContent).toBe(dialogDangerFixture.title);
    expect(title?.id).not.toBe("");
    expect(el.getAttribute("aria-labelledby")).toBe(title?.id);
    expect(el.querySelector(".sb-dialog-danger__body")?.textContent).toBe(dialogDangerFixture.body);
    // No close control on this master: the split row is the only exit pair.
    expect(el.querySelector("button")).toBeNull();
  });

  it("renders the split row: secondary Cancel left, danger primary right", async () => {
    const el = create(dialogDangerFixture);
    await flush();

    const buttons = [...(el.querySelector(".sb-dialog-danger__actions")?.children ?? [])];
    expect(buttons.map((button) => button.tagName)).toEqual([
      "SB-BUTTON-SECONDARY",
      "SB-BUTTON-PRIMARY"
    ]);
    expect(buttons.map((button) => button.textContent)).toEqual(
      [dialogDangerFixture.secondaryLabel, dialogDangerFixture.primaryLabel]
    );
    expect(el.hasSecondary).toBe(true);
  });

  it("defaults to the master's sample texts from the catalogue", async () => {
    const el = create();
    await flush();

    expect(el.title).toBe(t("components.dialogDanger.title"));
    expect(el.title).toBe("Dialog title");
    expect(el.querySelector(".sb-dialog-danger__title")?.textContent).toBe("Dialog title");
    expect(el.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      t("components.dialogDanger.body")
    );
    expect([...el.querySelectorAll(".sb-dialog-danger__actions > *")].map((b) => b.textContent)).toEqual([
      "Cancel",
      "Primary"
    ]);
    // The property getters report the defaults the element was created with.
    expect(el.primaryLabel).toBe(t("components.dialogDanger.primary"));
    expect(el.secondaryLabel).toBe(t("components.dialogDanger.secondary"));
  });

  it("hides the body line and the rule when the body is cleared", async () => {
    const el = create({ body: "" });
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-dialog-danger__body")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-dialog-danger__rule")?.hidden).toBe(false);
  });

  it("hides the secondary slot when its label is cleared", async () => {
    const el = create({ ...dialogDangerFixture, secondaryLabel: "" });
    await flush();

    expect(el.hasSecondary).toBe(false);
    const secondary = el.querySelector<HTMLElement>("sb-button-secondary");
    const primary = el.querySelector<HTMLElement>("sb-button-primary");
    expect(secondary?.hidden).toBe(true);
    expect(primary?.hidden).toBe(false);
  });
});

describe("DialogDanger actions", () => {
  it("emits the secondary and primary action names from their contract buttons", async () => {
    const el = create(dialogDangerFixture);
    await flush();
    const events = listen(el);

    click(el.querySelector("sb-button-secondary"));
    click(el.querySelector("sb-button-primary"));

    expect(events).toEqual([
      { name: dialogDangerFixture.secondaryName },
      { name: dialogDangerFixture.primaryName }
    ]);
  });

  // Q48 = c (issue 417): the question slot under the body line — the calling
  // screen appends its opt-in row there, render() never clears it, and the
  // empty slot collapses (:empty in the stylesheet).
  it("keeps the screen's question row in the body slot across renders", async () => {
    const el = create(dialogDangerFixture);
    await flush();
    const row = document.createElement("label");
    row.className = "sb-screen-question";
    el.bodySlot.append(row);
    await flush();

    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-dialog-danger__head",
      "sb-dialog-danger__body",
      "sb-dialog-danger__slot",
      "sb-dialog-danger__rule",
      "sb-dialog-danger__actions"
    ]);
    // The row sits between the body line and the tone rule, and a re-render
    // (a prop change) leaves it in place.
    const slot = el.querySelector(".sb-dialog-danger__slot");
    expect(slot?.children).toHaveLength(1);
    expect(slot?.firstElementChild === row).toBe(true);
    expect(el.children[1]?.className).toBe("sb-dialog-danger__body");
    el.body = "Another consequence.";
    await flush();
    expect(el.querySelector(".sb-dialog-danger__body")?.textContent).toBe("Another consequence.");
    expect(el.querySelector(".sb-dialog-danger__slot")?.firstElementChild === row).toBe(true);
  });
});

describe("DialogDanger stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("has no width media query and no fixed page width", () => {
    expect(css).not.toMatch(/@media/);
    expect(css).not.toMatch(/(?:^|[;{\s])(?:width|min-width|max-width)\s*:/);
  });

  it("draws the master's card: 406 px cap, 190 px minimum and the danger tone", () => {
    expect(css).toContain(".sb-dialog-danger");
    expect(css).toContain("max-inline-size: 406px");
    expect(css).toContain("min-block-size: 190px");
    expect(css).toContain("border-radius: var(--radius-lg)");
    // The master's two danger fills: the 1 px rule and the primary button.
    expect(css).toContain(".sb-dialog-danger__rule");
    expect(css).toContain("background-color: var(--color-status-danger)");
    expect(css).toContain(".sb-dialog-danger sb-button-primary");
    expect(css).toContain("--action-primary-fill: var(--color-status-danger)");
    // The master's 48 px action box (NFR-63 floor at analysis density).
    expect(css).toContain("min-block-size: 48px");
    // The question slot collapses while nothing asks (Q48 = c, issue 417).
    expect(css).toContain(".sb-dialog-danger__slot:empty");
  });
});

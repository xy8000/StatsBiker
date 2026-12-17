// cmp / notice-row DOM tests (UI-14): the 358 x 44 row anatomy (tone dot,
// label, cause), the Tone=warning default, the label/cause slots hidden on "",
// the one bubbling sb-action a tap emits (the standing row's `reopen`), the
// absence of any action slot in the row (NTC-04 / NTC-01), attribute /
// property reflection and the stylesheet contract.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { noticeFixture } from "../../tests/fixtures/notice";
import { t } from "../copy/strings";
import { Notice } from "./Notice";

const css = stripComments(readCss("src/components/Notice.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): Notice {
  const el = document.createElement("sb-notice") as Notice;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("Notice rendering", () => {
  it("renders one button carrying the tone dot and the two text lines", async () => {
    const el = create(noticeFixture);
    await flush();

    expect(el.classList.contains("sb-notice")).toBe(true);
    expect(el.getAttribute("data-tone")).toBe("danger");
    const buttons = el.querySelectorAll("button");
    expect(buttons).toHaveLength(1);
    const button = buttons[0] as HTMLButtonElement;
    expect(button.type).toBe("button");
    expect(button.className).toBe("sb-notice__button");
    expect(button.children[0]?.className).toBe("sb-notice__dot");
    expect(button.children[1]?.className).toBe("sb-notice__text");
    expect(el.querySelector(".sb-notice__label")?.textContent).toBe("Trainer not responding");
    expect(el.querySelector(".sb-notice__cause")?.textContent).toBe("no sample for 18 s");
    expect(el.querySelector(".sb-notice__dot")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("defaults to the library Tone=warning with the catalogue sample copy", async () => {
    const el = create();
    await flush();

    expect(el.tone).toBe("warning");
    expect(el.getAttribute("data-tone")).toBe("warning");
    expect(el.label).toBe(t("components.notice.label"));
    expect(el.cause).toBe(t("components.notice.cause"));
    expect(el.querySelector(".sb-notice__label")?.textContent).toBe("Stale · 18 s");
    expect(el.querySelector(".sb-notice__cause")?.textContent).toBe("last sample 18 s ago");
    expect(el.action).toBe("notice");
  });

  it("hides a line whose text is emptied and keeps the other", async () => {
    const el = create({ label: "", cause: "condition still stands" });
    await flush();

    expect(el.querySelector<HTMLElement>(".sb-notice__label")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-notice__cause")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-notice__text")?.hidden).toBe(false);

    el.label = "Instructor lost";
    el.cause = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-notice__label")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-notice__cause")?.hidden).toBe(true);
  });

  it("renders no action slot at all (NTC-01: the standing row has no actions)", async () => {
    const el = create(noticeFixture);
    await flush();
    expect(el.querySelectorAll("button")).toHaveLength(1);
    expect(el.querySelectorAll("button:not(.sb-notice__button)")).toHaveLength(0);
    expect(el.querySelector("[data-slot]")).toBeNull();
  });

  it("normalises an unknown tone to warning", async () => {
    const el = create({ tone: "chartreuse" });
    await flush();
    expect(el.tone).toBe("warning");
    expect(el.getAttribute("data-tone")).toBe("warning");
  });

  it("emits one bubbling sb-action { name } when the row is tapped", async () => {
    const el = create(noticeFixture);
    await flush();

    const seen: Array<{ name: string; target: EventTarget | null }> = [];
    el.addEventListener("sb-action", (event) => {
      seen.push({
        name: (event as CustomEvent<{ name: string }>).detail.name,
        target: event.target
      });
    });

    el.querySelector("button")?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await flush();
    expect(seen).toEqual([{ name: "reopenNotice", target: el }]);

    el.action = "reopen";
    await flush();
    el.querySelector("button")?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect(seen).toHaveLength(2);
    expect(seen[1]?.name).toBe("reopen");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(noticeFixture);
    await flush();

    expect(el.getAttribute("tone")).toBe("danger");
    expect(el.getAttribute("label")).toBe("Trainer not responding");
    expect(el.getAttribute("cause")).toBe("no sample for 18 s");
    expect(el.getAttribute("action")).toBe("reopenNotice");

    el.setAttribute("tone", "success");
    el.setAttribute("label", "Back again");
    el.setAttribute("cause", "sample received");
    el.setAttribute("action", "reopenAgain");
    await flush();
    expect(el.tone).toBe("success");
    expect(el.label).toBe("Back again");
    expect(el.cause).toBe("sample received");
    expect(el.action).toBe("reopenAgain");
    expect(el.querySelector(".sb-notice__label")?.textContent).toBe("Back again");
  });
});

describe("Notice stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens and the four tone dots", () => {
    for (const token of [
      "--color-accent-brand",
      "--color-status-danger",
      "--color-status-success",
      "--color-status-warning",
      "--color-text-primary",
      "--color-text-secondary"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).not.toContain("@media");
  });

  it("draws the 44 px row, the 8 px dot at 8, 18 and the two type steps", () => {
    expect(css).toContain("min-block-size: 44px");
    expect(css).toContain("inset-inline-start: 8px");
    expect(css).toContain("inset-block-start: 18px");
    expect(css).toContain("inline-size: 8px");
    expect(css).toContain("block-size: 8px");
    expect(css).toContain("padding-inline-start: 24px");
    expect(css).toContain("font-size: var(--type-label)");
    expect(css).toContain("font-size: var(--type-caption)");
    expect(css).toContain('.sb-notice[data-tone="danger"] .sb-notice__dot');
    expect(css).toContain('.sb-notice[data-tone="success"] .sb-notice__dot');
    expect(css).toContain('.sb-notice[data-tone="info"] .sb-notice__dot');
    expect(css).toContain(".sb-notice [hidden]");
  });

  it("keeps radius.none on the status row (style-guide §5)", () => {
    expect(css).toContain("border-radius: var(--radius-none)");
  });
});

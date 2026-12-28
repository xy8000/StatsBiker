// cmp / notice-badge DOM tests (UI-12): the 44 x 44 button anatomy (icon,
// mark, count pill, cleared token), the Tone=warning default, the count pill
// shown only when set, the cleared state of DSN-03 Resolved, the one
// sb-action a click emits, attribute / property reflection and the
// stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import { colourLiterals, readCss, stripComments, unresolvedVars } from "../../tests/css-contract";
import { noticeBadgeFixture } from "../../tests/fixtures/notice-badge";
import { t } from "../copy/strings";
import { NoticeBadge } from "./NoticeBadge";

const css = stripComments(readCss("src/components/NoticeBadge.css"));
const flush = async (turns = 4): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function create(props: Record<string, unknown> = {}): NoticeBadge {
  const el = document.createElement("sb-notice-badge") as NoticeBadge;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("NoticeBadge rendering", () => {
  it("renders the button with icon, mark, count pill and cleared token", async () => {
    const el = create(noticeBadgeFixture);
    await flush();

    expect(el.classList.contains("sb-notice-badge")).toBe(true);
    const button = el.querySelector("button");
    expect(button).not.toBeNull();
    expect(button?.getAttribute("type")).toBe("button");
    expect(button?.getAttribute("aria-label")).toBe(t("components.noticeBadge.label"));
    expect(button?.children[0]?.className).toBe("sb-notice-badge__icon");
    expect(button?.children[1]?.className).toBe("sb-notice-badge__count");
    expect(button?.children[2]?.className).toBe("sb-notice-badge__cleared");
    expect(el.querySelector(".sb-notice-badge__mark")?.textContent).toBe(
      t("components.noticeBadge.mark")
    );
    expect(el.querySelector(".sb-notice-badge__triangle-path")?.getAttribute("fill")).toBeNull();
    expect(el.getAttribute("data-tone")).toBe("danger");
  });

  it("hides the count pill for a non-numeric count", async () => {
    const el = create({ count: "abc" });
    await flush();

    expect(el.count).toBeNull();
    expect(el.querySelector<HTMLElement>(".sb-notice-badge__count")?.hidden).toBe(true);
  });

  it("defaults to the library Tone=warning with the pill and cleared token hidden", async () => {
    const el = create();
    await flush();

    expect(el.tone).toBe("warning");
    expect(el.getAttribute("data-tone")).toBe("warning");
    expect(el.count).toBeNull();
    expect(el.querySelector<HTMLElement>(".sb-notice-badge__count")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-notice-badge__cleared")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-notice-badge__icon")?.hidden).toBe(false);
    expect(el.action).toBe("notice");
    expect(el.displayLabel).toBe(t("components.noticeBadge.label"));
  });

  it("shows the count pill only when a positive count is set", async () => {
    const el = create(noticeBadgeFixture);
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-notice-badge__count")?.hidden).toBe(false);
    expect(el.querySelector(".sb-notice-badge__count")?.textContent).toBe("3");

    el.count = 0;
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-notice-badge__count")?.hidden).toBe(true);
    expect(el.getAttribute("count")).toBeNull();

    el.count = 2;
    await flush();
    expect(el.querySelector(".sb-notice-badge__count")?.textContent).toBe("2");
  });

  it("replaces the icon with the cleared token in the cleared state (DSN-03 Resolved)", async () => {
    const el = create({ ...noticeBadgeFixture, cleared: true });
    await flush();

    expect(el.classList.contains("sb-notice-badge")).toBe(true);
    expect(el.getAttribute("data-state")).toBe("cleared");
    expect(el.querySelector<HTMLElement>(".sb-notice-badge__icon")?.hidden).toBe(true);
    expect(el.querySelector<HTMLElement>(".sb-notice-badge__cleared")?.hidden).toBe(false);
    expect(el.querySelector(".sb-notice-badge__cleared")?.textContent).toBe("2");

    el.cleared = false;
    el.clearedCount = null;
    await flush();
    expect(el.getAttribute("data-state")).toBe("active");
    expect(el.querySelector<HTMLElement>(".sb-notice-badge__icon")?.hidden).toBe(false);
    expect(el.querySelector<HTMLElement>(".sb-notice-badge__cleared")?.hidden).toBe(true);
    expect(el.clearedCount).toBeNull();
  });

  it("shows the catalogue cleared count while none is set", async () => {
    const el = create({ cleared: true });
    await flush();
    expect(el.querySelector(".sb-notice-badge__cleared")?.textContent).toBe(
      t("components.noticeBadge.clearedCount")
    );
  });

  it("normalises an unknown tone to warning", async () => {
    const el = create({ tone: "chartreuse" });
    await flush();
    expect(el.tone).toBe("warning");
    expect(el.getAttribute("data-tone")).toBe("warning");
  });

  it("emits one bubbling sb-action { name } when the 44 px button is clicked", async () => {
    const el = create(noticeBadgeFixture);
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

    expect(seen).toEqual([{ name: "openNotice", target: el }]);

    el.action = "noticeHidden";
    await flush();
    el.querySelector("button")?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect(seen).toHaveLength(2);
    expect(seen[1]?.name).toBe("noticeHidden");
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create(noticeBadgeFixture);
    await flush();

    expect(el.getAttribute("tone")).toBe("danger");
    expect(el.getAttribute("count")).toBe("3");
    expect(el.getAttribute("cleared-count")).toBe("2");
    expect(el.getAttribute("action")).toBe("openNotice");

    el.setAttribute("tone", "info");
    el.setAttribute("count", "5");
    el.setAttribute("action", "noticeInfo");
    await flush();
    expect(el.tone).toBe("info");
    expect(el.count).toBe(5);
    expect(el.action).toBe("noticeInfo");
    expect(el.querySelector(".sb-notice-badge__count")?.textContent).toBe("5");
  });
});

describe("NoticeBadge stylesheet", () => {
  it("carries no colour literal and every var() resolves", () => {
    expect(colourLiterals(css)).toEqual([]);
    expect(unresolvedVars(css)).toEqual([]);
  });

  it("resolves the contract tokens", () => {
    for (const token of [
      "--color-bg-canvas",
      "--color-bg-raised",
      "--color-status-danger",
      "--color-status-success",
      "--color-status-warning",
      "--color-text-secondary"
    ]) {
      expect(css).toContain(token);
    }
    expect(css).not.toContain("@media");
  });

  it("draws the 44 x 44 box, the four tone rules and the hidden rule", () => {
    expect(css).toContain("inline-size: 44px");
    expect(css).toContain("block-size: 44px");
    expect(css).toContain(".sb-notice-badge [hidden]");
    for (const tone of ["danger", "info", "success", "warning"]) {
      expect(css).toContain(tone === "warning" ? ".sb-notice-badge__triangle-path" : tone);
    }
    expect(css).toContain("font-size: var(--type-title-section)");
    expect(css).toContain("font-size: var(--type-label)");
  });
});

// cmp / screen-header-phone DOM tests (UI-04, issue 495): the three slots in
// fixed order (back, title block, trailing action) with the title block
// holding title over subtitle (style-guide §20), props and attribute reflection,
// `sb-action` from the back and action slots, keyboard reachability of the
// native slot buttons, and the stylesheet contract.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { screenHeaderPhoneFixture } from "../../tests/fixtures/screen-header-phone";
import { t } from "../copy/strings";
import { ScreenHeaderPhone } from "./ScreenHeaderPhone";

const css = stripComments(readCss("src/components/ScreenHeaderPhone.css"));
const iconCss = stripComments(readCss("src/lib/iconButton.css"));
const allCss = `${css}\n${iconCss}`;

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): ScreenHeaderPhone {
  const el = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

function listen(el: Element): {
  events: Array<{ detail: ActionDetail; bubbles: boolean; target: EventTarget | null }>;
} {
  const events: Array<{
    detail: ActionDetail;
    bubbles: boolean;
    target: EventTarget | null;
  }> = [];
  el.addEventListener("sb-action", (event) => {
    const custom = event as CustomEvent<ActionDetail>;
    events.push({ detail: custom.detail, bubbles: custom.bubbles, target: custom.target });
  });
  return { events };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ScreenHeaderPhone slots", () => {
  it("renders back, the title block (title over subtitle) and the action in fixed order", async () => {
    const el = create(screenHeaderPhoneFixture);
    await flush();

    expect(el.classList.contains("sb-screen-header-phone")).toBe(true);
    const classes = [...el.children].map((child) => child.className);
    expect(classes).toEqual([
      "sb-icon-button sb-screen-header-phone__back",
      "sb-screen-header-phone__titles",
      "sb-icon-button sb-screen-header-phone__action"
    ]);
    const titles = el.querySelector(".sb-screen-header-phone__titles");
    expect([...(titles?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-screen-header-phone__title",
      "sb-screen-header-phone__subtitle"
    ]);
  });

  it("renders title and subtitle and hides an empty subtitle", async () => {
    const el = create({ title: "Choose workout", subtitle: "Your workouts" });
    await flush();

    const title = el.querySelector(".sb-screen-header-phone__title");
    const subtitle = el.querySelector<HTMLParagraphElement>(".sb-screen-header-phone__subtitle");
    expect(title?.tagName).toBe("H1");
    expect(title?.textContent).toBe("Choose workout");
    expect(subtitle?.textContent).toBe("Your workouts");
    expect(subtitle?.hidden).toBe(false);

    el.subtitle = "";
    await flush();
    expect(subtitle?.hidden).toBe(true);
  });

  it("ships the master's hidden subtitle and action hidden by default", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-screen-header-phone__title")?.textContent).toBe(
      t("components.screenHeaderPhone.title")
    );
    expect(el.querySelector(".sb-screen-header-phone__title")?.textContent).toBe("Devices");
    expect(el.querySelector<HTMLParagraphElement>(".sb-screen-header-phone__subtitle")?.hidden).toBe(
      true
    );
    expect(el.querySelector<HTMLButtonElement>(".sb-screen-header-phone__action")?.hidden).toBe(
      true
    );
    expect(el.hasAttribute("back")).toBe(false);
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({
      title: "Ready to ride",
      actionLabel: "Quit",
      actionGlyph: "Quit",
      actionName: "quit"
    });
    await flush();

    expect(el.getAttribute("title")).toBe("Ready to ride");
    expect(el.getAttribute("action-label")).toBe("Quit");
    expect(el.getAttribute("action-glyph")).toBe("Quit");
    expect(el.getAttribute("action-name")).toBe("quit");

    el.setAttribute("title", "From markup");
    el.setAttribute("action-label", "Settings");
    await flush();
    expect(el.title).toBe("From markup");
    expect(el.actionLabel).toBe("Settings");
    expect(el.querySelector(".sb-screen-header-phone__title")?.textContent).toBe("From markup");
    expect(
      el.querySelector(".sb-screen-header-phone__action")?.getAttribute("aria-label")
    ).toBe("Settings");
  });
});

describe("ScreenHeaderPhone back slot", () => {
  it("is a keyboard-reachable native button with the catalogue back label", async () => {
    const el = create(screenHeaderPhoneFixture);
    await flush();
    const back = el.querySelector<HTMLButtonElement>(".sb-screen-header-phone__back");
    expect(back?.hidden).toBe(false);
    expect(back?.tagName).toBe("BUTTON");
    expect(back?.getAttribute("type")).toBe("button");
    expect(back?.getAttribute("aria-label")).toBe(t("common.back"));
    expect(back?.querySelector(".sb-screen-header-phone__back-glyph")?.textContent).toBe(
      t("components.screenHeaderPhone.backGlyph")
    );

    back?.focus();
    expect(document.activeElement).toBe(back);
  });

  it("emits one bubbling sb-action back from the header", async () => {
    const el = create(screenHeaderPhoneFixture);
    await flush();
    const { events } = listen(el.parentElement ?? el);

    el.querySelector<HTMLButtonElement>(".sb-screen-header-phone__back")?.click();

    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: "back" });
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });
});

describe("ScreenHeaderPhone action slot", () => {
  it("turns on with action-label, shows the catalogue glyph and emits action-name", async () => {
    const el = create(screenHeaderPhoneFixture);
    await flush();

    const action = el.querySelector<HTMLButtonElement>(".sb-screen-header-phone__action");
    expect(action?.hidden).toBe(false);
    expect(action?.getAttribute("aria-label")).toBe(screenHeaderPhoneFixture.actionLabel);
    expect(
      el.querySelector(".sb-screen-header-phone__action-glyph")?.textContent
    ).toBe(t("components.screenHeaderPhone.actionGlyph"));
    expect(el.querySelector(".sb-screen-header-phone__action-glyph")?.textContent).toBe("⚙");

    const { events } = listen(el.parentElement ?? el);
    action?.click();
    expect(events).toHaveLength(1);
    expect(events[0]?.detail).toEqual({ name: screenHeaderPhoneFixture.actionName });
    expect(events[0]?.target).toBe(el);
  });

  it("defaults the action name to `action` and accepts a text action glyph", async () => {
    const el = create({ actionLabel: "Quit", actionGlyph: "Quit" });
    await flush();

    const glyph = el.querySelector(".sb-screen-header-phone__action-glyph");
    expect(glyph?.textContent).toBe("Quit");

    const { events } = listen(el);
    el.querySelector<HTMLButtonElement>(".sb-screen-header-phone__action")?.click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "action" }]);
  });

  it("is keyboard reachable and hides again when the label is cleared", async () => {
    const el = create(screenHeaderPhoneFixture);
    await flush();
    const action = el.querySelector<HTMLButtonElement>(".sb-screen-header-phone__action");
    action?.focus();
    expect(document.activeElement).toBe(action);

    el.actionLabel = "";
    await flush();
    expect(action?.hidden).toBe(true);
    expect(el.getAttribute("action-label")).toBe("");
  });
});

describe("ScreenHeaderPhone prop getters", () => {
  it("reads back the trailing action glyph and action name", async () => {
    const el = create({ actionLabel: "Details", actionGlyph: "›", actionName: "details" });
    await flush();
    expect(el.actionGlyph).toBe("›");
    expect(el.actionName).toBe("details");
    expect(el.getAttribute("action-glyph")).toBe("›");
    expect(el.getAttribute("action-name")).toBe("details");
  });
});

describe("ScreenHeaderPhone stylesheet", () => {
  it("resolves only tokens (no colour literal, size or duration)", () => {
    expect(colourLiterals(allCss)).toEqual([]);
    const withoutBorders = allCss.replace(/border(?:-[a-z]+)*:\s*[^;]*;/g, "");
    expect(withoutBorders).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("uses the contract's text tokens and the type scale of the master", () => {
    for (const token of [
      "--color-text-primary",
      "--color-text-secondary",
      "--type-title-screen",
      "--type-body-small",
      "--type-body-small-line-height",
      "--space-7",
      "--space-2",
      "--space-1"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
    // No surface or stroke of its own: the phone header sits on the canvas.
    expect(css).not.toContain("background");
    expect(css).not.toContain("--color-bg-surface");
    expect(css).not.toContain("--color-border-subtle");
  });

  it("stacks title over subtitle in the title block and never truncates (issue 495)", () => {
    expect(css).toMatch(
      /\.sb-screen-header-phone__titles\s*\{[^}]*flex-direction:\s*column/
    );
    expect(css).toMatch(
      /\.sb-screen-header-phone__titles\s*\{[^}]*gap:\s*var\(--space-1\)/
    );
    expect(css).toMatch(/\.sb-screen-header-phone__titles\s*\{[^}]*flex:\s*1 1 auto/);
    expect(css).toMatch(/\.sb-screen-header-phone__title\s*\{[^}]*flex:\s*0 0 auto/);
    expect(css).toMatch(/\.sb-screen-header-phone__subtitle\s*\{[^}]*flex:\s*0 0 auto/);
    // The subtitle wraps on its own line; it is never ellipsised or clamped.
    expect(css).not.toContain("white-space");
    expect(css).not.toContain("text-overflow");
    expect(css).not.toContain("line-clamp");
  });

  it("sizes the slot controls from the NFR-63 density tokens", () => {
    expect(iconCss).toContain("var(--density-target-min)");
    expect(iconCss).toContain("var(--color-text-secondary)");
    expect(iconCss).toContain("var(--type-title-section)");
  });

  it("honours the hidden attribute for the collapsed slots", () => {
    expect(css).toContain(".sb-screen-header-phone [hidden]");
    expect(css).toContain("display: none;");
  });

  it("references only names of the code token set", () => {
    expect(unresolvedVars(allCss)).toEqual([]);
  });
});

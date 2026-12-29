// <sb-settings-card> — the one card template of the Settings screen
// (moved unchanged out of `Settings.test.ts`).

import { afterEach, describe, expect, it } from "vitest";
import { SettingsCard } from "./SettingsCard";

const flush = async (turns = 40): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function text(root: ParentNode, selector: string): string | null {
  return root.querySelector(selector)?.textContent ?? null;
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("SettingsCard — the one card template", () => {
  it("renders a bare card with every slot hidden and fills it from props", async () => {
    const host = document.createElement("div");
    document.body.append(host);
    const element = document.createElement("sb-settings-card") as SettingsCard;
    host.append(element);
    await flush();
    expect(element.classList.contains("sb-settings-card")).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__label")?.hidden).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__value")?.hidden).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__caption")?.hidden).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__action")?.hidden).toBe(true);

    element.applyProps({
      label: "FTP",
      value: "200",
      unit: "W",
      caption: "defaults to 200 W",
      actionLabel: "Edit",
      actionName: "editFtp"
    });
    await flush();
    expect(element.getAttribute("label")).toBe("FTP");
    expect(element.querySelector(".sb-settings-card__label")?.textContent).toBe("FTP");
    expect(text(element, ".sb-settings-card__number")).toBe("200");
    expect(text(element, ".sb-settings-card__unit")).toBe("W");
    expect(element.querySelector<HTMLElement>(".sb-settings-card__unit")?.hidden).toBe(false);
    expect(text(element, ".sb-settings-card__caption")).toBe("defaults to 200 W");
    const button = element.actionButton;
    expect(element.actionLabel).toBe("Edit");
    expect(button.getAttribute("label")).toBe("Edit");
    expect(button.getAttribute("action")).toBe("editFtp");

    // Re-applying the same values is a no-op; the card stays filled.
    element.applyProps({ value: "200", unit: "W", caption: "defaults to 200 W" });
    await flush();
    expect(element.querySelector<HTMLElement>(".sb-settings-card__value")?.hidden).toBe(false);

    // muted toggles the `Not set` state and reflects the attribute.
    element.muted = true;
    await flush();
    expect(element.hasAttribute("muted")).toBe(true);
    element.muted = true;
    await flush();
    expect(element.hasAttribute("muted")).toBe(true);
    element.muted = false;
    await flush();
    expect(element.hasAttribute("muted")).toBe(false);

    // Clearing the props hides them; an empty action name drops the attribute.
    element.applyProps({
      label: "",
      value: "",
      unit: "",
      caption: "",
      actionLabel: "",
      actionName: ""
    });
    await flush();
    expect(element.querySelector<HTMLElement>(".sb-settings-card__value")?.hidden).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__action")?.hidden).toBe(true);
    expect(element.actionButton.hasAttribute("action")).toBe(false);

    // Attributes written from outside flow through the property setters.
    element.setAttribute("action-name", "openThing");
    element.setAttribute("muted", "");
    await flush();
    expect(element.actionName).toBe("openThing");
    expect(element.muted).toBe(true);

    // The body slot survives a render (render never clears it).
    const slot = element.bodySlot;
    const child = document.createElement("span");
    child.textContent = "bands";
    slot.append(child);
    element.applyProps({ value: "7" });
    await flush();
    expect(element.bodySlot.contains(child)).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__value")?.hidden).toBe(false);

    // Issue 497: the title is an `h3` (15/600) — never a second SectionLabel
    // overline; the `lines` / `credential-state` props are gone with the Sync card.
    const title = element.querySelector<HTMLElement>(".sb-settings-card__label");
    expect(title?.tagName).toBe("H3");
    expect(element.querySelector("sb-section-label")).toBeNull();
    expect(element.hasAttribute("credential-state")).toBe(false);
    expect(element.querySelector(".sb-settings-card__line")).toBeNull();
  });

  it("emits its action button's sb-action", async () => {
    const host = document.createElement("div");
    document.body.append(host);
    const element = document.createElement("sb-settings-card") as SettingsCard;
    host.append(element);
    element.applyProps({ actionLabel: "Change…", actionName: "editRetention" });
    await flush();
    const seen: unknown[] = [];
    host.addEventListener("sb-action", (event) => seen.push((event as CustomEvent).detail));
    click(element.actionButton);
    expect(seen).toEqual([{ name: "editRetention" }]);
  });
});

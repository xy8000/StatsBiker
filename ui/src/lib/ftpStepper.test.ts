// <sb-ftp-stepper> — the shared four-button FTP stepper (operator report
// 2026-12-20): the wide pre-ride check and the Settings FTP dialog mount the
// same component. DOM tests of the props, the attribute round trip, the two
// value modes (display / editable), the per-button bounds and the emitted
// actions.

import { afterEach, describe, expect, it } from "vitest";
import {
  FtpStepper,
  FTP_STEPS,
  ftpStepGlyph,
  ftpStepLabel
} from "./ftpStepper";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function createStepper(): { host: HTMLDivElement; stepper: FtpStepper; seen: unknown[] } {
  document.body.replaceChildren();
  const host = document.createElement("div");
  document.body.append(host);
  const stepper = document.createElement("sb-ftp-stepper") as FtpStepper;
  const seen: unknown[] = [];
  host.addEventListener("sb-action", (event) => {
    seen.push((event as CustomEvent).detail);
  });
  host.append(stepper);
  return { host, stepper, seen };
}

function stepButton(stepper: FtpStepper, delta: number): HTMLButtonElement {
  const button = stepper.querySelector<HTMLButtonElement>(
    `.sb-ftp-stepper__step[data-ftp-delta="${delta}"]`
  );
  if (button === null) throw new Error(`step ${delta} missing`);
  return button;
}

function click(element: Element): void {
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("FtpStepper helpers", () => {
  it("exports the four deltas and their glyph and accessible name", () => {
    expect(FTP_STEPS).toEqual([-5, -1, 1, 5]);
    expect(FTP_STEPS.map((delta) => ftpStepGlyph(delta))).toEqual(["−5", "−1", "+1", "+5"]);
    expect(ftpStepLabel(-5)).toBe("Decrease FTP by 5 W");
    expect(ftpStepLabel(-1)).toBe("Decrease FTP by 1 W");
    expect(ftpStepLabel(1)).toBe("Increase FTP by 1 W");
    expect(ftpStepLabel(5)).toBe("Increase FTP by 5 W");
  });
});

describe("<sb-ftp-stepper>", () => {
  it("renders the four step buttons around the display value slot", async () => {
    const { stepper } = createStepper();
    stepper.applyProps({ label: "FTP", value: 225, min: 150, max: 400 });
    await flush();

    expect(stepper.classList.contains("sb-ftp-stepper")).toBe(true);
    const label = stepper.querySelector<HTMLElement>(".sb-ftp-stepper__label");
    expect(label?.hidden).toBe(false);
    expect(label?.textContent).toBe("FTP");
    expect(stepper.querySelector<HTMLElement>(".sb-ftp-stepper__value")?.textContent).toBe("225");
    expect(stepper.querySelector<HTMLElement>(".sb-ftp-stepper__unit")?.textContent).toBe("W");
    expect(stepper.querySelector<HTMLElement>(".sb-ftp-stepper__input")?.hidden).toBe(true);

    const controls = stepper.querySelector(".sb-ftp-stepper__controls");
    expect([...(controls?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-ftp-stepper__group",
      "sb-ftp-stepper__value-slot",
      "sb-ftp-stepper__group sb-ftp-stepper__group-plus"
    ]);
    const buttons = [...stepper.querySelectorAll<HTMLButtonElement>(".sb-ftp-stepper__step")];
    expect(buttons.map((button) => button.textContent)).toEqual(["−5", "−1", "+1", "+5"]);
    expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual([
      "Decrease FTP by 5 W",
      "Decrease FTP by 1 W",
      "Increase FTP by 1 W",
      "Increase FTP by 5 W"
    ]);
    expect(buttons.map((button) => button.disabled)).toEqual([false, false, false, false]);
  });

  it("emits one bubbling sb-action per enabled press with its delta", async () => {
    const { stepper, seen } = createStepper();
    stepper.applyProps({ value: 225, min: 150, max: 400 });
    await flush();

    click(stepButton(stepper, -5));
    click(stepButton(stepper, -1));
    click(stepButton(stepper, 1));
    click(stepButton(stepper, 5));
    expect(seen).toEqual([
      { name: "ftpDecrease", delta: -5 },
      { name: "ftpDecrease", delta: -1 },
      { name: "ftpIncrease", delta: 1 },
      { name: "ftpIncrease", delta: 5 }
    ]);
  });

  it("honours custom action names and falls back to the defaults", async () => {
    const { stepper, seen } = createStepper();
    stepper.applyProps({ value: 225, decreaseName: "stepDown", increaseName: "stepUp" });
    await flush();
    click(stepButton(stepper, 5));
    expect(seen).toEqual([{ name: "stepUp", delta: 5 }]);

    stepper.decreaseName = "";
    stepper.increaseName = "  ";
    expect(stepper.decreaseName).toBe("ftpDecrease");
    expect(stepper.increaseName).toBe("ftpIncrease");
    // Assigning the same values again is a no-op.
    stepper.decreaseName = "";
    stepper.increaseName = "";
    await flush();
  });

  it("disables each step that cannot move the value any more (WKT-08)", async () => {
    const { stepper, seen } = createStepper();
    stepper.applyProps({ value: 150, min: 150, max: 400 });
    await flush();
    expect([-5, -1, 1, 5].map((delta) => stepButton(stepper, delta).disabled)).toEqual([
      true,
      true,
      false,
      false
    ]);
    click(stepButton(stepper, -5));
    click(stepButton(stepper, -1));
    expect(seen).toEqual([]);

    stepper.value = 400;
    await flush();
    expect([-5, -1, 1, 5].map((delta) => stepButton(stepper, delta).disabled)).toEqual([
      false,
      false,
      true,
      true
    ]);
    click(stepButton(stepper, 5));
    expect(seen).toEqual([]);

    // A non-numeric value disables every step.
    stepper.value = "";
    await flush();
    expect([-5, -1, 1, 5].map((delta) => stepButton(stepper, delta).disabled)).toEqual([
      true,
      true,
      true,
      true
    ]);

    // An overflowingly long digit string parses to a non-finite number and
    // disables every step too (never NaN-dependent bounds).
    stepper.value = "9".repeat(400);
    await flush();
    expect([-5, -1, 1, 5].map((delta) => stepButton(stepper, delta).disabled)).toEqual([
      true,
      true,
      true,
      true
    ]);
  });

  it("switches to the editable number field and syncs the draft and bounds", async () => {
    const { stepper, host } = createStepper();
    const inputs: string[] = [];
    host.addEventListener("input", (event) => {
      inputs.push((event.target as HTMLInputElement).value);
    });
    stepper.applyProps({ value: "200", min: 150, max: 400, editable: true });
    await flush();

    const input = stepper.querySelector<HTMLInputElement>(".sb-ftp-stepper__input");
    const value = stepper.querySelector<HTMLElement>(".sb-ftp-stepper__value");
    expect(stepper.hasAttribute("editable")).toBe(true);
    expect(input?.hidden).toBe(false);
    expect(value?.hidden).toBe(true);
    expect(input?.getAttribute("type")).toBe("number");
    expect(input?.getAttribute("min")).toBe("150");
    expect(input?.getAttribute("max")).toBe("400");
    expect(input?.getAttribute("aria-label")).toBe("FTP in watts");
    expect(stepper.input).toBe(input);
    expect(input?.value).toBe("200");

    // Typing bubbles the native input event and syncs the component's value
    // and per-button bounds.
    if (input === null || input === undefined) throw new Error("input missing");
    input.value = "400";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    await flush();
    expect(stepper.value).toBe("400");
    expect(stepButton(stepper, 1).disabled).toBe(true);
    expect(stepButton(stepper, 5).disabled).toBe(true);
    expect(stepButton(stepper, -1).disabled).toBe(false);
    expect(inputs).toEqual(["400"]);

    // The native input event keeps bubbling to the host (the screen owns the
    // draft); the component's value stays the same text.
    input.dispatchEvent(new Event("input", { bubbles: true }));
    await flush();
    expect(stepper.value).toBe("400");
    expect(inputs).toEqual(["400", "400"]);

    // Focus lands in the field for the dialog's first-control focus.
    stepper.focusInput();
    expect(document.activeElement).toBe(input);
  });

  it("reflects attributes and ignores invalid or unchanged prop writes", async () => {
    const { stepper } = createStepper();
    stepper.setAttribute("value", "230");
    stepper.setAttribute("min", "160");
    stepper.setAttribute("max", "380");
    stepper.setAttribute("label", "FTP");
    stepper.setAttribute("editable", "");
    await flush();
    expect(stepper.value).toBe("230");
    expect(stepper.min).toBe(160);
    expect(stepper.max).toBe(380);
    expect(stepper.label).toBe("FTP");
    expect(stepper.editable).toBe(true);

    stepper.value = 230;
    stepper.min = 160;
    stepper.max = 380;
    stepper.label = "FTP";
    stepper.editable = true;
    stepper.min = "not-a-number";
    stepper.max = null;
    stepper.value = undefined;
    stepper.label = null;
    stepper.editable = false;
    await flush();
    expect(stepper.min).toBe(160);
    expect(stepper.max).toBe(380);
    expect(stepper.value).toBe("");
    expect(stepper.label).toBe("");
    expect(stepper.editable).toBe(false);
    expect(stepper.querySelector<HTMLElement>(".sb-ftp-stepper__input")?.hidden).toBe(true);
  });

  it("ignores clicks outside a step button, on a disabled button and on a non-numeric delta", async () => {
    const { stepper, seen } = createStepper();
    stepper.applyProps({ value: 150, min: 150, max: 400 });
    await flush();

    // A click on the value slot emits nothing.
    const slot = stepper.querySelector(".sb-ftp-stepper__value-slot");
    if (slot === null) throw new Error("value slot missing");
    click(slot);

    // A disabled step button emits nothing.
    click(stepButton(stepper, -5));

    // A button with a non-numeric data delta emits nothing.
    const stray = document.createElement("button");
    stray.setAttribute("data-ftp-delta", "far");
    stepper.querySelector(".sb-ftp-stepper__controls")?.append(stray);
    click(stray);
    expect(seen).toEqual([]);
  });
});

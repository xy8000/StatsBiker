// SbElement base-class DOM tests (UI-03): attribute/property reflection, the
// one-render-per-microtask batch, emit() and applyProps().

import { describe, expect, it } from "vitest";
import {
  SbElement,
  reconcileKeyedChildren,
  removeAttributeIfPresent,
  setAttributeIfChanged,
  setClassIfChanged,
  setHiddenIfChanged,
  setTextIfChanged,
  toCamelCase
} from "./element";

class TestCard extends SbElement {
  static observedAttributes = ["title", "disabled", "data-count"];
  static booleanAttributes = ["disabled"];

  renders = 0;
  #title = "";
  #disabled = false;
  #dataCount = "";

  get title(): string {
    return this.#title;
  }

  set title(value: string) {
    if (value === this.#title) return;
    this.#title = value;
    this.reflectString("title", value);
    this.requestRender();
  }

  get disabled(): boolean {
    return this.#disabled;
  }

  set disabled(value: boolean) {
    const next = Boolean(value);
    if (next === this.#disabled) return;
    this.#disabled = next;
    this.reflectBoolean("disabled", next);
    this.requestRender();
  }

  get dataCount(): string {
    return this.#dataCount;
  }

  set dataCount(value: string) {
    if (value === this.#dataCount) return;
    this.#dataCount = value;
    this.requestRender();
  }

  protected render(): void {
    this.renders += 1;
    this.textContent = `${this.#title}|${this.#disabled}|${this.#dataCount}`;
  }
}

if (!customElements.get("sb-test-card")) {
  customElements.define("sb-test-card", TestCard);
}

const create = (): TestCard => document.createElement("sb-test-card") as TestCard;
const flush = async (): Promise<void> => {
  await Promise.resolve();
};

describe("SbElement attribute/property reflection", () => {
  it("bridges kebab-case attributes to camelCase properties", () => {
    expect(toCamelCase("data-count")).toBe("dataCount");
    expect(toCamelCase("label")).toBe("label");

    const el = create();
    el.setAttribute("data-count", "7");
    expect(el.dataCount).toBe("7");
  });

  it("reflects a property setter into its attribute", () => {
    const el = create();
    el.title = "Hello";
    expect(el.getAttribute("title")).toBe("Hello");

    el.disabled = true;
    expect(el.hasAttribute("disabled")).toBe(true);
    el.disabled = false;
    expect(el.hasAttribute("disabled")).toBe(false);
  });

  it("writes an observed attribute back to the property", () => {
    const el = create();
    el.setAttribute("title", "From markup");
    expect(el.title).toBe("From markup");

    el.setAttribute("disabled", "");
    expect(el.disabled).toBe(true);
    el.removeAttribute("disabled");
    expect(el.disabled).toBe(false);
  });

  it("ignores observed attributes that are not a property", async () => {
    class Quiet extends SbElement {
      static observedAttributes = ["unknown-attr"];
      protected render(): void {}
    }
    if (!customElements.get("sb-test-quiet")) customElements.define("sb-test-quiet", Quiet);
    const el = document.createElement("sb-test-quiet") as Quiet;
    expect(() => el.setAttribute("unknown-attr", "x")).not.toThrow();
    await flush();
  });
});

describe("SbElement render batching", () => {
  it("renders once for many changes inside one tick", async () => {
    const el = create();
    el.title = "a";
    el.title = "b";
    el.disabled = true;
    el.setAttribute("data-count", "3");

    expect(el.renders).toBe(0);
    await flush();
    expect(el.renders).toBe(1);
    expect(el.textContent).toBe("b|true|3");

    el.title = "c";
    await flush();
    expect(el.renders).toBe(2);
  });

  it("renders once for an applyProps call with several props", async () => {
    const el = create();
    el.applyProps({ title: "Card", disabled: true, dataCount: "9" });
    expect(el.title).toBe("Card");
    expect(el.disabled).toBe(true);
    expect(el.getAttribute("title")).toBe("Card");
    expect(el.hasAttribute("disabled")).toBe(true);
    expect(el.renders).toBe(0);
    await flush();
    expect(el.renders).toBe(1);
  });

  it("skips undefined props in applyProps", async () => {
    const el = create();
    el.applyProps({ title: "Kept", disabled: undefined });
    await flush();
    expect(el.title).toBe("Kept");
    expect(el.disabled).toBe(false);
  });

  it("schedules a render when connected", async () => {
    const el = create();
    document.body.appendChild(el);
    expect(el.renders).toBe(0);
    await flush();
    expect(el.renders).toBe(1);
    el.remove();
  });
});

describe("write-on-change DOM helpers (the poll must not churn button DOM)", () => {
  it("replaces a text node only when the text actually changes", () => {
    const el = document.createElement("button");
    setTextIfChanged(el, "10 min");
    const first = el.firstChild;
    expect(el.textContent).toBe("10 min");
    setTextIfChanged(el, "10 min");
    // Same text: the text node identity is kept (no click target churn).
    expect(el.firstChild).toBe(first);
    setTextIfChanged(el, "Full workout");
    expect(el.textContent).toBe("Full workout");
    expect(el.firstChild).not.toBe(first);
  });

  it("writes attributes, classes and hidden only when they differ", () => {
    const el = document.createElement("div");
    setAttributeIfChanged(el, "data-mode", "whole");
    expect(el.getAttribute("data-mode")).toBe("whole");
    const mutations: MutationRecord[] = [];
    const observer = new MutationObserver((records) => mutations.push(...records));
    observer.observe(el, { attributes: true, attributeFilter: ["data-mode"] });
    setAttributeIfChanged(el, "data-mode", "whole");
    setHiddenIfChanged(el, false);
    setClassIfChanged(el, "is-on", false);
    expect(mutations).toHaveLength(0);
    observer.disconnect();

    setAttributeIfChanged(el, "data-mode", "10min");
    expect(el.getAttribute("data-mode")).toBe("10min");

    setHiddenIfChanged(el, true);
    expect(el.hidden).toBe(true);
    setHiddenIfChanged(el, false);
    expect(el.hidden).toBe(false);

    setClassIfChanged(el, "is-on", true);
    expect(el.classList.contains("is-on")).toBe(true);
    setClassIfChanged(el, "is-on", false);
    expect(el.classList.contains("is-on")).toBe(false);
  });

  it("removes an attribute only when it is present", () => {
    const el = document.createElement("div");
    el.setAttribute("data-playhead", "75");
    removeAttributeIfPresent(el, "data-playhead");
    expect(el.hasAttribute("data-playhead")).toBe(false);
    removeAttributeIfPresent(el, "data-playhead");
    expect(el.hasAttribute("data-playhead")).toBe(false);
  });
});

describe("SbElement emit", () => {
  it("dispatches a bubbling CustomEvent with the detail", () => {
    const parent = document.createElement("div");
    const el = create();
    parent.appendChild(el);
    document.body.appendChild(parent);

    const seen: Array<{ name: string; detail: unknown; target: EventTarget | null }> = [];
    parent.addEventListener("sb-action", (event) => {
      seen.push({
        name: event.type,
        detail: (event as CustomEvent).detail,
        target: event.target
      });
    });

    el.emit("sb-action", { name: "go" });
    expect(seen).toHaveLength(1);
    expect(seen[0]?.name).toBe("sb-action");
    expect(seen[0]?.detail).toEqual({ name: "go" });
    expect(seen[0]?.target).toBe(el);

    el.emit("sb-action");
    expect(seen).toHaveLength(2);
    expect(seen[1]?.detail).toBeNull();
    parent.remove();
  });
});

describe("change-aware applyProps and keyed reconcile (issue 731)", () => {
  it("does not queue a render when applyProps re-assigns unchanged props", async () => {
    const el = create();
    el.applyProps({ title: "Card", disabled: true, dataCount: "9" });
    await flush();
    expect(el.renders).toBe(1);
    el.applyProps({ title: "Card", disabled: true, dataCount: "9" });
    await flush();
    expect(el.renders).toBe(1);
    el.applyProps({ title: "Next" });
    await flush();
    expect(el.renders).toBe(2);
  });

  it("keeps, replaces, reorders and drops keyed children without touching kept nodes", () => {
    const host = document.createElement("div");
    document.body.append(host);
    const rows = [
      { key: "a", signature: "a1", build: () => document.createElement("span") },
      { key: "b", signature: "b1", build: () => document.createElement("span") }
    ];
    reconcileKeyedChildren(host, rows);
    const first = host.children[0];
    const second = host.children[1];
    expect([...host.children].map((c) => (c as HTMLElement).dataset.rowKey)).toEqual(["a", "b"]);

    // Same keys + signatures: nodes are left untouched.
    reconcileKeyedChildren(host, rows);
    expect(host.children[0]).toBe(first);
    expect(host.children[1]).toBe(second);

    // A changed signature replaces only that row.
    reconcileKeyedChildren(host, [
      { key: "a", signature: "a2", build: () => document.createElement("span") },
      rows[1]!
    ]);
    expect(host.children[0]).not.toBe(first);
    expect(host.children[1]).toBe(second);
    const replaced = host.children[0];

    // A reordered list moves the kept nodes (no rebuild).
    reconcileKeyedChildren(host, [
      { key: "b", signature: "b1", build: () => document.createElement("span") },
      { key: "a", signature: "a2", build: () => document.createElement("span") }
    ]);
    expect(host.children[0]).toBe(second);
    expect(host.children[1]).toBe(replaced);

    // A vanished key is dropped; a new key is built at its position.
    const stale = document.createElement("span");
    host.append(stale);
    reconcileKeyedChildren(host, [
      { key: "b", signature: "b1", build: () => document.createElement("span") },
      { key: "c", signature: "c1", build: () => document.createElement("span") }
    ]);
    expect([...host.children].map((c) => (c as HTMLElement).dataset.rowKey)).toEqual(["b", "c"]);
    expect(host.children[0]).toBe(second);
    expect(stale.isConnected).toBe(false);
    host.remove();
  });
});

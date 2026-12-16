import { describe, expect, it } from "vitest";
import { mount } from "./main";

class TestElement extends HTMLElement {}

if (!customElements.get("sb-test-element")) {
  customElements.define("sb-test-element", TestElement);
}

describe("ui test runner", () => {
  it("mounts a custom element in the DOM", () => {
    const element = document.createElement("sb-test-element");
    document.body.appendChild(element);
    expect(element).toBeInstanceOf(TestElement);
    expect(document.body.contains(element)).toBe(true);
    element.remove();
  });

  it("mounts the app shell stub into a root element", () => {
    const root = document.createElement("main");
    mount(root);
    const shell = root.querySelector("sb-app-shell");
    expect(shell).not.toBeNull();
    expect(shell?.textContent).toBe("StatsBiker");
  });
});

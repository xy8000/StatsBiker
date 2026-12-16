import { afterEach, describe, expect, it } from "vitest";
import { SbAppShell } from "./app";
import { setTransport } from "./ipc";
import { mount } from "./main";

class TestElement extends HTMLElement {}

if (!customElements.get("sb-test-element")) {
  customElements.define("sb-test-element", TestElement);
}

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

afterEach(() => {
  document.body.replaceChildren();
  window.history.replaceState({}, "", "/");
  setTransport(null);
});

describe("ui test runner", () => {
  it("mounts a custom element in the DOM", () => {
    const element = document.createElement("sb-test-element");
    document.body.appendChild(element);
    expect(element).toBeInstanceOf(TestElement);
    expect(document.body.contains(element)).toBe(true);
    element.remove();
  });

  it("mounts the app shell into a root element", async () => {
    const root = document.createElement("main");
    document.body.appendChild(root);
    mount(root);

    const shell = root.querySelector("sb-app-shell");
    expect(shell).not.toBeNull();
    expect(shell).toBeInstanceOf(SbAppShell);

    // No bridge and no fixture: the shell shows its error state, it does not throw.
    await flush();
    expect((shell as SbAppShell).error).toEqual({
      message: "not running inside the shell",
      retryable: false
    });
  });

  it("passes the ?route=&fixture= dev harness to the shell", async () => {
    window.history.replaceState({}, "", "/?route=preRide&fixture=default");
    const root = document.createElement("main");
    document.body.appendChild(root);
    mount(root);

    const shell = root.querySelector("sb-app-shell") as SbAppShell;
    expect(shell.getAttribute("route")).toBe("preRide");
    expect(shell.getAttribute("fixture")).toBe("default");

    await flush();
    expect(shell.error).toBeNull();
    expect(shell.querySelector("sb-screen-pre-ride-check")).not.toBeNull();
  });
});

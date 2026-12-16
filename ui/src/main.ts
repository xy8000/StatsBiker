// Entry point for the web UI. The generated token layer loads first, then the
// hand-written semantic layer; UI-06 replaces the shell stub with the routed
// <sb-app-shell>.
import "./theme/tokens.generated.css";
import "./theme/semantic.css";

export function mount(root: HTMLElement = document.body): void {
  const shell = document.createElement("sb-app-shell");
  shell.textContent = "StatsBiker";
  root.appendChild(shell);
}

const appRoot = document.getElementById("app");
if (appRoot) {
  mount(appRoot);
}

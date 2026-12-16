// Entry point for the web UI. The generated token layer loads first, then the
// hand-written semantic layer, then the base theme (reset, grid, focus,
// motion); UI-06 replaces the shell stub with the routed <sb-app-shell>.
import "./theme/tokens.generated.css";
import "./theme/semantic.css";
import "./theme/base.css";
// UI-03 registers the first contract component; screens compose it from UI-07
// on. Importing it here keeps its CSS in the production build from day one.
import "./components/ButtonPrimary";

export function mount(root: HTMLElement = document.body): void {
  const shell = document.createElement("sb-app-shell");
  shell.textContent = "StatsBiker";
  root.appendChild(shell);
}

const appRoot = document.getElementById("app");
if (appRoot) {
  mount(appRoot);
}

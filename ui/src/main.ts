// Entry point for the web UI. The generated token layer loads first, then the
// hand-written semantic layer, then the base theme (reset, grid, focus,
// motion); UI-06 replaces the shell stub with the routed <sb-app-shell>.
import "./theme/tokens.generated.css";
import "./theme/semantic.css";
import "./theme/base.css";
// Contract components: UI-03 registered ButtonPrimary, UI-04 the chrome and
// action set, UI-05 the bars, rows and chips. Importing them here keeps their
// CSS in the production build from day one; screens compose them from UI-07
// on.
import "./components/ButtonPrimary";
import "./components/ButtonSecondary";
import "./components/MenuButton";
import "./components/FocusRing";
import "./components/ScreenHeader";
import "./components/ScreenHeaderPhone";
import "./components/BottomBarTwoAction";
import "./components/BottomBarThreeAction";
import "./components/SectionLabel";
import "./components/ListTile";
import "./components/DeviceChip";
import "./components/StatusChip";
import "./components/EmptyState";

export function mount(root: HTMLElement = document.body): void {
  const shell = document.createElement("sb-app-shell");
  shell.textContent = "StatsBiker";
  root.appendChild(shell);
}

const appRoot = document.getElementById("app");
if (appRoot) {
  mount(appRoot);
}

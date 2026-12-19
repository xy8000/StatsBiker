// Shared placeholder screen for the three v0.2 routes (UI-24).
//
// The shell routes `history`, `detail` and `settings` exist before their
// screens land: UI-25 fills History (compact 13 + wide L12), UI-27 fills
// RideDetail (L11) and UI-30/UI-31 fill Settings. Until then each screen
// module delegates mount/update/unmount here so the routes boot in the fixture
// harness at the six NFR-63 widths and the navigation wiring is testable.
//
// Compact/medium: the contract ScreenHeaderPhone (title, back on the routes
// with a parent in the route table), an empty placeholder body and — on
// `history` — the phone tab bar (Q27 = a: the bar sits on home and history).
// Wide: the screen reports `data-layout="wide"` and draws only the placeholder
// body; the LaptopShell header and NavRail carry title and navigation. The
// placeholder body holds no text and no control, so a later card can replace
// the module without carrying copy or a click surface forward.
//
// `sb-action { name: "back" }` from the header bubbles to the shell, which
// resolves the route table back edge (detail → history, settings → where it
// was entered from); the placeholder carries no back logic of its own.

import "./placeholder.css";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { t, type StringKey } from "../copy/strings";
import { SbTabBar, type TabBarItem } from "../lib/tabBar";
import type { Screen, ScreenContext } from "./screen";

export interface PlaceholderSpec {
  /** Surface name of the screen element: `<sb-screen-<surface>>`. */
  surface: string;
  /** Catalogue key of the header title (compact) — the same as the wide title. */
  titleKey: StringKey;
  /** Whether the compact header shows the back control (routes with a parent). */
  back: boolean;
  /** Phone tab bar active slot, when the route draws the bar (Q27 = a). */
  tab?: TabBarItem;
}

export function createPlaceholderScreen(spec: PlaceholderSpec): Screen {
  let element: HTMLElement | null = null;

  return {
    mount(root: HTMLElement, ctx: ScreenContext): void {
      const screen = document.createElement(`sb-screen-${spec.surface}`);
      screen.className = `sb-screen sb-screen-${spec.surface}`;
      screen.setAttribute("data-route", ctx.route);

      if (ctx.wide === true) {
        screen.setAttribute("data-layout", "wide");
        const body = document.createElement("div");
        body.className = "sb-placeholder sb-placeholder-wide";
        screen.append(body);
      } else {
        screen.setAttribute("data-layout", "compact");
        const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
        header.classList.add("sb-placeholder__header");
        header.applyProps({ title: t(spec.titleKey), back: spec.back });
        const body = document.createElement("div");
        body.className = "sb-placeholder";
        screen.append(header, body);
        if (spec.tab !== undefined) {
          const tabBar = document.createElement("sb-tab-bar") as SbTabBar;
          tabBar.active = spec.tab;
          screen.append(tabBar);
        }
      }

      root.replaceChildren(screen);
      element = screen;
    },

    update(_dto: unknown): void {
      // A placeholder holds no data; the real screen re-renders from its DTO.
    },

    unmount(): void {
      if (element !== null) {
        element.remove();
        element = null;
      }
    }
  };
}

// Shared placeholder screen for the two v0.2 routes still unfilled (UI-24).
//
// The shell routes `detail` and `settings` exist before their screens land:
// UI-27 fills RideDetail (L11) and UI-30/UI-31 fill Settings. Until then each
// screen module delegates mount/update/unmount here so the routes boot in the
// fixture harness at the six NFR-63 widths and the navigation wiring is
// testable. (`history` was the third until UI-25 replaced its compact block;
// its `tab` option — the phone tab bar History carried — went with it.)
//
// Compact/medium: the contract ScreenHeaderPhone (title, back on the routes
// with a parent in the route table) and an empty placeholder body.
// Wide: the screen reports `data-layout="wide"` and draws only the placeholder
// body; the LaptopShell header and NavRail carry title and navigation. The
// placeholder body holds no text and no control, so a later card can replace
// the module without carrying copy or a click surface forward.
//
// `sb-action { name: "back" }` from the header bubbles to the shell, which
// resolves the route table back edge (settings → where it was entered from);
// the placeholder carries no back logic of its own.

import "./placeholder.css";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { t, type StringKey } from "../copy/strings";
import type { Screen, ScreenContext } from "./screen";

export interface PlaceholderSpec {
  /** Surface name of the screen element: `<sb-screen-<surface>>`. */
  surface: string;
  /** Catalogue key of the header title (compact) — the same as the wide title. */
  titleKey: StringKey;
  /** Whether the compact header shows the back control (routes with a parent). */
  back: boolean;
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

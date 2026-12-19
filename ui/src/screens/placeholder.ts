// Shared placeholder screen for the one v0.2 route still unfilled (UI-24).
//
// The `settings` route exists before its screens land: UI-30/UI-31 fill
// Settings. Until then the screen module delegates mount/update/unmount here
// so the route boots in the fixture harness at the six NFR-63 widths and the
// navigation wiring is testable. (`history` was filled by UI-25/UI-26 and
// `detail` by UI-27; the placeholder's `tab` option and empty wide body went
// with them.)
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

// Shared placeholder body for the five screen modules (UI-06).
//
// The routes exist before the screens do: UI-07 … UI-16 replace each
// placeholder with the real surface and its own stylesheet. Every placeholder
// has the same small structure so the five routes behave alike — the contract
// ScreenHeaderPhone (title, plus the back control on routes that have a parent
// in the route table) over the one primary ButtonPrimary that walks to the
// next route of the flow home → choose → preRide → workout → summary → home.
//
// The button emits `sb-action { name }`; the screen, which owns the flow,
// answers it with ctx.navigate(nextRoute). The header's back control emits
// `sb-action { name: "back" }`, which the shell resolves through the route
// table — a placeholder carries no back logic of its own.

import "./placeholder.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { t, type StringKey } from "../copy/strings";
import type { RouteName, Screen, ScreenContext } from "./screen";

export interface PlaceholderSpec {
  /** Surface name of the screen element: `<sb-screen-<surface>>`. */
  surface: string;
  /** Catalogue key of the header title. */
  titleKey: StringKey;
  /** Catalogue key of the primary action's label. */
  actionKey: StringKey;
  /** sb-action name the primary action emits. */
  actionName: string;
  /** The route the action walks to. */
  nextRoute: RouteName;
  /** Whether the header shows the back control (routes with a parent). */
  back: boolean;
}

export function createPlaceholderScreen(spec: PlaceholderSpec): Screen {
  let element: HTMLElement | null = null;
  let navigate: ScreenContext["navigate"] | null = null;

  const onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    if (name === spec.actionName) navigate?.(spec.nextRoute);
  };

  return {
    mount(root: HTMLElement, ctx: ScreenContext): void {
      navigate = ctx.navigate;

      const screen = document.createElement(`sb-screen-${spec.surface}`);
      screen.className = `sb-screen sb-screen-${spec.surface}`;
      screen.setAttribute("data-route", ctx.route);

      const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
      header.applyProps({ title: t(spec.titleKey), back: spec.back });

      const body = document.createElement("div");
      body.className = "sb-placeholder";

      const action = document.createElement("sb-button-primary") as ButtonPrimary;
      action.applyProps({ label: t(spec.actionKey), action: spec.actionName });
      body.append(action);

      screen.append(header, body);
      screen.addEventListener("sb-action", onAction);
      root.replaceChildren(screen);
      element = screen;
    },

    update(_dto: unknown): void {
      // A placeholder holds no data; a real screen re-renders from the DTO.
    },

    unmount(): void {
      if (element !== null) {
        element.removeEventListener("sb-action", onAction);
        element.remove();
        element = null;
      }
      navigate = null;
    }
  };
}

// Route `preRide` placeholder (UI-06) — `03 Pre-ride check` arrives in UI-10.
import { createPlaceholderScreen } from "./placeholder";

const screen = createPlaceholderScreen({
  surface: "pre-ride-check",
  titleKey: "screens.preRideCheck.title",
  actionKey: "screens.preRideCheck.go",
  actionName: "go",
  nextRoute: "workout",
  back: true
});

export const { mount, update, unmount } = screen;

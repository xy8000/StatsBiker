// Route `home` placeholder (UI-06) — `01 Home` arrives in UI-07.
import { createPlaceholderScreen } from "./placeholder";

const screen = createPlaceholderScreen({
  surface: "home",
  titleKey: "screens.home.title",
  actionKey: "screens.home.startWorkout",
  actionName: "startWorkout",
  nextRoute: "choose",
  back: false
});

export const { mount, update, unmount } = screen;

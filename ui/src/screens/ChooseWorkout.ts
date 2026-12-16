// Route `choose` placeholder (UI-06) — `02 Choose workout` arrives in UI-09.
import { createPlaceholderScreen } from "./placeholder";

const screen = createPlaceholderScreen({
  surface: "choose-workout",
  titleKey: "screens.chooseWorkout.title",
  actionKey: "screens.chooseWorkout.choose",
  actionName: "choose",
  nextRoute: "preRide",
  back: true
});

export const { mount, update, unmount } = screen;

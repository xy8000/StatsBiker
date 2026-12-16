// Route `summary` placeholder (UI-06) — `05 Summary` arrives in UI-15/UI-16.
import { createPlaceholderScreen } from "./placeholder";

const screen = createPlaceholderScreen({
  surface: "summary",
  titleKey: "screens.summary.title",
  actionKey: "screens.summary.done",
  actionName: "done",
  nextRoute: "home",
  back: true
});

export const { mount, update, unmount } = screen;

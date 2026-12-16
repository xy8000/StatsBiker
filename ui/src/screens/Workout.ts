// Route `workout` placeholder (UI-06) — `04 Workout` arrives in UI-11…UI-14.
//
// This is the one route the shell polls: while it is mounted the shell calls
// `session_state` every 100 ms and hands each SessionStateDto to the screen's
// update(dto). The placeholder ignores the DTO; the real ride screen renders
// from it.
import { createPlaceholderScreen } from "./placeholder";

const screen = createPlaceholderScreen({
  surface: "workout",
  titleKey: "screens.workout.title",
  actionKey: "screens.workout.endWorkout",
  actionName: "endWorkout",
  nextRoute: "summary",
  back: true
});

export const { mount, update, unmount } = screen;

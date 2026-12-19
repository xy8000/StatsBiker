// <sb-screen-history> — the `history` route (UI-24; UI-25/UI-26 fill 13
// History and L12 History). Until then this module mounts the shared
// placeholder: compact header `History`, the phone tab bar with History
// active (Q27 = a) and the wide placeholder inside the LaptopShell.

import { createPlaceholderScreen } from "./placeholder";
import type { ScreenContext } from "./screen";

const placeholder = createPlaceholderScreen({
  surface: "history",
  titleKey: "screens.history.title",
  back: false,
  tab: "history"
});

export function mount(root: HTMLElement, ctx: ScreenContext): void {
  placeholder.mount(root, ctx);
}

export function update(dto: unknown): void {
  placeholder.update(dto);
}

export function unmount(): void {
  placeholder.unmount();
}

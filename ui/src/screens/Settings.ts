// <sb-screen-settings> — the `settings` route (UI-24; UI-30/UI-31 fill the
// minimal v0.2 Settings). Until then this module mounts the shared
// placeholder: compact header `Settings` with the back control (the shell
// resolves back to where settings was entered from) and the wide placeholder
// inside the LaptopShell with Settings active in the rail.

import { createPlaceholderScreen } from "./placeholder";
import type { ScreenContext } from "./screen";

const placeholder = createPlaceholderScreen({
  surface: "settings",
  titleKey: "screens.settings.title",
  back: true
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

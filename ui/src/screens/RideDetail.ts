// <sb-screen-ride-detail> — the `detail` route (UI-24; UI-27 fills L11 Ride
// details). Until then this module mounts the shared placeholder: compact
// header `Ride details` with the back control (route table: detail →
// history) and the wide placeholder inside the LaptopShell with History
// active in the rail.

import { createPlaceholderScreen } from "./placeholder";
import type { ScreenContext } from "./screen";

const placeholder = createPlaceholderScreen({
  surface: "ride-detail",
  titleKey: "screens.rideDetail.title",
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

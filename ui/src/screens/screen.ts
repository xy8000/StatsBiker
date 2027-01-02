// Screen module contract (plan §2.4 "Screens", UI-06).
//
// Every module under ui/src/screens/ exports three functions the app shell
// drives — mount(root, ctx), update(dto), unmount() — so a screen module is
// the object registered in the shell's screen registry. A screen owns its
// state: it renders its `<sb-screen-<surface>>` element into the `root` the
// shell hands it, calls the ipc.ts wrappers itself, and asks for a route
// change either by emitting an `sb-action` whose detail carries `route`
// (components emit the action, the screen decides the flow) or through
// ctx.navigate(route) for flow logic it owns itself.

import type { LaptopFooterAction } from "../components/LaptopShell";
import type { SyncProvider } from "../lib/syncWords";

export type { LaptopFooterAction } from "../components/LaptopShell";

/**
 * The routes of the in-memory route table: the v0.1 flow home → choose →
 * preRide → workout → summary, then the v0.2 surfaces history and settings
 * (UI-24). `summary` also carries the stored ride opened from a History row
 * (`Ride details`, operator report 2026-12-19, v0.1.3: Ride complete = Ride
 * details) — there is no separate detail route. `rideStart` (v0.1.6) is the
 * entry behind the Ride nav item when no ride is active: choose a workout or
 * start a free ride. `freeRideStart` (v0.1.6 operator report 2026-12-20) is
 * the free-ride start step: one `Start` button and a visible 5 s countdown
 * before `start_free_ride` runs. `pair` (UI-32, BLE plan order 10) is the Pair
 * device surface — a flow step entered from Settings, the wide Devices
 * `Add device` action and the pre-ride check's 3 + 1 entry, returning to the
 * route it was entered from (the settings rule); `devices` is the wide L08
 * Devices surface behind the NavRail's `devices` item (A-BLE-9). Both are
 * route placeholders in UI-32 and are filled by UI-33 / UI-34. `sync` (UI-36,
 * v0.4 implementation plan order 19) is the destination's sync surface — a
 * flow step entered from Settings, returning to the route it was entered
 * from; it is a route placeholder until UI-37 … UI-41 fill the DSN-07
 * composition. `audit` (UI-39) is the sync audit log view behind the Sync
 * screen's laptop link and the ride detail's per-ride link; it remembers the
 * route it was entered from (sync, or summary for a ride's own rows).
 * `diagnostics` (UI-45, v0.4 implementation plan order 39) is the DSN-09
 * diagnostics screen — entered from Settings (DSN-09 acceptance "a tester
 * opens diagnostics from settings"), so it remembers its origin too (the
 * settings rule, home when unknown). `errorReports` (PLT-25, DSN-09 Error
 * reports section, approved 2026-12-26) is the screen that explains a failure
 * without a terminal — entered from Diagnostics (`Error reports · <count>`),
 * from the startup-failure state and from Settings through its Diagnostics
 * card, so it remembers its origin too (home when unknown). `setup` (UI-47, v0.4 implementation plan
 * order 43) is the first-run setup step (`08 Setup` / `L06 Setup`, PLT-21):
 * the shell enters it from boot while `setup_state` answers `firstRun: true`
 * (the entry step on the way to Home) and the Settings `Setup` card re-opens
 * it, so it remembers its origin like the other settings entries (home when
 * unknown — the first-run entry). `cluster` (Cluster-Sync-MVP UI card, plan
 * §4.1) is the LAN cluster device-management surface (THIS DEVICE, NEARBY,
 * PAIRED DEVICES, REFUSED, WHAT TRUST MEANS plus the pairing code and the
 * enter-the-code dialog), entered from the Settings `Cluster` card in both
 * widths, so it remembers its origin like the other settings entries (home
 * when unknown) and renders the same screen compact and wide.
 */
export type RouteName =
  | "home"
  | "choose"
  | "preRide"
  | "workout"
  | "summary"
  | "history"
  | "settings"
  | "rideStart"
  | "freeRideStart"
  | "pair"
  | "devices"
  | "sync"
  | "audit"
  | "diagnostics"
  | "errorReports"
  | "setup"
  | "cluster";

export interface ScreenContext {
  /** The route this screen is mounted for. */
  readonly route: RouteName;
  /** Ask the shell to show another route. */
  navigate(route: RouteName): void;
  /**
   * True when the shell renders the wide (laptop) composition (UI-18): the
   * screen then draws its wide block after L01–L04 and its ScreenHeader lives
   * in the LaptopShell. Absent/false is the compact/medium composition.
   */
  readonly wide?: boolean;
  /**
   * True when the shell renders this wide screen without its chrome (the
   * failed-start state mounts no LaptopShell): the screen draws its own
   * ScreenHeaderPhone with back.
   */
  readonly standalone?: boolean;
  /**
   * Update the wide shell header (title, subtitle) — a wide screen's header
   * sits in the LaptopShell, so it reports copy derived from its DTO here.
   */
  setHeader?(title: string, subtitle: string): void;
  /**
   * Set (or clear, with an empty label) the wide shell header's text action
   * — L04 Summary's `Quit` (UI-21, style-guide §19 "screen actions on the
   * right"). The action emits `sb-action { name: actionName }` from the
   * header, which the shell hands to the mounted screen: the screen still
   * owns what the action means and whether it is allowed.
   */
  setHeaderAction?(label: string, actionName: string): void;
  /**
   * Set (or clear, with an empty label) the wide shell header's secondary
   * text action left of the trailing action. No screen uses it since the
   * ride details merged into the summary (v0.1.3); the shell keeps the slot
   * for a later wide screen. Emits `sb-action { name: actionName }` from the
   * header, handed to the mounted screen exactly like the header action.
   */
  setHeaderLink?(label: string, actionName: string): void;
  /**
   * The ride id the shell was opened with (the `summary` route, UI-27/
   * UI-28): set from an `sb-action` whose detail carried
   * `{ route: "summary", rideId }` (a History row). Absent on the live
   * post-ride summary.
   */
  readonly rideId?: string;
  /** The duplicate ride ids a merged row named (Q36 = b), when opened from it. */
  readonly mergedFrom?: readonly string[];
  /**
   * The route the shell opened this flow step from (UI-33: the Pair device
   * surface's origin — `preRide` marks the §8.6 3 + 1 entry, whose successful
   * pair returns to the check). Absent on a direct boot or another origin.
   */
  readonly origin?: RouteName;
  /**
   * The Sync connection the shared `sync` route was opened for (issue 657):
   * the shell stores the `provider` word a Settings SYNC row's action carried
   * (`intervals`, `strava`, `garmin`) and hands it to the mounted Sync screen,
   * which then draws only that connection's section. Absent on a direct `sync`
   * mount (deep link, tests, the audit log's back edge) — the unscoped page
   * draws every connection in `SYNC_PROVIDERS` order, the behaviour before
   * issue 657. The provider rides the route context, not a route name of its
   * own: one route, one shared screen module (the `summary` route's ride
   * context is the precedent).
   */
  readonly provider?: SyncProvider;
  /**
   * Set the wide shell footer (ISSUE-249, issue 416): the LaptopShell owns the
   * footer bar, the screen owns its words, their sb-action names and whether
   * the primary is disabled. `label`/`actionName` are the one primary at the
   * right end; `leading` (since issue 416, style-guide §19) is an optional ordered
   * list of secondary / destructive actions drawn BEFORE that primary. An
   * empty label hides the primary, no label and no leading action hides the
   * footer. Each control emits its own `sb-action { name }` from the shell
   * footer, handed to the mounted screen like the header action.
   */
  setFooterAction?(
    label: string,
    actionName: string,
    disabled?: boolean,
    leading?: readonly LaptopFooterAction[]
  ): void;
}

export interface Screen {
  /** Render the screen into `root` (the shell's screen host). */
  mount(root: HTMLElement, ctx: ScreenContext): void;
  /** Receive the DTO the shell delivers (the polled SessionStateDto on `workout`). */
  update(dto: unknown): void;
  /** Remove everything mount created; the shell calls it before the next mount. */
  unmount(): void;
}

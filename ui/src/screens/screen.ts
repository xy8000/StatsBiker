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

/** The five routes of the in-memory route table: home → choose → preRide → workout → summary. */
export type RouteName = "home" | "choose" | "preRide" | "workout" | "summary";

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
}

export interface Screen {
  /** Render the screen into `root` (the shell's screen host). */
  mount(root: HTMLElement, ctx: ScreenContext): void;
  /** Receive the DTO the shell delivers (the polled SessionStateDto on `workout`). */
  update(dto: unknown): void;
  /** Remove everything mount created; the shell calls it before the next mount. */
  unmount(): void;
}

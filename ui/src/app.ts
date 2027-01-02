// <sb-app-shell> — the app shell (plan §3 order 06; PLT-15, NFR-09, NFR-31).
//
// What the shell owns:
//   - the route table home → choose → preRide → workout → summary and the
//     screen registry that maps each route to a screen module
//     (ui/src/screens/<Surface>.ts, exporting mount/update/unmount);
//   - the screen lifecycle: mount on entering a route, unmount on leaving,
//     update(dto) for data the shell itself delivers — on the workout route
//     that is the SessionStateDto of the 100 ms `session_state` poll;
//   - the poll: every 100 ms while the workout route is mounted and the
//     session runs (NFR-09: newest sample on screen ≤ 200 ms), stopped when
//     the route is left, when the session is no longer `running`, when a poll
//     fails and when the shell disconnects;
//   - `data-theme` and `data-density` on <html> (defaults dark and workout,
//     the compact/medium density; UI-18 turns on `analysis` for the wide
//     composition);
//   - the dev-only `?route=…&fixture=…` harness: parseHarness() reads the
//     query for main.ts, the route/fixture attributes select the start route
//     and the fixture set, and a non-empty `fixture` installs the fixture
//     transport of ui/src/fixtures/transport.ts for this mount only;
//   - the error state: when the bridge does not answer (no Tauri global and no
//     fixture selected) the shell renders an EmptyState with a Retry action
//     instead of throwing.
//
// Routing convention: an `sb-action` bubbling from a screen whose detail
// carries `route` (<RouteName>) navigates there; an `sb-action` named `back`
// follows the route table's back edge; a screen may also call ctx.navigate().
// Components never navigate — they emit `sb-action { name }` and the screen,
// which owns the flow, decides.

import "./app.css";
import { EmptyState } from "./components/EmptyState";
import { ButtonSecondary } from "./components/ButtonSecondary";
import {
  LaptopShell,
  normalizeFooterActions,
  sameFooterActions,
  type LaptopFooterAction
} from "./components/LaptopShell";
import { NAV_RAIL_ACTION, type NavRailDeviceRow } from "./components/NavRail";
import { t, type StringKey } from "./copy/strings";
import { railDeviceRows } from "./lib/deviceRail";
import { isSyncProvider, type SyncProvider } from "./lib/syncWords";
import {
  unfinishedRideIdFromError
} from "./lib/unfinishedRideOffer";
import { createFixtureTransport } from "./fixtures/transport";
import {
  athleteSettings,
  capabilities,
  clusterState,
  devicesState,
  endWorkout,
  finishRide,
  go,
  homeState,
  leaveApp,
  nextBlock,
  noticeAction,
  onSystemBack,
  onOpenRide,
  readOpenRideRequest,
  pause,
  recordBootFailure,
  reopenNotice,
  resolveEndDecision,
  resume,
  resumeUnfinishedRide,
  rideSummary,
  sessionState,
  setControlMode,
  setFreeTarget,
  setFullscreen,
  setGear,
  setTransport,
  setupState,
  startFreeRide,
  startFresh,
  stepScale,
  toErrorDto,
  type BootPhaseDto,
  type ClusterSessionDto,
  type ClusterStateDto,
  type EndDecisionDto,
  type ErrorDto,
  type GoControlMode,
  type SessionStateDto,
  type SummaryDto,
  type Transport
} from "./ipc";
import { mirrorSessionDto } from "./screens/workout/mirror";
import { SbElement, textWord } from "./lib/element";
import { APP_VERSION } from "./version.generated";
import * as AuditLog from "./screens/AuditLog";
import * as ChooseWorkout from "./screens/ChooseWorkout";
import * as Cluster from "./screens/Cluster";
import * as Devices from "./screens/Devices";
import * as Diagnostics from "./screens/Diagnostics";
import * as ErrorReports from "./screens/ErrorReports";
import * as FreeRideStart from "./screens/FreeRideStart";
import * as History from "./screens/History";
import * as Home from "./screens/Home";
import * as Pair from "./screens/Pair";
import * as PreRideCheck from "./screens/PreRideCheck";
import * as RideStart from "./screens/RideStart";
import type { RouteName, Screen, ScreenContext } from "./screens/screen";
import * as Settings from "./screens/Settings";
import * as Setup from "./screens/Setup";
import * as Summary from "./screens/Summary";
import * as Sync from "./screens/Sync";
import * as Workout from "./screens/Workout";

/**
 * The route table: each route and its back edge. The nav/tab destinations
 * carry the static edge `home`: `history`, `devices` (the wide L08 Devices
 * route behind the rail's `devices` item), `choose` (the Workouts entry) and
 * `settings` (UI-24). Settings' back is deterministic — never history-
 * dependent (issue 510: the short-lived `#settingsOrigin` made Back land on
 * the Pair surface, "Add device", after Settings was re-entered from `pair`).
 * The flow steps entered from more than one surface carry `null` here and
 * resolve their edge from the remembered origin (home when unknown):
 * `freeRideStart` (`#freeRideOrigin`: rideStart or Home's Free ride entry),
 * `pair` (UI-32, BLE plan order 10: `#pairOrigin` — Settings, the wide
 * Devices `Add device` action and the pre-ride check's 3 + 1 line), `sync`
 * (UI-36, v0.4 implementation plan order 19: `#syncOrigin`, Settings; in the
 * wide composition the back chevron walks the same edge, the laptop's home is
 * L01 Workouts), `audit`, `diagnostics`, `errorReports`, `setup` and `cluster`
 * (each returns to its entry, which is Settings for the Settings cards).
 */
export const ROUTE_TABLE: readonly {
  readonly name: RouteName;
  readonly back: RouteName | null;
}[] = [
  { name: "home", back: null },
  { name: "choose", back: "home" },
  { name: "preRide", back: "choose" },
  { name: "workout", back: "preRide" },
  { name: "summary", back: "home" },
  { name: "history", back: "home" },
  { name: "settings", back: "home" },
  { name: "rideStart", back: "home" },
  { name: "freeRideStart", back: null },
  { name: "pair", back: null },
  { name: "devices", back: "home" },
  { name: "sync", back: null },
  { name: "audit", back: null },
  { name: "diagnostics", back: null },
  { name: "errorReports", back: null },
  { name: "setup", back: null },
  { name: "cluster", back: null }
];

export const ROUTES: readonly RouteName[] = ROUTE_TABLE.map((spec) => spec.name);

/** The screen registry — one screen module per route (UI-07 … UI-24, UI-32, UI-36). */
export const SCREENS: Record<RouteName, Screen> = {
  home: Home,
  choose: ChooseWorkout,
  preRide: PreRideCheck,
  workout: Workout,
  summary: Summary,
  history: History,
  settings: Settings,
  rideStart: RideStart,
  freeRideStart: FreeRideStart,
  pair: Pair,
  devices: Devices,
  sync: Sync,
  audit: AuditLog,
  diagnostics: Diagnostics,
  errorReports: ErrorReports,
  setup: Setup,
  cluster: Cluster
};

/** The poll cadence on the workout route (NFR-09: ≤ 200 ms sample-to-screen). */
export const POLL_INTERVAL_MS = 100;

/**
 * The app-level cluster read cadence while no session exists (CS-13, issue
 * 695): a session forms before a ride starts, so the watch tightens to
 * [`POLL_INTERVAL_MS`] (100 ms, the issue 692 control-path cadence) as soon
 * as a session block exists.
 */
export const CLUSTER_POLL_MS = 1000;

/**
 * The rail foot's device poll cadence while the wide layout is mounted (issue 334):
 * the shell keeps the registry's rows current without a route change, so a
 * boot reconnect (`connecting → ready`) appears and a lost link disappears
 * within two seconds. One local IPC read at 0.5 Hz, paused while the window
 * is hidden.
 */
export const RAIL_POLL_MS = 2000;

/**
 * Consecutive failed `session_state` polls before the ride screen warns (issue 287):
 * one dropped reply is transport noise, a stretch of 300 ms without an answer
 * is worth telling the athlete — the ride stays mounted and the next good poll
 * clears the warning.
 */
export const POLL_FAILURE_THRESHOLD = 3;

/** The scale bounds of WKT-19/WKT-29: 50…200 % of the start FTP. */
const SCALE_MIN_PERCENT = 50;
const SCALE_MAX_PERCENT = 200;

/**
 * One ride intent in the FIFO (review 280, D1): every tap is sent in order,
 * never dropped and never coalesced; a scale tap is one `step_scale(±1)` and
 * one `ScaleStep` row. Modes stay a desired state (`#pendingMode`, latest wins).
 */
interface RideIntent {
  readonly action: string;
  readonly scaleDelta: number;
  readonly run: () => Promise<SessionStateDto>;
}

/** The wide (laptop) composition breakpoint of NFR-63 / responsive.md §1. */
export const WIDE_MEDIA_QUERY = "(min-width: 1200px)";

/**
 * The routes that have a wide (laptop) block (UI-18…UI-24). UI-18 lands L01
 * Workouts on `home` and `choose`: the laptop has no Home, the library is the
 * entry (Q15 = a), so both routes mount the choose screen's wide block inside
 * the LaptopShell. UI-19 adds L02 Ready to ride on `preRide`. UI-20 adds L03
 * Ride on `workout` (the full-screen ride, see WIDE_FULL_BLEED_ROUTES). UI-21
 * adds L04 Summary on `summary` — inside the LaptopShell; the rail returns on
 * L04. UI-24 adds the v0.2 routes: `history` (L12, UI-25/UI-26) and
 * `settings` (L07, UI-30/UI-31) — inside the LaptopShell for now. The ride
 * details opened from a History row share the `summary` route (operator
 * report 2026-12-19, v0.1.3: Ride complete = Ride details) — there is no
 * separate `detail` route. UI-32 (BLE plan order 10) adds the pairing routes
 * inside the LaptopShell: `devices` (L08, UI-34) and `pair`
 * (`DSN-01 · Add device — laptop`, UI-33) — both are wide routes; `pair`
 * is a flow step with the ScreenHeader back chevron (WIDE_BACK_ROUTES).
 * UI-36 (v0.4 implementation plan order 19) adds `sync`, the destination's
 * DSN-07 sync surface, inside the LaptopShell: a flow step with the
 * ScreenHeader back chevron, the `settings` rail item lit (WIDE_NAV_BY_ROUTE).
 */
export const WIDE_ROUTES: readonly RouteName[] = [
  "home",
  "choose",
  "preRide",
  "workout",
  "summary",
  "history",
  "settings",
  "rideStart",
  "freeRideStart",
  "pair",
  "devices",
  "sync",
  "audit",
  "diagnostics",
  "errorReports",
  "setup",
  "cluster"
];

/**
 * The wide routes that own the whole canvas: L03 Ride is full screen — no nav
 * rail, no ScreenHeader and no app footer (style-guide §19, laptop-ride-brief
 * R5 "full-screen means the rail goes, not the exits"). The screen carries its
 * own `RideTopbar`.
 */
export const WIDE_FULL_BLEED_ROUTES: readonly RouteName[] = ["workout"];

/** The active nav item of the wide library (L01 Workouts). */
const WIDE_NAV_ITEM = "workouts";

/**
 * The active nav item per wide route: L01 Workouts; L02 Ride; L03 Ride;
 * L04 Summary and the ride details it opens on `summary` → History (UI-24:
 * the opened ride keeps the History rail item); L12 History; L07 Settings;
 * L08 Devices (UI-32). `pair` is the Add device flow and belongs to the
 * Devices section of the rail (`DSN-01 · Add device — laptop`), so the
 * devices item stays lit while the pair surface is open. `sync` (UI-36) is
 * reached from Settings and belongs to the Settings section of the rail, so
 * the settings item stays lit while the sync surface is open.
 */
const WIDE_NAV_BY_ROUTE: Partial<Record<RouteName, string>> = {
  home: WIDE_NAV_ITEM,
  choose: WIDE_NAV_ITEM,
  preRide: "ride",
  workout: "ride",
  summary: "history",
  history: "history",
  settings: "settings",
  rideStart: "ride",
  freeRideStart: "ride",
  pair: "devices",
  devices: "devices",
  sync: "settings",
  audit: "settings",
  diagnostics: "settings",
  errorReports: "settings",
  setup: "settings",
  cluster: "settings"
};

/**
 * The wide ScreenHeader title per route: the LaptopShell header carries the
 * copy instead of the compact ScreenHeaderPhone. The summary screen reports
 * its own title (Ride complete / Ride details) through ScreenContext.setHeader.
 */
const WIDE_TITLE_KEYS: Readonly<Record<RouteName, StringKey>> = {
  home: "screens.workouts.title",
  choose: "screens.workouts.title",
  preRide: "screens.preRideCheck.title",
  workout: "screens.workouts.title",
  summary: "screens.summary.title",
  history: "screens.history.title",
  settings: "screens.settings.title",
  rideStart: "screens.rideStart.title",
  freeRideStart: "screens.freeRideStart.title",
  pair: "screens.pair.title",
  devices: "screens.devices.title",
  sync: "screens.sync.title",
  audit: "screens.auditLog.title",
  diagnostics: "screens.diagnostics.title",
  errorReports: "screens.errorReports.title",
  setup: "screens.setup.title",
  cluster: "screens.cluster.title"
};

/**
 * The wide routes that show the ScreenHeader back chevron: L02 Ready to ride,
 * the free-ride start step, the Pair device surface and the sync surface (flow
 * steps, not nav destinations). The summary route adds it only when it shows
 * a stored ride opened from History (the `#rideContext` below) — the live
 * `Ride complete` has no back.
 */
const WIDE_BACK_ROUTES: readonly RouteName[] = ["preRide", "freeRideStart", "pair", "sync", "audit", "diagnostics", "errorReports", "setup", "cluster"];

const SESSION_RUNNING = "running";
const BACK_ACTION = "back";
const RETRY_ACTION = "retry";
/**
 * issue 463 (findings 12-13): the error state's Close action — the visible
 * way out of a failed boot/read. It clears the error and returns to Home with
 * a fresh boot, the same path the Android back press takes while the error is
 * showing (never `leaveApp()` there).
 */
const CLOSE_ERROR_ACTION = "closeError";
/** The `Action:` word of the error details when boot itself failed (ISSUE-261). */
const BOOT_ACTION = "boot";
/** Module counter for the unique details block id (`aria-controls`, ISSUE-261). */
let detailsBlockCounter = 0;
const THEME_DARK = "dark";
const THEME_LIGHT = "light";
const DENSITY_WORKOUT = "workout";
const DENSITY_ANALYSIS = "analysis";

type ThemeName = typeof THEME_DARK | typeof THEME_LIGHT;
type DensityName = typeof DENSITY_WORKOUT | typeof DENSITY_ANALYSIS;

/** What the `?route=…&fixture=…` dev harness contributes (both optional). */
export interface HarnessOptions {
  route: string;
  fixture: string;
}

/**
 * Read the dev harness from a query string (`?route=choose&fixture=default`).
 * Absent parameters come back as ""; validation happens in the shell's boot,
 * which surfaces an unknown route or fixture as the error state.
 */
export function parseHarness(search: string): HarnessOptions {
  const params = new URLSearchParams(search);
  return {
    route: params.get("route") ?? "",
    fixture: params.get("fixture") ?? ""
  };
}

export function isRoute(value: string): value is RouteName {
  return (ROUTES as readonly string[]).includes(value);
}

/** The route table's back edge, or null on the root route. */
export function backRouteOf(route: string): RouteName | null {
  return ROUTE_TABLE.find((spec) => spec.name === route)?.back ?? null;
}

/**
 * The screen module one route mounts: the laptop has no Home, its entry is L01
 * Workouts, the choose screen's wide block (Q15 = a). Below the wide breakpoint
 * the `devices` route mounts the compact Pair surface — the same screen Settings
 * routes to on compact (ISSUE-234; there is no compact Devices design).
 */
function screenModuleFor(route: RouteName, wide: boolean): Screen {
  if (wide && route === "home") return SCREENS.choose;
  if (!wide && route === "devices") return SCREENS.pair;
  return SCREENS[route];
}

interface ShellParts {
  screenHost: HTMLElement;
  errorView: EmptyState;
  /** The Details toggle + selectable error text block (ISSUE-261). */
  errorDetails: HTMLElement;
  errorDetailsToggle: HTMLButtonElement;
  errorDetailsText: HTMLPreElement;
  /** issue 463: the error state's Close/Back action (clears the error, Home). */
  errorCloseButton: ButtonSecondary;
  /** PLT-25: the failed-start state's `Error reports` entry (opens the screen). */
  errorReportsButton: ButtonSecondary;
}

/**
 * issue 563: how long a start read (`capabilities`, `athlete_settings`,
 * `setup_state`) may stay unanswered before the shell records the start as
 * failed (PLT-25: one `start-error-<epoch>.txt` report with the boot phase
 * trail). The budget is a report bound only — it no longer gates the screen:
 * the route screen is painted on the first render and a read that never
 * answers leaves it standing (issue 563 retired the blocking deadline dialog
 * of issue 507/543, so a promise that never settles can never take the first
 * screen away).
 *
 * Why 25 s — the core's own bound for one read plus the retry headroom for a
 * still-opening store (issue 755):
 * - the shell answers one read on its own, within `STARTUP_WAIT` 4 s for a
 *   shell that is still opening (`crates/sb-shell-core/src/startup.rs`) plus
 *   `LANE_CALL_TIMEOUT` 15 s for the session-lane call behind it
 *   (`crates/sb-shell-core/src/lane_runtime.rs`) = 19 s until the core answers a
 *   named error of its own. The UI budget sits above that, so the core's answer
 *   (the value or its own named error) always arrives first: the budget is
 *   left for an IPC answer that is not coming at all (a lost first invoke, an
 *   unresponsive bridge) and only records it.
 * 25 s = 19 s core bound + 6 s retry headroom.
 */
const BOOT_READ_DEADLINE_MS = 25_000;
/**
 * issue 755: the `reason` word of the shell's still-opening answer
 * (`crates/sb-shell-core/src/startup.rs` `STILL_OPENING_REASON`). A rejection
 * is retried inside `BOOT_READ_DEADLINE_MS` only when it is retryable AND
 * carries this reason — never by matching the message text.
 */
const STILL_OPENING_REASON = "storeStillOpening";
/** issue 755: the pause between two `capabilities` asks while the store opens. */
const STILL_OPENING_RETRY_MS = 250;

export class SbAppShell extends SbElement {
  static readonly observedAttributes = ["route", "fixture", "theme", "density"];

  #route = "home";
  // The window's OS fullscreen state (issue 794): the shell is the one owner —
  // the ride header toggle and F11 both drive it, leaving the ride exits it.
  #fullscreen = false;
  #fullscreenWanted = false;
  #fullscreenOrder = 0;
  #fullscreenQueue: Promise<void> = Promise.resolve();
  #fixture = "";
  #theme: ThemeName = THEME_DARK;
  #density: DensityName = DENSITY_WORKOUT;

  #booted = false;
  #error: ErrorDto | null = null;
  /** issue 563: the report budget timer of the start read running now. */
  #bootReadTimer: ReturnType<typeof setTimeout> | null = null;
  /** issue 507/543: wakes a start read still pending when its boot ends. */
  #endBootDeadline: (() => void) | null = null;
  /**
   * PLT-25, DSN-09: the boot phase trail of the start in flight — the phase
   * name and monotonic ms of the shared UI clock (`performance.now()`,
   * counted from the document's time origin, the earliest instant the shared
   * JS can observe; the process spawn before the WebView is not visible here).
   * `js-boot-entry`, `first-paint`, each start read asked → answered/failed,
   * `core-ready` and `deadline-fired`. Carried in the failed-start report and
   * the Details block; dropped when the boot finishes.
   */
  #bootPhases: BootPhaseDto[] = [];
  /** issue 756: `performance.now()` at this boot's `js-boot-entry` mark. */
  #bootStartedAt = 0;
  /** issue 756: how many `capabilities` invokes this boot issued. */
  #bootAttempts = 0;
  // ISSUE-261: what the error details block reports about the failure — the
  // command/action that failed, the route in force and the failure time
  // (captured once in #fail so a re-render does not move it).
  #errorAction = "";
  #errorRoute = "";
  #errorTime = "";
  #detailsOpen = false;
  #mounted: RouteName | null = null;
  #mountedWide = false;
  #mountedScreen: Screen | null = null;
  #bootToken = 0;

  #parts: ShellParts | null = null;
  #laptopShell: LaptopShell | null = null;
  #wideSubtitle = "";
  #wideLinkLabel = "";
  #wideLinkName = "";
  #wideActionLabel = "";
  #wideActionName = "";
  // The wide footer's one primary action (ISSUE-249): owned by the shell's
  // LaptopShell, filled in by the mounted screen through ScreenContext.
  #wideFooterLabel = "";
  #wideFooterAction = "";
  #wideFooterDisabled = false;
  // The footer's optional leading actions (issue 416), in caller order.
  #wideFooterLeading: LaptopFooterAction[] = [];
  // The ride the `summary` route was opened for (History row, UI-27/UI-28):
  // the screen then renders that stored ride as `Ride details`. The row
  // action carries the ride id (and a merged row its other sources); the
  // screen reads it from ScreenContext.
  #rideContext: {
    readonly route: RouteName;
    readonly rideId: string;
    readonly mergedFrom: readonly string[];
  } | null = null;
  #pollTimer: ReturnType<typeof setInterval> | null = null;
  #pollInFlight = false;
  #pollGeneration = 0;
  // Consecutive failed `session_state` polls (issue 287): a single failure is
  // transport noise, the last snapshot stays painted and the next tick
  // retries; the screen warns once the stretch reaches the threshold.
  #pollFailures = 0;
  // One command of the BE-06 surface in flight at a time (UI-22): a second
  // tap on the same control neither duplicates the command nor races it.
  #commandBusy = false;
  // The control mode the athlete asked for while a command was in flight
  // (operator report 2026-12-20, v0.1.8: "SIM … dann nicht mehr zurück zu
  // ERG … überhaupt kein Feedback"): a mode is a desired state, so a tap is
  // never dropped silently — the newest request is kept and replayed as soon
  // as the command in flight has ended (see `#endCommand`).
  #pendingMode: GoControlMode | null = null;
  // Ride intents (review 280, D1): a tap that lands while a command is in
  // flight waits here and is sent in order — never dropped (a scale tap is
  // one `step_scale(±1)` = one ScaleStep row).
  #intentQueue: RideIntent[] = [];
  // The sum of the unconfirmed scale intents (review 280, D2): painted on
  // top of the last DTO's scalePercent; zero means the DTO is authoritative.
  #pendingScale = 0;
  // The last DTO the shell painted (poll, command answer or seed): a refusal
  // clears the pending intents and redraws the ride from it (review 280, D3).
  #lastSession: SessionStateDto | null = null;
  // The free-ride step's back edge is where it was entered from (rideStart
  // or Home; v0.1.6 free-ride start step).
  #freeRideOrigin: RouteName | null = null;
  // The Pair device surface's back edge is where it was entered from
  // (Settings, the wide Devices `Add device` action, the pre-ride check;
  // UI-32 — the settings rule, home when unknown).
  #pairOrigin: RouteName | null = null;
  // The sync surface's back edge is where it was entered from (Settings;
  // UI-36 — home when unknown, the settings rule).
  #syncOrigin: RouteName | null = null;
  // The Sync connection the shared `sync` route is scoped to (issue 657): a
  // Settings SYNC row's action carries the provider word, the shell stores it
  // here and hands it to the mounted Sync screen through ScreenContext. Null
  // on a direct `sync` mount (deep link, tests, the audit log's back edge):
  // the unscoped page draws every connection. Kept across the audit detour
  // (like `#syncOrigin`), cleared when the shell leaves `sync` for good.
  #syncProvider: SyncProvider | null = null;
  // The audit log view's back edge (UI-39): the Sync surface when entered
  // through its laptop link, the ride summary when opened from a ride's
  // upload facts (`#auditOrigin`, `sync` when unknown).
  #auditOrigin: RouteName | null = null;
  // The diagnostics screen's back edge (UI-45): Settings when entered through
  // its entry (`#diagnosticsOrigin`, home when unknown — the settings rule).
  #diagnosticsOrigin: RouteName | null = null;
  // The Error reports screen's back edge (PLT-25): Diagnostics when entered
  // through its row (`#errorReportsOrigin`, home when unknown). The
  // failed-start entry does not walk this origin: back while the error state
  // shows closes it to Home with a fresh boot (issue 463).
  #errorReportsOrigin: RouteName | null = null;
  // The setup screen's back edge (UI-47, PLT-21): Settings when re-opened
  // through its card, Home on the first-run entry (`#setupOrigin`, home when
  // unknown — the settings rule and the first-run step on the way to Home).
  #setupOrigin: RouteName | null = null;
  // The cluster screen's back edge (Cluster-Sync-MVP UI card): Settings when
  // entered through its card (`#clusterOrigin`, home when unknown — the
  // settings rule).
  #clusterOrigin: RouteName | null = null;
  // True while this shell started a ride that has not finished yet (UI-24):
  // the Ride nav item / tab returns to that ride instead of starting a new
  // free ride.
  #rideActive = false;
  // The unfinished ride a crash or kill left behind (issue 462 finding 11, DATA-01):
  // `home_state().unfinishedRideId` read right before a start command, or the
  // ride id the core's refusal names. While set, `go` and `start_free_ride`
  // are never sent — the shell shows the offer (Home) instead. Cleared by
  // Resume and Start fresh.
  #unfinishedRideId: string | null = null;
  // The athlete's own display name (operator request 2026-12-20): read once
  // at boot from `athlete_settings` and updated when the Settings screen
  // reports a save; the wide navigation rail shows it only while non-empty.
  #athleteName = "";
  // The rail foot's device rows (ISSUE-234, issue 334): read from `devices_state()`
  // when a wide route is entered or the layout switches to wide (immediate)
  // and every `RAIL_POLL_MS` while the wide layout is mounted; refreshed in
  // place on a `devicesChanged` action. Always a real value — `[]` when
  // nothing is live or the read fails (never the samples).
  #railDevices: NavRailDeviceRow[] = [];
  #railToken = 0;
  #railPollTimer: ReturnType<typeof setInterval> | null = null;
  // The app-level cluster watch (CS-13, issue 695): one `cluster_state` read
  // in flight at 100 ms while a session exists and 1 s without, running on
  // every route. The session block feeds the ride's cluster surfaces, the
  // mirrored workout DTO and the auto-navigation onto a ride that started on
  // another member (D6). The generation drops a late answer after a stop.
  #clusterTimer: ReturnType<typeof setTimeout> | null = null;
  #clusterInFlight = false;
  #clusterWatchGeneration = 0;
  #clusterHasSession = false;
  // The mirrored ride this member watches (issue 695): the last navigated
  // ride id (edge-trigger: navigating away is not yanked back until a new
  // ride id appears) and whether the workout screen currently renders it.
  #mirrorRideId: string | null = null;
  #mirror: { readonly session: ClusterSessionDto; readonly dto: SessionStateDto } | null = null;
  #railInFlight = false;

  #connected = false;
  #fixtureInstalled = false;
  // The Android system back subscription (issue 437): installed while the
  // shell is connected and removed again on unmount, so a detached shell never
  // answers a back press.
  #stopSystemBack: (() => void) | null = null;

  #stopOpenRide: (() => void) | null = null;

  #documentThemeTouched = false;
  #previousTheme: string | null = null;
  #previousDensity: string | null = null;

  // ---- props -------------------------------------------------------------

  /** The route name; one of ROUTES, "home" until one is requested. */
  get route(): string {
    return this.#route;
  }

  set route(value: string) {
    const next = textWord(value);
    if (next === "" || next === this.#route) return;
    // A booted shell refuses an unknown route (navigate() only takes
    // RouteName); before boot the value is kept so boot can report it.
    if (this.#booted && !isRoute(next)) return;
    const leavingRide = this.#route === "workout" && next !== "workout";
    if (isRoute(this.#route)) this.#rememberRouteOrigin(next, this.#route);
    // The opened ride belongs to the summary route: leaving that route drops
    // it so the live summary never inherits a ride id (UI-27, UI-28). The
    // audit-log detour from the ride's own upload facts keeps it (issue 409):
    // the audit view's back edge returns to the same ride, which has to stay
    // the historical one (`data-mode="historical"`, same `data-ride-id`).
    const auditDetourFromRide =
      this.#rideContext !== null && this.#route === this.#rideContext.route && next === "audit";
    if (this.#rideContext !== null && next !== this.#rideContext.route && !auditDetourFromRide) {
      this.#rideContext = null;
    }
    // The Sync connection context (issue 657) belongs to the `sync` route:
    // leaving it for anything but the audit detour drops it (the audit log's
    // back edge lands on the same scoped page, like `#syncOrigin`).
    const auditDetourFromSync = this.#route === "sync" && next === "audit";
    if (next !== "sync" && !auditDetourFromSync) this.#syncProvider = null;
    this.#route = next;
    if (leavingRide) this.#deactivateFullscreen();
    this.#clearWideChrome();
    this.reflectString("route", next);
    if (this.#connected) this.#applyDocumentTheme();
    this.requestRender();
  }

  /**
   * Remember where a flow-step route was opened from, so its back chevron
   * returns there (UI-32, UI-36, UI-39, UI-45, PLT-25, UI-47 and the
   * Cluster-Sync-MVP card). Only the route named by `next` records its origin.
   */
  #rememberRouteOrigin(next: string, origin: RouteName): void {
    switch (next) {
      case "freeRideStart":
        // The free-ride start step remembers where it was opened from (rideStart
        // or Home) so its back chevron returns there.
        this.#freeRideOrigin = origin;
        return;
      case "pair":
        // The Pair device surface remembers where it was opened from (Settings,
        // Devices, the pre-ride check) so its back returns there (UI-32).
        this.#pairOrigin = origin;
        return;
      case "sync":
        // The sync surface remembers where it was opened from (Settings) so its
        // back returns there (UI-36, the settings rule). Returning from the
        // audit log is not a new origin (issue 409): `audit`'s back edge lands
        // on `sync`, so the surface keeps where it was entered from and Back
        // walks Settings → Sync → Audit → Sync → Settings instead of looping.
        if (origin !== "audit") this.#syncOrigin = origin;
        return;
      case "audit":
        // The audit log view remembers where it was opened from (the Sync
        // surface, or a ride's summary for its own rows; UI-39).
        this.#auditOrigin = origin;
        return;
      case "diagnostics":
        // The diagnostics screen remembers where it was opened from (Settings;
        // UI-45, the settings rule). Returning from the Error reports screen is
        // not a new origin (issue 757): `errorReports`' back edge lands on
        // `diagnostics`, so the surface keeps the origin it was entered from and
        // Back walks Settings → Diagnostics → Error reports → Diagnostics →
        // Settings instead of looping.
        if (origin !== "errorReports") this.#diagnosticsOrigin = origin;
        return;
      case "errorReports":
        // The Error reports screen remembers where it was opened from (Diagnostics,
        // or the failed-start state; PLT-25).
        this.#errorReportsOrigin = origin;
        return;
      case "setup":
        // The setup screen remembers where it was opened from (Settings through
        // its card; the first-run entry has Home as its origin — UI-47).
        this.#setupOrigin = origin;
        return;
      case "cluster":
        // The cluster screen remembers where it was opened from (Settings through
        // its card; Cluster-Sync-MVP UI card). Returning from `setup` is not a new
        // origin (issue 493): the error state's permission jump opens the Setup
        // permission rows and their Back returns here, so the cluster screen keeps
        // the origin it was entered from (the settings rule).
        if (origin !== "setup") this.#clusterOrigin = origin;
        return;
      default:
        return;
    }
  }

  /** Clear the wide chrome values the mounted screen wrote through ScreenContext. */
  #clearWideChrome(): void {
    this.#wideSubtitle = "";
    this.#wideLinkLabel = "";
    this.#wideLinkName = "";
    this.#wideActionLabel = "";
    this.#wideActionName = "";
    this.#wideFooterLabel = "";
    this.#wideFooterAction = "";
    this.#wideFooterDisabled = false;
    this.#wideFooterLeading = [];
  }

  /** The fixture set to answer ipc from; "" means the real bridge. */
  get fixture(): string {
    return this.#fixture;
  }

  set fixture(value: string) {
    const next = textWord(value);
    if (next === this.#fixture) return;
    this.#fixture = next;
    if (next === "") this.removeAttribute("fixture");
    else this.reflectString("fixture", next);
    if (this.#connected) {
      this.#restoreTransport();
      void this.boot();
    }
  }

  get theme(): ThemeName {
    return this.#theme;
  }

  set theme(value: string) {
    const next: ThemeName = value === THEME_LIGHT ? THEME_LIGHT : THEME_DARK;
    if (next === this.#theme) return;
    this.#theme = next;
    this.reflectString("theme", next);
    if (this.#connected) this.#applyDocumentTheme();
    this.requestRender();
  }

  get density(): DensityName {
    return this.#density;
  }

  set density(value: string) {
    const next: DensityName = value === DENSITY_ANALYSIS ? DENSITY_ANALYSIS : DENSITY_WORKOUT;
    if (next === this.#density) return;
    this.#density = next;
    this.reflectString("density", next);
    if (this.#connected) this.#applyDocumentTheme();
    this.requestRender();
  }

  /** The error the last boot or poll left the shell in, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  // ---- lifecycle ---------------------------------------------------------

  override connectedCallback(): void {
    super.connectedCallback();
    this.#connected = true;
    this.addEventListener("sb-action", this.onAction);
    window.addEventListener("resize", this.onViewportChange);
    window.addEventListener("keydown", this.onFullscreenKey);
    document.addEventListener("visibilitychange", this.onVisibilityChange);
    this.#stopSystemBack = onSystemBack(this.handleSystemBack);
    this.#stopOpenRide = onOpenRide(() => this.navigate("workout"));
    this.#applyDocumentTheme();
    void this.boot();
  }

  disconnectedCallback(): void {
    this.#connected = false;
    this.#endBootReads();
    this.#stopSystemBack?.();
    this.#stopSystemBack = null;
    this.#stopOpenRide?.();
    this.#stopOpenRide = null;
    window.removeEventListener("resize", this.onViewportChange);
    window.removeEventListener("keydown", this.onFullscreenKey);
    document.removeEventListener("visibilitychange", this.onVisibilityChange);
    this.removeEventListener("sb-action", this.onAction);
    this.#bootToken += 1;
    this.#booted = false;
    this.#error = null;
    this.#rideActive = false;
    this.#freeRideOrigin = null;
    this.#pairOrigin = null;
    this.#syncOrigin = null;
    this.#syncProvider = null;
    this.#auditOrigin = null;
    this.#diagnosticsOrigin = null;
    this.#errorReportsOrigin = null;
    this.#setupOrigin = null;
    this.#clusterOrigin = null;
    this.#stopRailPoll();
    this.#stopPoll();
    this.#stopClusterWatch();
    this.#mirror = null;
    this.#mirrorRideId = null;
    this.#clusterHasSession = false;
    this.#unmountScreen();
    this.#restoreTransport();
    this.#restoreDocumentTheme();
  }

  // ---- public API --------------------------------------------------------

  /**
   * Paint the requested route and run the start reads behind it (issue 563).
   *
   * The shell never waits on the core to show its first screen: the route
   * screen (Home on a cold start) mounts on the first render and
   * `capabilities`, `athlete_settings` and `setup_state` are read alongside
   * it, applying their answers when they land — no answer gates the painted
   * screen. A non-empty `fixture` installs that fixture transport before the
   * paint. Any failure that the core itself answers (no bridge, unknown
   * fixture, unknown route, a refused `capabilities`) becomes the error state
   * with `Retry` — boot never throws. A read that never answers never takes
   * the screen away: at `BOOT_READ_DEADLINE_MS` the start is recorded as one
   * failed-start report and the painted screen stays (issue 563 retired the
   * blocking deadline dialog of issue 507/543 — a promise that never settles
   * failed at every deadline, and the first screen must not depend on it).
   */
  async boot(): Promise<void> {
    const token = ++this.#bootToken;
    this.#bootPhases = [];
    this.#bootStartedAt = performance.now();
    this.#bootAttempts = 0;
    this.#markBoot("js-boot-entry");
    this.#endBootReads();
    // issue 507/543: the reads of one boot share a single "this boot ended"
    // signal — `deadline` settles with `null` when `#endBootReads` ends the
    // boot (a failure, a newer boot, a disconnect), which wakes the read still
    // pending so it stops without touching the shell. The report budget is
    // armed per read in `step` below, so a slow read only spends its own.
    let bootEnded = false;
    let readBudgetSpent = false;
    let endDeadline!: () => void;
    const deadline = new Promise<null>((resolve) => {
      endDeadline = () => {
        bootEnded = true;
        resolve(null);
      };
    });
    this.#endBootDeadline = endDeadline;
    /**
     * Wait for one start read under its own [`BOOT_READ_DEADLINE_MS`] budget,
     * counted from this call. The race answers `null` when the read delivered
     * no value: its budget ran out (the timer below recorded the failed start
     * — the painted screen stays), or the boot ended first (a newer boot took
     * over), so the caller stops there without touching the shell. A read that
     * fails itself rejects, as before. The previous read's budget is disarmed
     * here and the last one by `#endBootReads` when the boot ends, so no timer
     * of one read can fire into a later step or a finished boot.
     */
    const step = <T>(command: string, read: () => Promise<T>): Promise<T | null> => {
      if (this.#bootReadTimer !== null) {
        clearTimeout(this.#bootReadTimer);
        this.#bootReadTimer = null;
      }
      this.#markBoot(`${command} asked`);
      const budget = new Promise<null>((resolve) => {
        this.#bootReadTimer = setTimeout(() => {
          this.#bootReadTimer = null;
          readBudgetSpent = true;
          this.#markBoot("deadline-fired");
          this.#recordStuckStart(command);
          resolve(null);
        }, BOOT_READ_DEADLINE_MS);
      });
      return Promise.race([read(), budget, deadline]);
    };
    this.#stopPoll();
    this.#stopClusterWatch();
    this.#mirror = null;
    this.#mirrorRideId = null;
    this.#clusterHasSession = false;
    this.#unmountScreen();
    this.#error = null;
    this.#detailsOpen = false;
    this.#booted = false;
    this.#athleteName = "";
    this.#railDevices = [];
    this.#stopRailPoll();
    this.#railToken += 1;
    this.#pendingMode = null;
    this.#intentQueue = [];
    this.#pendingScale = 0;
    this.#lastSession = null;
    this.#unfinishedRideId = null;

    if (!isRoute(this.#route)) {
      const error: ErrorDto = { message: `unknown route: ${this.#route}`, retryable: false };
      this.#failBoot(error, BOOT_ACTION);
      return;
    }

    if (this.#fixture !== "") {
      try {
        const transport: Transport = createFixtureTransport(this.#fixture);
        setTransport(transport);
        this.#fixtureInstalled = true;
      } catch (error: unknown) {
        this.#failBoot(toErrorDto(error), BOOT_ACTION);
        return;
      }
    }

    // issue 563: FIRST PAINT — the requested route mounts right here, on the
    // first render, without waiting on any core read. On the phone the page
    // runs ~100 ms after the process starts; the start screen is up with it.
    this.#booted = true;
    this.#markBoot("first-paint");
    this.reflectString("route", this.#route);
    this.requestRender();

    // The three start reads, behind the painted screen. `step` answers null
    // when the report budget ran out (the failed start is recorded, the screen
    // stays) or a newer boot took over; a read that fails itself rejects.
    try {
      // The probe is a liveness check only — its answer is awaited and
      // discarded (capability-truth.test.ts pins that shape).
      //
      // issue 755: a retryable still-opening answer (`reason === "storeStillOpening"`)
      // is retried inside this read's share of `BOOT_READ_DEADLINE_MS` while
      // the startup worker keeps opening the store; the painted first screen
      // stays (issue 563). Any other answer — or running out of budget —
      // fails the start as before.
      const alive = await step("capabilities", async () => {
        const readStart = performance.now();
        const sleep = (ms: number): Promise<void> =>
          new Promise((resolve) => setTimeout(resolve, ms));
        for (;;) {
          this.#bootAttempts += 1;
          try {
            await capabilities();
            return true;
          } catch (error: unknown) {
            const dto = toErrorDto(error);
            if (dto.retryable !== true || dto.reason !== STILL_OPENING_REASON) throw dto;
            const remaining = BOOT_READ_DEADLINE_MS - (performance.now() - readStart);
            if (remaining <= STILL_OPENING_RETRY_MS) throw dto;
            await sleep(STILL_OPENING_RETRY_MS);
            if (bootEnded || readBudgetSpent) throw dto;
          }
        }
      });
      if (alive === null) return;
      this.#markBoot("capabilities answered");
      // `capabilities` is the shell's own readiness gate
      // (`startup.shell(STARTUP_WAIT)` behind the command), so its answer is
      // the first instant the shared UI can call the core shell ready.
      this.#markBoot("core-ready");
    } catch (error: unknown) {
      this.#markBoot("capabilities failed");
      if (token !== this.#bootToken || !this.#connected) return;
      this.#failBoot(toErrorDto(error), "capabilities");
      return;
    }

    // The athlete name for the wide rail foot: a read that never fails the
    // boot — a shell without the read simply shows no name line.
    try {
      const settings = await step("athlete_settings", athleteSettings);
      if (settings === null) return;
      this.#markBoot("athlete_settings answered");
      if (token === this.#bootToken && typeof settings.athleteName === "string") {
        this.#athleteName = settings.athleteName;
        if (this.#laptopShell !== null) {
          this.#laptopShell.applyProps({ athlete: this.#athleteName });
        }
      }
    } catch {
      this.#markBoot("athlete_settings failed");
      if (token !== this.#bootToken) return;
      this.#athleteName = "";
    }
    // The first-run step (UI-47, PLT-21, §8.11; Q47 = a): `setup_state`
    // answers the first-run flag once per boot. A fresh store (`firstRun:
    // true`) opens the `setup` route as the entry step on the way to Home; a
    // completed store answers `firstRun: false` and the shell keeps the
    // painted route. The read never fails the boot — a shell without the
    // command keeps its route (like the athlete-name read above).
    try {
      const setup = await step("setup_state", setupState);
      if (setup === null) return;
      this.#markBoot("setup_state answered");
      if (
        token === this.#bootToken &&
        this.#connected &&
        setup.firstRun === true &&
        this.#route === "home"
      ) {
        this.navigate("setup");
      }
    } catch {
      this.#markBoot("setup_state failed");
      // A shell without `setup_state` keeps its requested route.
    }
    if (token !== this.#bootToken) return;
    // The live notification's tap (issue 699): a cold start from the
    // notification opens the Ride screen once the boot reads settled. The
    // read is synchronous, so the boot stays microtask-tight.
    if (readOpenRideRequest()) this.navigate("workout");
    // A start that finished leaves no error report (PLT-25): the phase trail
    // belongs to a failed start only, so drop it — a later command error's
    // Details block then carries no stale boot lines.
    this.#bootPhases = [];
    this.#endBootReads();
    if (token === this.#bootToken && this.#connected) this.#syncClusterWatch();
  }

  /**
   * End the start reads of this boot: disarm the report budget of the read in
   * flight, wake the read still pending through the boot-ended signal it was
   * given, and drop the timer state. Every way out of `boot()` — finished,
   * failed, taken over by a newer boot, disconnected — runs through here, so
   * no read timer survives its boot.
   */
  #endBootReads(): void {
    if (this.#bootReadTimer !== null) {
      clearTimeout(this.#bootReadTimer);
      this.#bootReadTimer = null;
    }
    const end = this.#endBootDeadline;
    this.#endBootDeadline = null;
    if (end !== null) end();
  }

  /** Show another route. Navigating to the current route is a no-op. */
  navigate(route: RouteName): void {
    if (!isRoute(route) || route === this.#route) return;
    this.route = route;
  }

  /**
   * The back target for the current route (UI-24): the route table's static
   * edge — `home` on the nav/tab destinations, `settings` included (issue
   * 510: deterministic, never history-dependent) — except on the origin-
   * remembering flow steps (`freeRideStart`, `pair`, `sync`, `audit`,
   * `diagnostics`, `errorReports`, `setup`, `cluster`), which return to the
   * route they were entered from — `home` when the shell was booted straight
   * into them (dev harness) and no origin is known — and on the `summary`
   * route showing a stored ride, where the L11 back chevron walks back to
   * History.
   */
  private backTarget(): RouteName | null {
    if (this.#route === "freeRideStart") return this.#freeRideOrigin ?? "rideStart";
    if (this.#route === "pair") return this.#pairOrigin ?? "home";
    if (this.#route === "sync") return this.#syncOrigin ?? "home";
    if (this.#route === "audit") return this.#auditOrigin ?? "sync";
    if (this.#route === "diagnostics") return this.#diagnosticsOrigin ?? "home";
    if (this.#route === "errorReports") return this.#errorReportsOrigin ?? "home";
    if (this.#route === "setup") return this.#setupOrigin ?? "home";
    if (this.#route === "cluster") return this.#clusterOrigin ?? "home";
    if (this.#route === "summary" && this.#rideContext?.route === "summary") return "history";
    return backRouteOf(this.#route);
  }

  /**
   * The one back edge (issue 437): the header chevron's `sb-action { name:
   * "back" }` and the Android system back press both end here, so the hardware
   * key walks the same route edge as the chevron and the same guards hold.
   *
   * Back on the workout route is a mid-workout leave (PLT-16): it opens the
   * guarded DialogDanger on the recording ride instead of navigating away from
   * it (UI-22). Everywhere else the press walks [`backTarget`]. Answers whether
   * the press was answered — `false` only on a route with no back edge (`home`),
   * where the caller decides what a press means.
   */
  private handleBack(): boolean {
    // issue 463 (findings 12-13): while the error state is showing, back is
    // that state's Close action — clear the error and land on Home with a
    // fresh boot. The route table is never walked under the still-rendered
    // error view, and the press answers `true` so `handleSystemBack` never
    // reaches `leaveApp()` from the error screen. Issue 800: the Error
    // reports screen opened from that state is the one exception — its back
    // walks its own route edge to the origin route, where the failed-start
    // view shows again (`#error` stays set, no re-boot).
    if (this.#error !== null && this.#route !== "errorReports") {
      this.#closeError();
      return true;
    }
    if (this.#mounted === "workout" && Workout.requestExit()) {
      return true;
    }
    const back = this.backTarget();
    if (back === null) return false;
    this.navigate(back);
    return true;
  }

  /**
   * issue 463: leave the error state — clear the error, go to Home and boot
   * again so the shell comes back with fresh state instead of the failed read
   * (the same `boot()` the Retry action runs, on the Home route). Nothing is
   * sent to the core here: no command and no `leaveApp()`. Inert while no
   * error is showing.
   */
  #closeError(): void {
    if (this.#error === null) return;
    this.navigate("home");
    void this.boot();
  }

  /**
   * The Android system back press (hardware key or gesture; issue 437): the
   * same edge as the header chevron through [`handleBack`]. On `home` — the
   * route with no back edge — there is nothing to walk, so the shell leaves the
   * app instead (Android's own root back: the activity finishes). While the
   * error state is showing `handleBack` closes it (issue 463), so the press
   * never reaches `leaveApp()` from the error screen. A refused leave is
   * swallowed: the listener stays registered, the press is a no-op and the
   * next press asks again.
   */
  private readonly handleSystemBack = (): void => {
    if (!this.#connected) return;
    if (this.handleBack()) return;
    void leaveApp().catch(() => undefined);
  };

  /**
   * Route one NavRail / phone-tab-bar item (`sb-action { name: "nav", item }`,
   * UI-24): workouts → choose, history → history, devices → devices (UI-32:
   * the rail's Devices item is no longer inert), settings → settings,
   * home → home, ride → the active ride or the ride-start screen. A tap on
   * Ride never starts a ride; the ride-start screen lets the athlete choose
   * workout or free ride.
   */
  private handleNavItem(item: string): void {
    switch (item) {
      case "home":
        this.navigate("home");
        return;
      case "workouts":
        this.navigate("choose");
        return;
      case "history":
        this.navigate("history");
        return;
      case "devices":
        this.navigate("devices");
        return;
      case "settings":
        this.navigate("settings");
        return;
      case "ride":
        // The Ride slot (phone bar and rail): an active ride returns to the
        // 04 Workout route; with no ride the ride-start screen opens (v0.1.6,
        // operator report 2026-12-20: the tap landed on the library the
        // athlete already saw) — `Choose workout` goes to the library, `Free
        // ride` opens the free-ride start step (one `Start` and the 5 s
        // countdown before `start_free_ride`). Nothing starts here: a ride
        // starts only from an explicit choice.
        this.navigate(this.#rideActive ? "workout" : "rideStart");
        return;
      default:
        // An unknown nav item is inert.
        return;
    }
  }

  // ---- render ------------------------------------------------------------

  protected render(): void {
    this.classList.add("sb-app-shell");
    const wide = this.#wideComposition();
    if (wide) this.dataset.layout = "wide";
    else delete this.dataset.layout;
    const parts = this.ensureParts();
    this.applyLayout(wide, parts);

    // PLT-25: the Error reports screen opens from the startup-failure state
    // too — its commands read the error-report directory without the store, so
    // the screen is shown even while `#error` is set.
    const errorReportsOpen = this.#error !== null && this.#route === "errorReports";
    if (this.#error !== null && !errorReportsOpen) {
      // Issue 800: leaving the Error reports route while the start is still
      // failed unmounts the screen so a later re-entry mounts it fresh and
      // `begin()` re-reads the report directory.
      this.#unmountScreen();
      parts.screenHost.hidden = true;
      parts.errorView.hidden = false;
      parts.errorDetails.hidden = false;
      parts.errorCloseButton.hidden = false;
      parts.errorReportsButton.hidden = false;
      parts.errorView.applyProps({
        title: t("app.error.title"),
        body:
          this.#error.reason === STILL_OPENING_REASON
            ? t("app.error.stillOpening")
            : `${t("app.error.body")} (${this.#error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: RETRY_ACTION
      });
      this.#syncErrorDetails(parts);
      return;
    }

    parts.errorView.hidden = true;
    parts.errorDetails.hidden = true;
    parts.errorCloseButton.hidden = true;
    parts.errorReportsButton.hidden = true;
    parts.errorDetailsText.hidden = true;
    parts.screenHost.hidden = false;
    if (this.#booted || errorReportsOpen) this.#syncScreen(wide);
  }

  /**
   * Compact/medium: the screen host and error view stack directly in the
   * shell (UI-06). Wide (≥ 1200 px and a wide route): they move into the
   * content slot of the LaptopShell (nav rail + ScreenHeader + content) — or,
   * on a full-bleed ride route (L03, UI-20), the screen host fills the shell
   * alone. The version line lives at the bottom of the Settings screen
   * (v0.1.3), not in a shell footer.
   */
  private applyLayout(wide: boolean, parts: ShellParts): void {
    if (wide) {
      this.#applyWideLayout(parts);
      return;
    }
    this.#mountStandaloneParts(parts);
  }

  /** The wide composition: the full-bleed host or the LaptopShell content slot. */
  #applyWideLayout(parts: ShellParts): void {
    const route: RouteName = isRoute(this.#route) ? this.#route : "home";
    // The failed-start view is the same composition on both widths (no
    // LaptopShell, no rail, no route title) — `#fail` clears `#booted`, so the
    // error state stays a plain standalone view. `workout` stays full bleed
    // always (L03, UI-20); every other wide route mounts the laptop
    // composition (nav rail, header, content).
    if (!this.#booted || WIDE_FULL_BLEED_ROUTES.includes(route)) {
      if (this.firstElementChild !== parts.screenHost) {
        this.replaceChildren(parts.screenHost, parts.errorView, parts.errorDetails);
      }
      return;
    }
    const laptop = this.ensureLaptopShell();
    laptop.applyProps(this.#wideProps(route));
    if (this.firstElementChild !== laptop) this.replaceChildren(laptop);
    this.#appendScreenParts(laptop.contentSlot, parts);
  }

  /** The screen host and error parts as the shell's own children (compact). */
  #mountStandaloneParts(parts: ShellParts): void {
    if (parts.screenHost.parentElement !== this) {
      this.replaceChildren(parts.screenHost, parts.errorView, parts.errorDetails);
    }
  }

  /** The LaptopShell props of the current route and wide chrome values. */
  #wideProps(route: RouteName): Record<string, unknown> {
    const openedRide = this.#rideContext?.route === "summary";
    return {
      title: t(WIDE_TITLE_KEYS[route]),
      subtitle: this.#wideSubtitle,
      activeNav: WIDE_NAV_BY_ROUTE[route] ?? WIDE_NAV_ITEM,
      back: WIDE_BACK_ROUTES.includes(route) || (route === "summary" && openedRide),
      athlete: this.#athleteName,
      devices: this.#railDevices,
      linkLabel: this.#wideLinkLabel,
      linkName: this.#wideLinkName || undefined,
      actionLabel: this.#wideActionLabel,
      actionName: this.#wideActionName,
      footerLabel: this.#wideFooterLabel,
      footerAction: this.#wideFooterAction,
      footerDisabled: this.#wideFooterDisabled,
      footerLeading: this.#wideFooterLeading
    };
  }

  /** Move the screen host and error parts into the LaptopShell content slot. */
  #appendScreenParts(slot: HTMLElement, parts: ShellParts): void {
    if (parts.screenHost.parentElement !== slot) slot.append(parts.screenHost);
    if (parts.errorView.parentElement !== slot) slot.append(parts.errorView);
    if (parts.errorDetails.parentElement !== slot) slot.append(parts.errorDetails);
  }

  private ensureLaptopShell(): LaptopShell {
    if (this.#laptopShell !== null) return this.#laptopShell;
    const laptop = document.createElement("sb-laptop-shell") as LaptopShell;
    this.#laptopShell = laptop;
    return laptop;
  }

  /** True when the wide (laptop) composition is in force for this route. */
  #wideComposition(): boolean {
    if (!isRoute(this.#route) || !WIDE_ROUTES.includes(this.#route)) return false;
    return window.matchMedia(WIDE_MEDIA_QUERY).matches;
  }

  private ensureParts(): ShellParts {
    if (this.#parts !== null) return this.#parts;
    const screenHost = document.createElement("div");
    screenHost.className = "sb-app-shell__screen";
    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-app-shell__error");
    errorView.hidden = true;
    // ISSUE-261: the Details toggle lives beside the EmptyState (never inside
    // it — its render() owns its children and has one action slot). The block
    // is a <pre> of selectable text, hidden until the toggle opens it.
    const errorDetails = document.createElement("div");
    errorDetails.className = "sb-app-shell__error-details";
    errorDetails.hidden = true;
    const errorDetailsToggle = document.createElement("button");
    errorDetailsToggle.type = "button";
    errorDetailsToggle.className = "sb-app-shell__details-toggle";
    errorDetailsToggle.textContent = t("app.error.details");
    errorDetailsToggle.setAttribute("aria-expanded", "false");
    const errorDetailsText = document.createElement("pre");
    errorDetailsText.className = "sb-app-shell__details-text";
    errorDetailsText.id = `sb-app-shell-error-details-${++detailsBlockCounter}`;
    errorDetailsText.hidden = true;
    errorDetailsToggle.setAttribute("aria-controls", errorDetailsText.id);
    errorDetailsToggle.addEventListener("click", () => this.#toggleErrorDetails());
    // PLT-25: the failed-start state's entry into the Error reports screen —
    // visible only in the error state; the report screen reads the
    // error-report directory without the store. A contract secondary button,
    // not a copy of the Details toggle's CSS.
    const errorReportsButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    errorReportsButton.classList.add("sb-app-shell__error-reports");
    errorReportsButton.applyProps({
      label: t("app.error.errorReports"),
      action: "openErrorReports"
    });
    errorReportsButton.hidden = true;
    // issue 463 (findings 12-13): the error state's Close/Back control — the
    // first action of the details column, beside the Details toggle and the
    // Error reports entry, and the same contract secondary button (44 px
    // floor under `.sb-app-shell__error-close`). It emits `closeError`, which
    // clears the error and returns to Home with a fresh boot.
    const errorCloseButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    errorCloseButton.classList.add("sb-app-shell__error-close");
    errorCloseButton.applyProps({
      label: t("app.error.close"),
      action: CLOSE_ERROR_ACTION
    });
    errorCloseButton.hidden = true;
    errorDetails.append(
      errorCloseButton,
      errorDetailsToggle,
      errorReportsButton,
      errorDetailsText
    );
    this.replaceChildren(screenHost, errorView, errorDetails);
    this.#parts = {
      screenHost,
      errorView,
      errorDetails,
      errorDetailsToggle,
      errorDetailsText,
      errorCloseButton,
      errorReportsButton
    };
    return this.#parts;
  }

  /** ISSUE-261: open/close the error details block (native button click). */
  #toggleErrorDetails(): void {
    if (this.#error === null || this.#parts === null) return;
    this.#detailsOpen = !this.#detailsOpen;
    this.#syncErrorDetails(this.#parts);
  }

  /** Push the current details state + text into the toggle and the block. */
  #syncErrorDetails(parts: ShellParts): void {
    parts.errorDetailsToggle.textContent = t(
      this.#detailsOpen ? "app.error.hideDetails" : "app.error.details"
    );
    parts.errorDetailsToggle.setAttribute("aria-expanded", this.#detailsOpen ? "true" : "false");
    parts.errorDetailsText.hidden = !this.#detailsOpen;
    parts.errorDetailsText.textContent = this.#errorDetailsText();
  }

  /** The selectable error text of ISSUE-261 (full message, never truncated). */
  #errorDetailsText(): string {
    const error = this.#error;
    if (error === null) return "";
    const lines = [
      `${t("app.error.detailError")}: ${error.message}`,
      `${t("app.error.detailRetryable")}: ${
        error.retryable ? t("app.error.retryableYes") : t("app.error.retryableNo")
      }`,
      `${t("app.error.detailAction")}: ${this.#errorAction || BOOT_ACTION}`,
      `${t("app.error.detailRoute")}: ${this.#errorRoute}`,
      `${t("app.error.detailVersion")}: ${APP_VERSION}`,
      `${t("app.error.detailTime")}: ${this.#errorTime}`
    ];
    // PLT-25: the boot phase trail, the same marks the start-error report
    // carries (name + monotonic ms of the shared UI clock).
    if (this.#bootPhases.length > 0) {
      lines.push(`${t("app.error.detailPhases")}:`);
      for (const phase of this.#bootPhases) {
        lines.push(`  ${phase.name}: ${phase.atMs} ms`);
      }
    }
    return lines.join("\n");
  }

  #syncScreen(wide: boolean): void {
    const host = this.#parts?.screenHost;
    if (host === undefined || !isRoute(this.#route)) return;
    const route: RouteName = this.#route;

    if (this.#mounted === route && this.#mountedWide === wide) return;

    this.#unmountMountedScreen();

    const module = screenModuleFor(route, wide);
    module.mount(host, this.#screenContext(route, wide));
    this.#mounted = route;
    this.#mountedWide = wide;
    this.#mountedScreen = module;
    this.#resetContentScroll();
    // Entering (or changing) a wide route re-reads the rail foot's device
    // rows at once; while the wide layout is mounted the 2 s poll (issue 334)
    // keeps them current without a route change.
    if (wide) this.refreshRailDevices();
    this.#syncRailPoll(wide && !WIDE_FULL_BLEED_ROUTES.includes(route));
    this.#syncPoll();
    this.#syncClusterWatch();
    // Issue 695: entering the workout route on a mirrored member seeds the
    // screen with the mirrored DTO of the last cluster read.
    const mirror = this.#mirror;
    if (route === "workout" && mirror !== null) {
      Workout.updateCluster(mirror.session);
      Workout.update(mirror.dto);
    }
  }

  /**
   * Reset the wide shell's content scroll after a route change (issue 409):
   * the `.sb-laptop-shell__content` container keeps its `scrollTop` across
   * screens, so Back from Sync would land mid-page in Settings. Runs after the
   * new screen mounted; a compact layout has no content container.
   */
  #resetContentScroll(): void {
    const content = this.#laptopShell?.querySelector<HTMLElement>(".sb-laptop-shell__content");
    if (content != null) content.scrollTop = 0;
  }

  /** Stop the poll and unmount the screen the shell currently mounted. */
  #unmountMountedScreen(): void {
    if (this.#mounted === null) return;
    this.#stopPoll();
    this.#mountedScreen?.unmount();
    this.#mounted = null;
    this.#mountedScreen = null;
  }

  /** The ScreenContext of the route and width (wide chrome writers included). */
  #screenContext(route: RouteName, wide: boolean): ScreenContext {
    // The pair surface's origin (UI-33): the shell remembers where `pair` was
    // entered from, and the screen returns there after a successful pair when
    // it came from the pre-ride check (the §8.6 3 + 1 entry).
    const pairOrigin =
      route === "pair" && this.#pairOrigin !== null ? { origin: this.#pairOrigin } : {};
    const provider =
      route === "sync" && this.#syncProvider !== null ? { provider: this.#syncProvider } : {};
    const ride =
      this.#rideContext === null
        ? {}
        : { rideId: this.#rideContext.rideId, mergedFrom: this.#rideContext.mergedFrom };
    if (!wide) {
      return {
        route,
        navigate: (next) => this.navigate(next),
        wide: false,
        ...pairOrigin,
        ...provider,
        ...ride
      };
    }
    return {
      route,
      navigate: (next) => this.navigate(next),
      wide: true,
      // Issue 800: the failed-start wide composition mounts no LaptopShell
      // (`#applyWideLayout`), so the screen draws its own ScreenHeaderPhone.
      standalone: !this.#booted,
      ...this.#wideChromeWriters(),
      ...pairOrigin,
      ...provider,
      ...ride
    };
  }

  /** The wide shell chrome writers a screen reaches through ScreenContext. */
  #wideChromeWriters(): Pick<
    ScreenContext,
    "setHeader" | "setHeaderAction" | "setHeaderLink" | "setFooterAction"
  > {
    return {
      setHeader: (title, subtitle) => this.#setWideHeader(title, subtitle),
      setHeaderAction: (label, actionName) => this.#setWideHeaderAction(label, actionName),
      setHeaderLink: (label, actionName) => this.#setWideHeaderLink(label, actionName),
      setFooterAction: (label, actionName, disabled, leading) =>
        this.#setWideFooterAction(label, actionName, disabled, leading)
    };
  }

  /**
   * Read `devices_state()` once for the rail foot (ISSUE-234, issue 334). A failed
   * read leaves the rail without device rows — never the shell error state and
   * never the component's samples. The poll tick skips a read while one is in
   * flight or the window is hidden; every answer is token-guarded so a late
   * one never overwrites a newer read.
   */
  private refreshRailDevices(trigger: "immediate" | "poll" = "immediate"): void {
    if (trigger === "poll" && (this.#railInFlight || document.hidden)) return;
    const token = ++this.#railToken;
    this.#railInFlight = true;
    const settle = (rows: NavRailDeviceRow[]): void => {
      // A newer read owns the in-flight flag and the rail from here on.
      if (token !== this.#railToken) return;
      this.#railInFlight = false;
      if (!this.#connected) return;
      this.#railDevices = rows;
      this.#laptopShell?.applyProps({ devices: this.#railDevices });
    };
    devicesState().then(
      (dto) => settle(railDeviceRows(dto)),
      () => settle([])
    );
  }

  /** Start or stop the rail-foot poll (issue 334): only while a wide layout runs. */
  #syncRailPoll(active: boolean): void {
    if (active && this.#connected && this.#error === null && this.#booted) {
      if (this.#railPollTimer === null) {
        this.#railPollTimer = setInterval(
          () => this.refreshRailDevices("poll"),
          RAIL_POLL_MS
        );
      }
      return;
    }
    this.#stopRailPoll();
  }

  /** Stop the rail-foot poll and drop any answer still on its way. */
  #stopRailPoll(): void {
    if (this.#railPollTimer !== null) {
      clearInterval(this.#railPollTimer);
      this.#railPollTimer = null;
    }
    this.#railInFlight = false;
    this.#railToken += 1;
  }

  #unmountScreen(): void {
    if (this.#mounted === null) return;
    this.#mountedScreen?.unmount();
    this.#mounted = null;
    this.#mountedScreen = null;
  }

  /** Update the wide LaptopShell header (title, subtitle) from the screen. */
  #setWideHeader(title: string, subtitle: string): void {
    this.#wideSubtitle = subtitle;
    this.#laptopShell?.applyProps({ title, subtitle });
  }

  /** Update the wide LaptopShell header's text action (L04 Summary's Quit). */
  #setWideHeaderAction(label: string, actionName: string): void {
    this.#wideActionLabel = label ?? "";
    this.#wideActionName = actionName ?? "";
    this.#laptopShell?.applyProps({
      actionLabel: this.#wideActionLabel,
      actionName: this.#wideActionName
    });
  }

  /** Update the wide LaptopShell header's secondary text action (L04 `Details ›`). */
  #setWideHeaderLink(label: string, actionName: string): void {
    this.#wideLinkLabel = label ?? "";
    this.#wideLinkName = actionName ?? "";
    this.#laptopShell?.applyProps({
      linkLabel: this.#wideLinkLabel,
      linkName: this.#wideLinkName || undefined
    });
  }

  /**
   * Update the wide LaptopShell footer: the one primary action (ISSUE-249)
   * and the optional leading actions before it (issue 416).
   */
  #setWideFooterAction(
    label: string,
    actionName: string,
    disabled = false,
    leading: readonly LaptopFooterAction[] = []
  ): void {
    const nextLabel = label ?? "";
    const nextAction = actionName ?? "";
    const nextDisabled = disabled === true;
    const nextLeading = normalizeFooterActions(leading);
    if (
      nextLabel === this.#wideFooterLabel &&
      nextAction === this.#wideFooterAction &&
      nextDisabled === this.#wideFooterDisabled &&
      sameFooterActions(nextLeading, this.#wideFooterLeading)
    ) {
      return;
    }
    this.#wideFooterLabel = nextLabel;
    this.#wideFooterAction = nextAction;
    this.#wideFooterDisabled = nextDisabled;
    this.#wideFooterLeading = nextLeading;
    this.#laptopShell?.applyProps({
      footerLabel: this.#wideFooterLabel,
      footerAction: this.#wideFooterAction,
      footerDisabled: this.#wideFooterDisabled,
      footerLeading: this.#wideFooterLeading
    });
  }

  // ---- poll (NFR-09) -----------------------------------------------------

  #syncPoll(): void {
    if (
      this.#mounted === "workout" &&
      this.#booted &&
      this.#error === null &&
      this.#mirror === null
    ) {
      this.#startPoll();
    } else {
      this.#stopPoll();
    }
  }

  #startPoll(): void {
    if (this.#pollTimer !== null) return;
    this.#pollGeneration += 1;
    this.#pollFailures = 0;
    const generation = this.#pollGeneration;
    this.#pollTimer = setInterval(() => void this.#pollTick(generation), POLL_INTERVAL_MS);
    void this.#pollTick(generation);
  }

  #stopPoll(): void {
    if (this.#pollTimer === null) return;
    clearInterval(this.#pollTimer);
    this.#pollTimer = null;
    this.#pollGeneration += 1;
    this.#pollInFlight = false;
    this.#pollFailures = 0;
  }

  // ---- the app-level cluster watch (CS-13, issue 695) ----------------------

  /** Start the cluster watch on the booted shell; a second call is a no-op. */
  #syncClusterWatch(): void {
    this.#startClusterWatch();
  }

  /** Start the watch: the first read runs at once, then re-arms by cadence. */
  #startClusterWatch(): void {
    if (this.#clusterTimer !== null) return;
    this.#clusterWatchGeneration += 1;
    void this.#clusterTick(this.#clusterWatchGeneration);
  }

  /** Stop the watch and drop any answer still on its way. */
  #stopClusterWatch(): void {
    if (this.#clusterTimer !== null) {
      clearTimeout(this.#clusterTimer);
      this.#clusterTimer = null;
    }
    this.#clusterWatchGeneration += 1;
    this.#clusterInFlight = false;
  }

  /** Re-arm the next tick at 100 ms while a session exists, else 1 s (D6). */
  #scheduleClusterTick(generation: number): void {
    if (generation !== this.#clusterWatchGeneration) return;
    const delay = this.#clusterHasSession ? POLL_INTERVAL_MS : CLUSTER_POLL_MS;
    this.#clusterTimer = setTimeout(() => void this.#clusterTick(generation), delay);
  }

  /**
   * One read of `cluster_state` (CS-13, CLU-19, issue 695): one read in
   * flight, skipped while the window is hidden; best effort — a failed read
   * keeps the last known session and never touches the ride's own poll or
   * recording.
   */
  async #clusterTick(generation: number): Promise<void> {
    this.#clusterTimer = null;
    if (!document.hidden && !this.#clusterInFlight) {
      this.#clusterInFlight = true;
      try {
        const state = await clusterState();
        if (generation === this.#clusterWatchGeneration) this.#applyClusterState(state);
      } catch {
        // Best effort: the ride's own poll and recording never depend on the
        // cluster read; the last known session stands.
      } finally {
        if (generation === this.#clusterWatchGeneration) this.#clusterInFlight = false;
      }
    }
    this.#scheduleClusterTick(generation);
  }

  /**
   * Feed one cluster read: the session block of the mounted workout, the
   * mirrored workout DTO and the auto-navigation rule (D6, CLU-10).
   *
   * A ride started on another member (`session.ride` with another
   * `hostDeviceId`, phase running or paused) switches this member to the
   * `workout` route from any route and paints the mirrored DTO from the same
   * read; a member already on the idle workout screen swaps to it in place.
   * The edge-trigger remembers the last navigated ride id, so navigating away
   * is not yanked back until a new ride id appears. Finish (phase `finished`
   * or a vanished ride block) lands on Home: a mirror has no local ride
   * record to summarise.
   */
  #applyClusterState(state: ClusterStateDto): void {
    const session = state.session ?? null;
    this.#clusterHasSession = session !== null;
    const ride = session?.ride ?? null;
    const ownId = state.thisDevice.id;
    const mirror =
      session !== null &&
      ride !== null &&
      !this.#rideActive &&
      ride.hostDeviceId !== ownId &&
      (ride.phase === "running" || ride.phase === "paused")
        ? { session, ride }
        : null;

    if (mirror !== null) {
      const isNew = this.#mirrorRideId !== mirror.ride.rideId;
      this.#mirrorRideId = mirror.ride.rideId;
      this.#mirror = { session: mirror.session, dto: mirrorSessionDto(mirror.ride, mirror.session) };
      if (this.#mounted === "workout") {
        this.#stopPoll();
        Workout.updateCluster(this.#mirror.session);
        Workout.update(this.#mirror.dto);
      } else if (isNew) {
        this.navigate("workout");
      }
      return;
    }

    if (this.#mirror !== null) {
      this.#mirror = null;
      this.#mirrorRideId = null;
      this.navigate("home");
      return;
    }

    if (this.#mounted === "workout") Workout.updateCluster(session);
  }

  async #pollTick(generation: number): Promise<void> {
    if (
      generation !== this.#pollGeneration ||
      this.#mounted !== "workout" ||
      this.#pollInFlight
    ) {
      return;
    }
    this.#pollInFlight = true;
    try {
      const dto: SessionStateDto = await sessionState();
      if (generation !== this.#pollGeneration || this.#mounted !== "workout") return;
      if (this.#pollFailures > 0) {
        this.#pollFailures = 0;
        Workout.pollRestored();
      }
      // review 280 D2: a poll never overwrites the optimistic scale — it is painted
      // with `scalePercent + #pendingScale` while scale intents are pending.
      this.#paint(dto);
      if (dto.state !== SESSION_RUNNING) {
        this.#stopPoll();
        // A session-finished transition (UI-22): as soon as the summary DTO
        // is available (`ride_summary` resolves) the shell routes to `summary`.
        void this.#routeToSummaryWhenAvailable();
      }
    } catch {
      if (generation !== this.#pollGeneration) return;
      // issue 287: one failed `session_state` poll is transport noise — the last
      // snapshot stays painted and the next tick retries. Only N consecutive
      // failures warn in the ride screen; the shell never drops a recording
      // ride into its error state (the core keeps recording either way).
      this.#pollFailures += 1;
      if (this.#pollFailures === POLL_FAILURE_THRESHOLD) Workout.pollLost();
    } finally {
      if (generation === this.#pollGeneration) this.#pollInFlight = false;
    }
  }

  // ---- live command surface (UI-22, BE-06) --------------------------------

  /**
   * GO (tap 3, PLT-15): call `go` — the core writes the first target, opens the
   * ride record, starts its 1 Hz tick thread and answers with the running
   * snapshot — then enter the workout route seeded with that snapshot. The
   * 100 ms `session_state` poll takes over from there.
   *
   * issue 462 finding 11: while an unfinished ride waits, the command is never
   * sent — `home_state` is read first and a waiting ride routes to Home, whose
   * offer carries Resume / Start fresh. A refusal that still names an
   * unfinished ride (a race) becomes the same offer, never the error state.
   */
  private async runGo(controlMode?: GoControlMode): Promise<void> {
    if (this.#commandBusy) return;
    const token = this.#bootToken;
    this.#commandBusy = true;
    try {
      if (!(await this.#startAllowed(token))) return;
      const snapshot = await go(controlMode);
      if (token !== this.#bootToken || !this.#connected) return;
      this.#rideActive = true;
      this.navigate("workout");
      // The route mount happens on the render microtask; seed the screen with
      // the returned snapshot so the first paint is already the running ride.
      await Promise.resolve();
      if (token === this.#bootToken && this.#mounted === "workout") {
        this.#paint(snapshot);
      }
    } catch (error: unknown) {
      this.#failStartCommand(token, error, "go");
    } finally {
      this.#endCommand();
    }
  }

  /**
   * Free ride (WKT-26, BE-22): the Home entry calls `start_free_ride` — no
   * plan, SIM with manual resistance and no target — then enters the workout
   * route seeded with the running snapshot the command answers, exactly like
   * GO. A refusal (e.g. a ride already running) lands in the error state —
   * except the unfinished-ride refusal (issue 462 finding 11), which is checked
   * before the command and routed to the offer like GO.
   */
  private async runStartFreeRide(): Promise<void> {
    if (this.#commandBusy) return;
    const token = this.#bootToken;
    this.#commandBusy = true;
    try {
      if (!(await this.#startAllowed(token))) return;
      const snapshot = await startFreeRide();
      if (token !== this.#bootToken || !this.#connected) return;
      this.#rideActive = true;
      this.navigate("workout");
      await Promise.resolve();
      if (token === this.#bootToken && this.#mounted === "workout") {
        this.#paint(snapshot);
      }
    } catch (error: unknown) {
      this.#failStartCommand(token, error, "start_free_ride");
    } finally {
      this.#endCommand();
    }
  }

  /**
   * The start-command gate (issue 462 finding 11): read the unfinished-ride marker
   * and answer whether a start command (`go`, `start_free_ride`) may run. A
   * waiting ride shows the offer and answers false — the command is never
   * sent; a boot that moved on while reading answers false without a word.
   */
  async #startAllowed(token: number): Promise<boolean> {
    const blocked = await this.#blockingUnfinishedRide();
    if (token !== this.#bootToken || !this.#connected) return false;
    if (blocked === null) return true;
    this.showUnfinishedRide();
    return false;
  }

  /**
   * The unfinished ride blocking every start path (issue 462 finding 11, DATA-01):
   * `home_state().unfinishedRideId` read before a start command, tolerant — a
   * failed read falls back to the last known marker (null when no read ever
   * saw one), so the gate never turns a read failure into a refusal.
   */
  async #blockingUnfinishedRide(): Promise<string | null> {
    try {
      const dto = await homeState();
      this.#unfinishedRideId =
        typeof dto.unfinishedRideId === "string" ? dto.unfinishedRideId : null;
    } catch {
      // Tolerant: the last known marker stands.
    }
    return this.#unfinishedRideId;
  }

  /**
   * A start command (`go`, `start_free_ride`) failed: the ordinary refusal
   * lands in the shell's error state with the core's message — an answer that
   * arrives after the boot moved on is dropped, and a refusal that names an
   * unfinished ride (a race with the gate, issue 462 finding 11) becomes the
   * offer instead.
   */
  #failStartCommand(token: number, error: unknown, action: string): void {
    if (token !== this.#bootToken) return;
    if (this.#handleUnfinishedRefusal(error)) return;
    this.#fail(toErrorDto(error), action);
  }

  /**
   * A start command that was refused because an unfinished ride waits (a race
   * with the gate): remember the ride id and show the offer instead of the
   * error state. Answers whether the refusal was answered here.
   */
  #handleUnfinishedRefusal(error: unknown): boolean {
    const rideId = unfinishedRideIdFromError(toErrorDto(error));
    if (rideId === null) return false;
    this.#unfinishedRideId = rideId;
    this.showUnfinishedRide();
    return true;
  }

  /**
   * Make the unfinished ride visible (issue 462 finding 11): route to Home, whose
   * screen reads `home_state` and renders the offer at the top of the content.
   * When the shell already stands on Home, the screen is re-mounted so its
   * read runs again.
   */
  private showUnfinishedRide(): void {
    if (this.#route === "home") this.#reloadMountedScreen();
    else this.navigate("home");
  }

  /**
   * Unmount and re-mount the current route's screen: the gate screens read
   * `home_state` on mount, so a fresh mount re-reads state the shell changed
   * (Start fresh while the gated chooser is on screen, issue 462 finding 11).
   */
  #reloadMountedScreen(): void {
    this.#stopPoll();
    this.#mountedScreen?.unmount();
    this.#mounted = null;
    this.#mountedScreen = null;
    this.requestRender();
  }

  /**
   * Resume on the unfinished-ride banner (DATA-01, BE-27): `resume_unfinished
   * _ride` continues the ride a crash left behind — the same ride id — and
   * answers with the running snapshot, which seeds the 04 Workout screen
   * exactly like GO.
   */
  private async runResumeUnfinishedRide(rideId: string): Promise<void> {
    if (this.#commandBusy) return;
    const token = this.#bootToken;
    this.#commandBusy = true;
    try {
      const snapshot = await resumeUnfinishedRide(rideId);
      if (token !== this.#bootToken || !this.#connected) return;
      this.#unfinishedRideId = null;
      this.#rideActive = true;
      this.navigate("workout");
      await Promise.resolve();
      if (token === this.#bootToken && this.#mounted === "workout") {
        this.#paint(snapshot);
      }
    } catch (error: unknown) {
      if (token === this.#bootToken) this.#fail(toErrorDto(error), "resume_unfinished_ride");
    } finally {
      this.#endCommand();
    }
  }

  /**
   * Start fresh on the unfinished-ride banner (DATA-01, BE-27):
   * `start_fresh` finalises the recovered ride before anything new can be
   * minted; the chooser then opens, as the Home action's route asks. Coming
   * from a gated chooser (issue 462 finding 11) the mounted screen is re-mounted
   * so its `home_state` read sees the now-resolved state.
   */
  private async runStartFresh(): Promise<void> {
    if (this.#commandBusy) return;
    const token = this.#bootToken;
    this.#commandBusy = true;
    try {
      await startFresh();
      if (token !== this.#bootToken || !this.#connected) return;
      this.#rideActive = false;
      this.#unfinishedRideId = null;
      if (this.#route === "choose") this.#reloadMountedScreen();
      else this.navigate("choose");
    } catch (error: unknown) {
      if (token === this.#bootToken) this.#fail(toErrorDto(error), "start_fresh");
    } finally {
      this.#endCommand();
    }
  }

  /**
   * Paint one DTO on the mounted workout screen (review 280, D2): the DTO is
   * remembered as the authoritative base for a refusal redraw, and while
   * scale intents are unconfirmed it is painted with the buffered scale
   * (`scalePercent + #pendingScale`) and the bound flags derived from the
   * buffered value (50…200 %, both false while paused, WKT-29). With
   * `#pendingScale == 0` the DTO is painted as it is.
   */
  #paint(session: SessionStateDto): void {
    this.#lastSession = session;
    if (this.#mounted !== "workout") return;
    SCREENS.workout.update(this.#withPendingScale(session));
  }

  #withPendingScale(session: SessionStateDto): SessionStateDto {
    if (this.#pendingScale === 0) return session;
    const buffered = Math.min(
      SCALE_MAX_PERCENT,
      Math.max(SCALE_MIN_PERCENT, session.scalePercent + this.#pendingScale)
    );
    const adjustable = session.paused !== true;
    return {
      ...session,
      scalePercent: buffered,
      canScaleDown: adjustable && buffered > SCALE_MIN_PERCENT,
      canScaleUp: adjustable && buffered < SCALE_MAX_PERCENT
    };
  }

  /**
   * Queue one ride intent and start it when the command slot is free (review
   * review 280, D1/D2): a tap that lands while a command is in flight is sent in
   * order after it, never dropped. A scale tap is painted optimistically at
   * once; a tap past the 50…200 % bound or while paused is not queued (the
   * button is disabled at the bound and while paused anyway, WKT-29).
   */
  private runRideCommand(run: () => Promise<SessionStateDto>, action: string, delta = 0): void {
    if (delta !== 0) {
      const current = this.#lastSession;
      if (current === null || current.paused === true) return;
      const next = current.scalePercent + this.#pendingScale + delta;
      if (next < SCALE_MIN_PERCENT || next > SCALE_MAX_PERCENT) return;
      this.#pendingScale += delta;
      SCREENS.workout.update(this.#withPendingScale(current));
    }
    this.#intentQueue.push({ action, scaleDelta: delta, run });
    if (!this.#commandBusy) void this.#runNextIntent();
  }

  /** Run the head of the intent FIFO; `#drainCommands` replays what follows. */
  async #runNextIntent(): Promise<void> {
    if (this.#commandBusy) return;
    const intent = this.#intentQueue.shift();
    if (intent === undefined) {
      this.#replayPendingMode();
      return;
    }
    const token = this.#bootToken;
    this.#commandBusy = true;
    try {
      const snapshot = await intent.run();
      if (token !== this.#bootToken) return;
      if (intent.scaleDelta !== 0) this.#pendingScale -= intent.scaleDelta;
      this.#paint(snapshot);
      Workout.confirmCommand();
    } catch (error: unknown) {
      if (token !== this.#bootToken) return;
      // review 280 D3: a refusal is an ordinary answer — the ride stays mounted and
      // the cause lands in the workout screen's reserved notice box (the same
      // pattern as rejectMode). The failed intent type is cleared and the
      // screen falls back to the last DTO.
      if (intent.scaleDelta !== 0) {
        this.#intentQueue = this.#intentQueue.filter((queued) => queued.scaleDelta === 0);
        this.#pendingScale = 0;
      } else {
        this.#intentQueue = [];
      }
      if (this.#mounted === "workout") {
        if (this.#lastSession !== null) {
          SCREENS.workout.update(this.#lastSession);
        }
        Workout.rejectCommand(toErrorDto(error));
      }
    } finally {
      this.#commandBusy = false;
      this.#drainCommands();
    }
  }

  /** Release the slot: first the intent FIFO, then the newest pending mode. */
  #drainCommands(): void {
    if (this.#commandBusy) return;
    if (this.#intentQueue.length > 0) {
      void this.#runNextIntent();
      return;
    }
    this.#replayPendingMode();
  }

  #replayPendingMode(): void {
    const pending = this.#pendingMode;
    this.#pendingMode = null;
    if (pending === null || this.#mounted !== "workout") return;
    void this.runModeCommand(() => setControlMode(pending), pending);
  }

  /**
   * Run one `set_control_mode` switch. A refusal is an ordinary answer, not a
   * shell fault (operator report 2026-12-20: SIM → ERG without a trainer threw
   * the whole app into its error state and "no device connected"): the ride
   * screen stays mounted, the poll keeps running, the optimistic switch falls
   * back to the DTO's mode and the screen names the cause in its reserved
   * notice box. A real write fault on a connected trainer is still shown as an
   * error there (danger tone) — never by unmounting the ride.
   *
   * A tap that lands while another command is still in flight is never
   * dropped (operator report 2026-12-20, v0.1.8): the requested mode is kept
   * and replayed by `#endCommand` when that command has ended — a mode is a
   * desired state, so the newest request wins and the switch can never be
   * left painting a mode the core never entered.
   */
  private async runModeCommand(run: () => Promise<SessionStateDto>, mode: GoControlMode): Promise<void> {
    if (this.#commandBusy) {
      this.#pendingMode = mode;
      return;
    }
    const token = this.#bootToken;
    this.#commandBusy = true;
    try {
      const snapshot = await run();
      if (token !== this.#bootToken || this.#mounted !== "workout") return;
      // The core's answer is authoritative: the optimistic override ends with
      // it. An answer naming another mode than asked is shown as a refusal,
      // never hidden behind a switch that moved without the core.
      const answered = Workout.modeOf(snapshot);
      this.#paint(snapshot);
      if (answered === mode) Workout.confirmMode();
      else if (!Workout.isNonMainCluster()) Workout.rejectMode({ message: "", retryable: false });
    } catch (error: unknown) {
      if (token !== this.#bootToken) return;
      if (this.#mounted === "workout") Workout.rejectMode(toErrorDto(error));
    } finally {
      this.#endCommand();
    }
  }

  /**
   * Release the one-command slot: the intent FIFO is pumped first, then the
   * newest mode the athlete asked for while it was taken (`#pendingMode`,
   * review 280 D1). A mode is a desired state (latest wins); ride intents go
   * out in the order they were tapped.
   */
  #endCommand(): void {
    this.#commandBusy = false;
    this.#drainCommands();
  }

  /**
   * End the ride on the guarded leave confirm (PLT-16): `finish_ride`
   * finalises the stored ride once and answers with its summary; the shell
   * then routes to `summary` and seeds the screen with that DTO so the summary
   * is there the moment the route mounts. The guarded leave never discards and
   * never asks the SYNC-18 question.
   */
  private async runFinish(): Promise<void> {
    if (this.#commandBusy) return;
    const token = this.#bootToken;
    this.#commandBusy = true;
    try {
      const summary = await finishRide();
      if (token !== this.#bootToken || !this.#connected) return;
      // A mirrored member has no local ride record to summarise (issue 695,
      // CLU-10): the finish answer is not a summary, and the cluster watch
      // lands on Home when the host's phase turns `finished`.
      if (this.#mirror !== null) return;
      await this.#openSummary(summary);
    } catch (error: unknown) {
      if (token === this.#bootToken) this.#fail(toErrorDto(error), "finish_ride");
    } finally {
      this.#endCommand();
    }
  }

  /**
   * `End workout` on the paused card (LIVE-12, SYNC-18): the core's
   * `end_workout` decides whether the short-ride dialog is due. `finished` (a
   * ride of five minutes or more) opens the summary like any finish;
   * `decisionRequired` hands the question to the workout screen, which renders
   * the Discard/Save dialog. Nothing is sent while that dialog stands.
   */
  private async runEnd(): Promise<void> {
    if (this.#commandBusy) return;
    const token = this.#bootToken;
    this.#commandBusy = true;
    try {
      const answer = await endWorkout();
      if (token !== this.#bootToken || !this.#connected) return;
      if (answer.outcome === "decisionRequired") {
        Workout.requestEndDecision();
        return;
      }
      await this.#openSummary(answer.summary);
    } catch (error: unknown) {
      if (token === this.#bootToken) this.#fail(toErrorDto(error), "end_workout");
    } finally {
      this.#endCommand();
    }
  }

  /**
   * The short-ride dialog's answer (SYNC-18): `resolve_end_decision` with
   * `discard` or `save`. `saved` opens the summary exactly as a long ride's
   * finish does; `discarded` leaves the ride screen for the normal post-ride
   * destination (Home on the phone, the workout chooser on the laptop) and no
   * summary opens.
   */
  private async runEndDecision(decision: EndDecisionDto): Promise<void> {
    if (this.#commandBusy) return;
    const token = this.#bootToken;
    this.#commandBusy = true;
    try {
      const answer = await resolveEndDecision(decision);
      if (token !== this.#bootToken || !this.#connected) return;
      if (answer.outcome === "saved") {
        await this.#openSummary(answer.summary);
        return;
      }
      this.#stopPoll();
      this.#rideActive = false;
      this.navigate("home");
    } catch (error: unknown) {
      if (token === this.#bootToken) this.#fail(toErrorDto(error), "resolve_end_decision");
    } finally {
      this.#endCommand();
    }
  }

  /**
   * Route to the live summary with the core's summary DTO already seeded. Both
   * callers checked their boot token and the connection first; `Summary.update`
   * carries its own mounted-screen guard, so a late seed after a route change
   * is dropped there.
   */
  async #openSummary(summary: SummaryDto): Promise<void> {
    this.#stopPoll();
    this.#rideActive = false;
    this.navigate("summary");
    await Promise.resolve();
    SCREENS.summary.update(summary);
  }

  /**
   * The session stopped running while the workout route is mounted: ask for
   * the summary and route to it as soon as the DTO is available. When no ride
   * has finished yet (a stale route mount) nothing happens — the poll already
   * stopped and the screen stays as it is.
   */
  async #routeToSummaryWhenAvailable(): Promise<void> {
    const token = this.#bootToken;
    let summary: SummaryDto;
    try {
      summary = await rideSummary();
    } catch {
      return;
    }
    if (token !== this.#bootToken || !this.#connected) return;
    if (!this.#mountedOn("workout") || this.#error !== null) return;
    // Issue 695: an idle-looking local session on a member that just learned
    // of a cluster ride must not leave the mirrored workout for the summary.
    if (this.#mirror !== null) return;
    this.#rideActive = false;
    this.navigate("summary");
    await Promise.resolve();
    if (token === this.#bootToken && this.#mountedOn("summary")) {
      SCREENS.summary.update(summary);
    }
  }

  /** True when the shell currently has `route` mounted (fresh read). */
  #mountedOn(route: RouteName): boolean {
    return this.#mounted === route;
  }

  /** The wrapper behind one workout-screen action name, or null if none. */
  private rideCommandFor(
    name: unknown,
    detail: RideCommandDetail
  ): RideCommand | null {
    if (this.#mounted !== "workout") return null;
    return workoutRideCommand(name, detail);
  }

  // ---- error state -------------------------------------------------------

  /** Push one boot phase mark at the current UI-clock millisecond (PLT-25). */
  #markBoot(name: string): void {
    this.#bootPhases.push({ name, atMs: Math.max(0, Math.round(performance.now())) });
  }

  /**
   * Fail the boot into the existing error state and record that failed start
   * as one error report (PLT-25, DSN-09): `record_boot_failure` writes
   * `start-error-<epoch>.txt` with the message, the action (the read that
   * failed), the route, the version, the failure time and the boot phase trail,
   * so the Error reports screen and the diagnostics export list it. The record
   * is fire-and-forget: a broken report directory never changes the error
   * state the athlete sees, and a start that finished calls nothing.
   */
  #failBoot(error: ErrorDto, action: string): void {
    this.#fail(error, action);
    this.#recordBootFailure(
      error,
      error.message,
      this.#errorAction,
      this.#errorRoute,
      this.#errorTime
    );
  }

  /** issue 756: milliseconds from this boot's `js-boot-entry` mark to now. */
  #bootElapsedMs(): number {
    return Math.max(0, Math.round(performance.now() - this.#bootStartedAt));
  }

  /**
   * issue 563: the non-blocking half of the old boot deadline — a start read
   * that has not answered within [`BOOT_READ_DEADLINE_MS`] is recorded as one
   * failed start (the Error reports screen and the diagnostics export carry
   * it, with the phase trail ending in `deadline-fired`), and the shell stays
   * on the screen it already painted: no error state, no dialog, no unmount.
   * A read that answers after the budget is still applied when it lands.
   * issue 756: the deadline carries no error answer, so `retryable`, `reason` and
   * `copyKey` are recorded as null, next to the attempt count and elapsed ms.
   */
  #recordStuckStart(command: string): void {
    this.#recordBootFailure(
      null,
      `the start did not finish within ${BOOT_READ_DEADLINE_MS} ms — ${command} did not answer`,
      command,
      this.#route,
      new Date().toISOString()
    );
  }

  /**
   * Send one failed-start report (PLT-25, DSN-09, issue 756); fire-and-forget.
   * `error` is the `ErrorDto` that failed the start, or `null` on a deadline
   * (no answer at all). Carries the error's `retryable` / `reason` / `copyKey`
   * and the boot's `capabilities` attempt count and elapsed ms, so the report
   * tells a still-opening answer from a genuinely failed start.
   */
  #recordBootFailure(
    error: ErrorDto | null,
    message: string,
    action: string,
    route: string,
    time: string
  ): void {
    void recordBootFailure({
      message,
      action,
      route,
      version: APP_VERSION,
      time,
      phases: this.#bootPhases.map((phase) => ({ ...phase })),
      retryable: error === null ? null : error.retryable,
      reason: error?.reason ?? null,
      copyKey: error?.copyKey ?? null,
      bootAttempts: this.#bootAttempts,
      bootElapsedMs: this.#bootElapsedMs()
    }).catch(() => undefined);
  }

  /**
   * Enter the error state. The callers own the token check —
   * `#failStartCommand`, the command paths and `boot` itself all verify
   * `#bootToken` first, and a boot a newer one took over leaves through
   * `step` instead of failing — so a stale boot never fails the shell.
   */
  #fail(error: ErrorDto, action: string): void {
    this.#endBootReads();
    this.#error = error;
    this.#errorAction = action;
    this.#errorRoute = this.#route;
    this.#errorTime = new Date().toISOString();
    this.#detailsOpen = false;
    this.#booted = false;
    this.#stopRailPoll();
    this.#stopPoll();
    this.#stopClusterWatch();
    // A failed ride ends the ride screen's fullscreen too (issue 794): the
    // route stays `workout`, but the screen's toggle is about to disappear.
    if (this.#mounted === "workout") this.#deactivateFullscreen();
    this.#unmountScreen();
    // The error state unmounts the screen: its wide chrome writers drop with
    // it (the footer would otherwise stay on the error view).
    this.#wideFooterLabel = "";
    this.#wideFooterAction = "";
    this.#wideFooterDisabled = false;
    this.#wideFooterLeading = [];
    this.#laptopShell?.applyProps({
      footerLabel: "",
      footerAction: "",
      footerDisabled: false,
      footerLeading: []
    });
    this.requestRender();
  }

  // ---- actions -----------------------------------------------------------

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    this.#handleAction(event, detail as ActionDetail);
  };

  /** Dispatch one `sb-action` detail the shell received. */
  #handleAction(event: Event, detail: ActionDetail): void {
    // The home banner's unfinished ride (DATA-01, BE-27): `Resume` carries
    // the ride id it offers; the pause-resume action of the ride screen
    // carries none, so this interception never swallows it.
    const unfinishedRideId = typeof detail.rideId === "string" ? detail.rideId : null;

    if (this.#handleShellAction(detail)) return;
    if (this.#handleCommandAction(detail, unfinishedRideId)) return;
    this.#handleNavigationAction(event, detail, unfinishedRideId);
  }

  /** The shell-owned actions: error reports, close, athlete name and devices. */
  #handleShellAction(detail: ActionDetail): boolean {
    const name = detail.name;
    // PLT-25: the failed-start state's `Error reports` button (a contract
    // secondary button) opens the Error reports screen even while the shell
    // stays in its error state — its commands do not wait for the store.
    if (name === "openErrorReports") {
      this.navigate("errorReports");
      return true;
    }
    // issue 463 (findings 12-13): the error state's Close control — the same
    // path as the Android back press while the error is showing: clear the
    // error and go to Home with a fresh boot. Inert while the shell is healthy.
    if (name === CLOSE_ERROR_ACTION) {
      this.#closeError();
      return true;
    }
    // The Settings screen saved the athlete's own display name: refresh the
    // wide rail foot at once (empty = no name line).
    if (name === Settings.SETTINGS_ACTIONS.athleteNameChanged) {
      this.#athleteName = typeof detail.athleteName === "string" ? detail.athleteName : "";
      this.#laptopShell?.applyProps({ athlete: this.#athleteName });
      return true;
    }
    // A device command succeeded (pair / change role / source priority /
    // forget — ISSUE-234): one `devices_state()` re-read refreshes the rail
    // foot in place. The screens keep their own re-read for their surface.
    if (name === Pair.DEVICES_CHANGED_ACTION) {
      this.refreshRailDevices();
      return true;
    }
    // Issue 794: the wide ride header's fullscreen toggle (the shell owns the
    // window state — the screen only emits the request).
    if (name === Workout.WORKOUT_ACTIONS.fullscreen) {
      this.#toggleFullscreen();
      return true;
    }
    return false;
  }

  // ---- window fullscreen (issue 794) -------------------------------------

  #requestFullscreen(on: boolean): void {
    this.#fullscreenWanted = on;
    const ticket = ++this.#fullscreenOrder;
    this.#fullscreenQueue = this.#fullscreenQueue
      .then(() => setFullscreen(on))
      .then(() => {
        if (ticket !== this.#fullscreenOrder) return;
        this.#fullscreen = on;
        this.#reflectFullscreen();
      })
      .catch(() => {
        // Refused (the Android phone has no desktop window): nothing changes
        // and the refusal never enters the shell's error state.
        if (ticket !== this.#fullscreenOrder) return;
        this.#fullscreenWanted = this.#fullscreen;
      });
  }

  #toggleFullscreen(): void {
    this.#requestFullscreen(!this.#fullscreenWanted);
  }

  #reflectFullscreen(): void {
    this.reflectString("data-fullscreen", this.#fullscreen ? "true" : "false");
    Workout.reflectFullscreen(this.#fullscreen);
  }

  /** Leaving the ride screen always leaves the window windowed (issue 794). */
  #deactivateFullscreen(): void {
    const active = this.#fullscreen || this.#fullscreenWanted;
    this.#fullscreenOrder += 1;
    this.#fullscreen = false;
    this.#fullscreenWanted = false;
    this.#reflectFullscreen();
    if (active) this.#requestFullscreen(false);
  }

  /**
   * F11 toggles the window's OS fullscreen on every route (issue 794): the
   * window state is the shell's, not the ride screen's. Modified combos pass
   * through, a held key does not repeat-toggle, and an already-handled event
   * is left alone. F11 types no character, so text inputs need no exception.
   */
  private readonly onFullscreenKey = (event: KeyboardEvent): void => {
    if (event.key !== "F11" || event.repeat || event.defaultPrevented) return;
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    this.#toggleFullscreen();
  };

  /** The BE-06 command surface (UI-22) and the workout-screen actions. */
  #handleCommandAction(detail: ActionDetail, unfinishedRideId: string | null): boolean {
    // ---- the BE-06 command surface (UI-22) --------------------------------
    // The screens are pure presenters: they emit `sb-action` and the shell,
    // which owns the route and the poll, calls the live wrapper and hands the
    // Core's answer back. Nothing here runs while the shell is in its error
    // state (the screen is unmounted then anyway).
    if (this.#error !== null) return false;
    const name = detail.name;
    if (name === PreRideCheck.PRE_RIDE_ACTIONS.go) {
      // Tap 3 (PLT-15): `go` first, then the workout route with its snapshot.
      // The GO detail's pre-ride control-mode override (WKT-17) travels into
      // `invoke("go", { controlMode })` instead of being dropped.
      void this.runGo(goControlModeOf(detail.controlMode));
      return true;
    }
    if (this.#handleHomeAction(detail, unfinishedRideId)) return true;
    if (this.#mounted !== "workout") return false;
    return this.#handleWorkoutAction(name, detail);
  }

  /** The Home, free-ride and unfinished-ride actions (BE-22, BE-27, WKT-26). */
  #handleHomeAction(detail: ActionDetail, unfinishedRideId: string | null): boolean {
    const name = detail.name;
    if (name === Home.HOME_ACTIONS.freeRide) {
      // Free ride (WKT-26, BE-22; v0.1.6 operator report 2026-12-20): the tap
      // opens the free-ride start step instead of starting at once — its
      // `Start` and the visible 5 s countdown run before `start_free_ride`.
      this.navigate("freeRideStart");
      return true;
    }
    if (name === FreeRideStart.FREE_RIDE_START_ACTIONS.launch) {
      // The free-ride start step's countdown has fully elapsed (5 000 ms):
      // `start_free_ride` opens the SIM session with no plan and the workout
      // route renders its snapshot.
      void this.runStartFreeRide();
      return true;
    }
    if (name === Home.HOME_ACTIONS.resume && unfinishedRideId !== null) {
      // Resume on the unfinished-ride banner (DATA-01, BE-27): `resume_
      // unfinished_ride` continues the same ride id; the workout route
      // renders the running snapshot it answers.
      void this.runResumeUnfinishedRide(unfinishedRideId);
      return true;
    }
    if (name === Home.HOME_ACTIONS.startFresh) {
      // Start fresh on the unfinished-ride banner (DATA-01, BE-27):
      // `start_fresh` finalises the recovered ride first, then the chooser
      // opens — a new ride can only be minted after that.
      void this.runStartFresh();
      return true;
    }
    return false;
  }

  /** The mounted workout screen's actions: end, leave and the ride commands. */
  #handleWorkoutAction(name: unknown, detail: ActionDetail): boolean {
    const actions = Workout.WORKOUT_ACTIONS;
    if (name === actions.end) {
      // `End workout` (LIVE-12, SYNC-18): the core decides whether the
      // short-ride discard/save dialog is due before anything is finalised.
      void this.runEnd();
      return true;
    }
    if (name === actions.leave) {
      // The guarded leave confirm (PLT-16): `finish_ride` finalises the ride,
      // never discards it, and the summary opens as soon as its DTO is
      // available.
      void this.runFinish();
      return true;
    }
    if (name === actions.discard) {
      // The short-ride dialog's Discard (SYNC-18): the ride is dropped at once.
      void this.runEndDecision("discard");
      return true;
    }
    if (name === actions.save) {
      // The short-ride dialog's Save (SYNC-18): finalise and sync as usual.
      void this.runEndDecision("save");
      return true;
    }
    const command = this.rideCommandFor(name, {
      delta: detail.delta,
      mode: detail.mode,
      controlMode: detail.controlMode,
      noticeId: detail.noticeId,
      targetW: detail.targetW,
      gear: detail.gear
    });
    if (command === null) return false;
    if (command.mode !== null) {
      // The mode switch is a desired state (latest wins); on a non-Main it
      // waits for the Main's acknowledgement like every other control.
      if (Workout.isNonMainCluster()) Workout.beginPending("set_control_mode", { mode: command.mode });
      void this.runModeCommand(command.run, command.mode);
      return true;
    }
    if (Workout.isNonMainCluster()) {
      // PLT-03, CLU-10 (CS-13): a control pressed on a non-Main is forwarded
      // to the Main and waits for its acknowledgement — the screen shows the
      // pending ring on that control, and nothing is applied optimistically
      // (the scale buffer is skipped: delta 0).
      Workout.beginPending(command.action, {
        scaleDelta: command.scaleDelta,
        targetW: wholeNumber(detail.targetW),
        gear: wholeNumber(detail.gear)
      });
      this.runRideCommand(command.run, command.action, 0);
      return true;
    }
    this.runRideCommand(command.run, command.action, command.scaleDelta);
    return true;
  }

  /** Route navigation, back, retry, rail/tab nav and wide-chrome actions. */
  #handleNavigationAction(
    event: Event,
    detail: ActionDetail,
    unfinishedRideId: string | null
  ): void {
    if (this.#navigateToRoute(detail, unfinishedRideId)) return;
    if (detail.name === BACK_ACTION) {
      this.handleBack();
      return;
    }
    if (detail.name === RETRY_ACTION && this.#error !== null) {
      void this.boot();
      return;
    }
    // The wide NavRail and the phone tab bar both emit `{ name: "nav", item }`:
    // UI-24 routes every item that has a surface (workouts → choose,
    // history → history, devices → devices (UI-32), settings → settings,
    // ride → the active ride or the ride-start screen, home → home).
    if (detail.name === NAV_RAIL_ACTION && typeof detail.item === "string") {
      this.handleNavItem(detail.item);
      return;
    }
    this.#forwardChromeAction(event, detail);
  }

  /** Navigate when the detail carries a known route (a History row included). */
  #navigateToRoute(detail: ActionDetail, unfinishedRideId: string | null): boolean {
    if (typeof detail.route !== "string" || !isRoute(detail.route)) return false;
    const route = detail.route;
    // The Sync connection context (issue 657): a Settings SYNC row's action
    // carries the provider word and opens the shared `sync` route scoped to
    // it; an action without a valid word opens the unscoped page (every
    // connection) — never a silent fallback to the first provider.
    if (route === "sync") {
      this.#syncProvider = isSyncProvider(detail.provider) ? detail.provider : null;
    }
    // The `summary` route opened from a History row (Ride details, UI-27 /
    // UI-28) opens one ride: the action carries its ride id (a merged row
    // also the duplicate ids). There is no separate detail route.
    if (route === "summary" && unfinishedRideId !== null) {
      this.#rememberRideContext("summary", unfinishedRideId, detail.mergedFrom);
    }
    // The audit log opened for one ride (UI-39: the ride detail's upload
    // facts link) filters `sync_audit { rideId }`; the Sync screen's own
    // link carries no ride id and reads the whole log. The ride details'
    // context survives the detour (issue 409): same ride, same merged
    // sources, so Back returns to that historical ride.
    if (route === "audit" && unfinishedRideId !== null) {
      const current = this.#rideContext;
      if (current?.route !== "summary" || current.rideId !== unfinishedRideId) {
        this.#rideContext = { route, rideId: unfinishedRideId, mergedFrom: [] };
      }
    }
    this.navigate(route);
    return true;
  }

  /** Remember the stored ride a `summary` route shows (its duplicate ids too). */
  #rememberRideContext(route: RouteName, rideId: string, mergedFrom: unknown): void {
    const duplicates = Array.isArray(mergedFrom)
      ? mergedFrom.filter((value): value is string => typeof value === "string")
      : [];
    this.#rideContext = { route, rideId, mergedFrom: duplicates };
  }

  /**
   * A wide chrome action (the LaptopShell's ScreenHeader action — L04
   * Summary's `Quit` — or its footer primary — ISSUE-249's `Add device` /
   * `Scan again` / `Stop scan`) sits outside the mounted screen: hand the
   * event to the screen element's own listener, so the screen still owns
   * what it means.
   */
  #forwardChromeAction(event: Event, detail: ActionDetail): void {
    const node = event.target as Node | null;
    const header = this.#laptopShell?.querySelector("sb-screen-header") ?? null;
    const footer = this.#laptopShell?.querySelector(".sb-laptop-shell__footer") ?? null;
    if (!chromeContains(node, header, footer)) return;
    const screenEl = this.#parts?.screenHost?.firstElementChild ?? null;
    if (screenEl === null) return;
    screenEl.dispatchEvent(new CustomEvent("sb-action", { detail, bubbles: true }));
  }

  private readonly onViewportChange = (): void => {
    if (!this.#connected) return;
    this.#applyDocumentTheme();
    this.requestRender();
  };

  /** The window became visible again: refresh the rail foot once (issue 334). */
  private readonly onVisibilityChange = (): void => {
    if (!this.#connected || document.hidden) return;
    if (this.#railPollTimer !== null) this.refreshRailDevices("poll");
  };

  // ---- theme / density on <html> ----------------------------------------

  #applyDocumentTheme(): void {
    const root = document.documentElement;
    if (!this.#documentThemeTouched) {
      this.#previousTheme = root.dataset.theme ?? null;
      this.#previousDensity = root.dataset.density ?? null;
      this.#documentThemeTouched = true;
    }
    root.dataset.theme = this.#theme;
    root.dataset.density = this.#effectiveDensity();
  }

  /** Wide routes run at analysis density (style-guide §19, UI-18). */
  #effectiveDensity(): DensityName {
    return this.#wideComposition() ? DENSITY_ANALYSIS : this.#density;
  }

  #restoreDocumentTheme(): void {
    if (!this.#documentThemeTouched) return;
    const root = document.documentElement;
    restoreAttribute(root, "data-theme", this.#previousTheme);
    restoreAttribute(root, "data-density", this.#previousDensity);
    this.#documentThemeTouched = false;
  }

  // ---- fixture transport -------------------------------------------------

  #restoreTransport(): void {
    if (!this.#fixtureInstalled) return;
    setTransport(null);
    this.#fixtureInstalled = false;
  }
}

function restoreAttribute(element: HTMLElement, name: string, value: string | null): void {
  if (value === null) element.removeAttribute(name);
  else element.setAttribute(name, value);
}

/**
 * The percent delta of one scale-stepper press as the component states it in
 * its action detail; a detail without a finite delta falls back to the action
 * direction (UI-22).
 */
function scaleDelta(value: unknown, fallback: number): number {
  return typeof value === "number" && Number.isFinite(value) ? value : fallback;
}

/**
 * A whole-number command value carried in an action detail (the free ride's
 * `targetW` in watts and `gear` 0…=9, WKT-26): anything but a
 * finite number is null (the command is not sent).
 */
function wholeNumber(value: unknown): number | null {
  if (typeof value !== "number" || !Number.isFinite(value)) return null;
  return Math.round(value);
}

/**
 * The control mode one `mode` action asks for (WKT-18): the detail's `mode`
 * (the screen's re-emit), else its `controlMode`; anything else is null.
 */
function controlModeOf(detail: { mode?: unknown; controlMode?: unknown }): GoControlMode | null {
  const value = detail.mode ?? detail.controlMode;
  return value === "erg" || value === "sim" ? value : null;
}

/**
 * The notice id one notice-slot action carries (ACT-02): the screen re-emits
 * `pause`/`sim` from the notice dialog or the wide rail with the notice's
 * id; a plain ride control carries none. Anything but a non-empty string is
 * null.
 */
function noticeIdOf(detail: { noticeId?: unknown }): string | null {
  return typeof detail.noticeId === "string" && detail.noticeId !== "" ? detail.noticeId : null;
}

/** The `sb-action` detail fields the shell reads (all optional and unknown). */
interface ActionDetail {
  readonly name?: unknown;
  readonly route?: unknown;
  readonly item?: unknown;
  readonly controlMode?: unknown;
  readonly mode?: unknown;
  readonly delta?: unknown;
  readonly noticeId?: unknown;
  readonly targetW?: unknown;
  readonly gear?: unknown;
  readonly rideId?: unknown;
  readonly mergedFrom?: unknown;
  readonly athleteName?: unknown;
  readonly provider?: unknown;
}

/** The GO detail's pre-ride control-mode override (WKT-17), or undefined. */
function goControlModeOf(value: unknown): GoControlMode | undefined {
  return value === "erg" || value === "sim" ? value : undefined;
}

/** True when `node` sits inside the LaptopShell header or footer chrome. */
function chromeContains(
  node: Node | null,
  header: Element | null,
  footer: Element | null
): boolean {
  if (node === null) return false;
  return Boolean(header?.contains(node) || footer?.contains(node));
}

/** The ride-command detail fields a workout-screen action may carry. */
interface RideCommandDetail {
  readonly delta?: unknown;
  readonly mode?: unknown;
  readonly controlMode?: unknown;
  readonly noticeId?: unknown;
  readonly targetW?: unknown;
  readonly gear?: unknown;
}

/** One ride command wrapper: what to run, its mode, its action name and delta. */
interface RideCommand {
  readonly run: () => Promise<SessionStateDto>;
  readonly mode: GoControlMode | null;
  readonly action: string;
  readonly scaleDelta: number;
}

/** A plain ride command without a mode switch. */
function plainRideCommand(
  run: () => Promise<SessionStateDto>,
  action: string,
  scaleDelta = 0
): RideCommand {
  return { run, mode: null, action, scaleDelta };
}

/**
 * The wrapper behind one workout-screen action name, or null if none (UI-22).
 * The caller owns the `workout` mounted check and the "no command while in
 * the error state" guard.
 */
function workoutRideCommand(name: unknown, detail: RideCommandDetail): RideCommand | null {
  const actions = Workout.WORKOUT_ACTIONS;
  const noticeId = noticeIdOf(detail);
  switch (name) {
    case actions.pause:
      return pauseRideCommand(noticeId);
    case actions.resume:
      return plainRideCommand(resume, "resume");
    case actions.next:
      return nextBlockRideCommand();
    case actions.scaleUp:
      return scaleRideCommand(detail.delta, 1);
    case actions.scaleDown:
      return scaleRideCommand(detail.delta, -1);
    case actions.freeTargetDown:
    case actions.freeTargetUp:
      return freeTargetRideCommand(detail.targetW);
    case actions.resistanceDown:
    case actions.resistanceUp:
      return gearRideCommand(detail.gear);
    case actions.reopen:
      return reopenRideCommand(noticeId);
    case actions.mode:
      return modeRideCommand(controlModeOf(detail));
    case actions.sim:
      return simRideCommand(noticeId);
    default:
      return null;
  }
}

/** Pause: the plain control calls `pause`, a notice slot acts on its notice. */
function pauseRideCommand(noticeId: string | null): RideCommand {
  // The plain Pause control keeps calling `pause`; a Pause tapped on a
  // notice slot (the dialog or the wide rail) acts on that notice and
  // goes through `notice_action`, which acknowledges the notice as the
  // athlete's and records the `Pause` intervention (ACT-02, §9.7).
  if (noticeId === null) return plainRideCommand(pause, "pause");
  return plainRideCommand(() => noticeAction(noticeId, "pause"), "notice_action");
}

/** Next block, refused (null) when the ride stands on its last block. */
function nextBlockRideCommand(): RideCommand | null {
  // Never send `next_block` when the ride stands on its last block: the
  // core would refuse with `NoNextBlock` and the shell would drop into
  // its error state (operator report 2026-12-20).
  return Workout.nextAvailable() ? plainRideCommand(nextBlock, "next_block") : null;
}

/** One scale-stepper press (`step_scale`) with the detail's delta or fallback. */
function scaleRideCommand(rawDelta: unknown, fallback: number): RideCommand {
  const delta = scaleDelta(rawDelta, fallback);
  return plainRideCommand(() => stepScale(delta), "step_scale", delta);
}

/** The free ride's manual ERG watt target (WKT-26), or null without a figure. */
function freeTargetRideCommand(rawTarget: unknown): RideCommand | null {
  // The free ride's manual ERG watt target (WKT-26, operator decision
  // 2026-12-20): the screen already added the stepper's step to the
  // DTO's current target and carried the absolute value in the detail;
  // the core validates it against its own 25…1500 W bounds.
  const targetW = wholeNumber(rawTarget);
  return targetW === null
    ? null
    : plainRideCommand(() => setFreeTarget(targetW), "set_free_target");
}

/** The free ride's SIM gear step (WKT-26), or null without a figure. */
function gearRideCommand(rawGear: unknown): RideCommand | null {
  // The free ride's SIM gear (WKT-26, operator decision 2026-12-23): the
  // absolute gear step the screen derived from the DTO's `gearLevel`;
  // the core validates 0…=9 and writes the trainer's gear command.
  const gear = wholeNumber(rawGear);
  return gear === null ? null : plainRideCommand(() => setGear(gear), "set_gear");
}

/** Reopen one notice as a new occurrence (NTC-01), or null without an id. */
function reopenRideCommand(noticeId: string | null): RideCommand | null {
  // The standing-row tap (NTC-01): the screen re-emits `{ name:
  // "reopen", noticeId }`; the core reopens the announcement as a new
  // occurrence and answers with the fresh `raisedAtMs`/`clearsAtMs`.
  if (noticeId === null) return null;
  return plainRideCommand(() => reopenNotice(noticeId), "reopen_notice");
}

/** The in-ride ERG↔SIM switch (WKT-18, §8.8), or null without a mode. */
function modeRideCommand(mode: GoControlMode | null): RideCommand | null {
  // The in-ride ERG↔SIM switch (WKT-18, §8.8): the SegmentedControl's
  // `mode` action carries the requested mode. A mode stays a desired
  // state (latest wins), never a FIFO intent.
  if (mode === null) return null;
  return { run: () => setControlMode(mode), mode, action: "set_control_mode", scaleDelta: 0 };
}

/** The notice `Sim` slot (ACT-02), or the bare ERG → SIM switch without an id. */
function simRideCommand(noticeId: string | null): RideCommand {
  // The notice `Sim` slot (ACT-02): with the notice id from the screen
  // it is a notice action (acknowledges the notice, one release, one
  // `ModeSwitch` row); a bare `sim` without an id stays on the generic
  // ERG → SIM switch.
  if (noticeId === null) {
    return {
      run: () => setControlMode("sim"),
      mode: "sim",
      action: "set_control_mode",
      scaleDelta: 0
    };
  }
  return plainRideCommand(() => noticeAction(noticeId, "sim"), "notice_action");
}

if (!customElements.get("sb-app-shell")) {
  customElements.define("sb-app-shell", SbAppShell);
}

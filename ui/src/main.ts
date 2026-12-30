// Entry point for the web UI. The generated token layer loads first, then the
// hand-written semantic layer, then the base theme (reset, grid, focus,
// motion). The routed <sb-app-shell> (ui/src/app.ts) mounts the start route; a
// dev-only `?route=…&fixture=…` query selects the start route and the fixture
// set (tests, screenshots, the Playwright smoke spec of PW-01).
import "./theme/tokens.generated.css";
import "./theme/semantic.css";
import "./theme/base.css";
// Contract components: UI-03 registered ButtonPrimary, UI-04 the chrome and
// action set, UI-05 the bars, rows and chips. Importing them here keeps their
// CSS in the production build from day one; screens compose them from UI-07
// on.
import "./components/ButtonPrimary";
import "./components/ButtonSecondary";
import "./components/MenuButton";
import "./components/FocusRing";
import "./components/ScreenHeader";
import "./components/ScreenHeaderPhone";
// The laptop shell and its navigation rail (UI-18): the wide composition
// mounts LaptopShell, which nests NavRail and the wide ScreenHeader.
import "./components/NavRail";
import "./components/LaptopShell";
// The full-screen ride chrome (UI-20): the L03 RideTopbar and the chart panel
// the wide 04 Workout screen mounts (LaptopShell is not used on the ride).
import "./components/RideTopbar";
import "./components/ChartPanel";
import "./components/BottomBarTwoAction";
import "./components/BottomBarThreeAction";
import "./components/SectionLabel";
import "./components/ListTile";
import "./components/DeviceChip";
import "./components/StatusChip";
import "./components/EmptyState";
// Ride readout components (UI-12): the contract masters that land with 04
// Workout — the notice badge the phone gauge mounts, and the laptop readout
// furniture (stat power, target, trio, current block, overview strip) the
// wide composition mounts. Importing them here keeps their CSS in the
// production build from day one.
import "./components/NoticeBadge";
import "./components/StatPower";
import "./components/StatTarget";
import "./components/StatTrio";
import "./components/CurrentBlock";
import "./components/OverviewStrip";
// The in-ride scale control (UI-13, WKT-29): the last contract master the 04
// Workout control zone mounts.
import "./components/ScaleStepper";
// The notice surfaces of 04 Workout (UI-14, NTC-01..NTC-04): the standing
// Notice row, the notice dialog and the dialog shell it sits in.
import "./components/Notice";
import "./components/NoticeDialog";
import "./components/DialogShell";
// The guarded mid-workout leave dialog (UI-22, PLT-16): cmp / dialog — danger.
import "./components/DialogDanger";
// The zone distribution furniture of 05 Summary (UI-15, WKT-23, ANA-11): the
// zone table row and the chart key item.
import "./components/ZoneRow";
import "./components/ZoneLegendItem";
// Ride composites (Q17 = a): non-contract modules under src/ride/ that the
// frames draw; importing the renderer here keeps its CSS in the production
// build and registers <sb-workout-profile> for the screen cards (UI-09 uses
// the thumbnail, UI-09's detail the full profile). UI-11 adds the two ride
// instruments — <sb-gauge> and <sb-zone-progress-bar> — which UI-12's 04
// Workout screen mounts; UI-12 adds <sb-ride-header>.
import "./ride/WorkoutProfile";
import "./ride/Gauge";
import "./ride/ZoneProgressBar";
import "./ride/RideHeader";
// The live graph of L03 Ride (UI-20, LIVE-02/03): the uPlot-backed chart the
// wide 04 Workout screen mounts.
import "./ride/RideGraph";
// The phone tab bar (UI-24, Q27 = a): the non-contract <sb-tab-bar> module
// under src/lib/, mounted by the Home and History screens.
import "./lib/tabBar";
import { SbAppShell, parseHarness } from "./app";

export function mount(root: HTMLElement = document.body): void {
  const shell = document.createElement("sb-app-shell") as SbAppShell;

  // The dev harness: absent parameters leave the shell on its defaults (route
  // home, the real Tauri bridge — never the fixture transport).
  const harness = parseHarness(window.location.search);
  if (harness.route !== "") shell.setAttribute("route", harness.route);
  if (harness.fixture !== "") shell.setAttribute("fixture", harness.fixture);

  // issue 660: `replaceChildren` drops the static start picture in
  // `index.html` in the same synchronous statement that appends the shell —
  // the picture is gone before `boot()` paints the first route (issue 563:
  // the first paint is never delayed and the error state is never covered).
  root.replaceChildren(shell);
}

const appRoot = document.getElementById("app");
if (appRoot) {
  mount(appRoot);
}

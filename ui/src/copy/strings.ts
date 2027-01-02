// The one English string catalogue of the web UI (PLT-19, NFR-57; plan §2.4
// "Strings"). Every user-visible string in a component or screen comes from
// here through `t()`; nothing else carries literal copy.
//
// Grouped by screen and component so a second language is additive: one group
// per surface or shared component, plain English string values, no duplicate
// dotted path. Dotted keys are the lookup paths, e.g.
// `t("screens.home.startWorkout")`.

export const strings = {
  app: {
    name: "StatsBiker",
    // issue 660: the static start picture in `ui/index.html` (the first
    // webview frame, before any JavaScript runs). The document carries this
    // literal — there is no `t()` before mount — and a pin test keeps the two
    // equal. No other boot string exists (#563 removed the boot gate).
    boot: {
      starting: "Starting…",
    },
    // The shell's error state (UI-06): shown when the bridge does not answer
    // (no Tauri global and no fixture selected). `retry` is the label of the
    // EmptyState action that re-runs the boot probe.
    error: {
      title: "Could not reach the app shell",
      body: "The app bridge did not answer.",
      // #755: the error-state body when the start budget ran out while the
      // store was still opening (`reason: storeStillOpening`).
      stillOpening:
        "The store is still opening — another StatsBiker window may be using it. Wait a moment, then Retry.",
      retry: "Retry",
      // issue 463 (findings 12-13): the visible Close/Back action of the error
      // state — clears the error and returns to Home with a fresh boot (the
      // Android back press does the same while the error is showing).
      close: "Close",
      // PLT-25, DSN-09: the one secondary action of the failed-start state —
      // opens the Error reports screen, which reads the error-report directory
      // without the store.
      errorReports: "Error reports",
      // ISSUE-261: the Details toggle reveals the technical error block (full
      // message, retryable flag, failing action, route, version, time).
      details: "Details",
      hideDetails: "Hide details",
      detailError: "Error",
      detailRetryable: "Retryable",
      // PLT-25: label of the boot phase trail in the failed-start Details block
      // (the same marks the start-error report carries: js-boot-entry,
      // core-ready, each read asked → answered, deadline-fired).
      detailPhases: "Phases",
      detailAction: "Action",
      detailRoute: "Route",
      detailVersion: "Version",
      detailTime: "Time",
      retryableYes: "yes",
      retryableNo: "no"
    },
    // The shell footer (release card): the app name and the version the build
    // was cut from. The version itself is never typed here — it is the one
    // version source in the root Cargo.toml, exported to version.generated.ts.
    footer: {
      version: "Version"
    }
  },
  common: {
    notAvailable: "N.A.",
    // issue 286: the honest Bluetooth-contention wording. The app never claims
    // another program for certain — it says another program *may* be using
    // the adapter or the device (OS busy/permission/authentication refusal,
    // or repeated failures of a device that worked before).
    bluetoothContention: {
      busy: "Bluetooth is busy — another program may be using this device. Close it and try again.",
      noAnswer:
        "Not answering after repeated tries — another program may be using this device."
    },
    // The one LIVE-06 stale word (DSN-02 `POWER · STALE 18 s`): the ride
    // readout and the Devices live values both print this word beside the
    // warning dot, never a second synonym.
    stale: "STALE",
    back: "Back",
    cancel: "Cancel",
    continue: "Continue",
    done: "Done",
    quit: "Quit",
    save: "Save",
    pause: "Pause",
    sim: "Sim",
    next: "Next"
  },
  components: {
    // cmp / button-primary — the master's sample label (component contract).
    buttonPrimary: {
      label: "Save"
    },
    // cmp / button-secondary — the master's sample label.
    buttonSecondary: {
      label: "Cancel"
    },
    // cmp / menu — the master has no text layer; this is the accessible name
    // of the 44 x 44 three-dot affordance.
    menuButton: {
      label: "More actions"
    },
    // cmp / screen-header — the laptop header's master title sample and the
    // back chevron glyph (a shape in the master, so it is not in
    // overridableText). The subtitle is optional: the contract notes it is
    // hidden on most frames, so it has no fallback copy.
    screenHeader: {
      title: "Title",
      backGlyph: "‹"
    },
    // cmp / nav-rail — the laptop navigation rail (UI-18). The master's five
    // items (icon + label), its foot caption and the three sample device rows
    // (type first, then the product, style-guide §19).
    navRail: {
      label: "Navigation",
      caption: "Devices",
      devices: {
        trainer: "Trainer · Kickr",
        power: "Power · Assioma",
        heartRate: "Heart rate · HRM"
      },
      items: {
        ride: { icon: "▮", label: "Ride" },
        workouts: { icon: "≡", label: "Workouts" },
        history: { icon: "◷", label: "History" },
        devices: { icon: "◈", label: "Devices" },
        settings: { icon: "⚙", label: "Settings" }
      }
    },
    // cmp / laptop-shell — the laptop shell master (UI-18): nests cmp /
    // nav-rail and cmp / screen-header. The title and subtitle are the
    // nested screen-header's overridable text in the master; the subtitle
    // ships hidden, so it has no fallback copy.
    laptopShell: {
      title: "Cluster"
    },
    // cmp / screen-header-phone — master sample title, the back chevron and
    // the action slot's default icon (the action icon ships hidden).
    screenHeaderPhone: {
      title: "Devices",
      backGlyph: "‹",
      actionGlyph: "⚙"
    },
    // cmp / bottom-bar-2 — the two slot samples (slot-secondary, slot-primary).
    // A screen overrides them (Back/GO, Quit/Done, Continue/End, ...).
    bottomBarTwoAction: {
      secondaryLabel: "Back",
      primaryLabel: "Finish"
    },
    // cmp / bottom-bar-3 — the three slot samples (slot-prev, slot-primary,
    // slot-next). The frames hide slot-prev (LIVE-12: no back on the phone).
    bottomBarThreeAction: {
      prevLabel: "Back",
      primaryLabel: "Start",
      nextLabel: "Next"
    },
    // cmp / cluster-row-wide — the master's six fact layers (DSN-10).
    clusterRowWide: {
      name: "LP-XPS 15 · laptop",
      role: "Main",
      owns: "owns Trainer",
      controls: "controls Trainer",
      fence: "fence 41",
      state: "0.2 s ago · current"
    },
    // cmp / cluster-row-phone — the master's name, meta and state layers
    // (DSN-10 `Cluster — phone`).
    clusterRowPhone: {
      name: "LP-XPS 15 · laptop",
      meta: "Main · owns Trainer",
      state: "writes"
    },
    // cmp / section-label — the overline's master sample; the style guide
    // uppercases it (type.label 12/600).
    sectionLabel: {
      label: "Preferences"
    },
    // cmp / list-tile — the master layers name, meta and status-label.
    listTile: {
      title: "Workout name",
      meta: "Meta line",
      status: "Synced"
    },
    // cmp / device-chip — the master sample; a screen passes
    // "role · product" (e.g. Trainer · Kickr).
    deviceChip: {
      label: "Kickr"
    },
    // cmp / chip-status — the compact state word of the master.
    statusChip: {
      label: "Synced"
    },
    // ride composite — WorkoutProfile (UI-08; drawn by the frames but not yet
    // a contract master, Q17 = a): the rendered SVG's accessible name and the
    // repeat bracket's count prefix. Axis figures come from the formatting
    // helpers (formatWatts, formatDuration), so the catalogue holds no numeric
    // copy.
    workoutProfile: {
      label: "Workout profile",
      repeatPrefix: "×"
    },
    // cmp / empty-state — title, body and the action label of the master. The
    // action slot ships hidden, so actionLabel is the sample a screen passes
    // when it draws the optional action, never a fallback on its own.
    emptyState: {
      title: "Nothing here yet",
      body: "What you add appears here.",
      actionLabel: "Clear filter"
    },
    // cmp / stepper — the master's sample texts (label FTP, value 225 unit W,
    // bounds "150 – 300 W") and the two glyphs. `decrease`/`increase` are the
    // accessible-name verbs of the − / + controls.
    stepper: {
      label: "FTP",
      unit: "W",
      bounds: "150 – 300 W",
      glyphMinus: "−",
      glyphPlus: "+",
      decrease: "Decrease",
      increase: "Increase"
    },
    // The shared four-button FTP stepper (ui/src/lib/ftpStepper.ts; the wide
    // pre-ride check and the Settings FTP dialog both mount it — operator
    // report 2026-12-20). The step buttons take their verb, unit and glyph
    // from components.stepper; `inputAria` is the accessible name of the
    // editable number field in the Settings dialog.
    ftpStepper: {
      inputAria: "FTP in watts"
    },
    // cmp / dialog — form — the master's sample texts: title, body line, the
    // close glyph, the accessible name of that close control and the two
    // action labels of the split row (secondary left, primary right).
    dialogForm: {
      title: "Dialog title",
      body: "Dialog body",
      closeGlyph: "✕",
      closeLabel: "Close",
      primary: "Primary",
      secondary: "Cancel"
    },
    // cmp / dialog — danger — the master's sample texts (UI-22): the one line
    // of consequence under the title and the split row's two action labels
    // (secondary Cancel left, primary right). No close control on this master.
    dialogDanger: {
      title: "Dialog title",
      body: "One line of consequence.",
      primary: "Primary",
      secondary: "Cancel"
    },
    // cmp / scale-stepper — the in-ride scale control of WKT-29 (UI-13): the
    // master's sample label `SCALE`, the unit `%` and the two glyphs. The
    // value is a number from the DTO, so the catalogue holds no numeric copy;
    // `decrease`/`increase` are the accessible-name verbs of the − / + controls.
    scaleStepper: {
      label: "SCALE",
      unit: "%",
      glyphMinus: "−",
      glyphPlus: "+",
      decrease: "Decrease",
      increase: "Increase"
    },
    // cmp / segmented — the ERG/SIM mode switch: the two option samples
    // (opt-erg/Text, opt-sim/Text) and the accessible name of the group (the
    // master has no text layer of its own beyond the labels).
    segmentedControl: {
      mode: "Control mode",
      erg: "ERG",
      sim: "SIM"
    },
    // cmp / segmented-3 — the three-option master's sample labels
    // (Off / Download / Two-way) and its accessible group name (UI-29's
    // FORMAT control overrides all three).
    segmentedControlThree: {
      label: "Options",
      first: "Off",
      second: "Download",
      third: "Two-way"
    },
    // cmp / device-row — the master's sample name, meta line and state word.
    deviceRow: {
      name: "Wahoo Kickr V5",
      meta: "Trainer · FTMS · Control Point",
      state: "available"
    },
    // cmp / pref-row — the master's sample label and value.
    prefRow: {
      label: "Units",
      value: "BLE / ANT+"
    },
    // cmp / pref-row-phone — the compact Settings row (issue 497, 09 Settings):
    // label 15/600, value 13/400, chevron 16/400 (the master's samples).
    prefRowPhone: {
      label: "Paired devices",
      value: "3",
      chevron: "›"
    },
    // cmp / pref-row-wide — the laptop Settings row (1152 x 56): label 15/600,
    // value 13/400; the master's meta and chevron ship hidden, so they have
    // no catalogue copy.
    prefRowWide: {
      label: "Label",
      value: "Value"
    },
    // ride composite — Gauge (UI-11; drawn by 04/07, not yet a contract
    // master, Q17 = a): the arc's accessible name, the unit under the value
    // and the delta line's `effective FTP` words (WKT-19). The numbers come
    // from the formatting helpers, so the catalogue holds no numeric copy.
    gauge: {
      label: "Power gauge",
      unit: "W",
      effectiveFtp: "effective FTP"
    },
    // ride composite — ZoneProgressBar (UI-11; LIVE-11): the bar draws no
    // text (style-guide §15 "no labels, no ticks"); this is its accessible
    // name.
    zoneProgressBar: {
      label: "Workout progress"
    },
    // ride composite — RideHeader (UI-12; LIVE-01, LIVE-04): the ride header
    // of 04 Workout draws the block name (h1), the interval index and the
    // target in watts. `interval` is the word before `n / m`; the numbers
    // come from the DTO, so the catalogue holds no numeric copy.
    rideHeader: {
      interval: "INTERVAL"
    },
    // cmp / notice-badge — the phone notice affordance (NTC-01, NTC-02): the
    // glyph of the warning triangle, the accessible name of the 44 x 44
    // button, and the cleared token's default count (the master's sample `1`).
    noticeBadge: {
      label: "Notices",
      mark: "!",
      clearedCount: "1"
    },
    // cmp / notice-row — the standing notice row of the phone status row and
    // the laptop rail (NTC-01, UI-14): the master's sample label and cause
    // (`Stale · 18 s` / `last sample 18 s ago`).
    notice: {
      label: "Stale · 18 s",
      cause: "last sample 18 s ago"
    },
    // cmp-free composition `ui/src/lib/errorDialog.ts` (F3): an error dialog
    // is always fed its own title, reason sentence and action labels by the
    // screen; these two samples are only the fresh element's fallback.
    errorDialog: {
      title: "Something went wrong",
      primary: "Close"
    },
    // cmp / notice-dialog — the phone notice dialog (NTC-01, NTC-02, NTC-04,
    // UI-14): the master's sample title, body, severity mark, the two fixed
    // slot labels (Pause, Sim) and the cooldown caption's two halves — the
    // number between them is the seconds left from clearsAtMs − elapsedMs.
    noticeDialog: {
      title: "ERG target not taken",
      body: "The trainer accepted the target but power did not follow for 28 s.",
      mark: "!",
      pause: "Pause",
      sim: "Sim",
      clearsIn: "Clears itself in",
      clearsSuffix: "s · logs cleared automatically"
    },
    // cmp / stat-power — the master's sample copy (label, value, unit, delta).
    statPower: {
      label: "POWER · NOW",
      value: "206",
      unit: "W",
      delta: "+3 W · effective FTP 225 W"
    },
    // cmp / stat-target — the master's sample copy (label, value, zone word).
    statTarget: {
      label: "TARGET · Z3 · ENFORCED IN ERG",
      value: "203 W",
      zone: "Z3"
    },
    // cmp / stat-trio — the three cells' master samples (HEART RATE / CADENCE
    // / INTERVAL LEFT, each label, value and sub line).
    statTrio: {
      cell0: { label: "HEART RATE", value: "148", sub: "bpm" },
      cell1: { label: "CADENCE", value: "88", sub: "rpm" },
      cell2: { label: "INTERVAL LEFT", value: "8:30", sub: "of 10:00" }
    },
    // cmp / current — the current-block card's master samples.
    currentBlock: {
      name: "SWEET SPOT",
      sub: "203 W · 90 % FTP",
      duration: "10:00"
    },
    // cmp / overview — the strip draws the block labels from the DTO; this is
    // its accessible name and the numbered fallback word (`Block 3`) for a
    // dense plan whose block labels do not fit their segments.
    overviewStrip: {
      label: "Workout overview",
      block: "Block"
    },
    // cmp / ride-topbar — the laptop ride's full-screen topbar (UI-20;
    // LIVE-02, WKT-29): the master's sample workout name, the exit glyph `×`
    // and the accessible name of the exit control (`exit` is a shape in the
    // master, so it is not in overridableText).
    rideTopbar: {
      name: "Sweet Spot · 40 min",
      exit: "Exit ride",
      exitGlyph: "×"
    },
    // cmp / chart-panel — the chart's furniture as a family (UI-20; variant
    // family BP = Wide | Medium | Compact): the master's sample panel label,
    // panel meta and axis unit. A chart overrides all three (L03: `Live ride
    // graph`, the window span, `Power (W)`).
    chartPanel: {
      label: "PROFILE · 88 % FTP",
      meta: "60:00 · 3 × 10",
      axisUnit: "Power (W)"
    },
    // cmp / zone-row — the zone distribution row (UI-15, ANA-11, WKT-23): the
    // master's sample texts, the zone's number and name, the time in the zone
    // and its share.
    zoneRow: {
      name: "Z1 Active recovery",
      time: "05:00",
      pct: "10 %"
    },
    // cmp / hr-zone-row — the heart-rate band rows of Settings (UI-30, ANA-12,
    // Q35 = b, DSN-08). The master's sample band is Z1 / 50–60 % /
    // 93–111 bpm; `name` is the band tag (the screen overrides it to the
    // DTO's `index` so the percent is not printed twice), `range` the bpm
    // range and `pct` the percent range. The three suffixes are the one band
    // formatter both Settings and L11's HR-zone time block use.
    hrZoneRow: {
      tagPrefix: "Z",
      enDash: "–",
      percentSuffix: " %",
      bpmSuffix: " bpm",
      name: "Z1",
      range: "93–111 bpm",
      pct: "50–60 %"
    },
    // cmp / zone-legend-item — the chart key of the zone colours (UI-15): the
    // master's label sample is the placeholder `Z1 Recovery`; the canonical
    // zone name is the default (master-gaps: Zone legend).
    zoneLegendItem: {
      label: "Z1 Active recovery"
    },
    // The phone tab bar (UI-24, Q27 = a): a non-contract module under
    // ui/src/lib/ (the contract has no adopted tab-bar master). The four
    // slots of 01 Home / 13 History in the master's fixed order; the glyphs
    // are the frame's shapes, so they carry no accessible name (aria-hidden).
    tabBar: {
      label: "Navigation",
      items: {
        home: { icon: "⌂", label: "Home" },
        workouts: { icon: "☰", label: "Workouts" },
        ride: { icon: "◎", label: "Ride" },
        history: { icon: "◷", label: "History" }
      }
    },
    // <sb-unfinished-ride-offer> (issue 462 finding 11; DATA-01): the shared block
    // every start path shows while a ride a crash left unfinished is waiting.
    // The workout stays pre-selected (§8.6) after `Start fresh`.
    unfinishedRideOffer: {
      title: "Unfinished ride",
      body: "Your last ride was not finished.",
      resume: "Resume",
      startFresh: "Start fresh"
    },
    // cmp / sync-state-chip — the five state words of the master (D-V4-9's
    // destination words, capitalised on the chip; `importing` is the Uploading
    // chip with an overridden label and is not a contract state). The three
    // ride-log words of the finished-ride page (issue 550) extend the map on
    // the same neutral dot: a destination never configured is no error.
    syncStateChip: {
      synced: "Synced",
      queued: "Queued",
      uploading: "Uploading",
      conflict: "Conflict",
      failed: "Failed",
      notConfigured: "Not configured",
      localOnly: "Local only",
      pending: "Pending"
    },
    // cmp / toggle-row — the master sample label (`Metadata (FTP, max HR)`);
    // its meta and state layers ship hidden, so they carry no fallback copy.
    toggleRow: {
      label: "Metadata (FTP, max HR)"
    },
    // cmp / queue-row — the master samples: the label, the meta line and the
    // nested chip's state word (the chip takes its label from the catalogue).
    queueRow: {
      label: "Metadata (FTP, max HR)",
      meta: "FTP 285 vs 292 W · 1 field differs · open ›",
      state: "queued"
    },
    // The switch of the toggle rows (non-contract, ui/src/lib/switch.ts — the
    // DSN-07 gap `cmp / toggle` has no contract master): the accessible name
    // sample of the 44 x 24 track.
    switch: {
      label: "Ride upload"
    },
    // <sb-question-dialog> — the one reusable question dialog (Q48 = c,
    // Q50 = c; operator note 2026-12-22: "one component, same wording
    // structure, the same wherever the app asks such a question"). Its
    // samples: the question as the title, the consequence line, the
    // affirmative answer and the other answer.
    questionDialog: {
      title: "Question",
      body: "One line of consequence.",
      confirm: "Confirm",
      dismiss: "Cancel"
    }
  },
  screens: {
    // L01 Workouts (UI-18): the wide composition of the home/choose routes —
    // the laptop has no Home, the library is the entry (Q15 = a). The header
    // (nested ScreenHeader in the LaptopShell) carries the title `Workouts`
    // and the subtitle `<n> sessions · <min> to <max> min` from the library
    // DTO; the 120-minute slot reads `2 hours` as the L01 frame draws it.
    workouts: {
      title: "Workouts",
      sessionOne: "session",
      sessionOther: "sessions",
      rangeTo: "to",
      unitMinutes: "min",
      slot120: "2 hours"
    },
    // Ride start (v0.1.6): the entry behind the Ride nav item (rail and phone
    // tab bar) when no ride is active. Two options: `Choose workout` opens the
    // library (choose) and `Free ride` starts the free ride like Home does.
    // v0.1.7 design pass (operator report 2026-12-20: "wo befinde ich mich")
    // adds the subtitle and the two choice cards' title + caption copy.
    rideStart: {
      title: "Ride",
      subtitle: "Choose a workout or ride freely.",
      chooseWorkout: "Choose workout",
      freeRide: "Free ride",
      workoutTitle: "Workout",
      workoutCaption: "Pick a workout from your library; the pre-ride check comes next.",
      freeRideTitle: "Free ride",
      freeRideCaption: "Ride without a plan — SIM mode with manual resistance."
    },
    // The free-ride start step (v0.1.6 operator report 2026-12-20): a Free
    // ride no longer starts on the click; it opens this step with one `Start`
    // and a visible 5 s countdown (5 … 1) before `start_free_ride` runs. The
    // mode line reuses the 04 Workout free-ride words (`Free ride · Manual
    // resistance`), so the step names the same SIM/manual-resistance mode.
    freeRideStart: {
      title: "Free ride",
      hint: "Starts after a 5 second countdown.",
      start: "Start",
      startingIn: "Starting in"
    },
    home: {
      title: "Home",
      startWorkout: "Start workout",
      freeRide: "Free ride",
      // The header's trailing glyph slot: a non-functional placeholder in
      // v0.1 (there is no settings screen), so it carries an accessible name
      // and nothing else.
      settings: "Settings",
      // The planned-today block (WKT-20): its overline, the day word of the
      // meta line and the marker on the entry the chooser pre-selects (§8.6).
      plannedLabel: "Planned",
      today: "Today",
      preselected: "Preselected",
      // WKT-20/BE-24: a planned entry whose template is no longer in the
      // library stays listed and is marked unavailable — it is not choosable.
      unavailable: "Unavailable",
      devicesLabel: "Devices",
    },
    // 02 Choose workout (UI-09): the library grouped by the time the athlete
    // has (WKT-27), the in-place detail (WKT-06/WKT-07/WKT-09), the repeat
    // stepper (`1..99`, a disabled control at the bounds — no error text,
    // WKT-08) and the library-error dialog that carries the count only
    // (`Could not load 4 files` over `4 of 8 templates`, WKT-13).
    chooseWorkout: {
      title: "Choose workout",
      choose: "Choose",
      // YOUR WORKOUTS is the athlete's own templates, always above the slots.
      yourWorkouts: "Your workouts",
      noOwnWorkouts: "No workouts of your own yet",
      // The four starter slots of WKT-27, in order; a heading is a section
      // label (uppercased by CSS).
      slots: {
        m30: "30 minutes",
        m60: "60 minutes",
        m90: "90 minutes",
        m120: "120 minutes"
      },
      emptySlot: "Nothing for this slot",
      // Markers and the row meta line: real duration, block count, repeat
      // count (singular/plural so a one-block or one-repeat row reads right).
      preselected: "Preselected",
      blockOne: "block",
      blockOther: "blocks",
      repeatOne: "repeat",
      repeatOther: "repeats",
      // The detail block: the repeat stepper, the derived duration beside it
      // (no caption since the operator decision 2026-12-20, WKT-07 amended)
      // and the estimate block (duration and work kJ only — no load figure,
      // Q18 = a; WKT-09; its `Estimate · no ride yet` caption was removed by
      // issue #656).
      repeatsLabel: "Repeats",
      repeatUnit: "×",
      durationLabel: "Duration",
      estimateDuration: "Duration",
      estimateWork: "Work",
      // The WKT-13 dialog: `Could not load 4 files` over `4 of 8 templates`,
      // one OK action, no per-file reason.
      loadError: {
        title: "Could not load",
        files: "files",
        of: "of",
        templates: "templates",
        action: "OK"
      },
      // SYNC-17 (UI-50): the import control of the library — it exists only
      // while the intervals `template/library download` switch is on — the
      // source word of an imported row, its `source removed` state and the
      // count-only refusal dialog (`Could not load 2 workouts` over
      // `2 of 9 workouts` — WKT-13's shape, never a per-workout reason).
      importLabel: "Import from Intervals.icu",
      importSources: {
        intervals: "Intervals.icu"
      },
      sourceRemoved: "Source removed",
      importRefusal: {
        title: "Could not load",
        workoutOne: "workout",
        workoutOther: "workouts",
        of: "of",
        action: "OK"
      }
    },
    // 03 Pre-ride check (UI-10): the plan summary (name, duration from the
    // repeat count, blocks, work kJ, repeat), the read-only FTP row, the
    // ERG/SIM control mode (WKT-17), one device line per device and
    // the §8.6 "3 + 1" lines from `missingMetrics`. No SCALE row (every new
    // ride starts at 100 %, operator rule 2026-12-20) and no MAX HR row in
    // v0.1 (Q19 = a).
    preRideCheck: {
      title: "Ready to ride",
      go: "GO",
      // The plan summary block. `duration` carries the WKT-07 wording: the
      // duration is derived from the template and the repeat count, never an
      // input.
      plan: {
        duration: "Duration · from the repeat count",
        blocks: "Blocks",
        work: "Work",
        repeats: "Repeats"
      },
      // The read-only value row (PrefRow). The FTP value row names the 200 W
      // default while the FTP is unset (WKT-16: "FTP · defaults to 200 W").
      ftp: "FTP",
      defaultsTo: "defaults to",
      // The wide L02 composition (UI-19): the shell header subtitle
      // (`2 sensors ready · ERG`) and the inline save-error line
      // (`Could not save the setting (…)`). The four FTP step buttons take
      // their verb, unit and sign glyph from components.stepper
      // (`Decrease`/`Increase`, `W`, `−`/`+`).
      sensorReadyOne: "sensor ready",
      sensorReadyOther: "sensors ready",
      saveFailed: "Could not save the setting",
      // The mode block's overline; the segmented control itself carries its
      // accessible name from components.segmentedControl.
      controlMode: "Control mode",
      // Devices: one DeviceRow per device and the §8.6 sentence per missing
      // metric (same wording as 01 Home). The DEV-04 role and DEV-05 state
      // tables below are the ONE shared device vocabulary of the UI
      // (`ui/src/lib/deviceStatus.ts`): Devices, pre-ride check, Home, Pair and
      // the laptop rail foot all read their words from here.
      devicesLabel: "Devices",
      // issue 736: the CLUSTER section below the devices (same overline
      // pattern as the devices block — the label names the block beneath it).
      clusterLabel: "Cluster",
      deviceRole: {
        control: "Trainer",
        power: "Power",
        cadence: "Cadence",
        heartRate: "Heart rate",
        speed: "Speed"
      },
      deviceState: {
        idle: "Idle",
        scanning: "Scanning",
        connecting: "Connecting",
        ready: "Ready",
        degraded: "Degraded",
        reconnecting: "Reconnecting",
        // ISSUE-234: at rest a remembered device that did not answer is
        // `Not connected` (the DTO/log state word stays `lost`; the frozen
        // in-ride copy `Lost · stopped, retrying` stays in the ride frames).
        lost: "Not connected",
        closed: "Closed"
      },
      missing: {
        control: "Trainer not connected — 1 more step",
        power: "Power not connected — 1 more step",
        cadence: "Cadence not connected — 1 more step",
        heartRate: "Heart rate not connected — 1 more step"
      }
    },
    // 04 Workout (UI-12): the ride header (block name, INTERVAL n / m, the
    // target in watts), the gauge with the notice badge, the zone progress
    // bar and the four-row / ten-number body of LIVE-01. The metric labels
    // and the column captions are the master's drawn uppercase copy
    // (`NOW`, `AVG`, `POWER`, `HEART RATE`, `CADENCE`, `INTERVAL LEFT`,
    // `WORKOUT LEFT`, `STALE`); the units sit beside their numbers at 13/400.
    // `paused` and `endWorkout` stay for the UI-13 controls card.
    workout: {
      title: "Workout",
      // The DSN-14 paused / resuming card: its title, the frozen figure's
      // caption, the action pair (`Continue` is common.continue), the 20 % hold
      // target word and the lead-in countdown prefix (`Resuming in 3`).
      paused: "Paused",
      endWorkout: "End workout",
      elapsed: "ELAPSED",
      twentyPercentHold: "20 % HOLD",
      resumingIn: "Resuming in",
      // The paused card's single context line (`Sweet Spot · interval 6 of
      // 7`): the interval word and the `of` between the two block numbers.
      intervalOf: "interval",
      of: "of",
      // The WKT-26 free-ride variant: the header name when the DTO carries
      // none, the mode sub line (`Manual resistance` in SIM, `Manual target`
      // in ERG — operator decision 2026-12-20) and the paused card's context
      // (`Free ride · Manual resistance`).
      freeRide: "Free ride",
      manualResistance: "Manual resistance",
      manualTarget: "Manual target",
      // The laptop ride's header fullscreen toggle (issues 658, 691): the two
      // accessible names of the on/off state. The glyph is one inline SVG pair
      // drawn by the screen (four-corner brackets), not copy.
      fullscreen: {
        label: "Fullscreen",
        exitLabel: "Exit fullscreen"
      },
      captions: {
        now: "NOW",
        avg: "AVG"
      },
      metric: {
        power: "POWER",
        heartRate: "HEART RATE",
        cadence: "CADENCE",
        intervalLeft: "INTERVAL LEFT",
        workoutLeft: "WORKOUT LEFT",
        // The free-ride variant's two single-value rows replace the two
        // remaining-time rows (WKT-26: no plan, no interval; the manual SIM
        // resistance is shown as a stat).
        resistance: "RESISTANCE"
      },
      // The LIVE-06 stale marker of a source: label · STALE <age>
      // (DSN-02 `POWER · STALE 18 s`); the word is the shared
      // `common.stale`, used by the Devices live values too.
      unit: {
        power: "W",
        heartRate: "bpm",
        cadence: "rpm",
        time: "min",
        // The SIM gear stat unit: gear n / 9 (WKT-26, operator decision
        // 2026-12-23); the RESISTANCE stat shows the gear step.
        resistance: "/ 9"
      },
      // The ride header's target words (LIVE-01 header rule; the WKT-29
      // enforcement state rides on `enforcing`).
      target: "TARGET",
      enforcedInErg: "ENFORCED IN ERG",
      notEnforced: "NOT ENFORCED",
      // Cluster-Session CS-13: the ride's cluster surfaces — the topbar
      // role/state slot, the bottom-bar peripheral chips, the cluster notices
      // of the reserved rail and the `Applying…` word beside the pending ring
      // (CLU-10, CLU-12, CLU-19, PLT-03, DSN-10). The shared session words and
      // the notice copy are the Cluster screen's catalogue
      // (`screens.cluster.session.*`, CS-12) so both surfaces say the same
      // thing; only the ride-specific words live here.
      cluster: {
        role: {
          // `Main · no write` (DSN-10 ride frames): the leading member without
          // quorum, and the two fragments the other role words are built from.
          noWrite: "no write",
          leads: "leads",
          recordOnly: "Record only",
          reconnecting: "reconnecting cluster"
        },
        pending: {
          applying: "Applying…"
        },
        // The quiet `not applied` notice of a control the Main never
        // acknowledged (PLT-03) — local feedback, not a session notice.
        notice: {
          notApplied: {
            label: "Not applied",
            cause: "no acknowledgement from the Main · the screen stays as it was"
          }
        }
      },
      // The guarded mid-workout leave (UI-22, PLT-16): the `DialogDanger` the
      // exit control opens. It warns, names what happens to the ride (it keeps
      // recording while the dialog is open; confirming ends and saves it and
      // opens the summary — no ride is discarded) and offers the cancel and
      // the confirm labels.
      leave: {
        title: "Leave workout?",
        body: "The ride keeps recording while you decide — nothing is lost. Leaving ends the ride now, saves it and opens the summary.",
        stay: "Keep riding",
        end: "End ride"
      },
      // The short-ride end dialog (SYNC-18, issue 588): raised after the paused
      // card's `End workout` only when the core answers that the ride asks the
      // decision (under five minutes on the wall clock — the core's rule, the
      // UI holds no threshold). Two actions and no exit; the title names the
      // short ride, the body says what each action does.
      endDecision: {
        title: "Ride under five minutes",
        body: "Discard removes the ride — it is not saved and not synced. Save keeps the ride and syncs it as usual.",
        discard: "Discard",
        save: "Save"
      },
      // The refused mid-workout mode switch (operator report 2026-12-20): the
      // switch falls back to the mode the DTO reports and names the cause in
      // the reserved notice box (phone status row / laptop rail) instead of
      // dropping the shell into its error state. `label` is the headline; the
      // three named causes are the device refusals the core's DEV-05, DEV-01
      // and §8.8 rule 5 raise; any other failure quotes the core's own reason.
      modeError: {
        label: "Mode not changed",
        noDevice: "Trainer not connected",
        readOnly: "Trainer is read-only",
        simUnsupported: "Trainer does not support SIM",
        unknown: "The switch was refused"
      },
      // The refused ride command (review 280, D3): a refused scale step,
      // pause, resume or Next never unmounts the ride — the cause sits in the
      // reserved notice box like a refused mode switch.
      commandError: {
        label: "Command not applied",
        unknown: "The action was refused"
      },
      // Consecutive failed session polls (issue 287): one dropped reply is
      // transport noise and stays silent; N in a row take the reserved notice
      // box as a warning on the mounted ride (never the shell error screen)
      // and the next successful poll clears it on its own.
      pollError: {
        label: "Live data interrupted",
        cause: "Retrying the session read"
      },
      // The wide L03 Ride composition (UI-20; LIVE-02, LIVE-03, NTC-02): the
      // laptop power cell label, the chart panel's accessible label (the
      // visible overline is gone since v0.1.6) and the vertical power-axis
      // title, the two options of the window switch (`10 min` | `Full
      // workout` — the whole-workout option names the view, never a duration;
      // operator report 2026-12-20), the reserved notice rail's accessible
      // name and queue word, the current block's `of <duration>` sub line and
      // the `FTP` suffix of its `90 % FTP` target line.
      wide: {
        powerLabel: "POWER · NOW",
        chartLabel: "Live ride graph",
        axisUnit: "Power (W)",
        window: "Chart window",
        window10: "10 min",
        windowWhole: "Full workout",
        railLabel: "Notices",
        railOpen: "open",
        blockOf: "of",
        ftpSuffix: "FTP"
      }
    },
    // 05 Summary (UI-15): the six statistics one under another (WKT-23), the
    // zone distribution bar + key + table with the "of which SS" line
    // (ANA-11) and the interval table (six columns, no deviation column).
    // `Quit` is the header text action and `Done` the one primary, both only
    // once the ride is finalised (PLT-16). UI-16 adds the graph, devices and
    // sync row.
    summary: {
      title: "Ride complete",
      done: "Done",
      quit: "Quit",
      // Historical mode's one control (UI-28, `05 Summary — past ride`): the
      // bottom band's secondary slot relabelled Back, routing to 13 History.
      back: "Back",
      // The phone header's `⋯` overflow menu (UI-28, menu-overlay.md): the
      // surface's accessible name and its one row, the phone's export entry
      // (DATA-05, Q32 = c; UI-29 builds the flow the row opens).
      menu: {
        label: "Ride menu",
        export: "Export ride · FIT"
      },
      // The block overlines (SectionLabel uppercases them).
      zonesLabel: "Zones",
      intervalsLabel: "Intervals",
      // The one devices / sync section of the finished-ride page (issue 550
      // design comment, 2026-12-29): its overline.
      rideLog: {
        label: "Devices & sync"
      },
      // The six statistic labels, drawn uppercase by CSS like the 04 Workout
      // metric labels (the 05 master reads DURATION · AVG POWER · MAX POWER ·
      // WORK · CADENCE · HEART RATE). `heartRate` is the ride's average heart
      // rate (WKT-23), named like "Avg power" so it cannot be read as the
      // live/current figure (issue 323).
      stat: {
        duration: "Duration",
        avgPower: "Avg power",
        maxPower: "Max power",
        work: "Work",
        cadence: "Cadence",
        heartRate: "Avg heart rate"
      },
      // The Sweet Spot "of which" line under the zone table: `of which SS ·
      // 00:12:30 · 18 %` (style-guide §13 rule 9). Never an eighth segment.
      sweetSpot: "of which SS",
      // The interval table's six columns (WKT-23): Block, duration, target W,
      // average W, average cadence, average HR — no deviation column. The
      // phone table draws the DSN-05 Blocks-sheet headers (BLOCK / DUR /
      // TARGET / AVG W / CAD / HR) and carries the full WKT-23 column name as
      // each header's accessible name (`columnName`).
      column: {
        block: "Block",
        duration: "Dur",
        targetW: "Target",
        avgW: "Avg W",
        avgCadence: "Cad",
        avgHr: "HR"
      },
      columnName: {
        block: "Block",
        duration: "Duration",
        targetW: "Target W",
        avgW: "Avg W",
        avgCadence: "Avg cadence",
        avgHr: "Avg HR"
      },
      // The laptop L04 zone table's five columns (RC follow-up after UI-21;
      // laptop-screens.md L04, responsive.md L04 Summary): ZONE / TIME /
      // SHARE / AVG W / AVG HR. The two averages are the zone's own mean
      // power and heart rate; like the interval table the unit lives in the
      // column name and the cells print bare numbers (`N.A.` when absent).
      zoneColumn: {
        zone: "Zone",
        time: "Time",
        share: "Share",
        avgW: "Avg W",
        avgHr: "Avg HR"
      },
      // The laptop wide heart-rate zone table's four columns (issue #548,
      // design comment 2026-12-29): BAND / BPM / TIME / SHARE. The DTO carries
      // no per-band averages, so there is no AVG W / AVG HR column.
      hrZoneColumn: {
        band: "Band",
        bpm: "Bpm",
        time: "Time",
        share: "Share"
      },
      // UI-16 (WKT-23, Q25 = a): the ride graph's two axis titles (units in
      // the title, style-guide §10 rule 4), the devices-used line (the
      // DEV-04 role words beside the peripheral name, e.g. `Trainer · Kickr`)
      // and the sync state per destination (SYNC-07). v0.1 reaches only
      // `notConfigured`; the other words are the SYNC-07 states for v0.4.
      graph: {
        label: "Ride graph",
        powerAxis: "Power (W)",
        heartRateAxis: "Heart rate (bpm)",
        // The wide L04 graph's ChartPanel meta line: `WHOLE RIDE · 00:00 – 50:00`
        // (the summary graph always spans the whole ride; UI-21).
        spanWhole: "WHOLE RIDE",
        spanDot: " · ",
        spanDash: " – "
      },
      // The power-curve card on the finished-ride page (issues #551 and #788;
      // DATA-15): the overline, the x-axis title, the unit suffixes the x tick
      // labels (`1 s`, `10 s`, `1 min`, `10 min`, `1 h`, `6 h`) and the
      // covered span (`1 s – 6 h`) are built from, the Ride / Max legend
      // words and the mean-max helper line — no literal copy in the screen or
      // the chart builder.
      powerCurve: {
        label: "Power curve",
        durationAxis: "Duration",
        seconds: " s",
        minutes: " min",
        hours: " h",
        seriesRide: "Ride",
        seriesMax: "Max",
        caption: "Best average power per duration (mean-max)."
      },
      devicesUsed: "Devices used",
      deviceRole: {
        control: "Trainer",
        power: "Power",
        cadence: "Cadence",
        heartRate: "Heart rate",
        speed: "Speed"
      },
      // The ride's upload facts on the summary and the ride details (UI-39,
      // SYNC-01): one row per destination naming the remote id and the upload
      // time, with the per-ride `Audit log ›` link (`sync_audit { rideId }`).
      // `join` separates the destination facts (`remote 8f3c2a1 · 28 Dec ·
      // 17:54`) and the destination in the audit link's accessible name
      // (issue 550).
      uploads: {
        label: "Uploads",
        remote: "remote",
        noRemote: "not uploaded yet",
        join: " · ",
        auditLink: "Audit log ›",
        auditLabel: "Audit log for this ride"
      }
    },
    // 13 History (UI-25): the phone list, the filter row (`30 days | All` +
    // template chip), the month header line, the two empty states, the row
    // action sheet (`This ride` / `Delete…`) and the delete confirmation
    // (Q29 = a, DATA-09). L12 History (UI-26) fills the wide block from the
    // same catalogue group.
    history: {
      title: "History",
      // The header's trailing gear opens the settings route (Q27 = a).
      settings: "Settings",
      filters: {
        // Accessible names of the two filter controls.
        range: "Date range",
        template: "Template",
        range30d: "30 days",
        rangeAll: "All",
        allTemplates: "ALL TEMPLATES",
        caret: "▾"
      },
      clearFilters: "Clear filters",
      // The month header line and the date line are formatted without a
      // locale formatter (PLT-19, NFR-57), so the names live in the catalogue.
      // The month header prints `DECEMBER 2026`; the date line `2 Dec · 08:12`.
      months: {
        short: {
          jan: "Jan",
          feb: "Feb",
          mar: "Mar",
          apr: "Apr",
          may: "May",
          jun: "Jun",
          jul: "Jul",
          aug: "Aug",
          sep: "Sep",
          oct: "Oct",
          nov: "Nov",
          dec: "Dec"
        },
        long: {
          january: "January",
          february: "February",
          march: "March",
          april: "April",
          may: "May",
          june: "June",
          july: "July",
          august: "August",
          september: "September",
          october: "October",
          november: "November",
          december: "December"
        }
      },
      // The ride row (cmp / history-row): the sync word per ride sync state
      // (PLT-05; v0.2 ships `localOnly`) and the trailing chevron glyph.
      sync: {
        localOnly: "local only",
        // The five ride sync words of HistoryRideDto.syncState (RC-11, UI-39,
        // SYNC-07): a ride with no state is `local only`; the others follow
        // the projected stored state (BE-62).
        pending: "pending",
        synced: "synced",
        conflict: "conflict",
        failed: "failed",
        notSynced: "not synced"
      },
      chevron: "›",
      // A plan-less ride prints the em dash for its workout (Q31 = a).
      noWorkout: "—",
      empty: {
        noMatch: {
          title: "No rides match",
          body: "No ride in this range used that template."
        },
        noRides: {
          title: "No rides yet",
          body: "Finished rides appear here."
        }
      },
      // The row action sheet (DSN-06 · Ride actions — phone): the ride's own
      // identity line and the one row left after DATA-08 was withdrawn.
      sheet: {
        title: "This ride",
        close: "✕",
        closeLabel: "Close",
        delete: "Delete…",
        chevron: "›"
      },
      // The explicit destructive confirmation (Q29 = a, DATA-09, issues 417 /
      // 418): the body states the consequence on this device instead of an
      // instruction to export first, and the opt-in row `Also delete in
      // Intervals.icu` is drawn only while the ride is synced at that
      // destination (Q48 = c — off by default, no remote call).
      delete: {
        title: "Delete this ride?",
        body: "Deletes this ride and its samples on this device.",
        remoteOption: "Also delete in Intervals.icu",
        primary: "Delete",
        secondary: "Cancel"
      },
      // Multi-select (DATA-03, issue 419 — the review round of 2026-12-26):
      // the header checkbox / compact `Select all` action, the per-row checkbox
      // name, the count line and its `Clear selection` action. The filter
      // applies first: select-all only ever selects the filtered rows.
      selection: {
        selectAll: "Select all",
        selectRide: "Select ride",
        selected: "selected",
        clear: "Clear selection"
      },
      // The batch actions of the selection (DATA-09 batch delete, SYNC-08 §8
      // batch sync, issue 419): the batch bar words (`Delete 3…` / `Sync 3`),
      // the batch confirmation parts and the result line above the list
      // (`Queued 3 rides` · `2 queued · 1 already synced` ·
      // `1 of 3 failed: <reason>`).
      batch: {
        delete: "Delete",
        sync: "Sync",
        ellipsis: "…",
        deletes: "Deletes",
        andSamples: "and their samples on this device.",
        of: "of",
        queued: "Queued",
        queuedLower: "queued",
        alreadySynced: "already synced",
        merged: "merged",
        notFound: "not found",
        failed: "failed",
        separator: " · ",
        stopSwitchOff: "Nothing was queued: ride upload is off.",
        stopAuthRejected: "Nothing was queued: the Intervals.icu key was rejected."
      },
      // L12 History, the laptop table (UI-26): the six columns of the frame,
      // the sort chip (Q33 = a), the merged-row marker (Q36 = b, DATA-07) and
      // the header subtitle (`6 rides · all synced`).
      wide: {
        rideOne: "ride",
        rideOther: "rides",
        allSynced: "all synced",
        tableLabel: "Rides",
        columns: {
          date: "DATE",
          workout: "WORKOUT",
          duration: "DURATION",
          avgPower: "AVG W",
          work: "WORK",
          sync: "SYNC"
        },
        sortNewest: "SORT: NEWEST",
        sortOldest: "SORT: OLDEST",
        mergedFrom: "merged from"
      }
    },
    // The ride-details block of the one ride screen (UI-27, merged into the
    // summary in v0.1.3): the read is `ride_detail { rideId }`; the block
    // owns the sources line of a merged ride (Q36 = b), the Q35 = b HR-zone
    // time block (the same neutral bands UI-30 draws), `Export` (DATA-05) and
    // the laptop `Delete…` with its explicit confirmation (Q29 = a, DATA-09).
    // The RC-05 snapshot line and its ANA-10 rule sentence were removed from
    // the user view on 2026-12-29 (operator finding 4, v0.1.25) — their copy
    // keys are gone; the values stay in the ride record (DATA-13/ANA-10).
    rideDetail: {
      title: "Ride details",
      dot: " · ",
      // A merged ride opened from History names both sources (Q36 = b).
      sources: {
        prefix: "Sources",
        kept: "both raw logs kept, nothing resampled"
      },
      // The five-band HR-zone time block (Q35 = b): neutral bands, labels from
      // the DTO's percent bounds / bpm range, time mm:ss.
      hrZones: {
        label: "Time in heart-rate zones",
        empty: "HR max not set",
        enDash: "–",
        percentSuffix: " %",
        bpmSuffix: " bpm"
      },
      export: "Export",
      deleteAction: "Delete…",
      // The explicit destructive confirmation (Q29 = a, DATA-09, issues 417 /
      // 418): the consequence on this device, plus the opt-in row `Also delete
      // in Intervals.icu` while the ride is synced there (Q48 = c).
      delete: {
        title: "Delete this ride?",
        body: "Deletes this ride and its samples on this device.",
        remoteOption: "Also delete in Intervals.icu",
        primary: "Delete",
        secondary: "Cancel"
      },
      noWorkout: "—"
    },
    // The export flow (UI-29, DATA-05, Q32 = c, DSN-11): the shared dialog
    // (L11) and bottom sheet (05 Summary) — the contents line, the three
    // formats with their one caption each, the native save dialog state line,
    // and the written / failed states. No progress percentage and no Cancel
    // while writing; no Share and no Show in folder.
    exportFlow: {
      title: "Export ride",
      close: "Close",
      formatLabel: "Format",
      format: {
        fit: "FIT",
        tcx: "TCX",
        csv: "CSV"
      },
      caption: {
        fit: "FIT · primary — laps carry target power, gaps stay events",
        tcx: "TCX · legacy XML — same samples and timestamps",
        csv: "CSV · one row per sample — same timestamps and values"
      },
      destination: "Native save dialog",
      exportAction: "Export",
      dot: " · ",
      samples: "samples",
      laps: "laps",
      ftp: "FTP",
      hrMax: "HR max",
      watts: " W",
      fileWritten: "file written",
      done: "Done",
      failed: {
        title: "Could not write the file",
        reassurance: "Nothing was written · the ride is unchanged",
        retry: "Retry",
        cancel: "Cancel"
      }
    },
    // Cluster-Sync-MVP (CLU-01, CLU-02, CLU-22, PLT-07, PLT-08, PLT-13,
    // DSN-10, DSN-13; plan §4): the device-management surface on the local network —
    // THIS DEVICE, NEARBY, PAIRED DEVICES, REFUSED and WHAT TRUST MEANS, the
    // six-digit pairing code and the enter-the-code dialog. No server, no
    // account, no internet; the copy stays with the written DSN-10/DSN-13
    // record. The pairing code itself and every device name come from the DTO.
    cluster: {
      title: "Cluster",
      // DSN-10 header subtitle (2026-12-15, 41 chars: one line at 390).
      subtitle: "on local network · no server, no internet",
      loading: "Looking for devices on this local network…",
      error: {
        title: "Could not read the cluster state",
        retry: "Retry",
        // issue 493: the jump beside Retry to the permission rows of the Setup
        // screen, offered only when the read failed for want of a permission.
        // The word is the Setup permission block's own heading
        // (`screens.setup.sections.permissions`).
        permissions: "Permissions"
      },
      // Issue 668 (design comment §4, 2026-12-30): the device surface is two
      // labelled lists — the replicated session membership table and every
      // other cluster-capable device; remembered peripherals have their own
      // read-only section after `Leases`.
      sections: {
        members: "Cluster members",
        notInCluster: "Not in the cluster",
        remembered: "Remembered"
      },
      // The big cluster status head's display words (issue 668; sentence case
      // by issue 763). The lowercase contract words stay in `data-status`,
      // `band[data-status]` and the Diagnostics cluster log. `joining` lives
      // here (the head), while `roles.joining` stays the ROLE cell word.
      status: {
        noSession: "No session yet",
        noSessionLine: "It forms by itself when a paired device is on the local network.",
        joining: "Joining"
      },
      // The wide table's caption row (issue 634; split per list in issue 668:
      // no `State` caption any more — the per-device sync word is gone).
      columns: {
        device: "Device",
        role: "Role",
        connection: "Connection",
        paired: "Paired"
      },
      // The session role word of the ROLE column (`roleWord`).
      roles: {
        main: "Main",
        mirrored: "Mirrored",
        joining: "joining",
        lost: "lost",
        displayOnly: "display only"
      },
      // CLU-23 (issue 635; re-read by issue 668; sentence case by issue 763):
      // the four display words of the big cluster status head — never a wire
      // word (`current`, `pending`, `stale`, `blocked`). The lowercase
      // contract words stay in `data-status`, `band[data-status]` and the
      // Diagnostics cluster log.
      states: {
        synced: "Synced",
        syncing: "Syncing",
        degraded: "Degraded",
        error: "Error"
      },
      // DSN-10 (2026-12-31, issue 727): 42 chars — 271.9 px in the 326 px row-content
      // box at 390, one 18 px line beside Scanning (issue 499 no-shift rule).
      emptyNearby: "No other device on this local network yet.",
      // The discovery status word while the core's always-on look runs
      // (issue 499, issue 509; CLU-01): one state, one word — the same word Pair
      // uses for its scan window (`screens.pair.capability.scanning`).
      scanning: "Scanning",
      // Issue 633: the accessible label of the three-bar link indicator on a
      // device row (CLU-04/CLU-19 amendment 2026-12-30) — never a rating word
      // and never a number other than "N of 3".
      link: {
        none: "no link",
        level1: "link strength 1 of 3",
        level2: "link strength 2 of 3",
        level3: "link strength 3 of 3"
      },
      words: {
        thisDevice: "this device",
        paired: "paired",
        // The PAIRED cell of a discovered, unpaired device and of a
        // remembered-only (KNOWN) row (issue 632).
        notPaired: "not paired",
        // CLU-02 (issue 544): the refusal cell `refused 03:53 · <reason>`.
        refused: "refused",
        asked: "asked",
        // Issue 668: the Remembered row meta (`Trainer · priority 1 ·
        // remembered by Pixel 8`).
        priority: "priority",
        rememberedBy: "remembered by",
        id: "id",
        join: " · ",
        // The DSN-10 dash of an empty table cell.
        none: "—"
      },
      // CS-12 (CLU-03, CLU-06, CLU-07, CLU-12, CLU-15, CLU-18, CLU-19,
      // CLU-20, NFR-55): the session block of the screen — the 56 px notice
      // band, the quorum chip on the Devices line and the LEASES table. The
      // DTO supplies the machine words, the names and the numbers; every label
      // is a catalogue string.
      session: {
        sections: {
          leases: "Leases"
        },
        // `Quorum 2 of 3` ("Quorum 1 of 2 · pair" at N = 2, CLU-06). The
        // held/no-quorum word is the head word itself (issue 668 — no
        // duplicate word beside the chip).
        quorum: {
          lead: "Quorum",
          of: "of",
          pair: "pair",
          noQuorum: "No quorum"
        },
        // Q19/Q20: the drop rule's overview word.
        reconnecting: "Reconnecting cluster",
        // CLU-15 / CLU-19: the link score as three bars, never a number.
        scoreLabel: "link score",
        scoreOutOf: "of 3",
        lease: {
          // The LEASES table's wide caption row (issue 634); the score bars
          // carry their own `link score N of 3` label.
          columns: {
            peripheral: "Peripheral",
            owner: "Owner",
            permit: "Permit",
            state: "State"
          },
          // CLU-15: record-only while no trainer is in the inventory.
          empty: "No peripheral in the inventory — a record-only ride until one connects.",
          owner: "owner",
          permit: "permit",
          noPermit: "no permit",
          fence: "fence",
          // CLU-18: a lost peripheral is re-claimed by the cluster itself
          // (Q16 = c: no user action) — the row says so in words, no button.
          reclaim: "re-claim",
          state: {
            permit: "permit",
            lost: "lost",
            halted: "halted",
            stale: "stale"
          }
        },
        capability: {
          control: "control",
          read: "read"
        },
        // `2.1 s left` — the remaining permit validity the DTO carries.
        ttlLeft: "s left",
        // CLU-16: the proxied path word (`via Pixel 8`).
        via: "via",
        // CLU-12: the ten notice kinds (the eight drawn DSN-10 kinds plus
        // `no eligible Main`, CLU-05, and `record only`, CLU-15). One line
        // each, no action slot.
        notice: {
          role_change: "Role changed · a new Main holds the session",
          link_step: "A peripheral link stepped down",
          quorum_loss: "No quorum · writing stopped, recording continues",
          quorum_restored: "Quorum restored · writes resumed",
          controller_change: "Controller changed · a peripheral has a new controller",
          peripheral_lost: "Peripheral lost · no samples",
          claim_conflict: "Claim conflict · one peripheral, two claimants",
          no_eligible_main: "No eligible Main · every link is marginal",
          pairing_request: "Pairing request · a device wants to pair",
          record_only: "No trainer · record only"
        },
        // Issue 697: the band's resting status line — shown while a session
        // runs with no notice open, derived from `clusterStatus`. The band's
        // empty state, not a notice: one row, one sentence per settled word.
        resting: {
          synced: "Session healthy · all devices in sync",
          syncing: "Catching up · changes are on their way",
          joining: "Joining · the session snapshot is on its way",
          noQuorum: "No quorum · recording continues, writes wait",
          reconnecting: "Reconnecting · the session keeps running here",
          degraded: "Degraded · a device is behind, data may lag",
          error: "Sync error · an exchange with a device failed"
        }
      },
      actions: {
        pairDevice: "Pair a device",
        pair: "Pair…",
        pairConfirm: "Pair",
        cancel: "Cancel",
        // Issue 633: no manual connect or disconnect — pairing is the only
        // switch (CLU-02/CLU-22); the verbatim copy keys are gone.
        unpair: "Unpair",
        // CLU-02 (issue 544): undo for a refused-only row (same `cluster_unpair`
        // command; the peer was never paired, so the word is Forget).
        forget: "Forget",
        close: "Close",
        retry: "Retry"
      },
      pairing: {
        title: "Pair a device",
        subtitle: "no account · no server",
        caption: "rolls every 30 s · valid 120 s",
        trustLine: "Pairing grants trust · unpair revokes it",
        // issue 515: the admitting side reads the last attempt's outcome under
        // its code (DSN-13); the joining side's `enterCode.*` sentences below
        // address the device that types the code.
        endedCancelled: "The code was cancelled — start a new code to pair.",
        endedExpired: "The code expired — start a new code to pair.",
        endedRefused: "Refused",
        // issue 542: one athlete-language sentence per word of the core's
        // pairing-failure vocabulary (`PairingFailure`; the DTO carries the
        // word in `pairingOutcome.reason`). No wire words, no raw OS text; the
        // `unknown` bucket states explicitly that the cause is unknown and
        // what to do next.
        reason: {
          hostNotFound:
            "The other device was not found on this network. Check that both devices are on the same network, then start a new code and try again.",
          invalidCode:
            "That code is not valid. Ask the other device for the code it shows and enter it again.",
          // issue 808: the laptop's listener answers on TCP 47820; a Linux
          // default-deny firewall drops the phone's incoming connection (timeout,
          // no RST) while the reverse dial works. The hint states both ways out:
          // allow TCP 47820 on the other device's firewall, or pair the other way
          // round — show a code on this device and enter it on the other device,
          // so the other device connects to this one (outbound is allowed).
          // Side-neutral: shown on the phone (code entered there) and in the
          // admitting outcome line.
          unreachable:
            "The other device did not answer on port 47820 — a firewall there may block incoming connections: allow TCP 47820 (e.g. sudo ufw allow 47820/tcp). Or pair the other way round: show a code on this device and enter it on the other device, so the other device connects to this one.",
          noAnswer:
            "The other device did not answer. Keep both devices awake and close, then start a new code and try again.",
          badReply:
            "The other device answered in a way this version cannot use. Update both devices, then try again.",
          refused:
            "The other device refused the pairing. Start a new code on it and try again.",
          linkDropped:
            "The connection dropped before pairing finished. Check the network connection on both devices and try again.",
          unknown:
            "The cause is unknown. Start a new code on the other device and try again — if it still fails, check that both devices are on the same network."
        }
      },
      enterCode: {
        title: "Enter the code",
        shownOn: "shown on",
        ask: "Ask the other device for the code it shows.",
        attempts: "Ten wrong attempts cancel the code.",
        pin: "Both devices pin each other's key.",
        digitLabel: "Code digit",
        wrong: "Wrong code — try again.",
        // issue 515: the remaining attempts of a `wrong code` outcome, one and
        // many (`4 attempts left` / `1 attempt left`).
        attemptOne: "attempt left",
        attemptOther: "attempts left",
        cancelled: "The code is no longer valid — ask the other device for a new code.",
        expired: "The code expired — ask the other device for a new code.",
        failed: "Pairing failed",
        busy: "Pairing…",
        // issue 808: the unreachable failure's bypass action — this device
        // shows its own code so the other device dials out to it.
        showCodeInstead: "Show a code on this device"
      },
      refusal: {
        dataTitle: "Cannot join — data version",
        protocolTitle: "Cannot join — protocol version",
        dataBody: "This device runs data version",
        protocolBody: "This device speaks protocol version",
        bodyMiddle: ";",
        bodySuffix: "will not merge it. Neither is changed.",
        footer: "Nothing was written · your store stays usable",
        // issue 542: one athlete-language sentence per refusal reason word
        // (`RefusalReason`), so a joining-side refusal never falls back to a
        // bare `Pairing failed`.
        reason: {
          notInTrust:
            "This device is not in the other device's trust list. Ask the other device to start a new code and pair again.",
          protocolVersion:
            "The other device speaks another protocol version. Update both devices, then try again.",
          dataVersion:
            "The other device stores another data version. Update both devices, then try again.",
          codeExpired: "The code expired — ask the other device for a new code.",
          codeCancelled:
            "The code is no longer valid — ask the other device for a new code."
        }
      }
    },
    // Minimal v0.2 Settings (UI-30, UI-31, Q28 = a; v0.1.6 read-only cards):
    // the `settings` route renders read-only cards built from one template
    // (athlete name, FTP, max heart rate, power zones, heart-rate zones,
    // devices, connection log, sync, privacy & data) and opens a dialog for
    // every change (athlete name, FTP, max heart rate, retention). Max HR has
    // no default (ANA-12) and the five heart-rate bands come from the core
    // (Q35 = b, DSN-08); the athlete name has no default either — the empty
    // name means "no name" (operator request 2026-12-20). No permissions,
    // signals, backup or restore card exists here (v0.4). The Sync card is the
    // entry into the sync screen (issue 344); the connection log is DEV-10 and the
    // devices card PLT-12 / DEV-05.
    settings: {
      title: "Settings",
      // issue 497 (DSN-08 decision 1): the Settings hub in five labelled
      // sections — one SectionLabel each (the CSS uppercases them). ATHLETE
      // holds the value cards, the other four sections the pref-row entries;
      // `syncNote` is DSN-08 decision 8's footnote under the SYNC rows.
      sections: {
        athlete: "Athlete",
        devices: "Devices",
        sync: "Sync",
        privacy: "Privacy & data",
        app: "App",
        syncNote: "nothing is uploaded until you connect"
      },
      // The pref-row labels of the entry rows.
      rows: {
        pairedDevices: "Paired devices",
        cluster: "Cluster",
        retention: "Retention",
        backup: "Backup & restore",
        diagnostics: "Diagnostics",
        setup: "Setup"
      },
      cards: {
        athleteName: {
          label: "Athlete name",
          notSet: "Not set",
          // Shown while a name is stored: where the name appears (the laptop
          // navigation rail foot) — never a placeholder default.
          caption: "shown in the navigation rail",
          edit: "Edit"
        },
        ftp: {
          label: "FTP",
          unit: "W",
          // WKT-16: the FTP caption names the 200 W default while ftpIsDefault.
          defaultsTo: "defaults to",
          // DSN-08 decision 4: the caption of a non-default FTP.
          boundary: "applies from the next segment boundary",
          edit: "Edit"
        },
        maxHr: {
          label: "Max heart rate",
          notSet: "Not set",
          unit: "bpm",
          // The ±10–12 bpm pair is sb-domain's MAX_HR_TYPICAL_DEVIATION (BE-30,
          // ANA-12); the DTO carries no numbers, so the copy states them.
          captionMeasured: "measured",
          captionEstimated: "estimated ±10–12 bpm",
          edit: "Edit"
        },
        zones: {
          label: "Heart-rate zones",
          empty: "Set max heart rate first"
        },
        // The power-zone card beside the heart-rate zones (operator request
        // 2026-12-20: "nach links die Wattzonen untereinander"). The seven
        // ANA-11 rows and the Sweet Spot band come from the core
        // (`powerZones` / `sweetSpot`); `join` separates the band line's
        // name, percent range and watt range.
        powerZones: {
          label: "Power zones",
          join: " · "
        },
        // UI-35 (PLT-12, DEV-05): the `Paired devices` row value from
        // `devices_state()` and the capability read (UI-46). `paired` /
        // `bleAvailable` / `bleUnavailable` are the row's value words.
        devices: {
          paired: "paired",
          join: " · ",
          bleAvailable: "BLE available",
          bleUnavailable: "BLE not available on this device"
        },
        // Cluster-Sync-MVP (DSN-10 entry, plan §4.3; issue 759): the `Cluster`
        // row value in its three read states — `pending` (`Checking…`, read
        // unanswered), `failed` (`Could not read`) and the answered value
        // `N paired · M connected` or `No paired devices` with the optional
        // ` · <clusterStatusWord>` suffix.
        cluster: {
          pending: "Checking…",
          failed: "Could not read",
          noPaired: "No paired devices",
          paired: "paired",
          connected: "connected",
          join: " · "
        }
      },
      athleteNameDialog: {
        title: "Athlete name",
        fieldLabel: "Name",
        aria: "Athlete name",
        // 40 characters is sb-domain's ATHLETE_NAME_MAX_CHARS; the input's
        // maxlength enforces it while typing, the inline message guards a
        // pasted or scripted value.
        hint: "up to 40 characters · leave empty to show no name",
        invalid: "Use at most 40 characters with no line breaks.",
        saveFailed: "Could not save the name"
      },
      ftpDialog: {
        title: "FTP",
        unit: "W",
        // Operator decision 2026-12-20: the dialog hint names no range
        // figures — the internal 150–400 W bounds stay invisible; only an
        // invalid entry is answered with the range in the inline message.
        hint: "applies from the next segment boundary",
        invalid: "Enter a whole number from 150 to 400 W.",
        saveFailed: "Could not save the setting"
      },
      maxHrDialog: {
        title: "Max heart rate",
        modeLabel: "Max heart rate mode",
        measured: "Measured",
        estimateMode: "Estimate from age",
        bpmLabel: "Max heart rate",
        bpmAria: "Max heart rate in bpm",
        unit: "bpm",
        ageLabel: "Age",
        ageAria: "Age in years",
        ageHint: "220 − age",
        estimate: "Estimate",
        estimateNote: "±10–12 bpm typical — an estimate is stored as an estimate",
        join: " · ",
        invalidBpm: "Enter the max heart rate in whole bpm.",
        invalidAge: "Enter the age in whole years."
      },
      retentionDialog: {
        title: "Retention",
        policyGroup: "Retention policy",
        policy: {
          keepForever: "Keep raw forever",
          keepForeverCaption: "The default. Nothing is ever deleted.",
          months12: "12 months",
          months12Caption: "Keeps the last 12 months of raw rides.",
          months6: "6 months",
          months6Caption: "Keeps the last 6 months of raw rides."
        },
        // Singular/plural pair the screen composes the consequence and the
        // confirmation copy from (no interpolated catalogue entries).
        ride: {
          one: "ride",
          other: "rides"
        },
        join: " · ",
        olderThan12: "older than 12 months",
        olderThan6: "older than 6 months",
        nothingToDelete: "nothing to delete",
        rule: "Nothing is deleted automatically.",
        apply: "Apply",
        deleteAction: "Delete old rides…",
        delete: {
          title: {
            one: "Delete 1 ride?",
            manyPrefix: "Delete ",
            manySuffix: " rides?"
          },
          // The consequence the confirmation states (issue 418): composed
          // from the count, the ride pair and the policy window — no
          // interpolated catalogue entry.
          body: {
            prefix: "Deletes the ",
            suffix: " on this device."
          },
          primary: {
            one: "Delete 1 ride",
            manyPrefix: "Delete ",
            manySuffix: " rides"
          },
          secondary: "Cancel"
        },
        saveFailed: "Could not save the retention policy",
        previewFailed: "Could not count the old rides",
        deleteFailed: "Could not delete the old rides"
      },
      // The Backup & restore dialog (issue 677, DATA-10, WKT-25): the row's
      // one dialog. The caption is DSN-06 decision 5 — the sentence's one
      // home; `Back up now` / `Restore…` open the backup / restore flow
      // (UI-44) and `Restore starter workouts` calls BE-74 and shows the
      // `added` / `kept` counts.
      backupDialog: {
        title: "Backup & restore",
        replica: "A replica is not a backup: a deletion replicates.",
        close: "Close",
        backupNow: "Back up now",
        restore: "Restore…",
        restoreStarters: "Restore starter workouts",
        added: "added",
        kept: "kept",
        join: " · ",
        restoreStartersFailed: "Could not restore the starter workouts"
      },
    },
    // The backup and restore flow (UI-44, DATA-10, DSN-08, Q32 = c): one
    // shared dialog mounted from the Settings `Backup & restore` dialog
    // (`<sb-backup-flow mode="backup|restore">`). Backup: the core's suggested
    // file name in the native save dialog, the atomic write and the written
    // state (file name, size, ride count, full path) or the failed state with
    // Retry. Restore: the OS open dialog (`pick_backup_file`), the document's
    // facts (format version, ride count), the destructive confirmation naming
    // the fresh-instance rule, then `restore_backup(path, true)` and the
    // report, or the core's refusal naming the version with the store
    // untouched. No progress percentage, no Share, no Show in folder.
    backupFlow: {
      close: "Close",
      dot: " · ",
      backup: {
        title: "Back up the store",
        lead: "The whole store in one documented JSON file — rides, settings, athlete values, templates and planned workouts.",
        key: "A backup carries no API key — sync asks for it again.",
        destination: "Native save dialog",
        action: "Back up now",
        rides: "rides",
        written: {
          title: "Backup written",
          done: "Done"
        },
        failed: {
          title: "Could not write the backup",
          reassurance: "Nothing was written · the store is unchanged",
          retry: "Retry",
          cancel: "Cancel"
        }
      },
      restore: {
        title: "Restore a backup",
        lead: "Restore a backup file into a fresh instance — the store must hold no rides.",
        choose: "Choose file…",
        cancel: "Cancel",
        facts: {
          formatVersion: "Format version",
          rides: "rides"
        },
        confirm: {
          rule: "Into a fresh instance, not merged into this store.",
          same: "Same ride IDs and summaries; samples spot-checked.",
          destructive: "Restoring replaces this app's store; a store that already holds rides is refused.",
          key: "A backup carries no API key — sync asks for it again.",
          action: "Restore"
        },
        readFailed: {
          title: "Could not read that backup",
          reassurance: "Nothing was written · the store is unchanged",
          chooseAnother: "Choose another file…"
        },
        restored: {
          title: "Backup restored",
          templates: "templates",
          settings: "Store settings restored",
          noSettings: "No store settings in the file",
          skipped: "operational rows skipped",
          done: "Done"
        },
        failed: {
          title: "Could not restore the backup",
          reassurance: "Nothing was written · the store is unchanged",
          retry: "Retry",
          cancel: "Cancel"
        }
      }
    },
    // The Pair device route (UI-33, BLE plan order 11; the route scaffolding
    // landed with UI-32): the capability state, the scan, the nearby list and
    // the 3 + 1 entry, from the frozen record (`10 Pair device`,
    // `DSN-01 · Pair — scanning / nearby and role / nothing found / failed`,
    // `DSN-01 · Add device — laptop` and the two `Pair as control` sheets).
    // The title is the `10 Pair device` phone header and the laptop frame's
    // header word — the same in both compositions.
    pair: {
      title: "Add device",
      // The capability state rows from `capabilities()` at mount (PLT-12;
      // dsn-01-pair-copy §3: the pair surface names the transports per row
      // and states `Not available on this device`, never "here").
      sources: "Scan sources",
      capability: {
        ble: "BLE",
        ant: "ANT+",
        available: "Available",
        // The value word of an available Scan-sources row while the scan window
        // runs (ISSUE-255, operator decision 2026-12-21).
        scanning: "Scanning",
        notAvailable: "Not available on this device"
      },
      // The scanning state (DSN-01 · Pair — scanning): the progress caption
      // and the tip card copy of dsn-01-pair-copy §4. The tip body speaks of
      // a chest strap (HR-Tracker, ISSUE-236): a strap has no switch — it
      // wakes when it is worn (electrodes) or when its button is pressed.
      scanning: "Searching for devices",
      hint: {
        label: "If a sensor is missing",
        body:
          "A chest strap only wakes when it is worn: wet the electrodes or press its button, " +
          "then scan again."
      },
      nearby: "Nearby",
      // The discovered kind words (`DiscoveredDeviceDto.kind`) as the tiles
      // label them (`Trainer`, `Heart rate`, `Power`, `Speed and cadence`).
      kind: {
        trainer: "Trainer",
        heartRate: "Heart rate",
        cyclingPower: "Power",
        speedCadence: "Speed and cadence"
      },
      pair: "Pair",
      paired: "Paired",
      pairing: "Pairing",
      // A remembered device that is not connected right now (HR-Tracker,
      // ISSUE-236): the tile offers `Connect` (pair_device on the already
      // registered id) and the in-flight caption reads `Connecting <Name>`.
      connect: "Connect",
      connecting: "Connecting",
      connected: "Connected",
      // The nothing-found state (`DSN-01 · Pair — nothing found`): the label
      // above the empty state, the empty state's title (its body stays hidden
      // since the copy pass) and the 60 s note at the foot (dsn-01-pair-copy
      // §2). The label drops the frame's `· 12 s` (ISSUE-235 review): a scan
      // stopped early did not run 12 s, and the label must not claim it.
      nothing: {
        label: "Nearby · scan finished",
        title: "No devices found",
        note: "A found device disappears after 60 s unless its role is set."
      },
      // The master's note under the nearby list (CLU-17).
      trainerNote: "Only one trainer can control at a time.",
      // The error dialog's title, by the command that failed: a scan, a first
      // pair, or the `Connect` of a remembered strap.
      failed: {
        scan: "Scan failed",
        pair: "Pairing failed",
        connect: "Connection failed",
        // The primary action of a retryable pair/connect failure (F3): only
        // the reasons the core marks retryable offer it; the others offer
        // `Scan again` alone.
        retry: "Retry",
        // The one-line hint under a failed pair of a chest strap (HR-Tracker,
        // ISSUE-236): the HRM 200/600 accept a non-Garmin host only in the
        // open connection type, which is a double press at the strap itself.
        strapSecure:
          "If the strap has a button, switch it to the open connection type " +
          "(double-press it — three blinks), then try again."
      },
      // The reason line of a pairing failure (F3, DEV-01, PLT-19): one
      // sentence per word of the core's device-failure vocabulary
      // (`sb-domain` DeviceFailure; the BE reason contract answers `reason`
      // and `copyKey: screens.pair.reason.<word>`). The UI reads the sentence
      // from here and never prints the raw `ErrorDto.message` — the raw OS
      // text lives in the PLT-25 error report only.
      reason: {
        notFound: "The device was not found. Switch it on, keep it close, then scan again.",
        noAdapter: "No Bluetooth adapter is available. Switch Bluetooth on and try again.",
        permissionDenied:
          "Bluetooth access was denied. Allow Bluetooth for StatsBiker and try again.",
        busyOtherProgram:
          "Bluetooth is busy — another program may be using this device. Close it and try again.",
        outOfSlots:
          "This Bluetooth adapter cannot hold another connection. Disconnect a device and try again.",
        timeout: "The device did not answer in time. Keep it close and try again.",
        unsupported: "This device does not offer what StatsBiker needs. Serve another device.",
        deviceRejected:
          "The device rejected the connection. Put it in pairing mode and try again.",
        unknown: "The device could not be reached. Switch it on, keep it close, then try again."
      },
      // PLT-12 with `ble: false`: the reason the scan is disabled.
      unavailable: {
        title: "Bluetooth not available",
        body: "Bluetooth LE is not available on this device, so nearby devices cannot be scanned."
      },
      // (ISSUE-249's per-kind scan block was removed in ISSUE-255: the
      // scanning state lives on the Scan-sources capability rows above.)
      scanAgain: "Scan again",
      stopScan: "Stop scan",
      // The confirm sheet a controllable device opens (`Pair as control`,
      // phone and laptop). The frozen sheets drew ROLE / TRANSPORT pickers;
      // `pair_device` carries only the device id, so the sheet confirms the
      // control role the core assigns (recorded in the PR body).
      confirm: {
        title: "Pair as control",
        line: "role Control",
        primary: "Pair as control",
        cancel: "Cancel"
      }
    },
    // The L08 Devices screen (UI-34, BLE plan order 12; DEV-01, DEV-02,
    // DEV-04, DEV-05, DEV-11): the wide device table plus the
    // `DSN-01 · Devices — roles and states` detail panel, the role sheet, the
    // per-metric source priority selection and the Forget confirmation. The
    // fallback strings (empty state, error title, Forget body, panel
    // breakdown) are the copy this card composes where the frozen record has
    // no visible text; the frozen words (`Add device`, `Change role`,
    // `Save role`, `Forget`, `Read-only · FTMS without Control Point`,
    // `ERG regulates on … · … records only`, `present` / `missing`, `Good` /
    // `Fair` / `Poor` / `Unknown`, `CONTROL` / `READ-ONLY` / `PRIORITY n`)
    // are kept verbatim.
    devices: {
      title: "Devices",
      addDevice: "Add device",
      tableLabel: "Paired devices",
      columns: {
        category: "Category",
        device: "Device",
        live: "Live",
        connection: "Connection",
        signal: "Signal",
        priority: "Priority"
      },
      // The per-device live values (ISSUE-238): the table `Live` column and
      // the detail panel's `LIVE` block. `—` is the one absent sign on L08
      // (no `N.A.` on this surface); stale prints the shared `common.stale`
      // word beside the warning dot.
      live: {
        absent: "—",
        separator: " · "
      },
      // The value-type strip (`Value types`, ISSUE-238): five tiles in the
      // DTO's fixed order power, cadence, heart rate, speed, target.
      values: {
        label: "Value types",
        type: {
          power: "Power",
          cadence: "Cadence",
          heartRate: "Heart rate",
          speed: "Speed",
          target: "Target"
        },
        unit: {
          power: "W",
          cadence: "rpm",
          heartRate: "bpm",
          speed: "km/h",
          targetErg: "W",
          targetSim: "/ 9"
        },
        mode: {
          erg: "ERG",
          sim: "SIM"
        }
      },
      // The DEV-04 role words the device row's second line and the Change
      // role sheet render; `control` reads `Control` on this surface (the
      // pre-ride check's device row names it `Trainer`, a different column).
      role: {
        control: "Control",
        power: "Power",
        cadence: "Cadence",
        heartRate: "Heart rate",
        speed: "Speed"
      },
      // S5: the screen copy `Read-only · …` is the catalogue's; the core's
      // protocol phrase (`FTMS Control Point missing`) stays the reason line
      // of the detail panel.
      readOnly: "Read-only · FTMS without Control Point",
      ergDisabled: "ERG disabled",
      priority: {
        control: "CONTROL",
        readOnly: "READ-ONLY",
        prefix: "PRIORITY",
        none: "—"
      },
      // A-BLE-3: the signal word beside the three bars, never a number.
      signal: {
        good: "Good",
        fair: "Fair",
        poor: "Poor",
        unknown: "Unknown"
      },
      // The DEV-04 sentence assembled from `devices` (control role) and
      // `resolved` (power source).
      regulation: {
        prefix: "ERG regulates on",
        separator: " · ",
        recordsOnly: "records only"
      },
      empty: {
        title: "No devices yet",
        body: "Paired devices appear here."
      },
      error: {
        title: "Could not load the devices",
        retry: "Retry"
      },
      // The `DSN-01 · Devices — roles and states` detail panel.
      panel: {
        label: "Device details",
        live: "Live",
        characteristics: "FTMS characteristics",
        characteristic: {
          feature: "Feature · 0x2ACC",
          indoorBikeData: "Indoor Bike Data · 0x2AD2",
          controlPoint: "Control Point · 0x2AD9",
          targetPower: "Power Target Setting",
          targetResistance: "Resistance Target Setting",
          simulation: "Indoor Bike Simulation"
        },
        verdict: {
          present: "present",
          missing: "missing"
        },
        erg: "ERG · resistance",
        ergState: {
          disabled: "Disabled",
          enabled: "Enabled"
        },
        ergBody: "Target writes cannot be accepted on this trainer. Recording is unaffected.",
        recording: "Recording",
        stillRecorded: "still recorded",
        // The sensor branch of the panel (HR-Tracker, ISSUE-236): what a
        // heart-rate strap / power meter / speed-and-cadence sensor actually
        // offers instead of the trainer's FTMS characteristics, ERG and
        // recording lines. `Not reported` is the word for a fact the sensor
        // does not carry (never `N.A.`, which means "no measurement").
        sensor: {
          label: "Sensor",
          measurement: {
            label: "Measurement",
            heartRate: "Heart Rate Measurement · 0x2A37",
            cyclingPower: "Cycling Power Measurement · 0x2A63",
            speedCadence: "Cycling Speed and Cadence Measurement · 0x2A5B"
          },
          bodyLocation: "Body sensor location",
          battery: "Battery",
          notReported: "Not reported",
          // The Bluetooth SIG body sensor location values 0…6 (0x2A38).
          location: {
            other: "Other",
            chest: "Chest",
            wrist: "Wrist",
            finger: "Finger",
            hand: "Hand",
            earLobe: "Ear lobe",
            foot: "Foot"
          }
        },
        joinPlus: " + ",
        joinDot: " · ",
        sourcePriority: "Source priority",
        setAsSource: "Set as measurement source",
        changeRole: "Change role",
        forget: "Forget"
      },
      // `sheet / Change role — laptop`: title, the one-line device caption
      // (`Assioma Duo · currently Power`) and the actions. `caption` is the
      // one sentence under the role radio list (empty = hidden) and
      // `refused` the role-refusal vocabulary of the core
      // (`sb_domain::RoleRefusal` words, issue 554) — the sheet prints these
      // catalogue sentences, never the wire `ErrorDto.message`.
      roleSheet: {
        title: "Change role",
        separator: " · ",
        currently: "currently",
        roleLabel: "Role",
        save: "Save role",
        cancel: "Cancel",
        caption: {
          controlKept: "The control trainer keeps Control while it is connected.",
          controlHeldPrefix: "Control is held by",
          singleMetric: "This device measures one metric only."
        },
        refused: {
          controlHeld: "Another device now holds Control. Choose another role.",
          controlKept: "The control trainer keeps Control while it is connected.",
          metricMissing: "This device does not measure that metric.",
          notControllable: "This device cannot take Control — it has no Control Point.",
          unknown: "The role could not be changed."
        }
      },
      // `dialog / Forget device — laptop`: title, the one line of consequence
      // and the consequence-carrying confirm (never `OK`).
      forgetDialog: {
        title: "Forget device?",
        bodySuffix: "is removed from this device and reconnects only after pairing again.",
        primary: "Forget device",
        cancel: "Cancel"
      }
    },
    // The sync route (UI-36, v0.4 implementation plan order 19; the surface
    // itself lands with UI-37 … UI-41). The title is the `12 Sync` / `L10
    // Sync` header word of the 2026-12-12 extension of `dsn-07-sync.md`
    // (`title Sync`).
    sync: {
      title: "Sync",
      // The header action: the phone shows the `⟳` glyph of the `12 Sync`
      // action slot (the glyph is its accessible name's word, the summary's
      // Quit pattern), the wide header the text `Sync now`. Both run
      // `sync_now`.
      syncNow: "Sync now",
      syncGlyph: "⟳",
      // The destination line (`Intervals.icu`, the state word, `synced <time>`
      // from `lastSyncedAtEpochMs`). UI-48 adds the second destination of the
      // list — `Strava` (SYNC-11, DSN-07 2026-12-12 `DESTINATIONS`).
      destination: {
        intervals: "Intervals.icu",
        strava: "Strava",
        garmin: "Garmin Connect"
      },
      // The `DESTINATIONS` block of the screen (UI-48, DSN-07 2026-12-12): the
      // overline word and the identity-line words of a synced row
      // (`upload 2847193642 · ride 8f3c2a1b` on the Strava tile). UI-49 adds
      // the pull-only tile's fixed identity line (`Pull-only · JSON, FIT`,
      // DSN-07 2026-12-12 `Garmin Connect`).
      destinations: {
        label: "Destinations",
        upload: "upload",
        ride: "ride",
        pullOnly: "Pull-only · JSON, FIT"
      },
      // The ATHLETE VALUES block of the screen and its proposal dialog (UI-49,
      // SYNC-15, `DSN-07` `cmp / segmented-3` Off / Download / Two-way;
      // NFR-45: the conflict shows both values with their timestamps and which
      // one would win). `Download` is the default when the operator enables
      // the path (the requirement governs over the frame's `Two-way` active,
      // plan §6 item 1). The numbers, source words and timestamps are data
      // from the core's `athleteValues` record, not copy.
      athleteValues: {
        label: "Athlete values",
        off: "Off",
        download: "Download",
        twoWay: "Two-way",
        // The record line: `FTP 250 W · Local · 09:12` (or `FTP 200 W ·
        // Default` while the 200 W default stands).
        ftp: "FTP",
        watt: "W",
        sourceDefault: "Default",
        sourceLocal: "Local",
        // The proposal entry row: `Intervals.icu proposes FTP 270 W · Review ›`.
        proposes: "proposes FTP",
        review: "Review ›",
        // The proposal dialog (non-contract `<sb-athlete-value-dialog>`).
        dialog: {
          title: "Athlete value proposal",
          overline: "Proposed value",
          source: "Source",
          fetched: "fetched",
          updated: "updated",
          localSide: "On this device",
          remoteSide: "At Intervals.icu",
          newerLocal: "The local value is newer.",
          newerRemote: "The remote value is newer.",
          newerSame: "Both carry the same instant.",
          newerUnknown: "No timestamp to compare.",
          winnerLocal: "The local value stays until you accept.",
          winnerRemote: "The remote value would stand once you accept.",
          acceptNote:
            "Accepting writes this value as your FTP. It applies from the next segment boundary.",
          accept: "Accept",
          decline: "Decline",
          closeLabel: "Close"
        }
      },
      // The `Garmin Connect` destination tile's queue row (UI-49, SYNC-10):
      // the last import run's counts and instant in the queue's label/meta
      // language (`2 imported · 1 duplicate · last import 09:30`).
      garmin: {
        imported: "imported",
        duplicateOne: "duplicate",
        duplicateOther: "duplicates",
        unreadable: "unreadable",
        failed: "failed",
        lastImport: "last import"
      },
      // The `Field mapping · Strava · 3 of 4` entry row and its sheet (UI-48,
      // SYNC-12, `DSN-07 · Field mapping — Strava — phone`): the four field
      // labels of the DSN-07 frame, the `STRAVA · FIELDS SENT` overline and
      // the `3 of 4` count. The source values beside each field (`Ride
      // title`, `Ride notes`, `Private`, `Ride`) are data from the core's
      // mapping record, not copy — the screen prints them as they arrive.
      fieldMapping: {
        entry: "Field mapping",
        title: "Field mapping",
        overline: "Fields sent",
        of: "of",
        fieldsSent: "fields sent",
        field: {
          name: "Name",
          description: "Description",
          privacy: "Privacy",
          sportType: "Sport type"
        },
        closeLabel: "Close"
      },
      state: {
        notConfigured: "Not configured",
        queued: "Queued",
        uploading: "Uploading",
        synced: "Synced",
        conflict: "Conflict",
        failed: "Failed"
      },
      // The aggregate state line (wide header subtitle; the phone's state
      // line): `1 conflict · 3 waiting`, or the state word when nothing waits.
      line: {
        separator: " · ",
        synced: "synced",
        conflictOne: "conflict",
        conflictOther: "conflicts",
        waiting: "waiting"
      },
      // The one switch row of this slice (Q49 = a: `Ride upload` only; the
      // core, contract and store keep all four).
      switch: {
        rideUpload: "Ride upload"
      },
      queue: {
        label: "Queue",
        empty: "Nothing waiting to upload",
        // A plan-less or free ride has no workout name (`workoutName: null`):
        // the DSN-07 rule prints the em dash, never an invented name.
        noWorkout: "—",
        // The row meta: `<date> · HTTP 429 · next attempt 15:10 · 2 attempts`
        // (the parts shown when the DTO carries them).
        separator: " · ",
        httpPrefix: "HTTP",
        nextAttempt: "next attempt",
        attemptOne: "attempt",
        attemptOther: "attempts"
      },
      // The Q50 = c switch-on prompt (`Upload the N earlier rides?`), built on
      // the one reusable question dialog (ui/src/lib/questionDialog.ts).
      prompt: {
        titlePrefix: "Upload the",
        rideOne: "earlier ride",
        rideOther: "earlier rides",
        body: "They were finished while ride upload was off. Their original start times are kept.",
        upload: "Upload",
        keepLocal: "Keep local"
      },
      // The credential surface inside the sync screen (UI-38, SYNC-09,
      // Q41 = a, `DSN-07 · Credential rejected`: `HTTP 401`, the bare mask `••••`,
      // state `Paused`, `Replace key` / `Turn sync off`).
      credential: {
        // The trigger line on the screen: its label and the masked / empty /
        // rejected value. The action is `Save key` when no key is saved and
        // `Replace key` otherwise.
        label: "API key",
        empty: "No key saved",
        mask: "••••",
        // The dialog: title, the purpose line, the one masked password field.
        title: "API key",
        purpose:
          "StatsBiker sends your finished rides to Intervals.icu with this key. It is kept in the system keystore and never shown again.",
        fieldLabel: "API key",
        placeholder: "Intervals.icu API key",
        saveKey: "Save key",
        replaceKey: "Replace key",
        turnSyncOff: "Turn sync off",
        // The rejected state: the DTO's state word is `rejected`; the
        // `DSN-07 · Credential rejected` frame prints HTTP 401 and Paused.
        rejectedHttp: "HTTP 401",
        rejectedPaused: "Paused",
        rejectedBody:
          "Intervals.icu rejected the saved key. Replace it, or turn ride upload off.",
        // An empty field sends nothing; the core's own refusal for a key
        // shorter than four characters is `the API key is too short …`.
        required: "Enter the API key",
        // Q41 = a: with no OS keystore the key is not saved — no plain-text
        // fallback. The refusal comes from the core (`secret store
        // unavailable`); the screen states it and keeps the entry form.
        noKeystore:
          "This key cannot be saved here: no system keystore is available. The key is not kept, and sync will ask for it again.",
        // Strava (#455): every provider owns its line, its dialog copy and its
        // action words. Strava connects with a manually entered OAuth access
        // token (Operator decision 2026-12-27: no browser OAuth login).
        strava: {
          label: "OAuth access token",
          title: "Strava access token",
          purpose:
            "StatsBiker sends your finished rides to Strava with this access token. It is kept in the system keystore and never shown again.",
          fieldLabel: "Access token",
          placeholder: "Strava access token",
          saveKey: "Save token",
          replaceKey: "Replace token",
          required: "Enter the access token",
          rejectedBody:
            "Strava rejected the saved access token. Replace it, or disconnect Strava."
        },
        // Garmin Connect (#455): a Personal API key feeds the pull-only
        // import — there is no upload switch, so its dialog offers no
        // `Turn sync off`.
        garmin: {
          label: "Personal API key",
          title: "Garmin personal API key",
          purpose:
            "StatsBiker imports your Garmin Connect activities with this personal API key. It is kept in the system keystore and never shown again.",
          fieldLabel: "Personal API key",
          placeholder: "Garmin Connect personal API key",
          saveKey: "Save key",
          replaceKey: "Replace key",
          required: "Enter the personal API key",
          rejectedBody:
            "Garmin Connect rejected the saved key. Replace it, or disconnect Garmin Connect."
        }
      },
      // The cluster link state (SYNC-16, CLU-23; operator decisions
      // 2026-12-29): a device that does not hold the Intervals.icu key reads
      // the link read-only as `Connected through cluster · <Device name>`
      // with `Connect on this device` underneath; the takeover asks for the
      // key on this device and states that it drops the connection on the
      // owner device. The device name is joined in `Sync.ts` (no placeholders
      // in the catalogue).
      link: {
        throughCluster: "Connected through cluster",
        hintLead: "The Intervals.icu key stays on",
        hintTail:
          "Key entry and disconnect are disabled here until you connect on this device.",
        connectHere: "Connect on this device",
        connecting: "Connecting…",
        takeoverTitle: "Connect on this device",
        takeoverLead:
          "Enter the Intervals.icu API key to take the link over. This drops the connection on"
      },
      // The conflict sheet (UI-40, SYNC-05, `DSN-07 · Conflict — phone`): the
      // reason word, the differing fields (field / on this device / at
      // Intervals.icu), the audit-log consequence line and the three choices.
      conflict: {
        title: "Sync conflict",
        reasonEdited: "The copy at Intervals.icu was edited",
        reasonMissing: "The ride at Intervals.icu is missing",
        reasonOther: "The copy at Intervals.icu differs",
        columnField: "FIELD",
        columnLocal: "ON THIS DEVICE",
        columnRemote: "AT INTERVALS.ICU",
        noValue: "—",
        emptyFields: "No differing fields are recorded.",
        missingNote: "Only a repair uploads the ride again from the local copy.",
        consequence: "The choice is written to the audit log.",
        keepLocal: "Keep local",
        keepRemote: "Keep remote",
        detach: "Detach — keep the ride local, stop syncing it",
        closeLabel: "Close"
      },
      // The upload-failed retry-and-repair sheet (UI-40, SYNC-06, SYNC-08,
      // `DSN-07 · Upload failed — retry and repair — phone`).
      failed: {
        title: "Upload failed",
        httpPrefix: "HTTP",
        separator: " · ",
        nextAttempt: "next attempt",
        inWait: "in",
        unitHours: "h",
        unitMinutes: "min",
        unitSeconds: "s",
        noAttempt: "no automatic attempt",
        attempts: "Attempts",
        waitingOne: "ride waiting",
        waitingOther: "rides waiting",
        retryNow: "Retry now",
        repair: "Repair",
        footnote:
          "Repair re-uploads the ride from the local copy and resets the backoff.",
        closeLabel: "Close"
      },
      // The Disconnect sheet (UI-41, SYNC-16, Q42 = a, `DSN-07 · Disconnect —
      // queue — phone`): the screen button carries the count (`Disconnect · 2
      // rides unsynced`, DSN-07 decision 5 — the sheet is never the first
      // warning), the sheet states the two counts from `sync_status` and the
      // fate of the data (the master's body sentence, Q42's approved wording:
      // local only, nothing deleted) and offers `Keep connected` (brand) /
      // `Disconnect` (danger).
      disconnect: {
        // The title names the provider the sheet is scoped to (#455):
        // `Disconnect Intervals.icu?` — built from this prefix, the provider's
        // display word and the question mark.
        titlePrefix: "Disconnect",
        title: "Disconnect Intervals.icu?",
        // The screen button: `Disconnect · N rides unsynced` from that
        // provider's queue count, plain `Disconnect` with nothing queued.
        label: "Disconnect",
        unsyncedOne: "ride unsynced",
        unsyncedOther: "rides unsynced",
        // The fate-of-the-data body: `2 rides are not uploaded yet. They stay
        // on this device as local only and upload when the queue runs again.
        // Nothing is deleted.`
        leadOne: "ride is not uploaded yet.",
        leadOther: "rides are not uploaded yet.",
        leadNone: "Nothing is waiting to upload.",
        fateOne: "It stays on this device as local only and uploads when the queue runs again.",
        fateOther: "They stay on this device as local only and upload when the queue runs again.",
        fateNone: "Every ride stays on this device as local only.",
        nothingDeleted: "Nothing is deleted.",
        // The three fact rows of the master (label left, value right): the
        // two counts from `sync_status` and the queue's retry rule.
        pendingLabel: "Rides still pending",
        conflictLabel: "In conflict",
        retryLabel: "Retry pending automatically",
        rowOn: "on",
        // One quiet footnote per provider (#455): what Disconnect removes —
        // only that provider's key/token and its switches; the queue and every
        // ride stay — and that reconnecting needs the key again (Q42 = a,
        // SYNC-16).
        footnote: {
          intervals:
            "Disconnecting removes only the Intervals.icu API key and its switches; the queue and every ride stay. Reconnecting needs the API key again.",
          strava:
            "Disconnecting removes only the Strava access token and its switches; the queue and every ride stay. Reconnecting needs the access token again.",
          garmin:
            "Disconnecting removes only the Garmin Connect personal API key and its switches; the queue and every ride stay. Reconnecting needs the personal API key again."
        },
        keepConnected: "Keep connected",
        confirm: "Disconnect",
        closeLabel: "Close"
      },
      // The queue-row affordance of an actionable row (UI-40): the conflict
      // row's meta ends in `open ›` (DSN-07 2026-12-15), the failed row too.
      queueOpen: "open ›",
      loading: {
        title: "Loading sync status",
        body: "Reading the destination and the queue."
      },
      error: {
        title: "Could not read sync status",
        retry: "Retry"
      },
      // The laptop `Audit log ›` link under the queue (DSN-07 L10 Sync
      // `audit-link` at 264,1060; UI-39) opening the audit log view with the
      // whole log (`sync_audit { rideId: null }`).
      auditLink: "Audit log ›"
    },
    // The audit log view (UI-39, SYNC-07, DSN-07 `Audit log — laptop`): the
    // append-only sync log — time · destination · category · event · result
    // rows, the `manual` actor named distinctly, `Export log` through the
    // native save dialog and the plain-text writer, 40 rows per page with the
    // load-more control (`scroll to load`).
    auditLog: {
      title: "Audit log",
      // The wide content section heading of `DSN-07 · Audit log — laptop`.
      overline: "Audit log",
      // The count line (`412 entries`, from `SyncAuditDto.totalCount`).
      count: {
        entryOne: "entry",
        entryOther: "entries"
      },
      columns: {
        time: "TIME",
        destination: "DESTINATION",
        category: "CATEGORY",
        event: "EVENT",
        result: "RESULT"
      },
      // The core's category words as the screen prints them; an unknown word
      // prints as-is.
      category: {
        metadata: "Metadata",
        plannedWorkouts: "Workout download",
        templateLibrary: "Workout library",
        rideUpload: "Ride upload"
      },
      // The core's event words as the screen prints them; an unknown word
      // prints as-is.
      event: {
        queue: "Queued",
        upload: "Upload",
        auth: "Authentication",
        sameContentHash: "Same content hash",
        repair: "Repair",
        conflict: "Remote check",
        resolve: "Resolve"
      },
      // The core's outcome words as the screen prints them; an unknown word
      // prints as-is.
      outcome: {
        queued: "queued",
        uploaded: "uploaded",
        alreadySynced: "already synced",
        authRejected: "auth rejected",
        rateLimited: "rate limited",
        failed: "failed",
        suppressed: "suppressed",
        remoteEdited: "remote edited",
        remoteMissing: "remote missing",
        keepLocal: "keep local",
        keepRemoteMetadata: "keep remote",
        detach: "detach"
      },
      // The actor word beside the row: `manual` is drawn distinctly (SYNC-07).
      actor: {
        automatic: "automatic",
        manual: "manual"
      },
      http: "HTTP",
      separator: " · ",
      // The 40-row page and the load-more control (`124 more entries`).
      moreOne: "1 more entry",
      moreOther: "more entries",
      export: "Export log",
      exporting: "Exporting…",
      exportRetry: "Retry",
      // The written state: `<file name> · <size> KB · <N> entries` and the
      // full path chosen (`place`).
      writtenPrefix: "Written",
      sizeUnit: "KB",
      empty: {
        whole: "Nothing recorded yet",
        emptyBody: "Every upload attempt and manual action appears here.",
        ride: "No entries for this ride yet"
      },
      loading: {
        title: "Loading the audit log",
        body: "Reading the sync audit rows."
      },
      error: {
        title: "Could not read the audit log",
        retry: "Retry"
      }
    },
    // 09 Diagnostics (UI-45, v0.4 implementation plan order 39; PLT-10,
    // PLT-12, DSN-09 `Diagnostics — phone` / `— laptop`). Copy of the one
    // screen with sections, one catalogue group for both compositions.
    diagnostics: {
      title: "Diagnostics",
      loading: {
        title: "Loading diagnostics",
        body: "Reading the build, storage, capabilities and logs."
      },
      error: {
        title: "Could not read the diagnostics",
        retry: "Retry"
      },
      // The section labels (SectionLabel renders them uppercase).
      sections: {
        build: "Build & storage",
        capabilities: "Capabilities",
        logs: "Logs",
        export: "Export",
        leaves: "What leaves",
        preview: "Report preview"
      },
      rows: {
        version: "Build version",
        schema: "Schema version",
        database: "Database",
        free: "Free space",
        library: "Library"
      },
      unknown: "Unknown",
      bytes: {
        kb: "KB",
        mb: "MB",
        gb: "GB"
      },
      counts: {
        rideOne: "ride",
        rideOther: "rides",
        templateOne: "template",
        templateOther: "templates"
      },
      // The capability matrix (PLT-12, DSN-09 decision 4): the row words and
      // the state words, each row a dot AND one of these words.
      capability: {
        label: {
          ble: "BLE",
          ant: "ANT+",
          backgroundRecording: "Background recording",
          notifications: "Notifications",
          // The cluster LAN discovery permission (PLT-12, issue issue 494).
          localNetwork: "Local network"
        },
        state: {
          available: "Available",
          notOnThisDevice: "Not on this device",
          allowed: "Allowed",
          denied: "Denied",
          notAsked: "Not asked"
        }
      },
      capabilityNote:
        "What this device reports now. Setup asks for the permissions before the first ride.",
      logs: {
        sync: "Sync",
        syncNotConfigured: "Not configured",
        syncLastSynced: "last synced",
        queuedOne: "1 queued",
        queuedOther: "queued",
        conflictOne: "1 conflict",
        conflictOther: "conflicts",
        connectionLog: "Connection log — last ride",
        errorReports: "Error reports",
        noRide: "No ride logged yet",
        noRideHint:
          "The log begins with the first ride: connect, disconnect, error code, control timeout, setpoint decision.",
        entryOne: "entry",
        entryOther: "entries",
        lastRide: "last ride",
        joined: " · ",
        // Issue 639 (PLT-20, CLU-01): the Diagnostics cluster-log row between
        // the connection-log row and the error-reports row — `<n> entries ·
        // newest <HH:MM>` or the empty sentence.
        clusterLog: "Cluster log",
        clusterLogEmpty: "No cluster events yet",
        newest: "newest"
      },
      // The read-only cluster log of the Diagnostics screen (issue 639,
      // PLT-20, CLU-01): the dialog and its closed event vocabulary. Local
      // only, in memory only — nothing is uploaded.
      clusterLog: {
        dialogTitle: "Cluster log",
        subtitle: "newest first · local only · nothing uploaded",
        close: "Close",
        more: "showing newest",
        of: "of",
        restartNote: "Cleared when the app restarts.",
        emptyHint:
          "Link changes, pairing attempts and sync state changes appear here while the app runs.",
        events: {
          linkRestored: "link restored",
          linkLost: "link lost",
          paired: "paired",
          pairingRefused: "pairing refused",
          unpaired: "unpaired",
          syncState: "sync",
          dialFailed: "dial failed",
          sessionFormed: "session formed",
          sessionAdopted: "session adopted",
          leaderChanged: "leader changed",
          joinRefused: "join refused",
          sessionFault: "session fault",
          pairingStarted: "pairing started",
          pairingCodeRejected: "pairing code rejected",
          sessionQuorum: "session quorum",
          sessionMember: "session member",
          sessionPermit: "session permit"
        },
        // The state words an entry carries (issue 738): the four CLU-23
        // cluster-state words of a `sync` line, the quorum word of a
        // `sessionQuorum`, the membership word of a `sessionMember` and the
        // permit word of a `sessionPermit`.
        states: {
          synced: "synced",
          syncing: "syncing",
          degraded: "degraded",
          error: "error",
          held: "held",
          lost: "lost",
          joined: "joined",
          left: "left",
          granted: "granted",
          renewed: "renewed",
          refused: "refused",
          failed: "failed",
          released: "released"
        },
        // issue 670: one display word per cause word an entry carries in
        // `reason` — the link-lost cause, the link-restored origin, the dial
        // failure, the leader-change basis and the refusal words. A
        // `refused: <refusal word>` cause composes the refusal word here too.
        // Issue 738 adds the sync causes and the permit/refusal details.
        reasons: {
          refused: "refused",
          paired: "paired",
          dial: "dial",
          inbound: "inbound",
          peerClosed: "peer closed",
          readError: "read error",
          frameError: "frame error",
          writeError: "write error",
          keepaliveSilence: "keepalive silence",
          disconnect: "disconnect",
          replaced: "replaced",
          notNearby: "not nearby",
          unreachable: "unreachable",
          tlsError: "tls error",
          helloFailed: "hello failed",
          noReply: "no reply",
          unexpectedFrame: "unexpected frame",
          weightElection: "weight election",
          ownerLossFallback: "owner loss fallback",
          notInTheTrustList: "not in the trust list",
          protocolVersion: "protocol version",
          dataVersion: "data version",
          codeExpired: "code expired",
          codeCancelled: "code cancelled",
          noLink: "no link",
          notConverged: "not converged",
          blocked: "blocked",
          wrongCode: "wrong code",
          noQuorum: "no quorum",
          notPermitted: "not permitted",
          noPermit: "no permit"
        }
      },
      // The report preview lines: the same fact words the plain-text export
      // starts with (DEV-10 parity by construction).
      report: {
        header: "# statsbiker diagnostics report v1",
        build: "build",
        schema: "schema",
        version: "version",
        storage: "storage",
        database: "database",
        free: "free",
        capability: "capability",
        connectionLog: "connection_log",
        sync: "sync",
        separator: " · "
      },
      export: {
        report: "Export report",
        json: "JSON",
        jsonCaption: "Structured; keeps the payload the screen does not show.",
        text: "Plain text",
        textCaption: "The same entries, readable without tooling.",
        exportJson: "Export JSON",
        exportText: "Export text",
        reportTitle: "Export report",
        reportBody: "Both formats carry every entry. Nothing is uploaded.",
        logTitle: "Connection log",
        exporting: "Exporting…",
        writtenPrefix: "Written",
        done: "Done",
        retry: "Retry",
        sizeUnit: "KB",
        leavesNothing: "Nothing is uploaded: the report is written where you choose.",
        leavesJson: "The JSON keeps the payload the screen does not show.",
        previewFoot: "JSON and text carry the same entries."
      }
    },
    // Error reports (PLT-25, DSN-09): the screen that explains a failure
    // without a terminal. One catalogue group for both compositions; product
    // language (NFR-57). The four kinds are the operator's words: Launch,
    // Android crash, Rust panic, Start error.
    errorReports: {
      title: "Error reports",
      loading: {
        title: "Loading error reports",
        body: "Reading what the app left behind on this device."
      },
      error: {
        title: "Could not read the error reports",
        retry: "Retry"
      },
      empty: {
        title: "No error reports",
        body: "Nothing has been recorded on this device yet. A launch, a crash or a failed start leaves a report here."
      },
      kind: {
        launch: "Launch",
        androidCrash: "Android crash",
        rustPanic: "Rust panic",
        startError: "Start error",
        report: "Report"
      },
      unknownTime: "Unknown time",
      listLabel: "Reports",
      detailLabel: "Report text",
      detailHint: "Select a report to read it.",
      actions: {
        copy: "Copy",
        copyFailed: "Could not copy to the clipboard",
        export: "Export",
        exportAll: "Export all",
        exporting: "Exporting…",
        deleteAll: "Delete all",
        retry: "Retry"
      },
      export: {
        writtenPrefix: "Written",
        separator: " · "
      },
      deleteConfirm: {
        title: "Delete all error reports?",
        body: "Every report on this device is removed. This cannot be undone.",
        confirm: "Delete all",
        cancel: "Cancel",
        done: "Error reports deleted"
      }
    },
    // 08 Setup / L06 Setup (UI-47, v0.4 implementation plan order 43; PLT-21,
    // §8.11; Q47 = a — the screen renders only the permission rows the
    // platform raises, none on the Linux laptop). One catalogue group for
    // both compositions. The row purpose lines are the core's (RC-13
    // `SetupPermissionRowDto.purpose`), so only the words the UI owns live
    // here: the row labels, the three state words, the denied consequences
    // and the athlete-value copy.
    setup: {
      title: "Set up StatsBiker",
      // The purpose block (§8.11 "Order"): what the app is about to ask for
      // and what each permission buys on the first ride. Rendered only when
      // the platform actually raises permission rows.
      purpose:
        "What the app asks for before the first ride: the permissions a ride needs, then your FTP and maximum heart rate.",
      continue: "Continue",
      sections: {
        permissions: "Permissions",
        numbers: "Your numbers"
      },
      loading: {
        title: "Loading setup",
        body: "Reading the permissions and your numbers."
      },
      error: {
        title: "Could not read the setup",
        retry: "Retry"
      },
      permission: {
        label: {
          bluetoothScan: "Bluetooth",
          location: "Location",
          notifications: "Notifications",
          backgroundActivity: "Background activity",
          batteryExemption: "Battery optimisation"
        },
        state: {
          granted: "Granted",
          denied: "Denied",
          notAsked: "Not asked"
        },
        // What stops working while the row is denied (PLT-21, §8.11 "a denied
        // row says which feature stops working"): the denied row prints this
        // line in place of the purpose line.
        denied: {
          bluetoothScan: "Off — the trainer, the pedals and the straps cannot be found",
          location: "Off — nearby devices cannot be found",
          notifications:
            "Off — live ride values and the pause stay hidden with the screen off; the ride still records",
          backgroundActivity: "Off — recording stops when the screen locks",
          batteryExemption: "Off — the app can be put to sleep while a ride records"
        },
        // The denied row's two actions: the route into the OS settings screen
        // (UI-51, BE-94 `open_permission_settings`, §8.11 "offers the route
        // into system settings and a retry") and the ask again.
        openSettings: "Open settings",
        retry: "Retry"
      },
      numbers: {
        ftp: "FTP",
        maxHr: "Max heart rate",
        watts: "W",
        bpm: "bpm",
        // WKT-16: the 200 W default stays visible while `ftpIsDefault` (the
        // screen composes `<defaultsTo> <ftpW> W` from the DTO's own value).
        defaultsTo: "defaults to",
        // ANA-12: no default — the contract word while `maxHrBpm` is null
        // (RC-13 `SetupAthleteDto` doc).
        notSet: "not set",
        measured: "measured",
        estimated: "estimated ±10–12 bpm",
        ftpAria: "FTP in watts",
        maxHrAria: "Max heart rate in bpm",
        invalidBpm: "Enter a whole number from 1 to 255 bpm."
      },
      failed: {
        save: "Could not save the setting",
        permission: "Could not ask for the permission",
        settings: "Could not open the settings",
        complete: "Could not finish the setup"
      }
    }
  }
} as const;

export type StringCatalogue = typeof strings;

type LeafPaths<T> = T extends string
  ? never
  : {
      [K in keyof T & string]: T[K] extends string
        ? K
        : `${K}.${LeafPaths<T[K]>}`;
    }[keyof T & string];

export type StringKey = LeafPaths<StringCatalogue>;

/** Resolve a dotted key against the catalogue; an unknown key is a loud error. */
export function t(key: StringKey): string {
  let node: unknown = strings;
  for (const part of key.split(".")) {
    if (typeof node !== "object" || node === null || !(part in node)) {
      throw new Error(`unknown string key: ${key}`);
    }
    node = (node as Record<string, unknown>)[part];
  }
  if (typeof node !== "string") {
    throw new Error(`string key is a group, not a string: ${key}`);
  }
  return node;
}

/** Every leaf key of the catalogue in dotted form (tests, audits). */
export function catalogueKeys(): StringKey[] {
  const keys: string[] = [];
  const walk = (node: unknown, prefix: string): void => {
    if (typeof node === "string") {
      keys.push(prefix);
      return;
    }
    if (typeof node === "object" && node !== null) {
      for (const [name, child] of Object.entries(node)) {
        walk(child, prefix ? `${prefix}.${name}` : name);
      }
    }
  };
  walk(strings, "");
  return keys as StringKey[];
}

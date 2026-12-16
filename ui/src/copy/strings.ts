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
    // The shell's error state (UI-06): shown when the bridge does not answer
    // (no Tauri global and no fixture selected). `retry` is the label of the
    // EmptyState action that re-runs the boot probe.
    error: {
      title: "Could not reach the app shell",
      body: "The desktop bridge did not answer.",
      retry: "Retry"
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
    back: "Back",
    cancel: "Cancel",
    continue: "Continue",
    done: "Done",
    quit: "Quit",
    save: "Save",
    pause: "Pause",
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
    // cmp / empty-state — title, body and the action label of the master. The
    // action slot ships hidden, so actionLabel is the sample a screen passes
    // when it draws the optional action, never a fallback on its own.
    emptyState: {
      title: "Nothing here yet",
      body: "What you add appears here.",
      actionLabel: "Clear filter"
    }
  },
  screens: {
    home: {
      title: "Home",
      startWorkout: "Start workout",
      freeRide: "Free ride"
    },
    chooseWorkout: {
      title: "Choose workout",
      choose: "Choose"
    },
    preRideCheck: {
      title: "Ready to ride",
      go: "GO"
    },
    workout: {
      title: "Workout",
      paused: "Paused",
      endWorkout: "End workout"
    },
    summary: {
      title: "Ride complete",
      done: "Done",
      quit: "Quit"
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

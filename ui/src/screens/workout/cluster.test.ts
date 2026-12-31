// Cluster-Session CS-13: the ride's cluster surfaces — the topbar role/state
// slot, the bottom-bar chips, the cluster notices of the reserved rail and the
// acknowledgement rule of a control pressed on a non-Main (CLU-10, CLU-12,
// CLU-19, PLT-03, NFR-27, NFR-50). The token lint scans this file too: no
// colour literal and no custom-property reference below.

import { afterEach, describe, expect, it, vi } from "vitest";
import clusterMirrorRideFixture from "../../../tests/fixtures/cluster-state-mirror-ride.json";
import { t } from "../../copy/strings";
import type {
  ClusterRideDto,
  ClusterSessionDto,
  ClusterSessionLeaseDto,
  SessionStateDto
} from "../../ipc";
import * as Workout from "../Workout";
import { WORKOUT_ACTIONS } from "../Workout";
import {
  ACK_TIMEOUT_MS,
  chipScore,
  clusterChipLabel,
  clusterChips,
  isNonMainRole,
  isNonMainSession,
  isRecordOnly,
  leadingMemberName,
  notAppliedClusterNotice,
  pendingAcknowledged,
  pendingActionOf,
  pendingControl,
  queuedClusterNotice,
  roleSlotText,
  sameClusterSession,
  sessionClusterNotice
} from "./cluster";
import {
  click,
  fixtureDto,
  flush,
  listenOwn,
  renderWideScreen,
  standingRowOf,
  withLive
} from "../../../tests/workout-test-support";

function lease(over: Partial<ClusterSessionLeaseDto> = {}): ClusterSessionLeaseDto {
  return {
    peripheralId: "tacx-neo-2t",
    name: "Tacx NEO 2T",
    kind: "trainer",
    ownerDeviceId: "dev-l",
    ownerDeviceName: "LP-XPS 15",
    capability: "control",
    score: 3,
    rssiDbm: -52,
    rttP95Ms: 18,
    lossPermille: 2,
    activePermit: null,
    state: "permit",
    viaDeviceId: null,
    viaDeviceName: null,
    receivedAgeMs: null,
    ...over
  };
}

function session(over: Partial<ClusterSessionDto> = {}): ClusterSessionDto {
  return {
    sessionId: "b41c0d5e6f7a8b9c0d1e2f3a4b5c6d7e",
    rideId: "ride-2026-12-30-01",
    ride: null,
    role: "main",
    fence: 7,
    quorum: { members: 2, quorum: 1, held: true, pair: true },
    members: [
      {
        deviceId: "dev-l",
        name: "LP-XPS 15",
        platform: "laptop",
        role: "main",
        presence: "current",
        transport: "wired",
        owns: ["trainer"],
        displayOnly: false
      },
      {
        deviceId: "dev-p",
        name: "Pixel 8",
        platform: "phone",
        role: "mirrored",
        presence: "current",
        transport: "wifi",
        owns: ["heart_rate"],
        displayOnly: false
      }
    ],
    leases: [lease()],
    reconnecting: false,
    recordOnly: false,
    known: [],
    notice: null,
    ...over
  };
}

/** The mirrored side of the operator's scenario: the phone rides under the laptop's Main. */
function mirroredSession(over: Partial<ClusterSessionDto> = {}): ClusterSessionDto {
  return session({
    role: "mirrored",
    leases: [
      lease({
        peripheralId: "hrm-1",
        name: "HRM",
        kind: "heart_rate",
        ownerDeviceId: "dev-l",
        ownerDeviceName: "LP-XPS 15",
        capability: "read",
        score: 2,
        viaDeviceId: "dev-l",
        viaDeviceName: "LP-XPS 15"
      })
    ],
    ...over
  });
}

const originalWidth = window.innerWidth;

afterEach(() => {
  document.body.replaceChildren();
  (window as unknown as { innerWidth: number }).innerWidth = originalWidth;
  Workout.unmount();
  vi.useRealTimers();
});

describe("CS-13 — the topbar role/state slot words", () => {
  it("reads the five CS-13 states from the session block", () => {
    expect(roleSlotText(null)).toBe("");
    expect(roleSlotText(undefined)).toBe("");
    expect(roleSlotText(session())).toBe("Main");
    expect(roleSlotText(session({ role: "mirrored" }))).toBe("Mirrored · LP-XPS 15 leads");
    expect(
      roleSlotText(session({ quorum: { members: 2, quorum: 1, held: false, pair: true } }))
    ).toBe("Main · no write");
    expect(roleSlotText(session({ recordOnly: true }))).toBe("Record only");
    expect(roleSlotText(session({ reconnecting: true }))).toBe("reconnecting cluster");
  });

  it("names the remaining contract roles and falls back for an unknown word", () => {
    // The two remaining contract roles reuse the Cluster screen's words
    // (CS-12): both surfaces name a role the same way.
    expect(roleSlotText(session({ role: "joining" }))).toBe("joining");
    expect(roleSlotText(session({ role: "lost" }))).toBe("lost");
    expect(roleSlotText(session({ role: "displayOnly" }))).toBe("display only");
    expect(roleSlotText(session({ role: "observer" }))).toBe("observer");
    // A Mirrored session whose table names no Main reads the short word.
    expect(
      roleSlotText(
        session({
          role: "mirrored",
          members: session().members.filter((member) => member.role !== "main")
        })
      )
    ).toBe("Mirrored");
  });

  it("tells a non-Main session from the leading one", () => {
    expect(isNonMainRole("mirrored")).toBe(true);
    expect(isNonMainRole("joining")).toBe(true);
    expect(isNonMainRole("lost")).toBe(true);
    expect(isNonMainRole("displayOnly")).toBe(true);
    expect(isNonMainRole("main")).toBe(false);
    expect(isNonMainRole(null)).toBe(false);
    expect(isNonMainRole(undefined)).toBe(false);
    expect(isNonMainSession(null)).toBe(false);
    expect(isNonMainSession(session())).toBe(false);
    expect(isNonMainSession(mirroredSession())).toBe(true);
  });

  it("reads record-only from the DTO and the lead name from the member table", () => {
    expect(isRecordOnly(null)).toBe(false);
    expect(isRecordOnly(session())).toBe(false);
    expect(isRecordOnly(session({ recordOnly: true }))).toBe(true);
    expect(leadingMemberName(null)).toBe("");
    expect(leadingMemberName(session())).toBe("LP-XPS 15");
    expect(leadingMemberName(mirroredSession())).toBe("LP-XPS 15");
    expect(
      leadingMemberName(
        session({
          members: session().members.filter((member) => member.role !== "main")
        })
      )
    ).toBe("");
  });

  it("names the ride host as the leading member over the Raft Main (issue 695)", () => {
    // The host (LP-XPS 15) drives the trainer; the Raft Main is the phone here.
    const members = [
      { ...session().members[1]!, role: "main" },
      { ...session().members[0]!, role: "mirrored" }
    ];
    const ride = (
      structuredClone(clusterMirrorRideFixture) as { session: { ride: ClusterRideDto | null } }
    ).session.ride;
    if (ride === null) throw new Error("mirror-ride fixture has no ride");
    const hosted = mirroredSession({ members, ride: { ...ride, hostDeviceId: "dev-l" } });
    expect(leadingMemberName(hosted)).toBe("LP-XPS 15");
    expect(roleSlotText(hosted)).toBe("Mirrored · LP-XPS 15 leads");
    // A host id the membership table does not name falls back to the Main.
    const orphan = mirroredSession({
      members,
      ride: { ...ride, hostDeviceId: "dev-x" }
    });
    expect(leadingMemberName(orphan)).toBe("Pixel 8");
  });

  it("treats two deep-equal session blocks as unchanged (no re-render at 1 Hz)", () => {
    const first = session();
    expect(sameClusterSession(first, first)).toBe(true);
    expect(sameClusterSession(first, session())).toBe(true);
    expect(sameClusterSession(null, null)).toBe(true);
    expect(sameClusterSession(first, null)).toBe(false);
    expect(sameClusterSession(null, first)).toBe(false);
    expect(sameClusterSession(first, session({ role: "mirrored" }))).toBe(false);
  });
});

describe("CS-13 — the bottom-bar chips", () => {
  it("builds one chip per live peripheral with score, capability word and proxy path", () => {
    expect(clusterChips(null)).toEqual([]);
    const chips = clusterChips(
      session({
        leases: [
          lease(),
          lease({
            peripheralId: "hrm-1",
            name: "HRM",
            kind: "heart_rate",
            capability: "read",
            score: 2,
            viaDeviceName: "Pixel 8"
          }),
          lease({ peripheralId: "pm-1", kind: "power", name: "Assioma", capability: "read", score: 1 }),
          lease({ peripheralId: "lost-1", kind: "cadence", name: "Gone", state: "lost" })
        ]
      })
    );
    expect(chips).toEqual([
      {
        key: "tacx-neo-2t",
        label: "Trainer · Tacx NEO 2T · control",
        score: 3,
        via: ""
      },
      {
        key: "hrm-1",
        label: "Heart rate · HRM · read",
        score: 2,
        via: " · via Pixel 8"
      },
      {
        key: "pm-1",
        label: "Power · Assioma · read",
        score: 1,
        via: ""
      }
    ]);
  });

  it("keeps an unknown kind word, clamps the score and trims the proxy name", () => {
    expect(clusterChipLabel(lease({ kind: "cadence", name: "Cadence", capability: "read" }))).toBe(
      "Cadence · Cadence · read"
    );
    expect(clusterChipLabel(lease({ kind: "speed", name: "", capability: "" }))).toBe("Speed");
    expect(clusterChipLabel(lease({ kind: "mystery", name: "M", capability: "own" }))).toBe(
      "mystery · M · own"
    );
    expect(
      clusterChipLabel(
        lease({
          kind: undefined as unknown as string,
          name: undefined as unknown as string,
          capability: undefined as unknown as string
        })
      )
    ).toBe("");
    expect(chipScore(3)).toBe(3);
    expect(chipScore(0)).toBe(1);
    expect(chipScore(9)).toBe(3);
    expect(chipScore(2.6)).toBe(3);
    expect(chipScore(Number.NaN)).toBe(1);
    expect(chipScore("2")).toBe(1);
    const [chip] = clusterChips(
      session({ leases: [lease({ viaDeviceId: "dev-p", viaDeviceName: "  Pixel 8  " })] })
    );
    expect(chip?.via).toBe(" · via Pixel 8");
    const [plain] = clusterChips(
      session({ leases: [lease({ viaDeviceName: 7 as unknown as string })] })
    );
    expect(plain?.via).toBe("");
  });
});

describe("CS-13 — the cluster notices", () => {
  it("maps every session notice kind to the Cluster screen's one-line copy and its severity to a tone", () => {
    const kinds: Array<[string, string, string]> = [
      ["role_change", "info", "Role changed · a new Main holds the session"],
      ["link_step", "warning", "A peripheral link stepped down"],
      ["quorum_loss", "warning", "No quorum · writing stopped, recording continues"],
      ["quorum_restored", "info", "Quorum restored · writes resumed"],
      ["controller_change", "info", "Controller changed · a peripheral has a new controller"],
      ["peripheral_lost", "warning", "Peripheral lost · no samples"],
      ["claim_conflict", "warning", "Claim conflict · one peripheral, two claimants"],
      ["no_eligible_main", "warning", "No eligible Main · every link is marginal"],
      ["pairing_request", "info", "Pairing request · a device wants to pair"],
      ["record_only", "warning", "No trainer · record only"]
    ];
    for (const [kind, severity, label] of kinds) {
      const notice = sessionClusterNotice(
        session({ notice: { kind, severity, atMs: 1_800 } })
      );
      expect(notice?.key).toBe(`${kind}@1800`);
      expect(notice?.label).toBe(label);
      expect(notice?.tone).toBe(severity === "warning" ? "warning" : "info");
      expect(notice?.action).toBe("");
      // CLU-12 / DSN-10: one line, the cause hidden.
      expect(notice?.cause).toBe("");
    }
  });

  it("prints an unknown kind as-is and reads null without a notice", () => {
    expect(sessionClusterNotice(null)).toBeNull();
    expect(sessionClusterNotice(session())).toBeNull();
    const unknown = sessionClusterNotice(
      session({ notice: { kind: "something_new", severity: "info", atMs: 5 } })
    );
    expect(unknown?.label).toBe("something_new");
    expect(unknown?.tone).toBe("info");
  });

  it("offers the one quiet `not applied` notice with a local dismiss action", () => {
    const notice = notAppliedClusterNotice();
    expect(notice.key).toBe("not-applied");
    expect(notice.tone).toBe("info");
    expect(notice.label).toBe("Not applied");
    expect(notice.action).toBe(WORKOUT_ACTIONS.dismissClusterNotice);
  });

  it("queues the local notice ahead of the session notice", () => {
    const local = notAppliedClusterNotice();
    const remote = sessionClusterNotice(session({ notice: { kind: "role_change", severity: "info", atMs: 9 } }));
    expect(queuedClusterNotice(session(), local)).toBe(local);
    expect(queuedClusterNotice(session({ notice: { kind: "role_change", severity: "info", atMs: 9 } }), null)).toEqual(
      remote
    );
    expect(queuedClusterNotice(null, null)).toBeNull();
  });
});

describe("CS-13 — the acknowledgement rule of a non-Main control (PLT-03)", () => {
  const dto: SessionStateDto = {
    ...fixtureDto(),
    scalePercent: 100,
    targetW: 203,
    paused: false,
    blockIndex: 2
  };
  const changed = (over: Partial<SessionStateDto>): SessionStateDto => ({ ...dto, ...over });

  it("names the pending control of every control action", () => {
    expect(pendingActionOf("pause")).toBe("pause");
    expect(pendingActionOf("resume")).toBe("resume");
    expect(pendingActionOf("next")).toBe("next");
    expect(pendingActionOf("next_block")).toBe("next");
    expect(pendingActionOf("scaleUp")).toBe("scale");
    expect(pendingActionOf("scaleDown")).toBe("scale");
    expect(pendingActionOf("step_scale")).toBe("scale");
    expect(pendingActionOf("freeTargetUp")).toBe("target");
    expect(pendingActionOf("set_free_target")).toBe("target");
    expect(pendingActionOf("resistanceUp")).toBe("gear");
    expect(pendingActionOf("set_gear")).toBe("gear");
    expect(pendingActionOf("mode")).toBe("mode");
    expect(pendingActionOf("sim")).toBe("mode");
    expect(pendingActionOf("set_control_mode")).toBe("mode");
    expect(pendingActionOf("end")).toBeNull();
    expect(pendingActionOf(7)).toBeNull();
  });

  it("builds the pending expectations from the press and the current state", () => {
    expect(pendingControl("pause", {}, dto, 10)?.action).toBe("pause");
    expect(pendingControl("pause", {}, dto, 10)?.atMs).toBe(10);
    expect(pendingControl("resume", {}, dto, 10)?.action).toBe("resume");
    expect(pendingControl("next", {}, dto, 10)?.blockIndex).toBe(2);
    expect(pendingControl("next", {}, null, 10)).toBeNull();
    expect(pendingControl("end", {}, dto, 10)).toBeNull();

    expect(pendingControl("scaleUp", { scaleDelta: 1 }, dto, 10)?.scalePercent).toBe(101);
    expect(pendingControl("scaleUp", { scaleDelta: 500 }, dto, 10)?.scalePercent).toBe(200);
    expect(pendingControl("scaleDown", { scaleDelta: -500 }, dto, 10)?.scalePercent).toBe(50);
    expect(pendingControl("scaleUp", {}, dto, 10)).toBeNull();
    expect(pendingControl("scaleUp", { scaleDelta: Number.NaN }, dto, 10)).toBeNull();
    expect(pendingControl("scaleUp", { scaleDelta: "1" as unknown as number }, dto, 10)).toBeNull();
    expect(pendingControl("scaleUp", { scaleDelta: 1 }, null, 10)).toBeNull();

    expect(pendingControl("freeTargetUp", { targetW: 240 }, dto, 10)?.targetW).toBe(240);
    expect(pendingControl("freeTargetUp", { targetW: null }, dto, 10)).toBeNull();
    expect(pendingControl("resistanceUp", { gear: 4 }, dto, 10)?.gear).toBe(4);
    expect(pendingControl("resistanceUp", { gear: null }, dto, 10)).toBeNull();
    expect(pendingControl("set_control_mode", { mode: "sim" }, dto, 10)?.mode).toBe("sim");
    expect(pendingControl("set_control_mode", { mode: null }, dto, 10)).toBeNull();
  });

  it("acknowledges only when the polled state shows what the press asked for", () => {
    expect(pendingAcknowledged(pendingControl("pause", {}, dto, 0)!, null)).toBe(false);
    const paused = pendingControl("pause", {}, dto, 0)!;
    expect(pendingAcknowledged(paused, changed({ paused: true }))).toBe(true);
    expect(pendingAcknowledged(paused, changed({ paused: false }))).toBe(false);

    const resumed = pendingControl("resume", {}, dto, 0)!;
    expect(pendingAcknowledged(resumed, changed({ paused: false }))).toBe(true);
    expect(pendingAcknowledged(resumed, changed({ paused: true }))).toBe(false);

    const next = pendingControl("next", {}, dto, 0)!;
    expect(pendingAcknowledged(next, changed({ blockIndex: 2 }))).toBe(false);
    expect(pendingAcknowledged(next, changed({ blockIndex: 3 }))).toBe(true);

    const scale = pendingControl("scaleUp", { scaleDelta: 1 }, dto, 0)!;
    expect(pendingAcknowledged(scale, changed({ scalePercent: 100 }))).toBe(false);
    expect(pendingAcknowledged(scale, changed({ scalePercent: 101 }))).toBe(true);

    const target = pendingControl("freeTargetUp", { targetW: 240 }, dto, 0)!;
    expect(pendingAcknowledged(target, changed({ targetW: 203 }))).toBe(false);
    expect(pendingAcknowledged(target, changed({ targetW: 240 }))).toBe(true);

    const gear = pendingControl("resistanceUp", { gear: 4 }, dto, 0)!;
    expect(pendingAcknowledged(gear, dto)).toBe(false);
    expect(pendingAcknowledged(gear, changed({ live: { ...dto.live!, gearLevel: 4 } }))).toBe(true);

    const mode = pendingControl("set_control_mode", { mode: "sim" }, dto, 0)!;
    expect(pendingAcknowledged(mode, changed({ controlMode: "erg", enforcing: true }))).toBe(false);
    expect(pendingAcknowledged(mode, changed({ controlMode: "sim", enforcing: false }))).toBe(true);
  });
});

describe("CS-13 — the wide ride surfaces in the DOM", () => {
  it("shows the role slot and the chips from the session and hides both without one", async () => {
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    const screen = await renderWideScreen(fixtureDto());
    const slot = screen.querySelector<HTMLElement>(".sb-screen-workout__role");
    const chips = screen.querySelector<HTMLElement>(".sb-screen-workout__chips");
    // A standalone ride shows no cluster chrome.
    expect(slot?.hidden).toBe(true);
    expect(slot?.textContent).toBe("");
    expect(chips?.hidden).toBe(true);
    expect(screen.getAttribute("data-cluster-role")).toBe("");

    screen.clusterSession = session();
    await flush();
    expect(slot?.hidden).toBe(false);
    expect(slot?.textContent).toBe("Main");
    expect(screen.getAttribute("data-cluster-role")).toBe("main");
    expect(chips?.hidden).toBe(false);
    const chip = chips?.querySelector<HTMLElement>(".sb-screen-workout__chip");
    expect(chip?.dataset.chip).toBe("tacx-neo-2t");
    const label = chip?.querySelector("sb-device-chip");
    expect(label?.getAttribute("label")).toBe("Trainer · Tacx NEO 2T · control");
    const score = chip?.querySelector<HTMLElement>(".sb-link-bars");
    expect(score?.getAttribute("aria-label")).toBe(
      `${t("screens.cluster.session.scoreLabel")} 3 ${t("screens.cluster.session.scoreOutOf")}`
    );
    expect(
      [...(score?.querySelectorAll<HTMLElement>(".sb-link-bar") ?? [])].map(
        (bar) => bar.dataset.lit
      )
    ).toEqual(["true", "true", "true"]);

    screen.clusterSession = mirroredSession();
    await flush();
    expect(slot?.textContent).toBe("Mirrored · LP-XPS 15 leads");
    const proxied = chips?.querySelector<HTMLElement>(".sb-screen-workout__chip");
    expect(proxied?.querySelector("sb-device-chip")?.getAttribute("label")).toBe(
      "Heart rate · HRM · read"
    );
    expect(proxied?.querySelector(".sb-screen-workout__chip-via")?.textContent).toBe(
      " · via LP-XPS 15"
    );
    expect(
      [...(proxied?.querySelectorAll<HTMLElement>(".sb-link-bar") ?? [])].map(
        (bar) => bar.dataset.lit
      )
    ).toEqual(["true", "true", "false"]);

    screen.clusterSession = null;
    await flush();
    expect(slot?.hidden).toBe(true);
    expect(chips?.hidden).toBe(true);
  });

  it("shows the session notice in the reserved rail and queues it behind an open ERG notice", async () => {
    (window as unknown as { innerWidth: number }).innerWidth = 1440;
    const erg = {
      id: "n1",
      phase: "work",
      title: "ERG target not taken",
      body: "The trainer took 203 W but power did not follow.",
      actionability: "actionable",
      actions: ["pause", "sim"],
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_258_000,
      standing: false,
      state: "raised"
    };
    const screen = await renderWideScreen(withLive({ notices: [erg] }));
    const rail = (): HTMLElement =>
      screen.querySelector<HTMLElement>(".sb-screen-workout__rail-notice") as HTMLElement;
    expect(rail().hidden).toBe(false);
    expect(rail().querySelector(".sb-notice__label")?.textContent).toBe("ERG target not taken");

    // A cluster notice queues behind the open ERG notice — it does not
    // replace it.
    screen.clusterSession = session({
      notice: { kind: "quorum_loss", severity: "warning", atMs: 1_000 }
    });
    await flush();
    expect(rail().querySelector(".sb-notice__label")?.textContent).toBe("ERG target not taken");

    // With the ERG notice resolved the cluster notice takes the rail.
    screen.dto = withLive({ notices: [{ ...erg, state: "resolved" }] });
    await flush();
    expect(rail().hidden).toBe(false);
    expect(rail().querySelector(".sb-notice__label")?.textContent).toBe(
      "No quorum · writing stopped, recording continues"
    );
    // A cluster notice is read-only status: the row emits the inert
    // `clusterNotice` word and the Pause / Sim slots stay hidden.
    expect(rail().getAttribute("action")).toBe(WORKOUT_ACTIONS.clusterNotice);
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(true);
    // Tapping it never reopens an announcement or reaches the shell.
    const own = listenOwn(screen);
    click(rail().querySelector(".sb-notice__button"));
    await flush();
    expect(own).toEqual([]);
  });
});

describe("CS-13 — the acknowledgement rule in the DOM", () => {
  it("shows the pending ring on the pressed control until the DTO acknowledges it", async () => {
    const screen = await renderWideScreen(fixtureDto());
    screen.clusterSession = mirroredSession();
    await flush();

    expect(screen.beginPending("scaleUp", { scaleDelta: 1 })).toBe(true);
    await flush();
    expect(screen.getAttribute("data-pending")).toBe("scale");
    expect(screen.pending?.scalePercent).toBe(101);
    const ring = screen.querySelector<HTMLElement>(".sb-screen-workout__scale .sb-screen-workout__pending");
    expect(ring).not.toBeNull();
    expect(ring?.getAttribute("role")).toBe("status");
    expect(ring?.querySelector(".sb-screen-workout__pending-word")?.textContent).toBe("Applying…");
    expect(ring?.querySelector(".sb-screen-workout__pending-ring")).not.toBeNull();

    // The Main's answer arrives in the polled DTO: the ring clears.
    screen.dto = { ...fixtureDto(), scalePercent: 101 };
    await flush();
    expect(screen.pending).toBeNull();
    expect(screen.getAttribute("data-pending")).toBe("");
    expect(screen.querySelector(".sb-screen-workout__pending")).toBeNull();
  });

  it("rings the pressed bar slot, the free stepper and the mode switch", async () => {
    const screen = await renderWideScreen(fixtureDto());
    screen.clusterSession = mirroredSession();
    await flush();

    expect(screen.beginPending("pause", {})).toBe(true);
    await flush();
    expect(
      screen.querySelector(".sb-bottom-bar-two-action__slot-primary .sb-screen-workout__pending")
    ).not.toBeNull();

    expect(screen.beginPending("next", {})).toBe(true);
    await flush();
    expect(
      screen.querySelector(".sb-bottom-bar-two-action__slot-secondary .sb-screen-workout__pending")
    ).not.toBeNull();

    expect(screen.beginPending("set_control_mode", { mode: "sim" })).toBe(true);
    await flush();
    expect(
      screen.querySelector(".sb-screen-workout__mode .sb-screen-workout__pending")
    ).not.toBeNull();

    // A press that names no state to wait for leaves the screen alone.
    expect(screen.beginPending("end", {})).toBe(false);
  });

  it("stops the ring after ~5 s with one quiet `not applied` notice and the screen unchanged", async () => {
    vi.useFakeTimers();
    const screen = await renderWideScreen(fixtureDto());
    screen.clusterSession = mirroredSession();
    await flush();
    const scaleBefore = screen.querySelector(".sb-scale-stepper__value")?.textContent;
    const paused = screen.dto?.paused;

    expect(screen.beginPending("pause", {})).toBe(true);
    await flush();
    expect(screen.querySelector(".sb-screen-workout__pending")).not.toBeNull();
    await vi.advanceTimersByTimeAsync(ACK_TIMEOUT_MS - 1);
    await flush();
    expect(screen.querySelector(".sb-screen-workout__pending")).not.toBeNull();

    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(screen.pending).toBeNull();
    expect(screen.querySelector(".sb-screen-workout__pending")).toBeNull();
    // Nothing was applied optimistically.
    expect(screen.dto?.paused).toBe(paused);
    expect(screen.querySelector(".sb-scale-stepper__value")?.textContent).toBe(scaleBefore);

    const rail = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-notice");
    expect(rail?.hidden).toBe(false);
    expect(rail?.querySelector(".sb-notice__label")?.textContent).toBe("Not applied");
    expect(rail?.querySelector(".sb-notice__cause")?.textContent).toBe(
      "no acknowledgement from the Main · the screen stays as it was"
    );

    // A tap on the row dismisses the local notice without asking the core.
    const buttons = [...(rail?.querySelectorAll<HTMLButtonElement>(".sb-notice__button") ?? [])];
    click(buttons[0] ?? null);
    await flush();
    expect(rail?.hidden).toBe(true);
  });

  it("shows the quiet notice in the phone's reserved row, even behind a standing notice only after it clears", async () => {
    vi.useFakeTimers();
    const screen = document.createElement("sb-screen-workout") as Workout.ScreenWorkout;
    document.body.appendChild(screen);
    screen.dto = fixtureDto();
    await flush();
    screen.clusterSession = mirroredSession();
    await flush();

    expect(screen.beginPending("pause", {})).toBe(true);
    await flush();
    expect(
      screen.querySelector(".sb-screen-workout__actions .sb-screen-workout__pending")
    ).not.toBeNull();
    await vi.advanceTimersByTimeAsync(ACK_TIMEOUT_MS);
    await flush();
    const row = standingRowOf(screen);
    expect(row?.querySelector(".sb-notice__label")?.textContent).toBe("Not applied");
    expect(row?.getAttribute("action")).toBe(WORKOUT_ACTIONS.dismissClusterNotice);
    const buttons = [...(row?.querySelectorAll<HTMLButtonElement>(".sb-notice__button") ?? [])];
    click(buttons[0] ?? null);
    await flush();
    expect(standingRowOf(screen)?.querySelector(".sb-notice__label")?.textContent).not.toBe(
      "Not applied"
    );
  });

  it("drops a pending press when the role moves back to the Main and cancels on unmount", async () => {
    const screen = await renderWideScreen(fixtureDto());
    screen.clusterSession = mirroredSession();
    await flush();
    expect(screen.beginPending("pause", {})).toBe(true);
    await flush();
    expect(screen.pending).not.toBeNull();

    // The cluster healed itself: this member leads now, so the wait is off.
    screen.clusterSession = session();
    await flush();
    expect(screen.pending).toBeNull();
    expect(screen.querySelector(".sb-screen-workout__pending")).toBeNull();

    expect(screen.beginPending("pause", {})).toBe(true);
    screen.cancelPending();
    expect(screen.pending).toBeNull();
    // Dismissing when no quiet notice stands is a no-op.
    expect(screen.dismissClusterNotice()).toBeUndefined();
  });

  it("holds a pending press without a rendered control and drops the ring when none exists", async () => {
    // A screen that never rendered its parts (no DTO yet): the wait is kept,
    // no ring is attached, nothing throws.
    const screen = document.createElement("sb-screen-workout") as Workout.ScreenWorkout;
    screen.clusterSession = mirroredSession();
    expect(screen.beginPending("pause", {})).toBe(true);
    expect(screen.pending?.action).toBe("pause");
    await flush();
    expect(screen.querySelector(".sb-screen-workout__pending")).toBeNull();
    screen.cancelPending();
  });
});

describe("CS-13 — the screen module helpers the shell calls", () => {
  it("forwards the 1 Hz session read to the mounted screen and guards an empty mount", async () => {
    // No mounted screen: the read is dropped, never thrown.
    expect(Workout.isNonMainCluster()).toBe(false);
    expect(Workout.beginPending("pause", {})).toBe(false);
    Workout.updateCluster({ role: "mirrored" });

    const screen = document.createElement("sb-screen-workout") as Workout.ScreenWorkout;
    document.body.appendChild(screen);
    screen.dto = fixtureDto();
    await flush();
    // The module-level `active` reference is only set by `mount`; the
    // shell-facing helpers answer from the mounted workout.
    expect(Workout.updateCluster(undefined)).toBeUndefined();
    expect(screen.clusterSession).toBeNull();
  });

  it("sets the session from the shell's read on the mounted workout", async () => {
    const root = document.createElement("div");
    document.body.appendChild(root);
    await Workout.mount(root, {
      route: "workout",
      wide: false,
      navigate: () => undefined,
      setHeader: () => undefined,
      setHeaderLink: () => undefined
    } as unknown as Parameters<typeof Workout.mount>[1]);
    await flush();
    // The mount seeds the session screen from its own read; no cluster
    // surfaces without a session block.
    const mounted = root.querySelector("sb-screen-workout") as Workout.ScreenWorkout | null;
    expect(mounted).not.toBeNull();
    expect(Workout.isNonMainCluster()).toBe(false);
    Workout.updateCluster(mirroredSession());
    await flush();
    expect(mounted?.clusterSession?.role).toBe("mirrored");
    expect(Workout.isNonMainCluster()).toBe(true);
    expect(Workout.beginPending("pause", {})).toBe(true);
    expect(mounted?.pending?.action).toBe("pause");
    Workout.updateCluster(null);
    await flush();
    expect(mounted?.clusterSession).toBeNull();
    Workout.unmount();
    expect(root.querySelector("sb-screen-workout")).toBeNull();
  });
});

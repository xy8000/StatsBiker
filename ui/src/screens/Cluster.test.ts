// <sb-screen-cluster> DOM tests (Cluster-Sync-MVP UI card; CLU-01, CLU-02,
// CLU-22, PLT-07/08/13, NFR-57/63; DSN-10, DSN-13): the helpers, the three
// states (loading / error / ready), the five sections with their exact
// wording, the 1 Hz poll and its late-answer guards, the pairing dialog (code
// shown, cancel), the enter-the-code dialog (the six cells, the error lines,
// the invalidated code, the refusal dialog), the connect / disconnect / unpair
// payloads, the refused list and the wide composition.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import clusterStateFixture from "../../tests/fixtures/cluster-state.json";
import clusterStateEmptyFixture from "../../tests/fixtures/cluster-state-empty.json";
import clusterStatePairingFixture from "../../tests/fixtures/cluster-state-pairing.json";
import clusterStateConnectedFixture from "../../tests/fixtures/cluster-state-connected.json";
import clusterStateReplicationFixture from "../../tests/fixtures/cluster-state-replication.json";
import clusterStateRefusedFixture from "../../tests/fixtures/cluster-state-refused.json";
import { t, type StringKey } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type ClusterPairingOutcomeDto, type ClusterStateDto, type Transport } from "../ipc";
import { formatClockTimeSeconds } from "../lib/format";
import { formatHistoryWideDate } from "./History";
import {
  CLUSTER_ACTIONS,
  CLUSTER_POLL_MS,
  NOT_REACHABLE_AGE_MS,
  PAIRING_STATES,
  ScreenCluster,
  TRUST_KEYS,
  attemptsLeftText,
  capabilityWord,
  deviceKindWord,
  formatPairingCode,
  isPermissionFailure,
  isReachable,
  lastConvergedClockText,
  lastConvergedText,
  leaseStateWord,
  nearbyAction,
  nearbyStateWord,
  noticeText,
  ownsText,
  pairedMeta,
  pairingFailureDialog,
  pairingFailureReasonText,
  pairingOutcomeLine,
  pendingCountText,
  permitTtlText,
  presenceWord,
  quorumChipText,
  refusalForOutcome,
  refusalNoteFor,
  refusalNoteText,
  refusalReasonText,
  refusedOnlyPeers,
  replicationStateWord,
  roleWord,
  shortIdText,
  transportWord
} from "./Cluster";
import * as Cluster from "./Cluster";
import type { ScreenContext } from "./screen";

const flush = async (turns = 25): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

const stateOf = (fixture: unknown): ClusterStateDto =>
  structuredClone(fixture) as unknown as ClusterStateDto;

/**
 * The two cluster reads (issue 499): the screen's first read on mount and its
 * `Retry` are `cluster_scan` (they re-arm the always-on look at once, issue
 * 509), the 1 Hz poll is `cluster_state`. Handlers and counters here treat both
 * as the cluster read; the invoke test below pins which one each phase sends.
 */
const CLUSTER_READS: readonly string[] = ["cluster_state", "cluster_scan"];
const isClusterRead = (command: string): boolean => CLUSTER_READS.includes(command);

const defaultState = (): ClusterStateDto => stateOf(clusterStateFixture);
const emptyState = (): ClusterStateDto => stateOf(clusterStateEmptyFixture);
const pairingState = (): ClusterStateDto => stateOf(clusterStatePairingFixture);
const connectedState = (): ClusterStateDto => stateOf(clusterStateConnectedFixture);

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

interface Deferred<T> {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (error: unknown) => void;
}

function deferred<T>(): Deferred<T> {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function recordingTransport(
  handler: (
    command: string,
    args: Record<string, unknown> | undefined
  ) => Promise<unknown> | undefined = () => undefined,
  inner: Transport = createFixtureTransport("cluster")
): { calls: Call[]; transport: Transport } {
  const calls: Call[] = [];
  const transport: Transport = (command, args) => {
    calls.push({ command, args });
    const answer = handler(command, args);
    return answer === undefined ? inner(command, args) : answer;
  };
  return { calls, transport };
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenCluster;
  headers: Array<{ title: string; subtitle: string }>;
  footers: Array<{ label: string; action: string; disabled: boolean }>;
}

function mountScreen(options: { wide?: boolean } = {}): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const headers: Array<{ title: string; subtitle: string }> = [];
  const footers: Array<{ label: string; action: string; disabled: boolean }> = [];
  const ctx: ScreenContext = {
    route: "cluster",
    navigate: vi.fn(),
    wide: options.wide === true,
    setHeader: (title: string, subtitle: string) => headers.push({ title, subtitle }),
    setFooterAction: (label: string, action: string, disabled = false) =>
      footers.push({ label, action, disabled })
  };
  Cluster.mount(root, ctx);
  const screen = root.querySelector("sb-screen-cluster") as ScreenCluster;
  return { root, screen, headers, footers };
}

async function mountReady(
  fixture: unknown = clusterStateFixture,
  options: { wide?: boolean } = {}
): Promise<Mounted & { calls: Call[]; transport: Transport }> {
  const state = stateOf(fixture);
  const { calls, transport } = recordingTransport(
    (command) => (isClusterRead(command) ? Promise.resolve(structuredClone(state)) : undefined)
  );
  setTransport(transport);
  const mounted = mountScreen(options);
  await flush();
  return { ...mounted, calls, transport };
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function sendAction(target: Element, detail: unknown): void {
  const init: CustomEventInit = { bubbles: true, cancelable: true };
  if (detail !== undefined) init.detail = detail;
  target.dispatchEvent(new CustomEvent("sb-action", init));
}

function rowAction(screen: ScreenCluster, kind: string, deviceId: string, label: string): Element {
  const rows = [...screen.querySelectorAll<HTMLElement>(`.sb-screen-cluster__row[data-kind="${kind}"]`)];
  const row = rows.find((entry) => entry.getAttribute("data-device-id") === deviceId);
  if (row === undefined) throw new Error(`row ${kind}/${deviceId} missing`);
  const buttons = [...row.querySelectorAll("sb-button-secondary")];
  const button = buttons.find((entry) => entry.textContent?.trim() === label);
  if (button === undefined) {
    throw new Error(
      `button ${label} missing on ${kind}/${deviceId} (have ${buttons.map((b) => b.textContent).join(", ")})`
    );
  }
  return button;
}

function typeInto(input: HTMLInputElement, value: string): void {
  input.value = value;
  input.dispatchEvent(new CustomEvent("input", { bubbles: true }));
}

function keydown(target: EventTarget, key: string): KeyboardEvent {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
  target.dispatchEvent(event);
  return event;
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  Cluster.unmount();
  setTransport(null);
  document.body.replaceChildren();
  vi.useRealTimers();
});

describe("Cluster helpers", () => {
  it("groups the six digit code as the DSN-13 look", () => {
    expect(formatPairingCode("418907")).toBe("418 907");
    expect(formatPairingCode("41-89 07")).toBe("418 907");
    expect(formatPairingCode("418")).toBe("418");
    expect(formatPairingCode("")).toBe("");
    expect(formatPairingCode(null as unknown as string)).toBe("");
  });

  it("maps the DTO transport words and passes an unknown word through", () => {
    expect(transportWord("wired")).toBe("Wired");
    expect(transportWord("wifi")).toBe("Wi-Fi");
    expect(transportWord("unknown")).toBe("Unknown");
    expect(transportWord("zigbee")).toBe("zigbee");
  });

  it("builds the short id text of CLU-01", () => {
    expect(shortIdText("8f3c")).toBe("id 8f3c");
  });

  it("renders the paired trust line with the date and keyPin", () => {
    const peer = defaultState().paired[0];
    if (peer === undefined) throw new Error("fixture has no paired peer");
    const text = pairedMeta(peer);
    expect(text).toContain(formatHistoryWideDate(peer.pairedAtMs));
    expect(text.endsWith(t("screens.cluster.words.keyPinned"))).toBe(true);
    const unpinned = pairedMeta({ ...peer, keyPinned: false });
    expect(unpinned).not.toContain(t("screens.cluster.words.keyPinned"));
    const undated = pairedMeta({ ...peer, pairedAtMs: Number.NaN, keyPinned: true });
    expect(undated).toBe(`paired${t("screens.cluster.words.join")}key pinned`);
  });

  it("decides reachability from connected and the 3 s keepalive age", () => {
    const peer = defaultState().paired[0];
    if (peer === undefined) throw new Error("fixture has no paired peer");
    expect(isReachable({ ...peer, connected: true, lastSeenAgeMs: 400 })).toBe(true);
    expect(isReachable({ ...peer, connected: true, lastSeenAgeMs: null })).toBe(true);
    expect(isReachable({ ...peer, connected: true, lastSeenAgeMs: NOT_REACHABLE_AGE_MS })).toBe(true);
    expect(isReachable({ ...peer, connected: true, lastSeenAgeMs: 3001 })).toBe(false);
    expect(isReachable({ ...peer, connected: false, lastSeenAgeMs: 100 })).toBe(false);
  });

  it("names the nearby state word and action for every peer shape", () => {
    const base = defaultState().nearby[0];
    if (base === undefined) throw new Error("fixture has no nearby peer");
    expect(nearbyStateWord({ ...base, paired: false, refusedReason: null })).toBe("nearby");
    expect(nearbyStateWord({ ...base, paired: false, refusedReason: "" })).toBe("nearby");
    expect(nearbyAction({ ...base, paired: false, refusedReason: null })).toBe("pair");
    expect(nearbyStateWord({ ...base, paired: true, connected: true })).toBe("connected");
    expect(nearbyAction({ ...base, paired: true, connected: true })).toBe("");
    expect(nearbyStateWord({ ...base, paired: true, connected: false })).toBe("not reachable");
    expect(nearbyAction({ ...base, paired: true, connected: false })).toBe("connect");
    // CLU-02 (issue 544): a refusal never demotes a pairing (the nearby row
    // keeps the paired state) and a refused-only peer offers `Pair…` again.
    expect(
      nearbyStateWord({
        ...base,
        paired: true,
        connected: true,
        refusedReason: "not in the trust list"
      })
    ).toBe("connected");
    expect(
      nearbyAction({ ...base, paired: true, connected: true, refusedReason: "not in the trust list" })
    ).toBe("");
    expect(
      nearbyStateWord({
        ...base,
        paired: true,
        connected: false,
        refusedReason: "not in the trust list"
      })
    ).toBe("not reachable");
    expect(nearbyStateWord({ ...base, refusedReason: "not in the trust list" })).toBe(
      "not in the trust list"
    );
    expect(nearbyAction({ ...base, refusedReason: "not in the trust list" })).toBe("pair");
  });

  it("separates refused-only rows from a refusal beside a pairing (CLU-02, issue 544)", () => {
    const dto = defaultState();
    const paired = dto.paired[0];
    if (paired === undefined) throw new Error("fixture has no paired peer");
    const refusedOnly = dto.refused[0];
    if (refusedOnly === undefined) throw new Error("fixture has no refused peer");
    const note = {
      ...refusedOnly,
      deviceId: paired.deviceId,
      name: paired.name,
      askedAtMs: refusedOnly.askedAtMs + 5000,
      reason: "not in the trust list"
    };
    const older = { ...note, askedAtMs: refusedOnly.askedAtMs };
    const oldest = { ...note, askedAtMs: refusedOnly.askedAtMs - 1 };
    const mixed = { ...dto, refused: [refusedOnly, older, note, oldest] };

    expect(refusedOnlyPeers(mixed).map((peer) => peer.deviceId)).toEqual([
      refusedOnly.deviceId
    ]);
    expect(refusalNoteFor(mixed, paired.deviceId)?.askedAtMs).toBe(note.askedAtMs);
    expect(refusalNoteFor(mixed, "unknown-device")).toBeNull();
    expect(refusalNoteText(note)).toContain("refused — not in the trust list");
    expect(refusalNoteText(note)).toContain("asked ");
    expect(refusalNoteText({ ...note, reason: "" })).toBe(
      `refused${t("screens.cluster.words.join")}asked ${refusalNoteText(note).split("asked ")[1]}`
    );
  });

  it("builds the DSN-13 refusal dialog from a refused outcome and nothing else (issue 515)", () => {
    const dto = defaultState();
    const refused = (reason: string | null): ClusterPairingOutcomeDto => ({
      state: PAIRING_STATES.refused,
      attemptsLeft: null,
      reason
    });
    const data = refusalForOutcome(dto, "Pixel 8", refused("data version"));
    expect(data?.title).toBe("Cannot join — data version");
    expect(data?.body).toContain("36");
    expect(data?.body).toContain("Pixel 8");
    const protocol = refusalForOutcome(dto, "Pixel 8", refused("protocol version"));
    expect(protocol?.title).toBe("Cannot join — protocol version");
    expect(protocol?.body).toContain("2");
    // Every other outcome and every other refusal reason stays out of the dialog.
    expect(refusalForOutcome(dto, "Pixel 8", refused("not in the trust list"))).toBeNull();
    expect(refusalForOutcome(dto, "Pixel 8", refused(null))).toBeNull();
    expect(refusalForOutcome(dto, "Pixel 8", null)).toBeNull();
    expect(
      refusalForOutcome(dto, "Pixel 8", { state: PAIRING_STATES.wrongCode, attemptsLeft: 4, reason: null })
    ).toBeNull();
    const withoutDto = refusalForOutcome(null, "Pixel 8", refused("data version"));
    expect(withoutDto?.body).toContain("0");
    const protocolWithoutDto = refusalForOutcome(null, "Pixel 8", refused("protocol version"));
    expect(protocolWithoutDto?.title).toBe("Cannot join — protocol version");
    expect(protocolWithoutDto?.body).toContain("0");
  });

  it("words the outcome lines from the contract state and the DSN-13 copy (issue 515)", () => {
    const outcome = (
      state: string,
      attemptsLeft: number | null = null,
      reason: string | null = null
    ): ClusterPairingOutcomeDto => ({ state, attemptsLeft, reason });
    expect(attemptsLeftText(4)).toBe("4 attempts left");
    expect(attemptsLeftText(1)).toBe("1 attempt left");

    expect(pairingOutcomeLine(null, "joining")).toBe("");
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.paired), "joining")).toBe("");
    expect(pairingOutcomeLine(outcome("something else"), "admitting")).toBe("");

    expect(pairingOutcomeLine(outcome(PAIRING_STATES.wrongCode, 4), "joining")).toBe(
      "Wrong code — try again. 4 attempts left."
    );
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.wrongCode, 1), "admitting")).toBe(
      "Wrong code — try again. 1 attempt left."
    );
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.wrongCode, null), "joining")).toBe(
      "Wrong code — try again."
    );

    expect(pairingOutcomeLine(outcome(PAIRING_STATES.expired), "joining")).toBe(
      "The code expired — ask the other device for a new code."
    );
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.expired), "admitting")).toBe(
      "The code expired — start a new code to pair."
    );
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.cancelled), "joining")).toBe(
      "The code is no longer valid — ask the other device for a new code."
    );
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.cancelled), "admitting")).toBe(
      "The code was cancelled — start a new code to pair."
    );
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.failed, null, "no answer"), "admitting")).toBe(
      "Pairing failed — The other device did not answer. Keep both devices awake and close, then start a new code and try again."
    );

    // `refused`: the joining side names its reason sentence (the version
    // dialog is its own path), the admitting side names the reason word.
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.refused, null, "data version"), "joining")).toBe(
      "Pairing failed — The other device stores another data version. Update both devices, then try again."
    );
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.refused, null, "data version"), "admitting")).toBe(
      "Refused — data version."
    );
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.refused, null, null), "admitting")).toBe(
      "Refused."
    );
    expect(pairingOutcomeLine(outcome(PAIRING_STATES.refused, null, ""), "admitting")).toBe(
      "Refused."
    );
  });

  it("maps every core pairing-failure word to its own athlete sentence and the unknown bucket explicitly (issue 542)", () => {
    const words = [
      "host not found",
      "invalid code",
      "unreachable",
      "no answer",
      "bad reply",
      "refused",
      "link dropped",
      "unknown"
    ];
    const sentences = words.map((word) => pairingFailureReasonText(word));
    expect(new Set(sentences).size).toBe(words.length);
    for (const [index, sentence] of sentences.entries()) {
      expect(sentence.length, words[index]).toBeGreaterThan(10);
      // Athlete language only: no wire word from the failure catalogue (only
      // `refused` and the explicit `unknown` bucket name their word).
      if (index !== 5 && index !== 7) {
        expect(sentence.toLowerCase(), words[index]).not.toContain(words[index]!);
      }
    }
    expect(pairingFailureReasonText("unknown")).toContain("cause is unknown");
    expect(pairingFailureReasonText("unknown")).toContain("try again");
    expect(pairingFailureReasonText(null)).toBe(pairingFailureReasonText("unknown"));
    expect(pairingFailureReasonText("")).toBe(pairingFailureReasonText("unknown"));
    expect(pairingFailureReasonText("something else")).toBe(pairingFailureReasonText("unknown"));

    // Every `failed` outcome word opens the titled dialog with its sentence.
    for (const word of words) {
      const dialog = pairingFailureDialog({
        state: PAIRING_STATES.failed,
        attemptsLeft: null,
        reason: word
      });
      expect(dialog?.title, word).toBe("Pairing failed");
      expect(dialog?.body, word).toBe(pairingFailureReasonText(word));
    }
    expect(
      pairingFailureDialog({
        state: PAIRING_STATES.failed,
        attemptsLeft: null,
        reason: null
      })?.body
    ).toBe(pairingFailureReasonText("unknown"));
    // A joining-side non-version refusal names its sentence too; the version
    // mismatches keep their own DSN-13 dialog; code-mistake outcomes stay inline.
    expect(
      pairingFailureDialog({
        state: PAIRING_STATES.refused,
        attemptsLeft: null,
        reason: "not in the trust list"
      })
    ).toEqual({
      title: "Pairing failed",
      body: refusalReasonText("not in the trust list")
    });
    expect(refusalReasonText("not in the trust list")).not.toBe(refusalReasonText("unknown word"));
    expect(refusalReasonText("unknown word")).toBe(pairingFailureReasonText("unknown"));
    expect(refusalReasonText(null)).toBe(pairingFailureReasonText("unknown"));
    expect(refusalReasonText("")).toBe(pairingFailureReasonText("unknown"));
    expect(
      pairingFailureDialog({ state: PAIRING_STATES.refused, attemptsLeft: null, reason: null })
    ).toEqual({ title: "Pairing failed", body: pairingFailureReasonText("unknown") });
    expect(
      pairingFailureDialog({
        state: PAIRING_STATES.refused,
        attemptsLeft: null,
        reason: "protocol version"
      })
    ).toBeNull();
    expect(
      pairingFailureDialog({
        state: PAIRING_STATES.refused,
        attemptsLeft: null,
        reason: "data version"
      })
    ).toBeNull();
    expect(
      pairingFailureDialog({ state: PAIRING_STATES.wrongCode, attemptsLeft: 4, reason: null })
    ).toBeNull();
    expect(
      pairingFailureDialog({ state: PAIRING_STATES.expired, attemptsLeft: null, reason: null })
    ).toBeNull();
    expect(
      pairingFailureDialog({ state: PAIRING_STATES.cancelled, attemptsLeft: null, reason: null })
    ).toBeNull();
    expect(
      pairingFailureDialog({ state: PAIRING_STATES.paired, attemptsLeft: null, reason: null })
    ).toBeNull();
    expect(pairingFailureDialog(null)).toBeNull();
  });

  it("recognises the Android permission start failure and nothing else (issue 493)", () => {
    expect(
      isPermissionFailure({
        message:
          "the cluster service could not start: unavailable: Android NSD: local network permission required (step permission: denied: android.permission.ACCESS_LOCAL_NETWORK is not granted)"
      })
    ).toBe(true);
    // Either marker alone: the adapter's lead sentence and its step word.
    expect(
      isPermissionFailure({ message: "Android NSD: local network permission required" })
    ).toBe(true);
    expect(isPermissionFailure({ message: "step permission: denied: android.permission.CAMERA" })).toBe(
      true
    );
    expect(isPermissionFailure({ message: "no listener on the WLAN" })).toBe(false);
    expect(
      isPermissionFailure({ message: "step registerService: onRegistrationFailed code 3" })
    ).toBe(false);
    expect(isPermissionFailure({ message: "" })).toBe(false);
    expect(isPermissionFailure({ message: 42 })).toBe(false);
    expect(isPermissionFailure(null)).toBe(false);
  });
});

describe("Cluster mounting and states", () => {
  it("shows the loading state until the first cluster_scan answers", async () => {
    const pending = deferred<ClusterStateDto>();
    const { transport } = recordingTransport(() => pending.promise);
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    expect(screen.getAttribute("data-phase")).toBe("loading");
    const loading = screen.querySelector<HTMLElement>(".sb-screen-cluster__loading");
    expect(loading?.hidden).toBe(false);
    expect(loading?.textContent).toBe(t("screens.cluster.loading"));
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__sections")?.hidden).toBe(true);

    pending.resolve(defaultState());
    await flush();
    expect(screen.getAttribute("data-phase")).toBe("ready");
    expect(loading?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__sections")?.hidden).toBe(false);
  });

  it("renders the header, the five sections and the DTO facts in compact", async () => {
    const { screen } = await mountReady();
    const header = screen.querySelector("sb-screen-header-phone");
    expect(header?.classList.contains("sb-screen-cluster__header")).toBe(true);
    // Issue 495: the subtitle sits in the shared header's title block, on its
    // own line under the title — not beside it as a direct row child.
    const titles = header?.querySelector(".sb-screen-header-phone__titles");
    expect([...(titles?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-screen-header-phone__title",
      "sb-screen-header-phone__subtitle"
    ]);
    expect(titles?.querySelector(".sb-screen-header-phone__title")?.textContent).toBe("Cluster");
    expect(titles?.querySelector(".sb-screen-header-phone__subtitle")?.textContent).toBe(
      "on local network · no server, no internet"
    );
    expect(screen.getAttribute("data-layout")).toBe("compact");

    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual([
      "Members",
      "Quorum",
      "Leases",
      "Known",
      "This device",
      "Nearby",
      "Paired devices",
      "Replication",
      "Refused",
      "What trust means"
    ]);

    const thisRow = screen.querySelector('.sb-screen-cluster__row[data-kind="this"]');
    expect(thisRow?.querySelector("sb-cluster-row-phone")?.getAttribute("name")).toBe("LP-XPS 15");
    expect(thisRow?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe(
      "laptop · Wired · id 8f3c"
    );
    expect(thisRow?.querySelector("sb-cluster-row-phone")?.getAttribute("state")).toBe(
      "this device"
    );
    expect(thisRow?.querySelector("sb-button-secondary")).toBeNull();

    const nearbyRow = screen.querySelector('.sb-screen-cluster__row[data-kind="nearby"]');
    expect(nearbyRow?.getAttribute("data-device-id")).toBe(
      "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b"
    );
    expect(nearbyRow?.querySelector("sb-cluster-row-phone")?.getAttribute("state")).toBe("nearby");
    expect(nearbyRow?.querySelector("sb-button-secondary")?.textContent?.trim()).toBe("Pair…");

    const pairedRow = screen.querySelector('.sb-screen-cluster__row[data-kind="paired"]');
    const pairedRowEl = pairedRow?.querySelector("sb-cluster-row-phone");
    expect(pairedRowEl?.getAttribute("name")).toBe("Pixel 8");
    expect(pairedRowEl?.getAttribute("meta")).toContain("key pinned");
    expect(pairedRowEl?.getAttribute("state")).toBe("connected");
    expect(
      [...(pairedRow?.querySelectorAll("sb-button-secondary") ?? [])].map((b) =>
        b.textContent?.trim()
      )
    ).toEqual(["Disconnect", "Unpair"]);

    const refusedRow = screen.querySelector('.sb-screen-cluster__row[data-kind="refused"]');
    const refusedEl = refusedRow?.querySelector("sb-cluster-row-phone");
    expect(refusedEl?.getAttribute("name")).toBe("ThinkPad");
    expect(refusedEl?.getAttribute("meta")).toContain("asked ");
    expect(refusedEl?.getAttribute("state")).toBe("not in the trust list");
    // CLU-02 (issue 544): the refused row offers its undo (`Forget`); this
    // peer is not in NEARBY, so no `Pair…` here.
    expect(
      [...(refusedRow?.querySelectorAll("sb-button-secondary") ?? [])].map((b) =>
        b.textContent?.trim()
      )
    ).toEqual(["Forget"]);

    const trust = [...screen.querySelectorAll(".sb-screen-cluster__trust-line")].map(
      (entry) => entry.textContent
    );
    expect(trust).toEqual(TRUST_KEYS.map((key) => t(key)));

    const pairButton = screen.querySelector<HTMLElement>(".sb-screen-cluster__pair");
    expect(pairButton?.hidden).toBe(false);
    expect(pairButton?.getAttribute("action")).toBe(CLUSTER_ACTIONS.startPairing);
  });

  it("renders the quiet empty nearby note and omits an empty REFUSED section", async () => {
    const { screen } = await mountReady(clusterStateEmptyFixture);
    const empty = screen.querySelector<HTMLElement>(".sb-screen-cluster__empty");
    expect(empty?.hidden).toBe(false);
    expect(empty?.textContent).toBe("No other StatsBiker device on this local network yet.");
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__nearby-list")?.hidden).toBe(true);
    // issue 512: the note stays a child of the NEARBY section, after its list —
    // not an item of the list slot.
    const nearbySection = empty?.closest("section");
    expect(nearbySection?.querySelector(".sb-screen-cluster__nearby-list")?.contains(empty ?? null)).toBe(
      false
    );
    expect(empty?.parentElement).toBe(nearbySection ?? null);
    expect(empty?.previousElementSibling?.className).toContain("sb-screen-cluster__nearby-list");
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual([
      "This device",
      "Nearby",
      "Paired devices",
      "Replication",
      "What trust means"
    ]);
  });

  it("shows the scanning line with the shared ring and the word while discovery is scanning (issue 499)", async () => {
    const { screen } = await mountReady({ ...clusterStateEmptyFixture, discovery: "scanning" });
    const scan = screen.querySelector<HTMLElement>(".sb-screen-cluster__scan");
    expect(scan?.hidden).toBe(false);
    expect(scan?.textContent).toBe(t("screens.cluster.scanning"));
    // The one shared ring (`ui/src/lib/spinner.ts`), behind the word.
    const spinner = scan?.querySelector<HTMLElement>(".sb-spinner");
    expect(spinner).not.toBeNull();
    expect(spinner?.getAttribute("aria-hidden")).toBe("true");
    // The quiet note and the list stay out while the core's look runs.
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__empty")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__nearby-list")?.hidden).toBe(true);
    // The status line sits in the NEARBY section, in the slot of the empty note.
    const section = scan?.closest("section");
    expect(section?.querySelector(".sb-section-label__label")?.textContent).toBe("Nearby");
    expect(section?.querySelector(".sb-screen-cluster__scan")).toBe(scan);
    // issue 512: the scanning line is the section's last child, after the
    // hidden list — the same slot the empty note takes.
    expect(scan?.parentElement).toBe(section ?? null);
    expect(section?.querySelector(".sb-screen-cluster__nearby-list")?.contains(scan ?? null)).toBe(false);
    expect(section?.lastElementChild).toBe(scan);
  });

  it("falls back from the scanning line to the quiet note only when discovery is settled (issue 499)", async () => {
    const { screen } = await mountReady({ ...clusterStateEmptyFixture, discovery: "scanning" });
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__scan")?.hidden).toBe(false);

    // The 1 Hz poll answer switches the word without touching the nearby list.
    screen.applyState({ ...emptyState(), discovery: "settled" });
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__scan")?.hidden).toBe(true);
    const empty = screen.querySelector<HTMLElement>(".sb-screen-cluster__empty");
    expect(empty?.hidden).toBe(false);
    expect(empty?.textContent).toBe("No other StatsBiker device on this local network yet.");
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__nearby-list")?.hidden).toBe(true);
  });

  it("lets found nearby rows win over the scanning line (issue 499)", async () => {
    const { screen } = await mountReady({ ...defaultState(), discovery: "scanning" });
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__scan")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__empty")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__nearby-list")?.hidden).toBe(false);
    expect(
      screen.querySelectorAll('.sb-screen-cluster__row[data-kind="nearby"]').length
    ).toBeGreaterThan(0);
  });

  it("renders every refused row with its asked time, reason word and undo action (CLU-02)", async () => {
    const { screen } = await mountReady(clusterStateRefusedFixture);
    const refused = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="refused"]')];
    expect(refused).toHaveLength(2);
    expect(refused.map((row) => row.querySelector("sb-cluster-row-phone")?.getAttribute("state"))).toEqual([
      "not in the trust list",
      "data version"
    ]);
    // CLU-02 (issue 544): the peer that is nearby offers `Pair…` again beside
    // its undo; the one that is not only offers `Forget`.
    expect(
      refused.map((row) =>
        [...row.querySelectorAll("sb-button-secondary")].map((b) => b.textContent?.trim())
      )
    ).toEqual([["Pair…", "Forget"], ["Forget"]]);
    const nearby = screen.querySelector('.sb-screen-cluster__row[data-kind="nearby"]');
    expect(nearby?.querySelector("sb-cluster-row-phone")?.getAttribute("state")).toBe(
      "not in the trust list"
    );
    expect(nearby?.querySelector("sb-button-secondary")?.textContent?.trim()).toBe("Pair…");
  });

  it("renders the paired list with one connected and one not reachable row (Connect offered)", async () => {
    const { screen } = await mountReady(clusterStateConnectedFixture);
    const rows = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="paired"]')];
    expect(rows).toHaveLength(2);
    expect(rows.map((row) => row.querySelector("sb-cluster-row-phone")?.getAttribute("state"))).toEqual([
      "connected",
      "not reachable"
    ]);
    expect(rows[0]?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toContain(
      "key pinned"
    );
    expect(rows[1]?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).not.toContain(
      "key pinned"
    );
    const labels = [...(rows[1]?.querySelectorAll("sb-button-secondary") ?? [])].map((b) =>
      b.textContent?.trim()
    );
    expect(labels).toEqual(["Connect", "Unpair"]);
    // The nearby rows of the connected set: one connected (no action), one
    // paired but offline (Connect).
    const nearby = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="nearby"]')];
    expect(nearby).toHaveLength(2);
    expect(nearby[0]?.querySelector("sb-button-secondary")).toBeNull();
    expect(nearby[0]?.querySelector("sb-cluster-row-phone")?.getAttribute("fence")).toBeNull();
    expect(nearby[1]?.querySelector("sb-button-secondary")?.textContent?.trim()).toBe("Connect");
  });

  it("shows the error EmptyState with the reason and Retry re-reads", async () => {
    let fail = true;
    const { calls, transport } = recordingTransport((command) => {
      if (!isClusterRead(command)) return undefined;
      if (fail) {
        return Promise.reject({ message: "no listener on the WLAN", retryable: true });
      }
      return Promise.resolve(defaultState());
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    expect(screen.getAttribute("data-phase")).toBe("error");
    const errorView = screen.querySelector("sb-empty-state");
    expect(errorView?.getAttribute("title")).toBe("Could not read the cluster state");
    expect(errorView?.getAttribute("body")).toBe("no listener on the WLAN");
    expect(errorView?.getAttribute("action-name")).toBe(CLUSTER_ACTIONS.retry);
    expect(errorView?.getAttribute("action-label")).toBe("Retry");
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__sections")?.hidden).toBe(true);
    // issue 493: a listener failure carries no permission cause, so the jump
    // to the Setup permission rows stays hidden beside Retry.
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__permissions")?.hidden).toBe(true);

    const before = calls.length;
    fail = false;
    sendAction(errorView as Element, { name: CLUSTER_ACTIONS.retry });
    await flush();
    expect(calls.length).toBeGreaterThan(before);
    expect(screen.getAttribute("data-phase")).toBe("ready");
    expect(screen.querySelector("sb-empty-state")?.hasAttribute("hidden")).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__error-block")?.hidden).toBe(true);
  });

  it("offers the permission jump beside Retry on a permission-caused read failure (issue 493)", async () => {
    const permissionMessage =
      "the cluster service could not start: unavailable: Android NSD: local network permission required (step permission: denied: android.permission.ACCESS_LOCAL_NETWORK is not granted)";
    const { calls, transport } = recordingTransport((command) =>
      isClusterRead(command)
        ? Promise.reject({ message: permissionMessage, retryable: true })
        : undefined
    );
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    expect(screen.getAttribute("data-phase")).toBe("error");
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__error-block")?.hidden).toBe(false);
    const jump = screen.querySelector<HTMLElement>(".sb-screen-cluster__permissions");
    expect(jump?.hidden).toBe(false);
    expect(jump?.getAttribute("label")).toBe(t("screens.cluster.error.permissions"));
    expect(jump?.getAttribute("action")).toBe(CLUSTER_ACTIONS.openPermissions);
    // The EmptyState keeps its one action: Retry.
    expect(screen.querySelector("sb-empty-state")?.getAttribute("action-label")).toBe("Retry");

    // The jump re-emits its action carrying the `setup` route, which the shell
    // follows; the screen ignores its own routed re-emit (no loop, no command).
    const routed: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (event.target === screen && typeof detail?.route === "string") routed.push(detail);
    });
    sendAction(jump as Element, { name: CLUSTER_ACTIONS.openPermissions });
    await flush();
    expect(routed).toEqual([{ name: CLUSTER_ACTIONS.openPermissions, route: "setup" }]);
    expect(calls.filter((call) => !isClusterRead(call.command))).toHaveLength(0);

    // The wide composition carries the same error block and jump.
    Cluster.unmount();
    const wide = mountScreen({ wide: true });
    await flush();
    expect(wide.screen.getAttribute("data-layout")).toBe("wide");
    expect(wide.screen.querySelector<HTMLElement>(".sb-screen-cluster__permissions")?.hidden).toBe(
      false
    );
  });

  it("ignores an answer that arrives after unmount and after a fresh mount", async () => {
    const first = deferred<ClusterStateDto>();
    const held = recordingTransport(() => first.promise);
    setTransport(held.transport);
    const mounted = mountScreen();
    await flush();
    Cluster.unmount();
    first.resolve(defaultState());
    await flush();
    expect(document.body.contains(mounted.screen)).toBe(false);

    // The same guard on a failed first read: a rejection after unmount is dropped.
    const failing = deferred<ClusterStateDto>();
    setTransport(recordingTransport(() => failing.promise).transport);
    mountScreen();
    await flush();
    Cluster.unmount();
    failing.reject({ message: "late failure", retryable: true });
    await flush();

    const second = deferred<ClusterStateDto>();
    let count = 0;
    const sequenced = recordingTransport(() => {
      count += 1;
      return count === 1 ? second.promise : Promise.resolve(emptyState());
    });
    setTransport(sequenced.transport);
    const a = mountScreen();
    await flush();
    Cluster.unmount();
    const b = mountScreen();
    await flush();
    // answer the second mount first, then the first mount's late answer
    second.resolve(defaultState());
    await flush();
    expect(b.screen.dto?.thisDevice.name).toBe("LP-XPS 15");
    expect(a.screen.isConnected).toBe(false);
  });

  it("accepts a direct applyState and ignores an error after data exists", async () => {
    const { screen } = await mountReady();
    screen.applyReadError({ message: "late failure", retryable: false });
    await flush();
    expect(screen.readError).toBeNull();
    expect(screen.getAttribute("data-phase")).toBe("ready");

    const fresh = document.createElement("sb-screen-cluster") as ScreenCluster;
    document.body.append(fresh);
    await flush();
    fresh.applyReadError({ message: "gone", retryable: false });
    await flush();
    expect(fresh.readError?.message).toBe("gone");
    fresh.applyState(defaultState());
    await flush();
    expect(fresh.readError).toBeNull();
    expect(fresh.dto?.thisDevice.shortId).toBe("8f3c");
  });

  it("update(dto) is a no-op and the wide composition carries the shell chrome", async () => {
    Cluster.update({ ignored: true });
    vi.setSystemTime(1798342699318);
    const { screen, headers, footers } = await mountReady(clusterStateFixture, { wide: true });
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-cluster-block sb-cluster-row-wide")).not.toBeNull();
    expect(screen.querySelector("sb-cluster-row-phone")).toBeNull();
    expect(headers.at(-1)).toEqual({
      title: "Cluster",
      // A newer scalar applies silently: the discovery sentence stays the
      // wide header subtitle (plan §10.12).
      subtitle: "on local network · no server, no internet"
    });
    expect(footers.at(-1)).toEqual({
      label: "Pair a device",
      action: CLUSTER_ACTIONS.startPairing,
      disabled: false
    });
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__pair")).toBeNull();

    const wideNearby = screen.querySelector('.sb-screen-cluster__row[data-kind="nearby"]');
    expect(wideNearby?.querySelector("sb-cluster-row-wide")?.getAttribute("name")).toBe("Tab S6");
    expect(wideNearby?.querySelector("sb-cluster-row-wide")?.getAttribute("data-role")).toBe(
      "phone"
    );
    expect(wideNearby?.querySelector("sb-cluster-row-wide")?.getAttribute("owns")).toBe("Wi-Fi");
    expect(wideNearby?.querySelector("sb-cluster-row-wide")?.getAttribute("controls")).toBe("id b07d");
    expect(wideNearby?.querySelector("sb-cluster-row-wide")?.getAttribute("state")).toBe("nearby");

    const widePaired = screen.querySelector('.sb-screen-cluster__row[data-kind="paired"]');
    expect(widePaired?.querySelector("sb-cluster-row-wide")?.getAttribute("owns")).toContain(
      "key pinned"
    );
    expect(widePaired?.querySelector("sb-cluster-row-wide")?.getAttribute("state")).toBe("connected");

    const wideRefused = screen.querySelector('.sb-screen-cluster__row[data-kind="refused"]');
    expect(wideRefused?.querySelector("sb-cluster-row-wide")?.getAttribute("owns")).toContain(
      "asked "
    );
    expect(wideRefused?.querySelector("sb-cluster-row-wide")?.getAttribute("state")).toBe(
      "not in the trust list"
    );
    // CLU-02 (issue 544): the wide refused row carries its undo in the row's
    // action slot too.
    expect(
      wideRefused
        ?.querySelector(".sb-cluster-row-wide__action sb-button-secondary")
        ?.textContent?.trim()
    ).toBe("Forget");

    // The busy pairing session disables the footer primary.
    screen.applyState(pairingState());
    await flush();
    expect(footers.at(-1)?.disabled).toBe(true);
    expect(screen.querySelector("sb-dialog-shell")).not.toBeNull();
  });

  it("mounts wide without the optional shell writers and is a no-op after unmount", async () => {
    const transport = createFixtureTransport("cluster");
    setTransport(transport);
    const root = document.createElement("div");
    document.body.append(root);
    Cluster.mount(root, { route: "cluster", navigate: vi.fn(), wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-cluster") as ScreenCluster;
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.setHeader).toBeNull();
    expect(screen.setFooterAction).toBeNull();
    Cluster.unmount();
    // A second unmount is a no-op.
    Cluster.unmount();
    expect(root.querySelector("sb-screen-cluster")).toBeNull();
  });

  it("switches between the compact and the wide composition on the wide prop", async () => {
    const { screen, headers } = await mountReady(clusterStateFixture, { wide: true });
    expect(headers.at(-1)?.title).toBe("Cluster");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-cluster-block .sb-screen-cluster__sections")).not.toBeNull();
    screen.wide = false;
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
    expect(screen.querySelector("sb-cluster-block")).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__pair")?.hidden).toBe(false);
    screen.wide = true;
    await flush();
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-cluster-block .sb-screen-cluster__sections")).not.toBeNull();
  });
});

describe("Cluster polling", () => {
  it("polls cluster_state at 1 Hz, one request at a time", async () => {
    const { calls, transport } = recordingTransport((command) =>
      isClusterRead(command) ? Promise.resolve(defaultState()) : undefined
    );
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    expect(calls.filter((call) => isClusterRead(call.command))).toHaveLength(1);

    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(calls.filter((call) => isClusterRead(call.command))).toHaveLength(2);

    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(calls.filter((call) => isClusterRead(call.command))).toHaveLength(3);
    expect(screen.pollInFlight).toBe(false);
  });

  it("mounts with cluster_scan and polls cluster_state at 1 Hz (issue 499)", async () => {
    const { calls, transport } = recordingTransport((command) =>
      isClusterRead(command) ? Promise.resolve(defaultState()) : undefined
    );
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    // The first read re-arms the core's always-on look at once (issue 509); the
    // poll renews it on the core's interval.
    expect(calls.map((call) => call.command)).toEqual(["cluster_scan"]);
    expect(screen.getAttribute("data-phase")).toBe("ready");

    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(calls.map((call) => call.command)).toEqual(["cluster_scan", "cluster_state"]);
  });

  it("re-arms the settle window on Retry with cluster_scan and keeps the poll on cluster_state (issue 499)", async () => {
    let fail = true;
    const { calls, transport } = recordingTransport((command) => {
      if (!isClusterRead(command)) return undefined;
      if (fail) return Promise.reject({ message: "no listener on the WLAN", retryable: true });
      return Promise.resolve(defaultState());
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    expect(calls.map((call) => call.command)).toEqual(["cluster_scan"]);

    fail = false;
    sendAction(screen.querySelector("sb-empty-state") as Element, {
      name: CLUSTER_ACTIONS.retry
    });
    await flush();
    expect(calls.map((call) => call.command)).toEqual(["cluster_scan", "cluster_scan"]);

    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(calls.map((call) => call.command)).toEqual([
      "cluster_scan",
      "cluster_scan",
      "cluster_state"
    ]);
  });

  it("skips a tick while a request is in flight and keeps the old state on a failed poll", async () => {
    const pending = deferred<ClusterStateDto>();
    let calls = 0;
    const { transport } = recordingTransport(() => {
      calls += 1;
      if (calls === 1) return pending.promise;
      return Promise.reject({ message: "poll failed", retryable: true });
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    expect(screen.pollInFlight).toBe(true);
    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS * 2);
    await flush();
    expect(calls).toBe(1);

    pending.resolve(defaultState());
    await flush();
    expect(screen.getAttribute("data-phase")).toBe("ready");
    expect(screen.pollInFlight).toBe(false);

    await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
    await flush();
    expect(calls).toBe(2);
    expect(screen.getAttribute("data-phase")).toBe("ready");
    expect(screen.dto?.thisDevice.name).toBe("LP-XPS 15");
  });
});

describe("Cluster pairing (admitting side)", () => {
  it("opens the code dialog from Pair a device and cancels through cluster_cancel_pairing", async () => {
    const { calls, transport } = recordingTransport();
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    click(screen.querySelector(".sb-screen-cluster__pair"));
    await flush();
    expect(calls.some((call) => call.command === "cluster_start_pairing")).toBe(true);
    const shell = screen.querySelector("sb-dialog-shell");
    expect(shell).not.toBeNull();
    const form = shell?.querySelector("sb-dialog-form");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe("Pair a device");
    expect(form?.querySelector(".sb-dialog-form__body")?.textContent).toBe("no account · no server");
    expect(form?.querySelector(".sb-screen-cluster__pairing-code")?.textContent).toBe("418 907");
    expect(form?.querySelector(".sb-screen-cluster__pairing-code")?.textContent).not.toBe("418907");
    const hints = [...(form?.querySelectorAll(".sb-screen-cluster__hint") ?? [])].map(
      (entry) => entry.textContent
    );
    expect(hints).toContain("rolls every 30 s · valid 120 s");
    expect(hints).toContain("Pairing grants trust · unpair revokes it");
    expect(form?.querySelector("sb-button-primary")?.hasAttribute("hidden")).toBe(true);

    click(form?.querySelector("sb-button-secondary"));
    await flush();
    expect(calls.some((call) => call.command === "cluster_cancel_pairing")).toBe(true);
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
  });

  it("guards a double press while the start_pairing command is in flight", async () => {
    const pending = deferred<ClusterStateDto>();
    let starts = 0;
    let current = defaultState();
    const { transport } = recordingTransport((command) => {
      if (command !== "cluster_start_pairing") return undefined;
      starts += 1;
      current = pairingState();
      return pending.promise;
    }, (command, args) => {
      if (isClusterRead(command)) return Promise.resolve(structuredClone(current));
      return createFixtureTransport("cluster")(command, args);
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    click(screen.querySelector(".sb-screen-cluster__pair"));
    await flush();
    click(screen.querySelector(".sb-screen-cluster__pair"));
    await flush();
    // A direct action while the command is in flight is guarded too.
    sendAction(screen, { name: CLUSTER_ACTIONS.startPairing });
    await flush();
    expect(starts).toBe(1);
    pending.resolve(pairingState());
    await flush();
    expect(screen.dto?.pairing?.code).toBe("418907");
  });

  it("Escape closes the pairing dialog through cluster_cancel_pairing and a late answer is dropped", async () => {
    const pending = deferred<ClusterStateDto>();
    let cancels = 0;
    const { transport } = recordingTransport((command) => {
      if (command !== "cluster_cancel_pairing") return undefined;
      cancels += 1;
      return pending.promise;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    screen.applyState(pairingState());
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).not.toBeNull();

    keydown(screen, "Escape");
    await flush();
    expect(cancels).toBe(1);
    Cluster.unmount();
    pending.reject({ message: "late", retryable: false });
    await flush();
  });
});

describe("Cluster pairing outcome (admitting side, issue 515)", () => {
  async function mountPairing(state: ClusterStateDto): Promise<ScreenCluster> {
    const { transport } = recordingTransport((command) =>
      isClusterRead(command) ? Promise.resolve(structuredClone(state)) : undefined
    );
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    return screen;
  }

  it("shows the wrong code with the remaining attempts under the code while the session runs", async () => {
    const state = pairingState();
    state.pairingOutcome = { state: PAIRING_STATES.wrongCode, attemptsLeft: 4, reason: null };
    const screen = await mountPairing(state);
    const form = screen.querySelector("sb-dialog-shell sb-dialog-form");
    expect(form?.querySelector(".sb-screen-cluster__pairing-code")?.textContent).toBe("418 907");
    const line = form?.querySelector<HTMLElement>(".sb-screen-cluster__pairing-outcome");
    expect(line?.hidden).toBe(false);
    expect(line?.textContent).toBe("Wrong code — try again. 4 attempts left.");
    expect(line?.getAttribute("role")).toBe("alert");
    // The session still runs: `Cancel` is the one action, the code stays shown.
    expect(form?.querySelector("sb-button-secondary")?.textContent?.trim()).toBe("Cancel");
    expect(form?.querySelector("sb-button-primary")?.hasAttribute("hidden")).toBe(true);
  });

  it("keeps the dialog open on the reason once the session ended and closes it with Close", async () => {
    const endings: Array<[ClusterPairingOutcomeDto, string]> = [
      [
        { state: PAIRING_STATES.cancelled, attemptsLeft: null, reason: null },
        "The code was cancelled — start a new code to pair."
      ],
      [
        { state: PAIRING_STATES.expired, attemptsLeft: null, reason: null },
        "The code expired — start a new code to pair."
      ],
      [
        { state: PAIRING_STATES.refused, attemptsLeft: null, reason: "data version" },
        "Refused — data version."
      ]
    ];
    for (const [outcome, line] of endings) {
      const state = pairingState();
      const { calls, transport } = recordingTransport((command) =>
        isClusterRead(command) ? Promise.resolve(structuredClone(state)) : undefined
      );
      setTransport(transport);
      const { screen } = mountScreen();
      await flush();
      expect(screen.querySelector("sb-dialog-shell")).not.toBeNull();

      screen.applyState({ ...pairingState(), pairing: null, pairingOutcome: outcome });
      await flush();
      expect(screen.admittingEnded, outcome.state).toBe(line);
      const form = screen.querySelector("sb-dialog-shell sb-dialog-form");
      expect(form?.querySelector(".sb-screen-cluster__pairing-outcome")?.textContent).toBe(line);
      expect(form?.querySelector<HTMLElement>(".sb-screen-cluster__pairing-code")?.hidden).toBe(true);
      expect(form?.querySelector("sb-button-primary")?.textContent?.trim()).toBe("Close");
      expect(form?.querySelector("sb-button-secondary")?.hasAttribute("hidden")).toBe(true);

      // Close closes the reason dialog locally: no cancel command.
      click(form?.querySelector("sb-button-primary"));
      await flush();
      expect(screen.querySelector("sb-dialog-shell")).toBeNull();
      expect(screen.admittingEnded).toBe("");
      expect(calls.some((call) => call.command === "cluster_cancel_pairing")).toBe(false);
      Cluster.unmount();
    }
  });

  it("closes the ended admitting dialog with Escape without a cancel command", async () => {
    const screen = await mountPairing(pairingState());
    const ended = pairingState();
    ended.pairing = null;
    ended.pairingOutcome = { state: PAIRING_STATES.cancelled, attemptsLeft: null, reason: null };
    screen.applyState(ended);
    await flush();
    expect(screen.admittingEnded).not.toBe("");
    const event = keydown(screen, "Escape");
    expect(event.defaultPrevented).toBe(true);
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(screen.admittingEnded).toBe("");
  });

  it("ignores an open-pair action before the first read landed", async () => {
    const pending = deferred<ClusterStateDto>();
    setTransport((command) => (isClusterRead(command) ? pending.promise : Promise.resolve(null)));
    const { screen } = mountScreen();
    const row = document.createElement("span");
    row.dataset.kind = "nearby";
    row.dataset.deviceId = "gone";
    screen.append(row);
    sendAction(row, { name: CLUSTER_ACTIONS.openPair });
    await flush();
    expect(screen.enterPeer).toBeNull();
    pending.resolve(defaultState());
    await flush();
    expect(screen.enterPeer).toBeNull();
  });

  it("opens the titled error dialog with the named reason for every failed outcome on the admitting side (issue 542)", async () => {
    const words = [
      "host not found",
      "invalid code",
      "unreachable",
      "no answer",
      "bad reply",
      "refused",
      "link dropped",
      "unknown"
    ];
    for (const word of words) {
      const screen = await mountPairing(pairingState());
      screen.applyState({
        ...pairingState(),
        pairing: null,
        pairingOutcome: { state: PAIRING_STATES.failed, attemptsLeft: null, reason: word }
      });
      await flush();
      // The code panel closed; the failure is the shared titled error dialog.
      expect(screen.admittingEnded, word).toBe("");
      expect(screen.querySelector(".sb-screen-cluster__pairing-code"), word).toBeNull();
      const dialog = screen.querySelector("sb-error-dialog");
      expect(dialog, word).not.toBeNull();
      expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent, word).toBe(
        "Pairing failed"
      );
      expect(dialog?.querySelector(".sb-dialog-form__body")?.textContent, word).toBe(
        pairingFailureReasonText(word)
      );
      expect(dialog?.querySelector("sb-button-primary")?.textContent?.trim(), word).toBe("Close");
      expect(dialog?.querySelector("sb-button-secondary")?.hasAttribute("hidden"), word).toBe(true);
      if (word === "unknown") {
        expect(dialog?.querySelector(".sb-dialog-form__body")?.textContent).toContain(
          "cause is unknown"
        );
        keydown(screen, "Escape");
      } else {
        click(dialog?.querySelector("sb-button-primary"));
      }
      await flush();
      expect(screen.querySelector("sb-error-dialog"), word).toBeNull();
      expect(screen.pairingFailure, word).toBeNull();
      Cluster.unmount();
    }
  });

  it("closes the dialog on a paired outcome and on an ended session without an outcome", async () => {
    const screen = await mountPairing(pairingState());
    expect(screen.querySelector("sb-dialog-shell")).not.toBeNull();
    screen.applyState({
      ...pairingState(),
      pairing: null,
      pairingOutcome: { state: PAIRING_STATES.paired, attemptsLeft: null, reason: null }
    });
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(screen.admittingEnded).toBe("");

    screen.applyState(pairingState());
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).not.toBeNull();
    screen.applyState({ ...pairingState(), pairing: null, pairingOutcome: null });
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
  });

  it("treats the operator's own cancel as local: the core's cancelled outcome is no reason line", async () => {
    let current = pairingState();
    const cancelled: ClusterStateDto = {
      ...pairingState(),
      pairing: null,
      pairingOutcome: { state: PAIRING_STATES.cancelled, attemptsLeft: null, reason: null }
    };
    const { calls, transport } = recordingTransport((command) => {
      if (isClusterRead(command)) return Promise.resolve(structuredClone(current));
      if (command === "cluster_cancel_pairing") {
        current = cancelled;
        return Promise.resolve(structuredClone(current));
      }
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    click(screen.querySelector("sb-dialog-shell sb-button-secondary"));
    await flush();
    expect(calls.some((call) => call.command === "cluster_cancel_pairing")).toBe(true);
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(screen.admittingEnded).toBe("");
  });

  it("brings the dialog back with its failure line when cluster_cancel_pairing fails", async () => {
    const state = pairingState();
    const { transport } = recordingTransport((command) => {
      if (isClusterRead(command)) return Promise.resolve(structuredClone(state));
      if (command === "cluster_cancel_pairing") {
        return Promise.reject({ message: "cancel refused", retryable: false });
      }
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    click(screen.querySelector("sb-dialog-shell sb-button-secondary"));
    await flush();
    expect(screen.pairingError).toBe("cancel refused");
    const form = screen.querySelector("sb-dialog-shell sb-dialog-form");
    const line = form?.querySelector<HTMLElement>(".sb-screen-cluster__pairing-error");
    expect(line?.hidden).toBe(false);
    expect(line?.textContent).toBe("cancel refused");
    // The session still runs on the core: the dialog shows its code again.
    expect(form?.querySelector(".sb-screen-cluster__pairing-code")?.textContent).toBe("418 907");
  });

  it("keeps the dialog closed when a cancel fails after the session already ended", async () => {
    const state = pairingState();
    const pending = deferred<ClusterStateDto>();
    const { transport } = recordingTransport((command) => {
      if (isClusterRead(command)) return Promise.resolve(structuredClone(state));
      if (command === "cluster_cancel_pairing") return pending.promise;
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    click(screen.querySelector("sb-dialog-shell sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    // The session ended meanwhile (the other device's tenth wrong code).
    screen.applyState({ ...pairingState(), pairing: null, pairingOutcome: null });
    await flush();
    pending.reject({ message: "cancel refused", retryable: false });
    await flush();
    expect(screen.pairingError).toBe("cancel refused");
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
  });
});

describe("Cluster enter-the-code dialog", () => {
  async function openEnterCode(
    fixture: unknown = clusterStateFixture,
    handler: Parameters<typeof recordingTransport>[0] = () => undefined
  ): Promise<{ screen: ScreenCluster; calls: Call[]; transport: Transport }> {
    const state = stateOf(fixture);
    const { calls, transport } = recordingTransport((command, args) => {
      if (isClusterRead(command)) return Promise.resolve(structuredClone(state));
      return handler(command, args);
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    click(screen.querySelector('.sb-screen-cluster__row[data-kind="nearby"] sb-button-secondary'));
    await flush();
    return { screen, calls, transport };
  }

  it("opens Enter the code with six cells, the help lines and a disabled Pair until six digits", async () => {
    const { screen } = await openEnterCode();
    const form = screen.querySelector("sb-dialog-shell sb-dialog-form");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe("Enter the code");
    expect(form?.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      "shown on Tab S6 · phone"
    );
    const cells = [...(form?.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell") ?? [])];
    expect(cells).toHaveLength(6);
    expect(cells[0]?.getAttribute("aria-label")).toBe("Code digit 1");
    expect(cells[5]?.inputMode).toBe("numeric");
    const hints = [...(form?.querySelectorAll(".sb-screen-cluster__hint") ?? [])].map(
      (entry) => entry.textContent
    );
    expect(hints).toEqual([
      "Ask the other device for the code it shows.",
      "Ten wrong attempts cancel the code.",
      "Both devices pin each other's key."
    ]);
    const primary = form?.querySelector("sb-button-primary");
    expect(primary?.hasAttribute("disabled")).toBe(true);
    expect(form?.querySelector("sb-button-secondary")?.textContent?.trim()).toBe("Cancel");

    // Typing one digit advances the focus into the next cell.
    typeInto(cells[0]!, "4");
    await flush();
    expect(cells[0]?.value).toBe("4");
    expect(document.activeElement).toBe(cells[1]);

    // A pasted six-digit code distributes over the cells and enables Pair.
    typeInto(cells[0]!, "41a8907");
    await flush();
    expect(cells.map((cell) => cell.value)).toEqual(["4", "1", "8", "9", "0", "7"]);
    expect(form?.querySelector("sb-button-primary")?.hasAttribute("disabled")).toBe(false);
  });

  it("sends cluster_pair_with_code { deviceId, code } and closes on success", async () => {
    const { screen, calls } = await openEnterCode();
    const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    typeInto(cells[0]!, "418907");
    await flush();
    click(screen.querySelector("sb-dialog-shell sb-button-primary"));
    await flush();
    const call = calls.find((entry) => entry.command === "cluster_pair_with_code");
    expect(call?.args).toEqual({ deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b", code: "418907" });
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(screen.enterPeer).toBeNull();
  });

  it("ignores Pair before six digits and Cancel closes without a command", async () => {
    const { screen, calls } = await openEnterCode();
    const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    typeInto(cells[0]!, "41");
    await flush();
    // Force a click past the disabled button: the handler still refuses.
    sendAction(screen.querySelector("sb-dialog-shell sb-dialog-form") as Element, {
      name: CLUSTER_ACTIONS.pair
    });
    await flush();
    expect(calls.some((entry) => entry.command === "cluster_pair_with_code")).toBe(false);

    click(screen.querySelector("sb-dialog-shell sb-button-secondary"));
    await flush();
    expect(screen.enterPeer).toBeNull();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
  });

  it("words wrong code with the remaining attempts, expired and cancelled from pairingOutcome (issue 515)", async () => {
    let attempt = 0;
    const { screen } = await openEnterCode(clusterStateFixture, (command) => {
      if (command !== "cluster_pair_with_code") return undefined;
      attempt += 1;
      const outcome: ClusterPairingOutcomeDto =
        attempt === 1
          ? { state: PAIRING_STATES.wrongCode, attemptsLeft: 4, reason: null }
          : attempt === 2
            ? { state: PAIRING_STATES.expired, attemptsLeft: null, reason: null }
            : { state: PAIRING_STATES.cancelled, attemptsLeft: null, reason: null };
      return Promise.resolve({ ...stateOf(clusterStateFixture), pairingOutcome: outcome });
    });
    const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    typeInto(cells[0]!, "418907");
    await flush();

    const submit = async (): Promise<void> => {
      click(screen.querySelector("sb-dialog-shell sb-button-primary"));
      await flush();
    };
    const errorLine = (): string | undefined =>
      screen.querySelector<HTMLElement>(".sb-screen-cluster__dialog-error")?.textContent ??
      undefined;

    // Wrong code: the DSN-13 line and the remaining attempts from the contract.
    await submit();
    expect(errorLine()).toBe("Wrong code — try again. 4 attempts left.");
    expect(screen.querySelector("sb-dialog-shell")).not.toBeNull();
    expect(screen.enterCancelled).toBe(false);
    expect(cells[0]?.disabled).toBe(false);
    expect(
      screen.querySelector("sb-dialog-shell sb-button-primary")?.hasAttribute("disabled")
    ).toBe(false);
    // The busy state is over: the primary reads `Pair` again, the ring is gone.
    expect(screen.querySelector("sb-dialog-shell sb-button-primary")?.textContent).toBe("Pair");
    expect(screen.querySelector(".sb-screen-cluster__spinner")).toBeNull();

    // Expired: a fresh code can still be tried — the cells stay editable.
    await submit();
    expect(errorLine()).toBe("The code expired — ask the other device for a new code.");
    expect(screen.enterCancelled).toBe(false);

    // Cancelled: the code is invalidated, the dialog keeps its line.
    await submit();
    expect(screen.enterCancelled).toBe(true);
    expect(errorLine()).toBe(
      "The code is no longer valid — ask the other device for a new code."
    );
    const primary = screen.querySelector("sb-dialog-shell sb-button-primary");
    expect(primary?.hasAttribute("disabled")).toBe(true);
    expect(cells[0]?.disabled).toBe(true);
    // A further submit is a no-op.
    sendAction(screen, { name: CLUSTER_ACTIONS.pair });
    await flush();
    expect(attempt).toBe(3);
  });

  it("opens the titled error dialog with the explicit unknown reason when an answer carries no outcome", async () => {
    const { screen } = await openEnterCode(clusterStateFixture, (command) => {
      if (command !== "cluster_pair_with_code") return undefined;
      return Promise.resolve({ ...stateOf(clusterStateFixture), pairingOutcome: null });
    });
    const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    typeInto(cells[0]!, "418907");
    await flush();
    click(screen.querySelector("sb-dialog-shell sb-button-primary"));
    await flush();
    expect(screen.enterPeer).toBeNull();
    expect(screen.enterError).toBe("");
    expect(screen.enterCancelled).toBe(false);
    const dialog = screen.querySelector("sb-error-dialog");
    expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent).toBe("Pairing failed");
    const body = dialog?.querySelector(".sb-dialog-form__body")?.textContent ?? "";
    expect(body).toBe(pairingFailureReasonText("unknown"));
    expect(body).toContain("cause is unknown");
    expect(body).toContain("try again");
    click(dialog?.querySelector("sb-button-primary"));
    await flush();
    expect(screen.querySelector("sb-error-dialog")).toBeNull();
  });

  it("opens the titled error dialog with the named reason for every failed outcome word (issue 542)", async () => {
    const words = [
      "host not found",
      "invalid code",
      "unreachable",
      "no answer",
      "bad reply",
      "refused",
      "link dropped",
      "unknown"
    ];
    for (const word of words) {
      const { screen } = await openEnterCode(clusterStateFixture, (command) => {
        if (command !== "cluster_pair_with_code") return undefined;
        return Promise.resolve({
          ...stateOf(clusterStateFixture),
          pairingOutcome: { state: PAIRING_STATES.failed, attemptsLeft: null, reason: word }
        });
      });
      const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
      typeInto(cells[0]!, "418907");
      await flush();
      click(screen.querySelector("sb-dialog-shell sb-button-primary"));
      await flush();
      // The enter-code dialog closed; the failure is the titled error dialog.
      expect(screen.enterPeer, word).toBeNull();
      expect(screen.querySelector(".sb-screen-cluster__code-cell"), word).toBeNull();
      expect(screen.enterError, word).toBe("");
      const dialog = screen.querySelector("sb-error-dialog");
      expect(dialog, word).not.toBeNull();
      expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent, word).toBe(
        "Pairing failed"
      );
      expect(dialog?.querySelector(".sb-dialog-form__body")?.textContent, word).toBe(
        pairingFailureReasonText(word)
      );
      expect(dialog?.querySelector("sb-button-primary")?.textContent?.trim(), word).toBe("Close");
      expect(dialog?.querySelector("sb-button-secondary")?.hasAttribute("hidden"), word).toBe(true);
      // Athlete language: no sentence repeats the raw contract word.
      if (word !== "refused" && word !== "unknown") {
        expect(
          dialog?.querySelector(".sb-dialog-form__body")?.textContent?.toLowerCase(),
          word
        ).not.toContain(word);
      }
      if (word === "unknown") {
        const body = dialog?.querySelector(".sb-dialog-form__body")?.textContent ?? "";
        expect(body).toContain("cause is unknown");
        expect(body).toContain("try again");
        click(dialog?.querySelector("sb-button-primary"));
      } else {
        keydown(screen, "Escape");
      }
      await flush();
      expect(screen.querySelector("sb-error-dialog"), word).toBeNull();
      Cluster.unmount();
    }
  });

  it("opens the refusal dialog for a data version mismatch and closes it", async () => {
    const refused: ClusterPairingOutcomeDto = {
      state: PAIRING_STATES.refused,
      attemptsLeft: null,
      reason: "data version"
    };
    const { screen } = await openEnterCode(clusterStateFixture, (command) => {
      if (command !== "cluster_pair_with_code") return undefined;
      return Promise.resolve({ ...stateOf(clusterStateFixture), pairingOutcome: refused });
    });
    const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    typeInto(cells[0]!, "418907");
    await flush();
    click(screen.querySelector("sb-dialog-shell sb-button-primary"));
    await flush();

    expect(screen.enterPeer).toBeNull();
    expect(screen.refusalOpen).toBe(true);
    const shells = [...screen.querySelectorAll("sb-dialog-shell")];
    const refusal = shells.find(
      (shell) => shell.querySelector(".sb-screen-cluster__refusal-footer") !== null
    );
    const form = refusal?.querySelector("sb-dialog-form");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Cannot join — data version"
    );
    expect(form?.querySelector(".sb-dialog-form__body")?.textContent).toContain("36");
    expect(form?.querySelector(".sb-screen-cluster__refusal-footer")?.textContent).toBe(
      "Nothing was written · your store stays usable"
    );
    expect(form?.querySelector("sb-button-primary")?.textContent?.trim()).toBe("Close");
    expect(form?.querySelector("sb-button-secondary")?.hasAttribute("hidden")).toBe(true);

    keydown(screen, "Escape");
    await flush();
    expect(screen.refusalOpen).toBe(false);
    expect(screen.querySelector(".sb-screen-cluster__refusal-footer")).toBeNull();

    // Re-open via the protocol mismatch, close with the Close button.
    click(screen.querySelector('.sb-screen-cluster__row[data-kind="nearby"] sb-button-secondary'));
    await flush();
    typeInto(screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")[0]!, "418907");
    await flush();
    sendAction(screen, { name: CLUSTER_ACTIONS.closeRefusal });
    await flush();
    expect(screen.refusalOpen).toBe(false);
  });

  it("takes the protocol refusal from the outcome and words every other failure from the contract (issue 515)", async () => {
    let reply: ClusterPairingOutcomeDto = {
      state: PAIRING_STATES.refused,
      attemptsLeft: null,
      reason: "protocol version"
    };
    let commandFails = false;
    const { screen } = await openEnterCode(clusterStateFixture, (command) => {
      if (command !== "cluster_pair_with_code") return undefined;
      // A command error names `code expired` in its text: the dialog must not
      // read it (issue 515 — the outcome is the only source of state words).
      if (commandFails) return Promise.reject({ message: "code expired", retryable: false });
      return Promise.resolve({ ...stateOf(clusterStateFixture), pairingOutcome: reply });
    });
    const cells = () => [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    const submit = async (): Promise<void> => {
      click(screen.querySelector("sb-dialog-shell sb-button-primary"));
      await flush();
    };
    const openPair = async (): Promise<void> => {
      click(screen.querySelector('.sb-screen-cluster__row[data-kind="nearby"] sb-button-secondary'));
      await flush();
      typeInto(cells()[0]!, "418907");
      await flush();
    };

    typeInto(cells()[0]!, "418907");
    await flush();
    await submit();
    const form = screen.querySelector("sb-dialog-shell sb-dialog-form");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Cannot join — protocol version"
    );
    expect(form?.querySelector(".sb-dialog-form__body")?.textContent).toContain("2");
    // The refusal dialog's Close primary
    const refusalShell = [...screen.querySelectorAll("sb-dialog-shell")].find(
      (shell) => shell.querySelector(".sb-screen-cluster__refusal-footer") !== null
    );
    click(refusalShell?.querySelector("sb-dialog-shell sb-button-primary") ?? refusalShell?.querySelector("sb-button-primary"));
    await flush();
    expect(screen.refusalOpen).toBe(false);

    // A refusal that is not a version mismatch opens the titled error dialog
    // with its named sentence (issue 542) — never a bare `Pairing failed`.
    reply = { state: PAIRING_STATES.refused, attemptsLeft: null, reason: "not in the trust list" };
    await openPair();
    await submit();
    expect(screen.enterPeer).toBeNull();
    expect(screen.enterError).toBe("");
    const refusalDialog = screen.querySelector("sb-error-dialog");
    expect(refusalDialog?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      "Pairing failed"
    );
    expect(refusalDialog?.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      refusalReasonText("not in the trust list")
    );
    click(refusalDialog?.querySelector("sb-button-primary"));
    await flush();
    expect(screen.querySelector("sb-error-dialog")).toBeNull();

    // A failed command opens the explicit unknown error dialog too — never its message text.
    commandFails = true;
    await openPair();
    await submit();
    const commandDialog = screen.querySelector("sb-error-dialog");
    expect(commandDialog?.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      pairingFailureReasonText("unknown")
    );
    expect(commandDialog?.querySelector(".sb-dialog-form__body")?.textContent).not.toContain(
      "code expired"
    );
    expect(screen.enterCancelled).toBe(false);
  });

  it("supports keyboard navigation, backspace, paste overflow and non-digit rejection in the cells", async () => {
    const { screen } = await openEnterCode();
    const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    cells[0]!.focus();

    expect(keydown(cells[0]!, "ArrowRight").defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(cells[1]);
    expect(keydown(cells[1]!, "ArrowLeft").defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(cells[0]);
    expect(keydown(cells[0]!, "ArrowLeft").defaultPrevented).toBe(false);

    // A letter is rejected (preventDefault); a digit is allowed through.
    expect(keydown(cells[2]!, "x").defaultPrevented).toBe(true);
    expect(keydown(cells[2]!, "5").defaultPrevented).toBe(false);
    expect(keydown(cells[2]!, "Tab").defaultPrevented).toBe(false);

    // Backspace on an empty cell clears and focuses the previous one.
    cells[2]!.value = "";
    expect(keydown(cells[2]!, "Backspace").defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(cells[1]);
    expect(cells[1]?.value).toBe("");

    // Backspace on a filled cell (or on the first cell) is left to the browser.
    cells[1]!.value = "1";
    expect(keydown(cells[1]!, "Backspace").defaultPrevented).toBe(false);
    cells[0]!.value = "4";
    expect(keydown(cells[0]!, "Backspace").defaultPrevented).toBe(false);

    // ArrowRight at the last cell does nothing.
    cells[5]!.focus();
    expect(keydown(cells[5]!, "ArrowRight").defaultPrevented).toBe(false);

    // A paste longer than the remaining cells fills what fits and stops.
    typeInto(cells[4]!, "123456");
    await flush();
    expect(cells[4]?.value).toBe("1");
    expect(cells[5]?.value).toBe("2");

    // A single digit in the last cell does not try to focus a seventh cell.
    cells[5]!.value = "";
    typeInto(cells[5]!, "9");
    await flush();
    expect(cells[5]?.value).toBe("9");

    // An input event outside the code cells is ignored.
    const other = document.createElement("input");
    screen.append(other);
    typeInto(other, "7");
    await flush();
    // A keydown outside the code cells is ignored too.
    expect(keydown(other, "ArrowLeft").defaultPrevented).toBe(false);

    // Paste distributes the digits from the focused cell and stops at the last cell.
    const pasteOn = (target: EventTarget, text: string): Event => {
      const event = new Event("paste", { bubbles: true, cancelable: true });
      Object.defineProperty(event, "clipboardData", { value: { getData: () => text } });
      target.dispatchEvent(event);
      return event;
    };
    expect(pasteOn(cells[2]!, "41a89").defaultPrevented).toBe(true);
    await flush();
    expect(cells.slice(2).map((cell) => cell.value)).toEqual(["4", "1", "8", "9"]);
    // A paste with no digits leaves the cells alone, and a paste outside the
    // cells is ignored.
    expect(pasteOn(cells[0]!, "abc").defaultPrevented).toBe(false);
    expect(pasteOn(other, "41").defaultPrevented).toBe(false);
    // A paste event without clipboard data changes nothing.
    expect(cells[0]!.dispatchEvent(new Event("paste", { bubbles: true, cancelable: true }))).toBe(
      true
    );

    // Escape closes the enter-the-code dialog again.
    expect(screen.enterPeer).not.toBeNull();
    expect(keydown(screen, "Escape").defaultPrevented).toBe(true);
    await flush();
    expect(screen.enterPeer).toBeNull();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
  });

  it("drops a late pair answer after unmount and ignores double submits while busy", async () => {
    const pending = deferred<ClusterStateDto>();
    let pairs = 0;
    const { screen } = await openEnterCode(clusterStateFixture, (command) => {
      if (command !== "cluster_pair_with_code") return undefined;
      pairs += 1;
      return pending.promise;
    });
    const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    typeInto(cells[0]!, "418907");
    await flush();
    click(screen.querySelector("sb-dialog-shell sb-button-primary"));
    await flush();
    expect(pairs).toBe(1);
    // issue 515: while the code is in flight the primary reads `Pairing…` beside
    // the shared busy ring (style-guide §11 rule 4 — the word carries the state;
    // the ring is the shared `.sb-spinner` and is `aria-hidden`).
    const primary = screen.querySelector("sb-dialog-shell sb-button-primary");
    expect(primary?.textContent).toContain("Pairing…");
    const ring = primary?.querySelector<HTMLElement>(".sb-spinner");
    expect(ring?.classList.contains("sb-screen-cluster__spinner")).toBe(true);
    expect(ring?.getAttribute("aria-hidden")).toBe("true");
    expect(primary?.hasAttribute("disabled")).toBe(true);
    // A re-render while the code is still in flight keeps exactly one ring.
    screen.requestRender();
    await flush();
    expect(primary?.querySelectorAll(".sb-spinner")).toHaveLength(1);
    sendAction(screen, { name: CLUSTER_ACTIONS.pair });
    await flush();
    expect(pairs).toBe(1);
    expect(cells[0]?.disabled).toBe(true);

    Cluster.unmount();
    pending.reject({ message: "late failure", retryable: false });
    await flush();
  });

  it("drops a late pair failure and a late success after unmount", async () => {
    for (const outcome of ["success", "failure"] as const) {
      const pending = deferred<ClusterStateDto>();
      const { screen } = await openEnterCode(clusterStateFixture, (command) => {
        if (command !== "cluster_pair_with_code") return undefined;
        return pending.promise;
      });
      const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
      typeInto(cells[0]!, "418907");
      await flush();
      click(screen.querySelector("sb-dialog-shell sb-button-primary"));
      await flush();
      Cluster.unmount();
      if (outcome === "success") pending.resolve(connectedState());
      else pending.reject({ message: "wrong code", retryable: false });
      await flush();
      // The late answer is dropped: the unmounted screen keeps the busy dialog
      // it had at unmount — no error line, no closed dialog, no state applied.
      expect(screen.isConnected).toBe(false);
      expect(screen.enterPeer).not.toBeNull();
      expect(screen.enterError).toBe("");
      expect(screen.querySelector("sb-dialog-shell sb-button-primary")?.textContent).toContain(
        "Pairing…"
      );
    }
  });
});

describe("Cluster fixture session", () => {
  it("moves the cluster fixture state plausibly through the seven commands", async () => {
    const transport = createFixtureTransport("cluster");
    const start = (await transport("cluster_state")) as ClusterStateDto;
    expect(start.thisDevice.shortId).toBe("8f3c");

    // Connect / disconnect on a device that is not in the trust list (or not
    // known at all) changes nothing.
    const notPaired = (await transport("cluster_connect", {
      deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b"
    })) as ClusterStateDto;
    expect(notPaired.paired).toHaveLength(1);
    const unknown = (await transport("cluster_disconnect", { deviceId: "nobody" })) as ClusterStateDto;
    expect(unknown.paired).toHaveLength(1);

    const pairing = (await transport("cluster_start_pairing")) as ClusterStateDto;
    expect(pairing.pairing?.code).toBe("418907");
    expect(pairing.pairingOutcome).toBeNull();
    const cancelled = (await transport("cluster_cancel_pairing")) as ClusterStateDto;
    expect(cancelled.pairing).toBeNull();
    expect(cancelled.pairingOutcome).toEqual({
      state: "cancelled",
      attemptsLeft: null,
      reason: null
    });

    // issue 515: the harness mirrors the contract outcome — a wrong code keeps
    // the session and counts the remaining attempts, the tenth cancels it.
    const wrong = (await transport("cluster_pair_with_code", {
      deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b",
      code: "000000"
    })) as ClusterStateDto;
    expect(wrong.pairingOutcome).toEqual({ state: "wrong code", attemptsLeft: 9, reason: null });
    expect(wrong.paired).toHaveLength(1);
    const noCode = (await transport("cluster_pair_with_code", {
      deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b"
    })) as ClusterStateDto;
    expect(noCode.pairingOutcome).toEqual({ state: "wrong code", attemptsLeft: 8, reason: null });
    for (let index = 0; index < 7; index += 1) {
      await transport("cluster_pair_with_code", { deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b", code: "000000" });
    }
    const tenth = (await transport("cluster_pair_with_code", {
      deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b",
      code: "000000"
    })) as ClusterStateDto;
    expect(tenth.pairingOutcome).toEqual({ state: "cancelled", attemptsLeft: null, reason: null });

    const paired = (await transport("cluster_pair_with_code", {
      deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b",
      code: "418907"
    })) as ClusterStateDto;
    expect(paired.pairingOutcome).toEqual({ state: "paired", attemptsLeft: null, reason: null });
    expect(paired.paired.map((peer) => peer.deviceId)).toContain(
      "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b"
    );
    expect(paired.nearby[0]?.paired).toBe(true);

    const regrouped = (await transport("cluster_pair_with_code", {
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8",
      code: "418907"
    })) as ClusterStateDto;
    expect(regrouped.paired.every((peer) => peer.connected)).toBe(true);

    const disconnected = (await transport("cluster_disconnect", {
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8"
    })) as ClusterStateDto;
    expect(disconnected.paired.find((peer) => peer.deviceId.startsWith("a41f"))?.connected).toBe(
      false
    );
    const reconnected = (await transport("cluster_connect", {
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8"
    })) as ClusterStateDto;
    expect(reconnected.paired.find((peer) => peer.deviceId.startsWith("a41f"))?.connected).toBe(
      true
    );

    const unpairedNearby = (await transport("cluster_unpair", {
      deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b"
    })) as ClusterStateDto;
    expect(unpairedNearby.paired.map((peer) => peer.deviceId)).not.toContain(
      "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b"
    );
    expect(unpairedNearby.nearby.find((peer) => peer.deviceId.startsWith("b07d"))?.paired).toBe(
      false
    );

    const unpaired = (await transport("cluster_unpair", {
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8"
    })) as ClusterStateDto;
    expect(unpaired.paired).toEqual([]);
    // A missing deviceId is a no-op rather than a crash.
    const noop = (await transport("cluster_unpair", {})) as ClusterStateDto;
    expect(noop.thisDevice.id).toBe(start.thisDevice.id);

    // CLU-02 (issue 544): forgetting a refused peer drops its row and clears
    // the refusal reason of its NEARBY row.
    const refusedTransport = createFixtureTransport("cluster-refused");
    const refusedStart = (await refusedTransport("cluster_state")) as ClusterStateDto;
    const refusedPeer = refusedStart.refused[0];
    if (refusedPeer === undefined) throw new Error("refused fixture has no refused peer");
    const forgotten = (await refusedTransport("cluster_unpair", {
      deviceId: refusedPeer.deviceId
    })) as ClusterStateDto;
    expect(forgotten.refused.map((peer) => peer.deviceId)).not.toContain(refusedPeer.deviceId);
    expect(
      forgotten.nearby.find((peer) => peer.deviceId === refusedPeer.deviceId)?.refusedReason
    ).toBeNull();
  });
});

describe("Cluster row actions", () => {
  it("sends cluster_connect / cluster_disconnect / cluster_unpair with the row's deviceId", async () => {
    const state = connectedState();
    const { calls, transport } = recordingTransport((command) => {
      if (isClusterRead(command)) return Promise.resolve(structuredClone(state));
      if (command === "cluster_connect" || command === "cluster_disconnect" || command === "cluster_unpair") {
        return Promise.resolve(structuredClone(state));
      }
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    click(rowAction(screen, "nearby", "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b", "Connect"));
    await flush();
    expect(calls.find((call) => call.command === "cluster_connect")?.args).toEqual({
      deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b"
    });

    click(rowAction(screen, "paired", "a41f0b2c3d4e5f60718293a4b5c6d7e8", "Disconnect"));
    await flush();
    expect(calls.find((call) => call.command === "cluster_disconnect")?.args).toEqual({
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8"
    });

    click(rowAction(screen, "paired", "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b", "Connect"));
    await flush();
    expect(
      calls.filter((call) => call.command === "cluster_connect").map((call) => call.args)
    ).toContainEqual({ deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b" });

    click(rowAction(screen, "paired", "a41f0b2c3d4e5f60718293a4b5c6d7e8", "Unpair"));
    await flush();
    expect(calls.find((call) => call.command === "cluster_unpair")?.args).toEqual({
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8"
    });
  });

  it("lets a refused row forget its peer and pair again when the peer is nearby (CLU-02, issue 544)", async () => {
    const state = stateOf(clusterStateRefusedFixture);
    const thinkpad = state.refused[0];
    const oldPhone = state.refused[1];
    if (thinkpad === undefined || oldPhone === undefined) {
      throw new Error("fixture has no refused peers");
    }
    const { calls, transport } = recordingTransport((command, args) => {
      if (isClusterRead(command)) return Promise.resolve(structuredClone(state));
      if (command === "cluster_unpair") {
        const deviceId = String(args?.deviceId ?? "");
        state.refused = state.refused.filter((peer) => peer.deviceId !== deviceId);
        const nearby = state.nearby.find((peer) => peer.deviceId === deviceId);
        if (nearby !== undefined) nearby.refusedReason = null;
        return Promise.resolve(structuredClone(state));
      }
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    // The refused peer that is nearby offers the path forward beside its undo.
    click(rowAction(screen, "refused", thinkpad.deviceId, "Pair…"));
    await flush();
    expect(screen.enterPeer?.deviceId).toBe(thinkpad.deviceId);
    expect(screen.querySelector(".sb-screen-cluster__code-shell")).not.toBeNull();
    keydown(screen, "Escape");
    await flush();
    expect(screen.enterPeer).toBeNull();

    // Forget sends the existing `cluster_unpair` with the refused device id.
    click(rowAction(screen, "refused", thinkpad.deviceId, "Forget"));
    await flush();
    expect(calls.find((call) => call.command === "cluster_unpair")?.args).toEqual({
      deviceId: thinkpad.deviceId
    });
    expect(
      screen.querySelector(`.sb-screen-cluster__row[data-kind="refused"][data-device-id="${thinkpad.deviceId}"]`)
    ).toBeNull();
    // The peer stays in NEARBY as a plain discoverable device, not a refusal.
    const nearby = screen.querySelector(
      `.sb-screen-cluster__row[data-kind="nearby"][data-device-id="${thinkpad.deviceId}"]`
    );
    expect(nearby?.querySelector("sb-cluster-row-phone")?.getAttribute("state")).toBe("nearby");
    expect(nearby?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).not.toContain(
      "not in the trust list"
    );

    // Forgetting the last refused-only peer removes the REFUSED section.
    click(rowAction(screen, "refused", oldPhone.deviceId, "Forget"));
    await flush();
    expect(calls.filter((call) => call.command === "cluster_unpair")).toHaveLength(2);
    expect(screen.querySelectorAll('.sb-screen-cluster__row[data-kind="refused"]')).toHaveLength(0);
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual([
      "This device",
      "Nearby",
      "Paired devices",
      "Replication",
      "What trust means"
    ]);
  });

  it("keeps a refusal beside a pairing as a note on the paired row, not a second device (CLU-02, issue 544)", async () => {
    const state = defaultState();
    const pixel = state.paired[0];
    if (pixel === undefined) throw new Error("fixture has no paired peer");
    state.refused = [
      {
        deviceId: pixel.deviceId,
        name: pixel.name,
        platform: pixel.platform,
        askedAtMs: 1798340000000,
        reason: "not in the trust list"
      }
    ];
    const { screen } = await mountReady(state);

    // The refusal is meta on the paired row: the pairing keeps its state and
    // its `Unpair`, and no extra refused row is rendered.
    const pairedRow = screen.querySelector('.sb-screen-cluster__row[data-kind="paired"]');
    const rowEl = pairedRow?.querySelector("sb-cluster-row-phone");
    expect(rowEl?.getAttribute("state")).toBe("connected");
    expect(rowEl?.getAttribute("meta")).toContain("refused — not in the trust list");
    expect(rowEl?.getAttribute("meta")).toContain("asked ");
    expect(
      [...(pairedRow?.querySelectorAll("sb-button-secondary") ?? [])].map((b) =>
        b.textContent?.trim()
      )
    ).toEqual(["Disconnect", "Unpair"]);
    expect(screen.querySelectorAll('.sb-screen-cluster__row[data-kind="refused"]')).toHaveLength(0);
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual([
      "Members",
      "Quorum",
      "Leases",
      "Known",
      "This device",
      "Nearby",
      "Paired devices",
      "Replication",
      "What trust means"
    ]);
  });

  it("renders the row action inside the row element, beside the state word (issue 513)", async () => {
    const compact = await mountReady();
    const nearby = compact.screen.querySelector('.sb-screen-cluster__row[data-kind="nearby"]');
    // One child per row: the row component itself — never a sibling action bar.
    expect(nearby?.children.length).toBe(1);
    expect(nearby?.querySelector(".sb-screen-cluster__row-actions")).toBeNull();
    expect(
      nearby?.querySelector(
        "sb-cluster-row-phone .sb-cluster-row-phone__trail .sb-cluster-row-phone__action sb-button-secondary"
      )?.textContent
    ).toBe("Pair…");
    const paired = compact.screen.querySelector('.sb-screen-cluster__row[data-kind="paired"]');
    expect(
      [...(paired?.querySelector(".sb-cluster-row-phone__action")?.children ?? [])].map(
        (child) => child.textContent
      )
    ).toEqual(["Disconnect", "Unpair"]);
    // A row without an action leaves its slot empty.
    const self = compact.screen.querySelector('.sb-screen-cluster__row[data-kind="this"]');
    expect(self?.querySelector(".sb-cluster-row-phone__action")?.children.length).toBe(0);
    Cluster.unmount();

    const wide = await mountReady(clusterStateFixture, { wide: true });
    const wideNearby = wide.screen.querySelector('.sb-screen-cluster__row[data-kind="nearby"]');
    expect(wideNearby?.children.length).toBe(1);
    expect(
      wideNearby?.querySelector(".sb-cluster-row-wide__action sb-button-secondary")?.textContent
    ).toBe("Pair…");
    expect(
      wide.screen.querySelector(
        '.sb-screen-cluster__row[data-kind="paired"] sb-cluster-row-wide .sb-cluster-row-wide__action'
      )?.children.length
    ).toBe(2);
    Cluster.unmount();
  });

  it("shows a failed action at its control and never at the page foot (issue 515)", async () => {
    const state = defaultState();
    const pixel = state.paired[0];
    if (pixel === undefined) throw new Error("fixture has no paired peer");
    const tab = state.nearby[0];
    if (tab === undefined) throw new Error("fixture has no nearby peer");
    pixel.connected = false; // the paired row offers `Connect` then
    tab.paired = true;
    tab.connected = false; // the NEARBY row offers `Connect` too
    let disconnectFails = true;
    const { transport } = recordingTransport((command) => {
      if (isClusterRead(command)) return Promise.resolve(structuredClone(state));
      if (command === "cluster_connect") {
        return Promise.reject({ message: "link refused", retryable: true });
      }
      if (command === "cluster_disconnect" && disconnectFails) {
        return Promise.reject({ message: "disconnect refused", retryable: false });
      }
      if (command === "cluster_unpair") {
        return Promise.reject({ message: "unpair refused", retryable: false });
      }
      if (command === "cluster_start_pairing") {
        return Promise.reject({ message: "cannot listen", retryable: false });
      }
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    // The row action fails: the line sits under its own row, inside its list.
    click(rowAction(screen, "paired", "a41f0b2c3d4e5f60718293a4b5c6d7e8", "Connect"));
    await flush();
    expect(screen.rowError).toEqual({
      kind: "paired",
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8",
      message: "link refused"
    });
    const line = screen.querySelector<HTMLElement>(".sb-screen-cluster__action-error");
    expect(line?.textContent).toBe("link refused");
    expect(line?.getAttribute("role")).toBe("alert");
    expect(line?.parentElement?.className).toContain("sb-screen-cluster__paired-list");
    expect(line?.previousElementSibling?.getAttribute("data-device-id")).toBe(
      "a41f0b2c3d4e5f60718293a4b5c6d7e8"
    );
    // Nothing at the page foot: no paragraph beside the sections or the pair button.
    expect(
      screen.querySelector(".sb-screen-cluster__body > .sb-screen-cluster__action-error")
    ).toBeNull();

    // The NEARBY row's own action fails too: its line sits in that list.
    click(rowAction(screen, "nearby", "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b", "Connect"));
    await flush();
    expect(screen.rowError).toEqual({
      kind: "nearby",
      deviceId: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b",
      message: "link refused"
    });
    expect(
      screen.querySelector(".sb-screen-cluster__nearby-list .sb-screen-cluster__action-error")
        ?.textContent
    ).toBe("link refused");
    expect(screen.querySelectorAll(".sb-screen-cluster__action-error")).toHaveLength(1);

    // A failed `Pair a device` opens the DSN-13 notice dialog: `Pairing failed`
    // with the reason, one `Close`, no footer line — and the row line clears.
    click(screen.querySelector(".sb-screen-cluster__pair"));
    await flush();
    expect(screen.refusalOpen).toBe(true);
    expect(screen.rowError).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__action-error")).toBeNull();
    const dialog = screen.querySelector("sb-dialog-shell sb-dialog-form");
    expect(dialog?.querySelector(".sb-dialog-form__title")?.textContent).toBe("Pairing failed");
    expect(dialog?.querySelector(".sb-dialog-form__body")?.textContent).toBe("cannot listen");
    expect(dialog?.querySelector<HTMLElement>(".sb-screen-cluster__refusal-footer")?.hidden).toBe(
      true
    );
    expect(dialog?.querySelector("sb-button-primary")?.textContent?.trim()).toBe("Close");
    // Escape closes the notice; the screen stays in its ready state.
    keydown(screen, "Escape");
    await flush();
    expect(screen.refusalOpen).toBe(false);
    expect(screen.getAttribute("data-phase")).toBe("ready");

    // A failed unpair line replaces it with the next action's failure.
    click(rowAction(screen, "paired", "a41f0b2c3d4e5f60718293a4b5c6d7e8", "Unpair"));
    await flush();
    expect(screen.rowError).toEqual({
      kind: "paired",
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8",
      message: "unpair refused"
    });
    // A connected paired row offers `Disconnect`; its failure lands under it too.
    pixel.connected = true;
    screen.applyState(structuredClone(state));
    await flush();
    click(rowAction(screen, "paired", "a41f0b2c3d4e5f60718293a4b5c6d7e8", "Disconnect"));
    await flush();
    expect(screen.rowError?.message).toBe("disconnect refused");
    expect(screen.querySelector(".sb-screen-cluster__action-error")?.textContent).toBe(
      "disconnect refused"
    );
    // And the next successful action clears it — the fixture's disconnect answer
    // turns the row `not reachable` (no keepalive age) before the refresh.
    disconnectFails = false;
    click(rowAction(screen, "paired", "a41f0b2c3d4e5f60718293a4b5c6d7e8", "Disconnect"));
    await flush();
    expect(screen.rowError).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__action-error")).toBeNull();

    // A failed Forget sits under its refused row too (CLU-02, issue 544).
    click(rowAction(screen, "refused", "c5e2f7a1b3d4e5f60718293a4b5c6d7e", "Forget"));
    await flush();
    expect(screen.rowError).toEqual({
      kind: "refused",
      deviceId: "c5e2f7a1b3d4e5f60718293a4b5c6d7e",
      message: "unpair refused"
    });
    const refusedError = screen.querySelector(
      ".sb-screen-cluster__refused-list .sb-screen-cluster__action-error"
    );
    expect(refusedError?.textContent).toBe("unpair refused");
    expect(refusedError?.previousElementSibling?.getAttribute("data-device-id")).toBe(
      "c5e2f7a1b3d4e5f60718293a4b5c6d7e"
    );
  });

  it("drops a late action answer after unmount (both outcomes)", async () => {
    for (const outcome of ["resolve", "reject"] as const) {
      const pending = deferred<ClusterStateDto>();
      const { transport } = recordingTransport((command) => {
        if (isClusterRead(command)) return Promise.resolve(defaultState());
        if (command === "cluster_start_pairing") return pending.promise;
        return undefined;
      });
      setTransport(transport);
      const { screen } = mountScreen();
      await flush();
      click(screen.querySelector(".sb-screen-cluster__pair"));
      await flush();
      Cluster.unmount();
      if (outcome === "resolve") pending.resolve(pairingState());
      else pending.reject({ message: "late", retryable: false });
      await flush();
      // The late answer is dropped: the detached screen keeps the state it had
      // at unmount — no pairing session from the resolved answer, no pairing
      // error line from the rejected one.
      expect(screen.isConnected).toBe(false);
      expect(screen.dto?.pairing).toBeNull();
      expect(screen.pairingError).toBe("");
    }
  });

  it("ignores actions without a row, with a route detail or without a detail object", async () => {
    const { calls, transport } = recordingTransport();
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    const before = calls.length;

    // No device id on the target: connect / unpair / openPair stay no-ops.
    sendAction(screen, { name: CLUSTER_ACTIONS.connect });
    sendAction(screen, { name: CLUSTER_ACTIONS.disconnect });
    sendAction(screen, { name: CLUSTER_ACTIONS.unpair });
    sendAction(screen, { name: CLUSTER_ACTIONS.openPair });
    // A routed detail is the screen's own re-emit: ignored here.
    sendAction(screen, { name: CLUSTER_ACTIONS.connect, route: "cluster" });
    // No detail at all (happy-dom: detail === null).
    screen.dispatchEvent(new CustomEvent("sb-action", { bubbles: true }));
    // Unknown action falls through.
    sendAction(screen, { name: "somethingElse" });
    await flush();
    expect(calls).toHaveLength(before);

    // cancelPair while no dialog is open and closeRefusal while closed are no-ops.
    sendAction(screen, { name: CLUSTER_ACTIONS.cancelPair });
    sendAction(screen, { name: CLUSTER_ACTIONS.closeRefusal });
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
  });

  it("Escape without an open dialog and a late-answer guard on the read retry", async () => {
    const { calls, transport } = recordingTransport();
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    keydown(screen, "Escape");
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();

    const before = calls.filter((call) => isClusterRead(call.command)).length;
    // Toggle right then left: an action on the code list after it closed is a no-op.
    click(rowAction(screen, "nearby", "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b", "Pair…"));
    await flush();
    sendAction(screen, { name: CLUSTER_ACTIONS.cancelPair });
    await flush();
    expect(screen.enterPeer).toBeNull();

    // `openPair` for a peer that is not pairable (route a stray row id) is ignored.
    sendAction(screen.querySelector('.sb-screen-cluster__row[data-kind="paired"]') as Element, {
      name: CLUSTER_ACTIONS.openPair,
      deviceId: "nope"
    });
    await flush();
    expect(screen.enterPeer).toBeNull();
    expect(calls.filter((call) => isClusterRead(call.command)).length).toBeGreaterThanOrEqual(before);
  });
});

describe("Cluster replication status (CLU-23, DSN-10)", () => {
  const replicationState = (): ClusterStateDto => stateOf(clusterStateReplicationFixture);

  it("words the four replication states and keeps an unknown word", () => {
    expect(replicationStateWord("current")).toBe("current");
    expect(replicationStateWord("pending")).toBe("pending");
    expect(replicationStateWord("stale")).toBe("stale");
    expect(replicationStateWord("blocked")).toBe("blocked");
    expect(replicationStateWord("queued")).toBe("queued");
    expect(replicationStateWord(null)).toBe("");
  });

  it("prints the pending count as `<n> pending` and never an error", () => {
    expect(pendingCountText(0)).toBe("0 pending");
    expect(pendingCountText(3)).toBe("3 pending");
    expect(pendingCountText(Number.NaN)).toBe("0 pending");
    expect(pendingCountText(-2)).toBe("0 pending");
    expect(pendingCountText(null)).toBe("0 pending");
  });

  it("prints LAST CONVERGED from lastConvergedAtMs on the 24-hour clock or the dash", () => {
    const at = new Date(2026, 11, 23, 10, 42, 7).getTime();
    expect(lastConvergedText({ state: "current", pendingCount: 0, lastConvergedAtMs: at, lastHlc: null })).toBe(
      "LAST CONVERGED 10:42:07"
    );
    expect(lastConvergedText({ state: "blocked", pendingCount: 2, lastConvergedAtMs: null, lastHlc: null })).toBe(
      "LAST CONVERGED —"
    );
    expect(lastConvergedClockText({ state: "blocked", pendingCount: 2, lastConvergedAtMs: null, lastHlc: null })).toBe(
      "—"
    );
    expect(lastConvergedText(null)).toBe("LAST CONVERGED —");
  });

  it("renders the REPLICATION section per paired peer with the current and stale words (connected set)", async () => {
    const { screen } = await mountReady(clusterStateConnectedFixture);
    const rows = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="replication"]')];
    expect(rows).toHaveLength(2);
    expect(rows.map((row) => row.querySelector("sb-cluster-row-phone")?.getAttribute("state"))).toEqual([
      "current",
      "stale"
    ]);
    const first = rows[0]?.querySelector("sb-cluster-row-phone");
    expect(first?.getAttribute("name")).toBe("Pixel 8");
    expect(first?.getAttribute("meta")).toContain(
      `LAST CONVERGED ${formatClockTimeSeconds(1798342697318)}`
    );
    expect(first?.getAttribute("meta")).toContain("0 pending");
    expect(rows[1]?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toContain("0 pending");
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__empty")?.hidden).toBe(true);
  });

  it("renders pending with its count and blocked with the never-converged dash", async () => {
    const { screen } = await mountReady(clusterStateReplicationFixture);
    const rows = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="replication"]')];
    expect(rows.map((row) => row.querySelector("sb-cluster-row-phone")?.getAttribute("state"))).toEqual([
      "pending",
      "blocked"
    ]);
    const pending = rows[0]?.querySelector("sb-cluster-row-phone");
    expect(pending?.getAttribute("meta")).toContain("3 pending");
    expect(pending?.getAttribute("meta")).toContain(
      `LAST CONVERGED ${formatClockTimeSeconds(1798342697318)}`
    );
    const blocked = rows[1]?.querySelector("sb-cluster-row-phone");
    expect(blocked?.getAttribute("meta")).toContain("2 pending");
    expect(blocked?.getAttribute("meta")).toContain("LAST CONVERGED — · 2 pending");
  });

  it("renders the REPLICATION table in wide under the discovery subtitle and keeps no replaced-value line", async () => {
    vi.setSystemTime(1798342699318);
    const { screen, headers } = await mountReady(clusterStateFixture, { wide: true });
    expect(headers.at(-1)).toEqual({
      title: "Cluster",
      subtitle: "on local network · no server, no internet"
    });
    expect(screen.querySelector(".sb-screen-cluster__reconverged")).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__hlc")).toBeNull();
    const row = screen.querySelector('.sb-screen-cluster__row[data-kind="replication"] sb-cluster-row-wide');
    expect(row?.getAttribute("name")).toBe("Pixel 8");
    expect(row?.getAttribute("data-role")).toBe("phone");
    // The wide row prints the bare 24-hour clock under the column caption.
    expect(row?.getAttribute("owns")).toBe(formatClockTimeSeconds(1798342697318));
    expect(row?.getAttribute("controls")).toBe("0 pending");
    expect(row?.getAttribute("state")).toBe("current");
    const caption = screen.querySelector<HTMLElement>(".sb-screen-cluster__replication-caption");
    expect(caption?.hidden).toBe(false);
    expect(caption?.textContent).toBe("LAST CONVERGED · PENDING · STATE");

    // The connected set: both peers carry rows; the stale row keeps its clock.
    Cluster.unmount();
    document.body.replaceChildren();
    const plain = await mountReady(clusterStateConnectedFixture, { wide: true });
    expect(plain.headers.at(-1)).toEqual({
      title: "Cluster",
      subtitle: "on local network · no server, no internet"
    });
    const rows = [...plain.screen.querySelectorAll('.sb-screen-cluster__row[data-kind="replication"] sb-cluster-row-wide')];
    expect(rows.map((entry) => entry.getAttribute("state"))).toEqual(["current", "stale"]);
    expect(rows[1]?.getAttribute("owns")).toBe(formatClockTimeSeconds(1798342600000));
    expect(rows[1]?.getAttribute("controls")).toBe("0 pending");
  });

  it("shows the honest empty note in the REPLICATION section while nothing is paired", async () => {
    const { screen } = await mountReady(clusterStateEmptyFixture);
    const section = [...screen.querySelectorAll("section")].find(
      (entry) => entry.querySelector(".sb-section-label__label")?.textContent === "Replication"
    );
    expect(section).toBeDefined();
    const note = section?.querySelector<HTMLElement>(".sb-screen-cluster__replicated-empty");
    expect(note?.hidden).toBe(false);
    expect(note?.textContent).toBe(
      "No paired device yet — replication runs only between paired devices."
    );
    expect(section?.querySelector<HTMLElement>(".sb-screen-cluster__replication-list")?.hidden).toBe(
      true
    );
  });

  it("rebuilds the replication rows when the state changes and keeps them across an identical poll", async () => {
    const { screen } = await mountReady(clusterStateReplicationFixture);
    const firstRow = screen.querySelector('.sb-screen-cluster__row[data-kind="replication"]');
    screen.applyState(replicationState());
    await flush();
    expect(screen.querySelector('.sb-screen-cluster__row[data-kind="replication"]')).toBe(firstRow);

    const next = replicationState();
    const peer = next.paired[0];
    if (peer === undefined) throw new Error("fixture needs a paired peer");
    peer.replication.state = "current";
    peer.replication.pendingCount = 0;
    const reconvergedPeerState = next.paired[1];
    if (reconvergedPeerState !== undefined) {
      reconvergedPeerState.replication.state = "current";
      reconvergedPeerState.replication.pendingCount = 0;
      reconvergedPeerState.replication.lastConvergedAtMs = 1798342697318;
      reconvergedPeerState.replication.lastHlc = {
        physMs: 1798342697318,
        logical: 1,
        deviceShortId: "8f3c"
      };
    }
    screen.applyState(next);
    await flush();
    const rows = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="replication"]')];
    expect(rows.map((row) => row.querySelector("sb-cluster-row-phone")?.getAttribute("state"))).toEqual([
      "current",
      "current"
    ]);
    expect(rows[0]?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toContain("0 pending");
  });

  it("words WHAT TRUST MEANS with the replication truth instead of the MVP sentence", async () => {
    const { screen } = await mountReady();
    const trust = [...screen.querySelectorAll(".sb-screen-cluster__trust-line")].map(
      (entry) => entry.textContent
    );
    expect(trust).toEqual(TRUST_KEYS.map((key) => t(key)));
    expect(trust).toHaveLength(6);
    expect(trust.at(-1)).toBe(
      "Replication copies the whole store, not a subset — rides, settings, athlete values, templates, plans. Once converged, any one device runs alone."
    );
    expect(trust.join(" ")).not.toContain("do not move yet");
  });
});

describe("Cluster session block (CS-12: MEMBERS, QUORUM, LEASES, KNOWN, notice band)", () => {
  const NOTICE_KEYS_LIST: readonly StringKey[] = [
    "screens.cluster.session.notice.role_change",
    "screens.cluster.session.notice.link_step",
    "screens.cluster.session.notice.quorum_loss",
    "screens.cluster.session.notice.quorum_restored",
    "screens.cluster.session.notice.controller_change",
    "screens.cluster.session.notice.peripheral_lost",
    "screens.cluster.session.notice.claim_conflict",
    "screens.cluster.session.notice.no_eligible_main",
    "screens.cluster.session.notice.pairing_request",
    "screens.cluster.session.notice.record_only"
  ];

  const sessionOf = (state: ClusterStateDto): NonNullable<ClusterStateDto["session"]> => {
    const session = state.session;
    if (session === null || session === undefined) throw new Error("fixture has no session");
    return session;
  };

  it("maps the session words and passes unknown words through", () => {
    expect(roleWord("main")).toBe("Main");
    expect(roleWord("mirrored")).toBe("Mirrored");
    expect(roleWord("joining")).toBe("joining");
    expect(roleWord("lost")).toBe("lost");
    expect(roleWord("displayOnly")).toBe("display only");
    expect(roleWord("odd")).toBe("odd");
    expect(presenceWord("current")).toBe("current");
    expect(presenceWord("silent")).toBe("silent");
    expect(presenceWord("odd")).toBe("odd");
    expect(capabilityWord("control")).toBe("control");
    expect(capabilityWord("read")).toBe("read");
    expect(capabilityWord("odd")).toBe("odd");
    expect(leaseStateWord("permit")).toBe("permit");
    expect(leaseStateWord("halted")).toBe("halted");
    expect(leaseStateWord("stale")).toBe("stale");
    expect(leaseStateWord("lost")).toBe("lost · re-claim");
    expect(leaseStateWord("odd")).toBe("odd");
    expect(permitTtlText(2100)).toBe("2.1 s left");
    expect(permitTtlText(0)).toBe("0.0 s left");
    expect(permitTtlText(-40)).toBe("0.0 s left");
    expect(permitTtlText(Number.NaN)).toBe("0.0 s left");
    expect(quorumChipText({ members: 3, quorum: 2, held: true, pair: false })).toBe("Quorum 2 of 3");
    expect(quorumChipText({ members: 2, quorum: 1, held: true, pair: true })).toBe(
      "Quorum 1 of 2 · pair"
    );
    expect(deviceKindWord("trainer")).toBe("Trainer");
    expect(deviceKindWord("heart_rate")).toBe("Heart rate");
    expect(deviceKindWord("power")).toBe("Power");
    expect(deviceKindWord("cadence")).toBe("Cadence");
    expect(deviceKindWord("speed")).toBe("Speed");
    expect(deviceKindWord("odd")).toBe("odd");
    expect(ownsText(["trainer", "heart_rate"])).toBe("Trainer, Heart rate");
    expect(ownsText([])).toBe("—");
    for (const key of NOTICE_KEYS_LIST) {
      const kind = key.split(".").at(-1) ?? "";
      expect(noticeText(kind)).toBe(t(key));
    }
    expect(noticeText("odd")).toBe("odd");
  });

  it("renders the pre-ride session: MEMBERS, the pair chip, LEASES without an active permit and the read-only KNOWN list", async () => {
    const { screen } = await mountReady();
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels.slice(0, 4)).toEqual(["Members", "Quorum", "Leases", "Known"]);

    // CLU-03: the membership rows carry role, presence and transport — and no
    // device rating (NFR-55).
    const members = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="member"]')];
    expect(members).toHaveLength(2);
    const first = members[0]?.querySelector("sb-cluster-row-phone");
    expect(first?.getAttribute("name")).toBe("LP-XPS 15");
    expect(first?.getAttribute("meta")).toBe("laptop · Main · Wired");
    expect(first?.getAttribute("state")).toBe("current");
    expect(members[1]?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe(
      "phone · Mirrored · Wi-Fi"
    );
    expect(members.every((row) => row.querySelector("sb-button-secondary") === null)).toBe(true);
    const memberText = members.map((row) => row.textContent ?? "").join(" ").toLowerCase();
    expect(memberText).not.toContain("weight");
    expect(memberText).not.toContain("reach");
    expect(memberText).not.toContain("score");

    // CLU-06: the pair chip and the CLU-20 `STORE —` line.
    expect(screen.querySelector(".sb-screen-cluster__quorum-chip")?.textContent).toBe(
      "Quorum 1 of 2 · pair"
    );
    expect(screen.querySelector(".sb-screen-cluster__quorum-state")?.textContent).toBe("held");
    expect(screen.querySelector(".sb-screen-cluster__quorum-role")?.textContent).toBe(
      "This device · Main"
    );
    const reconnect = screen.querySelector<HTMLElement>(".sb-screen-cluster__quorum-reconnect");
    expect(reconnect?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-cluster__store")?.textContent).toBe(
      "STORE — complete replica on every member · any one device works alone with the others off · a joiner is complete when its snapshot lands"
    );

    // CLU-07 / CLU-15: nothing is written, so the row shows NO active permit.
    const lease = screen.querySelector('.sb-screen-cluster__lease[data-kind="lease"]');
    expect(lease?.getAttribute("data-peripheral-id")).toBe("tacx-neo-2t");
    expect(lease?.getAttribute("data-state")).toBe("permit");
    expect(lease?.querySelector(".sb-screen-cluster__lease-name")?.textContent).toBe("Tacx NEO 2T");
    expect(lease?.querySelector(".sb-screen-cluster__lease-owner")?.textContent).toBe(
      "LP-XPS 15 · control"
    );
    expect(lease?.querySelector(".sb-screen-cluster__lease-permit")?.textContent).toBe(
      "no permit"
    );
    expect(lease?.querySelector(".sb-screen-cluster__lease-state")?.textContent).toBe("permit");
    const bars = [...(lease?.querySelectorAll(".sb-screen-cluster__bar") ?? [])];
    expect(bars.map((bar) => bar.getAttribute("data-lit"))).toEqual(["true", "true", "true"]);
    expect(lease?.querySelector(".sb-screen-cluster__bars")?.getAttribute("aria-label")).toBe(
      "link score 3 of 3"
    );

    // Q66 = b: the remembered list is read-only — no control, no score.
    const known = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="known"]')];
    expect(known).toHaveLength(1);
    const knownRow = known[0]?.querySelector("sb-cluster-row-phone");
    expect(knownRow?.getAttribute("name")).toBe("Wahoo Kickr");
    expect(knownRow?.getAttribute("meta")).toBe("Trainer · remembered by LP-XPS 15");
    expect(known[0]?.querySelector("sb-button-secondary")).toBeNull();
    expect(known[0]?.querySelector(".sb-screen-cluster__bars")).toBeNull();

    // No notice: the reserved band stays (56 px) and holds nothing.
    const band = screen.querySelector<HTMLElement>(".sb-screen-cluster__band");
    expect(band).not.toBeNull();
    expect(band?.getAttribute("data-notice")).toBe("");
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__notice")?.hidden).toBe(true);
  });

  it("renders the running session with the active permit and the notice band", async () => {
    const { screen } = await mountReady(connectedState());
    const notice = screen.querySelector<HTMLElement>(".sb-screen-cluster__notice");
    expect(notice?.hidden).toBe(false);
    expect(notice?.getAttribute("data-kind")).toBe("role_change");
    expect(notice?.getAttribute("data-severity")).toBe("info");
    expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe(
      t("screens.cluster.session.notice.role_change")
    );
    expect(screen.querySelector(".sb-screen-cluster__quorum-chip")?.textContent).toBe(
      "Quorum 2 of 3"
    );
    // CLU-07: the owner + active permit with fence and TTL state.
    const lease = screen.querySelector('.sb-screen-cluster__lease[data-kind="lease"]');
    expect(lease?.querySelector(".sb-screen-cluster__lease-permit")?.textContent).toBe(
      "permit · fence 7 · 2.1 s left"
    );
    expect(screen.querySelectorAll('.sb-screen-cluster__row[data-kind="member"]')).toHaveLength(3);
    expect(screen.querySelectorAll('.sb-screen-cluster__row[data-kind="known"]')).toHaveLength(2);

    // The 1 Hz poll rebuilds only when a field changed: a new TTL updates the row.
    const next = connectedState();
    const nextSession = sessionOf(next);
    const permit = nextSession.leases[0]?.activePermit ?? null;
    if (permit === null) throw new Error("fixture lease has no permit");
    permit.expiresInMs = 900;
    screen.applyState(next);
    await flush();
    expect(
      screen.querySelector(".sb-screen-cluster__lease-permit")?.textContent
    ).toBe("permit · fence 7 · 0.9 s left");
  });

  it("holds one notice in the band and follows the newest kind", async () => {
    const { screen } = await mountReady(connectedState());
    expect(screen.querySelectorAll(".sb-screen-cluster__notice")).toHaveLength(1);
    const state = connectedState();
    const session = sessionOf(state);
    session.notice = { kind: "no_eligible_main", severity: "warning", atMs: 1798342700000 };
    screen.applyState(state);
    await flush();
    expect(screen.querySelectorAll(".sb-screen-cluster__notice")).toHaveLength(1);
    const notice = screen.querySelector<HTMLElement>(".sb-screen-cluster__notice");
    expect(notice?.getAttribute("data-kind")).toBe("no_eligible_main");
    expect(notice?.getAttribute("data-severity")).toBe("warning");
    expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe(
      t("screens.cluster.session.notice.no_eligible_main")
    );
    session.notice = null;
    screen.applyState(state);
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__notice")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe("");
  });

  it("words every notice kind in the band", async () => {
    const { screen } = await mountReady(connectedState());
    for (const key of NOTICE_KEYS_LIST) {
      const kind = key.split(".").at(-1) ?? "";
      const state = connectedState();
      sessionOf(state).notice = { kind, severity: "warning", atMs: 1798342700000 };
      screen.applyState(state);
      await flush();
      expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe(t(key));
      expect(
        screen.querySelector<HTMLElement>(".sb-screen-cluster__notice")?.getAttribute("data-kind")
      ).toBe(kind);
    }
  });

  it("states reconnecting cluster, no quorum and a lost peripheral", async () => {
    const state = connectedState();
    const session = sessionOf(state);
    session.reconnecting = true;
    session.quorum = { members: 3, quorum: 2, held: false, pair: false };
    session.notice = { kind: "quorum_loss", severity: "warning", atMs: 1798342700000 };
    const lease = session.leases[0];
    if (lease === undefined) throw new Error("fixture has no lease");
    lease.activePermit = null;
    lease.state = "lost";
    const { screen } = await mountReady(state);

    const reconnect = screen.querySelector<HTMLElement>(".sb-screen-cluster__quorum-reconnect");
    expect(reconnect?.hidden).toBe(false);
    expect(reconnect?.textContent).toBe("reconnecting cluster");
    expect(screen.querySelector(".sb-screen-cluster__quorum-chip")?.textContent).toBe(
      "Quorum 2 of 3"
    );
    const chip = screen.querySelector<HTMLElement>(".sb-screen-cluster__quorum-chip");
    expect(chip?.getAttribute("data-held")).toBe("false");
    const quorumState = screen.querySelector<HTMLElement>(".sb-screen-cluster__quorum-state");
    expect(quorumState?.textContent).toBe("no quorum");
    expect(quorumState?.getAttribute("data-held")).toBe("false");
    const row = screen.querySelector('.sb-screen-cluster__lease[data-kind="lease"]');
    expect(row?.getAttribute("data-state")).toBe("lost");
    expect(row?.querySelector(".sb-screen-cluster__lease-state")?.textContent).toBe(
      "lost · re-claim"
    );
    expect(row?.querySelector(".sb-screen-cluster__lease-permit")?.textContent).toBe("no permit");
  });

  it("states the record-only inventory and the empty KNOWN list", async () => {
    const state = connectedState();
    const session = sessionOf(state);
    session.leases = [];
    session.known = [];
    session.recordOnly = true;
    session.notice = { kind: "record_only", severity: "info", atMs: 1798342700000 };
    const { screen } = await mountReady(state);
    const leasesEmpty = [...screen.querySelectorAll<HTMLElement>(".sb-screen-cluster__session-empty")];
    const notes = leasesEmpty.map((entry) => entry.textContent);
    expect(notes).toContain(t("screens.cluster.session.lease.empty"));
    expect(notes).toContain(t("screens.cluster.session.known.empty"));
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__leases")?.hidden).toBe(true);
    const knownList = screen.querySelector<HTMLElement>(".sb-screen-cluster__known-list");
    expect(knownList?.hidden).toBe(true);
    expect(screen.querySelectorAll('.sb-screen-cluster__lease[data-kind="lease"]')).toHaveLength(0);
    // CLU-15: the standing record-only notice words itself in the band.
    expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe(
      t("screens.cluster.session.notice.record_only")
    );
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-cluster__notice")?.getAttribute("data-kind")
    ).toBe("record_only");
  });

  it("shows the session empty state and no session sections without a session", async () => {
    const { screen } = await mountReady(emptyState());
    expect(screen.querySelector(".sb-screen-cluster__band")).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__lease")).toBeNull();
    expect(screen.querySelectorAll('.sb-screen-cluster__row[data-kind="member"]')).toHaveLength(0);
    expect(screen.querySelector(".sb-screen-cluster__session-empty")?.textContent).toBe(
      t("screens.cluster.session.empty")
    );
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual([
      "This device",
      "Nearby",
      "Paired devices",
      "Replication",
      "What trust means"
    ]);
  });

  it("renders the wide session rows, the score bars and the proxied path", async () => {
    const state = connectedState();
    const session = sessionOf(state);
    const lease = session.leases[0];
    if (lease === undefined) throw new Error("fixture has no lease");
    lease.score = 2;
    lease.viaDeviceName = "Pixel 8";
    lease.viaDeviceId = "a41f0b2c3d4e5f60718293a4b5c6d7e8";
    const { screen } = await mountReady(state, { wide: true });
    const members = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="member"]')];
    const wide = members[0]?.querySelector("sb-cluster-row-wide");
    expect(wide).not.toBeNull();
    expect(wide?.getAttribute("name")).toBe("LP-XPS 15");
    expect(wide?.querySelector(".sb-cluster-row-wide__role")?.textContent).toBe("Main");
    expect(wide?.getAttribute("owns")).toBe("Trainer");
    expect(wide?.getAttribute("controls")).toBe("Wired");
    expect(wide?.getAttribute("state")).toBe("current");
    const leaseRow = screen.querySelector('.sb-screen-cluster__lease[data-kind="lease"]');
    expect(leaseRow?.querySelector(".sb-screen-cluster__lease-owner")?.textContent).toBe(
      "LP-XPS 15 · control · via Pixel 8"
    );
    const bars = [...(leaseRow?.querySelectorAll(".sb-screen-cluster__bar") ?? [])];
    expect(bars.map((bar) => bar.getAttribute("data-lit"))).toEqual(["true", "true", "false"]);
    expect(leaseRow?.querySelector(".sb-screen-cluster__bars")?.getAttribute("aria-label")).toBe(
      "link score 2 of 3"
    );
    const knownRows = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="known"] sb-cluster-row-wide')];
    // Control roles carry no source-priority rank (`null`); the heart-rate
    // row carries its remembered rank 1.
    expect(knownRows[0]?.getAttribute("name")).toBe("Wahoo Kickr");
    expect(knownRows[0]?.querySelector(".sb-cluster-row-wide__role")?.textContent).toBe("Trainer");
    expect(knownRows[0]?.getAttribute("fence")).toBe("");
    expect(knownRows[0]?.getAttribute("state")).toBe("remembered by LP-XPS 15");
    expect(knownRows[1]?.getAttribute("name")).toBe("Garmin HRM");
    expect(knownRows[1]?.querySelector(".sb-cluster-row-wide__role")?.textContent).toBe("Heart rate");
    expect(knownRows[1]?.getAttribute("fence")).toBe("priority 1");
    expect(knownRows[1]?.getAttribute("state")).toBe("remembered by Pixel 8");
  });

  it("renders a failover and a claim conflict from the same rows", async () => {
    const state = connectedState();
    const session = sessionOf(state);
    session.role = "mirrored";
    session.notice = { kind: "claim_conflict", severity: "warning", atMs: 1798342700000 };
    const members = session.members;
    const second = members[1];
    if (second === undefined) throw new Error("fixture has one member only");
    second.role = "main";
    second.owns = ["trainer"];
    members[0] && (members[0].role = "mirrored");
    const lease = session.leases[0];
    if (lease === undefined) throw new Error("fixture has no lease");
    lease.state = "stale";
    lease.activePermit = null;
    const { screen } = await mountReady(state);
    expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe(
      t("screens.cluster.session.notice.claim_conflict")
    );
    expect(screen.querySelector(".sb-screen-cluster__quorum-role")?.textContent).toBe(
      "This device · Mirrored"
    );
    const rows = [...screen.querySelectorAll('.sb-screen-cluster__row[data-kind="member"] sb-cluster-row-phone')];
    expect(rows[0]?.getAttribute("meta")).toBe("laptop · Mirrored · Wired");
    expect(rows[1]?.getAttribute("meta")).toBe("phone · Main · Wi-Fi");
    expect(
      screen.querySelector('.sb-screen-cluster__lease[data-kind="lease"] .sb-screen-cluster__lease-state')
        ?.textContent
    ).toBe("stale");
  });
});

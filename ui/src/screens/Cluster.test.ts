// <sb-screen-cluster> DOM tests (Cluster-Sync-MVP UI card; CLU-01, CLU-02,
// CLU-22, PLT-07/08/13, NFR-57/63; DSN-10, DSN-13): the helpers, the three
// states (loading / error / ready), the five sections with their exact
// wording, the 1 Hz poll and its late-answer guards, the pairing dialog (code
// shown, cancel), the enter-the-code dialog (the six cells, the error lines,
// the invalidated code, the refusal dialog), the unpair payloads, the three-bar
// link indicator (issue 633: no Connect, no Disconnect, no `not reachable`),
// the refused list and the wide composition.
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
import clusterStateWrongCodeFixture from "../../tests/fixtures/cluster-state-wrong-code.json";
import { t, type StringKey } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type ClusterPairingOutcomeDto, type ClusterStateDto, type Transport } from "../ipc";
import { formatClockTime } from "../lib/format";
import { formatHistoryWideDate } from "./History";
import {
  CLUSTER_ACTIONS,
  CLUSTER_POLL_MS,
  CLUSTER_STATUS_NO_SESSION,
  PAIRING_STATES,
  ScreenCluster,
  attemptsLeftText,
  capabilityWord,
  clusterMemberRows,
  clusterNotInClusterRows,
  clusterRememberedRows,
  clusterStatusMark,
  clusterStatusTone,
  clusterStatusWord,
  deviceKindWord,
  deviceLineText,
  displayNameCollisions,
  formatPairingCode,
  isPermissionFailure,
  leaseStateWord,
  noticeText,
  pairedLinkLevel,
  pairedMeta,
  pairingFailureDialog,
  pairingFailureReasonText,
  pairingOutcomeLine,
  permitTtlText,
  quorumChipText,
  refusalForOutcome,
  refusalNoteFor,
  refusalNoteText,
  refusalReasonText,
  refusedOnlyPeers,
  restingText,
  roleWord,
  rowShortIdText,
  shortIdText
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

  it("builds the short id text of CLU-01", () => {
    expect(shortIdText("8f3c")).toBe("id 8f3c");
  });

  it("renders the paired cell with the date and no key-pinned suffix (issue 632)", () => {
    const peer = defaultState().paired[0];
    if (peer === undefined) throw new Error("fixture has no paired peer");
    const text = pairedMeta(peer);
    expect(text).toBe(`paired ${formatHistoryWideDate(peer.pairedAtMs)}`);
    expect(text).not.toContain("key pinned");
    const undated = pairedMeta({ ...peer, pairedAtMs: Number.NaN });
    expect(undated).toBe("paired");
  });

  it("maps a paired peer's linkLevel to the 0…3 indicator level and clamps (issue 633)", () => {
    const peer = defaultState().paired[0];
    if (peer === undefined) throw new Error("fixture has no paired peer");
    expect(pairedLinkLevel({ ...peer, linkLevel: 0 })).toBe(0);
    expect(pairedLinkLevel({ ...peer, linkLevel: 1 })).toBe(1);
    expect(pairedLinkLevel({ ...peer, linkLevel: 2 })).toBe(2);
    expect(pairedLinkLevel({ ...peer, linkLevel: 3 })).toBe(3);
    expect(pairedLinkLevel({ ...peer, linkLevel: 9 })).toBe(3);
    expect(pairedLinkLevel({ ...peer, linkLevel: -1 })).toBe(0);
    expect(pairedLinkLevel({ ...peer, linkLevel: 2.4 })).toBe(2);
    expect(pairedLinkLevel({ ...peer, linkLevel: Number.NaN })).toBe(0);
    expect(pairedLinkLevel({ ...peer, linkLevel: "3" as unknown as number })).toBe(0);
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
    expect(refusalNoteText(note)).toBe(
      `refused ${formatClockTime(note.askedAtMs)} · not in the trust list`
    );
    expect(refusalNoteText({ ...note, reason: "" })).toBe(
      `refused ${formatClockTime(note.askedAtMs)}`
    );
    expect(refusalNoteText({ ...note, askedAtMs: Number.NaN, reason: "data version" })).toBe(
      "refused — data version"
    );
    expect(
      refusalNoteText({ ...note, askedAtMs: Number.NaN, reason: "" })
    ).toBe("refused");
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

    // issue 808: the `unreachable` failure is actionable — it names the port the
    // laptop listener uses, the firewall allow (ufw) and the way round (show a
    // code on this device, the other device then connects to this one).
    expect(pairingFailureReasonText("unreachable")).toBe(
      "The other device did not answer on port 47820 — a firewall there may block incoming connections: allow TCP 47820 (e.g. sudo ufw allow 47820/tcp). Or pair the other way round: show a code on this device and enter it on the other device, so the other device connects to this one."
    );
    expect(
      pairingFailureDialog({
        state: PAIRING_STATES.failed,
        attemptsLeft: null,
        reason: "unreachable"
      })
    ).toEqual({ title: "Pairing failed", body: pairingFailureReasonText("unreachable") });
    // The bypass marker `switchSides` is set on the joining side only, and only
    // for `unreachable`.
    expect(
      pairingFailureDialog(
        { state: PAIRING_STATES.failed, attemptsLeft: null, reason: "unreachable" },
        "joining"
      )
    ).toEqual({
      title: "Pairing failed",
      body: pairingFailureReasonText("unreachable"),
      switchSides: true
    });
    expect(
      pairingFailureDialog(
        { state: PAIRING_STATES.failed, attemptsLeft: null, reason: "no answer" },
        "joining"
      )?.switchSides
    ).toBeUndefined();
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

  it("renders the header, the status head, the two lists and the remembered section in compact", async () => {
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

    // Issue 668: fixed section order — status head then Cluster members, Not in
    // the cluster, Leases, Remembered.
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual(["Cluster members", "Not in the cluster", "Leases", "Remembered"]);

    const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
    expect(status?.hidden).toBe(false);
    expect(status?.dataset.status).toBe("synced");
    expect(status?.dataset.mark).toBe("dot");
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe("Synced");
    // CLU-06: the role word and the quorum chip sit in the head's subline.
    expect(status?.querySelector(".sb-screen-cluster__status-role")?.textContent).toBe("Main · ");
    expect(status?.querySelector(".sb-screen-cluster__quorum-chip")?.textContent).toBe(
      "Quorum 1 of 2 · pair"
    );
    expect(screen.querySelector(".sb-screen-cluster__sections")?.firstElementChild).toBe(status);

    const memberRows = [
      ...screen.querySelectorAll<HTMLElement>(
        ".sb-screen-cluster__members-list .sb-screen-cluster__row"
      )
    ];
    expect(memberRows.map((row) => row.dataset.kind)).toEqual(["this", "member"]);
    const compact = (row: Element | undefined) => row?.querySelector("sb-cluster-row-phone");
    const self = compact(memberRows[0]);
    // `LP-XPS 15 · laptop` is the master sample of the component's name prop,
    // so the setter reflects no `name` attribute — read the rendered text.
    expect(self?.querySelector(".sb-cluster-row-phone__name")?.textContent).toBe(
      "LP-XPS 15 · laptop"
    );
    expect(self?.getAttribute("meta")).toBe("this device · Main");
    expect(self?.getAttribute("state")).toBe("");
    expect(self?.querySelector<HTMLElement>(".sb-cluster-row-phone__state")?.hidden).toBe(true);
    expect(memberRows[0]?.querySelector("sb-button-secondary")).toBeNull();
    expect(memberRows[0]?.dataset.state).toBeUndefined();

    const member = compact(memberRows[1]);
    expect(member?.getAttribute("name")).toBe("Pixel 8 · phone");
    expect(member?.getAttribute("meta")).toBe("Mirrored");
    expect(member?.getAttribute("state")).toBe("");
    expect(
      [...(memberRows[1]?.querySelectorAll("sb-button-secondary") ?? [])].map((b) =>
        b.textContent?.trim()
      )
    ).toEqual(["Unpair"]);
    expect(memberRows[1]?.querySelector(".sb-link-bars")?.getAttribute("aria-label")).toBe(
      "link strength 3 of 3"
    );

    const nonmembers = [
      ...screen.querySelectorAll<HTMLElement>(
        ".sb-screen-cluster__nonmembers-list .sb-screen-cluster__row"
      )
    ];
    expect(nonmembers.map((row) => row.dataset.kind)).toEqual(["nearby", "refused"]);
    // The discovered peer that is not paired: no state word, `not paired`, `Pair…`.
    const nearby = compact(nonmembers[0]);
    expect(nearby?.getAttribute("name")).toBe("Tab S6 · phone");
    expect(nearby?.getAttribute("meta")).toBe("not paired");
    expect(nearby?.getAttribute("state")).toBe("");
    expect(nonmembers[0]?.querySelector("sb-button-secondary")?.textContent?.trim()).toBe("Pair…");

    const refused = compact(nonmembers[1]);
    expect(refused?.getAttribute("name")).toBe("ThinkPad · laptop");
    expect(refused?.getAttribute("meta")).toMatch(/^refused \d\d:\d\d · not in the trust list$/);
    expect(refused?.getAttribute("state")).toBe("");
    expect(
      [...(nonmembers[1]?.querySelectorAll("sb-button-secondary") ?? [])].map((b) =>
        b.textContent?.trim()
      )
    ).toEqual(["Forget"]);

    // Remembered: the read-only section after Leases, never a device row (§4.3).
    const remembered = [...screen.querySelectorAll<HTMLElement>(".sb-screen-cluster__remembered")];
    expect(remembered).toHaveLength(1);
    expect(remembered[0]?.querySelector(".sb-screen-cluster__remembered-name")?.textContent).toBe(
      "Wahoo Kickr"
    );
    const rememberedName = remembered[0]?.querySelector<HTMLElement>(
      ".sb-screen-cluster__remembered-name"
    );
    expect(rememberedName?.classList.contains("sb-name-cell")).toBe(true);
    expect(rememberedName?.getAttribute("title")).toBe("Wahoo Kickr");
    const rememberedMeta = remembered[0]?.querySelector<HTMLElement>(
      ".sb-screen-cluster__remembered-meta"
    );
    expect(rememberedMeta?.classList.contains("sb-name-cell")).toBe(false);
    expect(rememberedMeta?.getAttribute("title")).toBeNull();
    expect(remembered[0]?.querySelector(".sb-screen-cluster__remembered-meta")?.textContent).toBe(
      "Trainer · remembered by LP-XPS 15"
    );
    expect(remembered[0]?.querySelector("sb-button-secondary")).toBeNull();
    expect(remembered[0]?.querySelector(".sb-link-bars")).toBeNull();
    // Issue 727: the Remembered list sits on the shared table surface block
    // like the three other lists.
    expect(remembered[0]?.parentElement?.parentElement?.className).toBe(
      "sb-screen-cluster__remembered-table sb-table-surface"
    );
    expect(screen.querySelector(".sb-screen-cluster__row[data-kind=\"remembered\"]")).toBeNull();

    // No caption row and no table roles on compact (issue 634).
    expect(screen.querySelector("sb-cluster-row-wide")).toBeNull();
    expect(screen.querySelector('[role="columnheader"]')).toBeNull();
    expect(screen.querySelector('[role="table"]')).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__columns")).toBeNull();

    // Issue 636/637: no trust block, no transport word anywhere on the screen.
    expect(screen.querySelector(".sb-screen-cluster__trust-line")).toBeNull();
    expect(screen.textContent).not.toContain("WHAT TRUST MEANS");
    expect(screen.textContent).not.toContain("Wired");
    expect(screen.textContent).not.toContain("Wi-Fi");
    expect(screen.textContent).not.toContain("key pinned");

    const pairButton = screen.querySelector<HTMLElement>(".sb-screen-cluster__pair");
    expect(pairButton?.hidden).toBe(false);
    expect(pairButton?.getAttribute("action")).toBe(CLUSTER_ACTIONS.startPairing);
  });

  it("renders each replicated member once and keeps a paired member out of the second list (issue 668)", async () => {
    // cluster-state-connected carries Pixel 8 and Tab S6 in BOTH `paired` and
    // `nearby` and in the replicated membership table: one row per member and
    // no `Not in the cluster` rows at all.
    const { screen } = await mountReady(clusterStateConnectedFixture);
    const memberRows = [
      ...screen.querySelectorAll<HTMLElement>(
        ".sb-screen-cluster__members-list .sb-screen-cluster__row"
      )
    ];
    expect(memberRows.map((row) => row.dataset.kind)).toEqual(["this", "member", "member"]);
    expect(
      screen.querySelectorAll(".sb-screen-cluster__nonmembers-list .sb-screen-cluster__row")
    ).toHaveLength(0);
    expect(screen.querySelectorAll('.sb-screen-cluster__row[data-kind="nearby"]')).toHaveLength(0);
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual(["Cluster members", "Leases", "Remembered"]);

    const byId = (id: string) =>
      screen.querySelector<HTMLElement>(`.sb-screen-cluster__row[data-device-id="${id}"]`);
    const pixel = byId("a41f0b2c3d4e5f60718293a4b5c6d7e8");
    expect(pixel?.dataset.kind).toBe("member");
    expect(pixel?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe("Mirrored");
    expect(pixel?.querySelector("sb-cluster-row-phone")?.getAttribute("state")).toBe("");
    expect(pixel?.querySelector(".sb-link-bars")?.getAttribute("aria-label")).toBe(
      "link strength 2 of 3"
    );
    expect(
      [...(pixel?.querySelectorAll("sb-button-secondary") ?? [])].map((b) => b.textContent?.trim())
    ).toEqual(["Unpair"]);
    const tab = byId("b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b");
    expect(tab?.dataset.kind).toBe("member");
    expect(tab?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe("joining");
    expect(tab?.dataset.state).toBeUndefined();
    expect(tab?.querySelector(".sb-link-bars")?.getAttribute("aria-label")).toBe("no link");
    expect(
      [...(tab?.querySelectorAll("sb-button-secondary") ?? [])].map((b) => b.textContent?.trim())
    ).toEqual(["Unpair"]);
  });

  it("renders the wide two-list tables: per-list captions and cells, no State column, remembered after Leases", async () => {
    Cluster.update({ ignored: true });
    const { screen, headers, footers } = await mountReady(clusterStateFixture, { wide: true });
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-cluster-block sb-cluster-row-wide")).not.toBeNull();
    expect(screen.querySelector("sb-cluster-row-phone")).toBeNull();
    expect(headers.at(-1)).toEqual({
      title: "Cluster",
      subtitle: "on local network · no server, no internet"
    });
    expect(footers.at(-1)).toEqual({
      label: "Pair a device",
      action: CLUSTER_ACTIONS.startPairing,
      disabled: false
    });
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__pair")).toBeNull();

    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual(["Cluster members", "Not in the cluster", "Leases", "Remembered"]);

    // Issue 634 / 668: one captioned table per list, `State` caption gone.
    const tables = [...screen.querySelectorAll<HTMLElement>(".sb-screen-cluster__devices-table")];
    expect(tables.map((table) => table.getAttribute("aria-label"))).toEqual([
      "Cluster members",
      "Not in the cluster"
    ]);
    for (const table of tables) expect(table.getAttribute("role")).toBe("table");
    // The wide role="table" elements are the shared rounded surfaces themselves.
    for (const table of tables) expect(table.classList.contains("sb-table-surface")).toBe(true);
    const headersOf = (index: number): (string | null)[] =>
      [...(tables[index]?.querySelectorAll('[role="columnheader"]') ?? [])].map(
        (cell) => cell.textContent
      );
    expect(headersOf(0)).toEqual(["Device", "Role", "Connection"]);
    expect(headersOf(1)).toEqual(["Device", "Paired", "Connection"]);

    const cell = (row: HTMLElement | undefined, name: string): string =>
      row?.querySelector(`.sb-cluster-row-wide__${name}`)?.textContent ?? "";
    const memberRows = [
      ...screen.querySelectorAll<HTMLElement>(
        ".sb-screen-cluster__members-list .sb-screen-cluster__row"
      )
    ];
    expect(memberRows).toHaveLength(2);
    for (const row of memberRows) {
      const host = row.querySelector("sb-cluster-row-wide");
      expect(host?.getAttribute("role")).toBe("row");
      expect(row.getAttribute("role")).toBe("none");
    }
    const self = memberRows[0];
    expect(cell(self, "name-text")).toBe("LP-XPS 15 · laptop");
    expect(cell(self, "subline")).toBe("this device");
    expect(cell(self, "role")).toBe("Main");
    expect(cell(self, "owns")).toBe("—");
    expect(cell(self, "controls")).toBe("");
    expect(cell(self, "fence")).toBe("");
    expect(cell(self, "state")).toBe("");
    expect(self?.querySelector("sb-button-secondary")).toBeNull();

    const member = memberRows[1];
    expect(member?.dataset.kind).toBe("member");
    expect(cell(member, "name-text")).toBe("Pixel 8 · phone");
    expect(cell(member, "role")).toBe("Mirrored");
    expect(cell(member, "owns")).toBe("");
    expect(
      member?.querySelector(".sb-cluster-row-wide__connection .sb-link-bars")?.getAttribute(
        "aria-label"
      )
    ).toBe("link strength 3 of 3");
    expect(cell(member, "controls")).toBe("");
    expect(cell(member, "fence")).toBe("");
    expect(
      [...(member?.querySelectorAll("sb-button-secondary") ?? [])].map((b) =>
        b.textContent?.trim()
      )
    ).toEqual(["Unpair"]);

    const nonmemberRows = [
      ...screen.querySelectorAll<HTMLElement>(
        ".sb-screen-cluster__nonmembers-list .sb-screen-cluster__row"
      )
    ];
    expect(nonmemberRows).toHaveLength(2);
    const nearby = nonmemberRows[0];
    expect(cell(nearby, "role")).toBe("");
    expect(cell(nearby, "controls")).toBe("");
    expect(cell(nearby, "fence")).toBe("not paired");
    expect(cell(nearby, "owns")).toBe("—");
    expect(
      nearby
        ?.querySelector(".sb-cluster-row-wide__action sb-button-secondary")
        ?.textContent?.trim()
    ).toBe("Pair…");

    const refused = nonmemberRows[1];
    expect(cell(refused, "fence")).toMatch(/^refused \d\d:\d\d · not in the trust list$/);
    expect(
      refused
        ?.querySelector(".sb-cluster-row-wide__action sb-button-secondary")
        ?.textContent?.trim()
    ).toBe("Forget");

    const remembered = [...screen.querySelectorAll<HTMLElement>(".sb-screen-cluster__remembered")];
    expect(remembered).toHaveLength(1);
    expect(remembered[0]?.querySelector(".sb-screen-cluster__remembered-name")?.textContent).toBe(
      "Wahoo Kickr"
    );
    expect(remembered[0]?.querySelector(".sb-screen-cluster__remembered-meta")?.textContent).toBe(
      "Trainer · remembered by LP-XPS 15"
    );
    // Issue 727: the Remembered list sits on the shared table surface block.
    expect(remembered[0]?.parentElement?.parentElement?.className).toBe(
      "sb-screen-cluster__remembered-table sb-table-surface"
    );

    // The busy pairing session disables the footer primary.
    screen.applyState(pairingState());
    await flush();
    expect(footers.at(-1)?.disabled).toBe(true);
    expect(screen.querySelector("sb-dialog-shell")).not.toBeNull();
  });

  it("renders the short id only when two devices share a display name, across the union of both lists (issue 638/668)", async () => {
    const state = connectedState();
    const self = state.thisDevice;
    const pixel = state.paired[0];
    if (pixel === undefined) throw new Error("fixture has no paired peer");
    // Same display name on this device and the paired phone; the paired phone's
    // short id comes from its nearby entry (`a41f`).
    self.name = pixel.name;
    const ownMember = state.session?.members.find(
      (member) => member.deviceId === state.thisDevice.id
    );
    if (ownMember === undefined) throw new Error("fixture has no own member row");
    ownMember.name = pixel.name;

    const compact = await mountReady(state);
    const byKind = (kind: string): HTMLElement | undefined =>
      compact.screen.querySelector<HTMLElement>(`.sb-screen-cluster__row[data-kind="${kind}"]`) ??
      undefined;
    expect(byKind("this")?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe(
      "this device · Main · id 8f3c"
    );
    expect(byKind("member")?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe(
      "Mirrored · id a41f"
    );
    // The other devices keep no id.
    const tab = compact.screen.querySelector<HTMLElement>(
      '.sb-screen-cluster__row[data-device-id="b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b"]'
    );
    expect(tab?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe("joining");
    Cluster.unmount();
    document.body.replaceChildren();

    const wide = await mountReady(state, { wide: true });
    const wideRows = [
      ...wide.screen.querySelectorAll<HTMLElement>(
        ".sb-screen-cluster__members-list .sb-screen-cluster__row"
      )
    ];
    expect(
      wideRows[0]?.querySelector(".sb-cluster-row-wide__subline")?.textContent
    ).toBe("this device · id 8f3c");
    expect(
      wideRows[1]?.querySelector(".sb-cluster-row-wide__subline")?.textContent
    ).toBe("id a41f");
    expect(wideRows[0]?.querySelector(".sb-cluster-row-wide__name-text")?.textContent).toBe(
      "Pixel 8 · laptop"
    );
  });

  it("collides names across both lists and never strikes an id on a remembered row (issue 668)", async () => {
    const state = connectedState();
    const session = state.session;
    if (session === null) throw new Error("fixture has no session");
    // A remembered entry with the same display name as the member Pixel 8:
    // remembered rows are in neither device list and carry no short id.
    session.known[0] = { ...session.known[0]!, name: "Pixel 8" };
    const { screen } = await mountReady(state);
    expect(screen.querySelector('.sb-screen-cluster__row[data-kind="remembered"]')).toBeNull();
    const knownRow = screen.querySelector<HTMLElement>(".sb-screen-cluster__remembered");
    expect(knownRow?.querySelector(".sb-screen-cluster__remembered-name")?.textContent).toBe(
      "Pixel 8"
    );
    expect(knownRow?.querySelector(".sb-screen-cluster__remembered-meta")?.textContent).toContain(
      "Trainer"
    );
    expect(knownRow?.textContent ?? "").not.toMatch(/\bid [0-9a-f]{4}\b/);
    // The member row of the same name keeps no id: remembered is not a list.
    const member = screen.querySelector<HTMLElement>(
      '.sb-screen-cluster__row[data-kind="member"][data-device-id="a41f0b2c3d4e5f60718293a4b5c6d7e8"]'
    );
    expect(member?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe("Mirrored");
  });

  it("renders the quiet empty nearby note in the Not-in-the-cluster slot and the resting head without a session", async () => {
    const { screen } = await mountReady(clusterStateEmptyFixture);
    const empty = screen.querySelector<HTMLElement>(".sb-screen-cluster__empty");
    expect(empty?.hidden).toBe(false);
    expect(empty?.textContent).toBe("No other device on this local network yet.");
    // issue 512 / 668: the note stays a child of the `Not in the cluster`
    // section, after the table — not an item of the list slot.
    const section = empty?.closest("section");
    expect(section?.querySelector(".sb-screen-cluster__devices-table")?.contains(empty ?? null)).toBe(
      false
    );
    expect(empty?.parentElement).toBe(section ?? null);
    expect(empty?.previousElementSibling?.className).toContain("sb-screen-cluster__devices-table");
    // The compact table block carries the same shared surface as the wide one.
    expect(empty?.previousElementSibling?.classList.contains("sb-table-surface")).toBe(true);
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual(["Not in the cluster"]);
    // Only this device is listed in `Not in the cluster`; the members list is
    // not attached without a session.
    expect(screen.querySelectorAll(".sb-screen-cluster__row")).toHaveLength(1);
    expect(screen.querySelector('.sb-screen-cluster__row[data-kind="this"]')).not.toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__members-list")).toBeNull();

    // §1: no session is the resting state of the head (word + caption line).
    const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
    expect(status?.hidden).toBe(false);
    expect(status?.dataset.status).toBe(CLUSTER_STATUS_NO_SESSION);
    expect(status?.dataset.mark).toBe("dot");
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe(
      "No session yet"
    );
    expect(
      status?.querySelector<HTMLElement>(".sb-screen-cluster__status-caption")?.textContent
    ).toBe("It forms by itself when a paired device is on the local network.");
    expect(
      status?.querySelector<HTMLElement>(".sb-screen-cluster__status-caption")?.hidden
    ).toBe(false);
    expect(status?.querySelector<HTMLElement>(".sb-screen-cluster__quorum-chip")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-cluster__band")).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__session-empty")).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__leases-table")).toBeNull();
    // issue 693: no STORE — line element or wrapper in the no-session state.
    expect(screen.querySelector(".sb-screen-cluster__store")).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__session-foot")).toBeNull();
  });

  it("shows the scanning line with the shared ring and the word while discovery is scanning (issue 499)", async () => {
    const { screen } = await mountReady({ ...clusterStateEmptyFixture, discovery: "scanning" });
    const scan = screen.querySelector<HTMLElement>(".sb-screen-cluster__scan");
    expect(scan?.hidden).toBe(false);
    expect(scan?.textContent).toBe(t("screens.cluster.scanning"));
    const spinner = scan?.querySelector<HTMLElement>(".sb-spinner");
    expect(spinner).not.toBeNull();
    expect(spinner?.getAttribute("aria-hidden")).toBe("true");
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__empty")?.hidden).toBe(true);
    const section = scan?.closest("section");
    expect(section?.querySelector(".sb-section-label__label")?.textContent).toBe(
      "Not in the cluster"
    );
    expect(scan?.parentElement).toBe(section ?? null);
    expect(section?.lastElementChild).toBe(scan);
  });

  it("falls back from the scanning line to the quiet note only when discovery is settled (issue 499)", async () => {
    const { screen } = await mountReady({ ...clusterStateEmptyFixture, discovery: "scanning" });
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__scan")?.hidden).toBe(false);

    screen.applyState({ ...emptyState(), discovery: "settled" });
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__scan")?.hidden).toBe(true);
    const empty = screen.querySelector<HTMLElement>(".sb-screen-cluster__empty");
    expect(empty?.hidden).toBe(false);
    expect(empty?.textContent).toBe("No other device on this local network yet.");
  });

  it("lets found nearby rows win over the scanning line (issue 499)", async () => {
    const { screen } = await mountReady({ ...defaultState(), discovery: "scanning" });
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__scan")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__empty")?.hidden).toBe(true);
    expect(screen.querySelectorAll('.sb-screen-cluster__row[data-kind="nearby"]').length).toBe(1);
  });

  it("renders every refused-only peer once with its cell, undo and pair-again action (CLU-02)", async () => {
    const state = stateOf(clusterStateRefusedFixture);
    const { screen } = await mountReady(state);
    const refused = [...screen.querySelectorAll<HTMLElement>('.sb-screen-cluster__row[data-kind="refused"]')];
    expect(refused).toHaveLength(2);
    // The peer that is also nearby is one refused row, not two rows.
    expect(screen.querySelectorAll('.sb-screen-cluster__row[data-kind="nearby"]')).toHaveLength(0);
    expect(
      refused.map((row) =>
        [...row.querySelectorAll("sb-button-secondary")].map((b) => b.textContent?.trim())
      )
    ).toEqual([["Pair…", "Forget"], ["Forget"]]);
    const first = refused[0]?.querySelector("sb-cluster-row-phone");
    expect(first?.getAttribute("name")).toBe("ThinkPad · laptop");
    expect(first?.getAttribute("meta")).toBe(
      `refused ${formatClockTime(state.refused[0]?.askedAtMs ?? 0)} · not in the trust list`
    );
    const second = refused[1]?.querySelector("sb-cluster-row-phone");
    expect(second?.getAttribute("name")).toBe("OldPhone · phone");
    expect(second?.getAttribute("meta")).toBe(
      `refused ${formatClockTime(state.refused[1]?.askedAtMs ?? 0)} · data version`
    );
    // Neither refused row shows a state word or a link indicator.
    expect(first?.querySelector<HTMLElement>(".sb-cluster-row-phone__state")?.hidden).toBe(true);
    expect(first?.querySelector(".sb-link-bars")).toBeNull();
    expect(second?.querySelector(".sb-link-bars")).toBeNull();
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
  it("polls cluster_state at 100 ms (CLUSTER_POLL_MS), one request at a time", async () => {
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

  it("mounts with cluster_scan and polls cluster_state at 100 ms (issue 499, issue 692)", async () => {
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
      if (word === "unreachable") {
        // issue 808: the joining-side unreachable failure leads with the
        // bypass action and keeps Close as the secondary.
        expect(dialog?.querySelector("sb-button-primary")?.textContent?.trim(), word).toBe(
          "Show a code on this device"
        );
        const secondary = dialog?.querySelector("sb-button-secondary");
        expect(secondary?.hasAttribute("hidden"), word).toBe(false);
        expect(secondary?.textContent?.trim(), word).toBe("Close");
      } else {
        expect(dialog?.querySelector("sb-button-primary")?.textContent?.trim(), word).toBe("Close");
        expect(dialog?.querySelector("sb-button-secondary")?.hasAttribute("hidden"), word).toBe(
          true
        );
      }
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

  it("offers the show-a-code bypass on a joining-side unreachable failure and starts this device's pairing (issue 808)", async () => {
    const state = stateOf(clusterStateFixture);
    let current = structuredClone(state);
    const { calls, transport } = recordingTransport(
      (command) => {
        if (command === "cluster_pair_with_code") {
          return Promise.resolve({
            ...structuredClone(state),
            pairingOutcome: {
              state: PAIRING_STATES.failed,
              attemptsLeft: null,
              reason: "unreachable"
            }
          });
        }
        if (command === "cluster_start_pairing") {
          current = pairingState();
          return Promise.resolve(structuredClone(current));
        }
        return undefined;
      },
      (command, args) => {
        if (isClusterRead(command)) return Promise.resolve(structuredClone(current));
        return createFixtureTransport("cluster")(command, args);
      }
    );
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    click(screen.querySelector('.sb-screen-cluster__row[data-kind="nearby"] sb-button-secondary'));
    await flush();
    const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    typeInto(cells[0]!, "418907");
    await flush();
    click(screen.querySelector("sb-dialog-shell sb-button-primary"));
    await flush();
    const dialog = screen.querySelector("sb-error-dialog");
    expect(dialog?.querySelector("sb-button-primary")?.textContent?.trim()).toBe(
      "Show a code on this device"
    );
    click(dialog?.querySelector("sb-button-primary"));
    await flush();
    expect(calls.some((call) => call.command === "cluster_start_pairing")).toBe(true);
    expect(screen.querySelector("sb-error-dialog")).toBeNull();
    // The code-showing dialog of this device is open with its code.
    expect(screen.querySelector(".sb-screen-cluster__pairing-code")?.textContent).toBe("418 907");
    Cluster.unmount();
  });

  it("closes the unreachable failure with Close (secondary) without starting a pairing (issue 808)", async () => {
    const { screen, calls } = await openEnterCode(clusterStateFixture, (command) => {
      if (command !== "cluster_pair_with_code") return undefined;
      return Promise.resolve({
        ...stateOf(clusterStateFixture),
        pairingOutcome: {
          state: PAIRING_STATES.failed,
          attemptsLeft: null,
          reason: "unreachable"
        }
      });
    });
    const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    typeInto(cells[0]!, "418907");
    await flush();
    click(screen.querySelector("sb-dialog-shell sb-button-primary"));
    await flush();
    const dialog = screen.querySelector("sb-error-dialog");
    click(dialog?.querySelector("sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-error-dialog")).toBeNull();
    expect(calls.some((call) => call.command === "cluster_start_pairing")).toBe(false);
    Cluster.unmount();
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

  it("focuses the first code cell inside the tap, before the first render, and keeps it across the poll (issue 810)", async () => {
    const state = stateOf(clusterStateFixture);
    const { transport } = recordingTransport((command) =>
      isClusterRead(command) ? Promise.resolve(structuredClone(state)) : undefined
    );
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    const opener = rowAction(screen, "nearby", "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b", "Pair…") as HTMLElement;

    // Same task as the tap: no microtask (and so no scheduled render) has run
    // yet, yet the shell is already attached and the first cell has focus.
    click(opener);
    const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
    expect(cells).toHaveLength(6);
    expect(screen.querySelector("sb-dialog-shell")?.isConnected).toBe(true);
    expect(document.activeElement).toBe(cells[0]);

    // The dialog form's first render keeps the persistent cells: focus stays.
    await flush();
    expect(document.activeElement).toBe(cells[0]);

    // A poll while the dialog is open — a peer arrives in NEARBY — leaves the
    // caret in the first cell and the dialog bound to the peer it opened for.
    const updated = stateOf(clusterStateFixture);
    updated.nearby.push({
      ...updated.nearby[0]!,
      deviceId: "peer-arrived-while-open",
      name: "Arrived Peer"
    });
    screen.applyState(updated);
    await flush();
    expect(document.activeElement).toBe(cells[0]);
    expect(screen.querySelector("sb-dialog-shell .sb-dialog-form__body")?.textContent).toContain(
      "Tab S6"
    );

    // Typing still advances cell to cell from the focused first cell.
    typeInto(cells[0]!, "4");
    await flush();
    expect(document.activeElement).toBe(cells[1]);
  });

  it("focuses the first cell on the wide layout and hands focus back on Cancel and Escape (issue 810)", async () => {
    for (const wide of [false, true] as const) {
      const state = stateOf(clusterStateFixture);
      const { transport } = recordingTransport((command) =>
        isClusterRead(command) ? Promise.resolve(structuredClone(state)) : undefined
      );
      setTransport(transport);
      const { screen } = mountScreen({ wide });
      await flush();
      const opener = rowAction(screen, "nearby", "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b", "Pair…") as HTMLElement;
      opener.focus();

      click(opener);
      const cells = [...screen.querySelectorAll<HTMLInputElement>(".sb-screen-cluster__code-cell")];
      expect(document.activeElement).toBe(cells[0]);
      await flush();
      expect(document.activeElement).toBe(cells[0]);

      if (wide) {
        // Cancel hands focus back to the row action that opened the dialog.
        click(screen.querySelector("sb-dialog-shell sb-button-secondary"));
        await flush();
        expect(screen.querySelector("sb-dialog-shell")).toBeNull();
        expect(document.activeElement).toBe(opener);
      } else {
        // Escape closes and hands focus back the same way.
        expect(keydown(screen, "Escape").defaultPrevented).toBe(true);
        await flush();
        expect(screen.querySelector("sb-dialog-shell")).toBeNull();
        expect(document.activeElement).toBe(opener);

        // An opener detached before Cancel is not focused again and does not throw.
        click(opener);
        await flush();
        opener.remove();
        click(screen.querySelector("sb-dialog-shell sb-button-secondary"));
        await flush();
        expect(screen.querySelector("sb-dialog-shell")).toBeNull();
        expect(document.activeElement).not.toBe(opener);
      }
      Cluster.unmount();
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
  it("sends cluster_unpair with the row's deviceId and never cluster_connect / cluster_disconnect (issue 633)", async () => {
    const state = connectedState();
    const { calls, transport } = recordingTransport((command) => {
      if (isClusterRead(command)) return Promise.resolve(structuredClone(state));
      if (command === "cluster_unpair") {
        return Promise.resolve(structuredClone(state));
      }
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    // Issue 633: pairing is the only switch — no Connect / Disconnect button.
    const labels = [...screen.querySelectorAll("sb-button-secondary")].map((b) =>
      b.textContent?.trim()
    );
    expect(labels.length).toBeGreaterThan(0);
    expect(labels).not.toContain("Connect");
    expect(labels).not.toContain("Disconnect");

    click(rowAction(screen, "member", "a41f0b2c3d4e5f60718293a4b5c6d7e8", "Unpair"));
    await flush();
    expect(calls.find((call) => call.command === "cluster_unpair")?.args).toEqual({
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8"
    });
    expect(
      calls.filter(
        (call) => call.command === "cluster_connect" || call.command === "cluster_disconnect"
      )
    ).toEqual([]);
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
    // The peer stays as a plain discovered row, not a refusal.
    const nearby = screen.querySelector(
      `.sb-screen-cluster__row[data-kind="nearby"][data-device-id="${thinkpad.deviceId}"]`
    );
    expect(nearby?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe("not paired");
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
    expect(labels).toEqual(["Not in the cluster"]);
  });

  it("keeps a refusal beside a pairing as a note on the member row, not a second device (CLU-02, issue 544/668)", async () => {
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

    // The refusal is a note on the member row: the pairing keeps its `Unpair`,
    // the state slot stays collapsed, and no extra refused row is rendered.
    const memberRow = screen.querySelector('.sb-screen-cluster__row[data-kind="member"]');
    const rowEl = memberRow?.querySelector("sb-cluster-row-phone");
    expect(rowEl?.getAttribute("state")).toBe("");
    expect(rowEl?.getAttribute("meta")).toContain("Mirrored");
    expect(rowEl?.getAttribute("meta")).toContain("refused ");
    expect(rowEl?.getAttribute("meta")).toContain("not in the trust list");
    expect(
      [...(memberRow?.querySelectorAll("sb-button-secondary") ?? [])].map((b) =>
        b.textContent?.trim()
      )
    ).toEqual(["Unpair"]);
    expect(screen.querySelectorAll('.sb-screen-cluster__row[data-kind="refused"]')).toHaveLength(0);
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual(["Cluster members", "Not in the cluster", "Leases", "Remembered"]);
  });

  it("renders the row action inside the row element, beside the link bars (issue 513)", async () => {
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
    const member = compact.screen.querySelector('.sb-screen-cluster__row[data-kind="member"]');
    expect(
      [...(member?.querySelector(".sb-cluster-row-phone__action")?.children ?? [])].map(
        (child) => child.textContent
      )
    ).toEqual(["Unpair"]);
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
        '.sb-screen-cluster__row[data-kind="member"] sb-cluster-row-wide .sb-cluster-row-wide__action'
      )?.children.length
    ).toBe(1);
    Cluster.unmount();
  });

  it("shows a failed action at its control and never at the page foot (issue 515)", async () => {
    const state = defaultState();
    let unpairFails = true;
    const { transport } = recordingTransport((command) => {
      if (isClusterRead(command)) return Promise.resolve(structuredClone(state));
      if (command === "cluster_unpair") {
        return unpairFails
          ? Promise.reject({ message: "unpair refused", retryable: false })
          : Promise.resolve(structuredClone(state));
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
    click(rowAction(screen, "member", "a41f0b2c3d4e5f60718293a4b5c6d7e8", "Unpair"));
    await flush();
    expect(screen.rowError).toEqual({
      kind: "member",
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8",
      message: "unpair refused"
    });
    const line = screen.querySelector<HTMLElement>(".sb-screen-cluster__action-error");
    expect(line?.textContent).toBe("unpair refused");
    expect(line?.getAttribute("role")).toBe("alert");
    expect(line?.parentElement?.className).toContain("sb-screen-cluster__members-list");
    expect(line?.previousElementSibling?.getAttribute("data-device-id")).toBe(
      "a41f0b2c3d4e5f60718293a4b5c6d7e8"
    );
    // Nothing at the page foot: no paragraph beside the sections or the pair button.
    expect(
      screen.querySelector(".sb-screen-cluster__body > .sb-screen-cluster__action-error")
    ).toBeNull();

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

    // And the next successful action clears the line (issue 633: `Unpair` is the
    // one paired-row action).
    unpairFails = false;
    click(rowAction(screen, "member", "a41f0b2c3d4e5f60718293a4b5c6d7e8", "Unpair"));
    await flush();
    expect(screen.rowError).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__action-error")).toBeNull();
    unpairFails = true;

    // A failed Forget sits under its refused row too (CLU-02, issue 544).
    click(rowAction(screen, "refused", "c5e2f7a1b3d4e5f60718293a4b5c6d7e", "Forget"));
    await flush();
    expect(screen.rowError).toEqual({
      kind: "refused",
      deviceId: "c5e2f7a1b3d4e5f60718293a4b5c6d7e",
      message: "unpair refused"
    });
    const refusedError = screen.querySelector(
      ".sb-screen-cluster__nonmembers-list .sb-screen-cluster__action-error"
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

    // No device id on the target: unpair / openPair stay no-ops (issue 633:
    // there is no cluster_connect / cluster_disconnect action any more).
    sendAction(screen, { name: CLUSTER_ACTIONS.unpair });
    sendAction(screen, { name: CLUSTER_ACTIONS.openPair });
    // A routed detail is the screen's own re-emit: ignored here.
    sendAction(screen, { name: CLUSTER_ACTIONS.unpair, route: "cluster" });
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
    sendAction(screen.querySelector('.sb-screen-cluster__row[data-kind="member"]') as Element, {
      name: CLUSTER_ACTIONS.openPair,
      deviceId: "nope"
    });
    await flush();
    expect(screen.enterPeer).toBeNull();
    expect(calls.filter((call) => isClusterRead(call.command)).length).toBeGreaterThanOrEqual(before);
  });
});

describe("Cluster device lists, status head and table facts (issues 632–668)", () => {
  const nonmembersOf = (fixture: unknown) => clusterNotInClusterRows(stateOf(fixture));

  it("words the eight cluster status head words and passes an unknown word through (issue 668)", () => {
    expect(clusterStatusWord("no session")).toBe("No session yet");
    expect(clusterStatusWord("joining")).toBe("Joining");
    expect(clusterStatusWord("reconnecting")).toBe("Reconnecting cluster");
    expect(clusterStatusWord("no quorum")).toBe("No quorum");
    expect(clusterStatusWord("synced")).toBe("Synced");
    expect(clusterStatusWord("syncing")).toBe("Syncing");
    expect(clusterStatusWord("degraded")).toBe("Degraded");
    expect(clusterStatusWord("error")).toBe("Error");
    expect(clusterStatusWord("partitioned")).toBe("partitioned");
    expect(clusterStatusWord(null)).toBe("");
    expect(clusterStatusWord(undefined)).toBe("");
    expect(clusterStatusWord("  ")).toBe("");
    // §3.2: the shared ring for joining / syncing, the dot otherwise.
    expect(clusterStatusMark("joining")).toBe("spinner");
    expect(clusterStatusMark("syncing")).toBe("spinner");
    for (const word of [
      "no session",
      "reconnecting",
      "no quorum",
      "synced",
      "degraded",
      "error",
      "odd",
      ""
    ]) {
      expect(clusterStatusMark(word), word).toBe("dot");
    }
    // issue 736: the one status -> tone mapping the head and the pre-ride
    // section share (the dot reads it, the word never does).
    expect(clusterStatusTone("synced")).toBe("success");
    expect(clusterStatusTone("no quorum")).toBe("warning");
    expect(clusterStatusTone("reconnecting")).toBe("warning");
    expect(clusterStatusTone("degraded")).toBe("warning");
    expect(clusterStatusTone("error")).toBe("danger");
    for (const word of ["syncing", "joining", "no session", "odd", ""]) {
      expect(clusterStatusTone(word), word).toBe("neutral");
    }
    expect(clusterStatusTone(null)).toBe("neutral");
    expect(clusterStatusTone(undefined)).toBe("neutral");
    expect(clusterStatusTone(" synced ")).toBe("success");
  });

  it("builds the DEVICE line from the display name and the platform word (issue 637)", () => {
    expect(deviceLineText("Pixel 8", "phone")).toBe("Pixel 8 · phone");
    expect(deviceLineText("LP-XPS 15", "laptop")).toBe("LP-XPS 15 · laptop");
    expect(deviceLineText("Wahoo Kickr", "")).toBe("Wahoo Kickr");
    expect(deviceLineText("Wahoo Kickr", "  ")).toBe("Wahoo Kickr");
  });

  it("splits the default fixture into the two lists and the remembered section (issue 668)", () => {
    const dto = stateOf(clusterStateFixture);
    const members = clusterMemberRows(dto);
    expect(members.map((row) => row.kind)).toEqual(["this", "member"]);
    expect(members[0]).toMatchObject({
      name: "LP-XPS 15",
      platform: "laptop",
      shortId: "8f3c",
      role: "Main",
      linkLevel: null,
      paired: "",
      note: "",
      meta: "this device · Main",
      canPair: false,
      canUnpair: false,
      canForget: false
    });
    expect(members[1]).toMatchObject({
      kind: "member",
      deviceId: "a41f0b2c3d4e5f60718293a4b5c6d7e8",
      name: "Pixel 8",
      platform: "phone",
      shortId: "",
      role: "Mirrored",
      linkLevel: 3,
      paired: "",
      note: "",
      meta: "Mirrored",
      canPair: false,
      canUnpair: true,
      canForget: false
    });
    const nonmembers = clusterNotInClusterRows(dto);
    expect(nonmembers.map((row) => row.kind)).toEqual(["nearby", "refused"]);
    expect(nonmembers[0]).toMatchObject({
      kind: "nearby",
      name: "Tab S6",
      shortId: "b07d",
      role: "",
      linkLevel: null,
      paired: "not paired",
      meta: "not paired",
      canPair: true,
      canUnpair: false,
      canForget: false
    });
    expect(nonmembers[1]).toMatchObject({
      kind: "refused",
      name: "ThinkPad",
      role: "",
      linkLevel: null,
      canPair: false,
      canUnpair: false,
      canForget: true
    });
    expect(nonmembers[1]?.paired).toMatch(/^refused \d\d:\d\d · not in the trust list$/);
    const remembered = clusterRememberedRows(dto);
    expect(remembered).toEqual([
      {
        deviceId: dto.session?.known[0]?.deviceId ?? "",
        name: "Wahoo Kickr",
        meta: "Trainer · remembered by LP-XPS 15"
      }
    ]);
  });

  it("lists a paired member only in Cluster members and keeps the second list empty (issue 668)", () => {
    const dto = stateOf(clusterStateConnectedFixture);
    const members = clusterMemberRows(dto);
    expect(members.map((row) => row.kind)).toEqual(["this", "member", "member"]);
    const others = members.filter((row) => row.kind === "member");
    expect(others.map((row) => [row.name, row.role, row.linkLevel])).toEqual([
      ["Pixel 8", "Mirrored", 2],
      ["Tab S6", "joining", 0]
    ]);
    // The short id comes from the nearby entry of the same deviceId.
    expect(others.map((row) => row.shortId)).toEqual(["a41f", "b07d"]);
    expect(clusterNotInClusterRows(dto)).toEqual([]);
  });

  it("moves a paired non-member to Not in the cluster with its bars and Unpair (issue 668)", () => {
    const dto = stateOf(clusterStateFixture);
    const session = dto.session;
    if (session === null) throw new Error("fixture has no session");
    const pixelId = dto.paired[0]?.deviceId ?? "";
    // Drop Pixel 8 from the replicated membership table: its row falls to the
    // `Not in the cluster` list with the PAIRED cell and the link bars.
    session.members = session.members.filter((member) => member.deviceId !== pixelId);
    expect(clusterMemberRows(dto).map((row) => row.kind)).toEqual(["this"]);
    const nonmembers = clusterNotInClusterRows(dto);
    expect(nonmembers.map((row) => row.kind)).toEqual(["paired", "nearby", "refused"]);
    const paired = nonmembers[0];
    expect(paired?.name).toBe("Pixel 8");
    expect(paired?.linkLevel).toBe(3);
    expect(paired?.paired).toBe(`paired ${formatHistoryWideDate(1798342697000)}`);
    expect(paired?.canUnpair).toBe(true);
  });

  it("puts this device in Not in the cluster while its row is not in the membership table (issue 668)", () => {
    const dto = stateOf(clusterStateFixture);
    const session = dto.session;
    if (session === null) throw new Error("fixture has no session");
    session.members = session.members.filter((member) => member.deviceId !== dto.thisDevice.id);
    expect(clusterMemberRows(dto).map((row) => row.kind)).toEqual(["member"]);
    const nonmembers = clusterNotInClusterRows(dto);
    expect(nonmembers.map((row) => row.kind)).toEqual(["this", "nearby", "refused"]);
    expect(nonmembers[0]?.meta).toBe("this device");
    expect(nonmembers[0]?.deviceId).toBe(dto.thisDevice.id);
    expect(nonmembers[0]?.canUnpair).toBe(false);
  });

  it("reads the head word from clusterStatus and keeps clusterState as the aggregate (issue 668)", () => {
    const state = stateOf(clusterStateReplicationFixture);
    expect(clusterStatusWord(state.clusterStatus)).toBe("Error");
    expect(state.clusterState).toBe("error");
    expect(clusterMemberRows(state).map((row) => [row.kind, row.linkLevel])).toEqual([
      ["this", null],
      ["member", 1],
      ["member", 0]
    ]);
    expect(state.session?.notice?.kind).toBe("role_change");
  });

  it("marks a refused-only peer that is also nearby as pairable and forgettable (CLU-02)", () => {
    const rows = nonmembersOf(clusterStateRefusedFixture);
    expect(rows.map((row) => row.kind)).toEqual(["this", "refused", "refused"]);
    expect(rows[0]?.role).toBe("");
    expect(rows[1]).toMatchObject({
      name: "ThinkPad",
      shortId: "c5e2",
      canPair: true,
      canForget: true
    });
    expect(rows[2]).toMatchObject({
      name: "OldPhone",
      shortId: "",
      canPair: false,
      canForget: true
    });
  });

  it("words a remembered entry with its role, priority and member (issue 668 §4.3)", () => {
    const rows = clusterRememberedRows(stateOf(clusterStateConnectedFixture));
    expect(rows.map((row) => [row.name, row.meta])).toEqual([
      ["Wahoo Kickr", "Trainer · remembered by LP-XPS 15"],
      ["Garmin HRM", "Heart rate · priority 1 · remembered by Pixel 8"]
    ]);
  });

  it("skips a remembered entry that is already the own, a paired or a member device", () => {
    const state = stateOf(clusterStateFixture);
    const session = state.session;
    if (session === null) throw new Error("fixture has no session");
    const known = session.known[0];
    if (known === undefined) throw new Error("fixture has no known entry");
    known.deviceId = state.paired[0]?.deviceId ?? "";
    expect(clusterRememberedRows(state)).toEqual([]);
  });

  it("finds display-name collisions over the one list: unique, two, three, trimmed (issue 638)", () => {
    expect([...displayNameCollisions([{ name: "Pixel 8" }, { name: "Tab S6" }])]).toEqual([]);
    expect([...displayNameCollisions([{ name: "Pixel 8" }, { name: "Pixel 8" }])]).toEqual([
      "Pixel 8"
    ]);
    expect(
      [...displayNameCollisions([{ name: "Pixel 8" }, { name: "Pixel 8" }, { name: "Pixel 8" }])]
    ).toEqual(["Pixel 8"]);
    // Exact, trimmed, no case folding.
    expect([...displayNameCollisions([{ name: "Pixel 8 " }, { name: "Pixel 8" }])]).toEqual([
      "Pixel 8"
    ]);
    expect([...displayNameCollisions([{ name: "pixel 8" }, { name: "Pixel 8" }])]).toEqual([]);
    expect([...displayNameCollisions([{ name: "" }, { name: "  " }])]).toEqual([]);
    expect([...displayNameCollisions([{ name: "A" }, { name: "" }, { name: "" }])]).toEqual([]);
  });

  it("shows the short id only on a colliding row that carries one (issue 638)", () => {
    const collisions = new Set(["Pixel 8"]);
    expect(rowShortIdText({ name: "Pixel 8", shortId: "d47e" }, collisions)).toBe("id d47e");
    expect(rowShortIdText({ name: "Tab S6", shortId: "b07d" }, collisions)).toBe("");
    // A remembered row has no short id in the DTO — never invent one.
    expect(rowShortIdText({ name: "Pixel 8", shortId: "" }, collisions)).toBe("");
  });

  it("handles a missing platform, name, short id and reason without inventing text", () => {
    expect(deviceLineText("Odd", null as unknown as string)).toBe("Odd");
    expect(
      [...displayNameCollisions([{ name: null as unknown as string }, { name: "A" }, { name: "A" }])]
    ).toEqual(["A"]);
    const collisions = new Set(["Pixel 8"]);
    expect(rowShortIdText({ name: "Pixel 8", shortId: null as unknown as string }, collisions)).toBe(
      ""
    );
    expect(
      rowShortIdText({ name: null as unknown as string, shortId: "abc" }, collisions)
    ).toBe("");
    expect(rowShortIdText({ name: "Pixel 8", shortId: "abc" }, new Set(["other"]))).toBe("");
    const refused = stateOf(clusterStateRefusedFixture).refused[0];
    if (refused === undefined) throw new Error("fixture has no refused peer");
    expect(refusalNoteText({ ...refused, reason: null as unknown as string })).toBe(
      `refused ${formatClockTime(refused.askedAtMs)}`
    );
  });

  it("renders the big status head from clusterStatus — every word, mark and tone input (issue 668 §3)", async () => {
    const words: readonly (readonly [string, string, string, string])[] = [
      ["synced", "Synced", "dot", "success"],
      ["syncing", "Syncing", "spinner", "neutral"],
      ["degraded", "Degraded", "dot", "warning"],
      ["error", "Error", "dot", "danger"],
      ["joining", "Joining", "spinner", "neutral"],
      ["reconnecting", "Reconnecting cluster", "dot", "warning"],
      ["no quorum", "No quorum", "dot", "warning"]
    ];
    for (const [word, text, mark, tone] of words) {
      Cluster.unmount();
      document.body.replaceChildren();
      const state = stateOf(clusterStateFixture);
      state.clusterStatus = word;
      const { screen } = await mountReady(state);
      const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
      expect(status?.hidden, word).toBe(false);
      expect(status?.dataset.status, word).toBe(word);
      expect(status?.dataset.mark, word).toBe(mark);
      expect(status?.dataset.tone, word).toBe(tone);
      const label = status?.querySelector(".sb-screen-cluster__status-word");
      expect(label?.textContent, word).toBe(text);
      // §3.2: the word is the live region, the caption line is not.
      expect(label?.getAttribute("role")).toBe("status");
      expect(label?.getAttribute("aria-live")).toBe("polite");
      expect(
        status?.querySelector<HTMLElement>(".sb-screen-cluster__status-dot")?.hidden,
        word
      ).toBe(mark !== "dot");
      expect(status?.querySelector<HTMLElement>(".sb-spinner")?.hidden, word).toBe(
        mark !== "spinner"
      );
      // §3.1: the role word and the quorum chip sit in the subline.
      expect(status?.querySelector(".sb-screen-cluster__status-role")?.textContent).toBe("Main · ");
      expect(status?.querySelector(".sb-screen-cluster__quorum-chip")?.textContent).toBe(
        "Quorum 1 of 2 · pair"
      );
      expect(
        status?.querySelector<HTMLElement>(".sb-screen-cluster__status-caption")?.hidden
      ).toBe(true);
    }
  });

  it("words the no-quorum chip with the warning border and the head says no quorum once", async () => {
    const state = stateOf(clusterStateFixture);
    const session = state.session;
    if (session === null) throw new Error("fixture has no session");
    session.quorum = { ...session.quorum, held: false };
    state.clusterStatus = "no quorum";
    const { screen } = await mountReady(state);
    const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe("No quorum");
    expect(
      status?.querySelector<HTMLElement>(".sb-screen-cluster__quorum-chip")?.dataset.held
    ).toBe("false");
    // No duplicate held/no-quorum word beside the chip (issue 668 §3.1).
    expect(screen.querySelector(".sb-screen-cluster__quorum-state")).toBeNull();
  });

  it("keeps the head on the settled word and its nodes while the aggregate clusterState flips (issue 668 §3.3)", async () => {
    const { screen } = await mountReady(clusterStateFixture);
    const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
    const word = status?.querySelector(".sb-screen-cluster__status-word");
    const dot = status?.querySelector(".sb-screen-cluster__status-dot");
    expect(word?.textContent).toBe("Synced");
    const base = defaultState();
    for (let tick = 0; tick < 4; tick += 1) {
      const answer = structuredClone(base);
      // The raw aggregate flips every poll; clusterStatus holds `synced`.
      answer.clusterState = tick % 2 === 0 ? "degraded" : "syncing";
      screen.applyState(answer);
      await flush();
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__status")).toBe(status);
      expect(status?.querySelector(".sb-screen-cluster__status-word")).toBe(word);
      expect(status?.querySelector(".sb-screen-cluster__status-dot")).toBe(dot);
      expect(word?.textContent).toBe("Synced");
      expect(status?.dataset.status).toBe("synced");
    }
  });

  it("renders no head at all for an absent or empty clusterStatus and passes an unknown word through (issue 668)", async () => {
    const state = defaultState();
    state.clusterStatus = "";
    const { screen } = await mountReady(state);
    const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
    expect(status?.hidden).toBe(true);
    expect(status?.dataset.status).toBeUndefined();
    expect(status?.dataset.mark).toBeUndefined();
    expect(status?.dataset.tone).toBeUndefined();
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe("");
    expect(status?.querySelector<HTMLElement>(".sb-screen-cluster__status-sub")?.hidden).toBe(true);

    screen.applyState({ ...defaultState(), clusterStatus: "odd" });
    await flush();
    expect(status?.hidden).toBe(false);
    expect(status?.dataset.status).toBe("odd");
    expect(status?.dataset.mark).toBe("dot");
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe("odd");
    // An unknown word still shows the session subline: the caption stays hidden.
    expect(status?.querySelector(".sb-screen-cluster__status-role")?.textContent).toBe("Main · ");
    expect(status?.querySelector<HTMLElement>(".sb-screen-cluster__status-caption")?.hidden).toBe(
      true
    );
  });

  it("updates the head when a different settled word arrives", async () => {
    const { screen } = await mountReady(clusterStateFixture);
    const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
    screen.applyState({ ...defaultState(), clusterStatus: "syncing" });
    await flush();
    expect(status?.dataset.status).toBe("syncing");
    expect(status?.dataset.mark).toBe("spinner");
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe("Syncing");
    expect(status?.querySelector<HTMLElement>(".sb-screen-cluster__status-dot")?.hidden).toBe(true);
    expect(status?.querySelector<HTMLElement>(".sb-spinner")?.hidden).toBe(false);
  });

  it("prints no per-device state word, state dot tone or STATE column anywhere (issue 668 §4.4)", async () => {
    const { screen } = await mountReady(clusterStateReplicationFixture);
    const rows = [...screen.querySelectorAll<HTMLElement>(".sb-screen-cluster__row")];
    expect(rows.map((row) => row.dataset.kind)).toEqual(["this", "member", "member"]);
    for (const row of rows) {
      expect(row.dataset.state).toBeUndefined();
      expect(row.querySelector(".sb-cluster-row-phone__state")?.textContent ?? "").toBe("");
      const rowText = row.textContent ?? "";
      for (const word of ["synced", "syncing", "degraded", "error"]) {
        expect(rowText, word).not.toContain(word);
      }
    }
    Cluster.unmount();
    document.body.replaceChildren();

    const wide = await mountReady(clusterStateReplicationFixture, { wide: true });
    for (const row of wide.screen.querySelectorAll<HTMLElement>(".sb-screen-cluster__row")) {
      expect(row.dataset.state).toBeUndefined();
      expect(row.querySelector(".sb-cluster-row-wide__controls")?.textContent ?? "").toBe("");
      expect(row.querySelector(".sb-cluster-row-wide__state")?.textContent ?? "").toBe("");
    }
    expect(wide.screen.querySelector(".sb-screen-cluster__column-state")).toBeNull();
  });

  it("prints no wire word, trust block, transport word or stray id on any cluster fixture (issues 636–638)", async () => {
    const fixtures: unknown[] = [
      clusterStateFixture,
      clusterStateEmptyFixture,
      clusterStatePairingFixture,
      clusterStateWrongCodeFixture,
      clusterStateConnectedFixture,
      clusterStateReplicationFixture,
      clusterStateRefusedFixture
    ];
    const forbidden = [
      "WHAT TRUST MEANS",
      "What trust means",
      "Wired",
      "Wi-Fi",
      "LAST CONVERGED",
      "key pinned",
      "pending",
      "stale",
      "blocked",
      "current",
      // issue 633: no `not reachable` word; the connection words are checked
      // with word boundaries below (the caption `Connection` and `connects`
      // stay).
      "not reachable"
    ];
    for (const fixture of fixtures) {
      for (const wide of [false, true]) {
        Cluster.unmount();
        document.body.replaceChildren();
        const { screen } = await mountReady(fixture, { wide });
        const text = screen.textContent ?? "";
        for (const word of forbidden) {
          expect(text, `${word} @ wide=${wide}`).not.toContain(word);
        }
        // Issue 633: no Connect / Disconnect button and no `connected` word.
        for (const word of ["Connect", "Disconnect", "connected"]) {
          expect(text, `${word} @ wide=${wide}`).not.toMatch(new RegExp(`\\b${word}\\b`));
        }
        // No fixture carries two devices of the same display name.
        expect(text, `stray id @ wide=${wide}`).not.toMatch(/\bid [0-9a-f]{4}\b/);
        expect(text).not.toContain("WHAT TRUST MEANS");
        expect(text).not.toContain(
          "Pairing grants trust · unpair revokes it."
        );
        expect(text).not.toContain("Replication copies the whole store");
      }
    }
  });
});

describe("Cluster link indicator (issue 633)", () => {
  const LEVELS: readonly (readonly [number, string, string[], unknown])[] = [
    [3, "link strength 3 of 3", ["true", "true", "true"], clusterStateFixture],
    [2, "link strength 2 of 3", ["true", "true", "false"], clusterStateConnectedFixture],
    [1, "link strength 1 of 3", ["true", "false", "false"], clusterStateReplicationFixture],
    [0, "no link", ["false", "false", "false"], clusterStateConnectedFixture]
  ];

  it("renders every level 0…3 from the fixtures on paired rows, wide and compact", async () => {
    for (const [level, label, lit, fixture] of LEVELS) {
      for (const wide of [false, true]) {
        Cluster.unmount();
        document.body.replaceChildren();
        const { screen } = await mountReady(fixture, { wide });
        const row = [...screen.querySelectorAll<HTMLElement>(".sb-screen-cluster__row")].find(
          (entry) => entry.querySelector(".sb-link-bars")?.getAttribute("aria-label") === label
        );
        expect(row, `${label} @ wide=${wide}`).toBeDefined();
        const bars = row?.querySelector<HTMLElement>(".sb-link-bars");
        expect(bars?.getAttribute("role")).toBe("img");
        expect(bars?.dataset.level).toBe(String(level));
        expect(
          [...(bars?.querySelectorAll<HTMLElement>(".sb-link-bar") ?? [])].map(
            (bar) => bar.dataset.lit
          )
        ).toEqual(lit);
        for (const bar of [...(bars?.querySelectorAll(".sb-link-bar") ?? [])]) {
          expect(bar.getAttribute("aria-hidden")).toBe("true");
        }
      }
    }
  });

  it("shows — in the wide CONNECTION cell and no bars on unpaired rows; the compact trail carries the bars beside the action", async () => {
    const wide = await mountReady(clusterStateFixture, { wide: true });
    for (const kind of ["this", "nearby", "refused"]) {
      const row = wide.screen.querySelector<HTMLElement>(
        `.sb-screen-cluster__row[data-kind="${kind}"]`
      );
      expect(row?.querySelector(".sb-cluster-row-wide__owns")?.textContent, kind).toBe("—");
      expect(row?.querySelector(".sb-link-bars"), kind).toBeNull();
    }
    for (const row of [...wide.screen.querySelectorAll<HTMLElement>(".sb-screen-cluster__remembered")]) {
      expect(row.querySelector(".sb-link-bars")).toBeNull();
    }
    Cluster.unmount();
    document.body.replaceChildren();

    const compact = await mountReady(clusterStateFixture);
    for (const kind of ["this", "nearby", "refused"]) {
      const row = compact.screen.querySelector<HTMLElement>(
        `.sb-screen-cluster__row[data-kind="${kind}"]`
      );
      expect(row?.querySelector(".sb-link-bars"), kind).toBeNull();
    }
    const member = compact.screen.querySelector<HTMLElement>(
      '.sb-screen-cluster__row[data-kind="member"]'
    );
    const bars = member?.querySelector(
      ".sb-cluster-row-phone__trail .sb-cluster-row-phone__connection .sb-link-bars"
    );
    expect(bars?.getAttribute("aria-label")).toBe("link strength 3 of 3");
    // The state slot stays in the trail collapsed with `""` (issue 668); the
    // bars and the action share the trail.
    expect(
      [...(member?.querySelector(".sb-cluster-row-phone__trail")?.children ?? [])].map(
        (child) => child.className
      )
    ).toEqual([
      "sb-cluster-row-phone__connection",
      "sb-cluster-row-phone__state",
      "sb-cluster-row-phone__action"
    ]);
  });

  it("does not repaint when the raw connected flag flaps at 1 Hz (issue 633)", async () => {
    const base = stateOf(clusterStateConnectedFixture);
    const first = base.paired[0];
    if (first === undefined) throw new Error("fixture has no paired peer");
    const pixelId = first.deviceId;
    first.linkLevel = 2;
    first.clusterState = "synced";
    let tick = 0;
    const { transport } = recordingTransport((command) => {
      if (!isClusterRead(command)) return undefined;
      const answer = structuredClone(base);
      const peer = answer.paired[0];
      if (peer !== undefined) {
        // The raw flag alternates every poll; the debounced level and state hold.
        peer.connected = tick % 2 === 0;
        peer.lastSeenAgeMs = tick % 2 === 0 ? 400 : 2500;
      }
      tick += 1;
      return Promise.resolve(answer);
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    const row = screen.querySelector<HTMLElement>(
      `.sb-screen-cluster__row[data-device-id="${pixelId}"]`
    );
    expect(row?.querySelector(".sb-link-bars")?.getAttribute("aria-label")).toBe(
      "link strength 2 of 3"
    );
    expect(row?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe("Mirrored");
    expect(
      row?.querySelector("sb-cluster-row-phone")?.getAttribute("state")
    ).toBe("");
    const nodes = [
      ...(screen.querySelector(".sb-screen-cluster__members-list")?.children ?? [])
    ];

    for (let step = 0; step < 4; step += 1) {
      await vi.advanceTimersByTimeAsync(CLUSTER_POLL_MS);
      await flush();
      // The same row nodes stay in the DOM: no rebuild, no repaint.
      const children = [
        ...(screen.querySelector(".sb-screen-cluster__members-list")?.children ?? [])
      ];
      expect(children.length).toBe(nodes.length);
      children.forEach((child, index) => expect(child).toBe(nodes[index]));
      expect(row?.isConnected).toBe(true);
      expect(row?.querySelector(".sb-link-bars")?.getAttribute("aria-label")).toBe(
        "link strength 2 of 3"
      );
      expect(row?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe("Mirrored");
      expect(screen.textContent).not.toContain("not reachable");
    }
    expect(tick).toBeGreaterThanOrEqual(3);
  });
});

describe("Cluster session block (CS-12: notice band, quorum chip, LEASES)", () => {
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

  // Issue 697: the band's resting line — one copy key per settled head word.
  const RESTING_WORDS: readonly (readonly [string, StringKey])[] = [
    ["synced", "screens.cluster.session.resting.synced"],
    ["syncing", "screens.cluster.session.resting.syncing"],
    ["joining", "screens.cluster.session.resting.joining"],
    ["no quorum", "screens.cluster.session.resting.noQuorum"],
    ["reconnecting", "screens.cluster.session.resting.reconnecting"],
    ["degraded", "screens.cluster.session.resting.degraded"],
    ["error", "screens.cluster.session.resting.error"]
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
    for (const key of NOTICE_KEYS_LIST) {
      const kind = key.split(".").at(-1) ?? "";
      expect(noticeText(kind)).toBe(t(key));
    }
    expect(noticeText("odd")).toBe("odd");
    for (const [word, key] of RESTING_WORDS) {
      expect(restingText(word), word).toBe(t(key));
    }
    expect(restingText("weird")).toBe("weird");
  });

  it("renders the pre-ride session: the status head carries the role and quorum chip, LEASES without an active permit", async () => {
    const { screen } = await mountReady();
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual(["Cluster members", "Not in the cluster", "Leases", "Remembered"]);

    // CLU-06 / issue 668: the role word and the pair chip sit in the head's
    // subline; the held/no-quorum word is the head word itself.
    const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe("Synced");
    expect(status?.querySelector(".sb-screen-cluster__status-role")?.textContent).toBe("Main · ");
    expect(status?.querySelector(".sb-screen-cluster__quorum-chip")?.textContent).toBe(
      "Quorum 1 of 2 · pair"
    );
    expect(screen.querySelector(".sb-screen-cluster__quorum-state")).toBeNull();
    // CLU-03: the session role of this device sits in the this-device row meta.
    const self = screen.querySelector('.sb-screen-cluster__row[data-kind="this"]');
    expect(self?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe(
      "this device · Main"
    );
    // Q19/Q20: no separate reconnecting line under LEASES any more.
    expect(screen.querySelector(".sb-screen-cluster__quorum-reconnect")).toBeNull();
    // issue 693: the STORE — line is gone (no element, no wrapper) in the session.
    expect(screen.querySelector(".sb-screen-cluster__store")).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__session-foot")).toBeNull();

    // CLU-07 / CLU-15: nothing is written, so the row shows NO active permit.
    const lease = screen.querySelector('.sb-screen-cluster__lease[data-kind="lease"]');
    expect(lease?.getAttribute("data-peripheral-id")).toBe("tacx-neo-2t");
    expect(lease?.getAttribute("data-state")).toBe("permit");
    expect(lease?.querySelector(".sb-screen-cluster__lease-name")?.textContent).toBe("Tacx NEO 2T");
    const leaseName = lease?.querySelector<HTMLElement>(".sb-screen-cluster__lease-name");
    expect(leaseName?.classList.contains("sb-name-cell")).toBe(true);
    expect(leaseName?.getAttribute("title")).toBe("Tacx NEO 2T");
    const leaseOwner = lease?.querySelector<HTMLElement>(".sb-screen-cluster__lease-owner");
    expect(leaseOwner?.classList.contains("sb-name-cell")).toBe(false);
    expect(leaseOwner?.getAttribute("title")).toBeNull();
    expect(lease?.querySelector(".sb-screen-cluster__lease-owner")?.textContent).toBe(
      "LP-XPS 15 · control"
    );
    expect(lease?.querySelector(".sb-screen-cluster__lease-permit")?.textContent).toBe(
      "no permit"
    );
    expect(lease?.querySelector(".sb-screen-cluster__lease-state")?.textContent).toBe("permit");
    const bars = [...(lease?.querySelectorAll(".sb-link-bar") ?? [])];
    expect(bars.map((bar) => bar.getAttribute("data-lit"))).toEqual(["true", "true", "true"]);
    expect(lease?.querySelector(".sb-link-bars")?.getAttribute("aria-label")).toBe(
      "link score 3 of 3"
    );

    // Issue 668 §4.3: the remembered entry is its own read-only section after Leases.
    const known = screen.querySelector(".sb-screen-cluster__remembered");
    expect(known?.querySelector(".sb-screen-cluster__remembered-name")?.textContent).toBe(
      "Wahoo Kickr"
    );
    expect(known?.querySelector(".sb-screen-cluster__remembered-meta")?.textContent).toBe(
      "Trainer · remembered by LP-XPS 15"
    );
    expect(known?.querySelector("sb-button-secondary")).toBeNull();
    expect(known?.querySelector(".sb-link-bars")).toBeNull();

    // Issue 697: with no notice the reserved band (56 px) holds the resting
    // status line for the settled head word (the fixture is `synced`).
    const band = screen.querySelector<HTMLElement>(".sb-screen-cluster__band");
    expect(band).not.toBeNull();
    expect(band?.getAttribute("data-notice")).toBe("");
    expect(band?.dataset.state).toBe("resting");
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__notice")?.hidden).toBe(true);
    const resting = screen.querySelector<HTMLElement>(".sb-screen-cluster__resting");
    expect(resting?.hidden).toBe(false);
    expect(resting?.dataset.status).toBe("synced");
    expect(screen.querySelector(".sb-screen-cluster__resting-label")?.textContent).toBe(
      "Session healthy · all devices in sync"
    );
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
    // Issue 697: a notice hides the resting row; the band holds one row only.
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__band")?.dataset.state).toBe(
      "notice"
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__resting")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__quorum-chip")?.textContent).toBe(
      "Quorum 2 of 3"
    );
    // CLU-07: the owner + active permit with fence and TTL state.
    const lease = screen.querySelector('.sb-screen-cluster__lease[data-kind="lease"]');
    expect(lease?.querySelector(".sb-screen-cluster__lease-permit")?.textContent).toBe(
      "permit · fence 7 · 2.1 s left"
    );
    expect(screen.querySelectorAll(".sb-screen-cluster__remembered")).toHaveLength(2);
    expect(screen.querySelectorAll('.sb-screen-cluster__row[data-kind="remembered"]')).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-cluster__row")).toHaveLength(3);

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
    // Issue 697: the resting row returns with the settled word (`degraded`).
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__band")?.dataset.state).toBe(
      "resting"
    );
    const resting = screen.querySelector<HTMLElement>(".sb-screen-cluster__resting");
    expect(resting?.hidden).toBe(false);
    expect(resting?.dataset.status).toBe("degraded");
    expect(screen.querySelector(".sb-screen-cluster__resting-label")?.textContent).toBe(
      "Degraded · a device is behind, data may lag"
    );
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
    // The core's settled head word (issue 668): reconnecting wins over no quorum.
    state.clusterStatus = "reconnecting";
    const lease = session.leases[0];
    if (lease === undefined) throw new Error("fixture has no lease");
    lease.activePermit = null;
    lease.state = "lost";
    const { screen } = await mountReady(state);

    // The drop rule's `reconnecting cluster` word moves into the head (§3.1).
    const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
    expect(status?.dataset.status).toBe("reconnecting");
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe(
      "Reconnecting cluster"
    );
    expect(status?.querySelector<HTMLElement>(".sb-screen-cluster__status-dot")?.hidden ?? true).toBe(
      false
    );
    expect(screen.querySelector(".sb-screen-cluster__quorum-reconnect")).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__quorum-chip")?.textContent).toBe(
      "Quorum 2 of 3"
    );
    const chip = screen.querySelector<HTMLElement>(".sb-screen-cluster__quorum-chip");
    expect(chip?.getAttribute("data-held")).toBe("false");
    expect(screen.querySelector(".sb-screen-cluster__quorum-state")).toBeNull();
    // The head word is the no-quorum word when quorum is lost and nothing
    // outranks it (first match of the core's precedence table).
    screen.applyState({ ...structuredClone(state), clusterStatus: "no quorum" });
    await flush();
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe("No quorum");
    const row = screen.querySelector('.sb-screen-cluster__lease[data-kind="lease"]');
    expect(row?.getAttribute("data-state")).toBe("lost");
    expect(row?.querySelector(".sb-screen-cluster__lease-state")?.textContent).toBe(
      "lost · re-claim"
    );
    expect(row?.querySelector(".sb-screen-cluster__lease-permit")?.textContent).toBe("no permit");
  });

  it("states the record-only inventory and drops the remembered rows when KNOWN is empty", async () => {
    const state = connectedState();
    const session = sessionOf(state);
    session.leases = [];
    session.known = [];
    session.recordOnly = true;
    session.notice = { kind: "record_only", severity: "info", atMs: 1798342700000 };
    const { screen } = await mountReady(state);
    const notes = [...screen.querySelectorAll<HTMLElement>(".sb-screen-cluster__session-empty")].map(
      (entry) => entry.textContent
    );
    expect(notes).toContain(t("screens.cluster.session.lease.empty"));
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__leases-table")?.hidden).toBe(true);
    expect(screen.querySelectorAll('.sb-screen-cluster__lease[data-kind="lease"]')).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-cluster__remembered")).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-cluster__remembered-list")).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-cluster__remembered-table")).toHaveLength(0);
    // CLU-15: the standing record-only notice words itself in the band.
    expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe(
      t("screens.cluster.session.notice.record_only")
    );
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-cluster__notice")?.getAttribute("data-kind")
    ).toBe("record_only");
  });

  it("shows the resting head and no session section without a session", async () => {
    const { screen } = await mountReady(emptyState());
    expect(screen.querySelector(".sb-screen-cluster__band")).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__lease")).toBeNull();
    expect(screen.querySelector(".sb-screen-cluster__leases-table")).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__quorum-chip")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-cluster__lease-state")).toBeNull();
    const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe(
      "No session yet"
    );
    expect(status?.querySelector(".sb-screen-cluster__status-caption")?.textContent).toBe(
      "It forms by itself when a paired device is on the local network."
    );
    const labels = [...screen.querySelectorAll(".sb-section-label__label")].map(
      (entry) => entry.textContent
    );
    expect(labels).toEqual(["Not in the cluster"]);
  });

  it("renders the wide LEASES table with its caption row, the score bars and the proxied path (issue 634)", async () => {
    const state = connectedState();
    const session = sessionOf(state);
    const lease = session.leases[0];
    if (lease === undefined) throw new Error("fixture has no lease");
    lease.score = 2;
    lease.viaDeviceName = "Pixel 8";
    lease.viaDeviceId = "a41f0b2c3d4e5f60718293a4b5c6d7e8";
    const { screen } = await mountReady(state, { wide: true });
    const leaseTable = screen.querySelector<HTMLElement>(".sb-screen-cluster__leases-table");
    expect(leaseTable?.getAttribute("role")).toBe("table");
    expect(leaseTable?.classList.contains("sb-table-surface")).toBe(true);
    expect(leaseTable?.getAttribute("aria-label")).toBe("Leases");
    const headers = [...(leaseTable?.querySelectorAll('[role="columnheader"]') ?? [])].map(
      (cell) => cell.textContent
    );
    expect(headers).toEqual(["Peripheral", "Owner", "Permit", "State"]);
    const leaseRow = screen.querySelector('.sb-screen-cluster__lease[data-kind="lease"]');
    expect(leaseRow?.getAttribute("role")).toBe("none");
    const row = leaseRow?.querySelector(".sb-screen-cluster__lease-row");
    expect(row?.getAttribute("role")).toBe("row");
    for (const cell of ["lease-name", "lease-owner", "lease-permit", "lease-state"]) {
      expect(row?.querySelector(`.sb-screen-cluster__${cell}`)?.getAttribute("role")).toBe("cell");
    }
    expect(row?.querySelector(".sb-screen-cluster__lease-owner")?.textContent).toBe(
      "LP-XPS 15 · control · via Pixel 8"
    );
    const bars = [...(row?.querySelectorAll(".sb-link-bar") ?? [])];
    expect(bars.map((bar) => bar.getAttribute("data-lit"))).toEqual(["true", "true", "false"]);
    expect(row?.querySelector(".sb-link-bars")?.getAttribute("aria-label")).toBe(
      "link score 2 of 3"
    );

    // Issue 668 §4.3: the remembered entries are the read-only section after Leases.
    const knownRows = [...screen.querySelectorAll<HTMLElement>(".sb-screen-cluster__remembered")];
    expect(knownRows).toHaveLength(2);
    expect(knownRows[0]?.querySelector(".sb-screen-cluster__remembered-name")?.textContent).toBe(
      "Wahoo Kickr"
    );
    expect(knownRows[0]?.querySelector(".sb-screen-cluster__remembered-meta")?.textContent).toBe(
      "Trainer · remembered by LP-XPS 15"
    );
    expect(knownRows[1]?.querySelector(".sb-screen-cluster__remembered-name")?.textContent).toBe(
      "Garmin HRM"
    );
    expect(knownRows[1]?.querySelector(".sb-screen-cluster__remembered-meta")?.textContent).toBe(
      "Heart rate · priority 1 · remembered by Pixel 8"
    );

    // A later poll updates the row in place and keeps one caption row.
    const next = connectedState();
    const nextSession = sessionOf(next);
    const nextPermit = nextSession.leases[0]?.activePermit ?? null;
    if (nextPermit === null) throw new Error("fixture lease has no permit");
    nextPermit.expiresInMs = 900;
    screen.applyState(next);
    await flush();
    expect(screen.querySelector(".sb-screen-cluster__lease-permit")?.textContent).toBe(
      "permit · fence 7 · 0.9 s left"
    );
    expect(screen.querySelectorAll(".sb-screen-cluster__lease-columns")).toHaveLength(1);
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
    if (members[0] !== undefined) members[0].role = "mirrored";
    const lease = session.leases[0];
    if (lease === undefined) throw new Error("fixture has no lease");
    lease.state = "stale";
    lease.activePermit = null;
    const { screen } = await mountReady(state);
    expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe(
      t("screens.cluster.session.notice.claim_conflict")
    );
    // The ROLE column follows the session: this device Mirrored, Pixel 8 Main.
    const self = screen.querySelector('.sb-screen-cluster__row[data-kind="this"]');
    expect(self?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe(
      "this device · Mirrored"
    );
    expect(self?.querySelector("sb-cluster-row-phone")?.getAttribute("state") ?? "").toBe("");
    const pixel = screen.querySelector<HTMLElement>(
      '.sb-screen-cluster__row[data-device-id="a41f0b2c3d4e5f60718293a4b5c6d7e8"]'
    );
    expect(pixel?.querySelector("sb-cluster-row-phone")?.getAttribute("meta")).toBe("Main");
    expect(pixel?.dataset.state).toBeUndefined();
    expect(
      screen
        .querySelector('.sb-screen-cluster__lease[data-kind="lease"] .sb-screen-cluster__lease-state')
        ?.textContent
    ).toBe("stale");
  });

  it("words the resting band line for every settled word (issue 697)", async () => {
    for (const [word, key] of RESTING_WORDS) {
      Cluster.unmount();
      document.body.replaceChildren();
      const state = defaultState();
      sessionOf(state).notice = null;
      state.clusterStatus = word;
      const { screen } = await mountReady(state);
      const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
      const band = screen.querySelector<HTMLElement>(".sb-screen-cluster__band");
      const notice = screen.querySelector<HTMLElement>(".sb-screen-cluster__notice");
      const resting = screen.querySelector<HTMLElement>(".sb-screen-cluster__resting");
      const label = screen.querySelector(".sb-screen-cluster__resting-label");
      expect(notice?.hidden, word).toBe(true);
      expect(resting?.hidden, word).toBe(false);
      expect(resting?.dataset.status, word).toBe(word);
      expect(label?.textContent, word).toBe(t(key));
      expect(band?.dataset.state, word).toBe("resting");
      // Head/band agreement: the band prints the same settled word as the head.
      expect(resting?.dataset.status, word).toBe(status?.dataset.status);
    }
  });

  it("swaps the notice and resting rows keeping node identity and one visible row (issue 697)", async () => {
    const { screen } = await mountReady(connectedState());
    const band = screen.querySelector<HTMLElement>(".sb-screen-cluster__band");
    const noticeRow = screen.querySelector<HTMLElement>(".sb-screen-cluster__notice");
    const restingRow = screen.querySelector<HTMLElement>(".sb-screen-cluster__resting");
    const restingLabel = screen.querySelector<HTMLElement>(".sb-screen-cluster__resting-label");
    const noticeLabel = screen.querySelector<HTMLElement>(".sb-screen-cluster__notice-label");
    const visibleRows = (): HTMLElement[] =>
      [
        ...screen.querySelectorAll<HTMLElement>(
          ".sb-screen-cluster__notice, .sb-screen-cluster__resting"
        )
      ].filter((el) => !el.hidden);
    expect(visibleRows()).toHaveLength(1);

    // The notice clears: the resting row takes over with the settled word.
    const cleared = connectedState();
    sessionOf(cleared).notice = null;
    screen.applyState(cleared);
    await flush();
    expect(band?.dataset.state).toBe("resting");
    expect(noticeRow?.hidden).toBe(true);
    expect(restingRow?.hidden).toBe(false);
    expect(restingRow?.dataset.status).toBe("degraded");
    expect(restingLabel?.textContent).toBe(t("screens.cluster.session.resting.degraded"));
    expect(visibleRows()).toHaveLength(1);

    // A notice arrives again: the resting row hides, the notice row is the one row.
    const withNotice = connectedState();
    sessionOf(withNotice).notice = { kind: "record_only", severity: "info", atMs: 1798342700000 };
    screen.applyState(withNotice);
    await flush();
    expect(band?.dataset.state).toBe("notice");
    expect(restingRow?.hidden).toBe(true);
    expect(restingRow?.dataset.status).toBeUndefined();
    expect(restingLabel?.textContent).toBe("");
    expect(noticeRow?.hidden).toBe(false);
    expect(noticeLabel?.textContent).toBe(t("screens.cluster.session.notice.record_only"));
    expect(visibleRows()).toHaveLength(1);

    // Four 1 Hz repaints with an unchanged settled word keep every node (NFR-53).
    for (let tick = 0; tick < 4; tick += 1) {
      const answer = connectedState();
      sessionOf(answer).notice = null;
      answer.clusterState = tick % 2 === 0 ? "degraded" : "syncing";
      screen.applyState(answer);
      await flush();
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__band")).toBe(band);
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__notice")).toBe(noticeRow);
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__resting")).toBe(restingRow);
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__resting-label")).toBe(
        restingLabel
      );
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__notice-label")).toBe(
        noticeLabel
      );
      expect(restingRow?.dataset.status).toBe("degraded");
      expect(visibleRows()).toHaveLength(1);
    }
  });

  it("leaves the band empty for an empty or no-session word and passes an unknown word through (issue 697)", async () => {
    for (const word of ["", CLUSTER_STATUS_NO_SESSION]) {
      Cluster.unmount();
      document.body.replaceChildren();
      const state = defaultState();
      sessionOf(state).notice = null;
      state.clusterStatus = word;
      const { screen } = await mountReady(state);
      const band = screen.querySelector<HTMLElement>(".sb-screen-cluster__band");
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__notice")?.hidden, word).toBe(
        true
      );
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__resting")?.hidden, word).toBe(
        true
      );
      expect(band?.dataset.state, word).toBe("empty");
      expect(screen.querySelector(".sb-screen-cluster__resting-label")?.textContent, word).toBe("");
      expect(
        screen.querySelector<HTMLElement>(".sb-screen-cluster__resting")?.dataset.status,
        word
      ).toBeUndefined();
    }
    Cluster.unmount();
    document.body.replaceChildren();
    const weird = defaultState();
    sessionOf(weird).notice = null;
    weird.clusterStatus = "weird";
    const { screen } = await mountReady(weird);
    const resting = screen.querySelector<HTMLElement>(".sb-screen-cluster__resting");
    expect(resting?.hidden).toBe(false);
    expect(resting?.dataset.status).toBe("weird");
    expect(screen.querySelector(".sb-screen-cluster__resting-label")?.textContent).toBe("weird");
  });

  it("puts the error status row above an open notice in the band (issue 763)", async () => {
    const state = stateOf(clusterStateReplicationFixture);
    expect(state.clusterStatus).toBe("error");
    expect(sessionOf(state).notice?.kind).toBe("role_change");
    const { screen } = await mountReady(state);
    const status = screen.querySelector<HTMLElement>(".sb-screen-cluster__status");
    expect(status?.querySelector(".sb-screen-cluster__status-word")?.textContent).toBe("Error");
    expect(status?.dataset.status).toBe("error");
    const band = screen.querySelector<HTMLElement>(".sb-screen-cluster__band");
    const noticeRow = screen.querySelector<HTMLElement>(".sb-screen-cluster__notice");
    const restingRow = screen.querySelector<HTMLElement>(".sb-screen-cluster__resting");
    expect(band?.dataset.state).toBe("resting");
    expect(band?.dataset.notice).toBe("role_change");
    expect(restingRow?.hidden).toBe(false);
    expect(restingRow?.dataset.status).toBe("error");
    expect(screen.querySelector(".sb-screen-cluster__resting-label")?.textContent).toBe(
      t("screens.cluster.session.resting.error")
    );
    expect(noticeRow?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe("");
    const visibleRows = [
      ...screen.querySelectorAll<HTMLElement>(
        ".sb-screen-cluster__notice, .sb-screen-cluster__resting"
      )
    ].filter((el) => !el.hidden);
    expect(visibleRows).toHaveLength(1);
  });

  it("keeps the notice row above the resting row for a non-error status (issue 763)", async () => {
    const state = connectedState();
    sessionOf(state).notice = { kind: "role_change", severity: "info", atMs: 1798342700000 };
    const { screen } = await mountReady(state);
    const band = screen.querySelector<HTMLElement>(".sb-screen-cluster__band");
    const noticeRow = screen.querySelector<HTMLElement>(".sb-screen-cluster__notice");
    const restingRow = screen.querySelector<HTMLElement>(".sb-screen-cluster__resting");
    expect(band?.dataset.state).toBe("notice");
    expect(noticeRow?.hidden).toBe(false);
    expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe(
      t("screens.cluster.session.notice.role_change")
    );
    expect(restingRow?.hidden).toBe(true);
  });

  it("returns the queued notice when the status leaves error (issue 763)", async () => {
    const errorState = stateOf(clusterStateReplicationFixture);
    const { screen } = await mountReady(errorState);
    const band = screen.querySelector<HTMLElement>(".sb-screen-cluster__band");
    const noticeRow = screen.querySelector<HTMLElement>(".sb-screen-cluster__notice");
    expect(band?.dataset.notice).toBe("role_change");
    expect(noticeRow?.hidden).toBe(true);
    const recovered = structuredClone(errorState);
    recovered.clusterStatus = "degraded";
    screen.applyState(recovered);
    await flush();
    expect(band?.dataset.notice).toBe("role_change");
    expect(band?.dataset.state).toBe("notice");
    expect(noticeRow?.hidden).toBe(false);
    expect(screen.querySelector(".sb-screen-cluster__notice-label")?.textContent).toBe(
      t("screens.cluster.session.notice.role_change")
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__resting")?.hidden).toBe(true);
  });

  it("keeps the band nodes while error and a notice stay open (issue 763)", async () => {
    const state = stateOf(clusterStateReplicationFixture);
    const { screen } = await mountReady(state);
    const band = screen.querySelector<HTMLElement>(".sb-screen-cluster__band");
    const noticeRow = screen.querySelector<HTMLElement>(".sb-screen-cluster__notice");
    const restingRow = screen.querySelector<HTMLElement>(".sb-screen-cluster__resting");
    const restingLabel = screen.querySelector<HTMLElement>(".sb-screen-cluster__resting-label");
    const noticeLabel = screen.querySelector<HTMLElement>(".sb-screen-cluster__notice-label");
    for (let tick = 0; tick < 4; tick += 1) {
      const answer = structuredClone(state);
      answer.clusterState = tick % 2 === 0 ? "degraded" : "syncing";
      screen.applyState(answer);
      await flush();
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__band")).toBe(band);
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__notice")).toBe(noticeRow);
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__resting")).toBe(restingRow);
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__resting-label")).toBe(
        restingLabel
      );
      expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__notice-label")).toBe(
        noticeLabel
      );
      expect(band?.dataset.state).toBe("resting");
      expect(band?.dataset.notice).toBe("role_change");
    }
  });
});

describe("Cluster ring node identity across the poll (issue 731)", () => {
  it("skips an identical DTO and keeps the scan and head rings on a changed one", async () => {
    const state = {
      ...(structuredClone(clusterStateEmptyFixture) as unknown as ClusterStateDto),
      discovery: "scanning",
      clusterStatus: "joining"
    };
    const { screen } = await mountReady(state);
    const scanRing = screen.querySelector(".sb-screen-cluster__scan .sb-spinner");
    const headRing = screen.querySelector(".sb-screen-cluster__status-spinner");
    expect(scanRing).not.toBeNull();
    expect(headRing).not.toBeNull();
    const sections = screen.querySelector<HTMLElement>(".sb-screen-cluster__sections");
    expect(sections).not.toBeNull();
    if (sections === null) return;

    const mutations: MutationRecord[] = [];
    const observer = new MutationObserver((records) => mutations.push(...records));
    observer.observe(sections, { childList: true });

    screen.applyState(structuredClone(state));
    await flush();
    expect(mutations).toHaveLength(0);
    expect(screen.querySelector(".sb-screen-cluster__scan .sb-spinner")).toBe(scanRing);
    expect(screen.querySelector(".sb-screen-cluster__status-spinner")).toBe(headRing);

    // A changed DTO still renders: the head flips off its spinner, both rings keep
    // their nodes and the sections are not re-attached.
    const changed = structuredClone(state);
    changed.clusterStatus = "no session";
    screen.applyState(changed);
    await flush();
    expect(mutations).toHaveLength(0);
    expect(screen.querySelector(".sb-screen-cluster__scan .sb-spinner")).toBe(scanRing);
    expect(screen.querySelector(".sb-screen-cluster__status-spinner")).toBe(headRing);
    expect(screen.querySelector<HTMLElement>(".sb-screen-cluster__status-spinner")?.hidden).toBe(
      true
    );
    observer.disconnect();
  });
});

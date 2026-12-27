// <sb-unfinished-ride-offer> tests (issue 462 finding 11): the shared block
// every start path mounts while a ride a crash left unfinished is waiting —
// its copy and two contract buttons, the bubbling `sb-action` they emit, the
// `ride-id` prop, the tolerant `home_state` read and the refusal-text parser.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import {
  setTransport,
  type HomeDto,
  type Transport
} from "../ipc";
import {
  SbUnfinishedRideOffer,
  UNFINISHED_OFFER_ACTIONS,
  fetchUnfinishedRideId,
  unfinishedRideIdFromError
} from "./unfinishedRideOffer";

const flush = async (turns = 6): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

afterEach(() => {
  setTransport(null);
  document.body.replaceChildren();
});

function createOffer(): SbUnfinishedRideOffer {
  const offer = document.createElement("sb-unfinished-ride-offer") as SbUnfinishedRideOffer;
  document.body.append(offer);
  return offer;
}

describe("unfinished-ride offer element", () => {
  it("registers the custom element and renders the shared copy with two secondary actions", async () => {
    expect(customElements.get("sb-unfinished-ride-offer")).toBe(SbUnfinishedRideOffer);
    const offer = createOffer();
    await flush();

    expect(offer.classList.contains("sb-unfinished-offer")).toBe(true);
    expect(offer.querySelector(".sb-unfinished-offer__title")?.textContent).toBe(
      t("components.unfinishedRideOffer.title")
    );
    expect(offer.querySelector(".sb-unfinished-offer__body")?.textContent).toBe(
      t("components.unfinishedRideOffer.body")
    );
    const buttons = [...(offer.querySelectorAll(".sb-unfinished-offer__actions > *") ?? [])];
    expect(buttons.map((button) => button.tagName.toLowerCase())).toEqual([
      "sb-button-secondary",
      "sb-button-secondary"
    ]);
    expect(buttons.map((button) => button.textContent?.trim())).toEqual([
      t("components.unfinishedRideOffer.resume"),
      t("components.unfinishedRideOffer.startFresh")
    ]);
    expect(buttons.map((button) => button.getAttribute("action"))).toEqual([
      UNFINISHED_OFFER_ACTIONS.resume,
      UNFINISHED_OFFER_ACTIONS.startFresh
    ]);
  });

  it("emits the buttons' own bubbling sb-action (resume / startFresh), never a command", async () => {
    const offer = createOffer();
    await flush();
    const seen: Array<Record<string, unknown>> = [];
    document.body.addEventListener("sb-action", (event) => {
      seen.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
    });

    const buttons = [...offer.querySelectorAll("sb-button-secondary")];
    for (const button of buttons) {
      button.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    }
    expect(seen).toEqual([
      { name: UNFINISHED_OFFER_ACTIONS.resume },
      { name: UNFINISHED_OFFER_ACTIONS.startFresh }
    ]);
  });

  it("reflects ride-id, keeps one build across re-renders and accepts the attribute path", async () => {
    const offer = createOffer();
    await flush();
    expect(offer.rideId).toBe("");
    expect(offer.getAttribute("data-ride-id")).toBe("");

    offer.rideId = "ride-2026-12-15-01";
    await flush();
    expect(offer.rideId).toBe("ride-2026-12-15-01");
    expect(offer.getAttribute("ride-id")).toBe("ride-2026-12-15-01");
    expect(offer.getAttribute("data-ride-id")).toBe("ride-2026-12-15-01");
    const title = offer.querySelector(".sb-unfinished-offer__title");

    // Setting the same value early-returns; a new value re-renders in place.
    offer.rideId = "ride-2026-12-15-01";
    offer.rideId = "ride-2026-12-16-02";
    await flush();
    expect(offer.getAttribute("ride-id")).toBe("ride-2026-12-16-02");
    expect(offer.getAttribute("data-ride-id")).toBe("ride-2026-12-16-02");
    expect(offer.querySelector(".sb-unfinished-offer__title")).toBe(title);

    // The observed attribute writes the same property; removing it clears it.
    offer.setAttribute("ride-id", "ride-attr");
    await flush();
    expect(offer.rideId).toBe("ride-attr");
    offer.removeAttribute("ride-id");
    await flush();
    expect(offer.rideId).toBe("");
    expect(offer.getAttribute("data-ride-id")).toBe("");
    // `applyProps` routes through the same setter.
    offer.applyProps({ rideId: "ride-props" });
    await flush();
    expect(offer.getAttribute("ride-id")).toBe("ride-props");
  });
});

describe("unfinished-ride helpers", () => {
  it("reads home_state().unfinishedRideId tolerantly: id, null and a failed read", async () => {
    setTransport((() =>
      Promise.resolve({ unfinishedRideId: "ride-1" } as unknown as HomeDto)) as Transport);
    expect(await fetchUnfinishedRideId()).toBe("ride-1");

    setTransport((() =>
      Promise.resolve({ unfinishedRideId: null } as unknown as HomeDto)) as Transport);
    expect(await fetchUnfinishedRideId()).toBeNull();

    // A malformed marker counts as none waiting.
    setTransport((() => Promise.resolve({} as unknown as HomeDto)) as Transport);
    expect(await fetchUnfinishedRideId()).toBeNull();

    // A failed read is tolerated: none waiting.
    setTransport(() => Promise.reject({ message: "no bridge", retryable: false }));
    expect(await fetchUnfinishedRideId()).toBeNull();
  });

  it("reads the waiting ride id out of the core's refusal text only", () => {
    expect(
      unfinishedRideIdFromError({
        message: "an unfinished ride (ride-2026-12-15-01) is waiting: resume it or start fresh"
      })
    ).toBe("ride-2026-12-15-01");
    expect(unfinishedRideIdFromError({ message: "no workout selected" })).toBeNull();
    expect(unfinishedRideIdFromError({ message: "" })).toBeNull();
  });
});

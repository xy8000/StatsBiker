// <sb-unfinished-ride-offer> — the one "unfinished ride waiting" block
// (issue 462 finding 11, DATA-01, §8.6).
//
// A crash or kill leaves a ride unfinished and the core recovers it at shell
// start; `go` and `start_free_ride` refuse with `AppError::UnfinishedRide`
// ("an unfinished ride (<id>) is waiting: resume it or start fresh") until the
// athlete resumes it or starts fresh. The block makes that a visible blocking
// state on every start path instead of a refusal after the fact: 01 Home puts
// it at the TOP of the content (above Start workout / planned / devices), and
// the start screens (02 Choose workout, 03 Pre-ride check, Ride start, the
// free-ride start step) render it in place of their selectable content until
// it is resolved.
//
// Non-contract module under ui/src/lib/ (like the tab bar and the menu): it
// holds the copy, the surface box and the two contract buttons. The buttons
// are plain `sb-button-secondary` controls that emit the bubbling
// `sb-action { name }` of the contract — `resume` and `startFresh` — and the
// screen that mounts the offer decides what the action means (the shell's
// one handler from `Home.ts` answers both). The block never calls a command
// itself and never reads a route.
//
// Props:
//   ride-id   the ride id the core reported (`home_state().unfinishedRideId`);
//             reflected to `ride-id` and `data-ride-id` so a test and the
//             Resume re-emit can name the same ride.

import "./unfinishedRideOffer.css";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { t } from "../copy/strings";
import { SbElement, setAttributeIfChanged } from "./element";
import { homeState } from "../ipc";

/** The two sb-action names the offer's buttons emit (they bubble). */
export const UNFINISHED_OFFER_ACTIONS = {
  resume: "resume",
  startFresh: "startFresh"
} as const;

/**
 * The core's unfinished-ride refusal (AppError::UnfinishedRide): the message
 * is the one stable handle, `ErrorDto` carries no code. Returns the waiting
 * ride id or null for any other error.
 */
const UNFINISHED_RIDE_REFUSAL = /^an unfinished ride \((.+)\) is waiting: resume it or start fresh$/;

export function unfinishedRideIdFromError(error: { message: string }): string | null {
  const match = UNFINISHED_RIDE_REFUSAL.exec(error.message);
  return match?.[1] ?? null;
}

/**
 * Read the unfinished-ride marker for a start screen (issue 462 finding 11):
 * `home_state().unfinishedRideId` — the same read Home makes — tolerant, so a
 * failed read counts as "none waiting" and never becomes a screen error. The
 * core's refusal stays the backstop.
 */
export function fetchUnfinishedRideId(): Promise<string | null> {
  return homeState().then(
    (dto) => (typeof dto.unfinishedRideId === "string" ? dto.unfinishedRideId : null),
    () => null
  );
}

export class SbUnfinishedRideOffer extends SbElement {
  static readonly observedAttributes = ["ride-id"];

  #rideId = "";
  #built = false;

  /** The ride id the offer stands for; empty while unknown. */
  get rideId(): string {
    return this.#rideId;
  }

  set rideId(value: string) {
    if (value === this.#rideId) return;
    this.#rideId = value;
    this.reflectString("ride-id", value);
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-unfinished-offer");
    this.reflectString("ride-id", this.#rideId);
    setAttributeIfChanged(this, "data-ride-id", this.#rideId);
    if (this.#built) return;

    const title = document.createElement("p");
    title.className = "sb-unfinished-offer__title";
    title.textContent = t("components.unfinishedRideOffer.title");

    const body = document.createElement("p");
    body.className = "sb-unfinished-offer__body";
    body.textContent = t("components.unfinishedRideOffer.body");

    const actions = document.createElement("div");
    actions.className = "sb-unfinished-offer__actions";

    const resume = document.createElement("sb-button-secondary") as ButtonSecondary;
    resume.applyProps({
      label: t("components.unfinishedRideOffer.resume"),
      action: UNFINISHED_OFFER_ACTIONS.resume
    });

    const startFresh = document.createElement("sb-button-secondary") as ButtonSecondary;
    startFresh.applyProps({
      label: t("components.unfinishedRideOffer.startFresh"),
      action: UNFINISHED_OFFER_ACTIONS.startFresh
    });

    actions.append(resume, startFresh);
    this.replaceChildren(title, body, actions);
    this.#built = true;
  }
}

if (!customElements.get("sb-unfinished-ride-offer")) {
  customElements.define("sb-unfinished-ride-offer", SbUnfinishedRideOffer);
}

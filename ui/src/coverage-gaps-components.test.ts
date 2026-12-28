// Contract components and ride instruments: the defensive prop paths.
//
// Every component setter accepts the attribute string form, a missing value
// (null / undefined from a removed attribute or an absent prop) and the empty
// string; a naive call site hands any of the three. This file sweeps every
// registered element of the component layer with those values (and a click on
// the host before and after its first render) so the fallbacks stay exercised
// without one bespoke test per property.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it } from "vitest";
import "./main";

const flush = async (turns = 6): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

/** Component elements of the contract layer (no screens, no app shell). */
const COMPONENT_TAGS = [
  "sb-button-primary",
  "sb-button-secondary",
  "sb-menu-button",
  "sb-focus-ring",
  "sb-screen-header",
  "sb-screen-header-phone",
  "sb-nav-rail",
  "sb-laptop-shell",
  "sb-ride-topbar",
  "sb-chart-panel",
  "sb-bottom-bar-two-action",
  "sb-bottom-bar-three-action",
  "sb-section-label",
  "sb-list-tile",
  "sb-device-chip",
  "sb-status-chip",
  "sb-empty-state",
  "sb-notice-badge",
  "sb-stat-power",
  "sb-stat-target",
  "sb-stat-trio",
  "sb-current-block",
  "sb-overview-strip",
  "sb-scale-stepper",
  "sb-notice",
  "sb-notice-dialog",
  "sb-dialog-shell",
  "sb-dialog-danger",
  "sb-dialog-form",
  "sb-segmented-control",
  "sb-segmented-control-three",
  "sb-stepper",
  "sb-toggle-row",
  "sb-device-row",
  "sb-pref-row",
  "sb-pref-row-phone",
  "sb-pref-row-wide",
  "sb-zone-row",
  "sb-zone-legend-item",
  "sb-hr-zone-row",
  "sb-queue-row",
  "sb-settings-card",
  "sb-question-dialog",
  "sb-switch",
  "sb-sync-state-chip",
  "sb-workout-profile",
  "sb-gauge",
  "sb-zone-progress-bar",
  "sb-ride-header",
  "sb-tab-bar"
];

const camel = (attribute: string): string =>
  attribute.replace(/-([a-z])/g, (_match, letter: string) => letter.toUpperCase());

afterEach(() => {
  document.body.replaceChildren();
});

describe("component elements tolerate missing prop values", () => {
  for (const tag of COMPONENT_TAGS) {
    it(`${tag}: null, undefined and empty string on every reflected prop`, async () => {
      const element = document.createElement(tag) as HTMLElement & Record<string, unknown>;
      const attributes = (element.constructor as unknown as { observedAttributes?: string[] })
        .observedAttributes;
      expect(Array.isArray(attributes)).toBe(true);
      document.body.appendChild(element);
      await flush();
      // A click on the host before the parts exist is inert.
      element.dispatchEvent(new MouseEvent("click", { bubbles: true }));
      for (const attribute of attributes ?? []) {
        const property = camel(attribute);
        element[property] = null;
        await flush(2);
        element[property] = undefined;
        await flush(2);
        element[property] = "";
        await flush(2);
      }
      // A click on the host after the props were swept is inert too, and so
      // is a click on the first child control (no bound, no parts updated).
      element.dispatchEvent(new MouseEvent("click", { bubbles: true }));
      const child = element.firstElementChild;
      if (child !== null) {
        child.dispatchEvent(new MouseEvent("click", { bubbles: true }));
      }
      await flush();
      element.remove();
      expect(document.body.contains(element)).toBe(false);
    });
  }
});

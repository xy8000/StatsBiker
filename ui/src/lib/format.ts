// Display formatting for the web UI (plan §2.4 "No arithmetic in the UI",
// ADR-0006). Every value arrives as a number from the core; these helpers only
// turn it into the text a screen shows. They never compute watts, zones,
// progress, averages or remaining times, and they never use a locale-dependent
// formatter (PLT-19, NFR-57): digits, separators and units are identical under
// every OS locale.
//
// A missing value (null / undefined / non-finite) renders N.A. from the one
// string catalogue rather than a placeholder invented here.

import { t } from "../copy/strings";

const pad2 = (value: number): string => String(value).padStart(2, "0");

function rounded(value: number | null | undefined): number | null {
  if (value === null || value === undefined || !Number.isFinite(value)) return null;
  return Math.round(value);
}

/**
 * Duration as `mm:ss`, or `h:mm:ss` from one hour on (plan order 03 scope:
 * "duration mm:ss / h:mm:ss"). Milliseconds are floored to whole seconds, so a
 * countdown shows the second the athlete still has; negative or non-finite
 * input renders `00:00`. 74 min is `1:14:00`.
 */
export function formatDuration(ms: number): string {
  const safe = Number.isFinite(ms) && ms > 0 ? ms : 0;
  const totalSeconds = Math.floor(safe / 1000);
  const seconds = totalSeconds % 60;
  const minutes = Math.floor(totalSeconds / 60) % 60;
  const hours = Math.floor(totalSeconds / 3600);
  if (hours > 0) return `${hours}:${pad2(minutes)}:${pad2(seconds)}`;
  return `${pad2(minutes)}:${pad2(seconds)}`;
}

/** Watts as whole numbers: `218 W` (no thousands separator, NFR-57). */
export function formatWatts(watts: number | null | undefined): string {
  const value = rounded(watts);
  return value === null ? t("common.notAvailable") : `${value} W`;
}

/**
 * A signed difference in watts as the gauge's delta line prints it: `+15 W`,
 * `−187 W` (the style guide's minus, U+2212), `+0 W`. It formats a difference
 * the caller already holds; it never computes one.
 */
export function formatDeltaWatts(deltaWatts: number | null | undefined): string {
  const value = rounded(deltaWatts);
  if (value === null) return t("common.notAvailable");
  const sign = value < 0 ? "−" : "+";
  return `${sign}${Math.abs(value)} W`;
}

/** Work as whole kilojoules: `512 kJ`. */
export function formatKj(kilojoules: number | null | undefined): string {
  const value = rounded(kilojoules);
  return value === null ? t("common.notAvailable") : `${value} kJ`;
}

/** Percent as whole numbers with the style guide's space: `100 %`. */
export function formatPercent(percent: number | null | undefined): string {
  const value = rounded(percent);
  return value === null ? t("common.notAvailable") : `${value} %`;
}

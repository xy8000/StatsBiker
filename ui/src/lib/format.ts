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
 * A wall-clock instant as `HH:MM` in the device's own timezone, 24-hour (the
 * operator convention for clock times). The DTOs carry epoch milliseconds; this
 * turns one into the sync screen's `synced 15:10` / `next attempt 15:10` text
 * and computes nothing else (ADR-0006). A missing or non-finite instant renders
 * the empty string, so the caller hides the phrase instead of printing a word.
 */
export function formatClockTime(epochMs: number | null | undefined): string {
  if (epochMs === null || epochMs === undefined || !Number.isFinite(epochMs)) return "";
  const date = new Date(epochMs);
  return `${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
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

/** Cadence as whole revolutions per minute: `87 rpm`; a missing source reads `N.A.`. */
export function formatCadence(rpm: number | null | undefined): string {
  const value = rounded(rpm);
  return value === null ? t("common.notAvailable") : `${value} rpm`;
}

/** Heart rate as whole beats per minute: `142 bpm`; a missing source reads `N.A.`. */
export function formatHeartRate(bpm: number | null | undefined): string {
  const value = rounded(bpm);
  return value === null ? t("common.notAvailable") : `${value} bpm`;
}

/**
 * A per-mille share (0 … 1000 — the DTO's `sharePermille`) as whole percent
 * with the style guide's space: `12 %`. A missing share reads `N.A.`.
 */
export function formatSharePercent(sharePermille: number | null | undefined): string {
  const value = rounded(sharePermille);
  return value === null ? t("common.notAvailable") : formatPercent(value / 10);
}

/** Percent as whole numbers with the style guide's space: `100 %`. */
export function formatPercent(percent: number | null | undefined): string {
  const value = rounded(percent);
  return value === null ? t("common.notAvailable") : `${value} %`;
}

/**
 * A bare whole-number metric value, without its unit (`218`, `87`) — the
 * 04 Workout rows draw the unit as its own 13/400 run beside the number
 * (LIVE-01 "every value carries its unit in the same row"). A missing source
 * reads `N.A.`, never 0 (LIVE-01 heart rate, LIVE-06).
 */
export function formatMetricValue(value: number | null | undefined): string {
  const whole = rounded(value);
  return whole === null ? t("common.notAvailable") : String(whole);
}

/**
 * The age of a source's last sample for the LIVE-06 stale marker: whole
 * seconds under a minute (`18 s`, the master's reading), else floored
 * `mm:ss min` (`1:05 min`). Negative or non-finite input renders `0 s`.
 */
export function formatAge(ms: number | null | undefined): string {
  if (ms === null || ms === undefined || !Number.isFinite(ms) || ms <= 0) return "0 s";
  const totalSeconds = Math.floor(ms / 1000);
  if (totalSeconds < 60) return `${totalSeconds} s`;
  return `${Math.floor(totalSeconds / 60)}:${pad2(totalSeconds % 60)} min`;
}

/**
 * The ANA-11 zone word as the screens print it: `z3` -> `Z3` (`Z3` in the
 * target cell and the current block). An unknown word is printed unchanged,
 * never dropped (style-guide §20 rule 3: the zone reading always carries its
 * number).
 */
export function formatZoneLabel(zone: string | null | undefined): string {
  const word = String(zone ?? "").trim();
  if (word === "") return "";
  return /^z[1-7]$/i.test(word) ? word.toUpperCase() : word;
}

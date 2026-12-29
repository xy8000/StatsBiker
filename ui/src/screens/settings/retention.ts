// Settings retention copy (DATA-09) — split out of `screens/Settings.ts`
// (pure move: every string still comes from the same
// `screens.settings.retentionDialog.*` catalogue keys).

import { t } from "../../copy/strings";
import type { RetentionPolicyDto } from "../../ipc";

/** The three DATA-09 retention policies in the drawn row order. */
export const RETENTION_POLICIES: readonly RetentionPolicyDto[] = [
  "keepForever",
  "months12",
  "months6"
];

/** The policy row label (`Keep raw forever` / `12 months` / `6 months`). */
export function retentionPolicyLabel(policy: RetentionPolicyDto): string {
  if (policy === "months12") return t("screens.settings.retentionDialog.policy.months12");
  if (policy === "months6") return t("screens.settings.retentionDialog.policy.months6");
  return t("screens.settings.retentionDialog.policy.keepForever");
}

/**
 * The caption under a policy row: every policy carries one, so the three
 * option rows share one height and one label line (design comment F4).
 */
export function retentionPolicyCaption(policy: RetentionPolicyDto): string {
  if (policy === "months12") return t("screens.settings.retentionDialog.policy.months12Caption");
  if (policy === "months6") return t("screens.settings.retentionDialog.policy.months6Caption");
  return t("screens.settings.retentionDialog.policy.keepForeverCaption");
}

/** `N rides older than 12 months` / `1 ride older than 6 months` — count only. */
export function retentionConsequence(
  policy: RetentionPolicyDto,
  rideCount: number
): string {
  const count = Number.isFinite(rideCount) ? Math.max(0, Math.trunc(rideCount)) : 0;
  const ride =
    count === 1
      ? t("screens.settings.retentionDialog.ride.one")
      : t("screens.settings.retentionDialog.ride.other");
  if (policy === "keepForever") {
    return `${count} ${ride}${t("screens.settings.retentionDialog.join")}${t("screens.settings.retentionDialog.nothingToDelete")}`;
  }
  const window =
    policy === "months6"
      ? t("screens.settings.retentionDialog.olderThan6")
      : t("screens.settings.retentionDialog.olderThan12");
  return `${count} ${ride} ${window}`;
}

/** `Delete N rides?` / `Delete 1 ride?` — the confirmation title. */
export function retentionDialogTitle(rideCount: number): string {
  const count = Math.max(0, Math.trunc(rideCount));
  if (count === 1) return t("screens.settings.retentionDialog.delete.title.one");
  return `${t("screens.settings.retentionDialog.delete.title.manyPrefix")}${count}${t("screens.settings.retentionDialog.delete.title.manySuffix")}`;
}

/** `Delete N rides` / `Delete 1 ride` — the destructive confirm label. */
export function retentionDialogPrimary(rideCount: number): string {
  const count = Math.max(0, Math.trunc(rideCount));
  if (count === 1) return t("screens.settings.retentionDialog.delete.primary.one");
  return `${t("screens.settings.retentionDialog.delete.primary.manyPrefix")}${count}${t("screens.settings.retentionDialog.delete.primary.manySuffix")}`;
}

/**
 * `Deletes the 2 rides older than 12 months on this device.` — the consequence
 * the confirmation states (issue 418: no instruction to export first, DATA-09
 * offers no export on the delete path). Composed from the count, the ride
 * pair and the policy window like `retentionConsequence`; the retention
 * confirmation asks no remote-delete question (Q48 = c is the single-ride
 * delete only, SYNC-13).
 */
export function retentionDialogBody(policy: RetentionPolicyDto, rideCount: number): string {
  const count = Number.isFinite(rideCount) ? Math.max(0, Math.trunc(rideCount)) : 0;
  const ride =
    count === 1
      ? t("screens.settings.retentionDialog.ride.one")
      : t("screens.settings.retentionDialog.ride.other");
  const window =
    policy === "months6"
      ? t("screens.settings.retentionDialog.olderThan6")
      : t("screens.settings.retentionDialog.olderThan12");
  return `${t("screens.settings.retentionDialog.delete.body.prefix")}${count} ${ride} ${window}${t("screens.settings.retentionDialog.delete.body.suffix")}`;
}

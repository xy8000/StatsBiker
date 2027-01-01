// Settings card copy: the value and caption formatters of the ATHLETE,
// DEVICES, PRIVACY & DATA and APP cards — split out of
// `screens/Settings.ts` (every string comes from the
// `screens.settings.*` catalogue keys).

import { t } from "../../copy/strings";
import { capabilityAvailable } from "../../lib/capabilities";
import { formatMetricValue, formatWatts, formatZoneLabel } from "../../lib/format";
import type {
  AthleteSettingsDto,
  CapabilityRowDto,
  ClusterStateDto,
  DevicesDto,
  PowerBandDto,
  PowerZoneDto,
  StarterRestoreDto
} from "../../ipc";
import { finiteBpm } from "./validation";
import { CLUSTER_STATUS_NO_SESSION, clusterStatusWord } from "../Cluster";

// ---- UI-35: Devices card and Connection log card ---------------------------

/**
 * The Devices card value (UI-35, PLT-12, DEV-05; UI-46): `N paired · BLE
 * available` while the capability matrix says the `ble` row is available,
 * else the capability line `BLE not available on this device`. N is the
 * registry row count of `devices_state()`; the BLE statement comes from the
 * `capabilities` rows of the one capability read (`diagnostics()`), never
 * from the `devices_state` DTO — the UI derives nothing else from either.
 */
export function devicesCardValue(
  dto: Pick<DevicesDto, "devices">,
  capabilities: readonly CapabilityRowDto[] | null | undefined
): string {
  if (!capabilityAvailable(capabilities, "ble")) {
    return t("screens.settings.cards.devices.bleUnavailable");
  }
  const devices = Array.isArray(dto.devices) ? dto.devices : [];
  return `${devices.length} ${t("screens.settings.cards.devices.paired")}${t("screens.settings.cards.devices.join")}${t("screens.settings.cards.devices.bleAvailable")}`;
}

/**
 * The Cluster card value (Cluster-Sync-MVP, DSN-10 entry; issue 759): `No
 * paired devices` while the trust list is empty, else `N paired · M connected`
 * from `cluster_state()` — the paired row count and how many of them report a
 * live link. The head word (`clusterStatusWord`) follows after ` · ` unless
 * the raw status is empty or the resting `no session`. Every number comes from
 * the DTO (ADR-0006).
 */
export function clusterCardValue(
  dto: Pick<ClusterStateDto, "paired"> & { clusterStatus?: string | null }
): string {
  const paired = Array.isArray(dto.paired) ? dto.paired : [];
  const join = t("screens.settings.cards.cluster.join");
  const base =
    paired.length === 0
      ? t("screens.settings.cards.cluster.noPaired")
      : `${paired.length} ${t("screens.settings.cards.cluster.paired")}${join}${paired.filter((peer) => peer.connected === true).length} ${t("screens.settings.cards.cluster.connected")}`;
  const raw = String(dto.clusterStatus ?? "").trim();
  const word = clusterStatusWord(raw);
  return raw === "" || raw === CLUSTER_STATUS_NO_SESSION || word === ""
    ? base
    : `${base}${join}${word}`;
}

/** The Cluster row value in all three read states (issue 759). */
export function clusterRowValue(info: ClusterStateDto | null, failed: boolean): string {
  if (failed) return t("screens.settings.cards.cluster.failed");
  if (info === null) return t("screens.settings.cards.cluster.pending");
  return clusterCardValue(info);
}

// ---- UI-42: the Backup & restore dialog (DATA-10, WKT-25) ----------------

/**
 * The counts line after `Restore starter workouts` (WKT-25, BE-74):
 * `2 added · 3 kept`. The DTO's `added` / `kept` are the starter template
 * ids; the dialog shows their lengths.
 */
export function starterRestoreText(answer: Pick<StarterRestoreDto, "added" | "kept">): string {
  const added = Array.isArray(answer.added) ? answer.added.length : 0;
  const kept = Array.isArray(answer.kept) ? answer.kept.length : 0;
  return `${added} ${t("screens.settings.backupDialog.added")}${t("screens.settings.backupDialog.join")}${kept} ${t("screens.settings.backupDialog.kept")}`;
}

/** The FTP card's caption: `defaults to 200 W` while ftpIsDefault, else the boundary line. */
export function ftpCaption(dto: Pick<AthleteSettingsDto, "ftpIsDefault" | "ftpW">): string {
  if (!dto.ftpIsDefault) return t("screens.settings.cards.ftp.boundary");
  return `${t("screens.settings.cards.ftp.defaultsTo")} ${formatWatts(dto.ftpW)}`;
}

/** The Max-HR card value: the whole bpm, or `Not set` while the field is null. */
export function maxHrValue(dto: Pick<AthleteSettingsDto, "maxHrBpm">): string {
  const bpm = finiteBpm(dto.maxHrBpm);
  return bpm === null
    ? t("screens.settings.cards.maxHr.notSet")
    : formatMetricValue(bpm);
}

/** The Athlete-name card value: the stored name, or `Not set` when it is empty. */
export function athleteNameValue(dto: Pick<AthleteSettingsDto, "athleteName">): string {
  const name = typeof dto.athleteName === "string" ? dto.athleteName.trim() : "";
  return name === "" ? t("screens.settings.cards.athleteName.notSet") : name;
}

/** The Athlete-name card caption: where the name shows, else "". */
export function athleteNameCaption(dto: Pick<AthleteSettingsDto, "athleteName">): string {
  const name = typeof dto.athleteName === "string" ? dto.athleteName.trim() : "";
  return name === "" ? "" : t("screens.settings.cards.athleteName.caption");
}

/** The Max-HR card caption: `measured` / `estimated ±10–12 bpm`, else "". */
export function maxHrCaption(
  dto: Pick<AthleteSettingsDto, "maxHrBpm" | "maxHrSource">
): string {
  if (finiteBpm(dto.maxHrBpm) === null) return "";
  if (dto.maxHrSource === "measured") {
    return t("screens.settings.cards.maxHr.captionMeasured");
  }
  if (dto.maxHrSource === "estimated") {
    return t("screens.settings.cards.maxHr.captionEstimated");
  }
  return dto.maxHrSource ?? "";
}

/** One power zone's row title: `Z1 Active recovery` (word + name from the DTO). */
export function powerZoneName(zone: Pick<PowerZoneDto, "zone" | "name">): string {
  const word = formatZoneLabel(zone.zone);
  const name = typeof zone.name === "string" ? zone.name.trim() : "";
  if (word === "") return name;
  return name === "" ? word : `${word} ${name}`;
}

/** The Sweet Spot band line: `Sweet Spot · 88–94 % · 198–212 W`. */
export function sweetSpotText(
  band: Pick<PowerBandDto, "name" | "percentRange" | "wattRange">
): string {
  const join = t("screens.settings.cards.powerZones.join");
  const parts = [band.name, band.percentRange, band.wattRange]
    .map((part) => (typeof part === "string" ? part.trim() : ""))
    .filter((part) => part !== "");
  return parts.join(join);
}

// Settings input validation and bounds — split out of
// `screens/Settings.ts` (pure move: the bounds and the accepted
// characters are unchanged). This module imports nothing.

/**
 * The longest athlete name the dialog accepts, in characters: sb-domain's
 * `ATHLETE_NAME_MAX_CHARS` (the core refuses anything longer; the input's
 * maxlength keeps typing inside the same limit).
 */
export const ATHLETE_NAME_MAX_CHARS = 40;

/**
 * The FTP bounds: RC-06's `AthleteSettingsDto` carries no `ftpMinW` /
 * `ftpMaxW` (the `PreRideDto` does); these are sb-domain's `FTP_MIN_W` /
 * `FTP_MAX_W` (BE-01; 150 / 400 W since the operator decision 2026-12-20, not
 * displayed anywhere). The 5 W step is the style-guide §16 FTP step shared
 * with the L02 check.
 */
export const FTP_MIN_W = 150;
export const FTP_MAX_W = 400;
export const FTP_STEP_W = 5;

export function finiteBpm(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/**
 * The typed athlete name as the dialog sends it: the raw value is passed to
 * the core, which trims it; the UI only refuses what the input's maxlength
 * already keeps out (more than 40 characters, a control character) so the
 * inline message appears instead of a round trip.
 */
export function athleteNameValid(raw: string): boolean {
  const trimmed = raw.trim();
  if (trimmed.length > ATHLETE_NAME_MAX_CHARS) return false;
  return !/[\u0000-\u001f\u007f]/.test(trimmed);
}

/** A whole-number entry (digits only) from a text/number field, else null. */
export function wholeNumber(value: string): number | null {
  const text = value.trim();
  if (!/^\d+$/.test(text)) return null;
  const parsed = Number(text);
  return Number.isFinite(parsed) ? parsed : null;
}

/**
 * The typed FTP value: a whole watt inside the sb-domain bounds
 * (`FTP_MIN_W` … `FTP_MAX_W`), else null (inline error, no command).
 */
export function parseFtpW(value: string): number | null {
  const ftpW = wholeNumber(value);
  if (ftpW === null || ftpW < FTP_MIN_W || ftpW > FTP_MAX_W) return null;
  return ftpW;
}

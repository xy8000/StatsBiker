//! The Intervals.icu athlete-value read and the confirmed-FTP push (SYNC-15,
//! NFR-45, BE-84, order 49 of the v0.4 plan).
//!
//! **The documented endpoints** (read from the Intervals.icu OpenAPI document
//! at `https://intervals.icu/api/v1/docs`, linked from
//! `https://intervals.icu/api-docs.html`, on 2026-12-26):
//!
//! * **Read** — `GET {base}/api/v1/athlete/0` (`getAthlete`, operationId of the
//!   documented "Get the athlete with sportSettings and custom_items"): the
//!   answer is the documented `WithSportSettings`, whose `sportSettings[]`
//!   carries one `SportSettings` object per sport type with the athlete's `ftp`
//!   (watts), the exposed zone boundaries `power_zones` (an array of watts) and
//!   the destination's own `updated` instant. `athlete id 0` is the athlete the
//!   key belongs to — the same id the upload path uses, there is no athlete-id
//!   setting (D-V4-6). The read picks the entry whose `types[]` names `Ride`;
//!   an athlete with no ride settings (or an entry without an FTP) answers `Ok`
//!   with **no value** — the destination exposes no FTP to propose.
//! * **Push** — `PUT {base}/api/v1/athlete/0/sport-settings/Ride?recalcHrZones=false`
//!   (`updateSettings`, "Update sport settings by id or activity type e.g. Run,
//!   Ride etc."): the request body is the documented `SportSettings` object of
//!   the ride settings. This client reads that object first and sends the same
//!   object back with **only its `ftp` value replaced** by the locally
//!   confirmed wattage — every other field (the zones, the names, the display
//!   settings) goes back byte-for-byte as the destination sent it, so a push of
//!   the FTP never resets another setting. `recalcHrZones=false` keeps the
//!   destination from recomputing heart-rate zones on an FTP write: the app
//!   has no business changing them.
//!
//! **What this client does not do.** It reads and pushes the FTP; the zone
//! boundaries are *read* and reported (SYNC-15: "FTP first, then zone
//! boundaries where the service exposes them") but never written — the local
//! power zones are the fixed ANA-11 bands derived from the FTP, so there is no
//! local boundary table to push from and no boundary proposal to accept.
//!
//! **The credential.** Both calls carry HTTP Basic `API_KEY:<key>` (D-V4-6);
//! the key crosses only as a [`Secret`] and the `Authorization` value, the
//! `API_KEY:<key>` pair, the base64 credentials and the raw key are stripped
//! from every `error_text` before it leaves this module (§2.3 item 12,
//! D-V4-12) — a refusal can never echo the key into a report, a log line or a
//! test's failure output.
//!
//! **No retry and no sleep here**: one call is one request. The run that calls
//! this port owns what it writes afterwards.

use sb_domain::{RemoteAthleteValue, Watt};
use sb_ports::{
    AthleteFtpPushOutcome, AthleteFtpPushReport, AthleteFtpPushRequest, AthleteValuePort,
    AthleteValueRead, AthleteValueReadOutcome, AthleteValueRequest, PortError, SyncDestination,
};

use crate::upload::{
    ATHLETE_PATH, IntervalsUpload, JsonCursor, Secrets, error_text, parse_iso8601_ms, redact,
};

/// The documented sport-settings path (BE-84, SYNC-15): `PUT
/// {base}/api/v1/athlete/0/sport-settings/{id}` with the activity type as the
/// id (`Ride`).
pub const SPORT_SETTINGS_PATH: &str = "/api/v1/athlete/0/sport-settings";

/// The sport type the athlete-value path reads and pushes: the ride settings
/// (`Ride` — the activity type word of the documented `SportSettings.types`).
pub const RIDE_SPORT_TYPE: &str = "Ride";

/// The query parameter `updateSettings` requires (`recalcHrZones`): `false`,
/// so an FTP push never makes the destination recompute heart-rate zones.
pub const RECALC_HR_ZONES_QUERY: (&str, &str) = ("recalcHrZones", "false");

/// The `Content-Type` of the sport-settings request body.
pub const JSON_CONTENT_TYPE: &str = "application/json";

impl AthleteValuePort for IntervalsUpload {
    fn read_athlete_value(
        &self,
        request: &AthleteValueRequest,
    ) -> Result<AthleteValueRead, PortError> {
        if request.destination != SyncDestination::Intervals {
            return Err(PortError::Unavailable(
                "the Intervals.icu client reads the intervals destination only",
            ));
        }
        if self.base_url().is_empty() {
            return Err(PortError::Unavailable(
                "the Intervals.icu upload base URL is empty",
            ));
        }
        let secrets = Secrets::for_key(request.api_key.expose());
        let url = format!("{}{ATHLETE_PATH}", self.base_url());
        let answer = self
            .agent()
            .get(&url)
            .header("Authorization", secrets.authorization.as_str())
            .call();
        match answer {
            Ok(mut response) => {
                let status = response.status();
                let code = status.as_u16();
                let reason = status.canonical_reason();
                let body = response.body_mut().read_to_string().unwrap_or_default();
                match code {
                    200 => {
                        let value = parse_athlete_body(&body).and_then(|ride| ride.value());
                        Ok(AthleteValueRead {
                            outcome: AthleteValueReadOutcome::Ok,
                            http_status: Some(code),
                            value,
                            error_text: None,
                        })
                    }
                    401 | 403 => Ok(AthleteValueRead {
                        outcome: AthleteValueReadOutcome::AuthRejected,
                        http_status: Some(code),
                        value: None,
                        error_text: Some(error_text(code, reason, &body, &secrets)),
                    }),
                    _ => Ok(AthleteValueRead {
                        outcome: AthleteValueReadOutcome::Failed,
                        http_status: Some(code),
                        value: None,
                        error_text: Some(error_text(code, reason, &body, &secrets)),
                    }),
                }
            }
            Err(error) => Ok(AthleteValueRead {
                outcome: AthleteValueReadOutcome::Failed,
                http_status: None,
                value: None,
                error_text: Some(redact(
                    &format!("athlete value read request failed: {error}"),
                    &secrets,
                )),
            }),
        }
    }

    fn push_athlete_ftp(
        &self,
        request: &AthleteFtpPushRequest,
    ) -> Result<AthleteFtpPushReport, PortError> {
        if request.destination != SyncDestination::Intervals {
            return Err(PortError::Unavailable(
                "the Intervals.icu client pushes the intervals destination only",
            ));
        }
        if self.base_url().is_empty() {
            return Err(PortError::Unavailable(
                "the Intervals.icu upload base URL is empty",
            ));
        }
        let secrets = Secrets::for_key(request.api_key.expose());
        let athlete_url = format!("{}{ATHLETE_PATH}", self.base_url());

        // Read first: the PUT body is the destination's own ride settings object
        // with only its `ftp` replaced, so no other field can be reset.
        let answered = self
            .agent()
            .get(&athlete_url)
            .header("Authorization", secrets.authorization.as_str())
            .call();
        let body = match answered {
            Ok(mut response) => {
                let code = response.status().as_u16();
                let reason = response.status().canonical_reason();
                let text = response.body_mut().read_to_string().unwrap_or_default();
                if code != 200 {
                    return Ok(AthleteFtpPushReport {
                        outcome: push_outcome_for_status(code),
                        http_status: Some(code),
                        error_text: Some(error_text(code, reason, &text, &secrets)),
                    });
                }
                text
            }
            Err(error) => {
                return Ok(AthleteFtpPushReport {
                    outcome: AthleteFtpPushOutcome::Failed,
                    http_status: None,
                    error_text: Some(redact(
                        &format!("athlete settings read before the push failed: {error}"),
                        &secrets,
                    )),
                });
            }
        };
        let Some(ride) = parse_athlete_body(&body) else {
            return Ok(AthleteFtpPushReport {
                outcome: AthleteFtpPushOutcome::Failed,
                http_status: None,
                error_text: Some(
                    "the athlete answer held no ride sport settings to push the FTP into"
                        .to_string(),
                ),
            });
        };
        let payload = ride.with_ftp(request.ftp_w.value());

        let url = format!("{}{SPORT_SETTINGS_PATH}/{RIDE_SPORT_TYPE}", self.base_url());
        let answer = self
            .agent()
            .put(&url)
            .header("Authorization", secrets.authorization.as_str())
            .header("Content-Type", JSON_CONTENT_TYPE)
            .query(RECALC_HR_ZONES_QUERY.0, RECALC_HR_ZONES_QUERY.1)
            .send(payload.as_bytes());
        match answer {
            Ok(mut response) => {
                let status = response.status();
                let code = status.as_u16();
                let reason = status.canonical_reason();
                let text = response.body_mut().read_to_string().unwrap_or_default();
                let outcome = push_outcome_for_status(code);
                Ok(AthleteFtpPushReport {
                    outcome,
                    http_status: Some(code),
                    error_text: if outcome == AthleteFtpPushOutcome::Pushed {
                        None
                    } else {
                        Some(error_text(code, reason, &text, &secrets))
                    },
                })
            }
            Err(error) => Ok(AthleteFtpPushReport {
                outcome: AthleteFtpPushOutcome::Failed,
                http_status: None,
                error_text: Some(redact(
                    &format!("athlete value push request failed: {error}"),
                    &secrets,
                )),
            }),
        }
    }
}

/// The status of a push answer: any 2xx is `Pushed`, 401/403 `AuthRejected`,
/// everything else `Failed`.
fn push_outcome_for_status(code: u16) -> AthleteFtpPushOutcome {
    match code {
        200..=299 => AthleteFtpPushOutcome::Pushed,
        401 | 403 => AthleteFtpPushOutcome::AuthRejected,
        _ => AthleteFtpPushOutcome::Failed,
    }
}

/// One `SportSettings` entry of the athlete answer: the raw object text, its
/// `ftp` value and where that number sits inside the text, the exposed zone
/// boundaries and the destination's `updated` instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RideSettings<'a> {
    /// The raw JSON text of the ride `SportSettings` object.
    object: &'a str,
    /// The `ftp` value in watts, when the entry carries one above zero.
    ftp_w: Option<u32>,
    /// The byte range of the `ftp` number inside `object`.
    ftp_span: Option<(usize, usize)>,
    /// The exposed power-zone boundaries in watts, in the destination's order.
    power_zones: Vec<u32>,
    /// The destination's `updated` instant, epoch milliseconds.
    updated_at_ms: Option<i64>,
}

impl<'a> RideSettings<'a> {
    /// The remote value this entry reports, or `None` when it carries no FTP
    /// (`ftp` absent or zero): a destination with no FTP has nothing to
    /// propose — a zero is never a value a proposal invents (SYNC-15).
    pub(crate) fn value(&self) -> Option<RemoteAthleteValue> {
        let ftp_w = self.ftp_w.filter(|ftp| *ftp > 0)?;
        Some(RemoteAthleteValue {
            ftp_w: Watt::saturating(u16::try_from(ftp_w).unwrap_or(u16::MAX)),
            power_zones: self.power_zones.clone(),
            updated_at_ms: self.updated_at_ms,
        })
    }

    /// The ride settings object with its `ftp` replaced by `ftp_w` — every
    /// other byte of the destination's own object is kept as it was sent.
    /// When the object carries no `ftp` key, `"ftp":<w>` is added at the front
    /// (a ride entry always carries at least its `types`, so the rest of the
    /// object follows the added key).
    pub(crate) fn with_ftp(&self, ftp_w: u16) -> String {
        match self.ftp_span {
            Some((start, end)) => {
                format!("{}{}{}", &self.object[..start], ftp_w, &self.object[end..])
            }
            None => {
                let rest = &self.object[1..];
                format!("{{\"ftp\":{ftp_w},{rest}")
            }
        }
    }
}

/// Parse an athlete answer (`WithSportSettings`) and answer the ride
/// `SportSettings` entry: the first element of `sportSettings[]` whose
/// `types[]` names `Ride`. `None` when the body is not the documented athlete
/// object or carries no ride settings.
pub(crate) fn parse_athlete_body(body: &str) -> Option<RideSettings<'_>> {
    let mut cursor = JsonCursor::new(body);
    cursor.skip_ws();
    cursor.expect(b'{')?;
    let mut ride: Option<RideSettings<'_>> = None;
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        return None;
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        if key == "sportSettings" && ride.is_none() && cursor.peek() == Some(b'[') {
            ride = parse_sport_settings_array(&mut cursor, body);
        } else {
            cursor.skip_value()?;
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => return ride,
            _ => return None,
        }
    }
}

/// Walk the `sportSettings` array of the athlete answer and answer the ride
/// entry (the first one whose `types[]` contains `Ride`).
fn parse_sport_settings_array<'a>(
    cursor: &mut JsonCursor<'a>,
    body: &'a str,
) -> Option<RideSettings<'a>> {
    cursor.expect(b'[')?;
    cursor.skip_ws();
    let mut ride = None;
    if cursor.peek() == Some(b']') {
        cursor.bump();
        return None;
    }
    loop {
        cursor.skip_ws();
        if cursor.peek() == Some(b'{') {
            let start = cursor.pos();
            let entry = parse_sport_settings_object(cursor, body, start);
            let end = cursor.pos();
            cursor.skip_ws();
            if ride.is_none()
                && let Some(entry) = entry
                && entry.is_ride
            {
                ride = Some(RideSettings {
                    object: &body[start..end],
                    ftp_w: entry.ftp_w,
                    ftp_span: entry.ftp_span,
                    power_zones: entry.power_zones,
                    updated_at_ms: entry.updated_at_ms,
                });
            }
        } else {
            cursor.skip_value()?;
            cursor.skip_ws();
        }
        match cursor.bump()? {
            b',' => continue,
            b']' => return ride,
            _ => return None,
        }
    }
}

/// The fields of one `SportSettings` object the athlete-value path reads.
struct ParsedSportSettings {
    is_ride: bool,
    ftp_w: Option<u32>,
    ftp_span: Option<(usize, usize)>,
    power_zones: Vec<u32>,
    updated_at_ms: Option<i64>,
}

/// Parse one `SportSettings` object, leaving the cursor right after its `}`.
fn parse_sport_settings_object(
    cursor: &mut JsonCursor<'_>,
    body: &str,
    start: usize,
) -> Option<ParsedSportSettings> {
    cursor.expect(b'{')?;
    let mut is_ride = false;
    let mut ftp_w = None;
    let mut ftp_span = None;
    let mut power_zones = Vec::new();
    let mut updated_at_ms = None;
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        cursor.bump();
        return Some(ParsedSportSettings {
            is_ride,
            ftp_w,
            ftp_span,
            power_zones,
            updated_at_ms,
        });
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        match key.as_str() {
            "types" if cursor.peek() == Some(b'[') => {
                is_ride = parse_string_array_contains(cursor, RIDE_SPORT_TYPE);
            }
            "ftp" if ftp_w.is_none() => {
                let num_start = cursor.pos();
                match parse_integer(cursor) {
                    Some(value) => {
                        let num_end = cursor.pos();
                        ftp_w = Some(value);
                        ftp_span = Some((num_start - start, num_end - start));
                    }
                    None => {
                        cursor.seek(num_start);
                        cursor.skip_value()?;
                    }
                }
            }
            "power_zones" if cursor.peek() == Some(b'[') => {
                power_zones = parse_integer_array(cursor);
            }
            "updated" if cursor.peek() == Some(b'"') => {
                let text = cursor.parse_string()?;
                updated_at_ms = parse_iso8601_ms(&text);
            }
            _ => cursor.skip_value()?,
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => {
                let _ = body;
                return Some(ParsedSportSettings {
                    is_ride,
                    ftp_w,
                    ftp_span,
                    power_zones,
                    updated_at_ms,
                });
            }
            _ => return None,
        }
    }
}

/// Read a string array and answer whether it holds `needle`.
fn parse_string_array_contains(cursor: &mut JsonCursor<'_>, needle: &str) -> bool {
    if cursor.expect(b'[').is_none() {
        return false;
    }
    let mut found = false;
    cursor.skip_ws();
    if cursor.peek() == Some(b']') {
        cursor.bump();
        return false;
    }
    loop {
        cursor.skip_ws();
        if cursor.peek() == Some(b'"') {
            match cursor.parse_string() {
                Some(text) => {
                    if text == needle {
                        found = true;
                    }
                }
                None => return false,
            }
        } else if cursor.skip_value().is_none() {
            return false;
        }
        cursor.skip_ws();
        match cursor.bump() {
            Some(b',') => continue,
            Some(b']') => return found,
            _ => return false,
        }
    }
}

/// Read an array of positive integers (the zone boundaries), skipping anything
/// that is not one; a malformed array answers the boundaries read so far.
fn parse_integer_array(cursor: &mut JsonCursor<'_>) -> Vec<u32> {
    let mut out = Vec::new();
    if cursor.expect(b'[').is_none() {
        return out;
    }
    cursor.skip_ws();
    if cursor.peek() == Some(b']') {
        cursor.bump();
        return out;
    }
    loop {
        cursor.skip_ws();
        let element_start = cursor.pos();
        match parse_integer(cursor) {
            Some(value) => out.push(value),
            None => {
                cursor.seek(element_start);
                if cursor.skip_value().is_none() {
                    return out;
                }
            }
        }
        cursor.skip_ws();
        match cursor.bump() {
            Some(b',') => continue,
            Some(b']') => return out,
            _ => return out,
        }
    }
}

/// Read a non-negative JSON integer (the `ftp` and the zone boundaries). A
/// fraction or an exponent is not an integer the athlete-value path reads: the
/// cursor is left on the offending character and `None` is answered, so the
/// caller skips the value.
fn parse_integer(cursor: &mut JsonCursor<'_>) -> Option<u32> {
    let first = cursor.peek()?;
    if !first.is_ascii_digit() {
        return None;
    }
    let mut value: u32 = 0;
    while let Some(byte) = cursor.peek() {
        if !byte.is_ascii_digit() {
            break;
        }
        cursor.bump();
        value = value
            .saturating_mul(10)
            .saturating_add(u32::from(byte - b'0'));
    }
    if matches!(cursor.peek(), Some(b'.' | b'e' | b'E')) {
        return None;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ATHLETE_BODY: &str = r#"{
      "id": "i12345",
      "name": "Alex",
      "sportSettings": [
        {"id": 1, "types": ["Run"], "ftp": 0, "power_zones": [], "updated": "2026-12-01T10:00:00.000Z"},
        {
          "id": 2,
          "types": ["Ride", "MountainBikeRide"],
          "ftp": 248,
          "indoor_ftp": 240,
          "power_zones": [150, 200, 240, 280, 320],
          "power_zone_names": ["Z1", "Z2", "Z3", "Z4", "Z5"],
          "updated": "2026-12-25T08:30:00.000Z"
        }
      ]
    }"#;

    #[test]
    fn the_ride_entry_is_the_one_with_the_ride_type_and_its_ftp_and_zones() {
        let ride = parse_athlete_body(ATHLETE_BODY).expect("the ride settings entry");
        let value = ride.value().expect("the entry carries an FTP");
        assert_eq!(value.ftp_w, Watt::new(248).unwrap());
        assert_eq!(value.power_zones, vec![150, 200, 240, 280, 320]);
        assert_eq!(value.updated_at_ms, Some(1_798_187_400_000));
    }

    #[test]
    fn a_body_without_ride_settings_answers_none() {
        assert_eq!(
            parse_athlete_body(r#"{"id":"i1","sportSettings":[{"types":["Run"],"ftp":300}]}"#),
            None
        );
        assert_eq!(parse_athlete_body(r#"{"id":"i1"}"#), None);
        assert_eq!(parse_athlete_body(""), None);
        assert_eq!(parse_athlete_body("not json"), None);
    }

    #[test]
    fn a_ride_entry_without_an_ftp_answers_ok_and_no_value() {
        let ride = parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"],"ftp":0}]}"#)
            .expect("the ride entry exists");
        assert_eq!(ride.value(), None, "a zero FTP is no value to propose");
        let ride = parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"]}]}"#)
            .expect("the ride entry exists");
        assert_eq!(ride.value(), None);
    }

    #[test]
    fn with_ftp_replaces_only_the_ftp_number_and_keeps_every_other_byte() {
        let ride = parse_athlete_body(ATHLETE_BODY).expect("the ride settings entry");
        let pushed = ride.with_ftp(265);
        assert!(pushed.contains("\"ftp\": 265,"), "{pushed}");
        assert!(pushed.contains("\"indoor_ftp\": 240"), "{pushed}");
        assert!(
            pushed.contains("\"power_zones\": [150, 200, 240, 280, 320]"),
            "{pushed}"
        );
        assert!(
            pushed.contains("\"updated\": \"2026-12-25T08:30:00.000Z\""),
            "{pushed}"
        );
        assert!(
            !pushed.contains("\"ftp\": 248"),
            "the old value is gone: {pushed}"
        );
    }

    #[test]
    fn with_ftp_adds_the_key_when_the_object_has_none() {
        let ride = parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"],"indoor_ftp":240}]}"#)
            .expect("the ride entry");
        assert_eq!(
            ride.with_ftp(265),
            r#"{"ftp":265,"types":["Ride"],"indoor_ftp":240}"#
        );
        let empty = parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"],"x":{} }]}"#)
            .expect("the ride entry");
        assert!(empty.with_ftp(265).starts_with(r#"{"ftp":265,"types":"#));
        let bare = parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"]}]}"#)
            .expect("the ride entry");
        assert_eq!(bare.with_ftp(265), r#"{"ftp":265,"types":["Ride"]}"#);
    }

    #[test]
    fn a_fractional_or_negative_ftp_is_not_an_integer_value() {
        let ride = parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"],"ftp":248.5}]}"#)
            .expect("the ride entry");
        assert_eq!(ride.value(), None);
        let ride = parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"],"ftp":-5}]}"#)
            .expect("the ride entry");
        assert_eq!(ride.value(), None);
    }

    #[test]
    fn the_push_body_quotes_the_confirmed_wattage_and_the_path_is_the_documented_one() {
        assert_eq!(ATHLETE_PATH, "/api/v1/athlete/0");
        assert_eq!(SPORT_SETTINGS_PATH, "/api/v1/athlete/0/sport-settings");
        assert_eq!(RIDE_SPORT_TYPE, "Ride");
        assert_eq!(RECALC_HR_ZONES_QUERY, ("recalcHrZones", "false"));
        let ride = parse_athlete_body(ATHLETE_BODY).unwrap();
        assert_eq!(
            ride.with_ftp(250),
            r#"{
          "id": 2,
          "types": ["Ride", "MountainBikeRide"],
          "ftp": 250,
          "indoor_ftp": 240,
          "power_zones": [150, 200, 240, 280, 320],
          "power_zone_names": ["Z1", "Z2", "Z3", "Z4", "Z5"],
          "updated": "2026-12-25T08:30:00.000Z"
        }"#
        );
    }

    #[test]
    fn the_push_outcome_maps_every_status() {
        assert_eq!(push_outcome_for_status(200), AthleteFtpPushOutcome::Pushed);
        assert_eq!(push_outcome_for_status(204), AthleteFtpPushOutcome::Pushed);
        assert_eq!(
            push_outcome_for_status(401),
            AthleteFtpPushOutcome::AuthRejected
        );
        assert_eq!(
            push_outcome_for_status(403),
            AthleteFtpPushOutcome::AuthRejected
        );
        assert_eq!(push_outcome_for_status(500), AthleteFtpPushOutcome::Failed);
        assert_eq!(push_outcome_for_status(422), AthleteFtpPushOutcome::Failed);
    }

    #[test]
    fn the_ride_entry_is_found_past_non_ride_entries_and_odd_values_are_skipped() {
        // `sportSettings` is not an array, or empty: no ride settings.
        assert_eq!(
            parse_athlete_body(r#"{"sportSettings":{"types":["Ride"],"ftp":250}}"#),
            None
        );
        assert_eq!(parse_athlete_body(r#"{"sportSettings":[]}"#), None);
        assert_eq!(parse_athlete_body(r#"{"sportSettings":null}"#), None);
        // `types` is not an array, is empty, or names no ride type.
        assert_eq!(
            parse_athlete_body(r#"{"sportSettings":[{"types":"Ride","ftp":250}]}"#),
            None
        );
        assert_eq!(
            parse_athlete_body(r#"{"sportSettings":[{"types":[],"ftp":250}]}"#),
            None
        );
        assert_eq!(
            parse_athlete_body(r#"{"sportSettings":[{"types":[1,"Run"],"ftp":250}]}"#),
            None
        );
        // An empty sport settings object is no ride entry.
        assert_eq!(parse_athlete_body(r#"{"sportSettings":[{}]}"#), None);
        // A non-object element in the array is skipped and the ride found.
        let ride =
            parse_athlete_body(r#"{"sportSettings":[42,{"types":["Run","Ride"],"ftp":250}]}"#)
                .expect("the ride entry");
        assert_eq!(ride.value().expect("an FTP").ftp_w, Watt::new(250).unwrap());
        // power_zones keeps the positive integers and skips anything else; an
        // empty array exposes no boundary.
        let ride = parse_athlete_body(
            r#"{"sportSettings":[{"types":["Ride"],"ftp":250,"power_zones":[150,"x",200,[],null,250]}]}"#,
        )
        .expect("the ride entry");
        assert_eq!(
            ride.value().expect("an FTP").power_zones,
            vec![150, 200, 250]
        );
        let ride = parse_athlete_body(
            r#"{"sportSettings":[{"types":["Ride"],"ftp":250,"power_zones":[]}]}"#,
        )
        .expect("the ride entry");
        assert!(ride.value().expect("an FTP").power_zones.is_empty());
        // An `updated` that is not a documented instant names no time.
        let ride = parse_athlete_body(
            r#"{"sportSettings":[{"types":["Ride"],"ftp":250,"updated":"yesterday"}]}"#,
        )
        .expect("the ride entry");
        assert_eq!(ride.value().expect("an FTP").updated_at_ms, None);
        // The first `ftp` key is the value; a second one is skipped.
        let ride =
            parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"],"ftp":250,"ftp":999}]}"#)
                .expect("the ride entry");
        assert_eq!(ride.value().expect("an FTP").ftp_w, Watt::new(250).unwrap());
        // Keys before `sportSettings` (with nested containers) are skipped and
        // the answer after the array is still read.
        let ride = parse_athlete_body(
            r#"{"id":"i1","plan":{"a":[1,2,{"b":null}]},"sportSettings":[{"types":["Ride"],"ftp":250}],"extra":true}"#,
        )
        .expect("the ride entry");
        assert_eq!(ride.value().expect("an FTP").ftp_w, Watt::new(250).unwrap());
    }

    #[test]
    fn a_truncated_or_mistyped_athlete_answer_is_no_value() {
        // A body that ends inside the ride entry, inside its array or after a
        // wrong separator answer no ride settings at all.
        assert_eq!(
            parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"],"ftp":250"#),
            None
        );
        assert_eq!(
            parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"]"#),
            None
        );
        assert_eq!(
            parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"],"ftp":250,}]}"#),
            None
        );
        assert_eq!(
            parse_athlete_body(r#"{"sportSettings":[{"types":["Ride"],"ftp":250}]"#),
            None
        );
        assert_eq!(
            parse_athlete_body(r#"{sportSettings:[{"types":["Ride"],"ftp":250}]}"#),
            None
        );
        // A negative `ftp` is skipped as a value and the push still adds one.
        let ride = parse_athlete_body(
            r#"{"sportSettings":[{"types":["Ride"],"ftp":-5,"indoor_ftp":240}]}"#,
        )
        .expect("the ride entry");
        assert_eq!(ride.value(), None);
        assert_eq!(
            ride.with_ftp(265),
            r#"{"ftp":265,"types":["Ride"],"ftp":-5,"indoor_ftp":240}"#
        );
    }
}

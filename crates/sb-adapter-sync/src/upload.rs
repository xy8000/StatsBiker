//! The Intervals.icu activity upload client (BE-55, SYNC-01, SYNC-03,
//! D-V4-4, D-V4-6, D-V4-10).
//!
//! [`IntervalsUpload`] implements [`UploadPort`] over `ureq` 3.6 (blocking,
//! the crate's default `rustls` TLS stack) and maps the destination's answer
//! to an [`UploadReport`]. It is the only place in the workspace that may name
//! `ureq` or open a socket outside `sb-testkit`'s loopback fake server
//! (`scripts/arch-rules.py` R5) — and it writes no HTTP source of its own: the
//! request, the multipart body and the Basic auth header are built with
//! `ureq`'s API, never on a raw `TcpStream`.
//!
//! **The request** (D-V4-6, read from Intervals.icu's API docs 2026-12-22):
//! `POST {base}/api/v1/athlete/0/activities?external_id=<external_id>&name=<name>[&description=<description>]`
//! as `multipart/form-data` with the one part `file` = the ride's FIT bytes
//! (`application/octet-stream`, the request's `file_name`), HTTP Basic
//! `API_KEY:<key>` (`athlete id 0` = the athlete the key belongs to). The
//! `name` and `description` query parameters are the destination's mapped
//! fields (SYNC-12, BE-81): each is sent only while the destination's field
//! mapping has it on — an opted-out field is absent from the request.
//! Intervals.icu has no parameter for the privacy or the sport type, so those
//! two mapped fields are not sent here.
//!
//! **The answer** (D-V4-6/D-V4-10):
//!
//! | answer | outcome |
//! |---|---|
//! | 201 created — `UploadResponse` with the new activity | `Uploaded` + `remote_id` |
//! | 200 all duplicates — `UploadResponse` naming the existing activity | `AlreadySynced` + `remote_id` |
//! | 401/403 | `AuthRejected`, no retry hint |
//! | 429 | `RateLimited`, `retry_after_s` parsed from `Retry-After` (delta-seconds or HTTP-date) |
//! | 5xx | `Retryable` |
//! | any other status (other 4xx, an unexpected 2xx/3xx) | `Permanent` |
//! | no HTTP answer (timeout, refused connection, DNS/TLS/transport error) | `Unreachable` |
//!
//! `error_text` is the status line plus the body's message; the
//! `Authorization` value, the `API_KEY:<key>` form and the raw key are
//! stripped from it (replaced by `••••`) before it leaves the adapter, so the
//! credential can never reach a report, a log line or a test's failure output
//! (§2.3 item 12, NFR-20).
//!
//! **No retry and no sleep here**: one [`UploadPort::upload`] call is one
//! attempt. The retry ladder, `Retry-After` comparison and the state
//! transition belong to the caller (D-V4-10).

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sb_ports::{
    ActivityRequest, CredentialProbeOutcome, CredentialProbePort, CredentialProbeReport,
    CredentialProbeRequest, PortError, REDACTED, RemoteActivity, RemoteActivityPort,
    RemoteDeleteOutcome, RemoteDeletePort, RemoteDeleteReport, SyncDestination, UploadOutcome,
    UploadPort, UploadReport, UploadRequest,
};
use ureq::http::Response;
use ureq::unversioned::multipart::{Form, Part};

/// The production base URL of the destination (D-V4-4): a constructor
/// argument of [`IntervalsUpload::new`] — production passes this value, tests
/// pass [`sb_testkit::FakeIntervalsServer::base_url`]'s loopback URL.
pub const DEFAULT_BASE_URL: &str = "https://intervals.icu";

/// The documented upload path (D-V4-6): athlete id `0` is the athlete the API
/// key belongs to — there is no athlete-id setting.
pub const ACTIVITIES_PATH: &str = "/api/v1/athlete/0/activities";

/// The documented single-activity read path (BE-65, SYNC-05): `GET
/// /api/v1/activity/{id}` (OpenAPI operationId `getActivity`), read from the
/// Intervals.icu OpenAPI document at `https://intervals.icu/api/v1/docs`
/// (linked from `api-docs.html`) on 2026-12-22. The remote activity id is the
/// last path segment; the answer is the documented `Activity`.
pub const ACTIVITY_PATH: &str = "/api/v1/activity";

/// The documented athlete read the credential probe uses (Operator finding
/// V17-3, 2026-12-25; Intervals.icu OpenAPI `getAthlete`): `GET
/// /api/v1/athlete/{id}` with athlete id `0` — the athlete the API key
/// belongs to, the same id the upload path uses. One authenticated read, no
/// ride uploaded and nothing written.
pub const ATHLETE_PATH: &str = "/api/v1/athlete/0";

/// The HTTP Basic user of the Intervals.icu API (D-V4-6): the password is the
/// athlete's API key.
pub const BASIC_AUTH_USER: &str = "API_KEY";

/// The one multipart part the endpoint reads: the ride's FIT file.
pub const FILE_PART_NAME: &str = "file";

/// The MIME type of the FIT part (`application/octet-stream`).
pub const FILE_PART_MIME: &str = "application/octet-stream";

/// The default whole-request budget: 30 s (connect + send + read). Tests set a
/// short budget with [`IntervalsUpload::with_timeout`] so the scripted timeout
/// scenario stays under two seconds (D-V4-17).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// How much of a response body enters `error_text` (characters, after
/// whitespace is collapsed). A destination error message is short; a giant
/// HTML page never lands in the audit log in full.
const MAX_ERROR_TEXT_CHARS: usize = 400;

/// The Intervals.icu upload client behind [`UploadPort`] (`ureq` + `rustls`,
/// D-V4-4).
///
/// `new(base_url)` is the constructor; the base URL is the only difference
/// between production (`https://intervals.icu`) and the tests (the fake
/// server's loopback URL). The client is synchronous and owns its timeout;
/// it holds no credential — the key arrives with each [`UploadRequest`].
pub struct IntervalsUpload {
    base_url: String,
    timeout: Duration,
    agent: ureq::Agent,
}

impl IntervalsUpload {
    /// Build a client for `base_url` with the default 30 s budget. Leading
    /// and trailing whitespace and trailing `/` characters are trimmed so
    /// `https://intervals.icu/` and `https://intervals.icu` post the same
    /// path. An empty base URL makes every upload a permanent
    /// [`PortError::Unavailable`] before any request.
    pub fn new(base_url: impl Into<String>) -> Self {
        let base_url = base_url.into().trim().trim_end_matches('/').to_string();
        let timeout = DEFAULT_TIMEOUT;
        Self {
            base_url,
            timeout,
            agent: build_agent(timeout),
        }
    }

    /// Replace the whole-request timeout budget (connect + send + read). A
    /// test points this at a few hundred milliseconds for the scripted
    /// timeout answer; production keeps the 30 s default.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self.agent = build_agent(timeout);
        self
    }

    /// The normalised base URL this client posts to.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// The configured whole-request timeout budget.
    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    /// The shared agent the crate's Intervals.icu reads use (BE-65's activity
    /// read, the credential probe, BE-84's athlete-value read and push): the
    /// same status-as-answer, no-redirect, bounded-timeout configuration.
    pub(crate) fn agent(&self) -> &ureq::Agent {
        &self.agent
    }
}

impl fmt::Debug for IntervalsUpload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IntervalsUpload")
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// The one agent configuration: HTTP status codes are answers, not errors
/// (the outcome mapping reads the status and the body), no redirect is
/// followed (a 3xx is an unexpected answer — `Permanent`), and the whole
/// exchange is bounded by `timeout`.
pub(crate) fn build_agent(timeout: Duration) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .build();
    ureq::Agent::new_with_config(config)
}

impl UploadPort for IntervalsUpload {
    fn upload(&self, request: &UploadRequest) -> Result<UploadReport, PortError> {
        if request.destination != SyncDestination::Intervals {
            return Err(PortError::Unavailable(
                "the Intervals.icu client uploads to the intervals destination only",
            ));
        }
        if self.base_url.is_empty() {
            return Err(PortError::Unavailable(
                "the Intervals.icu upload base URL is empty",
            ));
        }

        // The credential forms the redaction has to strip from any answer
        // text: the whole Authorization value, the bare base64 credentials,
        // the `API_KEY:<key>` pair and the raw key itself.
        let secrets = Secrets::for_key(request.api_key.expose());

        let part = Part::bytes(request.fit_bytes.as_slice())
            .file_name(&request.file_name)
            .mime_str(FILE_PART_MIME)
            .map_err(|_| PortError::Unavailable("invalid multipart mime type"))?;
        let form = Form::new().part(FILE_PART_NAME, part);
        let url = format!("{}{ACTIVITIES_PATH}", self.base_url);
        let mut request_builder = self
            .agent
            .post(&url)
            .header("Authorization", secrets.authorization.as_str())
            .query("external_id", request.external_id.as_str());
        // SYNC-12, BE-81: the mapped fields the endpoint accepts as query
        // parameters; an opted-out field is absent from the request.
        if let Some(name) = &request.fields.name {
            request_builder = request_builder.query("name", name.as_str());
        }
        if let Some(description) = &request.fields.description {
            request_builder = request_builder.query("description", description.as_str());
        }
        let answer = request_builder.send(form);

        match answer {
            Ok(response) => Ok(report_for_response(response, &secrets)),
            Err(error) => Ok(UploadReport {
                outcome: UploadOutcome::Unreachable,
                http_status: None,
                remote_id: None,
                retry_after_s: None,
                error_text: Some(redact(&format!("upload request failed: {error}"), &secrets)),
            }),
        }
    }
}

impl RemoteActivityPort for IntervalsUpload {
    fn fetch_activity(&self, request: &ActivityRequest) -> Result<RemoteActivity, PortError> {
        if request.destination != SyncDestination::Intervals {
            return Err(PortError::RemoteRead(
                "the Intervals.icu client reads the intervals destination only".to_string(),
            ));
        }
        if self.base_url.is_empty() {
            return Err(PortError::Unavailable(
                "the Intervals.icu upload base URL is empty",
            ));
        }
        let remote_id = request.remote_id.trim();
        if remote_id.is_empty() {
            return Err(PortError::RemoteRead(
                "the remote activity id is empty".to_string(),
            ));
        }

        let secrets = Secrets::for_key(request.api_key.expose());
        let url = format!(
            "{}{ACTIVITY_PATH}/{}",
            self.base_url,
            encode_path_segment(remote_id)
        );
        let answer = self
            .agent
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
                    200 => match activity_from_body(&body) {
                        Some(activity) => Ok(activity),
                        None => Err(PortError::RemoteRead(error_text(
                            200,
                            reason,
                            "the answer was not the documented activity",
                            &secrets,
                        ))),
                    },
                    404 => Ok(RemoteActivity {
                        exists: false,
                        name: None,
                        start_epoch_ms: None,
                        duration_ms: None,
                    }),
                    _ => Err(PortError::RemoteRead(error_text(
                        code, reason, &body, &secrets,
                    ))),
                }
            }
            Err(error) => Err(PortError::RemoteRead(redact(
                &format!("activity read request failed: {error}"),
                &secrets,
            ))),
        }
    }
}

impl RemoteDeletePort for IntervalsUpload {
    /// One `DELETE /api/v1/activity/{id}` with the stored key (SYNC-13,
    /// Q48 = c, issue 417; Intervals.icu OpenAPI `deleteActivity`): 200/204 is
    /// `Deleted`, 404 is `AlreadyGone` ("already gone" counts as gone),
    /// 401/403 is `AuthRejected`, 429 is `RateLimited`, any other status —
    /// and every transport failure — is `Failed`. No retry, no sleep, and the
    /// error text is credential-redacted.
    fn delete_activity(&self, request: &ActivityRequest) -> Result<RemoteDeleteReport, PortError> {
        if request.destination != SyncDestination::Intervals {
            return Err(PortError::Unavailable(
                "the Intervals.icu client deletes the intervals destination only",
            ));
        }
        if self.base_url.is_empty() {
            return Err(PortError::Unavailable(
                "the Intervals.icu upload base URL is empty",
            ));
        }
        let remote_id = request.remote_id.trim();
        if remote_id.is_empty() {
            return Err(PortError::Unavailable("the remote activity id is empty"));
        }

        let secrets = Secrets::for_key(request.api_key.expose());
        let url = format!(
            "{}{ACTIVITY_PATH}/{}",
            self.base_url,
            encode_path_segment(remote_id)
        );
        let answer = self
            .agent
            .delete(&url)
            .header("Authorization", secrets.authorization.as_str())
            .call();

        match answer {
            Ok(mut response) => {
                let status = response.status();
                let code = status.as_u16();
                let reason = status.canonical_reason();
                let body = response.body_mut().read_to_string().unwrap_or_default();
                let (outcome, error_text) = match code {
                    200 | 204 => (RemoteDeleteOutcome::Deleted, None),
                    404 => (RemoteDeleteOutcome::AlreadyGone, None),
                    401 | 403 => (
                        RemoteDeleteOutcome::AuthRejected,
                        Some(error_text(code, reason, &body, &secrets)),
                    ),
                    429 => (
                        RemoteDeleteOutcome::RateLimited,
                        Some(error_text(code, reason, &body, &secrets)),
                    ),
                    _ => (
                        RemoteDeleteOutcome::Failed,
                        Some(error_text(code, reason, &body, &secrets)),
                    ),
                };
                Ok(RemoteDeleteReport {
                    outcome,
                    http_status: Some(code),
                    error_text,
                })
            }
            Err(error) => Ok(RemoteDeleteReport {
                outcome: RemoteDeleteOutcome::Failed,
                http_status: None,
                error_text: Some(redact(&format!("delete request failed: {error}"), &secrets)),
            }),
        }
    }
}

impl CredentialProbePort for IntervalsUpload {
    /// One authenticated `GET /api/v1/athlete/0` with the stored key (Operator
    /// finding V17-3, 2026-12-25): the destination's 2xx is `Accepted`,
    /// 401/403 is `AuthRejected`, every other status — and every transport
    /// failure — is `Failed` with the redacted status line and message. No
    /// ride is uploaded and nothing is written; `error_text` never carries
    /// the key or the `Authorization` value.
    fn probe_credential(
        &self,
        request: &CredentialProbeRequest,
    ) -> Result<CredentialProbeReport, PortError> {
        if request.destination != SyncDestination::Intervals {
            return Err(PortError::Unavailable(
                "the Intervals.icu client probes the intervals destination only",
            ));
        }
        if self.base_url.is_empty() {
            return Err(PortError::Unavailable(
                "the Intervals.icu upload base URL is empty",
            ));
        }
        let secrets = Secrets::for_key(request.api_key.expose());
        let url = format!("{}{ATHLETE_PATH}", self.base_url);
        let answer = self
            .agent
            .get(&url)
            .header("Authorization", secrets.authorization.as_str())
            .call();
        match answer {
            Ok(mut response) => {
                let status = response.status();
                let code = status.as_u16();
                let reason = status.canonical_reason();
                let body = response.body_mut().read_to_string().unwrap_or_default();
                let (outcome, error_text) = match code {
                    200..=299 => (CredentialProbeOutcome::Accepted, None),
                    401 | 403 => (
                        CredentialProbeOutcome::AuthRejected,
                        Some(error_text(code, reason, &body, &secrets)),
                    ),
                    _ => (
                        CredentialProbeOutcome::Failed,
                        Some(error_text(code, reason, &body, &secrets)),
                    ),
                };
                Ok(CredentialProbeReport {
                    outcome,
                    http_status: Some(code),
                    error_text,
                })
            }
            Err(error) => Ok(CredentialProbeReport {
                outcome: CredentialProbeOutcome::Failed,
                http_status: None,
                error_text: Some(redact(
                    &format!("credential probe request failed: {error}"),
                    &secrets,
                )),
            }),
        }
    }
}

/// Percent-encode one path segment: every byte outside the RFC 3986
/// unreserved set (`A–Z a–z 0–9 - . _ ~`) becomes `%XX`, so a remote id with
/// a reserved character cannot change the request path.
fn encode_path_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

/// Parse the documented `Activity` of `GET /api/v1/activity/{id}` (BE-65,
/// SYNC-05): its `name`, its `start_date` (an ISO-8601 instant, parsed to
/// epoch milliseconds) and its `elapsed_time` (seconds, read as
/// milliseconds). Everything else is skipped. `None` when the body is not a
/// JSON object at all.
fn activity_from_body(body: &str) -> Option<RemoteActivity> {
    let mut cursor = JsonCursor::new(body);
    cursor.skip_ws();
    let (name, start_date, elapsed_time) = parse_activity_object(&mut cursor)?;
    Some(RemoteActivity {
        exists: true,
        name,
        start_epoch_ms: start_date.as_deref().and_then(parse_iso8601_ms),
        duration_ms: elapsed_time
            .filter(|seconds| *seconds >= 0)
            .and_then(|seconds| seconds.checked_mul(1_000)),
    })
}

/// Parse a JSON object for the three fields the remote check reads —
/// `name` (string), `start_date` (string) and `elapsed_time` (integer) — and
/// skip every other value. A value of an unexpected JSON kind is skipped, not
/// an error: an absent fact is never compared.
fn parse_activity_object(
    cursor: &mut JsonCursor<'_>,
) -> Option<(Option<String>, Option<String>, Option<i64>)> {
    cursor.expect(b'{')?;
    let mut name = None;
    let mut start_date = None;
    let mut elapsed_time = None;
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        cursor.bump();
        return Some((None, None, None));
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        match (key.as_str(), cursor.peek()) {
            ("name", Some(b'"')) => name = cursor.parse_string(),
            ("start_date", Some(b'"')) => start_date = cursor.parse_string(),
            ("elapsed_time", Some(b'-' | b'0'..=b'9')) => elapsed_time = cursor.parse_integer(),
            _ => cursor.skip_value()?,
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => return Some((name, start_date, elapsed_time)),
            _ => return None,
        }
    }
}

/// Parse the ISO-8601 instant the destination reports for `start_date`
/// (`2026-12-22T15:30:00.000Z`, or a numeric offset `+01:00`) into epoch
/// milliseconds. Fractional digits are read to milliseconds (truncated);
/// anything else answers `None`.
pub(crate) fn parse_iso8601_ms(text: &str) -> Option<i64> {
    let text = text.trim();
    let bytes = text.as_bytes();
    if bytes.len() < 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    if !matches!(bytes[10], b'T' | b't' | b' ') {
        return None;
    }
    let year: i64 = text.get(0..4)?.parse().ok()?;
    let month: u32 = text.get(5..7)?.parse().ok()?;
    let day: u32 = text.get(8..10)?.parse().ok()?;
    let hour: i64 = text.get(11..13)?.parse().ok()?;
    let minute: i64 = text.get(14..16)?.parse().ok()?;
    let second: i64 = text.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&month) || day == 0 || day > 31 || hour > 23 || minute > 59 || second > 60
    {
        return None;
    }
    let mut rest = &text[19..];
    let mut millis: i64 = 0;
    if let Some(fraction) = rest.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let mut padded = String::new();
        padded.extend(fraction[..digits].chars().take(3));
        while padded.len() < 3 {
            padded.push('0');
        }
        millis = padded.parse().ok()?;
        rest = &fraction[digits..];
    }
    let offset_seconds: i64 = if rest == "Z" || rest == "z" {
        0
    } else if rest.len() == 6
        && matches!(rest.as_bytes()[0], b'+' | b'-')
        && rest.as_bytes()[3] == b':'
    {
        let sign = if rest.as_bytes()[0] == b'-' { -1 } else { 1 };
        let oh: i64 = rest[1..3].parse().ok()?;
        let om: i64 = rest[4..6].parse().ok()?;
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 3_600 + om * 60)
    } else {
        return None;
    };
    let days = days_from_civil(year, month, day);
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second - offset_seconds;
    Some(seconds * 1_000 + millis)
}

/// The credential forms an answer could echo; `redact` replaces every one of
/// them with [`REDACTED`].
///
/// Shared with the Strava client ([`crate::strava`]): the two destinations
/// differ only in how the header is built (`Basic` + `API_KEY:<key>` here,
/// `Bearer <token>` there) and that is what [`Secrets::for_bearer`] states.
#[derive(Clone)]
pub(crate) struct Secrets {
    pub(crate) authorization: String,
    pub(crate) encoded: String,
    pub(crate) credentials: String,
    pub(crate) key: String,
}

impl Secrets {
    /// The bearer form of one OAuth token (Strava, BE-80): `Bearer <token>`
    /// and the raw token — the two strings an answer could echo.
    pub(crate) fn for_bearer(token: &str) -> Self {
        Self {
            authorization: format!("Bearer {token}"),
            encoded: String::new(),
            credentials: String::new(),
            key: token.to_string(),
        }
    }

    /// The Garmin Connect Personal API form of one key (BE-83, SYNC-10): the
    /// `ApiKey <key>` header value of the token exchange and the raw key.
    pub(crate) fn for_api_key(key: &str) -> Self {
        Self {
            authorization: format!("ApiKey {key}"),
            encoded: String::new(),
            credentials: String::new(),
            key: key.to_string(),
        }
    }

    /// The same forms plus the access token of a data call (`Bearer <token>`
    /// and the raw token, BE-83): the Garmin client strips both the key and
    /// the token the call exchanged from any answer text.
    pub(crate) fn with_bearer(&self, token: &str) -> Self {
        Self {
            authorization: self.authorization.clone(),
            encoded: format!("Bearer {token}"),
            credentials: token.to_string(),
            key: self.key.clone(),
        }
    }

    /// The four forms of one API key: `Basic <base64>`, the bare base64,
    /// `API_KEY:<key>` and the raw key.
    pub(crate) fn for_key(key: &str) -> Self {
        let credentials = format!("{BASIC_AUTH_USER}:{key}");
        let encoded = base64_encode(credentials.as_bytes());
        let authorization = format!("Basic {encoded}");
        Self {
            authorization,
            encoded,
            credentials,
            key: key.to_string(),
        }
    }
}

/// Map one HTTP answer to an [`UploadReport`] (D-V4-6, D-V4-10).
fn report_for_response(mut response: Response<ureq::Body>, secrets: &Secrets) -> UploadReport {
    let status = response.status();
    let code = status.as_u16();
    let reason = status.canonical_reason();
    let retry_after_header = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = response.body_mut().read_to_string().unwrap_or_default();

    let (outcome, remote_id, retry_after_s, error_text) = match code {
        201 => (
            UploadOutcome::Uploaded,
            remote_id_from_upload_response(&body),
            None,
            None,
        ),
        200 => (
            UploadOutcome::AlreadySynced,
            remote_id_from_upload_response(&body),
            None,
            None,
        ),
        401 | 403 => (
            UploadOutcome::AuthRejected,
            None,
            None,
            Some(error_text(code, reason, &body, secrets)),
        ),
        429 => (
            UploadOutcome::RateLimited,
            None,
            retry_after_seconds(retry_after_header.as_deref(), now_epoch_seconds()),
            Some(error_text(code, reason, &body, secrets)),
        ),
        500..=599 => (
            UploadOutcome::Retryable,
            None,
            None,
            Some(error_text(code, reason, &body, secrets)),
        ),
        _ => (
            UploadOutcome::Permanent,
            None,
            None,
            Some(error_text(code, reason, &body, secrets)),
        ),
    };

    UploadReport {
        outcome,
        http_status: Some(code),
        remote_id,
        retry_after_s,
        error_text,
    }
}

/// The status line (`422 Unprocessable Entity`) plus the body's message,
/// whitespace-collapsed, credential forms redacted and length-capped.
pub(crate) fn error_text(code: u16, reason: Option<&str>, body: &str, secrets: &Secrets) -> String {
    let mut text = match reason {
        Some(reason) => format!("{code} {reason}"),
        None => code.to_string(),
    };
    let message = collapse_whitespace(&redact(body, secrets));
    if !message.is_empty() {
        text.push_str(": ");
        text.push_str(&truncate_chars(&message, MAX_ERROR_TEXT_CHARS));
    }
    text
}

/// Replace every credential form in `text` with [`REDACTED`]. The longest
/// forms go first (`Basic <b64>`, then `API_KEY:<key>`, then the raw key).
pub(crate) fn redact(text: &str, secrets: &Secrets) -> String {
    let mut redacted = text.to_string();
    for needle in [
        &secrets.authorization,
        &secrets.encoded,
        &secrets.credentials,
        &secrets.key,
    ] {
        if !needle.is_empty() {
            redacted = redacted.replace(needle.as_str(), REDACTED);
        }
    }
    redacted
}

/// Collapse every whitespace run (newlines, tabs, multiple spaces) into one
/// space and trim the ends.
fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cap `text` at `max` characters, appending `…` when it was cut.
fn truncate_chars(text: &str, max: usize) -> String {
    let mut out = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index == max {
            out.push('…');
            return out;
        }
        out.push(ch);
    }
    out
}

/// Now as Unix epoch seconds — the reference for an HTTP-date `Retry-After`.
pub(crate) fn now_epoch_seconds() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(elapsed) => i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX),
        Err(_) => 0,
    }
}

/// Parse a `Retry-After` header value into seconds (D-V4-10, SYNC-06): either
/// delta-seconds (`120`) or an HTTP-date (`Wed, 21 Oct 2015 07:28:00 GMT`),
/// whose wait is its distance from `now_epoch_s` (never negative). An absent
/// or unparseable value answers `None` — the caller falls back to the ladder.
pub(crate) fn retry_after_seconds(value: Option<&str>, now_epoch_s: i64) -> Option<u32> {
    let value = value?.trim();
    if value.is_empty() {
        return None;
    }
    if value.bytes().all(|byte| byte.is_ascii_digit()) {
        // Accumulate with saturation: a huge delta-seconds value means "wait
        // as long as this type can say", never "unparseable".
        let seconds = value.bytes().fold(0_u64, |acc, byte| {
            acc.saturating_mul(10)
                .saturating_add(u64::from(byte - b'0'))
        });
        return Some(u32::try_from(seconds).unwrap_or(u32::MAX));
    }
    let at = parse_http_date(value)?;
    let wait = at.saturating_sub(now_epoch_s).max(0);
    Some(u32::try_from(wait).unwrap_or(u32::MAX))
}

/// Parse an RFC 7231 IMF-fixdate (`Sun, 06 Nov 1994 08:49:37 GMT`) into Unix
/// epoch seconds. The obsolete formats are not accepted; an unparseable date
/// answers `None`.
pub(crate) fn parse_http_date(value: &str) -> Option<i64> {
    let (weekday, rest) = value.split_once(',')?;
    if !matches!(
        weekday,
        "Mon" | "Tue" | "Wed" | "Thu" | "Fri" | "Sat" | "Sun"
    ) {
        return None;
    }
    let rest = rest.strip_prefix(' ')?;
    let mut parts = rest.split_ascii_whitespace();
    let day_text = parts.next()?;
    let month_text = parts.next()?;
    let year_text = parts.next()?;
    let time_text = parts.next()?;
    if parts.next()? != "GMT" || parts.next().is_some() {
        return None;
    }
    if day_text.len() != 2 || year_text.len() != 4 {
        return None;
    }
    let day: u32 = day_text.parse().ok()?;
    let month = month_number(month_text)?;
    let year: i64 = year_text.parse().ok()?;
    let mut clock = time_text.split(':');
    let hour_text = clock.next()?;
    let minute_text = clock.next()?;
    let second_text = clock.next()?;
    if clock.next().is_some() || hour_text.len() != 2 || minute_text.len() != 2 {
        return None;
    }
    if second_text.len() != 2 {
        return None;
    }
    let hour: u32 = hour_text.parse().ok()?;
    let minute: u32 = minute_text.parse().ok()?;
    let second: u32 = second_text.parse().ok()?;
    if day == 0 || day > days_in_month(year, month) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second))
}

/// The month number of an IMF-fixdate month name.
fn month_number(name: &str) -> Option<u32> {
    match name {
        "Jan" => Some(1),
        "Feb" => Some(2),
        "Mar" => Some(3),
        "Apr" => Some(4),
        "May" => Some(5),
        "Jun" => Some(6),
        "Jul" => Some(7),
        "Aug" => Some(8),
        "Sep" => Some(9),
        "Oct" => Some(10),
        "Nov" => Some(11),
        "Dec" => Some(12),
        _ => None,
    }
}

/// Days in a month of the proleptic Gregorian calendar.
fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_index = i64::from((month + 9) % 12);
    let day_of_year = (153 * month_index + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Standard base64 with padding — the `Authorization: Basic` credential
/// encoding. `ureq` does not expose its own encoder and no extra crate is
/// allowed in this adapter (D-V4-4).
fn base64_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let first = chunk[0];
        out.push(char::from(ALPHABET[usize::from(first >> 2)]));
        let second = chunk.get(1).copied().unwrap_or(0);
        out.push(char::from(
            ALPHABET[usize::from(((first & 0b11) << 4) | (second >> 4))],
        ));
        match chunk.get(2).copied() {
            Some(third) => {
                out.push(char::from(
                    ALPHABET[usize::from(((second & 0b1111) << 2) | (third >> 6))],
                ));
                out.push(char::from(ALPHABET[usize::from(third & 0b11_1111)]));
            }
            None if chunk.len() == 2 => {
                out.push(char::from(ALPHABET[usize::from((second & 0b1111) << 2)]));
                out.push('=');
            }
            None => out.push_str("=="),
        }
    }
    out
}

/// Read the remote activity id from the documented `UploadResponse`
/// (D-V4-6): the top-level `id` first, the first `activities[]` element's
/// `id` as the fallback. A serde-free scanner: `sb-adapter-sync`'s allowlist
/// is `ureq` only, so the little JSON needed here is read directly and the
/// rest of every value is skipped.
fn remote_id_from_upload_response(body: &str) -> Option<String> {
    let mut cursor = JsonCursor::new(body);
    cursor.skip_ws();
    let (top_level_id, first_activity_id) = parse_upload_object(&mut cursor)?;
    top_level_id.or(first_activity_id)
}

/// Parse a JSON object and return its `"id"` string and the `"id"` of the
/// first element of its `"activities"` array. Everything else is skipped
/// without being interpreted.
fn parse_upload_object(cursor: &mut JsonCursor<'_>) -> Option<(Option<String>, Option<String>)> {
    cursor.expect(b'{')?;
    let mut id = None;
    let mut first_activity = None;
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        cursor.bump();
        return Some((None, None));
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        match key.as_str() {
            "id" if id.is_none() && cursor.peek() == Some(b'"') => {
                id = Some(cursor.parse_string()?);
            }
            "activities" if first_activity.is_none() && cursor.peek() == Some(b'[') => {
                first_activity = cursor.activities_first_id()?;
            }
            _ => cursor.skip_value()?,
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => return Some((id, first_activity)),
            _ => return None,
        }
    }
}

/// A minimal byte cursor over a JSON document: enough to read the documented
/// `UploadResponse`'s string fields and skip every other value.
///
/// Shared with the Strava client ([`crate::strava`]), whose upload status
/// object is read the same serde-free way.
pub(crate) struct JsonCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonCursor<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
        }
    }

    /// The cursor's byte offset into the document (BE-84, SYNC-15): the
    /// athlete-value scanner needs the raw text of one `sportSettings` object
    /// so a push can send it back with only its `ftp` replaced.
    pub(crate) fn pos(&self) -> usize {
        self.pos
    }

    /// Rewind or jump the cursor to a byte offset it stood at before (BE-84:
    /// a value that turned out not to be an integer is read again by
    /// [`JsonCursor::skip_value`]).
    pub(crate) fn seek(&mut self, pos: usize) {
        self.pos = pos.min(self.bytes.len());
    }

    pub(crate) fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    pub(crate) fn bump(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.pos += 1;
        Some(byte)
    }

    pub(crate) fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    pub(crate) fn expect(&mut self, byte: u8) -> Option<()> {
        (self.bump()? == byte).then_some(())
    }

    /// Parse a JSON string, decoding the escapes; raw UTF-8 passes through.
    pub(crate) fn parse_string(&mut self) -> Option<String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let byte = self.bump()?;
            match byte {
                b'"' => return Some(out),
                b'\\' => {
                    let escape = self.bump()?;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let unit = self.parse_hex4()?;
                            let ch = if (0xD800..=0xDBFF).contains(&unit) {
                                self.expect(b'\\')?;
                                self.expect(b'u')?;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return None;
                                }
                                let code = 0x1_0000
                                    + ((u32::from(unit) - 0xD800) << 10)
                                    + (u32::from(low) - 0xDC00);
                                char::from_u32(code)?
                            } else if (0xDC00..=0xDFFF).contains(&unit) {
                                return None;
                            } else {
                                char::from_u32(u32::from(unit))?
                            };
                            out.push(ch);
                        }
                        _ => return None,
                    }
                }
                control if control < 0x20 => return None,
                ascii if ascii < 0x80 => out.push(char::from(ascii)),
                lead => {
                    // A multi-byte UTF-8 sequence: decode it from the slice
                    // starting at the lead byte (pos - 1).
                    let start = self.pos - 1;
                    let rest = std::str::from_utf8(&self.bytes[start..]).ok()?;
                    let ch = rest.chars().next()?;
                    if (lead & 0b1100_0000) != 0b1100_0000 {
                        return None;
                    }
                    out.push(ch);
                    self.pos = start + ch.len_utf8();
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let byte = self.bump()?;
            let digit = match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => return None,
            };
            value = (value << 4) | u16::from(digit);
        }
        Some(value)
    }

    /// The `"id"` of the first element of a JSON array of objects, skipping
    /// the rest of the array (and everything after the first element).
    fn activities_first_id(&mut self) -> Option<Option<String>> {
        self.expect(b'[')?;
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.bump();
            return Some(None);
        }
        let first_id = if self.peek() == Some(b'{') {
            let (id, _) = parse_upload_object(self)?;
            id
        } else {
            self.skip_value()?;
            None
        };
        loop {
            self.skip_ws();
            match self.bump()? {
                b',' => {
                    self.skip_ws();
                    self.skip_value()?;
                }
                b']' => return Some(first_id),
                _ => return None,
            }
        }
    }

    /// Skip one JSON value of any kind.
    pub(crate) fn skip_value(&mut self) -> Option<()> {
        self.skip_ws();
        match self.peek()? {
            b'"' => {
                self.parse_string()?;
                Some(())
            }
            b'{' => self.skip_container(),
            b'[' => self.skip_container(),
            b't' => self.skip_literal(b"true"),
            b'f' => self.skip_literal(b"false"),
            b'n' => self.skip_literal(b"null"),
            b'-' | b'0'..=b'9' => self.skip_number(),
            _ => None,
        }
    }

    fn skip_container(&mut self) -> Option<()> {
        let open = self.bump()?;
        let close = match open {
            b'{' => b'}',
            b'[' => b']',
            _ => return None,
        };
        let mut depth = 1_usize;
        loop {
            self.skip_ws();
            match self.peek()? {
                b'"' => {
                    self.parse_string()?;
                }
                b'{' | b'[' => {
                    self.pos += 1;
                    depth += 1;
                }
                byte @ (b'}' | b']') => {
                    self.pos += 1;
                    depth -= 1;
                    if depth == 0 {
                        return (byte == close || byte == b'}' || byte == b']').then_some(());
                    }
                }
                _ => self.pos += 1,
            }
        }
    }

    fn skip_literal(&mut self, literal: &[u8]) -> Option<()> {
        let end = self.pos.checked_add(literal.len())?;
        if self.bytes.get(self.pos..end)? != literal {
            return None;
        }
        self.pos = end;
        Some(())
    }

    fn skip_number(&mut self) -> Option<()> {
        while matches!(
            self.peek(),
            Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
        ) {
            self.pos += 1;
        }
        Some(())
    }

    /// Parse a JSON integer (an optional `-` and digits); a fraction, an
    /// exponent or no digit at all answers `None`.
    pub(crate) fn parse_integer(&mut self) -> Option<i64> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == digits_start {
            return None;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        text.parse().ok()
    }

    /// Take the text of one JSON number (an optional `-`, digits, a fraction
    /// and an exponent — the whole token), leaving the cursor after it. Used
    /// by the Garmin details stream (BE-83), whose positional metrics are
    /// floats as well as integers.
    pub(crate) fn take_number(&mut self) -> Option<&'a str> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == digits_start {
            self.pos = start;
            return None;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.pos]).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::Secret;

    #[test]
    fn base64_matches_the_reference_vectors_and_the_basic_auth_form() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(&[0xff, 0xfe, 0xfd]), "//79");
        assert_eq!(
            base64_encode(b"API_KEY:test-key-not-real"),
            "QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA=="
        );
    }

    #[test]
    fn retry_after_delta_seconds_are_read_verbatim_and_clamped() {
        assert_eq!(retry_after_seconds(Some("120"), 1_000), Some(120));
        assert_eq!(retry_after_seconds(Some("  0 "), 1_000), Some(0));
        assert_eq!(retry_after_seconds(Some(" 120\t"), 1_000), Some(120));
        assert_eq!(
            retry_after_seconds(Some("99999999999999999999"), 1_000),
            Some(u32::MAX)
        );
        assert_eq!(
            retry_after_seconds(Some("4294967296"), 1_000),
            Some(u32::MAX)
        );
        assert_eq!(
            retry_after_seconds(Some("4294967295"), 1_000),
            Some(u32::MAX)
        );
        assert_eq!(retry_after_seconds(Some(""), 1_000), None);
        assert_eq!(retry_after_seconds(Some("   "), 1_000), None);
        assert_eq!(retry_after_seconds(None, 1_000), None);
        assert_eq!(retry_after_seconds(Some("-5"), 1_000), None);
        assert_eq!(retry_after_seconds(Some("soon"), 1_000), None);
    }

    #[test]
    fn retry_after_http_date_is_its_distance_from_now_never_negative() {
        // Wed, 21 Oct 2015 07:28:00 GMT = 1445412480
        let date = "Wed, 21 Oct 2015 07:28:00 GMT";
        assert_eq!(parse_http_date(date), Some(1_445_412_480));
        assert_eq!(retry_after_seconds(Some(date), 1_445_412_360), Some(120));
        assert_eq!(retry_after_seconds(Some(date), 1_445_412_480), Some(0));
        assert_eq!(retry_after_seconds(Some(date), 1_500_000_000), Some(0));
        assert_eq!(
            retry_after_seconds(Some("Sun, 06 Nov 1994 08:49:37 GMT"), 0),
            Some(784_111_777)
        );
        assert_eq!(
            retry_after_seconds(Some("Thu, 01 Jan 1970 00:00:00 GMT"), 0),
            Some(0)
        );
    }

    #[test]
    fn an_unparseable_http_date_answers_none() {
        let bad = [
            "",
            "Wed",
            "Xxx, 21 Oct 2015 07:28:00 GMT",
            "Wed 21 Oct 2015 07:28:00 GMT",
            "Wed, 21 Oct 2015 07:28:00 UTC",
            "Wed, 21 Oct 2015 07:28:00 GMT extra",
            "Wed, 2 Oct 2015 07:28:00 GMT",
            "Wed, 21 Foo 2015 07:28:00 GMT",
            "Wed, 00 Oct 2015 07:28:00 GMT",
            "Wed, 32 Oct 2015 07:28:00 GMT",
            "Wed, 30 Feb 2016 07:28:00 GMT",
            "Wed, 31 Apr 2015 07:28:00 GMT",
            "Wed, 21 Oct 2015 24:28:00 GMT",
            "Wed, 21 Oct 2015 07:60:00 GMT",
            "Wed, 21 Oct 2015 07:28:61 GMT",
            "Wed, 21 Oct 2015 07:28 GMT",
            "Wed, 21 Oct 2015 07:28:00:01 GMT",
            "Wed, 21 Oct 2015 7:28:00 GMT",
            "Wed, 21 Oct 15 07:28:00 GMT",
            "Wed, 21 Oct 2015 07:28:00",
            "not a date at all",
        ];
        for value in bad {
            assert_eq!(
                parse_http_date(value),
                None,
                "{value:?} must not parse as an HTTP-date"
            );
        }
        // A leap day is valid only in a leap year.
        assert!(parse_http_date("Mon, 29 Feb 2016 00:00:00 GMT").is_some());
        assert_eq!(parse_http_date("Mon, 29 Feb 2015 00:00:00 GMT"), None);
    }

    #[test]
    fn the_documented_201_body_names_the_new_activity_and_the_all_dups_body_the_old_one() {
        assert_eq!(
            remote_id_from_upload_response(
                r#"{"icu_athlete_id":"i100001","id":"i55751783","activities":[{"icu_athlete_id":"i100001","id":"i55751783"}]}"#
            )
            .as_deref(),
            Some("i55751783")
        );
        assert_eq!(
            remote_id_from_upload_response(
                r#"{"icu_athlete_id":"i100001","id":"i55751783","activities":[]}"#
            )
            .as_deref(),
            Some("i55751783")
        );
    }

    #[test]
    fn the_remote_id_falls_back_to_the_first_activity_and_ignores_nested_ids() {
        assert_eq!(
            remote_id_from_upload_response(r#"{"activities":[{"id":"i42"},{"id":"i43"}]}"#)
                .as_deref(),
            Some("i42")
        );
        assert_eq!(remote_id_from_upload_response(r#"{"activities":[]}"#), None);
        assert_eq!(
            remote_id_from_upload_response(
                r#"{"message":{"id":"nested"},"activities":["skip",{"id":"i7"}]}"#
            ),
            None
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"message":{"id":"nested"},"id":"i1"}"#).as_deref(),
            Some("i1")
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"message":{"id":"nested"}}"#),
            None
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"id":12345,"name":"no activity id"}"#),
            None
        );
    }

    #[test]
    fn the_json_scanner_reads_escapes_unicode_and_whitespace() {
        assert_eq!(
            remote_id_from_upload_response("  { \"id\" : \"i\\\"1\\\\2\\/3\\n4\" }  ").as_deref(),
            Some("i\"1\\2/3\n4")
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"name":"Café ünïcode","id":"i1"}"#).as_deref(),
            Some("i1")
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"id":"\u00e9\u4e2d"}"#).as_deref(),
            Some("é中")
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"id":"\ud83d\ude00"}"#).as_deref(),
            Some("😀")
        );
        assert_eq!(remote_id_from_upload_response(r#"{"id":"\ud83d"}"#), None);
        assert_eq!(
            remote_id_from_upload_response(r#"{"id":"\ude00\ud83d"}"#),
            None
        );
        assert_eq!(remote_id_from_upload_response(r#"{"id":"\u00zz"}"#), None);
        assert_eq!(remote_id_from_upload_response(r#"{"id":"\x"}"#), None);
        assert_eq!(
            remote_id_from_upload_response("{\"id\":\"caf\u{00e9}\"}").as_deref(),
            Some("café")
        );
    }

    #[test]
    fn a_body_that_is_not_the_documented_object_answers_none_instead_of_panicking() {
        for body in [
            "",
            "null",
            "[]",
            "{}",
            r#"{ }"#,
            r#"{"id":"i1""#,
            r#"{"id" "i1"}"#,
            r#"{id:"i1"}"#,
            r#"{"id":"unterminated}"#,
            r#"{"nested":{"a":[1,2,3],"b":true,"c":null,"d":-1.5e3},"id":"i9"}"#,
            r#"{"id":"a","id":"b"}"#,
            r#"{"activities":[{"id":"i1"},"#,
        ] {
            let result = remote_id_from_upload_response(body);
            if body.contains(r#""id":"a""#) {
                assert_eq!(result.as_deref(), Some("a"), "the first id wins: {body}");
            } else if body.contains(r#""id":"i9""#) {
                assert_eq!(result.as_deref(), Some("i9"), "{body}");
            } else {
                assert_eq!(result, None, "{body:?} must answer None");
            }
        }
        assert_eq!(
            remote_id_from_upload_response(
                r#"{"nested":{"a":[1,2,3],"b":true,"c":null,"d":-1.5e3,"e":"x"},"id":"i9"}"#
            )
            .as_deref(),
            Some("i9")
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"bad":tru,"id":"i1"}"#),
            None
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"bad":truX,"id":"i1"}"#),
            None
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"bad":nul,"id":"i1"}"#),
            None
        );
        assert_eq!(remote_id_from_upload_response(r#"{"bad":+1}"#), None);
        assert_eq!(
            remote_id_from_upload_response(r#"{"activities":[{"id":"i1"},]}"#),
            None
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"activities":"none","id":"i5"}"#).as_deref(),
            Some("i5")
        );
        assert_eq!(
            remote_id_from_upload_response(r#"{"activities":[42],"id":"i5"}"#).as_deref(),
            Some("i5")
        );
        assert_eq!(
            remote_id_from_upload_response(
                r#"{"activities":[{"id":"i1"},{"id":"i2"},{"id":"i3"}]}"#
            )
            .as_deref(),
            Some("i1")
        );
    }

    #[test]
    fn the_error_text_is_the_status_line_plus_the_collapsed_capped_message() {
        let key = "test-key-not-real";
        let secrets = Secrets::for_key(key);

        assert_eq!(
            error_text(422, Some("Unprocessable Entity"), "", &secrets),
            "422 Unprocessable Entity"
        );
        assert_eq!(error_text(500, None, "", &secrets), "500");
        assert_eq!(
            error_text(
                422,
                Some("Unprocessable Entity"),
                "  {\n \"message\": \"bad\n file\" }\t",
                &secrets
            ),
            "422 Unprocessable Entity: { \"message\": \"bad file\" }"
        );
        let long = "x".repeat(MAX_ERROR_TEXT_CHARS + 50);
        let text = error_text(400, Some("Bad Request"), &long, &secrets);
        let message = text
            .strip_prefix("400 Bad Request: ")
            .expect("the status line prefix");
        assert_eq!(message.chars().count(), MAX_ERROR_TEXT_CHARS + 1);
        assert!(message.ends_with('…'), "{message}");
        let exact = "y".repeat(MAX_ERROR_TEXT_CHARS);
        assert!(!error_text(400, Some("Bad Request"), &exact, &secrets).ends_with('…'));
    }

    #[test]
    fn redaction_strips_the_authorization_value_the_credentials_and_the_raw_key() {
        let key = "test-key-not-real";
        let credentials = format!("API_KEY:{key}");
        let authorization = format!("Basic {}", base64_encode(credentials.as_bytes()));
        let secrets = Secrets::for_key(key);

        let text = format!(
            "Authorization: {authorization}; pair {credentials}; key {key}; encoded {}",
            base64_encode(credentials.as_bytes())
        );
        let redacted = redact(&text, &secrets);
        assert!(!redacted.contains(key), "{redacted}");
        assert!(!redacted.contains(&credentials), "{redacted}");
        assert!(!redacted.contains(&authorization), "{redacted}");
        assert!(
            !redacted.contains(&base64_encode(credentials.as_bytes())),
            "{redacted}"
        );
        assert!(redacted.contains(REDACTED), "{redacted}");
    }

    #[test]
    fn an_empty_secret_never_turns_redaction_into_a_no_op_loop() {
        let secrets = Secrets::for_key("");
        assert_eq!(redact("plain text", &secrets), "plain text");
    }

    #[test]
    fn the_timeout_builder_sets_the_budget_and_the_debug_names_only_the_base_url() {
        let upload = IntervalsUpload::new("https://intervals.icu/");
        assert_eq!(upload.base_url(), "https://intervals.icu");
        assert_eq!(upload.timeout(), DEFAULT_TIMEOUT);
        let short = upload.with_timeout(Duration::from_millis(250));
        assert_eq!(short.timeout(), Duration::from_millis(250));
        assert_eq!(short.base_url(), "https://intervals.icu");
        let debug = format!("{short:?}");
        assert!(debug.contains("IntervalsUpload"), "{debug}");
        assert!(debug.contains("250ms"), "{debug}");
        assert_eq!(
            IntervalsUpload::new("  http://127.0.0.1:9///  ").base_url(),
            "http://127.0.0.1:9"
        );
        assert_eq!(DEFAULT_BASE_URL, "https://intervals.icu");
        assert_eq!(ACTIVITIES_PATH, "/api/v1/athlete/0/activities");
        assert_eq!(BASIC_AUTH_USER, "API_KEY");
        assert_eq!(FILE_PART_NAME, "file");
        assert_eq!(FILE_PART_MIME, "application/octet-stream");
    }

    #[test]
    fn secret_never_enters_the_adapter_debug_or_the_upload_request_debug() {
        let request = UploadRequest {
            destination: SyncDestination::Intervals,
            ride_id: sb_domain::RideId::new("ride-0001").unwrap(),
            external_id: "statsbiker:ride-0001".to_string(),
            file_name: "ride.fit".to_string(),
            fit_bytes: b"FIT".to_vec(),
            fields: sb_ports::UploadFields {
                name: Some("Sweet spot".to_string()),
                ..sb_ports::UploadFields::default()
            },
            api_key: Secret::new("test-key-not-real"),
        };
        let debug = format!("{request:?}");
        assert!(!debug.contains("test-key-not-real"), "{debug}");
        let upload = IntervalsUpload::new(DEFAULT_BASE_URL);
        let debug = format!("{upload:?}");
        assert!(!debug.contains("API_KEY"), "{debug}");
    }

    #[test]
    fn the_activity_path_is_the_documented_single_read_and_segments_are_encoded() {
        assert_eq!(ACTIVITY_PATH, "/api/v1/activity");
        assert_eq!(encode_path_segment("i55751783"), "i55751783");
        assert_eq!(encode_path_segment("i-1_2.3~x"), "i-1_2.3~x");
        assert_eq!(encode_path_segment("a/b c"), "a%2Fb%20c");
        assert_eq!(encode_path_segment("é"), "%C3%A9");
    }

    #[test]
    fn the_documented_activity_body_yields_name_start_and_duration() {
        let body = r#"{
            "id": "i55751783",
            "name": "Sweet spot",
            "start_date": "2026-12-22T15:30:05.000Z",
            "start_date_local": "2026-12-22T16:30:05.000",
            "type": "Ride",
            "moving_time": 2500,
            "elapsed_time": 2530,
            "icu_athlete_id": "i100001",
            "source": "UPLOAD",
            "tags": ["x"],
            "gear": {"id": "g1", "name": "Bike"}
        }"#;
        let activity = activity_from_body(body).expect("the documented Activity parses");
        assert!(activity.exists);
        assert_eq!(activity.name.as_deref(), Some("Sweet spot"));
        assert_eq!(activity.start_epoch_ms, Some(1_797_953_405_000));
        assert_eq!(activity.duration_ms, Some(2_530_000));
    }

    #[test]
    fn an_activity_body_missing_fields_or_with_odd_kinds_skips_them() {
        let empty = activity_from_body("{}").expect("an empty object is an activity");
        assert!(empty.exists);
        assert_eq!(empty.name, None);
        assert_eq!(empty.start_epoch_ms, None);
        assert_eq!(empty.duration_ms, None);

        let odd = activity_from_body(
            r#"{"name": 7, "start_date": 12, "elapsed_time": "fast", "id": "i1", "external_id": "statsbiker:ride-1"}"#,
        )
        .expect("odd kinds are skipped, not fatal");
        assert_eq!(odd.name, None);
        assert_eq!(odd.start_epoch_ms, None);
        assert_eq!(odd.duration_ms, None);

        let negative = activity_from_body(r#"{"name":"n","elapsed_time":-5}"#).unwrap();
        assert_eq!(negative.duration_ms, None, "a negative duration is no fact");

        assert_eq!(activity_from_body("[]"), None);
        assert_eq!(activity_from_body("not json"), None);
        assert_eq!(activity_from_body(""), None);
        assert_eq!(
            parse_iso8601_ms("2026-13-22T15:30:05Z"),
            None,
            "month 13 is not a date"
        );
    }

    #[test]
    fn iso8601_instants_parse_to_epoch_milliseconds() {
        assert_eq!(
            parse_iso8601_ms("2026-12-22T15:30:05.000Z"),
            Some(1_797_953_405_000)
        );
        assert_eq!(
            parse_iso8601_ms("2026-12-22T15:30:05Z"),
            Some(1_797_953_405_000)
        );
        assert_eq!(
            parse_iso8601_ms("2026-12-22T15:30:05.5Z"),
            Some(1_797_953_405_500)
        );
        assert_eq!(
            parse_iso8601_ms("2026-12-22T15:30:05.123456Z"),
            Some(1_797_953_405_123)
        );
        assert_eq!(
            parse_iso8601_ms("2026-12-22T16:30:05+01:00"),
            Some(1_797_953_405_000)
        );
        assert_eq!(
            parse_iso8601_ms("2026-12-22T10:30:05-05:00"),
            Some(1_797_953_405_000)
        );
        assert_eq!(parse_iso8601_ms("1970-01-01T00:00:00Z"), Some(0));
        for bad in [
            "",
            "2026-12-22",
            "2026-12-22T15:30:05",
            "2026-12-22 15:30:05+0100",
            "2026-12-22T15:30:05.Z",
            "2026-12-22T25:30:05Z",
            "2026-12-22T15:61:05Z",
            "2026-12-22T15:30:05+24:00",
            "2026-12-22T15:30:05+01:60",
            "not a date",
        ] {
            assert_eq!(
                parse_iso8601_ms(bad),
                None,
                "{bad:?} is not an ISO-8601 instant"
            );
        }
    }

    #[test]
    fn an_activity_request_debug_prints_the_key_redacted() {
        let request = ActivityRequest {
            destination: SyncDestination::Intervals,
            remote_id: "i55751783".to_string(),
            api_key: Secret::new("test-key-not-real"),
        };
        let debug = format!("{request:?}");
        assert!(debug.contains("ActivityRequest"), "{debug}");
        assert!(debug.contains("i55751783"), "{debug}");
        assert!(!debug.contains("test-key-not-real"), "{debug}");
        assert!(debug.contains(REDACTED), "{debug}");
    }
}

//! A local fake Intervals.icu HTTP server for the sync tests (BE-54, Q45 = a,
//! D-V4-17, NFR-64).
//!
//! [`FakeIntervalsServer`] binds a `std::net::TcpListener` on
//! `127.0.0.1:0` — loopback only, no external crate, no production code —
//! answers a scripted queue of HTTP responses and records every request it
//! received. A sync test points the upload adapter's base URL
//! (`IntervalsUpload::new(base_url)`, D-V4-4) at [`FakeIntervalsServer::base_url`]
//! and scripts the answer the real endpoint would give.
//!
//! **A refused port stays reserved to its refusing test.** The test binary runs
//! its tests in parallel in one process: when [`FakeIntervalsServer::refuse_connections`]
//! closes a listener, the kernel may hand that free loopback port to another
//! test's `TcpListener::bind(127.0.0.1:0)`, and the refusal test's client then
//! reaches that other test's server (its scripted answer, its request count).
//! A port closed by a refusal is therefore recorded in-process and
//! [`FakeIntervalsServer::start`] never binds it again.
//!
//! **The documented upload contract** (Intervals.icu OpenAPI at
//! `https://intervals.icu/api/v1/docs`, read 2026-12-22; D-V4-6):
//! `POST /api/v1/athlete/{id}/activities` (`id` = `0`, the athlete the key
//! belongs to) as `multipart/form-data` with the activity file in the part
//! `file`, optional query parameters `name`, `description`, `device_name`,
//! `external_id` and `paired_event_id`, HTTP Basic `API_KEY:<key>`. The
//! endpoint de-duplicates on a hash of the file and on `external_id`; the
//! answer is **201** when at least one new activity was created and **200**
//! when every file was a duplicate. Its body is the `UploadResponse`:
//!
//! ```json
//! {"icu_athlete_id": "i100001", "id": "i55751783",
//!  "activities": [{"icu_athlete_id": "i100001", "id": "i55751783"}]}
//! ```
//!
//! [`upload_created_body`] builds that shape for a 201. For a 200 all-dups
//! answer [`upload_already_exists_body`] keeps `activities` empty and names the
//! existing activity in the top-level `id`, so a client reading the remote id
//! from the body (BE-55, BE-63) finds it there.
//!
//! **The documented activity read** (BE-65, SYNC-05; same OpenAPI document):
//! `GET /api/v1/activity/{id}` answers the documented `Activity` (200) —
//! `name`, `start_date` (ISO-8601) and `elapsed_time` (seconds) are the fields
//! the remote check compares — and 404 when the activity is gone.
//! [`activity_body`] builds the 200 shape; `FakeAnswer::activity` /
//! `FakeAnswer::activity_missing` and the server's `script_activity` /
//! `script_activity_missing` script the unchanged, edited and deleted answers.
//!
//! **The scripted Strava answers** (BE-80, SYNC-11; Strava API docs
//! `developers.strava.com/docs/uploads/` and `/docs/rate-limits/`, read
//! 2026-12-26): [`FakeAnswer::strava_upload_created`] is the documented
//! `201 Created` upload status object naming the upload in `id` / `id_str`,
//! [`FakeAnswer::strava_upload_error`] the same object with a processing
//! `error`, and [`FakeAnswer::strava_upload_rate_limited`] the documented
//! `429` with `X-RateLimit-Limit`, `X-RateLimit-Usage` and the answer's own
//! `Date` header. The server answers both destinations' paths on its one
//! loopback port; the Strava client's token is asserted with
//! [`CapturedRequest::has_bearer_auth`] (`Authorization: Bearer <token>`) and
//! its form fields with [`CapturedRequest::form_field`]. No Strava credential
//! lives in this server: the token is whatever the test passes.
//!
//! **What the tests assert about a captured request:** the `external_id` query
//! parameter (`external_id=statsbiker:<ride id>`), the multipart part names
//! and the bytes of the `file` part, and the HTTP Basic `API_KEY:<dummy>`
//! header. The raw `Authorization` header is exposed to the test through
//! [`CapturedRequest::authorization`], and [`CapturedRequest`]'s `Debug` and
//! `Display` print it redacted (`••••`) — a key must never reach a test's
//! failure output (D-V4-17, §2.3 item 12).

use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Ports whose listener was closed by [`FakeIntervalsServer::refuse_connections`].
///
/// Once a refusal closes its listener, the kernel may hand the free loopback
/// port to another test's `TcpListener::bind((127.0.0.1, 0))`. The refusing
/// test's client would then connect to that other server and read its scripted
/// answer (and bump its request count). Recording the port before the listener
/// closes keeps every later fake server in this process off the address. The
/// set is process-local; tests share one process per test binary.
static REFUSED_PORTS: OnceLock<Mutex<HashSet<u16>>> = OnceLock::new();

fn refused_ports() -> &'static Mutex<HashSet<u16>> {
    REFUSED_PORTS.get_or_init(|| Mutex::new(HashSet::new()))
}

/// The athlete id the fake `UploadResponse` bodies name.
pub const FAKE_ATHLETE_ID: &str = "i100001";

/// The answer for a request when the scripted queue is empty: a loud 500, so
/// an unscripted request cannot look like a real answer.
pub const UNSCRIPTED_BODY: &str = r#"{"error":"fake intervals server: no scripted answer"}"#;

/// The stand-in body of the scripted 429 answers; the adapter reads the status
/// code and the `Retry-After` header, not the body.
const RATE_LIMITED_BODY: &str = r#"{"error":"rate limited"}"#;

/// The documented Strava body of a `429 Too Many Requests` (BE-80, SYNC-11:
/// "along with a JSON error message").
const STRAVA_RATE_LIMITED_BODY: &str = r#"{"message":"Rate Limit Exceeded","errors":[{"resource":"Application","field":"rate limit","code":"exceeded"}]}"#;

/// How the captured `Authorization` value is printed by `Debug`/`Display`.
const REDACTED: &str = "••••";

const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(2);
const REQUEST_READ_TIMEOUT: Duration = Duration::from_secs(2);
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const HANG_POLL_INTERVAL: Duration = Duration::from_millis(20);
const MAX_HEADER_BYTES: usize = 64 * 1024;

/// One scripted answer of the fake server's queue.
///
/// Build one with [`FakeAnswer::new`] for a plain status/body, or with the
/// named constructors for the answers the sync tests script: the 201 created
/// upload, the 200 already-exists upload, the 429 forms of `Retry-After`, and
/// the timeout that holds the connection open until the client gives up.
#[derive(Debug, Clone)]
pub struct FakeAnswer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    hang: bool,
}

impl FakeAnswer {
    /// A response with the given status, headers and body. A non-empty body
    /// is served as `application/json` unless a `Content-Type` header says
    /// otherwise.
    pub fn new(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: body.into().into_bytes(),
            hang: false,
        }
    }

    /// A response whose body is raw bytes — the FIT file (and the ZIP that
    /// carries it) of the Garmin import (BE-83, SYNC-10). The default
    /// `Content-Type` of `new` does not apply: a binary answer names its own.
    pub fn bytes(status: u16, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: body.into(),
            hang: false,
        }
    }

    /// A status-only answer with no body (e.g. a 500 or a 422 a test reads
    /// only by its status).
    pub fn status(status: u16) -> Self {
        Self::new(status, "")
    }

    /// Add a header to the answer, replacing one of the same name.
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let name = name.into();
        self.headers
            .retain(|(existing, _)| !existing.eq_ignore_ascii_case(&name));
        self.headers.push((name, value.into()));
        self
    }

    /// The documented 201 answer of a created upload: the `UploadResponse`
    /// names the new activity in `activities` and in its top-level `id`.
    pub fn upload_created(activity_id: &str) -> Self {
        Self::new(201, upload_created_body(activity_id))
    }

    /// The documented 200 answer when every uploaded file was a duplicate:
    /// `activities` is empty and the top-level `id` names the existing remote
    /// activity, so a client can still read the remote id from the body.
    pub fn upload_already_exists(activity_id: &str) -> Self {
        Self::new(200, upload_already_exists_body(activity_id))
    }

    /// Accept the request, capture it, and never answer: the client waits
    /// until its own read timeout expires (D-V4-17's scripted timeout).
    pub fn timeout() -> Self {
        Self {
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
            hang: true,
        }
    }

    /// A 429 with `Retry-After` as delta-seconds (D-V4-10, SYNC-06).
    pub fn retry_after_seconds(seconds: u32) -> Self {
        Self::new(429, RATE_LIMITED_BODY).with_header("Retry-After", seconds.to_string())
    }

    /// A 429 with `Retry-After` as an HTTP-date (D-V4-10, SYNC-06).
    pub fn retry_after_http_date(http_date: impl Into<String>) -> Self {
        Self::new(429, RATE_LIMITED_BODY).with_header("Retry-After", http_date)
    }

    /// The documented 200 answer of the single-activity read (BE-65, SYNC-05):
    /// the `Activity` with the three fields the remote check reads — `name`,
    /// `start_date` (an ISO-8601 instant) and `elapsed_time` (seconds).
    pub fn activity(activity_id: &str, name: &str, start_date: &str, duration_s: u32) -> Self {
        Self::new(
            200,
            activity_body(activity_id, name, start_date, duration_s),
        )
    }

    /// The documented 404 answer of the single-activity read: the remote
    /// activity is gone (`remoteMissing`).
    pub fn activity_missing() -> Self {
        Self::new(404, r#"{"error":"activity not found"}"#)
    }

    /// The documented Strava `201 Created` answer of a created upload (BE-80,
    /// SYNC-11): the upload status object naming the upload in `id` and
    /// `id_str` with a null `error`.
    pub fn strava_upload_created(upload_id: &str) -> Self {
        Self::new(201, strava_upload_created_body(upload_id))
    }

    /// The documented Strava `201` answer with a processing `error` (the
    /// duplicate-file example of the docs): the upload was accepted but the
    /// destination reports the file could not become a new activity.
    pub fn strava_upload_error(upload_id: &str, error: &str) -> Self {
        Self::new(201, strava_upload_error_body(upload_id, error))
    }

    /// The documented Strava `429 Too Many Requests` answer of the rate-limit
    /// page (BE-80, SYNC-11): the two `X-RateLimit-Limit` /
    /// `X-RateLimit-Usage` header pairs (`"<short>,<daily>"`), the answer's
    /// own `Date` header and the JSON error body.
    pub fn strava_upload_rate_limited(limit: &str, usage: &str, date_http_date: &str) -> Self {
        Self::new(429, STRAVA_RATE_LIMITED_BODY)
            .with_header("X-RateLimit-Limit", limit)
            .with_header("X-RateLimit-Usage", usage)
            .with_header("Date", date_http_date)
    }

    /// The Garmin Connect token exchange's `200` answer (BE-83, SYNC-10): the
    /// body is the **raw access token**, not JSON (the dummy
    /// [`crate::garmin_fixtures::FAKE_GARMIN_TOKEN`]).
    pub fn garmin_token() -> Self {
        Self::new(200, crate::garmin_fixtures::garmin_token_body())
            .with_header("Content-Type", "text/plain")
    }

    /// The documented athlete answer of the athlete-value read (BE-84,
    /// SYNC-15): a 200 `WithSportSettings` carrying one ride entry with the
    /// given FTP, exposed zone boundaries and `updated` instant.
    pub fn athlete(ftp_w: u32, updated: &str, power_zones: &[u32]) -> Self {
        Self::new(200, athlete_body(ftp_w, updated, power_zones))
    }

    /// The documented `SportSettings` answer of a confirmed-FTP push (BE-84,
    /// SYNC-15): a 200 with the ride entry carrying the pushed FTP.
    pub fn sport_settings(ftp_w: u32, updated: &str, power_zones: &[u32]) -> Self {
        Self::new(200, sport_settings_body(ftp_w, updated, power_zones))
    }

    /// The Garmin activity search's `200` answer: the JSON array of the
    /// `SummarizedActivityDTO`s (built with
    /// [`crate::garmin_fixtures::garmin_activity_list_body`]).
    pub fn garmin_activity_list(body: impl Into<String>) -> Self {
        Self::new(200, body)
    }

    /// The Garmin activity details' `200` answer (the JSON time series, built
    /// with [`crate::garmin_fixtures::garmin_activity_details_body`]).
    pub fn garmin_activity_details(body: impl Into<String>) -> Self {
        Self::new(200, body)
    }

    /// The Garmin activity file's `200` answer (BE-83, SYNC-10): the original
    /// FIT file inside the ZIP the endpoint answers
    /// (`application/x-zip-compressed`, one `.fit` entry).
    pub fn garmin_activity_file_zip() -> Self {
        Self::bytes(200, crate::garmin_fixtures::GARMIN_ZIP_FIXTURE)
            .with_header("Content-Type", "application/x-zip-compressed")
    }
}

/// The documented Strava upload status object of a `201 Created` (BE-80,
/// SYNC-11; `developers.strava.com/docs/uploads/`): `id`, `id_str`,
/// `external_id`, the null `error`, the English `status` and the null
/// `activity_id` (the activity id is answered by the status poll).
pub fn strava_upload_created_body(upload_id: &str) -> String {
    let numeric = strava_numeric_id(upload_id);
    format!(
        r#"{{"id":{numeric},"id_str":{},"external_id":null,"error":null,"status":"Your activity is still being processed.","activity_id":null}}"#,
        json_string(upload_id)
    )
}

/// The documented Strava upload status object with a processing `error` (the
/// docs' duplicate-file example); `error` is escaped, never printed raw.
pub fn strava_upload_error_body(upload_id: &str, error: &str) -> String {
    let numeric = strava_numeric_id(upload_id);
    format!(
        r#"{{"id":{numeric},"id_str":{},"external_id":null,"error":{},"status":"There was an error processing your activity.","activity_id":null}}"#,
        json_string(upload_id),
        json_string(error)
    )
}

/// The numeric `id` of the upload status object: the upload id when it is a
/// plain number, `0` otherwise (the adapter reads `id_str` first).
fn strava_numeric_id(upload_id: &str) -> String {
    if !upload_id.is_empty() && upload_id.bytes().all(|byte| byte.is_ascii_digit()) {
        upload_id.to_string()
    } else {
        "0".to_string()
    }
}

/// The documented `UploadResponse` of a created upload (201): the new activity
/// is in `activities` and in the top-level `id`.
pub fn upload_created_body(activity_id: &str) -> String {
    let athlete = json_string(FAKE_ATHLETE_ID);
    let activity = json_string(activity_id);
    format!(
        r#"{{"icu_athlete_id":{athlete},"id":{activity},"activities":[{{"icu_athlete_id":{athlete},"id":{activity}}}]}}"#
    )
}

/// The documented `UploadResponse` of a 200 all-dups upload: no new activity
/// was created (`activities` is empty) and the top-level `id` names the
/// existing activity.
pub fn upload_already_exists_body(activity_id: &str) -> String {
    format!(
        r#"{{"icu_athlete_id":{},"id":{},"activities":[]}}"#,
        json_string(FAKE_ATHLETE_ID),
        json_string(activity_id)
    )
}

/// The documented `Activity` of the single-activity read (`GET
/// /api/v1/activity/{id}`, BE-65, SYNC-05; read from the Intervals.icu
/// OpenAPI document at `https://intervals.icu/api/v1/docs` on 2026-12-22):
/// `id`, `name`, `start_date` (ISO-8601 UTC) and `elapsed_time` (seconds) —
/// the fields the remote check compares — beside the documented `type`,
/// `moving_time`, `icu_athlete_id` and `source` the adapter skips.
pub fn activity_body(activity_id: &str, name: &str, start_date: &str, duration_s: u32) -> String {
    format!(
        r#"{{"id":{},"name":{},"start_date":{},"start_date_local":{},"type":"Ride","moving_time":{duration_s},"elapsed_time":{duration_s},"icu_athlete_id":{},"source":"UPLOAD"}}"#,
        json_string(activity_id),
        json_string(name),
        json_string(start_date),
        json_string(start_date),
        json_string(FAKE_ATHLETE_ID),
    )
}

/// The documented `WithSportSettings` athlete answer (BE-84, SYNC-15; read
/// from the Intervals.icu OpenAPI document at `https://intervals.icu/api/v1/docs`
/// on 2026-12-26): one `sportSettings` entry for `Ride` carrying the athlete's
/// FTP in watts, the exposed power-zone boundaries and the destination's own
/// `updated` instant — beside a `Run` entry and the athlete's own fields the
/// athlete-value scanner skips. `ftp_w = 0` is the destination's "no FTP set"
/// state; `updated` is an ISO-8601 UTC instant (`2026-12-25T08:30:00.000Z`),
/// or the empty string for an answer without an `updated` instant.
pub fn athlete_body(ftp_w: u32, updated: &str, power_zones: &[u32]) -> String {
    let zones = power_zones
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let updated_field = if updated.is_empty() {
        String::new()
    } else {
        format!(",\"updated\":{}", json_string(updated))
    };
    format!(
        r#"{{"id":{},"name":"Alex","timezone":"Europe/Berlin","sportSettings":[{{"id":1,"types":["Run"],"ftp":0,"power_zones":[],"updated":"2026-12-01T10:00:00.000Z"}},{{"id":2,"types":["Ride","MountainBikeRide"],"ftp":{ftp_w},"indoor_ftp":240,"power_zones":[{zones}],"power_zone_names":["Z1","Z2","Z3","Z4","Z5"]{updated_field}}}]}}"#,
        json_string(FAKE_ATHLETE_ID)
    )
}

/// The documented `SportSettings` answer of a push (`PUT
/// /api/v1/athlete/0/sport-settings/Ride`, BE-84, SYNC-15): the ride entry
/// with the pushed FTP. The fake server answers the same body the destination
/// documents for `updateSettings`.
pub fn sport_settings_body(ftp_w: u32, updated: &str, power_zones: &[u32]) -> String {
    let zones = power_zones
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let updated_field = if updated.is_empty() {
        String::new()
    } else {
        format!(",\"updated\":{}", json_string(updated))
    };
    format!(
        r#"{{"id":2,"types":["Ride","MountainBikeRide"],"ftp":{ftp_w},"indoor_ftp":240,"power_zones":[{zones}]{updated_field}}}"#
    )
}

/// A local fake Intervals.icu HTTP server bound to a free loopback port.
///
/// The server answers its scripted answers in order, one per request, and
/// captures every request it received. It stops cleanly on [`Self::stop`] or
/// on drop: the accept thread is joined and the loopback port is released.
pub struct FakeIntervalsServer {
    address: SocketAddr,
    shared: Arc<Shared>,
    handle: Option<JoinHandle<()>>,
}

impl FakeIntervalsServer {
    /// Start the server on a free loopback port (`127.0.0.1:0`), never one a
    /// previous [`Self::refuse_connections`] closed (see [`REFUSED_PORTS`]).
    pub fn start() -> Self {
        let listener = loop {
            let listener =
                TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind a free loopback port");
            let port = listener
                .local_addr()
                .expect("read the bound address")
                .port();
            if lock(refused_ports()).contains(&port) {
                continue;
            }
            break listener;
        };
        let address = listener.local_addr().expect("read the bound address");
        listener
            .set_nonblocking(true)
            .expect("the accept loop polls a nonblocking listener");
        let shared = Arc::new(Shared::default());
        let loop_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("fake-intervals-server".into())
            .spawn(move || accept_loop(listener, loop_shared))
            .expect("spawn the fake server accept thread");
        Self {
            address,
            shared,
            handle: Some(handle),
        }
    }

    /// The address the server listens on (`127.0.0.1:<port>`).
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// The loopback port the server was bound to.
    pub fn port(&self) -> u16 {
        self.address.port()
    }

    /// The base URL a client is pointed at, `http://127.0.0.1:<port>` — the
    /// test value of the constructor argument whose production value is
    /// `https://intervals.icu` (D-V4-4).
    pub fn base_url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Append one answer to the scripted queue.
    pub fn script(&self, answer: FakeAnswer) {
        lock(&self.shared.answers).push_back(answer);
    }

    /// Script the documented 201 created upload for `activity_id`.
    pub fn script_upload_created(&self, activity_id: &str) {
        self.script(FakeAnswer::upload_created(activity_id));
    }

    /// Script the documented 200 all-dups upload naming `activity_id` as the
    /// existing remote activity.
    pub fn script_already_exists(&self, activity_id: &str) {
        self.script(FakeAnswer::upload_already_exists(activity_id));
    }

    /// Script a timeout: the next request is accepted and captured, and the
    /// connection is held open until the client's read timeout fires.
    pub fn script_timeout(&self) {
        self.script(FakeAnswer::timeout());
    }

    /// Script a status-only answer with that code and no body.
    pub fn script_status(&self, status: u16) {
        self.script(FakeAnswer::status(status));
    }

    /// Script the documented 200 single-activity read (BE-65, SYNC-05): the
    /// `Activity` with `name`, `start_date` and `elapsed_time` (seconds) —
    /// the "unchanged" or "edited" answer of a remote check.
    pub fn script_activity(
        &self,
        activity_id: &str,
        name: &str,
        start_date: &str,
        duration_s: u32,
    ) {
        self.script(FakeAnswer::activity(
            activity_id,
            name,
            start_date,
            duration_s,
        ));
    }

    /// Script the 404 answer of the single-activity read: the remote activity
    /// is gone (`remoteMissing`, BE-65).
    pub fn script_activity_missing(&self) {
        self.script(FakeAnswer::activity_missing());
    }

    /// Script the Garmin token exchange's 200 answer (BE-83, SYNC-10): the raw
    /// access token the data calls then send as `Authorization: Bearer ***.
    pub fn script_garmin_token(&self) {
        self.script(FakeAnswer::garmin_token());
    }

    /// Script the documented athlete answer of the athlete-value read (BE-84,
    /// SYNC-15) with the given FTP, zone boundaries and `updated` instant.
    pub fn script_athlete(&self, ftp_w: u32, updated: &str, power_zones: &[u32]) {
        self.script(FakeAnswer::athlete(ftp_w, updated, power_zones));
    }

    /// Script the documented `SportSettings` answer of a confirmed-FTP push
    /// (BE-84, SYNC-15) with the pushed FTP.
    pub fn script_sport_settings(&self, ftp_w: u32, updated: &str, power_zones: &[u32]) {
        self.script(FakeAnswer::sport_settings(ftp_w, updated, power_zones));
    }

    /// Script the Garmin activity search's 200 answer with `body`.
    pub fn script_garmin_activity_list(&self, body: impl Into<String>) {
        self.script(FakeAnswer::garmin_activity_list(body));
    }

    /// Script the Garmin activity details' 200 answer with `body`.
    pub fn script_garmin_activity_details(&self, body: impl Into<String>) {
        self.script(FakeAnswer::garmin_activity_details(body));
    }

    /// Script the Garmin activity file's 200 answer: the ZIP holding the FIT
    /// fixture.
    pub fn script_garmin_activity_file_zip(&self) {
        self.script(FakeAnswer::garmin_activity_file_zip());
    }

    /// Close the listening socket now: every later connection to
    /// [`Self::base_url`] is refused (the scripted connection refusal).
    /// Requests already captured stay readable; the server never accepts a
    /// new connection again.
    pub fn refuse_connections(&mut self) {
        if self.handle.is_none() {
            return;
        }
        // Record the port before the listener lets it go: a parallel test's
        // `start` must never receive it from the kernel and answer this
        // refusal's client.
        lock(refused_ports()).insert(self.address.port());
        self.shared.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }

    /// Stop the server and wait for its threads; the loopback port is
    /// released when this returns.
    pub fn stop(mut self) {
        self.shutdown();
    }

    /// Every request the server captured, in arrival order.
    pub fn requests(&self) -> Vec<CapturedRequest> {
        lock(&self.shared.requests).clone()
    }

    /// How many requests the server captured.
    pub fn request_count(&self) -> usize {
        lock(&self.shared.requests).len()
    }

    /// How many TCP connections the server accepted (BE-75, PLT-05, D-V4-15):
    /// the offline proof asserts `0` on a fresh install and on a ride that
    /// never needs a connection. A connection that closes before sending a
    /// request counts too — the count is the socket-level proof, taken before
    /// any HTTP request is read. A refused connection never reaches the accept
    /// loop and leaves the count unchanged.
    pub fn connection_count(&self) -> usize {
        self.shared.connections_accepted.load(Ordering::SeqCst)
    }

    /// The most recent captured request, if any.
    pub fn last_request(&self) -> Option<CapturedRequest> {
        lock(&self.shared.requests).last().cloned()
    }

    /// How many scripted answers are still waiting for a request.
    pub fn answers_remaining(&self) -> usize {
        lock(&self.shared.answers).len()
    }

    fn shutdown(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        // Release the connections a timeout answer is holding, then wait for
        // the connection threads so no thread outlives the server.
        let open: Vec<TcpStream> = lock(&self.shared.open_connections).drain(..).collect();
        for stream in open {
            let _ = stream.shutdown(Shutdown::Both);
        }
        let connections: Vec<JoinHandle<()>> = lock(&self.shared.connections).drain(..).collect();
        for connection in connections {
            let _ = connection.join();
        }
    }
}

impl fmt::Debug for FakeIntervalsServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeIntervalsServer")
            .field("address", &self.address)
            .field("requests", &self.request_count())
            .field("connections", &self.connection_count())
            .field("answers_remaining", &self.answers_remaining())
            .finish()
    }
}

impl Drop for FakeIntervalsServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[derive(Default)]
struct Shared {
    answers: Mutex<VecDeque<FakeAnswer>>,
    requests: Mutex<Vec<CapturedRequest>>,
    connections: Mutex<Vec<JoinHandle<()>>>,
    open_connections: Mutex<Vec<TcpStream>>,
    connections_accepted: AtomicUsize,
    stop: AtomicBool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn accept_loop(listener: TcpListener, shared: Arc<Shared>) {
    loop {
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        match listener.accept() {
            Ok((stream, _peer)) => {
                shared.connections_accepted.fetch_add(1, Ordering::SeqCst);
                let connection_shared = Arc::clone(&shared);
                let spawned = thread::Builder::new()
                    .name("fake-intervals-connection".into())
                    .spawn(move || handle_connection(stream, connection_shared));
                if let Ok(handle) = spawned {
                    lock(&shared.connections).push(handle);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(ACCEPT_POLL_INTERVAL);
            }
            Err(_) if shared.stop.load(Ordering::SeqCst) => break,
            Err(_) => thread::sleep(ACCEPT_POLL_INTERVAL),
        }
    }
}

fn handle_connection(mut stream: TcpStream, shared: Arc<Shared>) {
    let _ = stream.set_read_timeout(Some(REQUEST_READ_TIMEOUT));
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let Some(request) = read_request(&mut stream) else {
        let _ = stream.shutdown(Shutdown::Both);
        return;
    };
    lock(&shared.requests).push(request);
    let answer = lock(&shared.answers)
        .pop_front()
        .unwrap_or_else(|| FakeAnswer::new(500, UNSCRIPTED_BODY));
    if answer.hang {
        // Hold the connection open without writing a byte: the client waits
        // until its own read timeout expires (D-V4-17's scripted timeout).
        if let Ok(clone) = stream.try_clone() {
            lock(&shared.open_connections).push(clone);
        }
        let _ = stream.set_read_timeout(Some(HANG_POLL_INTERVAL));
        let mut probe = [0u8; 64];
        loop {
            if shared.stop.load(Ordering::SeqCst) {
                break;
            }
            match stream.read(&mut probe) {
                Ok(0) => break,
                Ok(_) => {}
                Err(error)
                    if error.kind() == io::ErrorKind::WouldBlock
                        || error.kind() == io::ErrorKind::TimedOut => {}
                Err(_) => break,
            }
        }
        let _ = stream.shutdown(Shutdown::Both);
    } else {
        write_response(&mut stream, &answer);
        let _ = stream.shutdown(Shutdown::Both);
    }
}

/// A request the fake Intervals.icu server captured.
///
/// `method`, `path` and `query` are plain fields; the headers and the raw
/// body stay behind accessors so that `Debug` and `Display` can print the
/// `Authorization` value redacted — the header itself is available to the
/// test through [`CapturedRequest::authorization`] and the assertion helpers.
#[derive(Clone, PartialEq, Eq)]
pub struct CapturedRequest {
    pub method: String,
    pub path: String,
    pub query: String,
    headers: Vec<(String, String)>,
    parts: Vec<CapturedPart>,
    body: Vec<u8>,
}

impl CapturedRequest {
    /// The value of a request header, matched case-insensitively.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The raw `Authorization` header value as it arrived — exposed to the
    /// test, redacted in `Debug` and `Display`.
    pub fn authorization(&self) -> Option<&str> {
        self.header("authorization")
    }

    /// The raw request body bytes (without the multipart framing).
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// The percent-decoded value of a query parameter, if present.
    pub fn query_param(&self, name: &str) -> Option<String> {
        self.raw_query_param(name).map(percent_decode)
    }

    fn raw_query_param(&self, name: &str) -> Option<&str> {
        self.query.split('&').find_map(|pair| {
            let (key, value) = match pair.split_once('=') {
                Some((key, value)) => (key, value),
                None => (pair, ""),
            };
            (percent_decode(key) == name).then_some(value)
        })
    }

    /// The decoded `external_id` query parameter
    /// (`external_id=statsbiker:<ride id>`, D-V4-7).
    pub fn external_id(&self) -> Option<String> {
        self.query_param("external_id")
    }

    /// Every multipart part the request carried, in body order.
    pub fn parts(&self) -> &[CapturedPart] {
        &self.parts
    }

    /// The names of the multipart parts, in body order.
    pub fn part_names(&self) -> Vec<&str> {
        self.parts.iter().map(|part| part.name.as_str()).collect()
    }

    /// The multipart part with this form-field name, if the request carried one.
    pub fn part(&self, name: &str) -> Option<&CapturedPart> {
        self.parts.iter().find(|part| part.name == name)
    }

    /// The multipart `file` part — the ride file of the upload endpoint.
    pub fn file_part(&self) -> Option<&CapturedPart> {
        self.part("file")
    }

    /// The bytes of the multipart `file` part.
    pub fn file_bytes(&self) -> Option<&[u8]> {
        self.file_part().map(|part| part.bytes.as_slice())
    }

    /// Whether the `Authorization` header is HTTP Basic auth for the
    /// `API_KEY` user with exactly this key.
    pub fn has_basic_auth(&self, api_key: &str) -> bool {
        let Some(value) = self.authorization() else {
            return false;
        };
        let credentials = format!("API_KEY:{api_key}");
        let expected = format!("Basic {}", base64_encode(credentials.as_bytes()));
        value == expected
    }

    /// Whether the `Authorization` header is the Strava bearer form
    /// (`Bearer <token>`) with exactly this token (BE-80, SYNC-11).
    pub fn has_bearer_auth(&self, token: &str) -> bool {
        match self.authorization() {
            Some(value) => value == format!("Bearer {token}"),
            None => false,
        }
    }

    /// Assert that the `Authorization` header is `Bearer <token>` with the
    /// expected dummy token. The failure message never prints the header
    /// value or the token.
    pub fn assert_bearer_auth(&self, token: &str) {
        match self.authorization() {
            None => panic!("request carries no Authorization header"),
            Some(_) if self.has_bearer_auth(token) => {}
            Some(_) => {
                panic!("Authorization header is not the Bearer form with the expected token")
            }
        }
    }

    /// The text value of one multipart form field (a part without a file
    /// name), e.g. the Strava `external_id`, `data_type` or `name` fields.
    pub fn form_field(&self, name: &str) -> Option<String> {
        self.part(name)
            .map(|part| String::from_utf8_lossy(&part.bytes).into_owned())
    }

    /// Assert that the query carries `external_id=statsbiker:<ride id>`.
    pub fn assert_external_id(&self, ride_id: &str) {
        let expected = format!("statsbiker:{ride_id}");
        match self.external_id() {
            Some(actual) if actual == expected => {}
            Some(actual) => {
                panic!("external_id query parameter is {actual:?}, expected {expected:?}")
            }
            None => {
                panic!("request carries no external_id query parameter (expected {expected:?})")
            }
        }
    }

    /// Assert that the multipart `file` part carries exactly these bytes (the
    /// ride's FIT export).
    pub fn assert_file_part(&self, expected: &[u8]) {
        let Some(part) = self.file_part() else {
            panic!(
                "request carries no multipart part named `file` (parts: {:?})",
                self.part_names()
            );
        };
        assert!(
            part.bytes == expected,
            "the `file` part carries {} bytes, expected {} bytes (the content differs)",
            part.bytes.len(),
            expected.len()
        );
    }

    /// Assert that the `Authorization` header is HTTP Basic auth for the
    /// `API_KEY` user with this dummy key. The failure message never prints
    /// the header value or the key.
    pub fn assert_basic_auth(&self, api_key: &str) {
        match self.authorization() {
            None => panic!("request carries no Authorization header"),
            Some(_) if self.has_basic_auth(api_key) => {}
            Some(_) => panic!(
                "Authorization header is not HTTP Basic auth for user API_KEY with the expected key"
            ),
        }
    }

    fn redacted_headers(&self) -> Vec<(String, String)> {
        self.headers
            .iter()
            .map(|(name, value)| {
                if is_sensitive_header(name) {
                    (name.clone(), REDACTED.to_string())
                } else {
                    (name.clone(), value.clone())
                }
            })
            .collect()
    }
}

impl fmt::Debug for CapturedRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapturedRequest")
            .field("method", &self.method)
            .field("path", &self.path)
            .field("query", &self.query)
            .field("headers", &self.redacted_headers())
            .field("parts", &self.parts)
            .field("body_len", &self.body.len())
            .finish()
    }
}

impl fmt::Display for CapturedRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.method, self.path)?;
        if !self.query.is_empty() {
            write!(f, "?{}", self.query)?;
        }
        for (name, value) in &self.headers {
            if is_sensitive_header(name) {
                write!(f, " [{name}: {REDACTED}]")?;
            } else {
                write!(f, " [{name}: {value}]")?;
            }
        }
        Ok(())
    }
}

fn is_sensitive_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("authorization")
        || name.eq_ignore_ascii_case("proxy-authorization")
        || name.eq_ignore_ascii_case("cookie")
}

/// One multipart part of a captured request.
#[derive(Clone, PartialEq, Eq)]
pub struct CapturedPart {
    /// The form-field name (`name="…"`) of the `Content-Disposition` header.
    pub name: String,
    /// The file name (`filename="…"`), when the part is a file part.
    pub filename: Option<String>,
    /// The part's `Content-Type`, when it carried one.
    pub content_type: Option<String>,
    /// The part's content bytes.
    pub bytes: Vec<u8>,
}

impl fmt::Debug for CapturedPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapturedPart")
            .field("name", &self.name)
            .field("filename", &self.filename)
            .field("content_type", &self.content_type)
            .field("bytes_len", &self.bytes.len())
            .finish()
    }
}

fn write_response(stream: &mut TcpStream, answer: &FakeAnswer) {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\n",
        answer.status,
        reason_phrase(answer.status)
    );
    let mut has_content_type = false;
    for (name, value) in &answer.headers {
        if name.eq_ignore_ascii_case("content-type") {
            has_content_type = true;
        }
        if name.eq_ignore_ascii_case("content-length") || name.eq_ignore_ascii_case("connection") {
            continue;
        }
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if !has_content_type && !answer.body.is_empty() {
        head.push_str("Content-Type: application/json\r\n");
    }
    head.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        answer.body.len()
    ));
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&answer.body);
    let _ = stream.flush();
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

fn read_request(stream: &mut TcpStream) -> Option<CapturedRequest> {
    let mut buffer: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(position) = find(&buffer, b"\r\n\r\n") {
            break position;
        }
        if buffer.len() > MAX_HEADER_BYTES {
            return None;
        }
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let mut body = buffer[header_end + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let request_line = lines.next()?;
    let mut request_parts = request_line.split(' ');
    let method = request_parts.next()?.to_string();
    let target = request_parts.next()?.to_string();
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines {
        let (name, value) = line.split_once(':')?;
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
    }
    let content_length = headers
        .iter()
        .find(|(name, _)| name == "content-length")
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or(0);
    let chunked = headers.iter().any(|(name, value)| {
        name == "transfer-encoding" && value.to_ascii_lowercase().contains("chunked")
    });
    if chunked {
        body = read_chunked_body(stream, body)?;
    } else {
        while body.len() < content_length {
            let read = stream.read(&mut chunk).ok()?;
            if read == 0 {
                return None;
            }
            body.extend_from_slice(&chunk[..read]);
        }
        body.truncate(content_length);
    }
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path.to_string(), query.to_string()),
        None => (target, String::new()),
    };
    let parts = multipart_parts(&headers, &body);
    Some(CapturedRequest {
        method,
        path,
        query,
        headers,
        parts,
        body,
    })
}

fn read_chunked_body(stream: &mut TcpStream, mut raw: Vec<u8>) -> Option<Vec<u8>> {
    let mut decoded = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut position = 0usize;
    loop {
        // Wait for the complete chunk-size line.
        let line_end = loop {
            if let Some(offset) = find(&raw[position..], b"\r\n") {
                break offset;
            }
            let read = stream.read(&mut chunk).ok()?;
            if read == 0 {
                return None;
            }
            raw.extend_from_slice(&chunk[..read]);
        };
        let line = String::from_utf8_lossy(&raw[position..position + line_end]).into_owned();
        let size_text = line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16).ok()?;
        if size == 0 {
            return Some(decoded);
        }
        let data_start = position + line_end + 2;
        // Wait for the chunk's data and its trailing CRLF.
        while raw.len() < data_start + size + 2 {
            let read = stream.read(&mut chunk).ok()?;
            if read == 0 {
                return None;
            }
            raw.extend_from_slice(&chunk[..read]);
        }
        decoded.extend_from_slice(&raw[data_start..data_start + size]);
        position = data_start + size + 2;
    }
}

fn multipart_parts(headers: &[(String, String)], body: &[u8]) -> Vec<CapturedPart> {
    let Some(content_type) = headers
        .iter()
        .find(|(name, _)| name == "content-type")
        .map(|(_, value)| value.as_str())
    else {
        return Vec::new();
    };
    if !content_type
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("multipart/")
    {
        return Vec::new();
    }
    let Some(boundary) = content_type.split(';').skip(1).find_map(|parameter| {
        let (name, value) = parameter.split_once('=')?;
        if !name.trim().eq_ignore_ascii_case("boundary") {
            return None;
        }
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|inner| inner.strip_suffix('"'))
            .unwrap_or(value);
        (!value.is_empty()).then(|| value.to_string())
    }) else {
        return Vec::new();
    };
    let delimiter = format!("--{boundary}");
    let delimiter = delimiter.as_bytes();
    let mut parts = Vec::new();
    let mut cursor = 0usize;
    while let Some(offset) = find(&body[cursor..], delimiter) {
        let after = cursor + offset + delimiter.len();
        if body[after..].starts_with(b"--") {
            break;
        }
        let part_start = if body[after..].starts_with(b"\r\n") {
            after + 2
        } else {
            after
        };
        let mut marker = Vec::with_capacity(delimiter.len() + 2);
        marker.extend_from_slice(b"\r\n");
        marker.extend_from_slice(delimiter);
        let Some(part_len) = find(&body[part_start..], &marker) else {
            break;
        };
        let part_bytes = &body[part_start..part_start + part_len];
        if let Some(part) = parse_part(part_bytes) {
            parts.push(part);
        }
        cursor = part_start + part_len + 2;
    }
    parts
}

fn parse_part(part: &[u8]) -> Option<CapturedPart> {
    let header_end = find(part, b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&part[..header_end]).into_owned();
    let content = &part[header_end + 4..];
    let mut name = String::new();
    let mut filename = None;
    let mut content_type = None;
    for line in head.split("\r\n") {
        let Some((header_name, value)) = line.split_once(':') else {
            continue;
        };
        let header_name = header_name.trim();
        let value = value.trim();
        if header_name.eq_ignore_ascii_case("content-disposition") {
            if let Some(found) = disposition_param(value, "name") {
                name = found;
            }
            filename = disposition_param(value, "filename");
        } else if header_name.eq_ignore_ascii_case("content-type") {
            content_type = Some(value.to_string());
        }
    }
    Some(CapturedPart {
        name,
        filename,
        content_type,
        bytes: content.to_vec(),
    })
}

fn disposition_param(value: &str, key: &str) -> Option<String> {
    for segment in value.split(';') {
        let Some((name, raw)) = segment.split_once('=') else {
            continue;
        };
        if !name.trim().eq_ignore_ascii_case(key) {
            continue;
        }
        let raw = raw.trim();
        let raw = raw
            .strip_prefix('"')
            .and_then(|inner| inner.strip_suffix('"'))
            .unwrap_or(raw);
        return Some(raw.to_string());
    }
    None
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn percent_decode(text: &str) -> String {
    let input = text.as_bytes();
    let mut output = Vec::with_capacity(input.len());
    let mut index = 0usize;
    while index < input.len() {
        match input[index] {
            b'+' => {
                output.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < input.len() => {
                let hex = std::str::from_utf8(&input[index + 1..index + 3])
                    .ok()
                    .and_then(|pair| u8::from_str_radix(pair, 16).ok());
                match hex {
                    Some(byte) => {
                        output.push(byte);
                        index += 3;
                    }
                    None => {
                        output.push(input[index]);
                        index += 1;
                    }
                }
            }
            byte => {
                output.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&output).into_owned()
}

fn base64_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        output.push(ALPHABET[(first >> 2) as usize] as char);
        output.push(ALPHABET[(((first & 0x03) << 4) | (second >> 4)) as usize] as char);
        if chunk.len() > 1 {
            output.push(ALPHABET[(((second & 0x0f) << 2) | (third >> 6)) as usize] as char);
        } else {
            output.push('=');
        }
        if chunk.len() > 2 {
            output.push(ALPHABET[(third & 0x3f) as usize] as char);
        } else {
            output.push('=');
        }
    }
    output
}

pub(crate) fn json_string(value: &str) -> String {
    let mut output = String::with_capacity(value.len() + 2);
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            control if (control as u32) < 0x20 => {
                output.push_str(&format!("\\u{:04x}", control as u32));
            }
            plain => output.push(plain),
        }
    }
    output.push('"');
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic;
    use std::time::Instant;

    /// The obvious dummy key of §2.3 item 12 — never a real credential.
    const TEST_API_KEY: &str = "test-key-not-real";
    /// base64("API_KEY:test-key-not-real"), computed outside this module so
    /// the tests pin the encoder against an independent reference.
    const TEST_API_KEY_BASIC: &str = "Basic QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA==";
    const BOUNDARY: &str = "----statsbiker-test-boundary";

    struct RawResponse {
        status: u16,
        headers: Vec<(String, String)>,
        body: String,
    }

    impl RawResponse {
        fn header(&self, name: &str) -> Option<&str> {
            self.headers
                .iter()
                .find(|(header, _)| header.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.as_str())
        }
    }

    fn parse_response(raw: &[u8]) -> RawResponse {
        let head_end = find(raw, b"\r\n\r\n").expect("response carries a header block");
        let head = String::from_utf8_lossy(&raw[..head_end]).into_owned();
        let body = String::from_utf8_lossy(&raw[head_end + 4..]).into_owned();
        let mut lines = head.split("\r\n");
        let status_line = lines.next().expect("status line");
        let status = status_line
            .split(' ')
            .nth(1)
            .and_then(|code| code.parse::<u16>().ok())
            .expect("status code");
        let headers = lines
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_string()))
            .collect();
        RawResponse {
            status,
            headers,
            body,
        }
    }

    fn send_raw(address: SocketAddr, request: &[u8]) -> RawResponse {
        let mut stream = TcpStream::connect(address).expect("connect to the fake server");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("set read timeout");
        stream.write_all(request).expect("write the request");
        let mut response = Vec::new();
        stream.read_to_end(&mut response).expect("read the answer");
        parse_response(&response)
    }

    fn build_request(method: &str, target: &str, headers: &[(&str, &str)], body: &[u8]) -> Vec<u8> {
        let mut request = Vec::new();
        request.extend_from_slice(
            format!("{method} {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n").as_bytes(),
        );
        for (name, value) in headers {
            request.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }
        request.extend_from_slice(
            format!(
                "Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .as_bytes(),
        );
        request.extend_from_slice(body);
        request
    }

    fn multipart_file_body(boundary: &str, fit_bytes: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"ride.fit\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(fit_bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        body
    }

    fn upload_body(ride_id: &str, fit_bytes: &[u8]) -> (String, String, Vec<u8>) {
        let target = format!(
            "/api/v1/athlete/0/activities?external_id=statsbiker%3A{ride_id}&name=Sweet+spot"
        );
        let content_type = format!("multipart/form-data; boundary={BOUNDARY}");
        (
            target,
            content_type,
            multipart_file_body(BOUNDARY, fit_bytes),
        )
    }

    fn send_upload(address: SocketAddr, ride_id: &str, fit_bytes: &[u8]) -> RawResponse {
        let (target, content_type, body) = upload_body(ride_id, fit_bytes);
        let request = build_request(
            "POST",
            &target,
            &[
                ("Authorization", TEST_API_KEY_BASIC),
                ("Content-Type", content_type.as_str()),
            ],
            &body,
        );
        send_raw(address, &request)
    }

    #[test]
    fn server_starts_on_a_free_loopback_port_and_stops_cleanly() {
        let server = FakeIntervalsServer::start();
        assert!(server.address().ip().is_loopback());
        assert_ne!(server.port(), 0);
        assert_eq!(
            server.base_url(),
            format!("http://127.0.0.1:{}", server.port())
        );
        let debug = format!("{server:?}");
        assert!(debug.contains("FakeIntervalsServer"), "{debug}");
        let address = server.address();
        server.stop();
        let refused = TcpStream::connect(address);
        assert!(
            refused.is_err(),
            "the loopback port is released after stop: {refused:?}"
        );
    }

    #[test]
    fn answers_one_scripted_upload_and_captures_the_request() {
        let server = FakeIntervalsServer::start();
        server.script_upload_created("i55751783");
        let fit = b"FIT-BYTES-of-ride-1";
        let response = send_upload(server.address(), "ride-1", fit);

        let created = upload_created_body("i55751783");
        let created_len = created.len().to_string();
        assert_eq!(response.status, 201);
        assert_eq!(response.header("content-type"), Some("application/json"));
        assert_eq!(
            response.header("content-length"),
            Some(created_len.as_str())
        );
        assert_eq!(response.body, created);
        assert!(response.body.contains(r#""id":"i55751783""#));
        assert!(
            response
                .body
                .contains(r#""activities":[{"icu_athlete_id":"i100001","id":"i55751783"}]"#),
            "{}",
            response.body
        );

        assert_eq!(server.request_count(), 1);
        assert_eq!(server.answers_remaining(), 0);
        let request = server.last_request().expect("the request was captured");
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/api/v1/athlete/0/activities");
        assert_eq!(request.query_param("name").as_deref(), Some("Sweet spot"));
        request.assert_external_id("ride-1");
        request.assert_file_part(fit);
        request.assert_basic_auth(TEST_API_KEY);
        assert_eq!(request.part_names(), vec!["file"]);
        let part = request.file_part().expect("the file part");
        assert_eq!(part.filename.as_deref(), Some("ride.fit"));
        assert_eq!(
            part.content_type.as_deref(),
            Some("application/octet-stream")
        );
        assert_eq!(request.file_bytes(), Some(fit.as_slice()));
        let expected_type = format!("multipart/form-data; boundary={BOUNDARY}");
        assert_eq!(request.header("content-type"), Some(expected_type.as_str()));
        assert!(request.authorization().is_some());
    }

    #[test]
    fn answers_the_scripted_queue_in_order_one_answer_per_request() {
        let server = FakeIntervalsServer::start();
        server.script_upload_created("i55751783");
        server.script_already_exists("i55751783");
        let fit = b"FIT-BYTES-of-ride-1";

        let first = send_upload(server.address(), "ride-1", fit);
        assert_eq!(first.status, 201);
        assert_eq!(first.body, upload_created_body("i55751783"));

        let second = send_upload(server.address(), "ride-1", fit);
        assert_eq!(second.status, 200);
        assert_eq!(second.body, upload_already_exists_body("i55751783"));
        assert!(second.body.contains(r#""activities":[]"#));
        assert!(
            second.body.contains(r#""id":"i55751783""#),
            "the all-dups body names the existing remote activity: {}",
            second.body
        );

        assert_eq!(server.request_count(), 2);
        assert_eq!(server.answers_remaining(), 0);
        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[0].external_id().as_deref(),
            Some("statsbiker:ride-1")
        );
        assert_eq!(
            requests[1].external_id().as_deref(),
            Some("statsbiker:ride-1")
        );
    }

    #[test]
    fn the_captured_authorization_is_exposed_but_redacted_in_debug_and_display() {
        let server = FakeIntervalsServer::start();
        server.script_upload_created("i1");
        send_upload(server.address(), "ride-9", b"FIT");
        let request = server.last_request().expect("captured");

        let raw = request
            .authorization()
            .expect("the test may read the header");
        assert!(raw.starts_with("Basic "), "raw header is Basic: {raw}");
        let encoded = raw.strip_prefix("Basic ").expect("Basic scheme");
        let debug = format!("{request:?}");
        let display = request.to_string();
        for text in [&debug, &display] {
            assert!(
                !text.contains(TEST_API_KEY),
                "the key must never be printed: {text}"
            );
            assert!(
                !text.contains(encoded),
                "the encoded credentials must never be printed: {text}"
            );
            assert!(text.contains(REDACTED), "redaction marker missing: {text}");
        }
        assert!(debug.contains("CapturedRequest"), "{debug}");
        assert!(
            display.starts_with("POST /api/v1/athlete/0/activities?"),
            "{display}"
        );
    }

    #[test]
    fn a_failed_basic_auth_check_never_prints_the_header_or_the_key() {
        let server = FakeIntervalsServer::start();
        server.script_upload_created("i1");
        send_upload(server.address(), "ride-7", b"FIT");
        let request = server.last_request().expect("captured");

        assert!(request.has_basic_auth(TEST_API_KEY));
        assert!(!request.has_basic_auth("another-dummy-key"));
        let failure = panic::catch_unwind(|| request.assert_basic_auth("another-dummy-key"))
            .expect_err("a wrong key must fail the assertion");
        let message = failure
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                failure
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_string())
            })
            .unwrap_or_default();
        assert!(message.contains("Authorization"), "{message}");
        assert!(!message.contains(TEST_API_KEY), "{message}");
        assert!(
            !message.contains("QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA"),
            "{message}"
        );
    }

    #[test]
    fn scripted_timeout_holds_the_connection_and_is_reproducible_under_two_seconds() {
        let server = FakeIntervalsServer::start();
        server.script_timeout();
        let (target, content_type, body) = upload_body("ride-1", b"FIT");
        let request = build_request(
            "POST",
            &target,
            &[
                ("Authorization", TEST_API_KEY_BASIC),
                ("Content-Type", content_type.as_str()),
            ],
            &body,
        );
        let mut stream = TcpStream::connect(server.address()).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_millis(250)))
            .expect("short client read timeout");
        stream.write_all(&request).expect("write the request");
        let started = Instant::now();
        let mut probe = [0u8; 64];
        let error = loop {
            match stream.read(&mut probe) {
                Ok(0) => panic!("the server closed the connection instead of holding it"),
                Ok(_) => {}
                Err(error) => break error,
            }
        };
        let elapsed = started.elapsed();
        assert!(
            matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ),
            "the client read timeout fires: {error:?}"
        );
        assert!(
            elapsed < Duration::from_secs(2),
            "the timeout scenario stays under 2 s: {elapsed:?}"
        );
        assert_eq!(
            server.request_count(),
            1,
            "the hanging request was captured"
        );
        let captured = server.last_request().expect("captured");
        captured.assert_external_id("ride-1");
        captured.assert_file_part(b"FIT");
        // Stopping the server while the client is still waiting releases the
        // held connection and joins the connection thread.
        server.stop();
        drop(stream);
    }

    #[test]
    fn scripted_connection_refusal_refuses_the_next_connection() {
        let mut server = FakeIntervalsServer::start();
        let address = server.address();
        server.refuse_connections();
        let error = TcpStream::connect(address).expect_err("the port refuses connections");
        assert_eq!(error.kind(), io::ErrorKind::ConnectionRefused, "{error:?}");
        // Refusing again is a no-op: the accept thread is already joined.
        server.refuse_connections();
        assert_eq!(server.request_count(), 0);
    }

    #[test]
    fn connection_count_counts_accepted_sockets_requests_or_bare_and_never_a_refused_one() {
        let mut server = FakeIntervalsServer::start();
        assert_eq!(server.connection_count(), 0, "nothing connected yet");

        // One scripted request: one accepted socket and one captured request.
        server.script_status(200);
        let response = send_upload(server.address(), "ride-1", b"FIT");
        assert_eq!(response.status, 200);
        assert_eq!(server.request_count(), 1);
        assert_eq!(server.connection_count(), 1, "the request's own socket");

        // A bare connection that sends nothing is still a connection (the
        // socket-level proof, BE-75) while no request is captured for it.
        let stream = TcpStream::connect(server.address()).expect("connect");
        drop(stream);
        let deadline = Instant::now() + Duration::from_secs(2);
        while server.connection_count() < 2 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(server.connection_count(), 2);
        assert_eq!(
            server.request_count(),
            1,
            "the empty socket captured no request"
        );

        // A refused connection never reaches the accept loop: the count stays.
        let address = server.address();
        server.refuse_connections();
        let error = TcpStream::connect(address).expect_err("the port refuses connections");
        assert_eq!(error.kind(), io::ErrorKind::ConnectionRefused, "{error:?}");
        assert_eq!(server.connection_count(), 2);
        assert_eq!(server.request_count(), 1);
    }

    #[test]
    fn retry_after_is_scripted_as_seconds_and_as_an_http_date() {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::retry_after_seconds(120));
        server.script(FakeAnswer::retry_after_http_date(
            "Wed, 21 Oct 2015 07:28:00 GMT",
        ));

        let first = send_upload(server.address(), "ride-1", b"FIT");
        assert_eq!(first.status, 429);
        assert_eq!(first.header("retry-after"), Some("120"));
        assert_eq!(first.body, RATE_LIMITED_BODY);

        let second = send_upload(server.address(), "ride-2", b"FIT");
        assert_eq!(second.status, 429);
        assert_eq!(
            second.header("retry-after"),
            Some("Wed, 21 Oct 2015 07:28:00 GMT")
        );
    }

    #[test]
    fn an_unscripted_request_is_answered_with_a_loud_500() {
        let server = FakeIntervalsServer::start();
        let response = send_upload(server.address(), "ride-1", b"FIT");
        assert_eq!(response.status, 500);
        assert_eq!(response.body, UNSCRIPTED_BODY);
        assert_eq!(server.request_count(), 1);
    }

    #[test]
    fn status_only_answers_carry_no_body_and_every_common_status_has_a_reason() {
        let server = FakeIntervalsServer::start();
        server.script_status(422);
        let response = send_upload(server.address(), "ride-1", b"FIT");
        assert_eq!(response.status, 422);
        assert_eq!(response.header("content-length"), Some("0"));
        assert_eq!(response.body, "");
        assert_eq!(reason_phrase(200), "OK");
        assert_eq!(reason_phrase(201), "Created");
        assert_eq!(reason_phrase(400), "Bad Request");
        assert_eq!(reason_phrase(401), "Unauthorized");
        assert_eq!(reason_phrase(403), "Forbidden");
        assert_eq!(reason_phrase(404), "Not Found");
        assert_eq!(reason_phrase(422), "Unprocessable Entity");
        assert_eq!(reason_phrase(429), "Too Many Requests");
        assert_eq!(reason_phrase(500), "Internal Server Error");
        assert_eq!(reason_phrase(503), "Service Unavailable");
        assert_eq!(reason_phrase(418), "Status");
    }

    #[test]
    fn a_custom_header_replaces_one_of_the_same_name() {
        let server = FakeIntervalsServer::start();
        server.script(
            FakeAnswer::new(400, r#"{"message":"bad"}"#)
                .with_header("Content-Type", "text/plain")
                .with_header("content-type", "application/problem+json")
                .with_header("Content-Length", "999")
                .with_header("Connection", "keep-alive"),
        );
        let response = send_upload(server.address(), "ride-1", b"FIT");
        assert_eq!(response.status, 400);
        assert_eq!(
            response.header("content-type"),
            Some("application/problem+json")
        );
        // The framing headers are the server's own, never the scripted ones.
        assert_eq!(response.header("content-length"), Some("17"));
        assert_eq!(response.header("connection"), Some("close"));
        assert_eq!(response.body, r#"{"message":"bad"}"#);
    }

    #[test]
    fn captures_every_multipart_part_name_and_the_file_bytes() {
        let server = FakeIntervalsServer::start();
        server.script_upload_created("i1");
        let fit = b"\x0e\x10\x00\x06FIT";
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"ride.fit\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(fit);
        body.extend_from_slice(
            format!(
                "\r\n--{BOUNDARY}\r\nContent-Disposition: form-data; name=note\r\nX-Odd\r\n\r\nhello\r\n--{BOUNDARY}--\r\n"
            )
            .as_bytes(),
        );
        let target = "/api/v1/athlete/0/activities?external_id=statsbiker%3Aride-2";
        let content_type = format!("multipart/form-data; boundary=\"{BOUNDARY}\"");
        let request = build_request(
            "POST",
            target,
            &[("Content-Type", content_type.as_str())],
            &body,
        );
        let response = send_raw(server.address(), &request);
        assert_eq!(response.status, 201);
        let captured = server.last_request().expect("captured");
        assert_eq!(captured.part_names(), vec!["file", "note"]);
        captured.assert_external_id("ride-2");
        captured.assert_file_part(fit);
        let note = captured.part("note").expect("the note part");
        assert_eq!(note.bytes, b"hello");
        assert_eq!(note.filename, None);
        assert_eq!(note.content_type, None);
        let debug = format!("{captured:?}");
        assert!(debug.contains("bytes_len"), "{debug}");
        assert!(!debug.contains("FIT"), "{debug}");
    }

    #[test]
    fn a_request_without_a_multipart_body_captures_no_parts() {
        let server = FakeIntervalsServer::start();
        server.script_status(204);
        let request = build_request(
            "GET",
            "/api/v1/athlete/0/activities?oldest=2026-12-01",
            &[("Content-Type", "application/json")],
            b"{}",
        );
        let response = send_raw(server.address(), &request);
        assert_eq!(response.status, 204);
        let captured = server.last_request().expect("captured");
        assert_eq!(captured.method, "GET");
        assert_eq!(captured.parts(), &[]);
        assert_eq!(
            captured.query_param("oldest").as_deref(),
            Some("2026-12-01")
        );
        assert_eq!(captured.query_param("missing"), None);
        assert_eq!(captured.header("content-type"), Some("application/json"));
        assert_eq!(captured.authorization(), None);
        assert!(!captured.has_basic_auth(TEST_API_KEY));
    }

    #[test]
    fn a_chunked_request_body_reassembled_across_writes_is_decoded_before_capture() {
        let server = FakeIntervalsServer::start();
        server.script_upload_created("i1");
        let fit = b"FIT-BYTES-chunked-ride-3";
        let (target, content_type, body) = upload_body("ride-3", fit);
        let mut stream = TcpStream::connect(server.address()).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        stream
            .write_all(
                format!(
                    "POST {target} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: {content_type}\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
                )
                .as_bytes(),
            )
            .expect("write the head");
        stream.flush().expect("flush the head");
        let (first, rest) = body.split_at(5);
        let pieces: [Vec<u8>; 7] = [
            format!("{:x}", first.len()).into_bytes(), // size line without its CRLF
            b"\r\n".to_vec(),
            first.to_vec(), // chunk data without its CRLF
            b"\r\n".to_vec(),
            format!("{:x}\r\n", rest.len()).into_bytes(),
            rest.to_vec(),
            b"\r\n0\r\n\r\n".to_vec(),
        ];
        for piece in pieces {
            stream.write_all(&piece).expect("write a chunk piece");
            stream.flush().expect("flush a chunk piece");
            thread::sleep(Duration::from_millis(15));
        }
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).expect("read the answer");
        let response = parse_response(&raw);
        assert_eq!(response.status, 201);
        let captured = server.last_request().expect("captured");
        captured.assert_file_part(fit);
        assert_eq!(captured.body(), body.as_slice());
    }

    #[test]
    fn a_body_arriving_after_the_headers_is_read_to_the_content_length() {
        let server = FakeIntervalsServer::start();
        server.script_upload_created("i1");
        let fit = b"FIT-split-write";
        let (target, content_type, body) = upload_body("ride-1", fit);
        let head = format!(
            "POST {target} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let mut stream = TcpStream::connect(server.address()).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        stream.write_all(head.as_bytes()).expect("write the head");
        stream.flush().expect("flush the head");
        thread::sleep(Duration::from_millis(30));
        stream.write_all(&body).expect("write the body");
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).expect("read the answer");
        let response = parse_response(&raw);
        assert_eq!(response.status, 201);
        let captured = server.last_request().expect("captured");
        captured.assert_file_part(fit);
        assert_eq!(captured.body(), body.as_slice());
    }

    #[test]
    fn a_multipart_request_needs_a_boundary_and_a_closing_marker_for_its_parts() {
        let server = FakeIntervalsServer::start();
        server.script_status(200);
        let request = build_request(
            "POST",
            "/api/v1/athlete/0/activities",
            &[("Content-Type", "multipart/form-data; charset=utf-8")],
            b"no boundary parameter",
        );
        assert_eq!(send_raw(server.address(), &request).status, 200);
        assert!(server.last_request().expect("captured").parts().is_empty());

        server.script_status(200);
        let truncated =
            format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"\r\n\r\nFIT");
        let content_type = format!("multipart/form-data; charset=utf-8; boundary={BOUNDARY}");
        let request = build_request(
            "POST",
            "/api/v1/athlete/0/activities",
            &[("Content-Type", content_type.as_str())],
            truncated.as_bytes(),
        );
        assert_eq!(send_raw(server.address(), &request).status, 200);
        assert!(server.last_request().expect("captured").parts().is_empty());
    }

    #[test]
    fn an_oversized_header_block_is_refused_without_capture() {
        let server = FakeIntervalsServer::start();
        let mut stream = TcpStream::connect(server.address()).expect("connect");
        let pad = vec![b'a'; 1024];
        for _ in 0..70 {
            let _ = stream.write_all(b"X-Pad: ");
            let _ = stream.write_all(&pad);
            let _ = stream.write_all(b"\r\n");
        }
        let _ = stream.shutdown(Shutdown::Write);
        let mut ignored = Vec::new();
        let _ = stream.read_to_end(&mut ignored);
        server.script_status(200);
        let response = send_upload(server.address(), "ride-1", b"FIT");
        assert_eq!(response.status, 200);
        assert_eq!(
            server.request_count(),
            1,
            "only the complete request was captured"
        );
    }

    #[test]
    fn a_request_without_a_query_displays_without_a_question_mark() {
        let server = FakeIntervalsServer::start();
        server.script_status(200);
        let request = build_request("GET", "/api/v1/athlete/0", &[], b"");
        assert_eq!(send_raw(server.address(), &request).status, 200);
        let captured = server.last_request().expect("captured");
        assert_eq!(captured.query, "");
        let display = captured.to_string();
        assert!(display.starts_with("GET /api/v1/athlete/0 ["), "{display}");
        assert!(!display.contains('?'), "{display}");
    }

    fn panic_message(body: impl FnOnce()) -> String {
        let failure = panic::catch_unwind(panic::AssertUnwindSafe(body))
            .expect_err("the assertion must fail");
        failure
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                failure
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_string())
            })
            .unwrap_or_default()
    }

    #[test]
    fn assertion_helpers_report_failures_without_leaking_a_header() {
        let server = FakeIntervalsServer::start();
        server.script_status(204);
        let request = build_request(
            "GET",
            "/api/v1/athlete/0/activities?external_id=statsbiker%3Aride-1",
            &[],
            b"",
        );
        assert_eq!(send_raw(server.address(), &request).status, 204);
        let captured = server.last_request().expect("captured");

        let missing_auth = panic_message(|| captured.assert_basic_auth(TEST_API_KEY));
        assert!(
            missing_auth.contains("no Authorization header"),
            "{missing_auth}"
        );

        let missing_file = panic_message(|| captured.assert_file_part(b"FIT"));
        assert!(
            missing_file.contains("no multipart part named `file`"),
            "{missing_file}"
        );
        assert!(missing_file.contains("parts: []"), "{missing_file}");

        let wrong_external = panic_message(|| captured.assert_external_id("ride-2"));
        assert!(
            wrong_external.contains("statsbiker:ride-1"),
            "{wrong_external}"
        );
        assert!(
            wrong_external.contains("statsbiker:ride-2"),
            "{wrong_external}"
        );

        server.script_status(204);
        let request = build_request("GET", "/api/v1/athlete/0/activities", &[], b"");
        assert_eq!(send_raw(server.address(), &request).status, 204);
        let captured = server.last_request().expect("captured");
        let no_external = panic_message(|| captured.assert_external_id("ride-2"));
        assert!(no_external.contains("no external_id"), "{no_external}");
        assert!(!no_external.contains(TEST_API_KEY), "{no_external}");
    }

    #[test]
    fn query_parameters_are_percent_decoded_and_a_bare_flag_is_empty() {
        assert_eq!(percent_decode("statsbiker%3Aride%2D1"), "statsbiker:ride-1");
        assert_eq!(percent_decode("Sweet+spot"), "Sweet spot");
        assert_eq!(percent_decode("100%zz"), "100%zz");
        assert_eq!(percent_decode("trailing%2"), "trailing%2");
        assert_eq!(percent_decode("plain"), "plain");

        let server = FakeIntervalsServer::start();
        server.script_status(204);
        let request = build_request(
            "GET",
            "/api/v1/athlete/0/activities?flag&name=Intervals+A%20B",
            &[],
            b"",
        );
        let response = send_raw(server.address(), &request);
        assert_eq!(response.status, 204);
        let captured = server.last_request().expect("captured");
        assert_eq!(captured.query_param("flag").as_deref(), Some(""));
        assert_eq!(
            captured.query_param("name").as_deref(),
            Some("Intervals A B")
        );
        assert_eq!(captured.external_id(), None);
    }

    #[test]
    fn a_connection_that_closes_before_sending_a_request_is_ignored() {
        let server = FakeIntervalsServer::start();
        let stream = TcpStream::connect(server.address()).expect("connect");
        drop(stream);
        // A second, complete request proves the accept loop survived the
        // empty connection and nothing was captured for the first one.
        server.script_status(200);
        let response = send_upload(server.address(), "ride-1", b"FIT");
        assert_eq!(response.status, 200);
        assert_eq!(server.request_count(), 1);
        assert_eq!(
            server.last_request().expect("captured").path,
            "/api/v1/athlete/0/activities"
        );
    }

    #[test]
    fn a_truncated_request_does_not_panic_the_server() {
        let server = FakeIntervalsServer::start();
        let mut stream = TcpStream::connect(server.address()).expect("connect");
        stream
            .write_all(
                b"POST /api/v1/athlete/0/activities HTTP/1.1\r\nContent-Length: 50\r\n\r\nshort",
            )
            .expect("write a truncated body");
        stream.shutdown(Shutdown::Write).expect("half close");
        let mut ignored = Vec::new();
        let _ = stream.read_to_end(&mut ignored);
        server.script_status(200);
        let response = send_upload(server.address(), "ride-1", b"FIT");
        assert_eq!(response.status, 200);
        assert_eq!(server.request_count(), 1);
    }

    #[test]
    fn the_byte_finder_handles_edges() {
        assert_eq!(find(b"abc", b"b"), Some(1));
        assert_eq!(find(b"abc", b"abcd"), None);
        assert_eq!(find(b"abc", b""), None);
    }

    #[test]
    fn base64_encoder_matches_reference_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(
            base64_encode(format!("API_KEY:{TEST_API_KEY}").as_bytes()),
            TEST_API_KEY_BASIC
                .strip_prefix("Basic ")
                .expect("the constant carries the scheme")
        );
    }

    #[test]
    fn upload_response_bodies_escape_json_and_keep_the_documented_shape() {
        assert_eq!(
            upload_created_body("i55751783"),
            r#"{"icu_athlete_id":"i100001","id":"i55751783","activities":[{"icu_athlete_id":"i100001","id":"i55751783"}]}"#
        );
        assert_eq!(
            upload_already_exists_body("i55751783"),
            r#"{"icu_athlete_id":"i100001","id":"i55751783","activities":[]}"#
        );
        assert_eq!(json_string(r#"a"b\c"#), r#""a\"b\\c""#);
        assert_eq!(json_string("a\nb\rc\td"), r#""a\nb\rc\td""#);
        assert_eq!(json_string("a\u{1}b"), r#""a\u0001b""#);
    }
}

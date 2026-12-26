//! The Intervals.icu structured-workout read (SYNC-17, BE-86, order 52).
//!
//! **The documented endpoints** (§8.10, read on 2026-12-26 from the
//! Intervals.icu guide *Downloading planned workouts from the API*
//! (`forum.intervals.icu/t/downloading-planned-workouts-from-the-api/93737`,
//! 13 March 2025) and the *API access to Intervals.icu* thread
//! (`forum.intervals.icu/t/api-access-to-intervals-icu/609`), whose
//! `WorkoutDoc`/`Step`/`Value` classes are the wire shape of the `workout_doc`
//! field):
//!
//! * `GET {base}/api/v1/athlete/0/events?oldest=<yyyy-MM-dd>&newest=<yyyy-MM-dd>&category=WORKOUT`
//!   — the calendar's planned-workout events. `oldest`/`newest` are required
//!   (local dates, no timezone); `category=WORKOUT` restricts the answer to
//!   planned workouts. Athlete id `0` is the athlete the key belongs to (the
//!   same id the upload path uses, D-V4-6). **`resolve` is not sent**: the
//!   documented `resolve=true` converts power into watts, and this import
//!   wants the source's own targets — `% FTP` stays `% FTP`.
//! * Each event carries `id` (the source workout id), `name`, `category` and
//!   the structured `workout_doc`: `{ "steps": [ Step… ], "duration": … }` with
//!   `Step { text, duration, distance, until_lap_press, reps, warmup, cooldown,
//!   intensity, steps, ramp, freeride, maxeffort, power, hr, pace, cadence }`
//!   and `Value { value, start, end, units, target }`.
//! * **Read-only.** One `GET`, nothing else: the import never creates, updates
//!   or deletes an event at the destination (§8.10: "the client issues only
//!   `GET`").
//!
//! **The credential** crosses only as a [`sb_ports::Secret`] and travels as
//! HTTP Basic `API_KEY:<key>` (D-V4-6); the `Authorization` value, the
//! `API_KEY:<key>` pair, the base64 credentials and the raw key are stripped
//! from every `error_text` before it leaves this module (§2.3 item 12,
//! D-V4-12).
//!
//! **What the conversion maps** ([`workout_from_event`]). The document is
//! parsed into the domain's [`sb_domain::ImportedWorkout`] (BE-85) and the
//! native conversion stays the domain's:
//!
//! | wire | domain |
//! |---|---|
//! | `text` | the step's label (a repeat group's label on the group) |
//! | `duration` (seconds) | [`ImportedDuration::Seconds`] |
//! | `distance` without a duration | [`ImportedDuration::DistanceMeters`] — refused by the domain |
//! | neither (`until_lap_press`, a lap-driven step) | [`ImportedDuration::Unspecified`] — refused by the domain |
//! | `reps` with nested `steps` | [`ImportedStep::Repeat`]; a repeat inside it refuses the workout whole |
//! | `power` with `value` (units `%ftp`, `w`, `watt`, `watts`) | a steady target, `% FTP` or absolute watts |
//! | `power` with `start` + `end` | a ramp between the two endpoints |
//! | `hr`, `pace`, `freeride`, a missing target | [`ImportedTarget::NonPower`] / [`ImportedTarget::None`] — refused by the domain |
//! | `cadence` with `value` | a single target cadence in rpm |
//! | `cadence` with `start` + `end` | [`ImportedCadence::Range`] — refused by the domain |
//! | `warmup`, `cooldown`, `intensity` | the segment kind (below) |
//!
//! The segment kind is the source's own: the `warmup` / `cooldown` flags
//! first, then the documented `intensity` word (`warmup`, `cooldown`,
//! `active`/`interval`/`work` → `work`, `rest`/`recovery` → `recovery`,
//! `other` → `steady`), and a step that names neither is `work` inside a
//! repeat group and `steady` outside it.
//!
//! **Nothing is decided by the adapter.** A construct the native model cannot
//! hold is mapped to the domain's own "cannot express" shape and the domain
//! refuses the workout whole (BE-85, SYNC-17) — the adapter never drops,
//! flattens or truncates a step, and a refused workout is counted once by the
//! import run (WKT-13's count-only wording).
//!
//! **A body that cannot be read is a failure, not an empty answer.** Every
//! event of the answer must parse (or be skipped for carrying no
//! `workout_doc` — a calendar entry without a structured workout, e.g. a race
//! or a note); a malformed event or step fails the whole read, so an unreadable
//! answer can never mark an imported template `source removed`.
//!
//! **No retry and no sleep here**: one call is one request. The run that calls
//! this port owns what it writes afterwards.

use sb_domain::{
    ImportedCadence, ImportedDuration, ImportedSegment, ImportedStep, ImportedTarget,
    ImportedWorkout, SegmentKind, Target, TargetSpec, Watt, WorkoutImportSource,
};
use sb_ports::{
    PortError, SyncDestination, WorkoutImportReport, WorkoutImportRequest, WorkoutImportSourcePort,
    WorkoutReadOutcome,
};

use crate::upload::{
    IntervalsUpload, JsonCursor, Secrets, error_text, now_epoch_seconds, redact,
    retry_after_seconds,
};

/// The documented planned-workout events path (BE-86, §8.10): `GET
/// {base}/api/v1/athlete/0/events?oldest=…&newest=…&category=WORKOUT`.
pub const EVENTS_PATH: &str = "/api/v1/athlete/0/events";

/// The one event category the read asks for: planned workouts (`WORKOUT`).
pub const WORKOUT_EVENT_CATEGORY: &str = "WORKOUT";

impl WorkoutImportSourcePort for IntervalsUpload {
    fn read_structured_workouts(
        &self,
        request: &WorkoutImportRequest,
    ) -> Result<WorkoutImportReport, PortError> {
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
        let answered = self
            .agent()
            .get(&format!("{}{EVENTS_PATH}", self.base_url()))
            .query("oldest", request.oldest.as_str())
            .query("newest", request.newest.as_str())
            .query("category", WORKOUT_EVENT_CATEGORY)
            .header("Authorization", secrets.authorization.as_str())
            .call();
        match answered {
            Ok(mut response) => {
                let status = response.status();
                let code = status.as_u16();
                let reason = status.canonical_reason();
                let retry_after = retry_after_seconds(
                    response
                        .headers()
                        .get("retry-after")
                        .and_then(|value| value.to_str().ok()),
                    now_epoch_seconds(),
                );
                let body = response.body_mut().read_to_string().unwrap_or_default();
                match code {
                    200 => match workouts_from_body(&body) {
                        Some(workouts) => Ok(WorkoutImportReport {
                            outcome: WorkoutReadOutcome::Read,
                            http_status: Some(code),
                            workouts,
                            retry_after_s: None,
                            error_text: None,
                        }),
                        None => Ok(WorkoutImportReport {
                            outcome: WorkoutReadOutcome::Failed,
                            http_status: Some(code),
                            workouts: Vec::new(),
                            retry_after_s: None,
                            error_text: Some(format!(
                                "the events answer could not be read: {}",
                                error_text(code, reason, &body, &secrets)
                            )),
                        }),
                    },
                    401 | 403 => Ok(WorkoutImportReport {
                        outcome: WorkoutReadOutcome::AuthRejected,
                        http_status: Some(code),
                        workouts: Vec::new(),
                        retry_after_s: None,
                        error_text: Some(error_text(code, reason, &body, &secrets)),
                    }),
                    429 => Ok(WorkoutImportReport {
                        outcome: WorkoutReadOutcome::RateLimited,
                        http_status: Some(code),
                        workouts: Vec::new(),
                        retry_after_s: retry_after,
                        error_text: Some(error_text(code, reason, &body, &secrets)),
                    }),
                    _ => Ok(WorkoutImportReport {
                        outcome: WorkoutReadOutcome::Failed,
                        http_status: Some(code),
                        workouts: Vec::new(),
                        retry_after_s: None,
                        error_text: Some(error_text(code, reason, &body, &secrets)),
                    }),
                }
            }
            Err(error) => Ok(WorkoutImportReport {
                outcome: WorkoutReadOutcome::Failed,
                http_status: None,
                workouts: Vec::new(),
                retry_after_s: None,
                error_text: Some(redact(
                    &format!("the planned-workout events read failed: {error}"),
                    &secrets,
                )),
            }),
        }
    }
}

/// The events answer: one [`ImportedWorkout`] per planned-workout event that
/// carries a `workout_doc`; `None` when the body is not the documented array
/// of event objects (a malformed answer fails the whole read).
fn workouts_from_body(body: &str) -> Option<Vec<ImportedWorkout>> {
    let mut cursor = JsonCursor::new(body);
    cursor.skip_ws();
    cursor.expect(b'[')?;
    let mut workouts = Vec::new();
    cursor.skip_ws();
    if cursor.peek() == Some(b']') {
        cursor.bump();
        return Some(workouts);
    }
    loop {
        cursor.skip_ws();
        cursor.expect(b'{')?;
        if let Some(workout) = workout_from_event(&mut cursor)? {
            workouts.push(workout);
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b']' => return Some(workouts),
            _ => return None,
        }
    }
}

/// One event object: its `id`, `name`, `category` and `workout_doc`. An event
/// that is not a `WORKOUT`, or that carries no `workout_doc` object, has no
/// structured workout and answers `Some(None)` (skipped, never counted).
fn workout_from_event(cursor: &mut JsonCursor<'_>) -> Option<Option<ImportedWorkout>> {
    let mut id: Option<String> = None;
    let mut name: Option<String> = None;
    let mut category: Option<String> = None;
    let mut doc: Option<Vec<ImportedStep>> = None;
    let mut structured = false;
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        cursor.bump();
        return Some(None);
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        match key.as_str() {
            "id" if id.is_none() => id = Some(parse_id_value(cursor)?),
            "name" if name.is_none() => {
                name = parse_string_or_null(cursor)?;
            }
            "category" if category.is_none() => {
                category = parse_string_or_null(cursor)?;
            }
            "workout_doc" => match cursor.peek()? {
                b'n' => {
                    expect_null(cursor)?;
                }
                b'{' => {
                    doc = Some(parse_workout_doc(cursor)?);
                    structured = true;
                }
                _ => return None,
            },
            _ => cursor.skip_value()?,
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => break,
            _ => return None,
        }
    }
    if !structured {
        return Some(None);
    }
    if let Some(category) = &category
        && category != WORKOUT_EVENT_CATEGORY
    {
        return Some(None);
    }
    Some(Some(ImportedWorkout {
        source: WorkoutImportSource::Intervals,
        source_workout_id: id?,
        name: name.unwrap_or_default(),
        steps: doc.unwrap_or_default(),
    }))
}

/// The `workout_doc` object: its `steps` array (every other field —
/// `duration`, `zoneTimes`, `description`, `target`, `options` — is the
/// source's own bookkeeping and is skipped).
fn parse_workout_doc(cursor: &mut JsonCursor<'_>) -> Option<Vec<ImportedStep>> {
    cursor.expect(b'{')?;
    let mut steps: Option<Vec<ImportedStep>> = None;
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        cursor.bump();
        return Some(Vec::new());
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        match key.as_str() {
            "steps" if steps.is_none() => match cursor.peek()? {
                b'n' => {
                    expect_null(cursor)?;
                    steps = Some(Vec::new());
                }
                b'[' => steps = Some(parse_steps(cursor, false)?),
                _ => return None,
            },
            _ => cursor.skip_value()?,
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => break,
            _ => return None,
        }
    }
    Some(steps.unwrap_or_default())
}

/// One `steps` array — the top level of the document or the steps of one
/// repeat group (`inside_repeat` names which, so a bare step gets the segment
/// kind the source's structure implies).
fn parse_steps(cursor: &mut JsonCursor<'_>, inside_repeat: bool) -> Option<Vec<ImportedStep>> {
    cursor.expect(b'[')?;
    let mut steps = Vec::new();
    cursor.skip_ws();
    if cursor.peek() == Some(b']') {
        cursor.bump();
        return Some(steps);
    }
    loop {
        cursor.skip_ws();
        let step = parse_step(cursor, inside_repeat)?;
        steps.push(step);
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b']' => return Some(steps),
            _ => return None,
        }
    }
}

/// One `Step` of the document ([`StepDoc`]) as the domain's step.
fn parse_step(cursor: &mut JsonCursor<'_>, inside_repeat: bool) -> Option<ImportedStep> {
    let doc = parse_step_doc(cursor)?;
    Some(step_from_doc(doc, inside_repeat))
}

/// The wire fields of one `Step` this import reads; every other field is
/// skipped by [`parse_step_doc`].
#[derive(Debug, Default)]
struct StepDoc {
    text: String,
    duration: Option<f64>,
    distance: Option<f64>,
    until_lap_press: bool,
    reps: Option<i64>,
    warmup: bool,
    cooldown: bool,
    freeride: bool,
    intensity: Option<String>,
    power: Option<DocValue>,
    hr: bool,
    pace: bool,
    cadence: Option<DocValue>,
    steps: Option<Vec<StepDoc>>,
}

/// One documented `Value { value, start, end, units }`.
#[derive(Debug, Clone, Default)]
struct DocValue {
    value: Option<f64>,
    start: Option<f64>,
    end: Option<f64>,
    units: Option<String>,
}

fn parse_step_doc(cursor: &mut JsonCursor<'_>) -> Option<StepDoc> {
    cursor.expect(b'{')?;
    let mut doc = StepDoc::default();
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        cursor.bump();
        return Some(doc);
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        match key.as_str() {
            "text" => doc.text = parse_string_or_null(cursor)?.unwrap_or_default(),
            "duration" => doc.duration = parse_number_or_null(cursor),
            "distance" => doc.distance = parse_number_or_null(cursor),
            "until_lap_press" => doc.until_lap_press = parse_bool(cursor)?,
            "reps" => doc.reps = parse_number_or_null(cursor).map(|value| value as i64),
            "warmup" => doc.warmup = parse_bool(cursor)?,
            "cooldown" => doc.cooldown = parse_bool(cursor)?,
            "freeride" => doc.freeride = parse_bool(cursor)?,
            "intensity" => doc.intensity = parse_string_or_null(cursor)?,
            "power" => doc.power = parse_value_or_null(cursor)?,
            "hr" => doc.hr = parse_value_or_null(cursor)?.is_some(),
            "pace" => doc.pace = parse_value_or_null(cursor)?.is_some(),
            "cadence" => doc.cadence = parse_value_or_null(cursor)?,
            "steps" => match cursor.peek()? {
                b'n' => expect_null(cursor)?,
                b'[' => doc.steps = Some(parse_step_docs(cursor)?),
                _ => return None,
            },
            _ => cursor.skip_value()?,
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => break,
            _ => return None,
        }
    }
    Some(doc)
}

fn parse_step_docs(cursor: &mut JsonCursor<'_>) -> Option<Vec<StepDoc>> {
    cursor.expect(b'[')?;
    let mut docs = Vec::new();
    cursor.skip_ws();
    if cursor.peek() == Some(b']') {
        cursor.bump();
        return Some(docs);
    }
    loop {
        cursor.skip_ws();
        docs.push(parse_step_doc(cursor)?);
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b']' => return Some(docs),
            _ => return None,
        }
    }
}

fn parse_value_or_null(cursor: &mut JsonCursor<'_>) -> Option<Option<DocValue>> {
    if cursor.peek() == Some(b'n') {
        expect_null(cursor)?;
        return Some(None);
    }
    cursor.expect(b'{')?;
    let mut value = DocValue::default();
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        cursor.bump();
        return Some(Some(value));
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        match key.as_str() {
            "value" => value.value = parse_number_or_null(cursor),
            "start" => value.start = parse_number_or_null(cursor),
            "end" => value.end = parse_number_or_null(cursor),
            "units" => value.units = parse_string_or_null(cursor)?,
            _ => cursor.skip_value()?,
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => break,
            _ => return None,
        }
    }
    Some(Some(value))
}

/// The domain's step for one parsed wire step.
fn step_from_doc(doc: StepDoc, inside_repeat: bool) -> ImportedStep {
    if let Some(reps) = doc.reps {
        let steps = doc
            .steps
            .unwrap_or_default()
            .into_iter()
            .map(|inner| step_from_doc(inner, true))
            .collect();
        return ImportedStep::Repeat {
            label: doc.text,
            repeats: u16::try_from(reps.max(0)).unwrap_or(u16::MAX),
            steps,
        };
    }
    let kind = step_kind(&doc, inside_repeat);
    let duration = match (doc.duration, doc.distance) {
        (Some(seconds), _) => ImportedDuration::Seconds(seconds_to_u32(seconds)),
        (None, Some(meters)) => ImportedDuration::DistanceMeters(seconds_to_u32(meters)),
        (None, None) => ImportedDuration::Unspecified,
    };
    let target = if doc.freeride {
        ImportedTarget::None
    } else if let Some(power) = &doc.power {
        power_target(power)
    } else if doc.hr {
        ImportedTarget::NonPower("heart-rate")
    } else if doc.pace {
        ImportedTarget::NonPower("pace")
    } else {
        ImportedTarget::None
    };
    let cadence = match &doc.cadence {
        None => ImportedCadence::None,
        Some(value) => cadence_of(value),
    };
    ImportedStep::Segment(ImportedSegment {
        kind,
        label: doc.text,
        duration,
        target,
        cadence,
    })
}

/// The segment kind of one step: the `warmup`/`cooldown` flags, then the
/// documented `intensity` word, then the structure (`work` in a repeat group,
/// `steady` outside one).
fn step_kind(doc: &StepDoc, inside_repeat: bool) -> SegmentKind {
    if doc.warmup {
        return SegmentKind::Warmup;
    }
    if doc.cooldown {
        return SegmentKind::Cooldown;
    }
    match doc.intensity.as_deref() {
        Some("warmup") => SegmentKind::Warmup,
        Some("cooldown") => SegmentKind::Cooldown,
        Some("active" | "interval" | "work") => SegmentKind::Work,
        Some("rest" | "recovery") => SegmentKind::Recovery,
        Some("other") => SegmentKind::Steady,
        _ if inside_repeat => SegmentKind::Work,
        _ => SegmentKind::Steady,
    }
}

/// What one `power` value asks for: a `% FTP` or absolute-watt target, steady
/// (`value`) or a ramp (`start`..`end`). Anything the native model cannot
/// hold is a [`ImportedTarget::NonPower`] and the domain refuses the workout.
fn power_target(value: &DocValue) -> ImportedTarget {
    let units = value.units.as_deref().unwrap_or("%ftp");
    let percent = match units {
        "%ftp" | "%" => true,
        "w" | "W" | "watt" | "watts" => false,
        _ => return ImportedTarget::NonPower("power in an unsupported unit"),
    };
    let endpoint = |number: f64| -> Option<Target> {
        if percent {
            Some(Target::PercentFtp(f64_to_u16(number)))
        } else {
            Watt::new(f64_to_u16(number)).ok().map(Target::Absolute)
        }
    };
    match (value.start, value.end) {
        (Some(from), Some(to)) => match (endpoint(from), endpoint(to)) {
            (Some(from), Some(to)) => ImportedTarget::Power(TargetSpec::Ramp { from, to }),
            _ => ImportedTarget::NonPower("power above the native model's range"),
        },
        _ => match value.value {
            Some(number) => match endpoint(number) {
                Some(target) => ImportedTarget::Power(TargetSpec::Power(target)),
                None => ImportedTarget::NonPower("power above the native model's range"),
            },
            None => ImportedTarget::NonPower("power without a value"),
        },
    }
}

/// One `cadence` value: `value` in rpm, or a `start`..`end` band the native
/// model cannot hold ([`ImportedCadence::Range`] — the domain refuses the
/// workout whole).
fn cadence_of(value: &DocValue) -> ImportedCadence {
    if let Some(rpm) = value.value {
        return ImportedCadence::Rpm(f64_to_u8(rpm));
    }
    match (value.start, value.end) {
        (Some(from), Some(to)) => ImportedCadence::Range {
            from: f64_to_u8(from),
            to: f64_to_u8(to),
        },
        _ => ImportedCadence::None,
    }
}

fn seconds_to_u32(seconds: f64) -> u32 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    if seconds >= f64::from(u32::MAX) {
        return u32::MAX;
    }
    seconds.round() as u32
}

fn f64_to_u16(value: f64) -> u16 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if value >= f64::from(u16::MAX) {
        return u16::MAX;
    }
    value.round() as u16
}

fn f64_to_u8(value: f64) -> u8 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if value >= f64::from(u8::MAX) {
        return u8::MAX;
    }
    value.round() as u8
}

/// A JSON id value: an integer (the documented event `id`) or a string;
/// `None` for anything else.
fn parse_id_value(cursor: &mut JsonCursor<'_>) -> Option<String> {
    match cursor.peek()? {
        b'"' => cursor.parse_string(),
        b'-' | b'0'..=b'9' => cursor.parse_integer().map(|value| value.to_string()),
        _ => None,
    }
}

fn parse_string_or_null(cursor: &mut JsonCursor<'_>) -> Option<Option<String>> {
    match cursor.peek()? {
        b'"' => Some(cursor.parse_string()),
        b'n' => {
            expect_null(cursor)?;
            Some(None)
        }
        _ => None,
    }
}

fn parse_number_or_null(cursor: &mut JsonCursor<'_>) -> Option<f64> {
    match cursor.peek()? {
        b'n' => {
            expect_null(cursor)?;
            None
        }
        _ => cursor.take_number()?.parse().ok(),
    }
}

fn parse_bool(cursor: &mut JsonCursor<'_>) -> Option<bool> {
    if cursor.peek() == Some(b't') {
        expect_literal(cursor, b"true")?;
        return Some(true);
    }
    if cursor.peek() == Some(b'f') {
        expect_literal(cursor, b"false")?;
        return Some(false);
    }
    if cursor.peek() == Some(b'n') {
        expect_null(cursor)?;
        return Some(false);
    }
    None
}

fn expect_null(cursor: &mut JsonCursor<'_>) -> Option<()> {
    expect_literal(cursor, b"null")
}

fn expect_literal(cursor: &mut JsonCursor<'_>, literal: &[u8]) -> Option<()> {
    for expected in literal {
        if cursor.bump()? != *expected {
            return None;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVENTS: &str = r#"[
        {
            "id": 46696127,
            "start_date_local": "2024-11-21T07:00:00",
            "type": "Ride",
            "category": "WORKOUT",
            "name": "Big Gear Grinds",
            "description": "- 3m 50%\n\n4x\n- 8m 100%\n- 4m 50%\n\n- 5m 45%",
            "workout_doc": {
                "description": "A great session",
                "target": "POWER",
                "duration": 3600,
                "steps": [
                    { "text": "Warm up", "duration": 180, "warmup": true, "ramp": true,
                      "power": { "start": 35.0, "end": 55.0, "units": "%ftp" },
                      "cadence": { "value": 85.0, "units": "rpm" } },
                    { "reps": 4, "text": "Main set", "steps": [
                        { "text": "Big gear", "duration": 480, "intensity": "active",
                          "power": { "value": 100.0, "units": "%ftp" },
                          "cadence": { "value": 60.0, "units": "rpm" },
                          "_power": { "value": 275.0 } },
                        { "text": "Easy", "duration": 240, "intensity": "rest",
                          "power": { "value": 50.0, "units": "%ftp" } }
                    ] },
                    { "text": "Cool down", "duration": 300, "cooldown": true,
                      "power": { "value": 45.0, "units": "%ftp" } }
                ],
                "zoneTimes": [180, 0, 0, 1920, 1500, 0, 0, 0]
            },
            "icu_training_load": 116
        },
        { "id": 46696128, "category": "WORKOUT", "name": "Race day", "description": "Go hard" },
        { "id": 46696129, "category": "NOTE", "name": "Rest week",
          "workout_doc": { "steps": [ { "duration": 60, "power": { "value": 50, "units": "%ftp" } } ] } }
    ]"#;

    #[test]
    fn the_documented_events_answer_becomes_the_domains_workouts() {
        let workouts = workouts_from_body(EVENTS).expect("the documented answer parses");
        assert_eq!(
            workouts.len(),
            1,
            "the event without a workout_doc and the note are skipped"
        );
        let workout = &workouts[0];
        assert_eq!(workout.source, WorkoutImportSource::Intervals);
        assert_eq!(workout.source_workout_id, "46696127");
        assert_eq!(workout.name, "Big Gear Grinds");
        assert_eq!(workout.steps.len(), 3);

        let ImportedStep::Segment(warmup) = &workout.steps[0] else {
            panic!("expected a warmup segment");
        };
        assert_eq!(warmup.kind, SegmentKind::Warmup);
        assert_eq!(warmup.label, "Warm up");
        assert_eq!(warmup.duration, ImportedDuration::Seconds(180));
        assert_eq!(
            warmup.target,
            ImportedTarget::Power(TargetSpec::Ramp {
                from: Target::PercentFtp(35),
                to: Target::PercentFtp(55),
            })
        );
        assert_eq!(warmup.cadence, ImportedCadence::Rpm(85));

        let ImportedStep::Repeat {
            label,
            repeats,
            steps,
        } = &workout.steps[1]
        else {
            panic!("expected a repeat group");
        };
        assert_eq!(label, "Main set");
        assert_eq!(*repeats, 4);
        assert_eq!(steps.len(), 2);
        let ImportedStep::Segment(work) = &steps[0] else {
            panic!("expected a work segment");
        };
        assert_eq!(work.kind, SegmentKind::Work);
        assert_eq!(
            work.target,
            ImportedTarget::Power(TargetSpec::Power(Target::PercentFtp(100)))
        );
        assert_eq!(work.cadence, ImportedCadence::Rpm(60));
        let ImportedStep::Segment(rest) = &steps[1] else {
            panic!("expected a recovery segment");
        };
        assert_eq!(rest.kind, SegmentKind::Recovery);

        let ImportedStep::Segment(cooldown) = &workout.steps[2] else {
            panic!("expected a cooldown segment");
        };
        assert_eq!(cooldown.kind, SegmentKind::Cooldown);
        assert_eq!(cooldown.cadence, ImportedCadence::None);

        // The converted workout passes §8.2: the whole batch is importable.
        let template = sb_domain::convert_imported_workout(workout).expect("it converts");
        assert_eq!(template.id.as_str(), "import-intervals-46696127");
    }

    #[test]
    fn watts_stay_watts_and_percent_stays_percent() {
        let watts = power_target(&DocValue {
            value: Some(250.0),
            units: Some("w".to_string()),
            ..DocValue::default()
        });
        assert_eq!(
            watts,
            ImportedTarget::Power(TargetSpec::Power(Target::Absolute(Watt::new(250).unwrap())))
        );
        let percent = power_target(&DocValue {
            value: Some(90.4),
            units: Some("%ftp".to_string()),
            ..DocValue::default()
        });
        assert_eq!(
            percent,
            ImportedTarget::Power(TargetSpec::Power(Target::PercentFtp(90)))
        );
    }

    #[test]
    fn the_constructs_the_native_model_cannot_hold_keep_their_own_shape() {
        let body = r#"[
            { "id": 7, "category": "WORKOUT", "name": "Mixed", "workout_doc": { "steps": [
                { "text": "2 km", "distance": 2000, "power": { "value": 80, "units": "%ftp" } },
                { "text": "Open", "until_lap_press": true, "power": { "value": 80, "units": "%ftp" } },
                { "text": "HR", "duration": 300, "hr": { "value": 150, "units": "bpm" } },
                { "text": "Free", "duration": 300, "freeride": true },
                { "text": "Band", "duration": 600, "power": { "value": 80, "units": "%ftp" },
                  "cadence": { "start": 90, "end": 100, "units": "rpm" } }
            ] } }
        ]"#;
        let workouts = workouts_from_body(body).expect("the answer parses");
        assert_eq!(workouts.len(), 1);
        let steps = &workouts[0].steps;
        let ImportedStep::Segment(distance) = &steps[0] else {
            panic!("expected a segment");
        };
        assert_eq!(distance.duration, ImportedDuration::DistanceMeters(2000));
        let ImportedStep::Segment(lap) = &steps[1] else {
            panic!("expected a segment");
        };
        assert_eq!(lap.duration, ImportedDuration::Unspecified);
        let ImportedStep::Segment(hr) = &steps[2] else {
            panic!("expected a segment");
        };
        assert_eq!(hr.target, ImportedTarget::NonPower("heart-rate"));
        let ImportedStep::Segment(free) = &steps[3] else {
            panic!("expected a segment");
        };
        assert_eq!(free.target, ImportedTarget::None);
        let ImportedStep::Segment(band) = &steps[4] else {
            panic!("expected a segment");
        };
        assert_eq!(band.cadence, ImportedCadence::Range { from: 90, to: 100 });
        // Each of these refuses the workout whole in the domain (BE-85).
        for (index, step) in steps.iter().enumerate() {
            let single = ImportedWorkout {
                source: WorkoutImportSource::Intervals,
                source_workout_id: format!("step-{index}"),
                name: "One step".to_string(),
                steps: vec![step.clone()],
            };
            assert!(
                sb_domain::convert_imported_workout(&single).is_err(),
                "step {index} must refuse the workout"
            );
        }
    }

    #[test]
    fn a_nested_repeat_and_a_malformed_body_are_distinguished() {
        let nested = r#"[ { "id": 9, "category": "WORKOUT", "name": "Nested", "workout_doc": {"steps": [
            { "reps": 2, "steps": [ { "reps": 3, "steps": [ { "duration": 60, "power": { "value": 90, "units": "%ftp" } } ] } ] }
        ] } } ]"#;
        let workouts = workouts_from_body(nested).expect("the answer parses");
        let ImportedStep::Repeat { steps, .. } = &workouts[0].steps[0] else {
            panic!("expected a repeat group");
        };
        assert!(matches!(steps[0], ImportedStep::Repeat { .. }));
        assert!(sb_domain::convert_imported_workout(&workouts[0]).is_err());

        // Not the documented array, or an event that is not an object, or a
        // step that is not an object: the read fails, nothing is applied.
        assert!(workouts_from_body("{\"error\":\"nope\"}").is_none());
        assert!(workouts_from_body("[ 1, 2 ]").is_none());
        assert!(
            workouts_from_body(r#"[ { "id": 1, "workout_doc": { "steps": [ "x" ] } } ]"#).is_none()
        );
        // An event without an id cannot be matched and fails the read.
        assert!(
            workouts_from_body(r#"[ { "name": "No id", "workout_doc": { "steps": [] } } ]"#)
                .is_none()
        );
    }

    #[test]
    fn an_empty_answer_is_an_empty_batch_and_a_structured_doc_without_steps_is_empty() {
        assert_eq!(workouts_from_body("[]").unwrap().len(), 0);
        let body = r#"[ { "id": 11, "category": "WORKOUT", "name": "Doc only", "workout_doc": { "description": "text" } } ]"#;
        let workouts = workouts_from_body(body).unwrap();
        assert_eq!(workouts.len(), 1);
        assert!(workouts[0].steps.is_empty());
        assert!(sb_domain::convert_imported_workout(&workouts[0]).is_err());
    }

    #[test]
    fn the_wire_values_map_without_guessing() {
        // Units the native model has no meaning for, a power without a value,
        // a power beyond the model's range, a cadence without a value: each
        // keeps its refusal shape.
        assert_eq!(
            power_target(&DocValue {
                value: Some(90.0),
                units: Some("rpm".to_string()),
                ..DocValue::default()
            }),
            ImportedTarget::NonPower("power in an unsupported unit")
        );
        assert_eq!(
            power_target(&DocValue {
                start: Some(50.0),
                units: Some("%ftp".to_string()),
                ..DocValue::default()
            }),
            ImportedTarget::NonPower("power without a value")
        );
        assert_eq!(
            power_target(&DocValue {
                value: Some(70_000.0),
                units: Some("w".to_string()),
                ..DocValue::default()
            }),
            ImportedTarget::NonPower("power above the native model's range")
        );
        assert_eq!(
            power_target(&DocValue {
                start: Some(100.0),
                end: Some(70_000.0),
                units: Some("w".to_string()),
                ..DocValue::default()
            }),
            ImportedTarget::NonPower("power above the native model's range")
        );
        assert_eq!(
            power_target(&DocValue {
                value: Some(300.0),
                units: None,
                ..DocValue::default()
            }),
            ImportedTarget::Power(TargetSpec::Power(Target::PercentFtp(300)))
        );
        assert_eq!(cadence_of(&DocValue::default()), ImportedCadence::None);
        assert_eq!(
            cadence_of(&DocValue {
                value: Some(999.0),
                ..DocValue::default()
            }),
            ImportedCadence::Rpm(u8::MAX)
        );
    }

    #[test]
    fn the_clamps_keep_the_domains_refusal_and_never_a_wrapped_number() {
        assert_eq!(seconds_to_u32(90.6), 91);
        assert_eq!(seconds_to_u32(-5.0), 0);
        assert_eq!(seconds_to_u32(f64::NAN), 0);
        assert_eq!(seconds_to_u32(1e20), u32::MAX);
        assert_eq!(f64_to_u16(-1.0), 0);
        assert_eq!(f64_to_u16(1e9), u16::MAX);
        assert_eq!(f64_to_u8(-1.0), 0);
        assert_eq!(f64_to_u8(f64::INFINITY), 0);
    }

    #[test]
    fn the_segment_kind_follows_the_flags_then_the_intensity_word_then_the_structure() {
        let kind = |intensity: Option<&str>, inside_repeat: bool| {
            step_kind(
                &StepDoc {
                    intensity: intensity.map(str::to_string),
                    ..StepDoc::default()
                },
                inside_repeat,
            )
        };
        assert_eq!(kind(Some("warmup"), false), SegmentKind::Warmup);
        assert_eq!(kind(Some("cooldown"), false), SegmentKind::Cooldown);
        assert_eq!(kind(Some("interval"), false), SegmentKind::Work);
        assert_eq!(kind(Some("work"), true), SegmentKind::Work);
        assert_eq!(kind(Some("rest"), true), SegmentKind::Recovery);
        assert_eq!(kind(Some("recovery"), true), SegmentKind::Recovery);
        assert_eq!(kind(Some("other"), true), SegmentKind::Steady);
        assert_eq!(kind(None, true), SegmentKind::Work);
        assert_eq!(kind(None, false), SegmentKind::Steady);
        let flags = StepDoc {
            warmup: true,
            cooldown: true,
            intensity: Some("rest".to_string()),
            ..StepDoc::default()
        };
        assert_eq!(step_kind(&flags, false), SegmentKind::Warmup);
        assert_eq!(
            step_kind(
                &StepDoc {
                    cooldown: true,
                    ..StepDoc::default()
                },
                false
            ),
            SegmentKind::Cooldown
        );
    }

    #[test]
    fn the_odd_but_documented_step_shapes_parse() {
        let body = r#"[
            { "id": "str-id", "category": "WORKOUT", "name": "Odd shapes", "workout_doc": { "steps": [
                { "text": "Ramp", "duration": 120, "ramp": true, "power": { "start": 60, "end": 80, "units": "%ftp" },
                  "cadence": { "units": "rpm" } },
                { "text": "Null flags", "duration": 60.5, "warmup": null, "cooldown": false, "freeride": false,
                  "hr": null, "pace": null, "power": { "value": 70, "units": "%ftp" } },
                { "text": "Other", "duration": 60, "intensity": "other", "power": { "value": 70, "units": "%ftp" } },
                { "text": "Empty reps", "reps": 0, "steps": [ { "duration": 30, "power": { "value": 50, "units": "%ftp" } } ] }
            ] } },
            { "id": 12, "category": "WORKOUT", "name": null, "workout_doc": { "steps": null } },
            { "id": 13, "workout_doc": null }
        ]"#;
        let workouts = workouts_from_body(body).expect("the answer parses");
        assert_eq!(
            workouts.len(),
            2,
            "the event with a null workout_doc has no structure"
        );
        let odd = &workouts[0];
        assert_eq!(
            odd.source_workout_id, "str-id",
            "a string id is read like a numeric one"
        );
        let ImportedStep::Segment(ramp) = &odd.steps[0] else {
            panic!("expected a segment");
        };
        assert_eq!(
            ramp.target,
            ImportedTarget::Power(TargetSpec::Ramp {
                from: Target::PercentFtp(60),
                to: Target::PercentFtp(80),
            })
        );
        assert_eq!(
            ramp.cadence,
            ImportedCadence::None,
            "a cadence without a value names none"
        );
        let ImportedStep::Segment(nulls) = &odd.steps[1] else {
            panic!("expected a segment");
        };
        assert_eq!(nulls.duration, ImportedDuration::Seconds(61));
        assert_eq!(nulls.kind, SegmentKind::Steady);
        assert_eq!(
            nulls.target,
            ImportedTarget::Power(TargetSpec::Power(Target::PercentFtp(70)))
        );
        let ImportedStep::Segment(other) = &odd.steps[2] else {
            panic!("expected a segment");
        };
        assert_eq!(other.kind, SegmentKind::Steady);
        let ImportedStep::Repeat { repeats, steps, .. } = &odd.steps[3] else {
            panic!("expected a repeat group");
        };
        assert_eq!(*repeats, 0, "a repeat of zero is the domain's to refuse");
        assert_eq!(steps.len(), 1);
        assert!(sb_domain::convert_imported_workout(odd).is_err());

        // The second workout: a null name and no steps — both the domain's to
        // refuse, never a guess.
        assert_eq!(workouts[1].name, "");
        assert!(workouts[1].steps.is_empty());
    }

    #[test]
    fn a_broken_answer_is_not_an_answer() {
        // Wrong delimiters, an unknown value shape, a non-object step, a
        // dangling field: every one fails the read instead of guessing.
        for body in [
            "[ { \"id\": 1, \"workout_doc\": [] } ]",
            "[ { \"id\": 1, \"workout_doc\": { \"steps\": { } } } ]",
            "[ { \"id\": 1, \"workout_doc\": { \"steps\": [ true ] } } ]",
            "[ { \"id\": 1, \"name\": 5, \"workout_doc\": { \"steps\": [] } } ]",
            "[ { \"id\": 1, \"category\": 7, \"workout_doc\": { \"steps\": [] } } ]",
            "[ { \"id\": 1, \"workout_doc\": { \"steps\": [] }, } ]",
            "[ { \"id\": 1, \"workout_doc\": { \"steps\": [ { \"power\": 5 } ] } } ]",
            "[ { \"id\": 1, \"workout_doc\": { \"steps\": [ { \"reps\": \"two\" } ] } } ]",
            "[ { \"id\": 1, \"workout_doc\": { \"steps\": [ { \"duration\": 60, \"power\": { \"value\": \"x\" } } ] } } ]",
            "[ { \"id\": 1, \"workout_doc\": { \"steps\": [ { \"warmup\": \"yes\" } ] } } ]",
            "[ { \"id\": 1, \"workout_doc\": { \"steps\": [ { \"cadence\": 90 } ] } } ]",
            "[ { \"id\": 1, \"workout_doc\": { \"steps\": [ { \"duration\": 60, \"steps\": null } ] } }, ]",
            "nope",
        ] {
            assert!(
                workouts_from_body(body).is_none(),
                "a broken answer must not read as an answer: {body}"
            );
        }
        // An event whose category is a note is skipped even when it carries a
        // document; an explicit `WORKOUT` is imported.
        let note = r#"[ { "id": 5, "category": "NOTE", "name": "Note", "workout_doc": { "steps": [] } } ]"#;
        assert!(workouts_from_body(note).unwrap().is_empty());
    }

    #[test]
    fn the_empty_shapes_of_the_document_parse_as_empty() {
        let body = r#"[ { "id": 31, "category": "WORKOUT", "name": "Empty shapes", "workout_doc": { "steps": [
            {},
            { "reps": 2, "steps": [] },
            { "text": "C", "duration": 10, "power": { "value": 50, "units": "%ftp" },
              "cadence": {} }
        ] } },
        { "id": 32, "category": "WORKOUT", "name": "No steps key", "workout_doc": {} } ]"#;
        let workouts = workouts_from_body(body).expect("the answer parses");
        assert_eq!(workouts.len(), 2);
        let steps = &workouts[0].steps;
        assert_eq!(steps.len(), 3);
        let ImportedStep::Segment(empty) = &steps[0] else {
            panic!("expected a segment");
        };
        assert_eq!(empty.duration, ImportedDuration::Unspecified);
        assert_eq!(empty.target, ImportedTarget::None);
        let ImportedStep::Repeat {
            steps: inner_steps, ..
        } = &steps[1]
        else {
            panic!("expected a repeat group");
        };
        assert!(
            inner_steps.is_empty(),
            "a repeat group without steps is the domain's to refuse"
        );
        let ImportedStep::Segment(cadence) = &steps[2] else {
            panic!("expected a segment");
        };
        assert_eq!(cadence.cadence, ImportedCadence::None);
        assert!(workouts[1].steps.is_empty());
        assert!(sb_domain::convert_imported_workout(&workouts[0]).is_err());
        assert!(sb_domain::convert_imported_workout(&workouts[1]).is_err());
    }

    #[test]
    fn a_pace_target_and_the_other_power_units_keep_their_meaning() {
        let body = r#"[ { "id": 21, "category": "WORKOUT", "name": "Units", "workout_doc": { "steps": [
            { "text": "Run", "duration": 300, "pace": { "value": 300, "units": "secs/km" } },
            { "text": "Watts", "duration": 300, "power": { "value": 240, "units": "watts" } },
            { "text": "W", "duration": 300, "power": { "value": 240, "units": "W" } },
            { "text": "Percent", "duration": 300, "power": { "value": 80, "units": "%" } }
        ] } } ]"#;
        let workouts = workouts_from_body(body).unwrap();
        let steps = &workouts[0].steps;
        let ImportedStep::Segment(pace) = &steps[0] else {
            panic!("expected a segment");
        };
        assert_eq!(pace.target, ImportedTarget::NonPower("pace"));
        for step in &steps[1..] {
            let ImportedStep::Segment(segment) = step else {
                panic!("expected a segment");
            };
            let _ = segment;
        }
        let ImportedStep::Segment(watts) = &steps[1] else {
            panic!("expected a segment");
        };
        assert_eq!(
            watts.target,
            ImportedTarget::Power(TargetSpec::Power(Target::Absolute(Watt::new(240).unwrap())))
        );
        let ImportedStep::Segment(percent) = &steps[3] else {
            panic!("expected a segment");
        };
        assert_eq!(
            percent.target,
            ImportedTarget::Power(TargetSpec::Power(Target::PercentFtp(80)))
        );
        // An id that is neither a number nor a string fails the read.
        assert!(
            workouts_from_body(r#"[ { "id": null, "workout_doc": { "steps": [] } } ]"#).is_none()
        );
        assert!(
            workouts_from_body(r#"[ { "id": true, "workout_doc": { "steps": [] } } ]"#).is_none()
        );
    }
}

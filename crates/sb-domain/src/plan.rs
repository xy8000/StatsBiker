//! Workout templates and the session plan (WKT-02, WKT-06…WKT-10).
//!
//! A template is the parsed file: ordered segments, at most one repeat group
//! and targets in absolute watts or `% FTP`. The plan is the adjusted object
//! the session executes: the block queue with the repeat count already applied.
//! Pre-start adjustments only change that repeat count; everything else is
//! derived from the template, so what the preview shows is exactly what starts
//! (WKT-10).

use crate::error::DomainError;
use crate::scale::{FtpScale, ResolvedTarget};
use crate::workout::{Target, Watt};

/// The lowest repeat count WKT-08 allows: warm-up, one block, cool-down.
pub const MIN_REPEATS: u16 = 1;
/// The highest repeat count WKT-08 allows; `+` is disabled here.
pub const MAX_REPEATS: u16 = 99;

/// The lowest target cadence a template may declare, in rpm (§8.2, WKT-02):
/// below it the rider is standing still, not following a cadence target.
pub const CADENCE_MIN_RPM: u8 = 20;
/// The highest target cadence a template may declare, in rpm (§8.2, WKT-02):
/// no rider holds a cadence target above this, so a file claiming one is
/// invalid rather than a very fast workout.
pub const CADENCE_MAX_RPM: u8 = 200;

/// A stable template identity. The starter library uses readable slugs; the
/// value is the athlete's library key, never the display name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkoutId(String);

impl WorkoutId {
    pub fn new(id: impl Into<String>) -> Result<Self, DomainError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(DomainError::EmptyWorkoutId);
        }
        Ok(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for WorkoutId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a segment is for: it carries the preview and the interval table label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SegmentKind {
    Warmup,
    Work,
    Recovery,
    Steady,
    Cooldown,
}

impl SegmentKind {
    /// The lower-case name the UI contract carries.
    pub fn as_str(self) -> &'static str {
        match self {
            SegmentKind::Warmup => "warmup",
            SegmentKind::Work => "work",
            SegmentKind::Recovery => "recovery",
            SegmentKind::Steady => "steady",
            SegmentKind::Cooldown => "cooldown",
        }
    }
}

/// A target as the template declares it: one power value or a ramp between
/// two values. Both endpoints may be absolute watts or a percentage of FTP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetSpec {
    Power(Target),
    Ramp { from: Target, to: Target },
}

impl TargetSpec {
    /// The target the block starts at: the steady value or the ramp's start.
    pub fn start_value(&self) -> Target {
        match self {
            TargetSpec::Power(target) => *target,
            TargetSpec::Ramp { from, .. } => *from,
        }
    }

    /// The target as per-mille of `ftp` — the profile's `heightPermille` and
    /// the live overview's (WKT-03, LIVE-11, ADR-0006).
    ///
    /// A ramp is drawn as its mean height, the way [`Plan::total_work_kj`]
    /// integrates it: the mean of its two endpoint heights, rounded half-up.
    pub fn permille_of(&self, ftp: Watt) -> u32 {
        match self {
            TargetSpec::Power(target) => target.permille_of(ftp),
            TargetSpec::Ramp { from, to } => {
                (from.permille_of(ftp) + to.permille_of(ftp)).div_ceil(2)
            }
        }
    }

    /// The target's two endpoints as per-mille of `ftp`, in declared order.
    ///
    /// A steady block is `(height, height)` (its [`Self::permille_of`]); a
    /// ramp is its start and end height, so the profile and the live overview
    /// can draw the slope between them instead of a flat step at the mean
    /// (ADR-0008). The mean stays the zone and progress-bar height.
    pub fn permille_range_of(&self, ftp: Watt) -> (u32, u32) {
        let [from, to] = self.endpoints();
        (from.permille_of(ftp), to.permille_of(ftp))
    }

    pub(crate) fn validate(self) -> Result<(), DomainError> {
        for target in self.endpoints() {
            if let Target::PercentFtp(percent) = target
                && percent > 250
            {
                return Err(DomainError::PercentOutOfRange(percent));
            }
        }
        Ok(())
    }

    fn endpoints(&self) -> [Target; 2] {
        match self {
            TargetSpec::Power(target) => [*target, *target],
            TargetSpec::Ramp { from, to } => [*from, *to],
        }
    }
}

/// One segment of a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub kind: SegmentKind,
    pub label: String,
    pub duration_s: u32,
    pub target: TargetSpec,
    pub cadence_rpm: Option<u8>,
}

impl Segment {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.duration_s == 0 {
            return Err(DomainError::ZeroDuration);
        }
        if let Some(rpm) = self
            .cadence_rpm
            .filter(|rpm| !(CADENCE_MIN_RPM..=CADENCE_MAX_RPM).contains(rpm))
        {
            return Err(DomainError::CadenceOutOfRange(rpm));
        }
        self.target.validate()
    }
}

/// The one adjustable repeat group of a template (WKT-06, §8.2). `between`
/// is the recovery placed **between** repetitions and never after the last
/// one, which is what keeps a template's warm-up and cool-down fixed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatGroup {
    pub label: String,
    pub repeats: u16,
    pub block: Vec<Segment>,
    pub between: Option<Segment>,
}

impl RepeatGroup {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !(MIN_REPEATS..=MAX_REPEATS).contains(&self.repeats) {
            return Err(DomainError::RepeatCountOutOfRange(self.repeats));
        }
        if self.block.is_empty() {
            return Err(DomainError::InvalidTemplate("repeat block is empty"));
        }
        for segment in &self.block {
            segment.validate()?;
        }
        if let Some(between) = &self.between {
            between.validate()?;
        }
        Ok(())
    }
}

/// A template part: a fixed segment or the repeat group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplatePart {
    Segment(Segment),
    Repeat(RepeatGroup),
}

/// A parsed workout template (WKT-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkoutTemplate {
    pub id: WorkoutId,
    pub name: String,
    pub description: String,
    pub starter: bool,
    pub slot_minutes: Option<u16>,
    pub parts: Vec<TemplatePart>,
}

impl WorkoutTemplate {
    pub fn new(
        id: WorkoutId,
        name: impl Into<String>,
        description: impl Into<String>,
        starter: bool,
        slot_minutes: Option<u16>,
        parts: Vec<TemplatePart>,
    ) -> Result<Self, DomainError> {
        let template = Self {
            id,
            name: name.into(),
            description: description.into(),
            starter,
            slot_minutes,
            parts,
        };
        template.validate()?;
        Ok(template)
    }

    /// Validate the §8.2 rules this model can carry: a non-empty name, at
    /// least one segment, at most one repeat group, valid durations, repeat
    /// counts, cadences and percentage targets (WKT-13).
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.name.trim().is_empty() {
            return Err(DomainError::InvalidTemplate("name is empty"));
        }
        if self.parts.is_empty() {
            return Err(DomainError::EmptyTemplate);
        }
        let mut repeats = 0usize;
        for part in &self.parts {
            match part {
                TemplatePart::Segment(segment) => segment.validate()?,
                TemplatePart::Repeat(group) => {
                    repeats += 1;
                    if repeats > 1 {
                        return Err(DomainError::MultipleRepeatGroups);
                    }
                    group.validate()?;
                }
            }
        }
        Ok(())
    }

    pub fn repeat_group(&self) -> Option<&RepeatGroup> {
        self.parts.iter().find_map(|part| match part {
            TemplatePart::Repeat(group) => Some(group),
            TemplatePart::Segment(_) => None,
        })
    }

    /// Build the plan with the template's own repeat count.
    pub fn default_plan(&self) -> Result<Plan, DomainError> {
        build_plan(self, None)
    }
}

/// One block in the session queue. `index` is the block's position in the
/// executed plan, zero-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub index: usize,
    pub label: String,
    pub kind: SegmentKind,
    pub duration_s: u32,
    pub target: TargetSpec,
    pub cadence_rpm: Option<u8>,
}

/// The deterministic checksum of the adjusted plan (WKT-10).
///
/// Preview and execution compute it over the same plan object: the same
/// template and repeat count yield the same value before and after Start,
/// while any change to what executes (block order, durations, targets,
/// cadence, repeat count) yields another one. It is an FNV-1a 64-bit digest
/// over the canonical encoding [`Plan::checksum`] documents, rendered as
/// `fnv1a64:` and 16 lower-case hex digits.
///
/// The FTP scale is deliberately absent: WKT-19 keeps the plan, its
/// percentages and its checksum unchanged while the ride's scale steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlanChecksum(u64);

impl PlanChecksum {
    /// The 64-bit digest.
    pub const fn value(self) -> u64 {
        self.0
    }

    /// Parse the canonical text form `fnv1a64:<16 lower-case hex digits>`.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix("fnv1a64:")?;
        if hex.len() != 16
            || !hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        {
            return None;
        }
        u64::from_str_radix(hex, 16).ok().map(Self)
    }
}

impl std::fmt::Display for PlanChecksum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fnv1a64:{:016x}", self.0)
    }
}

/// The adjusted plan the session executes (WKT-10). The block queue is
/// already expanded; the percentages stay as the template wrote them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub workout_id: WorkoutId,
    pub name: String,
    pub repeat_count: Option<u16>,
    pub blocks: Vec<Block>,
    pub total_duration_s: u32,
}

impl Plan {
    /// The deterministic checksum of this adjusted plan (WKT-10, BE-25).
    ///
    /// The canonical byte encoding fed to FNV-1a 64-bit is, in order: the
    /// domain tag `sb-plan-v1\0`; the workout id (u32 length + UTF-8 bytes);
    /// the repeat count (tag 0 = none, 1 = some, then a u16); the block count
    /// (u32); then every block in plan order — its index (u64), kind (one
    /// byte), duration (u32), target (one tag byte for power/ramp, then each
    /// endpoint as a one-byte absolute/percent tag plus a u16) and optional
    /// cadence (tag 0 = none, 1 = some, then a u8). Integers are
    /// little-endian; labels and the display name are not hashed because
    /// they never change what executes.
    pub fn checksum(&self) -> PlanChecksum {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"sb-plan-v1\0");
        push_len_prefixed(&mut bytes, self.workout_id.as_str());
        match self.repeat_count {
            None => bytes.push(0),
            Some(count) => {
                bytes.push(1);
                bytes.extend_from_slice(&count.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&(self.blocks.len() as u32).to_le_bytes());
        for block in &self.blocks {
            bytes.extend_from_slice(&(block.index as u64).to_le_bytes());
            bytes.push(kind_code(block.kind));
            bytes.extend_from_slice(&block.duration_s.to_le_bytes());
            match &block.target {
                TargetSpec::Power(target) => {
                    bytes.push(0);
                    encode_target(&mut bytes, *target);
                }
                TargetSpec::Ramp { from, to } => {
                    bytes.push(1);
                    encode_target(&mut bytes, *from);
                    encode_target(&mut bytes, *to);
                }
            }
            match block.cadence_rpm {
                None => bytes.push(0),
                Some(rpm) => {
                    bytes.push(1);
                    bytes.push(rpm);
                }
            }
        }
        PlanChecksum(fnv1a64(&bytes))
    }
    pub fn block(&self, index: usize) -> Option<&Block> {
        self.blocks.get(index)
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// Estimated total work in kJ at this scale (WKT-09). A ramp is integrated
    /// as the mean of its resolved endpoints; absolute targets are untouched.
    pub fn total_work_kj(&self, scale: &FtpScale) -> Result<u32, DomainError> {
        let mut joules: u64 = 0;
        for block in &self.blocks {
            let resolved: ResolvedTarget = scale.resolve_spec(&block.target)?;
            joules += u64::from(resolved.average().value()) * u64::from(block.duration_s);
        }
        Ok(((joules + 500) / 1_000) as u32)
    }
}

/// Build the session plan for a template with an optional repeat-count
/// override (WKT-06). A count outside `1..=99` is refused (WKT-08), and an
/// override on a template with no repeat group is refused too.
pub fn build_plan(
    template: &WorkoutTemplate,
    repeat_override: Option<u16>,
) -> Result<Plan, DomainError> {
    template.validate()?;

    let repeat_group = template.repeat_group();
    let repeat_count = match (repeat_override, repeat_group) {
        (Some(_), None) => return Err(DomainError::NoRepeatGroup),
        (Some(count), Some(_)) => {
            validate_repeat_count(count)?;
            Some(count)
        }
        (None, Some(group)) => {
            validate_repeat_count(group.repeats)?;
            Some(group.repeats)
        }
        (None, None) => None,
    };

    let mut blocks = Vec::new();
    for part in &template.parts {
        match part {
            TemplatePart::Segment(segment) => push_block(&mut blocks, segment),
            TemplatePart::Repeat(group) => {
                let count = repeat_count.expect("a repeat group has a repeat count");
                for repetition in 0..count {
                    for segment in &group.block {
                        push_block(&mut blocks, segment);
                    }
                    if repetition + 1 < count
                        && let Some(between) = &group.between
                    {
                        push_block(&mut blocks, between);
                    }
                }
            }
        }
    }

    let total_duration_s = blocks.iter().map(|block| block.duration_s).sum();
    Ok(Plan {
        workout_id: template.id.clone(),
        name: template.name.clone(),
        repeat_count,
        blocks,
        total_duration_s,
    })
}

fn push_len_prefixed(buf: &mut Vec<u8>, value: &str) {
    buf.extend_from_slice(&(value.len() as u32).to_le_bytes());
    buf.extend_from_slice(value.as_bytes());
}

fn kind_code(kind: SegmentKind) -> u8 {
    match kind {
        SegmentKind::Warmup => 0,
        SegmentKind::Work => 1,
        SegmentKind::Recovery => 2,
        SegmentKind::Steady => 3,
        SegmentKind::Cooldown => 4,
    }
}

fn encode_target(buf: &mut Vec<u8>, target: Target) {
    match target {
        Target::Absolute(watts) => {
            buf.push(0);
            buf.extend_from_slice(&watts.value().to_le_bytes());
        }
        Target::PercentFtp(percent) => {
            buf.push(1);
            buf.extend_from_slice(&percent.to_le_bytes());
        }
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn validate_repeat_count(count: u16) -> Result<(), DomainError> {
    if (MIN_REPEATS..=MAX_REPEATS).contains(&count) {
        Ok(())
    } else {
        Err(DomainError::RepeatCountOutOfRange(count))
    }
}

fn push_block(blocks: &mut Vec<Block>, segment: &Segment) {
    let index = blocks.len();
    blocks.push(Block {
        index,
        label: segment.label.clone(),
        kind: segment.kind,
        duration_s: segment.duration_s,
        target: segment.target,
        cadence_rpm: segment.cadence_rpm,
    });
}

/// Resolve a block's target at the given scale (WKT-19). Kept here so callers
/// never duplicate the percentage arithmetic.
pub fn resolve_block(block: &Block, scale: &FtpScale) -> Result<Watt, DomainError> {
    Ok(scale.resolve_spec(&block.target)?.start())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pct(percent: u16) -> TargetSpec {
        TargetSpec::Power(Target::PercentFtp(percent))
    }

    fn segment(kind: SegmentKind, label: &str, duration_s: u32, target: TargetSpec) -> Segment {
        Segment {
            kind,
            label: label.into(),
            duration_s,
            target,
            cadence_rpm: None,
        }
    }

    fn simple_template() -> WorkoutTemplate {
        WorkoutTemplate::new(
            WorkoutId::new("test-4x8").unwrap(),
            "4 × 8 threshold",
            "Four eight-minute threshold blocks.",
            false,
            None,
            vec![
                TemplatePart::Segment(segment(SegmentKind::Warmup, "Warm-up", 600, pct(50))),
                TemplatePart::Repeat(RepeatGroup {
                    label: "Threshold".into(),
                    repeats: 4,
                    block: vec![
                        segment(SegmentKind::Work, "Work", 480, pct(100)),
                        segment(SegmentKind::Recovery, "Recovery", 240, pct(55)),
                    ],
                    between: None,
                }),
                TemplatePart::Segment(segment(SegmentKind::Cooldown, "Cool-down", 360, pct(50))),
            ],
        )
        .unwrap()
    }

    #[test]
    fn repeat_count_expands_the_queue_and_derives_duration() {
        let template = simple_template();
        let plan = build_plan(&template, None).unwrap();
        assert_eq!(plan.repeat_count, Some(4));
        assert_eq!(plan.blocks.len(), 1 + 4 * 2 + 1);
        assert_eq!(plan.total_duration_s, 600 + 4 * 720 + 360);
        assert_eq!(plan.blocks[0].index, 0);
        assert_eq!(plan.blocks.last().unwrap().index, 9);

        let six = build_plan(&template, Some(6)).unwrap();
        assert_eq!(six.total_duration_s, 600 + 6 * 720 + 360);
        assert_eq!(six.blocks.len(), 1 + 6 * 2 + 1);
        assert_eq!(six.repeat_count, Some(6));
    }

    #[test]
    fn a_between_segment_is_only_between_repeats() {
        let mut block = vec![segment(SegmentKind::Work, "Work", 60, pct(100))];
        block.push(segment(SegmentKind::Recovery, "Recovery", 30, pct(50)));
        let template = WorkoutTemplate::new(
            WorkoutId::new("between").unwrap(),
            "Between",
            "Two blocks with a gap between.",
            false,
            None,
            vec![TemplatePart::Repeat(RepeatGroup {
                label: "Set".into(),
                repeats: 3,
                block,
                between: Some(segment(SegmentKind::Recovery, "Gap", 120, pct(55))),
            })],
        )
        .unwrap();
        let plan = template.default_plan().unwrap();
        assert_eq!(plan.blocks.len(), 3 * 2 + 2);
        assert_eq!(plan.total_duration_s, 3 * 90 + 2 * 120);
        assert_eq!(plan.blocks.last().unwrap().kind, SegmentKind::Recovery);
        assert_eq!(plan.blocks.last().unwrap().duration_s, 30);
    }

    #[test]
    fn repeat_bounds_are_refused_and_a_missing_group_is_refused() {
        let template = simple_template();
        assert_eq!(
            build_plan(&template, Some(0)).unwrap_err(),
            DomainError::RepeatCountOutOfRange(0)
        );
        assert_eq!(
            build_plan(&template, Some(100)).unwrap_err(),
            DomainError::RepeatCountOutOfRange(100)
        );
        let fixed = WorkoutTemplate::new(
            WorkoutId::new("fixed").unwrap(),
            "Fixed",
            "No repeat group here.",
            false,
            None,
            vec![TemplatePart::Segment(segment(
                SegmentKind::Steady,
                "Steady",
                600,
                pct(70),
            ))],
        )
        .unwrap();
        assert_eq!(
            build_plan(&fixed, Some(2)).unwrap_err(),
            DomainError::NoRepeatGroup
        );
        let plan = build_plan(&fixed, None).unwrap();
        assert_eq!(plan.repeat_count, None);
        assert_eq!(plan.blocks.len(), 1);
    }

    #[test]
    fn a_second_repeat_group_fails_to_load() {
        let result = WorkoutTemplate::new(
            WorkoutId::new("two-groups").unwrap(),
            "Two groups",
            "Invalid template.",
            false,
            None,
            vec![
                TemplatePart::Repeat(RepeatGroup {
                    label: "One".into(),
                    repeats: 2,
                    block: vec![segment(SegmentKind::Work, "Work", 60, pct(100))],
                    between: None,
                }),
                TemplatePart::Repeat(RepeatGroup {
                    label: "Two".into(),
                    repeats: 2,
                    block: vec![segment(SegmentKind::Work, "Work", 60, pct(100))],
                    between: None,
                }),
            ],
        );
        assert_eq!(result.unwrap_err(), DomainError::MultipleRepeatGroups);
    }

    #[test]
    fn work_estimate_resolves_percentages_against_the_scale() {
        let template = simple_template();
        let plan = template.default_plan().unwrap();
        let scale = FtpScale::starting_at(Watt::new(200).unwrap(), 0);
        // 600 s at 100 W + 4 × (480 s at 200 W + 240 s at 110 W) + 360 s at 100 W
        // = 60 000 + 4 × (96 000 + 26 400) + 36 000 = 585 600 J = 586 kJ.
        assert_eq!(plan.total_work_kj(&scale).unwrap(), 586);
    }

    #[test]
    fn a_segment_cadence_outside_the_band_fails_to_load() {
        let mut work = segment(SegmentKind::Work, "Work", 60, pct(100));
        work.cadence_rpm = Some(CADENCE_MIN_RPM);
        assert!(work.validate().is_ok());
        work.cadence_rpm = Some(CADENCE_MAX_RPM);
        assert!(work.validate().is_ok());
        work.cadence_rpm = Some(CADENCE_MIN_RPM - 1);
        assert_eq!(
            work.validate().unwrap_err(),
            DomainError::CadenceOutOfRange(19)
        );
        work.cadence_rpm = Some(CADENCE_MAX_RPM + 1);
        assert_eq!(
            work.validate().unwrap_err(),
            DomainError::CadenceOutOfRange(201)
        );
        work.cadence_rpm = None;
        assert!(work.validate().is_ok(), "no cadence target is always valid");
    }

    #[test]
    fn the_plan_checksum_is_deterministic_and_follows_every_execution_field() {
        let template = simple_template();
        let plan = build_plan(&template, Some(4)).unwrap();
        let checksum = plan.checksum();
        assert_eq!(
            checksum,
            build_plan(&template, Some(4)).unwrap().checksum(),
            "the same template and repeat count always give the same checksum"
        );
        let text = checksum.to_string();
        assert!(text.starts_with("fnv1a64:"), "{text}");
        assert_eq!(text.len(), "fnv1a64:".len() + 16);
        assert_eq!(PlanChecksum::parse(&text), Some(checksum));
        assert_eq!(PlanChecksum::parse("fnv1a64:XYZ"), None);
        assert_eq!(PlanChecksum::parse("00000000000000000"), None);

        // Every WKT-08/WKT-10 adjustment changes it: the repeat count itself,
        // a duration, a target, a cadence and the block order.
        assert_ne!(
            checksum,
            build_plan(&template, Some(5)).unwrap().checksum(),
            "a changed repeat count changes the checksum"
        );
        let mut longer = plan.clone();
        longer.blocks[0].duration_s += 1;
        assert_ne!(checksum, longer.checksum(), "a duration change counts");
        let mut harder = plan.clone();
        harder.blocks[2].target = pct(101);
        assert_ne!(checksum, harder.checksum(), "a target change counts");
        let mut cadence = plan.clone();
        cadence.blocks[2].cadence_rpm = Some(90);
        assert_ne!(checksum, cadence.checksum(), "a cadence change counts");
        let mut swapped = plan.clone();
        swapped.blocks.swap(0, 1);
        assert_ne!(
            checksum,
            swapped.checksum(),
            "the block order is part of the checksum"
        );
        let mut renamed = plan.clone();
        renamed.blocks[0].label = "Another label".into();
        assert_eq!(
            checksum,
            renamed.checksum(),
            "a label changes what is shown, not what executes"
        );
    }

    #[test]
    fn the_plan_checksum_ignores_the_ride_scale() {
        // WKT-19 / NFR-59: the plan, its percentages and its checksum do not
        // change when the athlete's FTP or the ride's scale changes — the
        // checksum is a property of the plan object alone.
        let template = simple_template();
        let plan = template.default_plan().unwrap();
        let a = FtpScale::starting_at(Watt::new(200).unwrap(), 0);
        let b = FtpScale::starting_at(Watt::new(300).unwrap(), 30);
        assert_ne!(a.effective_ftp(), b.effective_ftp());
        assert_eq!(plan.checksum(), template.default_plan().unwrap().checksum());
    }

    #[test]
    fn a_target_spec_is_a_height_in_permille_with_ramps_at_their_mean() {
        let ftp = Watt::new(200).unwrap();
        assert_eq!(pct(90).permille_of(ftp), 900);
        assert_eq!(
            TargetSpec::Power(Target::Absolute(Watt::new(150).unwrap())).permille_of(ftp),
            750,
            "an absolute target is its share of the FTP"
        );
        assert_eq!(
            TargetSpec::Ramp {
                from: Target::PercentFtp(50),
                to: Target::PercentFtp(75),
            }
            .permille_of(ftp),
            625,
            "a ramp is the mean of its endpoint heights"
        );
        assert_eq!(
            TargetSpec::Ramp {
                from: Target::PercentFtp(55),
                to: Target::PercentFtp(60),
            }
            .permille_of(ftp),
            575,
            "the mean rounds half-up"
        );
    }

    #[test]
    fn a_target_specs_endpoint_heights_keep_a_ramp_apart_from_its_mean() {
        let ftp = Watt::new(225).unwrap();
        // A ramp's endpoints are the declared percentages as per-mille, never
        // the mean `permille_of` gives for the zone and the progress bar.
        let over_under = TargetSpec::Ramp {
            from: Target::PercentFtp(55),
            to: Target::PercentFtp(70),
        };
        assert_eq!(over_under.permille_range_of(ftp), (550, 700));
        assert_eq!(over_under.permille_of(ftp), 625);

        // A steady target is its own height on both sides.
        assert_eq!(pct(90).permille_of(ftp), 900);
        assert_eq!(pct(90).permille_range_of(ftp), (900, 900));
        assert_eq!(
            TargetSpec::Power(Target::Absolute(Watt::new(180).unwrap())).permille_range_of(ftp),
            (800, 800),
            "an absolute steady target is its share of the FTP"
        );

        // An absolute ramp resolves both endpoints against the FTP, half-up
        // (137 W of 250 W = 54.8 % → 548, 175 W = 70 % → 700); the mean stays
        // the half-up mean of the two endpoint heights.
        let absolute = TargetSpec::Ramp {
            from: Target::Absolute(Watt::new(137).unwrap()),
            to: Target::Absolute(Watt::new(175).unwrap()),
        };
        let ftp250 = Watt::new(250).unwrap();
        assert_eq!(absolute.permille_range_of(ftp250), (548, 700));
        assert_eq!(absolute.permille_of(ftp250), 624);

        // A descending ramp keeps its declared direction.
        let descending = TargetSpec::Ramp {
            from: Target::PercentFtp(70),
            to: Target::PercentFtp(55),
        };
        assert_eq!(descending.permille_range_of(ftp), (700, 550));
    }

    #[test]
    fn a_workout_id_must_not_be_blank_and_displays_as_written() {
        assert_eq!(WorkoutId::new("").unwrap_err(), DomainError::EmptyWorkoutId);
        assert_eq!(
            WorkoutId::new("   ").unwrap_err(),
            DomainError::EmptyWorkoutId,
            "a whitespace-only id is no library key"
        );
        let id = WorkoutId::new("test-4x8").unwrap();
        assert_eq!(id.as_str(), "test-4x8");
        assert_eq!(id.to_string(), "test-4x8", "Display is the library key");
    }

    #[test]
    fn every_segment_kind_names_itself_in_lower_case() {
        assert_eq!(SegmentKind::Warmup.as_str(), "warmup");
        assert_eq!(SegmentKind::Work.as_str(), "work");
        assert_eq!(SegmentKind::Recovery.as_str(), "recovery");
        assert_eq!(SegmentKind::Steady.as_str(), "steady");
        assert_eq!(SegmentKind::Cooldown.as_str(), "cooldown");
    }

    #[test]
    fn a_template_with_a_zero_duration_segment_is_refused() {
        let zero = segment(SegmentKind::Work, "Work", 0, pct(100));
        assert_eq!(zero.validate().unwrap_err(), DomainError::ZeroDuration);
        let result = WorkoutTemplate::new(
            WorkoutId::new("zero").unwrap(),
            "Zero",
            "A block with no duration.",
            false,
            None,
            vec![TemplatePart::Segment(zero)],
        );
        assert_eq!(result.unwrap_err(), DomainError::ZeroDuration);
    }

    #[test]
    fn a_repeat_group_outside_one_to_99_is_refused_at_load() {
        for repeats in [0u16, 100, u16::MAX] {
            let result = WorkoutTemplate::new(
                WorkoutId::new("bad-repeat").unwrap(),
                "Bad repeat",
                "Repeat count outside the WKT-08 band.",
                false,
                None,
                vec![TemplatePart::Repeat(RepeatGroup {
                    label: "Set".into(),
                    repeats,
                    block: vec![segment(SegmentKind::Work, "Work", 60, pct(100))],
                    between: None,
                })],
            );
            assert_eq!(
                result.unwrap_err(),
                DomainError::RepeatCountOutOfRange(repeats)
            );
        }
        // Both ends of 1..=99 are valid repeat counts.
        for repeats in [MIN_REPEATS, MAX_REPEATS] {
            let group = RepeatGroup {
                label: "Set".into(),
                repeats,
                block: vec![segment(SegmentKind::Work, "Work", 60, pct(100))],
                between: None,
            };
            assert_eq!(group.validate(), Ok(()), "{repeats} repeats are allowed");
        }
    }

    #[test]
    fn a_template_without_a_name_parts_or_repeat_block_is_refused() {
        let unnamed = WorkoutTemplate::new(
            WorkoutId::new("unnamed").unwrap(),
            "   ",
            "No name.",
            false,
            None,
            vec![TemplatePart::Segment(segment(
                SegmentKind::Steady,
                "Steady",
                60,
                pct(70),
            ))],
        );
        assert_eq!(
            unnamed.unwrap_err(),
            DomainError::InvalidTemplate("name is empty")
        );

        let empty = WorkoutTemplate::new(
            WorkoutId::new("empty").unwrap(),
            "Empty",
            "No parts.",
            false,
            None,
            vec![],
        );
        assert_eq!(empty.unwrap_err(), DomainError::EmptyTemplate);

        let empty_block = RepeatGroup {
            label: "Set".into(),
            repeats: 2,
            block: vec![],
            between: None,
        };
        assert_eq!(
            empty_block.validate().unwrap_err(),
            DomainError::InvalidTemplate("repeat block is empty")
        );
    }

    #[test]
    fn a_target_spec_starts_at_its_steady_value_or_the_ramps_from_endpoint() {
        let absolute = TargetSpec::Power(Target::Absolute(Watt::new(180).unwrap()));
        assert_eq!(
            absolute.start_value(),
            Target::Absolute(Watt::new(180).unwrap())
        );
        assert_eq!(pct(90).start_value(), Target::PercentFtp(90));
        let ramp_spec = TargetSpec::Ramp {
            from: Target::PercentFtp(50),
            to: Target::PercentFtp(100),
        };
        assert_eq!(
            ramp_spec.start_value(),
            Target::PercentFtp(50),
            "a ramp starts at its from endpoint, not its mean"
        );
    }

    #[test]
    fn the_plan_checksum_value_is_the_64_bit_digest_behind_its_text() {
        let plan = simple_template().default_plan().unwrap();
        let checksum = plan.checksum();
        let text = checksum.to_string();
        assert_eq!(
            PlanChecksum::parse(&text).unwrap().value(),
            checksum.value()
        );
        assert_eq!(format!("fnv1a64:{:016x}", checksum.value()), text);
        // A ramp and an absolute target reach the checksum as declared.
        let mut ramped = plan.clone();
        ramped.blocks[0].target = TargetSpec::Ramp {
            from: Target::PercentFtp(50),
            to: Target::PercentFtp(75),
        };
        assert_ne!(
            checksum,
            ramped.checksum(),
            "a ramp target differs from a steady one"
        );
        let mut absolute = plan.clone();
        absolute.blocks[0].target = TargetSpec::Power(Target::Absolute(Watt::new(100).unwrap()));
        assert_ne!(
            checksum,
            absolute.checksum(),
            "an absolute target differs from a percentage of the same watts"
        );
    }

    #[test]
    fn resolve_block_answers_the_blocks_starting_watts_at_the_scale() {
        let plan = simple_template().default_plan().unwrap();
        let scale = FtpScale::starting_at(Watt::new(200).unwrap(), 0);
        assert_eq!(
            resolve_block(&plan.blocks[0], &scale).unwrap(),
            Watt::new(100).unwrap(),
            "the warm-up asks for 50 % of 200 W"
        );
        let ramp = Block {
            index: 0,
            label: "Ramp".into(),
            kind: SegmentKind::Steady,
            duration_s: 60,
            target: TargetSpec::Ramp {
                from: Target::PercentFtp(50),
                to: Target::PercentFtp(100),
            },
            cadence_rpm: None,
        };
        assert_eq!(
            resolve_block(&ramp, &scale).unwrap(),
            Watt::new(100).unwrap(),
            "a ramp starts at its resolved start endpoint"
        );
        let absolute = Block {
            target: TargetSpec::Power(Target::Absolute(Watt::new(173).unwrap())),
            ..ramp.clone()
        };
        assert_eq!(
            resolve_block(&absolute, &scale).unwrap(),
            Watt::new(173).unwrap(),
            "an absolute target is not scaled"
        );
        let too_hard = Block {
            target: pct(251),
            ..ramp
        };
        assert_eq!(
            resolve_block(&too_hard, &scale).unwrap_err(),
            DomainError::PercentOutOfRange(251)
        );
    }
}

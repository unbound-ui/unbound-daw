use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MANIFEST_SCHEMA: &str = "TIMELINE_LOOP_PUNCH_BOUND_SPEC_V1";
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeUnit {
    Sample,
    Tick,
}

impl TimeUnit {
    pub fn label(self) -> &'static str {
        match self {
            Self::Sample => "采样点",
            Self::Tick => "节拍刻度",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpanBound {
    pub start: u64,
    pub end: u64,
}

impl SpanBound {
    pub fn new(start: u64, end: u64) -> Self {
        Self { start, end }
    }

    pub fn len(self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(self) -> bool {
        self.end <= self.start
    }

    pub fn is_inverted(self) -> bool {
        self.end < self.start
    }

    pub fn contains_point(self, point: u64) -> bool {
        point >= self.start && point < self.end
    }

    pub fn contains_span(self, inner: Self) -> bool {
        inner.start >= self.start && inner.end <= self.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        !self.is_empty() && !other.is_empty() && self.start < other.end && other.start < self.end
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let start = self.start.max(other.start);
        let end = self.end.min(other.end);
        if start < end {
            Some(Self { start, end })
        } else {
            None
        }
    }

    pub fn clamp_to(self, limit: Self) -> Self {
        let start = self.start.clamp(limit.start, limit.end);
        let end = self.end.clamp(limit.start, limit.end);
        if end < start {
            Self { start, end: start }
        } else {
            Self { start, end }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineLimits {
    pub unit: TimeUnit,
    pub timeline_end: u64,
    pub min_loop_len: u64,
    pub min_punch_len: u64,
    pub max_pre_roll_len: u64,
    pub max_post_roll_len: u64,
    pub sample_rate_hz: u32,
    pub ppq: u32,
}

impl TimelineLimits {
    pub fn default_samples(timeline_end: u64, sample_rate_hz: u32) -> Self {
        Self {
            unit: TimeUnit::Sample,
            timeline_end,
            min_loop_len: 1,
            min_punch_len: 1,
            max_pre_roll_len: timeline_end,
            max_post_roll_len: timeline_end,
            sample_rate_hz,
            ppq: 960,
        }
    }

    pub fn default_ticks(timeline_end: u64, ppq: u32) -> Self {
        Self {
            unit: TimeUnit::Tick,
            timeline_end,
            min_loop_len: 1,
            min_punch_len: 1,
            max_pre_roll_len: timeline_end,
            max_post_roll_len: timeline_end,
            sample_rate_hz: 48_000,
            ppq,
        }
    }

    pub fn timeline_span(self) -> SpanBound {
        SpanBound::new(0, self.timeline_end)
    }

    pub fn validate(self) -> Result<(), BoundError> {
        if self.timeline_end == 0 {
            return Err(BoundError::new(
                BoundViolationCode::InvalidLimits,
                "时间轴总长度必须大于零",
            ));
        }
        if self.min_loop_len == 0 || self.min_punch_len == 0 {
            return Err(BoundError::new(
                BoundViolationCode::InvalidLimits,
                "最小循环长度与最小穿入穿出长度必须大于零",
            ));
        }
        if self.min_loop_len > self.timeline_end {
            return Err(BoundError::new(
                BoundViolationCode::InvalidLimits,
                "最小循环长度不得超过时间轴总长度",
            ));
        }
        if self.min_punch_len > self.timeline_end {
            return Err(BoundError::new(
                BoundViolationCode::InvalidLimits,
                "最小穿入穿出长度不得超过时间轴总长度",
            ));
        }
        if self.sample_rate_hz == 0 || self.ppq == 0 {
            return Err(BoundError::new(
                BoundViolationCode::InvalidLimits,
                "采样率与每四分音符刻度数必须大于零",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegionSpec {
    pub enabled: bool,
    pub span: SpanBound,
    pub skip_mode: bool,
    pub repeat_limit: Option<u32>,
}

impl LoopRegionSpec {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            span: SpanBound::new(0, 0),
            skip_mode: false,
            repeat_limit: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchRegionSpec {
    pub enabled: bool,
    pub span: SpanBound,
    pub auto_record: bool,
    pub pre_roll_len: u64,
    pub post_roll_len: u64,
    pub link_to_loop: bool,
}

impl PunchRegionSpec {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            span: SpanBound::new(0, 0),
            auto_record: false,
            pre_roll_len: 0,
            post_roll_len: 0,
            link_to_loop: false,
        }
    }

    pub fn pre_roll_start(self) -> u64 {
        self.span.start.saturating_sub(self.pre_roll_len)
    }

    pub fn post_roll_end(self) -> u64 {
        self.span.end.saturating_add(self.post_roll_len)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverlapPolicy {
    AllowAny,
    RequireContainedInLoop,
    RequireOverlapWithLoop,
    ForbidOutsideLoopWhenLinked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverrunPolicy {
    Reject,
    ClampToTimeline,
    ClampToLoop,
    DisablePunch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopPunchSpec {
    pub limits: TimelineLimits,
    pub loop_region: LoopRegionSpec,
    pub punch_region: PunchRegionSpec,
    pub overlap_policy: OverlapPolicy,
    pub overrun_policy: OverrunPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NormalizedLoopPunchSpec {
    pub limits: TimelineLimits,
    pub loop_region: LoopRegionSpec,
    pub punch_region: PunchRegionSpec,
    pub overlap_policy: OverlapPolicy,
    pub overrun_policy: OverrunPolicy,
    pub adjusted_fields: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BoundViolationCode {
    InvalidLimits,
    LoopInverted,
    LoopEmpty,
    LoopTooShort,
    LoopOutOfTimeline,
    LoopRepeatZero,
    PunchInverted,
    PunchEmpty,
    PunchTooShort,
    PunchOutOfTimeline,
    PunchPreRollExceedsMax,
    PunchPreRollUnderflow,
    PunchPostRollExceedsMax,
    PunchPostRollOverflow,
    PunchLinkedWithoutLoop,
    PunchLinkedMismatch,
    PunchNotContainedInLoop,
    PunchNoOverlapWithLoop,
    SkipModeWithAutoPunchConflict,
    ManifestMismatch,
    ManifestFormatError,
}

impl BoundViolationCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidLimits => "INVALID_LIMITS",
            Self::LoopInverted => "LOOP_INVERTED",
            Self::LoopEmpty => "LOOP_EMPTY",
            Self::LoopTooShort => "LOOP_TOO_SHORT",
            Self::LoopOutOfTimeline => "LOOP_OUT_OF_TIMELINE",
            Self::LoopRepeatZero => "LOOP_REPEAT_ZERO",
            Self::PunchInverted => "PUNCH_INVERTED",
            Self::PunchEmpty => "PUNCH_EMPTY",
            Self::PunchTooShort => "PUNCH_TOO_SHORT",
            Self::PunchOutOfTimeline => "PUNCH_OUT_OF_TIMELINE",
            Self::PunchPreRollExceedsMax => "PUNCH_PRE_ROLL_EXCEEDS_MAX",
            Self::PunchPreRollUnderflow => "PUNCH_PRE_ROLL_UNDERFLOW",
            Self::PunchPostRollExceedsMax => "PUNCH_POST_ROLL_EXCEEDS_MAX",
            Self::PunchPostRollOverflow => "PUNCH_POST_ROLL_OVERFLOW",
            Self::PunchLinkedWithoutLoop => "PUNCH_LINKED_WITHOUT_LOOP",
            Self::PunchLinkedMismatch => "PUNCH_LINKED_MISMATCH",
            Self::PunchNotContainedInLoop => "PUNCH_NOT_CONTAINED_IN_LOOP",
            Self::PunchNoOverlapWithLoop => "PUNCH_NO_OVERLAP_WITH_LOOP",
            Self::SkipModeWithAutoPunchConflict => "SKIP_MODE_AUTO_PUNCH_CONFLICT",
            Self::ManifestMismatch => "MANIFEST_MISMATCH",
            Self::ManifestFormatError => "MANIFEST_FORMAT_ERROR",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundViolation {
    pub code: BoundViolationCode,
    pub field: &'static str,
    pub message: String,
}

impl BoundViolation {
    pub fn new(code: BoundViolationCode, field: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            field,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundError {
    pub code: BoundViolationCode,
    pub message: String,
}

impl BoundError {
    pub fn new(code: BoundViolationCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for BoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code.as_str(), self.message)
    }
}

impl Error for BoundError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportMode {
    Play,
    Record,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportState {
    pub playhead: u64,
    pub pass_index: u32,
    pub recording_active: bool,
    pub finished: bool,
}

impl TransportState {
    pub fn at(playhead: u64) -> Self {
        Self {
            playhead,
            pass_index: 0,
            recording_active: false,
            finished: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordSegment {
    pub pass_index: u32,
    pub start: u64,
    pub end: u64,
    pub wrap_split: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportStepOutcome {
    pub next_state: TransportState,
    pub wrapped_count: u32,
    pub entered_punch: bool,
    pub exited_punch: bool,
    pub segments: Vec<RecordSegment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPunchOverride {
    pub track_id: String,
    pub punch: PunchRegionSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSummary {
    pub track_count: usize,
    pub valid_tracks: usize,
    pub invalid_tracks: usize,
    pub violation_counts: BTreeMap<BoundViolationCode, usize>,
    pub invalid_track_ids: BTreeSet<String>,
    pub has_blocking_issues: bool,
}

pub fn validate_loop_punch_spec(spec: &LoopPunchSpec) -> Result<(), Vec<BoundViolation>> {
    let mut violations = Vec::new();
    if let Err(err) = spec.limits.validate() {
        violations.push(BoundViolation::new(err.code, "limits", err.message));
        return Err(violations);
    }

    let loop_r = spec.loop_region;
    let punch_r = spec.punch_region;
    let limits = spec.limits;

    if loop_r.enabled {
        if loop_r.span.is_inverted() {
            violations.push(BoundViolation::new(
                BoundViolationCode::LoopInverted,
                "loop_region.span",
                "循环区间终点小于起点",
            ));
        } else if loop_r.span.is_empty() {
            violations.push(BoundViolation::new(
                BoundViolationCode::LoopEmpty,
                "loop_region.span",
                "循环区间长度为空",
            ));
        } else if loop_r.span.len() < limits.min_loop_len {
            violations.push(BoundViolation::new(
                BoundViolationCode::LoopTooShort,
                "loop_region.span",
                format!(
                    "循环区间长度 {} 小于最小要求 {}",
                    loop_r.span.len(),
                    limits.min_loop_len
                ),
            ));
        }

        if loop_r.span.end > limits.timeline_end {
            violations.push(BoundViolation::new(
                BoundViolationCode::LoopOutOfTimeline,
                "loop_region.span",
                format!(
                    "循环区间终点 {} 超出时间轴边界 {}",
                    loop_r.span.end, limits.timeline_end
                ),
            ));
        }

        if let Some(limit) = loop_r.repeat_limit
            && limit == 0
        {
            violations.push(BoundViolation::new(
                BoundViolationCode::LoopRepeatZero,
                "loop_region.repeat_limit",
                "循环重复次数上限不得为零",
            ));
        }
    }

    if punch_r.enabled {
        if punch_r.span.is_inverted() {
            violations.push(BoundViolation::new(
                BoundViolationCode::PunchInverted,
                "punch_region.span",
                "穿入穿出区间终点小于起点",
            ));
        } else if punch_r.span.is_empty() {
            violations.push(BoundViolation::new(
                BoundViolationCode::PunchEmpty,
                "punch_region.span",
                "穿入穿出区间长度为空",
            ));
        } else if punch_r.span.len() < limits.min_punch_len {
            violations.push(BoundViolation::new(
                BoundViolationCode::PunchTooShort,
                "punch_region.span",
                format!(
                    "穿入穿出区间长度 {} 小于最小要求 {}",
                    punch_r.span.len(),
                    limits.min_punch_len
                ),
            ));
        }

        if punch_r.span.end > limits.timeline_end {
            violations.push(BoundViolation::new(
                BoundViolationCode::PunchOutOfTimeline,
                "punch_region.span",
                format!(
                    "穿入穿出区间终点 {} 超出时间轴边界 {}",
                    punch_r.span.end, limits.timeline_end
                ),
            ));
        }

        if punch_r.pre_roll_len > limits.max_pre_roll_len {
            violations.push(BoundViolation::new(
                BoundViolationCode::PunchPreRollExceedsMax,
                "punch_region.pre_roll_len",
                format!(
                    "预卷长度 {} 超出上限 {}",
                    punch_r.pre_roll_len, limits.max_pre_roll_len
                ),
            ));
        }

        if punch_r.pre_roll_len > punch_r.span.start {
            violations.push(BoundViolation::new(
                BoundViolationCode::PunchPreRollUnderflow,
                "punch_region.pre_roll_len",
                "预卷起点早于时间轴零点",
            ));
        }

        if punch_r.post_roll_len > limits.max_post_roll_len {
            violations.push(BoundViolation::new(
                BoundViolationCode::PunchPostRollExceedsMax,
                "punch_region.post_roll_len",
                format!(
                    "尾卷长度 {} 超出上限 {}",
                    punch_r.post_roll_len, limits.max_post_roll_len
                ),
            ));
        }

        if punch_r.post_roll_end() > limits.timeline_end {
            violations.push(BoundViolation::new(
                BoundViolationCode::PunchPostRollOverflow,
                "punch_region.post_roll_len",
                "尾卷终点超出时间轴边界",
            ));
        }

        if punch_r.link_to_loop {
            if !loop_r.enabled {
                violations.push(BoundViolation::new(
                    BoundViolationCode::PunchLinkedWithoutLoop,
                    "punch_region.link_to_loop",
                    "未启用循环区间时不得开启联动穿入穿出",
                ));
            } else if punch_r.span != loop_r.span {
                violations.push(BoundViolation::new(
                    BoundViolationCode::PunchLinkedMismatch,
                    "punch_region.span",
                    "联动模式下穿入穿出区间必须与循环区间完全一致",
                ));
            }
        }

        if loop_r.enabled && !loop_r.span.is_empty() && !punch_r.span.is_empty() {
            match spec.overlap_policy {
                OverlapPolicy::AllowAny => {}
                OverlapPolicy::RequireContainedInLoop => {
                    if !loop_r.span.contains_span(punch_r.span) {
                        violations.push(BoundViolation::new(
                            BoundViolationCode::PunchNotContainedInLoop,
                            "punch_region.span",
                            "穿入穿出区间必须完整落在循环区间内部",
                        ));
                    }
                }
                OverlapPolicy::RequireOverlapWithLoop => {
                    if !loop_r.span.overlaps(punch_r.span) {
                        violations.push(BoundViolation::new(
                            BoundViolationCode::PunchNoOverlapWithLoop,
                            "punch_region.span",
                            "穿入穿出区间必须与循环区间存在重叠",
                        ));
                    }
                }
                OverlapPolicy::ForbidOutsideLoopWhenLinked => {
                    if punch_r.link_to_loop && !loop_r.span.contains_span(punch_r.span) {
                        violations.push(BoundViolation::new(
                            BoundViolationCode::PunchNotContainedInLoop,
                            "punch_region.span",
                            "联动模式下禁止穿入穿出区间越出循环边界",
                        ));
                    }
                }
            }

            if loop_r.skip_mode && punch_r.auto_record && loop_r.span.contains_span(punch_r.span) {
                violations.push(BoundViolation::new(
                    BoundViolationCode::SkipModeWithAutoPunchConflict,
                    "loop_region.skip_mode",
                    "跳过模式循环会完全绕过其内部的自动穿入穿出录音区间",
                ));
            }
        }
    }

    if violations.is_empty() {
        Ok(())
    } else {
        Err(violations)
    }
}

pub fn normalize_loop_punch_spec(
    spec: &LoopPunchSpec,
) -> Result<NormalizedLoopPunchSpec, BoundError> {
    spec.limits.validate()?;
    let mut loop_r = spec.loop_region;
    let mut punch_r = spec.punch_region;
    let mut adjusted_fields: u32 = 0;

    if spec.overrun_policy == OverrunPolicy::Reject {
        if let Err(violations) = validate_loop_punch_spec(spec) {
            if let Some(first) = violations.first() {
                return Err(BoundError::new(first.code, first.message.clone()));
            }
            return Err(BoundError::new(
                BoundViolationCode::InvalidLimits,
                "循环与穿入穿出规范校验失败",
            ));
        }
        return Ok(NormalizedLoopPunchSpec {
            limits: spec.limits,
            loop_region: loop_r,
            punch_region: punch_r,
            overlap_policy: spec.overlap_policy,
            overrun_policy: spec.overrun_policy,
            adjusted_fields: 0,
        });
    }

    let timeline_span = spec.limits.timeline_span();
    if loop_r.enabled {
        let clamped = loop_r.span.clamp_to(timeline_span);
        if clamped != loop_r.span {
            loop_r.span = clamped;
            adjusted_fields = adjusted_fields.saturating_add(1);
        }
        if loop_r.repeat_limit == Some(0) {
            loop_r.repeat_limit = Some(1);
            adjusted_fields = adjusted_fields.saturating_add(1);
        }
    }

    if punch_r.enabled {
        if punch_r.link_to_loop && loop_r.enabled {
            if punch_r.span != loop_r.span {
                punch_r.span = loop_r.span;
                adjusted_fields = adjusted_fields.saturating_add(1);
            }
        } else if punch_r.link_to_loop && !loop_r.enabled {
            punch_r.link_to_loop = false;
            adjusted_fields = adjusted_fields.saturating_add(1);
        }

        match spec.overrun_policy {
            OverrunPolicy::Reject => {}
            OverrunPolicy::ClampToTimeline => {
                let clamped = punch_r.span.clamp_to(timeline_span);
                if clamped != punch_r.span {
                    punch_r.span = clamped;
                    adjusted_fields = adjusted_fields.saturating_add(1);
                }
            }
            OverrunPolicy::ClampToLoop => {
                let target = if loop_r.enabled {
                    loop_r.span
                } else {
                    timeline_span
                };
                let clamped = punch_r.span.clamp_to(target);
                if clamped != punch_r.span {
                    punch_r.span = clamped;
                    adjusted_fields = adjusted_fields.saturating_add(1);
                }
            }
            OverrunPolicy::DisablePunch => {
                let outside_timeline = punch_r.span.end > spec.limits.timeline_end
                    || punch_r.span.is_inverted()
                    || punch_r.span.is_empty();
                let outside_loop = loop_r.enabled
                    && spec.overlap_policy == OverlapPolicy::RequireContainedInLoop
                    && !loop_r.span.contains_span(punch_r.span);
                if outside_timeline || outside_loop {
                    punch_r.enabled = false;
                    adjusted_fields = adjusted_fields.saturating_add(1);
                }
            }
        }

        if punch_r.enabled {
            let max_pre = punch_r.span.start.min(spec.limits.max_pre_roll_len);
            if punch_r.pre_roll_len > max_pre {
                punch_r.pre_roll_len = max_pre;
                adjusted_fields = adjusted_fields.saturating_add(1);
            }
            let room_after = spec.limits.timeline_end.saturating_sub(punch_r.span.end);
            let max_post = room_after.min(spec.limits.max_post_roll_len);
            if punch_r.post_roll_len > max_post {
                punch_r.post_roll_len = max_post;
                adjusted_fields = adjusted_fields.saturating_add(1);
            }
        }
    }

    let candidate = LoopPunchSpec {
        limits: spec.limits,
        loop_region: loop_r,
        punch_region: punch_r,
        overlap_policy: spec.overlap_policy,
        overrun_policy: spec.overrun_policy,
    };

    if let Err(violations) = validate_loop_punch_spec(&candidate) {
        if let Some(first) = violations.first() {
            return Err(BoundError::new(first.code, first.message.clone()));
        }
        return Err(BoundError::new(
            BoundViolationCode::InvalidLimits,
            "规范化后的循环与穿入穿出配置仍不合法",
        ));
    }

    Ok(NormalizedLoopPunchSpec {
        limits: spec.limits,
        loop_region: loop_r,
        punch_region: punch_r,
        overlap_policy: spec.overlap_policy,
        overrun_policy: spec.overrun_policy,
        adjusted_fields,
    })
}

pub fn step_transport_window(
    spec: &NormalizedLoopPunchSpec,
    state: TransportState,
    mode: TransportMode,
    step_len: u64,
) -> TransportStepOutcome {
    let mut playhead = state.playhead.min(spec.limits.timeline_end);
    let mut pass_index = state.pass_index;
    let mut remaining = step_len;
    let mut wrapped_count: u32 = 0;
    let mut entered_punch = false;
    let mut exited_punch = false;
    let mut recording_active = state.recording_active;
    let mut finished = state.finished;
    let mut segments = Vec::new();
    let mut wrap_split = false;

    let loop_r = spec.loop_region;
    let punch_r = spec.punch_region;
    let punch_active_mode = punch_r.enabled && punch_r.auto_record && mode == TransportMode::Record;

    if finished || step_len == 0 {
        return TransportStepOutcome {
            next_state: TransportState {
                playhead,
                pass_index,
                recording_active,
                finished,
            },
            wrapped_count,
            entered_punch,
            exited_punch,
            segments,
        };
    }

    let mut iterations: u32 = 0;
    while remaining > 0 && iterations < 1024 {
        iterations = iterations.saturating_add(1);

        if loop_r.enabled && loop_r.skip_mode && playhead == loop_r.span.start {
            playhead = loop_r.span.end;
            wrap_split = true;
            continue;
        }

        let mut boundary = spec.limits.timeline_end;
        if loop_r.enabled {
            if !loop_r.skip_mode && playhead < loop_r.span.end {
                boundary = boundary.min(loop_r.span.end);
            } else if loop_r.skip_mode && playhead < loop_r.span.start {
                boundary = boundary.min(loop_r.span.start);
            }
        }

        let available = boundary.saturating_sub(playhead);
        if available == 0 {
            if loop_r.enabled && !loop_r.skip_mode && playhead == loop_r.span.end {
                let can_wrap = match loop_r.repeat_limit {
                    Some(limit) => pass_index.saturating_add(1) < limit,
                    None => true,
                };
                if can_wrap {
                    playhead = loop_r.span.start;
                    pass_index = pass_index.saturating_add(1);
                    wrapped_count = wrapped_count.saturating_add(1);
                    wrap_split = true;
                    continue;
                }
            }
            finished = true;
            break;
        }

        let advance = remaining.min(available);
        let chunk = SpanBound::new(playhead, playhead.saturating_add(advance));

        if mode == TransportMode::Record {
            if punch_active_mode {
                if let Some(hit) = chunk.intersection(punch_r.span) {
                    if !recording_active {
                        entered_punch = true;
                    }
                    recording_active = true;
                    segments.push(RecordSegment {
                        pass_index,
                        start: hit.start,
                        end: hit.end,
                        wrap_split,
                    });
                    if hit.end >= punch_r.span.end {
                        exited_punch = true;
                        recording_active = false;
                    }
                } else if recording_active {
                    exited_punch = true;
                    recording_active = false;
                }
            } else {
                recording_active = true;
                segments.push(RecordSegment {
                    pass_index,
                    start: chunk.start,
                    end: chunk.end,
                    wrap_split,
                });
            }
        } else {
            recording_active = false;
        }

        playhead = chunk.end;
        remaining = remaining.saturating_sub(advance);
        wrap_split = false;

        if loop_r.enabled && !loop_r.skip_mode && playhead == loop_r.span.end {
            let can_wrap = match loop_r.repeat_limit {
                Some(limit) => pass_index.saturating_add(1) < limit,
                None => true,
            };
            if can_wrap && remaining > 0 {
                playhead = loop_r.span.start;
                pass_index = pass_index.saturating_add(1);
                wrapped_count = wrapped_count.saturating_add(1);
                wrap_split = true;
            }
        } else if loop_r.enabled && loop_r.skip_mode && playhead == loop_r.span.start {
            playhead = loop_r.span.end;
            wrap_split = true;
        } else if playhead >= spec.limits.timeline_end {
            finished = true;
            break;
        }
    }

    TransportStepOutcome {
        next_state: TransportState {
            playhead,
            pass_index,
            recording_active,
            finished,
        },
        wrapped_count,
        entered_punch,
        exited_punch,
        segments,
    }
}

pub fn audit_track_punch_overrides(
    base: &LoopPunchSpec,
    overrides: &[TrackPunchOverride],
) -> AuditSummary {
    let mut valid_tracks: usize = 0;
    let mut invalid_tracks: usize = 0;
    let mut violation_counts: BTreeMap<BoundViolationCode, usize> = BTreeMap::new();
    let mut invalid_track_ids = BTreeSet::new();

    for entry in overrides {
        let mut candidate = *base;
        candidate.punch_region = entry.punch;
        match validate_loop_punch_spec(&candidate) {
            Ok(()) => {
                valid_tracks = valid_tracks.saturating_add(1);
            }
            Err(violations) => {
                invalid_tracks = invalid_tracks.saturating_add(1);
                invalid_track_ids.insert(entry.track_id.clone());
                for violation in violations {
                    let count = violation_counts.entry(violation.code).or_insert(0);
                    *count = (*count).saturating_add(1);
                }
            }
        }
    }

    AuditSummary {
        track_count: overrides.len(),
        valid_tracks,
        invalid_tracks,
        violation_counts,
        invalid_track_ids,
        has_blocking_issues: invalid_tracks > 0,
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn canonical_payload(spec: &NormalizedLoopPunchSpec) -> String {
    format!(
        "schema={};unit={};timeline_end={};min_loop={};min_punch={};loop_enabled={};loop_start={};loop_end={};loop_skip={};loop_repeat={};punch_enabled={};punch_start={};punch_end={};punch_auto={};pre_roll={};post_roll={};link_to_loop={};overlap={:?};overrun={:?};adjusted={}",
        MANIFEST_SCHEMA,
        spec.limits.unit.label(),
        spec.limits.timeline_end,
        spec.limits.min_loop_len,
        spec.limits.min_punch_len,
        spec.loop_region.enabled,
        spec.loop_region.span.start,
        spec.loop_region.span.end,
        spec.loop_region.skip_mode,
        spec.loop_region
            .repeat_limit
            .map_or_else(|| "inf".to_string(), |v| v.to_string()),
        spec.punch_region.enabled,
        spec.punch_region.span.start,
        spec.punch_region.span.end,
        spec.punch_region.auto_record,
        spec.punch_region.pre_roll_len,
        spec.punch_region.post_roll_len,
        spec.punch_region.link_to_loop,
        spec.overlap_policy,
        spec.overrun_policy,
        spec.adjusted_fields
    )
}

pub fn export_manifest(spec: &NormalizedLoopPunchSpec) -> String {
    let payload = canonical_payload(spec);
    let checksum = fnv1a_64(payload.as_bytes());
    format!("{payload};fnv1a64={checksum:016x}")
}

pub fn verify_manifest(spec: &NormalizedLoopPunchSpec, manifest: &str) -> Result<(), BoundError> {
    let Some((body, checksum_hex)) = manifest.rsplit_once(";fnv1a64=") else {
        return Err(BoundError::new(
            BoundViolationCode::ManifestFormatError,
            "清单缺少 fnv1a64 校验字段",
        ));
    };
    let expected_body = canonical_payload(spec);
    if body != expected_body {
        return Err(BoundError::new(
            BoundViolationCode::ManifestMismatch,
            "清单内容与当前规范化配置不一致",
        ));
    }
    let parsed_checksum = u64::from_str_radix(checksum_hex, 16).map_err(|_| {
        BoundError::new(
            BoundViolationCode::ManifestFormatError,
            "清单校验和格式不是合法十六进制",
        )
    })?;
    let actual_checksum = fnv1a_64(body.as_bytes());
    if parsed_checksum != actual_checksum {
        return Err(BoundError::new(
            BoundViolationCode::ManifestMismatch,
            "清单校验和不匹配，可能已被篡改",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

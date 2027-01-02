use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlipEditClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipEditSourceRange {
    pub source_total_frames: u64,
    pub window_start_frame: u64,
    pub window_length_frames: u64,
    pub pre_handle_min_frames: u64,
    pub post_handle_min_frames: u64,
}

impl SlipEditSourceRange {
    pub fn window_end_frame(&self) -> Option<u64> {
        self.window_start_frame
            .checked_add(self.window_length_frames)
    }

    pub fn min_allowed_start(&self) -> u64 {
        self.pre_handle_min_frames
    }

    pub fn max_allowed_start(&self) -> Option<u64> {
        self.source_total_frames
            .checked_sub(self.post_handle_min_frames)
            .and_then(|limit| limit.checked_sub(self.window_length_frames))
    }

    pub fn available_pre_handle(&self) -> u64 {
        self.window_start_frame
    }

    pub fn available_post_handle(&self) -> Option<u64> {
        let end = self.window_end_frame()?;
        self.source_total_frames.checked_sub(end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopBoundaryMode {
    #[default]
    Disabled,
    ClampToLoop,
    WrapWithinLoop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipLoopRegion {
    pub loop_start_frame: u64,
    pub loop_end_frame: u64,
    pub mode: LoopBoundaryMode,
}

impl SlipLoopRegion {
    pub fn disabled() -> Self {
        Self {
            loop_start_frame: 0,
            loop_end_frame: 0,
            mode: LoopBoundaryMode::Disabled,
        }
    }

    pub fn loop_length_frames(&self) -> Option<u64> {
        self.loop_end_frame.checked_sub(self.loop_start_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipEditClipSpec {
    pub clip_id: SlipEditClipId,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub source: SlipEditSourceRange,
    pub loop_region: SlipLoopRegion,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub locked: bool,
}

impl SlipEditClipSpec {
    pub fn timeline_length_frames(&self) -> Option<u64> {
        self.timeline_end_frame
            .checked_sub(self.timeline_start_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlipClampReason {
    Unclamped,
    ClampedToSourceStart,
    ClampedToSourceEnd,
    ClampedToPreHandle,
    ClampedToPostHandle,
    ClampedToLoopStart,
    ClampedToLoopEnd,
    WrappedWithinLoop,
}

impl SlipClampReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unclamped => "未触发钳位",
            Self::ClampedToSourceStart => "已钳位至源媒体起点",
            Self::ClampedToSourceEnd => "已钳位至源媒体终点",
            Self::ClampedToPreHandle => "已钳位至前置余量边界",
            Self::ClampedToPostHandle => "已钳位至后置余量边界",
            Self::ClampedToLoopStart => "已钳位至循环起点",
            Self::ClampedToLoopEnd => "已钳位至循环终点",
            Self::WrappedWithinLoop => "已在循环区间内回绕",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipClampOutcome {
    pub clip_id: SlipEditClipId,
    pub previous_start_frame: u64,
    pub requested_delta_frames: i64,
    pub applied_start_frame: u64,
    pub applied_end_frame: u64,
    pub effective_delta_frames: i64,
    pub available_pre_handle_frames: u64,
    pub available_post_handle_frames: u64,
    pub clamp_reason: SlipClampReason,
    pub fade_safe: bool,
}

impl SlipClampOutcome {
    pub fn was_clamped(&self) -> bool {
        !matches!(
            self.clamp_reason,
            SlipClampReason::Unclamped | SlipClampReason::WrappedWithinLoop
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipClampBatchReport {
    pub outcomes: BTreeMap<SlipEditClipId, SlipClampOutcome>,
    pub clamped_count: usize,
    pub wrapped_count: usize,
    pub unclamped_count: usize,
    pub clamp_reason_histogram: BTreeMap<SlipClampReason, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlipEditError {
    ClipLocked(SlipEditClipId),
    ZeroWindowLength(SlipEditClipId),
    TimelineRangeInvalid(SlipEditClipId),
    SourceLengthMismatch(SlipEditClipId),
    SourceBoundsExceeded(SlipEditClipId),
    HandleReservationExceeded(SlipEditClipId),
    LoopRegionInvalid(SlipEditClipId),
    LoopWindowTooShort(SlipEditClipId),
    FadeExceedsWindow(SlipEditClipId),
    FrameArithmeticOverflow(SlipEditClipId),
    BatchEmpty,
    DuplicateClipId(SlipEditClipId),
    InvariantViolation(SlipEditClipId),
}

impl fmt::Display for SlipEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ClipLocked(id) => {
                write!(f, "片段已锁定，无法执行内容滑动编辑（编号：{}）", id.0)
            }
            Self::ZeroWindowLength(id) => {
                write!(f, "片段可见窗口长度必须大于零（编号：{}）", id.0)
            }
            Self::TimelineRangeInvalid(id) => {
                write!(
                    f,
                    "时间线起止范围无效，结束帧必须大于起始帧（编号：{}）",
                    id.0
                )
            }
            Self::SourceLengthMismatch(id) => {
                write!(
                    f,
                    "时间线长度与源窗口长度不一致，无法保持非破坏性滑动（编号：{}）",
                    id.0
                )
            }
            Self::SourceBoundsExceeded(id) => {
                write!(f, "源起止点超出媒体总长度（编号：{}）", id.0)
            }
            Self::HandleReservationExceeded(id) => {
                write!(f, "预留余量与窗口长度之和超过媒体总长度（编号：{}）", id.0)
            }
            Self::LoopRegionInvalid(id) => {
                write!(
                    f,
                    "循环边界无效，结束点必须大于起始点且不超过媒体总长度（编号：{}）",
                    id.0
                )
            }
            Self::LoopWindowTooShort(id) => {
                write!(
                    f,
                    "循环区间长度小于片段窗口长度，无法在循环内完成钳位（编号：{}）",
                    id.0
                )
            }
            Self::FadeExceedsWindow(id) => {
                write!(f, "淡入与淡出长度之和超过片段窗口长度（编号：{}）", id.0)
            }
            Self::FrameArithmeticOverflow(id) => {
                write!(f, "帧位置计算发生溢出（编号：{}）", id.0)
            }
            Self::BatchEmpty => write!(f, "批量滑动校验列表为空"),
            Self::DuplicateClipId(id) => {
                write!(f, "批量滑动校验包含重复片段编号（编号：{}）", id.0)
            }
            Self::InvariantViolation(id) => {
                write!(f, "滑动编辑后置不变量校验失败（编号：{}）", id.0)
            }
        }
    }
}

impl std::error::Error for SlipEditError {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SlipEditClampLedger {
    latest_outcomes: BTreeMap<SlipEditClipId, SlipClampOutcome>,
    clamped_clips: BTreeSet<SlipEditClipId>,
}

impl SlipEditClampLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, outcome: SlipClampOutcome) {
        if outcome.was_clamped() {
            self.clamped_clips.insert(outcome.clip_id);
        } else {
            self.clamped_clips.remove(&outcome.clip_id);
        }
        self.latest_outcomes.insert(outcome.clip_id, outcome);
    }

    pub fn get(&self, clip_id: SlipEditClipId) -> Option<&SlipClampOutcome> {
        self.latest_outcomes.get(&clip_id)
    }

    pub fn clamped_clips(&self) -> &BTreeSet<SlipEditClipId> {
        &self.clamped_clips
    }

    pub fn total_recorded(&self) -> usize {
        self.latest_outcomes.len()
    }
}

struct EffectiveBounds {
    min_start: u64,
    max_start: u64,
    min_reason: SlipClampReason,
    max_reason: SlipClampReason,
}

fn validate_clip_spec_internal(spec: &SlipEditClipSpec) -> Result<(), SlipEditError> {
    let id = spec.clip_id;
    if spec.source.window_length_frames == 0 {
        return Err(SlipEditError::ZeroWindowLength(id));
    }
    let tl_len = spec
        .timeline_length_frames()
        .ok_or(SlipEditError::TimelineRangeInvalid(id))?;
    if tl_len == 0 {
        return Err(SlipEditError::TimelineRangeInvalid(id));
    }
    if tl_len != spec.source.window_length_frames {
        return Err(SlipEditError::SourceLengthMismatch(id));
    }
    let src_end = spec
        .source
        .window_end_frame()
        .ok_or(SlipEditError::FrameArithmeticOverflow(id))?;
    if src_end > spec.source.source_total_frames {
        return Err(SlipEditError::SourceBoundsExceeded(id));
    }
    let reserved = spec
        .source
        .pre_handle_min_frames
        .checked_add(spec.source.post_handle_min_frames)
        .and_then(|sum| sum.checked_add(spec.source.window_length_frames))
        .ok_or(SlipEditError::FrameArithmeticOverflow(id))?;
    if reserved > spec.source.source_total_frames {
        return Err(SlipEditError::HandleReservationExceeded(id));
    }
    let fade_sum = spec
        .fade_in_frames
        .checked_add(spec.fade_out_frames)
        .ok_or(SlipEditError::FrameArithmeticOverflow(id))?;
    if fade_sum > spec.source.window_length_frames {
        return Err(SlipEditError::FadeExceedsWindow(id));
    }
    match spec.loop_region.mode {
        LoopBoundaryMode::Disabled => {}
        LoopBoundaryMode::ClampToLoop | LoopBoundaryMode::WrapWithinLoop => {
            if spec.loop_region.loop_end_frame <= spec.loop_region.loop_start_frame
                || spec.loop_region.loop_end_frame > spec.source.source_total_frames
            {
                return Err(SlipEditError::LoopRegionInvalid(id));
            }
            let loop_len = spec
                .loop_region
                .loop_length_frames()
                .ok_or(SlipEditError::LoopRegionInvalid(id))?;
            if loop_len < spec.source.window_length_frames {
                return Err(SlipEditError::LoopWindowTooShort(id));
            }
            let handle_min = spec.source.min_allowed_start();
            let handle_max = spec
                .source
                .max_allowed_start()
                .ok_or(SlipEditError::HandleReservationExceeded(id))?;
            let loop_max = spec
                .loop_region
                .loop_end_frame
                .checked_sub(spec.source.window_length_frames)
                .ok_or(SlipEditError::LoopWindowTooShort(id))?;
            let eff_min = handle_min.max(spec.loop_region.loop_start_frame);
            let eff_max = handle_max.min(loop_max);
            if eff_min > eff_max {
                return Err(SlipEditError::LoopWindowTooShort(id));
            }
        }
    }
    Ok(())
}

pub fn validate_clip_spec(spec: &SlipEditClipSpec) -> Result<(), SlipEditError> {
    validate_clip_spec_internal(spec)
}

fn compute_effective_bounds(spec: &SlipEditClipSpec) -> Result<EffectiveBounds, SlipEditError> {
    let id = spec.clip_id;
    let handle_min = spec.source.min_allowed_start();
    let handle_max = spec
        .source
        .max_allowed_start()
        .ok_or(SlipEditError::HandleReservationExceeded(id))?;

    let base_min_reason = if spec.source.pre_handle_min_frames > 0 {
        SlipClampReason::ClampedToPreHandle
    } else {
        SlipClampReason::ClampedToSourceStart
    };
    let base_max_reason = if spec.source.post_handle_min_frames > 0 {
        SlipClampReason::ClampedToPostHandle
    } else {
        SlipClampReason::ClampedToSourceEnd
    };

    match spec.loop_region.mode {
        LoopBoundaryMode::Disabled => Ok(EffectiveBounds {
            min_start: handle_min,
            max_start: handle_max,
            min_reason: base_min_reason,
            max_reason: base_max_reason,
        }),
        LoopBoundaryMode::ClampToLoop | LoopBoundaryMode::WrapWithinLoop => {
            let loop_max = spec
                .loop_region
                .loop_end_frame
                .checked_sub(spec.source.window_length_frames)
                .ok_or(SlipEditError::LoopWindowTooShort(id))?;
            let (min_start, min_reason) = if spec.loop_region.loop_start_frame >= handle_min {
                (
                    spec.loop_region.loop_start_frame,
                    SlipClampReason::ClampedToLoopStart,
                )
            } else {
                (handle_min, base_min_reason)
            };
            let (max_start, max_reason) = if loop_max <= handle_max {
                (loop_max, SlipClampReason::ClampedToLoopEnd)
            } else {
                (handle_max, base_max_reason)
            };
            if min_start > max_start {
                return Err(SlipEditError::LoopWindowTooShort(id));
            }
            Ok(EffectiveBounds {
                min_start,
                max_start,
                min_reason,
                max_reason,
            })
        }
    }
}

pub fn preview_slip_edit(
    spec: &SlipEditClipSpec,
    delta_frames: i64,
) -> Result<SlipClampOutcome, SlipEditError> {
    let id = spec.clip_id;
    if spec.locked {
        return Err(SlipEditError::ClipLocked(id));
    }
    validate_clip_spec_internal(spec)?;
    let bounds = compute_effective_bounds(spec)?;

    let prev = spec.source.window_start_frame;
    let candidate = i128::from(prev) + i128::from(delta_frames);
    let min_i = i128::from(bounds.min_start);
    let max_i = i128::from(bounds.max_start);

    let (applied_start, clamp_reason) = match spec.loop_region.mode {
        LoopBoundaryMode::WrapWithinLoop => {
            if candidate >= min_i && candidate <= max_i {
                (candidate as u64, SlipClampReason::Unclamped)
            } else {
                let span = (max_i - min_i) + 1;
                let offset = (candidate - min_i).rem_euclid(span);
                ((min_i + offset) as u64, SlipClampReason::WrappedWithinLoop)
            }
        }
        LoopBoundaryMode::Disabled | LoopBoundaryMode::ClampToLoop => {
            if candidate < min_i {
                (bounds.min_start, bounds.min_reason)
            } else if candidate > max_i {
                (bounds.max_start, bounds.max_reason)
            } else {
                (candidate as u64, SlipClampReason::Unclamped)
            }
        }
    };

    let applied_end = applied_start
        .checked_add(spec.source.window_length_frames)
        .ok_or(SlipEditError::FrameArithmeticOverflow(id))?;
    let available_post = spec
        .source
        .source_total_frames
        .checked_sub(applied_end)
        .ok_or(SlipEditError::SourceBoundsExceeded(id))?;
    let eff_delta_i128 = i128::from(applied_start) - i128::from(prev);
    let effective_delta_frames =
        i64::try_from(eff_delta_i128).map_err(|_| SlipEditError::FrameArithmeticOverflow(id))?;
    let fade_sum = spec
        .fade_in_frames
        .checked_add(spec.fade_out_frames)
        .ok_or(SlipEditError::FrameArithmeticOverflow(id))?;

    Ok(SlipClampOutcome {
        clip_id: id,
        previous_start_frame: prev,
        requested_delta_frames: delta_frames,
        applied_start_frame: applied_start,
        applied_end_frame: applied_end,
        effective_delta_frames,
        available_pre_handle_frames: applied_start,
        available_post_handle_frames: available_post,
        clamp_reason,
        fade_safe: fade_sum <= spec.source.window_length_frames,
    })
}

pub fn apply_slip_edit(
    spec: &mut SlipEditClipSpec,
    delta_frames: i64,
) -> Result<SlipClampOutcome, SlipEditError> {
    let outcome = preview_slip_edit(spec, delta_frames)?;
    spec.source.window_start_frame = outcome.applied_start_frame;
    Ok(outcome)
}

pub fn apply_slip_edit_batch(
    clips: &mut [SlipEditClipSpec],
    delta_frames: i64,
) -> Result<SlipClampBatchReport, SlipEditError> {
    if clips.is_empty() {
        return Err(SlipEditError::BatchEmpty);
    }

    let mut seen_ids = BTreeSet::new();
    let mut planned = Vec::with_capacity(clips.len());
    for clip in clips.iter() {
        if !seen_ids.insert(clip.clip_id) {
            return Err(SlipEditError::DuplicateClipId(clip.clip_id));
        }
        let outcome = preview_slip_edit(clip, delta_frames)?;
        planned.push(outcome);
    }

    let mut outcomes = BTreeMap::new();
    let mut clamp_reason_histogram = BTreeMap::new();
    let mut clamped_count = 0usize;
    let mut wrapped_count = 0usize;
    let mut unclamped_count = 0usize;

    for (clip, outcome) in clips.iter_mut().zip(planned.into_iter()) {
        clip.source.window_start_frame = outcome.applied_start_frame;
        match outcome.clamp_reason {
            SlipClampReason::Unclamped => unclamped_count += 1,
            SlipClampReason::WrappedWithinLoop => wrapped_count += 1,
            _ => clamped_count += 1,
        }
        let entry = clamp_reason_histogram
            .entry(outcome.clamp_reason)
            .or_insert(0);
        *entry += 1;
        outcomes.insert(outcome.clip_id, outcome);
    }

    Ok(SlipClampBatchReport {
        outcomes,
        clamped_count,
        wrapped_count,
        unclamped_count,
        clamp_reason_histogram,
    })
}

pub fn verify_slip_invariants(
    before: &SlipEditClipSpec,
    after: &SlipEditClipSpec,
    outcome: &SlipClampOutcome,
) -> Result<(), SlipEditError> {
    let id = before.clip_id;
    if after.clip_id != id
        || after.timeline_start_frame != before.timeline_start_frame
        || after.timeline_end_frame != before.timeline_end_frame
        || after.source.window_length_frames != before.source.window_length_frames
        || after.source.window_start_frame != outcome.applied_start_frame
    {
        return Err(SlipEditError::InvariantViolation(id));
    }
    validate_clip_spec_internal(after)?;
    let bounds = compute_effective_bounds(after)?;
    if after.source.window_start_frame < bounds.min_start
        || after.source.window_start_frame > bounds.max_start
    {
        return Err(SlipEditError::InvariantViolation(id));
    }
    if outcome.available_pre_handle_frames < after.source.pre_handle_min_frames
        || outcome.available_post_handle_frames < after.source.post_handle_min_frames
    {
        return Err(SlipEditError::InvariantViolation(id));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlipBoundaryMode {
    ClampToSourceBounds,
    WrapAroundLoop,
    RejectOutOfBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlipClampReason {
    WithinBounds,
    ClampedToSourceStart,
    ClampedToSourceEnd,
    WrappedWithinLoop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlipEditError {
    InvalidSourceBounds,
    TrimMarginExceedsSpan,
    InvalidClipDuration,
    DurationExceedsUsableSpan,
    InvalidLoopWindow,
    LoopOutsideSourceBounds,
    ClipLocked,
    OffsetOutOfBounds,
    ClipNotFound,
    DuplicateClipId,
    Overflow,
    EmptyHistory,
}

impl fmt::Display for SlipEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourceBounds => write!(f, "素材源起止边界无效，结束帧必须大于起始帧"),
            Self::TrimMarginExceedsSpan => write!(f, "最小修剪余量超出素材源可用总长度"),
            Self::InvalidClipDuration => write!(f, "片段时间轴时长无效，必须大于零帧"),
            Self::DurationExceedsUsableSpan => write!(f, "片段时长超出素材源可用有效范围"),
            Self::InvalidLoopWindow => write!(f, "循环区间无效，循环终点必须大于循环起点"),
            Self::LoopOutsideSourceBounds => write!(f, "循环区间超出素材源有效边界"),
            Self::ClipLocked => write!(f, "片段已锁定，禁止执行内容滑动编辑"),
            Self::OffsetOutOfBounds => write!(f, "滑动目标偏移量超出素材源起止边界"),
            Self::ClipNotFound => write!(f, "未找到指定编号的时间轴片段"),
            Self::DuplicateClipId => write!(f, "片段编号重复，无法注册到滑动编辑引擎"),
            Self::Overflow => write!(f, "帧位置或偏移量计算发生整数溢出"),
            Self::EmptyHistory => write!(f, "滑动编辑历史记录为空，无法撤销"),
        }
    }
}

impl std::error::Error for SlipEditError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipSourceBounds {
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub min_trim_margin_frames: u64,
}

impl SlipSourceBounds {
    pub fn new(
        source_start_frame: u64,
        source_end_frame: u64,
        min_trim_margin_frames: u64,
    ) -> Result<Self, SlipEditError> {
        let bounds = Self {
            source_start_frame,
            source_end_frame,
            min_trim_margin_frames,
        };
        bounds.validate()?;
        Ok(bounds)
    }

    pub fn validate(&self) -> Result<(), SlipEditError> {
        if self.source_end_frame <= self.source_start_frame {
            return Err(SlipEditError::InvalidSourceBounds);
        }
        let raw_span = self.source_end_frame - self.source_start_frame;
        let doubled_margin = self
            .min_trim_margin_frames
            .checked_mul(2)
            .ok_or(SlipEditError::Overflow)?;
        if doubled_margin >= raw_span {
            return Err(SlipEditError::TrimMarginExceedsSpan);
        }
        Ok(())
    }

    pub fn effective_start_frame(&self) -> u64 {
        self.source_start_frame
            .saturating_add(self.min_trim_margin_frames)
    }

    pub fn effective_end_frame(&self) -> u64 {
        self.source_end_frame
            .saturating_sub(self.min_trim_margin_frames)
    }

    pub fn usable_span_frames(&self) -> u64 {
        self.effective_end_frame()
            .saturating_sub(self.effective_start_frame())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipLoopWindow {
    pub enabled: bool,
    pub loop_start_frame: u64,
    pub loop_end_frame: u64,
    pub sync_phase_on_slip: bool,
}

impl SlipLoopWindow {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            loop_start_frame: 0,
            loop_end_frame: 0,
            sync_phase_on_slip: false,
        }
    }

    pub fn validate(&self, bounds: &SlipSourceBounds) -> Result<(), SlipEditError> {
        if !self.enabled {
            return Ok(());
        }
        if self.loop_end_frame <= self.loop_start_frame {
            return Err(SlipEditError::InvalidLoopWindow);
        }
        let eff_start = bounds.effective_start_frame();
        let eff_end = bounds.effective_end_frame();
        if self.loop_start_frame < eff_start || self.loop_end_frame > eff_end {
            return Err(SlipEditError::LoopOutsideSourceBounds);
        }
        Ok(())
    }

    pub fn loop_length_frames(&self) -> u64 {
        if !self.enabled {
            return 0;
        }
        self.loop_end_frame.saturating_sub(self.loop_start_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipClipState {
    pub clip_id: u64,
    pub track_id: u64,
    pub timeline_start_frame: u64,
    pub timeline_duration_frames: u64,
    pub source_offset_frames: u64,
    pub bounds: SlipSourceBounds,
    pub loop_window: SlipLoopWindow,
    pub locked: bool,
}

impl SlipClipState {
    pub fn validate(&self) -> Result<(), SlipEditError> {
        self.bounds.validate()?;
        if self.timeline_duration_frames == 0 {
            return Err(SlipEditError::InvalidClipDuration);
        }
        let usable = self.bounds.usable_span_frames();
        if self.timeline_duration_frames > usable {
            return Err(SlipEditError::DurationExceedsUsableSpan);
        }
        self.loop_window.validate(&self.bounds)?;
        let min_offset = self.bounds.effective_start_frame();
        let max_offset = self.max_source_offset_frame()?;
        if self.source_offset_frames < min_offset || self.source_offset_frames > max_offset {
            return Err(SlipEditError::OffsetOutOfBounds);
        }
        let _ = self.timeline_end_frame()?;
        Ok(())
    }

    pub fn timeline_end_frame(&self) -> Result<u64, SlipEditError> {
        self.timeline_start_frame
            .checked_add(self.timeline_duration_frames)
            .ok_or(SlipEditError::Overflow)
    }

    pub fn source_visible_end_frame(&self) -> Result<u64, SlipEditError> {
        self.source_offset_frames
            .checked_add(self.timeline_duration_frames)
            .ok_or(SlipEditError::Overflow)
    }

    pub fn max_source_offset_frame(&self) -> Result<u64, SlipEditError> {
        let eff_end = self.bounds.effective_end_frame();
        if self.timeline_duration_frames > eff_end {
            return Err(SlipEditError::DurationExceedsUsableSpan);
        }
        Ok(eff_end - self.timeline_duration_frames)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipEditRequest {
    pub clip_id: u64,
    pub delta_frames: i64,
    pub boundary_mode: SlipBoundaryMode,
    pub preserve_loop_length: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipEditOutcome {
    pub clip_id: u64,
    pub previous_offset_frames: u64,
    pub applied_offset_frames: u64,
    pub requested_delta_frames: i64,
    pub applied_delta_frames: i64,
    pub timeline_start_unchanged: bool,
    pub timeline_duration_unchanged: bool,
    pub previous_loop_start_frame: u64,
    pub synced_loop_start_frame: u64,
    pub synced_loop_end_frame: u64,
    pub clamp_reason: SlipClampReason,
    pub was_clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipBatchReport {
    pub outcomes: Vec<SlipEditOutcome>,
    pub rejected: BTreeMap<u64, SlipEditError>,
    pub applied_count: usize,
    pub clamped_count: usize,
    pub wrapped_count: usize,
    pub rejected_count: usize,
    pub touched_tracks: BTreeSet<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipHistoryEntry {
    pub clip_id: u64,
    pub before_offset_frames: u64,
    pub after_offset_frames: u64,
    pub before_loop_start_frame: u64,
    pub after_loop_start_frame: u64,
    pub before_loop_end_frame: u64,
    pub after_loop_end_frame: u64,
}

fn sync_loop_bounds(
    loop_window: &SlipLoopWindow,
    bounds: &SlipSourceBounds,
    applied_delta: i64,
    preserve_loop_length: bool,
) -> Result<(u64, u64), SlipEditError> {
    if !loop_window.enabled || !loop_window.sync_phase_on_slip || applied_delta == 0 {
        return Ok((loop_window.loop_start_frame, loop_window.loop_end_frame));
    }
    let eff_start = i128::from(bounds.effective_start_frame());
    let eff_end = i128::from(bounds.effective_end_frame());
    let loop_len = i128::from(loop_window.loop_length_frames());
    let shifted_start = i128::from(loop_window.loop_start_frame)
        .checked_add(i128::from(applied_delta))
        .ok_or(SlipEditError::Overflow)?;
    if preserve_loop_length {
        let max_start = eff_end
            .checked_sub(loop_len)
            .ok_or(SlipEditError::Overflow)?;
        let clamped_start = shifted_start.clamp(eff_start, max_start);
        let clamped_end = clamped_start
            .checked_add(loop_len)
            .ok_or(SlipEditError::Overflow)?;
        let out_start = u64::try_from(clamped_start).map_err(|_| SlipEditError::Overflow)?;
        let out_end = u64::try_from(clamped_end).map_err(|_| SlipEditError::Overflow)?;
        Ok((out_start, out_end))
    } else {
        let cur_end = i128::from(loop_window.loop_end_frame);
        let max_start = cur_end.saturating_sub(1).max(eff_start);
        let clamped_start = shifted_start.clamp(eff_start, max_start);
        let out_start = u64::try_from(clamped_start).map_err(|_| SlipEditError::Overflow)?;
        Ok((out_start, loop_window.loop_end_frame))
    }
}

pub fn evaluate_slip_edit(
    clip: &SlipClipState,
    request: &SlipEditRequest,
) -> Result<SlipEditOutcome, SlipEditError> {
    clip.validate()?;
    if clip.locked {
        return Err(SlipEditError::ClipLocked);
    }

    let min_offset = clip.bounds.effective_start_frame();
    let max_offset = clip.max_source_offset_frame()?;
    let min_i128 = i128::from(min_offset);
    let max_i128 = i128::from(max_offset);
    let prev_i128 = i128::from(clip.source_offset_frames);
    let target_i128 = prev_i128
        .checked_add(i128::from(request.delta_frames))
        .ok_or(SlipEditError::Overflow)?;

    let (applied_offset, clamp_reason, was_clamped) = match request.boundary_mode {
        SlipBoundaryMode::ClampToSourceBounds => {
            if target_i128 < min_i128 {
                (min_offset, SlipClampReason::ClampedToSourceStart, true)
            } else if target_i128 > max_i128 {
                (max_offset, SlipClampReason::ClampedToSourceEnd, true)
            } else {
                let offset = u64::try_from(target_i128).map_err(|_| SlipEditError::Overflow)?;
                (offset, SlipClampReason::WithinBounds, false)
            }
        }
        SlipBoundaryMode::RejectOutOfBounds => {
            if target_i128 < min_i128 || target_i128 > max_i128 {
                return Err(SlipEditError::OffsetOutOfBounds);
            }
            let offset = u64::try_from(target_i128).map_err(|_| SlipEditError::Overflow)?;
            (offset, SlipClampReason::WithinBounds, false)
        }
        SlipBoundaryMode::WrapAroundLoop => {
            if !clip.loop_window.enabled {
                if target_i128 < min_i128 {
                    (min_offset, SlipClampReason::ClampedToSourceStart, true)
                } else if target_i128 > max_i128 {
                    (max_offset, SlipClampReason::ClampedToSourceEnd, true)
                } else {
                    let offset = u64::try_from(target_i128).map_err(|_| SlipEditError::Overflow)?;
                    (offset, SlipClampReason::WithinBounds, false)
                }
            } else {
                let loop_start = i128::from(clip.loop_window.loop_start_frame);
                let loop_end = i128::from(clip.loop_window.loop_end_frame);
                let wrap_upper = loop_end.min(max_i128.saturating_add(1));
                if wrap_upper <= loop_start {
                    if target_i128 < min_i128 {
                        (min_offset, SlipClampReason::ClampedToSourceStart, true)
                    } else if target_i128 > max_i128 {
                        (max_offset, SlipClampReason::ClampedToSourceEnd, true)
                    } else {
                        let offset =
                            u64::try_from(target_i128).map_err(|_| SlipEditError::Overflow)?;
                        (offset, SlipClampReason::WithinBounds, false)
                    }
                } else {
                    let span = wrap_upper - loop_start;
                    let rel = target_i128
                        .checked_sub(loop_start)
                        .ok_or(SlipEditError::Overflow)?;
                    let wrapped_rel = rel.rem_euclid(span);
                    let wrapped_i128 = loop_start
                        .checked_add(wrapped_rel)
                        .ok_or(SlipEditError::Overflow)?;
                    let offset =
                        u64::try_from(wrapped_i128).map_err(|_| SlipEditError::Overflow)?;
                    let did_wrap = wrapped_i128 != target_i128;
                    let reason = if did_wrap {
                        SlipClampReason::WrappedWithinLoop
                    } else {
                        SlipClampReason::WithinBounds
                    };
                    (offset, reason, did_wrap)
                }
            }
        }
    };

    let applied_delta_i128 = i128::from(applied_offset)
        .checked_sub(prev_i128)
        .ok_or(SlipEditError::Overflow)?;
    let applied_delta_frames =
        i64::try_from(applied_delta_i128).map_err(|_| SlipEditError::Overflow)?;

    let (synced_loop_start, synced_loop_end) = match request.boundary_mode {
        SlipBoundaryMode::WrapAroundLoop if clip.loop_window.enabled => (
            clip.loop_window.loop_start_frame,
            clip.loop_window.loop_end_frame,
        ),
        _ => sync_loop_bounds(
            &clip.loop_window,
            &clip.bounds,
            applied_delta_frames,
            request.preserve_loop_length,
        )?,
    };

    Ok(SlipEditOutcome {
        clip_id: clip.clip_id,
        previous_offset_frames: clip.source_offset_frames,
        applied_offset_frames: applied_offset,
        requested_delta_frames: request.delta_frames,
        applied_delta_frames,
        timeline_start_unchanged: true,
        timeline_duration_unchanged: true,
        previous_loop_start_frame: clip.loop_window.loop_start_frame,
        synced_loop_start_frame: synced_loop_start,
        synced_loop_end_frame: synced_loop_end,
        clamp_reason,
        was_clamped,
    })
}

#[derive(Debug, Clone, Default)]
pub struct SlipEditEngine {
    clips: BTreeMap<u64, SlipClipState>,
    history: Vec<SlipHistoryEntry>,
}

impl SlipEditEngine {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
            history: Vec::new(),
        }
    }

    pub fn register_clip(&mut self, clip: SlipClipState) -> Result<(), SlipEditError> {
        clip.validate()?;
        if self.clips.contains_key(&clip.clip_id) {
            return Err(SlipEditError::DuplicateClipId);
        }
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn get_clip(&self, clip_id: u64) -> Option<&SlipClipState> {
        self.clips.get(&clip_id)
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    pub fn preview_slip(
        &self,
        request: &SlipEditRequest,
    ) -> Result<SlipEditOutcome, SlipEditError> {
        let clip = self
            .clips
            .get(&request.clip_id)
            .ok_or(SlipEditError::ClipNotFound)?;
        evaluate_slip_edit(clip, request)
    }

    pub fn apply_slip(
        &mut self,
        request: &SlipEditRequest,
    ) -> Result<SlipEditOutcome, SlipEditError> {
        let clip = self
            .clips
            .get_mut(&request.clip_id)
            .ok_or(SlipEditError::ClipNotFound)?;
        let outcome = evaluate_slip_edit(clip, request)?;
        let entry = SlipHistoryEntry {
            clip_id: clip.clip_id,
            before_offset_frames: clip.source_offset_frames,
            after_offset_frames: outcome.applied_offset_frames,
            before_loop_start_frame: clip.loop_window.loop_start_frame,
            after_loop_start_frame: outcome.synced_loop_start_frame,
            before_loop_end_frame: clip.loop_window.loop_end_frame,
            after_loop_end_frame: outcome.synced_loop_end_frame,
        };
        clip.source_offset_frames = outcome.applied_offset_frames;
        clip.loop_window.loop_start_frame = outcome.synced_loop_start_frame;
        clip.loop_window.loop_end_frame = outcome.synced_loop_end_frame;
        self.history.push(entry);
        Ok(outcome)
    }

    pub fn apply_batch(&mut self, requests: &[SlipEditRequest]) -> SlipBatchReport {
        let mut outcomes = Vec::new();
        let mut rejected = BTreeMap::new();
        let mut clamped_count = 0usize;
        let mut wrapped_count = 0usize;
        let mut touched_tracks = BTreeSet::new();

        for request in requests {
            match self.apply_slip(request) {
                Ok(outcome) => {
                    if let Some(clip) = self.clips.get(&request.clip_id) {
                        touched_tracks.insert(clip.track_id);
                    }
                    match outcome.clamp_reason {
                        SlipClampReason::ClampedToSourceStart
                        | SlipClampReason::ClampedToSourceEnd => clamped_count += 1,
                        SlipClampReason::WrappedWithinLoop => wrapped_count += 1,
                        SlipClampReason::WithinBounds => {}
                    }
                    outcomes.push(outcome);
                }
                Err(err) => {
                    rejected.insert(request.clip_id, err);
                }
            }
        }

        let applied_count = outcomes.len();
        let rejected_count = rejected.len();

        SlipBatchReport {
            outcomes,
            rejected,
            applied_count,
            clamped_count,
            wrapped_count,
            rejected_count,
            touched_tracks,
        }
    }

    pub fn undo_last(&mut self) -> Result<SlipHistoryEntry, SlipEditError> {
        let entry = self.history.pop().ok_or(SlipEditError::EmptyHistory)?;
        let clip = self
            .clips
            .get_mut(&entry.clip_id)
            .ok_or(SlipEditError::ClipNotFound)?;
        clip.source_offset_frames = entry.before_offset_frames;
        clip.loop_window.loop_start_frame = entry.before_loop_start_frame;
        clip.loop_window.loop_end_frame = entry.before_loop_end_frame;
        Ok(entry)
    }

    pub fn compute_max_left_slip(&self, clip_id: u64) -> Result<u64, SlipEditError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(SlipEditError::ClipNotFound)?;
        clip.validate()?;
        Ok(clip
            .source_offset_frames
            .saturating_sub(clip.bounds.effective_start_frame()))
    }

    pub fn compute_max_right_slip(&self, clip_id: u64) -> Result<u64, SlipEditError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(SlipEditError::ClipNotFound)?;
        clip.validate()?;
        let max_offset = clip.max_source_offset_frame()?;
        Ok(max_offset.saturating_sub(clip.source_offset_frames))
    }
}

#[cfg(test)]
mod tests;

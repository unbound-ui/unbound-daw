use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimelineTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimelineClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceAssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EditGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceBoundaryMode {
    #[default]
    Clamp,
    WrapModulo,
    RejectOutOfBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadePreservePolicy {
    #[default]
    PreserveDuration,
    KeepProportional,
    ClearOnBoundaryWrap,
    ClampToHandle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkedSlipPolicy {
    #[default]
    AtomicAllOrNothing,
    SkipLockedTracks,
    ClampGroupDelta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlipClampReason {
    None,
    HitLowerBound,
    HitUpperBound,
    WrappedForward,
    WrappedBackward,
    FadeClampedToClip,
    FadeClampedToHandle,
    FadeClearedOnWrap,
    SkippedLockedTrack,
    SkippedFrozenTrack,
    SkippedLockedClip,
    GroupDeltaClamped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlipEditError {
    EmptyClipDuration(TimelineClipId),
    ClipExceedsSource {
        clip_id: TimelineClipId,
        duration: u64,
        available: u64,
    },
    InvalidTrimBounds {
        clip_id: TimelineClipId,
        min_offset: u64,
        max_offset: u64,
    },
    InvalidLoopRange {
        clip_id: TimelineClipId,
        loop_start: u64,
        loop_end: u64,
        source_total: u64,
    },
    InvalidFadeBudget {
        clip_id: TimelineClipId,
        fade_in: u64,
        fade_out: u64,
        duration: u64,
    },
    OffsetOutOfBounds {
        clip_id: TimelineClipId,
        requested: i128,
        min_offset: u64,
        max_offset: u64,
    },
    TrackProtected(TimelineTrackId),
    ClipSlipLocked(TimelineClipId),
    ClipNotFound(TimelineClipId),
    DuplicateClipId(TimelineClipId),
    ArithmeticOverflow(TimelineClipId),
    EmptyHistory,
    EmptyRedoStack,
    InvalidHistoryCapacity,
    InvalidFadeRatioPercent(u8),
    NoEligibleClipsInGroup(EditGroupId),
    EmptyTargetSelection,
}

impl fmt::Display for SlipEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipDuration(id) => {
                write!(f, "片段 {} 时长必须大于零", id.0)
            }
            Self::ClipExceedsSource {
                clip_id,
                duration,
                available,
            } => {
                write!(
                    f,
                    "片段 {} 时长 {} 超过可用源素材长度 {}",
                    clip_id.0, duration, available
                )
            }
            Self::InvalidTrimBounds {
                clip_id,
                min_offset,
                max_offset,
            } => {
                write!(
                    f,
                    "片段 {} 裁剪边界无效：最小偏移 {} 大于最大偏移 {}",
                    clip_id.0, min_offset, max_offset
                )
            }
            Self::InvalidLoopRange {
                clip_id,
                loop_start,
                loop_end,
                source_total,
            } => {
                write!(
                    f,
                    "片段 {} 循环区间 [{}, {}) 相对于源长度 {} 无效",
                    clip_id.0, loop_start, loop_end, source_total
                )
            }
            Self::InvalidFadeBudget {
                clip_id,
                fade_in,
                fade_out,
                duration,
            } => {
                write!(
                    f,
                    "片段 {} 淡入 {} 与淡出 {} 之和超过片段时长 {}",
                    clip_id.0, fade_in, fade_out, duration
                )
            }
            Self::OffsetOutOfBounds {
                clip_id,
                requested,
                min_offset,
                max_offset,
            } => {
                write!(
                    f,
                    "片段 {} 请求偏移 {} 超出允许区间 [{}, {}]",
                    clip_id.0, requested, min_offset, max_offset
                )
            }
            Self::TrackProtected(track_id) => {
                write!(f, "轨道 {} 已锁定或已冻结，无法执行滑动编辑", track_id.0)
            }
            Self::ClipSlipLocked(clip_id) => {
                write!(f, "片段 {} 已锁定内容偏移，无法执行滑动编辑", clip_id.0)
            }
            Self::ClipNotFound(clip_id) => {
                write!(f, "找不到指定片段 {}", clip_id.0)
            }
            Self::DuplicateClipId(clip_id) => {
                write!(f, "片段标识 {} 重复", clip_id.0)
            }
            Self::ArithmeticOverflow(clip_id) => {
                write!(f, "片段 {} 偏移计算发生算术溢出", clip_id.0)
            }
            Self::EmptyHistory => {
                write!(f, "撤销栈已空，没有可撤销的滑动快照")
            }
            Self::EmptyRedoStack => {
                write!(f, "重做栈已空，没有可重做的滑动快照")
            }
            Self::InvalidHistoryCapacity => {
                write!(f, "撤销历史容量必须大于零")
            }
            Self::InvalidFadeRatioPercent(pct) => {
                write!(f, "淡化占比上限 {} 无效，必须在 1 至 100 之间", pct)
            }
            Self::NoEligibleClipsInGroup(group_id) => {
                write!(f, "编辑组 {} 中没有可执行滑动的片段", group_id.0)
            }
            Self::EmptyTargetSelection => {
                write!(f, "滑动编辑目标选区为空")
            }
        }
    }
}

impl Error for SlipEditError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipClipSpec {
    pub clip_id: TimelineClipId,
    pub track_id: TimelineTrackId,
    pub source_id: SourceAssetId,
    pub group_id: Option<EditGroupId>,
    pub timeline_start_frames: u64,
    pub timeline_duration_frames: u64,
    pub source_offset_frames: u64,
    pub source_total_frames: u64,
    pub loop_start_frames: u64,
    pub loop_end_frames: u64,
    pub pre_handle_min_frames: u64,
    pub post_handle_reserve_frames: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub loop_enabled: bool,
    pub track_locked: bool,
    pub track_frozen: bool,
    pub slip_locked: bool,
}

impl SlipClipSpec {
    pub fn timeline_end_frames(&self) -> Result<u64, SlipEditError> {
        self.timeline_start_frames
            .checked_add(self.timeline_duration_frames)
            .ok_or(SlipEditError::ArithmeticOverflow(self.clip_id))
    }

    pub fn is_track_protected(&self) -> bool {
        self.track_locked || self.track_frozen
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrimOffsetBounds {
    pub min_offset_frames: u64,
    pub max_offset_frames: u64,
    pub available_pre_handle: u64,
    pub available_post_handle: u64,
    pub loop_span_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipFadeOutcome {
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub was_clamped: bool,
    pub was_cleared: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipClipOutcome {
    pub clip_id: TimelineClipId,
    pub track_id: TimelineTrackId,
    pub before_offset_frames: u64,
    pub after_offset_frames: u64,
    pub requested_delta_frames: i64,
    pub applied_delta_frames: i64,
    pub wrapped_cycles: i64,
    pub fade_outcome: SlipFadeOutcome,
    pub reasons: BTreeSet<SlipClampReason>,
    pub skipped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipUndoDelta {
    pub clip_id: TimelineClipId,
    pub track_id: TimelineTrackId,
    pub before_offset_frames: u64,
    pub after_offset_frames: u64,
    pub before_fade_in_frames: u64,
    pub after_fade_in_frames: u64,
    pub before_fade_out_frames: u64,
    pub after_fade_out_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipUndoSnapshot {
    pub snapshot_id: SnapshotId,
    pub label_zh: String,
    pub base_revision: u64,
    pub next_revision: u64,
    pub deltas: BTreeMap<TimelineClipId, SlipUndoDelta>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipUndoPlan {
    pub snapshots: Vec<SlipUndoSnapshot>,
    pub redo_stack: Vec<SlipUndoSnapshot>,
    pub max_depth: usize,
    pub current_revision: u64,
    pub next_snapshot_id: u64,
}

impl SlipUndoPlan {
    pub fn new(max_depth: usize) -> Result<Self, SlipEditError> {
        if max_depth == 0 {
            return Err(SlipEditError::InvalidHistoryCapacity);
        }
        Ok(Self {
            snapshots: Vec::new(),
            redo_stack: Vec::new(),
            max_depth,
            current_revision: 0,
            next_snapshot_id: 1,
        })
    }

    pub fn push_snapshot(
        &mut self,
        label_zh: String,
        deltas: BTreeMap<TimelineClipId, SlipUndoDelta>,
    ) -> SlipUndoSnapshot {
        let base_revision = self.current_revision;
        let next_revision = base_revision.saturating_add(1);
        let snapshot = SlipUndoSnapshot {
            snapshot_id: SnapshotId(self.next_snapshot_id),
            label_zh,
            base_revision,
            next_revision,
            deltas,
        };
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        self.current_revision = next_revision;
        self.redo_stack.clear();
        if self.snapshots.len() >= self.max_depth {
            let overflow = self.snapshots.len() - self.max_depth + 1;
            self.snapshots.drain(0..overflow);
        }
        self.snapshots.push(snapshot.clone());
        snapshot
    }

    pub fn pop_undo(&mut self) -> Result<SlipUndoSnapshot, SlipEditError> {
        let snapshot = self.snapshots.pop().ok_or(SlipEditError::EmptyHistory)?;
        self.current_revision = snapshot.base_revision;
        self.redo_stack.push(snapshot.clone());
        Ok(snapshot)
    }

    pub fn pop_redo(&mut self) -> Result<SlipUndoSnapshot, SlipEditError> {
        let snapshot = self.redo_stack.pop().ok_or(SlipEditError::EmptyRedoStack)?;
        self.current_revision = snapshot.next_revision;
        self.snapshots.push(snapshot.clone());
        Ok(snapshot)
    }

    pub fn undo_len(&self) -> usize {
        self.snapshots.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipBatchRequest {
    pub label_zh: String,
    pub target_clips: BTreeSet<TimelineClipId>,
    pub group_filter: Option<EditGroupId>,
    pub delta_frames: i64,
    pub boundary_mode: SourceBoundaryMode,
    pub fade_policy: FadePreservePolicy,
    pub linked_policy: LinkedSlipPolicy,
    pub max_fade_ratio_percent: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipBatchPlan {
    pub label_zh: String,
    pub requested_delta_frames: i64,
    pub effective_delta_frames: i64,
    pub outcomes: BTreeMap<TimelineClipId, SlipClipOutcome>,
    pub affected_tracks: BTreeSet<TimelineTrackId>,
    pub skipped_tracks: BTreeSet<TimelineTrackId>,
    pub snapshot: SlipUndoSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipEditEngine {
    clips: BTreeMap<TimelineClipId, SlipClipSpec>,
    undo_plan: SlipUndoPlan,
}

impl SlipEditEngine {
    pub fn new(max_history_depth: usize) -> Result<Self, SlipEditError> {
        Ok(Self {
            clips: BTreeMap::new(),
            undo_plan: SlipUndoPlan::new(max_history_depth)?,
        })
    }

    pub fn insert_clip(&mut self, clip: SlipClipSpec) -> Result<(), SlipEditError> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(SlipEditError::DuplicateClipId(clip.clip_id));
        }
        Self::validate_clip(&clip)?;
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn get_clip(&self, clip_id: TimelineClipId) -> Option<&SlipClipSpec> {
        self.clips.get(&clip_id)
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn revision(&self) -> u64 {
        self.undo_plan.current_revision
    }

    pub fn can_undo(&self) -> bool {
        self.undo_plan.undo_len() > 0
    }

    pub fn can_redo(&self) -> bool {
        self.undo_plan.redo_len() > 0
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_plan.undo_len()
    }

    pub fn redo_depth(&self) -> usize {
        self.undo_plan.redo_len()
    }

    pub fn validate_clip(clip: &SlipClipSpec) -> Result<TrimOffsetBounds, SlipEditError> {
        if clip.timeline_duration_frames == 0 {
            return Err(SlipEditError::EmptyClipDuration(clip.clip_id));
        }
        let _end = clip.timeline_end_frames()?;
        let fade_sum = clip
            .fade_in_frames
            .checked_add(clip.fade_out_frames)
            .ok_or(SlipEditError::ArithmeticOverflow(clip.clip_id))?;
        if fade_sum > clip.timeline_duration_frames {
            return Err(SlipEditError::InvalidFadeBudget {
                clip_id: clip.clip_id,
                fade_in: clip.fade_in_frames,
                fade_out: clip.fade_out_frames,
                duration: clip.timeline_duration_frames,
            });
        }
        let bounds = Self::compute_trim_bounds(clip)?;
        if !clip.loop_enabled
            && (clip.source_offset_frames < bounds.min_offset_frames
                || clip.source_offset_frames > bounds.max_offset_frames)
        {
            return Err(SlipEditError::OffsetOutOfBounds {
                clip_id: clip.clip_id,
                requested: i128::from(clip.source_offset_frames),
                min_offset: bounds.min_offset_frames,
                max_offset: bounds.max_offset_frames,
            });
        }
        Ok(bounds)
    }

    pub fn compute_trim_bounds(clip: &SlipClipSpec) -> Result<TrimOffsetBounds, SlipEditError> {
        if clip.timeline_duration_frames == 0 {
            return Err(SlipEditError::EmptyClipDuration(clip.clip_id));
        }
        if clip.loop_enabled {
            if clip.loop_end_frames <= clip.loop_start_frames
                || clip.loop_end_frames > clip.source_total_frames
            {
                return Err(SlipEditError::InvalidLoopRange {
                    clip_id: clip.clip_id,
                    loop_start: clip.loop_start_frames,
                    loop_end: clip.loop_end_frames,
                    source_total: clip.source_total_frames,
                });
            }
            let loop_span = clip.loop_end_frames - clip.loop_start_frames;
            let pre_handle = clip
                .source_offset_frames
                .saturating_sub(clip.loop_start_frames);
            let post_handle = clip
                .loop_end_frames
                .saturating_sub(clip.source_offset_frames);
            return Ok(TrimOffsetBounds {
                min_offset_frames: clip.loop_start_frames,
                max_offset_frames: clip.loop_end_frames.saturating_sub(1),
                available_pre_handle: pre_handle,
                available_post_handle: post_handle,
                loop_span_frames: loop_span,
            });
        }
        if clip.source_total_frames < clip.post_handle_reserve_frames {
            return Err(SlipEditError::ClipExceedsSource {
                clip_id: clip.clip_id,
                duration: clip.timeline_duration_frames,
                available: 0,
            });
        }
        let usable_end = clip.source_total_frames - clip.post_handle_reserve_frames;
        if usable_end < clip.pre_handle_min_frames {
            return Err(SlipEditError::InvalidTrimBounds {
                clip_id: clip.clip_id,
                min_offset: clip.pre_handle_min_frames,
                max_offset: usable_end,
            });
        }
        let available_span = usable_end - clip.pre_handle_min_frames;
        if clip.timeline_duration_frames > available_span {
            return Err(SlipEditError::ClipExceedsSource {
                clip_id: clip.clip_id,
                duration: clip.timeline_duration_frames,
                available: available_span,
            });
        }
        let min_offset = clip.pre_handle_min_frames;
        let max_offset = usable_end - clip.timeline_duration_frames;
        if min_offset > max_offset {
            return Err(SlipEditError::InvalidTrimBounds {
                clip_id: clip.clip_id,
                min_offset,
                max_offset,
            });
        }
        let clamped_offset = clip.source_offset_frames.clamp(min_offset, max_offset);
        let pre_handle = clamped_offset.saturating_sub(min_offset);
        let post_handle = max_offset.saturating_sub(clamped_offset);
        Ok(TrimOffsetBounds {
            min_offset_frames: min_offset,
            max_offset_frames: max_offset,
            available_pre_handle: pre_handle,
            available_post_handle: post_handle,
            loop_span_frames: 0,
        })
    }

    pub fn plan_single_slip(
        clip: &SlipClipSpec,
        delta_frames: i64,
        boundary_mode: SourceBoundaryMode,
        fade_policy: FadePreservePolicy,
        max_fade_ratio_percent: u8,
    ) -> Result<SlipClipOutcome, SlipEditError> {
        if max_fade_ratio_percent == 0 || max_fade_ratio_percent > 100 {
            return Err(SlipEditError::InvalidFadeRatioPercent(
                max_fade_ratio_percent,
            ));
        }
        let bounds = Self::compute_trim_bounds(clip)?;
        let mut reasons = BTreeSet::new();

        if clip.track_locked {
            reasons.insert(SlipClampReason::SkippedLockedTrack);
            return Err(SlipEditError::TrackProtected(clip.track_id));
        }
        if clip.track_frozen {
            reasons.insert(SlipClampReason::SkippedFrozenTrack);
            return Err(SlipEditError::TrackProtected(clip.track_id));
        }
        if clip.slip_locked {
            reasons.insert(SlipClampReason::SkippedLockedClip);
            return Err(SlipEditError::ClipSlipLocked(clip.clip_id));
        }

        let before = clip.source_offset_frames;
        let requested_i128 = i128::from(before)
            .checked_add(i128::from(delta_frames))
            .ok_or(SlipEditError::ArithmeticOverflow(clip.clip_id))?;

        let (after, wrapped_cycles) =
            if clip.loop_enabled && matches!(boundary_mode, SourceBoundaryMode::WrapModulo) {
                let loop_start = i128::from(clip.loop_start_frames);
                let span = i128::from(bounds.loop_span_frames);
                let relative = requested_i128
                    .checked_sub(loop_start)
                    .ok_or(SlipEditError::ArithmeticOverflow(clip.clip_id))?;
                let cycles_i128 = relative.div_euclid(span);
                let wrapped_rel = relative.rem_euclid(span);
                let wrapped_abs = loop_start
                    .checked_add(wrapped_rel)
                    .ok_or(SlipEditError::ArithmeticOverflow(clip.clip_id))?;
                let cycles = i64::try_from(cycles_i128)
                    .map_err(|_| SlipEditError::ArithmeticOverflow(clip.clip_id))?;
                if cycles > 0 {
                    reasons.insert(SlipClampReason::WrappedForward);
                } else if cycles < 0 {
                    reasons.insert(SlipClampReason::WrappedBackward);
                }
                let after_u64 = u64::try_from(wrapped_abs)
                    .map_err(|_| SlipEditError::ArithmeticOverflow(clip.clip_id))?;
                (after_u64, cycles)
            } else {
                let min_i128 = i128::from(bounds.min_offset_frames);
                let max_i128 = i128::from(bounds.max_offset_frames);
                match boundary_mode {
                    SourceBoundaryMode::RejectOutOfBounds => {
                        if requested_i128 < min_i128 || requested_i128 > max_i128 {
                            return Err(SlipEditError::OffsetOutOfBounds {
                                clip_id: clip.clip_id,
                                requested: requested_i128,
                                min_offset: bounds.min_offset_frames,
                                max_offset: bounds.max_offset_frames,
                            });
                        }
                        let after_u64 = u64::try_from(requested_i128)
                            .map_err(|_| SlipEditError::ArithmeticOverflow(clip.clip_id))?;
                        (after_u64, 0)
                    }
                    SourceBoundaryMode::Clamp | SourceBoundaryMode::WrapModulo => {
                        if requested_i128 < min_i128 {
                            reasons.insert(SlipClampReason::HitLowerBound);
                            (bounds.min_offset_frames, 0)
                        } else if requested_i128 > max_i128 {
                            reasons.insert(SlipClampReason::HitUpperBound);
                            (bounds.max_offset_frames, 0)
                        } else {
                            let after_u64 = u64::try_from(requested_i128)
                                .map_err(|_| SlipEditError::ArithmeticOverflow(clip.clip_id))?;
                            (after_u64, 0)
                        }
                    }
                }
            };

        let applied_i128 = i128::from(after) - i128::from(before);
        let applied_delta_frames = i64::try_from(applied_i128)
            .map_err(|_| SlipEditError::ArithmeticOverflow(clip.clip_id))?;

        let post_pre_handle = if clip.loop_enabled {
            after.saturating_sub(bounds.min_offset_frames)
        } else {
            after.saturating_sub(bounds.min_offset_frames)
        };
        let post_post_handle = if clip.loop_enabled {
            bounds
                .max_offset_frames
                .saturating_add(1)
                .saturating_sub(after)
        } else {
            bounds.max_offset_frames.saturating_sub(after)
        };

        let fade_outcome = Self::resolve_fades(
            clip,
            fade_policy,
            max_fade_ratio_percent,
            wrapped_cycles != 0,
            post_pre_handle,
            post_post_handle,
            &mut reasons,
        );

        if reasons.is_empty() {
            reasons.insert(SlipClampReason::None);
        }

        Ok(SlipClipOutcome {
            clip_id: clip.clip_id,
            track_id: clip.track_id,
            before_offset_frames: before,
            after_offset_frames: after,
            requested_delta_frames: delta_frames,
            applied_delta_frames,
            wrapped_cycles,
            fade_outcome,
            reasons,
            skipped: false,
        })
    }

    fn resolve_fades(
        clip: &SlipClipSpec,
        policy: FadePreservePolicy,
        max_fade_ratio_percent: u8,
        wrapped: bool,
        post_pre_handle: u64,
        post_post_handle: u64,
        reasons: &mut BTreeSet<SlipClampReason>,
    ) -> SlipFadeOutcome {
        let mut fade_in = clip.fade_in_frames;
        let mut fade_out = clip.fade_out_frames;
        let mut was_clamped = false;
        let mut was_cleared = false;

        if matches!(policy, FadePreservePolicy::ClearOnBoundaryWrap) && wrapped {
            if fade_in > 0 || fade_out > 0 {
                fade_in = 0;
                fade_out = 0;
                was_cleared = true;
                reasons.insert(SlipClampReason::FadeClearedOnWrap);
            }
            return SlipFadeOutcome {
                fade_in_frames: fade_in,
                fade_out_frames: fade_out,
                was_clamped,
                was_cleared,
            };
        }

        if matches!(policy, FadePreservePolicy::ClampToHandle) {
            let new_in = fade_in.min(post_pre_handle);
            let new_out = fade_out.min(post_post_handle);
            if new_in != fade_in || new_out != fade_out {
                fade_in = new_in;
                fade_out = new_out;
                was_clamped = true;
                reasons.insert(SlipClampReason::FadeClampedToHandle);
            }
        }

        let max_budget = clip
            .timeline_duration_frames
            .saturating_mul(u64::from(max_fade_ratio_percent))
            / 100;
        let fade_sum = fade_in.saturating_add(fade_out);
        if fade_sum > max_budget && fade_sum > 0 {
            if matches!(policy, FadePreservePolicy::KeepProportional) {
                let scaled_in = u128::from(fade_in).saturating_mul(u128::from(max_budget))
                    / u128::from(fade_sum);
                let in_u64 = scaled_in as u64;
                let out_u64 = max_budget.saturating_sub(in_u64);
                fade_in = in_u64;
                fade_out = out_u64;
            } else {
                let excess = fade_sum - max_budget;
                let reduce_out = excess.min(fade_out);
                fade_out -= reduce_out;
                let remaining = excess - reduce_out;
                fade_in = fade_in.saturating_sub(remaining);
            }
            was_clamped = true;
            reasons.insert(SlipClampReason::FadeClampedToClip);
        }

        SlipFadeOutcome {
            fade_in_frames: fade_in,
            fade_out_frames: fade_out,
            was_clamped,
            was_cleared,
        }
    }

    pub fn plan_batch_slip(
        &self,
        request: &SlipBatchRequest,
    ) -> Result<SlipBatchPlan, SlipEditError> {
        if request.max_fade_ratio_percent == 0 || request.max_fade_ratio_percent > 100 {
            return Err(SlipEditError::InvalidFadeRatioPercent(
                request.max_fade_ratio_percent,
            ));
        }

        let mut selected_ids = BTreeSet::new();
        for clip_id in &request.target_clips {
            if !self.clips.contains_key(clip_id) {
                return Err(SlipEditError::ClipNotFound(*clip_id));
            }
            selected_ids.insert(*clip_id);
        }

        if let Some(group_id) = request.group_filter {
            for (clip_id, clip) in &self.clips {
                if clip.group_id == Some(group_id) {
                    selected_ids.insert(*clip_id);
                }
            }
            if selected_ids.is_empty() {
                return Err(SlipEditError::NoEligibleClipsInGroup(group_id));
            }
        }

        if selected_ids.is_empty() {
            return Err(SlipEditError::EmptyTargetSelection);
        }

        let mut effective_delta = request.delta_frames;
        let mut group_clamped = false;

        if matches!(request.linked_policy, LinkedSlipPolicy::ClampGroupDelta) {
            let mut has_unlocked = false;
            for clip_id in &selected_ids {
                let clip = self
                    .clips
                    .get(clip_id)
                    .ok_or(SlipEditError::ClipNotFound(*clip_id))?;
                if clip.is_track_protected() || clip.slip_locked {
                    continue;
                }
                let bounds = Self::compute_trim_bounds(clip)?;
                if clip.loop_enabled
                    && matches!(request.boundary_mode, SourceBoundaryMode::WrapModulo)
                {
                    has_unlocked = true;
                    continue;
                }
                has_unlocked = true;
                let max_pos =
                    i128::from(bounds.max_offset_frames) - i128::from(clip.source_offset_frames);
                let max_neg =
                    i128::from(bounds.min_offset_frames) - i128::from(clip.source_offset_frames);
                let eff_i128 = i128::from(effective_delta);
                if eff_i128 > max_pos {
                    effective_delta = i64::try_from(max_pos)
                        .map_err(|_| SlipEditError::ArithmeticOverflow(clip.clip_id))?;
                    group_clamped = true;
                } else if eff_i128 < max_neg {
                    effective_delta = i64::try_from(max_neg)
                        .map_err(|_| SlipEditError::ArithmeticOverflow(clip.clip_id))?;
                    group_clamped = true;
                }
            }
            if !has_unlocked && let Some(group_id) = request.group_filter {
                return Err(SlipEditError::NoEligibleClipsInGroup(group_id));
            }
        }

        let mut outcomes = BTreeMap::new();
        let mut affected_tracks = BTreeSet::new();
        let mut skipped_tracks = BTreeSet::new();
        let mut deltas = BTreeMap::new();

        for clip_id in &selected_ids {
            let clip = self
                .clips
                .get(clip_id)
                .ok_or(SlipEditError::ClipNotFound(*clip_id))?;

            let can_skip = matches!(
                request.linked_policy,
                LinkedSlipPolicy::SkipLockedTracks | LinkedSlipPolicy::ClampGroupDelta
            );

            if clip.track_locked || clip.track_frozen || clip.slip_locked {
                if !can_skip {
                    if clip.is_track_protected() {
                        return Err(SlipEditError::TrackProtected(clip.track_id));
                    }
                    return Err(SlipEditError::ClipSlipLocked(clip.clip_id));
                }
                let mut skip_reasons = BTreeSet::new();
                if clip.track_locked {
                    skip_reasons.insert(SlipClampReason::SkippedLockedTrack);
                    skipped_tracks.insert(clip.track_id);
                } else if clip.track_frozen {
                    skip_reasons.insert(SlipClampReason::SkippedFrozenTrack);
                    skipped_tracks.insert(clip.track_id);
                } else {
                    skip_reasons.insert(SlipClampReason::SkippedLockedClip);
                }
                outcomes.insert(
                    *clip_id,
                    SlipClipOutcome {
                        clip_id: *clip_id,
                        track_id: clip.track_id,
                        before_offset_frames: clip.source_offset_frames,
                        after_offset_frames: clip.source_offset_frames,
                        requested_delta_frames: request.delta_frames,
                        applied_delta_frames: 0,
                        wrapped_cycles: 0,
                        fade_outcome: SlipFadeOutcome {
                            fade_in_frames: clip.fade_in_frames,
                            fade_out_frames: clip.fade_out_frames,
                            was_clamped: false,
                            was_cleared: false,
                        },
                        reasons: skip_reasons,
                        skipped: true,
                    },
                );
                continue;
            }

            let mut outcome = Self::plan_single_slip(
                clip,
                effective_delta,
                request.boundary_mode,
                request.fade_policy,
                request.max_fade_ratio_percent,
            )?;
            outcome.requested_delta_frames = request.delta_frames;
            if group_clamped {
                outcome.reasons.remove(&SlipClampReason::None);
                outcome.reasons.insert(SlipClampReason::GroupDeltaClamped);
            }
            affected_tracks.insert(clip.track_id);
            deltas.insert(
                *clip_id,
                SlipUndoDelta {
                    clip_id: *clip_id,
                    track_id: clip.track_id,
                    before_offset_frames: clip.source_offset_frames,
                    after_offset_frames: outcome.after_offset_frames,
                    before_fade_in_frames: clip.fade_in_frames,
                    after_fade_in_frames: outcome.fade_outcome.fade_in_frames,
                    before_fade_out_frames: clip.fade_out_frames,
                    after_fade_out_frames: outcome.fade_outcome.fade_out_frames,
                },
            );
            outcomes.insert(*clip_id, outcome);
        }

        let snapshot = SlipUndoSnapshot {
            snapshot_id: SnapshotId(self.undo_plan.next_snapshot_id),
            label_zh: request.label_zh.clone(),
            base_revision: self.undo_plan.current_revision,
            next_revision: self.undo_plan.current_revision.saturating_add(1),
            deltas,
        };

        Ok(SlipBatchPlan {
            label_zh: request.label_zh.clone(),
            requested_delta_frames: request.delta_frames,
            effective_delta_frames: effective_delta,
            outcomes,
            affected_tracks,
            skipped_tracks,
            snapshot,
        })
    }

    pub fn apply_batch_slip(
        &mut self,
        request: &SlipBatchRequest,
    ) -> Result<SlipBatchPlan, SlipEditError> {
        let mut plan = self.plan_batch_slip(request)?;
        for (clip_id, delta) in &plan.snapshot.deltas {
            let clip = self
                .clips
                .get_mut(clip_id)
                .ok_or(SlipEditError::ClipNotFound(*clip_id))?;
            clip.source_offset_frames = delta.after_offset_frames;
            clip.fade_in_frames = delta.after_fade_in_frames;
            clip.fade_out_frames = delta.after_fade_out_frames;
        }
        let recorded = self
            .undo_plan
            .push_snapshot(plan.label_zh.clone(), plan.snapshot.deltas.clone());
        plan.snapshot = recorded;
        Ok(plan)
    }

    pub fn undo_last(&mut self) -> Result<SlipUndoSnapshot, SlipEditError> {
        let snapshot = self.undo_plan.pop_undo()?;
        for (clip_id, delta) in &snapshot.deltas {
            let clip = self
                .clips
                .get_mut(clip_id)
                .ok_or(SlipEditError::ClipNotFound(*clip_id))?;
            clip.source_offset_frames = delta.before_offset_frames;
            clip.fade_in_frames = delta.before_fade_in_frames;
            clip.fade_out_frames = delta.before_fade_out_frames;
        }
        Ok(snapshot)
    }

    pub fn redo_last(&mut self) -> Result<SlipUndoSnapshot, SlipEditError> {
        let snapshot = self.undo_plan.pop_redo()?;
        for (clip_id, delta) in &snapshot.deltas {
            let clip = self
                .clips
                .get_mut(clip_id)
                .ok_or(SlipEditError::ClipNotFound(*clip_id))?;
            clip.source_offset_frames = delta.after_offset_frames;
            clip.fade_in_frames = delta.after_fade_in_frames;
            clip.fade_out_frames = delta.after_fade_out_frames;
        }
        Ok(snapshot)
    }

    pub fn verify_timeline_invariants(&self) -> Result<(), SlipEditError> {
        for clip in self.clips.values() {
            Self::validate_clip(clip)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

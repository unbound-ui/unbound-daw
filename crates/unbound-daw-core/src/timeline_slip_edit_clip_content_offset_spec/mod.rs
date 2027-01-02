use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceAssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadeCurveKind {
    #[default]
    Linear,
    EqualPower,
    SCurve,
    Logarithmic,
    Exponential,
}

impl FadeCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性淡化",
            Self::EqualPower => "等功率淡化",
            Self::SCurve => "S形曲线淡化",
            Self::Logarithmic => "对数淡化",
            Self::Exponential => "指数淡化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoundaryClampMode {
    StrictReject,
    #[default]
    ClampToSourceBounds,
    ClampAndNotify,
}

impl BoundaryClampMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StrictReject => "严格拒绝越界",
            Self::ClampToSourceBounds => "静默钳位至源边界",
            Self::ClampAndNotify => "钳位至源边界并通知",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SlipFadePolicy {
    #[default]
    PreserveDuration,
    ScaleWithVisibleRange,
    ClampToHalfClip,
    ClearOnZeroOffset,
}

impl SlipFadePolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreserveDuration => "保持淡化时长不变",
            Self::ScaleWithVisibleRange => "按可见范围比例缩放",
            Self::ClampToHalfClip => "钳位至片段时长一半",
            Self::ClearOnZeroOffset => "源起点归零时清除淡入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SlipEditTarget {
    #[default]
    SingleClip,
    LinkedClipGroup,
    AllSelectedOnTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SlipLockState {
    #[default]
    Unlocked,
    TrackLocked,
    ClipLocked,
    Frozen,
}

impl SlipLockState {
    pub fn is_protected(self) -> bool {
        !matches!(self, Self::Unlocked)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "已解锁",
            Self::TrackLocked => "轨道已锁定",
            Self::ClipLocked => "片段已锁定",
            Self::Frozen => "轨道已冻结",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClampDirection {
    #[default]
    None,
    StartFloor,
    EndCeiling,
    Both,
}

impl ClampDirection {
    pub fn is_clamped(self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "未钳位",
            Self::StartFloor => "触及源起点下界",
            Self::EndCeiling => "触及源终点上界",
            Self::Both => "同时触及源起止边界",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlipEditError {
    EmptyClipDuration,
    ZeroSourceDuration,
    InvalidSourceWindow,
    SourceRangeExceedsMedia,
    SourceOffsetOutOfBounds,
    ClipNotFound(ClipId),
    ClipProtected(ClipId, SlipLockState),
    DuplicateClipId(ClipId),
    FadeExceedsClipDuration,
    InvalidFadeRatioPercent(u8),
    ArithmeticOverflow,
    NoPendingHistory,
    InvalidHistoryCapacity,
    InvalidGroupOffset,
    SyncPointOutOfRange,
    TimelineBoundsChanged,
    InvalidStepSize,
    EmptyGroup(u32),
}

impl fmt::Display for SlipEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipDuration => write!(f, "片段持续时长必须大于零"),
            Self::ZeroSourceDuration => write!(f, "源素材总时长必须大于零"),
            Self::InvalidSourceWindow => write!(f, "源素材可用起止窗口无效"),
            Self::SourceRangeExceedsMedia => write!(f, "片段可见长度超出源素材可用时长"),
            Self::SourceOffsetOutOfBounds => write!(f, "滑移后的源偏移量超出源素材可用边界"),
            Self::ClipNotFound(id) => write!(f, "未找到指定的时间线片段：{}", id.0),
            Self::ClipProtected(id, state) => {
                write!(
                    f,
                    "片段 {} 处于保护状态（{}），无法执行滑移编辑",
                    id.0,
                    state.label_zh()
                )
            }
            Self::DuplicateClipId(id) => write!(f, "片段编号重复：{}", id.0),
            Self::FadeExceedsClipDuration => write!(f, "淡入与淡出时长之和超出片段有效长度"),
            Self::InvalidFadeRatioPercent(pct) => {
                write!(f, "淡化占比上限无效：{}%（有效范围为 1 至 50）", pct)
            }
            Self::ArithmeticOverflow => write!(f, "时间位置或采样帧计算发生溢出"),
            Self::NoPendingHistory => write!(f, "撤销或重做栈为空，无可操作记录"),
            Self::InvalidHistoryCapacity => write!(f, "历史记录容量必须大于零"),
            Self::InvalidGroupOffset => write!(f, "编组滑移编辑约束冲突，无法保持同步"),
            Self::SyncPointOutOfRange => write!(f, "同步锚点超出片段可见区间"),
            Self::TimelineBoundsChanged => write!(f, "滑移编辑禁止改变片段在时间线上的起止边界"),
            Self::InvalidStepSize => write!(f, "滑移量化步长必须大于零"),
            Self::EmptyGroup(group_id) => write!(f, "编组 {} 内不包含任何片段", group_id),
        }
    }
}

impl std::error::Error for SlipEditError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipFadeState {
    pub duration_frames: u64,
    pub curve: FadeCurveKind,
    pub preserve_shape: bool,
}

impl Default for ClipFadeState {
    fn default() -> Self {
        Self {
            duration_frames: 0,
            curve: FadeCurveKind::EqualPower,
            preserve_shape: true,
        }
    }
}

impl ClipFadeState {
    pub fn new(duration_frames: u64, curve: FadeCurveKind, preserve_shape: bool) -> Self {
        Self {
            duration_frames,
            curve,
            preserve_shape,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceMediaWindow {
    pub asset_id: SourceAssetId,
    pub total_frames: u64,
    pub sample_rate_hz: u32,
    pub usable_start_frame: u64,
    pub usable_end_frame: u64,
}

impl SourceMediaWindow {
    pub fn full(
        asset_id: SourceAssetId,
        total_frames: u64,
        sample_rate_hz: u32,
    ) -> Result<Self, SlipEditError> {
        if total_frames == 0 {
            return Err(SlipEditError::ZeroSourceDuration);
        }
        Ok(Self {
            asset_id,
            total_frames,
            sample_rate_hz,
            usable_start_frame: 0,
            usable_end_frame: total_frames,
        })
    }

    pub fn sub_window(
        asset_id: SourceAssetId,
        total_frames: u64,
        sample_rate_hz: u32,
        usable_start_frame: u64,
        usable_end_frame: u64,
    ) -> Result<Self, SlipEditError> {
        if total_frames == 0 {
            return Err(SlipEditError::ZeroSourceDuration);
        }
        if usable_start_frame >= usable_end_frame || usable_end_frame > total_frames {
            return Err(SlipEditError::InvalidSourceWindow);
        }
        Ok(Self {
            asset_id,
            total_frames,
            sample_rate_hz,
            usable_start_frame,
            usable_end_frame,
        })
    }

    pub fn usable_duration_frames(&self) -> Result<u64, SlipEditError> {
        if self.total_frames == 0 {
            return Err(SlipEditError::ZeroSourceDuration);
        }
        if self.usable_start_frame >= self.usable_end_frame
            || self.usable_end_frame > self.total_frames
        {
            return Err(SlipEditError::InvalidSourceWindow);
        }
        Ok(self.usable_end_frame - self.usable_start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipClipSnapshot {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub group_id: Option<u32>,
    pub timeline_start_frames: u64,
    pub timeline_end_frames: u64,
    pub source_offset_frames: u64,
    pub sync_point_offset_frames: Option<u64>,
    pub fade_in: ClipFadeState,
    pub fade_out: ClipFadeState,
    pub lock_state: SlipLockState,
}

impl SlipClipSnapshot {
    pub fn visible_duration_frames(&self) -> Result<u64, SlipEditError> {
        if self.timeline_end_frames <= self.timeline_start_frames {
            return Err(SlipEditError::EmptyClipDuration);
        }
        Ok(self.timeline_end_frames - self.timeline_start_frames)
    }

    pub fn source_end_offset(&self) -> Result<u64, SlipEditError> {
        let dur = self.visible_duration_frames()?;
        self.source_offset_frames
            .checked_add(dur)
            .ok_or(SlipEditError::ArithmeticOverflow)
    }

    pub fn validate_against(&self, media: &SourceMediaWindow) -> Result<(), SlipEditError> {
        let visible = self.visible_duration_frames()?;
        let usable = media.usable_duration_frames()?;
        if visible > usable {
            return Err(SlipEditError::SourceRangeExceedsMedia);
        }
        let end_offset = self
            .source_offset_frames
            .checked_add(visible)
            .ok_or(SlipEditError::ArithmeticOverflow)?;
        if end_offset > usable {
            return Err(SlipEditError::SourceOffsetOutOfBounds);
        }
        if let Some(sync_pt) = self.sync_point_offset_frames
            && sync_pt > visible
        {
            return Err(SlipEditError::SyncPointOutOfRange);
        }
        let fade_sum = self
            .fade_in
            .duration_frames
            .checked_add(self.fade_out.duration_frames)
            .ok_or(SlipEditError::ArithmeticOverflow)?;
        if fade_sum > visible {
            return Err(SlipEditError::FadeExceedsClipDuration);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipEditPolicy {
    pub clamp_mode: BoundaryClampMode,
    pub fade_policy: SlipFadePolicy,
    pub max_fade_ratio_percent: u8,
    pub keep_timeline_bounds_fixed: bool,
    pub snap_step_frames: Option<u64>,
    pub allow_partial_group_clamp: bool,
}

impl Default for SlipEditPolicy {
    fn default() -> Self {
        Self {
            clamp_mode: BoundaryClampMode::ClampToSourceBounds,
            fade_policy: SlipFadePolicy::PreserveDuration,
            max_fade_ratio_percent: 50,
            keep_timeline_bounds_fixed: true,
            snap_step_frames: None,
            allow_partial_group_clamp: false,
        }
    }
}

impl SlipEditPolicy {
    pub fn validate(&self) -> Result<(), SlipEditError> {
        if self.max_fade_ratio_percent == 0 || self.max_fade_ratio_percent > 50 {
            return Err(SlipEditError::InvalidFadeRatioPercent(
                self.max_fade_ratio_percent,
            ));
        }
        if let Some(step) = self.snap_step_frames
            && step == 0
        {
            return Err(SlipEditError::InvalidStepSize);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandleAvailability {
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub min_delta_frames: i64,
    pub max_delta_frames: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipEditDelta {
    pub clip_id: ClipId,
    pub before_offset_frames: u64,
    pub after_offset_frames: u64,
    pub requested_delta_frames: i64,
    pub applied_delta_frames: i64,
    pub clamp_direction: ClampDirection,
    pub before_fade_in: ClipFadeState,
    pub after_fade_in: ClipFadeState,
    pub before_fade_out: ClipFadeState,
    pub after_fade_out: ClipFadeState,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipEditResult {
    pub snapshot: SlipClipSnapshot,
    pub delta: SlipEditDelta,
    pub was_clamped: bool,
    pub fades_adjusted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipHistoryEntry {
    pub revision: u64,
    pub label_zh: String,
    pub target: SlipEditTarget,
    pub deltas: Vec<SlipEditDelta>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipGroupEditReport {
    pub group_id: u32,
    pub requested_delta_frames: i64,
    pub shared_applied_delta_frames: Option<i64>,
    pub affected_clips: BTreeSet<ClipId>,
    pub skipped_protected_clips: BTreeSet<ClipId>,
    pub clamped_clips: BTreeSet<ClipId>,
    pub results: BTreeMap<ClipId, SlipEditResult>,
}

pub fn compute_available_handles(
    clip: &SlipClipSnapshot,
    media: &SourceMediaWindow,
) -> Result<HandleAvailability, SlipEditError> {
    clip.validate_against(media)?;
    let visible = clip.visible_duration_frames()?;
    let usable = media.usable_duration_frames()?;
    let pre = clip.source_offset_frames;
    let max_offset = usable - visible;
    let post = max_offset - pre;
    let min_delta = if pre > i64::MAX as u64 {
        i64::MIN
    } else {
        -(pre as i64)
    };
    let max_delta = if post > i64::MAX as u64 {
        i64::MAX
    } else {
        post as i64
    };
    Ok(HandleAvailability {
        pre_handle_frames: pre,
        post_handle_frames: post,
        min_delta_frames: min_delta,
        max_delta_frames: max_delta,
    })
}

pub fn quantize_delta(delta_frames: i64, step_frames: Option<u64>) -> Result<i64, SlipEditError> {
    let Some(step) = step_frames else {
        return Ok(delta_frames);
    };
    if step == 0 {
        return Err(SlipEditError::InvalidStepSize);
    }
    let step_i128 = i128::from(step);
    let delta_i128 = i128::from(delta_frames);
    let half = step_i128 / 2;
    let quantized = if delta_i128 >= 0 {
        ((delta_i128 + half) / step_i128) * step_i128
    } else {
        ((delta_i128 - half) / step_i128) * step_i128
    };
    if quantized > i128::from(i64::MAX) || quantized < i128::from(i64::MIN) {
        return Err(SlipEditError::ArithmeticOverflow);
    }
    Ok(quantized as i64)
}

pub fn resolve_fade_preservation(
    visible_duration_frames: u64,
    before_fade_in: ClipFadeState,
    before_fade_out: ClipFadeState,
    after_offset_frames: u64,
    policy: &SlipEditPolicy,
) -> Result<(ClipFadeState, ClipFadeState, bool), SlipEditError> {
    policy.validate()?;
    if visible_duration_frames == 0 {
        return Err(SlipEditError::EmptyClipDuration);
    }
    let mut next_in = before_fade_in;
    let mut next_out = before_fade_out;

    match policy.fade_policy {
        SlipFadePolicy::PreserveDuration => {}
        SlipFadePolicy::ScaleWithVisibleRange => {
            let max_single = visible_duration_frames
                .saturating_mul(u64::from(policy.max_fade_ratio_percent))
                / 100;
            if next_in.duration_frames > max_single {
                next_in.duration_frames = max_single;
            }
            if next_out.duration_frames > max_single {
                next_out.duration_frames = max_single;
            }
        }
        SlipFadePolicy::ClampToHalfClip => {
            let half = visible_duration_frames / 2;
            if next_in.duration_frames > half {
                next_in.duration_frames = half;
            }
            if next_out.duration_frames > half {
                next_out.duration_frames = half;
            }
        }
        SlipFadePolicy::ClearOnZeroOffset => {
            if after_offset_frames == 0 {
                next_in.duration_frames = 0;
            }
        }
    }

    let sum = next_in
        .duration_frames
        .checked_add(next_out.duration_frames)
        .ok_or(SlipEditError::ArithmeticOverflow)?;
    if sum > visible_duration_frames {
        let excess = sum - visible_duration_frames;
        let reduce_out = excess.min(next_out.duration_frames);
        next_out.duration_frames -= reduce_out;
        let remaining = excess - reduce_out;
        next_in.duration_frames = next_in.duration_frames.saturating_sub(remaining);
    }

    let adjusted = next_in != before_fade_in || next_out != before_fade_out;
    Ok((next_in, next_out, adjusted))
}

pub fn apply_slip_edit_single(
    clip: &SlipClipSnapshot,
    media: &SourceMediaWindow,
    requested_delta_frames: i64,
    policy: &SlipEditPolicy,
) -> Result<SlipEditResult, SlipEditError> {
    policy.validate()?;
    if clip.lock_state.is_protected() {
        return Err(SlipEditError::ClipProtected(clip.clip_id, clip.lock_state));
    }
    clip.validate_against(media)?;

    let visible = clip.visible_duration_frames()?;
    let usable = media.usable_duration_frames()?;
    let max_offset = usable - visible;
    let quantized_delta = quantize_delta(requested_delta_frames, policy.snap_step_frames)?;

    let raw_target = i128::from(clip.source_offset_frames) + i128::from(quantized_delta);
    let max_offset_i128 = i128::from(max_offset);

    let (after_offset, clamp_direction) = if raw_target < 0 {
        match policy.clamp_mode {
            BoundaryClampMode::StrictReject => {
                return Err(SlipEditError::SourceOffsetOutOfBounds);
            }
            BoundaryClampMode::ClampToSourceBounds | BoundaryClampMode::ClampAndNotify => {
                (0_u64, ClampDirection::StartFloor)
            }
        }
    } else if raw_target > max_offset_i128 {
        match policy.clamp_mode {
            BoundaryClampMode::StrictReject => {
                return Err(SlipEditError::SourceOffsetOutOfBounds);
            }
            BoundaryClampMode::ClampToSourceBounds | BoundaryClampMode::ClampAndNotify => {
                (max_offset, ClampDirection::EndCeiling)
            }
        }
    } else {
        (raw_target as u64, ClampDirection::None)
    };

    let applied_i128 = i128::from(after_offset) - i128::from(clip.source_offset_frames);
    if applied_i128 > i128::from(i64::MAX) || applied_i128 < i128::from(i64::MIN) {
        return Err(SlipEditError::ArithmeticOverflow);
    }
    let applied_delta = applied_i128 as i64;

    let (after_fade_in, after_fade_out, fades_adjusted) =
        resolve_fade_preservation(visible, clip.fade_in, clip.fade_out, after_offset, policy)?;

    let mut next_snapshot = clip.clone();
    next_snapshot.source_offset_frames = after_offset;
    next_snapshot.fade_in = after_fade_in;
    next_snapshot.fade_out = after_fade_out;

    if policy.keep_timeline_bounds_fixed
        && (next_snapshot.timeline_start_frames != clip.timeline_start_frames
            || next_snapshot.timeline_end_frames != clip.timeline_end_frames)
    {
        return Err(SlipEditError::TimelineBoundsChanged);
    }

    next_snapshot.validate_against(media)?;

    let pre_handle = after_offset;
    let post_handle = max_offset - after_offset;

    let delta = SlipEditDelta {
        clip_id: clip.clip_id,
        before_offset_frames: clip.source_offset_frames,
        after_offset_frames: after_offset,
        requested_delta_frames,
        applied_delta_frames: applied_delta,
        clamp_direction,
        before_fade_in: clip.fade_in,
        after_fade_in,
        before_fade_out: clip.fade_out,
        after_fade_out,
        pre_handle_frames: pre_handle,
        post_handle_frames: post_handle,
    };

    Ok(SlipEditResult {
        snapshot: next_snapshot,
        delta,
        was_clamped: clamp_direction.is_clamped(),
        fades_adjusted,
    })
}

#[derive(Debug, Clone)]
pub struct SlipEditSession {
    clips: BTreeMap<ClipId, SlipClipSnapshot>,
    media_windows: BTreeMap<ClipId, SourceMediaWindow>,
    policy: SlipEditPolicy,
    undo_stack: Vec<SlipHistoryEntry>,
    redo_stack: Vec<SlipHistoryEntry>,
    max_history_depth: usize,
    revision: u64,
    audit_log: Vec<String>,
}

impl SlipEditSession {
    pub fn new(policy: SlipEditPolicy, max_history_depth: usize) -> Result<Self, SlipEditError> {
        policy.validate()?;
        if max_history_depth == 0 {
            return Err(SlipEditError::InvalidHistoryCapacity);
        }
        Ok(Self {
            clips: BTreeMap::new(),
            media_windows: BTreeMap::new(),
            policy,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history_depth,
            revision: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> SlipEditPolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: SlipEditPolicy) -> Result<(), SlipEditError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn audit_log(&self) -> &[String] {
        &self.audit_log
    }

    pub fn get_clip(&self, clip_id: ClipId) -> Option<&SlipClipSnapshot> {
        self.clips.get(&clip_id)
    }

    pub fn get_media(&self, clip_id: ClipId) -> Option<&SourceMediaWindow> {
        self.media_windows.get(&clip_id)
    }

    pub fn register_clip(
        &mut self,
        clip: SlipClipSnapshot,
        media: SourceMediaWindow,
    ) -> Result<(), SlipEditError> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(SlipEditError::DuplicateClipId(clip.clip_id));
        }
        clip.validate_against(&media)?;
        let id = clip.clip_id;
        self.clips.insert(id, clip);
        self.media_windows.insert(id, media);
        Ok(())
    }

    pub fn available_handles(&self, clip_id: ClipId) -> Result<HandleAvailability, SlipEditError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(SlipEditError::ClipNotFound(clip_id))?;
        let media = self
            .media_windows
            .get(&clip_id)
            .ok_or(SlipEditError::ClipNotFound(clip_id))?;
        compute_available_handles(clip, media)
    }

    pub fn slip_clip(
        &mut self,
        clip_id: ClipId,
        requested_delta_frames: i64,
    ) -> Result<SlipEditResult, SlipEditError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(SlipEditError::ClipNotFound(clip_id))?;
        let media = self
            .media_windows
            .get(&clip_id)
            .ok_or(SlipEditError::ClipNotFound(clip_id))?;

        let result = apply_slip_edit_single(clip, media, requested_delta_frames, &self.policy)?;
        self.clips.insert(clip_id, result.snapshot.clone());
        self.revision = self.revision.saturating_add(1);
        self.redo_stack.clear();

        let label = if result.was_clamped {
            format!(
                "片段 {} 滑移 {} 帧（{}）",
                clip_id.0,
                result.delta.applied_delta_frames,
                result.delta.clamp_direction.label_zh()
            )
        } else {
            format!(
                "片段 {} 滑移 {} 帧",
                clip_id.0, result.delta.applied_delta_frames
            )
        };

        self.push_history(SlipHistoryEntry {
            revision: self.revision,
            label_zh: label.clone(),
            target: SlipEditTarget::SingleClip,
            deltas: vec![result.delta.clone()],
        });
        self.audit_log.push(label);
        Ok(result)
    }

    pub fn slip_to_offset(
        &mut self,
        clip_id: ClipId,
        target_offset_frames: u64,
    ) -> Result<SlipEditResult, SlipEditError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(SlipEditError::ClipNotFound(clip_id))?;
        let diff_i128 = i128::from(target_offset_frames) - i128::from(clip.source_offset_frames);
        if diff_i128 > i128::from(i64::MAX) || diff_i128 < i128::from(i64::MIN) {
            return Err(SlipEditError::ArithmeticOverflow);
        }
        self.slip_clip(clip_id, diff_i128 as i64)
    }

    pub fn reset_slip_offset(&mut self, clip_id: ClipId) -> Result<SlipEditResult, SlipEditError> {
        self.slip_to_offset(clip_id, 0)
    }

    pub fn slip_group(
        &mut self,
        group_id: u32,
        requested_delta_frames: i64,
    ) -> Result<SlipGroupEditReport, SlipEditError> {
        let member_ids: Vec<ClipId> = self
            .clips
            .values()
            .filter(|c| c.group_id == Some(group_id))
            .map(|c| c.clip_id)
            .collect();
        if member_ids.is_empty() {
            return Err(SlipEditError::EmptyGroup(group_id));
        }

        let mut skipped = BTreeSet::new();
        let mut unlocked = Vec::new();
        for id in member_ids {
            if let Some(clip) = self.clips.get(&id) {
                if clip.lock_state.is_protected() {
                    skipped.insert(id);
                } else {
                    unlocked.push(id);
                }
            }
        }

        let quantized_delta = quantize_delta(requested_delta_frames, self.policy.snap_step_frames)?;
        let shared_delta = if !self.policy.allow_partial_group_clamp && !unlocked.is_empty() {
            let mut min_allowed = i64::MIN;
            let mut max_allowed = i64::MAX;
            for id in &unlocked {
                let clip = self.clips.get(id).ok_or(SlipEditError::ClipNotFound(*id))?;
                let media = self
                    .media_windows
                    .get(id)
                    .ok_or(SlipEditError::ClipNotFound(*id))?;
                let handles = compute_available_handles(clip, media)?;
                min_allowed = min_allowed.max(handles.min_delta_frames);
                max_allowed = max_allowed.min(handles.max_delta_frames);
            }
            if min_allowed > max_allowed {
                return Err(SlipEditError::InvalidGroupOffset);
            }
            if self.policy.clamp_mode == BoundaryClampMode::StrictReject
                && (quantized_delta < min_allowed || quantized_delta > max_allowed)
            {
                return Err(SlipEditError::SourceOffsetOutOfBounds);
            }
            Some(quantized_delta.clamp(min_allowed, max_allowed))
        } else {
            None
        };

        let effective_delta = shared_delta.unwrap_or(requested_delta_frames);
        let mut results = BTreeMap::new();
        let mut deltas = Vec::new();
        let mut affected = BTreeSet::new();
        let mut clamped = BTreeSet::new();

        for id in &unlocked {
            let clip = self.clips.get(id).ok_or(SlipEditError::ClipNotFound(*id))?;
            let media = self
                .media_windows
                .get(id)
                .ok_or(SlipEditError::ClipNotFound(*id))?;
            let res = apply_slip_edit_single(clip, media, effective_delta, &self.policy)?;
            if res.was_clamped || (shared_delta.is_some() && effective_delta != quantized_delta) {
                clamped.insert(*id);
            }
            affected.insert(*id);
            deltas.push(res.delta.clone());
            results.insert(*id, res);
        }

        for (id, res) in &results {
            self.clips.insert(*id, res.snapshot.clone());
        }

        if !deltas.is_empty() {
            self.revision = self.revision.saturating_add(1);
            self.redo_stack.clear();
            let label = format!(
                "编组 {} 滑移 {} 帧（影响 {} 个片段）",
                group_id,
                effective_delta,
                affected.len()
            );
            self.push_history(SlipHistoryEntry {
                revision: self.revision,
                label_zh: label.clone(),
                target: SlipEditTarget::LinkedClipGroup,
                deltas,
            });
            self.audit_log.push(label);
        }

        Ok(SlipGroupEditReport {
            group_id,
            requested_delta_frames,
            shared_applied_delta_frames: shared_delta,
            affected_clips: affected,
            skipped_protected_clips: skipped,
            clamped_clips: clamped,
            results,
        })
    }

    pub fn undo(&mut self) -> Result<SlipHistoryEntry, SlipEditError> {
        let entry = self
            .undo_stack
            .pop()
            .ok_or(SlipEditError::NoPendingHistory)?;
        for delta in entry.deltas.iter().rev() {
            if let Some(clip) = self.clips.get_mut(&delta.clip_id) {
                clip.source_offset_frames = delta.before_offset_frames;
                clip.fade_in = delta.before_fade_in;
                clip.fade_out = delta.before_fade_out;
            }
        }
        self.revision = self.revision.saturating_add(1);
        self.redo_stack.push(entry.clone());
        self.audit_log.push(format!("撤销：{}", entry.label_zh));
        Ok(entry)
    }

    pub fn redo(&mut self) -> Result<SlipHistoryEntry, SlipEditError> {
        let entry = self
            .redo_stack
            .pop()
            .ok_or(SlipEditError::NoPendingHistory)?;
        for delta in &entry.deltas {
            if let Some(clip) = self.clips.get_mut(&delta.clip_id) {
                clip.source_offset_frames = delta.after_offset_frames;
                clip.fade_in = delta.after_fade_in;
                clip.fade_out = delta.after_fade_out;
            }
        }
        self.revision = self.revision.saturating_add(1);
        self.undo_stack.push(entry.clone());
        self.audit_log.push(format!("重做：{}", entry.label_zh));
        Ok(entry)
    }

    pub fn verify_all_invariants(&self) -> Result<(), SlipEditError> {
        for (id, clip) in &self.clips {
            let media = self
                .media_windows
                .get(id)
                .ok_or(SlipEditError::ClipNotFound(*id))?;
            clip.validate_against(media)?;
        }
        Ok(())
    }

    pub fn status_map(&self) -> BTreeMap<ClipId, (u64, u64, u64)> {
        let mut out = BTreeMap::new();
        for (id, clip) in &self.clips {
            out.insert(
                *id,
                (
                    clip.source_offset_frames,
                    clip.fade_in.duration_frames,
                    clip.fade_out.duration_frames,
                ),
            );
        }
        out
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "滑移会话修订 {}：共 {} 个片段，撤销深度 {}，重做深度 {}，钳位策略={}，淡化策略={}",
            self.revision,
            self.clips.len(),
            self.undo_stack.len(),
            self.redo_stack.len(),
            self.policy.clamp_mode.label_zh(),
            self.policy.fade_policy.label_zh()
        )
    }

    fn push_history(&mut self, entry: SlipHistoryEntry) {
        if self.undo_stack.len() >= self.max_history_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(entry);
    }
}

#[cfg(test)]
mod tests;

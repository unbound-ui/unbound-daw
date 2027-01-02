use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompRegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompSeamId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeCurve {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

impl CrossfadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率曲线",
            Self::Linear => "线性曲线",
            Self::SCurve => "S 型平滑曲线",
            Self::Logarithmic => "对数曲线",
        }
    }

    pub fn gains_at(self, raw_t: f64) -> (f64, f64) {
        let t = if raw_t.is_finite() {
            raw_t.clamp(0.0, 1.0)
        } else {
            0.5
        };
        match self {
            Self::EqualPower => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::Linear => (1.0 - t, t),
            Self::SCurve => {
                let g_in = 0.5 * (1.0 - (t * std::f64::consts::PI).cos());
                (1.0 - g_in, g_in)
            }
            Self::Logarithmic => {
                let k: f64 = 9.0;
                let denom = (1.0_f64 + k).ln();
                let g_in = (1.0_f64 + k * t).ln() / denom;
                let g_out = (1.0_f64 + k * (1.0_f64 - t)).ln() / denom;
                (g_out, g_in)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlapResolutionMode {
    #[default]
    AutoCrossfade,
    TrimOutgoing,
    TrimIncoming,
    SplitCentered,
}

impl OverlapResolutionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoCrossfade => "自动交叉淡化",
            Self::TrimOutgoing => "裁剪前序片段",
            Self::TrimIncoming => "裁剪后续片段",
            Self::SplitCentered => "居中双向裁剪",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwipeCompPolicy {
    pub sample_rate_hz: u32,
    pub default_crossfade_ms: f64,
    pub min_crossfade_ms: f64,
    pub max_crossfade_ms: f64,
    pub max_region_ratio: f64,
    pub zero_cross_search_ms: f64,
    pub default_curve: CrossfadeCurve,
    pub overlap_mode: OverlapResolutionMode,
    pub auto_zero_cross_snap: bool,
    pub preserve_source_handles: bool,
    pub max_undo_depth: usize,
}

impl Default for SwipeCompPolicy {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            default_crossfade_ms: 10.0,
            min_crossfade_ms: 2.0,
            max_crossfade_ms: 50.0,
            max_region_ratio: 0.5,
            zero_cross_search_ms: 5.0,
            default_curve: CrossfadeCurve::EqualPower,
            overlap_mode: OverlapResolutionMode::AutoCrossfade,
            auto_zero_cross_snap: true,
            preserve_source_handles: true,
            max_undo_depth: 128,
        }
    }
}

impl SwipeCompPolicy {
    pub fn validate(&self) -> Result<(), SwipeCompError> {
        if self.sample_rate_hz == 0 {
            return Err(SwipeCompError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.default_crossfade_ms.is_finite() {
            return Err(SwipeCompError::NonFiniteParameter("默认交叉淡化时长"));
        }
        if !self.min_crossfade_ms.is_finite() {
            return Err(SwipeCompError::NonFiniteParameter("最小交叉淡化时长"));
        }
        if !self.max_crossfade_ms.is_finite() {
            return Err(SwipeCompError::NonFiniteParameter("最大交叉淡化时长"));
        }
        if !self.max_region_ratio.is_finite() {
            return Err(SwipeCompError::NonFiniteParameter("片段占比上限"));
        }
        if !self.zero_cross_search_ms.is_finite() {
            return Err(SwipeCompError::NonFiniteParameter("零交叉搜索半径"));
        }
        if self.min_crossfade_ms < 0.0
            || self.max_crossfade_ms < self.min_crossfade_ms
            || self.default_crossfade_ms < self.min_crossfade_ms
            || self.default_crossfade_ms > self.max_crossfade_ms
        {
            return Err(SwipeCompError::InvalidCrossfadeRange {
                min_ms: self.min_crossfade_ms,
                max_ms: self.max_crossfade_ms,
                default_ms: self.default_crossfade_ms,
            });
        }
        if self.max_region_ratio <= 0.0 || self.max_region_ratio > 0.5 {
            return Err(SwipeCompError::InvalidRegionRatio(self.max_region_ratio));
        }
        if self.zero_cross_search_ms < 0.0 || self.zero_cross_search_ms > 20.0 {
            return Err(SwipeCompError::ZeroCrossWindowInvalid(
                self.zero_cross_search_ms,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeRegion {
    pub region_id: CompRegionId,
    pub lane_id: TakeLaneId,
    pub start_frame: u64,
    pub end_frame: u64,
    pub source_offset_frames: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub locked: bool,
}

impl TakeRegion {
    pub fn len_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn validate(&self) -> Result<(), SwipeCompError> {
        if self.end_frame <= self.start_frame {
            return Err(SwipeCompError::InvalidRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwipeRange {
    pub lane_id: TakeLaneId,
    pub start_frame: u64,
    pub end_frame: u64,
}

impl SwipeRange {
    pub fn len_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimActionKind {
    None,
    TrimmedOutgoing,
    TrimmedIncoming,
    SplitBothCentered,
    ReplacedCovered,
    SplitByInsertion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrimRecord {
    pub region_id: CompRegionId,
    pub lane_id: TakeLaneId,
    pub action: TrimActionKind,
    pub original_start: u64,
    pub original_end: u64,
    pub resulting_start: Option<u64>,
    pub resulting_end: Option<u64>,
    pub trimmed_frames: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeamCrossfade {
    pub seam_id: CompSeamId,
    pub outgoing_region_id: CompRegionId,
    pub incoming_region_id: CompRegionId,
    pub outgoing_lane_id: TakeLaneId,
    pub incoming_lane_id: TakeLaneId,
    pub boundary_frame: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub duration_frames: u64,
    pub duration_ms: f64,
    pub clamped_by_neighbor: bool,
    pub clamped_by_handle: bool,
    pub zero_cross_offset_frames: i64,
    pub curve: CrossfadeCurve,
    pub center_bias: f64,
}

impl SeamCrossfade {
    pub fn gains_at_frame(&self, frame: u64) -> (f64, f64) {
        if self.duration_frames == 0 {
            return if frame < self.boundary_frame {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            };
        }
        if frame <= self.start_frame {
            return (1.0, 0.0);
        }
        if frame >= self.end_frame {
            return (0.0, 1.0);
        }
        let elapsed = frame.saturating_sub(self.start_frame) as f64;
        let t = elapsed / (self.duration_frames as f64);
        self.curve.gains_at(t)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompPlanSnapshot {
    pub track_id: CompTrackId,
    pub revision: u64,
    pub regions: BTreeMap<CompRegionId, TakeRegion>,
    pub seams: BTreeMap<CompSeamId, SeamCrossfade>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwipeApplyReport {
    pub applied_region_id: CompRegionId,
    pub overlap_mode: OverlapResolutionMode,
    pub trim_records: Vec<TrimRecord>,
    pub created_seam_ids: Vec<CompSeamId>,
    pub removed_seam_ids: Vec<CompSeamId>,
    pub clamped_seam_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundarySlideReport {
    pub seam_id: CompSeamId,
    pub old_boundary_frame: u64,
    pub new_boundary_frame: u64,
    pub left_region_id: CompRegionId,
    pub right_region_id: CompRegionId,
    pub updated_crossfade: SeamCrossfade,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SwipeCompError {
    InvalidSampleRate(u32),
    InvalidCrossfadeRange {
        min_ms: f64,
        max_ms: f64,
        default_ms: f64,
    },
    NonFiniteParameter(&'static str),
    InvalidRegionRatio(f64),
    InvalidCenterBias(f64),
    InvalidRange {
        start_frame: u64,
        end_frame: u64,
    },
    RegionNotFound(CompRegionId),
    SeamNotFound(CompSeamId),
    RegionLocked(CompRegionId),
    InsufficientHandle {
        region_id: CompRegionId,
        required: u64,
        available: u64,
    },
    BoundaryOutOfBounds {
        requested: u64,
        min_allowed: u64,
        max_allowed: u64,
    },
    ZeroCrossWindowInvalid(f64),
    FrameOverflow,
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    NothingToUndo,
    NothingToRedo,
    OverlapInvariantViolated {
        left_region_id: CompRegionId,
        right_region_id: CompRegionId,
    },
    SeamReferenceBroken(CompSeamId),
}

impl fmt::Display for SwipeCompError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => write!(f, "采样率无效：{sr} Hz，必须大于零"),
            Self::InvalidCrossfadeRange {
                min_ms,
                max_ms,
                default_ms,
            } => write!(
                f,
                "交叉淡化时长范围无效：最小 {min_ms} 毫秒，默认 {default_ms} 毫秒，最大 {max_ms} 毫秒"
            ),
            Self::NonFiniteParameter(name) => write!(f, "参数包含非有限数值：{name}"),
            Self::InvalidRegionRatio(ratio) => {
                write!(f, "相邻片段淡化占比上限无效：{ratio}，必须在 (0, 0.5] 内")
            }
            Self::InvalidCenterBias(bias) => {
                write!(f, "交叉淡化中心偏移无效：{bias}，必须在 [-1, 1] 内")
            }
            Self::InvalidRange {
                start_frame,
                end_frame,
            } => write!(f, "时间区间无效：起始帧 {start_frame}，结束帧 {end_frame}"),
            Self::RegionNotFound(id) => write!(f, "找不到指定的拼轨片段编号：{}", id.0),
            Self::SeamNotFound(id) => write!(f, "找不到指定的接缝编号：{}", id.0),
            Self::RegionLocked(id) => write!(f, "目标片段已锁定，无法裁剪或调整边界：{}", id.0),
            Self::InsufficientHandle {
                region_id,
                required,
                available,
            } => write!(
                f,
                "片段 {} 的可用素材余量不足：需要 {required} 帧，仅剩 {available} 帧",
                region_id.0
            ),
            Self::BoundaryOutOfBounds {
                requested,
                min_allowed,
                max_allowed,
            } => write!(
                f,
                "接缝边界帧 {requested} 超出允许范围：[{min_allowed}, {max_allowed}]"
            ),
            Self::ZeroCrossWindowInvalid(ms) => {
                write!(f, "零交叉搜索窗口无效：{ms} 毫秒，必须在 [0, 20] 内")
            }
            Self::FrameOverflow => write!(f, "采样帧位置计算发生溢出"),
            Self::RevisionConflict { expected, actual } => {
                write!(f, "修订号冲突：期望 {expected}，实际 {actual}")
            }
            Self::NothingToUndo => write!(f, "撤销栈已空，无可撤销操作"),
            Self::NothingToRedo => write!(f, "重做栈已空，无可重做操作"),
            Self::OverlapInvariantViolated {
                left_region_id,
                right_region_id,
            } => write!(
                f,
                "检测到未消除的重叠区间：片段 {} 与片段 {}",
                left_region_id.0, right_region_id.0
            ),
            Self::SeamReferenceBroken(id) => write!(f, "接缝引用已失效：{}", id.0),
        }
    }
}

impl Error for SwipeCompError {}

pub fn ms_to_frames(ms: f64, sample_rate_hz: u32) -> Result<u64, SwipeCompError> {
    if sample_rate_hz == 0 {
        return Err(SwipeCompError::InvalidSampleRate(sample_rate_hz));
    }
    if !ms.is_finite() || ms < 0.0 {
        return Err(SwipeCompError::NonFiniteParameter("毫秒时长"));
    }
    let frames = (ms * (sample_rate_hz as f64) / 1000.0).round();
    if !frames.is_finite() || frames > (u64::MAX as f64) {
        return Err(SwipeCompError::FrameOverflow);
    }
    Ok(frames as u64)
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> Result<f64, SwipeCompError> {
    if sample_rate_hz == 0 {
        return Err(SwipeCompError::InvalidSampleRate(sample_rate_hz));
    }
    Ok((frames as f64) * 1000.0 / (sample_rate_hz as f64))
}

pub fn verify_revision(expected: u64, actual: u64) -> Result<(), SwipeCompError> {
    if expected != actual {
        return Err(SwipeCompError::RevisionConflict { expected, actual });
    }
    Ok(())
}

pub fn resolve_crossfade_window(
    boundary_frame: u64,
    left: &TakeRegion,
    right: &TakeRegion,
    requested_frames: u64,
    max_region_ratio: f64,
    center_bias: f64,
    preserve_source_handles: bool,
) -> (u64, u64, bool, bool) {
    let ratio = if max_region_ratio.is_finite() {
        max_region_ratio.clamp(0.01, 0.5)
    } else {
        0.5
    };
    let bias = if center_bias.is_finite() {
        center_bias.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let left_len = left.len_frames();
    let right_len = right.len_frames();
    let left_cap_ratio = ((left_len as f64) * ratio).floor() as u64;
    let right_cap_ratio = ((right_len as f64) * ratio).floor() as u64;

    let left_ratio_frac = 0.5 * (1.0 - bias);
    let right_ratio_frac = 0.5 * (1.0 + bias);
    let desired_left = ((requested_frames as f64) * left_ratio_frac).round() as u64;
    let desired_right = requested_frames.saturating_sub(desired_left);

    let mut actual_left = desired_left.min(left_cap_ratio);
    let mut actual_right = desired_right.min(right_cap_ratio);
    let mut clamped_by_neighbor = actual_left < desired_left || actual_right < desired_right;
    let mut clamped_by_handle = false;

    if preserve_source_handles {
        if actual_left > right.pre_handle_frames {
            actual_left = right.pre_handle_frames;
            clamped_by_handle = true;
        }
        if actual_right > left.post_handle_frames {
            actual_right = left.post_handle_frames;
            clamped_by_handle = true;
        }
    }

    if actual_left == 0 && actual_right == 0 && requested_frames > 0 && right_ratio_frac > 0.0 {
        if left_cap_ratio == 0 || right_cap_ratio == 0 {
            clamped_by_neighbor = true;
        }
    }

    let start_frame = boundary_frame.saturating_sub(actual_left);
    let end_frame = boundary_frame.saturating_add(actual_right);
    (
        start_frame,
        end_frame,
        clamped_by_neighbor,
        clamped_by_handle,
    )
}

pub fn find_nearest_zero_crossing(
    target_frame: u64,
    search_radius_frames: u64,
    pcm_samples: &[f32],
    window_origin_frame: u64,
) -> i64 {
    if pcm_samples.len() < 2 || search_radius_frames == 0 {
        return 0;
    }
    let window_end = window_origin_frame.saturating_add(pcm_samples.len() as u64);
    let min_frame = target_frame
        .saturating_sub(search_radius_frames)
        .max(window_origin_frame.saturating_add(1));
    let max_frame = target_frame
        .saturating_add(search_radius_frames)
        .min(window_end.saturating_sub(1));
    if min_frame > max_frame {
        return 0;
    }
    let mut best_offset: Option<i64> = None;
    let mut best_abs: u64 = u64::MAX;
    for frame in min_frame..=max_frame {
        let idx = (frame - window_origin_frame) as usize;
        let prev = pcm_samples[idx - 1];
        let curr = pcm_samples[idx];
        if !prev.is_finite() || !curr.is_finite() {
            continue;
        }
        let is_crossing = curr == 0.0 || (prev < 0.0 && curr > 0.0) || (prev > 0.0 && curr < 0.0);
        if is_crossing {
            let offset = if frame >= target_frame {
                (frame - target_frame) as i64
            } else {
                -((target_frame - frame) as i64)
            };
            let abs_off = offset.unsigned_abs();
            if abs_off < best_abs || (abs_off == best_abs && Some(offset) < best_offset) {
                best_abs = abs_off;
                best_offset = Some(offset);
            }
        }
    }
    best_offset.unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct SwipeCompPlanner {
    track_id: CompTrackId,
    policy: SwipeCompPolicy,
    revision: u64,
    next_region_id: u64,
    next_seam_id: u64,
    regions: BTreeMap<CompRegionId, TakeRegion>,
    seams: BTreeMap<CompSeamId, SeamCrossfade>,
    seam_overrides: BTreeMap<(CompRegionId, CompRegionId), (f64, CrossfadeCurve, f64)>,
    undo_stack: Vec<CompPlanSnapshot>,
    redo_stack: Vec<CompPlanSnapshot>,
}

impl SwipeCompPlanner {
    pub fn new(track_id: CompTrackId, policy: SwipeCompPolicy) -> Result<Self, SwipeCompError> {
        policy.validate()?;
        Ok(Self {
            track_id,
            policy,
            revision: 0,
            next_region_id: 1,
            next_seam_id: 1,
            regions: BTreeMap::new(),
            seams: BTreeMap::new(),
            seam_overrides: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn track_id(&self) -> CompTrackId {
        self.track_id
    }

    pub fn policy(&self) -> SwipeCompPolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: SwipeCompPolicy) -> Result<(), SwipeCompError> {
        policy.validate()?;
        self.policy = policy;
        self.recompute_seams()?;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn regions(&self) -> &BTreeMap<CompRegionId, TakeRegion> {
        &self.regions
    }

    pub fn seams(&self) -> &BTreeMap<CompSeamId, SeamCrossfade> {
        &self.seams
    }

    pub fn ordered_regions(&self) -> Vec<&TakeRegion> {
        let mut list: Vec<&TakeRegion> = self.regions.values().collect();
        list.sort_by_key(|r| (r.start_frame, r.end_frame, r.region_id));
        list
    }

    pub fn snapshot(&self) -> CompPlanSnapshot {
        CompPlanSnapshot {
            track_id: self.track_id,
            revision: self.revision,
            regions: self.regions.clone(),
            seams: self.seams.clone(),
        }
    }

    pub fn set_region_locked(
        &mut self,
        region_id: CompRegionId,
        locked: bool,
    ) -> Result<(), SwipeCompError> {
        let region = self
            .regions
            .get_mut(&region_id)
            .ok_or(SwipeCompError::RegionNotFound(region_id))?;
        region.locked = locked;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn has_overlaps(&self) -> bool {
        let ordered = self.ordered_regions();
        ordered
            .windows(2)
            .any(|w| w[0].end_frame > w[1].start_frame)
    }

    pub fn total_covered_frames(&self) -> u64 {
        self.ordered_regions()
            .into_iter()
            .fold(0u64, |acc, r| acc.saturating_add(r.len_frames()))
    }

    pub fn audit_invariants(&self) -> Result<(), SwipeCompError> {
        let ordered = self.ordered_regions();
        for region in &ordered {
            region.validate()?;
        }
        for pair in ordered.windows(2) {
            if pair[0].end_frame > pair[1].start_frame {
                return Err(SwipeCompError::OverlapInvariantViolated {
                    left_region_id: pair[0].region_id,
                    right_region_id: pair[1].region_id,
                });
            }
        }
        for (seam_id, seam) in &self.seams {
            if !self.regions.contains_key(&seam.outgoing_region_id)
                || !self.regions.contains_key(&seam.incoming_region_id)
            {
                return Err(SwipeCompError::SeamReferenceBroken(*seam_id));
            }
        }
        Ok(())
    }

    pub fn apply_swipe(
        &mut self,
        swipe: SwipeRange,
        pre_handle_frames: u64,
        post_handle_frames: u64,
    ) -> Result<SwipeApplyReport, SwipeCompError> {
        if swipe.end_frame <= swipe.start_frame {
            return Err(SwipeCompError::InvalidRange {
                start_frame: swipe.start_frame,
                end_frame: swipe.end_frame,
            });
        }

        let overlapping_ids: Vec<CompRegionId> = self
            .regions
            .values()
            .filter(|r| r.end_frame > swipe.start_frame && r.start_frame < swipe.end_frame)
            .map(|r| r.region_id)
            .collect();

        for id in &overlapping_ids {
            if let Some(region) = self.regions.get(id)
                && region.locked
            {
                return Err(SwipeCompError::RegionLocked(*id));
            }
        }

        self.push_undo_snapshot();
        let old_seam_ids: BTreeSet<CompSeamId> = self.seams.keys().copied().collect();
        let mut trim_records = Vec::new();
        let mut applied_start = swipe.start_frame;
        let mut applied_end = swipe.end_frame;
        let mut applied_pre = pre_handle_frames;
        let mut applied_post = post_handle_frames;

        for id in overlapping_ids {
            let Some(existing) = self.regions.remove(&id) else {
                continue;
            };
            let orig_start = existing.start_frame;
            let orig_end = existing.end_frame;

            let fully_covered = orig_start >= applied_start && orig_end <= applied_end;
            let strictly_contains = orig_start < applied_start && orig_end > applied_end;
            let overlaps_left = orig_start < applied_start && orig_end > applied_start;
            let overlaps_right = orig_start < applied_end && orig_end > applied_end;

            if fully_covered {
                trim_records.push(TrimRecord {
                    region_id: id,
                    lane_id: existing.lane_id,
                    action: TrimActionKind::ReplacedCovered,
                    original_start: orig_start,
                    original_end: orig_end,
                    resulting_start: None,
                    resulting_end: None,
                    trimmed_frames: existing.len_frames(),
                });
            } else if strictly_contains {
                let left_trim = orig_end.saturating_sub(applied_start);
                let left_region = TakeRegion {
                    region_id: id,
                    lane_id: existing.lane_id,
                    start_frame: orig_start,
                    end_frame: applied_start,
                    source_offset_frames: existing.source_offset_frames,
                    pre_handle_frames: existing.pre_handle_frames,
                    post_handle_frames: existing.post_handle_frames.saturating_add(left_trim),
                    locked: false,
                };
                self.regions.insert(id, left_region);

                let right_shift = applied_end.saturating_sub(orig_start);
                let right_id = self.alloc_region_id();
                let right_region = TakeRegion {
                    region_id: right_id,
                    lane_id: existing.lane_id,
                    start_frame: applied_end,
                    end_frame: orig_end,
                    source_offset_frames: existing.source_offset_frames.saturating_add(right_shift),
                    pre_handle_frames: existing.pre_handle_frames.saturating_add(right_shift),
                    post_handle_frames: existing.post_handle_frames,
                    locked: false,
                };
                self.regions.insert(right_id, right_region);

                trim_records.push(TrimRecord {
                    region_id: id,
                    lane_id: existing.lane_id,
                    action: TrimActionKind::SplitByInsertion,
                    original_start: orig_start,
                    original_end: orig_end,
                    resulting_start: Some(orig_start),
                    resulting_end: Some(applied_start),
                    trimmed_frames: applied_end.saturating_sub(applied_start),
                });
            } else if overlaps_left {
                let overlap = orig_end.saturating_sub(applied_start);
                let (new_orig_end, new_applied_start, action) = match self.policy.overlap_mode {
                    OverlapResolutionMode::TrimIncoming => {
                        let shift = orig_end.saturating_sub(applied_start);
                        applied_pre = applied_pre.saturating_add(shift);
                        (orig_end, orig_end, TrimActionKind::TrimmedIncoming)
                    }
                    OverlapResolutionMode::SplitCentered => {
                        let mid = applied_start.saturating_add(overlap / 2);
                        let shift = mid.saturating_sub(applied_start);
                        applied_pre = applied_pre.saturating_add(shift);
                        (mid, mid, TrimActionKind::SplitBothCentered)
                    }
                    OverlapResolutionMode::AutoCrossfade | OverlapResolutionMode::TrimOutgoing => (
                        applied_start,
                        applied_start,
                        TrimActionKind::TrimmedOutgoing,
                    ),
                };
                applied_start = new_applied_start;
                let trimmed = orig_end.saturating_sub(new_orig_end);
                if new_orig_end > orig_start {
                    self.regions.insert(
                        id,
                        TakeRegion {
                            region_id: id,
                            lane_id: existing.lane_id,
                            start_frame: orig_start,
                            end_frame: new_orig_end,
                            source_offset_frames: existing.source_offset_frames,
                            pre_handle_frames: existing.pre_handle_frames,
                            post_handle_frames: existing.post_handle_frames.saturating_add(trimmed),
                            locked: false,
                        },
                    );
                }
                trim_records.push(TrimRecord {
                    region_id: id,
                    lane_id: existing.lane_id,
                    action,
                    original_start: orig_start,
                    original_end: orig_end,
                    resulting_start: if new_orig_end > orig_start {
                        Some(orig_start)
                    } else {
                        None
                    },
                    resulting_end: if new_orig_end > orig_start {
                        Some(new_orig_end)
                    } else {
                        None
                    },
                    trimmed_frames: trimmed,
                });
            } else if overlaps_right {
                let overlap = applied_end.saturating_sub(orig_start);
                let (new_orig_start, new_applied_end, action) = match self.policy.overlap_mode {
                    OverlapResolutionMode::TrimIncoming => {
                        let shrink = applied_end.saturating_sub(orig_start);
                        applied_post = applied_post.saturating_add(shrink);
                        (orig_start, orig_start, TrimActionKind::TrimmedIncoming)
                    }
                    OverlapResolutionMode::SplitCentered => {
                        let mid = orig_start.saturating_add(overlap / 2);
                        let shrink = applied_end.saturating_sub(mid);
                        applied_post = applied_post.saturating_add(shrink);
                        (mid, mid, TrimActionKind::SplitBothCentered)
                    }
                    OverlapResolutionMode::AutoCrossfade | OverlapResolutionMode::TrimOutgoing => {
                        (applied_end, applied_end, TrimActionKind::TrimmedOutgoing)
                    }
                };
                applied_end = new_applied_end;
                let trimmed = new_orig_start.saturating_sub(orig_start);
                if orig_end > new_orig_start {
                    self.regions.insert(
                        id,
                        TakeRegion {
                            region_id: id,
                            lane_id: existing.lane_id,
                            start_frame: new_orig_start,
                            end_frame: orig_end,
                            source_offset_frames: existing
                                .source_offset_frames
                                .saturating_add(trimmed),
                            pre_handle_frames: existing.pre_handle_frames.saturating_add(trimmed),
                            post_handle_frames: existing.post_handle_frames,
                            locked: false,
                        },
                    );
                }
                trim_records.push(TrimRecord {
                    region_id: id,
                    lane_id: existing.lane_id,
                    action,
                    original_start: orig_start,
                    original_end: orig_end,
                    resulting_start: if orig_end > new_orig_start {
                        Some(new_orig_start)
                    } else {
                        None
                    },
                    resulting_end: if orig_end > new_orig_start {
                        Some(orig_end)
                    } else {
                        None
                    },
                    trimmed_frames: trimmed,
                });
            }
        }

        let new_id = self.alloc_region_id();
        if applied_end > applied_start {
            self.regions.insert(
                new_id,
                TakeRegion {
                    region_id: new_id,
                    lane_id: swipe.lane_id,
                    start_frame: applied_start,
                    end_frame: applied_end,
                    source_offset_frames: 0,
                    pre_handle_frames: applied_pre,
                    post_handle_frames: applied_post,
                    locked: false,
                },
            );
        }

        self.recompute_seams()?;
        self.redo_stack.clear();
        self.revision = self.revision.saturating_add(1);

        let new_seam_ids: BTreeSet<CompSeamId> = self.seams.keys().copied().collect();
        let created_seam_ids: Vec<CompSeamId> =
            new_seam_ids.difference(&old_seam_ids).copied().collect();
        let removed_seam_ids: Vec<CompSeamId> =
            old_seam_ids.difference(&new_seam_ids).copied().collect();
        let clamped_seam_count = self
            .seams
            .values()
            .filter(|s| s.clamped_by_neighbor || s.clamped_by_handle)
            .count();

        Ok(SwipeApplyReport {
            applied_region_id: new_id,
            overlap_mode: self.policy.overlap_mode,
            trim_records,
            created_seam_ids,
            removed_seam_ids,
            clamped_seam_count,
        })
    }

    pub fn slide_seam_boundary(
        &mut self,
        seam_id: CompSeamId,
        new_boundary_frame: u64,
    ) -> Result<BoundarySlideReport, SwipeCompError> {
        let seam = self
            .seams
            .get(&seam_id)
            .cloned()
            .ok_or(SwipeCompError::SeamNotFound(seam_id))?;
        let left = self
            .regions
            .get(&seam.outgoing_region_id)
            .cloned()
            .ok_or(SwipeCompError::RegionNotFound(seam.outgoing_region_id))?;
        let right = self
            .regions
            .get(&seam.incoming_region_id)
            .cloned()
            .ok_or(SwipeCompError::RegionNotFound(seam.incoming_region_id))?;
        if left.locked {
            return Err(SwipeCompError::RegionLocked(left.region_id));
        }
        if right.locked {
            return Err(SwipeCompError::RegionLocked(right.region_id));
        }

        let min_allowed = left.start_frame.saturating_add(1);
        let max_allowed = right.end_frame.saturating_sub(1);
        if new_boundary_frame < min_allowed || new_boundary_frame > max_allowed {
            return Err(SwipeCompError::BoundaryOutOfBounds {
                requested: new_boundary_frame,
                min_allowed,
                max_allowed,
            });
        }

        let old_boundary = seam.boundary_frame;
        if self.policy.preserve_source_handles {
            if new_boundary_frame > old_boundary {
                let extend = new_boundary_frame - old_boundary;
                if extend > left.post_handle_frames {
                    return Err(SwipeCompError::InsufficientHandle {
                        region_id: left.region_id,
                        required: extend,
                        available: left.post_handle_frames,
                    });
                }
            } else if new_boundary_frame < old_boundary {
                let extend = old_boundary - new_boundary_frame;
                if extend > right.pre_handle_frames {
                    return Err(SwipeCompError::InsufficientHandle {
                        region_id: right.region_id,
                        required: extend,
                        available: right.pre_handle_frames,
                    });
                }
            }
        }

        self.push_undo_snapshot();
        if let Some(left_mut) = self.regions.get_mut(&left.region_id) {
            if new_boundary_frame >= old_boundary {
                let delta = new_boundary_frame - old_boundary;
                left_mut.post_handle_frames = left_mut.post_handle_frames.saturating_sub(delta);
            } else {
                let delta = old_boundary - new_boundary_frame;
                left_mut.post_handle_frames = left_mut.post_handle_frames.saturating_add(delta);
            }
            left_mut.end_frame = new_boundary_frame;
        }
        if let Some(right_mut) = self.regions.get_mut(&right.region_id) {
            if new_boundary_frame >= old_boundary {
                let delta = new_boundary_frame - old_boundary;
                right_mut.source_offset_frames =
                    right_mut.source_offset_frames.saturating_add(delta);
                right_mut.pre_handle_frames = right_mut.pre_handle_frames.saturating_add(delta);
            } else {
                let delta = old_boundary - new_boundary_frame;
                right_mut.source_offset_frames =
                    right_mut.source_offset_frames.saturating_sub(delta);
                right_mut.pre_handle_frames = right_mut.pre_handle_frames.saturating_sub(delta);
            }
            right_mut.start_frame = new_boundary_frame;
        }

        self.recompute_seams()?;
        self.redo_stack.clear();
        self.revision = self.revision.saturating_add(1);

        let updated = self
            .seams
            .values()
            .find(|s| {
                s.outgoing_region_id == left.region_id && s.incoming_region_id == right.region_id
            })
            .cloned()
            .ok_or(SwipeCompError::SeamReferenceBroken(seam_id))?;

        Ok(BoundarySlideReport {
            seam_id: updated.seam_id,
            old_boundary_frame: old_boundary,
            new_boundary_frame,
            left_region_id: left.region_id,
            right_region_id: right.region_id,
            updated_crossfade: updated,
        })
    }

    pub fn override_seam_crossfade(
        &mut self,
        seam_id: CompSeamId,
        duration_ms: f64,
        curve: CrossfadeCurve,
        center_bias: f64,
    ) -> Result<SeamCrossfade, SwipeCompError> {
        if !duration_ms.is_finite() {
            return Err(SwipeCompError::NonFiniteParameter("接缝交叉淡化时长"));
        }
        if !center_bias.is_finite() {
            return Err(SwipeCompError::NonFiniteParameter("交叉淡化中心偏移"));
        }
        if center_bias < -1.0 || center_bias > 1.0 {
            return Err(SwipeCompError::InvalidCenterBias(center_bias));
        }
        if duration_ms < self.policy.min_crossfade_ms || duration_ms > self.policy.max_crossfade_ms
        {
            return Err(SwipeCompError::InvalidCrossfadeRange {
                min_ms: self.policy.min_crossfade_ms,
                max_ms: self.policy.max_crossfade_ms,
                default_ms: duration_ms,
            });
        }
        let seam = self
            .seams
            .get(&seam_id)
            .cloned()
            .ok_or(SwipeCompError::SeamNotFound(seam_id))?;

        self.push_undo_snapshot();
        self.seam_overrides.insert(
            (seam.outgoing_region_id, seam.incoming_region_id),
            (duration_ms, curve, center_bias),
        );
        self.recompute_seams()?;
        self.redo_stack.clear();
        self.revision = self.revision.saturating_add(1);

        self.seams
            .get(&seam_id)
            .cloned()
            .ok_or(SwipeCompError::SeamNotFound(seam_id))
    }

    pub fn snap_seam_to_zero_crossing(
        &mut self,
        seam_id: CompSeamId,
        pcm_samples: &[f32],
        window_origin_frame: u64,
    ) -> Result<SeamCrossfade, SwipeCompError> {
        let seam = self
            .seams
            .get(&seam_id)
            .cloned()
            .ok_or(SwipeCompError::SeamNotFound(seam_id))?;
        let radius_frames =
            ms_to_frames(self.policy.zero_cross_search_ms, self.policy.sample_rate_hz)?;
        let offset = find_nearest_zero_crossing(
            seam.boundary_frame,
            radius_frames,
            pcm_samples,
            window_origin_frame,
        );
        if offset == 0 {
            return Ok(seam);
        }
        let target_boundary = if offset >= 0 {
            seam.boundary_frame.saturating_add(offset as u64)
        } else {
            seam.boundary_frame.saturating_sub(offset.unsigned_abs())
        };
        let report = self.slide_seam_boundary(seam_id, target_boundary)?;
        let mut updated = report.updated_crossfade;
        updated.zero_cross_offset_frames = offset;
        if let Some(slot) = self.seams.get_mut(&updated.seam_id) {
            slot.zero_cross_offset_frames = offset;
        }
        Ok(updated)
    }

    pub fn undo(&mut self) -> Result<CompPlanSnapshot, SwipeCompError> {
        let prev = self.undo_stack.pop().ok_or(SwipeCompError::NothingToUndo)?;
        self.redo_stack.push(self.snapshot());
        self.regions = prev.regions.clone();
        self.seams = prev.seams.clone();
        self.revision = prev.revision;
        Ok(prev)
    }

    pub fn redo(&mut self) -> Result<CompPlanSnapshot, SwipeCompError> {
        let next = self.redo_stack.pop().ok_or(SwipeCompError::NothingToRedo)?;
        self.undo_stack.push(self.snapshot());
        self.regions = next.regions.clone();
        self.seams = next.seams.clone();
        self.revision = next.revision;
        Ok(next)
    }

    fn alloc_region_id(&mut self) -> CompRegionId {
        let id = CompRegionId(self.next_region_id);
        self.next_region_id = self.next_region_id.saturating_add(1);
        id
    }

    fn alloc_seam_id(&mut self) -> CompSeamId {
        let id = CompSeamId(self.next_seam_id);
        self.next_seam_id = self.next_seam_id.saturating_add(1);
        id
    }

    fn push_undo_snapshot(&mut self) {
        if self.policy.max_undo_depth == 0 {
            return;
        }
        if self.undo_stack.len() >= self.policy.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.snapshot());
    }

    fn recompute_seams(&mut self) -> Result<(), SwipeCompError> {
        let existing_ids: BTreeMap<(CompRegionId, CompRegionId), CompSeamId> = self
            .seams
            .values()
            .map(|s| ((s.outgoing_region_id, s.incoming_region_id), s.seam_id))
            .collect();
        let ordered: Vec<TakeRegion> = self.ordered_regions().into_iter().cloned().collect();
        let mut next_seams = BTreeMap::new();

        for pair in ordered.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            if left.end_frame != right.start_frame || left.lane_id == right.lane_id {
                continue;
            }
            let key = (left.region_id, right.region_id);
            let seam_id = if let Some(id) = existing_ids.get(&key).copied() {
                id
            } else {
                self.alloc_seam_id()
            };
            let (req_ms, curve, bias) = self.seam_overrides.get(&key).copied().unwrap_or((
                self.policy.default_crossfade_ms,
                self.policy.default_curve,
                0.0,
            ));
            let req_frames = ms_to_frames(req_ms, self.policy.sample_rate_hz)?;
            let (start_frame, end_frame, clamped_by_neighbor, clamped_by_handle) =
                resolve_crossfade_window(
                    left.end_frame,
                    left,
                    right,
                    req_frames,
                    self.policy.max_region_ratio,
                    bias,
                    self.policy.preserve_source_handles,
                );
            let duration_frames = end_frame.saturating_sub(start_frame);
            let duration_ms = frames_to_ms(duration_frames, self.policy.sample_rate_hz)?;
            next_seams.insert(
                seam_id,
                SeamCrossfade {
                    seam_id,
                    outgoing_region_id: left.region_id,
                    incoming_region_id: right.region_id,
                    outgoing_lane_id: left.lane_id,
                    incoming_lane_id: right.lane_id,
                    boundary_frame: left.end_frame,
                    start_frame,
                    end_frame,
                    duration_frames,
                    duration_ms,
                    clamped_by_neighbor,
                    clamped_by_handle,
                    zero_cross_offset_frames: 0,
                    curve,
                    center_bias: bias,
                },
            );
        }

        self.seams = next_seams;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

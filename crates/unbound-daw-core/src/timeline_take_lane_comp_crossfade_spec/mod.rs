#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const DEFAULT_CROSSFADE_MS: f64 = 10.0;
const MIN_CROSSFADE_MS: f64 = 2.0;
const MAX_CROSSFADE_MS: f64 = 50.0;
const DEFAULT_MAX_UNDO_DEPTH: usize = 256;
const MAX_TAKE_LANES_PER_TRACK: usize = 64;
const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;

pub fn default_crossfade_ms() -> f64 {
    DEFAULT_CROSSFADE_MS
}

pub fn min_crossfade_ms() -> f64 {
    MIN_CROSSFADE_MS
}

pub fn max_crossfade_ms() -> f64 {
    MAX_CROSSFADE_MS
}

pub fn default_max_undo_depth() -> usize {
    DEFAULT_MAX_UNDO_DEPTH
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TakeClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CompSliceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SeamKey {
    pub left_slice_id: CompSliceId,
    pub right_slice_id: CompSliceId,
}

impl SeamKey {
    pub fn new(left_slice_id: CompSliceId, right_slice_id: CompSliceId) -> Self {
        Self {
            left_slice_id,
            right_slice_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TakeLaneCompError {
    EmptyTrackName,
    EmptyTakeLaneLabel,
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTicksPerSecond {
        ticks_per_second: u64,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    NonFiniteGainDb {
        gain_db: f64,
    },
    TakeLaneAlreadyExists(TakeLaneId),
    TakeLaneNotFound(TakeLaneId),
    TakeLaneLimitExceeded {
        max_lanes: usize,
    },
    TakeLaneLocked(TakeLaneId),
    TakeClipOverlap {
        lane_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
    },
    TakeCoverageMissing {
        lane_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
    },
    CompSliceNotFound(CompSliceId),
    SplitTickOutOfBounds {
        slice_id: CompSliceId,
        split_tick: u64,
    },
    NonFiniteCrossfadeParameter {
        field: &'static str,
    },
    CrossfadeDurationOutOfRange {
        duration_ms: f64,
    },
    CrossfadeCenterBiasOutOfRange {
        center_bias: f64,
    },
    CrossfadeBoundaryOverlap {
        left_seam_tick: u64,
        right_seam_tick: u64,
        required_ticks: u64,
        available_ticks: u64,
    },
    CrossfadeExceedsSegmentHalf {
        seam_tick: u64,
        required_ticks: u64,
        max_allowed_ticks: u64,
    },
    CrossfadeExceedsHandleBudget {
        seam_tick: u64,
        required_frames: u64,
        available_frames: u64,
    },
    AdjacentSeamNotFound {
        left_slice_id: CompSliceId,
        right_slice_id: CompSliceId,
    },
    SeamSlideOutOfBounds {
        new_boundary_tick: u64,
        min_tick: u64,
        max_tick: u64,
    },
    NothingToUndo,
    NothingToRedo,
    SnapshotNotFound(SnapshotId),
    InvalidUndoDepth,
    TickArithmeticOverflow,
}

impl fmt::Display for TakeLaneCompError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackName => write!(f, "轨道名称不能为空"),
            Self::EmptyTakeLaneLabel => write!(f, "录制子轨标签不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须大于零，当前值：{sample_rate_hz}")
            }
            Self::InvalidTicksPerSecond { ticks_per_second } => {
                write!(f, "每秒刻度数必须大于零，当前值：{ticks_per_second}")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "时间区间无效：起始刻度 {start_tick} 必须小于结束刻度 {end_tick}"
            ),
            Self::NonFiniteGainDb { gain_db } => {
                write!(f, "片段增益包含非有限数值：{gain_db}")
            }
            Self::TakeLaneAlreadyExists(lane_id) => {
                write!(f, "录制子轨已存在：{}", lane_id.0)
            }
            Self::TakeLaneNotFound(lane_id) => {
                write!(f, "找不到指定的录制子轨：{}", lane_id.0)
            }
            Self::TakeLaneLimitExceeded { max_lanes } => {
                write!(f, "单轨录制子轨数量已达上限：{max_lanes}")
            }
            Self::TakeLaneLocked(lane_id) => {
                write!(f, "录制子轨已锁定，无法执行修改：{}", lane_id.0)
            }
            Self::TakeClipOverlap {
                lane_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "录制子轨 {} 在区间 [{start_tick}, {end_tick}) 存在片段重叠",
                lane_id.0
            ),
            Self::TakeCoverageMissing {
                lane_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "录制子轨 {} 在区间 [{start_tick}, {end_tick}) 缺少完整素材覆盖",
                lane_id.0
            ),
            Self::CompSliceNotFound(slice_id) => {
                write!(f, "找不到指定的拼轨切片：{}", slice_id.0)
            }
            Self::SplitTickOutOfBounds {
                slice_id,
                split_tick,
            } => write!(
                f,
                "切分刻度 {split_tick} 不在拼轨切片 {} 的有效内部区间",
                slice_id.0
            ),
            Self::NonFiniteCrossfadeParameter { field } => {
                write!(f, "交叉淡化参数 {field} 包含非有限数值")
            }
            Self::CrossfadeDurationOutOfRange { duration_ms } => write!(
                f,
                "交叉淡化时长 {duration_ms} 毫秒超出允许范围（2 至 50 毫秒）"
            ),
            Self::CrossfadeCenterBiasOutOfRange { center_bias } => write!(
                f,
                "交叉淡化中心偏移 {center_bias} 超出允许范围（-1.0 至 1.0）"
            ),
            Self::CrossfadeBoundaryOverlap {
                left_seam_tick,
                right_seam_tick,
                required_ticks,
                available_ticks,
            } => write!(
                f,
                "相邻交叉淡化边界重叠：接缝 {left_seam_tick} 与 {right_seam_tick} 需要 {required_ticks} 刻度，但可用区间仅 {available_ticks} 刻度"
            ),
            Self::CrossfadeExceedsSegmentHalf {
                seam_tick,
                required_ticks,
                max_allowed_ticks,
            } => write!(
                f,
                "接缝 {seam_tick} 交叉淡化半宽 {required_ticks} 刻度超过片段半长上限 {max_allowed_ticks} 刻度"
            ),
            Self::CrossfadeExceedsHandleBudget {
                seam_tick,
                required_frames,
                available_frames,
            } => write!(
                f,
                "接缝 {seam_tick} 交叉淡化所需素材余量 {required_frames} 帧超出可用余量 {available_frames} 帧"
            ),
            Self::AdjacentSeamNotFound {
                left_slice_id,
                right_slice_id,
            } => write!(
                f,
                "切片 {} 与 {} 不构成相邻拼轨接缝",
                left_slice_id.0, right_slice_id.0
            ),
            Self::SeamSlideOutOfBounds {
                new_boundary_tick,
                min_tick,
                max_tick,
            } => write!(
                f,
                "接缝滑移目标刻度 {new_boundary_tick} 超出允许区间 ({min_tick}, {max_tick})"
            ),
            Self::NothingToUndo => write!(f, "撤销栈为空，无可撤销的拼轨快照"),
            Self::NothingToRedo => write!(f, "重做栈为空，无可重做的拼轨快照"),
            Self::SnapshotNotFound(snapshot_id) => {
                write!(f, "找不到指定的拼轨撤销快照：{}", snapshot_id.0)
            }
            Self::InvalidUndoDepth => write!(f, "撤销栈深度上限必须大于零"),
            Self::TickArithmeticOverflow => write!(f, "时间刻度或采样帧运算发生溢出"),
        }
    }
}

impl Error for TakeLaneCompError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
}

impl CrossfadeCurveKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::EqualPower => "等功率",
            Self::Linear => "线性",
            Self::SCurve => "S 形等功率",
        }
    }

    pub fn gains_at(&self, progress: f64) -> Result<(f64, f64), TakeLaneCompError> {
        if !progress.is_finite() {
            return Err(TakeLaneCompError::NonFiniteCrossfadeParameter { field: "progress" });
        }
        let clamped = progress.clamp(0.0, 1.0);
        match self {
            Self::EqualPower => {
                let angle = clamped * FRAC_PI_2;
                Ok((angle.cos(), angle.sin()))
            }
            Self::Linear => Ok((1.0 - clamped, clamped)),
            Self::SCurve => {
                let shaped = clamped * clamped * (3.0 - 2.0 * clamped);
                let angle = shaped * FRAC_PI_2;
                Ok((angle.cos(), angle.sin()))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeSpec {
    pub duration_ms: f64,
    pub center_bias: f64,
    pub curve: CrossfadeCurveKind,
    pub zero_cross_snap: bool,
}

impl Default for CrossfadeSpec {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_CROSSFADE_MS,
            center_bias: 0.0,
            curve: CrossfadeCurveKind::EqualPower,
            zero_cross_snap: true,
        }
    }
}

impl CrossfadeSpec {
    pub fn new(
        duration_ms: f64,
        center_bias: f64,
        curve: CrossfadeCurveKind,
        zero_cross_snap: bool,
    ) -> Result<Self, TakeLaneCompError> {
        let spec = Self {
            duration_ms,
            center_bias,
            curve,
            zero_cross_snap,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), TakeLaneCompError> {
        if !self.duration_ms.is_finite() {
            return Err(TakeLaneCompError::NonFiniteCrossfadeParameter {
                field: "duration_ms",
            });
        }
        if !self.center_bias.is_finite() {
            return Err(TakeLaneCompError::NonFiniteCrossfadeParameter {
                field: "center_bias",
            });
        }
        if self.duration_ms < MIN_CROSSFADE_MS || self.duration_ms > MAX_CROSSFADE_MS {
            return Err(TakeLaneCompError::CrossfadeDurationOutOfRange {
                duration_ms: self.duration_ms,
            });
        }
        if self.center_bias < -1.0 || self.center_bias > 1.0 {
            return Err(TakeLaneCompError::CrossfadeCenterBiasOutOfRange {
                center_bias: self.center_bias,
            });
        }
        Ok(())
    }

    pub fn split_ticks(&self, ticks_per_second: u64) -> Result<(u64, u64), TakeLaneCompError> {
        if ticks_per_second == 0 {
            return Err(TakeLaneCompError::InvalidTicksPerSecond { ticks_per_second });
        }
        self.validate()?;
        let total_ticks_f = (self.duration_ms * (ticks_per_second as f64) / 1000.0).round();
        if !total_ticks_f.is_finite() || total_ticks_f < 0.0 {
            return Err(TakeLaneCompError::TickArithmeticOverflow);
        }
        let total_ticks = (total_ticks_f as u64).max(1);
        let left_ratio = (1.0 - self.center_bias) * 0.5;
        let left_ticks = ((total_ticks as f64) * left_ratio).round() as u64;
        let clamped_left = left_ticks.min(total_ticks);
        let right_ticks = total_ticks.saturating_sub(clamped_left);
        Ok((clamped_left, right_ticks))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeBoundaryPolicy {
    #[default]
    StrictRejectOverlap,
    ClampToNonOverlapping,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeClip {
    pub clip_id: TakeClipId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_frames: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub gain_db: f64,
}

impl TakeClip {
    pub fn new(
        clip_id: TakeClipId,
        start_tick: u64,
        end_tick: u64,
        source_offset_frames: u64,
        pre_handle_frames: u64,
        post_handle_frames: u64,
        gain_db: f64,
    ) -> Result<Self, TakeLaneCompError> {
        if start_tick >= end_tick {
            return Err(TakeLaneCompError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        if !gain_db.is_finite() {
            return Err(TakeLaneCompError::NonFiniteGainDb { gain_db });
        }
        Ok(Self {
            clip_id,
            start_tick,
            end_tick,
            source_offset_frames,
            pre_handle_frames,
            post_handle_frames,
            gain_db,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeLane {
    pub lane_id: TakeLaneId,
    pub take_index: u32,
    pub label_zh: String,
    pub locked: bool,
    clips: BTreeMap<u64, TakeClip>,
}

impl TakeLane {
    pub fn new(
        lane_id: TakeLaneId,
        take_index: u32,
        label_zh: String,
    ) -> Result<Self, TakeLaneCompError> {
        if label_zh.trim().is_empty() {
            return Err(TakeLaneCompError::EmptyTakeLaneLabel);
        }
        Ok(Self {
            lane_id,
            take_index,
            label_zh,
            locked: false,
            clips: BTreeMap::new(),
        })
    }

    pub fn add_clip(&mut self, clip: TakeClip) -> Result<(), TakeLaneCompError> {
        if self.locked {
            return Err(TakeLaneCompError::TakeLaneLocked(self.lane_id));
        }
        if clip.start_tick >= clip.end_tick {
            return Err(TakeLaneCompError::InvalidTickRange {
                start_tick: clip.start_tick,
                end_tick: clip.end_tick,
            });
        }
        if !clip.gain_db.is_finite() {
            return Err(TakeLaneCompError::NonFiniteGainDb {
                gain_db: clip.gain_db,
            });
        }
        if let Some((_, prev)) = self.clips.range(..=clip.start_tick).next_back() {
            if prev.end_tick > clip.start_tick {
                return Err(TakeLaneCompError::TakeClipOverlap {
                    lane_id: self.lane_id,
                    start_tick: clip.start_tick,
                    end_tick: clip.end_tick,
                });
            }
        }
        if let Some((_, next)) = self.clips.range(clip.start_tick..).next() {
            if next.start_tick < clip.end_tick {
                return Err(TakeLaneCompError::TakeClipOverlap {
                    lane_id: self.lane_id,
                    start_tick: clip.start_tick,
                    end_tick: clip.end_tick,
                });
            }
        }
        self.clips.insert(clip.start_tick, clip);
        Ok(())
    }

    pub fn clips(&self) -> &BTreeMap<u64, TakeClip> {
        &self.clips
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn covers_range(&self, start_tick: u64, end_tick: u64) -> Option<&TakeClip> {
        let (_, clip) = self.clips.range(..=start_tick).next_back()?;
        if clip.start_tick <= start_tick && clip.end_tick >= end_tick {
            Some(clip)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompSlice {
    pub slice_id: CompSliceId,
    pub lane_id: TakeLaneId,
    pub source_clip_id: TakeClipId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_frames: u64,
    pub gain_db: f64,
}

impl CompSlice {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeWindow {
    pub left_slice_id: CompSliceId,
    pub right_slice_id: CompSliceId,
    pub seam_tick: u64,
    pub window_start_tick: u64,
    pub window_end_tick: u64,
    pub effective_duration_ms: f64,
    pub curve: CrossfadeCurveKind,
    pub zero_cross_snap: bool,
    pub was_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeValidationReport {
    pub seam_windows: BTreeMap<u64, CrossfadeWindow>,
    pub clamped_seam_ticks: BTreeSet<u64>,
    pub overlap_free: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedRenderSegment {
    pub segment_index: usize,
    pub slice_id: CompSliceId,
    pub lane_id: TakeLaneId,
    pub source_clip_id: TakeClipId,
    pub timeline_start_tick: u64,
    pub timeline_end_tick: u64,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub source_offset_frames: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_in_curve: Option<CrossfadeCurveKind>,
    pub fade_out_curve: Option<CrossfadeCurveKind>,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedCrossfadeEntry {
    pub seam_tick: u64,
    pub seam_frame: u64,
    pub window_start_frame: u64,
    pub window_end_frame: u64,
    pub outgoing_slice_id: CompSliceId,
    pub incoming_slice_id: CompSliceId,
    pub outgoing_lane_id: TakeLaneId,
    pub incoming_lane_id: TakeLaneId,
    pub curve: CrossfadeCurveKind,
    pub zero_cross_snap: bool,
    pub was_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedCompManifest {
    pub track_id: TrackId,
    pub revision: u64,
    pub sample_rate_hz: u32,
    pub ticks_per_second: u64,
    pub total_covered_ticks: u64,
    pub total_covered_frames: u64,
    pub segments: Vec<FlattenedRenderSegment>,
    pub crossfades: Vec<FlattenedCrossfadeEntry>,
    pub referenced_lanes: BTreeSet<TakeLaneId>,
    pub deterministic_digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompUndoSnapshot {
    pub snapshot_id: SnapshotId,
    pub revision: u64,
    pub label_zh: String,
    pub slices: BTreeMap<u64, CompSlice>,
    pub seam_specs: BTreeMap<SeamKey, CrossfadeSpec>,
    pub next_slice_id: u64,
    pub state_digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeLaneCompSession {
    track_id: TrackId,
    track_name: String,
    sample_rate_hz: u32,
    ticks_per_second: u64,
    default_crossfade: CrossfadeSpec,
    boundary_policy: CrossfadeBoundaryPolicy,
    lanes: BTreeMap<TakeLaneId, TakeLane>,
    slices: BTreeMap<u64, CompSlice>,
    seam_specs: BTreeMap<SeamKey, CrossfadeSpec>,
    revision: u64,
    next_slice_id: u64,
    next_snapshot_id: u64,
    max_undo_depth: usize,
    undo_stack: Vec<CompUndoSnapshot>,
    redo_stack: Vec<CompUndoSnapshot>,
}

impl TakeLaneCompSession {
    pub fn new(
        track_id: TrackId,
        track_name: String,
        sample_rate_hz: u32,
        ticks_per_second: u64,
    ) -> Result<Self, TakeLaneCompError> {
        if track_name.trim().is_empty() {
            return Err(TakeLaneCompError::EmptyTrackName);
        }
        if sample_rate_hz == 0 {
            return Err(TakeLaneCompError::InvalidSampleRate { sample_rate_hz });
        }
        if ticks_per_second == 0 {
            return Err(TakeLaneCompError::InvalidTicksPerSecond { ticks_per_second });
        }
        Ok(Self {
            track_id,
            track_name,
            sample_rate_hz,
            ticks_per_second,
            default_crossfade: CrossfadeSpec::default(),
            boundary_policy: CrossfadeBoundaryPolicy::StrictRejectOverlap,
            lanes: BTreeMap::new(),
            slices: BTreeMap::new(),
            seam_specs: BTreeMap::new(),
            revision: 0,
            next_slice_id: 1,
            next_snapshot_id: 1,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn track_id(&self) -> TrackId {
        self.track_id
    }

    pub fn track_name(&self) -> &str {
        &self.track_name
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn ticks_per_second(&self) -> u64 {
        self.ticks_per_second
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn boundary_policy(&self) -> CrossfadeBoundaryPolicy {
        self.boundary_policy
    }

    pub fn set_boundary_policy(&mut self, policy: CrossfadeBoundaryPolicy) {
        self.boundary_policy = policy;
    }

    pub fn default_crossfade(&self) -> CrossfadeSpec {
        self.default_crossfade
    }

    pub fn set_default_crossfade(&mut self, spec: CrossfadeSpec) -> Result<(), TakeLaneCompError> {
        spec.validate()?;
        self.default_crossfade = spec;
        Ok(())
    }

    pub fn set_max_undo_depth(&mut self, max_depth: usize) -> Result<(), TakeLaneCompError> {
        if max_depth == 0 {
            return Err(TakeLaneCompError::InvalidUndoDepth);
        }
        self.max_undo_depth = max_depth;
        if self.undo_stack.len() > max_depth {
            let excess = self.undo_stack.len() - max_depth;
            self.undo_stack.drain(0..excess);
        }
        Ok(())
    }

    pub fn lanes(&self) -> &BTreeMap<TakeLaneId, TakeLane> {
        &self.lanes
    }

    pub fn slices(&self) -> &BTreeMap<u64, CompSlice> {
        &self.slices
    }

    pub fn seam_specs(&self) -> &BTreeMap<SeamKey, CrossfadeSpec> {
        &self.seam_specs
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn undo_history(&self) -> &[CompUndoSnapshot] {
        &self.undo_stack
    }

    pub fn register_take_lane(&mut self, lane: TakeLane) -> Result<(), TakeLaneCompError> {
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(TakeLaneCompError::TakeLaneAlreadyExists(lane.lane_id));
        }
        if self.lanes.len() >= MAX_TAKE_LANES_PER_TRACK {
            return Err(TakeLaneCompError::TakeLaneLimitExceeded {
                max_lanes: MAX_TAKE_LANES_PER_TRACK,
            });
        }
        self.lanes.insert(lane.lane_id, lane);
        Ok(())
    }

    pub fn add_take_clip(
        &mut self,
        lane_id: TakeLaneId,
        clip: TakeClip,
    ) -> Result<(), TakeLaneCompError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(TakeLaneCompError::TakeLaneNotFound(lane_id))?;
        lane.add_clip(clip)
    }

    pub fn set_lane_locked(
        &mut self,
        lane_id: TakeLaneId,
        locked: bool,
    ) -> Result<(), TakeLaneCompError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(TakeLaneCompError::TakeLaneNotFound(lane_id))?;
        lane.locked = locked;
        Ok(())
    }

    pub fn assign_swipe_range(
        &mut self,
        lane_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<CompSliceId, TakeLaneCompError> {
        if start_tick >= end_tick {
            return Err(TakeLaneCompError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        let lane = self
            .lanes
            .get(&lane_id)
            .ok_or(TakeLaneCompError::TakeLaneNotFound(lane_id))?;
        if lane.locked {
            return Err(TakeLaneCompError::TakeLaneLocked(lane_id));
        }
        let clip = lane
            .covers_range(start_tick, end_tick)
            .ok_or(TakeLaneCompError::TakeCoverageMissing {
                lane_id,
                start_tick,
                end_tick,
            })?
            .clone();

        let source_offset_frames = self.clip_offset_for_tick(&clip, start_tick)?;

        let mut candidate_slices = self.slices.clone();
        let mut candidate_next_id = self.next_slice_id;
        let overlapping: Vec<CompSlice> = candidate_slices
            .values()
            .filter(|s| s.start_tick < end_tick && s.end_tick > start_tick)
            .cloned()
            .collect();

        for old in overlapping {
            candidate_slices.remove(&old.start_tick);
            if old.start_tick < start_tick {
                let left_part = CompSlice {
                    slice_id: old.slice_id,
                    lane_id: old.lane_id,
                    source_clip_id: old.source_clip_id,
                    start_tick: old.start_tick,
                    end_tick: start_tick,
                    source_offset_frames: old.source_offset_frames,
                    gain_db: old.gain_db,
                };
                candidate_slices.insert(left_part.start_tick, left_part);
            }
            if old.end_tick > end_tick {
                let delta_ticks = end_tick.saturating_sub(old.start_tick);
                let delta_frames = self.ticks_to_frames(delta_ticks)?;
                let right_offset = old
                    .source_offset_frames
                    .checked_add(delta_frames)
                    .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;
                let right_id = if old.start_tick < start_tick {
                    let id = CompSliceId(candidate_next_id);
                    candidate_next_id = candidate_next_id
                        .checked_add(1)
                        .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;
                    id
                } else {
                    old.slice_id
                };
                let right_part = CompSlice {
                    slice_id: right_id,
                    lane_id: old.lane_id,
                    source_clip_id: old.source_clip_id,
                    start_tick: end_tick,
                    end_tick: old.end_tick,
                    source_offset_frames: right_offset,
                    gain_db: old.gain_db,
                };
                candidate_slices.insert(right_part.start_tick, right_part);
            }
        }

        let new_slice_id = CompSliceId(candidate_next_id);
        candidate_next_id = candidate_next_id
            .checked_add(1)
            .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;

        let inserted = CompSlice {
            slice_id: new_slice_id,
            lane_id,
            source_clip_id: clip.clip_id,
            start_tick,
            end_tick,
            source_offset_frames,
            gain_db: clip.gain_db,
        };
        candidate_slices.insert(inserted.start_tick, inserted);

        let candidate_seams = prune_stale_seams(&candidate_slices, &self.seam_specs);
        self.validate_crossfades_for(&candidate_slices, &candidate_seams)?;

        self.push_undo_snapshot("划选拼轨区间")?;
        self.slices = candidate_slices;
        self.seam_specs = candidate_seams;
        self.next_slice_id = candidate_next_id;
        self.revision = self.revision.saturating_add(1);
        Ok(new_slice_id)
    }

    pub fn split_slice_at(
        &mut self,
        slice_id: CompSliceId,
        split_tick: u64,
    ) -> Result<(CompSliceId, CompSliceId), TakeLaneCompError> {
        let target = self
            .slices
            .values()
            .find(|s| s.slice_id == slice_id)
            .cloned()
            .ok_or(TakeLaneCompError::CompSliceNotFound(slice_id))?;

        if split_tick <= target.start_tick || split_tick >= target.end_tick {
            return Err(TakeLaneCompError::SplitTickOutOfBounds {
                slice_id,
                split_tick,
            });
        }

        let delta_frames = self.ticks_to_frames(split_tick - target.start_tick)?;
        let right_offset = target
            .source_offset_frames
            .checked_add(delta_frames)
            .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;

        let right_slice_id = CompSliceId(self.next_slice_id);
        let next_id = self
            .next_slice_id
            .checked_add(1)
            .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;

        let left_slice = CompSlice {
            slice_id: target.slice_id,
            lane_id: target.lane_id,
            source_clip_id: target.source_clip_id,
            start_tick: target.start_tick,
            end_tick: split_tick,
            source_offset_frames: target.source_offset_frames,
            gain_db: target.gain_db,
        };
        let right_slice = CompSlice {
            slice_id: right_slice_id,
            lane_id: target.lane_id,
            source_clip_id: target.source_clip_id,
            start_tick: split_tick,
            end_tick: target.end_tick,
            source_offset_frames: right_offset,
            gain_db: target.gain_db,
        };

        let mut candidate_slices = self.slices.clone();
        candidate_slices.remove(&target.start_tick);
        candidate_slices.insert(left_slice.start_tick, left_slice);
        candidate_slices.insert(right_slice.start_tick, right_slice);

        let mut candidate_seams = BTreeMap::new();
        for (key, spec) in &self.seam_specs {
            if key.left_slice_id == target.slice_id {
                candidate_seams.insert(SeamKey::new(right_slice_id, key.right_slice_id), *spec);
            } else {
                candidate_seams.insert(*key, *spec);
            }
        }
        let candidate_seams = prune_stale_seams(&candidate_slices, &candidate_seams);
        self.validate_crossfades_for(&candidate_slices, &candidate_seams)?;

        self.push_undo_snapshot("切分拼轨片段")?;
        self.slices = candidate_slices;
        self.seam_specs = candidate_seams;
        self.next_slice_id = next_id;
        self.revision = self.revision.saturating_add(1);
        Ok((target.slice_id, right_slice_id))
    }

    pub fn slide_seam(
        &mut self,
        left_slice_id: CompSliceId,
        right_slice_id: CompSliceId,
        new_boundary_tick: u64,
    ) -> Result<(), TakeLaneCompError> {
        let (left, right) = self.find_adjacent_pair(left_slice_id, right_slice_id)?;
        if new_boundary_tick <= left.start_tick || new_boundary_tick >= right.end_tick {
            return Err(TakeLaneCompError::SeamSlideOutOfBounds {
                new_boundary_tick,
                min_tick: left.start_tick,
                max_tick: right.end_tick,
            });
        }

        let left_lane = self
            .lanes
            .get(&left.lane_id)
            .ok_or(TakeLaneCompError::TakeLaneNotFound(left.lane_id))?;
        let right_lane = self
            .lanes
            .get(&right.lane_id)
            .ok_or(TakeLaneCompError::TakeLaneNotFound(right.lane_id))?;

        let left_clip = left_lane
            .covers_range(left.start_tick, new_boundary_tick)
            .ok_or(TakeLaneCompError::TakeCoverageMissing {
                lane_id: left.lane_id,
                start_tick: left.start_tick,
                end_tick: new_boundary_tick,
            })?;
        let right_clip = right_lane
            .covers_range(new_boundary_tick, right.end_tick)
            .ok_or(TakeLaneCompError::TakeCoverageMissing {
                lane_id: right.lane_id,
                start_tick: new_boundary_tick,
                end_tick: right.end_tick,
            })?;

        let new_left_offset = self.clip_offset_for_tick(left_clip, left.start_tick)?;
        let new_right_offset = self.clip_offset_for_tick(right_clip, new_boundary_tick)?;

        let mut candidate_slices = self.slices.clone();
        candidate_slices.remove(&left.start_tick);
        candidate_slices.remove(&right.start_tick);
        candidate_slices.insert(
            left.start_tick,
            CompSlice {
                slice_id: left.slice_id,
                lane_id: left.lane_id,
                source_clip_id: left_clip.clip_id,
                start_tick: left.start_tick,
                end_tick: new_boundary_tick,
                source_offset_frames: new_left_offset,
                gain_db: left_clip.gain_db,
            },
        );
        candidate_slices.insert(
            new_boundary_tick,
            CompSlice {
                slice_id: right.slice_id,
                lane_id: right.lane_id,
                source_clip_id: right_clip.clip_id,
                start_tick: new_boundary_tick,
                end_tick: right.end_tick,
                source_offset_frames: new_right_offset,
                gain_db: right_clip.gain_db,
            },
        );

        self.validate_crossfades_for(&candidate_slices, &self.seam_specs)?;

        self.push_undo_snapshot("滑移拼轨接缝")?;
        self.slices = candidate_slices;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_seam_crossfade(
        &mut self,
        left_slice_id: CompSliceId,
        right_slice_id: CompSliceId,
        spec: CrossfadeSpec,
    ) -> Result<CrossfadeWindow, TakeLaneCompError> {
        spec.validate()?;
        let (left, _) = self.find_adjacent_pair(left_slice_id, right_slice_id)?;
        let seam_tick = left.end_tick;

        let mut candidate_seams = self.seam_specs.clone();
        candidate_seams.insert(SeamKey::new(left_slice_id, right_slice_id), spec);
        let report = self.validate_crossfades_for(&self.slices, &candidate_seams)?;
        let window = report.seam_windows.get(&seam_tick).cloned().ok_or(
            TakeLaneCompError::AdjacentSeamNotFound {
                left_slice_id,
                right_slice_id,
            },
        )?;

        self.push_undo_snapshot("调整接缝交叉淡化")?;
        self.seam_specs = candidate_seams;
        self.revision = self.revision.saturating_add(1);
        Ok(window)
    }

    pub fn clear_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<usize, TakeLaneCompError> {
        if start_tick >= end_tick {
            return Err(TakeLaneCompError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        let mut candidate_slices = self.slices.clone();
        let mut candidate_next_id = self.next_slice_id;
        let affected: Vec<CompSlice> = candidate_slices
            .values()
            .filter(|s| s.start_tick < end_tick && s.end_tick > start_tick)
            .cloned()
            .collect();
        let affected_count = affected.len();
        if affected_count == 0 {
            return Ok(0);
        }

        for old in affected {
            candidate_slices.remove(&old.start_tick);
            if old.start_tick < start_tick {
                candidate_slices.insert(
                    old.start_tick,
                    CompSlice {
                        slice_id: old.slice_id,
                        lane_id: old.lane_id,
                        source_clip_id: old.source_clip_id,
                        start_tick: old.start_tick,
                        end_tick: start_tick,
                        source_offset_frames: old.source_offset_frames,
                        gain_db: old.gain_db,
                    },
                );
            }
            if old.end_tick > end_tick {
                let delta_frames = self.ticks_to_frames(end_tick - old.start_tick)?;
                let right_offset = old
                    .source_offset_frames
                    .checked_add(delta_frames)
                    .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;
                let right_id = if old.start_tick < start_tick {
                    let id = CompSliceId(candidate_next_id);
                    candidate_next_id = candidate_next_id
                        .checked_add(1)
                        .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;
                    id
                } else {
                    old.slice_id
                };
                candidate_slices.insert(
                    end_tick,
                    CompSlice {
                        slice_id: right_id,
                        lane_id: old.lane_id,
                        source_clip_id: old.source_clip_id,
                        start_tick: end_tick,
                        end_tick: old.end_tick,
                        source_offset_frames: right_offset,
                        gain_db: old.gain_db,
                    },
                );
            }
        }

        let candidate_seams = prune_stale_seams(&candidate_slices, &self.seam_specs);
        self.validate_crossfades_for(&candidate_slices, &candidate_seams)?;

        self.push_undo_snapshot("清除拼轨区间")?;
        self.slices = candidate_slices;
        self.seam_specs = candidate_seams;
        self.next_slice_id = candidate_next_id;
        self.revision = self.revision.saturating_add(1);
        Ok(affected_count)
    }

    pub fn validate_crossfades(&self) -> Result<CrossfadeValidationReport, TakeLaneCompError> {
        self.validate_crossfades_for(&self.slices, &self.seam_specs)
    }

    pub fn build_flattened_manifest(&self) -> Result<FlattenedCompManifest, TakeLaneCompError> {
        let validation = self.validate_crossfades()?;
        let mut segments = Vec::with_capacity(self.slices.len());
        let mut referenced_lanes = BTreeSet::new();
        let mut total_covered_ticks = 0u64;
        let mut total_covered_frames = 0u64;

        for (index, slice) in self.slices.values().enumerate() {
            referenced_lanes.insert(slice.lane_id);
            let start_frame = self.ticks_to_frames(slice.start_tick)?;
            let end_frame = self.ticks_to_frames(slice.end_tick)?;
            let duration_ticks = slice.duration_ticks();
            total_covered_ticks = total_covered_ticks
                .checked_add(duration_ticks)
                .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;
            total_covered_frames = total_covered_frames
                .checked_add(end_frame.saturating_sub(start_frame))
                .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;

            let (fade_in_frames, fade_in_curve) =
                if let Some(window) = validation.seam_windows.get(&slice.start_tick) {
                    if window.right_slice_id == slice.slice_id {
                        let win_start = self.ticks_to_frames(window.window_start_tick)?;
                        let win_end = self.ticks_to_frames(window.window_end_tick)?;
                        (win_end.saturating_sub(win_start), Some(window.curve))
                    } else {
                        (0, None)
                    }
                } else {
                    (0, None)
                };

            let (fade_out_frames, fade_out_curve) =
                if let Some(window) = validation.seam_windows.get(&slice.end_tick) {
                    if window.left_slice_id == slice.slice_id {
                        let win_start = self.ticks_to_frames(window.window_start_tick)?;
                        let win_end = self.ticks_to_frames(window.window_end_tick)?;
                        (win_end.saturating_sub(win_start), Some(window.curve))
                    } else {
                        (0, None)
                    }
                } else {
                    (0, None)
                };

            let gain_linear = 10.0_f64.powf(slice.gain_db / 20.0);
            segments.push(FlattenedRenderSegment {
                segment_index: index,
                slice_id: slice.slice_id,
                lane_id: slice.lane_id,
                source_clip_id: slice.source_clip_id,
                timeline_start_tick: slice.start_tick,
                timeline_end_tick: slice.end_tick,
                timeline_start_frame: start_frame,
                timeline_end_frame: end_frame,
                source_offset_frames: slice.source_offset_frames,
                fade_in_frames,
                fade_out_frames,
                fade_in_curve,
                fade_out_curve,
                gain_linear,
            });
        }

        let mut crossfades = Vec::with_capacity(validation.seam_windows.len());
        for window in validation.seam_windows.values() {
            let outgoing = self
                .slices
                .values()
                .find(|s| s.slice_id == window.left_slice_id)
                .ok_or(TakeLaneCompError::CompSliceNotFound(window.left_slice_id))?;
            let incoming = self
                .slices
                .values()
                .find(|s| s.slice_id == window.right_slice_id)
                .ok_or(TakeLaneCompError::CompSliceNotFound(window.right_slice_id))?;
            crossfades.push(FlattenedCrossfadeEntry {
                seam_tick: window.seam_tick,
                seam_frame: self.ticks_to_frames(window.seam_tick)?,
                window_start_frame: self.ticks_to_frames(window.window_start_tick)?,
                window_end_frame: self.ticks_to_frames(window.window_end_tick)?,
                outgoing_slice_id: outgoing.slice_id,
                incoming_slice_id: incoming.slice_id,
                outgoing_lane_id: outgoing.lane_id,
                incoming_lane_id: incoming.lane_id,
                curve: window.curve,
                zero_cross_snap: window.zero_cross_snap,
                was_clamped: window.was_clamped,
            });
        }

        let deterministic_digest = compute_manifest_digest(
            self.track_id,
            self.sample_rate_hz,
            self.ticks_per_second,
            &segments,
            &crossfades,
        );

        Ok(FlattenedCompManifest {
            track_id: self.track_id,
            revision: self.revision,
            sample_rate_hz: self.sample_rate_hz,
            ticks_per_second: self.ticks_per_second,
            total_covered_ticks,
            total_covered_frames,
            segments,
            crossfades,
            referenced_lanes,
            deterministic_digest,
        })
    }

    pub fn undo(&mut self) -> Result<CompUndoSnapshot, TakeLaneCompError> {
        let snapshot = self
            .undo_stack
            .pop()
            .ok_or(TakeLaneCompError::NothingToUndo)?;
        let current = self.capture_snapshot(snapshot.label_zh.clone())?;
        self.redo_stack.push(current);
        self.apply_snapshot(&snapshot);
        Ok(snapshot)
    }

    pub fn redo(&mut self) -> Result<CompUndoSnapshot, TakeLaneCompError> {
        let snapshot = self
            .redo_stack
            .pop()
            .ok_or(TakeLaneCompError::NothingToRedo)?;
        let current = self.capture_snapshot(snapshot.label_zh.clone())?;
        self.undo_stack.push(current);
        self.apply_snapshot(&snapshot);
        Ok(snapshot)
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot_id: SnapshotId,
    ) -> Result<CompUndoSnapshot, TakeLaneCompError> {
        let target = self
            .undo_stack
            .iter()
            .find(|s| s.snapshot_id == snapshot_id)
            .cloned()
            .ok_or(TakeLaneCompError::SnapshotNotFound(snapshot_id))?;
        self.push_undo_snapshot("恢复指定拼轨快照")?;
        self.apply_snapshot(&target);
        Ok(target)
    }

    pub fn state_digest(&self) -> u64 {
        compute_state_digest(&self.slices, &self.seam_specs, self.next_slice_id)
    }

    fn push_undo_snapshot(&mut self, label_zh: &str) -> Result<(), TakeLaneCompError> {
        let snapshot = self.capture_snapshot(label_zh.to_owned())?;
        self.undo_stack.push(snapshot);
        if self.undo_stack.len() > self.max_undo_depth {
            let excess = self.undo_stack.len() - self.max_undo_depth;
            self.undo_stack.drain(0..excess);
        }
        self.redo_stack.clear();
        Ok(())
    }

    fn capture_snapshot(
        &mut self,
        label_zh: String,
    ) -> Result<CompUndoSnapshot, TakeLaneCompError> {
        let snapshot_id = SnapshotId(self.next_snapshot_id);
        self.next_snapshot_id = self
            .next_snapshot_id
            .checked_add(1)
            .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;
        Ok(CompUndoSnapshot {
            snapshot_id,
            revision: self.revision,
            label_zh,
            slices: self.slices.clone(),
            seam_specs: self.seam_specs.clone(),
            next_slice_id: self.next_slice_id,
            state_digest: self.state_digest(),
        })
    }

    fn apply_snapshot(&mut self, snapshot: &CompUndoSnapshot) {
        self.slices = snapshot.slices.clone();
        self.seam_specs = snapshot.seam_specs.clone();
        self.next_slice_id = snapshot.next_slice_id;
        self.revision = snapshot.revision;
    }

    fn find_adjacent_pair(
        &self,
        left_slice_id: CompSliceId,
        right_slice_id: CompSliceId,
    ) -> Result<(CompSlice, CompSlice), TakeLaneCompError> {
        let ordered: Vec<&CompSlice> = self.slices.values().collect();
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if left.slice_id == left_slice_id
                && right.slice_id == right_slice_id
                && left.end_tick == right.start_tick
            {
                return Ok((left.clone(), right.clone()));
            }
        }
        Err(TakeLaneCompError::AdjacentSeamNotFound {
            left_slice_id,
            right_slice_id,
        })
    }

    fn clip_offset_for_tick(&self, clip: &TakeClip, tick: u64) -> Result<u64, TakeLaneCompError> {
        let delta_ticks = tick.saturating_sub(clip.start_tick);
        let delta_frames = self.ticks_to_frames(delta_ticks)?;
        clip.source_offset_frames
            .checked_add(delta_frames)
            .ok_or(TakeLaneCompError::TickArithmeticOverflow)
    }

    fn ticks_to_frames(&self, ticks: u64) -> Result<u64, TakeLaneCompError> {
        let scaled = u128::from(ticks)
            .checked_mul(u128::from(self.sample_rate_hz))
            .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;
        let frames =
            (scaled + u128::from(self.ticks_per_second) / 2) / u128::from(self.ticks_per_second);
        u64::try_from(frames).map_err(|_| TakeLaneCompError::TickArithmeticOverflow)
    }

    fn frames_to_max_ticks(&self, frames: u64) -> Result<u64, TakeLaneCompError> {
        let scaled = u128::from(frames)
            .checked_mul(u128::from(self.ticks_per_second))
            .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;
        let ticks = scaled / u128::from(self.sample_rate_hz);
        u64::try_from(ticks).map_err(|_| TakeLaneCompError::TickArithmeticOverflow)
    }

    fn validate_crossfades_for(
        &self,
        slices: &BTreeMap<u64, CompSlice>,
        seam_specs: &BTreeMap<SeamKey, CrossfadeSpec>,
    ) -> Result<CrossfadeValidationReport, TakeLaneCompError> {
        let ordered: Vec<&CompSlice> = slices.values().collect();
        let mut seam_windows = BTreeMap::new();
        let mut clamped_seam_ticks = BTreeSet::new();
        let mut prev_window: Option<CrossfadeWindow> = None;

        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if left.end_tick != right.start_tick {
                continue;
            }
            let key = SeamKey::new(left.slice_id, right.slice_id);
            let explicit_spec = seam_specs.get(&key).copied();
            if left.lane_id == right.lane_id && explicit_spec.is_none() {
                continue;
            }

            let spec = explicit_spec.unwrap_or(self.default_crossfade);
            let (desired_left_ticks, desired_right_ticks) =
                spec.split_ticks(self.ticks_per_second)?;
            let seam_tick = left.end_tick;

            let left_max_half = left.duration_ticks() / 2;
            let right_max_half = right.duration_ticks() / 2;

            let post_handle_frames = self.available_post_handle_frames(left)?;
            let pre_handle_frames = self.available_pre_handle_frames(right)?;

            let required_right_handle_frames = self.ticks_to_frames(desired_right_ticks)?;
            let required_left_handle_frames = self.ticks_to_frames(desired_left_ticks)?;

            let (mut eff_left_ticks, eff_right_ticks, mut was_clamped) = match self.boundary_policy
            {
                CrossfadeBoundaryPolicy::StrictRejectOverlap => {
                    if desired_left_ticks > left_max_half {
                        return Err(TakeLaneCompError::CrossfadeExceedsSegmentHalf {
                            seam_tick,
                            required_ticks: desired_left_ticks,
                            max_allowed_ticks: left_max_half,
                        });
                    }
                    if desired_right_ticks > right_max_half {
                        return Err(TakeLaneCompError::CrossfadeExceedsSegmentHalf {
                            seam_tick,
                            required_ticks: desired_right_ticks,
                            max_allowed_ticks: right_max_half,
                        });
                    }
                    if required_right_handle_frames > post_handle_frames {
                        return Err(TakeLaneCompError::CrossfadeExceedsHandleBudget {
                            seam_tick,
                            required_frames: required_right_handle_frames,
                            available_frames: post_handle_frames,
                        });
                    }
                    if required_left_handle_frames > pre_handle_frames {
                        return Err(TakeLaneCompError::CrossfadeExceedsHandleBudget {
                            seam_tick,
                            required_frames: required_left_handle_frames,
                            available_frames: pre_handle_frames,
                        });
                    }
                    (desired_left_ticks, desired_right_ticks, false)
                }
                CrossfadeBoundaryPolicy::ClampToNonOverlapping => {
                    let pre_handle_ticks = self.frames_to_max_ticks(pre_handle_frames)?;
                    let post_handle_ticks = self.frames_to_max_ticks(post_handle_frames)?;
                    let capped_left = desired_left_ticks.min(left_max_half).min(pre_handle_ticks);
                    let capped_right = desired_right_ticks
                        .min(right_max_half)
                        .min(post_handle_ticks);
                    let clamped =
                        capped_left < desired_left_ticks || capped_right < desired_right_ticks;
                    (capped_left, capped_right, clamped)
                }
            };

            let mut window_start_tick = seam_tick.saturating_sub(eff_left_ticks);
            let window_end_tick = seam_tick
                .checked_add(eff_right_ticks)
                .ok_or(TakeLaneCompError::TickArithmeticOverflow)?;

            if let Some(prev) = &prev_window {
                if window_start_tick < prev.window_end_tick {
                    match self.boundary_policy {
                        CrossfadeBoundaryPolicy::StrictRejectOverlap => {
                            let required_ticks = prev
                                .window_end_tick
                                .saturating_sub(prev.seam_tick)
                                .saturating_add(eff_left_ticks);
                            let available_ticks = seam_tick.saturating_sub(prev.seam_tick);
                            return Err(TakeLaneCompError::CrossfadeBoundaryOverlap {
                                left_seam_tick: prev.seam_tick,
                                right_seam_tick: seam_tick,
                                required_ticks,
                                available_ticks,
                            });
                        }
                        CrossfadeBoundaryPolicy::ClampToNonOverlapping => {
                            window_start_tick = prev.window_end_tick;
                            eff_left_ticks = seam_tick.saturating_sub(window_start_tick);
                            was_clamped = true;
                        }
                    }
                }
            }

            let total_eff_ticks = eff_left_ticks.saturating_add(eff_right_ticks);
            let effective_duration_ms =
                (total_eff_ticks as f64) * 1000.0 / (self.ticks_per_second as f64);

            if was_clamped {
                clamped_seam_ticks.insert(seam_tick);
            }

            let window = CrossfadeWindow {
                left_slice_id: left.slice_id,
                right_slice_id: right.slice_id,
                seam_tick,
                window_start_tick,
                window_end_tick,
                effective_duration_ms,
                curve: spec.curve,
                zero_cross_snap: spec.zero_cross_snap,
                was_clamped,
            };
            prev_window = Some(window.clone());
            seam_windows.insert(seam_tick, window);
        }

        Ok(CrossfadeValidationReport {
            seam_windows,
            clamped_seam_ticks,
            overlap_free: true,
        })
    }

    fn available_post_handle_frames(&self, slice: &CompSlice) -> Result<u64, TakeLaneCompError> {
        let lane = self
            .lanes
            .get(&slice.lane_id)
            .ok_or(TakeLaneCompError::TakeLaneNotFound(slice.lane_id))?;
        let clip = lane.covers_range(slice.start_tick, slice.end_tick).ok_or(
            TakeLaneCompError::TakeCoverageMissing {
                lane_id: slice.lane_id,
                start_tick: slice.start_tick,
                end_tick: slice.end_tick,
            },
        )?;
        let trailing_clip_frames =
            self.ticks_to_frames(clip.end_tick.saturating_sub(slice.end_tick))?;
        trailing_clip_frames
            .checked_add(clip.post_handle_frames)
            .ok_or(TakeLaneCompError::TickArithmeticOverflow)
    }

    fn available_pre_handle_frames(&self, slice: &CompSlice) -> Result<u64, TakeLaneCompError> {
        let lane = self
            .lanes
            .get(&slice.lane_id)
            .ok_or(TakeLaneCompError::TakeLaneNotFound(slice.lane_id))?;
        let clip = lane.covers_range(slice.start_tick, slice.end_tick).ok_or(
            TakeLaneCompError::TakeCoverageMissing {
                lane_id: slice.lane_id,
                start_tick: slice.start_tick,
                end_tick: slice.end_tick,
            },
        )?;
        let leading_clip_frames =
            self.ticks_to_frames(slice.start_tick.saturating_sub(clip.start_tick))?;
        leading_clip_frames
            .checked_add(clip.pre_handle_frames)
            .ok_or(TakeLaneCompError::TickArithmeticOverflow)
    }
}

fn prune_stale_seams(
    slices: &BTreeMap<u64, CompSlice>,
    seam_specs: &BTreeMap<SeamKey, CrossfadeSpec>,
) -> BTreeMap<SeamKey, CrossfadeSpec> {
    let mut active_keys = BTreeSet::new();
    let ordered: Vec<&CompSlice> = slices.values().collect();
    for pair in ordered.windows(2) {
        if pair[0].end_tick == pair[1].start_tick {
            active_keys.insert(SeamKey::new(pair[0].slice_id, pair[1].slice_id));
        }
    }
    let mut retained = BTreeMap::new();
    for (key, spec) in seam_specs {
        if active_keys.contains(key) {
            retained.insert(*key, *spec);
        }
    }
    retained
}

fn fnv_mix_u64(hash: u64, value: u64) -> u64 {
    let mut acc = hash;
    for byte in value.to_le_bytes() {
        acc ^= u64::from(byte);
        acc = acc.wrapping_mul(FNV_PRIME);
    }
    acc
}

fn curve_tag(curve: CrossfadeCurveKind) -> u64 {
    match curve {
        CrossfadeCurveKind::EqualPower => 1,
        CrossfadeCurveKind::Linear => 2,
        CrossfadeCurveKind::SCurve => 3,
    }
}

fn compute_state_digest(
    slices: &BTreeMap<u64, CompSlice>,
    seam_specs: &BTreeMap<SeamKey, CrossfadeSpec>,
    next_slice_id: u64,
) -> u64 {
    let mut hash = fnv_mix_u64(FNV_OFFSET_BASIS, next_slice_id);
    for slice in slices.values() {
        hash = fnv_mix_u64(hash, slice.slice_id.0);
        hash = fnv_mix_u64(hash, slice.lane_id.0);
        hash = fnv_mix_u64(hash, slice.source_clip_id.0);
        hash = fnv_mix_u64(hash, slice.start_tick);
        hash = fnv_mix_u64(hash, slice.end_tick);
        hash = fnv_mix_u64(hash, slice.source_offset_frames);
        hash = fnv_mix_u64(hash, slice.gain_db.to_bits());
    }
    for (key, spec) in seam_specs {
        hash = fnv_mix_u64(hash, key.left_slice_id.0);
        hash = fnv_mix_u64(hash, key.right_slice_id.0);
        hash = fnv_mix_u64(hash, spec.duration_ms.to_bits());
        hash = fnv_mix_u64(hash, spec.center_bias.to_bits());
        hash = fnv_mix_u64(hash, curve_tag(spec.curve));
        hash = fnv_mix_u64(hash, u64::from(spec.zero_cross_snap));
    }
    hash
}

fn compute_manifest_digest(
    track_id: TrackId,
    sample_rate_hz: u32,
    ticks_per_second: u64,
    segments: &[FlattenedRenderSegment],
    crossfades: &[FlattenedCrossfadeEntry],
) -> u64 {
    let mut hash = fnv_mix_u64(FNV_OFFSET_BASIS, track_id.0);
    hash = fnv_mix_u64(hash, u64::from(sample_rate_hz));
    hash = fnv_mix_u64(hash, ticks_per_second);
    for seg in segments {
        hash = fnv_mix_u64(hash, seg.slice_id.0);
        hash = fnv_mix_u64(hash, seg.lane_id.0);
        hash = fnv_mix_u64(hash, seg.timeline_start_frame);
        hash = fnv_mix_u64(hash, seg.timeline_end_frame);
        hash = fnv_mix_u64(hash, seg.source_offset_frames);
        hash = fnv_mix_u64(hash, seg.fade_in_frames);
        hash = fnv_mix_u64(hash, seg.fade_out_frames);
        hash = fnv_mix_u64(hash, seg.gain_linear.to_bits());
    }
    for cf in crossfades {
        hash = fnv_mix_u64(hash, cf.seam_frame);
        hash = fnv_mix_u64(hash, cf.window_start_frame);
        hash = fnv_mix_u64(hash, cf.window_end_frame);
        hash = fnv_mix_u64(hash, cf.outgoing_slice_id.0);
        hash = fnv_mix_u64(hash, cf.incoming_slice_id.0);
        hash = fnv_mix_u64(hash, curve_tag(cf.curve));
        hash = fnv_mix_u64(hash, u64::from(cf.was_clamped));
    }
    hash
}

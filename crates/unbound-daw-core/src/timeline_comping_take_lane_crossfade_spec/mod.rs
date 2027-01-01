use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MAX_BPS: u64 = 10_000;
const MAX_ALLOWED_REGION_FRACTION_BPS: u16 = 5_000;
const MIN_GAIN_DB: f64 = -96.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_CROSSFADE_WINDOW_SAMPLES: u64 = 2;
const DEFAULT_TARGET_CROSSFADE_SAMPLES_48K: u64 = 480;
const DEFAULT_MIN_EFFECTIVE_SAMPLES_48K: u64 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLaneId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompRegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompSnapshotId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompingSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptyName {
        field: &'static str,
    },
    InvalidRange {
        start_sample: u64,
        end_sample: u64,
    },
    InvalidGainDb {
        gain_db_milli: i64,
    },
    InvalidNormalizedProgress,
    SourceBoundsExceeded {
        clip_id: TakeClipId,
        required_end: u64,
        source_total_samples: u64,
    },
    LaneAlreadyExists {
        lane_id: TakeLaneId,
    },
    LaneNotFound {
        lane_id: TakeLaneId,
    },
    LaneLocked {
        lane_id: TakeLaneId,
    },
    ClipAlreadyExists {
        clip_id: TakeClipId,
    },
    ClipNotFound {
        lane_id: TakeLaneId,
        clip_id: TakeClipId,
    },
    ClipOverlapInLane {
        lane_id: TakeLaneId,
        existing_clip_id: TakeClipId,
    },
    ClipMuted {
        clip_id: TakeClipId,
    },
    SelectionOutOfClipBounds {
        clip_id: TakeClipId,
        start_sample: u64,
        end_sample: u64,
    },
    RegionNotFound {
        region_id: CompRegionId,
    },
    NonAdjacentRegions {
        left_region_id: CompRegionId,
        right_region_id: CompRegionId,
    },
    InvalidSeamTarget {
        target_sample: u64,
        min_sample: u64,
        max_sample: u64,
    },
    NoCoveringClipInTargetLane {
        lane_id: TakeLaneId,
        start_sample: u64,
        end_sample: u64,
    },
    InvalidCrossfadePolicy {
        reason: &'static str,
    },
    SnapshotAlreadyExists {
        name: String,
    },
    SnapshotNotFound {
        snapshot_id: CompSnapshotId,
    },
    CannotDeleteActiveSnapshot {
        snapshot_id: CompSnapshotId,
    },
    InvariantViolation {
        detail: String,
    },
    PositionOutOfClipBounds {
        clip_id: TakeClipId,
        position_sample: u64,
    },
}

impl fmt::Display for CompingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{} 赫兹，必须大于零", sample_rate_hz)
            }
            Self::EmptyName { field } => write!(f, "名称字段不能为空：{}", field),
            Self::InvalidRange {
                start_sample,
                end_sample,
            } => {
                write!(
                    f,
                    "时间轴采样区间无效：起始 {} 必须严格小于结束 {}",
                    start_sample, end_sample
                )
            }
            Self::InvalidGainDb { gain_db_milli } => {
                write!(
                    f,
                    "电平增益超出允许范围（千分贝 {}），允许区间为负九十六至正二十四分贝",
                    gain_db_milli
                )
            }
            Self::InvalidNormalizedProgress => {
                write!(f, "交叉淡化归一化进度无效，必须为零到一之间的有限数值")
            }
            Self::SourceBoundsExceeded {
                clip_id,
                required_end,
                source_total_samples,
            } => {
                write!(
                    f,
                    "音频片段 {} 越出源素材总长度：需要 {} 采样，源素材仅 {} 采样",
                    clip_id.0, required_end, source_total_samples
                )
            }
            Self::LaneAlreadyExists { lane_id } => {
                write!(f, "录音频段轨 {} 已存在，无法重复注册", lane_id.0)
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到录音频段轨 {}", lane_id.0)
            }
            Self::LaneLocked { lane_id } => {
                write!(f, "录音频段轨 {} 已锁定，禁止修改其素材片段", lane_id.0)
            }
            Self::ClipAlreadyExists { clip_id } => {
                write!(f, "音频片段 {} 已存在，无法重复添加", clip_id.0)
            }
            Self::ClipNotFound { lane_id, clip_id } => {
                write!(f, "录音频段轨 {} 中不存在音频片段 {}", lane_id.0, clip_id.0)
            }
            Self::ClipOverlapInLane {
                lane_id,
                existing_clip_id,
            } => {
                write!(
                    f,
                    "录音频段轨 {} 内新片段与既有片段 {} 存在时间重叠",
                    lane_id.0, existing_clip_id.0
                )
            }
            Self::ClipMuted { clip_id } => {
                write!(f, "音频片段 {} 已静音，无法提升为有效拼轨选区", clip_id.0)
            }
            Self::SelectionOutOfClipBounds {
                clip_id,
                start_sample,
                end_sample,
            } => {
                write!(
                    f,
                    "拼轨选区 [{}, {}) 超出音频片段 {} 的时间轴覆盖范围",
                    start_sample, end_sample, clip_id.0
                )
            }
            Self::RegionNotFound { region_id } => {
                write!(f, "未找到拼轨选区 {}", region_id.0)
            }
            Self::NonAdjacentRegions {
                left_region_id,
                right_region_id,
            } => {
                write!(
                    f,
                    "拼轨选区 {} 与 {} 未首尾紧邻，无法微调接缝",
                    left_region_id.0, right_region_id.0
                )
            }
            Self::InvalidSeamTarget {
                target_sample,
                min_sample,
                max_sample,
            } => {
                write!(
                    f,
                    "目标接缝位置 {} 越界，合法可调范围为 ({}, {})",
                    target_sample, min_sample, max_sample
                )
            }
            Self::NoCoveringClipInTargetLane {
                lane_id,
                start_sample,
                end_sample,
            } => {
                write!(
                    f,
                    "目标录音频段轨 {} 在区间 [{}, {}) 上不存在完整覆盖且未静音的音频片段",
                    lane_id.0, start_sample, end_sample
                )
            }
            Self::InvalidCrossfadePolicy { reason } => {
                write!(f, "自动交叉淡化策略配置无效：{}", reason)
            }
            Self::SnapshotAlreadyExists { name } => {
                write!(f, "拼轨版本快照名称已存在：{}", name)
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到拼轨版本快照 {}", snapshot_id.0)
            }
            Self::CannotDeleteActiveSnapshot { snapshot_id } => {
                write!(
                    f,
                    "拼轨版本快照 {} 当前处于激活状态，无法删除",
                    snapshot_id.0
                )
            }
            Self::InvariantViolation { detail } => {
                write!(f, "合并渲染结果违反不变量约束：{}", detail)
            }
            Self::PositionOutOfClipBounds {
                clip_id,
                position_sample,
            } => {
                write!(
                    f,
                    "采样位置 {} 不在音频片段 {} 的合法边界范围内",
                    position_sample, clip_id.0
                )
            }
        }
    }
}

impl std::error::Error for CompingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleRange {
    pub start_sample: u64,
    pub end_sample: u64,
}

impl SampleRange {
    pub fn new(start_sample: u64, end_sample: u64) -> Result<Self, CompingSpecError> {
        if start_sample >= end_sample {
            return Err(CompingSpecError::InvalidRange {
                start_sample,
                end_sample,
            });
        }
        Ok(Self {
            start_sample,
            end_sample,
        })
    }

    pub fn len(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn is_empty(&self) -> bool {
        self.start_sample >= self.end_sample
    }

    pub fn overlaps(&self, other: Self) -> bool {
        self.start_sample < other.end_sample && other.start_sample < self.end_sample
    }

    pub fn contains_sample(&self, sample_pos: u64) -> bool {
        sample_pos >= self.start_sample && sample_pos < self.end_sample
    }

    pub fn contains_range(&self, other: Self) -> bool {
        self.start_sample <= other.start_sample && other.end_sample <= self.end_sample
    }

    pub fn intersection(&self, other: Self) -> Option<Self> {
        let start = self.start_sample.max(other.start_sample);
        let end = self.end_sample.min(other.end_sample);
        if start < end {
            Some(Self {
                start_sample: start,
                end_sample: end,
            })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    EqualPower,
    SCurve,
    Linear,
}

impl CrossfadeCurve {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::EqualPower => "等功率曲线",
            Self::SCurve => "平滑双弯曲线",
            Self::Linear => "线性曲线",
        }
    }

    pub fn evaluate_gains(&self, normalized_t: f64) -> Result<CrossfadeGainPair, CompingSpecError> {
        if !normalized_t.is_finite() || !(0.0..=1.0).contains(&normalized_t) {
            return Err(CompingSpecError::InvalidNormalizedProgress);
        }
        let (fade_out_gain, fade_in_gain) = match self {
            Self::EqualPower => {
                let angle = normalized_t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::SCurve => {
                let smooth = normalized_t * normalized_t * (3.0 - 2.0 * normalized_t);
                (1.0 - smooth, smooth)
            }
            Self::Linear => (1.0 - normalized_t, normalized_t),
        };
        let energy_sum = fade_out_gain * fade_out_gain + fade_in_gain * fade_in_gain;
        let amplitude_sum = fade_out_gain + fade_in_gain;
        Ok(CrossfadeGainPair {
            fade_out_gain,
            fade_in_gain,
            energy_sum,
            amplitude_sum,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGainPair {
    pub fade_out_gain: f64,
    pub fade_in_gain: f64,
    pub energy_sum: f64,
    pub amplitude_sum: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeamAlignment {
    Centered,
    PreSeam,
    PostSeam,
}

impl SeamAlignment {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Centered => "跨接缝居中对齐",
            Self::PreSeam => "接缝前侧对齐",
            Self::PostSeam => "接缝后侧对齐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoCrossfadePolicy {
    pub enabled: bool,
    pub default_curve: CrossfadeCurve,
    pub alignment: SeamAlignment,
    pub target_length_samples: u64,
    pub min_effective_samples: u64,
    pub max_region_fraction_bps: u16,
    pub allow_handle_degradation: bool,
}

impl AutoCrossfadePolicy {
    pub fn standard_48khz() -> Self {
        Self {
            enabled: true,
            default_curve: CrossfadeCurve::EqualPower,
            alignment: SeamAlignment::Centered,
            target_length_samples: DEFAULT_TARGET_CROSSFADE_SAMPLES_48K,
            min_effective_samples: DEFAULT_MIN_EFFECTIVE_SAMPLES_48K,
            max_region_fraction_bps: MAX_ALLOWED_REGION_FRACTION_BPS,
            allow_handle_degradation: true,
        }
    }

    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Self::standard_48khz()
        }
    }

    pub fn validate(&self) -> Result<(), CompingSpecError> {
        if !self.enabled {
            return Ok(());
        }
        if self.target_length_samples < MIN_CROSSFADE_WINDOW_SAMPLES {
            return Err(CompingSpecError::InvalidCrossfadePolicy {
                reason: "目标交叉淡化窗口长度不得小于两个采样点",
            });
        }
        if self.min_effective_samples < MIN_CROSSFADE_WINDOW_SAMPLES {
            return Err(CompingSpecError::InvalidCrossfadePolicy {
                reason: "最小有效淡化窗口长度不得小于两个采样点",
            });
        }
        if self.min_effective_samples > self.target_length_samples {
            return Err(CompingSpecError::InvalidCrossfadePolicy {
                reason: "最小有效淡化窗口长度不得大于目标淡化长度",
            });
        }
        if self.max_region_fraction_bps == 0
            || self.max_region_fraction_bps > MAX_ALLOWED_REGION_FRACTION_BPS
        {
            return Err(CompingSpecError::InvalidCrossfadePolicy {
                reason: "单侧选区最大淡化占比必须在万分之一至万分之五千之间",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeClip {
    pub id: TakeClipId,
    pub lane_id: TakeLaneId,
    pub timeline_range: SampleRange,
    pub source_total_samples: u64,
    pub source_offset_samples: u64,
    pub gain_db: f64,
    pub muted: bool,
    pub label: String,
}

impl TakeClip {
    pub fn new(
        id: TakeClipId,
        lane_id: TakeLaneId,
        timeline_range: SampleRange,
        source_total_samples: u64,
        source_offset_samples: u64,
        gain_db: f64,
        label: impl Into<String>,
    ) -> Result<Self, CompingSpecError> {
        let clip = Self {
            id,
            lane_id,
            timeline_range,
            source_total_samples,
            source_offset_samples,
            gain_db,
            muted: false,
            label: label.into(),
        };
        clip.validate()?;
        Ok(clip)
    }

    pub fn validate(&self) -> Result<(), CompingSpecError> {
        if self.label.trim().is_empty() {
            return Err(CompingSpecError::EmptyName {
                field: "音频片段名称",
            });
        }
        if self.timeline_range.is_empty() {
            return Err(CompingSpecError::InvalidRange {
                start_sample: self.timeline_range.start_sample,
                end_sample: self.timeline_range.end_sample,
            });
        }
        if !self.gain_db.is_finite() || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB {
            let milli = if self.gain_db.is_finite() {
                (self.gain_db * 1000.0).round() as i64
            } else {
                i64::MIN
            };
            return Err(CompingSpecError::InvalidGainDb {
                gain_db_milli: milli,
            });
        }
        let required_end = self
            .source_offset_samples
            .saturating_add(self.timeline_range.len());
        if required_end > self.source_total_samples {
            return Err(CompingSpecError::SourceBoundsExceeded {
                clip_id: self.id,
                required_end,
                source_total_samples: self.source_total_samples,
            });
        }
        Ok(())
    }

    pub fn head_handle_at(&self, timeline_pos: u64) -> Result<u64, CompingSpecError> {
        if timeline_pos < self.timeline_range.start_sample
            || timeline_pos > self.timeline_range.end_sample
        {
            return Err(CompingSpecError::PositionOutOfClipBounds {
                clip_id: self.id,
                position_sample: timeline_pos,
            });
        }
        let delta = timeline_pos.saturating_sub(self.timeline_range.start_sample);
        Ok(self.source_offset_samples.saturating_add(delta))
    }

    pub fn tail_handle_at(&self, timeline_pos: u64) -> Result<u64, CompingSpecError> {
        if timeline_pos < self.timeline_range.start_sample
            || timeline_pos > self.timeline_range.end_sample
        {
            return Err(CompingSpecError::PositionOutOfClipBounds {
                clip_id: self.id,
                position_sample: timeline_pos,
            });
        }
        let delta = timeline_pos.saturating_sub(self.timeline_range.start_sample);
        let source_pos = self.source_offset_samples.saturating_add(delta);
        Ok(self.source_total_samples.saturating_sub(source_pos))
    }

    pub fn source_start_for_range(&self, range: SampleRange) -> Result<u64, CompingSpecError> {
        if !self.timeline_range.contains_range(range) {
            return Err(CompingSpecError::SelectionOutOfClipBounds {
                clip_id: self.id,
                start_sample: range.start_sample,
                end_sample: range.end_sample,
            });
        }
        let delta = range
            .start_sample
            .saturating_sub(self.timeline_range.start_sample);
        Ok(self.source_offset_samples.saturating_add(delta))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeLane {
    pub id: TakeLaneId,
    pub name: String,
    pub take_index: u32,
    pub color_slot: u8,
    pub locked: bool,
    pub clips: BTreeMap<TakeClipId, TakeClip>,
}

impl TakeLane {
    pub fn find_covering_clip(&self, range: SampleRange) -> Option<&TakeClip> {
        self.clips
            .values()
            .find(|clip| !clip.muted && clip.timeline_range.contains_range(range))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompSelection {
    pub id: CompRegionId,
    pub lane_id: TakeLaneId,
    pub clip_id: TakeClipId,
    pub range: SampleRange,
    pub curve_override: Option<CrossfadeCurve>,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompSnapshot {
    pub id: CompSnapshotId,
    pub name: String,
    pub revision: u64,
    pub selections: BTreeMap<CompRegionId, CompSelection>,
    pub crossfade_policy: AutoCrossfadePolicy,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotSwitchReport {
    pub previous_snapshot_id: Option<CompSnapshotId>,
    pub active_snapshot_id: CompSnapshotId,
    pub restored_region_count: usize,
    pub had_unsaved_changes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiffSummary {
    pub from_snapshot_id: CompSnapshotId,
    pub to_snapshot_id: CompSnapshotId,
    pub from_region_count: usize,
    pub to_region_count: usize,
    pub from_covered_samples: u64,
    pub to_covered_samples: u64,
    pub unchanged_region_count: usize,
    pub changed_region_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeDegradation {
    None,
    ContinuousSameClipNoFade,
    DisabledByPolicy,
    ClippedByRegionLength,
    ClippedByHandleShortfall,
    AsymmetricShifted,
    DowngradedToLinearShortWindow,
    FallbackHardCutZeroCrossingHint,
}

impl CrossfadeDegradation {
    pub fn is_degraded(&self) -> bool {
        matches!(
            self,
            Self::ClippedByRegionLength
                | Self::ClippedByHandleShortfall
                | Self::AsymmetricShifted
                | Self::DowngradedToLinearShortWindow
                | Self::FallbackHardCutZeroCrossingHint
        )
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::None => "完整窗口未降级",
            Self::ContinuousSameClipNoFade => "同源连续片段免淡化",
            Self::DisabledByPolicy => "策略关闭自动淡化",
            Self::ClippedByRegionLength => "受选区长度上限裁剪",
            Self::ClippedByHandleShortfall => "受源素材余量不足裁剪",
            Self::AsymmetricShifted => "单侧余量不足并已非对称平移补偿",
            Self::DowngradedToLinearShortWindow => "余量严重不足已降级为短窗线性淡化",
            Self::FallbackHardCutZeroCrossingHint => "余量耗尽回退硬切并建议吸附过零点",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedSegment {
    pub index: usize,
    pub source_region_id: CompRegionId,
    pub lane_id: TakeLaneId,
    pub clip_id: TakeClipId,
    pub timeline_range: SampleRange,
    pub source_start_sample: u64,
    pub gain_db: f64,
    pub leading_crossfade_samples: u64,
    pub trailing_crossfade_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamCrossfadeWindow {
    pub seam_index: usize,
    pub seam_sample: u64,
    pub left_region_id: CompRegionId,
    pub right_region_id: CompRegionId,
    pub left_clip_id: TakeClipId,
    pub right_clip_id: TakeClipId,
    pub requested_samples: u64,
    pub effective_range: Option<SampleRange>,
    pub pre_seam_samples: u64,
    pub post_seam_samples: u64,
    pub effective_curve: Option<CrossfadeCurve>,
    pub left_tail_handle_available: u64,
    pub right_head_handle_available: u64,
    pub degradation: CrossfadeDegradation,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SampleBlendInstruction {
    SingleClip {
        clip_id: TakeClipId,
        source_sample: u64,
        linear_gain: f64,
    },
    Crossfade {
        left_clip_id: TakeClipId,
        left_source_sample: u64,
        left_linear_gain: f64,
        right_clip_id: TakeClipId,
        right_source_sample: u64,
        right_linear_gain: f64,
        curve: CrossfadeCurve,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedCompPlan {
    pub track_name: String,
    pub sample_rate_hz: u32,
    pub active_snapshot_id: Option<CompSnapshotId>,
    pub segments: Vec<FlattenedSegment>,
    pub seams: Vec<SeamCrossfadeWindow>,
    pub gaps: Vec<SampleRange>,
    pub total_covered_samples: u64,
    pub total_gap_samples: u64,
    pub degraded_seam_count: usize,
    pub hard_cut_seam_count: usize,
}

impl FlattenedCompPlan {
    pub fn verify_invariants(&self) -> Result<(), CompingSpecError> {
        let mut prev_end: Option<u64> = None;
        for segment in &self.segments {
            if segment.timeline_range.is_empty() {
                return Err(CompingSpecError::InvariantViolation {
                    detail: format!("合并片段 {} 区间为空", segment.index),
                });
            }
            if let Some(end) = prev_end
                && segment.timeline_range.start_sample < end
            {
                return Err(CompingSpecError::InvariantViolation {
                    detail: format!(
                        "合并片段 {} 起始采样 {} 与前序片段结束采样 {} 发生重叠",
                        segment.index, segment.timeline_range.start_sample, end
                    ),
                });
            }
            prev_end = Some(segment.timeline_range.end_sample);
        }

        let mut prev_seam_end: Option<u64> = None;
        for seam in &self.seams {
            if let Some(window) = seam.effective_range {
                if window.len() < MIN_CROSSFADE_WINDOW_SAMPLES {
                    return Err(CompingSpecError::InvariantViolation {
                        detail: format!(
                            "接缝 {} 有效淡化窗口长度 {} 小于最小安全下限",
                            seam.seam_index,
                            window.len()
                        ),
                    });
                }
                if let Some(end) = prev_seam_end
                    && window.start_sample < end
                {
                    return Err(CompingSpecError::InvariantViolation {
                        detail: format!(
                            "相邻接缝 {} 淡化窗口起始 {} 与前序淡化窗口结束 {} 发生碰撞",
                            seam.seam_index, window.start_sample, end
                        ),
                    });
                }
                prev_seam_end = Some(window.end_sample);
            }
        }
        Ok(())
    }

    pub fn sample_blend_at(
        &self,
        sample_pos: u64,
    ) -> Result<Option<SampleBlendInstruction>, CompingSpecError> {
        for seam in &self.seams {
            if let (Some(window), Some(curve)) = (seam.effective_range, seam.effective_curve)
                && window.contains_sample(sample_pos)
            {
                let left_seg = self
                    .segments
                    .iter()
                    .find(|seg| seg.source_region_id == seam.left_region_id);
                let right_seg = self
                    .segments
                    .iter()
                    .find(|seg| seg.source_region_id == seam.right_region_id);
                if let (Some(left), Some(right)) = (left_seg, right_seg) {
                    let offset = sample_pos.saturating_sub(window.start_sample);
                    let normalized_t = (offset as f64 + 0.5) / (window.len() as f64);
                    let pair = curve.evaluate_gains(normalized_t)?;
                    let left_delta = sample_pos.saturating_sub(left.timeline_range.start_sample);
                    let left_source_sample = left.source_start_sample.saturating_add(left_delta);
                    let right_source_sample = if sample_pos >= right.timeline_range.start_sample {
                        let delta = sample_pos.saturating_sub(right.timeline_range.start_sample);
                        right.source_start_sample.saturating_add(delta)
                    } else {
                        let pre_delta =
                            right.timeline_range.start_sample.saturating_sub(sample_pos);
                        right.source_start_sample.saturating_sub(pre_delta)
                    };
                    return Ok(Some(SampleBlendInstruction::Crossfade {
                        left_clip_id: left.clip_id,
                        left_source_sample,
                        left_linear_gain: db_to_linear(left.gain_db) * pair.fade_out_gain,
                        right_clip_id: right.clip_id,
                        right_source_sample,
                        right_linear_gain: db_to_linear(right.gain_db) * pair.fade_in_gain,
                        curve,
                    }));
                }
            }
        }

        for segment in &self.segments {
            if segment.timeline_range.contains_sample(sample_pos) {
                let delta = sample_pos.saturating_sub(segment.timeline_range.start_sample);
                return Ok(Some(SampleBlendInstruction::SingleClip {
                    clip_id: segment.clip_id,
                    source_sample: segment.source_start_sample.saturating_add(delta),
                    linear_gain: db_to_linear(segment.gain_db),
                }));
            }
        }

        Ok(None)
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "音轨「{}」合并渲染完成：有效片段 {} 段，接缝 {} 处（降级 {} 处，硬切 {} 处），静音间隙 {} 处，覆盖总采样 {}，采样率 {} 赫兹",
            self.track_name,
            self.segments.len(),
            self.seams.len(),
            self.degraded_seam_count,
            self.hard_cut_seam_count,
            self.gaps.len(),
            self.total_covered_samples,
            self.sample_rate_hz
        )
    }
}

#[derive(Debug, Clone)]
pub struct CompingTrackSession {
    track_name: String,
    sample_rate_hz: u32,
    lanes: BTreeMap<TakeLaneId, TakeLane>,
    selections: BTreeMap<CompRegionId, CompSelection>,
    snapshots: BTreeMap<CompSnapshotId, CompSnapshot>,
    active_snapshot_id: Option<CompSnapshotId>,
    crossfade_policy: AutoCrossfadePolicy,
    next_region_id: u64,
    next_snapshot_id: u32,
    revision: u64,
    dirty_since_snapshot: bool,
}

impl CompingTrackSession {
    pub fn new(
        track_name: impl Into<String>,
        sample_rate_hz: u32,
        crossfade_policy: AutoCrossfadePolicy,
    ) -> Result<Self, CompingSpecError> {
        let name = track_name.into();
        if name.trim().is_empty() {
            return Err(CompingSpecError::EmptyName {
                field: "音轨名称"
            });
        }
        if sample_rate_hz == 0 {
            return Err(CompingSpecError::InvalidSampleRate { sample_rate_hz });
        }
        crossfade_policy.validate()?;
        Ok(Self {
            track_name: name,
            sample_rate_hz,
            lanes: BTreeMap::new(),
            selections: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            active_snapshot_id: None,
            crossfade_policy,
            next_region_id: 1,
            next_snapshot_id: 1,
            revision: 0,
            dirty_since_snapshot: false,
        })
    }

    pub fn track_name(&self) -> &str {
        &self.track_name
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn crossfade_policy(&self) -> AutoCrossfadePolicy {
        self.crossfade_policy
    }

    pub fn set_crossfade_policy(
        &mut self,
        policy: AutoCrossfadePolicy,
    ) -> Result<(), CompingSpecError> {
        policy.validate()?;
        self.crossfade_policy = policy;
        self.bump_revision();
        Ok(())
    }

    pub fn active_snapshot_id(&self) -> Option<CompSnapshotId> {
        self.active_snapshot_id
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.dirty_since_snapshot
    }

    pub fn lanes(&self) -> &BTreeMap<TakeLaneId, TakeLane> {
        &self.lanes
    }

    pub fn selections(&self) -> &BTreeMap<CompRegionId, CompSelection> {
        &self.selections
    }

    pub fn snapshots(&self) -> &BTreeMap<CompSnapshotId, CompSnapshot> {
        &self.snapshots
    }

    pub fn add_lane(
        &mut self,
        lane_id: TakeLaneId,
        name: impl Into<String>,
        take_index: u32,
        color_slot: u8,
    ) -> Result<(), CompingSpecError> {
        let lane_name = name.into();
        if lane_name.trim().is_empty() {
            return Err(CompingSpecError::EmptyName {
                field: "录音频段轨名称",
            });
        }
        if self.lanes.contains_key(&lane_id) {
            return Err(CompingSpecError::LaneAlreadyExists { lane_id });
        }
        self.lanes.insert(
            lane_id,
            TakeLane {
                id: lane_id,
                name: lane_name,
                take_index,
                color_slot,
                locked: false,
                clips: BTreeMap::new(),
            },
        );
        self.bump_revision();
        Ok(())
    }

    pub fn set_lane_locked(
        &mut self,
        lane_id: TakeLaneId,
        locked: bool,
    ) -> Result<(), CompingSpecError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(CompingSpecError::LaneNotFound { lane_id })?;
        lane.locked = locked;
        self.bump_revision();
        Ok(())
    }

    pub fn add_clip(&mut self, clip: TakeClip) -> Result<(), CompingSpecError> {
        clip.validate()?;
        let lane = self
            .lanes
            .get_mut(&clip.lane_id)
            .ok_or(CompingSpecError::LaneNotFound {
                lane_id: clip.lane_id,
            })?;
        if lane.locked {
            return Err(CompingSpecError::LaneLocked {
                lane_id: clip.lane_id,
            });
        }
        if lane.clips.contains_key(&clip.id) {
            return Err(CompingSpecError::ClipAlreadyExists { clip_id: clip.id });
        }
        for existing in lane.clips.values() {
            if existing.timeline_range.overlaps(clip.timeline_range) {
                return Err(CompingSpecError::ClipOverlapInLane {
                    lane_id: clip.lane_id,
                    existing_clip_id: existing.id,
                });
            }
        }
        lane.clips.insert(clip.id, clip);
        self.bump_revision();
        Ok(())
    }

    pub fn set_clip_muted(
        &mut self,
        lane_id: TakeLaneId,
        clip_id: TakeClipId,
        muted: bool,
    ) -> Result<(), CompingSpecError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(CompingSpecError::LaneNotFound { lane_id })?;
        if lane.locked {
            return Err(CompingSpecError::LaneLocked { lane_id });
        }
        let clip = lane
            .clips
            .get_mut(&clip_id)
            .ok_or(CompingSpecError::ClipNotFound { lane_id, clip_id })?;
        clip.muted = muted;
        self.bump_revision();
        Ok(())
    }

    pub fn promote_selection(
        &mut self,
        lane_id: TakeLaneId,
        clip_id: TakeClipId,
        range: SampleRange,
        curve_override: Option<CrossfadeCurve>,
    ) -> Result<CompRegionId, CompingSpecError> {
        let clip = self.lookup_clip(lane_id, clip_id)?;
        if clip.muted {
            return Err(CompingSpecError::ClipMuted { clip_id });
        }
        if !clip.timeline_range.contains_range(range) {
            return Err(CompingSpecError::SelectionOutOfClipBounds {
                clip_id,
                start_sample: range.start_sample,
                end_sample: range.end_sample,
            });
        }

        self.carve_existing_selections(range);

        let region_id = self.allocate_region_id();
        self.selections.insert(
            region_id,
            CompSelection {
                id: region_id,
                lane_id,
                clip_id,
                range,
                curve_override,
                muted: false,
            },
        );
        self.bump_revision();
        Ok(region_id)
    }

    pub fn clear_selection_range(&mut self, range: SampleRange) -> Result<usize, CompingSpecError> {
        if range.is_empty() {
            return Err(CompingSpecError::InvalidRange {
                start_sample: range.start_sample,
                end_sample: range.end_sample,
            });
        }
        let affected = self.carve_existing_selections(range);
        if affected > 0 {
            self.bump_revision();
        }
        Ok(affected)
    }

    pub fn switch_region_lane(
        &mut self,
        region_id: CompRegionId,
        target_lane_id: TakeLaneId,
    ) -> Result<TakeClipId, CompingSpecError> {
        let range = self
            .selections
            .get(&region_id)
            .ok_or(CompingSpecError::RegionNotFound { region_id })?
            .range;
        let target_lane =
            self.lanes
                .get(&target_lane_id)
                .ok_or(CompingSpecError::LaneNotFound {
                    lane_id: target_lane_id,
                })?;
        let covering_clip = target_lane.find_covering_clip(range).ok_or(
            CompingSpecError::NoCoveringClipInTargetLane {
                lane_id: target_lane_id,
                start_sample: range.start_sample,
                end_sample: range.end_sample,
            },
        )?;
        let target_clip_id = covering_clip.id;
        if let Some(region) = self.selections.get_mut(&region_id) {
            region.lane_id = target_lane_id;
            region.clip_id = target_clip_id;
        }
        self.bump_revision();
        Ok(target_clip_id)
    }

    pub fn nudge_seam(
        &mut self,
        left_region_id: CompRegionId,
        right_region_id: CompRegionId,
        new_seam_sample: u64,
    ) -> Result<(), CompingSpecError> {
        let left = self.selections.get(&left_region_id).cloned().ok_or(
            CompingSpecError::RegionNotFound {
                region_id: left_region_id,
            },
        )?;
        let right = self.selections.get(&right_region_id).cloned().ok_or(
            CompingSpecError::RegionNotFound {
                region_id: right_region_id,
            },
        )?;
        if left.range.end_sample != right.range.start_sample {
            return Err(CompingSpecError::NonAdjacentRegions {
                left_region_id,
                right_region_id,
            });
        }
        let min_sample = left.range.start_sample;
        let max_sample = right.range.end_sample;
        if new_seam_sample <= min_sample || new_seam_sample >= max_sample {
            return Err(CompingSpecError::InvalidSeamTarget {
                target_sample: new_seam_sample,
                min_sample,
                max_sample,
            });
        }
        let new_left_range = SampleRange::new(left.range.start_sample, new_seam_sample)?;
        let new_right_range = SampleRange::new(new_seam_sample, right.range.end_sample)?;
        let left_clip = self.lookup_clip(left.lane_id, left.clip_id)?;
        if !left_clip.timeline_range.contains_range(new_left_range) {
            return Err(CompingSpecError::SelectionOutOfClipBounds {
                clip_id: left.clip_id,
                start_sample: new_left_range.start_sample,
                end_sample: new_left_range.end_sample,
            });
        }
        let right_clip = self.lookup_clip(right.lane_id, right.clip_id)?;
        if !right_clip.timeline_range.contains_range(new_right_range) {
            return Err(CompingSpecError::SelectionOutOfClipBounds {
                clip_id: right.clip_id,
                start_sample: new_right_range.start_sample,
                end_sample: new_right_range.end_sample,
            });
        }
        if let Some(region) = self.selections.get_mut(&left_region_id) {
            region.range = new_left_range;
        }
        if let Some(region) = self.selections.get_mut(&right_region_id) {
            region.range = new_right_range;
        }
        self.bump_revision();
        Ok(())
    }

    pub fn coalesce_adjacent_selections(&mut self) -> usize {
        let mut ordered: Vec<CompSelection> = self.selections.values().cloned().collect();
        ordered.sort_by_key(|item| item.range.start_sample);

        let mut merged: Vec<CompSelection> = Vec::with_capacity(ordered.len());
        let mut merged_count = 0usize;
        for current in ordered {
            if let Some(last) = merged.last_mut()
                && last.lane_id == current.lane_id
                && last.clip_id == current.clip_id
                && last.curve_override == current.curve_override
                && last.muted == current.muted
                && last.range.end_sample == current.range.start_sample
            {
                last.range.end_sample = current.range.end_sample;
                merged_count = merged_count.saturating_add(1);
                continue;
            }
            merged.push(current);
        }

        if merged_count > 0 {
            self.selections.clear();
            for item in merged {
                self.selections.insert(item.id, item);
            }
            self.bump_revision();
        }
        merged_count
    }

    pub fn create_snapshot(
        &mut self,
        name: impl Into<String>,
        note: impl Into<String>,
    ) -> Result<CompSnapshotId, CompingSpecError> {
        let snap_name = name.into();
        if snap_name.trim().is_empty() {
            return Err(CompingSpecError::EmptyName {
                field: "拼轨快照名称",
            });
        }
        if self.snapshots.values().any(|snap| snap.name == snap_name) {
            return Err(CompingSpecError::SnapshotAlreadyExists { name: snap_name });
        }
        let snapshot_id = CompSnapshotId(self.next_snapshot_id);
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        self.snapshots.insert(
            snapshot_id,
            CompSnapshot {
                id: snapshot_id,
                name: snap_name,
                revision: self.revision,
                selections: self.selections.clone(),
                crossfade_policy: self.crossfade_policy,
                note: note.into(),
            },
        );
        self.active_snapshot_id = Some(snapshot_id);
        self.dirty_since_snapshot = false;
        Ok(snapshot_id)
    }

    pub fn switch_snapshot(
        &mut self,
        snapshot_id: CompSnapshotId,
    ) -> Result<SnapshotSwitchReport, CompingSpecError> {
        let snapshot = self
            .snapshots
            .get(&snapshot_id)
            .cloned()
            .ok_or(CompingSpecError::SnapshotNotFound { snapshot_id })?;
        for selection in snapshot.selections.values() {
            let clip = self.lookup_clip(selection.lane_id, selection.clip_id)?;
            if !clip.timeline_range.contains_range(selection.range) {
                return Err(CompingSpecError::SelectionOutOfClipBounds {
                    clip_id: selection.clip_id,
                    start_sample: selection.range.start_sample,
                    end_sample: selection.range.end_sample,
                });
            }
        }
        let previous_snapshot_id = self.active_snapshot_id;
        let had_unsaved_changes = self.dirty_since_snapshot;
        let restored_region_count = snapshot.selections.len();
        self.selections = snapshot.selections;
        self.crossfade_policy = snapshot.crossfade_policy;
        self.active_snapshot_id = Some(snapshot_id);
        self.dirty_since_snapshot = false;
        self.revision = self.revision.saturating_add(1);
        Ok(SnapshotSwitchReport {
            previous_snapshot_id,
            active_snapshot_id: snapshot_id,
            restored_region_count,
            had_unsaved_changes,
        })
    }

    pub fn duplicate_snapshot(
        &mut self,
        source_id: CompSnapshotId,
        new_name: impl Into<String>,
    ) -> Result<CompSnapshotId, CompingSpecError> {
        let target_name = new_name.into();
        if target_name.trim().is_empty() {
            return Err(CompingSpecError::EmptyName {
                field: "拼轨快照名称",
            });
        }
        if self.snapshots.values().any(|snap| snap.name == target_name) {
            return Err(CompingSpecError::SnapshotAlreadyExists { name: target_name });
        }
        let source =
            self.snapshots
                .get(&source_id)
                .cloned()
                .ok_or(CompingSpecError::SnapshotNotFound {
                    snapshot_id: source_id,
                })?;
        let new_id = CompSnapshotId(self.next_snapshot_id);
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        self.snapshots.insert(
            new_id,
            CompSnapshot {
                id: new_id,
                name: target_name,
                revision: self.revision,
                selections: source.selections,
                crossfade_policy: source.crossfade_policy,
                note: source.note,
            },
        );
        Ok(new_id)
    }

    pub fn delete_snapshot(&mut self, snapshot_id: CompSnapshotId) -> Result<(), CompingSpecError> {
        if self.active_snapshot_id == Some(snapshot_id) {
            return Err(CompingSpecError::CannotDeleteActiveSnapshot { snapshot_id });
        }
        if self.snapshots.remove(&snapshot_id).is_none() {
            return Err(CompingSpecError::SnapshotNotFound { snapshot_id });
        }
        Ok(())
    }

    pub fn diff_snapshots(
        &self,
        from_snapshot_id: CompSnapshotId,
        to_snapshot_id: CompSnapshotId,
    ) -> Result<SnapshotDiffSummary, CompingSpecError> {
        let from =
            self.snapshots
                .get(&from_snapshot_id)
                .ok_or(CompingSpecError::SnapshotNotFound {
                    snapshot_id: from_snapshot_id,
                })?;
        let to = self
            .snapshots
            .get(&to_snapshot_id)
            .ok_or(CompingSpecError::SnapshotNotFound {
                snapshot_id: to_snapshot_id,
            })?;

        let from_set: BTreeSet<(TakeLaneId, TakeClipId, SampleRange, Option<CrossfadeCurve>)> =
            from.selections
                .values()
                .map(|s| (s.lane_id, s.clip_id, s.range, s.curve_override))
                .collect();
        let to_set: BTreeSet<(TakeLaneId, TakeClipId, SampleRange, Option<CrossfadeCurve>)> = to
            .selections
            .values()
            .map(|s| (s.lane_id, s.clip_id, s.range, s.curve_override))
            .collect();

        let unchanged_region_count = from_set.intersection(&to_set).count();
        let changed_region_count = from_set.symmetric_difference(&to_set).count();
        let from_covered_samples: u64 = from.selections.values().map(|s| s.range.len()).sum();
        let to_covered_samples: u64 = to.selections.values().map(|s| s.range.len()).sum();

        Ok(SnapshotDiffSummary {
            from_snapshot_id,
            to_snapshot_id,
            from_region_count: from.selections.len(),
            to_region_count: to.selections.len(),
            from_covered_samples,
            to_covered_samples,
            unchanged_region_count,
            changed_region_count,
        })
    }

    pub fn flatten_active_comp(&self) -> Result<FlattenedCompPlan, CompingSpecError> {
        let mut active: Vec<&CompSelection> =
            self.selections.values().filter(|s| !s.muted).collect();
        active.sort_by_key(|s| s.range.start_sample);

        let mut segments: Vec<FlattenedSegment> = Vec::with_capacity(active.len());
        let mut total_covered_samples = 0u64;

        for (index, selection) in active.iter().enumerate() {
            let clip = self.lookup_clip(selection.lane_id, selection.clip_id)?;
            if clip.muted {
                return Err(CompingSpecError::ClipMuted { clip_id: clip.id });
            }
            let source_start_sample = clip.source_start_for_range(selection.range)?;
            total_covered_samples = total_covered_samples.saturating_add(selection.range.len());
            segments.push(FlattenedSegment {
                index,
                source_region_id: selection.id,
                lane_id: selection.lane_id,
                clip_id: selection.clip_id,
                timeline_range: selection.range,
                source_start_sample,
                gain_db: clip.gain_db,
                leading_crossfade_samples: 0,
                trailing_crossfade_samples: 0,
            });
        }

        let mut seams: Vec<SeamCrossfadeWindow> = Vec::new();
        let mut gaps: Vec<SampleRange> = Vec::new();
        let mut total_gap_samples = 0u64;
        let mut degraded_seam_count = 0usize;
        let mut hard_cut_seam_count = 0usize;

        for idx in 1..active.len() {
            let left_sel = active[idx - 1];
            let right_sel = active[idx];
            if left_sel.range.end_sample < right_sel.range.start_sample {
                let gap =
                    SampleRange::new(left_sel.range.end_sample, right_sel.range.start_sample)?;
                total_gap_samples = total_gap_samples.saturating_add(gap.len());
                gaps.push(gap);
                continue;
            }
            if left_sel.range.end_sample > right_sel.range.start_sample {
                return Err(CompingSpecError::InvariantViolation {
                    detail: format!(
                        "拼轨选区 {} 与 {} 存在非法重叠",
                        left_sel.id.0, right_sel.id.0
                    ),
                });
            }

            let seam_sample = left_sel.range.end_sample;
            let left_clip = self.lookup_clip(left_sel.lane_id, left_sel.clip_id)?;
            let right_clip = self.lookup_clip(right_sel.lane_id, right_sel.clip_id)?;
            let seam_window = resolve_seam_crossfade(
                seams.len(),
                seam_sample,
                left_sel,
                right_sel,
                left_clip,
                right_clip,
                self.crossfade_policy,
            )?;

            if seam_window.degradation.is_degraded() {
                degraded_seam_count = degraded_seam_count.saturating_add(1);
            }
            if seam_window.degradation == CrossfadeDegradation::FallbackHardCutZeroCrossingHint {
                hard_cut_seam_count = hard_cut_seam_count.saturating_add(1);
            }

            segments[idx - 1].trailing_crossfade_samples = seam_window.pre_seam_samples;
            segments[idx].leading_crossfade_samples = seam_window.post_seam_samples;
            seams.push(seam_window);
        }

        let plan = FlattenedCompPlan {
            track_name: self.track_name.clone(),
            sample_rate_hz: self.sample_rate_hz,
            active_snapshot_id: self.active_snapshot_id,
            segments,
            seams,
            gaps,
            total_covered_samples,
            total_gap_samples,
            degraded_seam_count,
            hard_cut_seam_count,
        };
        plan.verify_invariants()?;
        Ok(plan)
    }

    fn lookup_clip(
        &self,
        lane_id: TakeLaneId,
        clip_id: TakeClipId,
    ) -> Result<&TakeClip, CompingSpecError> {
        let lane = self
            .lanes
            .get(&lane_id)
            .ok_or(CompingSpecError::LaneNotFound { lane_id })?;
        lane.clips
            .get(&clip_id)
            .ok_or(CompingSpecError::ClipNotFound { lane_id, clip_id })
    }

    fn allocate_region_id(&mut self) -> CompRegionId {
        let id = CompRegionId(self.next_region_id);
        self.next_region_id = self.next_region_id.saturating_add(1);
        id
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
        self.dirty_since_snapshot = true;
    }

    fn carve_existing_selections(&mut self, incoming: SampleRange) -> usize {
        let existing_ids: Vec<CompRegionId> = self.selections.keys().copied().collect();
        let mut affected = 0usize;

        for region_id in existing_ids {
            let Some(existing) = self.selections.get(&region_id).cloned() else {
                continue;
            };
            if !existing.range.overlaps(incoming) {
                continue;
            }
            affected = affected.saturating_add(1);
            self.selections.remove(&region_id);

            let has_left = existing.range.start_sample < incoming.start_sample;
            let has_right = existing.range.end_sample > incoming.end_sample;

            if has_left {
                let left_id = self.allocate_region_id();
                self.selections.insert(
                    left_id,
                    CompSelection {
                        id: left_id,
                        lane_id: existing.lane_id,
                        clip_id: existing.clip_id,
                        range: SampleRange {
                            start_sample: existing.range.start_sample,
                            end_sample: incoming.start_sample,
                        },
                        curve_override: existing.curve_override,
                        muted: existing.muted,
                    },
                );
            }
            if has_right {
                let right_id = self.allocate_region_id();
                self.selections.insert(
                    right_id,
                    CompSelection {
                        id: right_id,
                        lane_id: existing.lane_id,
                        clip_id: existing.clip_id,
                        range: SampleRange {
                            start_sample: incoming.end_sample,
                            end_sample: existing.range.end_sample,
                        },
                        curve_override: existing.curve_override,
                        muted: existing.muted,
                    },
                );
            }
        }
        affected
    }
}

fn resolve_seam_crossfade(
    seam_index: usize,
    seam_sample: u64,
    left_sel: &CompSelection,
    right_sel: &CompSelection,
    left_clip: &TakeClip,
    right_clip: &TakeClip,
    policy: AutoCrossfadePolicy,
) -> Result<SeamCrossfadeWindow, CompingSpecError> {
    let left_tail_handle = left_clip.tail_handle_at(seam_sample)?;
    let right_head_handle = right_clip.head_handle_at(seam_sample)?;

    if left_sel.lane_id == right_sel.lane_id && left_sel.clip_id == right_sel.clip_id {
        let left_end_source = left_clip
            .source_start_for_range(left_sel.range)?
            .saturating_add(left_sel.range.len());
        let right_start_source = right_clip.source_start_for_range(right_sel.range)?;
        if left_end_source == right_start_source {
            return Ok(SeamCrossfadeWindow {
                seam_index,
                seam_sample,
                left_region_id: left_sel.id,
                right_region_id: right_sel.id,
                left_clip_id: left_sel.clip_id,
                right_clip_id: right_sel.clip_id,
                requested_samples: 0,
                effective_range: None,
                pre_seam_samples: 0,
                post_seam_samples: 0,
                effective_curve: None,
                left_tail_handle_available: left_tail_handle,
                right_head_handle_available: right_head_handle,
                degradation: CrossfadeDegradation::ContinuousSameClipNoFade,
                diagnostic_zh: "相邻选区来自同一音频片段且采样连续，无需交叉淡化".to_string(),
            });
        }
    }

    if !policy.enabled {
        return Ok(SeamCrossfadeWindow {
            seam_index,
            seam_sample,
            left_region_id: left_sel.id,
            right_region_id: right_sel.id,
            left_clip_id: left_sel.clip_id,
            right_clip_id: right_sel.clip_id,
            requested_samples: 0,
            effective_range: None,
            pre_seam_samples: 0,
            post_seam_samples: 0,
            effective_curve: None,
            left_tail_handle_available: left_tail_handle,
            right_head_handle_available: right_head_handle,
            degradation: CrossfadeDegradation::DisabledByPolicy,
            diagnostic_zh: "自动交叉淡化策略已关闭，保持原始硬切接缝".to_string(),
        });
    }

    let requested_curve = right_sel
        .curve_override
        .or(left_sel.curve_override)
        .unwrap_or(policy.default_curve);
    let target = policy.target_length_samples;
    let (desired_pre, desired_post) = match policy.alignment {
        SeamAlignment::Centered => {
            let pre = target / 2;
            (pre, target.saturating_sub(pre))
        }
        SeamAlignment::PreSeam => (target, 0),
        SeamAlignment::PostSeam => (0, target),
    };

    let left_region_cap = (left_sel
        .range
        .len()
        .saturating_mul(policy.max_region_fraction_bps as u64))
        / MAX_BPS;
    let right_region_cap = (right_sel
        .range
        .len()
        .saturating_mul(policy.max_region_fraction_bps as u64))
        / MAX_BPS;

    let max_pre = left_region_cap.min(right_head_handle).min(seam_sample);
    let max_post = right_region_cap.min(left_tail_handle);

    let pre_short_by_handle = right_head_handle < desired_pre;
    let post_short_by_handle = left_tail_handle < desired_post;
    let pre_short_by_region = left_region_cap < desired_pre;
    let post_short_by_region = right_region_cap < desired_post;

    if !policy.allow_handle_degradation && (pre_short_by_handle || post_short_by_handle) {
        return Ok(SeamCrossfadeWindow {
            seam_index,
            seam_sample,
            left_region_id: left_sel.id,
            right_region_id: right_sel.id,
            left_clip_id: left_sel.clip_id,
            right_clip_id: right_sel.clip_id,
            requested_samples: target,
            effective_range: None,
            pre_seam_samples: 0,
            post_seam_samples: 0,
            effective_curve: None,
            left_tail_handle_available: left_tail_handle,
            right_head_handle_available: right_head_handle,
            degradation: CrossfadeDegradation::FallbackHardCutZeroCrossingHint,
            diagnostic_zh: "源素材余量不足且策略禁止降级，回退硬切并建议吸附过零点".to_string(),
        });
    }

    let mut pre = desired_pre.min(max_pre);
    let mut post = desired_post.min(max_post);
    let mut shifted = false;

    if pre < desired_pre && post < max_post {
        let deficit = desired_pre.saturating_sub(pre);
        let spare = max_post.saturating_sub(post);
        let transfer = deficit.min(spare);
        if transfer > 0 {
            post = post.saturating_add(transfer);
            shifted = true;
        }
    }
    if post < desired_post && pre < max_pre {
        let deficit = desired_post.saturating_sub(post);
        let spare = max_pre.saturating_sub(pre);
        let transfer = deficit.min(spare);
        if transfer > 0 {
            pre = pre.saturating_add(transfer);
            shifted = true;
        }
    }

    let total_effective = pre.saturating_add(post);
    if total_effective < MIN_CROSSFADE_WINDOW_SAMPLES {
        return Ok(SeamCrossfadeWindow {
            seam_index,
            seam_sample,
            left_region_id: left_sel.id,
            right_region_id: right_sel.id,
            left_clip_id: left_sel.clip_id,
            right_clip_id: right_sel.clip_id,
            requested_samples: target,
            effective_range: None,
            pre_seam_samples: 0,
            post_seam_samples: 0,
            effective_curve: None,
            left_tail_handle_available: left_tail_handle,
            right_head_handle_available: right_head_handle,
            degradation: CrossfadeDegradation::FallbackHardCutZeroCrossingHint,
            diagnostic_zh: format!(
                "可用淡化窗口仅 {} 采样，低于安全下限，回退硬切并建议吸附过零点",
                total_effective
            ),
        });
    }

    let effective_range = Some(SampleRange::new(
        seam_sample.saturating_sub(pre),
        seam_sample.saturating_add(post),
    )?);

    let (effective_curve, degradation, diagnostic_zh) =
        if total_effective < policy.min_effective_samples {
            (
                Some(CrossfadeCurve::Linear),
                CrossfadeDegradation::DowngradedToLinearShortWindow,
                format!(
                    "可用窗口 {} 采样低于最小有效阈值 {} 采样，已降级为短窗线性淡化防爆音",
                    total_effective, policy.min_effective_samples
                ),
            )
        } else if shifted {
            (
                Some(requested_curve),
                CrossfadeDegradation::AsymmetricShifted,
                format!(
                    "单侧余量受限，已非对称平移补偿至前 {} 后 {} 采样（使用{}）",
                    pre,
                    post,
                    requested_curve.label_zh()
                ),
            )
        } else if pre_short_by_handle || post_short_by_handle {
            (
                Some(requested_curve),
                CrossfadeDegradation::ClippedByHandleShortfall,
                format!(
                    "受源素材余量不足裁剪至前 {} 后 {} 采样（使用{}）",
                    pre,
                    post,
                    requested_curve.label_zh()
                ),
            )
        } else if pre_short_by_region || post_short_by_region {
            (
                Some(requested_curve),
                CrossfadeDegradation::ClippedByRegionLength,
                format!(
                    "受相邻选区长度上限裁剪至前 {} 后 {} 采样（使用{}）",
                    pre,
                    post,
                    requested_curve.label_zh()
                ),
            )
        } else {
            (
                Some(requested_curve),
                CrossfadeDegradation::None,
                format!(
                    "按{}完成前 {} 后 {} 采样自动交叉淡化（{}）",
                    policy.alignment.label_zh(),
                    pre,
                    post,
                    requested_curve.label_zh()
                ),
            )
        };

    Ok(SeamCrossfadeWindow {
        seam_index,
        seam_sample,
        left_region_id: left_sel.id,
        right_region_id: right_sel.id,
        left_clip_id: left_sel.clip_id,
        right_clip_id: right_sel.clip_id,
        requested_samples: target,
        effective_range,
        pre_seam_samples: pre,
        post_seam_samples: post,
        effective_curve,
        left_tail_handle_available: left_tail_handle,
        right_head_handle_available: right_head_handle,
        degradation,
        diagnostic_zh,
    })
}

fn db_to_linear(gain_db: f64) -> f64 {
    10.0_f64.powf(gain_db / 20.0)
}

#[cfg(test)]
mod tests;

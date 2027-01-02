use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_CROSSFADE_MS: f64 = 10.0;
const MIN_CROSSFADE_MS: f64 = 2.0;
const MAX_CROSSFADE_MS: f64 = 50.0;
const DEFAULT_ZERO_CROSS_RADIUS_MS: f64 = 5.0;
const MAX_ZERO_CROSS_RADIUS_MS: f64 = 20.0;
const DEFAULT_MIN_SLICE_SAMPLES: u64 = 64;
const MAX_SLICE_HALF_RATIO: f64 = 0.5;
const DEFAULT_MAX_UNDO_DEPTH: usize = 256;
const MAX_ALTERNATIVES_PER_TRACK: usize = 32;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompAlternativeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SwipeSliceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SeamId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum CrossfadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

impl CrossfadeCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率交叉淡变",
            Self::Linear => "线性交叉淡变",
            Self::SCurve => "余弦平滑曲线",
            Self::Logarithmic => "对数指数曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum SeamAlignmentMode {
    #[default]
    Centered,
    PreBoundary,
    PostBoundary,
    CustomBias,
}

impl SeamAlignmentMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Centered => "边界居中对称",
            Self::PreBoundary => "边界前置淡变",
            Self::PostBoundary => "边界后置淡变",
            Self::CustomBias => "自定义偏置淡变",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum PhaseLockMode {
    Independent,
    #[default]
    PhaseLockedGroup,
    PhaseLockedSkipProtected,
}

impl PhaseLockMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Independent => "单轨独立刷选",
            Self::PhaseLockedGroup => "编组严格相位锁定",
            Self::PhaseLockedSkipProtected => "编组联动跳过锁定轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SliceEdge {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamCrossfadePolicy {
    pub duration_ms: f64,
    pub curve: CrossfadeCurveKind,
    pub alignment: SeamAlignmentMode,
    pub center_bias: f64,
    pub shape_tension: f64,
    pub zero_cross_snap: bool,
    pub zero_cross_radius_ms: f64,
}

impl Default for SeamCrossfadePolicy {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_CROSSFADE_MS,
            curve: CrossfadeCurveKind::EqualPower,
            alignment: SeamAlignmentMode::Centered,
            center_bias: 0.0,
            shape_tension: 1.0,
            zero_cross_snap: true,
            zero_cross_radius_ms: DEFAULT_ZERO_CROSS_RADIUS_MS,
        }
    }
}

impl SeamCrossfadePolicy {
    pub fn validate(&self) -> Result<(), CompingStitchError> {
        if !self.duration_ms.is_finite()
            || !self.center_bias.is_finite()
            || !self.shape_tension.is_finite()
            || !self.zero_cross_radius_ms.is_finite()
        {
            return Err(CompingStitchError::NonFiniteParameter);
        }
        if self.duration_ms < MIN_CROSSFADE_MS || self.duration_ms > MAX_CROSSFADE_MS {
            return Err(CompingStitchError::CrossfadeDurationOutOfRange {
                duration_ms: self.duration_ms,
                min_ms: MIN_CROSSFADE_MS,
                max_ms: MAX_CROSSFADE_MS,
            });
        }
        if self.center_bias < -1.0 || self.center_bias > 1.0 {
            return Err(CompingStitchError::CenterBiasOutOfRange {
                bias: self.center_bias,
            });
        }
        if self.shape_tension < 0.25 || self.shape_tension > 4.0 {
            return Err(CompingStitchError::ShapeTensionOutOfRange {
                tension: self.shape_tension,
            });
        }
        if self.zero_cross_radius_ms < 0.0 || self.zero_cross_radius_ms > MAX_ZERO_CROSS_RADIUS_MS {
            return Err(CompingStitchError::ZeroCrossRadiusOutOfRange {
                radius_ms: self.zero_cross_radius_ms,
                max_ms: MAX_ZERO_CROSS_RADIUS_MS,
            });
        }
        Ok(())
    }

    pub fn effective_bias(&self) -> f64 {
        match self.alignment {
            SeamAlignmentMode::Centered => 0.0,
            SeamAlignmentMode::PreBoundary => -1.0,
            SeamAlignmentMode::PostBoundary => 1.0,
            SeamAlignmentMode::CustomBias => self.center_bias.clamp(-1.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompingStitchConfig {
    pub sample_rate_hz: u32,
    pub default_policy: SeamCrossfadePolicy,
    pub min_slice_samples: u64,
    pub max_undo_depth: usize,
    pub auto_merge_contiguous_same_take: bool,
    pub enforce_handle_bounds: bool,
}

impl Default for CompingStitchConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            default_policy: SeamCrossfadePolicy::default(),
            min_slice_samples: DEFAULT_MIN_SLICE_SAMPLES,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
            auto_merge_contiguous_same_take: true,
            enforce_handle_bounds: true,
        }
    }
}

impl CompingStitchConfig {
    pub fn validate(&self) -> Result<(), CompingStitchError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(CompingStitchError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.min_slice_samples == 0 {
            return Err(CompingStitchError::InvalidMinSliceSamples);
        }
        if self.max_undo_depth == 0 {
            return Err(CompingStitchError::InvalidUndoDepth);
        }
        self.default_policy.validate()
    }

    pub fn ms_to_samples(&self, ms: f64) -> u64 {
        if !ms.is_finite() || ms <= 0.0 {
            return 0;
        }
        let raw = (ms * (self.sample_rate_hz as f64) / 1000.0).round();
        if raw <= 0.0 { 0 } else { raw as u64 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompingStitchError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidMinSliceSamples,
    InvalidUndoDepth,
    NonFiniteParameter,
    CrossfadeDurationOutOfRange {
        duration_ms: f64,
        min_ms: f64,
        max_ms: f64,
    },
    CenterBiasOutOfRange {
        bias: f64,
    },
    ShapeTensionOutOfRange {
        tension: f64,
    },
    ZeroCrossRadiusOutOfRange {
        radius_ms: f64,
        max_ms: f64,
    },
    EmptyLabel {
        entity_zh: &'static str,
    },
    DuplicateTrack(TrackId),
    TrackNotFound(TrackId),
    TrackProtected(TrackId),
    DuplicateTakeLane {
        track_id: TrackId,
        take_id: TakeLaneId,
    },
    TakeLaneNotFound {
        track_id: TrackId,
        take_id: TakeLaneId,
    },
    InvalidTakeBounds {
        take_id: TakeLaneId,
        start_sample: u64,
        end_sample: u64,
    },
    TakeWaveformLengthMismatch {
        take_id: TakeLaneId,
        expected: usize,
        actual: usize,
    },
    DuplicateGroup(CompGroupId),
    GroupNotFound(CompGroupId),
    GroupMemberAlreadyAssigned {
        track_id: TrackId,
        existing_group: CompGroupId,
    },
    InvalidSwipeRange {
        start_sample: u64,
        end_sample: u64,
    },
    SwipeBelowMinLength {
        length_samples: u64,
        min_samples: u64,
    },
    SwipeOutOfTakeBounds {
        track_id: TrackId,
        take_id: TakeLaneId,
        start_sample: u64,
        end_sample: u64,
    },
    InsufficientHandleMargin {
        track_id: TrackId,
        take_id: TakeLaneId,
        required_samples: u64,
        available_samples: u64,
    },
    SliceNotFound {
        track_id: TrackId,
        slice_id: SwipeSliceId,
    },
    SplitPointOutOfRange {
        slice_id: SwipeSliceId,
        split_sample: u64,
    },
    SeamNotFound {
        track_id: TrackId,
        seam_id: SeamId,
    },
    SeamSlideOutOfRange {
        seam_id: SeamId,
        target_sample: u64,
        min_sample: u64,
        max_sample: u64,
    },
    AlternativeLimitReached {
        track_id: TrackId,
        max_count: usize,
    },
    AlternativeNotFound {
        track_id: TrackId,
        alternative_id: CompAlternativeId,
    },
    CannotDeleteProtectedAlternative {
        track_id: TrackId,
        alternative_id: CompAlternativeId,
    },
    NothingToUndo,
    NothingToRedo,
    RenderRangeInvalid {
        start_sample: u64,
        end_sample: u64,
    },
    CrossfadeGainInputOutOfRange {
        progress: f64,
    },
}

impl fmt::Display for CompingStitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{} 赫兹，必须在 {} 至 {} 赫兹之间",
                    sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidMinSliceSamples => write!(f, "最小切片采样长度必须大于零"),
            Self::InvalidUndoDepth => write!(f, "撤销栈最大深度必须大于零"),
            Self::NonFiniteParameter => write!(f, "交叉淡变或拼接参数包含非有限数值"),
            Self::CrossfadeDurationOutOfRange {
                duration_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "交叉淡变时长 {:.3} 毫秒超出允许范围（{:.1} 至 {:.1} 毫秒）",
                duration_ms, min_ms, max_ms
            ),
            Self::CenterBiasOutOfRange { bias } => {
                write!(f, "交叉淡变偏置 {:.3} 超出允许范围（-1.0 至 1.0）", bias)
            }
            Self::ShapeTensionOutOfRange { tension } => {
                write!(
                    f,
                    "交叉淡变曲线张力 {:.3} 超出允许范围（0.25 至 4.0）",
                    tension
                )
            }
            Self::ZeroCrossRadiusOutOfRange { radius_ms, max_ms } => {
                write!(
                    f,
                    "零交叉吸附半径 {:.3} 毫秒超出允许范围（0.0 至 {:.1} 毫秒）",
                    radius_ms, max_ms
                )
            }
            Self::EmptyLabel { entity_zh } => write!(f, "{}名称不能为空", entity_zh),
            Self::DuplicateTrack(id) => write!(f, "轨道编号 {} 已存在，禁止重复注册", id.0),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道编号 {}", id.0),
            Self::TrackProtected(id) => {
                write!(
                    f,
                    "轨道编号 {} 已锁定或已冻结，禁止执行刷选与缝合修改",
                    id.0
                )
            }
            Self::DuplicateTakeLane { track_id, take_id } => {
                write!(f, "轨道 {} 中已存在录制遍次泳道 {}", track_id.0, take_id.0)
            }
            Self::TakeLaneNotFound { track_id, take_id } => {
                write!(f, "轨道 {} 中未找到录制遍次泳道 {}", track_id.0, take_id.0)
            }
            Self::InvalidTakeBounds {
                take_id,
                start_sample,
                end_sample,
            } => write!(
                f,
                "录制遍次 {} 的媒体区间无效：起点 {} 不小于终点 {}",
                take_id.0, start_sample, end_sample
            ),
            Self::TakeWaveformLengthMismatch {
                take_id,
                expected,
                actual,
            } => write!(
                f,
                "录制遍次 {} 的参考波形长度不匹配：期望 {} 采样，实际 {} 采样",
                take_id.0, expected, actual
            ),
            Self::DuplicateGroup(id) => write!(f, "拼轨编组 {} 已存在", id.0),
            Self::GroupNotFound(id) => write!(f, "未找到拼轨编组 {}", id.0),
            Self::GroupMemberAlreadyAssigned {
                track_id,
                existing_group,
            } => write!(
                f,
                "轨道 {} 已隶属于拼轨编组 {}，不可重复加入其他编组",
                track_id.0, existing_group.0
            ),
            Self::InvalidSwipeRange {
                start_sample,
                end_sample,
            } => write!(
                f,
                "刷选区间无效：起点 {} 必须严格小于终点 {}",
                start_sample, end_sample
            ),
            Self::SwipeBelowMinLength {
                length_samples,
                min_samples,
            } => write!(
                f,
                "刷选或切片长度 {} 采样低于最小允许长度 {} 采样",
                length_samples, min_samples
            ),
            Self::SwipeOutOfTakeBounds {
                track_id,
                take_id,
                start_sample,
                end_sample,
            } => write!(
                f,
                "轨道 {} 刷选区间 [{}, {}) 超出录制遍次 {} 的有效媒体范围",
                track_id.0, start_sample, end_sample, take_id.0
            ),
            Self::InsufficientHandleMargin {
                track_id,
                take_id,
                required_samples,
                available_samples,
            } => write!(
                f,
                "轨道 {} 的录制遍次 {} 边界余量不足：需要 {} 采样，可用 {} 采样",
                track_id.0, take_id.0, required_samples, available_samples
            ),
            Self::SliceNotFound { track_id, slice_id } => {
                write!(f, "轨道 {} 中未找到拼轨切片 {}", track_id.0, slice_id.0)
            }
            Self::SplitPointOutOfRange {
                slice_id,
                split_sample,
            } => write!(
                f,
                "切分点 {} 不在拼轨切片 {} 的有效内部区间",
                split_sample, slice_id.0
            ),
            Self::SeamNotFound { track_id, seam_id } => {
                write!(f, "轨道 {} 中未找到交叉淡变接缝 {}", track_id.0, seam_id.0)
            }
            Self::SeamSlideOutOfRange {
                seam_id,
                target_sample,
                min_sample,
                max_sample,
            } => write!(
                f,
                "接缝 {} 目标滑移位置 {} 超出允许区间 [{}, {}]",
                seam_id.0, target_sample, min_sample, max_sample
            ),
            Self::AlternativeLimitReached {
                track_id,
                max_count,
            } => write!(
                f,
                "轨道 {} 的拼轨方案数量已达上限（{} 个）",
                track_id.0, max_count
            ),
            Self::AlternativeNotFound {
                track_id,
                alternative_id,
            } => write!(
                f,
                "轨道 {} 中未找到拼轨方案 {}",
                track_id.0, alternative_id.0
            ),
            Self::CannotDeleteProtectedAlternative {
                track_id,
                alternative_id,
            } => write!(
                f,
                "轨道 {} 的拼轨方案 {} 为当前激活方案或已固定保护，禁止删除",
                track_id.0, alternative_id.0
            ),
            Self::NothingToUndo => write!(f, "撤销栈为空，当前没有可撤销的拼轨事务"),
            Self::NothingToRedo => write!(f, "重做栈为空，当前没有可重做的拼轨事务"),
            Self::RenderRangeInvalid {
                start_sample,
                end_sample,
            } => write!(
                f,
                "渲染区间无效：起点 {} 必须严格小于终点 {}",
                start_sample, end_sample
            ),
            Self::CrossfadeGainInputOutOfRange { progress } => {
                write!(f, "交叉淡变进度 {:.4} 超出有效范围 [0.0, 1.0]", progress)
            }
        }
    }
}

impl std::error::Error for CompingStitchError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeMediaBounds {
    pub timeline_start_sample: u64,
    pub timeline_end_sample: u64,
    pub pre_handle_samples: u64,
    pub post_handle_samples: u64,
}

impl TakeMediaBounds {
    pub fn new(
        timeline_start_sample: u64,
        timeline_end_sample: u64,
        pre_handle_samples: u64,
        post_handle_samples: u64,
    ) -> Self {
        Self {
            timeline_start_sample,
            timeline_end_sample,
            pre_handle_samples,
            post_handle_samples,
        }
    }

    pub fn length_samples(&self) -> u64 {
        self.timeline_end_sample
            .saturating_sub(self.timeline_start_sample)
    }

    pub fn total_source_samples(&self) -> u64 {
        self.pre_handle_samples
            .saturating_add(self.length_samples())
            .saturating_add(self.post_handle_samples)
    }

    pub fn contains_timeline_range(&self, start_sample: u64, end_sample: u64) -> bool {
        start_sample >= self.timeline_start_sample && end_sample <= self.timeline_end_sample
    }

    pub fn available_pre_margin_at(&self, timeline_sample: u64) -> u64 {
        if timeline_sample < self.timeline_start_sample {
            0
        } else {
            (timeline_sample - self.timeline_start_sample).saturating_add(self.pre_handle_samples)
        }
    }

    pub fn available_post_margin_at(&self, timeline_sample: u64) -> u64 {
        if timeline_sample > self.timeline_end_sample {
            0
        } else {
            (self.timeline_end_sample - timeline_sample).saturating_add(self.post_handle_samples)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeLane {
    pub take_id: TakeLaneId,
    pub label_zh: String,
    pub bounds: TakeMediaBounds,
    pub gain_linear: f64,
    pub polarity_inverted: bool,
    pub muted: bool,
    pub locked: bool,
    pub rating: u8,
    pub waveform_mono: Vec<f64>,
}

impl TakeLane {
    pub fn new(
        take_id: TakeLaneId,
        label_zh: String,
        bounds: TakeMediaBounds,
    ) -> Result<Self, CompingStitchError> {
        if label_zh.trim().is_empty() {
            return Err(CompingStitchError::EmptyLabel {
                entity_zh: "录制遍次",
            });
        }
        if bounds.timeline_start_sample >= bounds.timeline_end_sample {
            return Err(CompingStitchError::InvalidTakeBounds {
                take_id,
                start_sample: bounds.timeline_start_sample,
                end_sample: bounds.timeline_end_sample,
            });
        }
        Ok(Self {
            take_id,
            label_zh,
            bounds,
            gain_linear: 1.0,
            polarity_inverted: false,
            muted: false,
            locked: false,
            rating: 0,
            waveform_mono: Vec::new(),
        })
    }

    pub fn with_waveform(mut self, samples: Vec<f64>) -> Result<Self, CompingStitchError> {
        let expected = self.bounds.total_source_samples() as usize;
        if samples.len() != expected {
            return Err(CompingStitchError::TakeWaveformLengthMismatch {
                take_id: self.take_id,
                expected,
                actual: samples.len(),
            });
        }
        for sample in &samples {
            if !sample.is_finite() {
                return Err(CompingStitchError::NonFiniteParameter);
            }
        }
        self.waveform_mono = samples;
        Ok(self)
    }

    pub fn sample_at_timeline(&self, timeline_sample: u64) -> f64 {
        if self.muted || self.waveform_mono.is_empty() {
            return 0.0;
        }
        let earliest = self
            .bounds
            .timeline_start_sample
            .saturating_sub(self.bounds.pre_handle_samples);
        if timeline_sample < earliest {
            return 0.0;
        }
        let offset = (timeline_sample - earliest) as usize;
        match self.waveform_mono.get(offset) {
            Some(&raw) => {
                let sign = if self.polarity_inverted { -1.0 } else { 1.0 };
                raw * self.gain_linear * sign
            }
            None => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompSlice {
    pub slice_id: SwipeSliceId,
    pub take_id: TakeLaneId,
    pub start_sample: u64,
    pub end_sample: u64,
    pub source_offset_samples: u64,
}

impl CompSlice {
    pub fn length_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeSeam {
    pub seam_id: SeamId,
    pub left_slice_id: SwipeSliceId,
    pub right_slice_id: SwipeSliceId,
    pub left_take_id: TakeLaneId,
    pub right_take_id: TakeLaneId,
    pub boundary_sample: u64,
    pub snapped_boundary_sample: u64,
    pub fade_start_sample: u64,
    pub fade_end_sample: u64,
    pub requested_duration_samples: u64,
    pub effective_duration_samples: u64,
    pub policy: SeamCrossfadePolicy,
    pub clamped_by_slice_half: bool,
    pub clamped_by_handle: bool,
    pub clamped_by_neighbor_seam: bool,
    pub zero_cross_snapped: bool,
}

impl CrossfadeSeam {
    pub fn length_samples(&self) -> u64 {
        self.fade_end_sample.saturating_sub(self.fade_start_sample)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompAlternative {
    pub alternative_id: CompAlternativeId,
    pub label_zh: String,
    pub pinned: bool,
    pub slices: Vec<CompSlice>,
    pub seam_overrides: BTreeMap<u64, SeamCrossfadePolicy>,
    pub seams: Vec<CrossfadeSeam>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompTrack {
    pub track_id: TrackId,
    pub label_zh: String,
    pub locked: bool,
    pub frozen: bool,
    pub group_id: Option<CompGroupId>,
    pub take_lanes: BTreeMap<TakeLaneId, TakeLane>,
    pub alternatives: BTreeMap<CompAlternativeId, CompAlternative>,
    pub active_alternative_id: CompAlternativeId,
}

impl CompTrack {
    pub fn is_protected(&self) -> bool {
        self.locked || self.frozen
    }

    pub fn active_alternative(&self) -> Option<&CompAlternative> {
        self.alternatives.get(&self.active_alternative_id)
    }

    pub fn active_alternative_mut(&mut self) -> Option<&mut CompAlternative> {
        self.alternatives.get_mut(&self.active_alternative_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompGroup {
    pub group_id: CompGroupId,
    pub label_zh: String,
    pub member_tracks: BTreeSet<TrackId>,
    pub phase_lock_mode: PhaseLockMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwipeRange {
    pub start_sample: u64,
    pub end_sample: u64,
}

impl SwipeRange {
    pub fn new(start_sample: u64, end_sample: u64) -> Result<Self, CompingStitchError> {
        if start_sample >= end_sample {
            return Err(CompingStitchError::InvalidSwipeRange {
                start_sample,
                end_sample,
            });
        }
        Ok(Self {
            start_sample,
            end_sample,
        })
    }

    pub fn length_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StitchTransactionRecord {
    pub tx_id: u64,
    pub label_zh: String,
    pub before_fingerprint: u64,
    pub after_fingerprint: u64,
    pub affected_tracks: BTreeSet<TrackId>,
    pub skipped_protected_tracks: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq)]
struct EngineSnapshot {
    tracks: BTreeMap<TrackId, CompTrack>,
    groups: BTreeMap<CompGroupId, CompGroup>,
    next_slice_id: u64,
    next_seam_id: u64,
    next_alternative_id: u32,
}

#[derive(Debug, Clone, PartialEq)]
struct UndoEntry {
    record: StitchTransactionRecord,
    before: EngineSnapshot,
    after: EngineSnapshot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledStitchPlan {
    pub track_id: TrackId,
    pub alternative_id: CompAlternativeId,
    pub sample_rate_hz: u32,
    pub slices: Vec<CompSlice>,
    pub seams: Vec<CrossfadeSeam>,
    pub plan_fingerprint: u64,
}

impl CompiledStitchPlan {
    pub fn slice_at_sample(&self, timeline_sample: u64) -> Option<&CompSlice> {
        let idx = self
            .slices
            .binary_search_by(|slice| {
                if timeline_sample < slice.start_sample {
                    core::cmp::Ordering::Greater
                } else if timeline_sample >= slice.end_sample {
                    core::cmp::Ordering::Less
                } else {
                    core::cmp::Ordering::Equal
                }
            })
            .ok()?;
        self.slices.get(idx)
    }

    pub fn seam_at_sample(&self, timeline_sample: u64) -> Option<&CrossfadeSeam> {
        let idx = self
            .seams
            .binary_search_by(|seam| {
                if timeline_sample < seam.fade_start_sample {
                    core::cmp::Ordering::Greater
                } else if timeline_sample >= seam.fade_end_sample {
                    core::cmp::Ordering::Less
                } else {
                    core::cmp::Ordering::Equal
                }
            })
            .ok()?;
        self.seams.get(idx)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StitchRenderReport {
    pub start_sample: u64,
    pub end_sample: u64,
    pub samples: Vec<f64>,
    pub peak_linear: f64,
    pub max_seam_step_delta: f64,
    pub max_seam_click_dbfs: f64,
    pub seams_traversed: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseLockDriftItem {
    pub group_id: CompGroupId,
    pub reference_track_id: TrackId,
    pub mismatched_track_id: TrackId,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompingAuditReport {
    pub track_count: usize,
    pub group_count: usize,
    pub total_active_slices: usize,
    pub total_active_seams: usize,
    pub clamped_seam_count: usize,
    pub zero_cross_snapped_count: usize,
    pub violations_zh: Vec<String>,
    pub phase_lock_drifts: Vec<PhaseLockDriftItem>,
    pub state_fingerprint: u64,
}

impl CompingAuditReport {
    pub fn is_clean(&self) -> bool {
        self.violations_zh.is_empty() && self.phase_lock_drifts.is_empty()
    }

    pub fn format_summary_zh(&self) -> String {
        format!(
            "拼轨审计完成：轨道 {} 条，编组 {} 个，激活切片 {} 段，交叉淡变接缝 {} 处（钳位 {} 处，零交叉吸附 {} 处），违规 {} 项，相位漂移 {} 项，状态指纹 {:016x}",
            self.track_count,
            self.group_count,
            self.total_active_slices,
            self.total_active_seams,
            self.clamped_seam_count,
            self.zero_cross_snapped_count,
            self.violations_zh.len(),
            self.phase_lock_drifts.len(),
            self.state_fingerprint
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompingSwipeEngine {
    config: CompingStitchConfig,
    tracks: BTreeMap<TrackId, CompTrack>,
    groups: BTreeMap<CompGroupId, CompGroup>,
    next_slice_id: u64,
    next_seam_id: u64,
    next_alternative_id: u32,
    next_tx_id: u64,
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
}

impl CompingSwipeEngine {
    pub fn new(config: CompingStitchConfig) -> Result<Self, CompingStitchError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            groups: BTreeMap::new(),
            next_slice_id: 1,
            next_seam_id: 1,
            next_alternative_id: 1,
            next_tx_id: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn config(&self) -> &CompingStitchConfig {
        &self.config
    }

    pub fn tracks(&self) -> &BTreeMap<TrackId, CompTrack> {
        &self.tracks
    }

    pub fn groups(&self) -> &BTreeMap<CompGroupId, CompGroup> {
        &self.groups
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn register_track(
        &mut self,
        track_id: TrackId,
        label_zh: String,
    ) -> Result<CompAlternativeId, CompingStitchError> {
        if label_zh.trim().is_empty() {
            return Err(CompingStitchError::EmptyLabel {
                entity_zh: "轨道"
            });
        }
        if self.tracks.contains_key(&track_id) {
            return Err(CompingStitchError::DuplicateTrack(track_id));
        }
        let default_alt_id = CompAlternativeId(self.next_alternative_id);
        self.next_alternative_id = self.next_alternative_id.saturating_add(1);

        let mut alternatives = BTreeMap::new();
        alternatives.insert(
            default_alt_id,
            CompAlternative {
                alternative_id: default_alt_id,
                label_zh: String::from("拼轨方案甲"),
                pinned: false,
                slices: Vec::new(),
                seam_overrides: BTreeMap::new(),
                seams: Vec::new(),
            },
        );
        self.tracks.insert(
            track_id,
            CompTrack {
                track_id,
                label_zh,
                locked: false,
                frozen: false,
                group_id: None,
                take_lanes: BTreeMap::new(),
                alternatives,
                active_alternative_id: default_alt_id,
            },
        );
        Ok(default_alt_id)
    }

    pub fn set_track_protection(
        &mut self,
        track_id: TrackId,
        locked: bool,
        frozen: bool,
    ) -> Result<(), CompingStitchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        track.locked = locked;
        track.frozen = frozen;
        Ok(())
    }

    pub fn add_take_lane(
        &mut self,
        track_id: TrackId,
        lane: TakeLane,
    ) -> Result<(), CompingStitchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        if track.take_lanes.contains_key(&lane.take_id) {
            return Err(CompingStitchError::DuplicateTakeLane {
                track_id,
                take_id: lane.take_id,
            });
        }
        track.take_lanes.insert(lane.take_id, lane);
        Ok(())
    }

    pub fn create_group(
        &mut self,
        group_id: CompGroupId,
        label_zh: String,
        member_tracks: BTreeSet<TrackId>,
        phase_lock_mode: PhaseLockMode,
    ) -> Result<(), CompingStitchError> {
        if label_zh.trim().is_empty() {
            return Err(CompingStitchError::EmptyLabel {
                entity_zh: "拼轨编组",
            });
        }
        if self.groups.contains_key(&group_id) {
            return Err(CompingStitchError::DuplicateGroup(group_id));
        }
        for &track_id in &member_tracks {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(CompingStitchError::TrackNotFound(track_id))?;
            if let Some(existing_group) = track.group_id {
                return Err(CompingStitchError::GroupMemberAlreadyAssigned {
                    track_id,
                    existing_group,
                });
            }
        }
        for &track_id in &member_tracks {
            if let Some(track) = self.tracks.get_mut(&track_id) {
                track.group_id = Some(group_id);
            }
        }
        self.groups.insert(
            group_id,
            CompGroup {
                group_id,
                label_zh,
                member_tracks,
                phase_lock_mode,
            },
        );
        Ok(())
    }

    pub fn create_alternative(
        &mut self,
        track_id: TrackId,
        label_zh: String,
        clone_active: bool,
    ) -> Result<CompAlternativeId, CompingStitchError> {
        if label_zh.trim().is_empty() {
            return Err(CompingStitchError::EmptyLabel {
                entity_zh: "拼轨方案",
            });
        }
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        if track.alternatives.len() >= MAX_ALTERNATIVES_PER_TRACK {
            return Err(CompingStitchError::AlternativeLimitReached {
                track_id,
                max_count: MAX_ALTERNATIVES_PER_TRACK,
            });
        }
        let alt_id = CompAlternativeId(self.next_alternative_id);
        self.next_alternative_id = self.next_alternative_id.saturating_add(1);

        let new_alt = if clone_active {
            if let Some(active) = track.active_alternative() {
                CompAlternative {
                    alternative_id: alt_id,
                    label_zh,
                    pinned: false,
                    slices: active.slices.clone(),
                    seam_overrides: active.seam_overrides.clone(),
                    seams: active.seams.clone(),
                }
            } else {
                CompAlternative {
                    alternative_id: alt_id,
                    label_zh,
                    pinned: false,
                    slices: Vec::new(),
                    seam_overrides: BTreeMap::new(),
                    seams: Vec::new(),
                }
            }
        } else {
            CompAlternative {
                alternative_id: alt_id,
                label_zh,
                pinned: false,
                slices: Vec::new(),
                seam_overrides: BTreeMap::new(),
                seams: Vec::new(),
            }
        };

        if let Some(track_mut) = self.tracks.get_mut(&track_id) {
            track_mut.alternatives.insert(alt_id, new_alt);
        }
        Ok(alt_id)
    }

    pub fn set_alternative_pinned(
        &mut self,
        track_id: TrackId,
        alternative_id: CompAlternativeId,
        pinned: bool,
    ) -> Result<(), CompingStitchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        let alt = track.alternatives.get_mut(&alternative_id).ok_or(
            CompingStitchError::AlternativeNotFound {
                track_id,
                alternative_id,
            },
        )?;
        alt.pinned = pinned;
        Ok(())
    }

    pub fn switch_alternative(
        &mut self,
        track_id: TrackId,
        alternative_id: CompAlternativeId,
    ) -> Result<StitchTransactionRecord, CompingStitchError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        if !track.alternatives.contains_key(&alternative_id) {
            return Err(CompingStitchError::AlternativeNotFound {
                track_id,
                alternative_id,
            });
        }
        let before = self.capture_snapshot();
        let before_fp = self.state_fingerprint();
        if let Some(track_mut) = self.tracks.get_mut(&track_id) {
            track_mut.active_alternative_id = alternative_id;
        }
        let mut affected = BTreeSet::new();
        affected.insert(track_id);
        Ok(self.commit_transaction(
            String::from("切换拼轨方案"),
            before,
            before_fp,
            affected,
            BTreeSet::new(),
        ))
    }

    pub fn delete_alternative(
        &mut self,
        track_id: TrackId,
        alternative_id: CompAlternativeId,
    ) -> Result<(), CompingStitchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        let alt = track.alternatives.get(&alternative_id).ok_or(
            CompingStitchError::AlternativeNotFound {
                track_id,
                alternative_id,
            },
        )?;
        if alt.pinned || track.active_alternative_id == alternative_id {
            return Err(CompingStitchError::CannotDeleteProtectedAlternative {
                track_id,
                alternative_id,
            });
        }
        track.alternatives.remove(&alternative_id);
        Ok(())
    }

    pub fn apply_quick_swipe(
        &mut self,
        track_id: TrackId,
        take_id: TakeLaneId,
        range: SwipeRange,
    ) -> Result<StitchTransactionRecord, CompingStitchError> {
        if range.length_samples() < self.config.min_slice_samples {
            return Err(CompingStitchError::SwipeBelowMinLength {
                length_samples: range.length_samples(),
                min_samples: self.config.min_slice_samples,
            });
        }
        let (target_tracks, skipped_tracks) = self.resolve_target_tracks(track_id)?;
        for &tid in &target_tracks {
            let track = self
                .tracks
                .get(&tid)
                .ok_or(CompingStitchError::TrackNotFound(tid))?;
            let lane =
                track
                    .take_lanes
                    .get(&take_id)
                    .ok_or(CompingStitchError::TakeLaneNotFound {
                        track_id: tid,
                        take_id,
                    })?;
            if !lane
                .bounds
                .contains_timeline_range(range.start_sample, range.end_sample)
            {
                return Err(CompingStitchError::SwipeOutOfTakeBounds {
                    track_id: tid,
                    take_id,
                    start_sample: range.start_sample,
                    end_sample: range.end_sample,
                });
            }
        }

        let before = self.capture_snapshot();
        let before_fp = self.state_fingerprint();

        for &tid in &target_tracks {
            if let Err(err) = self.apply_quick_swipe_single_track(tid, take_id, range) {
                self.restore_snapshot(before);
                return Err(err);
            }
        }

        let affected: BTreeSet<TrackId> = target_tracks.into_iter().collect();
        Ok(self.commit_transaction(
            String::from("快速刷选拼轨区间"),
            before,
            before_fp,
            affected,
            skipped_tracks,
        ))
    }

    pub fn slide_seam(
        &mut self,
        track_id: TrackId,
        seam_id: SeamId,
        new_boundary_sample: u64,
    ) -> Result<StitchTransactionRecord, CompingStitchError> {
        let old_boundary = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(CompingStitchError::TrackNotFound(track_id))?;
            let alt =
                track
                    .active_alternative()
                    .ok_or(CompingStitchError::AlternativeNotFound {
                        track_id,
                        alternative_id: track.active_alternative_id,
                    })?;
            let seam = alt
                .seams
                .iter()
                .find(|s| s.seam_id == seam_id)
                .ok_or(CompingStitchError::SeamNotFound { track_id, seam_id })?;
            seam.boundary_sample
        };

        let (target_tracks, skipped_tracks) = self.resolve_target_tracks(track_id)?;
        let before = self.capture_snapshot();
        let before_fp = self.state_fingerprint();

        for &tid in &target_tracks {
            let res =
                self.slide_boundary_single_track(tid, seam_id, old_boundary, new_boundary_sample);
            if let Err(err) = res {
                self.restore_snapshot(before);
                return Err(err);
            }
        }

        let affected: BTreeSet<TrackId> = target_tracks.into_iter().collect();
        Ok(self.commit_transaction(
            String::from("滑移拼轨接缝边界"),
            before,
            before_fp,
            affected,
            skipped_tracks,
        ))
    }

    pub fn set_seam_policy(
        &mut self,
        track_id: TrackId,
        seam_id: SeamId,
        policy: SeamCrossfadePolicy,
    ) -> Result<StitchTransactionRecord, CompingStitchError> {
        policy.validate()?;
        let boundary = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(CompingStitchError::TrackNotFound(track_id))?;
            let alt =
                track
                    .active_alternative()
                    .ok_or(CompingStitchError::AlternativeNotFound {
                        track_id,
                        alternative_id: track.active_alternative_id,
                    })?;
            let seam = alt
                .seams
                .iter()
                .find(|s| s.seam_id == seam_id)
                .ok_or(CompingStitchError::SeamNotFound { track_id, seam_id })?;
            seam.boundary_sample
        };

        let (target_tracks, skipped_tracks) = self.resolve_target_tracks(track_id)?;
        let before = self.capture_snapshot();
        let before_fp = self.state_fingerprint();

        for &tid in &target_tracks {
            if let Some(track) = self.tracks.get_mut(&tid) {
                if let Some(alt) = track.active_alternative_mut() {
                    alt.seam_overrides.insert(boundary, policy);
                }
            }
            if let Err(err) = self.recompute_track_seams(tid) {
                self.restore_snapshot(before);
                return Err(err);
            }
        }

        let affected: BTreeSet<TrackId> = target_tracks.into_iter().collect();
        Ok(self.commit_transaction(
            String::from("调整接缝交叉淡变策略"),
            before,
            before_fp,
            affected,
            skipped_tracks,
        ))
    }

    pub fn split_slice_at(
        &mut self,
        track_id: TrackId,
        slice_id: SwipeSliceId,
        split_sample: u64,
    ) -> Result<StitchTransactionRecord, CompingStitchError> {
        let (target_tracks, skipped_tracks) = self.resolve_target_tracks(track_id)?;
        let before = self.capture_snapshot();
        let before_fp = self.state_fingerprint();

        let anchor_range = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(CompingStitchError::TrackNotFound(track_id))?;
            let alt =
                track
                    .active_alternative()
                    .ok_or(CompingStitchError::AlternativeNotFound {
                        track_id,
                        alternative_id: track.active_alternative_id,
                    })?;
            let slice = alt
                .slices
                .iter()
                .find(|s| s.slice_id == slice_id)
                .ok_or(CompingStitchError::SliceNotFound { track_id, slice_id })?;
            if split_sample <= slice.start_sample || split_sample >= slice.end_sample {
                return Err(CompingStitchError::SplitPointOutOfRange {
                    slice_id,
                    split_sample,
                });
            }
            (slice.start_sample, slice.end_sample)
        };

        let left_len = split_sample.saturating_sub(anchor_range.0);
        let right_len = anchor_range.1.saturating_sub(split_sample);
        if left_len < self.config.min_slice_samples || right_len < self.config.min_slice_samples {
            return Err(CompingStitchError::SwipeBelowMinLength {
                length_samples: left_len.min(right_len),
                min_samples: self.config.min_slice_samples,
            });
        }

        for &tid in &target_tracks {
            if let Err(err) = self.split_at_sample_single_track(tid, split_sample) {
                self.restore_snapshot(before);
                return Err(err);
            }
        }

        let affected: BTreeSet<TrackId> = target_tracks.into_iter().collect();
        Ok(self.commit_transaction(
            String::from("切分拼轨切片"),
            before,
            before_fp,
            affected,
            skipped_tracks,
        ))
    }

    pub fn trim_slice_edge(
        &mut self,
        track_id: TrackId,
        slice_id: SwipeSliceId,
        edge: SliceEdge,
        new_sample: u64,
    ) -> Result<StitchTransactionRecord, CompingStitchError> {
        let (target_tracks, skipped_tracks) = self.resolve_target_tracks(track_id)?;
        let anchor_edge_sample = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(CompingStitchError::TrackNotFound(track_id))?;
            let alt =
                track
                    .active_alternative()
                    .ok_or(CompingStitchError::AlternativeNotFound {
                        track_id,
                        alternative_id: track.active_alternative_id,
                    })?;
            let slice = alt
                .slices
                .iter()
                .find(|s| s.slice_id == slice_id)
                .ok_or(CompingStitchError::SliceNotFound { track_id, slice_id })?;
            match edge {
                SliceEdge::Left => slice.start_sample,
                SliceEdge::Right => slice.end_sample,
            }
        };

        let before = self.capture_snapshot();
        let before_fp = self.state_fingerprint();

        for &tid in &target_tracks {
            if let Err(err) = self.trim_edge_single_track(tid, edge, anchor_edge_sample, new_sample)
            {
                self.restore_snapshot(before);
                return Err(err);
            }
        }

        let affected: BTreeSet<TrackId> = target_tracks.into_iter().collect();
        Ok(self.commit_transaction(
            String::from("修剪拼轨切片边界"),
            before,
            before_fp,
            affected,
            skipped_tracks,
        ))
    }

    pub fn undo(&mut self) -> Result<StitchTransactionRecord, CompingStitchError> {
        let entry = self
            .undo_stack
            .pop()
            .ok_or(CompingStitchError::NothingToUndo)?;
        self.restore_snapshot(entry.before.clone());
        let record = entry.record.clone();
        self.redo_stack.push(entry);
        Ok(record)
    }

    pub fn redo(&mut self) -> Result<StitchTransactionRecord, CompingStitchError> {
        let entry = self
            .redo_stack
            .pop()
            .ok_or(CompingStitchError::NothingToRedo)?;
        self.restore_snapshot(entry.after.clone());
        let record = entry.record.clone();
        self.undo_stack.push(entry);
        Ok(record)
    }

    pub fn compile_track_plan(
        &self,
        track_id: TrackId,
    ) -> Result<CompiledStitchPlan, CompingStitchError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        let alt = track
            .active_alternative()
            .ok_or(CompingStitchError::AlternativeNotFound {
                track_id,
                alternative_id: track.active_alternative_id,
            })?;
        let mut slices = alt.slices.clone();
        slices.sort_by_key(|s| (s.start_sample, s.end_sample, s.slice_id));
        let mut seams = alt.seams.clone();
        seams.sort_by_key(|s| (s.fade_start_sample, s.fade_end_sample, s.seam_id));
        let plan_fingerprint = compute_plan_fingerprint(
            track_id,
            alt.alternative_id,
            self.config.sample_rate_hz,
            &slices,
            &seams,
        );
        Ok(CompiledStitchPlan {
            track_id,
            alternative_id: alt.alternative_id,
            sample_rate_hz: self.config.sample_rate_hz,
            slices,
            seams,
            plan_fingerprint,
        })
    }

    pub fn render_track_comp(
        &self,
        track_id: TrackId,
        start_sample: u64,
        end_sample: u64,
    ) -> Result<StitchRenderReport, CompingStitchError> {
        if start_sample >= end_sample {
            return Err(CompingStitchError::RenderRangeInvalid {
                start_sample,
                end_sample,
            });
        }
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        let plan = self.compile_track_plan(track_id)?;
        let len = (end_sample - start_sample) as usize;
        let mut samples = Vec::with_capacity(len);
        let mut peak_linear: f64 = 0.0;
        let mut max_seam_step_delta: f64 = 0.0;
        let mut traversed_seams = BTreeSet::new();
        let mut prev_sample: Option<f64> = None;

        for pos in start_sample..end_sample {
            let mut value = 0.0;
            let mut inside_seam = false;
            if let Some(seam) = plan.seam_at_sample(pos) {
                inside_seam = true;
                traversed_seams.insert(seam.seam_id);
                let seam_len = seam.length_samples();
                let progress = if seam_len <= 1 {
                    0.5
                } else {
                    (pos.saturating_sub(seam.fade_start_sample) as f64) / ((seam_len - 1) as f64)
                };
                let (gain_out, gain_in) = evaluate_crossfade_gains(
                    seam.policy.curve,
                    progress,
                    seam.policy.shape_tension,
                )?;
                let left_val = track
                    .take_lanes
                    .get(&seam.left_take_id)
                    .map(|l| l.sample_at_timeline(pos))
                    .unwrap_or(0.0);
                let right_val = track
                    .take_lanes
                    .get(&seam.right_take_id)
                    .map(|l| l.sample_at_timeline(pos))
                    .unwrap_or(0.0);
                value = left_val * gain_out + right_val * gain_in;
            } else if let Some(slice) = plan.slice_at_sample(pos) {
                if let Some(lane) = track.take_lanes.get(&slice.take_id) {
                    value = lane.sample_at_timeline(pos);
                }
            }

            let abs_val = value.abs();
            if abs_val > peak_linear {
                peak_linear = abs_val;
            }
            if inside_seam {
                if let Some(prev) = prev_sample {
                    let step = (value - prev).abs();
                    if step > max_seam_step_delta {
                        max_seam_step_delta = step;
                    }
                }
            }
            prev_sample = Some(value);
            samples.push(value);
        }

        let max_seam_click_dbfs = if max_seam_step_delta <= 1e-12 {
            -240.0
        } else {
            20.0 * max_seam_step_delta.log10()
        };

        Ok(StitchRenderReport {
            start_sample,
            end_sample,
            samples,
            peak_linear,
            max_seam_step_delta,
            max_seam_click_dbfs,
            seams_traversed: traversed_seams.len(),
        })
    }

    pub fn audit_invariants(&self) -> CompingAuditReport {
        let mut total_active_slices = 0usize;
        let mut total_active_seams = 0usize;
        let mut clamped_seam_count = 0usize;
        let mut zero_cross_snapped_count = 0usize;
        let mut violations_zh = Vec::new();
        let mut phase_lock_drifts = Vec::new();

        for (track_id, track) in &self.tracks {
            let Some(alt) = track.active_alternative() else {
                violations_zh.push(format!("轨道 {} 缺少激活拼轨方案", track_id.0));
                continue;
            };
            total_active_slices = total_active_slices.saturating_add(alt.slices.len());
            total_active_seams = total_active_seams.saturating_add(alt.seams.len());

            for pair in alt.slices.windows(2) {
                let left = &pair[0];
                let right = &pair[1];
                if left.start_sample >= left.end_sample {
                    violations_zh.push(format!(
                        "轨道 {} 切片 {} 起止范围无效",
                        track_id.0, left.slice_id.0
                    ));
                }
                if left.end_sample > right.start_sample {
                    violations_zh.push(format!(
                        "轨道 {} 切片 {} 与 {} 发生时间重叠",
                        track_id.0, left.slice_id.0, right.slice_id.0
                    ));
                }
            }
            if let Some(last) = alt.slices.last() {
                if last.start_sample >= last.end_sample {
                    violations_zh.push(format!(
                        "轨道 {} 切片 {} 起止范围无效",
                        track_id.0, last.slice_id.0
                    ));
                }
            }

            for seam in &alt.seams {
                if seam.clamped_by_slice_half
                    || seam.clamped_by_handle
                    || seam.clamped_by_neighbor_seam
                {
                    clamped_seam_count = clamped_seam_count.saturating_add(1);
                }
                if seam.zero_cross_snapped {
                    zero_cross_snapped_count = zero_cross_snapped_count.saturating_add(1);
                }
                if seam.fade_start_sample >= seam.fade_end_sample {
                    violations_zh.push(format!(
                        "轨道 {} 接缝 {} 的淡变起止区间无效",
                        track_id.0, seam.seam_id.0
                    ));
                }
            }

            for pair in alt.seams.windows(2) {
                let a = &pair[0];
                let b = &pair[1];
                if a.fade_end_sample > b.fade_start_sample {
                    violations_zh.push(format!(
                        "轨道 {} 接缝 {} 与 {} 的交叉淡变窗口发生重叠",
                        track_id.0, a.seam_id.0, b.seam_id.0
                    ));
                }
            }
        }

        for (group_id, group) in &self.groups {
            if group.phase_lock_mode == PhaseLockMode::Independent {
                continue;
            }
            let mut reference: Option<(TrackId, Vec<(u64, u64, TakeLaneId)>)> = None;
            for &member_id in &group.member_tracks {
                let Some(track) = self.tracks.get(&member_id) else {
                    continue;
                };
                if group.phase_lock_mode == PhaseLockMode::PhaseLockedSkipProtected
                    && track.is_protected()
                {
                    continue;
                }
                let Some(alt) = track.active_alternative() else {
                    continue;
                };
                let sig: Vec<(u64, u64, TakeLaneId)> = alt
                    .slices
                    .iter()
                    .map(|s| (s.start_sample, s.end_sample, s.take_id))
                    .collect();
                match &reference {
                    None => {
                        reference = Some((member_id, sig));
                    }
                    Some((ref_tid, ref_sig)) => {
                        if ref_sig != &sig {
                            phase_lock_drifts.push(PhaseLockDriftItem {
                                group_id: *group_id,
                                reference_track_id: *ref_tid,
                                mismatched_track_id: member_id,
                                detail_zh: format!(
                                    "编组 {} 内轨道 {} 与参考轨道 {} 的切片时间边界不一致",
                                    group_id.0, member_id.0, ref_tid.0
                                ),
                            });
                        }
                    }
                }
            }
        }

        CompingAuditReport {
            track_count: self.tracks.len(),
            group_count: self.groups.len(),
            total_active_slices,
            total_active_seams,
            clamped_seam_count,
            zero_cross_snapped_count,
            violations_zh,
            phase_lock_drifts,
            state_fingerprint: self.state_fingerprint(),
        }
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv_u32(&mut h, self.config.sample_rate_hz);
        fnv_u64(&mut h, self.config.min_slice_samples);
        fnv_u64(&mut h, self.tracks.len() as u64);
        for (tid, track) in &self.tracks {
            fnv_u64(&mut h, tid.0);
            fnv_u8(&mut h, u8::from(track.locked));
            fnv_u8(&mut h, u8::from(track.frozen));
            fnv_u32(&mut h, track.active_alternative_id.0);
            fnv_u64(&mut h, track.alternatives.len() as u64);
            for (aid, alt) in &track.alternatives {
                fnv_u32(&mut h, aid.0);
                fnv_u8(&mut h, u8::from(alt.pinned));
                fnv_u64(&mut h, alt.slices.len() as u64);
                for s in &alt.slices {
                    fnv_u64(&mut h, s.slice_id.0);
                    fnv_u64(&mut h, s.take_id.0);
                    fnv_u64(&mut h, s.start_sample);
                    fnv_u64(&mut h, s.end_sample);
                    fnv_u64(&mut h, s.source_offset_samples);
                }
                fnv_u64(&mut h, alt.seams.len() as u64);
                for seam in &alt.seams {
                    fnv_u64(&mut h, seam.seam_id.0);
                    fnv_u64(&mut h, seam.boundary_sample);
                    fnv_u64(&mut h, seam.snapped_boundary_sample);
                    fnv_u64(&mut h, seam.fade_start_sample);
                    fnv_u64(&mut h, seam.fade_end_sample);
                    fnv_u64(&mut h, seam.policy.duration_ms.to_bits());
                    fnv_u8(&mut h, curve_tag(seam.policy.curve));
                    fnv_u8(&mut h, alignment_tag(seam.policy.alignment));
                }
            }
        }
        fnv_u64(&mut h, self.groups.len() as u64);
        for (gid, grp) in &self.groups {
            fnv_u32(&mut h, gid.0);
            fnv_u64(&mut h, grp.member_tracks.len() as u64);
            for &mt in &grp.member_tracks {
                fnv_u64(&mut h, mt.0);
            }
        }
        h
    }

    fn resolve_target_tracks(
        &self,
        anchor_track_id: TrackId,
    ) -> Result<(Vec<TrackId>, BTreeSet<TrackId>), CompingStitchError> {
        let anchor = self
            .tracks
            .get(&anchor_track_id)
            .ok_or(CompingStitchError::TrackNotFound(anchor_track_id))?;
        if anchor.is_protected() {
            return Err(CompingStitchError::TrackProtected(anchor_track_id));
        }

        let Some(gid) = anchor.group_id else {
            return Ok((vec![anchor_track_id], BTreeSet::new()));
        };
        let group = self
            .groups
            .get(&gid)
            .ok_or(CompingStitchError::GroupNotFound(gid))?;
        if group.phase_lock_mode == PhaseLockMode::Independent {
            return Ok((vec![anchor_track_id], BTreeSet::new()));
        }

        let mut targets = Vec::new();
        let mut skipped = BTreeSet::new();
        for &tid in &group.member_tracks {
            let member = self
                .tracks
                .get(&tid)
                .ok_or(CompingStitchError::TrackNotFound(tid))?;
            if member.is_protected() {
                if group.phase_lock_mode == PhaseLockMode::PhaseLockedGroup {
                    return Err(CompingStitchError::TrackProtected(tid));
                }
                skipped.insert(tid);
            } else {
                targets.push(tid);
            }
        }
        Ok((targets, skipped))
    }

    fn apply_quick_swipe_single_track(
        &mut self,
        track_id: TrackId,
        take_id: TakeLaneId,
        range: SwipeRange,
    ) -> Result<(), CompingStitchError> {
        let new_slice_id = self.alloc_slice_id();
        let (existing_slices, take_start) = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(CompingStitchError::TrackNotFound(track_id))?;
            let lane = track
                .take_lanes
                .get(&take_id)
                .ok_or(CompingStitchError::TakeLaneNotFound { track_id, take_id })?;
            let alt =
                track
                    .active_alternative()
                    .ok_or(CompingStitchError::AlternativeNotFound {
                        track_id,
                        alternative_id: track.active_alternative_id,
                    })?;
            (alt.slices.clone(), lane.bounds.timeline_start_sample)
        };

        let mut updated = Vec::new();
        for slice in existing_slices {
            if slice.end_sample <= range.start_sample || slice.start_sample >= range.end_sample {
                updated.push(slice);
            } else if slice.start_sample < range.start_sample && slice.end_sample > range.end_sample
            {
                let left_len = range.start_sample - slice.start_sample;
                let right_len = slice.end_sample - range.end_sample;
                if left_len >= self.config.min_slice_samples {
                    updated.push(CompSlice {
                        slice_id: slice.slice_id,
                        take_id: slice.take_id,
                        start_sample: slice.start_sample,
                        end_sample: range.start_sample,
                        source_offset_samples: slice.source_offset_samples,
                    });
                }
                if right_len >= self.config.min_slice_samples {
                    let right_id = self.alloc_slice_id();
                    let delta = range.end_sample - slice.start_sample;
                    updated.push(CompSlice {
                        slice_id: right_id,
                        take_id: slice.take_id,
                        start_sample: range.end_sample,
                        end_sample: slice.end_sample,
                        source_offset_samples: slice.source_offset_samples.saturating_add(delta),
                    });
                }
            } else if slice.start_sample < range.start_sample {
                let left_len = range.start_sample - slice.start_sample;
                if left_len >= self.config.min_slice_samples {
                    updated.push(CompSlice {
                        slice_id: slice.slice_id,
                        take_id: slice.take_id,
                        start_sample: slice.start_sample,
                        end_sample: range.start_sample,
                        source_offset_samples: slice.source_offset_samples,
                    });
                }
            } else if slice.end_sample > range.end_sample {
                let right_len = slice.end_sample - range.end_sample;
                if right_len >= self.config.min_slice_samples {
                    let delta = range.end_sample - slice.start_sample;
                    updated.push(CompSlice {
                        slice_id: slice.slice_id,
                        take_id: slice.take_id,
                        start_sample: range.end_sample,
                        end_sample: slice.end_sample,
                        source_offset_samples: slice.source_offset_samples.saturating_add(delta),
                    });
                }
            }
        }

        updated.push(CompSlice {
            slice_id: new_slice_id,
            take_id,
            start_sample: range.start_sample,
            end_sample: range.end_sample,
            source_offset_samples: range.start_sample.saturating_sub(take_start),
        });
        updated.sort_by_key(|s| (s.start_sample, s.end_sample, s.slice_id));

        let final_slices = if self.config.auto_merge_contiguous_same_take {
            merge_contiguous_slices(updated)
        } else {
            updated
        };

        if let Some(track) = self.tracks.get_mut(&track_id) {
            if let Some(alt) = track.active_alternative_mut() {
                alt.slices = final_slices;
            }
        }
        self.recompute_track_seams(track_id)
    }

    fn slide_boundary_single_track(
        &mut self,
        track_id: TrackId,
        seam_id: SeamId,
        old_boundary: u64,
        new_boundary: u64,
    ) -> Result<(), CompingStitchError> {
        let min_len = self.config.min_slice_samples;
        let enforce_handles = self.config.enforce_handle_bounds;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        let alt_id = track.active_alternative_id;
        let (left_idx, right_idx, min_bound, max_bound) = {
            let alt =
                track
                    .alternatives
                    .get(&alt_id)
                    .ok_or(CompingStitchError::AlternativeNotFound {
                        track_id,
                        alternative_id: alt_id,
                    })?;
            let mut found = None;
            for idx in 0..alt.slices.len().saturating_sub(1) {
                let l = &alt.slices[idx];
                let r = &alt.slices[idx + 1];
                if l.end_sample == old_boundary && r.start_sample == old_boundary {
                    found = Some((idx, idx + 1));
                    break;
                }
            }
            let (li, ri) = found.ok_or(CompingStitchError::SeamNotFound { track_id, seam_id })?;
            let l = &alt.slices[li];
            let r = &alt.slices[ri];
            let mut min_b = l.start_sample.saturating_add(min_len);
            let mut max_b = r.end_sample.saturating_sub(min_len);

            if enforce_handles {
                if let Some(left_lane) = track.take_lanes.get(&l.take_id) {
                    let left_limit = left_lane
                        .bounds
                        .timeline_end_sample
                        .saturating_add(left_lane.bounds.post_handle_samples);
                    if left_limit < max_b {
                        max_b = left_limit;
                    }
                }
                if let Some(right_lane) = track.take_lanes.get(&r.take_id) {
                    let right_limit = right_lane
                        .bounds
                        .timeline_start_sample
                        .saturating_sub(right_lane.bounds.pre_handle_samples);
                    if right_limit > min_b {
                        min_b = right_limit;
                    }
                }
            }
            (li, ri, min_b, max_b)
        };

        if min_bound > max_bound || new_boundary < min_bound || new_boundary > max_bound {
            return Err(CompingStitchError::SeamSlideOutOfRange {
                seam_id,
                target_sample: new_boundary,
                min_sample: min_bound,
                max_sample: max_bound,
            });
        }

        if let Some(alt) = track.alternatives.get_mut(&alt_id) {
            let right_take_start = track
                .take_lanes
                .get(&alt.slices[right_idx].take_id)
                .map(|l| l.bounds.timeline_start_sample)
                .unwrap_or(0);
            alt.slices[left_idx].end_sample = new_boundary;
            alt.slices[right_idx].start_sample = new_boundary;
            alt.slices[right_idx].source_offset_samples =
                new_boundary.saturating_sub(right_take_start);
            if let Some(override_policy) = alt.seam_overrides.remove(&old_boundary) {
                alt.seam_overrides.insert(new_boundary, override_policy);
            }
        }
        self.recompute_track_seams(track_id)
    }

    fn split_at_sample_single_track(
        &mut self,
        track_id: TrackId,
        split_sample: u64,
    ) -> Result<(), CompingStitchError> {
        let right_slice_id = self.alloc_slice_id();
        let min_len = self.config.min_slice_samples;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        let active_alt_id = track.active_alternative_id;
        let alt =
            track
                .active_alternative_mut()
                .ok_or(CompingStitchError::AlternativeNotFound {
                    track_id,
                    alternative_id: active_alt_id,
                })?;
        let pos = alt
            .slices
            .iter()
            .position(|s| split_sample > s.start_sample && split_sample < s.end_sample);
        let Some(idx) = pos else {
            return Ok(());
        };
        let orig = alt.slices[idx].clone();
        let left_len = split_sample.saturating_sub(orig.start_sample);
        let right_len = orig.end_sample.saturating_sub(split_sample);
        if left_len < min_len || right_len < min_len {
            return Err(CompingStitchError::SwipeBelowMinLength {
                length_samples: left_len.min(right_len),
                min_samples: min_len,
            });
        }
        alt.slices[idx].end_sample = split_sample;
        let right = CompSlice {
            slice_id: right_slice_id,
            take_id: orig.take_id,
            start_sample: split_sample,
            end_sample: orig.end_sample,
            source_offset_samples: orig.source_offset_samples.saturating_add(left_len),
        };
        alt.slices.insert(idx + 1, right);
        self.recompute_track_seams(track_id)
    }

    fn trim_edge_single_track(
        &mut self,
        track_id: TrackId,
        edge: SliceEdge,
        anchor_edge_sample: u64,
        new_sample: u64,
    ) -> Result<(), CompingStitchError> {
        let min_len = self.config.min_slice_samples;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CompingStitchError::TrackNotFound(track_id))?;
        let alt_id = track.active_alternative_id;
        let idx =
            {
                let alt = track.alternatives.get(&alt_id).ok_or(
                    CompingStitchError::AlternativeNotFound {
                        track_id,
                        alternative_id: alt_id,
                    },
                )?;
                let found = alt.slices.iter().position(|s| match edge {
                    SliceEdge::Left => s.start_sample == anchor_edge_sample,
                    SliceEdge::Right => s.end_sample == anchor_edge_sample,
                });
                match found {
                    Some(i) => i,
                    None => return Ok(()),
                }
            };

        let slice =
            {
                let alt = track.alternatives.get(&alt_id).ok_or(
                    CompingStitchError::AlternativeNotFound {
                        track_id,
                        alternative_id: alt_id,
                    },
                )?;
                alt.slices[idx].clone()
            };
        let lane =
            track
                .take_lanes
                .get(&slice.take_id)
                .ok_or(CompingStitchError::TakeLaneNotFound {
                    track_id,
                    take_id: slice.take_id,
                })?;

        let (new_start, new_end) = match edge {
            SliceEdge::Left => (new_sample, slice.end_sample),
            SliceEdge::Right => (slice.start_sample, new_sample),
        };
        if new_start >= new_end {
            return Err(CompingStitchError::InvalidSwipeRange {
                start_sample: new_start,
                end_sample: new_end,
            });
        }
        if new_end - new_start < min_len {
            return Err(CompingStitchError::SwipeBelowMinLength {
                length_samples: new_end - new_start,
                min_samples: min_len,
            });
        }
        if !lane.bounds.contains_timeline_range(new_start, new_end) {
            return Err(CompingStitchError::SwipeOutOfTakeBounds {
                track_id,
                take_id: slice.take_id,
                start_sample: new_start,
                end_sample: new_end,
            });
        }
        let take_start = lane.bounds.timeline_start_sample;

        if let Some(alt) = track.alternatives.get_mut(&alt_id) {
            if idx > 0 && new_start < alt.slices[idx - 1].end_sample {
                return Err(CompingStitchError::InvalidSwipeRange {
                    start_sample: new_start,
                    end_sample: alt.slices[idx - 1].end_sample,
                });
            }
            if idx + 1 < alt.slices.len() && new_end > alt.slices[idx + 1].start_sample {
                return Err(CompingStitchError::InvalidSwipeRange {
                    start_sample: alt.slices[idx + 1].start_sample,
                    end_sample: new_end,
                });
            }
            alt.slices[idx].start_sample = new_start;
            alt.slices[idx].end_sample = new_end;
            alt.slices[idx].source_offset_samples = new_start.saturating_sub(take_start);
        }
        self.recompute_track_seams(track_id)
    }

    fn recompute_track_seams(&mut self, track_id: TrackId) -> Result<(), CompingStitchError> {
        let (slices, overrides, lanes) = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(CompingStitchError::TrackNotFound(track_id))?;
            let alt =
                track
                    .active_alternative()
                    .ok_or(CompingStitchError::AlternativeNotFound {
                        track_id,
                        alternative_id: track.active_alternative_id,
                    })?;
            (
                alt.slices.clone(),
                alt.seam_overrides.clone(),
                track.take_lanes.clone(),
            )
        };

        let mut seams: Vec<CrossfadeSeam> = Vec::new();
        for pair in slices.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            if left.end_sample != right.start_sample || left.take_id == right.take_id {
                continue;
            }
            let boundary = left.end_sample;
            let policy = overrides
                .get(&boundary)
                .copied()
                .unwrap_or(self.config.default_policy);
            policy.validate()?;

            let requested = self.config.ms_to_samples(policy.duration_ms).max(2);
            let left_half = ((left.length_samples() as f64) * MAX_SLICE_HALF_RATIO).floor() as u64;
            let right_half =
                ((right.length_samples() as f64) * MAX_SLICE_HALF_RATIO).floor() as u64;
            let slice_half_cap = left_half.min(right_half).max(1);

            let mut effective = requested;
            let mut clamped_by_slice_half = false;
            if effective > slice_half_cap {
                effective = slice_half_cap;
                clamped_by_slice_half = true;
            }

            let left_lane = lanes.get(&left.take_id);
            let right_lane = lanes.get(&right.take_id);

            let mut snapped_boundary = boundary;
            let mut zero_cross_snapped = false;
            if policy.zero_cross_snap {
                let radius = self.config.ms_to_samples(policy.zero_cross_radius_ms);
                if radius > 0 {
                    if let (Some(ll), Some(rl)) = (left_lane, right_lane) {
                        if let Some(best) = find_best_zero_crossing(
                            ll,
                            rl,
                            boundary,
                            radius,
                            left.start_sample.saturating_add(1),
                            right.end_sample.saturating_sub(1),
                        ) {
                            snapped_boundary = best;
                            zero_cross_snapped = true;
                        }
                    }
                }
            }

            let bias = policy.effective_bias();
            let pre_ratio = (1.0 - bias) * 0.5;
            let mut pre_samples = ((effective as f64) * pre_ratio).round() as u64;
            let mut post_samples = effective.saturating_sub(pre_samples);

            let mut clamped_by_handle = false;
            if self.config.enforce_handle_bounds {
                if let Some(rl) = right_lane {
                    let avail_pre = rl.bounds.available_pre_margin_at(snapped_boundary);
                    if pre_samples > avail_pre {
                        pre_samples = avail_pre;
                        clamped_by_handle = true;
                    }
                }
                if let Some(ll) = left_lane {
                    let avail_post = ll.bounds.available_post_margin_at(snapped_boundary);
                    if post_samples > avail_post {
                        post_samples = avail_post;
                        clamped_by_handle = true;
                    }
                }
            }

            let max_left_span = snapped_boundary.saturating_sub(left.start_sample);
            let max_right_span = right.end_sample.saturating_sub(snapped_boundary);
            if pre_samples > max_left_span {
                pre_samples = max_left_span;
                clamped_by_slice_half = true;
            }
            if post_samples > max_right_span {
                post_samples = max_right_span;
                clamped_by_slice_half = true;
            }

            let mut fade_start = snapped_boundary.saturating_sub(pre_samples);
            let mut fade_end = snapped_boundary.saturating_add(post_samples);
            if fade_start == fade_end {
                if fade_end < right.end_sample {
                    fade_end = fade_end.saturating_add(1);
                } else if fade_start > left.start_sample {
                    fade_start = fade_start.saturating_sub(1);
                }
            }

            let mut clamped_by_neighbor_seam = false;
            if let Some(prev) = seams.last_mut() {
                if prev.fade_end_sample > fade_start {
                    let mid = prev.fade_end_sample.min(fade_start)
                        + (prev.fade_end_sample.max(fade_start)
                            - prev.fade_end_sample.min(fade_start))
                            / 2;
                    if mid > prev.fade_start_sample && mid < fade_end {
                        prev.fade_end_sample = mid;
                        prev.effective_duration_samples = prev.length_samples();
                        prev.clamped_by_neighbor_seam = true;
                        fade_start = mid;
                        clamped_by_neighbor_seam = true;
                    }
                }
            }

            let seam_id = self.alloc_seam_id();
            seams.push(CrossfadeSeam {
                seam_id,
                left_slice_id: left.slice_id,
                right_slice_id: right.slice_id,
                left_take_id: left.take_id,
                right_take_id: right.take_id,
                boundary_sample: boundary,
                snapped_boundary_sample: snapped_boundary,
                fade_start_sample: fade_start,
                fade_end_sample: fade_end,
                requested_duration_samples: requested,
                effective_duration_samples: fade_end.saturating_sub(fade_start),
                policy,
                clamped_by_slice_half,
                clamped_by_handle,
                clamped_by_neighbor_seam,
                zero_cross_snapped,
            });
        }

        if let Some(track) = self.tracks.get_mut(&track_id) {
            if let Some(alt) = track.active_alternative_mut() {
                alt.seams = seams;
            }
        }
        Ok(())
    }

    fn alloc_slice_id(&mut self) -> SwipeSliceId {
        let id = SwipeSliceId(self.next_slice_id);
        self.next_slice_id = self.next_slice_id.saturating_add(1);
        id
    }

    fn alloc_seam_id(&mut self) -> SeamId {
        let id = SeamId(self.next_seam_id);
        self.next_seam_id = self.next_seam_id.saturating_add(1);
        id
    }

    fn capture_snapshot(&self) -> EngineSnapshot {
        EngineSnapshot {
            tracks: self.tracks.clone(),
            groups: self.groups.clone(),
            next_slice_id: self.next_slice_id,
            next_seam_id: self.next_seam_id,
            next_alternative_id: self.next_alternative_id,
        }
    }

    fn restore_snapshot(&mut self, snap: EngineSnapshot) {
        self.tracks = snap.tracks;
        self.groups = snap.groups;
        self.next_slice_id = snap.next_slice_id;
        self.next_seam_id = snap.next_seam_id;
        self.next_alternative_id = snap.next_alternative_id;
    }

    fn commit_transaction(
        &mut self,
        label_zh: String,
        before: EngineSnapshot,
        before_fingerprint: u64,
        affected_tracks: BTreeSet<TrackId>,
        skipped_protected_tracks: BTreeSet<TrackId>,
    ) -> StitchTransactionRecord {
        let tx_id = self.next_tx_id;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        let after = self.capture_snapshot();
        let after_fingerprint = self.state_fingerprint();
        let record = StitchTransactionRecord {
            tx_id,
            label_zh,
            before_fingerprint,
            after_fingerprint,
            affected_tracks,
            skipped_protected_tracks,
        };
        if self.undo_stack.len() >= self.config.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(UndoEntry {
            record: record.clone(),
            before,
            after,
        });
        self.redo_stack.clear();
        record
    }
}

pub fn evaluate_crossfade_gains(
    curve: CrossfadeCurveKind,
    progress: f64,
    shape_tension: f64,
) -> Result<(f64, f64), CompingStitchError> {
    if !progress.is_finite() || !shape_tension.is_finite() {
        return Err(CompingStitchError::NonFiniteParameter);
    }
    if !(0.0..=1.0).contains(&progress) {
        return Err(CompingStitchError::CrossfadeGainInputOutOfRange { progress });
    }
    if !(0.25..=4.0).contains(&shape_tension) {
        return Err(CompingStitchError::ShapeTensionOutOfRange {
            tension: shape_tension,
        });
    }
    let gains = match curve {
        CrossfadeCurveKind::EqualPower => {
            let angle = progress * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeCurveKind::Linear => (1.0 - progress, progress),
        CrossfadeCurveKind::SCurve => {
            let s = 0.5 - 0.5 * (core::f64::consts::PI * progress).cos();
            (1.0 - s, s)
        }
        CrossfadeCurveKind::Logarithmic => {
            let curved = progress.powf(shape_tension);
            let inv = (1.0 - progress).powf(shape_tension);
            let norm = (curved * curved + inv * inv).sqrt();
            if norm <= 1e-12 {
                (0.0, 0.0)
            } else {
                (inv / norm, curved / norm)
            }
        }
    };
    Ok(gains)
}

pub fn find_best_zero_crossing(
    left_lane: &TakeLane,
    right_lane: &TakeLane,
    target_sample: u64,
    radius_samples: u64,
    min_sample: u64,
    max_sample: u64,
) -> Option<u64> {
    if left_lane.waveform_mono.is_empty() && right_lane.waveform_mono.is_empty() {
        return None;
    }
    let search_start = target_sample.saturating_sub(radius_samples).max(min_sample);
    let search_end = target_sample.saturating_add(radius_samples).min(max_sample);
    if search_start >= search_end {
        return None;
    }

    let mut best_sample: Option<u64> = None;
    let mut best_score = f64::INFINITY;

    for pos in search_start..=search_end {
        if pos == 0 {
            continue;
        }
        let l_prev = left_lane.sample_at_timeline(pos - 1);
        let l_curr = left_lane.sample_at_timeline(pos);
        let r_prev = right_lane.sample_at_timeline(pos - 1);
        let r_curr = right_lane.sample_at_timeline(pos);

        let left_cross = (l_prev <= 0.0 && l_curr >= 0.0) || (l_prev >= 0.0 && l_curr <= 0.0);
        let right_cross = (r_prev <= 0.0 && r_curr >= 0.0) || (r_prev >= 0.0 && r_curr <= 0.0);
        if !left_cross && !right_cross {
            continue;
        }

        let dist = pos.abs_diff(target_sample) as f64;
        let amp_penalty = (l_curr.abs() + r_curr.abs()) * 100.0;
        let slope_l = l_curr - l_prev;
        let slope_r = r_curr - r_prev;
        let same_dir_bonus = if slope_l * slope_r >= 0.0 { 0.0 } else { 25.0 };
        let both_bonus = if left_cross && right_cross { 0.0 } else { 10.0 };
        let score = dist + amp_penalty + same_dir_bonus + both_bonus;

        if score < best_score {
            best_score = score;
            best_sample = Some(pos);
        }
    }
    best_sample
}

fn merge_contiguous_slices(slices: Vec<CompSlice>) -> Vec<CompSlice> {
    let mut merged: Vec<CompSlice> = Vec::with_capacity(slices.len());
    for slice in slices {
        if let Some(last) = merged.last_mut() {
            let expected_offset = last
                .source_offset_samples
                .saturating_add(last.length_samples());
            if last.take_id == slice.take_id
                && last.end_sample == slice.start_sample
                && expected_offset == slice.source_offset_samples
            {
                last.end_sample = slice.end_sample;
                continue;
            }
        }
        merged.push(slice);
    }
    merged
}

fn compute_plan_fingerprint(
    track_id: TrackId,
    alternative_id: CompAlternativeId,
    sample_rate_hz: u32,
    slices: &[CompSlice],
    seams: &[CrossfadeSeam],
) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    fnv_u64(&mut h, track_id.0);
    fnv_u32(&mut h, alternative_id.0);
    fnv_u32(&mut h, sample_rate_hz);
    fnv_u64(&mut h, slices.len() as u64);
    for s in slices {
        fnv_u64(&mut h, s.slice_id.0);
        fnv_u64(&mut h, s.take_id.0);
        fnv_u64(&mut h, s.start_sample);
        fnv_u64(&mut h, s.end_sample);
    }
    fnv_u64(&mut h, seams.len() as u64);
    for seam in seams {
        fnv_u64(&mut h, seam.seam_id.0);
        fnv_u64(&mut h, seam.fade_start_sample);
        fnv_u64(&mut h, seam.fade_end_sample);
        fnv_u64(&mut h, seam.snapped_boundary_sample);
    }
    h
}

fn curve_tag(curve: CrossfadeCurveKind) -> u8 {
    match curve {
        CrossfadeCurveKind::EqualPower => 1,
        CrossfadeCurveKind::Linear => 2,
        CrossfadeCurveKind::SCurve => 3,
        CrossfadeCurveKind::Logarithmic => 4,
    }
}

fn alignment_tag(alignment: SeamAlignmentMode) -> u8 {
    match alignment {
        SeamAlignmentMode::Centered => 1,
        SeamAlignmentMode::PreBoundary => 2,
        SeamAlignmentMode::PostBoundary => 3,
        SeamAlignmentMode::CustomBias => 4,
    }
}

fn fnv_u8(h: &mut u64, v: u8) {
    *h ^= u64::from(v);
    *h = h.wrapping_mul(FNV1A_PRIME);
}

fn fnv_u32(h: &mut u64, v: u32) {
    for b in v.to_le_bytes() {
        fnv_u8(h, b);
    }
}

fn fnv_u64(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        fnv_u8(h, b);
    }
}

#[cfg(test)]
mod tests;

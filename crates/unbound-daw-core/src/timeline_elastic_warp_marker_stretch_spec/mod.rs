use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_BPS: u16 = 10_000;
const RATIO_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub enum ElasticWarpError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptySourceClip,
    InsufficientMarkers {
        count: usize,
    },
    DuplicateMarkerId {
        marker_id: MarkerId,
    },
    DuplicateSourceFrame {
        source_frame: u64,
    },
    DuplicateTimelineFrame {
        timeline_frame: u64,
    },
    MarkerSourceOutOfBounds {
        marker_id: MarkerId,
        source_frame: u64,
        source_total_frames: u64,
    },
    NonMonotonicTimelineOrder {
        prev_marker_id: MarkerId,
        next_marker_id: MarkerId,
        prev_timeline_frame: u64,
        next_timeline_frame: u64,
    },
    MinimumGapViolated {
        axis: String,
        gap_frames: u64,
        min_gap_frames: u64,
    },
    MarkerNotFound {
        marker_id: MarkerId,
    },
    MarkerLocked {
        marker_id: MarkerId,
    },
    BoundaryMarkerProtected {
        marker_id: MarkerId,
    },
    InvalidStretchRatioLimits {
        reason: String,
    },
    StretchRatioOutOfHardLimits {
        segment_index: usize,
        raw_ratio: f64,
        hard_min: f64,
        hard_max: f64,
    },
    CoordinateOutOfRange {
        axis: String,
        value: f64,
        min_value: f64,
        max_value: f64,
    },
    NonFiniteParameter {
        field: String,
    },
    InvalidAlgorithmConfig {
        reason: String,
    },
    InvalidTransientPolicy {
        reason: String,
    },
    InvalidGridSpec {
        reason: String,
    },
    InvalidQuantizePolicy {
        reason: String,
    },
    DuplicateTrackInGroup {
        track_id: TrackId,
    },
    TrackNotFoundInGroup {
        track_id: TrackId,
    },
    EmptyPhaseLockedGroup {
        group_id: GroupId,
    },
    TrackSourceRangeTooShort {
        track_id: TrackId,
        required_frames: u64,
        available_frames: u64,
    },
    TimelineUnderflow {
        marker_id: MarkerId,
        shift_frames: i64,
    },
}

impl fmt::Display for ElasticWarpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率 {} Hz 超出允许范围（{}..={} Hz）",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::EmptySourceClip => write!(f, "源音频片段长度必须大于 0 采样帧"),
            Self::InsufficientMarkers { count } => {
                write!(
                    f,
                    "锚点数量不足：当前仅 {} 个，至少需要 2 个起止锚点",
                    count
                )
            }
            Self::DuplicateMarkerId { marker_id } => {
                write!(f, "存在重复的锚点编号：{}", marker_id.0)
            }
            Self::DuplicateSourceFrame { source_frame } => {
                write!(f, "源采样帧位置 {} 存在重复锚点", source_frame)
            }
            Self::DuplicateTimelineFrame { timeline_frame } => {
                write!(f, "目标时间轴帧位置 {} 存在重复或重叠锚点", timeline_frame)
            }
            Self::MarkerSourceOutOfBounds {
                marker_id,
                source_frame,
                source_total_frames,
            } => write!(
                f,
                "锚点 {} 的源采样位置 {} 超出片段总长度 {}",
                marker_id.0, source_frame, source_total_frames
            ),
            Self::NonMonotonicTimelineOrder {
                prev_marker_id,
                next_marker_id,
                prev_timeline_frame,
                next_timeline_frame,
            } => write!(
                f,
                "锚点 {}（时间轴 {}）与锚点 {}（时间轴 {}）发生穿越或非严格单调递增",
                prev_marker_id.0, prev_timeline_frame, next_marker_id.0, next_timeline_frame
            ),
            Self::MinimumGapViolated {
                axis,
                gap_frames,
                min_gap_frames,
            } => write!(
                f,
                "{}相邻锚点间距 {} 帧小于最小安全间距 {} 帧",
                axis, gap_frames, min_gap_frames
            ),
            Self::MarkerNotFound { marker_id } => {
                write!(f, "未找到指定锚点：{}", marker_id.0)
            }
            Self::MarkerLocked { marker_id } => {
                write!(f, "锚点 {} 已锁定，禁止拖动或删除", marker_id.0)
            }
            Self::BoundaryMarkerProtected { marker_id } => {
                write!(f, "起止边界锚点 {} 受保护，禁止删除", marker_id.0)
            }
            Self::InvalidStretchRatioLimits { reason } => {
                write!(f, "拉伸比上下限配置无效：{}", reason)
            }
            Self::StretchRatioOutOfHardLimits {
                segment_index,
                raw_ratio,
                hard_min,
                hard_max,
            } => write!(
                f,
                "第 {} 区间原始拉伸比 {:.4} 超出硬限制范围 [{:.4}, {:.4}]",
                segment_index, raw_ratio, hard_min, hard_max
            ),
            Self::CoordinateOutOfRange {
                axis,
                value,
                min_value,
                max_value,
            } => write!(
                f,
                "{}坐标 {:.3} 超出有效映射区间 [{:.3}, {:.3}]",
                axis, value, min_value, max_value
            ),
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 {} 必须为有限实数", field)
            }
            Self::InvalidAlgorithmConfig { reason } => {
                write!(f, "弹性音频算法配置无效：{}", reason)
            }
            Self::InvalidTransientPolicy { reason } => {
                write!(f, "瞬态保护策略配置无效：{}", reason)
            }
            Self::InvalidGridSpec { reason } => {
                write!(f, "量化网格参数无效：{}", reason)
            }
            Self::InvalidQuantizePolicy { reason } => {
                write!(f, "量化对齐策略无效：{}", reason)
            }
            Self::DuplicateTrackInGroup { track_id } => {
                write!(f, "多轨相位锁定组中已存在轨道 {}", track_id.0)
            }
            Self::TrackNotFoundInGroup { track_id } => {
                write!(f, "多轨相位锁定组中未找到轨道 {}", track_id.0)
            }
            Self::EmptyPhaseLockedGroup { group_id } => {
                write!(f, "相位锁定组 {} 不包含任何成员轨道", group_id.0)
            }
            Self::TrackSourceRangeTooShort {
                track_id,
                required_frames,
                available_frames,
            } => write!(
                f,
                "轨道 {} 源素材可用帧数 {} 不足以覆盖主锚点表所需跨度 {}",
                track_id.0, available_frames, required_frames
            ),
            Self::TimelineUnderflow {
                marker_id,
                shift_frames,
            } => write!(
                f,
                "锚点 {} 应用位移 {} 帧后时间轴坐标下溢小于 0",
                marker_id.0, shift_frames
            ),
        }
    }
}

impl std::error::Error for ElasticWarpError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerOrigin {
    ClipStart,
    ClipEnd,
    UserManual,
    TransientAuto,
    QuantizeAligned,
    PhaseGroupMaster,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpMarker {
    pub id: MarkerId,
    pub source_frame: u64,
    pub timeline_frame: u64,
    pub origin: MarkerOrigin,
    pub locked: bool,
    pub transient_strength_bps: u16,
    pub label: String,
}

impl WarpMarker {
    pub fn new(
        id: MarkerId,
        source_frame: u64,
        timeline_frame: u64,
        origin: MarkerOrigin,
        locked: bool,
        transient_strength_bps: u16,
        label: impl Into<String>,
    ) -> Self {
        Self {
            id,
            source_frame,
            timeline_frame,
            origin,
            locked,
            transient_strength_bps: transient_strength_bps.min(MAX_BPS),
            label: label.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StretchSeverity {
    Normal,
    WarningCompression,
    WarningExpansion,
    HardClampedCompression,
    HardClampedExpansion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatioClampMode {
    RejectOnHardLimit,
    ClampTimelineAndWarn,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchRatioLimits {
    pub hard_min_ratio: f64,
    pub warn_min_ratio: f64,
    pub warn_max_ratio: f64,
    pub hard_max_ratio: f64,
}

impl Default for StretchRatioLimits {
    fn default() -> Self {
        Self {
            hard_min_ratio: 0.25,
            warn_min_ratio: 0.50,
            warn_max_ratio: 2.00,
            hard_max_ratio: 4.00,
        }
    }
}

impl StretchRatioLimits {
    pub fn new(
        hard_min_ratio: f64,
        warn_min_ratio: f64,
        warn_max_ratio: f64,
        hard_max_ratio: f64,
    ) -> Result<Self, ElasticWarpError> {
        let limits = Self {
            hard_min_ratio,
            warn_min_ratio,
            warn_max_ratio,
            hard_max_ratio,
        };
        limits.validate()?;
        Ok(limits)
    }

    pub fn validate(&self) -> Result<(), ElasticWarpError> {
        if !self.hard_min_ratio.is_finite()
            || !self.warn_min_ratio.is_finite()
            || !self.warn_max_ratio.is_finite()
            || !self.hard_max_ratio.is_finite()
        {
            return Err(ElasticWarpError::NonFiniteParameter {
                field: String::from("stretch_ratio_limits"),
            });
        }
        if self.hard_min_ratio <= 0.0 {
            return Err(ElasticWarpError::InvalidStretchRatioLimits {
                reason: String::from("硬下限拉伸比必须大于 0"),
            });
        }
        if self.hard_min_ratio > self.warn_min_ratio
            || self.warn_min_ratio > 1.0
            || 1.0 > self.warn_max_ratio
            || self.warn_max_ratio > self.hard_max_ratio
        {
            return Err(ElasticWarpError::InvalidStretchRatioLimits {
                reason: String::from(
                    "必须满足 0 < 硬下限 <= 告警下限 <= 1.0 <= 告警上限 <= 硬上限",
                ),
            });
        }
        Ok(())
    }

    pub fn classify_and_clamp(&self, raw_ratio: f64) -> Result<RatioEvaluation, ElasticWarpError> {
        self.validate()?;
        if !raw_ratio.is_finite() || raw_ratio <= 0.0 {
            return Err(ElasticWarpError::NonFiniteParameter {
                field: String::from("raw_ratio"),
            });
        }
        if raw_ratio < self.hard_min_ratio - RATIO_EPSILON {
            Ok(RatioEvaluation {
                raw_ratio,
                effective_ratio: self.hard_min_ratio,
                clamped: true,
                severity: StretchSeverity::HardClampedCompression,
                description: format!(
                    "压缩比 {:.4} 低于硬下限 {:.4}，已钳位至硬下限",
                    raw_ratio, self.hard_min_ratio
                ),
            })
        } else if raw_ratio > self.hard_max_ratio + RATIO_EPSILON {
            Ok(RatioEvaluation {
                raw_ratio,
                effective_ratio: self.hard_max_ratio,
                clamped: true,
                severity: StretchSeverity::HardClampedExpansion,
                description: format!(
                    "拉伸比 {:.4} 高于硬上限 {:.4}，已钳位至硬上限",
                    raw_ratio, self.hard_max_ratio
                ),
            })
        } else if raw_ratio < self.warn_min_ratio - RATIO_EPSILON {
            Ok(RatioEvaluation {
                raw_ratio,
                effective_ratio: raw_ratio,
                clamped: false,
                severity: StretchSeverity::WarningCompression,
                description: format!(
                    "压缩比 {:.4} 低于告警下限 {:.4}，可能产生高频挤压伪影",
                    raw_ratio, self.warn_min_ratio
                ),
            })
        } else if raw_ratio > self.warn_max_ratio + RATIO_EPSILON {
            Ok(RatioEvaluation {
                raw_ratio,
                effective_ratio: raw_ratio,
                clamped: false,
                severity: StretchSeverity::WarningExpansion,
                description: format!(
                    "拉伸比 {:.4} 高于告警上限 {:.4}，可能产生相位涂抹或颗粒感",
                    raw_ratio, self.warn_max_ratio
                ),
            })
        } else {
            Ok(RatioEvaluation {
                raw_ratio,
                effective_ratio: raw_ratio,
                clamped: false,
                severity: StretchSeverity::Normal,
                description: format!("拉伸比 {:.4} 处于正常质量区间", raw_ratio),
            })
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RatioEvaluation {
    pub raw_ratio: f64,
    pub effective_ratio: f64,
    pub clamped: bool,
    pub severity: StretchSeverity,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ElasticAlgorithmKind {
    Polyphonic,
    Rhythmic,
    Monophonic,
    Varispeed,
    XFormOffline,
}

impl ElasticAlgorithmKind {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Polyphonic => "复音相位声码器（Polyphonic）",
            Self::Rhythmic => "打击乐瞬态切片（Rhythmic）",
            Self::Monophonic => "单音基频同步（Monophonic）",
            Self::Varispeed => "变速变调重采样（Varispeed）",
            Self::XFormOffline => "高精度离线渲染（X-Form）",
        }
    }

    pub fn supports_formant_preservation(self) -> bool {
        !matches!(self, Self::Varispeed)
    }

    pub fn is_offline_only(self) -> bool {
        matches!(self, Self::XFormOffline)
    }

    pub fn recommended_ratio_limits(self) -> StretchRatioLimits {
        match self {
            Self::Polyphonic => StretchRatioLimits {
                hard_min_ratio: 0.25,
                warn_min_ratio: 0.50,
                warn_max_ratio: 2.00,
                hard_max_ratio: 4.00,
            },
            Self::Rhythmic => StretchRatioLimits {
                hard_min_ratio: 0.30,
                warn_min_ratio: 0.60,
                warn_max_ratio: 1.80,
                hard_max_ratio: 3.50,
            },
            Self::Monophonic => StretchRatioLimits {
                hard_min_ratio: 0.35,
                warn_min_ratio: 0.65,
                warn_max_ratio: 1.75,
                hard_max_ratio: 3.00,
            },
            Self::Varispeed => StretchRatioLimits {
                hard_min_ratio: 0.125,
                warn_min_ratio: 0.50,
                warn_max_ratio: 2.00,
                hard_max_ratio: 8.00,
            },
            Self::XFormOffline => StretchRatioLimits {
                hard_min_ratio: 0.125,
                warn_min_ratio: 0.35,
                warn_max_ratio: 3.00,
                hard_max_ratio: 8.00,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantPreservationConfig {
    pub enabled: bool,
    pub shift_semitones: f64,
    pub tracking_strength_bps: u16,
    pub envelope_order: u8,
}

impl FormantPreservationConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            shift_semitones: 0.0,
            tracking_strength_bps: 0,
            envelope_order: 24,
        }
    }

    pub fn standard_vocal() -> Self {
        Self {
            enabled: true,
            shift_semitones: 0.0,
            tracking_strength_bps: 8_500,
            envelope_order: 32,
        }
    }

    pub fn validate(&self, algorithm: ElasticAlgorithmKind) -> Result<(), ElasticWarpError> {
        if !self.shift_semitones.is_finite() {
            return Err(ElasticWarpError::NonFiniteParameter {
                field: String::from("formant.shift_semitones"),
            });
        }
        if self.shift_semitones < -12.0 || self.shift_semitones > 12.0 {
            return Err(ElasticWarpError::InvalidAlgorithmConfig {
                reason: String::from("共振峰偏移半音必须在 [-12.0, 12.0] 范围内"),
            });
        }
        if self.tracking_strength_bps > MAX_BPS {
            return Err(ElasticWarpError::InvalidAlgorithmConfig {
                reason: String::from("共振峰跟踪强度万分比不得超过 10000"),
            });
        }
        if self.envelope_order < 8 || self.envelope_order > 64 {
            return Err(ElasticWarpError::InvalidAlgorithmConfig {
                reason: String::from("共振峰谱包络阶数必须在 8..=64 范围内"),
            });
        }
        if self.enabled && !algorithm.supports_formant_preservation() {
            return Err(ElasticWarpError::InvalidAlgorithmConfig {
                reason: format!("{}不支持独立共振峰保护", algorithm.display_name_zh()),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElasticAlgorithmProfile {
    pub kind: ElasticAlgorithmKind,
    pub window_size_frames: u32,
    pub hop_size_frames: u32,
    pub decay_rate_bps: u16,
    pub pitch_correction_semitones: f64,
    pub formant: FormantPreservationConfig,
    pub offline_only: bool,
}

impl ElasticAlgorithmProfile {
    pub fn polyphonic() -> Self {
        Self {
            kind: ElasticAlgorithmKind::Polyphonic,
            window_size_frames: 4_096,
            hop_size_frames: 1_024,
            decay_rate_bps: 0,
            pitch_correction_semitones: 0.0,
            formant: FormantPreservationConfig {
                enabled: true,
                shift_semitones: 0.0,
                tracking_strength_bps: 6_000,
                envelope_order: 28,
            },
            offline_only: false,
        }
    }

    pub fn rhythmic() -> Self {
        Self {
            kind: ElasticAlgorithmKind::Rhythmic,
            window_size_frames: 1_024,
            hop_size_frames: 256,
            decay_rate_bps: 4_500,
            pitch_correction_semitones: 0.0,
            formant: FormantPreservationConfig::disabled(),
            offline_only: false,
        }
    }

    pub fn monophonic() -> Self {
        Self {
            kind: ElasticAlgorithmKind::Monophonic,
            window_size_frames: 2_048,
            hop_size_frames: 512,
            decay_rate_bps: 0,
            pitch_correction_semitones: 0.0,
            formant: FormantPreservationConfig::standard_vocal(),
            offline_only: false,
        }
    }

    pub fn varispeed() -> Self {
        Self {
            kind: ElasticAlgorithmKind::Varispeed,
            window_size_frames: 512,
            hop_size_frames: 256,
            decay_rate_bps: 0,
            pitch_correction_semitones: 0.0,
            formant: FormantPreservationConfig::disabled(),
            offline_only: false,
        }
    }

    pub fn xform_offline() -> Self {
        Self {
            kind: ElasticAlgorithmKind::XFormOffline,
            window_size_frames: 8_192,
            hop_size_frames: 1_024,
            decay_rate_bps: 0,
            pitch_correction_semitones: 0.0,
            formant: FormantPreservationConfig {
                enabled: true,
                shift_semitones: 0.0,
                tracking_strength_bps: 9_500,
                envelope_order: 48,
            },
            offline_only: true,
        }
    }

    pub fn from_kind(kind: ElasticAlgorithmKind) -> Self {
        match kind {
            ElasticAlgorithmKind::Polyphonic => Self::polyphonic(),
            ElasticAlgorithmKind::Rhythmic => Self::rhythmic(),
            ElasticAlgorithmKind::Monophonic => Self::monophonic(),
            ElasticAlgorithmKind::Varispeed => Self::varispeed(),
            ElasticAlgorithmKind::XFormOffline => Self::xform_offline(),
        }
    }

    pub fn validate(&self) -> Result<(), ElasticWarpError> {
        if !self.pitch_correction_semitones.is_finite() {
            return Err(ElasticWarpError::NonFiniteParameter {
                field: String::from("pitch_correction_semitones"),
            });
        }
        if self.pitch_correction_semitones < -24.0 || self.pitch_correction_semitones > 24.0 {
            return Err(ElasticWarpError::InvalidAlgorithmConfig {
                reason: String::from("音高修正半音数必须在 [-24.0, 24.0] 范围内"),
            });
        }
        if self.window_size_frames < 256
            || self.window_size_frames > 16_384
            || !self.window_size_frames.is_power_of_two()
        {
            return Err(ElasticWarpError::InvalidAlgorithmConfig {
                reason: String::from("分析窗长必须为 256..=16384 之间的 2 的整数次幂"),
            });
        }
        if self.hop_size_frames == 0
            || self.hop_size_frames > self.window_size_frames / 2
            || self.window_size_frames % self.hop_size_frames != 0
        {
            return Err(ElasticWarpError::InvalidAlgorithmConfig {
                reason: String::from("帧移步长必须整除窗长且不超过窗长的一半"),
            });
        }
        if self.decay_rate_bps > MAX_BPS {
            return Err(ElasticWarpError::InvalidAlgorithmConfig {
                reason: String::from("打击乐尾音衰减率万分比不得超过 10000"),
            });
        }
        if self.kind.is_offline_only() && !self.offline_only {
            return Err(ElasticWarpError::InvalidAlgorithmConfig {
                reason: String::from("X-Form 算法仅允许在离线渲染模式下启用"),
            });
        }
        self.formant.validate(self.kind)?;
        Ok(())
    }

    pub fn overlap_factor(&self) -> f64 {
        self.window_size_frames as f64 / self.hop_size_frames as f64
    }

    pub fn effective_pitch_shift_semitones(
        &self,
        stretch_ratio: f64,
    ) -> Result<f64, ElasticWarpError> {
        self.validate()?;
        if !stretch_ratio.is_finite() || stretch_ratio <= 0.0 {
            return Err(ElasticWarpError::NonFiniteParameter {
                field: String::from("stretch_ratio"),
            });
        }
        if matches!(self.kind, ElasticAlgorithmKind::Varispeed) {
            Ok(-12.0 * stretch_ratio.log2() + self.pitch_correction_semitones)
        } else {
            Ok(self.pitch_correction_semitones)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentRatioAudit {
    pub segment_index: usize,
    pub start_marker_id: MarkerId,
    pub end_marker_id: MarkerId,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub raw_ratio: f64,
    pub effective_ratio: f64,
    pub clamped: bool,
    pub severity: StretchSeverity,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerDragMode {
    AnchorNeighbors,
    RippleFollowing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DragMarkerRequest {
    pub marker_id: MarkerId,
    pub new_timeline_frame: u64,
    pub mode: MarkerDragMode,
    pub clamp_mode: RatioClampMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DragMarkerOutcome {
    pub marker_id: MarkerId,
    pub old_timeline_frame: u64,
    pub applied_timeline_frame: u64,
    pub delta_frames: i64,
    pub shifted_following_count: usize,
    pub clamped_by_ratio_limit: bool,
    pub affected_audits: Vec<SegmentRatioAudit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSpec {
    pub origin_timeline_frame: u64,
    pub grid_interval_frames: u64,
    pub swing_bps: i16,
}

impl GridSpec {
    pub fn validate(&self) -> Result<(), ElasticWarpError> {
        if self.grid_interval_frames == 0 {
            return Err(ElasticWarpError::InvalidGridSpec {
                reason: String::from("网格步长必须大于 0 采样帧"),
            });
        }
        if self.swing_bps < -5_000 || self.swing_bps > 5_000 {
            return Err(ElasticWarpError::InvalidGridSpec {
                reason: String::from("摇摆偏移万分比必须在 [-5000, 5000] 范围内"),
            });
        }
        Ok(())
    }

    pub fn grid_position(&self, index: i64) -> Option<u64> {
        let base = (self.origin_timeline_frame as i128)
            + (index as i128) * (self.grid_interval_frames as i128);
        let is_odd = index.rem_euclid(2) == 1;
        let swing_offset = if is_odd {
            ((self.grid_interval_frames as i128) * (self.swing_bps as i128)) / (MAX_BPS as i128)
        } else {
            0
        };
        let pos = base + swing_offset;
        if pos < 0 || pos > (u64::MAX as i128) {
            None
        } else {
            Some(pos as u64)
        }
    }

    pub fn nearest_grid_frame(&self, timeline_frame: u64) -> Result<u64, ElasticWarpError> {
        self.validate()?;
        let interval = self.grid_interval_frames as i128;
        let rel = (timeline_frame as i128) - (self.origin_timeline_frame as i128);
        let approx_idx = if rel >= 0 {
            (rel / interval) as i64
        } else {
            ((rel - interval + 1) / interval) as i64
        };
        let mut best_frame = self.origin_timeline_frame;
        let mut best_dist = u64::MAX;
        for delta in -2..=2 {
            let candidate_idx = approx_idx.saturating_add(delta);
            if let Some(pos) = self.grid_position(candidate_idx) {
                let dist = timeline_frame.abs_diff(pos);
                if dist < best_dist || (dist == best_dist && pos < best_frame) {
                    best_dist = dist;
                    best_frame = pos;
                }
            }
        }
        Ok(best_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizePolicy {
    pub grid: GridSpec,
    pub strength_bps: u16,
    pub max_capture_frames: Option<u64>,
    pub exclude_within_frames: u64,
    pub preserve_boundary_markers: bool,
    pub skip_locked_markers: bool,
    pub clamp_mode: RatioClampMode,
}

impl QuantizePolicy {
    pub fn validate(&self) -> Result<(), ElasticWarpError> {
        self.grid.validate()?;
        if self.strength_bps > MAX_BPS {
            return Err(ElasticWarpError::InvalidQuantizePolicy {
                reason: String::from("量化强度万分比不得超过 10000"),
            });
        }
        if let Some(max_capture) = self.max_capture_frames
            && max_capture < self.exclude_within_frames
        {
            return Err(ElasticWarpError::InvalidQuantizePolicy {
                reason: String::from("最大捕获半径不得小于排除窗口半径"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantizeMarkerDelta {
    pub marker_id: MarkerId,
    pub old_timeline_frame: u64,
    pub target_grid_frame: u64,
    pub new_timeline_frame: u64,
    pub moved: bool,
    pub clamped: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeOutcome {
    pub moved_count: usize,
    pub skipped_count: usize,
    pub clamped_count: usize,
    pub deltas: Vec<QuantizeMarkerDelta>,
    pub segment_audits: Vec<SegmentRatioAudit>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpMarkerTable {
    pub clip_id: ClipId,
    pub sample_rate_hz: u32,
    pub source_total_frames: u64,
    pub min_source_gap_frames: u64,
    pub min_timeline_gap_frames: u64,
    pub ratio_limits: StretchRatioLimits,
    markers: BTreeMap<MarkerId, WarpMarker>,
}

impl WarpMarkerTable {
    pub fn new_unity(
        clip_id: ClipId,
        sample_rate_hz: u32,
        source_total_frames: u64,
        clip_timeline_start_frame: u64,
        ratio_limits: StretchRatioLimits,
    ) -> Result<Self, ElasticWarpError> {
        let clip_timeline_end_frame = clip_timeline_start_frame
            .checked_add(source_total_frames)
            .ok_or_else(|| ElasticWarpError::InvalidStretchRatioLimits {
                reason: String::from("片段终点时间轴坐标发生整数溢出"),
            })?;
        let start_marker = WarpMarker::new(
            MarkerId(1),
            0,
            clip_timeline_start_frame,
            MarkerOrigin::ClipStart,
            true,
            0,
            "片段起点",
        );
        let end_marker = WarpMarker::new(
            MarkerId(2),
            source_total_frames,
            clip_timeline_end_frame,
            MarkerOrigin::ClipEnd,
            false,
            0,
            "片段终点",
        );
        Self::from_markers(
            clip_id,
            sample_rate_hz,
            source_total_frames,
            1,
            1,
            ratio_limits,
            vec![start_marker, end_marker],
        )
    }

    pub fn from_markers(
        clip_id: ClipId,
        sample_rate_hz: u32,
        source_total_frames: u64,
        min_source_gap_frames: u64,
        min_timeline_gap_frames: u64,
        ratio_limits: StretchRatioLimits,
        marker_list: Vec<WarpMarker>,
    ) -> Result<Self, ElasticWarpError> {
        let mut markers = BTreeMap::new();
        for marker in marker_list {
            if markers.contains_key(&marker.id) {
                return Err(ElasticWarpError::DuplicateMarkerId {
                    marker_id: marker.id,
                });
            }
            markers.insert(marker.id, marker);
        }
        let table = Self {
            clip_id,
            sample_rate_hz,
            source_total_frames,
            min_source_gap_frames: min_source_gap_frames.max(1),
            min_timeline_gap_frames: min_timeline_gap_frames.max(1),
            ratio_limits,
            markers,
        };
        table.validate()?;
        Ok(table)
    }

    pub fn validate(&self) -> Result<(), ElasticWarpError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ElasticWarpError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.source_total_frames == 0 {
            return Err(ElasticWarpError::EmptySourceClip);
        }
        self.ratio_limits.validate()?;
        if self.markers.len() < 2 {
            return Err(ElasticWarpError::InsufficientMarkers {
                count: self.markers.len(),
            });
        }

        let mut source_seen = BTreeSet::new();
        let mut timeline_seen = BTreeSet::new();
        for marker in self.markers.values() {
            if marker.source_frame > self.source_total_frames {
                return Err(ElasticWarpError::MarkerSourceOutOfBounds {
                    marker_id: marker.id,
                    source_frame: marker.source_frame,
                    source_total_frames: self.source_total_frames,
                });
            }
            if !source_seen.insert(marker.source_frame) {
                return Err(ElasticWarpError::DuplicateSourceFrame {
                    source_frame: marker.source_frame,
                });
            }
            if !timeline_seen.insert(marker.timeline_frame) {
                return Err(ElasticWarpError::DuplicateTimelineFrame {
                    timeline_frame: marker.timeline_frame,
                });
            }
        }

        let ordered = self.ordered_markers();
        for pair in ordered.windows(2) {
            let prev = &pair[0];
            let next = &pair[1];
            let source_gap = next.source_frame.saturating_sub(prev.source_frame);
            if source_gap < self.min_source_gap_frames {
                return Err(ElasticWarpError::MinimumGapViolated {
                    axis: String::from("源采样轴"),
                    gap_frames: source_gap,
                    min_gap_frames: self.min_source_gap_frames,
                });
            }
            if next.timeline_frame <= prev.timeline_frame {
                return Err(ElasticWarpError::NonMonotonicTimelineOrder {
                    prev_marker_id: prev.id,
                    next_marker_id: next.id,
                    prev_timeline_frame: prev.timeline_frame,
                    next_timeline_frame: next.timeline_frame,
                });
            }
            let timeline_gap = next.timeline_frame - prev.timeline_frame;
            if timeline_gap < self.min_timeline_gap_frames {
                return Err(ElasticWarpError::MinimumGapViolated {
                    axis: String::from("目标时间轴"),
                    gap_frames: timeline_gap,
                    min_gap_frames: self.min_timeline_gap_frames,
                });
            }
        }
        Ok(())
    }

    pub fn marker_count(&self) -> usize {
        self.markers.len()
    }

    pub fn marker(&self, marker_id: MarkerId) -> Option<&WarpMarker> {
        self.markers.get(&marker_id)
    }

    pub fn ordered_markers(&self) -> Vec<WarpMarker> {
        let mut ordered: Vec<WarpMarker> = self.markers.values().cloned().collect();
        ordered.sort_by_key(|m| (m.source_frame, m.id));
        ordered
    }

    pub fn insert_marker(&mut self, marker: WarpMarker) -> Result<(), ElasticWarpError> {
        if self.markers.contains_key(&marker.id) {
            return Err(ElasticWarpError::DuplicateMarkerId {
                marker_id: marker.id,
            });
        }
        let mut candidate = self.clone();
        candidate.markers.insert(marker.id, marker);
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub fn insert_marker_at_source(
        &mut self,
        id: MarkerId,
        source_frame: u64,
        origin: MarkerOrigin,
        transient_strength_bps: u16,
        label: impl Into<String>,
    ) -> Result<WarpMarker, ElasticWarpError> {
        let timeline_f64 = self.map_source_to_timeline(source_frame as f64)?;
        let timeline_frame = timeline_f64.round().max(0.0) as u64;
        let marker = WarpMarker::new(
            id,
            source_frame,
            timeline_frame,
            origin,
            false,
            transient_strength_bps,
            label,
        );
        self.insert_marker(marker.clone())?;
        Ok(marker)
    }

    pub fn remove_marker(&mut self, marker_id: MarkerId) -> Result<WarpMarker, ElasticWarpError> {
        let ordered = self.ordered_markers();
        let pos = ordered
            .iter()
            .position(|m| m.id == marker_id)
            .ok_or(ElasticWarpError::MarkerNotFound { marker_id })?;
        if pos == 0 || pos + 1 == ordered.len() {
            return Err(ElasticWarpError::BoundaryMarkerProtected { marker_id });
        }
        if ordered[pos].locked {
            return Err(ElasticWarpError::MarkerLocked { marker_id });
        }
        let mut candidate = self.clone();
        let removed = candidate
            .markers
            .remove(&marker_id)
            .ok_or(ElasticWarpError::MarkerNotFound { marker_id })?;
        candidate.validate()?;
        *self = candidate;
        Ok(removed)
    }

    pub fn set_marker_locked(
        &mut self,
        marker_id: MarkerId,
        locked: bool,
    ) -> Result<(), ElasticWarpError> {
        let entry = self
            .markers
            .get_mut(&marker_id)
            .ok_or(ElasticWarpError::MarkerNotFound { marker_id })?;
        entry.locked = locked;
        Ok(())
    }

    pub fn map_source_to_timeline(&self, source_frame: f64) -> Result<f64, ElasticWarpError> {
        self.validate()?;
        if !source_frame.is_finite() {
            return Err(ElasticWarpError::NonFiniteParameter {
                field: String::from("source_frame"),
            });
        }
        let ordered = self.ordered_markers();
        let first = &ordered[0];
        let last = &ordered[ordered.len() - 1];
        let min_s = first.source_frame as f64;
        let max_s = last.source_frame as f64;
        if source_frame < min_s - RATIO_EPSILON || source_frame > max_s + RATIO_EPSILON {
            return Err(ElasticWarpError::CoordinateOutOfRange {
                axis: String::from("源采样轴"),
                value: source_frame,
                min_value: min_s,
                max_value: max_s,
            });
        }
        let clamped_s = source_frame.clamp(min_s, max_s);
        for pair in ordered.windows(2) {
            let s0 = pair[0].source_frame as f64;
            let s1 = pair[1].source_frame as f64;
            if clamped_s >= s0 && clamped_s <= s1 {
                let t0 = pair[0].timeline_frame as f64;
                let t1 = pair[1].timeline_frame as f64;
                let alpha = (clamped_s - s0) / (s1 - s0);
                return Ok(t0 + alpha * (t1 - t0));
            }
        }
        Ok(last.timeline_frame as f64)
    }

    pub fn map_timeline_to_source(&self, timeline_frame: f64) -> Result<f64, ElasticWarpError> {
        self.validate()?;
        if !timeline_frame.is_finite() {
            return Err(ElasticWarpError::NonFiniteParameter {
                field: String::from("timeline_frame"),
            });
        }
        let ordered = self.ordered_markers();
        let first = &ordered[0];
        let last = &ordered[ordered.len() - 1];
        let min_t = first.timeline_frame as f64;
        let max_t = last.timeline_frame as f64;
        if timeline_frame < min_t - RATIO_EPSILON || timeline_frame > max_t + RATIO_EPSILON {
            return Err(ElasticWarpError::CoordinateOutOfRange {
                axis: String::from("目标时间轴"),
                value: timeline_frame,
                min_value: min_t,
                max_value: max_t,
            });
        }
        let clamped_t = timeline_frame.clamp(min_t, max_t);
        for pair in ordered.windows(2) {
            let t0 = pair[0].timeline_frame as f64;
            let t1 = pair[1].timeline_frame as f64;
            if clamped_t >= t0 && clamped_t <= t1 {
                let s0 = pair[0].source_frame as f64;
                let s1 = pair[1].source_frame as f64;
                let alpha = (clamped_t - t0) / (t1 - t0);
                return Ok(s0 + alpha * (s1 - s0));
            }
        }
        Ok(last.source_frame as f64)
    }

    pub fn evaluate_segment_ratios(&self) -> Result<Vec<SegmentRatioAudit>, ElasticWarpError> {
        self.validate()?;
        let ordered = self.ordered_markers();
        let mut audits = Vec::with_capacity(ordered.len().saturating_sub(1));
        for (segment_index, pair) in ordered.windows(2).enumerate() {
            let start = &pair[0];
            let end = &pair[1];
            let source_span = (end.source_frame - start.source_frame) as f64;
            let timeline_span = (end.timeline_frame - start.timeline_frame) as f64;
            let raw_ratio = timeline_span / source_span;
            let eval = self.ratio_limits.classify_and_clamp(raw_ratio)?;
            audits.push(SegmentRatioAudit {
                segment_index,
                start_marker_id: start.id,
                end_marker_id: end.id,
                source_start_frame: start.source_frame,
                source_end_frame: end.source_frame,
                timeline_start_frame: start.timeline_frame,
                timeline_end_frame: end.timeline_frame,
                raw_ratio: eval.raw_ratio,
                effective_ratio: eval.effective_ratio,
                clamped: eval.clamped,
                severity: eval.severity,
                summary: eval.description,
            });
        }
        Ok(audits)
    }

    fn allowed_timeline_bounds_for_anchor(&self, ordered: &[WarpMarker], idx: usize) -> (u64, u64) {
        let mut lower = 0_u64;
        let mut upper = u64::MAX;

        if idx > 0 {
            let prev = &ordered[idx - 1];
            let source_span = (ordered[idx].source_frame - prev.source_frame) as f64;
            let min_span = ((source_span * self.ratio_limits.hard_min_ratio).ceil() as u64)
                .max(self.min_timeline_gap_frames);
            let max_span =
                ((source_span * self.ratio_limits.hard_max_ratio).floor() as u64).max(min_span);
            lower = lower.max(prev.timeline_frame.saturating_add(min_span));
            upper = upper.min(prev.timeline_frame.saturating_add(max_span));
        }
        if idx + 1 < ordered.len() {
            let next = &ordered[idx + 1];
            let source_span = (next.source_frame - ordered[idx].source_frame) as f64;
            let min_span = ((source_span * self.ratio_limits.hard_min_ratio).ceil() as u64)
                .max(self.min_timeline_gap_frames);
            let max_span =
                ((source_span * self.ratio_limits.hard_max_ratio).floor() as u64).max(min_span);
            lower = lower.max(next.timeline_frame.saturating_sub(max_span));
            upper = upper.min(next.timeline_frame.saturating_sub(min_span));
        }
        (lower, upper)
    }

    fn allowed_timeline_bounds_for_ripple(&self, ordered: &[WarpMarker], idx: usize) -> (u64, u64) {
        if idx == 0 {
            return (0, u64::MAX);
        }
        let prev = &ordered[idx - 1];
        let source_span = (ordered[idx].source_frame - prev.source_frame) as f64;
        let min_span = ((source_span * self.ratio_limits.hard_min_ratio).ceil() as u64)
            .max(self.min_timeline_gap_frames);
        let max_span =
            ((source_span * self.ratio_limits.hard_max_ratio).floor() as u64).max(min_span);
        let lower = prev.timeline_frame.saturating_add(min_span);
        let upper = prev.timeline_frame.saturating_add(max_span);
        (lower, upper)
    }

    pub fn drag_marker(
        &mut self,
        request: DragMarkerRequest,
    ) -> Result<DragMarkerOutcome, ElasticWarpError> {
        self.validate()?;
        let ordered = self.ordered_markers();
        let idx = ordered
            .iter()
            .position(|m| m.id == request.marker_id)
            .ok_or(ElasticWarpError::MarkerNotFound {
                marker_id: request.marker_id,
            })?;
        if ordered[idx].locked {
            return Err(ElasticWarpError::MarkerLocked {
                marker_id: request.marker_id,
            });
        }

        let old_timeline_frame = ordered[idx].timeline_frame;
        let mut applied_timeline_frame = request.new_timeline_frame;
        let mut clamped_by_ratio_limit = false;

        match request.mode {
            MarkerDragMode::AnchorNeighbors => {
                if idx > 0 && applied_timeline_frame <= ordered[idx - 1].timeline_frame {
                    return Err(ElasticWarpError::NonMonotonicTimelineOrder {
                        prev_marker_id: ordered[idx - 1].id,
                        next_marker_id: ordered[idx].id,
                        prev_timeline_frame: ordered[idx - 1].timeline_frame,
                        next_timeline_frame: applied_timeline_frame,
                    });
                }
                if idx + 1 < ordered.len()
                    && applied_timeline_frame >= ordered[idx + 1].timeline_frame
                {
                    return Err(ElasticWarpError::NonMonotonicTimelineOrder {
                        prev_marker_id: ordered[idx].id,
                        next_marker_id: ordered[idx + 1].id,
                        prev_timeline_frame: applied_timeline_frame,
                        next_timeline_frame: ordered[idx + 1].timeline_frame,
                    });
                }

                let (lower, upper) = self.allowed_timeline_bounds_for_anchor(&ordered, idx);
                if applied_timeline_frame < lower || applied_timeline_frame > upper {
                    match request.clamp_mode {
                        RatioClampMode::RejectOnHardLimit => {
                            let (seg_idx, raw_ratio) = if idx > 0 {
                                let left_ratio = (applied_timeline_frame
                                    .saturating_sub(ordered[idx - 1].timeline_frame)
                                    as f64)
                                    / ((ordered[idx].source_frame - ordered[idx - 1].source_frame)
                                        as f64);
                                if left_ratio < self.ratio_limits.hard_min_ratio - RATIO_EPSILON
                                    || left_ratio > self.ratio_limits.hard_max_ratio + RATIO_EPSILON
                                {
                                    (idx - 1, left_ratio)
                                } else if idx + 1 < ordered.len() {
                                    let right_ratio = (ordered[idx + 1]
                                        .timeline_frame
                                        .saturating_sub(applied_timeline_frame)
                                        as f64)
                                        / ((ordered[idx + 1].source_frame
                                            - ordered[idx].source_frame)
                                            as f64);
                                    (idx, right_ratio)
                                } else {
                                    (idx - 1, left_ratio)
                                }
                            } else {
                                let right_ratio = (ordered[idx + 1]
                                    .timeline_frame
                                    .saturating_sub(applied_timeline_frame)
                                    as f64)
                                    / ((ordered[idx + 1].source_frame - ordered[idx].source_frame)
                                        as f64);
                                (idx, right_ratio)
                            };
                            return Err(ElasticWarpError::StretchRatioOutOfHardLimits {
                                segment_index: seg_idx,
                                raw_ratio,
                                hard_min: self.ratio_limits.hard_min_ratio,
                                hard_max: self.ratio_limits.hard_max_ratio,
                            });
                        }
                        RatioClampMode::ClampTimelineAndWarn => {
                            if lower <= upper {
                                applied_timeline_frame = applied_timeline_frame.clamp(lower, upper);
                                clamped_by_ratio_limit = true;
                            } else {
                                return Err(ElasticWarpError::StretchRatioOutOfHardLimits {
                                    segment_index: idx.saturating_sub(1),
                                    raw_ratio: 0.0,
                                    hard_min: self.ratio_limits.hard_min_ratio,
                                    hard_max: self.ratio_limits.hard_max_ratio,
                                });
                            }
                        }
                    }
                }

                let mut candidate = self.clone();
                if let Some(m) = candidate.markers.get_mut(&request.marker_id) {
                    m.timeline_frame = applied_timeline_frame;
                }
                candidate.validate()?;
                let all_audits = candidate.evaluate_segment_ratios()?;
                let mut affected_audits = Vec::new();
                if idx > 0 && idx - 1 < all_audits.len() {
                    affected_audits.push(all_audits[idx - 1].clone());
                }
                if idx < all_audits.len() {
                    affected_audits.push(all_audits[idx].clone());
                }
                *self = candidate;
                let delta_frames =
                    (applied_timeline_frame as i128 - old_timeline_frame as i128) as i64;
                Ok(DragMarkerOutcome {
                    marker_id: request.marker_id,
                    old_timeline_frame,
                    applied_timeline_frame,
                    delta_frames,
                    shifted_following_count: 0,
                    clamped_by_ratio_limit,
                    affected_audits,
                })
            }
            MarkerDragMode::RippleFollowing => {
                if idx > 0 && applied_timeline_frame <= ordered[idx - 1].timeline_frame {
                    return Err(ElasticWarpError::NonMonotonicTimelineOrder {
                        prev_marker_id: ordered[idx - 1].id,
                        next_marker_id: ordered[idx].id,
                        prev_timeline_frame: ordered[idx - 1].timeline_frame,
                        next_timeline_frame: applied_timeline_frame,
                    });
                }
                let (lower, upper) = self.allowed_timeline_bounds_for_ripple(&ordered, idx);
                if applied_timeline_frame < lower || applied_timeline_frame > upper {
                    match request.clamp_mode {
                        RatioClampMode::RejectOnHardLimit => {
                            let prev = &ordered[idx - 1];
                            let raw_ratio =
                                (applied_timeline_frame.saturating_sub(prev.timeline_frame) as f64)
                                    / ((ordered[idx].source_frame - prev.source_frame) as f64);
                            return Err(ElasticWarpError::StretchRatioOutOfHardLimits {
                                segment_index: idx - 1,
                                raw_ratio,
                                hard_min: self.ratio_limits.hard_min_ratio,
                                hard_max: self.ratio_limits.hard_max_ratio,
                            });
                        }
                        RatioClampMode::ClampTimelineAndWarn => {
                            applied_timeline_frame = applied_timeline_frame.clamp(lower, upper);
                            clamped_by_ratio_limit = true;
                        }
                    }
                }

                let delta_i128 = (applied_timeline_frame as i128) - (old_timeline_frame as i128);
                let delta_frames = delta_i128 as i64;
                let mut candidate = self.clone();
                let mut shifted_following_count = 0usize;

                for (pos, marker) in ordered.iter().enumerate().skip(idx) {
                    if pos > idx && marker.locked {
                        return Err(ElasticWarpError::MarkerLocked {
                            marker_id: marker.id,
                        });
                    }
                    let shifted = (marker.timeline_frame as i128) + delta_i128;
                    if shifted < 0 || shifted > (u64::MAX as i128) {
                        return Err(ElasticWarpError::TimelineUnderflow {
                            marker_id: marker.id,
                            shift_frames: delta_frames,
                        });
                    }
                    if let Some(entry) = candidate.markers.get_mut(&marker.id) {
                        entry.timeline_frame = shifted as u64;
                    }
                    if pos > idx {
                        shifted_following_count += 1;
                    }
                }

                candidate.validate()?;
                let all_audits = candidate.evaluate_segment_ratios()?;
                let mut affected_audits = Vec::new();
                if idx > 0 && idx - 1 < all_audits.len() {
                    affected_audits.push(all_audits[idx - 1].clone());
                }
                *self = candidate;
                Ok(DragMarkerOutcome {
                    marker_id: request.marker_id,
                    old_timeline_frame,
                    applied_timeline_frame,
                    delta_frames,
                    shifted_following_count,
                    clamped_by_ratio_limit,
                    affected_audits,
                })
            }
        }
    }

    pub fn quantize_to_grid(
        &mut self,
        policy: &QuantizePolicy,
    ) -> Result<QuantizeOutcome, ElasticWarpError> {
        self.validate()?;
        policy.validate()?;

        let snapshot = self.ordered_markers();
        let total_markers = snapshot.len();
        let mut moved_count = 0usize;
        let mut skipped_count = 0usize;
        let mut clamped_count = 0usize;
        let mut deltas = Vec::with_capacity(total_markers);

        for idx in 0..total_markers {
            let current_ordered = self.ordered_markers();
            let marker = current_ordered[idx].clone();
            let is_boundary = idx == 0 || idx + 1 == total_markers;
            let nearest_grid = policy.grid.nearest_grid_frame(marker.timeline_frame)?;

            if policy.preserve_boundary_markers && is_boundary {
                skipped_count += 1;
                deltas.push(QuantizeMarkerDelta {
                    marker_id: marker.id,
                    old_timeline_frame: marker.timeline_frame,
                    target_grid_frame: nearest_grid,
                    new_timeline_frame: marker.timeline_frame,
                    moved: false,
                    clamped: false,
                    reason: String::from("起止边界锚点保持固定"),
                });
                continue;
            }
            if policy.skip_locked_markers && marker.locked {
                skipped_count += 1;
                deltas.push(QuantizeMarkerDelta {
                    marker_id: marker.id,
                    old_timeline_frame: marker.timeline_frame,
                    target_grid_frame: nearest_grid,
                    new_timeline_frame: marker.timeline_frame,
                    moved: false,
                    clamped: false,
                    reason: String::from("锚点已锁定，跳过量化"),
                });
                continue;
            }

            let dist = marker.timeline_frame.abs_diff(nearest_grid);
            if dist <= policy.exclude_within_frames {
                skipped_count += 1;
                deltas.push(QuantizeMarkerDelta {
                    marker_id: marker.id,
                    old_timeline_frame: marker.timeline_frame,
                    target_grid_frame: nearest_grid,
                    new_timeline_frame: marker.timeline_frame,
                    moved: false,
                    clamped: false,
                    reason: String::from("位于排除窗口内，保留原始律动"),
                });
                continue;
            }
            if let Some(max_capture) = policy.max_capture_frames
                && dist > max_capture
            {
                skipped_count += 1;
                deltas.push(QuantizeMarkerDelta {
                    marker_id: marker.id,
                    old_timeline_frame: marker.timeline_frame,
                    target_grid_frame: nearest_grid,
                    new_timeline_frame: marker.timeline_frame,
                    moved: false,
                    clamped: false,
                    reason: String::from("超出最大捕获半径，跳过量化"),
                });
                continue;
            }

            let delta_to_grid = (nearest_grid as i128) - (marker.timeline_frame as i128);
            let scaled_delta = ((delta_to_grid as f64)
                * (policy.strength_bps as f64 / MAX_BPS as f64))
                .round() as i128;
            let desired_i128 = (marker.timeline_frame as i128) + scaled_delta;
            if desired_i128 < 0 || desired_i128 > (u64::MAX as i128) {
                return Err(ElasticWarpError::TimelineUnderflow {
                    marker_id: marker.id,
                    shift_frames: scaled_delta as i64,
                });
            }
            let desired_frame = desired_i128 as u64;
            if desired_frame == marker.timeline_frame {
                skipped_count += 1;
                deltas.push(QuantizeMarkerDelta {
                    marker_id: marker.id,
                    old_timeline_frame: marker.timeline_frame,
                    target_grid_frame: nearest_grid,
                    new_timeline_frame: marker.timeline_frame,
                    moved: false,
                    clamped: false,
                    reason: String::from("量化强度折算后位移为 0"),
                });
                continue;
            }

            let prev_limit = if idx > 0 {
                current_ordered[idx - 1]
                    .timeline_frame
                    .saturating_add(self.min_timeline_gap_frames)
            } else {
                0
            };
            let next_limit = if idx + 1 < total_markers {
                current_ordered[idx + 1]
                    .timeline_frame
                    .saturating_sub(self.min_timeline_gap_frames)
            } else {
                u64::MAX
            };
            let mut safe_target = desired_frame;
            let mut boundary_clamped = false;
            if safe_target < prev_limit || safe_target > next_limit {
                match policy.clamp_mode {
                    RatioClampMode::RejectOnHardLimit => {
                        return Err(ElasticWarpError::NonMonotonicTimelineOrder {
                            prev_marker_id: marker.id,
                            next_marker_id: if safe_target < prev_limit && idx > 0 {
                                current_ordered[idx - 1].id
                            } else if idx + 1 < total_markers {
                                current_ordered[idx + 1].id
                            } else {
                                marker.id
                            },
                            prev_timeline_frame: marker.timeline_frame,
                            next_timeline_frame: safe_target,
                        });
                    }
                    RatioClampMode::ClampTimelineAndWarn => {
                        safe_target = safe_target.clamp(prev_limit, next_limit);
                        boundary_clamped = true;
                    }
                }
            }

            let outcome = self.drag_marker(DragMarkerRequest {
                marker_id: marker.id,
                new_timeline_frame: safe_target,
                mode: MarkerDragMode::AnchorNeighbors,
                clamp_mode: policy.clamp_mode,
            })?;
            if let Some(entry) = self.markers.get_mut(&marker.id)
                && outcome.applied_timeline_frame != marker.timeline_frame
            {
                entry.origin = MarkerOrigin::QuantizeAligned;
            }
            let was_clamped = boundary_clamped || outcome.clamped_by_ratio_limit;
            let moved = outcome.applied_timeline_frame != marker.timeline_frame;
            if moved {
                moved_count += 1;
            } else {
                skipped_count += 1;
            }
            if was_clamped {
                clamped_count += 1;
            }
            let reason = if was_clamped {
                String::from("量化对齐已触发防穿越或拉伸比硬钳位")
            } else if moved {
                String::from("已按量化强度对齐至网格")
            } else {
                String::from("钳位后保持原位")
            };
            deltas.push(QuantizeMarkerDelta {
                marker_id: marker.id,
                old_timeline_frame: marker.timeline_frame,
                target_grid_frame: nearest_grid,
                new_timeline_frame: outcome.applied_timeline_frame,
                moved,
                clamped: was_clamped,
                reason,
            });
        }

        let segment_audits = self.evaluate_segment_ratios()?;
        Ok(QuantizeOutcome {
            moved_count,
            skipped_count,
            clamped_count,
            deltas,
            segment_audits,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientMarker {
    pub source_frame: u64,
    pub strength_bps: u16,
    pub pre_attack_frames: Option<u64>,
    pub attack_hold_frames: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientProtectionPolicy {
    pub enabled: bool,
    pub min_strength_bps: u16,
    pub default_pre_attack_ms: f64,
    pub default_attack_hold_ms: f64,
    pub max_protected_fraction_bps: u16,
    pub crossfade_frames: u64,
}

impl Default for TransientProtectionPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            min_strength_bps: 4_000,
            default_pre_attack_ms: 2.0,
            default_attack_hold_ms: 12.0,
            max_protected_fraction_bps: 6_500,
            crossfade_frames: 64,
        }
    }
}

impl TransientProtectionPolicy {
    pub fn validate(&self) -> Result<(), ElasticWarpError> {
        if !self.default_pre_attack_ms.is_finite() || !self.default_attack_hold_ms.is_finite() {
            return Err(ElasticWarpError::NonFiniteParameter {
                field: String::from("transient_protection_window_ms"),
            });
        }
        if self.default_pre_attack_ms < 0.0 || self.default_pre_attack_ms > 50.0 {
            return Err(ElasticWarpError::InvalidTransientPolicy {
                reason: String::from("预攻击保护时长必须在 [0.0, 50.0] 毫秒范围内"),
            });
        }
        if self.default_attack_hold_ms <= 0.0 || self.default_attack_hold_ms > 200.0 {
            return Err(ElasticWarpError::InvalidTransientPolicy {
                reason: String::from("瞬态保持窗口时长必须在 (0.0, 200.0] 毫秒范围内"),
            });
        }
        if self.min_strength_bps > MAX_BPS {
            return Err(ElasticWarpError::InvalidTransientPolicy {
                reason: String::from("瞬态保护最小强度万分比不得超过 10000"),
            });
        }
        if self.max_protected_fraction_bps == 0 || self.max_protected_fraction_bps > 9_000 {
            return Err(ElasticWarpError::InvalidTransientPolicy {
                reason: String::from("单区间最大瞬态保护占比必须在 1..=9000 万分比范围内"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubSegmentKind {
    ProtectedTransientAttack,
    StretchedBody,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProtectedSubSegment {
    pub kind: SubSegmentKind,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub timeline_start_frame: f64,
    pub timeline_end_frame: f64,
    pub local_stretch_ratio: f64,
    pub crossfade_in_frames: u64,
    pub crossfade_out_frames: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentProtectionSplit {
    pub warp_segment_index: usize,
    pub protected_source_frames: u64,
    pub body_source_frames: u64,
    pub body_stretch_ratio: f64,
    pub protection_shrunk: bool,
    pub sub_segments: Vec<ProtectedSubSegment>,
}

fn merge_source_intervals(mut intervals: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    intervals.retain(|(s, e)| e > s);
    intervals.sort_by_key(|&(s, e)| (s, e));
    let mut merged: Vec<(u64, u64)> = Vec::new();
    for (start, end) in intervals {
        if let Some(last) = merged.last_mut()
            && start <= last.1
        {
            if end > last.1 {
                last.1 = end;
            }
        } else {
            merged.push((start, end));
        }
    }
    merged
}

fn max_safe_protected_frames(
    source_span: u64,
    timeline_span: f64,
    limits: &StretchRatioLimits,
    max_protected_fraction_bps: u16,
) -> u64 {
    let frac_cap =
        ((source_span as f64) * (max_protected_fraction_bps as f64 / MAX_BPS as f64)).floor();
    let mut cap = frac_cap
        .max(0.0)
        .min((source_span.saturating_sub(1)) as f64);

    if (timeline_span - source_span as f64).abs() <= RATIO_EPSILON {
        return cap as u64;
    }

    if timeline_span < source_span as f64 {
        let denom = 1.0 - limits.hard_min_ratio;
        if denom > RATIO_EPSILON {
            let bound = (timeline_span - limits.hard_min_ratio * (source_span as f64)) / denom;
            cap = cap.min(bound.floor().max(0.0));
        } else {
            cap = 0.0;
        }
    } else {
        let denom = limits.hard_max_ratio - 1.0;
        if denom > RATIO_EPSILON {
            let bound = (limits.hard_max_ratio * (source_span as f64) - timeline_span) / denom;
            cap = cap.min(bound.floor().max(0.0));
        } else {
            cap = 0.0;
        }
    }

    if cap < 1.0 {
        0
    } else {
        cap.min((source_span.saturating_sub(1)) as f64) as u64
    }
}

pub fn split_segment_with_transient_protection(
    warp_segment_index: usize,
    source_start: u64,
    source_end: u64,
    timeline_start: f64,
    timeline_end: f64,
    sample_rate_hz: u32,
    limits: &StretchRatioLimits,
    transients: &[TransientMarker],
    policy: &TransientProtectionPolicy,
) -> Result<SegmentProtectionSplit, ElasticWarpError> {
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(ElasticWarpError::InvalidSampleRate { sample_rate_hz });
    }
    limits.validate()?;
    policy.validate()?;
    if source_end <= source_start {
        return Err(ElasticWarpError::EmptySourceClip);
    }
    if !timeline_start.is_finite() || !timeline_end.is_finite() || timeline_end <= timeline_start {
        return Err(ElasticWarpError::NonFiniteParameter {
            field: String::from("segment_timeline_bounds"),
        });
    }

    let source_span = source_end - source_start;
    let timeline_span = timeline_end - timeline_start;
    let overall_ratio = timeline_span / (source_span as f64);

    if !policy.enabled || transients.is_empty() {
        return Ok(SegmentProtectionSplit {
            warp_segment_index,
            protected_source_frames: 0,
            body_source_frames: source_span,
            body_stretch_ratio: overall_ratio,
            protection_shrunk: false,
            sub_segments: vec![ProtectedSubSegment {
                kind: SubSegmentKind::StretchedBody,
                source_start_frame: source_start,
                source_end_frame: source_end,
                timeline_start_frame: timeline_start,
                timeline_end_frame: timeline_end,
                local_stretch_ratio: overall_ratio,
                crossfade_in_frames: 0,
                crossfade_out_frames: 0,
            }],
        });
    }

    let default_pre =
        ((policy.default_pre_attack_ms * (sample_rate_hz as f64)) / 1000.0).round() as u64;
    let default_hold =
        ((policy.default_attack_hold_ms * (sample_rate_hz as f64)) / 1000.0).round() as u64;

    let mut raw_intervals = Vec::new();
    for t in transients {
        if t.strength_bps < policy.min_strength_bps {
            continue;
        }
        let pre = match t.pre_attack_frames {
            Some(v) => v,
            None => default_pre,
        };
        let hold = match t.attack_hold_frames {
            Some(v) => v,
            None => default_hold,
        };
        let w_start = t.source_frame.saturating_sub(pre);
        let w_end = t.source_frame.saturating_add(hold);
        let clipped_start = w_start.max(source_start);
        let clipped_end = w_end.min(source_end);
        if clipped_end > clipped_start {
            raw_intervals.push((clipped_start, clipped_end));
        }
    }

    let mut merged = merge_source_intervals(raw_intervals);
    let mut total_protected: u64 = merged.iter().map(|(s, e)| e - s).sum();
    let max_safe = max_safe_protected_frames(
        source_span,
        timeline_span,
        limits,
        policy.max_protected_fraction_bps,
    );
    let mut protection_shrunk = false;

    if total_protected > max_safe {
        protection_shrunk = true;
        if max_safe == 0 {
            merged.clear();
            total_protected = 0;
        } else {
            let scale = (max_safe as f64) / (total_protected as f64);
            let mut shrunk = Vec::with_capacity(merged.len());
            let mut budget = max_safe;
            for (s, e) in merged {
                if budget == 0 {
                    break;
                }
                let orig_len = e - s;
                let desired = ((orig_len as f64) * scale).floor() as u64;
                let new_len = desired.max(1).min(orig_len).min(budget);
                shrunk.push((s, s + new_len));
                budget -= new_len;
            }
            merged = merge_source_intervals(shrunk);
            total_protected = merged.iter().map(|(s, e)| e - s).sum();
        }
    }

    if merged.is_empty() || total_protected == 0 {
        return Ok(SegmentProtectionSplit {
            warp_segment_index,
            protected_source_frames: 0,
            body_source_frames: source_span,
            body_stretch_ratio: overall_ratio,
            protection_shrunk,
            sub_segments: vec![ProtectedSubSegment {
                kind: SubSegmentKind::StretchedBody,
                source_start_frame: source_start,
                source_end_frame: source_end,
                timeline_start_frame: timeline_start,
                timeline_end_frame: timeline_end,
                local_stretch_ratio: overall_ratio,
                crossfade_in_frames: 0,
                crossfade_out_frames: 0,
            }],
        });
    }

    let body_source_frames = source_span - total_protected;
    let body_timeline_span = timeline_span - (total_protected as f64);
    let body_stretch_ratio = body_timeline_span / (body_source_frames as f64);

    let mut sub_segments = Vec::new();
    let mut cursor_source = source_start;
    let mut cursor_timeline = timeline_start;

    for (p_start, p_end) in merged {
        if p_start > cursor_source {
            let len = p_start - cursor_source;
            let dt = (len as f64) * body_stretch_ratio;
            sub_segments.push(ProtectedSubSegment {
                kind: SubSegmentKind::StretchedBody,
                source_start_frame: cursor_source,
                source_end_frame: p_start,
                timeline_start_frame: cursor_timeline,
                timeline_end_frame: cursor_timeline + dt,
                local_stretch_ratio: body_stretch_ratio,
                crossfade_in_frames: 0,
                crossfade_out_frames: 0,
            });
            cursor_timeline += dt;
        }
        let p_len = p_end - p_start;
        let p_dt = p_len as f64;
        sub_segments.push(ProtectedSubSegment {
            kind: SubSegmentKind::ProtectedTransientAttack,
            source_start_frame: p_start,
            source_end_frame: p_end,
            timeline_start_frame: cursor_timeline,
            timeline_end_frame: cursor_timeline + p_dt,
            local_stretch_ratio: 1.0,
            crossfade_in_frames: 0,
            crossfade_out_frames: 0,
        });
        cursor_timeline += p_dt;
        cursor_source = p_end;
    }

    if cursor_source < source_end {
        sub_segments.push(ProtectedSubSegment {
            kind: SubSegmentKind::StretchedBody,
            source_start_frame: cursor_source,
            source_end_frame: source_end,
            timeline_start_frame: cursor_timeline,
            timeline_end_frame: timeline_end,
            local_stretch_ratio: body_stretch_ratio,
            crossfade_in_frames: 0,
            crossfade_out_frames: 0,
        });
    } else if let Some(last) = sub_segments.last_mut() {
        last.timeline_end_frame = timeline_end;
    }

    let sub_count = sub_segments.len();
    for idx in 0..sub_count {
        let seg_len = sub_segments[idx].source_end_frame - sub_segments[idx].source_start_frame;
        let max_half = seg_len / 2;
        if idx > 0 {
            let prev_len =
                sub_segments[idx - 1].source_end_frame - sub_segments[idx - 1].source_start_frame;
            let xfade = policy.crossfade_frames.min(max_half).min(prev_len / 2);
            sub_segments[idx].crossfade_in_frames = xfade;
            sub_segments[idx - 1].crossfade_out_frames = xfade;
        }
    }

    Ok(SegmentProtectionSplit {
        warp_segment_index,
        protected_source_frames: total_protected,
        body_source_frames,
        body_stretch_ratio,
        protection_shrunk,
        sub_segments,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseLockedTrackEntry {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub track_name: String,
    pub is_guide_track: bool,
    pub clip_source_offset_frames: u64,
    pub source_total_frames: u64,
    pub algorithm_override: Option<ElasticAlgorithmProfile>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseCoherenceAudit {
    pub group_id: GroupId,
    pub phase_locked: bool,
    pub max_phase_drift_frames: f64,
    pub coherent: bool,
    pub checked_tracks: usize,
    pub checked_markers: usize,
    pub discrepancies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseLockedGroup {
    pub group_id: GroupId,
    pub group_name: String,
    pub phase_locked: bool,
    pub master_table: WarpMarkerTable,
    pub default_algorithm: ElasticAlgorithmProfile,
    members: BTreeMap<TrackId, PhaseLockedTrackEntry>,
    member_tables: BTreeMap<TrackId, WarpMarkerTable>,
}

impl PhaseLockedGroup {
    pub fn new(
        group_id: GroupId,
        group_name: impl Into<String>,
        phase_locked: bool,
        master_table: WarpMarkerTable,
        default_algorithm: ElasticAlgorithmProfile,
    ) -> Result<Self, ElasticWarpError> {
        master_table.validate()?;
        default_algorithm.validate()?;
        Ok(Self {
            group_id,
            group_name: group_name.into(),
            phase_locked,
            master_table,
            default_algorithm,
            members: BTreeMap::new(),
            member_tables: BTreeMap::new(),
        })
    }

    pub fn add_member_track(
        &mut self,
        entry: PhaseLockedTrackEntry,
    ) -> Result<(), ElasticWarpError> {
        if self.members.contains_key(&entry.track_id) {
            return Err(ElasticWarpError::DuplicateTrackInGroup {
                track_id: entry.track_id,
            });
        }
        if let Some(ref algo) = entry.algorithm_override {
            algo.validate()?;
        }
        let required_end = entry
            .clip_source_offset_frames
            .saturating_add(self.master_table.source_total_frames);
        if entry.source_total_frames < required_end {
            return Err(ElasticWarpError::TrackSourceRangeTooShort {
                track_id: entry.track_id,
                required_frames: required_end,
                available_frames: entry.source_total_frames,
            });
        }
        let derived = self.derive_member_table(&entry)?;
        let track_id = entry.track_id;
        self.members.insert(track_id, entry);
        self.member_tables.insert(track_id, derived);
        Ok(())
    }

    pub fn remove_member_track(
        &mut self,
        track_id: TrackId,
    ) -> Result<PhaseLockedTrackEntry, ElasticWarpError> {
        let removed = self
            .members
            .remove(&track_id)
            .ok_or(ElasticWarpError::TrackNotFoundInGroup { track_id })?;
        self.member_tables.remove(&track_id);
        Ok(removed)
    }

    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    pub fn member_table(&self, track_id: TrackId) -> Option<&WarpMarkerTable> {
        self.member_tables.get(&track_id)
    }

    pub fn member_table_mut(
        &mut self,
        track_id: TrackId,
    ) -> Result<&mut WarpMarkerTable, ElasticWarpError> {
        self.member_tables
            .get_mut(&track_id)
            .ok_or(ElasticWarpError::TrackNotFoundInGroup { track_id })
    }

    fn derive_member_table(
        &self,
        entry: &PhaseLockedTrackEntry,
    ) -> Result<WarpMarkerTable, ElasticWarpError> {
        let master_ordered = self.master_table.ordered_markers();
        let mut derived_markers = Vec::with_capacity(master_ordered.len());
        for m in master_ordered {
            let shifted_source = entry
                .clip_source_offset_frames
                .saturating_add(m.source_frame);
            derived_markers.push(WarpMarker {
                id: m.id,
                source_frame: shifted_source,
                timeline_frame: m.timeline_frame,
                origin: if matches!(m.origin, MarkerOrigin::ClipStart | MarkerOrigin::ClipEnd) {
                    m.origin
                } else {
                    MarkerOrigin::PhaseGroupMaster
                },
                locked: m.locked,
                transient_strength_bps: m.transient_strength_bps,
                label: m.label,
            });
        }
        WarpMarkerTable::from_markers(
            entry.clip_id,
            self.master_table.sample_rate_hz,
            entry.source_total_frames,
            self.master_table.min_source_gap_frames,
            self.master_table.min_timeline_gap_frames,
            self.master_table.ratio_limits,
            derived_markers,
        )
    }

    pub fn sync_all_members_from_master(&mut self) -> Result<usize, ElasticWarpError> {
        if self.members.is_empty() {
            return Err(ElasticWarpError::EmptyPhaseLockedGroup {
                group_id: self.group_id,
            });
        }
        self.master_table.validate()?;
        let mut updated = BTreeMap::new();
        for (&track_id, entry) in &self.members {
            let table = self.derive_member_table(entry)?;
            updated.insert(track_id, table);
        }
        let count = updated.len();
        self.member_tables = updated;
        Ok(count)
    }

    pub fn drag_group_marker(
        &mut self,
        request: DragMarkerRequest,
    ) -> Result<DragMarkerOutcome, ElasticWarpError> {
        let outcome = self.master_table.drag_marker(request)?;
        if self.phase_locked && !self.members.is_empty() {
            self.sync_all_members_from_master()?;
        }
        Ok(outcome)
    }

    pub fn quantize_group_to_grid(
        &mut self,
        policy: &QuantizePolicy,
    ) -> Result<QuantizeOutcome, ElasticWarpError> {
        let outcome = self.master_table.quantize_to_grid(policy)?;
        if self.phase_locked && !self.members.is_empty() {
            self.sync_all_members_from_master()?;
        }
        Ok(outcome)
    }

    pub fn audit_phase_coherence(&self) -> Result<PhaseCoherenceAudit, ElasticWarpError> {
        if self.members.is_empty() {
            return Err(ElasticWarpError::EmptyPhaseLockedGroup {
                group_id: self.group_id,
            });
        }
        self.master_table.validate()?;
        let master_ordered = self.master_table.ordered_markers();
        let mut max_drift = 0.0_f64;
        let mut discrepancies = Vec::new();

        for (&track_id, entry) in &self.members {
            let Some(table) = self.member_tables.get(&track_id) else {
                discrepancies.push(format!(
                    "轨道 {}（{}）缺少同步锚点表",
                    track_id.0, entry.track_name
                ));
                continue;
            };
            let member_ordered = table.ordered_markers();
            if member_ordered.len() != master_ordered.len() {
                discrepancies.push(format!(
                    "轨道 {}（{}）锚点数 {} 与主表锚点数 {} 不一致",
                    track_id.0,
                    entry.track_name,
                    member_ordered.len(),
                    master_ordered.len()
                ));
                continue;
            }
            for (master_m, member_m) in master_ordered.iter().zip(member_ordered.iter()) {
                let target_source = entry
                    .clip_source_offset_frames
                    .saturating_add(master_m.source_frame);
                if member_m.source_frame != target_source {
                    discrepancies.push(format!(
                        "轨道 {} 锚点 {} 源采样坐标 {} 与预期 {} 不一致",
                        track_id.0, master_m.id.0, member_m.source_frame, target_source
                    ));
                }
                let drift = member_m.timeline_frame.abs_diff(master_m.timeline_frame) as f64;
                if drift > max_drift {
                    max_drift = drift;
                }
                if drift > RATIO_EPSILON {
                    discrepancies.push(format!(
                        "轨道 {}（{}）在锚点 {} 处出现 {:.3} 帧相位漂移",
                        track_id.0, entry.track_name, master_m.id.0, drift
                    ));
                }
            }
        }

        let coherent = discrepancies.is_empty() && max_drift <= RATIO_EPSILON;
        Ok(PhaseCoherenceAudit {
            group_id: self.group_id,
            phase_locked: self.phase_locked,
            max_phase_drift_frames: max_drift,
            coherent,
            checked_tracks: self.members.len(),
            checked_markers: master_ordered.len(),
            discrepancies,
        })
    }

    pub fn build_group_resample_plans(
        &self,
        master_transients: &[TransientMarker],
        protection_policy: &TransientProtectionPolicy,
    ) -> Result<BTreeMap<TrackId, ResamplePlan>, ElasticWarpError> {
        if self.members.is_empty() {
            return Err(ElasticWarpError::EmptyPhaseLockedGroup {
                group_id: self.group_id,
            });
        }
        let mut plans = BTreeMap::new();
        for (&track_id, entry) in &self.members {
            let table = self
                .member_tables
                .get(&track_id)
                .ok_or(ElasticWarpError::TrackNotFoundInGroup { track_id })?;
            let algo = match entry.algorithm_override {
                Some(v) => v,
                None => self.default_algorithm,
            };
            let shifted_transients: Vec<TransientMarker> = master_transients
                .iter()
                .map(|t| TransientMarker {
                    source_frame: entry
                        .clip_source_offset_frames
                        .saturating_add(t.source_frame),
                    strength_bps: t.strength_bps,
                    pre_attack_frames: t.pre_attack_frames,
                    attack_hold_frames: t.attack_hold_frames,
                })
                .collect();
            let plan = build_resample_plan(
                table,
                &algo,
                &shifted_transients,
                protection_policy,
                Some(track_id),
            )?;
            plans.insert(track_id, plan);
        }
        Ok(plans)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleSegmentKind {
    UnityPassThrough,
    TransientProtectedUnity,
    ElasticTimeStretch,
    VarispeedResample,
}

impl ResampleSegmentKind {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::UnityPassThrough => "原速直通",
            Self::TransientProtectedUnity => "瞬态保护原速直通",
            Self::ElasticTimeStretch => "弹性时间拉伸",
            Self::VarispeedResample => "变速变调重采样",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResamplePlanSegment {
    pub segment_index: usize,
    pub warp_segment_index: usize,
    pub kind: ResampleSegmentKind,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub timeline_start_frame: f64,
    pub timeline_end_frame: f64,
    pub stretch_ratio: f64,
    pub pitch_shift_semitones: f64,
    pub formant_preserved: bool,
    pub crossfade_in_frames: u64,
    pub crossfade_out_frames: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResamplePlan {
    pub clip_id: ClipId,
    pub track_id: Option<TrackId>,
    pub sample_rate_hz: u32,
    pub algorithm: ElasticAlgorithmKind,
    pub offline_required: bool,
    pub total_source_frames: u64,
    pub total_timeline_frames: f64,
    pub protected_transient_frames: u64,
    pub segments: Vec<ResamplePlanSegment>,
    pub warnings: Vec<String>,
}

impl ResamplePlan {
    pub fn export_summary_lines(&self) -> Vec<String> {
        let mut lines = Vec::with_capacity(self.segments.len() + self.warnings.len() + 2);
        let track_tag = match self.track_id {
            Some(tid) => format!("轨道 {}", tid.0),
            None => String::from("独立片段"),
        };
        lines.push(format!(
            "弹性音频重采样计划 | {} | 片段 {} | 算法={} | 采样率={} Hz | 离线渲染={} | 源帧={} | 目标帧={:.2} | 瞬态保护帧={}",
            track_tag,
            self.clip_id.0,
            self.algorithm.display_name_zh(),
            self.sample_rate_hz,
            if self.offline_required { "是" } else { "否" },
            self.total_source_frames,
            self.total_timeline_frames,
            self.protected_transient_frames
        ));
        for seg in &self.segments {
            lines.push(format!(
                "段#{:02}（主区间#{}）| {} | 源[{}..{}) -> 目标[{:.2}..{:.2}) | 拉伸比={:.4} | 变调={:+.2}st | 共振峰保护={} | 淡化={}/{}",
                seg.segment_index,
                seg.warp_segment_index,
                seg.kind.display_name_zh(),
                seg.source_start_frame,
                seg.source_end_frame,
                seg.timeline_start_frame,
                seg.timeline_end_frame,
                seg.stretch_ratio,
                seg.pitch_shift_semitones,
                if seg.formant_preserved { "开" } else { "关" },
                seg.crossfade_in_frames,
                seg.crossfade_out_frames
            ));
        }
        for warn in &self.warnings {
            lines.push(format!("告警：{}", warn));
        }
        lines
    }
}

pub fn build_resample_plan(
    table: &WarpMarkerTable,
    algorithm: &ElasticAlgorithmProfile,
    transients: &[TransientMarker],
    protection_policy: &TransientProtectionPolicy,
    track_id: Option<TrackId>,
) -> Result<ResamplePlan, ElasticWarpError> {
    table.validate()?;
    algorithm.validate()?;
    protection_policy.validate()?;

    let audits = table.evaluate_segment_ratios()?;
    let mut segments = Vec::new();
    let mut warnings = Vec::new();
    let mut protected_transient_frames = 0_u64;
    let mut total_source_frames = 0_u64;
    let mut total_timeline_frames = 0.0_f64;

    let effective_policy = if matches!(algorithm.kind, ElasticAlgorithmKind::Varispeed) {
        TransientProtectionPolicy {
            enabled: false,
            ..*protection_policy
        }
    } else {
        *protection_policy
    };

    for audit in &audits {
        if !matches!(audit.severity, StretchSeverity::Normal) {
            warnings.push(format!("主区间 {}：{}", audit.segment_index, audit.summary));
        }
        let split = split_segment_with_transient_protection(
            audit.segment_index,
            audit.source_start_frame,
            audit.source_end_frame,
            audit.timeline_start_frame as f64,
            audit.timeline_end_frame as f64,
            table.sample_rate_hz,
            &table.ratio_limits,
            transients,
            &effective_policy,
        )?;
        if split.protection_shrunk {
            warnings.push(format!(
                "主区间 {} 的瞬态保护窗口已按安全拉伸比上限自动收缩",
                audit.segment_index
            ));
        }
        protected_transient_frames =
            protected_transient_frames.saturating_add(split.protected_source_frames);
        total_source_frames =
            total_source_frames.saturating_add(audit.source_end_frame - audit.source_start_frame);
        total_timeline_frames += (audit.timeline_end_frame - audit.timeline_start_frame) as f64;

        for sub in split.sub_segments {
            let (kind, pitch_shift, formant_preserved) = match sub.kind {
                SubSegmentKind::ProtectedTransientAttack => (
                    ResampleSegmentKind::TransientProtectedUnity,
                    algorithm.pitch_correction_semitones,
                    algorithm.formant.enabled,
                ),
                SubSegmentKind::StretchedBody => {
                    let is_unity = (sub.local_stretch_ratio - 1.0).abs() <= RATIO_EPSILON
                        && algorithm.pitch_correction_semitones.abs() <= RATIO_EPSILON;
                    if is_unity {
                        (ResampleSegmentKind::UnityPassThrough, 0.0, false)
                    } else if matches!(algorithm.kind, ElasticAlgorithmKind::Varispeed) {
                        let shift =
                            algorithm.effective_pitch_shift_semitones(sub.local_stretch_ratio)?;
                        (ResampleSegmentKind::VarispeedResample, shift, false)
                    } else {
                        let shift =
                            algorithm.effective_pitch_shift_semitones(sub.local_stretch_ratio)?;
                        (
                            ResampleSegmentKind::ElasticTimeStretch,
                            shift,
                            algorithm.formant.enabled,
                        )
                    }
                }
            };
            let segment_index = segments.len();
            segments.push(ResamplePlanSegment {
                segment_index,
                warp_segment_index: audit.segment_index,
                kind,
                source_start_frame: sub.source_start_frame,
                source_end_frame: sub.source_end_frame,
                timeline_start_frame: sub.timeline_start_frame,
                timeline_end_frame: sub.timeline_end_frame,
                stretch_ratio: sub.local_stretch_ratio,
                pitch_shift_semitones: pitch_shift,
                formant_preserved,
                crossfade_in_frames: sub.crossfade_in_frames,
                crossfade_out_frames: sub.crossfade_out_frames,
            });
        }
    }

    Ok(ResamplePlan {
        clip_id: table.clip_id,
        track_id,
        sample_rate_hz: table.sample_rate_hz,
        algorithm: algorithm.kind,
        offline_required: algorithm.offline_only,
        total_source_frames,
        total_timeline_frames,
        protected_transient_frames,
        segments,
        warnings,
    })
}

#[cfg(test)]
mod tests;

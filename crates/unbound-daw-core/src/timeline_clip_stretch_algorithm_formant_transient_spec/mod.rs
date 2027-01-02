use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StretchAlgorithmMode {
    Bypass,
    TransientPercussion,
    PolyphonicHarmony,
    MonophonicVocal,
    FormantPreserving,
    TapeVarispeed,
    GranularTexture,
    ComplexPro,
}

impl StretchAlgorithmMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Bypass => "旁通原始播放",
            Self::TransientPercussion => "瞬态打击乐",
            Self::PolyphonicHarmony => "复音和声",
            Self::MonophonicVocal => "单音人声",
            Self::FormantPreserving => "共振峰保留",
            Self::TapeVarispeed => "磁带变速联动",
            Self::GranularTexture => "颗粒质感",
            Self::ComplexPro => "复合专业模式",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Bypass => 0,
            Self::TransientPercussion => 1,
            Self::PolyphonicHarmony => 2,
            Self::MonophonicVocal => 3,
            Self::FormantPreserving => 4,
            Self::TapeVarispeed => 5,
            Self::GranularTexture => 6,
            Self::ComplexPro => 7,
        }
    }

    pub fn all_modes() -> [Self; 8] {
        [
            Self::Bypass,
            Self::TransientPercussion,
            Self::PolyphonicHarmony,
            Self::MonophonicVocal,
            Self::FormantPreserving,
            Self::TapeVarispeed,
            Self::GranularTexture,
            Self::ComplexPro,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MaterialHint {
    DrumsPercussion,
    Bass,
    LeadVocal,
    BackingHarmony,
    AcousticInstrument,
    FullMix,
    AmbientPad,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RatioOutOfBoundsPolicy {
    Reject,
    ClampToBounds,
    FallbackAlgorithm,
    SplitToBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormantPreservationMode {
    Disabled,
    Automatic,
    LockedOffset,
    ShiftSemitones,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransientProtectionMode {
    Off,
    SoftPreserve,
    StrictPreserve,
    ElasticMarkerLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CpuCostTier {
    Minimal,
    Low,
    Medium,
    High,
    Extreme,
}

impl CpuCostTier {
    pub fn relative_units(self) -> u64 {
        match self {
            Self::Minimal => 1,
            Self::Low => 4,
            Self::Medium => 10,
            Self::High => 22,
            Self::Extreme => 40,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlgorithmCapabilitySpec {
    pub mode: StretchAlgorithmMode,
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub recommended_min_ratio: f64,
    pub recommended_max_ratio: f64,
    pub supports_formant_preservation: bool,
    pub supports_transient_preservation: bool,
    pub preserves_pitch_by_default: bool,
    pub base_lookahead_samples_at_48k: u32,
    pub cpu_cost_tier: CpuCostTier,
    pub phase_coherence_score: u8,
    pub formant_shift_min_semitones: f64,
    pub formant_shift_max_semitones: f64,
}

impl AlgorithmCapabilitySpec {
    pub fn for_mode(mode: StretchAlgorithmMode) -> Self {
        match mode {
            StretchAlgorithmMode::Bypass => Self {
                mode,
                min_ratio: 1.0,
                max_ratio: 1.0,
                recommended_min_ratio: 1.0,
                recommended_max_ratio: 1.0,
                supports_formant_preservation: false,
                supports_transient_preservation: true,
                preserves_pitch_by_default: true,
                base_lookahead_samples_at_48k: 0,
                cpu_cost_tier: CpuCostTier::Minimal,
                phase_coherence_score: 100,
                formant_shift_min_semitones: 0.0,
                formant_shift_max_semitones: 0.0,
            },
            StretchAlgorithmMode::TransientPercussion => Self {
                mode,
                min_ratio: 0.5,
                max_ratio: 4.0,
                recommended_min_ratio: 0.75,
                recommended_max_ratio: 1.75,
                supports_formant_preservation: false,
                supports_transient_preservation: true,
                preserves_pitch_by_default: true,
                base_lookahead_samples_at_48k: 256,
                cpu_cost_tier: CpuCostTier::Low,
                phase_coherence_score: 94,
                formant_shift_min_semitones: 0.0,
                formant_shift_max_semitones: 0.0,
            },
            StretchAlgorithmMode::PolyphonicHarmony => Self {
                mode,
                min_ratio: 0.25,
                max_ratio: 4.0,
                recommended_min_ratio: 0.5,
                recommended_max_ratio: 2.0,
                supports_formant_preservation: true,
                supports_transient_preservation: true,
                preserves_pitch_by_default: true,
                base_lookahead_samples_at_48k: 1024,
                cpu_cost_tier: CpuCostTier::Medium,
                phase_coherence_score: 90,
                formant_shift_min_semitones: -12.0,
                formant_shift_max_semitones: 12.0,
            },
            StretchAlgorithmMode::MonophonicVocal => Self {
                mode,
                min_ratio: 0.35,
                max_ratio: 3.0,
                recommended_min_ratio: 0.65,
                recommended_max_ratio: 1.6,
                supports_formant_preservation: true,
                supports_transient_preservation: false,
                preserves_pitch_by_default: true,
                base_lookahead_samples_at_48k: 768,
                cpu_cost_tier: CpuCostTier::Medium,
                phase_coherence_score: 92,
                formant_shift_min_semitones: -12.0,
                formant_shift_max_semitones: 12.0,
            },
            StretchAlgorithmMode::FormantPreserving => Self {
                mode,
                min_ratio: 0.4,
                max_ratio: 2.5,
                recommended_min_ratio: 0.7,
                recommended_max_ratio: 1.5,
                supports_formant_preservation: true,
                supports_transient_preservation: true,
                preserves_pitch_by_default: true,
                base_lookahead_samples_at_48k: 1536,
                cpu_cost_tier: CpuCostTier::High,
                phase_coherence_score: 88,
                formant_shift_min_semitones: -18.0,
                formant_shift_max_semitones: 18.0,
            },
            StretchAlgorithmMode::TapeVarispeed => Self {
                mode,
                min_ratio: 0.125,
                max_ratio: 8.0,
                recommended_min_ratio: 0.25,
                recommended_max_ratio: 4.0,
                supports_formant_preservation: false,
                supports_transient_preservation: true,
                preserves_pitch_by_default: false,
                base_lookahead_samples_at_48k: 64,
                cpu_cost_tier: CpuCostTier::Minimal,
                phase_coherence_score: 98,
                formant_shift_min_semitones: 0.0,
                formant_shift_max_semitones: 0.0,
            },
            StretchAlgorithmMode::GranularTexture => Self {
                mode,
                min_ratio: 0.1,
                max_ratio: 16.0,
                recommended_min_ratio: 0.2,
                recommended_max_ratio: 8.0,
                supports_formant_preservation: false,
                supports_transient_preservation: false,
                preserves_pitch_by_default: true,
                base_lookahead_samples_at_48k: 2048,
                cpu_cost_tier: CpuCostTier::High,
                phase_coherence_score: 72,
                formant_shift_min_semitones: 0.0,
                formant_shift_max_semitones: 0.0,
            },
            StretchAlgorithmMode::ComplexPro => Self {
                mode,
                min_ratio: 0.25,
                max_ratio: 8.0,
                recommended_min_ratio: 0.5,
                recommended_max_ratio: 3.0,
                supports_formant_preservation: true,
                supports_transient_preservation: true,
                preserves_pitch_by_default: true,
                base_lookahead_samples_at_48k: 3072,
                cpu_cost_tier: CpuCostTier::Extreme,
                phase_coherence_score: 96,
                formant_shift_min_semitones: -24.0,
                formant_shift_max_semitones: 24.0,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormantConfig {
    pub mode: FormantPreservationMode,
    pub shift_semitones: f64,
    pub envelope_resolution_bins: u16,
    pub preserve_spectral_tilt: bool,
    pub blend_factor: f64,
}

impl FormantConfig {
    pub fn disabled() -> Self {
        Self {
            mode: FormantPreservationMode::Disabled,
            shift_semitones: 0.0,
            envelope_resolution_bins: 64,
            preserve_spectral_tilt: false,
            blend_factor: 0.0,
        }
    }

    pub fn auto_preserved() -> Self {
        Self {
            mode: FormantPreservationMode::Automatic,
            shift_semitones: 0.0,
            envelope_resolution_bins: 128,
            preserve_spectral_tilt: true,
            blend_factor: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientConfig {
    pub mode: TransientProtectionMode,
    pub sensitivity: f64,
    pub attack_protect_ms: f64,
    pub min_transient_spacing_ms: f64,
    pub snap_to_grid_weight: f64,
}

impl TransientConfig {
    pub fn off() -> Self {
        Self {
            mode: TransientProtectionMode::Off,
            sensitivity: 0.0,
            attack_protect_ms: 0.0,
            min_transient_spacing_ms: 15.0,
            snap_to_grid_weight: 0.0,
        }
    }

    pub fn strict_percussion() -> Self {
        Self {
            mode: TransientProtectionMode::StrictPreserve,
            sensitivity: 0.85,
            attack_protect_ms: 12.0,
            min_transient_spacing_ms: 20.0,
            snap_to_grid_weight: 0.75,
        }
    }

    pub fn soft_harmonic() -> Self {
        Self {
            mode: TransientProtectionMode::SoftPreserve,
            sensitivity: 0.5,
            attack_protect_ms: 8.0,
            min_transient_spacing_ms: 30.0,
            snap_to_grid_weight: 0.25,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchParameters {
    pub mode: StretchAlgorithmMode,
    pub ratio: f64,
    pub pitch_shift_semitones: f64,
    pub formant: FormantConfig,
    pub transient: TransientConfig,
    pub window_size_samples: u32,
    pub grain_size_ms: f64,
    pub out_of_bounds_policy: RatioOutOfBoundsPolicy,
}

impl StretchParameters {
    pub fn bypass() -> Self {
        Self {
            mode: StretchAlgorithmMode::Bypass,
            ratio: 1.0,
            pitch_shift_semitones: 0.0,
            formant: FormantConfig::disabled(),
            transient: TransientConfig::strict_percussion(),
            window_size_samples: 1024,
            grain_size_ms: 40.0,
            out_of_bounds_policy: RatioOutOfBoundsPolicy::Reject,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipStretchState {
    pub clip_id: u64,
    pub track_id: u64,
    pub label: String,
    pub material_hint: MaterialHint,
    pub base_duration_samples: u64,
    pub sample_rate_hz: u32,
    pub locked: bool,
    pub active_params: StretchParameters,
    pub effective_duration_samples: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModeSwitchRequest {
    pub clip_id: u64,
    pub target_params: StretchParameters,
    pub allow_fallback_on_conflict: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeSwitchWarning {
    RatioClampedToSafeBound,
    RatioOutsideRecommendedRange,
    FallbackAlgorithmApplied,
    FormantAutoDisabledForMode,
    TransientAutoAdjustedForMode,
    BypassForcedForExtremeRatio,
}

impl ModeSwitchWarning {
    pub fn description(self) -> &'static str {
        match self {
            Self::RatioClampedToSafeBound => "伸缩倍率超出算法安全边界，已自动钳制至安全极值",
            Self::RatioOutsideRecommendedRange => "伸缩倍率超出推荐高音质区间，可能产生听感伪影",
            Self::FallbackAlgorithmApplied => "当前算法不支持目标倍率，已自动回退至兼容算法",
            Self::FormantAutoDisabledForMode => "目标算法不支持共振峰保留，已自动关闭共振峰处理",
            Self::TransientAutoAdjustedForMode => "目标算法不支持当前瞬态保护级别，已自动调整",
            Self::BypassForcedForExtremeRatio => "伸缩倍率越界触发旁通保护策略，已回退为原始播放",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RatioBoundEvaluation {
    pub mode: StretchAlgorithmMode,
    pub requested_ratio: f64,
    pub within_safe_bounds: bool,
    pub within_recommended_bounds: bool,
    pub clamped_ratio: f64,
    pub recommended_fallback: Option<StretchAlgorithmMode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModeSwitchDecision {
    pub clip_id: u64,
    pub previous_mode: StretchAlgorithmMode,
    pub applied_params: StretchParameters,
    pub previous_duration_samples: u64,
    pub effective_duration_samples: u64,
    pub effective_pitch_semitones: f64,
    pub lookahead_samples: u32,
    pub warnings: Vec<ModeSwitchWarning>,
    pub new_revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchAuditEntry {
    pub sequence_no: u64,
    pub clip_id: u64,
    pub from_mode: StretchAlgorithmMode,
    pub to_mode: StretchAlgorithmMode,
    pub requested_ratio: f64,
    pub applied_ratio: f64,
    pub warning_count: usize,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchSwitchReport {
    pub total_requested: usize,
    pub succeeded: Vec<ModeSwitchDecision>,
    pub skipped_locked: BTreeSet<u64>,
    pub failed: BTreeMap<u64, ClipStretchError>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchAuditReport {
    pub sample_rate_hz: u32,
    pub total_clips: usize,
    pub locked_clip_ids: BTreeSet<u64>,
    pub mode_distribution: BTreeMap<StretchAlgorithmMode, usize>,
    pub total_cpu_load_units: u64,
    pub max_lookahead_samples: u32,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct EngineSnapshot {
    clips: BTreeMap<u64, ClipStretchState>,
    locked_ids: BTreeSet<u64>,
    audit_sequence: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipStretchError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidBaseDuration {
        clip_id: u64,
        samples: u64,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    RatioBelowMinimum {
        mode: StretchAlgorithmMode,
        requested: f64,
        min_allowed: f64,
    },
    RatioAboveMaximum {
        mode: StretchAlgorithmMode,
        requested: f64,
        max_allowed: f64,
    },
    UnsupportedFormantMode {
        mode: StretchAlgorithmMode,
    },
    FormantShiftOutOfBounds {
        requested_semitones: f64,
        min_semitones: f64,
        max_semitones: f64,
    },
    FormantResolutionInvalid {
        bins: u16,
    },
    FormantBlendOutOfBounds {
        blend: f64,
    },
    TransientSensitivityOutOfBounds {
        sensitivity: f64,
    },
    TransientAttackOutOfBounds {
        attack_ms: f64,
    },
    WindowSizeInvalid {
        window_size_samples: u32,
    },
    GrainSizeOutOfBounds {
        grain_size_ms: f64,
    },
    PitchShiftOutOfBounds {
        semitones: f64,
    },
    ClipNotFound {
        clip_id: u64,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    ClipLocked {
        clip_id: u64,
    },
    EmptyBatch,
    SnapshotNotFound {
        snapshot_id: u64,
    },
    DuplicateSnapshotId {
        snapshot_id: u64,
    },
    DurationOverflow {
        base_duration_samples: u64,
        ratio: f64,
    },
    ModeSwitchIncompatible {
        mode: StretchAlgorithmMode,
        detail: &'static str,
    },
}

impl fmt::Display for ClipStretchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率无效：{rate_hz} Hz（需位于 8000 至 384000 Hz）")
            }
            Self::InvalidBaseDuration { clip_id, samples } => {
                write!(
                    f,
                    "片段 {clip_id} 基础采样长度无效：{samples}（必须大于 0）"
                )
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::RatioBelowMinimum {
                mode,
                requested,
                min_allowed,
            } => {
                write!(
                    f,
                    "算法「{}」伸缩倍率 {requested:.4} 低于安全下限 {min_allowed:.4}",
                    mode.display_name()
                )
            }
            Self::RatioAboveMaximum {
                mode,
                requested,
                max_allowed,
            } => {
                write!(
                    f,
                    "算法「{}」伸缩倍率 {requested:.4} 高于安全上限 {max_allowed:.4}",
                    mode.display_name()
                )
            }
            Self::UnsupportedFormantMode { mode } => {
                write!(f, "算法「{}」不支持共振峰保留模式", mode.display_name())
            }
            Self::FormantShiftOutOfBounds {
                requested_semitones,
                min_semitones,
                max_semitones,
            } => {
                write!(
                    f,
                    "共振峰偏移 {requested_semitones:.2} 半音超出允许范围 [{min_semitones:.2}, {max_semitones:.2}]"
                )
            }
            Self::FormantResolutionInvalid { bins } => {
                write!(
                    f,
                    "共振峰包络分辨率无效：{bins}（需为 16 至 1024 之间的 2 的幂）"
                )
            }
            Self::FormantBlendOutOfBounds { blend } => {
                write!(f, "共振峰混合系数 {blend:.3} 超出范围 [0.0, 1.0]")
            }
            Self::TransientSensitivityOutOfBounds { sensitivity } => {
                write!(f, "瞬态检测灵敏度 {sensitivity:.3} 超出范围 [0.0, 1.0]")
            }
            Self::TransientAttackOutOfBounds { attack_ms } => {
                write!(f, "瞬态保护起音时长 {attack_ms:.2} ms 超出范围 [0.0, 80.0]")
            }
            Self::WindowSizeInvalid {
                window_size_samples,
            } => {
                write!(
                    f,
                    "分析窗长度 {window_size_samples} 无效（需为 64 至 16384 之间的 2 的幂）"
                )
            }
            Self::GrainSizeOutOfBounds { grain_size_ms } => {
                write!(f, "颗粒时长 {grain_size_ms:.2} ms 超出范围 [5.0, 500.0]")
            }
            Self::PitchShiftOutOfBounds { semitones } => {
                write!(f, "移调量 {semitones:.2} 半音超出允许范围 [-36.0, 36.0]")
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到音频片段：{clip_id}")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "重复注册音频片段标识：{clip_id}")
            }
            Self::ClipLocked { clip_id } => {
                write!(f, "音频片段 {clip_id} 已锁定，禁止切换伸缩算法")
            }
            Self::EmptyBatch => {
                write!(f, "批量算法切换请求列表不能为空")
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到状态快照：{snapshot_id}")
            }
            Self::DuplicateSnapshotId { snapshot_id } => {
                write!(f, "重复的状态快照标识：{snapshot_id}")
            }
            Self::DurationOverflow {
                base_duration_samples,
                ratio,
            } => {
                write!(
                    f,
                    "计算伸缩后采样长度溢出（基础长度 {base_duration_samples}，倍率 {ratio:.4}）"
                )
            }
            Self::ModeSwitchIncompatible { mode, detail } => {
                write!(f, "算法「{}」切换不兼容：{detail}", mode.display_name())
            }
        }
    }
}

impl Error for ClipStretchError {}

#[derive(Debug, Clone)]
pub struct ClipStretchAlgorithmEngine {
    sample_rate_hz: u32,
    capabilities: BTreeMap<StretchAlgorithmMode, AlgorithmCapabilitySpec>,
    clips: BTreeMap<u64, ClipStretchState>,
    locked_ids: BTreeSet<u64>,
    audit_log: Vec<StretchAuditEntry>,
    audit_sequence: u64,
    snapshots: BTreeMap<u64, EngineSnapshot>,
}

impl ClipStretchAlgorithmEngine {
    pub fn new(sample_rate_hz: u32) -> Result<Self, ClipStretchError> {
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(ClipStretchError::InvalidSampleRate {
                rate_hz: sample_rate_hz,
            });
        }
        let mut capabilities = BTreeMap::new();
        for mode in StretchAlgorithmMode::all_modes() {
            capabilities.insert(mode, AlgorithmCapabilitySpec::for_mode(mode));
        }
        Ok(Self {
            sample_rate_hz,
            capabilities,
            clips: BTreeMap::new(),
            locked_ids: BTreeSet::new(),
            audit_log: Vec::new(),
            audit_sequence: 0,
            snapshots: BTreeMap::new(),
        })
    }

    pub fn capability_for(&self, mode: StretchAlgorithmMode) -> AlgorithmCapabilitySpec {
        self.capabilities
            .get(&mode)
            .cloned()
            .unwrap_or_else(|| AlgorithmCapabilitySpec::for_mode(mode))
    }

    pub fn recommend_mode_for_material(
        hint: MaterialHint,
        target_ratio: f64,
    ) -> StretchAlgorithmMode {
        if (target_ratio - 1.0).abs() <= 1e-9 {
            return StretchAlgorithmMode::Bypass;
        }
        match hint {
            MaterialHint::DrumsPercussion => {
                if (0.5..=4.0).contains(&target_ratio) {
                    StretchAlgorithmMode::TransientPercussion
                } else {
                    StretchAlgorithmMode::ComplexPro
                }
            }
            MaterialHint::LeadVocal => {
                if (0.4..=2.5).contains(&target_ratio) {
                    StretchAlgorithmMode::FormantPreserving
                } else {
                    StretchAlgorithmMode::ComplexPro
                }
            }
            MaterialHint::BackingHarmony | MaterialHint::AcousticInstrument => {
                if (0.25..=4.0).contains(&target_ratio) {
                    StretchAlgorithmMode::PolyphonicHarmony
                } else {
                    StretchAlgorithmMode::ComplexPro
                }
            }
            MaterialHint::Bass => {
                if (0.35..=3.0).contains(&target_ratio) {
                    StretchAlgorithmMode::MonophonicVocal
                } else {
                    StretchAlgorithmMode::PolyphonicHarmony
                }
            }
            MaterialHint::FullMix => StretchAlgorithmMode::ComplexPro,
            MaterialHint::AmbientPad => {
                if !(0.25..=4.0).contains(&target_ratio) {
                    StretchAlgorithmMode::GranularTexture
                } else {
                    StretchAlgorithmMode::PolyphonicHarmony
                }
            }
            MaterialHint::Unknown => StretchAlgorithmMode::ComplexPro,
        }
    }

    pub fn register_clip(&mut self, mut clip: ClipStretchState) -> Result<(), ClipStretchError> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(ClipStretchError::DuplicateClipId {
                clip_id: clip.clip_id,
            });
        }
        if clip.base_duration_samples == 0 {
            return Err(ClipStretchError::InvalidBaseDuration {
                clip_id: clip.clip_id,
                samples: 0,
            });
        }
        if !(8_000..=384_000).contains(&clip.sample_rate_hz) {
            return Err(ClipStretchError::InvalidSampleRate {
                rate_hz: clip.sample_rate_hz,
            });
        }
        let (normalized, _) = self.validate_and_normalize_params(&clip.active_params, false)?;
        let effective =
            Self::compute_effective_duration_samples(clip.base_duration_samples, normalized.ratio)?;
        clip.active_params = normalized;
        clip.effective_duration_samples = effective;
        if clip.locked {
            self.locked_ids.insert(clip.clip_id);
        }
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn set_clip_locked(&mut self, clip_id: u64, locked: bool) -> Result<(), ClipStretchError> {
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(ClipStretchError::ClipNotFound { clip_id })?;
        clip.locked = locked;
        if locked {
            self.locked_ids.insert(clip_id);
        } else {
            self.locked_ids.remove(&clip_id);
        }
        Ok(())
    }

    pub fn evaluate_ratio_bounds(
        &self,
        mode: StretchAlgorithmMode,
        ratio: f64,
    ) -> RatioBoundEvaluation {
        let spec = self.capability_for(mode);
        let within_safe_bounds =
            ratio.is_finite() && ratio >= spec.min_ratio && ratio <= spec.max_ratio;
        let within_recommended_bounds = ratio.is_finite()
            && ratio >= spec.recommended_min_ratio
            && ratio <= spec.recommended_max_ratio;
        let clamped_ratio = if ratio.is_finite() {
            ratio.clamp(spec.min_ratio, spec.max_ratio)
        } else {
            1.0
        };
        let recommended_fallback = if within_safe_bounds {
            None
        } else {
            self.find_compatible_fallback(mode, ratio)
        };
        RatioBoundEvaluation {
            mode,
            requested_ratio: ratio,
            within_safe_bounds,
            within_recommended_bounds,
            clamped_ratio,
            recommended_fallback,
        }
    }

    fn find_compatible_fallback(
        &self,
        requested_mode: StretchAlgorithmMode,
        ratio: f64,
    ) -> Option<StretchAlgorithmMode> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return None;
        }
        let candidates = match requested_mode {
            StretchAlgorithmMode::Bypass => [
                StretchAlgorithmMode::TransientPercussion,
                StretchAlgorithmMode::PolyphonicHarmony,
                StretchAlgorithmMode::ComplexPro,
                StretchAlgorithmMode::GranularTexture,
            ],
            StretchAlgorithmMode::TransientPercussion => [
                StretchAlgorithmMode::PolyphonicHarmony,
                StretchAlgorithmMode::ComplexPro,
                StretchAlgorithmMode::TapeVarispeed,
                StretchAlgorithmMode::GranularTexture,
            ],
            StretchAlgorithmMode::FormantPreserving | StretchAlgorithmMode::MonophonicVocal => [
                StretchAlgorithmMode::PolyphonicHarmony,
                StretchAlgorithmMode::ComplexPro,
                StretchAlgorithmMode::TapeVarispeed,
                StretchAlgorithmMode::GranularTexture,
            ],
            StretchAlgorithmMode::PolyphonicHarmony | StretchAlgorithmMode::ComplexPro => [
                StretchAlgorithmMode::TapeVarispeed,
                StretchAlgorithmMode::GranularTexture,
                StretchAlgorithmMode::ComplexPro,
                StretchAlgorithmMode::PolyphonicHarmony,
            ],
            StretchAlgorithmMode::TapeVarispeed => [
                StretchAlgorithmMode::GranularTexture,
                StretchAlgorithmMode::ComplexPro,
                StretchAlgorithmMode::PolyphonicHarmony,
                StretchAlgorithmMode::TapeVarispeed,
            ],
            StretchAlgorithmMode::GranularTexture => [
                StretchAlgorithmMode::TapeVarispeed,
                StretchAlgorithmMode::ComplexPro,
                StretchAlgorithmMode::PolyphonicHarmony,
                StretchAlgorithmMode::GranularTexture,
            ],
        };
        for candidate in candidates {
            let spec = self.capability_for(candidate);
            if ratio >= spec.min_ratio && ratio <= spec.max_ratio {
                return Some(candidate);
            }
        }
        None
    }

    pub fn validate_and_normalize_params(
        &self,
        params: &StretchParameters,
        allow_fallback_on_conflict: bool,
    ) -> Result<(StretchParameters, Vec<ModeSwitchWarning>), ClipStretchError> {
        if !params.ratio.is_finite() {
            return Err(ClipStretchError::NonFiniteParameter {
                field: "伸缩倍率"
            });
        }
        if !params.pitch_shift_semitones.is_finite() {
            return Err(ClipStretchError::NonFiniteParameter {
                field: "移调半音"
            });
        }
        if !(-36.0..=36.0).contains(&params.pitch_shift_semitones) {
            return Err(ClipStretchError::PitchShiftOutOfBounds {
                semitones: params.pitch_shift_semitones,
            });
        }
        if !params.formant.shift_semitones.is_finite() {
            return Err(ClipStretchError::NonFiniteParameter {
                field: "共振峰偏移",
            });
        }
        if !params.formant.blend_factor.is_finite() {
            return Err(ClipStretchError::NonFiniteParameter {
                field: "共振峰混合系数",
            });
        }
        if !(0.0..=1.0).contains(&params.formant.blend_factor) {
            return Err(ClipStretchError::FormantBlendOutOfBounds {
                blend: params.formant.blend_factor,
            });
        }
        let bins = params.formant.envelope_resolution_bins;
        if !(16..=1024).contains(&bins) || !bins.is_power_of_two() {
            return Err(ClipStretchError::FormantResolutionInvalid { bins });
        }
        if !params.transient.sensitivity.is_finite() {
            return Err(ClipStretchError::NonFiniteParameter {
                field: "瞬态灵敏度",
            });
        }
        if !(0.0..=1.0).contains(&params.transient.sensitivity) {
            return Err(ClipStretchError::TransientSensitivityOutOfBounds {
                sensitivity: params.transient.sensitivity,
            });
        }
        if !params.transient.attack_protect_ms.is_finite() {
            return Err(ClipStretchError::NonFiniteParameter {
                field: "瞬态起音保护时长",
            });
        }
        if !(0.0..=80.0).contains(&params.transient.attack_protect_ms) {
            return Err(ClipStretchError::TransientAttackOutOfBounds {
                attack_ms: params.transient.attack_protect_ms,
            });
        }
        if !(64..=16_384).contains(&params.window_size_samples)
            || !params.window_size_samples.is_power_of_two()
        {
            return Err(ClipStretchError::WindowSizeInvalid {
                window_size_samples: params.window_size_samples,
            });
        }
        if !params.grain_size_ms.is_finite() {
            return Err(ClipStretchError::NonFiniteParameter {
                field: "颗粒时长"
            });
        }
        if !(5.0..=500.0).contains(&params.grain_size_ms) {
            return Err(ClipStretchError::GrainSizeOutOfBounds {
                grain_size_ms: params.grain_size_ms,
            });
        }

        let mut normalized = params.clone();
        let mut warnings = Vec::new();
        let initial_spec = self.capability_for(normalized.mode);

        if normalized.ratio < initial_spec.min_ratio || normalized.ratio > initial_spec.max_ratio {
            match normalized.out_of_bounds_policy {
                RatioOutOfBoundsPolicy::Reject => {
                    if normalized.ratio < initial_spec.min_ratio {
                        return Err(ClipStretchError::RatioBelowMinimum {
                            mode: normalized.mode,
                            requested: normalized.ratio,
                            min_allowed: initial_spec.min_ratio,
                        });
                    }
                    return Err(ClipStretchError::RatioAboveMaximum {
                        mode: normalized.mode,
                        requested: normalized.ratio,
                        max_allowed: initial_spec.max_ratio,
                    });
                }
                RatioOutOfBoundsPolicy::ClampToBounds => {
                    normalized.ratio = normalized
                        .ratio
                        .clamp(initial_spec.min_ratio, initial_spec.max_ratio);
                    warnings.push(ModeSwitchWarning::RatioClampedToSafeBound);
                }
                RatioOutOfBoundsPolicy::FallbackAlgorithm => {
                    if let Some(fallback) =
                        self.find_compatible_fallback(normalized.mode, normalized.ratio)
                    {
                        normalized.mode = fallback;
                        warnings.push(ModeSwitchWarning::FallbackAlgorithmApplied);
                    } else {
                        normalized.ratio = normalized
                            .ratio
                            .clamp(initial_spec.min_ratio, initial_spec.max_ratio);
                        warnings.push(ModeSwitchWarning::RatioClampedToSafeBound);
                    }
                }
                RatioOutOfBoundsPolicy::SplitToBypass => {
                    normalized.mode = StretchAlgorithmMode::Bypass;
                    normalized.ratio = 1.0;
                    warnings.push(ModeSwitchWarning::BypassForcedForExtremeRatio);
                }
            }
        }

        let active_spec = self.capability_for(normalized.mode);
        if normalized.ratio < active_spec.recommended_min_ratio
            || normalized.ratio > active_spec.recommended_max_ratio
        {
            warnings.push(ModeSwitchWarning::RatioOutsideRecommendedRange);
        }

        if normalized.formant.mode != FormantPreservationMode::Disabled {
            if !active_spec.supports_formant_preservation {
                if allow_fallback_on_conflict {
                    normalized.formant = FormantConfig::disabled();
                    warnings.push(ModeSwitchWarning::FormantAutoDisabledForMode);
                } else {
                    return Err(ClipStretchError::UnsupportedFormantMode {
                        mode: normalized.mode,
                    });
                }
            } else if normalized.formant.shift_semitones < active_spec.formant_shift_min_semitones
                || normalized.formant.shift_semitones > active_spec.formant_shift_max_semitones
            {
                return Err(ClipStretchError::FormantShiftOutOfBounds {
                    requested_semitones: normalized.formant.shift_semitones,
                    min_semitones: active_spec.formant_shift_min_semitones,
                    max_semitones: active_spec.formant_shift_max_semitones,
                });
            }
        }

        if !active_spec.supports_transient_preservation
            && normalized.transient.mode == TransientProtectionMode::StrictPreserve
        {
            if allow_fallback_on_conflict {
                normalized.transient.mode = TransientProtectionMode::SoftPreserve;
                warnings.push(ModeSwitchWarning::TransientAutoAdjustedForMode);
            } else {
                return Err(ClipStretchError::ModeSwitchIncompatible {
                    mode: normalized.mode,
                    detail: "不支持严格瞬态保护模式",
                });
            }
        }

        Ok((normalized, warnings))
    }

    pub fn compute_effective_duration_samples(
        base_duration_samples: u64,
        ratio: f64,
    ) -> Result<u64, ClipStretchError> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(ClipStretchError::NonFiniteParameter {
                field: "伸缩倍率"
            });
        }
        let scaled = (base_duration_samples as f64) * ratio;
        if !scaled.is_finite() || scaled > (u64::MAX as f64) {
            return Err(ClipStretchError::DurationOverflow {
                base_duration_samples,
                ratio,
            });
        }
        Ok(scaled.round().max(1.0) as u64)
    }

    pub fn compute_effective_pitch_semitones(
        mode: StretchAlgorithmMode,
        ratio: f64,
        explicit_pitch_semitones: f64,
    ) -> Result<f64, ClipStretchError> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(ClipStretchError::NonFiniteParameter {
                field: "伸缩倍率"
            });
        }
        if !explicit_pitch_semitones.is_finite() {
            return Err(ClipStretchError::NonFiniteParameter {
                field: "移调半音"
            });
        }
        let spec = AlgorithmCapabilitySpec::for_mode(mode);
        let speed_pitch = if spec.preserves_pitch_by_default {
            0.0
        } else {
            -12.0 * ratio.log2()
        };
        Ok(speed_pitch + explicit_pitch_semitones)
    }

    pub fn compute_lookahead_compensation_samples(
        &self,
        mode: StretchAlgorithmMode,
        sample_rate_hz: u32,
    ) -> u32 {
        let base = self.capability_for(mode).base_lookahead_samples_at_48k;
        if base == 0 {
            return 0;
        }
        let scaled = ((base as u64) * (sample_rate_hz as u64) + 24_000) / 48_000;
        scaled.min(u32::MAX as u64) as u32
    }

    pub fn switch_clip_mode(
        &mut self,
        request: &ModeSwitchRequest,
    ) -> Result<ModeSwitchDecision, ClipStretchError> {
        let existing = self
            .clips
            .get(&request.clip_id)
            .ok_or(ClipStretchError::ClipNotFound {
                clip_id: request.clip_id,
            })?;
        if existing.locked || self.locked_ids.contains(&request.clip_id) {
            return Err(ClipStretchError::ClipLocked {
                clip_id: request.clip_id,
            });
        }
        let (applied_params, warnings) = self.validate_and_normalize_params(
            &request.target_params,
            request.allow_fallback_on_conflict,
        )?;
        let previous_mode = existing.active_params.mode;
        let previous_duration_samples = existing.effective_duration_samples;
        let base_duration_samples = existing.base_duration_samples;
        let clip_sample_rate = existing.sample_rate_hz;
        let effective_duration_samples =
            Self::compute_effective_duration_samples(base_duration_samples, applied_params.ratio)?;
        let effective_pitch_semitones = Self::compute_effective_pitch_semitones(
            applied_params.mode,
            applied_params.ratio,
            applied_params.pitch_shift_semitones,
        )?;
        let lookahead_samples =
            self.compute_lookahead_compensation_samples(applied_params.mode, clip_sample_rate);
        let clip_mut =
            self.clips
                .get_mut(&request.clip_id)
                .ok_or(ClipStretchError::ClipNotFound {
                    clip_id: request.clip_id,
                })?;
        clip_mut.active_params = applied_params.clone();
        clip_mut.effective_duration_samples = effective_duration_samples;
        clip_mut.revision = clip_mut.revision.saturating_add(1);
        let new_revision = clip_mut.revision;

        self.audit_sequence = self.audit_sequence.saturating_add(1);
        self.audit_log.push(StretchAuditEntry {
            sequence_no: self.audit_sequence,
            clip_id: request.clip_id,
            from_mode: previous_mode,
            to_mode: applied_params.mode,
            requested_ratio: request.target_params.ratio,
            applied_ratio: applied_params.ratio,
            warning_count: warnings.len(),
            reason: request.reason.clone(),
        });

        Ok(ModeSwitchDecision {
            clip_id: request.clip_id,
            previous_mode,
            applied_params,
            previous_duration_samples,
            effective_duration_samples,
            effective_pitch_semitones,
            lookahead_samples,
            warnings,
            new_revision,
        })
    }

    pub fn batch_switch_modes(
        &mut self,
        requests: &[ModeSwitchRequest],
        atomic: bool,
    ) -> Result<BatchSwitchReport, ClipStretchError> {
        if requests.is_empty() {
            return Err(ClipStretchError::EmptyBatch);
        }
        let backup = if atomic {
            Some(EngineSnapshot {
                clips: self.clips.clone(),
                locked_ids: self.locked_ids.clone(),
                audit_sequence: self.audit_sequence,
            })
        } else {
            None
        };
        let audit_len_before = self.audit_log.len();

        let mut succeeded = Vec::new();
        let mut skipped_locked = BTreeSet::new();
        let mut failed = BTreeMap::new();

        for req in requests {
            match self.switch_clip_mode(req) {
                Ok(decision) => succeeded.push(decision),
                Err(ClipStretchError::ClipLocked { clip_id }) => {
                    skipped_locked.insert(clip_id);
                }
                Err(err) => {
                    if atomic {
                        if let Some(snap) = backup {
                            self.clips = snap.clips;
                            self.locked_ids = snap.locked_ids;
                            self.audit_sequence = snap.audit_sequence;
                            self.audit_log.truncate(audit_len_before);
                        }
                        return Err(err);
                    }
                    failed.insert(req.clip_id, err);
                }
            }
        }

        Ok(BatchSwitchReport {
            total_requested: requests.len(),
            succeeded,
            skipped_locked,
            failed,
        })
    }

    pub fn estimate_cpu_load_units(&self, clip_ids: &[u64]) -> Result<u64, ClipStretchError> {
        let mut total = 0u64;
        for &clip_id in clip_ids {
            let clip = self.clip(clip_id)?;
            let tier = self.capability_for(clip.active_params.mode).cpu_cost_tier;
            total = total.saturating_add(tier.relative_units());
        }
        Ok(total)
    }

    pub fn create_snapshot(&mut self, snapshot_id: u64) -> Result<(), ClipStretchError> {
        if self.snapshots.contains_key(&snapshot_id) {
            return Err(ClipStretchError::DuplicateSnapshotId { snapshot_id });
        }
        self.snapshots.insert(
            snapshot_id,
            EngineSnapshot {
                clips: self.clips.clone(),
                locked_ids: self.locked_ids.clone(),
                audit_sequence: self.audit_sequence,
            },
        );
        Ok(())
    }

    pub fn restore_snapshot(&mut self, snapshot_id: u64) -> Result<(), ClipStretchError> {
        let snap = self
            .snapshots
            .get(&snapshot_id)
            .cloned()
            .ok_or(ClipStretchError::SnapshotNotFound { snapshot_id })?;
        self.clips = snap.clips;
        self.locked_ids = snap.locked_ids;
        self.audit_sequence = snap.audit_sequence;
        Ok(())
    }

    pub fn audit_report(&self) -> StretchAuditReport {
        let mut mode_distribution = BTreeMap::new();
        let mut total_cpu_load_units = 0u64;
        let mut max_lookahead_samples = 0u32;
        let mut hash = 0xcbf2_9ce4_8422_2325u64;

        for (&clip_id, clip) in &self.clips {
            let mode = clip.active_params.mode;
            *mode_distribution.entry(mode).or_insert(0usize) += 1;
            let tier = self.capability_for(mode).cpu_cost_tier;
            total_cpu_load_units = total_cpu_load_units.saturating_add(tier.relative_units());
            let lookahead = self.compute_lookahead_compensation_samples(mode, clip.sample_rate_hz);
            if lookahead > max_lookahead_samples {
                max_lookahead_samples = lookahead;
            }
            for byte in clip_id.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3u64);
            }
            hash ^= u64::from(mode.code_id());
            hash = hash.wrapping_mul(0x0100_0000_01b3u64);
            for byte in clip.active_params.ratio.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3u64);
            }
            for byte in clip.effective_duration_samples.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3u64);
            }
        }

        StretchAuditReport {
            sample_rate_hz: self.sample_rate_hz,
            total_clips: self.clips.len(),
            locked_clip_ids: self.locked_ids.clone(),
            mode_distribution,
            total_cpu_load_units,
            max_lookahead_samples,
            fingerprint_fnv1a64: hash,
        }
    }

    pub fn clip(&self, clip_id: u64) -> Result<&ClipStretchState, ClipStretchError> {
        self.clips
            .get(&clip_id)
            .ok_or(ClipStretchError::ClipNotFound { clip_id })
    }

    pub fn all_clips(&self) -> &BTreeMap<u64, ClipStretchState> {
        &self.clips
    }

    pub fn audit_log(&self) -> &[StretchAuditEntry] {
        &self.audit_log
    }
}

#[cfg(test)]
mod tests;
